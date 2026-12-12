use embassy_futures::select::{select, Either};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::signal::Signal;
use embassy_time::{with_deadline, with_timeout, Duration, Instant, Timer};
use heapless::Vec;
use portable_atomic::{AtomicU16, Ordering};
use postcard::{from_bytes, to_slice};

use libfp::sysex::{
    pack_7bit, unpack_7bit, MAX_PLAIN_SIZE, MAX_SYSEX_FRAME, SYSEX_EOX, SYSEX_HEADER, SYSEX_START,
};
use libfp::{
    fpapp_store::{StoreError, MAX_PACKAGE_SIZE, SLOT_COUNT},
    AppIcon, AuxJackMode, Color, ConfigMsgIn, ConfigMsgOut, FpAppSection, FpAppStatus, Layout,
    Param, Value, APP_MAX_PARAMS, FPAPP_CHUNK_BLOCKS, FPAPP_CHUNK_BLOCK_SIZE, FPAPP_CHUNK_SIZE,
    GLOBAL_CHANNELS,
};
use max11300::config::{ConfigMode0, ConfigMode3, ConfigMode5, Mode, Port, DACRANGE};

use crate::apps::{get_channels, get_config, REGISTERED_APP_IDS};
use crate::fpapps::FPAPP_STORE;
use crate::layout::{EvictionCmd, LAYOUT_EVICTION_REQ, LAYOUT_EVICTION_RES, LAYOUT_WATCH};
use crate::storage::{factory_reset, store_layout};
use crate::tasks::global_config::{get_global_config, GLOBAL_CONFIG_WATCH};
use crate::tasks::max::{MaxCmd, MAX_CHANNEL, MAX_VALUES_DAC};
use crate::tasks::midi::{SharedUsbSender, CONFIG_CABLE};
use crate::tasks::voct_freq::{VOCT_MEASURE_REQ, VOCT_MEASURE_RES};
use crate::version::FIRMWARE_VERSION;
use crate::version::FPAPP_FIRMWARE_ABI;

use super::transport::USB_MAX_PACKET_SIZE;

/// Buffer size for one reassembled config SysEx frame body (header + packed
/// payload, without F0/F7). Slightly above MAX_SYSEX_FRAME for headroom.
pub const CONFIG_FRAME_BUF: usize = 640;

/// Complete config SysEx frame bodies from the USB MIDI RX path
/// (tasks/midi.rs). The protocol is strictly request/response, so depth 1
/// suffices.
pub static CONFIG_RX_CHANNEL: Channel<CriticalSectionRawMutex, Vec<u8, CONFIG_FRAME_BUF>, 1> =
    Channel::new();

/// Per-packet write timeout for config responses. Generous compared to the
/// 1ms performance-MIDI timeout: config frames must not be silently
/// truncated, but a stalled host must not block the USB sender forever.
const CONFIG_WRITE_TIMEOUT_MS: u64 = 500;
/// How long to wait for apps to answer a param request
const APP_PARAM_TIMEOUT_MS: u64 = 1000;
/// How often to check whether every app has answered `GetAllAppParams`
const APP_PARAM_POLL_MS: u64 = 5;

pub enum AppParamCmd {
    SetAppParams {
        values: [Option<Value>; APP_MAX_PARAMS],
    },
    RequestParamValues,
}

pub static APP_PARAM_SIGNALS: [Signal<CriticalSectionRawMutex, AppParamCmd>; GLOBAL_CHANNELS] =
    [const { Signal::new() }; GLOBAL_CHANNELS];

pub static APP_PARAM_CHANNEL: Channel<
    CriticalSectionRawMutex,
    (u8, Vec<Value, APP_MAX_PARAMS>),
    GLOBAL_CHANNELS,
> = Channel::new();

/// One bit per layout id: set when that app's params changed on the device
/// itself (`ParamStore::update`), rather than via a host `SetAppParams`.
/// `GetChangedAppParams` swaps this to 0 and re-fetches the current values for
/// every id that was set, so a host polling it learns about device-driven
/// changes without the device ever sending unsolicited SysEx — see the
/// `#640` review for why a push doesn't work: the configurator can't tell one
/// apart from a reply to whatever it just asked.
pub static APP_PARAM_DIRTY: AtomicU16 = AtomicU16::new(0);

/// Marks `layout_id`'s params as changed on the device, for `GetChangedAppParams`
/// to pick up. `layout_id` is always a channel a `ParamStore` was constructed
/// for, so always < `GLOBAL_CHANNELS`; out-of-range is ignored rather than
/// panicking, since it can now arrive from an FPApp over the host boundary
/// (`blob_kind::PARAM_DIRTY`).
pub fn mark_params_dirty(layout_id: u8) {
    defmt::info!("DEBUG mark_params_dirty layout_id={}", layout_id);
    if let Some(bit) = 1u16.checked_shl(u32::from(layout_id)) {
        APP_PARAM_DIRTY.fetch_or(bit, Ordering::Relaxed);
        defmt::info!(
            "DEBUG mark_params_dirty set bit, mask now={:016b}",
            APP_PARAM_DIRTY.load(Ordering::Relaxed)
        );
    } else {
        defmt::info!("DEBUG mark_params_dirty layout_id out of range");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, defmt::Format)]
pub enum ProtocolError {
    BufferTooSmall,
    DecodingError,
    EncodingError,
    TransmissionError,
    CorruptedMessage,
    Timeout,
    NotConnected,
}

/// Discards answers left over from an earlier request that timed out, so a late
/// answer is not taken as the answer to the next request.
fn drain_app_param_responses() {
    while APP_PARAM_CHANNEL.try_receive().is_ok() {}
}

/// Waits for `layout_id`'s answer, discarding late answers from any other app.
async fn receive_app_params(layout_id: u8) -> Option<Vec<Value, APP_MAX_PARAMS>> {
    let deadline = Instant::now() + Duration::from_millis(APP_PARAM_TIMEOUT_MS);
    loop {
        match with_deadline(deadline, APP_PARAM_CHANNEL.receive()).await {
            Ok((res_layout_id, values)) if res_layout_id == layout_id => return Some(values),
            Ok(_) => {}
            Err(_) => return None,
        }
    }
}

