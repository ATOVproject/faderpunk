use embassy_futures::{
    join::join4,
    select::{select, select4, Either, Either4},
};
use embassy_rp::{
    gpio::{Input, Pull},
    peripherals::{PIN_1, PIN_2, PIN_3},
    Peri,
};
use embassy_sync::{
    blocking_mutex::raw::{CriticalSectionRawMutex, ThreadModeRawMutex},
    channel::Channel,
    pubsub::{PubSubChannel, Subscriber},
    signal::Signal,
};
use embassy_time::{Duration, Instant, Timer};
use heapless::Deque;
use midly::live::SystemRealtime;
use portable_atomic::{AtomicBool, AtomicI8, AtomicU64, Ordering};

use libfp::{
    auto_clock::{self, AutoSelector},
    utils::bpm_to_clock_duration,
    AuxJackMode, ClockSrc, GlobalConfig, MidiOut, MidiOutConfig,
};

use max11300::config::Port;

use crate::{
    state::{is_clock_running, update_state},
    tasks::{
        max::{MaxCmd, MAX_CHANNEL},
        midi::{MidiRealtimeMsg, MIDI_CLOCK_CHANNEL, MIDI_TRANSPORT_CHANNEL},
    },
    Spawner, GLOBAL_CONFIG_WATCH,
};

const CLOCK_PUBSUB_SIZE: usize = 16;
// 16 apps. The metronome runs off METRONOME_SIGNAL instead of subscribing here.
const CLOCK_PUBSUB_SUBSCRIBERS: usize = 16;
// Only the gatekeeper publishes to CLOCK_PUBSUB
const CLOCK_PUBSUB_PUBLISHERS: usize = 5;
// Add a slight delay before the very first tick (to offset it to reset)
const TICK_RESET_DELAY: u8 = 2;
/// PPQN of the internal clock
const INTERNAL_PPQN: u8 = 24;
/// How long METRONOME_HIGH stays true after each beat (ms).
const METRONOME_HIGH_MS: u64 = 25;

pub static METRONOME_HIGH: AtomicBool = AtomicBool::new(true);

/// Point-to-point notification for the metronome only, fed by the gatekeeper.
///
/// A [`CLOCK_PUBSUB`] subscription costs a queue slot and obliges the reader to
/// keep draining it; `signal()` is a single-slot mailbox that a producer can
/// never block on, so the gatekeeper can notify the metronome the same way it
/// publishes to CLOCK_PUBSUB without risking a stall if the metronome is busy
/// (e.g. mid beat-flash). Overwriting an unread value only costs the metronome
/// a beat, same tradeoff as CLOCK_PUBSUB's `publish_immediate` for apps.
static METRONOME_SIGNAL: Signal<CriticalSectionRawMutex, ClockEvent> = Signal::new();

type AuxInputs = (
    Peri<'static, PIN_1>,
    Peri<'static, PIN_2>,
    Peri<'static, PIN_3>,
);
pub type ClockSubscriber = Subscriber<
    'static,
    CriticalSectionRawMutex,
    ClockEvent,
    CLOCK_PUBSUB_SIZE,
    CLOCK_PUBSUB_SUBSCRIBERS,
    CLOCK_PUBSUB_PUBLISHERS,
>;

pub static CLOCK_PUBSUB: PubSubChannel<
    CriticalSectionRawMutex,
    ClockEvent,
    CLOCK_PUBSUB_SIZE,
    CLOCK_PUBSUB_SUBSCRIBERS,
    CLOCK_PUBSUB_PUBLISHERS,
> = PubSubChannel::new();

/// Current global swing amount ([-35, 35], 0 = straight), mirrored from
/// `GlobalConfig.clock.swing_amount` by `global_config_change()` so reads
/// don't require copying the whole `GlobalConfig` struct.
pub static GLOBAL_SWING: AtomicI8 = AtomicI8::new(0);

/// Absolute tick count (24 PPQN) since the last clock reset/start, mirrored
/// from `run_clock_gatekeeper`'s local `tick_counter` for apps that need a
/// synchronous read without awaiting `Clock::wait_for_event`. `u64::MAX`
/// means "no tick yet since the last reset" — same sentinel the task-local
/// counter uses; exposed to callers as `None` instead (see `App::current_tick`).
pub static CURRENT_TICK: AtomicU64 = AtomicU64::new(u64::MAX);

/// Whether the clock is currently running (Start/Continue vs Stop, or an
/// actively-pulsing analog source), mirrored from
/// `run_unified_clock_engine`'s local `is_running` for apps that need a
/// synchronous read without awaiting `ClockEvent::Start`/`Stop`. Note: on
/// analog clock sources this can become `true` without any preceding
/// `ClockEvent::Start` ever being published — pulses *are* the transport.
///
/// Distinct from `state::is_clock_running()`, which reads the persisted
/// power-on-restore flag; that flag is not updated on every transport
/// source (MIDI/ext-pin) and must not be used for real-time queries.
pub static CLOCK_RUNNING: AtomicBool = AtomicBool::new(true);

/// Whether the Run gate (aux jacks in `RunGateOut` mode) is high, mirrored
/// from the clock gatekeeper so a jack that is being (re)configured starts at
/// the right level.
pub static RUN_GATE_HIGH: AtomicBool = AtomicBool::new(false);

/// Aux jacks (0=Atom, 1=Meteor, 2=Cube) in `RunGateIn` mode. Set by
/// `set_aux_config`, read by the jack's pin loop.
pub static RUN_GATE_IN: [AtomicBool; 3] = [const { AtomicBool::new(false) }; 3];
/// Signalled whenever an Aux jack's mode is (re)applied, so its pin loop
/// re-reads `RUN_GATE_IN` and, for a run input, re-syncs to the gate level.
pub static AUX_MODE_CHANGED: [Signal<CriticalSectionRawMutex, ()>; 3] =
    [const { Signal::new() }; 3];

pub static CLOCK_IN_CHANNEL: Channel<ThreadModeRawMutex, ClockInEvent, 16> = Channel::new();
pub static TRANSPORT_CMD_CHANNEL: Channel<ThreadModeRawMutex, TransportCmd, 8> = Channel::new();

#[derive(Clone, Copy)]
pub enum ClockInEvent {
    Tick(ClockSrc),
    MidiTick(ClockSrc),
    Start(ClockSrc),
    Stop(ClockSrc),
    Reset(ClockSrc),
    Continue(ClockSrc),
}

