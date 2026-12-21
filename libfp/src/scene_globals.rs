//! Per-scene snapshot of the global settings that are stored alongside app
//! scenes. Two independent groups, each optional: the **scale** (key and
//! tonic) and the **clock** (BPM and swing).
//!
//! A snapshot is a fixed 8-byte record so it can live in a tiny dedicated FRAM
//! region (one record per scene) and so unused/future fields have room to grow
//! without a migration:
//!
//! | byte | contents                                                        |
//! |------|-----------------------------------------------------------------|
//! | 0    | flags: bit 0 = scale stored, bit 1 = clock stored               |
//! | 1    | scale index: `key * 12 + tonic` (max 16 * 12 + 11 = 203)        |
//! | 2..4 | u16 LE: bits 0..8 = `bpm - 45`, bits 8..15 = `swing + 35`       |
//! | 4..8 | reserved, written as zero                                       |
//!
//! A group whose flag is clear is ignored on load, so a scene only restores
//! what was enabled when it was saved. Saving overwrites the whole record.
//!
//! BPM is stored rounded to the nearest integer; applying a snapshot leaves the
//! current BPM alone when it already rounds to the stored value, so a fractional
//! BPM is not clobbered by loading the scene it was saved with.

use crate::{GlobalConfig, Key, Note};

/// Size of one serialized snapshot.
pub const RECORD_BYTES: usize = 8;

/// The record holds a scale and tonic.
pub const FLAG_SCALE: u8 = 1 << 0;
/// The record holds a BPM and swing.
pub const FLAG_CLOCK: u8 = 1 << 1;