/// Signals every id in `ids` to send its current params, then answers a batch
/// with only the ones that actually replied within the timeout. Shared by
/// `GetAllAppParams` and `GetChangedAppParams` — the count must be known
/// before it is announced, so an app that never answers is left out instead
/// of desyncing the connection (`#688`).
async fn send_app_param_batch(
    proto: &mut ConfigTransport<'_>,
    ids: &[u8],
) -> Result<(), ProtocolError> {
    drain_app_param_responses();
    for id in ids {
        APP_PARAM_SIGNALS[*id as usize].signal(AppParamCmd::RequestParamValues);
    }

    let deadline = Instant::now() + Duration::from_millis(APP_PARAM_TIMEOUT_MS);
    while APP_PARAM_CHANNEL.len() < ids.len() && Instant::now() < deadline {
        Timer::after_millis(APP_PARAM_POLL_MS).await;
    }
    let count = APP_PARAM_CHANNEL.len();

    let mut res = proto.send_msg(ConfigMsgOut::BatchMsgStart(count)).await;
    for _ in 0..count {
        if res.is_err() {
            break;
        }
        let (id, values) = APP_PARAM_CHANNEL.receive().await;
        res = proto.send_msg(ConfigMsgOut::AppState(id, &values)).await;
    }
    if res.is_ok() {
        res = proto.send_msg(ConfigMsgOut::BatchMsgEnd).await;
    }
    res
}

/// Monotonic milliseconds for the FPApp store's staging timeout. Only ever
/// compared against itself, so the arbitrary boot-relative epoch is fine.
fn now_ms() -> u64 {
    embassy_time::Instant::now().as_millis()
}

