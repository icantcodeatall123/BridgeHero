//! Port of `ini/ini-parser.ts` and `ini/ini-scanner.ts`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::interfaces::{
    ChartFile, FolderIssue, FolderIssueType, MetadataIssue, MetadataIssueType,
};
use crate::js;
use crate::serde_helpers::js_number;
use crate::utils::{has_ini_extension, has_ini_name, remove_style_tags};

/// A parsed .ini file. Keys and values are trimmed.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IniObject {
    /// Lines that appear before any `[section]` header.
    pub no_section: Option<BTreeMap<String, String>>,
    pub sections: BTreeMap<String, BTreeMap<String, String>>,
}

impl IniObject {
    pub fn section(&self, name: &str) -> Option<&BTreeMap<String, String>> {
        self.sections.get(name)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ParsedIni {
    pub ini_object: IniObject,
    /// Only `badIniLine` issues (at most the last five).
    pub folder_issues: Vec<FolderIssue>,
}

/// Parses `file` as an .ini file. (`parseIni`)
pub fn parse_ini(file: &[u8]) -> ParsedIni {
    let text = js::decode_text(file);
    let mut ini_object = IniObject::default();
    let mut folder_issues: Vec<FolderIssue> = Vec::new();
    // `None` = lines before any section
    let mut current_section: Option<String> = None;

    let bad_line = |line: &str| FolderIssue {
        folder_issue: FolderIssueType::BadIniLine,
        description: format!(
            "Unsupported type of line: \"{}\"",
            js::lodash_truncate(line, 200)
        ),
    };

    // `.split(/\r?\n/g)`
    for raw_line in text.split('\n') {
        let raw_line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let line = js::js_trim(raw_line);
        if line.is_empty() || line.starts_with(';') {
            continue;
        }

        if line.starts_with('[') {
            match section_header_name(line) {
                Some(name) => current_section = Some(js::js_trim(name).to_string()),
                None => folder_issues.push(bad_line(line)),
            }
        } else if let Some(delimiter) = line.find('=') {
            let key = js::js_trim(&line[..delimiter]).to_string();
            let value = js::js_trim(&line[delimiter + 1..]).to_string();
            // Assigning a string to `obj.__proto__` does nothing in JS
            if key == "__proto__" {
                continue;
            }
            match &current_section {
                // `iniObject.__proto__ ??= {}` would modify Object.prototype in JS; ignore such lines
                Some(section) if section == "__proto__" => {}
                Some(section) => {
                    ini_object
                        .sections
                        .entry(section.clone())
                        .or_default()
                        .insert(key, value);
                }
                None => {
                    ini_object
                        .no_section
                        .get_or_insert_with(BTreeMap::new)
                        .insert(key, value);
                }
            }
        } else {
            folder_issues.push(bad_line(line));
        }
    }

    let skip = folder_issues.len().saturating_sub(5);
    ParsedIni {
        ini_object,
        folder_issues: folder_issues.split_off(skip),
    }
}

/// `/\[(.+)]$/.exec(line)?.[1]`
fn section_header_name(line: &str) -> Option<&str> {
    if !line.ends_with(']') {
        return None;
    }
    let content_end = line.len() - 1;
    // The leftmost '[' after which there are no line terminators and at least one char before the final ']'
    let last_terminator_end = line[..content_end]
        .rfind(js::is_js_line_terminator)
        .map(|index| {
            let c = line[index..].chars().next().map_or(1, char::len_utf8);
            index + c
        });
    let search_start = last_terminator_end.unwrap_or(0);
    let bracket = line[search_start..content_end].find('[')? + search_start;
    if bracket + 1 >= content_end {
        // `.+` needs at least one char; try a later '['? A later '[' would leave even fewer chars.
        return None;
    }
    Some(&line[bracket + 1..content_end])
}

/// The chart's metadata from song.ini, with defaults filled in. (`typeof defaultMetadata`)
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Metadata {
    pub name: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub year: String,
    pub charter: String,
    /// Units of ms
    #[serde(with = "js_number")]
    pub song_length: f64,
    #[serde(with = "js_number")]
    pub diff_band: f64,
    #[serde(with = "js_number")]
    pub diff_guitar: f64,
    #[serde(with = "js_number")]
    pub diff_guitar_coop: f64,
    #[serde(with = "js_number")]
    pub diff_rhythm: f64,
    #[serde(with = "js_number")]
    pub diff_bass: f64,
    #[serde(with = "js_number")]
    pub diff_drums: f64,
    #[serde(with = "js_number")]
    pub diff_drums_real: f64,
    #[serde(with = "js_number")]
    pub diff_keys: f64,
    #[serde(with = "js_number")]
    pub diff_guitarghl: f64,
    #[serde(with = "js_number")]
    pub diff_guitar_coop_ghl: f64,
    #[serde(with = "js_number")]
    pub diff_rhythm_ghl: f64,
    #[serde(with = "js_number")]
    pub diff_bassghl: f64,
    #[serde(with = "js_number")]
    pub diff_vocals: f64,
    /// Units of ms
    #[serde(with = "js_number")]
    pub preview_start_time: f64,
    pub icon: String,
    pub loading_phrase: String,
    #[serde(with = "js_number")]
    pub album_track: f64,
    #[serde(with = "js_number")]
    pub playlist_track: f64,
    pub modchart: bool,
    /// Units of ms
    #[serde(with = "js_number")]
    pub delay: f64,
    #[serde(with = "js_number")]
    pub hopo_frequency: f64,
    pub eighthnote_hopo: bool,
    #[serde(with = "js_number")]
    pub multiplier_note: f64,
    #[serde(with = "js_number")]
    pub sustain_cutoff_threshold: f64,
    #[serde(with = "js_number")]
    pub chord_snap_threshold: f64,
    #[serde(with = "js_number")]
    pub video_start_time: f64,
    pub five_lane_drums: bool,
    pub pro_drums: bool,
    pub end_events: bool,
}

impl Default for Metadata {
    /// `defaultMetadata`
    fn default() -> Self {
        Self {
            name: "Unknown Name".to_string(),
            artist: "Unknown Artist".to_string(),
            album: "Unknown Album".to_string(),
            genre: "Unknown Genre".to_string(),
            year: "Unknown Year".to_string(),
            charter: "Unknown Charter".to_string(),
            song_length: 0.0,
            diff_band: -1.0,
            diff_guitar: -1.0,
            diff_guitar_coop: -1.0,
            diff_rhythm: -1.0,
            diff_bass: -1.0,
            diff_drums: -1.0,
            diff_drums_real: -1.0,
            diff_keys: -1.0,
            diff_guitarghl: -1.0,
            diff_guitar_coop_ghl: -1.0,
            diff_rhythm_ghl: -1.0,
            diff_bassghl: -1.0,
            diff_vocals: -1.0,
            preview_start_time: -1.0,
            icon: String::new(),
            loading_phrase: String::new(),
            album_track: 16000.0,
            playlist_track: 16000.0,
            modchart: false,
            delay: 0.0,
            hopo_frequency: 0.0,
            eighthnote_hopo: false,
            multiplier_note: 0.0,
            sustain_cutoff_threshold: -1.0,
            chord_snap_threshold: 0.0,
            video_start_time: 0.0,
            five_lane_drums: false,
            pro_drums: false,
            end_events: true,
        }
    }
}

impl Metadata {
    /// The modifiers that impact chart parsing.
    pub fn chart_modifiers(&self) -> crate::chart::IniChartModifiers {
        crate::chart::IniChartModifiers {
            song_length: self.song_length,
            hopo_frequency: self.hopo_frequency,
            eighthnote_hopo: self.eighthnote_hopo,
            multiplier_note: self.multiplier_note,
            sustain_cutoff_threshold: self.sustain_cutoff_threshold,
            chord_snap_threshold: self.chord_snap_threshold,
            five_lane_drums: self.five_lane_drums,
            pro_drums: self.pro_drums,
        }
    }

    pub(crate) fn number(&self, key: &str) -> f64 {
        match key {
            "song_length" => self.song_length,
            "diff_band" => self.diff_band,
            "diff_guitar" => self.diff_guitar,
            "diff_guitar_coop" => self.diff_guitar_coop,
            "diff_rhythm" => self.diff_rhythm,
            "diff_bass" => self.diff_bass,
            "diff_drums" => self.diff_drums,
            "diff_drums_real" => self.diff_drums_real,
            "diff_keys" => self.diff_keys,
            "diff_guitarghl" => self.diff_guitarghl,
            "diff_guitar_coop_ghl" => self.diff_guitar_coop_ghl,
            "diff_rhythm_ghl" => self.diff_rhythm_ghl,
            "diff_bassghl" => self.diff_bassghl,
            "diff_vocals" => self.diff_vocals,
            "preview_start_time" => self.preview_start_time,
            "album_track" => self.album_track,
            "playlist_track" => self.playlist_track,
            "delay" => self.delay,
            "hopo_frequency" => self.hopo_frequency,
            "multiplier_note" => self.multiplier_note,
            "sustain_cutoff_threshold" => self.sustain_cutoff_threshold,
            "chord_snap_threshold" => self.chord_snap_threshold,
            "video_start_time" => self.video_start_time,
            _ => f64::NAN,
        }
    }

    fn number_mut(&mut self, key: &str) -> Option<&mut f64> {
        Some(match key {
            "song_length" => &mut self.song_length,
            "diff_band" => &mut self.diff_band,
            "diff_guitar" => &mut self.diff_guitar,
            "diff_guitar_coop" => &mut self.diff_guitar_coop,
            "diff_rhythm" => &mut self.diff_rhythm,
            "diff_bass" => &mut self.diff_bass,
            "diff_drums" => &mut self.diff_drums,
            "diff_drums_real" => &mut self.diff_drums_real,
            "diff_keys" => &mut self.diff_keys,
            "diff_guitarghl" => &mut self.diff_guitarghl,
            "diff_guitar_coop_ghl" => &mut self.diff_guitar_coop_ghl,
            "diff_rhythm_ghl" => &mut self.diff_rhythm_ghl,
            "diff_bassghl" => &mut self.diff_bassghl,
            "diff_vocals" => &mut self.diff_vocals,
            "preview_start_time" => &mut self.preview_start_time,
            "album_track" => &mut self.album_track,
            "playlist_track" => &mut self.playlist_track,
            "delay" => &mut self.delay,
            "hopo_frequency" => &mut self.hopo_frequency,
            "multiplier_note" => &mut self.multiplier_note,
            "sustain_cutoff_threshold" => &mut self.sustain_cutoff_threshold,
            "chord_snap_threshold" => &mut self.chord_snap_threshold,
            "video_start_time" => &mut self.video_start_time,
            _ => return None,
        })
    }

    fn string(&self, key: &str) -> &str {
        match key {
            "name" => &self.name,
            "artist" => &self.artist,
            "album" => &self.album,
            "genre" => &self.genre,
            "year" => &self.year,
            "charter" => &self.charter,
            _ => "",
        }
    }
}

const INTEGER_PROPERTIES: [&str; 23] = [
    "song_length",
    "diff_band",
    "diff_guitar",
    "diff_guitar_coop",
    "diff_rhythm",
    "diff_bass",
    "diff_drums",
    "diff_drums_real",
    "diff_keys",
    "diff_guitarghl",
    "diff_guitar_coop_ghl",
    "diff_rhythm_ghl",
    "diff_bassghl",
    "diff_vocals",
    "preview_start_time",
    "album_track",
    "playlist_track",
    "delay",
    "hopo_frequency",
    "multiplier_note",
    "sustain_cutoff_threshold",
    "chord_snap_threshold",
    "video_start_time",
];
const REQUIRED_PROPERTIES: [&str; 6] = ["name", "artist", "album", "genre", "year", "charter"];

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScannedIni {
    /// `None` if there is no .ini file or it has no `[Song]` section.
    pub metadata: Option<Metadata>,
    pub folder_issues: Vec<FolderIssue>,
    pub metadata_issues: Vec<MetadataIssue>,
}

/// Finds and parses the chart's .ini file. (`scanIni`)
pub fn scan_ini(files: &[ChartFile]) -> ScannedIni {
    let mut folder_issues = Vec::new();

    let ini_data = find_ini_data(files, &mut folder_issues);
    let Some(ini_data) = ini_data else {
        return ScannedIni {
            metadata: None,
            folder_issues,
            metadata_issues: Vec::new(),
        };
    };

    let parsed = parse_ini(ini_data);
    folder_issues.extend(parsed.folder_issues);
    let sections = &parsed.ini_object.sections;
    // `iniObject.song || iniObject.Song || iniObject.SONG` (sections only exist once they have a key)
    let song_section = sections
        .get("song")
        .or_else(|| sections.get("Song"))
        .or_else(|| sections.get("SONG"));
    let Some(song_section) = song_section else {
        folder_issues.push(FolderIssue {
            folder_issue: FolderIssueType::InvalidMetadata,
            description: "\"song.ini\" doesn't have a \"[Song]\" section.".to_string(),
        });
        return ScannedIni {
            metadata: None,
            folder_issues,
            metadata_issues: Vec::new(),
        };
    };

    let (metadata, metadata_issues) = extract_song_metadata(song_section);
    ScannedIni {
        metadata: Some(metadata),
        folder_issues,
        metadata_issues,
    }
}

fn find_ini_data<'a>(
    files: &'a [ChartFile],
    folder_issues: &mut Vec<FolderIssue>,
) -> Option<&'a [u8]> {
    let mut ini_count = 0;
    let mut best_ini_data: Option<&[u8]> = None;
    let mut last_ini_data: Option<&[u8]> = None;

