//! Source selection for the `Auto` clock source.
//!
//! Pure bookkeeping, no hardware and no clock of its own: callers pass
//! timestamps in microseconds, so the policy is unit-testable on the host.
//!
//! Policy:
//! - Candidates, highest priority first: Atom, Meteor, Cube (analog Aux
//!   inputs), MIDI USB, MIDI DIN. Below all of them is the internal clock,
//!   which is represented as `None`.
//! - A source is *live* while pulses keep arriving within a timeout of a few
//!   of its own measured periods. Short for MIDI, longer for analog, which can
//!   be irregular or slow.
//! - A live source becomes *eligible* after a few consecutive pulses (so a
//!   bumped cable or a stray burst doesn't steal the clock), or at once on a
//!   MIDI Start / Continue. While the clock is stopped the engine also claims
//!   an analog input on its first pulse, so the downbeat is not lost.
//! - A MIDI source that sent Stop is ignored until its next Start / Continue.
//!   Otherwise a stopped host that keeps streaming clock would lock the
//!   internal clock out.
//! - A MIDI source that never sent Start is only followed while an external
//!   source is already running the clock (a handover). It never takes the
//!   internal clock over, so a host that streams clock all day can't hijack
//!   the internal clock when it is started.
//! - The current source is kept for as long as it is live, except that a
//!   higher-priority eligible source preempts it.

use crate::ClockSrc;

/// Sources Auto can follow, highest priority first.
const PRIORITY: [ClockSrc; 5] = [
    ClockSrc::Atom,
    ClockSrc::Meteor,
    ClockSrc::Cube,
    ClockSrc::MidiUsb,
    ClockSrc::MidiIn,
];

/// Consecutive pulses before a MIDI source may take the clock over.
const MIDI_CLAIM_PULSES: u8 = 2;
/// Same for an analog input. One more than MIDI: a floating or crosstalking
/// jack can throw a couple of stray edges, and must not steal the clock.
const ANALOG_CLAIM_PULSES: u8 = 3;

/// A source is dead after this many of its own pulse periods of silence.
const TIMEOUT_PERIODS: u64 = 4;
/// Lower bound for the MIDI timeout. 24 PPQN at 300 BPM is an 8 ms period;
/// the floor keeps USB packet bunching from looking like a dropout.
const MIDI_TIMEOUT_FLOOR_US: u64 = 150_000;
/// Timeout while a MIDI source has no measured period yet.
const MIDI_TIMEOUT_COLD_US: u64 = 500_000;
/// Lower bound for the analog timeout (irregular or slow clocks).
const ANALOG_TIMEOUT_FLOOR_US: u64 = 500_000;
/// Timeout while an analog source has no measured period yet. Sized for the
/// slowest plausible Eurorack source (1 PPQN at 30 BPM).
const ANALOG_TIMEOUT_COLD_US: u64 = 2_000_000;
/// Analog edges closer together than this are bounce, not pulses.
const ANALOG_DEBOUNCE_US: u64 = 2_000;

/// Whether `src` is one of the analog Aux inputs.
pub const fn is_analog(src: ClockSrc) -> bool {
    matches!(src, ClockSrc::Atom | ClockSrc::Meteor | ClockSrc::Cube)
}

/// Whether Auto can follow `src` at all.
pub const fn is_candidate(src: ClockSrc) -> bool {
    matches!(
        src,
        ClockSrc::Atom | ClockSrc::Meteor | ClockSrc::Cube | ClockSrc::MidiUsb | ClockSrc::MidiIn
    )
}

/// How long to wait for the next pulse from `src` before calling it dead,
/// given its measured pulse period.
pub fn timeout_us(src: ClockSrc, period_us: Option<u64>) -> u64 {
    let (floor, cold) = if is_analog(src) {
        (ANALOG_TIMEOUT_FLOOR_US, ANALOG_TIMEOUT_COLD_US)
    } else {
        (MIDI_TIMEOUT_FLOOR_US, MIDI_TIMEOUT_COLD_US)
    };
    period_us
        .map(|p| p.saturating_mul(TIMEOUT_PERIODS))
        .unwrap_or(cold)
        .max(floor)
}

fn claim_pulses(src: ClockSrc) -> u8 {
    if is_analog(src) {
        ANALOG_CLAIM_PULSES
    } else {
        MIDI_CLAIM_PULSES
    }
}

fn index(src: ClockSrc) -> Option<usize> {
    PRIORITY.iter().position(|&s| s == src)
}