pub async fn start_config_loop<'a>(usb_tx: &'a SharedUsbSender<'a>) {
    let mut proto = ConfigTransport::new(usb_tx);
    let mut layout_receiver = LAYOUT_WATCH.receiver().unwrap();
    let mut layout = layout_receiver.get().await;
    let mut pending_voct_eviction: Option<(u8, EvictedApp)> = None;
    // Layout entries cleared to replace an active FPApp, put back on commit if
    // the same app ID lands in the same slot.
    let mut pending_fpapp_restore: Option<PendingFpAppRestore> = None;
    loop {
        let msg = match proto.read_msg().await {
            Ok(msg) => msg,
            Err(err) => {
                defmt::warn!("Dropping invalid config frame: {}", err);
                continue;
            }
        };
        let res = match msg {
            ConfigMsgIn::Ping => proto.send_msg(ConfigMsgOut::Pong).await,
            ConfigMsgIn::GetVersion => {
                let (major, minor, patch) = FIRMWARE_VERSION;
                proto
                    .send_msg(ConfigMsgOut::Version {
                        major,
                        minor,
                        patch,
                    })
                    .await
            }
            ConfigMsgIn::GetAllApps => {
                let configs = REGISTERED_APP_IDS.map(get_config);
                let dynamic_count = {
                    let store = FPAPP_STORE.get().await.lock().await;
                    (0..SLOT_COUNT)
                        .filter(|slot| store.installed(*slot).ok().flatten().is_some())
                        .count()
                };
                let mut res = proto
                    .send_msg(ConfigMsgOut::BatchMsgStart(configs.len() + dynamic_count))
                    .await;
                for (app_id, channels, config_meta) in configs.into_iter().flatten() {
                    if res.is_err() {
                        break;
                    }
                    res = proto
                        .send_msg(ConfigMsgOut::AppConfig(app_id, channels, config_meta))
                        .await;
                }
                if res.is_ok() {
                    let store = FPAPP_STORE.get().await.lock().await;
                    for slot in 0..SLOT_COUNT {
                        let Ok(Some(package)) = store.package(slot) else {
                            continue;
                        };
                        let manifest = package.manifest;
                        let color = fpapp_color(manifest.color_rgb);
                        let icon = fpapp_icon(manifest.icon);
                        let params: &[Param] = &[];
                        res = proto
                            .send_msg(ConfigMsgOut::AppConfig(
                                manifest.app_id,
                                manifest.channels as usize,
                                (
                                    usize::from(manifest.parameter_count),
                                    manifest.name,
                                    manifest.description,
                                    color,
                                    icon,
                                    params,
                                    &[],
                                ),
                            ))
                            .await;
                        if res.is_err() {
                            break;
                        }
                    }
                }
                if res.is_ok() {
                    res = proto.send_msg(ConfigMsgOut::BatchMsgEnd).await;
                }
                res
            }
            ConfigMsgIn::GetLayout => {
                proto
                    .send_msg(ConfigMsgOut::Layout {
                        layout: layout.clone(),
                        rebooting: false,
                    })
                    .await
            }
            ConfigMsgIn::GetGlobalConfig => {
                let config = get_global_config();
                proto.send_msg(ConfigMsgOut::GlobalConfig(config)).await
            }
            ConfigMsgIn::GetAppParams { layout_id } => {
                // layout_id comes straight from the client with no validation
                // elsewhere; every other caller indexes it from a real
                // Layout, but this one goes over the wire raw. Answering
                // nothing for an out-of-range id (same as an app that never
                // replies) beats indexing APP_PARAM_SIGNALS out of bounds.
                if layout_id as usize >= GLOBAL_CHANNELS {
                    continue;
                }
                drain_app_param_responses();
                APP_PARAM_SIGNALS[layout_id as usize].signal(AppParamCmd::RequestParamValues);
                match receive_app_params(layout_id).await {
                    Some(values) => {
                        proto
                            .send_msg(ConfigMsgOut::AppState(layout_id, &values))
                            .await
                    }
                    None => Ok(()),
                }
            }
            ConfigMsgIn::SetAppParams { layout_id, values } => {
                if layout_id as usize >= GLOBAL_CHANNELS {
                    continue;
                }
                drain_app_param_responses();
                APP_PARAM_SIGNALS[layout_id as usize].signal(AppParamCmd::SetAppParams { values });
                match receive_app_params(layout_id).await {
                    Some(values) => {
                        proto
                            .send_msg(ConfigMsgOut::AppState(layout_id, &values))
                            .await
                    }
                    None => Ok(()),
                }
            }
            ConfigMsgIn::GetAllAppParams => {
                let layout_ids = layout.get_layout_ids();
                send_app_param_batch(&mut proto, &layout_ids).await
            }
            ConfigMsgIn::GetChangedAppParams => {
                let dirty = APP_PARAM_DIRTY.swap(0, Ordering::Relaxed);
                defmt::info!("DEBUG GetChangedAppParams dirty={:016b}", dirty);
                let changed_ids: Vec<u8, GLOBAL_CHANNELS> = layout
                    .get_layout_ids()
                    .into_iter()
                    .filter(|id| dirty & (1 << id) != 0)
                    .collect();
                send_app_param_batch(&mut proto, &changed_ids).await
            }
            ConfigMsgIn::SetGlobalConfig(mut global_config) => {
                global_config.validate();
                let sender = GLOBAL_CONFIG_WATCH.sender();
                sender.send(global_config);
                Ok(())
            }
            ConfigMsgIn::SetLayout(mut new_layout) => {
                new_layout.validate(get_channels);

                let rebooting = crate::apps::layout_exceeds_arena_budget(&new_layout);

                // Echo back first, unconditionally — the configurator's
                // setLayout() is a sendAndReceive that throws on any
                // non-Layout reply, so skipping this on the reboot branch
                // below would turn a clean reboot into a spurious client
                // timeout instead. `rebooting` tells the client this
                // particular reply is about to be followed by a
                // deliberate reset, so it can suspend connection-health
                // polling instead of treating it as a dropped connection.
                let res = proto
                    .send_msg(ConfigMsgOut::Layout {
                        layout: new_layout.clone(),
                        rebooting,
                    })
                    .await;

                if rebooting {
                    // At least one built-in type (or the FPApp pool, on its
                    // first-ever spawn) in this layout hasn't been paid for
                    // out of the task arena yet this boot, and the combined
                    // cost of everything not yet paid for doesn't fit in
                    // what's left — see #675. Persist directly, bypassing
                    // LAYOUT_WATCH/spawn_layout entirely, then reboot: Core 1
                    // must never attempt this spawn pre-reset, since that
                    // attempt is exactly what can panic inside
                    // embassy-executor's Arena::alloc. After sys_reset(),
                    // main()'s own load_layout() + LAYOUT_WATCH send spawns
                    // this layout fresh, with the arena and every
                    // spawned/flag bit back to empty.
                    store_layout(&new_layout).await;
                    Timer::after_millis(100).await;
                    cortex_m::peripheral::SCB::sys_reset(); // -> !, nothing below runs
                }

                layout = new_layout.clone();
                LAYOUT_WATCH.sender().send(new_layout);
                res
            }
            ConfigMsgIn::FactoryReset => {
                factory_reset().await;
                Ok(())
            }
            ConfigMsgIn::MeasureVoOct {
                output_jack,
                aux_input,
                dac_counts,
            } => {
                handle_measure_voct(
                    &mut proto,
                    &layout,
                    &mut pending_voct_eviction,
                    output_jack,
                    aux_input,
                    dac_counts,
                )
                .await
            }
            ConfigMsgIn::SetVoOctOutput {
                output_jack,
                dac_counts,
            } => {
                handle_set_voct_output(
                    &mut proto,
                    &layout,
                    &mut pending_voct_eviction,
                    output_jack,
                    dac_counts,
                )
                .await
            }
            ConfigMsgIn::ReleaseVoOctOutput { output_jack } => {
                handle_release_voct_output(&mut proto, &mut pending_voct_eviction, output_jack)
                    .await
            }
            ConfigMsgIn::GetFpAppSupport => {
                proto
                    .send_msg(ConfigMsgOut::FpAppSupport {
                        firmware_abi: FPAPP_FIRMWARE_ABI,
                        abi_major: libfp::fpapp::FPAPP_ABI_MAJOR,
                        abi_minor: libfp::fpapp::FPAPP_ABI_MINOR,
                        slots: SLOT_COUNT as u8,
                        max_package_len: MAX_PACKAGE_SIZE as u32,
                        chunk_size: FPAPP_CHUNK_SIZE as u16,
                    })
                    .await
            }
            ConfigMsgIn::GetFpAppSlots => send_fpapp_slots(&mut proto).await,
            ConfigMsgIn::BeginFpAppInstall { slot, total_len } => {
                pending_fpapp_restore = None;
                let active_app_ids: Vec<u8, GLOBAL_CHANNELS> =
                    layout.iter().map(|(app_id, _, _, _)| app_id).collect();
                let begin_result = {
                    let mut store = FPAPP_STORE.get().await.lock().await;
                    let result = store.begin_install(
                        slot as usize,
                        total_len as usize,
                        &active_app_ids,
                        now_ms(),
                    );
                    // begin_install invalidates the old control record before
                    // touching package bytes. Clear any matching XIP runtime
                    // descriptor immediately, including on a later erase
                    // failure, so an interrupted replacement cannot respawn
                    // code from the invalidated slot.
                    crate::fpapps::refresh_catalog(&store);
                    result
                };
                let status = match begin_result {
                    Ok(()) => FpAppStatus::Ok,
                    Err(StoreError::ActiveApp) => {
                        let app_id = {
                            let store = FPAPP_STORE.get().await.lock().await;
                            store
                                .installed(slot as usize)
                                .ok()
                                .flatten()
                                .map(|app| app.app_id)
                        };
                        if let Some(app_id) = app_id {
                            let instances = deactivate_fpapp(&mut layout, app_id).await;
                            let active_app_ids: Vec<u8, GLOBAL_CHANNELS> =
                                layout.iter().map(|(app_id, _, _, _)| app_id).collect();
                            let mut store = FPAPP_STORE.get().await.lock().await;
                            let result = store.begin_install(
                                slot as usize,
                                total_len as usize,
                                &active_app_ids,
                                now_ms(),
                            );
                            crate::fpapps::refresh_catalog(&store);
                            if result.is_ok() {
                                pending_fpapp_restore = Some(PendingFpAppRestore {
                                    slot,
                                    app_id,
                                    instances,
                                });
                            }
                            result.map(|_| FpAppStatus::Ok).unwrap_or_else(fpapp_status)
                        } else {
                            FpAppStatus::ActiveApp
                        }
                    }
                    Err(error) => fpapp_status(error),
                };
                proto.send_msg(ConfigMsgOut::FpAppResult(status)).await
            }
            ConfigMsgIn::WriteFpAppChunk { offset, len, data } => {
                let status = if len as usize > FPAPP_CHUNK_SIZE {
                    FpAppStatus::ChunkTooLarge
                } else {
                    let mut chunk = [0u8; FPAPP_CHUNK_SIZE];
                    for (index, block) in data.iter().enumerate() {
                        let start = index * FPAPP_CHUNK_BLOCK_SIZE;
                        chunk[start..start + FPAPP_CHUNK_BLOCK_SIZE].copy_from_slice(block);
                    }
                    let mut store = FPAPP_STORE.get().await.lock().await;
                    store
                        .write_chunk(offset as usize, &chunk[..len as usize], now_ms())
                        .map(|_| FpAppStatus::Ok)
                        .unwrap_or_else(fpapp_status)
                };
                proto.send_msg(ConfigMsgOut::FpAppResult(status)).await
            }
            ConfigMsgIn::CommitFpAppInstall => {
                let mut store = FPAPP_STORE.get().await.lock().await;
                let mut committed = None;
                let status = match store.staged_package() {
                    Ok(package) => match crate::fpapp_runtime::validate_runtime_package(&package) {
                        Ok(()) => match store.commit() {
                            Ok(installed) => {
                                crate::fpapps::clear_quarantine(installed.slot as usize).await;
                                crate::fpapps::refresh_catalog(&store);
                                // This unit now has runnable community code, so
                                // guard it without waiting for a reboot.
                                crate::watchdog::arm().await;
                                committed = Some((installed.slot, installed.app_id));
                                FpAppStatus::Ok
                            }
                            Err(error) => fpapp_status(error),
                        },
                        Err(crate::fpapp_runtime::RuntimePackageError::InstanceTooLarge) => {
                            FpAppStatus::RuntimeTooLarge
                        }
                        Err(crate::fpapp_runtime::RuntimePackageError::UnsupportedChannelCount) => {
                            FpAppStatus::UnsupportedChannelCount
                        }
                        Err(crate::fpapp_runtime::RuntimePackageError::InvalidPackage) => {
                            FpAppStatus::InvalidPackage
                        }
                    },
                    Err(error) => fpapp_status(error),
                };
                drop(store);
                // A replacement keeps the app in the layout. Anything else
                // (failed commit, different app ID) leaves the channels cleared.
                if let Some((slot, app_id)) = committed {
                    if let Some(restore) = pending_fpapp_restore.take() {
                        if restore.slot == slot && restore.app_id == app_id {
                            restore_fpapp(&mut layout, restore).await;
                        }
                    }
                }
                proto.send_msg(ConfigMsgOut::FpAppResult(status)).await
            }
            ConfigMsgIn::AbortFpAppInstall => {
                pending_fpapp_restore = None;
                let mut store = FPAPP_STORE.get().await.lock().await;
                let status = store
                    .abort()
                    .map(|_| FpAppStatus::Ok)
                    .unwrap_or_else(fpapp_status);
                proto.send_msg(ConfigMsgOut::FpAppResult(status)).await
            }
            ConfigMsgIn::RemoveFpApp { slot } => {
                pending_fpapp_restore = None;
                let active_app_ids: Vec<u8, GLOBAL_CHANNELS> =
                    layout.iter().map(|(app_id, _, _, _)| app_id).collect();
                let remove_result = {
                    let mut store = FPAPP_STORE.get().await.lock().await;
                    store.remove(slot as usize, &active_app_ids)
                };
                let status = match remove_result {
                    Ok(()) => {
                        crate::fpapps::clear_quarantine(slot as usize).await;
                        let store = FPAPP_STORE.get().await.lock().await;
                        crate::fpapps::refresh_catalog(&store);
                        FpAppStatus::Ok
                    }
                    Err(StoreError::ActiveApp) => {
                        let app_id = {
                            let store = FPAPP_STORE.get().await.lock().await;
                            store
                                .installed(slot as usize)
                                .ok()
                                .flatten()
                                .map(|app| app.app_id)
                        };
                        if let Some(app_id) = app_id {
                            deactivate_fpapp(&mut layout, app_id).await;
                            let active_app_ids: Vec<u8, GLOBAL_CHANNELS> =
                                layout.iter().map(|(app_id, _, _, _)| app_id).collect();
                            let mut store = FPAPP_STORE.get().await.lock().await;
                            match store.remove(slot as usize, &active_app_ids) {
                                Ok(()) => {
                                    crate::fpapps::clear_quarantine(slot as usize).await;
                                    crate::fpapps::refresh_catalog(&store);
                                    FpAppStatus::Ok
                                }
                                Err(error) => fpapp_status(error),
                            }
                        } else {
                            FpAppStatus::ActiveApp
                        }
                    }
                    Err(error) => fpapp_status(error),
                };
                proto.send_msg(ConfigMsgOut::FpAppResult(status)).await
            }
            ConfigMsgIn::ReadFpAppSection {
                slot,
                section,
                offset,
            } => send_fpapp_section(&mut proto, slot, section, offset).await,
        };
        if let Err(err) = res {
            defmt::warn!("Failed to send config response: {}", err);
        }
    }
}

