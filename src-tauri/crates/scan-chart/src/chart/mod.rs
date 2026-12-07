//! Port of `chart/` (note parsing, track hashing and chart scanning).

pub(crate) mod chart_parser;
pub(crate) mod chart_scanner;
pub(crate) mod midi_file;
pub(crate) mod midi_parser;
pub(crate) mod notes_parser;
pub(crate) mod track_hasher;

use serde::{Deserialize, Serialize};

use crate::interfaces::{Difficulty, DrumType, Instrument};
use crate::serde_helpers::js_number;

pub use notes_parser::parse_chart_file;
pub use track_hasher::{TrackHash, calculate_track_hash};

/// The .ini properties that impact chart parsing. (`IniChartModifiers`)
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
pub struct IniChartModifiers {
    #[serde(with = "js_number")]
    pub song_length: f64,
    #[serde(with = "js_number")]
    pub hopo_frequency: f64,
    pub eighthnote_hopo: bool,
    #[serde(with = "js_number")]
    pub multiplier_note: f64,
    #[serde(with = "js_number")]
    pub sustain_cutoff_threshold: f64,
    #[serde(with = "js_number")]
    pub chord_snap_threshold: f64,
    pub five_lane_drums: bool,
    pub pro_drums: bool,
}

impl Default for IniChartModifiers {
    /// `defaultIniChartModifiers`
    fn default() -> Self {
        Self {
            song_length: 0.0,
            hopo_frequency: 0.0,
            eighthnote_hopo: false,
            multiplier_note: 0.0,
            sustain_cutoff_threshold: -1.0,
            chord_snap_threshold: 0.0,
            five_lane_drums: false,
            pro_drums: false,
        }
    }
}

/// The format of a chart file.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum ChartFormat {
    Chart,
    Mid,
}

/// Note types. Specific values are standardized; they are constants used in the track hash calculation.
pub mod note_types {
    pub const OPEN: u8 = 0;
    pub const GREEN: u8 = 1;
    pub const RED: u8 = 2;
    pub const YELLOW: u8 = 3;
    pub const BLUE: u8 = 4;
    pub const ORANGE: u8 = 5;
    pub const BLACK1: u8 = 6;
    pub const BLACK2: u8 = 7;
    pub const BLACK3: u8 = 8;
    pub const WHITE1: u8 = 9;
    pub const WHITE2: u8 = 10;
    pub const WHITE3: u8 = 11;
    pub const KICK: u8 = 12;
    pub const RED_DRUM: u8 = 13;
    pub const YELLOW_DRUM: u8 = 14;
    pub const BLUE_DRUM: u8 = 15;
    pub const GREEN_DRUM: u8 = 16;
}
/// A `note_types` value.
pub type NoteType = u8;

/// Note flags (a bitmask). Specific values are standardized; they are constants used in the track hash calculation.
pub mod note_flags {
    pub const NONE: u32 = 0;
    pub const STRUM: u32 = 1;
    pub const HOPO: u32 = 2;
    pub const TAP: u32 = 4;
    pub const DOUBLE_KICK: u32 = 8;
    pub const TOM: u32 = 16;
    pub const CYMBAL: u32 = 32;
    pub const DISCO_NOFLIP: u32 = 64;
    pub const DISCO: u32 = 128;
    pub const FLAM: u32 = 256;
    pub const GHOST: u32 = 512;
    pub const ACCENT: u32 = 1024;
}

/// Event types produced by the .chart and .mid parsers. (`eventTypes`; discriminants match the JS values)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum EventType {
    StarPower = 0,
    SoloSection = 1,
    RejectedStarPower = 2,
    SoloSectionStart = 3,
    SoloSectionEnd = 4,
    Open = 5,
    Green = 6,
    Red = 7,
    Yellow = 8,
    Blue = 9,
    Orange = 10,
    Black1 = 11,
    Black2 = 12,
    Black3 = 13,
    White1 = 14,
    White2 = 15,
    White3 = 16,
    Kick = 17,
    Kick2x = 18,
    RedDrum = 19,
    YellowDrum = 20,
    BlueDrum = 21,
    FiveOrangeFourGreenDrum = 22,
    FiveGreenDrum = 23,
    FlexLaneSingle = 24,
    FlexLaneDouble = 25,
    FreestyleSection = 26,
    ForceOpen = 27,
    ForceTap = 28,
    ForceStrum = 29,
    ForceHopo = 30,
    ForceUnnatural = 31,
    ForceFlam = 32,
    YellowTomMarker = 33,
    BlueTomMarker = 34,
    GreenTomMarker = 35,
    YellowCymbalMarker = 36,
    BlueCymbalMarker = 37,
    GreenCymbalMarker = 38,
    RedGhost = 39,
    YellowGhost = 40,
    BlueGhost = 41,
    FiveOrangeFourGreenGhost = 42,
    FiveGreenGhost = 43,
    KickGhost = 44,
    RedAccent = 45,
    YellowAccent = 46,
    BlueAccent = 47,
    FiveOrangeFourGreenAccent = 48,
    FiveGreenAccent = 49,
    KickAccent = 50,
    DiscoFlipOff = 51,
    DiscoFlipOn = 52,
    DiscoNoFlipOn = 53,
    EnableChartDynamics = 54,
}

