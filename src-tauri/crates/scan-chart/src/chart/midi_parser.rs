//! Port of `chart/midi-parser.ts` (the .mid format).

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

use super::chart_parser::{DISCO_FLIP_DIFFICULTY_MAP, DISCO_FLIP_EVENT};
use super::midi_file::{MidiEvent, MidiEventKind, parse_midi};
use super::{
    ChartMetadata, EventType, IniChartModifiers, RawChartData, RawFlexLane, RawFreestyleSection,
    RawPhrase, RawTempo, RawTimeSignature, RawTrack, TrackEvent,
};
use crate::interfaces::{Difficulty, Instrument, InstrumentType};
use crate::js::{self, JS_DOT};

const TRACK_NAMES: [&str; 13] = [
    "T1 GEMS",
    "PART GUITAR",
    "PART GUITAR COOP",
    "PART RHYTHM",
    "PART BASS",
    "PART DRUMS",
    "PART KEYS",
    "PART GUITAR GHL",
    "PART GUITAR COOP GHL",
    "PART RHYTHM GHL",
    "PART BASS GHL",
    "PART VOCALS",
    "EVENTS",
];

fn instrument_for_track(track_name: &str) -> Option<Instrument> {
    Some(match track_name {
        "T1 GEMS" | "PART GUITAR" => Instrument::Guitar,
        "PART GUITAR COOP" => Instrument::GuitarCoop,
        "PART RHYTHM" => Instrument::Rhythm,
        "PART BASS" => Instrument::Bass,
        "PART DRUMS" => Instrument::Drums,
        "PART KEYS" => Instrument::Keys,
        "PART GUITAR GHL" => Instrument::GuitarGhl,
        "PART GUITAR COOP GHL" => Instrument::GuitarCoopGhl,
        "PART RHYTHM GHL" => Instrument::RhythmGhl,
        "PART BASS GHL" => Instrument::BassGhl,
        _ => return None,
    })
}

fn regex(pattern: &str) -> Regex {
    // The patterns are constants; a failure here is a programming error caught by the unit tests.
    Regex::new(pattern).unwrap_or_else(|err| panic!("invalid built-in regex {pattern}: {err}"))
}

static SECTION_TEXT: LazyLock<Regex> =
    LazyLock::new(|| regex(&format!(r"^\[?(?:section|prc)[ _]({JS_DOT}*)\]?$")));
static END_TEXT: LazyLock<Regex> = LazyLock::new(|| regex(r"^\[?end\]?$"));

/// Index of the per-difficulty buckets; `ALL` holds instrument-wide events.
const ALL: usize = 4;
fn difficulty_index(difficulty: Difficulty) -> usize {
    match difficulty {
        Difficulty::Expert => 0,
        Difficulty::Hard => 1,
        Difficulty::Medium => 2,
        Difficulty::Easy => 3,
    }
}

#[derive(Debug, Clone, Copy)]
struct TrackEventEnd {
    tick: f64,
    event_type: EventType,
    /// `None` stands in for a JS `undefined` velocity (a truncated note event).
    velocity: Option<u8>,
    channel: u8,
    is_start: bool,
}

#[derive(Debug, Clone, Copy)]
struct MidiTrackEvent {
    tick: f64,
    length: f64,
    event_type: EventType,
    velocity: Option<u8>,
    channel: u8,
}

type PerDifficulty<T> = [Vec<T>; 4];