/// Layout entries of an FPApp stopped for replacement, as
/// (start_channel, channels, layout_id), so the new build can take them over.
type FpAppInstances = Vec<(usize, usize, u8), GLOBAL_CHANNELS>;

struct PendingFpAppRestore {
    slot: u8,
    app_id: u8,
    instances: FpAppInstances,
}

/// Stop every running instance of one installed FPApp before its flash slot is
/// changed. The layout-manager acknowledgement is the safety seam: code is not
/// erased until the native tasks have exited and released their hardware.
/// Returns the layout entries it cleared.
async fn deactivate_fpapp(layout: &mut Layout, app_id: u8) -> FpAppInstances {
    let mut instances: FpAppInstances = Vec::new();
    let mut start_channels: Vec<usize, GLOBAL_CHANNELS> = Vec::new();
    for (active_app_id, start_channel, channels, layout_id) in layout.iter() {
        if active_app_id == app_id {
            let _ = start_channels.push(start_channel);
            let _ = instances.push((start_channel, channels, layout_id));
        }
    }
    if start_channels.is_empty() {
        return instances;
    }

    for &start_channel in start_channels.iter() {
        LAYOUT_EVICTION_REQ.signal(EvictionCmd::Evict(start_channel));
        let _ = with_timeout(Duration::from_millis(1000), LAYOUT_EVICTION_RES.wait()).await;
        layout.0[start_channel] = None;
    }

    // Keep the desired, persisted, and actually running layouts in agreement
    // before the package is invalidated by begin_install.
    store_layout(layout).await;
    LAYOUT_WATCH.sender().send(layout.clone());

    for start_channel in start_channels {
        LAYOUT_EVICTION_REQ.signal(EvictionCmd::Release(start_channel));
        let _ = with_timeout(Duration::from_millis(1000), LAYOUT_EVICTION_RES.wait()).await;
    }
    instances
}

