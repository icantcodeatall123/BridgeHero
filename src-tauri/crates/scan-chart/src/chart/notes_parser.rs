//! Port of `chart/notes-parser.ts`.

use std::collections::HashMap;

use super::chart_parser::parse_notes_from_chart;
use super::midi_parser::parse_notes_from_midi;
use super::{
    ChartFormat, DrumFreestyleSection, EventType, FlexLane, IniChartModifiers, NoteEvent, NoteType,
    ParsedChart, ParsedTrack, Phrase, RawPhrase, Section, Tempo, TimeSignature, TimedEvent,
    TrackEvent, note_flags, note_types,
};
use crate::interfaces::{DrumType, Instrument};
use crate::js;

/// A note before its time in milliseconds is known. (`UntimedNoteEvent`)
#[derive(Debug, Clone, Copy)]
struct UntimedNote {
    tick: f64,
    length: f64,
    note_type: NoteType,
    flags: u32,
}

/// Parses `data` as a chart in the .chart or .mid format.
///
/// Returns `Err` with the message the JS `parseChartFile` throws if `data` could not be parsed.
pub fn parse_chart_file(
    data: &[u8],
    format: ChartFormat,
    ini_chart_modifiers: &IniChartModifiers,
) -> Result<ParsedChart, String> {
    let raw = match format {
        ChartFormat::Mid => parse_notes_from_midi(data, ini_chart_modifiers)?,
        ChartFormat::Chart => parse_notes_from_chart(data)?,
    };
    let resolution = raw.chart_ticks_per_beat;
    let timed_tempos = get_timed_tempos(&raw.tempos, resolution);

    let drum_tracks: Vec<_> = raw
        .track_data
        .iter()
        .filter(|track| track.instrument == Instrument::Drums)
        .collect();
    let drum_type = if drum_tracks.is_empty() {
        None
    } else if ini_chart_modifiers.pro_drums {
        Some(DrumType::FourLanePro)
    } else if ini_chart_modifiers.five_lane_drums {
        Some(DrumType::FiveLane)
    } else if drum_tracks.iter().any(|track| {
        track
            .track_events
            .iter()
            .any(|e| is_cymbal_or_tom_marker(e.event_type))
    }) {
        Some(DrumType::FourLanePro)
    } else if drum_tracks.iter().any(|track| {
        track
            .track_events
            .iter()
            .any(|e| e.event_type == EventType::FiveGreenDrum)
    }) {
        Some(DrumType::FiveLane)
    } else {
        Some(DrumType::FourLane)
    };
    let has_forced_notes = raw
        .track_data
        .iter()
        .filter(|track| track.instrument != Instrument::Drums)
        .any(|track| {
            track.track_events.iter().any(|e| {
                matches!(
                    e.event_type,
                    EventType::ForceUnnatural | EventType::ForceHopo | EventType::ForceStrum
                )
            })
        });

    let timer = || MsTimer::new(&timed_tempos, resolution);

    let end_events = raw
        .end_events
        .iter()
        .map({
            let mut t = timer();
            move |tick| {
                let (ms_time, ms_length) = t.time(*tick, None);
                TimedEvent {
                    tick: *tick,
                    ms_time,
                    ms_length,
                }
            }
        })
        .collect();
    let time_signatures = raw
        .time_signatures
        .iter()
        .map({
            let mut t = timer();
            move |ts| {
                let (ms_time, ms_length) = t.time(ts.tick, None);
                TimeSignature {
                    tick: ts.tick,
                    numerator: ts.numerator,
                    denominator: ts.denominator,
                    ms_time,
                    ms_length,
                }
            }
        })
        .collect();
    let sections = raw
        .sections
        .iter()
        .map({
            let mut t = timer();
            move |(tick, name)| {
                let (ms_time, ms_length) = t.time(*tick, None);
                Section {
                    tick: *tick,
                    name: name.clone(),
                    ms_time,
                    ms_length,
                }
            }
        })
        .collect();

    let mut track_data = Vec::with_capacity(raw.track_data.len());
    for track in &raw.track_data {
        let time_phrases = |phrases: &[RawPhrase]| -> Vec<Phrase> {
            let mut t = timer();
            phrases
                .iter()
                .map(|p| {
                    let (ms_time, ms_length) = t.time(p.tick, Some(p.length));
                    Phrase {
                        tick: p.tick,
                        length: p.length,
                        ms_time,
                        ms_length,
                    }
                })
                .collect()
        };

        let mut star_power_sections = time_phrases(&track.star_power_sections);
        sort_and_fix_invalid_event_overlaps(&mut star_power_sections);
        let rejected_star_power_sections = time_phrases(&track.rejected_star_power_sections);
        let mut solo_sections = time_phrases(&track.solo_sections);
        sort_and_fix_invalid_event_overlaps(&mut solo_sections);

        let mut flex_lanes: Vec<FlexLane> = {
            let mut t = timer();
            track
                .flex_lanes
                .iter()
                .map(|f| {
                    let (ms_time, ms_length) = t.time(f.tick, Some(f.length));
                    FlexLane {
                        tick: f.tick,
                        length: f.length,
                        is_double: f.is_double,
                        ms_time,
                        ms_length,
                    }
                })
                .collect()
        };
        sort_and_fix_invalid_flex_lane_overlaps(&mut flex_lanes);

        let drum_freestyle_sections: Vec<DrumFreestyleSection> = {
            let mut t = timer();
            track
                .drum_freestyle_sections
                .iter()
                .map(|f| {
                    let (ms_time, ms_length) = t.time(f.tick, Some(f.length));
                    DrumFreestyleSection {
                        tick: f.tick,
                        length: f.length,
                        is_coda: f.is_coda,
                        ms_time,
                        ms_length,
                    }
                })
                .collect()
        };

        let mut track_events = track.track_events.clone();
        trim_sustains(
            &mut track_events,
            ini_chart_modifiers.sustain_cutoff_threshold,
            resolution,
            format,
        );
        let event_groups = group_by_tick(track_events);
        let note_groups = if track.instrument == Instrument::Drums {
            resolve_drum_modifiers(
                &event_groups,
                drum_type.unwrap_or(DrumType::FourLane),
                format,
            )
        } else {
            resolve_fret_modifiers(event_groups, ini_chart_modifiers, resolution, format)?
        };
        let mut note_groups = snap_chords(
            note_groups,
            ini_chart_modifiers.chord_snap_threshold,
            track.instrument,
        );
        sort_and_fix_invalid_note_overlaps(&mut note_groups);
        let note_event_groups = {
            let mut t = timer();
            note_groups
                .into_iter()
                .map(|group| {
                    group
                        .into_iter()
                        .map(|n| {
                            let (ms_time, ms_length) = t.time(n.tick, Some(n.length));
                            NoteEvent {
                                tick: n.tick,
                                ms_time,
                                length: n.length,
                                ms_length,
                                note_type: n.note_type,
                                flags: n.flags,
                            }
                        })
                        .collect()
                })
                .collect()
        };

        track_data.push(ParsedTrack {
            instrument: track.instrument,
            difficulty: track.difficulty,
            star_power_sections,
            rejected_star_power_sections,
            solo_sections,
            flex_lanes,
            drum_freestyle_sections,
            note_event_groups,
        });
    }

    Ok(ParsedChart {
        resolution,
        drum_type,
        metadata: raw.metadata,
        has_lyrics: raw.has_lyrics,
        has_vocals: raw.has_vocals,
        has_forced_notes,
        end_events,
        tempos: timed_tempos,
        time_signatures,
        sections,
        track_data,
    })
}