/// Parses `data` as a chart in the .mid format. (`parseNotesFromMidi`)
pub(crate) fn parse_notes_from_midi(
    data: &[u8],
    ini_chart_modifiers: &IniChartModifiers,
) -> Result<RawChartData, String> {
    let mut midi_file = parse_midi(data)?;
    if midi_file.header.format != 1.0 {
        return Err(format!(
            "Invavlid .mid file: unsupported header format \"{}\"",
            js::number_to_string(midi_file.header.format)
        ));
    }

    let ticks_per_beat = match midi_file.header.ticks_per_beat {
        Some(ticks_per_beat) if js::is_truthy(ticks_per_beat) => ticks_per_beat,
        _ => {
            return Err(
                "Invalid .mid file: resolution in ticks per SMPTE frame is not supported"
                    .to_string(),
            );
        }
    };

    if midi_file.tracks.is_empty() {
        return Err("Invalid .mid file: no tracks detected".to_string());
    }

    // Sets event.delta_time to the number of ticks since the start of the track
    for track in &mut midi_file.tracks {
        let mut current_tick = 0.0;
        for event in track.iter_mut() {
            current_tick += event.delta_time;
            event.delta_time = current_tick;
        }
    }

    let tracks = get_tracks(&midi_file.tracks);
    let find_track = |name: &str| {
        tracks
            .iter()
            .find(|(track_name, _)| *track_name == name)
            .map(|(_, events)| *events)
    };

    let vocals_track = find_track("PART VOCALS");
    let events_track = find_track("EVENTS");
    let first_coda_tick = events_track.and_then(|events| {
        events.iter().find_map(|e| match &e.kind {
            MidiEventKind::Text(text) if matches!(js::js_trim(text), "coda" | "[coda]") => {
                Some(e.delta_time)
            }
            _ => None,
        })
    });

    let has_lyrics = vocals_track.is_some_and(|events| {
        events
            .iter()
            .any(|e| matches!(e.kind, MidiEventKind::Lyrics | MidiEventKind::Text(_)))
    });
    let has_vocals = vocals_track.is_some_and(|events| {
        events.iter().any(|e| matches!(e.kind, MidiEventKind::NoteOn { note_number: Some(n), .. } if (36..=84).contains(&n)))
    });

    let first_track = &midi_file.tracks[0];
    let mut tempos: Vec<RawTempo> = first_track
        .iter()
        .filter_map(|e| match e.kind {
            // Note that this operation is float64 division, and is impacted by floating point precision errors
            MidiEventKind::SetTempo {
                microseconds_per_beat,
            } => Some(RawTempo {
                tick: e.delta_time,
                beats_per_minute: 60_000_000.0 / microseconds_per_beat,
            }),
            _ => None,
        })
        .collect();
    if let Some(zero_tempo) = tempos.iter().find(|tempo| tempo.beats_per_minute == 0.0) {
        return Err(format!(
            "Invalid .mid file: Tempo at tick {} was zero.",
            js::number_to_string(zero_tempo.tick)
        ));
    }
    if tempos.first().is_none_or(|tempo| tempo.tick != 0.0) {
        tempos.insert(
            0,
            RawTempo {
                tick: 0.0,
                beats_per_minute: 120.0,
            },
        );
    }

    let mut time_signatures: Vec<RawTimeSignature> = first_track
        .iter()
        .filter_map(|e| match e.kind {
            MidiEventKind::TimeSignature {
                numerator,
                denominator,
            } => Some(RawTimeSignature {
                tick: e.delta_time,
                numerator: numerator.map_or(f64::NAN, f64::from),
                denominator,
            }),
            _ => None,
        })
        .collect();
    if let Some(zero) = time_signatures.iter().find(|ts| ts.numerator == 0.0) {
        return Err(format!(
            "Invalid .mid file: Time signature numerator at tick {} was zero.",
            js::number_to_string(zero.tick)
        ));
    }
    if let Some(zero) = time_signatures.iter().find(|ts| ts.denominator == 0.0) {
        return Err(format!(
            "Invalid .mid file: Time signature denominator at tick {} was zero.",
            js::number_to_string(zero.tick)
        ));
    }
    if time_signatures.first().is_none_or(|ts| ts.tick != 0.0) {
        time_signatures.insert(
            0,
            RawTimeSignature {
                tick: 0.0,
                numerator: 4.0,
                denominator: 4.0,
            },
        );
    }

    let events_track_texts = || {
        events_track
            .into_iter()
            .flatten()
            .filter_map(|e| match &e.kind {
                MidiEventKind::Text(text) => Some((e.delta_time, text.as_str())),
                _ => None,
            })
    };
    let sections = events_track_texts()
        .filter_map(|(tick, text)| {
            SECTION_TEXT
                .captures(text)
                .map(|c| (tick, c.get(1).map_or("", |m| m.as_str()).to_string()))
        })
        .collect();
    let end_events = events_track_texts()
        .filter(|(_, text)| END_TEXT.is_match(text))
        .map(|(tick, _)| tick)
        .collect();

    let mut track_data = Vec::new();
    for (track_name, track_events) in &tracks {
        let Some(instrument) = instrument_for_track(track_name) else {
            continue;
        };
        let instrument_type = instrument.instrument_type();
        let event_ends = get_track_event_ends(track_events, instrument_type)?;
        let event_ends = distribute_instrument_events(event_ends);
        let events = get_track_events(event_ends);
        let mut events = split_midi_modifier_sustains(events, instrument_type);
        fix_legacy_gh_star_power(&mut events, instrument_type, ini_chart_modifiers);
        fix_flex_lane_lds(&mut events);

        for difficulty in Difficulty::ALL {
            let mut result = RawTrack::new(instrument, difficulty);
            for event in &events[difficulty_index(difficulty)] {
                let phrase = RawPhrase {
                    tick: event.tick,
                    length: event.length,
                };
                match event.event_type {
                    EventType::StarPower => result.star_power_sections.push(phrase),
                    EventType::RejectedStarPower => {
                        result.rejected_star_power_sections.push(phrase)
                    }
                    EventType::SoloSection => result.solo_sections.push(phrase),
                    EventType::FlexLaneSingle | EventType::FlexLaneDouble => {
                        result.flex_lanes.push(RawFlexLane {
                            tick: event.tick,
                            length: event.length,
                            is_double: event.event_type == EventType::FlexLaneDouble,
                        })
                    }
                    EventType::FreestyleSection => {
                        result.drum_freestyle_sections.push(RawFreestyleSection {
                            tick: event.tick,
                            length: event.length,
                            is_coda: first_coda_tick.is_some_and(|coda| event.tick >= coda),
                        })
                    }
                    _ => result.track_events.push(TrackEvent {
                        tick: event.tick,
                        length: event.length,
                        event_type: event.event_type,
                    }),
                }
            }
            if !result.track_events.is_empty() {
                track_data.push(result);
            }
        }
    }

    Ok(RawChartData {
        chart_ticks_per_beat: ticks_per_beat,
        metadata: ChartMetadata::default(), // .mid does not have a mechanism for storing song metadata
        has_lyrics,
        has_vocals,
        tempos,
        time_signatures,
        sections,
        end_events,
        track_data,
    })
}