/// Put a replaced FPApp back on the channels it was cleared from, keeping its
/// layout IDs so per-instance storage still lines up. An instance whose
/// channels another app has taken in the meantime, or that no longer fits at
/// the new build's width, stays out rather than displacing anything.
async fn restore_fpapp(layout: &mut Layout, restore: PendingFpAppRestore) {
    let Some(channels) = get_channels(restore.app_id) else {
        return;
    };
    let mut occupied = [false; GLOBAL_CHANNELS];
    for (_, start_channel, width, _) in layout.iter() {
        for taken in occupied.iter_mut().skip(start_channel).take(width) {
            *taken = true;
        }
    }
    let mut restored = false;
    for (start_channel, _, layout_id) in restore.instances {
        let end_channel = start_channel + channels;
        if end_channel > GLOBAL_CHANNELS || occupied[start_channel..end_channel].contains(&true) {
            continue;
        }
        occupied[start_channel..end_channel].fill(true);
        layout.0[start_channel] = Some((restore.app_id, channels, layout_id));
        restored = true;
    }
    if !restored {
        return;
    }
    layout.validate(get_channels);
    store_layout(layout).await;
    // If the FPApp pool was never paid for out of the task arena this boot,
    // spawning now could exhaust it. The persisted layout spawns it after the
    // next reboot instead.
    if !crate::apps::layout_exceeds_arena_budget(layout) {
        LAYOUT_WATCH.sender().send(layout.clone());
    }
}

fn fpapp_color(rgb: u32) -> Color {
    let target = (
        ((rgb >> 16) & 0xff) as i32,
        ((rgb >> 8) & 0xff) as i32,
        (rgb & 0xff) as i32,
    );
    [
        Color::White,
        Color::Yellow,
        Color::Orange,
        Color::Red,
        Color::Lime,
        Color::Green,
        Color::Cyan,
        Color::SkyBlue,
        Color::Blue,
        Color::Violet,
        Color::Pink,
        Color::PaleGreen,
        Color::Sand,
        Color::Rose,
        Color::Salmon,
        Color::LightBlue,
    ]
    .into_iter()
    .min_by_key(|color| {
        let value: smart_leds::RGB8 = (*color).into();
        let red = target.0 - value.r as i32;
        let green = target.1 - value.g as i32;
        let blue = target.2 - value.b as i32;
        red * red + green * green + blue * blue
    })
    .unwrap_or(Color::White)
}

fn fpapp_icon(icon: u8) -> AppIcon {
    match icon {
        1 => AppIcon::AdEnv,
        2 => AppIcon::Random,
        3 => AppIcon::Euclid,
        4 => AppIcon::Attenuate,
        5 => AppIcon::Die,
        6 => AppIcon::Quantize,
        7 => AppIcon::Sequence,
        8 => AppIcon::Note,
        9 => AppIcon::EnvFollower,
        10 => AppIcon::SoftRandom,
        11 => AppIcon::Sine,
        12 => AppIcon::NoteBox,
        13 => AppIcon::SequenceSquare,
        14 => AppIcon::NoteGrid,
        15 => AppIcon::KnobRound,
        16 => AppIcon::Stereo,
        17 => AppIcon::Sift,
        _ => AppIcon::Fader,
    }
}

fn fpapp_status(error: StoreError<embassy_rp::flash::Error>) -> FpAppStatus {
    match error {
        StoreError::InvalidSlot => FpAppStatus::InvalidSlot,
        StoreError::Busy => FpAppStatus::Busy,
        StoreError::NoInstall => FpAppStatus::NoInstall,
        StoreError::EmptyPackage => FpAppStatus::EmptyPackage,
        StoreError::PackageTooLarge => FpAppStatus::PackageTooLarge,
        StoreError::UnexpectedOffset { .. } => FpAppStatus::UnexpectedOffset,
        StoreError::ChunkTooLarge => FpAppStatus::ChunkTooLarge,
        StoreError::Incomplete => FpAppStatus::Incomplete,
        StoreError::ActiveApp => FpAppStatus::ActiveApp,
        StoreError::IncompatibleFirmware => FpAppStatus::IncompatibleFirmware,
        StoreError::DuplicateAppId => FpAppStatus::DuplicateAppId,
        StoreError::Package(_) => FpAppStatus::InvalidPackage,
        StoreError::Flash(_) | StoreError::RegionTooSmall => FpAppStatus::FlashError,
    }
}

