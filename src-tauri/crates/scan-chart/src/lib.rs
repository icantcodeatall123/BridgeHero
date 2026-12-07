//! A Rust port of [scan-chart](https://github.com/Geomitron/scan-chart) v7.0.2 by Geomitron (MIT):
//! scans chart folders for rhythm games like Clone Hero and produces metadata, issues and track hashes.
//!
//! The port aims for exact behavioral parity with the JavaScript library: `serde_json::to_value` of a
//! [`ScannedChart`] equals `JSON.parse(JSON.stringify(scanChartFolder(files)))`. This is verified by the
//! parity harness in `parity/` and `tests/parity.rs`.
//!
//! Nothing here panics on malformed input; where the JS throws, the same message ends up in a
//! `badChart`/`badAlbumArt` folder issue (or in the `Err` of the parse-level functions).

mod chart;
mod image;
mod ini;
mod interfaces;
mod js;
mod media;
mod serde_helpers;
mod utils;

pub use chart::{
    ChartFormat, ChartMetadata, DrumFreestyleSection, FlexLane, IniChartModifiers, NoteEvent,
    NoteType, ParsedChart, ParsedTrack, Phrase, Section, Tempo, TimeSignature, TimedEvent,
    TrackHash, calculate_track_hash, note_flags, note_types, parse_chart_file,
};
pub use ini::{IniObject, Metadata, ParsedIni, ScannedIni, parse_ini, scan_ini};
pub use interfaces::{
    AlbumArt, ChartFile, ChartIssue, ChartIssueType, Difficulty, DrumType, FolderIssue,
    FolderIssueType, Instrument, InstrumentType, MaxNps, MetadataIssue, MetadataIssueType,
    NoteCount, NotesData, ScanChartFolderConfig, ScannedChart, TrackHashEntry,
};
pub use utils::{appears_to_be_chart_folder, remove_style_tags};

/// `defaultMetadata`: the metadata used when song.ini doesn't define a property.
pub fn default_metadata() -> Metadata {
    Metadata::default()
}

/// Scans `files` as a chart folder, and returns a `ScannedChart` object. (`scanChartFolder`)
pub fn scan_chart_folder(files: &[ChartFile]) -> ScannedChart {
    scan_chart_folder_with_config(files, ScanChartFolderConfig::default())
}