#[derive(Clone, Copy, Default)]
struct SourceState {
    last_us: Option<u64>,
    period_us: Option<u64>,
    streak: u8,
    /// Set by MIDI Start / Continue, cleared by Stop.
    armed: bool,
    /// Set by MIDI Stop, cleared by Start / Continue.
    stopped: bool,
}

#[derive(Clone, Copy, Default)]
pub struct AutoSelector {
    sources: [SourceState; PRIORITY.len()],
}

impl AutoSelector {
    pub const fn new() -> Self {
        Self {
            sources: [SourceState {
                last_us: None,
                period_us: None,
                streak: 0,
                armed: false,
                stopped: false,
            }; PRIORITY.len()],
        }
    }

    /// Forgets everything. Call when Auto is entered or left.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Records a timing pulse. Returns `false` if it was ignored (not a
    /// candidate, or analog bounce).
    pub fn on_pulse(&mut self, src: ClockSrc, now_us: u64) -> bool {
        let Some(i) = index(src) else {
            return false;
        };
        let s = &mut self.sources[i];
        match s.last_us {
            None => {
                s.streak = 1;
                s.period_us = None;
            }
            Some(last) => {
                let delta = now_us.saturating_sub(last);
                if is_analog(src) && delta < ANALOG_DEBOUNCE_US {
                    return false;
                }
                if delta > timeout_us(src, s.period_us) {
                    // Silent for too long: a fresh burst, not a continuation.
                    s.streak = 1;
                    s.period_us = None;
                } else {
                    s.streak = s.streak.saturating_add(1);
                    s.period_us = Some(match s.period_us {
                        None => delta,
                        Some(p) => (p * 3 + delta) / 4,
                    });
                }
            }
        }
        s.last_us = Some(now_us);
        true
    }

    /// MIDI Start / Continue: the source is explicitly asking for the clock,
    /// so it is eligible without waiting for pulses.
    pub fn claim(&mut self, src: ClockSrc, now_us: u64) {
        let Some(i) = index(src) else {
            return;
        };
        let s = &mut self.sources[i];
        s.armed = true;
        s.stopped = false;
        s.last_us = Some(now_us);
        s.streak = s.streak.max(claim_pulses(src));
    }

    /// MIDI Stop: forget the source's liveness and ignore it until it sends
    /// Start / Continue again.
    pub fn release(&mut self, src: ClockSrc) {
        let Some(i) = index(src) else {
            return;
        };
        self.sources[i] = SourceState {
            stopped: true,
            ..SourceState::default()
        };
    }

    /// The source went silent: forget its liveness. Unlike [`release`] it can
    /// come back as soon as it sends pulses again.
    ///
    /// [`release`]: Self::release
    pub fn expire(&mut self, src: ClockSrc) {
        let Some(i) = index(src) else {
            return;
        };
        self.sources[i] = SourceState {
            armed: false,
            stopped: self.sources[i].stopped,
            ..SourceState::default()
        };
    }

    /// Measured pulse period of `src`, if it has one.
    pub fn period_us(&self, src: ClockSrc) -> Option<u64> {
        index(src).and_then(|i| self.sources[i].period_us)
    }

    fn is_live(&self, i: usize, now_us: u64) -> bool {
        let s = &self.sources[i];
        s.last_us
            .is_some_and(|t| now_us.saturating_sub(t) < timeout_us(PRIORITY[i], s.period_us))
    }

    fn is_eligible(&self, i: usize, now_us: u64, running: bool) -> bool {
        let s = &self.sources[i];
        if !self.is_live(i, now_us) || s.streak < claim_pulses(PRIORITY[i]) {
            return false;
        }
        is_analog(PRIORITY[i]) || (!s.stopped && (s.armed || running))
    }

