//! Per-scene snapshot of the global settings that are stored alongside app
//! scenes: scale, tonic, BPM and swing.
//!
//! A snapshot is a fixed 8-byte record so it can live in a tiny dedicated FRAM
//! region (one record per scene) and so unused/future fields have room to grow
//! without a migration:
//!
//! | byte | contents                                                        |
//! |------|-----------------------------------------------------------------|
//! | 0    | flags, see `FLAG_*` (bit 0 = record holds a saved snapshot)     |
//! | 1    | scale index: `key * 12 + tonic` (max 16 * 12 + 11 = 203)        |
//! | 2..4 | u16 LE: bits 0..8 = `bpm - 45`, bits 8..15 = `swing + 35`       |
//! | 4..8 | reserved, written as zero                                       |
//!
//! BPM is stored rounded to the nearest integer; applying a snapshot leaves the
//! current BPM alone when it already rounds to the stored value, so a fractional
//! BPM is not clobbered by loading the scene it was saved with.

use crate::{GlobalConfig, Key, Note};

/// Size of one serialized snapshot.
pub const RECORD_BYTES: usize = 8;

/// The record holds a saved snapshot (erased FRAM reads back as unset).
pub const FLAG_VALID: u8 = 1 << 0;

const BPM_MIN: f32 = 45.0;
const BPM_MAX: f32 = 300.0;
const SWING_MAX: i8 = 35;
/// Number of distinct `Key` values (`Chromatic` ..= `Off`).
const KEY_COUNT: u8 = Key::Off as u8 + 1;
const NOTES_PER_OCTAVE: u8 = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneGlobals {
    pub key: Key,
    pub tonic: Note,
    pub bpm: u16,
    pub swing: i8,
}

impl SceneGlobals {
    /// Snapshot the scene-relevant settings of `config`.
    pub fn capture(config: &GlobalConfig) -> Self {
        Self {
            key: config.quantizer.key,
            tonic: config.quantizer.tonic,
            bpm: round_bpm(config.clock.internal_bpm),
            swing: config.clock.swing_amount.clamp(-SWING_MAX, SWING_MAX),
        }
    }

    /// Write the snapshot into `config`. Returns whether anything changed.
    pub fn apply(&self, config: &mut GlobalConfig) -> bool {
        let mut changed = false;
        if config.quantizer.key != self.key {
            config.quantizer.key = self.key;
            changed = true;
        }
        if config.quantizer.tonic != self.tonic {
            config.quantizer.tonic = self.tonic;
            changed = true;
        }
        if round_bpm(config.clock.internal_bpm) != self.bpm {
            config.clock.internal_bpm = self.bpm as f32;
            changed = true;
        }
        if config.clock.swing_amount != self.swing {
            config.clock.swing_amount = self.swing;
            changed = true;
        }
        changed
    }

    pub fn to_bytes(&self) -> [u8; RECORD_BYTES] {
        let scale = self.key as u8 * NOTES_PER_OCTAVE + self.tonic as u8;
        let bpm = (self.bpm.clamp(BPM_MIN as u16, BPM_MAX as u16) - BPM_MIN as u16) & 0xFF;
        let swing = (self.swing.clamp(-SWING_MAX, SWING_MAX) + SWING_MAX) as u16 & 0x7F;
        let clock = (bpm | (swing << 8)).to_le_bytes();
        [FLAG_VALID, scale, clock[0], clock[1], 0, 0, 0, 0]
    }

    /// Decode a record. `None` for an unset or malformed record.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let bytes: &[u8; RECORD_BYTES] = bytes.try_into().ok()?;
        if bytes[0] & FLAG_VALID == 0 {
            return None;
        }
        let scale = bytes[1];
        if scale >= KEY_COUNT * NOTES_PER_OCTAVE {
            return None;
        }
        let clock = u16::from_le_bytes([bytes[2], bytes[3]]);
        let bpm = (clock & 0xFF) + BPM_MIN as u16;
        let swing = ((clock >> 8) & 0x7F) as i8 - SWING_MAX;
        if bpm > BPM_MAX as u16 || !(-SWING_MAX..=SWING_MAX).contains(&swing) {
            return None;
        }
        Some(Self {
            key: key_from_index(scale / NOTES_PER_OCTAVE),
            tonic: note_from_index(scale % NOTES_PER_OCTAVE),
            bpm,
            swing,
        })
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

    fn snapshot(key: Key, tonic: Note, bpm: u16, swing: i8) -> SceneGlobals {
        SceneGlobals {
            key,
            tonic,
            bpm,
            swing,
        }
    }

    #[test]
    fn round_trips_extremes() {
        for (key, tonic, bpm, swing) in [
            (Key::Chromatic, Note::C, 45, -35),
            (Key::Off, Note::B, 300, 35),
            (Key::Dorian, Note::FSharp, 120, 0),
            (Key::HungarianMin, Note::A, 133, -7),
        ] {
            let s = snapshot(key, tonic, bpm, swing);
            assert_eq!(SceneGlobals::from_bytes(&s.to_bytes()), Some(s));
        }
    }

    #[test]
    fn every_key_and_tonic_round_trips() {
        for k in 0..KEY_COUNT {
            for n in 0..NOTES_PER_OCTAVE {
                let s = snapshot(key_from_index(k), note_from_index(n), 100, 3);
                assert_eq!(SceneGlobals::from_bytes(&s.to_bytes()), Some(s));
            }
        }
    }

    #[test]
    fn scale_index_fits_one_byte() {
        let max = snapshot(Key::Off, Note::B, 120, 0).to_bytes();
        assert_eq!(max[1], 203);
    }

    #[test]
    fn erased_or_garbage_records_are_unset() {
        assert_eq!(SceneGlobals::from_bytes(&[0; RECORD_BYTES]), None);
        assert_eq!(SceneGlobals::from_bytes(&[0xFF; RECORD_BYTES]), None);
        assert_eq!(
            SceneGlobals::from_bytes(&[FLAG_VALID, 204, 0, 35, 0, 0, 0, 0]),
            None
        );
        assert_eq!(
            SceneGlobals::from_bytes(&[FLAG_VALID, 0, 0, 71, 0, 0, 0, 0]),
            None
        );
        assert_eq!(SceneGlobals::from_bytes(&[FLAG_VALID, 0]), None);
    }

    #[test]
    fn bpm_rounds_to_nearest_and_clamps() {
        assert_eq!(round_bpm(120.4), 120);
        assert_eq!(round_bpm(120.5), 121);
        assert_eq!(round_bpm(10.0), 45);
        assert_eq!(round_bpm(999.0), 300);
    }

    #[test]
    fn apply_keeps_fractional_bpm_when_rounded_value_matches() {
        let mut config = GlobalConfig::new();
        config.clock.internal_bpm = 120.3;
        let saved = SceneGlobals::capture(&config);
        assert!(!saved.apply(&mut config));
        assert_eq!(config.clock.internal_bpm, 120.3);
    }

    #[test]
    fn apply_updates_changed_fields() {
        let mut config = GlobalConfig::new();
        let s = snapshot(Key::Lydian, Note::D, 90, 12);
        assert!(s.apply(&mut config));
        assert_eq!(config.quantizer.key, Key::Lydian);
        assert_eq!(config.quantizer.tonic, Note::D);
        assert_eq!(config.clock.internal_bpm, 90.0);
        assert_eq!(config.clock.swing_amount, 12);
        assert!(!s.apply(&mut config));
    }
}