/// `scanChartFolder(files, config)`
pub fn scan_chart_folder_with_config(
    files: &[ChartFile],
    config: ScanChartFolderConfig,
) -> ScannedChart {
    let mut folder_issues = Vec::new();
    let mut metadata_issues = Vec::new();
    let mut playable = true;

    let md5 = if config.include_md5 {
        get_chart_md5(files)
    } else {
        "md5 calculation skipped".to_string()
    };

    let ini_data = scan_ini(files);
    folder_issues.extend(ini_data.folder_issues);
    metadata_issues.extend(ini_data.metadata_issues);

    let defaults = Metadata::default();
    let chart_modifiers = ini_data
        .metadata
        .as_ref()
        .unwrap_or(&defaults)
        .chart_modifiers();
    let chart_data =
        chart::chart_scanner::scan_chart(files, &chart_modifiers, config.include_b_chart);
    folder_issues.extend(chart_data.folder_issues);

    if let (Some(notes_data), Some(metadata)) = (&chart_data.notes_data, &ini_data.metadata) {
        let instruments = &notes_data.instruments;
        let difficulty_keys = [
            (Instrument::Guitar, "diff_guitar"),
            (Instrument::GuitarCoop, "diff_guitar_coop"),
            (Instrument::Rhythm, "diff_rhythm"),
            (Instrument::Bass, "diff_bass"),
            (Instrument::Drums, "diff_drums"),
            (Instrument::Keys, "diff_keys"),
            (Instrument::GuitarGhl, "diff_guitarghl"),
            (Instrument::GuitarCoopGhl, "diff_guitar_coop_ghl"),
            (Instrument::RhythmGhl, "diff_rhythm_ghl"),
            (Instrument::BassGhl, "diff_bassghl"),
        ];
        for (instrument, diff_key) in difficulty_keys {
            if instruments.contains(&instrument)
                && metadata.number(diff_key) == defaults.number(diff_key)
            {
                metadata_issues.push(MetadataIssue {
                    metadata_issue: MetadataIssueType::MissingValue,
                    description: format!("Metadata is missing a \"{diff_key}\" value."),
                });
            }
        }
        if notes_data.has_vocals && metadata.diff_vocals == defaults.diff_vocals {
            metadata_issues.push(MetadataIssue {
                metadata_issue: MetadataIssueType::MissingValue,
                description: "Metadata is missing a \"diff_vocals\" value.".to_string(),
            });
        }

        for (instrument, diff_key) in difficulty_keys {
            if metadata.number(diff_key) != defaults.number(diff_key)
                && !instruments.contains(&instrument)
            {
                metadata_issues.push(MetadataIssue {
                    metadata_issue: MetadataIssueType::ExtraValue,
                    description: format!(
                        "Metadata contains \"{diff_key}\", but {} is not charted.",
                        instrument.as_str()
                    ),
                });
            }
        }
        if metadata.diff_vocals != defaults.diff_vocals && !notes_data.has_vocals {
            metadata_issues.push(MetadataIssue {
                metadata_issue: MetadataIssueType::ExtraValue,
                description: "Metadata contains \"diff_vocals\", but vocals are not charted."
                    .to_string(),
            });
        }
    }

    let chart_offset = chart_data
        .metadata
        .as_ref()
        .and_then(|m| m.delay)
        .unwrap_or(0.0);

    let mut chart = ScannedChart {
        md5,
        chart_hash: chart_data.chart_hash,
        playable,
        name: None,
        artist: None,
        album: None,
        genre: None,
        year: None,
        charter: None,
        song_length: None,
        diff_band: None,
        diff_guitar: None,
        diff_guitar_coop: None,
        diff_rhythm: None,
        diff_bass: None,
        diff_drums: None,
        diff_drums_real: None,
        diff_keys: None,
        diff_guitarghl: None,
        diff_guitar_coop_ghl: None,
        diff_rhythm_ghl: None,
        diff_bassghl: None,
        diff_vocals: None,
        preview_start_time: None,
        icon: None,
        loading_phrase: None,
        album_track: None,
        playlist_track: None,
        modchart: None,
        delay: None,
        chart_offset,
        hopo_frequency: None,
        eighthnote_hopo: None,
        multiplier_note: None,
        sustain_cutoff_threshold: None,
        chord_snap_threshold: None,
        video_start_time: None,
        five_lane_drums: None,
        pro_drums: None,
        end_events: None,
        album_art: None,
        notes_data: None,
        folder_issues: Vec::new(),
        metadata_issues: Vec::new(),
        has_video_background: false,
    };

    if let Some(metadata) = ini_data.metadata {
        // Use metadata from .ini file if it exists (filled in with defaults for properties that are not included)
        apply_ini_metadata(&mut chart, metadata);
    } else if let Some(metadata) = &chart_data.metadata {
        // Use metadata from .chart file if it exists
        chart.name.clone_from(&metadata.name);
        chart.artist.clone_from(&metadata.artist);
        chart.album.clone_from(&metadata.album);
        chart.genre.clone_from(&metadata.genre);
        chart.year.clone_from(&metadata.year);
        chart.charter.clone_from(&metadata.charter);
        chart.diff_guitar = metadata.diff_guitar;
        chart.delay = metadata.delay;
        chart.preview_start_time = metadata.preview_start_time;
    } else {
        // No metadata available
        playable = false;
    }

    let image_data = image::scan_image(files);
    folder_issues.extend(image_data.folder_issues);
    if let Some(album_buffer) = image_data.album_buffer {
        chart.album_art = Some(AlbumArt {
            md5: format!("{:x}", md5::compute(&album_buffer)),
            data: album_buffer,
        });
    }

    folder_issues.extend(media::scan_audio(files));

    if chart_data.notes_data.is_none()
        || folder_issues
            .iter()
            .any(|issue| issue.folder_issue == FolderIssueType::NoAudio)
    {
        playable = false;
    }

    let (has_video_background, video_issues) = media::scan_video(files);
    folder_issues.extend(video_issues);

    chart.notes_data = chart_data.notes_data;
    chart.playable = playable;
    chart.folder_issues = folder_issues;
    chart.metadata_issues = metadata_issues;
    chart.has_video_background = has_video_background;
    chart
}