/// A note or note modifier in a raw track. (`RawChartData['trackData'][number]['trackEvents'][number]`)
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TrackEvent {
    pub tick: f64,
    pub length: f64,
    pub event_type: EventType,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RawPhrase {
    pub tick: f64,
    pub length: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RawFlexLane {
    pub tick: f64,
    pub length: f64,
    pub is_double: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RawFreestyleSection {
    pub tick: f64,
    pub length: f64,
    pub is_coda: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RawTrack {
    pub instrument: Instrument,
    pub difficulty: Difficulty,
    pub star_power_sections: Vec<RawPhrase>,
    pub rejected_star_power_sections: Vec<RawPhrase>,
    pub solo_sections: Vec<RawPhrase>,
    pub flex_lanes: Vec<RawFlexLane>,
    pub drum_freestyle_sections: Vec<RawFreestyleSection>,
    pub track_events: Vec<TrackEvent>,
}

impl RawTrack {
    pub fn new(instrument: Instrument, difficulty: Difficulty) -> Self {
        Self {
            instrument,
            difficulty,
            star_power_sections: Vec::new(),
            rejected_star_power_sections: Vec::new(),
            solo_sections: Vec::new(),
            flex_lanes: Vec::new(),
            drum_freestyle_sections: Vec::new(),
            track_events: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RawTempo {
    pub tick: f64,
    pub beats_per_minute: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RawTimeSignature {
    pub tick: f64,
    /// `NaN` stands in for a JS `undefined` numerator (a truncated .mid event).
    pub numerator: f64,
    pub denominator: f64,
}

/// The common format that both .mid and .chart parsers target. (`RawChartData`)
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RawChartData {
    pub chart_ticks_per_beat: f64,
    pub metadata: ChartMetadata,
    pub has_lyrics: bool,
    pub has_vocals: bool,
    pub tempos: Vec<RawTempo>,
    pub time_signatures: Vec<RawTimeSignature>,
    pub sections: Vec<(f64, String)>,
    pub end_events: Vec<f64>,
    pub track_data: Vec<RawTrack>,
}

/// Song metadata stored in a .chart file's `[Song]` section. (Always empty for .mid files.)
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct ChartMetadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub genre: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charter: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub diff_guitar: Option<f64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub delay: Option<f64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub preview_start_time: Option<f64>,
}

/// The result of `parse_chart_file`. (`ParsedChart`)
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ParsedChart {
    #[serde(with = "js_number")]
    pub resolution: f64,
    pub drum_type: Option<DrumType>,
    pub metadata: ChartMetadata,
    pub has_lyrics: bool,
    pub has_vocals: bool,
    pub has_forced_notes: bool,
    pub end_events: Vec<TimedEvent>,
    pub tempos: Vec<Tempo>,
    pub time_signatures: Vec<TimeSignature>,
    pub sections: Vec<Section>,
    pub track_data: Vec<ParsedTrack>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TimedEvent {
    #[serde(with = "js_number")]
    pub tick: f64,
    #[serde(with = "js_number")]
    pub ms_time: f64,
    #[serde(with = "js_number")]
    pub ms_length: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tempo {
    #[serde(with = "js_number")]
    pub tick: f64,
    #[serde(with = "js_number")]
    pub beats_per_minute: f64,
    #[serde(with = "js_number")]
    pub ms_time: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TimeSignature {
    #[serde(with = "js_number")]
    pub tick: f64,
    /// `NaN` (omitted when serialized) stands for the JS `undefined` a truncated .mid event produces.
    #[serde(with = "js_number", default = "nan", skip_serializing_if = "is_nan")]
    pub numerator: f64,
    #[serde(with = "js_number")]
    pub denominator: f64,
    #[serde(with = "js_number")]
    pub ms_time: f64,
    #[serde(with = "js_number")]
    pub ms_length: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    #[serde(with = "js_number")]
    pub tick: f64,
    pub name: String,
    #[serde(with = "js_number")]
    pub ms_time: f64,
    #[serde(with = "js_number")]
    pub ms_length: f64,
}

fn is_nan(x: &f64) -> bool {
    x.is_nan()
}

fn nan() -> f64 {
    f64::NAN
}

/// A star power section, solo section or rejected star power section.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Phrase {
    #[serde(with = "js_number")]
    pub tick: f64,
    #[serde(with = "js_number")]
    pub length: f64,
    #[serde(with = "js_number")]
    pub ms_time: f64,
    #[serde(with = "js_number")]
    pub ms_length: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FlexLane {
    #[serde(with = "js_number")]
    pub tick: f64,
    #[serde(with = "js_number")]
    pub length: f64,
    pub is_double: bool,
    #[serde(with = "js_number")]
    pub ms_time: f64,
    #[serde(with = "js_number")]
    pub ms_length: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DrumFreestyleSection {
    #[serde(with = "js_number")]
    pub tick: f64,
    #[serde(with = "js_number")]
    pub length: f64,
    pub is_coda: bool,
    #[serde(with = "js_number")]
    pub ms_time: f64,
    #[serde(with = "js_number")]
    pub ms_length: f64,
}

/// A single event in a chart's track. Note that more than one event can occur at the same time. (`NoteEvent`)
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NoteEvent {
    /// The chart tick of this event.
    #[serde(with = "js_number")]
    pub tick: f64,
    #[serde(with = "js_number")]
    pub ms_time: f64,
    /// Length of the event in ticks. Some events have a length of zero.
    #[serde(with = "js_number")]
    pub length: f64,
    #[serde(with = "js_number")]
    pub ms_length: f64,
    /// A `note_types` value.
    #[serde(rename = "type")]
    pub note_type: NoteType,
    /// A bitmask of `note_flags`.
    pub flags: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ParsedTrack {
    pub instrument: Instrument,
    pub difficulty: Difficulty,
    pub star_power_sections: Vec<Phrase>,
    pub rejected_star_power_sections: Vec<Phrase>,
    pub solo_sections: Vec<Phrase>,
    pub flex_lanes: Vec<FlexLane>,
    pub drum_freestyle_sections: Vec<DrumFreestyleSection>,
    pub note_event_groups: Vec<Vec<NoteEvent>>,
}