    for file in files {
        if has_ini_extension(&file.file_name) {
            ini_count += 1;
            last_ini_data = Some(&file.data);
            if !has_ini_name(&file.file_name) {
                folder_issues.push(FolderIssue {
                    folder_issue: FolderIssueType::InvalidIni,
                    description: format!("\"{}\" is not named \"song.ini\".", file.file_name),
                });
            } else {
                best_ini_data = Some(&file.data);
            }
        }
    }

    if ini_count > 1 {
        folder_issues.push(FolderIssue {
            folder_issue: FolderIssueType::MultipleIniFiles,
            description: "This chart has multiple .ini files.".to_string(),
        });
    }

    if best_ini_data.is_some() {
        best_ini_data
    } else if last_ini_data.is_some() {
        last_ini_data
    } else {
        folder_issues.push(FolderIssue {
            folder_issue: FolderIssueType::NoMetadata,
            description: "This chart doesn't have \"song.ini\".".to_string(),
        });
        None
    }
}

fn extract_song_metadata(
    song_section: &BTreeMap<String, String>,
) -> (Metadata, Vec<MetadataIssue>) {
    let mut metadata_issues = Vec::new();
    let defaults = Metadata::default();
    let s = |key: &str, legacy: Option<&str>| {
        get_ini_string(song_section, key, legacy, defaults.string(key))
    };
    let n = |key: &str, legacy: Option<&str>| {
        get_ini_integer(song_section, key, legacy, defaults.number(key))
    };
    let b = |key: &str, default: bool| get_ini_boolean(song_section, key, default);

    let mut metadata = Metadata {
        name: s("name", None),
        artist: s("artist", None),
        album: s("album", None),
        genre: s("genre", None),
        year: s("year", None),
        charter: s("charter", Some("frets")),
        song_length: n("song_length", None),
        diff_band: n("diff_band", None),
        diff_guitar: n("diff_guitar", None),
        diff_guitar_coop: n("diff_guitar_coop", None),
        diff_rhythm: n("diff_rhythm", None),
        diff_bass: n("diff_bass", None),
        diff_drums: n("diff_drums", None),
        diff_drums_real: n("diff_drums_real", None),
        diff_keys: n("diff_keys", None),
        diff_guitarghl: n("diff_guitarghl", None),
        diff_guitar_coop_ghl: n("diff_guitar_coop_ghl", None),
        diff_rhythm_ghl: n("diff_rhythm_ghl", None),
        diff_bassghl: n("diff_bassghl", None),
        diff_vocals: n("diff_vocals", None),
        preview_start_time: n("preview_start_time", None),
        icon: get_ini_string(song_section, "icon", None, ""),
        loading_phrase: get_ini_string(song_section, "loading_phrase", None, ""),
        album_track: n("album_track", Some("track")),
        playlist_track: n("playlist_track", None),
        modchart: b("modchart", defaults.modchart),
        delay: n("delay", None),
        hopo_frequency: n("hopo_frequency", Some("hopofreq")),
        eighthnote_hopo: b("eighthnote_hopo", defaults.eighthnote_hopo),
        multiplier_note: n("multiplier_note", Some("star_power_note")),
        sustain_cutoff_threshold: n("sustain_cutoff_threshold", None),
        chord_snap_threshold: n("chord_snap_threshold", None),
        video_start_time: n("video_start_time", None),
        five_lane_drums: b("five_lane_drums", defaults.five_lane_drums),
        pro_drums: b("pro_drums", defaults.pro_drums),
        end_events: b("end_events", defaults.end_events),
    };

    metadata.icon = metadata.icon.to_lowercase(); // Icons are interpreted as lowercase in CH
    if metadata.icon == metadata.charter.to_lowercase() {
        // Setting `icon` can be redundant
        metadata.icon = String::new();
    }
    for integer_property in INTEGER_PROPERTIES {
        let value = metadata.number(integer_property);
        if !js::is_integer(value) {
            metadata_issues.push(MetadataIssue {
                metadata_issue: MetadataIssueType::InvalidValue,
                description: format!(
                    "The \"{integer_property}\" value in \"song.ini\" is \"{}\", which is not an integer.",
                    js::number_to_string(value)
                ),
            });
            if let Some(slot) = metadata.number_mut(integer_property) {
                *slot = js::math_round(value);
            }
        }
    }
    for required_property in REQUIRED_PROPERTIES {
        if metadata.string(required_property) == defaults.string(required_property) {
            metadata_issues.push(MetadataIssue {
                metadata_issue: MetadataIssueType::MissingValue,
                description: format!("Metadata is missing the \"{required_property}\" property."),
            });
        }
    }
    if metadata.multiplier_note != 0.0
        && metadata.multiplier_note != 103.0
        && metadata.multiplier_note != 116.0
    {
        metadata_issues.push(MetadataIssue {
            metadata_issue: MetadataIssueType::InvalidValue,
            description: format!(
                "The \"multiplier_note\" value in \"song.ini\" is \"{}\", which is not a valid value.",
                js::number_to_string(metadata.multiplier_note)
            ),
        });
        metadata.multiplier_note = 0.0;
    }
    if metadata.pro_drums && metadata.five_lane_drums {
        metadata_issues.push(MetadataIssue {
            metadata_issue: MetadataIssueType::InvalidValue,
            description: "Metadata contains both the \"pro_drums\" and \"five_lane_drums\" properties, which is not supported.".to_string(),
        });
    }

    (metadata, metadata_issues)
}

