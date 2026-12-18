// TB-3PO: TB-303 style acid pattern generator for Faderpunk
// Port of the TB-3PO Hemisphere applet by Logarhythm/djphazer
// Copyright (c) 2020, Logarhythm (original C++ implementation, MIT licensed)

use embassy_futures::{
    join::{join, join5},
    select::{select, select3},
};
use embassy_sync::{blocking_mutex::raw::NoopRawMutex, signal::Signal};
use heapless::Vec;
use serde::{Deserialize, Serialize};

use libfp::{
    ext::FromValue, latch::LatchLayer, utils::apply_slide, AppIcon, Brightness, ClockDivision,
    Color, Config, Curve, MidiChannel, MidiNote, MidiOut, Param, Range, ShowIf, Value, VoltPerOct,
    APP_MAX_PARAMS,
};

use crate::app::{
    pitch_as_counts, App, AppParams, AppStorage, ClockEvent, Global, Led, LedMode, ManagedStorage,
    ParamStore, SceneEvent,
};

pub const CHANNELS: usize = 3;
pub const PARAMS: usize = 4;

const MAX_STEPS: usize = 32;

// Center pitch hint for quantizer input (midpoint of 0–4095 ≈ C5 at 0V=C0)
const CENTER_CV: u16 = 2048;

pub static CONFIG: Config<PARAMS> = Config::new(
    "TB-3PO",
    "TB-303 acid pattern generator",
    Color::Orange,
    AppIcon::SoftRandom,
)
.add_param_if(
    Param::MidiChannel {
        name: "MIDI Channel",
    },
    ShowIf::on(1),
)
.add_param(Param::MidiOut)
.add_param(Param::Color {
    name: "Color",
    variants: &[
        Color::Orange,
        Color::Green,
        Color::Cyan,
        Color::Pink,
        Color::Violet,
    ],
})
.add_param(Param::VoltPerOct);

pub struct Params {
    midi_channel: MidiChannel,
    midi_out: MidiOut,
    color: Color,
    vpo: VoltPerOct,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            midi_channel: MidiChannel::default(),
            midi_out: MidiOut::default(),
            color: Color::Orange,
            vpo: VoltPerOct::Standard,
        }
    }
}

impl AppParams for Params {
    fn from_values(values: &[Value]) -> Option<Self> {
        if values.len() < PARAMS {
            return None;
        }
        Some(Self {
            midi_channel: MidiChannel::from_value(values[0]),
            midi_out: MidiOut::from_value(values[1]),
            color: Color::from_value(values[2]),
            vpo: VoltPerOct::from_value(values[3]),
        })
    }

    fn to_values(&self) -> Vec<Value, APP_MAX_PARAMS> {
        let mut vec = Vec::new();
        vec.push(self.midi_channel.into()).unwrap();
        vec.push(self.midi_out.into()).unwrap();
        vec.push(self.color.into()).unwrap();
        vec.push(self.vpo.into()).unwrap();
        vec
    }
}

#[derive(Serialize, Deserialize)]
pub struct Storage {
    seed: u16,
    density_fader: u16,   // 0–4095 → density 0–14
    length_fader: u16,    // 0–4095 → num_steps 1–32
    transpose_fader: u16, // 0–4095 → transpose −24..+24 semitones
    octave_fader: u16,    // 0–4095 → octave offset −4..+4 (shift + fader 3)
    res_saved: u16,       // 0–4095 → index into RESOLUTION table (8 segments of 512)
    #[serde(default)]
    muted: bool,
    no_accents: bool,
}

impl Default for Storage {
    fn default() -> Self {
        Self {
            seed: 0xABCD,
            density_fader: 2048,   // density 7 (center)
            length_fader: 1920,    // 16 steps (falls in the deadzone flat zone)
            transpose_fader: 2048, // 0 semitones
            octave_fader: 2048,    // 0 octave offset
            res_saved: 2048,       // index 4 → RESOLUTION[4] = 6 (16th notes)
            muted: false,
            no_accents: false,
        }
    }
}

impl AppStorage for Storage {}

// --- Acid Pattern Data ---