fn get_timed_tempos(tempos: &[super::RawTempo], chart_ticks_per_beat: f64) -> Vec<Tempo> {
    let mut new_tempos = vec![Tempo {
        tick: 0.0,
        beats_per_minute: 120.0,
        ms_time: 0.0,
    }];

    for tempo in tempos {
        let last = new_tempos[new_tempos.len() - 1];
        let ms_time = last.ms_time
            + ((tempo.tick - last.tick) * 60000.0) / (last.beats_per_minute * chart_ticks_per_beat);
        new_tempos.push(Tempo {
            tick: tempo.tick,
            beats_per_minute: tempo.beats_per_minute,
            ms_time,
        });
    }

    if new_tempos.get(1).is_some_and(|tempo| tempo.tick == 0.0) {
        new_tempos.remove(0);
    }
    new_tempos
}

fn is_cymbal_or_tom_marker(event_type: EventType) -> bool {
    matches!(
        event_type,
        EventType::YellowCymbalMarker
            | EventType::BlueCymbalMarker
            | EventType::GreenCymbalMarker
            | EventType::YellowTomMarker
            | EventType::BlueTomMarker
            | EventType::GreenTomMarker
    )
}

/// Computes millisecond times for a sequence of events (`setEventOrEventGroupMsTimes`).
///
/// Like the JS, the tempo index only moves forward, so events must be timed in their array order.
struct MsTimer<'a> {
    tempos: &'a [Tempo],
    chart_ticks_per_beat: f64,
    last_tempo_index: usize,
}