fn is_valid_ini_string(value: Option<&String>) -> Option<&String> {
    value.filter(|v| !v.is_empty() && v.as_str() != "0" && v.as_str() != "-1")
}

fn get_ini_string(
    section: &BTreeMap<String, String>,
    key: &str,
    legacy_key: Option<&str>,
    default: &str,
) -> String {
    if let Some(value) = is_valid_ini_string(section.get(key)) {
        return remove_style_tags(value);
    }
    if let Some(legacy_key) = legacy_key
        && let Some(value) = is_valid_ini_string(section.get(legacy_key))
    {
        return remove_style_tags(value);
    }
    default.to_string()
}

fn parse_ini_float(value: Option<&String>) -> f64 {
    // `parseFloat(undefined)` is NaN
    value.map_or(f64::NAN, |v| js::js_parse_float(v))
}

fn get_ini_integer(
    section: &BTreeMap<String, String>,
    key: &str,
    legacy_key: Option<&str>,
    default: f64,
) -> f64 {
    let value = parse_ini_float(section.get(key));
    if !value.is_nan() && value != -1.0 {
        return value;
    }
    if let Some(legacy_key) = legacy_key {
        let legacy_value = parse_ini_float(section.get(legacy_key));
        if !legacy_value.is_nan() && legacy_value != -1.0 {
            return legacy_value;
        }
    }
    default
}