async fn send_fpapp_slots(proto: &mut ConfigTransport<'_>) -> Result<(), ProtocolError> {
    let store = FPAPP_STORE.get().await.lock().await;
    proto
        .send_msg(ConfigMsgOut::BatchMsgStart(SLOT_COUNT))
        .await?;
    for slot in 0..SLOT_COUNT {
        match store.package(slot) {
            Ok(Some(package)) => {
                let manifest = package.manifest;
                proto
                    .send_msg(ConfigMsgOut::FpAppSlot {
                        slot: slot as u8,
                        app_id: manifest.app_id,
                        version_major: manifest.version.major,
                        version_minor: manifest.version.minor,
                        version_patch: manifest.version.patch,
                        channels: manifest.channels,
                        name: manifest.name,
                        description: manifest.description,
                        author: manifest.author,
                        has_manual: package.manual.is_some(),
                        has_setup: package.setup.is_some(),
                        has_settings: package.settings.is_some(),
                        signed: package.signing.is_some(),
                        quarantined: crate::fpapps::quarantined_slots() & (1 << slot) != 0,
                    })
                    .await?;
            }
            _ => {
                proto
                    .send_msg(ConfigMsgOut::FpAppSlotEmpty { slot: slot as u8 })
                    .await?;
            }
        }
    }
    proto.send_msg(ConfigMsgOut::BatchMsgEnd).await
}

async fn send_fpapp_section(
    proto: &mut ConfigTransport<'_>,
    slot: u8,
    section: FpAppSection,
    offset: u32,
) -> Result<(), ProtocolError> {
    let store = FPAPP_STORE.get().await.lock().await;
    let Ok(Some(package)) = store.package(slot as usize) else {
        return proto
            .send_msg(ConfigMsgOut::FpAppResult(FpAppStatus::InvalidSlot))
            .await;
    };
    let contents = match section {
        FpAppSection::Manual => package.manual.map(str::as_bytes),
        FpAppSection::Setup => package.setup.map(str::as_bytes),
        FpAppSection::Settings => package.settings.map(str::as_bytes),
    };
    let Some(contents) = contents else {
        return proto
            .send_msg(ConfigMsgOut::FpAppResult(FpAppStatus::InvalidPackage))
            .await;
    };
    let offset = offset as usize;
    if offset > contents.len() {
        return proto
            .send_msg(ConfigMsgOut::FpAppResult(FpAppStatus::UnexpectedOffset))
            .await;
    }
    let len = (contents.len() - offset).min(FPAPP_CHUNK_SIZE);
    let mut flat = [0u8; FPAPP_CHUNK_SIZE];
    flat[..len].copy_from_slice(&contents[offset..offset + len]);
    let mut data = [[0u8; FPAPP_CHUNK_BLOCK_SIZE]; FPAPP_CHUNK_BLOCKS];
    for (index, block) in data.iter_mut().enumerate() {
        let start = index * FPAPP_CHUNK_BLOCK_SIZE;
        block.copy_from_slice(&flat[start..start + FPAPP_CHUNK_BLOCK_SIZE]);
    }
    proto
        .send_msg(ConfigMsgOut::FpAppSectionChunk {
            slot,
            section,
            offset: offset as u32,
            total_len: contents.len() as u32,
            len: len as u16,
            data,
        })
        .await
}

/// Config protocol transport: reads reassembled SysEx frame bodies from
/// CONFIG_RX_CHANNEL and writes responses as cable-1 SysEx over the shared
/// USB-MIDI sender. Wire format: see libfp::sysex.
struct ConfigTransport<'a> {
    usb_tx: &'a SharedUsbSender<'a>,
    plain_buf: [u8; MAX_PLAIN_SIZE],
    frame_buf: [u8; MAX_SYSEX_FRAME],
}

/// (app_id, start_channel, channels, layout_id) of an app temporarily evicted
/// from its jack for V/Oct calibration.
type EvictedApp = (u8, usize, usize, u8);

/// Find the app (if any) currently occupying `jack`.
fn find_jack_owner(layout: &Layout, jack: u8) -> Option<EvictedApp> {
    let jack = jack as usize;
    layout.iter().find(|&(_, start_channel, channels, _)| {
        jack >= start_channel && jack < start_channel + channels
    })
}

/// If `jack` is occupied by a running app, temporarily evict it (a scoped,
/// non-persisting despawn that doesn't touch the persisted layout) and return
/// its identity so it can be restored with `restore_jack_owner` once
/// calibration is done. Returns `None` (no-op) if the jack is unassigned.
async fn evict_jack_owner(layout: &Layout, jack: u8) -> Option<EvictedApp> {
    let owner = find_jack_owner(layout, jack)?;
    let (_, start_channel, _, _) = owner;
    LAYOUT_EVICTION_REQ.signal(EvictionCmd::Evict(start_channel));
    let _ = with_timeout(Duration::from_millis(1000), LAYOUT_EVICTION_RES.wait()).await;
    Some(owner)
}

/// Respawn a previously-evicted app back onto its original channel(s).
async fn restore_jack_owner(evicted: EvictedApp) {
    let (app_id, start_channel, channels, layout_id) = evicted;
    LAYOUT_EVICTION_REQ.signal(EvictionCmd::Restore(
        start_channel,
        app_id,
        channels,
        layout_id,
    ));
    let _ = with_timeout(Duration::from_millis(1000), LAYOUT_EVICTION_RES.wait()).await;
}

