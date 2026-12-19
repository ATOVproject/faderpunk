use core::{cell::RefCell, ops::Range};

use embassy_futures::select::{select, Either};
use embassy_sync::{blocking_mutex::raw::NoopRawMutex, signal::Signal};
use embassy_time::Timer;
use heapless::Vec;
use minicbor::{Decode, Encode};
use postcard::{from_bytes, to_slice};
use serde::{de::Error as DeError, Deserialize, Deserializer, Serialize, Serializer};

use libfp::{
    scene_globals::SceneGlobals,
    types::{CalibFile, MaxCalibration, MaxCalibrationV1},
    AuxJackMode, ClockConfig, ClockSrc, GlobalConfig, I2cMode, Layout, MidiConfig, QuantizerConfig,
    ResetSrc, TakeoverMode, Value, APP_MAX_PARAMS, CALIB_FILE_MAGIC, GLOBAL_CHANNELS,
};

use crate::{
    apps::get_channels,
    state::RuntimeState,
    tasks::{
        configure::{mark_params_dirty, AppParamCmd, APP_PARAM_CHANNEL, APP_PARAM_SIGNALS},
        fram::{erase_with, read_data, write_with},
    },
};

const GLOBAL_CONFIG_RANGE: Range<u32> = 0..320;
const RUNTIME_STATE_RANGE: Range<u32> = GLOBAL_CONFIG_RANGE.end..384;
const LAYOUT_RANGE: Range<u32> = RUNTIME_STATE_RANGE.end..512;
const CALIBRATION_RANGE: Range<u32> = LAYOUT_RANGE.end..1024;
const APP_STORAGE_RANGE: Range<u32> = CALIBRATION_RANGE.end..122_880;
/// Per-scene global snapshots (`libfp::scene_globals`): one `SCENE_GLOBALS_STRIDE`
/// slot per scene, carved from the unused tail of the app-storage range (apps
/// only use `layout_id * 17 * 400` bytes, which ends well before this).
const SCENE_GLOBALS_STRIDE: u32 = 16;
const SCENE_GLOBALS_RANGE: Range<u32> =
    (APP_STORAGE_RANGE.end - SCENES_PER_APP * SCENE_GLOBALS_STRIDE)..APP_STORAGE_RANGE.end;
const APP_PARAM_RANGE: Range<u32> = APP_STORAGE_RANGE.end..SCHEMA_HEADER_RANGE.start;
/// Reserved region at the very end of FRAM holding `SchemaHeader`. Everything
/// before it is data laid out by the firmware version that wrote it; this
/// header is what tells us whether that layout matches the running firmware.
const SCHEMA_HEADER_RANGE: Range<u32> = 131_056..131_072;

const APP_STORAGE_MAX_BYTES: u32 = 400;
const APP_PARAMS_MAX_BYTES: u32 = 128;
pub const SCENES_PER_APP: u32 = 16;

// The scene-globals slots must not overlap any app's storage block.
const _: () = assert!(
    APP_STORAGE_RANGE.start + GLOBAL_CHANNELS as u32 * (SCENES_PER_APP + 1) * APP_STORAGE_MAX_BYTES
        <= SCENE_GLOBALS_RANGE.start
);
const _: () = assert!(
    libfp::scene_globals::RECORD_BYTES as u32 + 3 <= SCENE_GLOBALS_STRIDE,
    "scene-globals record plus FRAM header must fit in one stride"
);

/// Magic bytes identifying a valid `SchemaHeader` (FaderPunk Schema Version).
const SCHEMA_MAGIC: [u8; 4] = *b"FPSV";

/// Version of the on-FRAM data layout. Bump this whenever a serialized struct
/// stored in FRAM changes in a way that isn't backwards compatible under
/// postcard. The migration logic in `migrate_legacy_global_config` runs once
/// per device when the stored version is older than this.
const SCHEMA_VERSION: u8 = 1;

#[derive(Serialize, Deserialize)]
struct SchemaHeader {
    magic: [u8; 4],
    version: u8,
}

