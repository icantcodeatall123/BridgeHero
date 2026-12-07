//! Result types of `scan_chart_folder`, mirroring `interfaces.ts`.
//!
//! Serializing these with serde produces the same JSON as `JSON.stringify` of the JS results:
//! numbers that are integral are written as integers, non-finite numbers as `null`, `Uint8Array`s
//! as `{"0":byte,"1":byte,...}` objects, and properties the JS leaves `undefined` are omitted.

use serde::{Deserialize, Serialize};

use crate::serde_helpers::{js_number, js_uint8array};

/// A file in a chart folder.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChartFile {
    pub file_name: String,
    #[serde(with = "js_uint8array")]
    pub data: Vec<u8>,
}

impl ChartFile {
    pub fn new(file_name: impl Into<String>, data: impl Into<Vec<u8>>) -> Self {
        Self {
            file_name: file_name.into(),
            data: data.into(),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScanChartFolderConfig {
    /// Set this to false to skip calculating `ScannedChart.md5`. It will be set to 'md5 calculation skipped' instead.
    pub include_md5: bool,
    /// Set this to true to calculate `ScannedChart.notesData.trackHashes[].bchart`. Otherwise, it will have the value `null`.
    pub include_b_chart: bool,
}

impl Default for ScanChartFolderConfig {
    fn default() -> Self {
        Self {
            include_md5: true,
            include_b_chart: false,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScannedChart {
    /// An MD5 hash of the names and binary contents of every file in the chart.
    pub md5: String,
    /// A blake3 hash of just the chart file and the .ini modifiers that impact chart parsing.
    /// `None` (omitted) if the chart file couldn't be found or parsed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chart_hash: Option<String>,
    /// If the chart is able to be played in-game.
    pub playable: bool,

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
        rename = "song_length",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub song_length: Option<f64>,
    #[serde(
        rename = "diff_band",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub diff_band: Option<f64>,
    #[serde(
        rename = "diff_guitar",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub diff_guitar: Option<f64>,
    #[serde(
        rename = "diff_guitar_coop",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub diff_guitar_coop: Option<f64>,
    #[serde(
        rename = "diff_rhythm",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub diff_rhythm: Option<f64>,
    #[serde(
        rename = "diff_bass",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub diff_bass: Option<f64>,
    #[serde(
        rename = "diff_drums",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub diff_drums: Option<f64>,
    #[serde(
        rename = "diff_drums_real",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub diff_drums_real: Option<f64>,
    #[serde(
        rename = "diff_keys",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub diff_keys: Option<f64>,
    #[serde(
        rename = "diff_guitarghl",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub diff_guitarghl: Option<f64>,
    #[serde(
        rename = "diff_guitar_coop_ghl",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub diff_guitar_coop_ghl: Option<f64>,
    #[serde(
        rename = "diff_rhythm_ghl",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub diff_rhythm_ghl: Option<f64>,
    #[serde(
        rename = "diff_bassghl",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub diff_bassghl: Option<f64>,
    #[serde(
        rename = "diff_vocals",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub diff_vocals: Option<f64>,
    #[serde(
        rename = "preview_start_time",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub preview_start_time: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(
        rename = "loading_phrase",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub loading_phrase: Option<String>,
    #[serde(
        rename = "album_track",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub album_track: Option<f64>,
    #[serde(
        rename = "playlist_track",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub playlist_track: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modchart: Option<bool>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub delay: Option<f64>,
    /// The .chart `Offset` in milliseconds (`0` for .mid charts or when it is missing).
    #[serde(rename = "chart_offset", with = "js_number")]
    pub chart_offset: f64,
    #[serde(
        rename = "hopo_frequency",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub hopo_frequency: Option<f64>,
    #[serde(
        rename = "eighthnote_hopo",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub eighthnote_hopo: Option<bool>,
    #[serde(
        rename = "multiplier_note",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub multiplier_note: Option<f64>,
    #[serde(
        rename = "sustain_cutoff_threshold",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub sustain_cutoff_threshold: Option<f64>,
    #[serde(
        rename = "chord_snap_threshold",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub chord_snap_threshold: Option<f64>,
    #[serde(
        rename = "video_start_time",
        default,
        skip_serializing_if = "Option::is_none",
        with = "js_number::option"
    )]
    pub video_start_time: Option<f64>,
    #[serde(
        rename = "five_lane_drums",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub five_lane_drums: Option<bool>,
    #[serde(rename = "pro_drums", default, skip_serializing_if = "Option::is_none")]
    pub pro_drums: Option<bool>,
    #[serde(
        rename = "end_events",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub end_events: Option<bool>,

    /// The chart's album art. `None` (omitted) if there is no album art or it couldn't be parsed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album_art: Option<AlbumArt>,
    /// Data describing the .chart or .mid file. `None` (omitted) if it doesn't exist or couldn't be parsed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_data: Option<NotesData>,
    /// Issues with the chart files.
    pub folder_issues: Vec<FolderIssue>,
    /// Issues with the chart's metadata.
    pub metadata_issues: Vec<MetadataIssue>,
    /// `true` if the chart has a video background.
    pub has_video_background: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AlbumArt {
    /// The binary contents of the album art file.
    #[serde(with = "js_uint8array")]
    pub data: Vec<u8>,
    /// The MD5 hash of `data`.
    pub md5: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FolderIssue {
    pub folder_issue: FolderIssueType,
    pub description: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MetadataIssue {
    pub metadata_issue: MetadataIssueType,
    pub description: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NotesData {
    /// The list of instruments that contain more than zero notes.
    pub instruments: Vec<Instrument>,
    /// The type of drums that are charted. `None` (`null`) if drums are not charted.
    pub drum_type: Option<DrumType>,
    pub has_solo_sections: bool,
    pub has_lyrics: bool,
    pub has_vocals: bool,
    pub has_forced_notes: bool,
    pub has_tap_notes: bool,
    pub has_open_notes: bool,
    #[serde(rename = "has2xKick")]
    pub has_2x_kick: bool,
    pub has_flex_lanes: bool,
    pub chart_issues: Vec<ChartIssue>,
    pub note_counts: Vec<NoteCount>,
    pub max_nps: Vec<MaxNps>,
    pub track_hashes: Vec<TrackHashEntry>,
    pub tempo_map_hash: String,
    pub tempo_marker_count: usize,
    /// Milliseconds between the first and last notes (rounded to 3 decimal places), or `song_length` if there are no notes.
    #[serde(with = "js_number")]
    pub effective_length: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChartIssue {
    /// `None` (`null`) if the issue applies to all instruments.
    pub instrument: Option<Instrument>,
    /// `None` (`null`) if the issue applies to all difficulties.
    pub difficulty: Option<Difficulty>,
    pub note_issue: ChartIssueType,
    pub description: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NoteCount {
    pub instrument: Instrument,
    pub difficulty: Difficulty,
    pub count: usize,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MaxNps {
    pub instrument: Instrument,
    pub difficulty: Difficulty,
    /// Time of the start of the high NPS region in milliseconds. Rounded to 3 decimal places.
    #[serde(with = "js_number")]
    pub time: f64,
    #[serde(with = "js_number")]
    pub nps: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrackHashEntry {
    pub instrument: Instrument,
    pub difficulty: Difficulty,
    pub hash: String,
    /// `None` (`null`) unless `ScanChartFolderConfig::include_b_chart` is set.
    #[serde(with = "js_uint8array::option")]
    pub bchart: Option<Vec<u8>>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Instrument {
    Guitar,
    GuitarCoop,
    Rhythm,
    Bass,
    Drums,
    Keys,
    GuitarGhl,
    GuitarCoopGhl,
    RhythmGhl,
    BassGhl,
}

impl Instrument {
    pub const ALL: [Instrument; 10] = [
        Instrument::Guitar,
        Instrument::GuitarCoop,
        Instrument::Rhythm,
        Instrument::Bass,
        Instrument::Drums,
        Instrument::Keys,
        Instrument::GuitarGhl,
        Instrument::GuitarCoopGhl,
        Instrument::RhythmGhl,
        Instrument::BassGhl,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Instrument::Guitar => "guitar",
            Instrument::GuitarCoop => "guitarcoop",
            Instrument::Rhythm => "rhythm",
            Instrument::Bass => "bass",
            Instrument::Drums => "drums",
            Instrument::Keys => "keys",
            Instrument::GuitarGhl => "guitarghl",
            Instrument::GuitarCoopGhl => "guitarcoopghl",
            Instrument::RhythmGhl => "rhythmghl",
            Instrument::BassGhl => "bassghl",
        }
    }

    /// `getInstrumentType`
    pub fn instrument_type(self) -> InstrumentType {
        match self {
            Instrument::Drums => InstrumentType::Drums,
            Instrument::GuitarGhl
            | Instrument::GuitarCoopGhl
            | Instrument::RhythmGhl
            | Instrument::BassGhl => InstrumentType::SixFret,
            _ => InstrumentType::FiveFret,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstrumentType {
    SixFret,
    FiveFret,
    Drums,
}

/// Serialized as its numeric value (`fourLane: 0`, `fourLanePro: 1`, `fiveLane: 2`), like the JS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DrumType {
    FourLane = 0,
    FourLanePro = 1,
    FiveLane = 2,
}

impl Serialize for DrumType {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(*self as u8)
    }
}

impl<'de> Deserialize<'de> for DrumType {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match u8::deserialize(deserializer)? {
            0 => Ok(DrumType::FourLane),
            1 => Ok(DrumType::FourLanePro),
            2 => Ok(DrumType::FiveLane),
            other => Err(serde::de::Error::custom(format!(
                "invalid drum type {other}"
            ))),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Expert,
    Hard,
    Medium,
    Easy,
}

impl Difficulty {
    /// In the order the JS `difficulties` array lists them.
    pub const ALL: [Difficulty; 4] = [
        Difficulty::Expert,
        Difficulty::Hard,
        Difficulty::Medium,
        Difficulty::Easy,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Difficulty::Expert => "expert",
            Difficulty::Hard => "hard",
            Difficulty::Medium => "medium",
            Difficulty::Easy => "easy",
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum ChartIssueType {
    MisalignedTimeSignature,
    NoNotes,
    NoExpert,
    DifficultyNotReduced,
    #[serde(rename = "isDefaultBPM")]
    IsDefaultBpm,
    NoSections,
    BadEndEvent,
    SmallLeadingSilence,
    NoStarPower,
    EmptyStarPower,
    BadStarPower,
    EmptySoloSection,
    NoDrumActivationLanes,
    EmptyFlexLane,
    DifficultyForbiddenNote,
    InvalidChord,
    BrokenNote,
    BadSustainGap,
    BabySustain,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum FolderIssueType {
    NoMetadata,
    InvalidIni,
    InvalidMetadata,
    BadIniLine,
    MultipleIniFiles,
    NoAlbumArt,
    AlbumArtSize,
    BadAlbumArt,
    MultipleAlbumArt,
    NoAudio,
    InvalidAudio,
    BadAudio,
    MultipleAudio,
    NoChart,
    InvalidChart,
    BadChart,
    MultipleChart,
    BadVideo,
    MultipleVideo,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum MetadataIssueType {
    MissingValue,
    InvalidValue,
    ExtraValue,
}