impl<'a> MsTimer<'a> {
    fn new(tempos: &'a [Tempo], chart_ticks_per_beat: f64) -> Self {
        Self {
            tempos,
            chart_ticks_per_beat,
            last_tempo_index: 0,
        }
    }

    /// Returns `(msTime, msLength)`. `length` is `None` for events without a length property.
    fn time(&mut self, tick: f64, length: Option<f64>) -> (f64, f64) {
        let tempos = self.tempos;
        while tempos
            .get(self.last_tempo_index + 1)
            .is_some_and(|t| t.tick <= tick)
        {
            self.last_tempo_index += 1;
        }
        let Some(last_tempo) = tempos.get(self.last_tempo_index) else {
            return (f64::NAN, 0.0);
        };
        let ms_time = last_tempo.ms_time
            + ((tick - last_tempo.tick) * 60000.0)
                / (last_tempo.beats_per_minute * self.chart_ticks_per_beat);

        let ms_length = match length {
            Some(length) if js::is_truthy(length) => {
                let mut end_tempo_index = self.last_tempo_index;
                while tempos
                    .get(end_tempo_index + 1)
                    .is_some_and(|t| t.tick <= tick + length)
                {
                    end_tempo_index += 1;
                }
                let end_tempo = tempos[end_tempo_index];
                end_tempo.ms_time - ms_time
                    + ((tick + length - end_tempo.tick) * 60000.0)
                        / (end_tempo.beats_per_minute * self.chart_ticks_per_beat)
            }
            _ => 0.0,
        };
        (ms_time, ms_length)
    }
}

fn trim_sustains(
    track_events: &mut [TrackEvent],
    sustain_cutoff_threshold: f64,
    chart_ticks_per_beat: f64,
    format: ChartFormat,
) {
    let sustain_threshold_ticks = if sustain_cutoff_threshold != -1.0 {
        sustain_cutoff_threshold
    } else if format == ChartFormat::Mid {
        (chart_ticks_per_beat / 3.0).floor() + 1.0
    } else {
        0.0
    };

    if sustain_threshold_ticks > 0.0 {
        for event in track_events {
            if event.length <= sustain_threshold_ticks {
                event.length = 0.0;
            }
        }
    }
}