#[derive(Copy, Clone)]
struct AcidPattern {
    gates: u32,
    slides: u32,
    accents: u32,
    oct_ups: u32,
    oct_downs: u32,
    notes: [u8; MAX_STEPS], // pitch index (scale degree 0–8)
}

impl Default for AcidPattern {
    fn default() -> Self {
        Self {
            gates: 0,
            slides: 0,
            accents: 0,
            oct_ups: 0,
            oct_downs: 0,
            notes: [0; MAX_STEPS],
        }
    }
}

// --- Deterministic PRNG (Xorshift32) ---

fn xorshift32(state: &mut u32) -> u32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state
}

fn rand_below(state: &mut u32, max: u32) -> u32 {
    if max == 0 {
        return 0;
    }
    xorshift32(state) % max
}

fn rand_bit(state: &mut u32, prob_pct: u32) -> bool {
    rand_below(state, 100) < prob_pct
}

// --- Pattern Generation ---

fn generate_pattern(seed: u16, density: u8) -> AcidPattern {
    let density = density.min(14);
    let on_off_dens = (density as i8 - 7).unsigned_abs(); // 0–7; 7 = most gates
    let pitch_change_dens = density.min(8); // 0–8 pitch variety

    // Phase 1: Pitch content (seeded with seed+1)
    let mut rng: u32 = (seed as u32).wrapping_add(1).max(1);

    let available_pitches: u32 = match pitch_change_dens {
        0 => 0,
        1 => 1,
        d => d as u32 - 1,
    };

    let mut notes = [0u8; MAX_STEPS];
    let mut oct_ups: u32 = 0;
    let mut oct_downs: u32 = 0;

    for s in 0..MAX_STEPS {
        let repeat_prob = 50u32.saturating_sub(pitch_change_dens as u32 * 6);
        if s > 0 && rand_bit(&mut rng, repeat_prob) {
            // Repeat previous note; oct shift bits are NOT updated on repeats (matches original)
            notes[s] = notes[s - 1];
        } else {
            notes[s] = rand_below(&mut rng, available_pitches + 1) as u8;
            // Octave shift: 40% chance of up or down (accumulated by left-shift, matches original)
            oct_ups <<= 1;
            oct_downs <<= 1;
            let coinflip = rand_below(&mut rng, 200);
            if coinflip < 80 {
                if coinflip & 1 == 1 {
                    oct_ups |= 1;
                } else {
                    oct_downs |= 1;
                }
            }
        }
    }

    // Phase 2: Gates / slides / accents (seeded with seed+2)
    let mut rng: u32 = (seed as u32).wrapping_add(2).max(1);

    // At on_off_dens=7: dens_prob=108 (always gate). At 0: dens_prob=10 (very sparse)
    let dens_prob = 10 + on_off_dens as u32 * 14;

    let mut gates: u32 = 0;
    let mut slides: u32 = 0;
    let mut accents: u32 = 0;
    let mut latest_slide = false;
    let mut latest_accent = false;

    for _ in 0..MAX_STEPS {
        // All bit-fields accumulated left-to-right; step N lives at bit (31−N) after 32 iters,
        // but is read back at bit N via step_is_* — this matches the original's behaviour.
        gates = (gates << 1) | rand_bit(&mut rng, dens_prob) as u32;

        let new_slide = rand_bit(&mut rng, if latest_slide { 10 } else { 18 });
        slides = (slides << 1) | new_slide as u32;
        latest_slide = new_slide;

        let new_accent = rand_bit(&mut rng, if latest_accent { 7 } else { 16 });
        accents = (accents << 1) | new_accent as u32;
        latest_accent = new_accent;
    }

    AcidPattern {
        gates,
        slides,
        accents,
        oct_ups,
        oct_downs,
        notes,
    }
}

fn step_is_gated(p: &AcidPattern, step: u8) -> bool {
    (p.gates >> step) & 1 != 0
}

fn step_is_slid(p: &AcidPattern, step: u8) -> bool {
    (p.slides >> step) & 1 != 0
}

fn step_is_accent(p: &AcidPattern, step: u8) -> bool {
    (p.accents >> step) & 1 != 0
}