/// v0 layout = anything older than `SCHEMA_VERSION = 1` (i.e. v1.8.2 and the
/// pre-fix v1.9 betas, which never wrote a header).
const SCHEMA_VERSION_V0: u8 = 0;

/// On-FRAM layout of `ClockConfig` as it existed before v1.9 added
/// `swing_amount`. Used by both `GlobalConfigV0` (v1.8.x) and
/// `GlobalConfigV170` (v1.7.0) to deserialize their stored `clock` field
/// without the byte shift that would otherwise corrupt every field after
/// `internal_bpm`.
#[derive(Deserialize)]
struct ClockConfigV0 {
    clock_src: ClockSrc,
    ext_ppqn: u8,
    reset_src: ResetSrc,
    internal_bpm: f32,
}

/// `GlobalConfig` as written by v1.8.x: same as v1.7.0 plus `takeover_mode`,
/// still missing `ClockConfig::swing_amount` (added in v1.9).
#[derive(Deserialize)]
struct GlobalConfigV0 {
    aux: [AuxJackMode; 3],
    clock: ClockConfigV0,
    i2c_mode: I2cMode,
    led_brightness: u8,
    midi: MidiConfig,
    quantizer: QuantizerConfig,
    takeover_mode: TakeoverMode,
}

impl From<GlobalConfigV0> for GlobalConfig {
    fn from(old: GlobalConfigV0) -> Self {
        Self {
            aux: old.aux,
            clock: ClockConfig {
                clock_src: old.clock.clock_src,
                ext_ppqn: old.clock.ext_ppqn,
                reset_src: old.clock.reset_src,
                internal_bpm: old.clock.internal_bpm,
                swing_amount: 0,
            },
            i2c_mode: old.i2c_mode,
            led_brightness: old.led_brightness,
            midi: old.midi,
            quantizer: old.quantizer,
            takeover_mode: old.takeover_mode,
            custom_voct_curves: Default::default(),
            scene_scale: false,
            scene_clock: false,
        }
    }
}

/// `GlobalConfig` as written by v1.7.0: missing both `takeover_mode` (added in
/// v1.8.0) and `ClockConfig::swing_amount` (added in v1.9). Both fields fall
/// back to their `Default::default()` on migration.
#[derive(Deserialize)]
struct GlobalConfigV170 {
    aux: [AuxJackMode; 3],
    clock: ClockConfigV0,
    i2c_mode: I2cMode,
    led_brightness: u8,
    midi: MidiConfig,
    quantizer: QuantizerConfig,
}

impl From<GlobalConfigV170> for GlobalConfig {
    fn from(old: GlobalConfigV170) -> Self {
        Self {
            aux: old.aux,
            clock: ClockConfig {
                clock_src: old.clock.clock_src,
                ext_ppqn: old.clock.ext_ppqn,
                reset_src: old.clock.reset_src,
                internal_bpm: old.clock.internal_bpm,
                swing_amount: 0,
            },
            i2c_mode: old.i2c_mode,
            led_brightness: old.led_brightness,
            midi: old.midi,
            quantizer: old.quantizer,
            takeover_mode: TakeoverMode::Pickup,
            custom_voct_curves: Default::default(),
            scene_scale: false,
            scene_clock: false,
        }
    }
}

/// `minicbor::encode::Write` impl that tracks bytes written into a borrowed
/// slice. We avoid `minicbor::len`/`CborLen` so we don't have to derive a
/// third trait on every persisted type — `minicbor::encode` only requires
/// `Encode`, and a counting writer recovers the encoded length for free.
struct SliceWriter<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl minicbor::encode::Write for SliceWriter<'_> {
    type Error = ();

    fn write_all(&mut self, data: &[u8]) -> Result<(), Self::Error> {
        let end = self.pos.checked_add(data.len()).ok_or(())?;
        if end > self.buf.len() {
            return Err(());
        }
        self.buf[self.pos..end].copy_from_slice(data);
        self.pos = end;
        Ok(())
    }
}