const BPM_MIN: f32 = 45.0;
const BPM_MAX: f32 = 300.0;
const SWING_MAX: i8 = 35;
/// Number of distinct `Key` values (`Chromatic` ..= `Off`).
const KEY_COUNT: u8 = Key::Off as u8 + 1;
const NOTES_PER_OCTAVE: u8 = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneScale {
    pub key: Key,
    pub tonic: Note,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneClock {
    pub bpm: u16,
    pub swing: i8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneGlobals {
    pub scale: Option<SceneScale>,
    pub clock: Option<SceneClock>,
}

impl SceneGlobals {
    /// Snapshot the requested groups of `config`.
    pub fn capture(config: &GlobalConfig, scale: bool, clock: bool) -> Self {
        Self {
            scale: scale.then_some(SceneScale {
                key: config.quantizer.key,
                tonic: config.quantizer.tonic,
            }),
            clock: clock.then_some(SceneClock {
                bpm: round_bpm(config.clock.internal_bpm),
                swing: config.clock.swing_amount.clamp(-SWING_MAX, SWING_MAX),
            }),
        }
    }

    /// Nothing to store or restore.
    pub fn is_empty(&self) -> bool {
        self.scale.is_none() && self.clock.is_none()
    }

    /// Drop the groups that are not enabled.
    pub fn retain(self, scale: bool, clock: bool) -> Self {
        Self {
            scale: self.scale.filter(|_| scale),
            clock: self.clock.filter(|_| clock),
        }
    }

    /// Write the snapshot's groups into `config`. Returns whether anything changed.
    pub fn apply(&self, config: &mut GlobalConfig) -> bool {
        let mut changed = false;
        if let Some(scale) = self.scale {
            if config.quantizer.key != scale.key {
                config.quantizer.key = scale.key;
                changed = true;
            }
            if config.quantizer.tonic != scale.tonic {
                config.quantizer.tonic = scale.tonic;
                changed = true;
            }
        }
        if let Some(clock) = self.clock {
            if round_bpm(config.clock.internal_bpm) != clock.bpm {
                config.clock.internal_bpm = clock.bpm as f32;
                changed = true;
            }
            if config.clock.swing_amount != clock.swing {
                config.clock.swing_amount = clock.swing;
                changed = true;
            }
        }
        changed
    }

    pub fn to_bytes(&self) -> [u8; RECORD_BYTES] {
        let mut bytes = [0u8; RECORD_BYTES];
        if let Some(scale) = self.scale {
            bytes[0] |= FLAG_SCALE;
            bytes[1] = scale.key as u8 * NOTES_PER_OCTAVE + scale.tonic as u8;
        }
        if let Some(clock) = self.clock {
            bytes[0] |= FLAG_CLOCK;
            let bpm = (clock.bpm.clamp(BPM_MIN as u16, BPM_MAX as u16) - BPM_MIN as u16) & 0xFF;
            let swing = (clock.swing.clamp(-SWING_MAX, SWING_MAX) + SWING_MAX) as u16 & 0x7F;
            bytes[2..4].copy_from_slice(&(bpm | (swing << 8)).to_le_bytes());
        }
        bytes
    }

    /// Decode a record. `None` for an unset or malformed record.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let bytes: &[u8; RECORD_BYTES] = bytes.try_into().ok()?;
        let flags = bytes[0];
        if flags & (FLAG_SCALE | FLAG_CLOCK) == 0 {
            return None;
        }

        let scale = if flags & FLAG_SCALE != 0 {
            let index = bytes[1];
            if index >= KEY_COUNT * NOTES_PER_OCTAVE {
                return None;
            }
            Some(SceneScale {
                key: key_from_index(index / NOTES_PER_OCTAVE),
                tonic: note_from_index(index % NOTES_PER_OCTAVE),
            })
        } else {
            None
        };

        let clock = if flags & FLAG_CLOCK != 0 {
            let packed = u16::from_le_bytes([bytes[2], bytes[3]]);
            let bpm = (packed & 0xFF) + BPM_MIN as u16;
            let swing = ((packed >> 8) & 0x7F) as i8 - SWING_MAX;
            if bpm > BPM_MAX as u16 || !(-SWING_MAX..=SWING_MAX).contains(&swing) {
                return None;
            }
            Some(SceneClock { bpm, swing })
        } else {
            None
        };

        Some(Self { scale, clock })
    }
}

fn round_bpm(bpm: f32) -> u16 {
    // Clamped to a positive range, so `+ 0.5` then truncating rounds to nearest.
    (bpm.clamp(BPM_MIN, BPM_MAX) + 0.5) as u16
}

const KEYS: [Key; KEY_COUNT as usize] = [
    Key::Chromatic,
    Key::Ionian,
    Key::Dorian,
    Key::Phrygian,
    Key::Lydian,
    Key::Mixolydian,
    Key::Aeolian,
    Key::Locrian,
    Key::BluesMaj,
    Key::BluesMin,
    Key::PentatonicMaj,
    Key::PentatonicMin,
    Key::Folk,
    Key::Japanese,
    Key::Gamelan,
    Key::HungarianMin,
    Key::Off,
];

/// `index` must be `< KEY_COUNT` (checked by `from_bytes`).
fn key_from_index(index: u8) -> Key {
    KEYS[index as usize]
}

fn note_from_index(index: u8) -> Note {
    Note::from(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scale(key: Key, tonic: Note) -> Option<SceneScale> {
        Some(SceneScale { key, tonic })
    }

    fn clock(bpm: u16, swing: i8) -> Option<SceneClock> {
        Some(SceneClock { bpm, swing })
    }

    #[test]
    fn round_trips_extremes() {
        for (scale, clock) in [
            (scale(Key::Chromatic, Note::C), clock(45, -35)),
            (scale(Key::Off, Note::B), clock(300, 35)),
            (scale(Key::Dorian, Note::FSharp), clock(120, 0)),
            (scale(Key::HungarianMin, Note::A), None),
            (None, clock(133, -7)),
        ] {
            let s = SceneGlobals { scale, clock };
            assert_eq!(SceneGlobals::from_bytes(&s.to_bytes()), Some(s));
        }
    }

    #[test]
    fn every_key_and_tonic_round_trips() {
        for k in 0..KEY_COUNT {
            for n in 0..NOTES_PER_OCTAVE {
                let s = SceneGlobals {
                    scale: scale(key_from_index(k), note_from_index(n)),
                    clock: None,
                };
                assert_eq!(SceneGlobals::from_bytes(&s.to_bytes()), Some(s));
            }
        }
    }

    #[test]
    fn scale_index_fits_one_byte() {
        let max = SceneGlobals {
            scale: scale(Key::Off, Note::B),
            clock: None,
        }
        .to_bytes();
        assert_eq!(max[1], 203);
    }

    #[test]
    fn only_stored_groups_are_flagged() {
        let both = SceneGlobals {
            scale: scale(Key::Ionian, Note::C),
            clock: clock(120, 0),
        };
        assert_eq!(both.to_bytes()[0], FLAG_SCALE | FLAG_CLOCK);
        assert_eq!(
            SceneGlobals {
                clock: None,
                ..both
            }
            .to_bytes()[0],
            FLAG_SCALE
        );
        assert_eq!(
            SceneGlobals {
                scale: None,
                ..both
            }
            .to_bytes()[0],
            FLAG_CLOCK
        );
        assert!(SceneGlobals::default().is_empty());
        assert!(!both.is_empty());
    }

    #[test]
    fn erased_or_garbage_records_are_unset() {
        assert_eq!(SceneGlobals::from_bytes(&[0; RECORD_BYTES]), None);
        // Erased FRAM has no valid group flags beyond the two known bits, and
        // out-of-range payloads are rejected rather than clamped.
        assert_eq!(SceneGlobals::from_bytes(&[0xFF; RECORD_BYTES]), None);
        assert_eq!(
            SceneGlobals::from_bytes(&[FLAG_SCALE, 204, 0, 0, 0, 0, 0, 0]),
            None
        );
        assert_eq!(
            SceneGlobals::from_bytes(&[FLAG_CLOCK, 0, 0, 71, 0, 0, 0, 0]),
            None
        );
        assert_eq!(SceneGlobals::from_bytes(&[FLAG_SCALE, 0]), None);
    }

    #[test]
    fn invalid_unflagged_group_is_ignored() {
        // Scale flag only: junk in the clock bytes must not invalidate it.
        // 14 = Ionian (1) * 12 + D (2).
        let record = [FLAG_SCALE, 14, 0xFF, 0xFF, 0, 0, 0, 0];
        assert_eq!(
            SceneGlobals::from_bytes(&record),
            Some(SceneGlobals {
                scale: scale(Key::Ionian, Note::D),
                clock: None
            })
        );
    }

    #[test]
    fn bpm_rounds_to_nearest_and_clamps() {
        assert_eq!(round_bpm(120.4), 120);
        assert_eq!(round_bpm(120.5), 121);
        assert_eq!(round_bpm(10.0), 45);
        assert_eq!(round_bpm(999.0), 300);
    }

    #[test]
    fn capture_only_takes_requested_groups() {
        let config = GlobalConfig::new();
        let s = SceneGlobals::capture(&config, true, false);
        assert!(s.scale.is_some() && s.clock.is_none());
        let s = SceneGlobals::capture(&config, false, true);
        assert!(s.scale.is_none() && s.clock.is_some());
        assert!(SceneGlobals::capture(&config, false, false).is_empty());
    }

    #[test]
    fn retain_drops_disabled_groups() {
        let config = GlobalConfig::new();
        let s = SceneGlobals::capture(&config, true, true);
        assert!(s.retain(true, false).clock.is_none());
        assert!(s.retain(false, true).scale.is_none());
        assert!(s.retain(false, false).is_empty());
    }

    #[test]
    fn apply_keeps_fractional_bpm_when_rounded_value_matches() {
        let mut config = GlobalConfig::new();
        config.clock.internal_bpm = 120.3;
        let saved = SceneGlobals::capture(&config, true, true);
        assert!(!saved.apply(&mut config));
        assert_eq!(config.clock.internal_bpm, 120.3);
    }

    #[test]
    fn apply_updates_only_present_groups() {
        let mut config = GlobalConfig::new();
        let only_scale = SceneGlobals {
            scale: scale(Key::Lydian, Note::D),
            clock: None,
        };
        assert!(only_scale.apply(&mut config));
        assert_eq!(config.quantizer.key, Key::Lydian);
        assert_eq!(config.quantizer.tonic, Note::D);
        assert_eq!(config.clock.internal_bpm, 120.0);
        assert!(!only_scale.apply(&mut config));

        let only_clock = SceneGlobals {
            scale: None,
            clock: clock(90, 12),
        };
        assert!(only_clock.apply(&mut config));
        assert_eq!(config.clock.internal_bpm, 90.0);
        assert_eq!(config.clock.swing_amount, 12);
        assert_eq!(config.quantizer.key, Key::Lydian);
        assert!(!only_clock.apply(&mut config));
    }
}