fn step_is_oct_up(p: &AcidPattern, step: u8) -> bool {
    (p.oct_ups >> step) & 1 != 0
}

fn step_is_oct_down(p: &AcidPattern, step: u8) -> bool {
    (p.oct_downs >> step) & 1 != 0
}

/// Raw pitch CV for a step before quantising (in ±5V counts 0–4095).
fn raw_pitch_cv(p: &AcidPattern, step: u8, transpose: i16, vpo: VoltPerOct) -> u16 {
    let oct = vpo.counts_per_oct() as i32;
    let semi = oct / 12;
    let note = p.notes[step as usize] as i32;
    let cv = CENTER_CV as i32
        + note * semi
        + if step_is_oct_up(p, step) {
            oct
        } else if step_is_oct_down(p, step) {
            -oct
        } else {
            0
        }
        + transpose as i32 * semi;
    cv.clamp(0, 4095) as u16
}

/// Fixed 303-style slide coefficient: `libfp::utils::rc_coeff(21.0)` ≈ 0.0465
/// → ~100 ms time constant. `rc_coeff` isn't const-evaluable, so the value is inlined.
const SLIDE_COEFF: f32 = 0.0465_f32;

/// Maps the length fader (0–4095) to a step count (1–32). Runs through
/// `Curve::Deadzone` first so the fader's center flat zone reliably lands on
/// 16 steps instead of drifting between 15/16/17 as the fader wobbles.
fn length_fader_to_num_steps(length_fader: u16) -> u8 {
    (Curve::Deadzone.at(length_fader) as u32 * 31 / 4095 + 1) as u8
}

/// Maps the transpose (±24 semitones) and octave (±4 octaves) faders to a
/// combined semitone transpose. Each runs through `Curve::Deadzone` first so
/// its center flat zone reliably lands on exactly 0 instead of drifting
/// near it.
fn transpose_semitones(transpose_fader: u16, octave_fader: u16) -> i16 {
    let semi = Curve::Deadzone.at(transpose_fader) as i32 * 48 / 4095 - 24;
    let oct = Curve::Deadzone.at(octave_fader) as i32 * 8 / 4095 - 4;
    (semi + oct * 12) as i16
}

// --- Embassy Task ---

#[embassy_executor::task(pool_size = 16 / CHANNELS)]
pub async fn wrapper(app: App<CHANNELS>, exit_signal: &'static Signal<NoopRawMutex, bool>) {
    let param_store = ParamStore::<Params>::new(app.app_id, app.layout_id, Params::default());
    let storage = ManagedStorage::<Storage>::new(app.app_id, app.layout_id);

    param_store.load().await;
    storage.load().await;

    let app_loop = async {
        loop {
            select3(
                run(&app, &param_store, &storage),
                param_store.param_handler(),
                storage.saver_task(),
            )
            .await;
        }
    };

    select(app_loop, app.exit_handler(exit_signal)).await;
}

