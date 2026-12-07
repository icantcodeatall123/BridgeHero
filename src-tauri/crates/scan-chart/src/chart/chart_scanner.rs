//! Port of `chart/chart-scanner.ts`.

use std::cmp::Ordering;

use super::track_hasher::{base64url_hash, non_empty_phrase_indices};
use super::{
    ChartFormat, ChartMetadata, IniChartModifiers, NoteEvent, NoteType, ParsedChart,
    calculate_track_hash, note_flags, note_types, parse_chart_file,
};
use crate::interfaces::{
    ChartFile, ChartIssue, ChartIssueType, Difficulty, FolderIssue, FolderIssueType, Instrument,
    InstrumentType, MaxNps, NoteCount, NotesData, TrackHashEntry,
};
use crate::js;
use crate::utils::{get_extension, has_chart_extension, has_chart_name, ms_to_exact_time};

const LEADING_SILENCE_THRESHOLD_MS: f64 = 1000.0;
const MIN_SUSTAIN_GAP_MS: f64 = 40.0;
const MIN_SUSTAIN_MS: f64 = 100.0;
const NPS_GROUP_SIZE_MS: f64 = 1000.0;
/// Guards loops that never terminate in the JS on pathological input.
const MAX_LOOP_ITERATIONS: usize = 100_000_000;

pub(crate) struct ScannedChartFile {
    pub chart_hash: Option<String>,
    pub notes_data: Option<NotesData>,
    pub metadata: Option<ChartMetadata>,
    pub folder_issues: Vec<FolderIssue>,
}

/// `scanChart`
pub(crate) fn scan_chart(
    files: &[ChartFile],
    ini_chart_modifiers: &IniChartModifiers,
    include_b_chart: bool,
) -> ScannedChartFile {
    let (chart_data, mut folder_issues) = find_chart_data(files);

    if let Some((data, format)) = chart_data {
        match scan_chart_data(data, format, ini_chart_modifiers, include_b_chart) {
            Ok((notes_data, metadata)) => {
                return ScannedChartFile {
                    chart_hash: Some(get_chart_hash(data, ini_chart_modifiers)),
                    notes_data: Some(notes_data),
                    metadata: Some(metadata),
                    folder_issues,
                };
            }
            Err(message) => folder_issues.push(FolderIssue {
                folder_issue: FolderIssueType::BadChart,
                description: message,
            }),
        }
    }

    ScannedChartFile {
        chart_hash: None,
        notes_data: None,
        metadata: None,
        folder_issues,
    }
}