fn get_ini_boolean(section: &BTreeMap<String, String>, key: &str, default: bool) -> bool {
    match section.get(key).map(String::as_str) {
        Some("True" | "1") => true,
        Some("False" | "0") => false,
        _ => default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ini(text: &str) -> ParsedIni {
        parse_ini(text.as_bytes())
    }

    #[test]
    fn parses_sections_and_keys() {
        let parsed = ini(
            "\u{FEFF}top = 1\r\n[Song]\r\n name = My Song \r\n;comment\r\nartist=A=B\n\n[ other ]\nx = y",
        );
        assert_eq!(
            parsed
                .ini_object
                .no_section
                .as_ref()
                .and_then(|s| s.get("top"))
                .map(String::as_str),
            Some("1")
        );
        let song = parsed.ini_object.section("Song").expect("song section");
        assert_eq!(song.get("name").map(String::as_str), Some("My Song"));
        assert_eq!(song.get("artist").map(String::as_str), Some("A=B"));
        assert!(parsed.ini_object.section("other").is_some());
        assert!(parsed.folder_issues.is_empty());
    }

    #[test]
    fn reports_bad_lines_and_keeps_last_five() {
        let text = (0..7)
            .map(|i| format!("bad line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let parsed = ini(&format!("[song]\n{text}\n[]\n[x"));
        assert_eq!(parsed.folder_issues.len(), 5);
        assert_eq!(
            parsed.folder_issues[0].description,
            "Unsupported type of line: \"bad line 4\""
        );
        assert_eq!(
            parsed.folder_issues[3].description,
            "Unsupported type of line: \"[]\""
        );
        assert_eq!(
            parsed.folder_issues[4].description,
            "Unsupported type of line: \"[x\""
        );
    }

    #[test]
    fn section_header_regex_quirks() {
        assert_eq!(section_header_name("[song]"), Some("song"));
        assert_eq!(section_header_name("[]]"), Some("]"));
        assert_eq!(section_header_name("[a][b]"), Some("a][b"));
        assert_eq!(section_header_name("[]"), None);
        assert_eq!(section_header_name("[a\rb]"), None);
        assert_eq!(section_header_name("[a\r[b]"), Some("b"));
    }

    #[test]
    fn decodes_utf16_ini() {
        let mut bytes = vec![0xFF, 0xFE];
        for unit in "[song]\nname = Ü".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        let parsed = parse_ini(&bytes);
        assert_eq!(
            parsed
                .ini_object
                .section("song")
                .and_then(|s| s.get("name"))
                .map(String::as_str),
            Some("Ü")
        );
    }

    #[test]
    fn extracts_metadata_with_quirks() {
        let files = vec![ChartFile::new(
            "song.ini",
            "[Song]\nname = <b>Name</b>\nfrets = Charter\nicon = CHARTER\ndiff_guitar = 2.5\ndelay = abc\nhopofreq = 170\nstar_power_note = 50\npro_drums = True\nfive_lane_drums = 1\nmodchart = yes\nsong_length = Infinity".as_bytes(),
        )];
        let scanned = scan_ini(&files);
        let metadata = scanned.metadata.expect("metadata");
        assert_eq!(metadata.name, "Name");
        assert_eq!(metadata.charter, "Charter");
        assert_eq!(metadata.icon, "");
        assert_eq!(metadata.diff_guitar, 3.0);
        assert_eq!(metadata.delay, 0.0);
        assert_eq!(metadata.hopo_frequency, 170.0);
        assert_eq!(metadata.multiplier_note, 0.0);
        assert!(metadata.pro_drums && metadata.five_lane_drums);
        assert!(!metadata.modchart);
        assert!(metadata.song_length.is_infinite());
        let descriptions: Vec<&str> = scanned
            .metadata_issues
            .iter()
            .map(|i| i.description.as_str())
            .collect();
        assert!(descriptions.contains(
            &"The \"song_length\" value in \"song.ini\" is \"Infinity\", which is not an integer."
        ));
        assert!(descriptions.contains(
            &"The \"diff_guitar\" value in \"song.ini\" is \"2.5\", which is not an integer."
        ));
        assert!(descriptions.contains(
            &"The \"multiplier_note\" value in \"song.ini\" is \"50\", which is not a valid value."
        ));
        assert!(descriptions.contains(&"Metadata is missing the \"artist\" property."));
        assert!(
            descriptions.contains(&"Metadata contains both the \"pro_drums\" and \"five_lane_drums\" properties, which is not supported.")
        );
    }

    #[test]
    fn folder_level_ini_issues() {
        let scanned = scan_ini(&[]);
        assert!(scanned.metadata.is_none());
        assert_eq!(
            scanned.folder_issues[0].folder_issue,
            FolderIssueType::NoMetadata
        );

        let files = vec![
            ChartFile::new("Song.INI", "[song]\nname=a".as_bytes()),
            ChartFile::new("other.ini", "[x]\na=b".as_bytes()),
        ];
        let scanned = scan_ini(&files);
        let kinds: Vec<FolderIssueType> = scanned
            .folder_issues
            .iter()
            .map(|i| i.folder_issue)
            .collect();
        assert_eq!(
            kinds,
            vec![
                FolderIssueType::InvalidIni,
                FolderIssueType::InvalidIni,
                FolderIssueType::MultipleIniFiles,
                FolderIssueType::InvalidMetadata
            ]
        );
    }
}