/// Encodes `value` as CBOR into `buf` and returns the byte length. Errors are
/// mapped to `postcard::Error` so the result threads back through
/// `write_with`'s closure type without a custom error enum.
fn cbor_encode<T: Encode<()>>(value: &T, buf: &mut [u8]) -> Result<usize, postcard::Error> {
    let mut writer = SliceWriter { buf, pos: 0 };
    minicbor::encode(value, &mut writer).map_err(|_| postcard::Error::SerializeBufferFull)?;
    Ok(writer.pos)
}

fn cbor_decode<'b, T: Decode<'b, ()>>(bytes: &'b [u8]) -> Option<T> {
    minicbor::decode(bytes).ok()
}

pub async fn store_global_config(config: &GlobalConfig) {
    let res = write_with(GLOBAL_CONFIG_RANGE.start, |buf| cbor_encode(config, buf)).await;

    if res.is_err() {
        defmt::error!("Could not save GlobalConfig");
    }
}

pub async fn load_global_config() -> GlobalConfig {
    if let Ok(guard) = read_data(GLOBAL_CONFIG_RANGE.start).await {
        let data = guard.data();
        if !data.is_empty() {
            if let Some(mut config) = cbor_decode::<GlobalConfig>(data) {
                config.validate();
                return config;
            }
        }
    }
    GlobalConfig::new()
}

pub async fn store_scene_globals(scene: u8, snapshot: &SceneGlobals) {
    if scene as u32 >= SCENES_PER_APP {
        return;
    }
    let address = SCENE_GLOBALS_RANGE.start + scene as u32 * SCENE_GLOBALS_STRIDE;
    let bytes = snapshot.to_bytes();
    let res = write_with(address, |buf| {
        buf[..bytes.len()].copy_from_slice(&bytes);
        Ok(bytes.len())
    })
    .await;

    if res.is_err() {
        defmt::error!("Could not save scene globals");
    }
}

/// `None` when the scene never saved a snapshot (or the record is unreadable).
pub async fn load_scene_globals(scene: u8) -> Option<SceneGlobals> {
    if scene as u32 >= SCENES_PER_APP {
        return None;
    }
    let address = SCENE_GLOBALS_RANGE.start + scene as u32 * SCENE_GLOBALS_STRIDE;
    let guard = read_data(address).await.ok()?;
    SceneGlobals::from_bytes(guard.data())
}

pub async fn store_runtime_state(state: &RuntimeState) {
    let res = write_with(RUNTIME_STATE_RANGE.start, |buf| cbor_encode(state, buf)).await;

    if res.is_err() {
        defmt::error!("Could not save runtime state");
    }
}

pub async fn load_runtime_state() -> RuntimeState {
    if let Ok(guard) = read_data(RUNTIME_STATE_RANGE.start).await {
        let data = guard.data();
        if !data.is_empty() {
            if let Some(state) = cbor_decode::<RuntimeState>(data) {
                return state;
            }
        }
    }
    RuntimeState::default()
}

pub async fn store_layout(layout: &Layout) {
    let res = write_with(LAYOUT_RANGE.start, |buf| cbor_encode(layout, buf)).await;

    if res.is_err() {
        defmt::error!("Could not save Layout");
    }
}

pub async fn load_layout() -> Layout {
    if let Ok(guard) = read_data(LAYOUT_RANGE.start).await {
        let data = guard.data();
        if !data.is_empty() {
            if let Some(mut layout) = cbor_decode::<Layout>(data) {
                drop(guard);
                // Validate the layout after loading it from fram
                if layout.validate(get_channels) {
                    // If the layout changed after validation, store the validated one
                    store_layout(&layout).await;
                }
                return layout;
            }
        }
    }
    // Fallback layout. We store it directly to start fresh
    let layout = Layout::default();
    store_layout(&layout).await;
    layout
}

pub async fn store_calibration_data(data: &MaxCalibration) {
    let file_to_save = CalibFile::new(*data);

    let res = write_with(CALIBRATION_RANGE.start, |buf| {
        Ok(to_slice(&file_to_save, &mut *buf)?.len())
    })
    .await;

    if res.is_err() {
        defmt::error!("Could not save MaxCalibration");
    }
}