fn get_tracks(tracks: &[Vec<MidiEvent>]) -> Vec<(&'static str, &[MidiEvent])> {
    let mut result = Vec::new();
    for track in tracks {
        let mut track_name: Option<&'static str> = None;
        for event in track {
            if event.delta_time != 0.0 {
                break;
            }
            if let MidiEventKind::TrackName(text) = &event.kind
                && let Some(name) = TRACK_NAMES.iter().find(|name| **name == text)
            {
                track_name = Some(name);
            }
        }
        if let Some(track_name) = track_name {
            result.push((track_name, track.as_slice()));
        }
    }
    result
}

/// Gets the starting and ending notes for all midi events defined for the .mid chart spec.
fn get_track_event_ends(
    events: &[MidiEvent],
    instrument_type: InstrumentType,
) -> Result<[Vec<TrackEventEnd>; 5], String> {
    let mut enhanced_opens = false;
    let mut ends: [Vec<TrackEventEnd>; 5] = Default::default();

    for event in events {
        let tick = event.delta_time;
        match &event.kind {
            // SysEx event (tap modifier or open)
            MidiEventKind::SysEx(data) | MidiEventKind::EndSysEx(data) if data.len() > 6 => {
                if data[0] == 0x50 && data[1] == 0x53 && data[2] == 0x00 && data[3] == 0x00 {
                    // Phase Shift SysEx event
                    let event_type = match data[5] {
                        0x01 => Some(EventType::ForceOpen),
                        0x04 => Some(EventType::ForceTap),
                        _ => None,
                    };
                    if let Some(event_type) = event_type {
                        let bucket = if data[4] == 0xff {
                            ALL
                        } else {
                            match DISCO_FLIP_DIFFICULTY_MAP.get(usize::from(data[4])) {
                                Some(difficulty) => difficulty_index(*difficulty),
                                // `trackEventEnds[undefined].push(...)`
                                None => {
                                    return Err(
                                        "Cannot read properties of undefined (reading 'push')"
                                            .to_string(),
                                    );
                                }
                            }
                        };
                        ends[bucket].push(TrackEventEnd {
                            tick,
                            event_type,
                            channel: 1,
                            velocity: Some(127),
                            is_start: data[6] == 0x01,
                        });
                    }
                }
            }
            MidiEventKind::NoteOn {
                note_number,
                velocity,
                channel,
            }
            | MidiEventKind::NoteOff {
                note_number,
                velocity,
                channel,
            } => {
                let is_start = matches!(event.kind, MidiEventKind::NoteOn { .. });
                let difficulty = match note_number {
                    Some(n) if *n <= 66 => Some(Difficulty::Easy),
                    Some(n) if *n <= 78 => Some(Difficulty::Medium),
                    Some(n) if *n <= 90 => Some(Difficulty::Hard),
                    Some(n) if *n <= 102 => Some(Difficulty::Expert),
                    _ => None,
                };
                let (bucket, event_type) = match difficulty {
                    // Instrument-wide event (solo marker, star power, etc...) (applies to all difficulties)
                    None => (ALL, note_number.and_then(get_instrument_event_type)),
                    Some(difficulty) => {
                        let note = i32::from(note_number.unwrap_or(0));
                        let event_type = match instrument_type {
                            InstrumentType::SixFret => get_6_fret_note_type(note, difficulty),
                            InstrumentType::Drums => get_drums_note_type(note, difficulty),
                            InstrumentType::FiveFret => {
                                get_5_fret_note_type(note, difficulty, enhanced_opens)
                            }
                        };
                        (difficulty_index(difficulty), event_type)
                    }
                };
                if let Some(event_type) = event_type {
                    ends[bucket].push(TrackEventEnd {
                        tick,
                        event_type,
                        velocity: *velocity,
                        channel: *channel,
                        is_start,
                    });
                }
            }
            MidiEventKind::Text(text) => {
                if instrument_type == InstrumentType::Drums
                    && let Some(captures) = DISCO_FLIP_EVENT.captures(text)
                {
                    let difficulty = captures
                        .get(1)
                        .and_then(|m| m.as_str().parse::<usize>().ok())
                        .and_then(|i| DISCO_FLIP_DIFFICULTY_MAP.get(i));
                    let event_type = match captures.get(3).map_or("", |m| m.as_str()) {
                        "" => Some(EventType::DiscoFlipOff),
                        "d" => Some(EventType::DiscoFlipOn),
                        "dnoflip" => Some(EventType::DiscoNoFlipOn),
                        _ => None,
                    };
                    if let (Some(difficulty), Some(event_type)) = (difficulty, event_type) {
                        // Treat this like the other events that have a start and end, so it can be processed the same way later
                        let bucket = difficulty_index(*difficulty);
                        ends[bucket].push(TrackEventEnd {
                            tick,
                            event_type,
                            velocity: Some(127),
                            channel: 1,
                            is_start: true,
                        });
                        ends[bucket].push(TrackEventEnd {
                            tick,
                            event_type,
                            velocity: Some(127),
                            channel: 1,
                            is_start: false,
                        });
                    }
                }

                if text == "ENHANCED_OPENS" || text == "[ENHANCED_OPENS]" {
                    enhanced_opens = true;
                } else if text == "ENABLE_CHART_DYNAMICS" || text == "[ENABLE_CHART_DYNAMICS]" {
                    // Treat this like the other events that have a start and end, so it can be processed the same way later
                    let event_type = EventType::EnableChartDynamics;
                    ends[ALL].push(TrackEventEnd {
                        tick,
                        event_type,
                        channel: 1,
                        is_start: true,
                        velocity: Some(127),
                    });
                    ends[ALL].push(TrackEventEnd {
                        tick,
                        event_type,
                        channel: 1,
                        is_start: false,
                        velocity: Some(127),
                    });
                }
            }
            _ => {}
        }
    }

    Ok(ends)
}