/// Set the output jack to 0-10V DAC mode, write `dac_counts`, signal the
/// clock task to measure frequency on the chosen AUX pin, wait for the result,
/// then release the jack (Mode1 high-Z). If an app is running on `output_jack`,
/// it is temporarily evicted and respawned afterward so calibration never
/// leaves it stranded in high-Z. Shares `pending_eviction` with
/// `handle_set_voct_output`/`handle_release_voct_output` (rather than
/// tracking its own eviction locally) so the two flows can never disagree
/// about whether a jack is currently evicted.
async fn handle_measure_voct(
    proto: &mut ConfigTransport<'_>,
    layout: &Layout,
    pending_eviction: &mut Option<(u8, EvictedApp)>,
    output_jack: u8,
    aux_input: u8,
    dac_counts: u16,
) -> Result<(), ProtocolError> {
    let aux_idx = aux_input as usize;
    if aux_idx > 2 || output_jack as usize >= 16 {
        return proto.send_msg(ConfigMsgOut::VoOctCalError).await;
    }

    let port = match Port::try_from(output_jack as usize) {
        Ok(p) => p,
        Err(_) => {
            return proto.send_msg(ConfigMsgOut::VoOctCalError).await;
        }
    };

    // This handler always fully resolves its own eviction before returning,
    // so start from a clean slate: settle any eviction left pending by the
    // manual flow first (this handler doesn't reuse it, since it always
    // restores at the end regardless).
    if let Some((_, evicted)) = pending_eviction.take() {
        restore_jack_owner(evicted).await;
    }
    let evicted = evict_jack_owner(layout, output_jack).await;

    // If the AUX jack is configured as ClockOut or ResetOut its MAX11300 port
    // (17 + aux_idx) is in Mode3 (GPO) and will drive the jack voltage, which
    // would corrupt frequency measurements. Force it to Mode0 (high-Z) for the
    // duration of the measurement, then restore it afterwards.
    let aux_port = Port::try_from(17 + aux_idx).unwrap();
    let aux_was_active = matches!(
        get_global_config().aux[aux_idx],
        AuxJackMode::ClockOut(_) | AuxJackMode::ResetOut
    );
    if aux_was_active {
        MAX_CHANNEL
            .send(MaxCmd::ConfigurePort {
                port: aux_port,
                mode: Mode::Mode0(ConfigMode0),
                gpo_level: None,
            })
            .await;
    }

    // Configure the output jack to 0-10V DAC mode.
    MAX_CHANNEL
        .send(MaxCmd::ConfigurePort {
            port,
            mode: Mode::Mode5(ConfigMode5(DACRANGE::Rg0_10v)),
            gpo_level: None,
        })
        .await;

    // Keep re-writing dac_counts every 5 ms as a defensive guard (in case
    // eviction above was a no-op, e.g. a future caller skips it). After
    // 300 ms the VCO has settled; we then trigger the frequency measurement
    // and wait for the result. The drive loop is cancelled automatically
    // when select() returns (never() branch wins as soon as
    // drive_and_measure completes).
    let drive_and_measure = async {
        MAX_VALUES_DAC[output_jack as usize].store(dac_counts, Ordering::Relaxed);
        embassy_time::Timer::after_millis(300).await;
        // Clear any stale result a previous, timed-out measurement might
        // still be holding, so it can't be mistaken for this request's answer.
        VOCT_MEASURE_RES.reset();
        VOCT_MEASURE_REQ[aux_idx].signal(());
        with_timeout(Duration::from_secs(30), VOCT_MEASURE_RES.wait()).await
    };
    let keep_driving = async {
        loop {
            MAX_VALUES_DAC[output_jack as usize].store(dac_counts, Ordering::Relaxed);
            embassy_time::Timer::after_millis(5).await;
        }
    };

    let freq_res = match select(keep_driving, drive_and_measure).await {
        Either::Second(r) => r,
        Either::First(_) => unreachable!(),
    };

    let res = match freq_res {
        Ok(Ok(freq_hz)) => {
            proto
                .send_msg(ConfigMsgOut::VoOctFrequency { freq_hz })
                .await
        }
        _ => proto.send_msg(ConfigMsgOut::VoOctCalError).await,
    };

    // Release the output jack to high-Z (Mode 0) so apps can reclaim it.
    MAX_CHANNEL
        .send(MaxCmd::ConfigurePort {
            port,
            mode: Mode::Mode0(ConfigMode0),
            gpo_level: None,
        })
        .await;

    // Restore the AUX port to GPO mode if it was active before measurement.
    if aux_was_active {
        MAX_CHANNEL
            .send(MaxCmd::ConfigurePort {
                port: aux_port,
                mode: Mode::Mode3(ConfigMode3),
                gpo_level: Some(2048),
            })
            .await;
    }

    if let Some(evicted) = evicted {
        restore_jack_owner(evicted).await;
    }
    // Always fully resolved by now, regardless of what pending_eviction held
    // on entry.
    *pending_eviction = None;

    res
}

/// Set `output_jack` to 0-10V DAC mode and write `dac_counts`, then hold it
/// there for the caller to measure manually (e.g. with an external frequency
/// counter). If an app is running on `output_jack`, it is temporarily
/// evicted; `pending_eviction` remembers it (jack, evicted app) across the
/// paired `ReleaseVoOctOutput` call, since the caller measures externally
/// with an arbitrary delay in between. Only one eviction is tracked at a
/// time, matching the configurator's manual flow (which only ever targets
/// one jack per session) — if a different jack is already pending, it is
/// restored first.
async fn handle_set_voct_output(
    proto: &mut ConfigTransport<'_>,
    layout: &Layout,
    pending_eviction: &mut Option<(u8, EvictedApp)>,
    output_jack: u8,
    dac_counts: u16,
) -> Result<(), ProtocolError> {
    let port = match Port::try_from(output_jack as usize) {
        Ok(p) if (output_jack as usize) < 16 => p,
        _ => {
            return proto.send_msg(ConfigMsgOut::VoOctOutputSet).await;
        }
    };

    if let Some((jack, evicted)) = pending_eviction.take() {
        if jack == output_jack {
            *pending_eviction = Some((jack, evicted));
        } else {
            restore_jack_owner(evicted).await;
        }
    }
    if pending_eviction.is_none() {
        if let Some(evicted) = evict_jack_owner(layout, output_jack).await {
            *pending_eviction = Some((output_jack, evicted));
        }
    }

    MAX_CHANNEL
        .send(MaxCmd::ConfigurePort {
            port,
            mode: Mode::Mode5(ConfigMode5(DACRANGE::Rg0_10v)),
            gpo_level: None,
        })
        .await;
    MAX_VALUES_DAC[output_jack as usize].store(dac_counts, Ordering::Relaxed);

    proto.send_msg(ConfigMsgOut::VoOctOutputSet).await
}