pub async fn load_calibration_data() -> Option<MaxCalibration> {
    if let Ok(guard) = read_data(CALIBRATION_RANGE.start).await {
        let data = guard.data();
        if data.len() < 4 {
            // Not enough data to be anything
            return None;
        }

        if data[0..4] == CALIB_FILE_MAGIC {
            if let Ok(file) = from_bytes::<CalibFile>(data) {
                if file.version == 2 {
                    return Some(file.data);
                } else {
                    defmt::warn!("Unsupported calibration file version: {}", file.version);
                    return None;
                }
            }
        } else if let Ok(old_data) = from_bytes::<MaxCalibrationV1>(data) {
            defmt::info!("Old V1 calibration data found, converting to new format.");
            let new_data = MaxCalibration::from(old_data);
            // Re-save the data in the new V2 format for next time
            store_calibration_data(&new_data).await;
            return Some(new_data);
        }

        defmt::warn!("Failed to deserialize calibration data as any known format.");
    }
    None
}

async fn erase_range(range: Range<u32>) {
    // Prevent erasing the calibration range
    if range.start < CALIBRATION_RANGE.end && range.end > CALIBRATION_RANGE.start {
        defmt::error!(
            "CRITICAL: Attempted to erase Protected Calibration Range ({:?}) with request ({:?})",
            CALIBRATION_RANGE,
            range
        );
        return;
    }

    let mut addr = range.start;
    // Limit the chunk size to 64 bytes to prevent I2C bus congestion/timeouts
    const ERASE_CHUNK_SIZE: usize = 64;

    while addr < range.end {
        let mut bytes_written = 0;
        let res = erase_with(addr, |buf| {
            let remaining_bytes = range.end - addr;
            // Use the smaller of: remaining bytes, available buffer, or our safety limit
            let chunk_size = (remaining_bytes as usize)
                .min(buf.len())
                .min(ERASE_CHUNK_SIZE);

            let write_buf = &mut buf[..chunk_size];
            write_buf.fill(0);
            bytes_written = chunk_size;

            Ok(chunk_size)
        })
        .await;

        if res.is_err() {
            defmt::error!("Could not erase range starting at {}", addr);
            return;
        }

        if bytes_written == 0 {
            // Avoid infinite loop if write_with provides a zero-length buffer
            defmt::error!("Erase stalled: 0 bytes written at address {}", addr);
            return;
        }
        addr += bytes_written as u32;

        // FRAM writes are instant, just give the bus a tiny breather.
        Timer::after_micros(100).await;
    }
}

async fn write_schema_header(version: u8) {
    let header = SchemaHeader {
        magic: SCHEMA_MAGIC,
        version,
    };
    let res = write_with(SCHEMA_HEADER_RANGE.start, |buf| {
        Ok(to_slice(&header, &mut *buf)?.len())
    })
    .await;

    if res.is_err() {
        defmt::error!("Could not save FRAM schema header");
    }
}

/// Returns the schema version recorded in FRAM, or `SCHEMA_VERSION_V0` if no
/// valid header is present. A missing/garbled header means the stored data was
/// written by a firmware predating the schema-version mechanism (v1.8.2 or the
/// pre-fix v1.9 betas).
async fn read_schema_version() -> u8 {
    let Ok(guard) = read_data(SCHEMA_HEADER_RANGE.start).await else {
        return SCHEMA_VERSION_V0;
    };
    let Ok(header) = from_bytes::<SchemaHeader>(guard.data()) else {
        return SCHEMA_VERSION_V0;
    };
    if header.magic != SCHEMA_MAGIC {
        return SCHEMA_VERSION_V0;
    }
    header.version
}