    /// Picks the source that should drive the clock. `None` is the internal
    /// clock. `current` is the source in use now; `running` is whether an
    /// *external* source is running the clock (pass `false` while the
    /// internal clock runs); `available` filters out sources that can't be used
    /// (an Aux jack that is configured as an output, for instance).
    pub fn resolve(
        &self,
        current: Option<ClockSrc>,
        now_us: u64,
        running: bool,
        available: impl Fn(ClockSrc) -> bool,
    ) -> Option<ClockSrc> {
        let best = (0..PRIORITY.len())
            .find(|&i| available(PRIORITY[i]) && self.is_eligible(i, now_us, running));
        let held = current.and_then(index).filter(|&i| {
            available(PRIORITY[i])
                    && self.is_live(i, now_us)
                    // A stopped MIDI source is not followed, even if it still
                    // streams clock.
                    && (is_analog(PRIORITY[i]) || !self.sources[i].stopped)
        });
        match (held, best) {
            // Keep the current source unless something outranks it.
            (Some(h), Some(b)) if b < h => Some(PRIORITY[b]),
            (Some(h), _) => Some(PRIORITY[h]),
            (None, Some(b)) => Some(PRIORITY[b]),
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: u64 = 1_000;
    const ALL: fn(ClockSrc) -> bool = |_| true;

    /// Feeds `n` pulses `period` apart, starting at `t0`. Returns the time of
    /// the last one.
    fn pulses(a: &mut AutoSelector, src: ClockSrc, t0: u64, period: u64, n: u64) -> u64 {
        for k in 0..n {
            a.on_pulse(src, t0 + k * period);
        }
        t0 + (n - 1) * period
    }

    #[test]
    fn idle_is_internal() {
        let a = AutoSelector::new();
        assert_eq!(a.resolve(None, 1_000_000, true, ALL), None);
    }

    #[test]
    fn stray_analog_edges_do_not_claim_the_clock() {
        let mut a = AutoSelector::new();
        a.on_pulse(ClockSrc::Atom, 0);
        a.on_pulse(ClockSrc::Atom, 100 * MS);
        assert_eq!(a.resolve(None, 100 * MS, true, ALL), None);
        a.on_pulse(ClockSrc::Atom, 200 * MS);
        assert_eq!(a.resolve(None, 200 * MS, true, ALL), Some(ClockSrc::Atom));
    }

    #[test]
    fn midi_clock_only_followed_while_running() {
        let mut a = AutoSelector::new();
        let t = pulses(&mut a, ClockSrc::MidiUsb, 0, 20 * MS, 5);
        // A host streaming clock, never started, while the internal clock is
        // stopped or running (the engine passes `false` for both).
        assert_eq!(a.resolve(None, t, false, ALL), None);
        // Same host while an external source runs the clock: take over from it.
        assert_eq!(a.resolve(None, t, true, ALL), Some(ClockSrc::MidiUsb));
    }

    #[test]
    fn midi_start_claims_before_any_pulse() {
        let mut a = AutoSelector::new();
        a.claim(ClockSrc::MidiIn, 0);
        assert_eq!(a.resolve(None, 1, false, ALL), Some(ClockSrc::MidiIn));
    }

    #[test]
    fn midi_stop_releases_until_next_start() {
        let mut a = AutoSelector::new();
        a.claim(ClockSrc::MidiUsb, 0);
        let t = pulses(&mut a, ClockSrc::MidiUsb, 0, 20 * MS, 5);
        assert_eq!(a.resolve(None, t, true, ALL), Some(ClockSrc::MidiUsb));

        a.release(ClockSrc::MidiUsb);
        let t = pulses(&mut a, ClockSrc::MidiUsb, t + 20 * MS, 20 * MS, 5);
        // Still streaming, but stopped: the internal clock is free, even
        // while running.
        assert_eq!(a.resolve(Some(ClockSrc::MidiUsb), t, true, ALL), None);

        a.claim(ClockSrc::MidiUsb, t);
        assert_eq!(a.resolve(None, t, false, ALL), Some(ClockSrc::MidiUsb));
    }

    #[test]
    fn dead_source_times_out_within_a_few_periods() {
        let mut a = AutoSelector::new();
        a.claim(ClockSrc::MidiUsb, 0);
        let t = pulses(&mut a, ClockSrc::MidiUsb, 0, 20 * MS, 10);
        // 20 ms period -> floor applies (150 ms).
        assert_eq!(
            a.resolve(Some(ClockSrc::MidiUsb), t + 100 * MS, true, ALL),
            Some(ClockSrc::MidiUsb)
        );
        assert_eq!(
            a.resolve(Some(ClockSrc::MidiUsb), t + 160 * MS, true, ALL),
            None
        );
    }

    #[test]
    fn slow_analog_clock_is_not_dropped_early() {
        let mut a = AutoSelector::new();
        // 1 PPQN at 30 BPM: one pulse every 2 s.
        let t = pulses(&mut a, ClockSrc::Atom, 0, 2_000 * MS, 4);
        assert_eq!(
            a.resolve(Some(ClockSrc::Atom), t + 3_000 * MS, true, ALL),
            Some(ClockSrc::Atom)
        );
        // 4 periods of silence.
        assert_eq!(
            a.resolve(Some(ClockSrc::Atom), t + 8_001 * MS, true, ALL),
            None
        );
    }

    #[test]
    fn analog_outranks_midi_and_preempts() {
        let mut a = AutoSelector::new();
        a.claim(ClockSrc::MidiUsb, 0);
        let t = pulses(&mut a, ClockSrc::MidiUsb, 0, 20 * MS, 5);
        assert_eq!(
            a.resolve(Some(ClockSrc::MidiUsb), t, true, ALL),
            Some(ClockSrc::MidiUsb)
        );
        let t2 = pulses(&mut a, ClockSrc::Meteor, t, 125 * MS, 3);
        assert_eq!(
            a.resolve(Some(ClockSrc::MidiUsb), t2, true, ALL),
            Some(ClockSrc::Meteor)
        );
    }

    #[test]
    fn live_source_is_not_displaced_by_lower_priority() {
        let mut a = AutoSelector::new();
        a.claim(ClockSrc::MidiUsb, 0);
        let t = pulses(&mut a, ClockSrc::MidiUsb, 0, 20 * MS, 5);
        a.claim(ClockSrc::MidiIn, t);
        let t = pulses(&mut a, ClockSrc::MidiIn, t, 20 * MS, 5);
        a.on_pulse(ClockSrc::MidiUsb, t);
        assert_eq!(
            a.resolve(Some(ClockSrc::MidiUsb), t, true, ALL),
            Some(ClockSrc::MidiUsb)
        );
    }

    #[test]
    fn higher_priority_midi_preempts_lower() {
        let mut a = AutoSelector::new();
        a.claim(ClockSrc::MidiIn, 0);
        let t = pulses(&mut a, ClockSrc::MidiIn, 0, 20 * MS, 5);
        a.claim(ClockSrc::MidiUsb, t);
        assert_eq!(
            a.resolve(Some(ClockSrc::MidiIn), t, true, ALL),
            Some(ClockSrc::MidiUsb)
        );
    }

    #[test]
    fn falls_through_to_next_live_source() {
        let mut a = AutoSelector::new();
        a.claim(ClockSrc::MidiUsb, 0);
        a.claim(ClockSrc::MidiIn, 0);
        let t = pulses(&mut a, ClockSrc::MidiUsb, 0, 20 * MS, 10);
        pulses(&mut a, ClockSrc::MidiIn, 0, 20 * MS, 20);
        let now = t + 200 * MS;
        // DIN kept streaming past the point where USB stopped.
        pulses(&mut a, ClockSrc::MidiIn, t + 20 * MS, 20 * MS, 10);
        a.expire(ClockSrc::MidiUsb);
        assert_eq!(
            a.resolve(Some(ClockSrc::MidiUsb), now, true, ALL),
            Some(ClockSrc::MidiIn)
        );
    }

    #[test]
    fn unavailable_sources_are_skipped() {
        let mut a = AutoSelector::new();
        pulses(&mut a, ClockSrc::Atom, 0, 125 * MS, 4);
        let now = 400 * MS;
        let no_atom = |s: ClockSrc| s != ClockSrc::Atom;
        assert_eq!(a.resolve(None, now, true, ALL), Some(ClockSrc::Atom));
        assert_eq!(a.resolve(None, now, true, no_atom), None);
        // ...and a held source that becomes unavailable is dropped.
        assert_eq!(a.resolve(Some(ClockSrc::Atom), now, true, no_atom), None);
    }

    #[test]
    fn analog_bounce_is_ignored() {
        let mut a = AutoSelector::new();
        assert!(a.on_pulse(ClockSrc::Cube, 0));
        assert!(!a.on_pulse(ClockSrc::Cube, MS));
        assert_eq!(a.resolve(None, 2 * MS, true, ALL), None);
    }

    #[test]
    fn silence_then_burst_restarts_the_streak() {
        let mut a = AutoSelector::new();
        a.on_pulse(ClockSrc::MidiIn, 0);
        a.on_pulse(ClockSrc::MidiIn, 20 * MS);
        // Long silence, then a single pulse: not a continuation.
        a.on_pulse(ClockSrc::MidiIn, 10_000 * MS);
        assert_eq!(a.resolve(None, 10_000 * MS, true, ALL), None);
    }

    #[test]
    fn non_candidates_are_ignored() {
        let mut a = AutoSelector::new();
        assert!(!a.on_pulse(ClockSrc::Internal, 0));
        assert!(!a.on_pulse(ClockSrc::None, 0));
        assert!(!a.on_pulse(ClockSrc::Auto, 0));
    }
}