/// `_.chain(events).groupBy(note => note.tick).values()`: groups keep insertion order, but JS orders
/// integer-index keys (0 to 2^32 - 2) numerically before all other keys.
fn group_by_tick(events: Vec<TrackEvent>) -> Vec<Vec<TrackEvent>> {
    let mut index_groups: Vec<(f64, Vec<TrackEvent>)> = Vec::new();
    let mut other_groups: Vec<(String, Vec<TrackEvent>)> = Vec::new();
    let mut index_lookup: HashMap<u64, usize> = HashMap::new();
    let mut other_lookup: HashMap<String, usize> = HashMap::new();

    for event in events {
        let tick = event.tick;
        let is_array_index = tick.fract() == 0.0 && (0.0..=4_294_967_294.0).contains(&tick);
        if is_array_index {
            let key = tick as u64;
            match index_lookup.get(&key) {
                Some(i) => index_groups[*i].1.push(event),
                None => {
                    index_lookup.insert(key, index_groups.len());
                    index_groups.push((tick, vec![event]));
                }
            }
        } else {
            let key = js::number_to_string(tick);
            match other_lookup.get(&key) {
                Some(i) => other_groups[*i].1.push(event),
                None => {
                    other_lookup.insert(key.clone(), other_groups.len());
                    other_groups.push((key, vec![event]));
                }
            }
        }
    }

    index_groups.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    index_groups
        .into_iter()
        .map(|(_, group)| group)
        .chain(other_groups.into_iter().map(|(_, group)| group))
        .collect()
}

fn is_drum_note(event_type: EventType) -> bool {
    matches!(
        event_type,
        EventType::Kick
            | EventType::Kick2x
            | EventType::RedDrum
            | EventType::YellowDrum
            | EventType::BlueDrum
            | EventType::FiveOrangeFourGreenDrum
            | EventType::FiveGreenDrum
    )
}

fn is_kick_note(event_type: EventType) -> bool {
    matches!(event_type, EventType::Kick | EventType::Kick2x)
}

fn resolve_drum_modifiers(
    track_event_groups: &[Vec<TrackEvent>],
    drum_type: DrumType,
    format: ChartFormat,
) -> Vec<Vec<UntimedNote>> {
    let mut note_event_groups = Vec::new();

    let mut active_disco_flip = EventType::DiscoFlipOff;
    for events in track_event_groups {
        let notes: Vec<&TrackEvent> = events
            .iter()
            .filter(|e| is_drum_note(e.event_type) && !is_kick_note(e.event_type))
            .collect();
        let kicks: Vec<&TrackEvent> = events
            .iter()
            .filter(|e| is_kick_note(e.event_type))
            .collect();
        let modifiers: Vec<EventType> = events
            .iter()
            .filter(|e| !is_drum_note(e.event_type))
            .map(|e| e.event_type)
            .collect();
        let disco_flip_modifier = modifiers
            .iter()
            .filter(|m| {
                matches!(
                    m,
                    EventType::DiscoFlipOff | EventType::DiscoFlipOn | EventType::DiscoNoFlipOn
                )
            })
            .min();
        if let Some(disco_flip_modifier) = disco_flip_modifier {
            active_disco_flip = *disco_flip_modifier; // Set before checked for this event (start inclusive, end exclusive)
        }
        if notes.len() + kicks.len() == 0 {
            continue; // Skip any event groups with only modifiers
        }

        let mut note_event_group = Vec::new();

        let flam_flag = if modifiers.contains(&EventType::ForceFlam) {
            note_flags::FLAM
        } else {
            note_flags::NONE
        };
        for kick in &kicks {
            let kick_type_flag = if kick.event_type == EventType::Kick {
                note_flags::NONE
            } else {
                note_flags::DOUBLE_KICK
            };
            note_event_group.push(UntimedNote {
                tick: kick.tick,
                length: kick.length,
                note_type: note_types::KICK,
                flags: flam_flag
                    | kick_type_flag
                    | get_ghost_or_accent_flags(kick.event_type, &modifiers),
            });
        }

        let has_orange_and_green = notes
            .iter()
            .any(|e| e.event_type == EventType::FiveGreenDrum)
            && notes
                .iter()
                .any(|e| e.event_type == EventType::FiveOrangeFourGreenDrum);

        for note in &notes {
            let note_type =
                get_drum_note_type_from_event_type(note.event_type, has_orange_and_green);
            let can_be_disco =
                note_type == note_types::RED_DRUM || note_type == note_types::YELLOW_DRUM;
            let disco_flag = if !can_be_disco || active_disco_flip == EventType::DiscoFlipOff {
                note_flags::NONE
            } else if active_disco_flip == EventType::DiscoFlipOn {
                note_flags::DISCO
            } else {
                note_flags::DISCO_NOFLIP
            };
            let base_flags = flam_flag | disco_flag;
            note_event_group.push(UntimedNote {
                tick: note.tick,
                length: note.length,
                note_type,
                flags: base_flags
                    | get_tom_or_cymbal_flags(note.event_type, &modifiers, drum_type, format)
                    | get_ghost_or_accent_flags(note.event_type, &modifiers),
            });
        }

        note_event_groups.push(note_event_group);
    }

    note_event_groups
}

