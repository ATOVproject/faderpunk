#![no_std]

use core::ops::Add;

use crate::quantizer::Pitch;
use embassy_time::Duration;
use heapless::Vec;
use max11300::config::{ADCRANGE, DACRANGE};
use midly::num::{u4, u7};
use minicbor::{Decode, Encode};
use postcard_bindgen::PostcardBindings;
use serde::{Deserialize, Serialize};

pub mod auto_clock;
pub mod colors;
pub mod constants;
pub mod ext;
pub mod fp_grids_lib;
pub mod fpapp;
pub mod fpapp_store;
pub mod i2c_proto;
pub mod latch;
pub mod quantizer;
pub mod scene_globals;
pub mod sysex;
pub mod types;
pub mod utils;

// Re-export commonly used latch types
pub use latch::{AnalogLatch, LatchLayer, TakeoverMode};

use smart_leds::RGB8;

use crate::ext::FromValue;
use colors::{
    BLUE, CYAN, GREEN, LIGHT_BLUE, LIME, ORANGE, PALE_GREEN, PINK, RED, ROSE, SALMON, SAND,
    SKY_BLUE, VIOLET, WHITE, YELLOW,
};

/// Total channel size of this device
pub const GLOBAL_CHANNELS: usize = 16;

/// The devices I2C address (as a follower)
pub const I2C_ADDRESS: u16 = 0x56;
pub const I2C_ADDRESS_CALIBRATION: u16 = 0x57;

/// Maximum number of params per app
pub const APP_MAX_PARAMS: usize = 16;

/// Payload bytes per FPApp upload/read request. This stays comfortably below
/// the 512-byte config protocol limit after postcard and SysEx framing.
pub const FPAPP_CHUNK_SIZE: usize = 256;
pub const FPAPP_CHUNK_BLOCK_SIZE: usize = 32;
pub const FPAPP_CHUNK_BLOCKS: usize = FPAPP_CHUNK_SIZE / FPAPP_CHUNK_BLOCK_SIZE;
pub type FpAppChunk = [[u8; FPAPP_CHUNK_BLOCK_SIZE]; FPAPP_CHUNK_BLOCKS];

/// Length of the startup animation
pub const STARTUP_ANIMATION_DURATION: Duration = Duration::from_secs(2);

/// Range in which the LED brightness is scaled
pub const LED_BRIGHTNESS_RANGE: core::ops::Range<u8> = 100..255;

pub const CALIBRATION_SCALE_FACTOR: i64 = 1 << 16;
pub const CALIBRATION_VERSION_LATEST: u8 = 2;
pub const CALIB_FILE_MAGIC: [u8; 4] = *b"FPBC";

/// App metadata sent to the configurator: param count, name, description,
/// color, icon, params, and per-param visibility conditions (empty when no
/// param is conditional, otherwise one entry per param).
pub type ConfigMeta<'a> = (
    usize,
    &'a str,
    &'a str,
    Color,
    AppIcon,
    &'a [Param],
    &'a [Option<ShowIf>],
);

/// The config layout is a layout with all the apps in the appropriate spots
// (app_id, channels, layout_id)
pub type InnerLayout = [Option<(u8, usize, u8)>; GLOBAL_CHANNELS];

#[derive(Clone, Serialize, Deserialize, PostcardBindings, Encode, Decode)]
#[cbor(transparent)]
pub struct Layout(#[n(0)] pub InnerLayout);

impl Layout {
    pub fn validate(&mut self, get_channels: fn(u8) -> Option<usize>) -> bool {
        let mut validated: InnerLayout = [None; GLOBAL_CHANNELS];
        let mut occupied = [false; GLOBAL_CHANNELS];
        let mut used_ids: Vec<u8, { GLOBAL_CHANNELS }> = Vec::new();

        for (app_id, start_channel, _channels, layout_id) in self.iter() {
            let validated_layout_id =
                if used_ids.contains(&layout_id) || layout_id >= GLOBAL_CHANNELS as u8 {
                    // ID is a duplicate or out of bounds, find the next available one
                    (0..GLOBAL_CHANNELS as u8)
                        .find(|id| !used_ids.contains(id))
                        // This is safe because a free slot is guaranteed
                        .unwrap()
                } else {
                    layout_id
                };

            let _ = used_ids.push(validated_layout_id);

            // Re-verify the channel count for the app_id. Skip if it's not a valid app_id
            let Some(channels) = get_channels(app_id) else {
                continue;
            };

            let end_channel = start_channel + channels;

            // Check if the app fits within the channel count and doesn't overlap
            if end_channel <= GLOBAL_CHANNELS
                && !occupied[start_channel..end_channel].iter().any(|&o| o)
            {
                // Mark channels as occupied
                for occ in occupied.iter_mut().take(end_channel).skip(start_channel) {
                    *occ = true;
                }
                // Add the app to the validated layout
                validated[start_channel] = Some((app_id, channels, validated_layout_id));
            }
        }

        let changed = self.0 != validated;
        self.0 = validated;

        changed
    }

    pub fn iter(&self) -> LayoutIter<'_> {
        self.into_iter()
    }

    pub fn count(&self) -> usize {
        self.iter().count()
    }

    pub fn get_layout_ids(&self) -> Vec<u8, { GLOBAL_CHANNELS }> {
        self.iter().map(|(_, _, _, layout_id)| layout_id).collect()
    }
}

impl Default for Layout {
    fn default() -> Self {
        let inner_layout: InnerLayout = core::array::from_fn(|idx| Some((1, 1, idx as u8)));
        Self(inner_layout)
    }
}

pub struct LayoutIter<'a> {
    slice: &'a [Option<(u8, usize, u8)>],
    index: usize,
}

impl Iterator for LayoutIter<'_> {
    // (app_id, start_channel, channels, layout_id)
    type Item = (u8, usize, usize, u8);

    fn next(&mut self) -> Option<Self::Item> {
        // Skip None values
        while self.index < self.slice.len() {
            if let Some(value) = self.slice[self.index] {
                let idx = self.index;
                self.index += 1;
                return Some((value.0, idx, value.1, value.2));
            }
            self.index += 1;
        }
        None
    }
}

impl<'a> IntoIterator for &'a Layout {
    type Item = (u8, usize, usize, u8);
    type IntoIter = LayoutIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        LayoutIter {
            slice: &self.0,
            index: 0,
        }
    }
}

/// Persisted in `GlobalConfig` via CBOR. New variants may be appended with the
/// next free `#[n(N)]` tag without a migration. **Removing** a variant
/// requires a one-shot FRAM migration (see `storage::migrate_fram`) — old
/// stored data containing the removed tag would otherwise fail to decode.
#[derive(
    Clone, Copy, Default, PartialEq, Serialize, Deserialize, PostcardBindings, Encode, Decode,
)]
#[cbor(index_only)]
#[cfg_attr(test, derive(Debug))]
#[repr(u8)]
pub enum ClockSrc {
    #[n(0)]
    None,
    #[n(1)]
    Atom,
    #[n(2)]
    Meteor,
    #[n(3)]
    Cube,
    #[n(4)]
    Internal,
    #[n(5)]
    MidiIn,
    #[n(6)]
    MidiUsb,
    /// Follows the best live source and falls back to the internal clock:
    /// Aux analog inputs > MIDI USB > MIDI DIN > Internal. Losing a MIDI
    /// source hands the running clock over; losing an analog one stops it.
    #[default]
    #[n(7)]
    Auto,
    /// Follows an analog clock on the Aux jacks set to `ClockIn` (Atom, then
    /// Meteor, then Cube). Replaces the fixed Atom / Meteor / Cube sources,
    /// which `GlobalConfig::validate` migrates. Never falls back to MIDI or
    /// the internal clock: when the pulses stop, the clock stops.
    #[n(8)]
    Analog,
}

impl From<ResetSrc> for ClockSrc {
    fn from(value: ResetSrc) -> Self {
        match value {
            ResetSrc::None => ClockSrc::None,
            ResetSrc::Atom => ClockSrc::Atom,
            ResetSrc::Meteor => ClockSrc::Meteor,
            ResetSrc::Cube => ClockSrc::Cube,
        }
    }
}

/// Persisted in `GlobalConfig` via CBOR. New variants may be appended with the
/// next free `#[n(N)]` tag without a migration. **Removing** a variant
/// requires a one-shot FRAM migration (see `storage::migrate_fram`).
#[derive(
    Clone, Copy, Default, PartialEq, Serialize, Deserialize, PostcardBindings, Encode, Decode,
)]
#[cbor(index_only)]
#[repr(u8)]
pub enum ResetSrc {
    #[default]
    #[n(0)]
    None,
    #[n(1)]
    Atom,
    #[n(2)]
    Meteor,
    #[n(3)]
    Cube,
}

/// Persisted in `GlobalConfig` via CBOR. New variants may be appended with the
/// next free `#[n(N)]` tag without a migration. **Removing** a variant
/// requires a one-shot FRAM migration (see `storage::migrate_fram`).
#[derive(Clone, Default, Serialize, Deserialize, PostcardBindings, Encode, Decode)]
#[cbor(index_only)]
#[repr(u8)]
pub enum I2cMode {
    #[n(0)]
    Calibration,
    #[default]
    #[n(1)]
    Leader,
    #[n(2)]
    Follower,
}

/// Persisted in `GlobalConfig` via CBOR (inside `QuantizerConfig`). New
/// variants may be appended with the next free `#[n(N)]` tag without a
/// migration. **Removing** a variant requires a one-shot FRAM migration (see
/// `storage::migrate_fram`).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, PostcardBindings, Encode, Decode,
)]
#[cbor(index_only)]
#[repr(u8)]
pub enum Note {
    #[default]
    #[n(0)]
    C = 0,
    #[n(1)]
    CSharp = 1,
    #[n(2)]
    D = 2,
    #[n(3)]
    DSharp = 3,
    #[n(4)]
    E = 4,
    #[n(5)]
    F = 5,
    #[n(6)]
    FSharp = 6,
    #[n(7)]
    G = 7,
    #[n(8)]
    GSharp = 8,
    #[n(9)]
    A = 9,
    #[n(10)]
    ASharp = 10,
    #[n(11)]
    B = 11,
}

impl From<u8> for Note {
    fn from(value: u8) -> Self {
        match value.min(11) {
            0 => Note::C,
            1 => Note::CSharp,
            2 => Note::D,
            3 => Note::DSharp,
            4 => Note::E,
            5 => Note::F,
            6 => Note::FSharp,
            7 => Note::G,
            8 => Note::GSharp,
            9 => Note::A,
            10 => Note::ASharp,
            11 => Note::B,
            _ => Note::C,
        }
    }
}

impl FromValue for Note {
    fn from_value(value: Value) -> Self {
        match value {
            Value::Note(n) => n,
            _ => Self::default(),
        }
    }
}

/// Persisted in `GlobalConfig` via CBOR (inside `QuantizerConfig`). New
/// variants may be appended with the next free `#[n(N)]` tag without a
/// migration. **Removing** a variant requires a one-shot FRAM migration (see
/// `storage::migrate_fram`).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, PostcardBindings, Encode, Decode,
)]
#[cbor(index_only)]
#[repr(u8)]
pub enum Key {
    #[default]
    #[n(0)]
    Chromatic,
    #[n(1)]
    Ionian,
    #[n(2)]
    Dorian,
    #[n(3)]
    Phrygian,
    #[n(4)]
    Lydian,
    #[n(5)]
    Mixolydian,
    #[n(6)]
    Aeolian,
    #[n(7)]
    Locrian,
    #[n(8)]
    BluesMaj,
    #[n(9)]
    BluesMin,
    #[n(10)]
    PentatonicMaj,
    #[n(11)]
    PentatonicMin,
    #[n(12)]
    Folk,
    #[n(13)]
    Japanese,
    #[n(14)]
    Gamelan,
    #[n(15)]
    HungarianMin,
    /// CV passes through unmodified; MIDI output still uses nearest chromatic semitone.
    #[n(16)]
    Off,
}