/// These apply to the entire instrument, not specific difficulties.
fn get_instrument_event_type(note: u8) -> Option<EventType> {
    match note {
        103 => Some(EventType::SoloSection),
        104 => Some(EventType::ForceTap),
        109 => Some(EventType::ForceFlam),
        110 => Some(EventType::YellowTomMarker),
        111 => Some(EventType::BlueTomMarker),
        112 => Some(EventType::GreenTomMarker),
        116 => Some(EventType::StarPower),
        // Note: The official spec says all five (120-124) need to be active to count as a drum fill, but some charts
        // don't do this. Most other popular parsers only check midi note 120 for better compatibility.
        120 => Some(EventType::FreestyleSection),
        126 => Some(EventType::FlexLaneSingle),
        127 => Some(EventType::FlexLaneDouble),
        _ => None,
    }
}

fn get_6_fret_note_type(note: i32, difficulty: Difficulty) -> Option<EventType> {
    let start = match difficulty {
        Difficulty::Easy => 58,
        Difficulty::Medium => 70,
        Difficulty::Hard => 82,
        Difficulty::Expert => 94,
    };
    match note - start {
        0 => Some(EventType::Open), // Not forceOpen
        1 => Some(EventType::White1),
        2 => Some(EventType::White2),
        3 => Some(EventType::White3),
        4 => Some(EventType::Black1),
        5 => Some(EventType::Black2),
        6 => Some(EventType::Black3),
        7 => Some(EventType::ForceHopo),
        8 => Some(EventType::ForceStrum),
        _ => None,
    }
}