fn scan_chart_data(
    data: &[u8],
    format: ChartFormat,
    ini_chart_modifiers: &IniChartModifiers,
    include_b_chart: bool,
) -> Result<(NotesData, ChartMetadata), String> {
    let result = parse_chart_file(data, format, ini_chart_modifiers)?;
    let track_hashes = result
        .track_data
        .iter()
        .map(|t| {
            let hash = calculate_track_hash(&result, t.instrument, t.difficulty)?;
            Ok(TrackHashEntry {
                instrument: t.instrument,
                difficulty: t.difficulty,
                hash: hash.hash,
                bchart: include_b_chart.then_some(hash.bchart),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    let (mut has_tap_notes, mut has_open_notes, mut has_2x_kick) = (false, false, false);
    for note in result
        .track_data
        .iter()
        .flat_map(|track| track.note_event_groups.iter().flatten())
    {
        if note.flags & note_flags::TAP != 0 {
            has_tap_notes = true;
        }
        if note.flags & note_flags::DOUBLE_KICK != 0 {
            has_2x_kick = true;
        }
        if note.note_type == note_types::OPEN {
            has_open_notes = true;
        }
    }

    let mut instruments: Vec<Instrument> = Vec::new();
    for track in &result.track_data {
        if !instruments.contains(&track.instrument) {
            instruments.push(track.instrument);
        }
    }

    let max_len = |f: &dyn Fn(&super::ParsedTrack) -> usize| result.track_data.iter().map(f).max();
    let has_solo_sections = max_len(&|t| t.solo_sections.len()).is_some_and(|max| max > 0);
    let has_flex_lanes = max_len(&|t| t.flex_lanes.len()).is_some_and(|max| max > 0);

    let chart_issues = find_chart_issues(&result, ini_chart_modifiers.song_length, &track_hashes)?;

    let note_counts = result
        .track_data
        .iter()
        .map(|t| NoteCount {
            instrument: t.instrument,
            difficulty: t.difficulty,
            count: if t.instrument == Instrument::Drums {
                t.note_event_groups.iter().map(Vec::len).sum()
            } else {
                t.note_event_groups.len()
            },
        })
        .collect();

    let max_nps = result
        .track_data
        .iter()
        .map(|t| {
            let (nps, time) = find_max_nps(&t.note_event_groups)?;
            Ok(MaxNps {
                instrument: t.instrument,
                difficulty: t.difficulty,
                time,
                nps,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    let mut tempo_map_hash = md5::Context::new();
    let tempo_string = result
        .tempos
        .iter()
        .map(|t| {
            format!(
                "{}_{}",
                js::number_to_string(t.tick),
                js::number_to_string(t.beats_per_minute * 1000.0)
            )
        })
        .collect::<Vec<_>>()
        .join(":");
    tempo_map_hash.consume(tempo_string.as_bytes());
    let time_signature_string = result
        .time_signatures
        .iter()
        .map(|t| {
            format!(
                "{}_{}_{}",
                js::number_to_string(t.tick),
                numerator_to_string(t.numerator),
                js::number_to_string(t.denominator)
            )
        })
        .collect::<Vec<_>>()
        .join(":");
    tempo_map_hash.consume(time_signature_string.as_bytes());

    let first_times = result.track_data.iter().map(|track| {
        track
            .note_event_groups
            .first()
            .and_then(|g| g.first())
            .map(|n| n.ms_time)
    });
    let last_times = result.track_data.iter().map(|track| {
        track
            .note_event_groups
            .last()
            .and_then(|g| g.first())
            .map(|n| n.ms_time)
    });
    let effective_length = match (
        js::lodash_extremum(first_times, false),
        js::lodash_extremum(last_times, true),
    ) {
        (Some(min), Some(max)) => js::lodash_round(max - min, 3),
        _ => ini_chart_modifiers.song_length,
    };

    let notes_data = NotesData {
        instruments,
        drum_type: result.drum_type,
        has_solo_sections,
        has_lyrics: result.has_lyrics,
        has_vocals: result.has_vocals,
        has_forced_notes: result.has_forced_notes,
        has_tap_notes,
        has_open_notes,
        has_2x_kick,
        has_flex_lanes,
        chart_issues,
        note_counts,
        max_nps,
        track_hashes,
        tempo_map_hash: format!("{:x}", tempo_map_hash.compute()),
        tempo_marker_count: result.tempos.len(),
        effective_length,
    };

    Ok((notes_data, result.metadata))
}

/// A `NaN` numerator stands in for the JS `undefined` (a truncated .mid time signature event).
fn numerator_to_string(numerator: f64) -> String {
    if numerator.is_nan() {
        "undefined".to_string()
    } else {
        js::number_to_string(numerator)
    }
}

fn find_chart_data(files: &[ChartFile]) -> (Option<(&[u8], ChartFormat)>, Vec<FolderIssue>) {
    let mut folder_issues = Vec::new();

    let mut chart_files: Vec<&ChartFile> = files
        .iter()
        .filter(|f| has_chart_extension(&f.file_name))
        .collect();
    let is_mid = |f: &ChartFile| get_extension(&f.file_name).to_lowercase() == "mid";
    // `_.orderBy([hasChartName, isMid], ['desc', 'desc'])` (stable; `true` sorts first)
    chart_files.sort_by(|a, b| {
        has_chart_name(&b.file_name)
            .cmp(&has_chart_name(&a.file_name))
            .then_with(|| is_mid(b).cmp(&is_mid(a)))
    });

    for file in &chart_files {
        if !has_chart_name(&file.file_name) {
            folder_issues.push(FolderIssue {
                folder_issue: FolderIssueType::InvalidChart,
                description: format!(
                    "\"{}\" is not named \"notes.{}\".",
                    file.file_name,
                    get_extension(&file.file_name).to_lowercase()
                ),
            });
        }
    }

    if chart_files.len() > 1 {
        folder_issues.push(FolderIssue {
            folder_issue: FolderIssueType::MultipleChart,
            description: "This chart has multiple .chart/.mid files.".to_string(),
        });
    }

    match chart_files.first() {
        None => {
            folder_issues.push(FolderIssue {
                folder_issue: FolderIssueType::NoChart,
                description: "This chart doesn't have \"notes.chart\"/\"notes.mid\".".to_string(),
            });
            (None, folder_issues)
        }
        Some(file) => {
            let format = if is_mid(file) {
                ChartFormat::Mid
            } else {
                ChartFormat::Chart
            };
            (Some((file.data.as_slice(), format)), folder_issues)
        }
    }
}

/// Returns `(nps, time)`.
fn find_max_nps(notes: &[Vec<NoteEvent>]) -> Result<(f64, f64), String> {
    let first_time = |index: usize| -> Result<f64, String> {
        notes
            .get(index)
            .and_then(|group| group.first())
            .map(|note| note.ms_time)
            .ok_or_else(|| "Cannot read properties of undefined (reading '0')".to_string())
    };
    if notes.is_empty() {
        return Ok((0.0, 0.0));
    }
    let mut notes_in_window: i64 = 0;
    let mut max_notes_in_window: i64 = 0;
    let mut window_start_index = 0;
    let mut max_window_start_index = 0;

    for index in 0..notes.len() {
        notes_in_window += 1;
        let window_start_time = first_time(index)? - NPS_GROUP_SIZE_MS;
        while first_time(window_start_index)? < window_start_time {
            window_start_index += 1;
            notes_in_window -= 1;
        }

        if notes_in_window > max_notes_in_window {
            max_notes_in_window = notes_in_window;
            max_window_start_index = window_start_index;
        }
    }

    Ok((
        (1000.0 * max_notes_in_window as f64) / NPS_GROUP_SIZE_MS,
        js::lodash_round(first_time(max_window_start_index)?, 3),
    ))
}

fn chart_issue_description(issue: ChartIssueType) -> &'static str {
    match issue {
        ChartIssueType::MisalignedTimeSignature => {
            "This chart has a time signature marker that doesn't appear at the start of a measure. This can't be interpreted correctly in Clone Hero."
        }
        ChartIssueType::NoNotes => "This chart has no notes.",
        ChartIssueType::NoExpert => {
            "This instrument has Easy, Medium, or Hard charted but not Expert."
        }
        ChartIssueType::DifficultyNotReduced => {
            "The notes of this difficulty are identical to the notes of the expert chart."
        }
        ChartIssueType::IsDefaultBpm => {
            "This chart has only one 120 BPM marker and only one 4/4 time signature. This usually means the chart wasn't tempo-mapped, but you can ignore this if the song is a constant 120 BPM."
        }
        ChartIssueType::NoSections => "This chart has no sections.",
        ChartIssueType::BadEndEvent => {
            "This end event is in an invalid location and will be ignored by most games."
        }
        ChartIssueType::SmallLeadingSilence => {
            "This track has a note that is less than 2000ms after the start of the track."
        }
        ChartIssueType::NoStarPower => "This track has no star power.",
        ChartIssueType::EmptyStarPower => "This star power phrase contains no notes.",
        ChartIssueType::BadStarPower => {
            "This star power is being ignored due to the .ini \"multiplier_note\" setting."
        }
        ChartIssueType::EmptySoloSection => "This solo section contains no notes.",
        ChartIssueType::NoDrumActivationLanes => "This drums track has no activation lanes.",
        ChartIssueType::EmptyFlexLane => "This flex lane contains no notes.",
        ChartIssueType::DifficultyForbiddenNote => {
            "This is a note that isn't allowed on the track's difficulty."
        }
        ChartIssueType::InvalidChord => "The use of this type of chord is strongly discouraged.",
        ChartIssueType::BrokenNote => {
            "This note is so close to the previous note that this was likely a charting mistake."
        }
        ChartIssueType::BadSustainGap => {
            "This note is not far enough ahead of the previous sustain."
        }
        ChartIssueType::BabySustain => "The sustain on this note is too short.",
    }
}

fn make_issue(
    instrument: Option<Instrument>,
    difficulty: Option<Difficulty>,
    issue: ChartIssueType,
    ms_time: Option<f64>,
) -> ChartIssue {
    let description = match ms_time {
        Some(ms_time) => format!(
            "[{}]: {}",
            ms_to_exact_time(ms_time),
            chart_issue_description(issue)
        ),
        None => chart_issue_description(issue).to_string(),
    };
    ChartIssue {
        instrument,
        difficulty,
        note_issue: issue,
        description,
    }
}

fn type_count(note_group: &[NoteEvent], types: &[NoteType]) -> usize {
    note_group
        .iter()
        .filter(|note| types.contains(&note.note_type))
        .count()
}

fn find_chart_issues(
    chart_data: &ParsedChart,
    song_length: f64,
    track_hashes: &[TrackHashEntry],
) -> Result<Vec<ChartIssue>, String> {
    let mut chart_issues = Vec::new();
    let mut add_issue = |instrument: Option<Instrument>,
                         difficulty: Option<Difficulty>,
                         issue: ChartIssueType,
                         ms_time: Option<f64>| {
        chart_issues.push(make_issue(instrument, difficulty, issue, ms_time));
    };

    // misalignedTimeSignature
    {
        let mut time_signatures = chart_data.time_signatures.clone();
        let mut last_beatline_tick = 0.0;
        let mut i: isize = 0;
        while (i as usize) < time_signatures.len() {
            if last_beatline_tick != time_signatures[i as usize].tick {
                add_issue(
                    None,
                    None,
                    ChartIssueType::MisalignedTimeSignature,
                    Some(time_signatures[i as usize].ms_time),
                );
                // Treat misaligned time signature like it was removed to discover future misaligned time signatures
                time_signatures.remove(i as usize);
                i -= 1;
            }
            let mut iterations = 0;
            while let Some(next) = time_signatures.get((i + 1) as usize)
                && last_beatline_tick < next.tick
            {
                let Some(current) = usize::try_from(i).ok().and_then(|i| time_signatures.get(i))
                else {
                    return Err(
                        "Cannot read properties of undefined (reading 'numerator')".to_string()
                    );
                };
                let increment =
                    chart_data.resolution * 4.0 * (current.numerator / current.denominator);
                iterations += 1;
                // The JS never terminates when the beatline doesn't advance
                if increment <= 0.0 || iterations > MAX_LOOP_ITERATIONS {
                    break;
                }
                last_beatline_tick += increment;
            }
            i += 1;
        }
    }

    // noNotes
    if chart_data
        .track_data
        .iter()
        .all(|track| track.note_event_groups.is_empty())
        && !chart_data.has_vocals
    {
        add_issue(None, None, ChartIssueType::NoNotes, None);
    }

    // noExpert, difficultyNotReduced
    {
        let mut instrument_groups: Vec<(Instrument, Vec<&super::ParsedTrack>)> = Vec::new();
        for track in &chart_data.track_data {
            match instrument_groups
                .iter_mut()
                .find(|(instrument, _)| *instrument == track.instrument)
            {
                Some((_, group)) => group.push(track),
                None => instrument_groups.push((track.instrument, vec![track])),
            }
        }
        let hash_of = |instrument: Instrument, difficulty: Difficulty| {
            track_hashes
                .iter()
                .find(|t| t.instrument == instrument && t.difficulty == difficulty)
                .map(|t| t.hash.as_str())
        };
        for (instrument, group) in &instrument_groups {
            if group
                .iter()
                .all(|track| track.difficulty != Difficulty::Expert)
            {
                add_issue(Some(*instrument), None, ChartIssueType::NoExpert, None);
            } else {
                let expert_hash = hash_of(*instrument, Difficulty::Expert);
                for track in group.iter().filter(|t| t.difficulty != Difficulty::Expert) {
                    if expert_hash.is_some()
                        && expert_hash == hash_of(track.instrument, track.difficulty)
                        && track.note_event_groups.len() > 20
                    {
                        add_issue(
                            Some(track.instrument),
                            Some(track.difficulty),
                            ChartIssueType::DifficultyNotReduced,
                            None,
                        );
                    }
                }
            }
        }
    }

    // isDefaultBPM
    {
        let is_default_tempo = chart_data.tempos.len() == 1
            && js::lodash_round(chart_data.tempos[0].beats_per_minute, 12) == 120.0;
        let is_default_time_signature = chart_data.time_signatures.len() == 1
            && chart_data.time_signatures[0].numerator == 4.0
            && chart_data.time_signatures[0].denominator == 4.0;
        if is_default_tempo && is_default_time_signature {
            add_issue(None, None, ChartIssueType::IsDefaultBpm, None);
        }
    }

    // noSections
    if chart_data.sections.is_empty() {
        add_issue(None, None, ChartIssueType::NoSections, None);
    }

    // badEndEvent
    {
        for end_event in chart_data.end_events.iter().skip(1) {
            add_issue(
                None,
                None,
                ChartIssueType::BadEndEvent,
                Some(end_event.ms_time),
            );
        }
        let last_note_tick = js::lodash_extremum(
            chart_data.track_data.iter().map(|track| {
                track
                    .note_event_groups
                    .last()
                    .and_then(|g| g.first())
                    .map(|n| n.tick)
            }),
            true,
        );
        if let (Some(last_note_tick), Some(first_end_event)) =
            (last_note_tick, chart_data.end_events.first())
            && js::is_truthy(last_note_tick)
            && first_end_event.tick < last_note_tick
        {
            add_issue(
                None,
                None,
                ChartIssueType::BadEndEvent,
                Some(first_end_event.ms_time),
            );
        }
        if let Some(first_end_event) = chart_data.end_events.first()
            && first_end_event.ms_time > song_length
        {
            add_issue(
                None,
                None,
                ChartIssueType::BadEndEvent,
                Some(first_end_event.ms_time),
            );
        }
    }

    for track in &chart_data.track_data {
        let instrument_type = track.instrument.instrument_type();
        let mut add_issue = |issue: ChartIssueType, ms_time: Option<f64>| {
            chart_issues.push(make_issue(
                Some(track.instrument),
                Some(track.difficulty),
                issue,
                ms_time,
            ));
        };
        let groups = &track.note_event_groups;
        let first_ms = |group: &Vec<NoteEvent>| group.first().map_or(f64::NAN, |note| note.ms_time);
        let span = || match (groups.last(), groups.first()) {
            (Some(last), Some(first)) => first_ms(last) - first_ms(first),
            _ => f64::NAN,
        };

        // smallLeadingSilence
        if let Some(first) = groups.first().and_then(|g| g.first())
            && first.ms_time < LEADING_SILENCE_THRESHOLD_MS
        {
            add_issue(ChartIssueType::SmallLeadingSilence, None);
        }

        // noStarPower
        if track.star_power_sections.is_empty()
            && track.instrument != Instrument::Drums
            && groups.len() > 50
            && span() > 60000.0
        {
            add_issue(ChartIssueType::NoStarPower, None);
        }

        // emptyStarPower
        {
            let non_empty = non_empty_phrase_indices(&track.star_power_sections, groups);
            for (index, phrase) in track.star_power_sections.iter().enumerate() {
                if !non_empty.contains(&index) {
                    add_issue(ChartIssueType::EmptyStarPower, Some(phrase.ms_time));
                }
            }
        }

        // badStarPower
        for rejected_star_power in &track.rejected_star_power_sections {
            add_issue(
                ChartIssueType::BadStarPower,
                Some(rejected_star_power.ms_time),
            );
        }

        // emptySoloSection
        {
            let non_empty = non_empty_phrase_indices(&track.solo_sections, groups);
            for (index, phrase) in track.solo_sections.iter().enumerate() {
                if !non_empty.contains(&index) {
                    add_issue(ChartIssueType::EmptySoloSection, Some(phrase.ms_time));
                }
            }
        }

        // noDrumActivationLanes
        if track.instrument == Instrument::Drums
            && track.drum_freestyle_sections.is_empty()
            && !track.star_power_sections.is_empty()
            && groups.len() > 50
            && span() > 60000.0
        {
            add_issue(ChartIssueType::NoDrumActivationLanes, None);
        }

        // emptyFlexLane
        {
            let non_empty = non_empty_phrase_indices(&track.flex_lanes, groups);
            for (index, flex_lane) in track.flex_lanes.iter().enumerate() {
                if !non_empty.contains(&index) {
                    add_issue(ChartIssueType::EmptyFlexLane, Some(flex_lane.ms_time));
                }
            }
        }

        use note_types as nt;
        match instrument_type {
            InstrumentType::Drums => {
                let non_kick_drum_note_types =
                    [nt::GREEN_DRUM, nt::RED_DRUM, nt::YELLOW_DRUM, nt::BLUE_DRUM];
                let kick_drum_note_types = [nt::KICK];
                for note_group in groups {
                    let time = Some(first_ms(note_group));
                    // difficultyForbiddenNote
                    if track.difficulty != Difficulty::Expert {
                        for note in note_group {
                            if note.flags & note_flags::DOUBLE_KICK != 0 {
                                add_issue(ChartIssueType::DifficultyForbiddenNote, time);
                            }
                        }
                    }
                    if track.difficulty == Difficulty::Easy
                        && type_count(note_group, &non_kick_drum_note_types) == 2
                        && type_count(note_group, &kick_drum_note_types) > 0
                    {
                        add_issue(ChartIssueType::DifficultyForbiddenNote, time);
                    }

                    // invalidChord
                    if type_count(note_group, &non_kick_drum_note_types) >= 3 {
                        add_issue(ChartIssueType::InvalidChord, time);
                    }
                }
            }
            InstrumentType::FiveFret => {
                let five_note_chord_types = [nt::GREEN, nt::RED, nt::YELLOW, nt::BLUE, nt::ORANGE];
                let green_blue_chord_types = [nt::GREEN, nt::BLUE];
                let green_orange_chord_types = [nt::GREEN, nt::ORANGE];
                let orange_type = [nt::ORANGE];
                let orange_blue_types = [nt::ORANGE, nt::BLUE];
                for note_group in groups {
                    let time = Some(first_ms(note_group));
                    // difficultyForbiddenNote
                    match track.difficulty {
                        Difficulty::Hard => {
                            if type_count(note_group, &green_orange_chord_types) == 2 {
                                add_issue(ChartIssueType::DifficultyForbiddenNote, time);
                            }
                        }
                        Difficulty::Medium => {
                            if type_count(note_group, &orange_type) > 0
                                || type_count(note_group, &green_blue_chord_types) == 2
                            {
                                add_issue(ChartIssueType::DifficultyForbiddenNote, time);
                            }
                        }
                        Difficulty::Easy => {
                            if type_count(note_group, &orange_blue_types) > 0 {
                                add_issue(ChartIssueType::DifficultyForbiddenNote, time);
                            }
                        }
                        Difficulty::Expert => {}
                    }

                    // invalidChord
                    if type_count(note_group, &five_note_chord_types) == 5 {
                        add_issue(ChartIssueType::InvalidChord, time);
                    }
                }
            }
            InstrumentType::SixFret => {
                let black_types = [nt::BLACK1, nt::BLACK2, nt::BLACK3];
                let white_types = [nt::WHITE1, nt::WHITE2, nt::WHITE3];
                let white12_type = [nt::WHITE1, nt::WHITE2];
                let white23_type = [nt::WHITE2, nt::WHITE3];
                let one_types = [nt::BLACK1, nt::WHITE1];
                let two_types = [nt::BLACK2, nt::WHITE2];
                let three_types = [nt::BLACK3, nt::WHITE3];
                for note_group in groups {
                    let time = Some(first_ms(note_group));
                    // difficultyForbiddenNote
                    match track.difficulty {
                        Difficulty::Hard => {
                            if note_group.len() == 3
                                && (type_count(note_group, &black_types) < 3
                                    || type_count(note_group, &white_types) < 3)
                            {
                                add_issue(ChartIssueType::DifficultyForbiddenNote, time); // No 3-note chords that mix white/black
                            }
                        }
                        Difficulty::Medium => {
                            if note_group.len() == 3 {
                                add_issue(ChartIssueType::DifficultyForbiddenNote, time);
                            } else if note_group.len() == 2
                                && type_count(note_group, &black_types) > 0
                                && type_count(note_group, &white_types) > 0
                                && type_count(note_group, &one_types) < 2
                                && type_count(note_group, &two_types) < 2
                                && type_count(note_group, &three_types) < 2
                            {
                                add_issue(ChartIssueType::DifficultyForbiddenNote, time); // No chords that mix white/black, except barre chords are ok
                            }
                        }
                        Difficulty::Easy => {
                            if note_group.len() == 3
                                || (note_group.len() == 2
                                    && !(type_count(note_group, &white12_type) == 2
                                        || type_count(note_group, &white23_type) == 2))
                            {
                                add_issue(ChartIssueType::DifficultyForbiddenNote, time);
                            }
                        }
                        Difficulty::Expert => {}
                    }

                    // invalidChord
                    if note_group.len() > 3
                        || (type_count(note_group, &two_types) == 2
                            && type_count(note_group, &one_types) > 0)
                        || (type_count(note_group, &three_types) == 2
                            && type_count(note_group, &one_types)
                                + type_count(note_group, &two_types)
                                > 0)
                    {
                        add_issue(ChartIssueType::InvalidChord, time);
                    }
                }
            }
        }

        // brokenNote
        for i in 1..groups.len() {
            let note = &groups[i];
            let previous_note = &groups[i - 1];
            let distance = first_ms(note) - first_ms(previous_note);
            if distance > 0.0 && distance <= 15.0 {
                let note_open = type_count(note, &[nt::OPEN]);
                let previous_open = type_count(previous_note, &[nt::OPEN]);
                if (note_open > 0 && previous_open == 0) || (note_open == 0 && previous_open > 0) {
                    continue; // Skip if non-open is next to an open
                }
                add_issue(ChartIssueType::BrokenNote, Some(first_ms(note)));
            }
        }

        if instrument_type != InstrumentType::Drums {
            // badSustainGap, babySustain
            // Sustain gaps at the end of notes already checked in the for loop. `start_time` is inclusive, `end_time` is exclusive.
            let mut future_sustain_gaps: Vec<(f64, f64)> = Vec::new();
            for (i, note_group) in groups.iter().enumerate() {
                let group_time = first_ms(note_group);
                future_sustain_gaps.retain(|(_, end_time)| {
                    !matches!(
                        end_time.partial_cmp(&group_time),
                        Some(Ordering::Less | Ordering::Equal)
                    )
                });
                if future_sustain_gaps.iter().any(|(start_time, end_time)| {
                    group_time >= *start_time && group_time < *end_time
                }) {
                    add_issue(ChartIssueType::BadSustainGap, Some(group_time));
                }

                for note in note_group {
                    if note.ms_length > 0.0 && note.note_type != nt::OPEN {
                        // ignore gaps of open sustains
                        future_sustain_gaps.push((
                            note.ms_time + note.ms_length,
                            note.ms_time + note.ms_length + MIN_SUSTAIN_GAP_MS,
                        ));
                    }

                    if note.ms_length > 0.0 && note.ms_length < MIN_SUSTAIN_MS {
                        let next_note_group_open = groups
                            .get(i + 1)
                            .and_then(|g| g.iter().find(|n| n.note_type == nt::OPEN));
                        if let Some(open) = next_note_group_open
                            && open.tick < note.tick + note.length
                            && open.flags & (note_flags::HOPO | note_flags::TAP) != 0
                        {
                            continue; // Ignore baby sustains before hopo opens and tap opens
                        }

                        add_issue(ChartIssueType::BabySustain, Some(note.ms_time));
                    }
                }
            }
        }
    }

    Ok(chart_issues)
}

fn get_chart_hash(chart_bytes: &[u8], ini_chart_modifiers: &IniChartModifiers) -> String {
    let defaults = IniChartModifiers::default();
    let bool_value = |value: bool| if value { 1.0 } else { 0.0 };
    let hashed_ini_modifiers: [(&str, f64, bool); 7] = [
        (
            "hopo_frequency",
            ini_chart_modifiers.hopo_frequency,
            ini_chart_modifiers.hopo_frequency != defaults.hopo_frequency,
        ),
        (
            "eighthnote_hopo",
            bool_value(ini_chart_modifiers.eighthnote_hopo),
            ini_chart_modifiers.eighthnote_hopo != defaults.eighthnote_hopo,
        ),
        (
            "multiplier_note",
            ini_chart_modifiers.multiplier_note,
            ini_chart_modifiers.multiplier_note != defaults.multiplier_note,
        ),
        (
            "sustain_cutoff_threshold",
            ini_chart_modifiers.sustain_cutoff_threshold,
            ini_chart_modifiers.sustain_cutoff_threshold != defaults.sustain_cutoff_threshold,
        ),
        (
            "chord_snap_threshold",
            ini_chart_modifiers.chord_snap_threshold,
            ini_chart_modifiers.chord_snap_threshold != defaults.chord_snap_threshold,
        ),
        (
            "five_lane_drums",
            bool_value(ini_chart_modifiers.five_lane_drums),
            ini_chart_modifiers.five_lane_drums != defaults.five_lane_drums,
        ),
        (
            "pro_drums",
            bool_value(ini_chart_modifiers.pro_drums),
            ini_chart_modifiers.pro_drums != defaults.pro_drums,
        ),
    ];

    let mut bytes = chart_bytes.to_vec();
    for (name, value, differs_from_default) in hashed_ini_modifiers {
        if differs_from_default {
            bytes.extend_from_slice(name.as_bytes());
            bytes.extend_from_slice(&js::to_int32(value).to_le_bytes());
        }
    }

    base64url_hash(&bytes)
}