fn get_drum_note_type_from_event_type(
    event_type: EventType,
    has_orange_and_green: bool,
) -> NoteType {
    match event_type {
        EventType::RedDrum => note_types::RED_DRUM,
        EventType::YellowDrum => note_types::YELLOW_DRUM,
        EventType::BlueDrum => note_types::BLUE_DRUM,
        EventType::FiveOrangeFourGreenDrum => note_types::GREEN_DRUM,
        EventType::FiveGreenDrum if has_orange_and_green => note_types::BLUE_DRUM,
        // Only drum notes reach this function
        _ => note_types::GREEN_DRUM,
    }
}

fn get_tom_or_cymbal_flags(
    event_type: EventType,
    modifiers: &[EventType],
    drum_type: DrumType,
    format: ChartFormat,
) -> u32 {
    let has = |modifier: EventType| modifiers.contains(&modifier);
    match drum_type {
        DrumType::FourLane => note_flags::TOM,
        DrumType::FourLanePro => match format {
            ChartFormat::Mid => match event_type {
                EventType::RedDrum => note_flags::TOM,
                EventType::YellowDrum => {
                    if has(EventType::YellowTomMarker) {
                        note_flags::TOM
                    } else {
                        note_flags::CYMBAL
                    }
                }
                EventType::BlueDrum => {
                    if has(EventType::BlueTomMarker) {
                        note_flags::TOM
                    } else {
                        note_flags::CYMBAL
                    }
                }
                EventType::FiveOrangeFourGreenDrum => {
                    if has(EventType::GreenTomMarker) {
                        note_flags::TOM
                    } else {
                        note_flags::CYMBAL
                    }
                }
                EventType::FiveGreenDrum => note_flags::TOM,
                _ => note_flags::NONE,
            },
            ChartFormat::Chart => match event_type {
                EventType::RedDrum => note_flags::TOM,
                EventType::YellowDrum => {
                    if has(EventType::YellowCymbalMarker) {
                        note_flags::CYMBAL
                    } else {
                        note_flags::TOM
                    }
                }
                EventType::BlueDrum => {
                    if has(EventType::BlueCymbalMarker) {
                        note_flags::CYMBAL
                    } else {
                        note_flags::TOM
                    }
                }
                EventType::FiveOrangeFourGreenDrum => {
                    if has(EventType::GreenCymbalMarker) {
                        note_flags::CYMBAL
                    } else {
                        note_flags::TOM
                    }
                }
                EventType::FiveGreenDrum => note_flags::TOM,
                _ => note_flags::NONE,
            },
        },
        DrumType::FiveLane => match event_type {
            EventType::RedDrum => note_flags::TOM,
            EventType::YellowDrum => note_flags::CYMBAL,
            EventType::BlueDrum => note_flags::TOM,
            EventType::FiveOrangeFourGreenDrum => note_flags::CYMBAL,
            EventType::FiveGreenDrum => note_flags::TOM,
            _ => note_flags::NONE,
        },
    }
}