fn get_5_fret_note_type(
    note: i32,
    difficulty: Difficulty,
    enhanced_opens: bool,
) -> Option<EventType> {
    let start = match difficulty {
        Difficulty::Easy => 59,
        Difficulty::Medium => 71,
        Difficulty::Hard => 83,
        Difficulty::Expert => 95,
    };
    match note - start {
        0 => enhanced_opens.then_some(EventType::Open), // Not forceOpen
        1 => Some(EventType::Green),
        2 => Some(EventType::Red),
        3 => Some(EventType::Yellow),
        4 => Some(EventType::Blue),
        5 => Some(EventType::Orange),
        6 => Some(EventType::ForceHopo),
        7 => Some(EventType::ForceStrum),
        _ => None,
    }
}

fn get_drums_note_type(note: i32, difficulty: Difficulty) -> Option<EventType> {
    let start = match difficulty {
        Difficulty::Easy => 60,
        Difficulty::Medium => 72,
        Difficulty::Hard => 84,
        Difficulty::Expert => 96,
    };
    match note - start {
        -1 => Some(EventType::Kick2x),
        0 => Some(EventType::Kick),
        1 => Some(EventType::RedDrum),
        2 => Some(EventType::YellowDrum),
        3 => Some(EventType::BlueDrum),
        4 => Some(EventType::FiveOrangeFourGreenDrum),
        5 => Some(EventType::FiveGreenDrum),
        _ => None,
    }
}

/// Distributes instrument-wide events (and enableChartDynamics) to each charted difficulty, then sorts.
fn distribute_instrument_events(mut ends: [Vec<TrackEventEnd>; 5]) -> PerDifficulty<TrackEventEnd> {
    let all = std::mem::take(&mut ends[ALL]);
    for instrument_event in &all {
        for difficulty in Difficulty::ALL {
            let bucket = &mut ends[difficulty_index(difficulty)];
            if bucket.is_empty() {
                continue; // Skip adding modifiers to uncharted difficulties
            }
            bucket.push(*instrument_event);
        }
    }

    let [expert, hard, medium, easy, _] = ends;
    let mut result = [expert, hard, medium, easy];
    for bucket in &mut result {
        // `_.orderBy(events, ['tick', 'type'], ['asc', 'desc'])` (stable)
        bucket.sort_by(|a, b| {
            a.tick
                .partial_cmp(&b.tick)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.event_type.cmp(&a.event_type))
        });
    }
    result
}