/// One-shot migration for `GlobalConfig` written by v1.7.0 / v1.8.x / pre-fix
/// v1.9 betas. All three are postcard, differing by trailing fields:
///
/// - v1.7.0 → no `takeover_mode`, no `swing_amount` (2 bytes shorter).
/// - v1.8.x → has `takeover_mode`, no `swing_amount` (1 byte shorter).
/// - pre-fix v1.9 → matches the current shape.
///
/// Fallback order matters: postcard's `from_bytes` does not check for trailing
/// bytes, so the largest layout must be tried first. We try current → V0 →
/// V170; if V170 ran first it would falsely accept v1.8.x data (silently
/// dropping `takeover_mode`).
///
/// On any failure the stored bytes are left alone, so a partially-migrated
/// state (cbor data, no header) self-heals on the next boot: postcard decode
/// of cbor bytes fails on the first byte, this is a no-op, and the schema
/// header eventually gets written.
async fn migrate_legacy_global_config() {
    let Ok(guard) = read_data(GLOBAL_CONFIG_RANGE.start).await else {
        return;
    };
    let data = guard.data();
    let migrated: Option<GlobalConfig> = from_bytes::<GlobalConfig>(data)
        .ok()
        .or_else(|| {
            from_bytes::<GlobalConfigV0>(data)
                .ok()
                .map(GlobalConfig::from)
        })
        .or_else(|| {
            from_bytes::<GlobalConfigV170>(data)
                .ok()
                .map(GlobalConfig::from)
        });
    let Some(mut config) = migrated else {
        return;
    };
    drop(guard);
    config.validate();
    store_global_config(&config).await;
    defmt::info!("Migrated GlobalConfig: postcard → CBOR");
}

/// One-shot re-encode of `Layout` from postcard to CBOR. The struct shape
/// didn't change between v1.8.2 and v1.9, so the same `Layout` type
/// deserializes both — we just need to rewrite it in the new on-FRAM format.
async fn migrate_legacy_layout() {
    let Ok(guard) = read_data(LAYOUT_RANGE.start).await else {
        return;
    };
    let Ok(mut layout) = from_bytes::<Layout>(guard.data()) else {
        return;
    };
    drop(guard);
    layout.validate(get_channels);
    store_layout(&layout).await;
    defmt::info!("Migrated Layout: postcard → CBOR");
}

/// One-shot re-encode of `RuntimeState` from postcard to CBOR.
async fn migrate_legacy_runtime_state() {
    let Ok(guard) = read_data(RUNTIME_STATE_RANGE.start).await else {
        return;
    };
    let Ok(state) = from_bytes::<RuntimeState>(guard.data()) else {
        return;
    };
    drop(guard);
    store_runtime_state(&state).await;
    defmt::info!("Migrated RuntimeState: postcard → CBOR");
}

/// Runs FRAM migrations needed to bring stored data forward to
/// `SCHEMA_VERSION`. Migrations are non-destructive: each step reads the old
/// format, rewrites in the current format, and is a no-op if the stored bytes
/// don't match the legacy shape. Calibration and per-app storage are left
/// alone — apps already fall back to defaults gracefully on bad data.
///
/// On a fresh device (no header, no stored data) this is effectively a no-op
/// apart from writing the header.
pub async fn migrate_fram() {
    let version = read_schema_version().await;
    if version >= SCHEMA_VERSION {
        return;
    }

    if version < 1 {
        // v0 → v1: switch top-level types from postcard to CBOR. Lifts
        // GlobalConfig (which also gained ClockConfig::swing_amount, hence the
        // legacy v0 type), Layout, and RuntimeState in place.
        migrate_legacy_global_config().await;
        migrate_legacy_layout().await;
        migrate_legacy_runtime_state().await;
    }

    write_schema_header(SCHEMA_VERSION).await;
}

/// Erases all data from FRAM except for the calibration data and reboots.
pub async fn factory_reset() {
    erase_range(GLOBAL_CONFIG_RANGE).await;
    erase_range(RUNTIME_STATE_RANGE).await;
    erase_range(LAYOUT_RANGE).await;
    erase_range(APP_STORAGE_RANGE).await;
    erase_range(APP_PARAM_RANGE).await;
    erase_range(SCHEMA_HEADER_RANGE).await;
    write_schema_header(SCHEMA_VERSION).await;
    // After the FRAM wipe, so the quarantine bits this clears are already gone.
    // Without this the two-button recovery leaves a misbehaving community app
    // resident in flash, and the only way to remove it is a working
    // configurator — which is exactly what the user may not have.
    crate::fpapps::erase_all_slots().await;
    // Wait a bit
    Timer::after_millis(100).await;
    // Then restart the unit
    cortex_m::peripheral::SCB::sys_reset();
}