impl ClockInEvent {
    pub fn source(&self) -> ClockSrc {
        match self {
            Self::Tick(s)
            | Self::MidiTick(s)
            | Self::Start(s)
            | Self::Stop(s)
            | Self::Reset(s)
            | Self::Continue(s) => *s,
        }
    }
    pub fn is_clock(&self) -> bool {
        matches!(self, Self::Tick(_) | Self::MidiTick(_))
    }
    #[allow(dead_code)]
    pub fn is_transport(&self) -> bool {
        !self.is_clock()
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub enum TransportCmd {
    Start,
    Stop,
    Toggle,
}

/// Events emitted by the clock task and received via [`Clock::wait_for_event`].
#[derive(Clone, Copy)]
pub enum ClockEvent {
    /// Clock pulse triggering at the set PPQN division. The payload is the
    /// number of 24ppqn ticks since the last reset, stamped at publish time
    /// so subscribers never race on a shared counter.
    Tick(u64),
    /// The clock has started or resumed playback (no phase reset).
    Start,
    /// The clock has stopped. No phase reset; notes/gates should be silenced.
    Stop,
    /// A full phase reset. The next tick counter value will be `0`.
    Reset,
}

#[derive(Clone, Copy)]
pub enum SyncEngineEvent {
    /// A timing pulse from an analog pin or MIDI TimingClock
    Pulse {
        source: ClockSrc,
        timestamp: Instant,
    },
    /// A transport command from an external source (MIDI Start/Stop/Continue/Reset)
    Transport(ClockInEvent),
}

pub static SYNC_ENGINE_CHANNEL: Channel<ThreadModeRawMutex, SyncEngineEvent, 16> = Channel::new();

/// Debounce window for analog clock pins. Long enough to swallow any plausible
/// edge bounce, short enough to never clip a real pulse from a fast Eurorack clock
/// (24 PPQN at 1200 BPM ≈ 2.1ms; 48 PPQN at 600 BPM ≈ 2.1ms).
const DEBOUNCE_THRESHOLD: Duration = Duration::from_millis(2);

/// Rolling-average window for measured pulse interval. Larger = smoother but
/// slower to widen the watchdog when tempo ramps down.
const HISTORY_SIZE: usize = 4;

/// Maximum tempo slowdown (in measured-period multiples) we'll tolerate between
/// two consecutive pulses before declaring the external clock lost. 8× covers
/// any musical tempo change short of an actual stop.
const WATCHDOG_MULTIPLIER: u32 = 8;

/// Absolute upper bound on the gap between two pulses, regardless of measured
/// rate. Sized for the slowest plausible Eurorack source (≈1 PPQN at 30 BPM).
/// Raise this to support slower clocks; lower it for faster Stop detection.
const WATCHDOG_FLOOR: Duration = Duration::from_millis(2000);

/// Half of the swing window, in 24-PPQN ticks. With `H = 6`, the swing window
/// is one 8th note (12 ticks) and swing is applied at the 16th-note level.
const SWING_HALF_INTERVAL: u32 = 6;

/// Capacity of the external-clock pending-emission queue. The worst case is a
/// 1 PPQN clock (multiplier 24) whose pulse arrives early: up to 23 stale
/// interpolated ticks are re-timed for catch-up, followed by the on-pulse
/// tick and 23 freshly scheduled ticks — 47 entries. The swing path needs at
/// most one 12-tick window.
const PENDING_EMISSIONS_CAPACITY: usize = 64;

/// Spacing between catch-up emissions when an early external pulse flushes
/// unfired interpolated ticks. Wide enough for subscribers to drain each tick
/// before the next is published — a same-instant burst (up to 47 ticks at
/// 1 PPQN) would overflow the pubsub backlog and lagging subscribers would
/// silently skip ticks — short enough to be musically instantaneous.
const CATCHUP_SPACING: Duration = Duration::from_micros(500);

/// Swung absolute offset of tick `i` (in `[0, 2H]`) from the start of the swing
/// window. Used by both the internal clock (to schedule the next tick directly)
/// and the external clock (to schedule the whole window on its anchor pulse).
///
/// The result is clamped to 500µs before the window boundary. Without this,
/// heavy positive swing pushes the last ticks of the window past the boundary,
/// causing the engine to fire tick 0 of the next window as an immediate
/// catch-up — two ticks in rapid succession right on a beat boundary. The
/// tick number in the event payload makes that burst safe to *count*, but
/// keeping the schedule monotone within the window avoids the audible jitter.
fn swung_offset(i: u32, t: Duration, swing: i8) -> Duration {
    let h = SWING_HALF_INTERVAL as i64;
    let t_ticks = t.as_ticks() as i64;
    let s = swing as i64;
    let i = i as i64;

    let raw = if i < h {
        // First 16th note: normal spacing
        i * t_ticks
    } else {
        // Second 16th note: shifted start, normal spacing within
        let boundary = h * t_ticks * (50 + s) / 50;
        boundary + (i - h) * t_ticks
    };

    // Clamp to 500µs before the window end. A 1µs margin was insufficient:
    // by the time the next loop iteration polls `Timer::at(next_tick_at)`,
    // several µs of code execution have elapsed, consuming the gap and causing
    // the timer to fire immediately — no executor yield, same race. 500µs is
    // larger than any plausible Arm 4 round-trip.
    let window_end = 2 * h * t_ticks - 500;
    Duration::from_ticks((raw.max(0) as u64).min(window_end as u64))
}

/// How long to wait for the next external pulse before declaring the clock
/// lost. Falls back to `WATCHDOG_FLOOR` while no period has been measured.
fn watchdog_duration(measured_period: Option<Duration>) -> Duration {
    measured_period
        .map(|p| p * WATCHDOG_MULTIPLIER)
        .unwrap_or(WATCHDOG_FLOOR)
        .max(WATCHDOG_FLOOR)
}

/// How long an external source may stay silent before it counts as lost.
/// Auto uses the tighter, period-relative timeout of its selector (losing a
/// source there hands the clock over); fixed sources use the plain watchdog.
fn ext_watchdog(is_auto: bool, src: ClockSrc, measured_period: Option<Duration>) -> Duration {
    if is_auto {
        Duration::from_micros(auto_clock::timeout_us(
            src,
            measured_period.map(|p| p.as_micros()),
        ))
    } else {
        watchdog_duration(measured_period)
    }
}

/// A scheduled 24-PPQN tick emission on the external clock path.
#[derive(Clone, Copy)]
struct PendingEmission {
    at: Instant,
    /// Emit an unswung MIDI clock tick alongside. Set for multiplied ticks
    /// (where raw pulses are not forwarded to MIDI); unset in the 24-PPQN
    /// swing path, where each raw pulse already carries its own MidiTick.
    send_midi: bool,
}

/// Snaps the configured external PPQN to a ratio the engine can lock to:
/// divisors of 24 multiply up, multiples of 24 divide down. Anything else
/// (unreachable via the configurator) falls back to 24 (straight passthrough).
fn effective_ppqn(ext_ppqn: u8) -> u8 {
    if ext_ppqn > 0
        && (INTERNAL_PPQN.is_multiple_of(ext_ppqn) || ext_ppqn.is_multiple_of(INTERNAL_PPQN))
    {
        ext_ppqn
    } else {
        INTERNAL_PPQN
    }
}

/// Duration of one 24-PPQN tick, given the measured period between pulses of
/// an external source running at `ext_ppqn`.
fn ext_tick_duration(pulse_period: Duration, ext_ppqn: u8) -> Duration {
    if ext_ppqn >= INTERNAL_PPQN {
        pulse_period * u32::from(ext_ppqn / INTERNAL_PPQN)
    } else {
        pulse_period / u32::from(INTERNAL_PPQN / ext_ppqn)
    }
}

/// `Auto` and `Analog` pick their source among several; the other clock
/// sources are one fixed input.
fn selects_source(configured: ClockSrc) -> bool {
    matches!(configured, ClockSrc::Auto | ClockSrc::Analog)
}

/// Index of the Aux jack behind an analog clock source tag.
fn aux_index(src: ClockSrc) -> Option<usize> {
    match src {
        ClockSrc::Atom => Some(0),
        ClockSrc::Meteor => Some(1),
        ClockSrc::Cube => Some(2),
        _ => None,
    }
}

/// PPQN of the analog clock on the Aux jack behind `src`: the one set on the
/// jack's Clock in mode, 24 (straight passthrough) for anything else.
fn jack_ppqn(config: &GlobalConfig, src: ClockSrc) -> u8 {
    match aux_index(src).map(|i| &config.aux[i]) {
        Some(AuxJackMode::ClockIn(ppqn)) => *ppqn,
        _ => INTERNAL_PPQN,
    }
}

/// Whether the Aux jack behind `src` is set to Reset in.
fn is_reset_jack(config: &GlobalConfig, src: ClockSrc) -> bool {
    aux_index(src).is_some_and(|i| matches!(config.aux[i], AuxJackMode::ResetIn))
}

/// Whether `Auto` / `Analog` may follow `src`. Only an Aux jack set to Clock
/// in is a clock input (an output would hear its own pulses). `Analog` never
/// follows MIDI.
fn auto_available(config: &GlobalConfig, src: ClockSrc) -> bool {
    match src {
        ClockSrc::Atom | ClockSrc::Meteor | ClockSrc::Cube => is_clock_in_jack(config, src),
        ClockSrc::MidiUsb | ClockSrc::MidiIn => config.clock.clock_src != ClockSrc::Analog,
        _ => false,
    }
}

/// Whether the Aux jack behind `src` is set to Clock in.
fn is_clock_in_jack(config: &GlobalConfig, src: ClockSrc) -> bool {
    aux_index(src).is_some_and(|i| matches!(config.aux[i], AuxJackMode::ClockIn(_)))
}

/// Whether the gatekeeper takes clock events tagged `source` under the
/// configured clock source. `Auto` takes every source it can switch between,
/// `Analog` the analog ones.
fn gatekeeper_accepts(configured: ClockSrc, source: ClockSrc) -> bool {
    match configured {
        ClockSrc::Auto => source == ClockSrc::Internal || auto_clock::is_candidate(source),
        ClockSrc::Analog => source == ClockSrc::Internal || auto_clock::is_analog(source),
        _ => source == configured,
    }
}

pub async fn start_clock(spawner: &Spawner, aux_inputs: AuxInputs) {
    spawner.spawn(run_clock_sources(aux_inputs)).unwrap();
    spawner.spawn(run_clock_gatekeeper()).unwrap();
    spawner.spawn(metronome()).unwrap();
}

/// Settling time before the level of a run gate is read after an edge.
const RUN_GATE_IN_DEBOUNCE_MS: u64 = 2;

/// Time the MAX needs to turn a jack from an output into a high-Z input,
/// waited before the first level read after a mode change. Tune on hardware.
const RUN_GATE_IN_SETTLE_MS: u64 = 20;

/// Pin loop of one Aux jack: clock pulses, or, when the jack is in `RunGateIn`
/// mode, Start / Stop following the gate. Returns only through cancellation
/// (by the caller's select), like the loop it replaces.
pub(crate) async fn make_ext_clock_loop(pin: &mut Input<'_>, clock_src: ClockSrc) {
    let sender = SYNC_ENGINE_CHANNEL.sender();
    let idx = match clock_src {
        ClockSrc::Atom => 0,
        ClockSrc::Meteor => 1,
        _ => 2,
    };
    loop {
        if RUN_GATE_IN[idx].load(Ordering::Relaxed) {
            // The inputs are inverted: a high gate at the jack pulls the pin
            // low, as for a clock pulse.
            let mut last: Option<bool> = None;
            // The MAX port may still be driving the jack as an output when
            // the mode changes (or at boot): let it go high-Z before the
            // first read, or the jack's own level would be taken for a gate.
            Timer::after_millis(RUN_GATE_IN_SETTLE_MS).await;
            loop {
                let run = pin.is_low();
                if last != Some(run) {
                    last = Some(run);
                    let cmd = if run {
                        TransportCmd::Start
                    } else {
                        TransportCmd::Stop
                    };
                    TRANSPORT_CMD_CHANNEL.send(cmd).await;
                    // The send can wait on a full channel: read the level
                    // again before waiting for an edge, or one that happened
                    // meanwhile would be lost.
                    continue;
                }
                match select(pin.wait_for_any_edge(), AUX_MODE_CHANGED[idx].wait()).await {
                    Either::First(_) => {
                        Timer::after_millis(RUN_GATE_IN_DEBOUNCE_MS).await;
                    }
                    Either::Second(_) => {
                        if !RUN_GATE_IN[idx].load(Ordering::Relaxed) {
                            break;
                        }
                        // Mode re-applied: settle, then act on the level as
                        // it is now.
                        Timer::after_millis(RUN_GATE_IN_SETTLE_MS).await;
                        last = None;
                    }
                }
            }
        } else {
            select(
                async {
                    loop {
                        pin.wait_for_falling_edge().await;
                        pin.wait_for_low().await;
                        sender
                            .send(SyncEngineEvent::Pulse {
                                source: clock_src,
                                timestamp: Instant::now(),
                            })
                            .await;
                    }
                },
                AUX_MODE_CHANGED[idx].wait(),
            )
            .await;
        }
    }
}

async fn send_analog_ticks(spawner: &Spawner, config: &GlobalConfig, counters: &mut [u16; 3]) {
    let mut ports: heapless::Vec<Port, 4> = heapless::Vec::new();
    for (i, aux) in config.aux.iter().enumerate() {
        if let AuxJackMode::ClockOut(div) = aux {
            if counters[i] == 0 {
                let _ = ports.push(Port::try_from(17 + i).unwrap());
            }

            counters[i] += 1;
            if counters[i] >= *div as u16 {
                counters[i] = 0;
            }
        }
    }
    if !ports.is_empty() {
        // try_send for the same reason: a full MAX queue must not stall the
        // clock gatekeeper. A dropped analog tick is better than a dead clock.
        let _ = MAX_CHANNEL
            .sender()
            .try_send(MaxCmd::GpoSetHighMany(ports.clone()));
        spawner.spawn(analog_tick_release(ports, 5)).ok();
    }
}

/// Aux jacks configured as Run gate out.
fn run_gate_ports(config: &GlobalConfig) -> heapless::Vec<Port, 4> {
    let mut ports = heapless::Vec::new();
    for (i, aux) in config.aux.iter().enumerate() {
        if let AuxJackMode::RunGateOut = aux {
            let _ = ports.push(Port::try_from(17 + i).unwrap());
        }
    }
    ports
}

/// Brings the Run gate to `want`. Never awaits, as it runs on the clock path:
/// if the MAX queue is full, `gate_high` is left alone so the next call
/// retries.
fn sync_run_gate(gate_high: &mut bool, want: bool, config: &GlobalConfig) {
    if *gate_high == want {
        return;
    }
    let ports = run_gate_ports(config);
    if !ports.is_empty() {
        let cmd = if want {
            MaxCmd::GpoSetHighMany(ports)
        } else {
            MaxCmd::GpoSetLowMany(ports)
        };
        if MAX_CHANNEL.sender().try_send(cmd).is_err() {
            return;
        }
    }
    *gate_high = want;
    RUN_GATE_HIGH.store(want, Ordering::Relaxed);
}

/// Pulses the Reset jacks. With `run_gate` (a Start), a Run gate that is still
/// low rises in the same MAX command, so its edge coincides with the reset
/// pulse's.
async fn send_analog_reset(spawner: &Spawner, config: &GlobalConfig, run_gate: Option<&mut bool>) {
    let mut reset_ports: heapless::Vec<Port, 4> = heapless::Vec::new();
    for (i, aux) in config.aux.iter().enumerate() {
        if let AuxJackMode::ResetOut = aux {
            let _ = reset_ports.push(Port::try_from(17 + i).unwrap());
        }
    }
    let raise_gate = run_gate.as_ref().is_some_and(|gate_high| !**gate_high);
    let mut high_ports = reset_ports.clone();
    if raise_gate {
        for port in run_gate_ports(config) {
            let _ = high_ports.push(port);
        }
    }
    // try_send for the same reason: a full MAX queue must not stall the
    // clock gatekeeper. A dropped analog tick is better than a dead clock.
    let sent = high_ports.is_empty()
        || MAX_CHANNEL
            .sender()
            .try_send(MaxCmd::GpoSetHighMany(high_ports))
            .is_ok();
    if let Some(gate_high) = run_gate {
        // Left low if the command was dropped, so the next tick retries it.
        if raise_gate && sent {
            *gate_high = true;
            RUN_GATE_HIGH.store(true, Ordering::Relaxed);
        }
    }
    if !reset_ports.is_empty() {
        spawner.spawn(analog_tick_release(reset_ports, 10)).ok();
    }
}

#[embassy_executor::task(pool_size = 4)]
async fn analog_tick_release(ports: heapless::Vec<Port, 4>, trigger_len: u64) {
    Timer::after_millis(trigger_len).await;
    // This task runs off the gatekeeper's path, so blocking here only delays
    // this release, never the clock: awaiting a queue slot is safe, and the
    // port is guaranteed to eventually go low instead of getting stuck high.
    MAX_CHANNEL
        .sender()
        .send(MaxCmd::GpoSetLowMany(ports))
        .await;
}

/// Scene LED beat flash — waits on [`METRONOME_SIGNAL`] only.
///
/// Must never subscribe to [`CLOCK_PUBSUB`]: awaiting a timer while holding a
/// subscriber slot lets the shared queue fill, and a gatekeeper that cannot
/// publish stops the whole device clock. `METRONOME_SIGNAL` is single-slot and
/// the producer side never awaits, so it can't reintroduce that stall.
#[embassy_executor::task]
async fn metronome() {
    loop {
        match METRONOME_SIGNAL.wait().await {
            ClockEvent::Tick(ticks) => {
                // Fire on the first tick of each quarter note (every 24 ppqn ticks).
                if ticks.is_multiple_of(24) {
                    METRONOME_HIGH.store(true, Ordering::Relaxed);
                    Timer::after_millis(METRONOME_HIGH_MS).await;
                    METRONOME_HIGH.store(false, Ordering::Relaxed);
                }
            }
            ClockEvent::Start | ClockEvent::Reset => {
                METRONOME_HIGH.store(true, Ordering::Relaxed);
            }
            ClockEvent::Stop => {
                METRONOME_HIGH.store(false, Ordering::Relaxed);
            }
        }
    }
}

#[embassy_executor::task]
async fn run_clock_gatekeeper() {
    let clock_publisher = CLOCK_PUBSUB.publisher().unwrap();
    let midi_clock_sender = MIDI_CLOCK_CHANNEL.sender();
    let midi_transport_sender = MIDI_TRANSPORT_CHANNEL.sender();
    let clock_in_receiver = CLOCK_IN_CHANNEL.receiver();
    let mut config_receiver = GLOBAL_CONFIG_WATCH.receiver().unwrap();

    let spawner = Spawner::for_current_executor().await;

    let mut config = config_receiver.get().await;
    let mut is_running = false;
    // Analog clocks have no transport: pulses arriving are the run state.
    let mut analog_active = false;
    // Level of the Run gate as last sent to the MAX.
    let mut gate_high = false;
    let mut analog_tick_counters: [u16; 3] = [0; 3];
    // 24ppqn ticks since the last reset, carried in each Tick's payload.
    // Held at u64::MAX after a reset so the first wrapping increment yields 0.
    let mut tick_counter: u64 = u64::MAX;

    loop {
        match select(clock_in_receiver.receive(), config_receiver.changed()).await {
            Either::First(event) => {
                let (is_active, _source) = match event {
                    ClockInEvent::Tick(s)
                    | ClockInEvent::MidiTick(s)
                    | ClockInEvent::Start(s)
                    | ClockInEvent::Stop(s)
                    | ClockInEvent::Continue(s) => {
                        (gatekeeper_accepts(config.clock.clock_src, s), s)
                    }
                    ClockInEvent::Reset(s) => (is_reset_jack(&config, s), s),
                };

                if !is_active {
                    continue;
                }

                // Determine MIDI routing target
                let midi_targets = if event.is_clock() {
                    config.midi.outs.map(|c| {
                        matches!(
                            c,
                            MidiOutConfig {
                                send_clock: true,
                                ..
                            }
                        )
                    })
                } else {
                    config.midi.outs.map(|c| {
                        matches!(
                            c,
                            MidiOutConfig {
                                send_transport: true,
                                ..
                            },
                        )
                    })
                };

                let midi_target = MidiOut(midi_targets);
                let should_send_midi = midi_targets.iter().any(|&t| t);

                let auto = selects_source(config.clock.clock_src);

                // Process the event
                let mut midi_rt_event: Option<SystemRealtime> = None;
                match event {
                    // Clock tick. Only process if clock is running
                    ClockInEvent::Tick(source) => {
                        // Under Auto, an analog clock that dropped out hands
                        // over to the internal clock without a Stop, so its
                        // ticks keep flowing on `analog_active`.
                        if is_running || auto_clock::is_analog(source) || (auto && analog_active) {
                            // The first analog pulse raises the Run gate just
                            // before its clock out; the pulse can't be delayed.
                            analog_active |= auto_clock::is_analog(source);
                            sync_run_gate(&mut gate_high, true, &config);
                            tick_counter = tick_counter.wrapping_add(1);
                            CURRENT_TICK.store(tick_counter, Ordering::Relaxed);
                            // Never await on the tick path: a subscriber that
                            // sleeps while holding its slot fills the queue,
                            // and a blocked gatekeeper stops the whole device
                            // clock. Overwriting the oldest tick only costs a
                            // lagged subscriber a beat. METRONOME_SIGNAL is a
                            // single-slot mailbox, so signal() never blocks either.
                            clock_publisher.publish_immediate(ClockEvent::Tick(tick_counter));
                            METRONOME_SIGNAL.signal(ClockEvent::Tick(tick_counter));
                            send_analog_ticks(&spawner, &config, &mut analog_tick_counters).await;
                        }
                    }
                    // Unswung MIDI clock tick — forwarded to MIDI outputs at the straight rate
                    ClockInEvent::MidiTick(source) => {
                        if is_running || auto_clock::is_analog(source) || (auto && analog_active) {
                            midi_rt_event = Some(SystemRealtime::TimingClock);
                        }
                    }
                    // Start the clock without resetting the phase
                    ClockInEvent::Continue(_) => {
                        is_running = true;
                        sync_run_gate(&mut gate_high, true, &config);
                        clock_publisher.publish(ClockEvent::Start).await;
                        METRONOME_SIGNAL.signal(ClockEvent::Start);
                        midi_rt_event = Some(SystemRealtime::Continue);
                    }
                    // (Re-)start the clock. Full phase reset
                    ClockInEvent::Start(_) => {
                        tick_counter = u64::MAX;
                        CURRENT_TICK.store(tick_counter, Ordering::Relaxed);
                        is_running = true;
                        clock_publisher.publish(ClockEvent::Reset).await;
                        clock_publisher.publish(ClockEvent::Start).await;
                        METRONOME_SIGNAL.signal(ClockEvent::Start);
                        analog_tick_counters = [0; 3];
                        send_analog_reset(&spawner, &config, Some(&mut gate_high)).await;
                        midi_rt_event = Some(SystemRealtime::Start);
                    }
                    // Stop the clock. No phase reset
                    ClockInEvent::Stop(_) => {
                        is_running = false;
                        analog_active = false;
                        sync_run_gate(&mut gate_high, false, &config);
                        clock_publisher.publish(ClockEvent::Stop).await;
                        METRONOME_SIGNAL.signal(ClockEvent::Stop);
                        midi_rt_event = Some(SystemRealtime::Stop);
                    }
                    // Reset the phase without affecting the run state
                    ClockInEvent::Reset(_) => {
                        tick_counter = u64::MAX;
                        CURRENT_TICK.store(tick_counter, Ordering::Relaxed);
                        clock_publisher.publish(ClockEvent::Reset).await;
                        METRONOME_SIGNAL.signal(ClockEvent::Reset);
                        analog_tick_counters = [0; 3];
                        send_analog_reset(&spawner, &config, None).await;
                        midi_rt_event = Some(SystemRealtime::Reset);
                    }
                }

                if should_send_midi {
                    if let Some(rt_event) = midi_rt_event {
                        match rt_event {
                            // Clock ticks are lossy rather than allowing a
                            // stalled MIDI output to block clock generation.
                            SystemRealtime::TimingClock => {
                                let msg =
                                    MidiRealtimeMsg::new(SystemRealtime::TimingClock, midi_target);
                                let _ = midi_clock_sender.try_send(msg);
                            }
                            // Transport is rare and must not be silently
                            // discarded or queued behind stale clock ticks.
                            transport_event => {
                                let msg = MidiRealtimeMsg::new(transport_event, midi_target);
                                midi_transport_sender.send(msg).await;
                            }
                        }
                    }
                }
            }
            Either::Second(new_config) => {
                // If the clock source has been changed, reset the running state.
                if config.clock.clock_src != new_config.clock.clock_src {
                    is_running = false;
                    analog_active = false;
                    analog_tick_counters = [0; 3];
                }
                config = new_config;
                sync_run_gate(&mut gate_high, is_running || analog_active, &config);
            }
        }
    }
}

#[embassy_executor::task]
async fn store_clock_running(is_running: bool) {
    update_state(|s| {
        s.clock_is_running = is_running;
        // We're already checking below whether the clock status changed
        true
    })
    .await;
}

/// Sets `is_running` and keeps `CLOCK_RUNNING` in sync in one place.
fn set_running(is_running: &mut bool, val: bool) {
    *is_running = val;
    CLOCK_RUNNING.store(val, Ordering::Relaxed);
}

async fn run_unified_clock_engine() {
    let mut config_receiver = GLOBAL_CONFIG_WATCH.receiver().unwrap();
    let clock_in_sender = CLOCK_IN_CHANNEL.sender();
    let sync_engine_receiver = SYNC_ENGINE_CHANNEL.receiver();
    let transport_receiver = TRANSPORT_CMD_CHANNEL.receiver();
    let spawner = Spawner::for_current_executor().await;

    let config = config_receiver.get().await;
    let mut is_running = false;
    // Under Analog the pulses are the transport: a saved run state must not
    // start the internal clock, which nothing could then stop.
    let restore_running = is_clock_running().await && config.clock.clock_src != ClockSrc::Analog;
    set_running(&mut is_running, restore_running);
    let mut current_tick_duration = bpm_to_clock_duration(config.clock.internal_bpm, INTERNAL_PPQN);
    // `window_start_at` is the (unswung) time of tick 0 of the current swing
    // window. For internal, it replaces the old per-tick `last_tick_at` — the
    // swung schedule is computed relative to this anchor.
    let startup_anchor = Instant::now() + Duration::from_millis(TICK_RESET_DELAY as u64);
    let mut window_start_at = startup_anchor;
    let mut tick_in_window: u32 = 0;
    let mut next_tick_at = startup_anchor;
    let mut next_midi_tick_at = startup_anchor;
    let mut last_pulse: Option<Instant> = None;
    // Measured period between external pulses. `None` until we have enough pulses
    // to compute a rolling average, which gates the external watchdog so it can't
    // fire based on a stale internal-BPM-derived duration.
    let mut measured_ext_period: Option<Duration> = None;
    let mut delta_history: [Duration; HISTORY_SIZE] = [Duration::from_ticks(0); HISTORY_SIZE];
    let mut history_idx: usize = 0;
    // Queued emissions for the external clock path: swung window ticks
    // (24 PPQN sources) or interpolated multiplied ticks (sub-24-PPQN
    // sources). Empty in the internal or straight-passthrough case.
    let mut pending_emissions: Deque<PendingEmission, PENDING_EMISSIONS_CAPACITY> = Deque::new();
    // Pulse phase for the external clock divider (ext PPQN > 24): counts
    // pulses within one 24-PPQN tick; the tick fires at count 0.
    let mut ext_pulse_div_count: u32 = 0;
    // True if the current swing window's ticks were pre-scheduled on its
    // anchor pulse. Mid-window pulses check this flag to decide whether
    // to suppress (predicted — emission already queued) or fall through
    // to straight passthrough (not predicted — e.g. swing was 0 or there
    // was no measured period at the anchor). Cleared at window rollover.
    let mut window_predicted = false;
    // Set by a transport Start/Continue: the next pulse waits until then, so
    // the Reset pulse and the Run gate (sent by the gatekeeper on that event)
    // lead the first tick by TICK_RESET_DELAY, as on the internal clock.
    let mut start_hold: Option<Instant> = None;
    let mut config = config;
    // The source that actually drives the clock. Equal to the configured
    // source, except under `Auto`, where it is whichever source `auto` picked
    // (`Internal` when none is live).
    let mut active_src = if selects_source(config.clock.clock_src) {
        ClockSrc::Internal
    } else {
        config.clock.clock_src
    };
    let mut auto = AutoSelector::new();

    // Hands the clock from `active_src` to another source (Auto only) without
    // a Stop, keeping the tick grid and the tick count continuous:
    // - ticks the old source owed between its last pulse and now are
    //   emitted at once, so the count doesn't fall behind the other gear;
    // - falling back to Internal keeps the tempo the old source was running
    //   at, on the old source's grid, instead of jumping to `internal_bpm`;
    // - the position in the swing window carries over to the new source.
    macro_rules! switch_active {
        ($new:expr) => {{
            let new_src: ClockSrc = $new;
            if new_src != active_src {
                let old_src = active_src;
                let swing = config.clock.swing_amount;
                let window_len = 2 * SWING_HALF_INTERVAL;
                let mut grid: Option<(Instant, u32, Duration)> = None;
                let mut midi_next = Instant::now();

                if old_src != ClockSrc::Internal && is_running {
                    if let (Some(lp), Some(period)) = (last_pulse, measured_ext_period) {
                        let old_ppqn = if auto_clock::is_analog(old_src) {
                            effective_ppqn(jack_ppqn(&config, old_src))
                        } else {
                            INTERNAL_PPQN
                        };
                        let tick_dur = ext_tick_duration(period, old_ppqn);
                        // When the next tick is due, and its index in the swing window.
                        let (mut next_time, mut idx) = if old_ppqn == INTERNAL_PPQN {
                            if window_predicted {
                                let left = (pending_emissions.len() as u32).min(window_len);
                                match pending_emissions.front() {
                                    Some(e) if left > 0 => (e.at, window_len - left),
                                    _ => (window_start_at + tick_dur * window_len, 0),
                                }
                            } else {
                                (lp + tick_dur, tick_in_window % window_len)
                            }
                        } else {
                            let t = pending_emissions.front().map(|e| e.at).unwrap_or(
                                if old_ppqn < INTERNAL_PPQN {
                                    lp + period
                                } else {
                                    lp + tick_dur
                                },
                            );
                            (t, 0)
                        };
                        midi_next = lp + tick_dur;

                        // Catch up the ticks owed so far, bounded to a beat.
                        let now = Instant::now();
                        let mut owed = 0;
                        while next_time <= now && owed < INTERNAL_PPQN {
                            clock_in_sender.send(ClockInEvent::MidiTick(old_src)).await;
                            clock_in_sender.send(ClockInEvent::Tick(old_src)).await;
                            Timer::after(CATCHUP_SPACING).await;
                            next_time += tick_dur;
                            midi_next += tick_dur;
                            idx = (idx + 1) % window_len;
                            owed += 1;
                        }
                        // Beyond the bound, skip rather than burst.
                        next_time = next_time.max(now);
                        midi_next = midi_next.max(now);
                        grid = Some((next_time, idx, tick_dur));
                    }
                }

                // Start tracking the new source from scratch.
                last_pulse = None;
                measured_ext_period = None;
                delta_history = [Duration::from_ticks(0); HISTORY_SIZE];
                history_idx = 0;
                pending_emissions.clear();
                ext_pulse_div_count = 0;
                window_predicted = false;
                start_hold = None;

                if let Some((next_time, idx, tick_dur)) = grid {
                    tick_in_window = idx;
                    current_tick_duration = tick_dur;
                    // Anchor the window so that tick `idx` lands on `next_time`.
                    let offset = swung_offset(idx, tick_dur, swing);
                    window_start_at = next_time.checked_sub(offset).unwrap_or(next_time);
                    next_tick_at = next_time;
                    next_midi_tick_at = midi_next;
                } else if new_src == ClockSrc::Internal {
                    // Nothing to carry over: start the internal grid fresh.
                    current_tick_duration =
                        bpm_to_clock_duration(config.clock.internal_bpm, INTERNAL_PPQN);
                    tick_in_window = 0;
                    window_start_at = Instant::now();
                    next_tick_at = window_start_at;
                    next_midi_tick_at = window_start_at;
                }
                // Internal -> external keeps `tick_in_window`: the first pulses
                // continue the swing window the internal clock was in.
                active_src = new_src;
                if new_src != ClockSrc::Internal {
                    // The new source may never send a pulse (a MIDI Start
                    // that is followed by silence): start its liveness
                    // deadline now, from the cold timeout.
                    next_tick_at = Instant::now() + ext_watchdog(true, new_src, None);
                } else {
                    // Run gate inputs were ignored while an external source
                    // drove the clock: the internal clock follows the gate
                    // again, so have each one report its level once more.
                    for (flag, changed) in RUN_GATE_IN.iter().zip(AUX_MODE_CHANGED.iter()) {
                        if flag.load(Ordering::Relaxed) {
                            changed.signal(());
                        }
                    }
                }
            }
        }};
    }

    // If clock was already running at startup (persisted state) with internal source,
    // inform the gatekeeper to synchronize its state.
    if is_running && active_src == ClockSrc::Internal {
        clock_in_sender
            .send(ClockInEvent::Start(ClockSrc::Internal))
            .await;
    }

    loop {
        // Timer future depends on mode:
        // - Internal + running: fire on swung tick schedule (`next_tick_at`)
        // - External + running: earliest of watchdog (`next_tick_at`) and the
        //   front of the pending-emission queue
        // - Otherwise: pend forever
        let is_auto = selects_source(config.clock.clock_src);
        let timer_fut = async {
            // Under Auto the liveness watchdog also runs while stopped, or a
            // dead MIDI source would keep the internal clock locked out.
            if !is_running && !(is_auto && active_src != ClockSrc::Internal) {
                core::future::pending::<()>().await;
                return;
            }
            if active_src == ClockSrc::Internal {
                Timer::at(next_tick_at.min(next_midi_tick_at)).await;
            } else if (last_pulse.is_some() && measured_ext_period.is_some()) || is_auto {
                // Watchdog is armed; also consider any pending emission
                // that may be due sooner.
                let deadline = pending_emissions
                    .front()
                    .map(|e| e.at.min(next_tick_at))
                    .unwrap_or(next_tick_at);
                Timer::at(deadline).await;
            } else if let Some(front) = pending_emissions.front() {
                // Measurement lost but queue still has emissions (edge case).
                Timer::at(front.at).await;
            } else {
                core::future::pending::<()>().await;
            }
        };

        match select4(
            config_receiver.changed(),
            transport_receiver.receive(),
            sync_engine_receiver.receive(),
            timer_fut,
        )
        .await
        {
            // Arm 1: Config changes
            Either4::First(new_config) => {
                if config.clock.clock_src != new_config.clock.clock_src {
                    // Source changed: reset external tracking state
                    last_pulse = None;
                    measured_ext_period = None;
                    delta_history = [Duration::from_ticks(0); HISTORY_SIZE];
                    history_idx = 0;
                    pending_emissions.clear();
                    tick_in_window = 0;
                    ext_pulse_div_count = 0;
                    window_predicted = false;
                    auto.reset();
                    active_src = if selects_source(new_config.clock.clock_src) {
                        ClockSrc::Internal
                    } else {
                        new_config.clock.clock_src
                    };

                    // Drop transport state to match the gatekeeper's behavior,
                    // which also resets is_running on source change.
                    if is_running {
                        set_running(&mut is_running, false);
                        spawner.spawn(store_clock_running(false)).ok();
                    }

                    if active_src == ClockSrc::Internal {
                        // Switching to internal (or to Auto, which starts there):
                        // recalculate tick duration from BPM
                        current_tick_duration =
                            bpm_to_clock_duration(new_config.clock.internal_bpm, INTERNAL_PPQN);
                        window_start_at = Instant::now();
                        next_midi_tick_at = window_start_at;
                    }
                } else if active_src == ClockSrc::Internal {
                    // BPM or swing change while on internal source. Compared
                    // against the old config, not `current_tick_duration`:
                    // after an Auto fallback the latter is the tempo held from
                    // the lost source, and unrelated settings must not snap it
                    // back to `internal_bpm`.
                    let new_tick_duration =
                        bpm_to_clock_duration(new_config.clock.internal_bpm, INTERNAL_PPQN);
                    let bpm_changed = config.clock.internal_bpm != new_config.clock.internal_bpm;
                    let swing_changed = config.clock.swing_amount != new_config.clock.swing_amount;

                    if bpm_changed {
                        current_tick_duration = new_tick_duration;
                    }

                    if is_running && (bpm_changed || swing_changed) {
                        // Recompute the next tick from the fixed window anchor.
                        // Keeping `window_start_at` put preserves the grid and
                        // the swing shape across live nudges.
                        next_tick_at = window_start_at
                            + swung_offset(
                                tick_in_window,
                                current_tick_duration,
                                new_config.clock.swing_amount,
                            );
                    }
                } else if jack_ppqn(&config, active_src) != jack_ppqn(&new_config, active_src) {
                    // External PPQN changed on the same source: drop scheduled
                    // emissions and re-anchor the phase counters. The measured
                    // pulse period stays valid — only its meaning in 24-PPQN
                    // ticks changed.
                    pending_emissions.clear();
                    tick_in_window = 0;
                    ext_pulse_div_count = 0;
                }

                config = new_config;
            }

            // Arm 2: Transport commands from UI (only effective for internal clock;
            // under Auto, only while no external source is driving the clock;
            // never under Analog, where the pulses are the transport)
            Either4::Second(cmd) => {
                if active_src != ClockSrc::Internal || config.clock.clock_src == ClockSrc::Analog {
                    continue;
                }

                let next_is_running = match cmd {
                    TransportCmd::Start => true,
                    TransportCmd::Stop => false,
                    TransportCmd::Toggle => !is_running,
                };

                if is_running != next_is_running {
                    if next_is_running {
                        // A fresh start runs at the configured tempo, not at one
                        // held over from a lost external source.
                        current_tick_duration =
                            bpm_to_clock_duration(config.clock.internal_bpm, INTERNAL_PPQN);
                        window_start_at =
                            Instant::now() + Duration::from_millis(TICK_RESET_DELAY as u64);
                        tick_in_window = 0;
                        next_tick_at = window_start_at;
                        next_midi_tick_at = window_start_at;
                        clock_in_sender
                            .send(ClockInEvent::Start(ClockSrc::Internal))
                            .await;
                    } else {
                        clock_in_sender
                            .send(ClockInEvent::Stop(ClockSrc::Internal))
                            .await;
                    }
                    set_running(&mut is_running, next_is_running);
                    spawner.spawn(store_clock_running(is_running)).ok();
                }
            }

            // Arm 3: Sync engine events (from ext pins and MIDI)
            Either4::Third(sync_event) => match sync_event {
                SyncEngineEvent::Transport(event) => {
                    let event_src = event.source();
                    // Under Auto, a MIDI Stop from the active source hands the
                    // clock back once the Stop itself has been handled below.
                    let mut released = false;
                    if is_auto {
                        if !auto_clock::is_candidate(event_src)
                            || !auto_available(&config, event_src)
                        {
                            continue;
                        }
                        let now_us = Instant::now().as_micros();
                        match event {
                            // A Start arrives before the first clock pulse, so
                            // it claims the clock by itself.
                            ClockInEvent::Start(_) | ClockInEvent::Continue(_) => {
                                auto.claim(event_src, now_us);
                            }
                            ClockInEvent::Stop(_) => {
                                auto.release(event_src);
                                released = event_src == active_src;
                            }
                            _ => {}
                        }
                        if !released {
                            let current = (active_src != ClockSrc::Internal).then_some(active_src);
                            let ext_running = is_running && active_src != ClockSrc::Internal;
                            let want = auto
                                .resolve(current, now_us, ext_running, |s| {
                                    auto_available(&config, s)
                                })
                                .unwrap_or(ClockSrc::Internal);
                            switch_active!(want);
                        }
                    }
                    // Only forward transport events that match the active clock source
                    if event_src != active_src && !released {
                        continue;
                    }
                    clock_in_sender.send(event).await;
                    match event {
                        ClockInEvent::Start(_) => {
                            set_running(&mut is_running, true);
                            // Fresh downbeat: drop any stale scheduled emissions
                            // and re-anchor the phase on the next pulse.
                            pending_emissions.clear();
                            tick_in_window = 0;
                            // Re-arm the watchdog from now: the previous
                            // deadline is anchored to the last pre-stop pulse
                            // and may already have elapsed, which would fire a
                            // spurious clock-lost Stop before the first
                            // resumed pulse arrives.
                            next_tick_at = Instant::now()
                                + ext_watchdog(is_auto, event_src, measured_ext_period);
                            ext_pulse_div_count = 0;
                            start_hold = Some(
                                Instant::now() + Duration::from_millis(TICK_RESET_DELAY as u64),
                            );
                        }
                        ClockInEvent::Continue(_) => {
                            set_running(&mut is_running, true);
                            // Same watchdog re-arm as Start.
                            next_tick_at = Instant::now()
                                + ext_watchdog(is_auto, event_src, measured_ext_period);
                            start_hold = Some(
                                Instant::now() + Duration::from_millis(TICK_RESET_DELAY as u64),
                            );
                        }
                        ClockInEvent::Stop(_) => {
                            set_running(&mut is_running, false);
                            start_hold = None;
                            pending_emissions.clear();
                            ext_pulse_div_count = 0;
                        }
                        ClockInEvent::Reset(_) => {
                            pending_emissions.clear();
                            tick_in_window = 0;
                            ext_pulse_div_count = 0;
                        }
                        _ => {}
                    }
                    if released {
                        let now_us = Instant::now().as_micros();
                        let ext_running = is_running && active_src != ClockSrc::Internal;
                        let want = auto
                            .resolve(None, now_us, ext_running, |s| auto_available(&config, s))
                            .unwrap_or(ClockSrc::Internal);
                        switch_active!(want);
                    }
                }
                SyncEngineEvent::Pulse { source, timestamp } => {
                    // Check if this pulse is from the reset source
                    if is_reset_jack(&config, source) {
                        clock_in_sender.send(ClockInEvent::Reset(source)).await;
                        pending_emissions.clear();
                        tick_in_window = 0;
                        ext_pulse_div_count = 0;
                        continue;
                    }

                    if is_auto {
                        // Every candidate's pulses feed its liveness, active or
                        // not, so a fallback decision has fresh data.
                        let now_us = timestamp.as_micros();
                        if !auto_available(&config, source) || !auto.on_pulse(source, now_us) {
                            continue;
                        }
                        // With the clock stopped there is nothing to protect
                        // from stray edges, and every pulse not followed puts
                        // the downbeat that much late: take the first one.
                        if auto_clock::is_analog(source) && !is_running {
                            auto.claim(source, now_us);
                        }
                        let current = (active_src != ClockSrc::Internal).then_some(active_src);
                        let ext_running = is_running && active_src != ClockSrc::Internal;
                        let want = auto
                            .resolve(current, now_us, ext_running, |s| auto_available(&config, s))
                            .unwrap_or(ClockSrc::Internal);
                        switch_active!(want);
                    }
                    // Only process pulses from the active clock source
                    if source != active_src {
                        continue;
                    }

                    // Debounce: discard pulses that arrive too quickly. Only applies
                    // to analog clock-in pins (which can bounce on a switching edge);
                    // MIDI clock is already digital and arrives in bursty USB packets,
                    // so debouncing it would silently drop legitimate ticks at high BPM.
                    let is_analog =
                        matches!(source, ClockSrc::Atom | ClockSrc::Meteor | ClockSrc::Cube);
                    if is_analog {
                        if let Some(last) = last_pulse {
                            if timestamp.duration_since(last) < DEBOUNCE_THRESHOLD {
                                continue;
                            }
                        }
                        // Analog clock sources have no transport of their own —
                        // incoming pulses *are* the transport. Re-arm the running
                        // state (and with it the watchdog and emission timer)
                        // when pulses appear or resume after a watchdog stop.
                        if !is_running {
                            set_running(&mut is_running, true);
                            spawner.spawn(store_clock_running(true)).ok();
                        }
                    }

                    // Frequency tracking: rolling average of raw pulse
                    // intervals. Done before any scheduling so this pulse's
                    // own interval informs the interpolation below.
                    if let Some(last) = last_pulse {
                        let delta = timestamp.duration_since(last);
                        delta_history[history_idx] = delta;
                        history_idx = (history_idx + 1) % HISTORY_SIZE;

                        let mut sum: u64 = 0;
                        let mut count: u32 = 0;
                        for d in &delta_history {
                            if d.as_ticks() > 0 {
                                sum += d.as_ticks();
                                count += 1;
                            }
                        }
                        if count > 0 {
                            let avg = Duration::from_ticks(sum / count as u64);
                            current_tick_duration = avg;
                            measured_ext_period = Some(avg);
                        }
                    }
                    last_pulse = Some(timestamp);

                    // First pulse after a MIDI Start/Continue: hold it back until
                    // TICK_RESET_DELAY after the transport event. A past instant
                    // returns at once, so only a pulse that follows closely waits.
                    if let Some(until) = start_hold.take() {
                        Timer::at(until).await;
                    }

                    // MIDI TimingClock is 24 PPQN by definition; the configured
                    // external PPQN only applies to the analog inputs.
                    let ext_ppqn = if is_analog {
                        effective_ppqn(jack_ppqn(&config, source))
                    } else {
                        INTERNAL_PPQN
                    };

                    if ext_ppqn == INTERNAL_PPQN {
                        // Window-relative scheduling on external 24 PPQN:
                        //
                        // - At `tick_in_window == 0` (window anchor), anchor the
                        //   window to this pulse and, if we have a measured period
                        //   and non-zero swing, pre-schedule all `2H` emissions
                        //   for the window using `swung_offset`. This lets
                        //   negative swing emit *earlier* than the unswung grid
                        //   without any latency buffer, because we know where
                        //   every tick in the window will land the moment we
                        //   anchor it.
                        // - Mid-window pulses are consumed for measurement and
                        //   watchdog only; their emissions were already queued at
                        //   window start.
                        // - On `S = 0` or before the period has been measured,
                        //   fall back to straight passthrough — forward every
                        //   pulse immediately, no queue. This also covers the
                        //   first window after Start / Reset / source change,
                        //   which has no prior period to base a prediction on.

                        // Forward every raw pulse as an unswung MIDI clock tick.
                        clock_in_sender.send(ClockInEvent::MidiTick(source)).await;

                        let swing = config.clock.swing_amount;
                        if tick_in_window == 0 {
                            // Window anchor: decide the mode for this whole
                            // window based on the state *right now*, and stick
                            // with it until the next anchor.
                            window_start_at = timestamp;
                            match measured_ext_period {
                                Some(t) if swing != 0 => {
                                    // Pre-schedule all 2H emissions for the window.
                                    for i in 0..(2 * SWING_HALF_INTERVAL) {
                                        let emission = window_start_at + swung_offset(i, t, swing);
                                        // Belt-and-braces monotonicity guard
                                        // against any stale entries still sitting
                                        // in the queue from a prior window that
                                        // straddled a tempo transition.
                                        let clamped = match pending_emissions.back() {
                                            Some(back) if emission < back.at => back.at,
                                            _ => emission,
                                        };
                                        if pending_emissions.is_full() {
                                            pending_emissions.pop_front();
                                        }
                                        let _ = pending_emissions.push_back(PendingEmission {
                                            at: clamped,
                                            send_midi: false,
                                        });
                                    }
                                    window_predicted = true;
                                }
                                _ => {
                                    // No prediction — straight passthrough for
                                    // the anchor pulse and the rest of this
                                    // window, even if swing or the measured
                                    // period change mid-window. The next window
                                    // picks the mode fresh.
                                    clock_in_sender.send(ClockInEvent::Tick(source)).await;
                                    window_predicted = false;
                                }
                            }
                        } else if !window_predicted {
                            // Mid-window pulse under an unpredicted window —
                            // forward it straight.
                            clock_in_sender.send(ClockInEvent::Tick(source)).await;
                        }
                        // else: mid-window pulse under an active prediction —
                        // emission is already queued, nothing to do here.

                        tick_in_window += 1;
                        if tick_in_window >= 2 * SWING_HALF_INTERVAL {
                            tick_in_window = 0;
                        }
                    } else if ext_ppqn < INTERNAL_PPQN {
                        // Clock multiplier: each pulse anchors `mult` internal
                        // 24-PPQN ticks. The on-pulse tick fires immediately —
                        // real pulses are ground truth, so the grid re-locks
                        // phase on every pulse regardless of tempo changes —
                        // and the remaining ticks are interpolated across the
                        // measured pulse period. Swing is not applied to
                        // multiplied clocks.
                        let mult = (INTERNAL_PPQN / ext_ppqn) as u32;

                        if pending_emissions.is_empty() {
                            // On time or late (tempo slowed): the grid simply
                            // stretches until the pulse lands.
                            clock_in_sender.send(ClockInEvent::MidiTick(source)).await;
                            clock_in_sender.send(ClockInEvent::Tick(source)).await;
                        } else {
                            // Early pulse (tempo sped up): re-time the unfired
                            // interpolated ticks to fire in quick succession
                            // *before* this pulse's own tick, so the tick count
                            // at every pulse stays exactly `k * mult`. Spaced
                            // CATCHUP_SPACING apart so the burst cannot overflow
                            // the pubsub backlog of slow subscribers.
                            let stale = pending_emissions.len() as u32;
                            pending_emissions.clear();
                            for i in 0..=stale {
                                let _ = pending_emissions.push_back(PendingEmission {
                                    at: timestamp + CATCHUP_SPACING * i,
                                    send_midi: true,
                                });
                            }
                        }

                        // Interpolate the rest of the pulse period. Before the
                        // first measurement only on-pulse ticks fire (mirrors
                        // the unpredicted-window fallback above).
                        if let Some(period) = measured_ext_period {
                            let tick24 = period / mult;
                            for i in 1..mult {
                                let emission = timestamp + tick24 * i;
                                // Monotonicity guard against catch-up entries
                                // still ahead of the interpolated schedule.
                                let at = match pending_emissions.back() {
                                    Some(back) if emission < back.at => back.at,
                                    _ => emission,
                                };
                                let _ = pending_emissions.push_back(PendingEmission {
                                    at,
                                    send_midi: true,
                                });
                            }
                        }
                    } else {
                        // Clock divider: the external clock runs above 24 PPQN;
                        // forward every `div`-th pulse as one internal tick
                        // (plus its MIDI clock tick), starting with the first
                        // pulse after a reset so the downbeat stays anchored.
                        let div = (ext_ppqn / INTERNAL_PPQN) as u32;
                        if ext_pulse_div_count == 0 {
                            clock_in_sender.send(ClockInEvent::MidiTick(source)).await;
                            clock_in_sender.send(ClockInEvent::Tick(source)).await;
                        }
                        ext_pulse_div_count += 1;
                        if ext_pulse_div_count >= div {
                            ext_pulse_div_count = 0;
                        }
                    }

                    // Schedule watchdog: if no pulse arrives within the watchdog window,
                    // declare external clock lost. Auto uses the much tighter,
                    // period-relative timeout: losing a source there hands the
                    // clock over (or stops it, for an analog source with no
                    // successor).
                    next_tick_at = timestamp + ext_watchdog(is_auto, source, measured_ext_period);
                }
            },

            // Arm 4: Timer fired
            Either4::Fourth(_) => {
                if active_src == ClockSrc::Internal && is_running {
                    let now = Instant::now();
                    // Unswung MIDI clock: fires at the nominal (straight) cadence
                    if now >= next_midi_tick_at {
                        clock_in_sender
                            .send(ClockInEvent::MidiTick(ClockSrc::Internal))
                            .await;
                        next_midi_tick_at += current_tick_duration;
                    }
                    // Swung internal tick: fires at the swing-adjusted time
                    if now >= next_tick_at {
                        clock_in_sender
                            .send(ClockInEvent::Tick(ClockSrc::Internal))
                            .await;
                        tick_in_window += 1;
                        if tick_in_window >= 2 * SWING_HALF_INTERVAL {
                            tick_in_window = 0;
                            window_start_at += current_tick_duration * (2 * SWING_HALF_INTERVAL);
                        }
                        next_tick_at = window_start_at
                            + swung_offset(
                                tick_in_window,
                                current_tick_duration,
                                config.clock.swing_amount,
                            );
                    }
                } else if active_src != ClockSrc::Internal && (is_running || is_auto) {
                    // External: either a pending emission is due, or the
                    // watchdog fired (external clock lost).
                    let now = Instant::now();
                    let popped = if let Some(&PendingEmission { at, send_midi }) =
                        pending_emissions.front()
                    {
                        if at <= now {
                            pending_emissions.pop_front();
                            if send_midi {
                                clock_in_sender
                                    .send(ClockInEvent::MidiTick(active_src))
                                    .await;
                            }
                            clock_in_sender.send(ClockInEvent::Tick(active_src)).await;
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    };

                    // Under Auto the deadline also covers a source that claimed
                    // the clock (MIDI Start) and never sent a pulse.
                    if !popped && (last_pulse.is_some() || is_auto) && now >= next_tick_at {
                        if is_auto {
                            // Auto: the source is gone. Pick its successor first,
                            // while the clock still counts as running, so a live
                            // source takes over the running clock.
                            let lost = active_src;
                            auto.expire(lost);
                            let want = auto
                                .resolve(None, now.as_micros(), is_running, |s| {
                                    auto_available(&config, s)
                                })
                                .unwrap_or(ClockSrc::Internal);
                            if want == ClockSrc::Internal
                                && (auto_clock::is_analog(lost) || last_pulse.is_none())
                            {
                                // Analog clocks have no transport of their own:
                                // when the pulses stop and nothing else is
                                // live, the clock stops, as with a fixed analog
                                // source. The same goes for a MIDI Start that
                                // never produced a pulse: there is no tempo to
                                // carry over. The internal clock is then free
                                // to be started again from the UI (Scene + Shift).
                                clock_in_sender.send(ClockInEvent::Stop(lost)).await;
                                set_running(&mut is_running, false);
                                spawner.spawn(store_clock_running(false)).ok();
                            }
                            // A lost MIDI source hands over without stopping;
                            // the tick grid carries over.
                            switch_active!(want);
                        } else {
                            // Watchdog: external clock lost
                            clock_in_sender
                                .send(ClockInEvent::Stop(config.clock.clock_src))
                                .await;
                            last_pulse = None;
                            set_running(&mut is_running, false);
                            pending_emissions.clear();
                            tick_in_window = 0;
                            ext_pulse_div_count = 0;
                            spawner.spawn(store_clock_running(false)).ok();
                        }
                    }
                }
            }
        }
    }
}

#[embassy_executor::task]
async fn run_clock_sources(aux_inputs: AuxInputs) {
    let (atom_pin, meteor_pin, hexagon_pin) = aux_inputs;
    let atom = Input::new(atom_pin, Pull::Up);
    let meteor = Input::new(meteor_pin, Pull::Up);
    let cube = Input::new(hexagon_pin, Pull::Up);

    let engine_fut = run_unified_clock_engine();
    let atom_fut = super::voct_freq::aux_pin_loop(atom, ClockSrc::Atom, 0);
    let meteor_fut = super::voct_freq::aux_pin_loop(meteor, ClockSrc::Meteor, 1);
    let cube_fut = super::voct_freq::aux_pin_loop(cube, ClockSrc::Cube, 2);

    join4(engine_fut, atom_fut, meteor_fut, cube_fut).await;
}