/// Connects together start and end events to determine event lengths.
fn get_track_events(ends: PerDifficulty<TrackEventEnd>) -> PerDifficulty<MidiTrackEvent> {
    let mut result: PerDifficulty<MidiTrackEvent> = Default::default();

    for (bucket, difficulty_ends) in ends.iter().enumerate() {
        let track_events = &mut result[bucket];
        // Indices (into `track_events`) of partial events, by type
        let mut partial_track_events: HashMap<EventType, Vec<usize>> = HashMap::new();

        for end in difficulty_ends {
            let partials = partial_track_events.entry(end.event_type).or_default();
            if end.is_start {
                partials.push(track_events.len());
                track_events.push(MidiTrackEvent {
                    tick: end.tick,
                    length: -1.0, // Represents that this is a partial track event (an end event has not been found for this yet)
                    event_type: end.event_type,
                    velocity: end.velocity,
                    channel: end.channel,
                });
            } else if !partials.is_empty() {
                // Find the most recent partial event on the same channel
                let found = partials
                    .iter()
                    .rposition(|index| track_events[*index].channel == end.channel);
                if let Some(position) = found {
                    let index = partials.remove(position);
                    let event = &mut track_events[index];
                    event.length = end.tick - event.tick;
                }
            }
        }

        track_events.retain(|event| event.length != -1.0); // Remove all remaining partial events
    }

    result
}

fn get_drum_ghost_note_type(note: EventType) -> Option<EventType> {
    match note {
        EventType::RedDrum => Some(EventType::RedGhost),
        EventType::YellowDrum => Some(EventType::YellowGhost),
        EventType::BlueDrum => Some(EventType::BlueGhost),
        EventType::FiveOrangeFourGreenDrum => Some(EventType::FiveOrangeFourGreenGhost),
        EventType::FiveGreenDrum => Some(EventType::FiveGreenGhost),
        EventType::Kick | EventType::Kick2x => Some(EventType::KickGhost),
        _ => None,
    }
}

fn get_drum_accent_note_type(note: EventType) -> Option<EventType> {
    match note {
        EventType::RedDrum => Some(EventType::RedAccent),
        EventType::YellowDrum => Some(EventType::YellowAccent),
        EventType::BlueDrum => Some(EventType::BlueAccent),
        EventType::FiveOrangeFourGreenDrum => Some(EventType::FiveOrangeFourGreenAccent),
        EventType::FiveGreenDrum => Some(EventType::FiveGreenAccent),
        EventType::Kick | EventType::Kick2x => Some(EventType::KickAccent),
        _ => None,
    }
}