pub async fn run(
    app: &App<CHANNELS>,
    params: &ParamStore<Params>,
    storage: &ManagedStorage<Storage>,
) {
    let pitch_range = Range::_0_10V;
    let accent_range = Range::_0_5V;

    let (midi_out, midi_chan, led_color, vpo) =
        params.query(|p| (p.midi_out, p.midi_channel, p.color, p.vpo));

    let buttons = app.use_buttons();
    let faders = app.use_faders();
    let leds = app.use_leds();
    let quantizer = app.use_quantizer(pitch_range, vpo, false);
    let midi = app.use_midi_output(midi_out, midi_chan, false);

    let pitch_out = app.make_out_jack(0, pitch_range).await;
    let gate_out = app.make_gate_jack(1, 4095).await;
    let accent_out = app.make_out_jack(2, accent_range).await;

    // Subscribe only after the jacks are configured: reconfiguring them takes
    // a while, and ticks published meanwhile would otherwise be queued and
    // replayed in one burst on spawn, compressing the tick-counted gates.
    let mut clock = app.use_clock();

    // Clock resolution table: 24-ppqn divisors ordered slow → fast.
    // Fader 0 is split into 8 equal segments (0–511, 512–1023, …), each selecting one entry.
    // Default res_saved=2048 → index 4 → div=6 (16th notes, matching original ClockDivision::_6).
    //   idx:  0    1   2   3   4  5  6  7
    //   div: [96,  48, 24, 12,  6, 4, 3, 2]
    //   note: 1    ½   ¼   8th 16th 16t 32nd fast
    let resolution: [usize; 8] = [96, 48, 24, 12, 6, 4, 3, 2];

    // --- Runtime-only globals (not mirrored in storage) ---
    let step_glob: Global<u8> = app.make_global(0);
    let pattern_glob: Global<AcidPattern> = app.make_global(AcidPattern::default());
    // slide_target holds quantised CV counts; output_task interpolates toward it
    let slide_target_glob: Global<u16> = app.make_global(CENTER_CV);
    let slide_active_glob: Global<bool> = app.make_global(false);
    let gate_off_ticks_glob: Global<usize> = app.make_global(0);
    let gate_active_glob: Global<bool> = app.make_global(false);
    let accent_active_glob: Global<bool> = app.make_global(false);
    let last_midi_note_glob: Global<MidiNote> = app.make_global(MidiNote::default());
    // Signals fader_task → clock_task that density changed and pattern needs regenerating
    let regen_pending_glob: Global<bool> = app.make_global(false);
    // Last tick number seen by clock_task; read by button_task for reseeding.
    let ticks_glob: Global<u64> = app.make_global(0);
    // Current clock divisor (raw 24-PPQN units); updated by fader_task via resolution table
    let (init_res, init_density_fader, init_seed) =
        storage.query(|s| (s.res_saved, s.density_fader, s.seed));
    let div_glob: Global<usize> = app.make_global(resolution[init_res as usize / 512]);
    // Active latch layer for fader 0: Main = density, Third = clock resolution
    let latch_layer_glob: Global<LatchLayer> = app.make_global(LatchLayer::Main);

    // --- Initialise pattern from storage ---
    let init_density = (init_density_fader as u32 * 14 / 4095) as u8;
    pattern_glob.set(generate_pattern(init_seed, init_density));
    leds.set(0, Led::Button, led_color, Brightness::Mid);

    // Fader latches for smooth takeover
    let mut latches: [libfp::latch::AnalogLatch; CHANNELS] =
        core::array::from_fn(|i| app.make_latch(faders.get_value_at(i)));

    // Phase reset: step 0, no slide, gate/accent low, held MIDI note released.
    let reset_state = || async {
        step_glob.set(0);
        slide_active_glob.set(false);
        gate_off_ticks_glob.set(0);
        gate_active_glob.set(false);
        gate_out.set_low().await;
        midi.send_note_off(last_midi_note_glob.get()).await;
        accent_out.set_value(0);
    };

    // --- Clock task: step advance, quantise pitch, fire gate ---
    let clock_task = async {
        // Same reset as ClockEvent::Reset, once at spawn, so the app always
        // starts from a known state (gate low, no note held) instead of only
        // after the clock has been stopped/started once.
        reset_state().await;

        loop {
            match clock.wait_for_event(ClockDivision::_1).await {
                ClockEvent::Tick(tick) => {
                    ticks_glob.set(tick);
                    let clkn = tick as usize;
                    let div = div_glob.get();
                    let in_res_mode = latch_layer_glob.get() == LatchLayer::Third;

                    // Gate-off tick countdown: runs on every raw PPQN tick for
                    // exact 50% duty cycle regardless of tempo or jitter.
                    let ticks_remaining = gate_off_ticks_glob.get();
                    if ticks_remaining > 0 {
                        let new_ticks = ticks_remaining - 1;
                        gate_off_ticks_glob.set(new_ticks);
                        if new_ticks == 0 {
                            let pattern = pattern_glob.get();
                            let step = step_glob.get();
                            if !step_is_slid(&pattern, step) {
                                gate_active_glob.set(false);
                                gate_out.set_low().await;
                                midi.send_note_off(last_midi_note_glob.get()).await;
                                accent_out.set_value(0);
                            }
                        }
                    }

                    // Division LED: flash on at step boundary, off at half-cycle.
                    // Orange = triplet (16th/32nd-triplet divisors 4 and 2), Blue = straight
                    // (power-of-2-of-a-beat divisors 96/48/24/12/6/3), matching the
                    // orange-triplet/blue-straight convention used by the other clocked apps.
                    if in_res_mode {
                        if clkn.is_multiple_of(div) {
                            let color = if matches!(div, 2 | 4 | 8 | 16) {
                                Color::Orange
                            } else {
                                Color::Blue
                            };
                            leds.set(0, Led::Bottom, color, Brightness::High);
                        } else if clkn % div == (div / 2).max(1) {
                            leds.unset(0, Led::Bottom);
                        }
                    }

                    if !clkn.is_multiple_of(div) {
                        continue;
                    }

                    let pattern = pattern_glob.get();
                    let (num_steps, no_accents, muted, transpose) = storage.query(|s| {
                        (
                            length_fader_to_num_steps(s.length_fader),
                            s.no_accents,
                            s.muted,
                            transpose_semitones(s.transpose_fader, s.octave_fader),
                        )
                    });

                    // Derive step from absolute tick counter — phase-locked to clock.
                    // clkn == 0 means first tick after a Reset; treat as no previous step.
                    let step = (clkn / div % num_steps as usize) as u8;
                    let prev_step = if clkn == 0 {
                        None
                    } else {
                        Some((step as usize + num_steps as usize - 1) % num_steps as usize)
                    };
                    step_glob.set(step);

                    let is_gated = step_is_gated(&pattern, step);
                    let is_slid_prev = prev_step
                        .map(|p| step_is_slid(&pattern, p as u8))
                        .unwrap_or(false);
                    let is_accent = !no_accents && step_is_accent(&pattern, step);
                    let target_raw = raw_pitch_cv(&pattern, step, transpose, vpo);

                    // Pitch / slide
                    if is_slid_prev {
                        // Glide: output_task will interpolate toward new target
                        let out = quantizer.get_quantized_note(target_raw).await;
                        slide_target_glob.set(pitch_as_counts(out, pitch_range, vpo));
                        slide_active_glob.set(true);
                    } else if is_gated {
                        // Snap to new pitch
                        let out = quantizer.get_quantized_note(target_raw).await;
                        let counts = pitch_as_counts(out, pitch_range, vpo);
                        slide_target_glob.set(counts);
                        slide_active_glob.set(false);
                    }

                    // Gate / MIDI
                    if is_gated || is_slid_prev {
                        if muted {
                            // Muted: don't sound a new note, but still resolve
                            // any gate/note left open by a prior slide step —
                            // the duty-cycle countdown above only turns the
                            // gate off on non-slid steps, so this retrigger
                            // point is otherwise the only place that off is
                            // ever sent.
                            if gate_active_glob.get() {
                                gate_active_glob.set(false);
                                gate_out.set_low().await;
                                midi.send_note_off(last_midi_note_glob.get()).await;
                                accent_out.set_value(0);
                            }
                        } else {
                            accent_active_glob.set(is_accent);

                            // Quantise for MIDI note (use target pitch for note identity)
                            let out = quantizer.get_quantized_note(target_raw).await;
                            let note = out.as_midi();

                            midi.send_note_off(last_midi_note_glob.get()).await;
                            let velocity = if is_accent { 4095 } else { 2048 };
                            midi.send_note_on(note, velocity).await;
                            last_midi_note_glob.set(note);

                            gate_out.set_high().await;
                            gate_active_glob.set(true);
                            accent_out.set_value(if is_accent { 4095 } else { 0 });
                            gate_off_ticks_glob.set((div / 2).max(1));
                        }
                    }

                    // Apply any pending pattern regeneration (density changed since last tick)
                    if regen_pending_glob.get() {
                        let (s, df) = storage.query(|s| (s.seed, s.density_fader));
                        let d = (df as u32 * 14 / 4095) as u8;
                        pattern_glob.set(generate_pattern(s, d));
                        regen_pending_glob.set(false);
                    }
                }

                ClockEvent::Reset => reset_state().await,

                ClockEvent::Stop => {
                    gate_off_ticks_glob.set(0);
                    gate_active_glob.set(false);
                    gate_out.set_low().await;
                    midi.send_note_off(last_midi_note_glob.get()).await;
                    accent_out.set_value(0);
                }

                _ => {}
            }
        }
    };

    // --- Output task: pitch slide + gate-off timing ---
    let output_task = async {
        // Slide tracks quantised counts directly — no re-quantisation during glide
        // (matches original TB3PO which outputs the sliding raw CV without re-snapping)
        let mut glide_current: f32 = CENTER_CV as f32;

        loop {
            app.delay_millis(1).await;

            // Pitch slide interpolation — frozen while muted
            if !storage.query(|s| s.muted) {
                let target = slide_target_glob.get() as f32;
                if slide_active_glob.get() {
                    glide_current = apply_slide(glide_current, target, SLIDE_COEFF);
                    if (glide_current - target).abs() < 0.5 {
                        glide_current = target;
                        slide_active_glob.set(false);
                    }
                } else {
                    glide_current = target;
                }
                pitch_out.set_value(glide_current as u16);
            }
        }
    };

    // --- Latch-layer polling task: B0 held → fader 0 controls resolution ---
    let layer_task = async {
        let mut prev_in_res = false;
        loop {
            app.delay_millis(1).await;
            let in_res = buttons.is_button_pressed(0) && !buttons.is_shift_pressed();
            // When leaving res mode, clear the division flash LED
            if prev_in_res && !in_res {
                leds.unset(0, Led::Bottom);
            }
            prev_in_res = in_res;
            latch_layer_glob.set(if in_res {
                LatchLayer::Third
            } else {
                LatchLayer::Main
            });
        }
    };

    // --- Fader task ---
    let fader_task = async {
        loop {
            let chan = faders.wait_for_any_change().await;

            // Fader 0: Main = density, Third (B0 held) = clock resolution
            // Fader 2: Main = semitone transpose, Alt (shift held) = octave transpose
            // Fader 1: always Main
            let latch_layer = if chan == 0 {
                latch_layer_glob.get()
            } else if chan == 2 && buttons.is_shift_pressed() {
                LatchLayer::Alt
            } else {
                LatchLayer::Main
            };

            let target_value = match (chan, latch_layer) {
                (0, LatchLayer::Third) => storage.query(|s| s.res_saved),
                (0, _) => storage.query(|s| s.density_fader),
                (1, _) => storage.query(|s| s.length_fader),
                (2, LatchLayer::Alt) => storage.query(|s| s.octave_fader),
                (2, _) => storage.query(|s| s.transpose_fader),
                _ => continue,
            };

            if let Some(val) =
                latches[chan].update(faders.get_value_at(chan), latch_layer, target_value)
            {
                match (chan, latch_layer) {
                    (0, LatchLayer::Third) => {
                        div_glob.set(resolution[val as usize / 512]);
                        storage.modify_and_save(|s| s.res_saved = val);
                    }
                    (0, _) => {
                        storage.modify_and_save(|s| s.density_fader = val);
                        regen_pending_glob.set(true);
                    }
                    (1, _) => {
                        storage.modify_and_save(|s| s.length_fader = val);
                    }
                    (2, LatchLayer::Alt) => {
                        storage.modify_and_save(|s| s.octave_fader = val);
                    }
                    (2, _) => {
                        storage.modify_and_save(|s| s.transpose_fader = val);
                    }
                    _ => {}
                }
            }
        }
    };

    // --- Button short-press task ---
    let button_task = async {
        loop {
            let (chan, is_shift) = buttons.wait_for_any_down().await;
            if is_shift {
                continue;
            }
            match chan {
                0 => {
                    let new_seed = (ticks_glob.get() & 0xFFFF) as u16;
                    storage.modify_and_save(|s| s.seed = new_seed);
                    let d = (storage.query(|s| s.density_fader) as u32 * 14 / 4095) as u8;
                    pattern_glob.set(generate_pattern(new_seed, d));
                    step_glob.set(0);
                    leds.set_mode(
                        0,
                        Led::Button,
                        LedMode::FlashThenStatic(Color::White, 1, led_color, Brightness::Mid),
                    );
                }
                1 => {
                    let v = !storage.query(|s| s.no_accents);
                    storage.modify_and_save(|s| s.no_accents = v);
                }
                2 => {
                    let muted = !storage.query(|s| s.muted);
                    storage.modify_and_save(|s| s.muted = muted);
                }
                _ => {}
            }
        }
    };

    // --- LED task (16 ms) ---
    let led_task = async {
        loop {
            app.delay_millis(16).await;

            let (density_fader, muted, no_accents, length_fader, res_saved, transpose_fader) =
                storage.query(|s| {
                    (
                        s.density_fader,
                        s.muted,
                        s.no_accents,
                        s.length_fader,
                        s.res_saved,
                        s.transpose_fader,
                    )
                });
            let density = (density_fader as u32 * 14 / 4095) as u8;
            let num_steps = length_fader_to_num_steps(length_fader);
            let gate_active = gate_active_glob.get();
            let accent = accent_active_glob.get();
            let slide_active = slide_active_glob.get();
            let step = step_glob.get();
            let in_res_mode = latch_layer_glob.get() == LatchLayer::Third;

            // Ch 0: density (normal) or resolution (while B0 held).
            // In res mode, Bottom LED is driven by clock_task (division flash) — don't touch it here.
            if in_res_mode {
                // Show resolution index as brightness on Top (0–7 → dim to bright)
                let res_idx = (res_saved as usize / 512).min(7) as u8;
                leds.set(
                    0,
                    Led::Top,
                    Color::Cyan,
                    Brightness::Custom(res_idx * 32 + 16),
                );
            } else {
                leds.set(
                    0,
                    Led::Top,
                    led_color,
                    Brightness::Custom((density as u32 * 255 / 14) as u8),
                );
                leds.unset(0, Led::Bottom);
            }
            // Button LED managed by reseed flash — only set here on first frame (handled by init)

            // Ch 1: gate on Top (slide = White, normal gate = led_color), step progress on Bottom
            let progress = if num_steps > 0 {
                (255u32.saturating_sub(step as u32 * 255 / num_steps as u32)) as u8
            } else {
                255
            };
            leds.set(1, Led::Bottom, led_color, Brightness::Custom(progress));
            if gate_active {
                let gate_color = if slide_active {
                    Color::White
                } else {
                    led_color
                };
                leds.set(1, Led::Top, gate_color, Brightness::High);
            } else {
                leds.unset(1, Led::Top);
            }
            leds.set(
                1,
                Led::Button,
                led_color,
                if no_accents {
                    Brightness::Low
                } else {
                    Brightness::Mid
                },
            );

            // Ch 2: accent on Top, transpose position on Bottom (always visible)
            if accent && gate_active {
                leds.set(2, Led::Top, Color::Orange, Brightness::High);
            } else {
                leds.unset(2, Led::Top);
            }
            let dist = (transpose_fader as i32 - 2048).unsigned_abs();
            let b = (dist * 255 / 2048) as u8;
            leds.set(2, Led::Bottom, led_color, Brightness::Custom(b));
            if muted {
                leds.unset(2, Led::Button);
            } else {
                leds.set(2, Led::Button, led_color, Brightness::Mid);
            }
        }
    };

    // --- Scene task ---
    let scene_task = async {
        loop {
            match app.wait_for_scene_event().await {
                SceneEvent::LoadScene(scene) => {
                    storage.load_from_scene(scene).await;
                    let (s, df, res) = storage.query(|s| (s.seed, s.density_fader, s.res_saved));
                    let d = (df as u32 * 14 / 4095) as u8;
                    pattern_glob.set(generate_pattern(s, d));
                    div_glob.set(resolution[res as usize / 512]);
                    step_glob.set(0);
                }
                SceneEvent::SaveScene(scene) => {
                    storage.save_to_scene(scene).await;
                }
            }
        }
    };

    join(
        join5(clock_task, output_task, fader_task, layer_task, button_task),
        join(led_task, scene_task),
    )
    .await;
}