#[derive(Clone, Copy)]
pub struct Arr<T: Sized + Copy + Default, const N: usize>([T; N]);

impl<T: Sized + Copy + Default, const N: usize> Default for Arr<T, N> {
    fn default() -> Self {
        Self([T::default(); N])
    }
}

impl<T: Sized + Copy + Default, const N: usize> Arr<T, N> {
    pub fn new(initial: [T; N]) -> Self {
        Self(initial)
    }

    #[inline(always)]
    #[allow(dead_code)]
    pub fn at(&self, idx: usize) -> T {
        self.0[idx]
    }

    #[inline(always)]
    #[allow(dead_code)]
    pub fn set_at(&mut self, idx: usize, value: T) {
        self.0[idx] = value;
    }

    #[inline(always)]
    pub fn get(&self) -> [T; N] {
        self.0
    }

    #[inline(always)]
    pub fn set(&mut self, value: [T; N]) {
        self.0 = value;
    }
}

impl<T, const N: usize> Serialize for Arr<T, N>
where
    T: Serialize + Sized + Copy + Default,
{
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let vec = Vec::<T, N>::from_slice(&self.0).unwrap();
        vec.serialize(serializer)
    }
}

impl<'de, T, const N: usize> Deserialize<'de> for Arr<T, N>
where
    T: Deserialize<'de> + Sized + Copy + Default,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let vec = Vec::<T, N>::deserialize(deserializer)?;
        if vec.len() != N {
            return Err(D::Error::invalid_length(
                vec.len(),
                &"an array of exact length N",
            ));
        }
        let mut arr = [T::default(); N];
        arr.copy_from_slice(vec.as_slice()); // Safe due to length check above
        Ok(Arr(arr))
    }
}

impl<T: Sized + Copy + PartialEq + Default, const N: usize> PartialEq for Arr<T, N> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

#[derive(Clone, Copy)]
pub struct AppStorageAddress {
    pub layout_id: u8,
    pub scene: Option<u8>,
}

impl From<AppStorageAddress> for u32 {
    fn from(key: AppStorageAddress) -> Self {
        let scene_index = match key.scene {
            None => 0,
            Some(s) => (s as u32) + 1,
        };

        let app_base_offset = (key.layout_id as u32) * (SCENES_PER_APP + 1) * APP_STORAGE_MAX_BYTES;
        let scene_offset_in_app = scene_index * APP_STORAGE_MAX_BYTES;
        APP_STORAGE_RANGE.start + app_base_offset + scene_offset_in_app
    }
}

impl From<u32> for AppStorageAddress {
    fn from(address: u32) -> Self {
        let bytes_per_app_block: u32 = (SCENES_PER_APP + 1) * APP_STORAGE_MAX_BYTES;
        let app_storage_address = address - APP_STORAGE_RANGE.start;

        let layout_id_raw = app_storage_address / bytes_per_app_block;
        let layout_id = layout_id_raw as u8;

        let offset_within_app_block = app_storage_address % bytes_per_app_block;
        let scene_index_raw = offset_within_app_block / APP_STORAGE_MAX_BYTES;

        let scene = if scene_index_raw == 0 {
            None
        } else {
            Some((scene_index_raw - 1) as u8)
        };

        Self { layout_id, scene }
    }
}

impl AppStorageAddress {
    pub fn new(layout_id: u8, scene: Option<u8>) -> Self {
        Self { layout_id, scene }
    }
}

#[derive(Clone, Copy)]
pub struct AppParamsAddress {
    pub layout_id: u8,
}

impl From<AppParamsAddress> for u32 {
    fn from(key: AppParamsAddress) -> Self {
        APP_PARAM_RANGE.start + (key.layout_id as u32) * APP_PARAMS_MAX_BYTES
    }
}