impl Key {
    /// Get the u16 bitmask
    pub fn as_u16_key(&self) -> u16 {
        match self {
            Key::Chromatic => 0b111111111111,
            Key::Ionian => 0b101011010101,
            Key::Dorian => 0b101101010110,
            Key::Phrygian => 0b110101011010,
            Key::Lydian => 0b101010110101,
            Key::Mixolydian => 0b101011010110,
            Key::Aeolian => 0b101101011010,
            Key::Locrian => 0b110101101010,
            Key::BluesMaj => 0b101110010100,
            Key::BluesMin => 0b100101110010,
            Key::PentatonicMaj => 0b101010010100,
            Key::PentatonicMin => 0b100101010010,
            Key::Folk => 0b110111011010,
            Key::Japanese => 0b110001011000,
            Key::Gamelan => 0b110100011000,
            Key::HungarianMin => 0b101100111001,
            // Off: internally treated as Chromatic for MIDI output
            Key::Off => 0b111111111111,
        }
    }
}

/// Volts-per-octave standard. Selects pitch calibration for quantizer and pitch apps.
/// `Standard` = 1V/Oct (Eurorack), `Buchla` = 1.2V/Oct, `Custom(idx)` = user-calibrated curve.
#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize, PostcardBindings)]
pub enum VoltPerOct {
    #[default]
    Standard,
    Buchla,
    /// Index into `GlobalConfig::custom_voct_curves` (0–3).
    Custom(u8),
}

impl VoltPerOct {
    pub fn counts_per_oct(self) -> i16 {
        match self {
            VoltPerOct::Standard => 410,
            VoltPerOct::Buchla => 492,
            VoltPerOct::Custom(_) => 410,
        }
    }

    /// Like `counts_per_oct` but resolves custom curves from the stored calibration data.
    pub fn counts_per_oct_with_curves(self, curves: &[CustomVoOctCurve; 4]) -> i16 {
        match self {
            VoltPerOct::Standard => 410,
            VoltPerOct::Buchla => 492,
            VoltPerOct::Custom(idx) => resolve_custom_cpo(idx, curves) as i16,
        }
    }

    pub fn semitones_per_volt(self) -> f32 {
        match self {
            VoltPerOct::Standard => 12.0,
            VoltPerOct::Buchla => 10.0,
            VoltPerOct::Custom(_) => 12.0,
        }
    }

    pub fn voltage_scale(self) -> f32 {
        match self {
            VoltPerOct::Standard => 1.0,
            VoltPerOct::Buchla => 1.2,
            VoltPerOct::Custom(_) => 1.0,
        }
    }

    /// Like `voltage_scale` but resolves custom curves from calibration data.
    /// Derives scale from `counts_per_oct / 409.5` (the DAC counts for 1V in a 10V range).
    pub fn voltage_scale_with_curves(self, curves: &[CustomVoOctCurve; 4]) -> f32 {
        match self {
            VoltPerOct::Standard => 1.0,
            VoltPerOct::Buchla => 1.2,
            VoltPerOct::Custom(idx) => resolve_custom_cpo(idx, curves) as f32 / 409.5,
        }
    }
}

/// Resolve a Custom curve's calibrated counts-per-octave, clamped to a
/// plausible hardware range and falling back to the nominal Standard value
/// (410) if uncalibrated (0) or implausible. Shared by
/// `counts_per_oct_with_curves`/`voltage_scale_with_curves` so their
/// fallback rule can't drift apart, and so a corrupt or wildly-miscalibrated
/// curve can't produce a negative `i16` count (the raw `u16` would otherwise
/// wrap when cast for any value above `i16::MAX`).
fn resolve_custom_cpo(idx: u8, curves: &[CustomVoOctCurve; 4]) -> u16 {
    let cpo = curves
        .get(idx as usize)
        .map(|c| c.counts_per_oct)
        .unwrap_or(0);
    if cpo == 0 || cpo > 2000 {
        410
    } else {
        cpo
    }
}

/// One user-calibrated V/Oct gain curve stored in `GlobalConfig`.
/// `counts_per_oct = 0` means uncalibrated; apps fall back to the Standard value (410).
#[derive(Clone, Copy, Default, Serialize, Deserialize, PostcardBindings, Encode, Decode)]
pub struct CustomVoOctCurve {
    #[n(0)]
    #[cbor(default)]
    pub counts_per_oct: u16,
}

impl From<VoltPerOct> for Value {
    fn from(value: VoltPerOct) -> Self {
        Value::VoltPerOct(value)
    }
}

impl FromValue for VoltPerOct {
    fn from_value(value: Value) -> Self {
        match value {
            Value::VoltPerOct(v) => v,
            _ => Self::default(),
        }
    }
}

/// Persisted in `GlobalConfig` via CBOR (inside `MidiOutConfig`). New variants
/// may be appended with the next free `#[n(N)]` tag without a migration.
/// **Removing** a variant requires a one-shot FRAM migration (see
/// `storage::migrate_fram`).
#[derive(
    Clone, Copy, Default, Serialize, Deserialize, PostcardBindings, PartialEq, Encode, Decode,
)]
pub enum MidiOutMode {
    #[n(0)]
    None,
    #[default]
    #[n(1)]
    Local,
    #[n(2)]
    MidiThru {
        #[n(0)]
        sources: MidiIn,
    },
    #[n(3)]
    MidiMerge {
        #[n(0)]
        sources: MidiIn,
    },
}

#[derive(Clone, Copy, Serialize, Deserialize, PostcardBindings, PartialEq, Encode, Decode)]
pub struct MidiOutConfig {
    #[n(0)]
    #[cbor(default)]
    pub send_clock: bool,
    #[n(1)]
    #[cbor(default)]
    pub send_transport: bool,
    #[n(2)]
    #[cbor(default)]
    pub mode: MidiOutMode,
}