fn get_ghost_or_accent_flags(event_type: EventType, modifiers: &[EventType]) -> u32 {
    let (accent, ghost) = match event_type {
        EventType::RedDrum => (EventType::RedAccent, EventType::RedGhost),
        EventType::YellowDrum => (EventType::YellowAccent, EventType::YellowGhost),
        EventType::BlueDrum => (EventType::BlueAccent, EventType::BlueGhost),
        EventType::FiveOrangeFourGreenDrum => (
            EventType::FiveOrangeFourGreenAccent,
            EventType::FiveOrangeFourGreenGhost,
        ),
        EventType::FiveGreenDrum => (EventType::FiveGreenAccent, EventType::FiveGreenGhost),
        EventType::Kick | EventType::Kick2x => (EventType::KickAccent, EventType::KickGhost),
        _ => return note_flags::NONE,
    };
    if modifiers.contains(&accent) {
        note_flags::ACCENT
    } else if modifiers.contains(&ghost) {
        note_flags::GHOST
    } else {
        note_flags::NONE
    }
}

fn resolve_fret_modifiers(
    track_event_groups: Vec<Vec<TrackEvent>>,
    ini_chart_modifiers: &IniChartModifiers,
    chart_ticks_per_beat: f64,
    format: ChartFormat,
) -> Result<Vec<Vec<UntimedNote>>, String> {
    let hopo_threshold_ticks = if js::is_truthy(ini_chart_modifiers.hopo_frequency) {
        ini_chart_modifiers.hopo_frequency
    } else if ini_chart_modifiers.eighthnote_hopo {
        (1.0 + chart_ticks_per_beat / 2.0).floor()
    } else if format == ChartFormat::Mid {
        (1.0 + chart_ticks_per_beat / 3.0).floor()
    } else {
        ((65.0 / 192.0) * chart_ticks_per_beat).floor()
    };

    let mut note_event_groups = Vec::new();

    let mut last_notes: Option<Vec<TrackEvent>> = None;
    // trackEventGroups only contain notes and note modifiers
    for mut events in track_event_groups {
        if events.iter().any(|n| n.event_type == EventType::ForceOpen) {
            // Apply open modifier
            // Note: it's not possible for a forceOpen event to generate without there also being at least one playable note here
            let mut longest_event: Option<TrackEvent> = None;
            for event in events.iter().filter(|e| is_fret_note(e.event_type)) {
                if longest_event.is_none_or(|longest| event.length > longest.length) {
                    longest_event = Some(*event);
                }
            }
            let Some(mut longest_event) = longest_event else {
                return Err("Cannot set properties of undefined (setting 'type')".to_string());
            };
            events
                .retain(|e| !(is_fret_note(e.event_type) || e.event_type == EventType::ForceOpen));
            longest_event.event_type = EventType::Open;
            events.push(longest_event);
        }
        let notes: Vec<TrackEvent> = events
            .iter()
            .filter(|e| is_fret_note(e.event_type))
            .copied()
            .collect();
        let Some(first_note) = notes.first() else {
            continue; // Skip any event groups with only modifiers
        };

        let is_natural_hopo = match &last_notes {
            Some(last) => {
                last.first().is_some_and(|last_first| first_note.tick - last_first.tick <= hopo_threshold_ticks)
                    && !is_fret_chord(&notes)
                    && !is_same_fret_note(&events, last)
                    // This .mid exception is due to compatibility concerns with older games that primarily use .mid
                    && !(format == ChartFormat::Mid && is_fret_chord(last) && is_in_fret_note(&notes, last))
            }
            None => false,
        };
        let has = |event_type: EventType| events.iter().any(|n| n.event_type == event_type);
        let has_force_unnatural = has(EventType::ForceUnnatural);
        let force_result = if has(EventType::ForceTap) {
            note_flags::TAP
        } else if has(EventType::ForceHopo) {
            note_flags::HOPO
        } else if has(EventType::ForceStrum)
            || (has_force_unnatural && is_natural_hopo)
            || (!has_force_unnatural && !is_natural_hopo)
        {
            note_flags::STRUM
        } else {
            note_flags::HOPO
        };

        note_event_groups.push(
            notes
                .iter()
                .map(|n| UntimedNote {
                    tick: n.tick,
                    length: n.length,
                    note_type: get_fret_note_type_from_event_type(n.event_type),
                    flags: force_result,
                })
                .collect(),
        );

        last_notes = Some(notes);
    }

    Ok(note_event_groups)
}