impl From<u32> for AppParamsAddress {
    fn from(address: u32) -> Self {
        let app_storage_address = address - APP_PARAM_RANGE.start;

        let layout_id = (app_storage_address / APP_PARAMS_MAX_BYTES) as u8;

        Self { layout_id }
    }
}

impl AppParamsAddress {
    pub fn new(layout_id: u8) -> Self {
        Self { layout_id }
    }
}

pub trait AppParams: Sized + Send + Sync + 'static {
    fn from_values(values: &[Value]) -> Option<Self>;
    fn to_values(&self) -> Vec<Value, APP_MAX_PARAMS>;
}

pub struct ParamStore<P: AppParams> {
    app_id: u8,
    inner: RefCell<P>,
    layout_id: u8,
}

impl<P: AppParams> ParamStore<P> {
    pub fn new(app_id: u8, layout_id: u8, initial: P) -> Self {
        Self {
            app_id,
            inner: RefCell::new(initial),
            layout_id,
        }
    }

    fn des(&self, data: &[u8]) -> Option<P> {
        // First byte is app id
        if data[0] != self.app_id {
            return None;
        }
        if let Ok(val) = from_bytes::<Vec<Value, APP_MAX_PARAMS>>(&data[1..]) {
            return P::from_values(&val);
        }
        None
    }

    async fn send_values(&self) {
        let values = {
            let guard = self.inner.borrow();
            guard.to_values()
        };
        APP_PARAM_CHANNEL.send((self.layout_id, values)).await;
    }

    async fn save(&self) {
        let address = AppParamsAddress::new(self.layout_id);
        let values = {
            let guard = self.inner.borrow_mut();
            guard.to_values()
        };
        let res = write_with(address.into(), |buf| {
            buf[0] = self.app_id;
            let len = to_slice(&values, &mut buf[1..])?.len();
            Ok(len + 1)
        })
        .await;

        if res.is_err() {
            defmt::error!("Could not save ParamStore on app {}", self.app_id);
        }
    }

    pub async fn load(&self) {
        let address = AppParamsAddress::new(self.layout_id);
        if let Ok(guard) = read_data(address.into()).await {
            let data = guard.data();
            if !data.is_empty() {
                if let Some(val) = self.des(data) {
                    drop(guard);
                    let mut inner = self.inner.borrow_mut();
                    *inner = val;
                }
            }
        }
    }

    pub fn query<F, R>(&self, accessor: F) -> R
    where
        F: FnOnce(&P) -> R,
    {
        let guard = self.inner.borrow();
        accessor(&*guard)
    }

    /// Changes a param from inside the app — e.g. a panel gesture that picks a
    /// value the user could otherwise only set from the configurator — and
    /// persists it. Marks the layout dirty rather than pushing the change over
    /// MIDI: an unsolicited message on the config connection has no way to be
    /// told apart from a reply to whatever the host just asked (see the `#640`
    /// review), so the host instead learns about it next time it calls
    /// `GetChangedAppParams`, which reads the *current* values rather than a
    /// value snapshotted here.
    ///
    /// Does not restart `run()` — unlike a host-driven `SetAppParams`, which
    /// only restarts on an applied change. A gesture already runs inside
    /// `run()`, so restarting it out from under itself would be wrong; a
    /// param that must be re-derived by other in-flight state should re-derive
    /// it at the same point the gesture applies it, not rely on a restart.
    ///
    /// No built-in app calls this yet — see AGENTS.md/the `#640` decision on
    /// why device-driven param edits are deliberately rare. Kept available
    /// (and mirrored in `fpapp-sdk`) for the apps that do want it.
    #[allow(dead_code)]
    pub async fn update<F>(&self, modifier: F)
    where
        F: FnOnce(&mut P),
    {
        {
            let mut inner = self.inner.borrow_mut();
            modifier(&mut inner);
        }
        self.save().await;
        mark_params_dirty(self.layout_id);
    }