impl Default for MidiOutConfig {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(clippy::new_without_default)]
impl MidiOutConfig {
    pub const fn new() -> Self {
        Self {
            send_clock: true,
            send_transport: true,
            mode: MidiOutMode::Local,
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PostcardBindings, PartialEq, Encode, Decode)]
pub struct MidiConfig {
    // [usb, out1, out2]
    #[n(0)]
    #[cbor(default)]
    pub outs: [MidiOutConfig; 3],
}

impl Default for MidiConfig {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(clippy::new_without_default)]
impl MidiConfig {
    pub const fn new() -> Self {
        Self {
            outs: [MidiOutConfig::new(); 3],
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PostcardBindings, PartialEq, Encode, Decode)]
pub struct ClockConfig {
    #[n(0)]
    #[cbor(default)]
    pub clock_src: ClockSrc,
    #[n(1)]
    #[cbor(default)]
    pub ext_ppqn: u8,
    #[n(2)]
    #[cbor(default)]
    pub reset_src: ResetSrc,
    #[n(3)]
    #[cbor(default)]
    pub internal_bpm: f32,
    /// Deluge-style swing amount in `[-35, 35]`. `0` = straight.
    #[n(4)]
    #[cbor(default)]
    pub swing_amount: i8,
}

impl Default for ClockConfig {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(clippy::new_without_default)]
impl ClockConfig {
    pub const fn new() -> Self {
        Self {
            ext_ppqn: 24,
            clock_src: ClockSrc::Auto,
            reset_src: ResetSrc::None,
            internal_bpm: 120.0,
            swing_amount: 0,
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize, PostcardBindings, PartialEq, Encode, Decode)]
pub struct QuantizerConfig {
    #[n(0)]
    #[cbor(default)]
    pub key: Key,
    #[n(1)]
    #[cbor(default)]
    pub tonic: Note,
}

#[allow(clippy::new_without_default)]
impl QuantizerConfig {
    pub const fn new() -> Self {
        Self {
            key: Key::Chromatic,
            tonic: Note::C,
        }
    }
}

/// Persisted in `GlobalConfig` via CBOR (inside `AuxJackMode::ClockOut`). New
/// variants may be appended with the next free `#[n(N)]` tag without a
/// migration. **Removing** a variant requires a one-shot FRAM migration (see
/// `storage::migrate_fram`).
#[derive(
    Copy, Clone, Default, Serialize, PartialEq, Deserialize, PostcardBindings, Encode, Decode,
)]
#[cbor(index_only)]
#[repr(u16)]
pub enum ClockDivision {
    #[default]
    #[n(1)]
    _1 = 1,
    #[n(2)]
    _2 = 2,
    #[n(4)]
    _4 = 4,
    #[n(6)]
    _6 = 6,
    #[n(8)]
    _8 = 8,
    #[n(12)]
    _12 = 12,
    // 1 quarter note at 24 ppqn
    #[n(24)]
    _24 = 24,
    // 1 bar at 24 ppqn
    #[n(96)]
    _96 = 96,
    // 2 bars
    #[n(192)]
    _192 = 192,
    // 4 bars
    #[n(384)]
    _384 = 384,
}

/// Persisted in `GlobalConfig` via CBOR (inside `aux: [AuxJackMode; 3]`). New
/// variants may be appended with the next free `#[n(N)]` tag without a
/// migration. **Removing** a variant requires a one-shot FRAM migration (see
/// `storage::migrate_fram`).
#[derive(Clone, Default, Serialize, PartialEq, Deserialize, PostcardBindings, Encode, Decode)]
#[repr(u8)]
pub enum AuxJackMode {
    #[default]
    #[n(0)]
    None,
    #[n(1)]
    ClockOut(#[n(0)] ClockDivision),
    #[n(2)]
    ResetOut,
    /// Gate that is high while the clock is running (between Start/Continue
    /// and Stop on internal and MIDI clocks; while pulses arrive on analog
    /// clocks). On Start it rises together with the Reset pulse.
    #[n(3)]
    RunGateOut,
    /// Input: gate high runs the internal clock, gate low stops it. Same as
    /// Start / Stop from the UI, so it only acts while the internal clock is
    /// the one driving (not under an external clock source).
    #[n(4)]
    RunGateIn,
    /// Input: the jack listens for an analog clock at the given PPQN. The
    /// `Auto` and `Analog` clock sources follow the jacks in this mode.
    #[n(5)]
    ClockIn(#[n(0)] u8),
    /// Input: a pulse on the jack resets the clock. Replaces the Atom /
    /// Meteor / Cube reset sources, which `GlobalConfig::validate` migrates.
    #[n(6)]
    ResetIn,
}

/// `GlobalConfig` is persisted to FRAM as CBOR. To keep the on-FRAM format
/// forward/backward compatible without writing a migration:
///
/// - **Every field has `#[cbor(default)]`.** Missing tags decode as
///   `Default::default()` instead of erroring. Removing a field is just
///   deleting the field; old stored data with that tag is silently skipped.
///   Adding a field is just declaring it with the next free tag — old data
///   without the tag falls back to its `Default`.
/// - **Tags are append-only.** Never reuse an `#[n(N)]` for a different
///   purpose; pick the next unused integer. Reusing a tag would silently
///   reinterpret old stored data.
/// - **Field types must implement `Default`** with a value that's safe if it
///   ever shows up on a device that's missing the field in FRAM.
///
/// This convention applies recursively to every type reachable from
/// `GlobalConfig` through fields tagged `#[cbor(default)]`. Things that *do*
/// require a one-shot migration (handled in `storage::migrate_fram`):
///
/// - Changing the type of an existing field (e.g. `u8 → u16`).
/// - Resizing fixed-size arrays (`[T; N]`) or tuples.
/// - Removing an enum variant while old data may still contain it.
#[derive(Clone, Serialize, Deserialize, PostcardBindings, Encode, Decode)]
pub struct GlobalConfig {
    #[n(0)]
    #[cbor(default)]
    pub aux: [AuxJackMode; 3],
    #[n(1)]
    #[cbor(default)]
    pub clock: ClockConfig,
    #[n(2)]
    #[cbor(default)]
    pub i2c_mode: I2cMode,
    #[n(3)]
    #[cbor(default)]
    pub led_brightness: u8,
    #[n(4)]
    #[cbor(default)]
    pub midi: MidiConfig,
    #[n(5)]
    #[cbor(default)]
    pub quantizer: QuantizerConfig,
    #[n(6)]
    #[cbor(default)]
    pub takeover_mode: TakeoverMode,
    #[n(7)]
    #[cbor(default)]
    pub custom_voct_curves: [CustomVoOctCurve; 4],
    /// When `true`, saving a scene also stores scale and tonic, and loading it
    /// restores them (see `scene_globals`). Off by default.
    #[n(8)]
    #[cbor(default)]
    pub scene_scale: bool,
    /// When `true`, saving a scene also stores BPM and swing, and loading it
    /// restores them (see `scene_globals`). Off by default.
    #[n(9)]
    #[cbor(default)]
    pub scene_clock: bool,
}

impl Default for GlobalConfig {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(clippy::new_without_default)]
impl GlobalConfig {
    pub const fn new() -> Self {
        Self {
            aux: [
                AuxJackMode::ClockOut(ClockDivision::_1),
                AuxJackMode::None,
                AuxJackMode::None,
            ],
            clock: ClockConfig::new(),
            i2c_mode: I2cMode::Leader,
            led_brightness: 150,
            midi: MidiConfig::new(),
            quantizer: QuantizerConfig::new(),
            takeover_mode: TakeoverMode::Pickup,
            custom_voct_curves: [CustomVoOctCurve { counts_per_oct: 0 }; 4],
            scene_scale: false,
            scene_clock: false,
        }
    }

    /// Brings a config saved by an older firmware up to date.
    ///
    /// - A clock source of `None` becomes the default (`Auto`).
    /// - A fixed Atom / Meteor / Cube clock source becomes `Analog`, and that
    ///   jack becomes a `ClockIn` at the old global External PPQN.
    /// - A reset source on Atom / Meteor / Cube becomes a `ResetIn` jack. If
    ///   the same jack is also the clock input, it stays a clock input.
    ///
    /// Idempotent: a config that is already up to date is left alone.
    pub const fn validate(&mut self) {
        match self.clock.clock_src {
            ClockSrc::None => self.clock.clock_src = ClockSrc::Auto,
            ClockSrc::Atom => self.migrate_clock_jack(0),
            ClockSrc::Meteor => self.migrate_clock_jack(1),
            ClockSrc::Cube => self.migrate_clock_jack(2),
            _ => {}
        }
        match self.clock.reset_src {
            ResetSrc::Atom => self.migrate_reset_jack(0),
            ResetSrc::Meteor => self.migrate_reset_jack(1),
            ResetSrc::Cube => self.migrate_reset_jack(2),
            ResetSrc::None => {}
        }
    }

    const fn migrate_clock_jack(&mut self, jack: usize) {
        self.clock.clock_src = ClockSrc::Analog;
        self.aux[jack] = AuxJackMode::ClockIn(self.clock.ext_ppqn);
    }

    const fn migrate_reset_jack(&mut self, jack: usize) {
        self.clock.reset_src = ResetSrc::None;
        if !matches!(self.aux[jack], AuxJackMode::ClockIn(_)) {
            self.aux[jack] = AuxJackMode::ResetIn;
        }
    }

    /// Convert a quantized pitch to DAC counts, resolving any Custom V/Oct
    /// curve from this config's `custom_voct_curves`. Prefer this over
    /// `Pitch::as_counts_with_curves` when a `GlobalConfig` value is already
    /// in hand.
    pub fn pitch_as_counts(&self, pitch: Pitch, range: Range, vpo: VoltPerOct) -> u16 {
        pitch.as_counts_with_curves(range, vpo, &self.custom_voct_curves)
    }

    /// Return DAC counts-per-octave for `vpo`, resolving any Custom V/Oct
    /// curve from this config's `custom_voct_curves`.
    pub fn vpo_counts_per_oct(&self, vpo: VoltPerOct) -> i16 {
        vpo.counts_per_oct_with_curves(&self.custom_voct_curves)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, PostcardBindings)]
pub enum Curve {
    #[default]
    Linear,
    Logarithmic,
    Exponential,
    Deadzone,
}

/// Center output value of [`deadzone_curve`]'s flat zone.
pub const DEADZONE_CENTER: u16 = 2048;
const DEADZONE_HALF_WIDTH: i32 = 307;
const DEADZONE_START: i32 = DEADZONE_CENTER as i32 - DEADZONE_HALF_WIDTH;
const DEADZONE_END: i32 = DEADZONE_CENTER as i32 + DEADZONE_HALF_WIDTH;
const DEADZONE_MAX: i32 = 4095;

/// Linear ramp with a flat zone (~15% of travel) held at the exact center
/// value, so the middle of a fader's travel is easy to land on precisely
/// (e.g. zeroing a bipolar parameter like swing).
fn deadzone_curve(value: u16) -> u16 {
    let value = value as i32;
    let center = DEADZONE_CENTER as i32;
    let out = if value <= DEADZONE_START {
        (value * center) / DEADZONE_START
    } else if value >= DEADZONE_END {
        center + ((value - DEADZONE_END) * (DEADZONE_MAX - center)) / (DEADZONE_MAX - DEADZONE_END)
    } else {
        center
    };
    out.clamp(0, DEADZONE_MAX) as u16
}

/// Inverse of [`deadzone_curve`]. The flat zone maps a whole range of raw
/// inputs to the single output `DEADZONE_CENTER`, so an input exactly equal
/// to it resolves back to the exact center of the flat zone — the canonical
/// representative raw position — rather than to either ramp.
pub fn deadzone_curve_inverse(value: u16) -> u16 {
    let value = (value as i32).clamp(0, DEADZONE_MAX);
    let center = DEADZONE_CENTER as i32;
    let out = if value < center {
        (value * DEADZONE_START) / center
    } else if value > center {
        DEADZONE_END + ((value - center) * (DEADZONE_MAX - DEADZONE_END)) / (DEADZONE_MAX - center)
    } else {
        center
    };
    out.clamp(0, DEADZONE_MAX) as u16
}

// Resolved by `fpapp-sdk` when `libfp` is built for an installed app.
//
// Returns the base of one of the firmware's lookup tables (see
// `constants::table_kind`), so an app reads the firmware's single copy rather
// than linking 8 KiB of its own per table. Declared as a bare `extern` so
// `libfp` keeps no dependency on `fpapp-sdk` — the SDK supplies the symbol, and
// the firmware build never references it.
#[cfg(feature = "fpapp-host")]
unsafe extern "C" {
    fn fpapp_table_base(kind: u8) -> *const u16;
}

/// One entry from the firmware-owned table `kind`.
///
/// The two bodies are the only difference between a firmware build and an app
/// build; every caller above is identical in both. `index` is already reduced
/// below `table_kind::LEN` by each caller.
///
/// An unknown `kind` yields 0. Both bodies reach that only for an identifier
/// this build does not define, which `table_kind_resolves_to_its_own_table`
/// proves cannot happen for any `Curve` or `Waveform` variant.
#[cfg(not(feature = "fpapp-host"))]
#[inline]
fn table_at(kind: u8, index: usize) -> u16 {
    match constants::table_for_kind(kind) {
        Some(table) => table[index],
        None => 0,
    }
}

#[cfg(feature = "fpapp-host")]
#[inline]
fn table_at(kind: u8, index: usize) -> u16 {
    // SAFETY: `fpapp_table_base` returns either null or a pointer to a
    // `[u16; LEN]` living in firmware flash for the lifetime of the process,
    // and `index` is already reduced below `LEN`.
    unsafe {
        let base = fpapp_table_base(kind);
        if base.is_null() {
            return 0;
        }
        core::ptr::read(base.add(index))
    }
}

impl Curve {
    /// The firmware table this curve reads, or `None` if it is computed.
    pub const fn table_kind(&self) -> Option<u8> {
        match self {
            Curve::Exponential => Some(constants::table_kind::CURVE_EXP),
            Curve::Logarithmic => Some(constants::table_kind::CURVE_LOG),
            Curve::Linear | Curve::Deadzone => None,
        }
    }

    pub fn at(&self, value: u16) -> u16 {
        let value = value.min(4095);
        match self {
            Curve::Linear => value,
            Curve::Deadzone => deadzone_curve(value),
            Curve::Exponential | Curve::Logarithmic => match self.table_kind() {
                Some(kind) => table_at(kind, value as usize),
                None => value,
            },
        }
    }

    pub fn cycle(&self) -> Curve {
        match self {
            Curve::Linear => Curve::Exponential,
            Curve::Exponential => Curve::Logarithmic,
            Curve::Logarithmic => Curve::Linear,
            Curve::Deadzone => Curve::Linear,
        }
    }
}

impl FromValue for Curve {
    fn from_value(value: Value) -> Self {
        match value {
            Value::Curve(c) => c,
            _ => Self::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, PostcardBindings)]
pub enum Waveform {
    #[default]
    Triangle,
    Saw,
    SawInv,
    Square,
    Sine,
}

impl Waveform {
    /// The firmware table this waveform reads. Every waveform is table-driven.
    pub const fn table_kind(&self) -> u8 {
        use constants::table_kind as tk;
        match self {
            Waveform::Sine => tk::WAVEFORM_SINE,
            Waveform::Triangle => tk::WAVEFORM_TRIANGLE,
            Waveform::Saw => tk::WAVEFORM_SAW,
            Waveform::SawInv => tk::WAVEFORM_SAW_INV,
            Waveform::Square => tk::WAVEFORM_SQUARE,
        }
    }

    pub fn at(&self, index: usize) -> u16 {
        table_at(self.table_kind(), index % constants::table_kind::LEN)
    }

    pub fn cycle(&self) -> Waveform {
        match self {
            Waveform::Sine => Waveform::Triangle,
            Waveform::Triangle => Waveform::Saw,
            Waveform::Saw => Waveform::SawInv,
            Waveform::SawInv => Waveform::Square,
            Waveform::Square => Waveform::Sine,
        }
    }
}

impl FromValue for Waveform {
    fn from_value(value: Value) -> Self {
        match value {
            Value::Waveform(w) => w,
            _ => Self::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, PostcardBindings)]
pub enum Color {
    #[default]
    White,
    Yellow,
    Orange,
    Red,
    Lime,
    Green,
    Cyan,
    SkyBlue,
    Blue,
    Violet,
    Pink,
    PaleGreen,
    Sand,
    Rose,
    Salmon,
    LightBlue,
    Custom(u8, u8, u8),
}

const PALETTE: [Color; 16] = [
    Color::White,
    Color::Pink,
    Color::Yellow,
    Color::Cyan,
    Color::Salmon,
    Color::Lime,
    Color::Orange,
    Color::Green,
    Color::SkyBlue,
    Color::Red,
    Color::PaleGreen,
    Color::Blue,
    Color::Sand,
    Color::Violet,
    Color::LightBlue,
    Color::Rose,
];

impl From<usize> for Color {
    fn from(value: usize) -> Self {
        PALETTE[value]
    }
}

impl From<Color> for RGB8 {
    fn from(value: Color) -> Self {
        match value {
            Color::White => WHITE,
            Color::Pink => PINK,
            Color::Yellow => YELLOW,
            Color::Cyan => CYAN,
            Color::Salmon => SALMON,
            Color::Lime => LIME,
            Color::Orange => ORANGE,
            Color::Green => GREEN,
            Color::SkyBlue => SKY_BLUE,
            Color::Red => RED,
            Color::PaleGreen => PALE_GREEN,
            Color::Blue => BLUE,
            Color::Sand => SAND,
            Color::Violet => VIOLET,
            Color::LightBlue => LIGHT_BLUE,
            Color::Rose => ROSE,
            Color::Custom(r, g, b) => RGB8 { r, g, b },
        }
    }
}

impl FromValue for Color {
    fn from_value(value: Value) -> Self {
        match value {
            Value::Color(c) => c,
            _ => Self::default(),
        }
    }
}

#[derive(Clone, Copy)]
pub enum Brightness {
    Off,
    Low,
    Mid,
    High,
    Custom(u8),
}

impl From<Brightness> for u8 {
    fn from(value: Brightness) -> Self {
        match value {
            Brightness::Off => 0,
            Brightness::Low => 110,
            Brightness::Mid => 180,
            Brightness::High => 255,
            Brightness::Custom(value) => value,
        }
    }
}

#[derive(Clone, Copy, Default, Serialize, Deserialize, PostcardBindings)]
pub enum AppIcon {
    #[default]
    Fader,
    AdEnv,
    Random,
    Euclid,
    Attenuate,
    Die,
    Quantize,
    Sequence,
    Note,
    EnvFollower,
    SoftRandom,
    Sine,
    NoteBox,
    SequenceSquare,
    NoteGrid,
    KnobRound,
    Stereo,
    Sift,
}

/// Display condition for a param: shown in the configurator only while the
/// controlling param at index `param` holds one of the listed values. Purely a
/// UI hint — a hidden param still exists, keeps its stored value and is saved
/// like any other.
///
/// The controlling param's value is read as a number:
/// - `Enum`: the variant index.
/// - `bool` and `MidiNrpn`: 0 for off, 1 for on.
/// - `MidiMode`: 0 for `Note`, 1 for `Cc`.
/// - `MidiOut` and `MidiIn`: 0 when no port is enabled, 1 when any is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, PostcardBindings)]
pub struct ShowIf {
    /// Index of the controlling param. It cannot itself be conditional.
    pub param: u8,
    /// Bit `n` set = shown while the controlling param's value is `n`.
    pub mask: u32,
}

impl ShowIf {
    pub const fn new(param: u8, values: &[u8]) -> Self {
        let mut mask = 0u32;
        let mut index = 0;
        while index < values.len() {
            assert!(values[index] < 32, "ShowIf value must be below 32");
            mask |= 1 << values[index];
            index += 1;
        }
        ShowIf { param, mask }
    }

    /// Shown while the controlling param is on (value 1, see above).
    pub const fn on(param: u8) -> Self {
        Self::new(param, &[1])
    }

    /// Whether `mask` only names values the `source` param can take.
    const fn fits(source: &Param, mask: u32) -> bool {
        match source {
            Param::Enum { variants, .. } => variants.len() < 32 && mask >> variants.len() == 0,
            Param::bool { .. }
            | Param::MidiNrpn
            | Param::MidiMode
            | Param::MidiOut
            | Param::MidiIn => mask >> 2 == 0,
            _ => false,
        }
    }
}

#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Serialize, PostcardBindings)]
pub enum Param {
    None,
    i32 {
        name: &'static str,
        min: i32,
        max: i32,
    },
    f32 {
        name: &'static str,
        min: f32,
        max: f32,
    },
    bool {
        name: &'static str,
    },
    Enum {
        name: &'static str,
        variants: &'static [&'static str],
    },
    Curve {
        name: &'static str,
        variants: &'static [Curve],
    },
    Waveform {
        name: &'static str,
        variants: &'static [Waveform],
    },
    Color {
        name: &'static str,
        variants: &'static [Color],
    },
    Range {
        name: &'static str,
        variants: &'static [Range],
    },
    Note {
        name: &'static str,
        variants: &'static [Note],
    },
    MidiCc {
        name: &'static str,
    },
    MidiChannel {
        name: &'static str,
    },
    MidiIn,
    MidiMode,
    MidiNote {
        name: &'static str,
    },
    MidiOut,
    MidiNrpn,
    VoltPerOct,
}

impl Param {
    const fn metadata_is_ascii(&self) -> bool {
        match self {
            Self::None
            | Self::MidiIn
            | Self::MidiMode
            | Self::MidiOut
            | Self::MidiNrpn
            | Self::VoltPerOct => true,
            Self::i32 { name, .. }
            | Self::f32 { name, .. }
            | Self::bool { name }
            | Self::Curve { name, .. }
            | Self::Waveform { name, .. }
            | Self::Color { name, .. }
            | Self::Range { name, .. }
            | Self::Note { name, .. }
            | Self::MidiCc { name }
            | Self::MidiChannel { name }
            | Self::MidiNote { name } => name.is_ascii(),
            Self::Enum { name, variants } => {
                if !name.is_ascii() {
                    return false;
                }
                let mut index = 0;
                while index < variants.len() {
                    if !variants[index].is_ascii() {
                        return false;
                    }
                    index += 1;
                }
                true
            }
        }
    }
}

#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, PostcardBindings)]
pub enum Value {
    i32(i32),
    f32(f32),
    bool(bool),
    Enum(usize),
    Curve(Curve),
    Waveform(Waveform),
    Color(Color),
    Range(Range),
    Note(Note),
    MidiCc(MidiCc),
    MidiChannel(MidiChannel),
    MidiIn(MidiIn),
    MidiMode(MidiMode),
    MidiNote(MidiNote),
    MidiOut(MidiOut),
    MidiNrpn(bool),
    VoltPerOct(VoltPerOct),
}

impl From<Curve> for Value {
    fn from(value: Curve) -> Self {
        Value::Curve(value)
    }
}

impl From<Waveform> for Value {
    fn from(value: Waveform) -> Self {
        Value::Waveform(value)
    }
}

impl From<Color> for Value {
    fn from(value: Color) -> Self {
        Value::Color(value)
    }
}

impl From<Range> for Value {
    fn from(value: Range) -> Self {
        Value::Range(value)
    }
}

impl From<Note> for Value {
    fn from(value: Note) -> Self {
        Value::Note(value)
    }
}

impl From<MidiCc> for Value {
    fn from(value: MidiCc) -> Self {
        Value::MidiCc(value)
    }
}

impl From<MidiChannel> for Value {
    fn from(value: MidiChannel) -> Self {
        Value::MidiChannel(value)
    }
}

impl From<MidiIn> for Value {
    fn from(value: MidiIn) -> Self {
        Value::MidiIn(value)
    }
}

impl From<MidiMode> for Value {
    fn from(value: MidiMode) -> Self {
        Value::MidiMode(value)
    }
}

impl From<MidiNote> for Value {
    fn from(value: MidiNote) -> Self {
        Value::MidiNote(value)
    }
}

impl From<MidiOut> for Value {
    fn from(value: MidiOut) -> Self {
        Value::MidiOut(value)
    }
}

impl From<i32> for Value {
    fn from(value: i32) -> Self {
        Value::i32(value)
    }
}

impl From<f32> for Value {
    fn from(value: f32) -> Self {
        Value::f32(value)
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Value::bool(value)
    }
}

impl From<usize> for Value {
    fn from(value: usize) -> Self {
        Value::Enum(value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, PostcardBindings)]
pub enum FpAppSection {
    Manual,
    Setup,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, PostcardBindings)]
pub enum FpAppStatus {
    Ok,
    InvalidSlot,
    Busy,
    NoInstall,
    EmptyPackage,
    PackageTooLarge,
    UnexpectedOffset,
    ChunkTooLarge,
    Incomplete,
    ActiveApp,
    IncompatibleFirmware,
    DuplicateAppId,
    InvalidPackage,
    RuntimeTooLarge,
    /// The package declares more channels than this build has.
    UnsupportedChannelCount,
    FlashError,
}

#[derive(Serialize, Deserialize, PostcardBindings)]
pub enum ConfigMsgIn {
    Ping,
    GetAllApps,
    GetGlobalConfig,
    SetGlobalConfig(GlobalConfig),
    GetLayout,
    SetLayout(Layout),
    GetAllAppParams,
    GetAppParams {
        layout_id: u8,
    },
    SetAppParams {
        layout_id: u8,
        values: [Option<Value>; APP_MAX_PARAMS],
    },
    FactoryReset,
    GetVersion,
    /// Set `output_jack` to `dac_counts` (0-10V DAC range), then measure the
    /// frequency on `aux_input` (0=Atom, 1=Meteor, 2=Cube). Responds with
    /// `VoOctFrequency` or `VoOctCalError`. Call twice with dac_counts=410
    /// then dac_counts=2460 to get the two reference frequencies.
    MeasureVoOct {
        output_jack: u8,
        aux_input: u8,
        dac_counts: u16,
    },
    /// Set `output_jack` to `dac_counts` (0-10V DAC range) and hold it there.
    /// Used for manual V/Oct calibration where the user reads the resulting
    /// frequency off an external meter. Responds with `VoOctOutputSet`.
    SetVoOctOutput {
        output_jack: u8,
        dac_counts: u16,
    },
    /// Release `output_jack` back to high-Z so apps can reclaim it. Responds
    /// with `VoOctOutputSet`.
    ReleaseVoOctOutput {
        output_jack: u8,
    },
    GetFpAppSupport,
    GetFpAppSlots,
    BeginFpAppInstall {
        slot: u8,
        total_len: u32,
    },
    WriteFpAppChunk {
        offset: u32,
        len: u16,
        data: FpAppChunk,
    },
    CommitFpAppInstall,
    AbortFpAppInstall,
    RemoveFpApp {
        slot: u8,
    },
    ReadFpAppSection {
        slot: u8,
        section: FpAppSection,
        offset: u32,
    },
    /// Apps whose params changed on the device since the last call (or since
    /// boot), e.g. through a panel gesture calling `ParamStore::update`.
    /// Answers the same way as `GetAllAppParams`, but only for apps that
    /// actually changed — a device with nothing new answers an empty batch.
    /// Meant to be polled periodically; each app is reported once per change.
    GetChangedAppParams,
}

#[derive(Clone, Serialize, PostcardBindings)]
#[allow(clippy::large_enum_variant)]
pub enum ConfigMsgOut<'a> {
    Pong,
    BatchMsgStart(usize),
    BatchMsgEnd,
    GlobalConfig(GlobalConfig),
    Layout {
        layout: Layout,
        /// True only on the `SetLayout` reply that immediately precedes a
        /// firmware-initiated `sys_reset()` (see #675's arena-budget
        /// check in `faderpunk::apps::layout_exceeds_arena_budget`).
        /// Lets the client tell a normal layout update apart from one
        /// about to be followed by a brief, deliberate disconnect, so it
        /// can suspend connection-health polling instead of treating the
        /// reset as a dropped connection. Always `false` on `GetLayout`'s
        /// reply.
        rebooting: bool,
    },
    AppConfig(u8, usize, ConfigMeta<'a>),
    AppState(u8, &'a [Value]),
    Version {
        major: u8,
        minor: u8,
        patch: u8,
    },
    /// Frequency measured on the selected AUX input during V/Oct calibration.
    VoOctFrequency {
        freq_hz: f32,
    },
    /// V/Oct calibration measurement failed (no signal or timeout).
    VoOctCalError,
    /// Acknowledges `SetVoOctOutput` / `ReleaseVoOctOutput`.
    VoOctOutputSet,
    FpAppSupport {
        /// Which firmware build this is. Provenance for diagnostics only —
        /// compatibility is decided by `abi_major`/`abi_minor`.
        firmware_abi: [u8; 32],
        abi_major: u16,
        abi_minor: u16,
        slots: u8,
        max_package_len: u32,
        chunk_size: u16,
    },
    FpAppSlot {
        slot: u8,
        app_id: u8,
        version_major: u16,
        version_minor: u16,
        version_patch: u16,
        channels: u8,
        name: &'a str,
        description: &'a str,
        author: &'a str,
        has_manual: bool,
        has_setup: bool,
        has_settings: bool,
        signed: bool,
        /// This app hung the device and has been held back from running. It
        /// stays installed and visible so the user can see which one it was.
        quarantined: bool,
    },
    FpAppSlotEmpty {
        slot: u8,
    },
    FpAppSectionChunk {
        slot: u8,
        section: FpAppSection,
        offset: u32,
        total_len: u32,
        len: u16,
        data: FpAppChunk,
    },
    FpAppResult(FpAppStatus),
}

pub struct Config<const N: usize> {
    len: usize,
    name: &'static str,
    description: &'static str,
    params: [Param; N],
    show_if: [Option<ShowIf>; N],
    color: Color,
    icon: AppIcon,
}

impl<const N: usize> Config<N> {
    pub const fn new(
        name: &'static str,
        description: &'static str,
        color: Color,
        icon: AppIcon,
    ) -> Self {
        assert!(N <= APP_MAX_PARAMS, "Too many params");
        // postcard-bindgen's JavaScript codec only round-trips ASCII strings.
        assert!(
            name.is_ascii(),
            "App name must contain only ASCII characters"
        );
        assert!(
            description.is_ascii(),
            "App description must contain only ASCII characters"
        );
        Config {
            color,
            description,
            icon,
            len: 0,
            name,
            params: [const { Param::None }; N],
            show_if: [const { None }; N],
        }
    }

    pub const fn add_param(self, param: Param) -> Self {
        self.push(param, None)
    }

    /// Like `add_param`, but the configurator only shows the param while
    /// `show_if` holds. The controlling param may come before or after it, but
    /// cannot itself be conditional (no chains).
    pub const fn add_param_if(self, param: Param, show_if: ShowIf) -> Self {
        let source = show_if.param as usize;
        assert!(source < N, "ShowIf must reference a param of this Config");
        assert!(source != self.len, "ShowIf cannot reference its own param");
        // A later controlling param is checked once it is added (see `push`).
        if source < self.len {
            assert!(
                self.show_if[source].is_none(),
                "ShowIf cannot depend on a conditional param"
            );
            assert!(
                ShowIf::fits(&self.params[source], show_if.mask),
                "ShowIf must reference an Enum, bool, MIDI Mode, NRPN, MIDI In or MIDI Out \
                 param, with values in range"
            );
        }
        self.push(param, Some(show_if))
    }

    const fn push(mut self, param: Param, show_if: Option<ShowIf>) -> Self {
        assert!(
            param.metadata_is_ascii(),
            "Parameter metadata must contain only ASCII characters"
        );
        // Params added earlier may already point at this one.
        let mut earlier = 0;
        while earlier < self.len {
            if let Some(pointer) = self.show_if[earlier] {
                if pointer.param as usize == self.len {
                    assert!(
                        show_if.is_none(),
                        "ShowIf cannot depend on a conditional param"
                    );
                    assert!(
                        ShowIf::fits(&param, pointer.mask),
                        "ShowIf must reference an Enum, bool, MIDI Mode, NRPN, MIDI In or MIDI \
                         Out param, with values in range"
                    );
                }
            }
            earlier += 1;
        }
        self.params[self.len] = param;
        self.show_if[self.len] = show_if;
        let new_len = self.len + 1;
        Config {
            color: self.color,
            description: self.description,
            icon: self.icon,
            len: new_len,
            name: self.name,
            params: self.params,
            show_if: self.show_if,
        }
    }

    pub fn get_meta(&self) -> ConfigMeta<'_> {
        // Most apps have no conditional params; skip the per-param entries.
        let show_if: &[Option<ShowIf>] = if self.show_if.iter().any(Option::is_some) {
            &self.show_if
        } else {
            &[]
        };
        (
            N,
            self.name,
            self.description,
            self.color,
            self.icon,
            &self.params,
            show_if,
        )
    }
}

/// Supported DAC ranges
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PostcardBindings, PartialEq, Eq)]
#[repr(u8)]
pub enum Range {
    // 0 - 10V
    #[default]
    _0_10V,
    // 0 - 5V
    _0_5V,
    // -5 - 5V
    _Neg5_5V,
}

impl Range {
    // TODO: We might want to not need this in apps (handle it differently)
    pub fn is_bipolar(&self) -> bool {
        *self == Range::_Neg5_5V
    }
}

impl From<Range> for DACRANGE {
    fn from(value: Range) -> Self {
        match value {
            Range::_0_10V => DACRANGE::Rg0_10v,
            Range::_0_5V => DACRANGE::Rg0_10v,
            Range::_Neg5_5V => DACRANGE::RgNeg5_5v,
        }
    }
}
impl From<Range> for ADCRANGE {
    fn from(value: Range) -> Self {
        match value {
            Range::_0_10V => ADCRANGE::Rg0_10v,
            Range::_0_5V => ADCRANGE::Rg0_10v,
            Range::_Neg5_5V => ADCRANGE::RgNeg5_5v,
        }
    }
}

impl FromValue for Range {
    fn from_value(value: Value) -> Self {
        match value {
            Value::Range(r) => r,
            _ => Self::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, PostcardBindings)]
pub struct MidiCc(u16);

impl MidiCc {
    pub fn as_u16(&self) -> u16 {
        self.0
    }
}

impl FromValue for MidiCc {
    fn from_value(value: Value) -> Self {
        match value {
            Value::MidiCc(m) => m,
            _ => Self::default(),
        }
    }
}

impl From<u8> for MidiCc {
    fn from(value: u8) -> Self {
        Self(value as u16)
    }
}

impl From<u16> for MidiCc {
    fn from(value: u16) -> Self {
        Self(value.min(16383))
    }
}

impl From<i32> for MidiCc {
    fn from(value: i32) -> Self {
        Self((value.clamp(0, 16383)) as u16)
    }
}

impl From<MidiCc> for u7 {
    fn from(value: MidiCc) -> Self {
        u7::from_int_lossy(value.0 as u8)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, PostcardBindings)]
pub struct MidiChannel(u8);

impl FromValue for MidiChannel {
    fn from_value(value: Value) -> Self {
        match value {
            Value::MidiChannel(m) => m,
            _ => Self::default(),
        }
    }
}

impl Default for MidiChannel {
    fn default() -> Self {
        MidiChannel(1)
    }
}

impl From<u8> for MidiChannel {
    fn from(value: u8) -> Self {
        Self(value.min(16))
    }
}

impl From<MidiChannel> for u4 {
    fn from(value: MidiChannel) -> Self {
        u4::from_int_lossy(value.0.saturating_sub(1).min(15))
    }
}

#[derive(
    Clone, Copy, Debug, PartialEq, Serialize, Deserialize, PostcardBindings, Encode, Decode,
)]
#[cbor(transparent)]
// [usb, din]
pub struct MidiIn(#[n(0)] pub [bool; 2]);

impl Default for MidiIn {
    fn default() -> Self {
        Self([true; 2])
    }
}

impl FromValue for MidiIn {
    fn from_value(value: Value) -> Self {
        match value {
            Value::MidiIn(m) => m,
            _ => Self::default(),
        }
    }
}

impl MidiIn {
    pub fn is_some(&self) -> bool {
        self.0.iter().any(|i| *i)
    }

    pub fn is_none(&self) -> bool {
        !self.is_some()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, PostcardBindings)]
pub struct MidiNote(u8);

impl FromValue for MidiNote {
    fn from_value(value: Value) -> Self {
        match value {
            Value::MidiNote(m) => m,
            _ => Self::default(),
        }
    }
}

impl From<u8> for MidiNote {
    fn from(value: u8) -> Self {
        Self(value.min(127))
    }
}

impl From<i32> for MidiNote {
    fn from(value: i32) -> Self {
        Self(value.clamp(0, 127) as u8)
    }
}

impl From<MidiNote> for u7 {
    fn from(value: MidiNote) -> Self {
        u7::from_int_lossy(value.0)
    }
}

impl Add<MidiNote> for MidiNote {
    type Output = Self;

    fn add(self, rhs: MidiNote) -> Self::Output {
        Self(self.0.saturating_add(rhs.0).min(127))
    }
}

impl MidiNote {
    /// Transpose a MidiNote by +/- semitones
    pub fn transpose(&mut self, semitones: i8) -> Self {
        Self((self.0 as i8 + semitones).clamp(0, 127) as u8)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, PostcardBindings)]
#[repr(u8)]
pub enum MidiMode {
    #[default]
    Note,
    Cc,
}

impl FromValue for MidiMode {
    fn from_value(value: Value) -> Self {
        match value {
            Value::MidiMode(m) => m,
            _ => Self::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, PostcardBindings)]
// [usb, out1, out2]
pub struct MidiOut(pub [bool; 3]);

impl FromValue for MidiOut {
    fn from_value(value: Value) -> Self {
        match value {
            Value::MidiOut(m) => m,
            _ => Self::default(),
        }
    }
}

impl Default for MidiOut {
    fn default() -> Self {
        Self([true; 3])
    }
}

impl MidiOut {
    pub fn is_some(&self) -> bool {
        self.0.iter().any(|i| *i)
    }

    pub fn is_none(&self) -> bool {
        !self.is_some()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn show_if_builds_a_mask_from_values() {
        assert_eq!(
            ShowIf::new(0, &[5]),
            ShowIf {
                param: 0,
                mask: 1 << 5
            }
        );
        assert_eq!(ShowIf::new(2, &[0, 3]).mask, 0b1001);
    }

    #[test]
    fn get_meta_omits_show_if_unless_a_param_is_conditional() {
        let plain = Config::<2>::new("Plain", "", Color::Blue, AppIcon::Fader)
            .add_param(Param::bool { name: "A" })
            .add_param(Param::bool { name: "B" });
        assert!(plain.get_meta().6.is_empty());

        let conditional = Config::<2>::new("Cond", "", Color::Blue, AppIcon::Fader)
            .add_param(Param::bool { name: "A" })
            .add_param_if(Param::bool { name: "B" }, ShowIf::new(0, &[1]));
        assert_eq!(
            conditional.get_meta().6,
            &[
                None,
                Some(ShowIf {
                    param: 0,
                    mask: 0b10
                })
            ]
        );
    }

    #[test]
    #[should_panic(expected = "ShowIf must reference an Enum")]
    fn show_if_rejects_out_of_range_enum_value() {
        let _ = Config::<2>::new("Bad", "", Color::Blue, AppIcon::Fader)
            .add_param(Param::Enum {
                name: "M",
                variants: &["a", "b"],
            })
            .add_param_if(Param::bool { name: "A" }, ShowIf::new(0, &[2]));
    }

    #[test]
    fn show_if_allows_a_later_controlling_param() {
        let config = Config::<2>::new("Fwd", "", Color::Blue, AppIcon::Fader)
            .add_param_if(Param::MidiCc { name: "CC" }, ShowIf::on(1))
            .add_param(Param::MidiOut);
        assert_eq!(config.get_meta().6[0], Some(ShowIf::on(1)));
    }

    #[test]
    #[should_panic(expected = "ShowIf cannot reference its own param")]
    fn show_if_rejects_self_reference() {
        let _ = Config::<1>::new("Bad", "", Color::Blue, AppIcon::Fader)
            .add_param_if(Param::bool { name: "A" }, ShowIf::on(0));
    }

    #[test]
    #[should_panic(expected = "ShowIf must reference a param of this Config")]
    fn show_if_rejects_param_beyond_the_config() {
        let _ = Config::<1>::new("Bad", "", Color::Blue, AppIcon::Fader)
            .add_param_if(Param::bool { name: "A" }, ShowIf::on(1));
    }

    #[test]
    #[should_panic(expected = "ShowIf must reference an Enum")]
    fn show_if_rejects_a_later_controlling_param_of_the_wrong_kind() {
        let _ = Config::<2>::new("Bad", "", Color::Blue, AppIcon::Fader)
            .add_param_if(Param::bool { name: "A" }, ShowIf::on(1))
            .add_param(Param::i32 {
                name: "B",
                min: 0,
                max: 1,
            });
    }

    #[test]
    #[should_panic(expected = "ShowIf cannot depend on a conditional param")]
    fn show_if_rejects_chains_through_a_later_param() {
        let _ = Config::<3>::new("Bad", "", Color::Blue, AppIcon::Fader)
            .add_param_if(Param::bool { name: "A" }, ShowIf::on(1))
            .add_param_if(Param::bool { name: "B" }, ShowIf::on(2))
            .add_param(Param::bool { name: "C" });
    }

    #[test]
    fn show_if_accepts_midi_routing_params_as_controllers() {
        let _ = Config::<4>::new("Midi", "", Color::Blue, AppIcon::Fader)
            .add_param(Param::MidiOut)
            .add_param(Param::MidiMode)
            .add_param_if(Param::MidiCc { name: "CC" }, ShowIf::on(0))
            .add_param_if(Param::MidiNote { name: "N" }, ShowIf::new(1, &[0]));
    }

    #[test]
    #[should_panic(expected = "ShowIf cannot depend on a conditional param")]
    fn show_if_rejects_chains() {
        let _ = Config::<3>::new("Bad", "", Color::Blue, AppIcon::Fader)
            .add_param(Param::bool { name: "A" })
            .add_param_if(Param::bool { name: "B" }, ShowIf::new(0, &[1]))
            .add_param_if(Param::bool { name: "C" }, ShowIf::new(1, &[1]));
    }

    /// The custom V/Oct fallback must be identical for a built-in app and an
    /// installed one.
    ///
    /// An installed app cannot see `GlobalConfig`, so it fetches one curve
    /// through the host and hands `libfp` an array with only that entry filled.
    /// This asserts that shortcut agrees with the firmware's full array for
    /// every case that matters, including the ones where `resolve_custom_cpo`
    /// substitutes 410: uncalibrated (0), out of range, and implausible values.
    /// A fallback applied on one side but not the other is exactly the
    /// divergence this is meant to close.
    #[test]
    fn one_populated_curve_matches_the_full_array() {
        let pitch = crate::quantizer::Pitch {
            octave: 3,
            note: Note::C,
            raw: None,
        };

        for (idx, cpo) in [
            (0u8, 500u16),
            (1, 410),
            (2, 0),
            (3, 9999),
            (4, 500),
            (255, 500),
        ] {
            let vpo = VoltPerOct::Custom(idx);

            // What the firmware has: every curve populated.
            let full = [CustomVoOctCurve {
                counts_per_oct: cpo,
            }; 4];

            // What an installed app builds: one entry, at the index it asked for.
            let mut sparse = [CustomVoOctCurve { counts_per_oct: 0 }; 4];
            if let Some(curve) = sparse.get_mut(idx as usize) {
                curve.counts_per_oct = cpo;
            }

            assert_eq!(
                vpo.counts_per_oct_with_curves(&full),
                vpo.counts_per_oct_with_curves(&sparse),
                "counts/oct diverged for Custom({idx}) at {cpo}"
            );
            assert_eq!(
                pitch.as_counts_with_curves(Range::_0_5V, vpo, &full),
                pitch.as_counts_with_curves(Range::_0_5V, vpo, &sparse),
                "DAC counts diverged for Custom({idx}) at {cpo}"
            );
        }
    }

    /// The non-custom curves must not consult the array at all, or an installed
    /// app would need a host round trip to compute a constant.
    #[test]
    fn standard_and_buchla_ignore_the_custom_curves() {
        let populated = [CustomVoOctCurve {
            counts_per_oct: 777,
        }; 4];
        let empty = [CustomVoOctCurve { counts_per_oct: 0 }; 4];
        for vpo in [VoltPerOct::Standard, VoltPerOct::Buchla] {
            assert_eq!(
                vpo.counts_per_oct_with_curves(&populated),
                vpo.counts_per_oct_with_curves(&empty)
            );
            assert_eq!(vpo.counts_per_oct_with_curves(&empty), vpo.counts_per_oct());
        }
    }

    /// Every `Curve`/`Waveform` variant must resolve to *its own* table.
    ///
    /// This is the check the rest of the gate suite structurally cannot make.
    /// A transposed pair — `Saw` pointing at `SawInv`, `CURVE_EXP` at the log
    /// table — still compiles, still links, still runs, and every other test
    /// still passes. Only the audio is wrong. Comparing by address rather than
    /// by content makes a transposition or a copy-paste impossible to miss.
    #[test]
    fn table_kind_resolves_to_its_own_table() {
        use crate::constants::{
            table_for_kind, CURVE_EXP, CURVE_LOG, WAVEFORM_SAW, WAVEFORM_SAW_INV, WAVEFORM_SINE,
            WAVEFORM_SQUARE, WAVEFORM_TRIANGLE,
        };

        let expected: [(u8, &'static [u16; 4096]); 7] = [
            (Waveform::Sine.table_kind(), &WAVEFORM_SINE),
            (Waveform::Triangle.table_kind(), &WAVEFORM_TRIANGLE),
            (Waveform::Saw.table_kind(), &WAVEFORM_SAW),
            (Waveform::SawInv.table_kind(), &WAVEFORM_SAW_INV),
            (Waveform::Square.table_kind(), &WAVEFORM_SQUARE),
            (Curve::Exponential.table_kind().unwrap(), &CURVE_EXP),
            (Curve::Logarithmic.table_kind().unwrap(), &CURVE_LOG),
        ];

        for (kind, want) in expected {
            let got = table_for_kind(kind)
                .unwrap_or_else(|| panic!("table kind {kind} does not resolve to a table"));
            assert!(
                core::ptr::eq(got, want),
                "table kind {kind} resolves to the wrong table"
            );
        }

        // No two kinds may name the same table, which is what a copy-paste in
        // either mapping would produce.
        for (i, (a, _)) in expected.iter().enumerate() {
            for (b, _) in expected.iter().skip(i + 1) {
                assert_ne!(a, b, "two variants share table kind {a}");
                assert!(
                    !core::ptr::eq(table_for_kind(*a).unwrap(), table_for_kind(*b).unwrap()),
                    "table kinds {a} and {b} resolve to the same table"
                );
            }
        }
    }

    /// A kind this build does not define must read as 0, never as a wild index.
    #[test]
    fn unknown_table_kind_is_not_indexed() {
        assert!(crate::constants::table_for_kind(7).is_none());
        assert!(crate::constants::table_for_kind(u8::MAX).is_none());
        assert_eq!(super::table_at(7, 0), 0);
        assert_eq!(super::table_at(u8::MAX, 4095), 0);
    }

    /// The curves that are computed rather than table-driven must stay that
    /// way, or `at` would silently route them through `table_at`.
    #[test]
    fn computed_curves_name_no_table() {
        assert!(Curve::Linear.table_kind().is_none());
        assert!(Curve::Deadzone.table_kind().is_none());
        assert_eq!(Curve::Linear.at(1234), 1234);
        assert_eq!(Curve::Deadzone.at(2048), crate::DEADZONE_CENTER);
    }
    use super::{
        AppIcon, Color, Config, ConfigMsgIn, ConfigMsgOut, CustomVoOctCurve, FpAppSection, Layout,
        Param, VoltPerOct, FPAPP_CHUNK_BLOCKS, FPAPP_CHUNK_BLOCK_SIZE, FPAPP_CHUNK_SIZE,
        GLOBAL_CHANNELS,
    };
    use heapless::Vec;

    #[test]
    fn config_accepts_ascii_metadata() {
        let _ = Config::<1>::new(
            "Clock Divider+",
            "CV/OCT routing (1-16)",
            Color::Yellow,
            AppIcon::Fader,
        )
        .add_param(Param::Enum {
            name: "Division / Mode",
            variants: &["1/2", "x2 + gate"],
        });
    }

    #[test]
    #[should_panic(expected = "App name must contain only ASCII characters")]
    fn config_rejects_non_ascii_name() {
        let _ = Config::<0>::new("Arp de Lévy", "Sequencer", Color::Yellow, AppIcon::Fader);
    }

    #[test]
    #[should_panic(expected = "App description must contain only ASCII characters")]
    fn config_rejects_non_ascii_description() {
        let _ = Config::<0>::new("Sequencer", "Café sequencer", Color::Yellow, AppIcon::Fader);
    }

    #[test]
    #[should_panic(expected = "Parameter metadata must contain only ASCII characters")]
    fn config_rejects_non_ascii_parameter_name() {
        let _ = Config::<1>::new("Sequencer", "Sequencer", Color::Yellow, AppIcon::Fader)
            .add_param(Param::bool { name: "Activé" });
    }

    #[test]
    #[should_panic(expected = "Parameter metadata must contain only ASCII characters")]
    fn config_rejects_non_ascii_enum_variant() {
        let _ = Config::<1>::new("Sequencer", "Sequencer", Color::Yellow, AppIcon::Fader)
            .add_param(Param::Enum {
                name: "Mode",
                variants: &["Normal", "Lévy"],
            });
    }

    #[test]
    fn custom_cpo_falls_back_to_standard_when_uncalibrated_or_implausible() {
        let uncalibrated = [CustomVoOctCurve::default(); 4];
        assert_eq!(
            VoltPerOct::Custom(0).counts_per_oct_with_curves(&uncalibrated),
            410
        );

        // A wildly-miscalibrated curve above the plausible range must not be
        // used verbatim: cast to i16 it would otherwise wrap negative.
        let mut wild = [CustomVoOctCurve::default(); 4];
        wild[0].counts_per_oct = 43_000;
        assert_eq!(VoltPerOct::Custom(0).counts_per_oct_with_curves(&wild), 410);
        // Falls back to the same resolved 410 counts/oct as the counts
        // variant above (410 / 409.5), not an artificial exact 1.0 — the two
        // variants must agree on what "uncalibrated" resolves to.
        assert!(
            (VoltPerOct::Custom(0).voltage_scale_with_curves(&wild) - 410.0 / 409.5).abs() < 1e-6
        );

        // A plausible calibrated curve is used as-is, consistently between
        // the counts and scale variants (410/409.5 would disagree otherwise).
        let mut calibrated = [CustomVoOctCurve::default(); 4];
        calibrated[0].counts_per_oct = 450;
        assert_eq!(
            VoltPerOct::Custom(0).counts_per_oct_with_curves(&calibrated),
            450
        );
        assert!(
            (VoltPerOct::Custom(0).voltage_scale_with_curves(&calibrated) - 450.0 / 409.5).abs()
                < 1e-6
        );
    }

    fn mock_get_channels(app_id: u8) -> Option<usize> {
        match app_id {
            1 => Some(1), // App 1 takes 2 channels
            2 => Some(4), // App 2 takes 4 channels
            3 => Some(3), // App 3 takes 3 channels
            _ => None,    // Any other app_id is invalid
        }
    }

    #[test]
    fn validate_no_changes() {
        let mut layout = Layout([None; GLOBAL_CHANNELS]);
        layout.0[0] = Some((1, 1, 0));
        layout.0[4] = Some((2, 4, 1));
        let original_layout = layout.0;

        let changed = layout.validate(mock_get_channels);

        assert!(!changed);
        assert_eq!(layout.0, original_layout);
    }

    #[test]
    fn validate_removes_overlapping() {
        let mut layout = Layout([None; GLOBAL_CHANNELS]);
        // App 2 is valid (takes 4 channels: 0, 1, 2, 3)
        layout.0[0] = Some((2, 4, 0));
        // App 3 overlaps with App 2 (tries to start at channel 2 but channels 2, 3 overlap with App 2)
        layout.0[2] = Some((3, 3, 1));
        // App 1 is valid and doesn't overlap
        layout.0[5] = Some((1, 1, 2));

        let changed = layout.validate(mock_get_channels);

        assert!(changed);
        // App 2 should remain (processed first)
        assert_eq!(layout.0[0], Some((2, 4, 0)));
        // App 3 should be removed (overlaps)
        assert_eq!(layout.0[2], None);
        // App 1 should remain
        assert_eq!(layout.0[5], Some((1, 1, 2)));
    }

    #[test]
    fn validate_removes_out_of_bounds() {
        let mut layout = Layout([None; GLOBAL_CHANNELS]);
        // This app goes from channel 14 up to 18, which is beyond GLOBAL_CHANNELS (16)
        layout.0[14] = Some((2, 4, 0));

        let changed = layout.validate(mock_get_channels);

        assert!(changed);
        // The out-of-bounds app should be removed
        assert_eq!(layout.0[14], None);
        assert!(layout.0.iter().all(|&app| app.is_none()));
    }

    #[test]
    fn validate_removes_invalid_id() {
        let mut layout = Layout([None; GLOBAL_CHANNELS]);
        // App ID 99 is not valid according to mock_get_channels
        layout.0[0] = Some((99, 2, 0));

        let changed = layout.validate(mock_get_channels);

        assert!(changed);
        assert_eq!(layout.0[0], None);
    }

    #[test]
    fn validate_corrects_channel_size() {
        let mut layout = Layout([None; GLOBAL_CHANNELS]);
        // The stored channel size is 99, but mock_get_channels returns 1 for app_id 1
        layout.0[0] = Some((1, 99, 0));

        let changed = layout.validate(mock_get_channels);

        assert!(changed);
        // The channel size should be corrected to 1
        assert_eq!(layout.0[0], Some((1, 1, 0)));
    }

    #[test]
    fn validate_resolves_duplicate_and_oob_layout_ids() {
        let mut layout = Layout([None; GLOBAL_CHANNELS]);
        // Set up layout with duplicates and an out-of-bounds ID
        layout.0[0] = Some((1, 1, 5)); // Valid
        layout.0[2] = Some((1, 1, 2)); // Will be kept
        layout.0[4] = Some((1, 1, 2)); // Duplicate of ID 2
        layout.0[6] = Some((1, 1, 16)); // Out of bounds (>= GLOBAL_CHANNELS)
        layout.0[8] = Some((1, 1, 5)); // Duplicate of ID 5

        let changed = layout.validate(mock_get_channels);
        assert!(changed);

        // Expected layout_id assignments based on iteration order
        assert_eq!(layout.0[0].unwrap().2, 5);
        assert_eq!(layout.0[2].unwrap().2, 2);
        assert_eq!(layout.0[4].unwrap().2, 0); // First free ID
        assert_eq!(layout.0[6].unwrap().2, 1); // Second free ID
        assert_eq!(layout.0[8].unwrap().2, 3); // Third free ID

        // Verify all final layout_ids are unique
        let mut final_ids: Vec<u8, { GLOBAL_CHANNELS }> = Vec::new();
        for (_, _, _, layout_id) in layout.iter() {
            assert!(!final_ids.contains(&layout_id));
            final_ids.push(layout_id).unwrap();
        }
    }

    // ---- CBOR storage / migration tests ----
    //
    // These pin down the behaviour the rest of the storage layer relies on:
    //   1. CBOR round-trips current persisted types.
    //   2. Adding a `#[cbor(default)]` field is forward-compatible: data written
    //      by an older shape decodes into the newer shape with the new field
    //      defaulted.
    //   3. Removing a field is backward-compatible: data written by an older
    //      shape decodes into the newer (slimmer) shape with the dropped field
    //      silently skipped.
    //   4. v1.8.2 postcard `GlobalConfig` data fails to decode as the current
    //      postcard `GlobalConfig` (which is what makes the migration's
    //      "current first, V0 fallback" strategy safe).

    use super::*;
    use minicbor::{Decode, Encode};
    use serde::{Deserialize, Serialize};

    fn cbor_encode_to_vec<T: Encode<()>>(value: &T) -> heapless::Vec<u8, 256> {
        let mut buf = [0u8; 256];
        let initial = buf.len();
        let mut writer: &mut [u8] = &mut buf[..];
        minicbor::encode(value, &mut writer).unwrap();
        let written = initial - writer.len();
        heapless::Vec::from_slice(&buf[..written]).unwrap()
    }

    #[test]
    fn cbor_round_trip_default_global_config() {
        let original = GlobalConfig::new();
        let encoded = cbor_encode_to_vec(&original);
        let decoded: GlobalConfig = minicbor::decode(&encoded).unwrap();

        assert_eq!(decoded.led_brightness, original.led_brightness);
        assert_eq!(
            decoded.clock.internal_bpm.to_bits(),
            original.clock.internal_bpm.to_bits()
        );
        assert_eq!(decoded.clock.swing_amount, original.clock.swing_amount);
        assert_eq!(decoded.i2c_mode as u8, I2cMode::Leader as u8);
    }

    #[test]
    fn default_clock_source_is_auto() {
        assert!(GlobalConfig::new().clock.clock_src == ClockSrc::Auto);
        assert!(ClockSrc::default() == ClockSrc::Auto);
    }

    #[test]
    fn validate_replaces_none_clock_source_with_default() {
        let mut config = GlobalConfig::new();
        config.clock.clock_src = ClockSrc::None;
        config.validate();
        assert!(config.clock.clock_src == ClockSrc::Auto);

        // Every other choice is left alone.
        config.clock.clock_src = ClockSrc::Internal;
        config.validate();
        assert!(config.clock.clock_src == ClockSrc::Internal);
    }

    #[test]
    fn validate_migrates_fixed_analog_clock_and_reset_sources() {
        // As saved by an older firmware: Meteor is the clock at 4 PPQN, Cube
        // the reset source, and both jacks were forced to `None`.
        let mut config = GlobalConfig::new();
        config.clock.clock_src = ClockSrc::Meteor;
        config.clock.ext_ppqn = 4;
        config.clock.reset_src = ResetSrc::Cube;
        config.aux = [
            AuxJackMode::ClockOut(ClockDivision::_1),
            AuxJackMode::None,
            AuxJackMode::None,
        ];
        config.validate();
        assert!(config.clock.clock_src == ClockSrc::Analog);
        assert!(config.clock.reset_src == ResetSrc::None);
        assert!(config.aux[0] == AuxJackMode::ClockOut(ClockDivision::_1));
        assert!(config.aux[1] == AuxJackMode::ClockIn(4));
        assert!(config.aux[2] == AuxJackMode::ResetIn);

        // Running it again changes nothing (an edited PPQN stays).
        config.aux[1] = AuxJackMode::ClockIn(24);
        config.validate();
        assert!(config.aux[1] == AuxJackMode::ClockIn(24));
        assert!(config.clock.clock_src == ClockSrc::Analog);
    }

    #[test]
    fn validate_keeps_clock_in_when_the_reset_source_is_the_same_jack() {
        let mut config = GlobalConfig::new();
        config.clock.clock_src = ClockSrc::Atom;
        config.clock.reset_src = ResetSrc::Atom;
        config.validate();
        assert!(config.clock.clock_src == ClockSrc::Analog);
        assert!(config.clock.reset_src == ResetSrc::None);
        assert!(config.aux[0] == AuxJackMode::ClockIn(24));
    }

    #[test]
    fn validate_leaves_other_clock_sources_alone() {
        for src in [
            ClockSrc::Auto,
            ClockSrc::Analog,
            ClockSrc::Internal,
            ClockSrc::MidiIn,
            ClockSrc::MidiUsb,
        ] {
            let mut config = GlobalConfig::new();
            config.clock.clock_src = src;
            let aux = config.aux.clone();
            config.validate();
            assert!(config.clock.clock_src == src);
            assert!(config.aux == aux);
        }
    }

    #[test]
    fn cbor_round_trip_clock_in_and_reset_in_aux_modes() {
        let mut original = GlobalConfig::new();
        original.aux = [
            AuxJackMode::ClockIn(8),
            AuxJackMode::ResetIn,
            AuxJackMode::RunGateIn,
        ];
        let encoded = cbor_encode_to_vec(&original);
        let decoded: GlobalConfig = minicbor::decode(&encoded).unwrap();
        assert!(decoded.aux[0] == AuxJackMode::ClockIn(8));
        assert!(decoded.aux[1] == AuxJackMode::ResetIn);
        assert!(decoded.aux[2] == AuxJackMode::RunGateIn);
    }

    #[test]
    fn cbor_round_trip_run_gate_in_aux_mode() {
        let mut original = GlobalConfig::new();
        original.aux = [
            AuxJackMode::RunGateIn,
            AuxJackMode::RunGateOut,
            AuxJackMode::None,
        ];
        let encoded = cbor_encode_to_vec(&original);
        let decoded: GlobalConfig = minicbor::decode(&encoded).unwrap();

        assert!(decoded.aux[0] == AuxJackMode::RunGateIn);
        assert!(decoded.aux[1] == AuxJackMode::RunGateOut);
        assert!(decoded.aux[2] == AuxJackMode::None);
    }

    #[test]
    fn cbor_round_trip_run_gate_out_aux_mode() {
        let mut original = GlobalConfig::new();
        original.aux = [
            AuxJackMode::RunGateOut,
            AuxJackMode::ClockOut(ClockDivision::_24),
            AuxJackMode::ResetOut,
        ];
        let encoded = cbor_encode_to_vec(&original);
        let decoded: GlobalConfig = minicbor::decode(&encoded).unwrap();

        assert!(decoded.aux[0] == AuxJackMode::RunGateOut);
        assert!(decoded.aux[1] == AuxJackMode::ClockOut(ClockDivision::_24));
        assert!(decoded.aux[2] == AuxJackMode::ResetOut);
    }

    #[test]
    fn cbor_field_added_decodes_with_default() {
        // V1: a struct shaped like an "older" version.
        #[derive(Encode, Decode)]
        struct V1 {
            #[n(0)]
            x: u32,
            #[n(1)]
            y: u32,
        }

        // V2: same tags, plus a new field that uses cbor(default).
        #[derive(Encode, Decode, Debug, PartialEq)]
        struct V2 {
            #[n(0)]
            #[cbor(default)]
            x: u32,
            #[n(1)]
            #[cbor(default)]
            y: u32,
            #[n(2)]
            #[cbor(default)]
            z: u32,
        }

        let v1 = V1 { x: 42, y: 7 };
        let bytes = cbor_encode_to_vec(&v1);
        let v2: V2 = minicbor::decode(&bytes).unwrap();
        assert_eq!(v2, V2 { x: 42, y: 7, z: 0 });
    }

    #[test]
    fn cbor_field_removed_skips_unknown_tag() {
        // V2: an "older" version that wrote a y field.
        #[derive(Encode, Decode)]
        struct V2 {
            #[n(0)]
            x: u32,
            #[n(1)]
            y: u32,
        }

        // V3: the y field has been removed.
        #[derive(Encode, Decode, Debug, PartialEq)]
        struct V3 {
            #[n(0)]
            x: u32,
        }

        let v2 = V2 { x: 42, y: 999 };
        let bytes = cbor_encode_to_vec(&v2);
        let v3: V3 = minicbor::decode(&bytes).unwrap();
        assert_eq!(v3, V3 { x: 42 });
    }

    #[test]
    fn cbor_postcard_data_does_not_decode_as_cbor() {
        // After migration, FRAM holds CBOR. If the schema header somehow gets
        // lost and migrate_fram runs on already-migrated data, the postcard
        // legacy decoders must reject the CBOR bytes (so we don't clobber).
        let original = GlobalConfig::new();
        let cbor_bytes = cbor_encode_to_vec(&original);

        let postcard_result: Result<GlobalConfig, _> = postcard::from_bytes(&cbor_bytes);
        assert!(
            postcard_result.is_err(),
            "postcard must reject CBOR-encoded GlobalConfig bytes"
        );
    }

    /// Mirror of v1.8.2's `ClockConfig` shape, used only by the migration
    /// regression tests below.
    #[derive(Serialize, Deserialize)]
    struct ClockConfigPreSwing {
        clock_src: ClockSrc,
        ext_ppqn: u8,
        reset_src: ResetSrc,
        internal_bpm: f32,
    }

    /// Mirror of v1.8.2's `GlobalConfig` shape (no `swing_amount` in clock).
    #[derive(Serialize, Deserialize)]
    struct GlobalConfigPreSwing {
        aux: [AuxJackMode; 3],
        clock: ClockConfigPreSwing,
        i2c_mode: I2cMode,
        led_brightness: u8,
        midi: MidiConfig,
        quantizer: QuantizerConfig,
        takeover_mode: TakeoverMode,
    }

    fn make_v18_default() -> GlobalConfigPreSwing {
        GlobalConfigPreSwing {
            aux: [
                AuxJackMode::ClockOut(ClockDivision::_1),
                AuxJackMode::None,
                AuxJackMode::None,
            ],
            clock: ClockConfigPreSwing {
                clock_src: ClockSrc::Internal,
                ext_ppqn: 24,
                reset_src: ResetSrc::None,
                internal_bpm: 120.0,
            },
            i2c_mode: I2cMode::Leader,
            led_brightness: 150,
            midi: MidiConfig::new(),
            quantizer: QuantizerConfig::new(),
            takeover_mode: TakeoverMode::Pickup,
        }
    }

    #[test]
    fn v18_postcard_data_fails_current_postcard_decode() {
        // The migration's correctness rests on this invariant: v1.8.2 stored
        // bytes are always 1 byte short of what the current GlobalConfig
        // postcard decoder needs (the missing `swing_amount`). Without it,
        // the "try current first" path could mis-decode v1.8.2 data as
        // pre-fix v1.9 data with shifted fields.
        let v18 = make_v18_default();
        let mut buf = [0u8; 256];
        let bytes = postcard::to_slice(&v18, &mut buf).unwrap();

        let result: Result<GlobalConfig, _> = postcard::from_bytes(bytes);
        assert!(
            result.is_err(),
            "v1.8.2 postcard data must NOT decode as current postcard GlobalConfig"
        );
    }

    #[test]
    fn v18_postcard_data_decodes_as_pre_swing_shape() {
        // The fallback path: same legacy bytes, decoded with the v1.8.2-shaped
        // type, must succeed.
        let v18 = make_v18_default();
        let mut buf = [0u8; 256];
        let bytes = postcard::to_slice(&v18, &mut buf).unwrap();

        let decoded: GlobalConfigPreSwing = postcard::from_bytes(bytes).unwrap();
        assert_eq!(decoded.led_brightness, 150);
        assert_eq!(decoded.clock.ext_ppqn, 24);
        assert_eq!(decoded.clock.internal_bpm.to_bits(), 120.0_f32.to_bits());
    }

    #[test]
    fn pre_fix_v19_postcard_data_decodes_as_current() {
        // Pre-fix v1.9 betas wrote postcard `GlobalConfig` with the swing
        // field present. The "try current first" path must accept it as-is.
        let original = GlobalConfig::new();
        let mut buf = [0u8; 256];
        let bytes = postcard::to_slice(&original, &mut buf).unwrap();

        let decoded: GlobalConfig = postcard::from_bytes(bytes).unwrap();
        assert_eq!(decoded.led_brightness, 150);
        assert_eq!(decoded.clock.swing_amount, 0);
        assert_eq!(decoded.i2c_mode as u8, I2cMode::Leader as u8);
    }

    #[test]
    fn brightness_round_trips_through_v18_migration() {
        // Reproduction of a real hardware report: brightness 111 on v1.8.2
        // came back as 100 after upgrading to fixed v1.9. Pin down that the
        // postcard-V0 → CBOR migration preserves an arbitrary u8 brightness
        // exactly (no clamping, no off-by-one).
        let mut v18 = make_v18_default();
        v18.led_brightness = 111;
        let mut buf = [0u8; 256];
        let bytes = postcard::to_slice(&v18, &mut buf).unwrap();

        // Step 1: migration reads the legacy bytes via GlobalConfigPreSwing.
        let decoded_v0: GlobalConfigPreSwing = postcard::from_bytes(bytes).unwrap();
        assert_eq!(decoded_v0.led_brightness, 111);

        // Step 2: migration would convert to current GlobalConfig (we mirror
        // the From<GlobalConfigV0> conversion in storage.rs here).
        let migrated = GlobalConfig {
            aux: decoded_v0.aux,
            clock: ClockConfig {
                clock_src: decoded_v0.clock.clock_src,
                ext_ppqn: decoded_v0.clock.ext_ppqn,
                reset_src: decoded_v0.clock.reset_src,
                internal_bpm: decoded_v0.clock.internal_bpm,
                swing_amount: 0,
            },
            i2c_mode: decoded_v0.i2c_mode,
            led_brightness: decoded_v0.led_brightness,
            midi: decoded_v0.midi,
            quantizer: decoded_v0.quantizer,
            takeover_mode: decoded_v0.takeover_mode,
            custom_voct_curves: Default::default(),
            scene_scale: false,
            scene_clock: false,
        };
        assert_eq!(migrated.led_brightness, 111);

        // Step 3: round-trip through CBOR (what migration actually writes,
        // and what every subsequent boot reads).
        let encoded = cbor_encode_to_vec(&migrated);
        let decoded: GlobalConfig = minicbor::decode(&encoded).unwrap();
        assert_eq!(decoded.led_brightness, 111);
    }

    /// Mirror of v1.7.0's `GlobalConfig` shape (no `takeover_mode`, no
    /// `swing_amount`).
    #[derive(Serialize, Deserialize)]
    struct GlobalConfigV170 {
        aux: [AuxJackMode; 3],
        clock: ClockConfigPreSwing,
        i2c_mode: I2cMode,
        led_brightness: u8,
        midi: MidiConfig,
        quantizer: QuantizerConfig,
    }

    fn make_v17_default() -> GlobalConfigV170 {
        GlobalConfigV170 {
            aux: [
                AuxJackMode::ClockOut(ClockDivision::_1),
                AuxJackMode::None,
                AuxJackMode::None,
            ],
            clock: ClockConfigPreSwing {
                clock_src: ClockSrc::Internal,
                ext_ppqn: 24,
                reset_src: ResetSrc::None,
                internal_bpm: 120.0,
            },
            i2c_mode: I2cMode::Leader,
            led_brightness: 150,
            midi: MidiConfig::new(),
            quantizer: QuantizerConfig::new(),
        }
    }

    #[test]
    fn v17_postcard_data_fails_current_and_v18_postcard_decode() {
        // v1.7.0 data is 2 bytes shorter than current and 1 byte shorter than
        // v1.8.x. Both larger shapes must fail so the V170 fallback is the one
        // that actually runs.
        let v17 = make_v17_default();
        let mut buf = [0u8; 256];
        let bytes = postcard::to_slice(&v17, &mut buf).unwrap();

        let current: Result<GlobalConfig, _> = postcard::from_bytes(bytes);
        assert!(current.is_err(), "v1.7.0 must NOT decode as current");
        let v18: Result<GlobalConfigPreSwing, _> = postcard::from_bytes(bytes);
        assert!(v18.is_err(), "v1.7.0 must NOT decode as v1.8.x");
    }

    #[test]
    fn v17_postcard_data_decodes_as_v170_shape() {
        let v17 = make_v17_default();
        let mut buf = [0u8; 256];
        let bytes = postcard::to_slice(&v17, &mut buf).unwrap();

        let decoded: GlobalConfigV170 = postcard::from_bytes(bytes).unwrap();
        assert_eq!(decoded.led_brightness, 150);
        assert_eq!(decoded.clock.internal_bpm.to_bits(), 120.0_f32.to_bits());
    }

    #[test]
    fn brightness_round_trips_through_v170_migration() {
        // Same hardware-bug regression as the v1.8.x test, one version older:
        // brightness 111 set on v1.7.0 must survive the postcard-V170 → CBOR
        // migration unchanged. `swing_amount` and `takeover_mode` come back as
        // their `Default::default()` values.
        let mut v17 = make_v17_default();
        v17.led_brightness = 111;
        let mut buf = [0u8; 256];
        let bytes = postcard::to_slice(&v17, &mut buf).unwrap();

        let decoded_v17: GlobalConfigV170 = postcard::from_bytes(bytes).unwrap();
        assert_eq!(decoded_v17.led_brightness, 111);

        // Mirror the From<GlobalConfigV170> conversion from storage.rs.
        let migrated = GlobalConfig {
            aux: decoded_v17.aux,
            clock: ClockConfig {
                clock_src: decoded_v17.clock.clock_src,
                ext_ppqn: decoded_v17.clock.ext_ppqn,
                reset_src: decoded_v17.clock.reset_src,
                internal_bpm: decoded_v17.clock.internal_bpm,
                swing_amount: 0,
            },
            i2c_mode: decoded_v17.i2c_mode,
            led_brightness: decoded_v17.led_brightness,
            midi: decoded_v17.midi,
            quantizer: decoded_v17.quantizer,
            takeover_mode: TakeoverMode::Pickup,
            custom_voct_curves: Default::default(),
            scene_scale: false,
            scene_clock: false,
        };
        assert_eq!(migrated.led_brightness, 111);
        assert_eq!(migrated.clock.swing_amount, 0);

        let encoded = cbor_encode_to_vec(&migrated);
        let decoded: GlobalConfig = minicbor::decode(&encoded).unwrap();
        assert_eq!(decoded.led_brightness, 111);
        assert_eq!(decoded.clock.swing_amount, 0);
    }

    #[test]
    fn deadzone_curve_covers_full_range_at_endpoints() {
        assert_eq!(Curve::Deadzone.at(0), 0);
        assert_eq!(Curve::Deadzone.at(4095), 4095);
    }

    #[test]
    fn deadzone_curve_flat_zone_holds_exact_center() {
        let start = DEADZONE_START as u16;
        let end = DEADZONE_END as u16;
        for raw in [start, start + 50, DEADZONE_CENTER, end - 50, end] {
            assert_eq!(Curve::Deadzone.at(raw), DEADZONE_CENTER);
        }
    }

    #[test]
    fn deadzone_curve_inverse_returns_center_for_center_input() {
        assert_eq!(deadzone_curve_inverse(DEADZONE_CENTER), DEADZONE_CENTER);
    }

    #[test]
    fn deadzone_curve_inverse_round_trips_ramp_values() {
        // Values right at DEADZONE_START/END are excluded: the forward curve
        // already returns exactly DEADZONE_CENTER there (same as the flat
        // zone), so their inverse is legitimately ambiguous.
        let just_below_start = (DEADZONE_START - 1) as u16;
        let just_above_end = (DEADZONE_END + 1) as u16;
        for raw in [
            0,
            500,
            1000,
            1500,
            just_below_start,
            just_above_end,
            3000,
            3500,
            4095,
        ] {
            let warped = Curve::Deadzone.at(raw);
            let recovered = deadzone_curve_inverse(warped);
            assert!(
                (recovered as i32 - raw as i32).abs() <= 1,
                "raw={raw} warped={warped} recovered={recovered}"
            );
        }
    }

    #[test]
    fn fpapp_chunk_messages_fit_config_protocol_and_round_trip() {
        let data = [[0xa5; FPAPP_CHUNK_BLOCK_SIZE]; FPAPP_CHUNK_BLOCKS];
        let mut request_buf = [0u8; crate::sysex::MAX_PAYLOAD_SIZE];
        let request = ConfigMsgIn::WriteFpAppChunk {
            offset: 123,
            len: FPAPP_CHUNK_SIZE as u16,
            data,
        };
        let encoded = postcard::to_slice(&request, &mut request_buf).unwrap();
        assert!(encoded.len() <= crate::sysex::MAX_PAYLOAD_SIZE);

        let decoded: ConfigMsgIn = postcard::from_bytes(encoded).unwrap();
        match decoded {
            ConfigMsgIn::WriteFpAppChunk { offset, len, data } => {
                assert_eq!(offset, 123);
                assert_eq!(len, FPAPP_CHUNK_SIZE as u16);
                assert_eq!(data, [[0xa5; FPAPP_CHUNK_BLOCK_SIZE]; FPAPP_CHUNK_BLOCKS]);
            }
            _ => panic!("decoded the wrong request variant"),
        }

        let mut response_buf = [0u8; crate::sysex::MAX_PAYLOAD_SIZE];
        let response = ConfigMsgOut::FpAppSectionChunk {
            slot: 2,
            section: FpAppSection::Manual,
            offset: 456,
            total_len: 789,
            len: FPAPP_CHUNK_SIZE as u16,
            data,
        };
        let encoded = postcard::to_slice(&response, &mut response_buf).unwrap();
        assert!(encoded.len() <= crate::sysex::MAX_PAYLOAD_SIZE);

        // Responses borrow app metadata and therefore intentionally serialize
        // only. Encoding the largest response proves its wire size fits the
        // same 512-byte transport envelope.
    }
}