/// Release `output_jack` back to high-Z (Mode 0) so apps can reclaim it,
/// restoring whatever app `handle_set_voct_output` evicted for this jack.
async fn handle_release_voct_output(
    proto: &mut ConfigTransport<'_>,
    pending_eviction: &mut Option<(u8, EvictedApp)>,
    output_jack: u8,
) -> Result<(), ProtocolError> {
    if let Ok(port) = Port::try_from(output_jack as usize) {
        if (output_jack as usize) < 16 {
            MAX_CHANNEL
                .send(MaxCmd::ConfigurePort {
                    port,
                    mode: Mode::Mode0(ConfigMode0),
                    gpo_level: None,
                })
                .await;
        }
    }

    if let Some((jack, evicted)) = pending_eviction.take() {
        if jack == output_jack {
            restore_jack_owner(evicted).await;
        } else {
            *pending_eviction = Some((jack, evicted));
        }
    }

    proto.send_msg(ConfigMsgOut::VoOctOutputSet).await
}

impl<'a> ConfigTransport<'a> {
    fn new(usb_tx: &'a SharedUsbSender<'a>) -> Self {
        ConfigTransport {
            usb_tx,
            plain_buf: [0; MAX_PLAIN_SIZE],
            frame_buf: [0; MAX_SYSEX_FRAME],
        }
    }

    async fn read_msg(&mut self) -> Result<ConfigMsgIn, ProtocolError> {
        let frame = CONFIG_RX_CHANNEL.receive().await;
        let packed = frame
            .strip_prefix(&SYSEX_HEADER[..])
            .ok_or(ProtocolError::CorruptedMessage)?;
        let plain_len =
            unpack_7bit(packed, &mut self.plain_buf).map_err(|_| ProtocolError::DecodingError)?;
        if plain_len < 2 {
            return Err(ProtocolError::CorruptedMessage);
        }
        let payload_len = ((self.plain_buf[0] as usize) << 8) | self.plain_buf[1] as usize;
        if payload_len != plain_len - 2 {
            return Err(ProtocolError::CorruptedMessage);
        }
        from_bytes(&self.plain_buf[2..plain_len]).map_err(|_| ProtocolError::DecodingError)
    }

    async fn send_msg(&mut self, msg: ConfigMsgOut<'_>) -> Result<(), ProtocolError> {
        let payload_len = to_slice(&msg, &mut self.plain_buf[2..])
            .map_err(|_| ProtocolError::EncodingError)?
            .len();
        self.plain_buf[0] = ((payload_len >> 8) & 0xFF) as u8;
        self.plain_buf[1] = (payload_len & 0xFF) as u8;
        let plain_len = payload_len + 2;

        self.frame_buf[0] = SYSEX_START;
        self.frame_buf[1..1 + SYSEX_HEADER.len()].copy_from_slice(&SYSEX_HEADER);
        let packed_len = pack_7bit(
            &self.plain_buf[..plain_len],
            &mut self.frame_buf[1 + SYSEX_HEADER.len()..MAX_SYSEX_FRAME - 1],
        )
        .map_err(|_| ProtocolError::BufferTooSmall)?;
        let frame_len = 1 + SYSEX_HEADER.len() + packed_len + 1;
        self.frame_buf[frame_len - 1] = SYSEX_EOX;

        // Packetize into cable-1 USB-MIDI event packets, flushed per 64-byte
        // USB packet. The sender mutex is released between USB packets so
        // performance MIDI (cable 0) interleaves during long transfers.
        let mut usb_packet = [0u8; USB_MAX_PACKET_SIZE as usize];
        let mut usb_len = 0;
        let total_chunks = frame_len.div_ceil(3);
        let mut last_write_len = 0;
        for (i, chunk) in self.frame_buf[..frame_len].chunks(3).enumerate() {
            let last = i + 1 == total_chunks;
            let cin: u8 = if last {
                // SysEx ends with following 1/2/3 bytes
                match chunk.len() {
                    1 => 0x5,
                    2 => 0x6,
                    _ => 0x7,
                }
            } else {
                // SysEx starts or continues
                0x4
            };
            usb_packet[usb_len] = (CONFIG_CABLE << 4) | cin;
            usb_packet[usb_len + 1..usb_len + 4].fill(0);
            usb_packet[usb_len + 1..usb_len + 1 + chunk.len()].copy_from_slice(chunk);
            usb_len += 4;
            if usb_len == usb_packet.len() || last {
                write_usb_packet(self.usb_tx, &usb_packet[..usb_len]).await?;
                last_write_len = usb_len;
                usb_len = 0;
            }
        }
        if last_write_len == usb_packet.len() {
            // Terminate the bulk transfer with a ZLP after a full-size packet
            write_usb_packet(self.usb_tx, &[]).await?;
        }

        Ok(())
    }
}

async fn write_usb_packet(usb_tx: &SharedUsbSender<'_>, data: &[u8]) -> Result<(), ProtocolError> {
    if !crate::tasks::transport::USB_CONNECTED.load(Ordering::Relaxed) {
        return Err(ProtocolError::NotConnected);
    }
    let mut tx = usb_tx.lock().await;
    with_timeout(
        Duration::from_millis(CONFIG_WRITE_TIMEOUT_MS),
        tx.write_packet(data),
    )
    .await
    .map_err(|_| ProtocolError::Timeout)?
    .map_err(|_| ProtocolError::TransmissionError)
}