    pub async fn param_handler(&self) {
        APP_PARAM_SIGNALS[self.layout_id as usize].reset();
        loop {
            match APP_PARAM_SIGNALS[self.layout_id as usize].wait().await {
                AppParamCmd::SetAppParams { values } => {
                    let mut current_values = self.inner.borrow().to_values();
                    let mut changed = false;

                    for (index, &value) in values.iter().enumerate() {
                        if let Some(val) = value {
                            if index < current_values.len() && current_values[index] != val {
                                current_values[index] = val;
                                changed = true;
                            }
                        }
                    }

                    if changed {
                        let updated = if let Some(new_params) = P::from_values(&current_values) {
                            *self.inner.borrow_mut() = new_params;
                            true
                        } else {
                            false
                        };

                        if updated {
                            self.save().await;
                            self.send_values().await;
                            // Re-spawn app
                            break;
                        }
                    }
                    self.send_values().await;
                }
                AppParamCmd::RequestParamValues => {
                    self.send_values().await;
                }
            }
        }
    }
}

pub trait AppStorage:
    Serialize + for<'de> Deserialize<'de> + Default + Send + Sync + 'static
{
}

pub struct ManagedStorage<S: AppStorage> {
    app_id: u8,
    inner: RefCell<S>,
    layout_id: u8,
    save_signal: Signal<NoopRawMutex, ()>,
}

impl<S: AppStorage> ManagedStorage<S> {
    pub fn new(app_id: u8, layout_id: u8) -> Self {
        Self {
            app_id,
            inner: RefCell::new(S::default()),
            layout_id,
            save_signal: Signal::new(),
        }
    }

    async fn load_inner(&self, scene: Option<u8>) {
        let address = AppStorageAddress::new(self.layout_id, scene).into();
        if let Ok(guard) = read_data(address).await {
            let data = guard.data();
            if !data.is_empty() && data[0] == self.app_id {
                if let Ok(val) = from_bytes::<S>(&data[1..]) {
                    let mut inner = self.inner.borrow_mut();
                    *inner = val;
                }
            }
        }
    }

    async fn save_inner(&self, scene: Option<u8>) {
        let address = AppStorageAddress::new(self.layout_id, scene).into();

        let res = write_with(address, |buf| {
            buf[0] = self.app_id;
            let inner = self.inner.borrow_mut();
            let len = to_slice(&*inner, &mut buf[1..])?.len();
            Ok(len + 1)
        })
        .await;

        if res.is_err() {
            defmt::error!("Could not save ManagedStorage");
        }
    }

    pub async fn save(&self) {
        self.save_inner(None).await;
    }

    pub async fn save_to_scene(&self, scene: u8) {
        self.save_inner(Some(scene)).await;
    }

    pub async fn load(&self) {
        self.load_inner(None).await;
    }

    pub async fn load_from_scene(&self, scene: u8) {
        self.load_inner(Some(scene)).await;
    }

    #[allow(dead_code)]
    pub fn reset(&self) {
        let mut guard = self.inner.borrow_mut();
        *guard = S::default();
    }

    pub fn query<F, R>(&self, accessor: F) -> R
    where
        F: FnOnce(&S) -> R,
    {
        let guard = self.inner.borrow();
        accessor(&*guard)
    }

    pub fn modify<F, R>(&self, modifier: F) -> R
    where
        F: FnOnce(&mut S) -> R,
    {
        let mut guard = self.inner.borrow_mut();
        modifier(&mut *guard)
    }

    pub fn modify_and_save<F, R>(&self, modifier: F) -> R
    where
        F: FnOnce(&mut S) -> R,
    {
        let result = self.modify(modifier);
        self.save_signal.signal(());
        result
    }

    pub async fn saver_task(&self) {
        loop {
            self.save_signal.wait().await;

            loop {
                let timer = Timer::after_millis(500);
                match select(self.save_signal.wait(), timer).await {
                    // Another signal arrived before the timer finished.
                    // Loop again to restart the timer
                    Either::First(_) => continue,
                    // The timer finished without being interrupted.
                    // Break the inner loop to proceed with saving
                    Either::Second(_) => break,
                }
            }

            self.save_signal.reset();
            self.save_inner(None).await;
        }
    }
}