/// Splits modifier sustains into zero-length modifier events on each unique note tick under them,
/// to mimic how .chart stores modifier events. (Note: The ending tick of the modifier phrase is excluded)
fn split_midi_modifier_sustains(
    events: PerDifficulty<MidiTrackEvent>,
    instrument_type: InstrumentType,
) -> PerDifficulty<MidiTrackEvent> {
    use EventType as T;
    // Shared across difficulties, like the JS
    let mut enable_chart_dynamics = false;
    let modifier_sustains: &[EventType] = if instrument_type == InstrumentType::Drums {
        &[
            T::ForceFlam,
            T::YellowTomMarker,
            T::BlueTomMarker,
            T::GreenTomMarker,
        ]
    } else {
        &[T::ForceOpen, T::ForceTap, T::ForceStrum, T::ForceHopo]
    };
    let modifiable_notes: &[EventType] = match instrument_type {
        InstrumentType::FiveFret => &[T::Open, T::Green, T::Red, T::Yellow, T::Blue, T::Orange],
        InstrumentType::SixFret => &[
            T::Open,
            T::Black3,
            T::Black2,
            T::Black1,
            T::White3,
            T::White2,
            T::White1,
        ],
        InstrumentType::Drums => &[
            T::Kick,
            T::Kick2x,
            T::RedDrum,
            T::YellowDrum,
            T::BlueDrum,
            T::FiveOrangeFourGreenDrum,
            T::FiveGreenDrum,
        ],
    };

    let mut new_events: PerDifficulty<MidiTrackEvent> = Default::default();

    for (bucket, difficulty_events) in events.iter().enumerate() {
        let mut has_notes = false;
        let mut active_modifiers: Vec<MidiTrackEvent> = Vec::new();
        // The tick of the last zero-length modifier of each type added to `new_events`
        let mut latest_inserted_modifiers: HashMap<EventType, f64> = HashMap::new();
        let output = &mut new_events[bucket];

        for event in difficulty_events {
            if event.event_type == T::EnableChartDynamics {
                enable_chart_dynamics = true;
                continue;
            }

            active_modifiers.retain(|m| {
                !(if m.length == 0.0 {
                    m.tick + m.length < event.tick
                } else {
                    m.tick + m.length <= event.tick
                })
            });

            if modifier_sustains.contains(&event.event_type) {
                active_modifiers.push(*event);
                continue; // Don't add modifier sustain to final result
            }

            if modifiable_notes.contains(&event.event_type) {
                has_notes = true;
                // Add all currently active modifiers to event, if those modifiers haven't been added here already
                for active_modifier in &active_modifiers {
                    let latest = latest_inserted_modifiers.get(&active_modifier.event_type);
                    if latest.is_none_or(|latest_tick| *latest_tick < event.tick) {
                        latest_inserted_modifiers.insert(active_modifier.event_type, event.tick);
                        output.push(MidiTrackEvent {
                            tick: event.tick,
                            length: 0.0,
                            event_type: active_modifier.event_type,
                            velocity: active_modifier.velocity,
                            channel: active_modifier.channel,
                        });
                    }
                }

                if enable_chart_dynamics
                    && instrument_type == InstrumentType::Drums
                    && matches!(event.velocity, Some(1 | 127))
                {
                    let dynamic_type = if event.velocity == Some(1) {
                        get_drum_ghost_note_type(event.event_type)
                    } else {
                        get_drum_accent_note_type(event.event_type)
                    };
                    if let Some(dynamic_type) = dynamic_type {
                        output.push(MidiTrackEvent {
                            tick: event.tick,
                            length: 0.0,
                            velocity: Some(127),
                            channel: event.channel,
                            event_type: dynamic_type,
                        });
                    }
                }
            }

            output.push(*event);
        }

        // Ensure that modifiers and other events are not copied into uncharted difficulties
        if !has_notes {
            output.clear();
        }
    }

    new_events
}

fn fix_legacy_gh_star_power(
    events: &mut PerDifficulty<MidiTrackEvent>,
    instrument_type: InstrumentType,
    ini_chart_modifiers: &IniChartModifiers,
) {
    if (instrument_type == InstrumentType::FiveFret || instrument_type == InstrumentType::SixFret)
        && ini_chart_modifiers.multiplier_note != 116.0
    {
        for difficulty_events in events.iter_mut() {
            let star_power_count = difficulty_events
                .iter()
                .filter(|e| e.event_type == EventType::StarPower)
                .count();
            let solo_section_count = difficulty_events
                .iter()
                .filter(|e| e.event_type == EventType::SoloSection)
                .count();

            if ini_chart_modifiers.multiplier_note == 103.0
                || (star_power_count == 0 && solo_section_count > 1)
            {
                for event in difficulty_events.iter_mut() {
                    event.event_type = match event.event_type {
                        EventType::SoloSection => EventType::StarPower, // GH1 and GH2 star power
                        EventType::StarPower => EventType::RejectedStarPower, // These should not exist; later this is used to generate issues
                        other => other,
                    };
                }
            }
        }
    }
}

fn fix_flex_lane_lds(events: &mut PerDifficulty<MidiTrackEvent>) {
    let limits = [
        (Difficulty::Easy, 30),
        (Difficulty::Medium, 40),
        (Difficulty::Hard, 50),
    ];
    for (difficulty, max_velocity) in limits {
        events[difficulty_index(difficulty)].retain(|e| {
            let is_flex_lane = e.event_type == EventType::FlexLaneSingle
                || e.event_type == EventType::FlexLaneDouble;
            // `undefined < 21` and `undefined > max` are both false
            let out_of_range = e.velocity.is_some_and(|v| v < 21 || v > max_velocity);
            !(is_flex_lane && out_of_range)
        });
    }
}