fn is_fret_note(event_type: EventType) -> bool {
    matches!(
        event_type,
        EventType::Open
            | EventType::Green
            | EventType::Red
            | EventType::Yellow
            | EventType::Blue
            | EventType::Orange
            | EventType::Black3
            | EventType::Black2
            | EventType::Black1
            | EventType::White3
            | EventType::White2
            | EventType::White1
    )
}

fn is_same_fret_note(note1: &[TrackEvent], note2: &[TrackEvent]) -> bool {
    let frets1 = note1.iter().filter(|n| is_fret_note(n.event_type));
    for n1 in frets1 {
        for n2 in note2.iter().filter(|n| is_fret_note(n.event_type)) {
            if n1.event_type != n2.event_type {
                return false;
            }
        }
    }
    // The JS also checks the reverse direction, which is equivalent
    true
}

fn is_fret_chord(note: &[TrackEvent]) -> bool {
    let mut first_note_type: Option<EventType> = None;
    for n in note {
        if is_fret_note(n.event_type) {
            match first_note_type {
                None => first_note_type = Some(n.event_type),
                Some(first) if first != n.event_type => return true,
                Some(_) => {}
            }
        }
    }
    false
}

/// `true` if every fret note type in `in_note` also appears in `outer_note`.
fn is_in_fret_note(in_note: &[TrackEvent], outer_note: &[TrackEvent]) -> bool {
    in_note
        .iter()
        .filter(|n| is_fret_note(n.event_type))
        .all(|n| {
            outer_note
                .iter()
                .any(|o| is_fret_note(o.event_type) && o.event_type == n.event_type)
        })
}

fn get_fret_note_type_from_event_type(event_type: EventType) -> NoteType {
    match event_type {
        EventType::Green => note_types::GREEN,
        EventType::Red => note_types::RED,
        EventType::Yellow => note_types::YELLOW,
        EventType::Blue => note_types::BLUE,
        EventType::Orange => note_types::ORANGE,
        EventType::Black3 => note_types::BLACK3,
        EventType::Black2 => note_types::BLACK2,
        EventType::Black1 => note_types::BLACK1,
        EventType::White3 => note_types::WHITE3,
        EventType::White2 => note_types::WHITE2,
        EventType::White1 => note_types::WHITE1,
        // Only fret notes reach this function
        _ => note_types::OPEN,
    }
}

fn snap_chords(
    note_groups: Vec<Vec<UntimedNote>>,
    chord_snap_threshold: f64,
    instrument: Instrument,
) -> Vec<Vec<UntimedNote>> {
    if chord_snap_threshold <= 0.0 || note_groups.is_empty() {
        return note_groups;
    }

    let mut new_note_groups: Vec<Vec<UntimedNote>> = Vec::new();

    for mut note_group in note_groups {
        let Some(last_note_group) = new_note_groups.last_mut() else {
            new_note_groups.push(note_group);
            continue;
        };
        let (Some(first), Some(last_first)) = (note_group.first(), last_note_group.first()) else {
            new_note_groups.push(note_group);
            continue;
        };

        if first.tick - last_first.tick >= chord_snap_threshold {
            new_note_groups.push(note_group);
            continue;
        }

        // Resolve flag differences between the note groups
        if instrument == Instrument::Drums {
            let last_flags = |note_type: NoteType, group: &[UntimedNote]| {
                group
                    .iter()
                    .find(|n| n.note_type == note_type)
                    .map(|n| n.flags)
            };
            for note in &mut note_group {
                if matches!(
                    note.note_type,
                    note_types::KICK
                        | note_types::RED_DRUM
                        | note_types::YELLOW_DRUM
                        | note_types::BLUE_DRUM
                        | note_types::GREEN_DRUM
                ) && let Some(flags) = last_flags(note.note_type, last_note_group)
                {
                    note.flags = flags;
                }

                // Handle edge case with resolving disco and discoNoflip modifier differences on red and yellow drum notes
                if note.note_type == note_types::RED_DRUM
                    || note.note_type == note_types::YELLOW_DRUM
                {
                    let last_red_drum_flags = last_flags(note_types::RED_DRUM, last_note_group);
                    let last_yellow_drum_flags =
                        last_flags(note_types::YELLOW_DRUM, last_note_group);
                    if last_red_drum_flags.is_some() || last_yellow_drum_flags.is_some() {
                        let disco_note_flags = note_flags::DISCO | note_flags::DISCO_NOFLIP;
                        let last_disco_event_flags = (last_red_drum_flags.unwrap_or(0)
                            | last_yellow_drum_flags.unwrap_or(0))
                            & disco_note_flags;
                        note.flags &= !disco_note_flags;
                        note.flags |= last_disco_event_flags;
                    }
                }
            }
        } else {
            let last_note_group_flags = last_first.flags;
            for note in &mut note_group {
                note.flags = last_note_group_flags;
            }
        }

        // Snap notes to previous note group (this can cause stacked notes, but that's resolved later)
        let snap_tick = last_note_group[0].tick;
        for mut note in note_group {
            note.tick = snap_tick;
            last_note_group.push(note);
        }
    }

    new_note_groups
}

fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

fn sort_and_fix_invalid_flex_lane_overlaps(events: &mut Vec<FlexLane>) {
    events.sort_by(|a, b| {
        a.tick
            .partial_cmp(&b.tick)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.is_double.cmp(&b.is_double)) // false first
            .then_with(|| {
                b.length
                    .partial_cmp(&a.length)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }) // longest lane is kept for duplicates
    });
    events.dedup_by(|current, previous| {
        current.tick == previous.tick && current.is_double == previous.is_double
    });
}

fn sort_and_fix_invalid_event_overlaps(events: &mut Vec<Phrase>) {
    // Longest event is kept for duplicates
    events.sort_by(|a, b| {
        a.tick
            .partial_cmp(&b.tick)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.length
                    .partial_cmp(&a.length)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    events.dedup_by(|current, previous| current.tick == previous.tick);

    for i in 1..events.len() {
        let (before, after) = events.split_at_mut(i);
        let previous_event = &mut before[i - 1];
        let event = &mut after[0];
        if previous_event.tick + previous_event.length > event.tick {
            event.length = js_max(
                event.length,
                previous_event.length - (event.tick - previous_event.tick),
            );
            event.ms_length = js_max(
                event.ms_length,
                previous_event.ms_length - (event.ms_time - previous_event.ms_time),
            );
            previous_event.length = event.tick - previous_event.tick;
            previous_event.ms_length = event.ms_time - previous_event.ms_time;
        }
    }
}

fn sort_and_fix_invalid_note_overlaps(note_groups: &mut [Vec<UntimedNote>]) {
    for note_group in note_groups.iter_mut() {
        // Longest sustain is kept for duplicates
        note_group.sort_by(|a, b| {
            a.note_type
                .cmp(&b.note_type)
                .then_with(|| {
                    b.length
                        .partial_cmp(&a.length)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| b.flags.cmp(&a.flags))
        });
        note_group.dedup_by_key(|note| note.note_type);
    }

    let mut previous_notes_of_type: HashMap<NoteType, (usize, usize)> = HashMap::new();
    for group_index in 0..note_groups.len() {
        for note_index in 0..note_groups[group_index].len() {
            let note = note_groups[group_index][note_index];
            let previous = previous_notes_of_type.insert(note.note_type, (group_index, note_index));
            let Some((previous_group, previous_index)) = previous else {
                continue;
            };
            let previous_note = note_groups[previous_group][previous_index];
            if previous_note.tick + previous_note.length > note.tick {
                note_groups[group_index][note_index].length = js_max(
                    note.length,
                    previous_note.length - (note.tick - previous_note.tick),
                );
                note_groups[previous_group][previous_index].length = note.tick - previous_note.tick;
            }
        }
    }
}