fn apply_ini_metadata(chart: &mut ScannedChart, metadata: Metadata) {
    chart.name = Some(metadata.name);
    chart.artist = Some(metadata.artist);
    chart.album = Some(metadata.album);
    chart.genre = Some(metadata.genre);
    chart.year = Some(metadata.year);
    chart.charter = Some(metadata.charter);
    chart.song_length = Some(metadata.song_length);
    chart.diff_band = Some(metadata.diff_band);
    chart.diff_guitar = Some(metadata.diff_guitar);
    chart.diff_guitar_coop = Some(metadata.diff_guitar_coop);
    chart.diff_rhythm = Some(metadata.diff_rhythm);
    chart.diff_bass = Some(metadata.diff_bass);
    chart.diff_drums = Some(metadata.diff_drums);
    chart.diff_drums_real = Some(metadata.diff_drums_real);
    chart.diff_keys = Some(metadata.diff_keys);
    chart.diff_guitarghl = Some(metadata.diff_guitarghl);
    chart.diff_guitar_coop_ghl = Some(metadata.diff_guitar_coop_ghl);
    chart.diff_rhythm_ghl = Some(metadata.diff_rhythm_ghl);
    chart.diff_bassghl = Some(metadata.diff_bassghl);
    chart.diff_vocals = Some(metadata.diff_vocals);
    chart.preview_start_time = Some(metadata.preview_start_time);
    chart.icon = Some(metadata.icon);
    chart.loading_phrase = Some(metadata.loading_phrase);
    chart.album_track = Some(metadata.album_track);
    chart.playlist_track = Some(metadata.playlist_track);
    chart.modchart = Some(metadata.modchart);
    chart.delay = Some(metadata.delay);
    chart.hopo_frequency = Some(metadata.hopo_frequency);
    chart.eighthnote_hopo = Some(metadata.eighthnote_hopo);
    chart.multiplier_note = Some(metadata.multiplier_note);
    chart.sustain_cutoff_threshold = Some(metadata.sustain_cutoff_threshold);
    chart.chord_snap_threshold = Some(metadata.chord_snap_threshold);
    chart.video_start_time = Some(metadata.video_start_time);
    chart.five_lane_drums = Some(metadata.five_lane_drums);
    chart.pro_drums = Some(metadata.pro_drums);
    chart.end_events = Some(metadata.end_events);
}

/// An MD5 hash of the names and binary contents of every file, ordered by name (UTF-16 code unit order).
fn get_chart_md5(files: &[ChartFile]) -> String {
    let mut sorted: Vec<&ChartFile> = files.iter().collect();
    sorted.sort_by(|a, b| js::cmp_utf16(&a.file_name, &b.file_name));
    let mut hash = md5::Context::new();
    for file in sorted {
        hash.consume(file.file_name.as_bytes());
        hash.consume(&file.data);
    }
    format!("{:x}", hash.compute())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_folder() {
        let chart = scan_chart_folder(&[]);
        assert!(!chart.playable);
        assert_eq!(chart.md5, "d41d8cd98f00b204e9800998ecf8427e");
        let kinds: Vec<FolderIssueType> =
            chart.folder_issues.iter().map(|i| i.folder_issue).collect();
        assert_eq!(
            kinds,
            vec![
                FolderIssueType::NoMetadata,
                FolderIssueType::NoChart,
                FolderIssueType::NoAlbumArt,
                FolderIssueType::NoAudio
            ]
        );
        assert!(chart.chart_hash.is_none() && chart.notes_data.is_none());
    }

    #[test]
    fn md5_skip() {
        let config = ScanChartFolderConfig {
            include_md5: false,
            include_b_chart: false,
        };
        assert_eq!(
            scan_chart_folder_with_config(&[], config).md5,
            "md5 calculation skipped"
        );
    }
}
