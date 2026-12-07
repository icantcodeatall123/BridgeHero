//! Port of `chart/chart-parser.ts` (the .chart format).

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

use super::{
    ChartMetadata, EventType, RawChartData, RawFlexLane, RawFreestyleSection, RawPhrase, RawTempo,
    RawTimeSignature, RawTrack, TrackEvent,
};
use crate::interfaces::{Difficulty, Instrument};
use crate::js::{self, JS_DOT, JS_WS_CLASS};

const TRACK_NAME_MAP: [(&str, Instrument, Difficulty); 40] = [
    ("ExpertSingle", Instrument::Guitar, Difficulty::Expert),
    ("HardSingle", Instrument::Guitar, Difficulty::Hard),
    ("MediumSingle", Instrument::Guitar, Difficulty::Medium),
    ("EasySingle", Instrument::Guitar, Difficulty::Easy),
    (
        "ExpertDoubleGuitar",
        Instrument::GuitarCoop,
        Difficulty::Expert,
    ),
    ("HardDoubleGuitar", Instrument::GuitarCoop, Difficulty::Hard),
    (
        "MediumDoubleGuitar",
        Instrument::GuitarCoop,
        Difficulty::Medium,
    ),
    ("EasyDoubleGuitar", Instrument::GuitarCoop, Difficulty::Easy),
    ("ExpertDoubleRhythm", Instrument::Rhythm, Difficulty::Expert),
    ("HardDoubleRhythm", Instrument::Rhythm, Difficulty::Hard),
    ("MediumDoubleRhythm", Instrument::Rhythm, Difficulty::Medium),
    ("EasyDoubleRhythm", Instrument::Rhythm, Difficulty::Easy),
    ("ExpertDoubleBass", Instrument::Bass, Difficulty::Expert),
    ("HardDoubleBass", Instrument::Bass, Difficulty::Hard),
    ("MediumDoubleBass", Instrument::Bass, Difficulty::Medium),
    ("EasyDoubleBass", Instrument::Bass, Difficulty::Easy),
    ("ExpertDrums", Instrument::Drums, Difficulty::Expert),
    ("HardDrums", Instrument::Drums, Difficulty::Hard),
    ("MediumDrums", Instrument::Drums, Difficulty::Medium),
    ("EasyDrums", Instrument::Drums, Difficulty::Easy),
    ("ExpertKeyboard", Instrument::Keys, Difficulty::Expert),
    ("HardKeyboard", Instrument::Keys, Difficulty::Hard),
    ("MediumKeyboard", Instrument::Keys, Difficulty::Medium),
    ("EasyKeyboard", Instrument::Keys, Difficulty::Easy),
    ("ExpertGHLGuitar", Instrument::GuitarGhl, Difficulty::Expert),
    ("HardGHLGuitar", Instrument::GuitarGhl, Difficulty::Hard),
    ("MediumGHLGuitar", Instrument::GuitarGhl, Difficulty::Medium),
    ("EasyGHLGuitar", Instrument::GuitarGhl, Difficulty::Easy),
    (
        "ExpertGHLCoop",
        Instrument::GuitarCoopGhl,
        Difficulty::Expert,
    ),
    ("HardGHLCoop", Instrument::GuitarCoopGhl, Difficulty::Hard),
    (
        "MediumGHLCoop",
        Instrument::GuitarCoopGhl,
        Difficulty::Medium,
    ),
    ("EasyGHLCoop", Instrument::GuitarCoopGhl, Difficulty::Easy),
    ("ExpertGHLRhythm", Instrument::RhythmGhl, Difficulty::Expert),
    ("HardGHLRhythm", Instrument::RhythmGhl, Difficulty::Hard),
    ("MediumGHLRhythm", Instrument::RhythmGhl, Difficulty::Medium),
    ("EasyGHLRhythm", Instrument::RhythmGhl, Difficulty::Easy),
    ("ExpertGHLBass", Instrument::BassGhl, Difficulty::Expert),
    ("HardGHLBass", Instrument::BassGhl, Difficulty::Hard),
    ("MediumGHLBass", Instrument::BassGhl, Difficulty::Medium),
    ("EasyGHLBass", Instrument::BassGhl, Difficulty::Easy),
];

/// Also used by the .mid parser (`discoFlipDifficultyMap` / `sysExDifficultyMap`).
pub(crate) const DISCO_FLIP_DIFFICULTY_MAP: [Difficulty; 4] = [
    Difficulty::Easy,
    Difficulty::Medium,
    Difficulty::Hard,
    Difficulty::Expert,
];

fn regex(pattern: &str) -> Regex {
    // The patterns are constants; a failure here is a programming error caught by the unit tests.
    Regex::new(pattern).unwrap_or_else(|err| panic!("invalid built-in regex {pattern}: {err}"))
}

static SONG_LINE: LazyLock<Regex> =
    LazyLock::new(|| regex(&format!(r#"^({JS_DOT}+?) = "?({JS_DOT}*?)"?$"#)));
static CODA_EVENT: LazyLock<Regex> = LazyLock::new(|| {
    regex(&format!(
        r#"^([0-9]+) = E "[{JS_WS_CLASS}]*\[?coda\]?[{JS_WS_CLASS}]*"$"#
    ))
});
static TEMPO_EVENT: LazyLock<Regex> = LazyLock::new(|| regex(r"^([0-9]+) = B ([0-9]+)$"));
static TIME_SIGNATURE_EVENT: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^([0-9]+) = TS ([0-9]+)(?: ([0-9]+))?$"));
static SECTION_EVENT: LazyLock<Regex> = LazyLock::new(|| {
    regex(&format!(
        r#"^([0-9]+) = E "\[?(?:section|prc)[ _]({JS_DOT}*?)\]?"$"#
    ))
});
static END_EVENT: LazyLock<Regex> = LazyLock::new(|| regex(r#"^([0-9]+) = E "\[?end\]?"$"#));
static TRACK_EVENT: LazyLock<Regex> = LazyLock::new(|| {
    regex(&format!(
        r"^([0-9]+) = ([A-Z]+) ([A-Za-z0-9_{JS_WS_CLASS}\[\]]+?)( [0-9]+)?$"
    ))
});
/// Also used by the .mid parser.
pub(crate) static DISCO_FLIP_EVENT: LazyLock<Regex> = LazyLock::new(|| {
    regex(&format!(
        r"^[{JS_WS_CLASS}]*\[?mix[ _]([0-3])[ _]drums([0-5])(d|dnoflip|easy|easynokick|)\]?[{JS_WS_CLASS}]*$"
    ))
});

/// The sections of a .chart file (a JS object keyed by section name).
struct FileSections {
    sections: HashMap<String, Vec<String>>,
}

impl FileSections {
    fn lines(&self, name: &str) -> &[String] {
        self.sections.get(name).map_or(&[], Vec::as_slice)
    }
}

/// Parses `data` as a chart in the .chart format. (`parseNotesFromChart`)
pub(crate) fn parse_notes_from_chart(data: &[u8]) -> Result<RawChartData, String> {
    let chart_text = js::decode_text(data);

    let file_sections = get_file_sections(&chart_text)?;
    if file_sections.sections.is_empty() {
        return Err("Invalid .chart file: no sections were found.".to_string());
    }

    let mut metadata: HashMap<String, String> = HashMap::new();
    for line in file_sections.lines("Song") {
        if let Some(captures) = SONG_LINE.captures(line) {
            let key = captures.get(1).map_or("", |m| m.as_str());
            let value = captures.get(2).map_or("", |m| m.as_str());
            if key != "__proto__" {
                metadata.insert(key.to_string(), value.to_string());
            }
        }
    }
    let meta = |key: &str| metadata.get(key).map(String::as_str);

    let resolution = js::js_optional_string_to_number(meta("Resolution"));
    if !js::is_truthy(resolution) {
        return Err("Invalid .chart file: resolution not found.".to_string());
    }

    let first_coda_tick = file_sections
        .lines("Events")
        .iter()
        .find_map(|line| CODA_EVENT.captures(line).map(|c| capture_number(&c, 1)));

    let non_empty = |value: Option<&str>| value.filter(|v| !v.is_empty()).map(str::to_string);
    let offset = js::js_optional_string_to_number(meta("Offset"));
    let preview_start = js::js_optional_string_to_number(meta("PreviewStart"));
    let difficulty = js::js_optional_string_to_number(meta("Difficulty"));
    let chart_metadata = ChartMetadata {
        name: non_empty(meta("Name")),
        artist: non_empty(meta("Artist")),
        album: non_empty(meta("Album")),
        genre: non_empty(meta("Genre")),
        year: meta("Year")
            .map(|year| js::utf16_slice_from(year, 2))
            .filter(|year| !year.is_empty()), // Thank you GHTCP, very cool
        charter: non_empty(meta("Charter")),
        diff_guitar: js::is_truthy(difficulty).then_some(difficulty),
        // "Offset" and "PreviewStart" are in units of seconds
        delay: js::is_truthy(offset).then_some(offset * 1000.0),
        preview_start_time: js::is_truthy(preview_start).then_some(preview_start * 1000.0),
    };

    let has_lyrics = file_sections
        .lines("Events")
        .iter()
        .any(|line| line.contains("\"lyric "));

    let mut tempos: Vec<RawTempo> = file_sections
        .lines("SyncTrack")
        .iter()
        .filter_map(|line| TEMPO_EVENT.captures(line))
        .map(|c| RawTempo {
            tick: capture_number(&c, 1),
            beats_per_minute: capture_number(&c, 2) / 1000.0,
        })
        .collect();
    if let Some(zero_tempo) = tempos.iter().find(|tempo| tempo.beats_per_minute == 0.0) {
        return Err(format!(
            "Invalid .chart file: Tempo at tick {} was zero.",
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

    let mut time_signatures: Vec<RawTimeSignature> = file_sections
        .lines("SyncTrack")
        .iter()
        .filter_map(|line| TIME_SIGNATURE_EVENT.captures(line))
        .map(|c| RawTimeSignature {
            tick: capture_number(&c, 1),
            numerator: capture_number(&c, 2),
            denominator: match c.get(3).map(|m| m.as_str()).filter(|s| !s.is_empty()) {
                Some(exponent) => pow2(js::js_string_to_number(exponent)),
                None => 4.0,
            },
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

    let sections = file_sections
        .lines("Events")
        .iter()
        .filter_map(|line| SECTION_EVENT.captures(line))
        .map(|c| {
            (
                capture_number(&c, 1),
                c.get(2).map_or("", |m| m.as_str()).to_string(),
            )
        })
        .collect();

    let end_events = file_sections
        .lines("Events")
        .iter()
        .filter_map(|line| END_EVENT.captures(line))
        .map(|c| capture_number(&c, 1))
        .collect();

    let mut track_data = Vec::new();
    for (track_name, instrument, difficulty) in TRACK_NAME_MAP {
        let Some(lines) = file_sections.sections.get(track_name) else {
            continue;
        };
        let mut events: Vec<TrackEvent> = lines
            .iter()
            .filter_map(|line| TRACK_EVENT.captures(line))
            .filter_map(|c| {
                let type_code = c.get(2).map_or("", |m| m.as_str());
                let value = c.get(3).map_or("", |m| m.as_str());
                let event_type = get_event_type(type_code, value, instrument, difficulty)?;
                let length = js::js_optional_string_to_number(c.get(4).map(|m| m.as_str()));
                Some(TrackEvent {
                    tick: capture_number(&c, 1),
                    event_type,
                    length: if js::is_truthy(length) { length } else { 0.0 },
                })
            })
            .collect();
        // Most parsers reject charts that aren't already sorted, but it's easier to just sort it here
        events.sort_by(|a, b| {
            a.tick
                .partial_cmp(&b.tick)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        merge_solo_events(&mut events);

        let mut result = RawTrack::new(instrument, difficulty);
        for event in events {
            match event.event_type {
                EventType::StarPower => result.star_power_sections.push(RawPhrase {
                    tick: event.tick,
                    length: event.length,
                }),
                EventType::RejectedStarPower => {
                    result.rejected_star_power_sections.push(RawPhrase {
                        tick: event.tick,
                        length: event.length,
                    });
                }
                EventType::SoloSection => result.solo_sections.push(RawPhrase {
                    tick: event.tick,
                    length: event.length,
                }),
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
                _ => result.track_events.push(event),
            }
        }
        track_data.push(result);
    }

    Ok(RawChartData {
        chart_ticks_per_beat: resolution,
        metadata: chart_metadata,
        has_lyrics,
        has_vocals: false, // Vocals are unsupported in .chart
        tempos,
        time_signatures,
        sections,
        end_events,
        track_data,
    })
}

fn capture_number(captures: &regex::Captures, index: usize) -> f64 {
    js::js_optional_string_to_number(captures.get(index).map(|m| m.as_str()))
}

/// `Math.pow(2, exponent)` for a non-negative integer exponent.
fn pow2(exponent: f64) -> f64 {
    if exponent.is_nan() {
        f64::NAN
    } else if exponent > 1023.0 {
        f64::INFINITY
    } else if exponent >= 0.0 && exponent.fract() == 0.0 {
        f64::from_bits(((exponent as u64) + 1023) << 52)
    } else {
        2f64.powf(exponent)
    }
}

fn get_file_sections(chart_text: &str) -> Result<FileSections, String> {
    let mut sections: HashMap<String, Vec<String>> = HashMap::new();
    let mut skip_line = false;
    let mut read_start_index = 0usize;
    let mut reading_section = false;
    let mut this_section: Option<&str> = None;
    // Error messages report positions in UTF-16 code units, like the JS
    let mut utf16_index = 0usize;

    for (i, c) in chart_text.char_indices() {
        let index = utf16_index;
        utf16_index += c.len_utf16();

        if reading_section {
            if c == ']' {
                reading_section = false;
                this_section = Some(chart_text.get(read_start_index..i).unwrap_or(""));
            }
            if c == '\n' {
                return Err(format!(
                    "Invalid .chart file: unexpected new line when parsing section at index {index}"
                ));
            }
            continue; // Keep reading section until it ends
        }

        if c == '=' {
            skip_line = true; // Skip all user-entered values
        }
        if c == '\n' {
            skip_line = false;
        }
        if skip_line {
            continue; // Keep skipping until '\n' is found
        }

        if c == '{' {
            skip_line = true;
            read_start_index = i + 1;
        } else if c == '}' {
            let Some(section) = this_section.filter(|s| !s.is_empty()) else {
                return Err(format!(
                    "Invalid .chart file: end of section reached before a section name was found at index {index}"
                ));
            };
            // Trim each line because of Windows \r\n shenanigans
            let lines = chart_text
                .get(read_start_index..i)
                .unwrap_or("")
                .split('\n')
                .map(js::js_trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect();
            // `sections.__proto__ = [...]` would replace the object's prototype instead of adding a section
            if section != "__proto__" {
                sections.insert(section.to_string(), lines);
            }
        } else if c == '[' {
            read_start_index = i + 1;
            reading_section = true;
        }
    }

    Ok(FileSections { sections })
}

fn get_event_type(
    type_code: &str,
    value: &str,
    instrument: Instrument,
    difficulty: Difficulty,
) -> Option<EventType> {
    match type_code {
        "E" => match value {
            "solo" => Some(EventType::SoloSectionStart),
            "soloend" => Some(EventType::SoloSectionEnd),
            _ => {
                let captures = DISCO_FLIP_EVENT.captures(value)?;
                let diff_index = captures
                    .get(1)
                    .and_then(|m| m.as_str().parse::<usize>().ok())?;
                let diff = *DISCO_FLIP_DIFFICULTY_MAP.get(diff_index)?;
                let flag = captures.get(3).map_or("", |m| m.as_str());
                if matches!(flag, "" | "d" | "dnoflip") && difficulty == diff {
                    Some(match flag {
                        "" => EventType::DiscoFlipOff,
                        "d" => EventType::DiscoFlipOn,
                        _ => EventType::DiscoNoFlipOn,
                    })
                } else {
                    None
                }
            }
        },
        "S" => match value {
            "2" => Some(EventType::StarPower),
            "64" => Some(EventType::FreestyleSection),
            "65" => Some(EventType::FlexLaneSingle),
            "66" => Some(EventType::FlexLaneDouble),
            _ => None,
        },
        "N" => match instrument {
            Instrument::Drums => match value {
                "0" => Some(EventType::Kick),
                "1" => Some(EventType::RedDrum),
                "2" => Some(EventType::YellowDrum),
                "3" => Some(EventType::BlueDrum),
                "4" => Some(EventType::FiveOrangeFourGreenDrum),
                "5" => Some(EventType::FiveGreenDrum),
                "32" => Some(EventType::Kick2x),
                "34" => Some(EventType::RedAccent),
                "35" => Some(EventType::YellowAccent),
                "36" => Some(EventType::BlueAccent),
                "37" => Some(EventType::FiveOrangeFourGreenAccent),
                "38" => Some(EventType::FiveGreenAccent),
                "40" => Some(EventType::RedGhost),
                "41" => Some(EventType::YellowGhost),
                "42" => Some(EventType::BlueGhost),
                "43" => Some(EventType::FiveOrangeFourGreenGhost),
                "44" => Some(EventType::FiveGreenGhost),
                "66" => Some(EventType::YellowCymbalMarker),
                "67" => Some(EventType::BlueCymbalMarker),
                "68" => Some(EventType::GreenCymbalMarker),
                _ => None,
            },
            Instrument::GuitarGhl
            | Instrument::GuitarCoopGhl
            | Instrument::RhythmGhl
            | Instrument::BassGhl => match value {
                "0" => Some(EventType::White1),
                "1" => Some(EventType::White2),
                "2" => Some(EventType::White3),
                "3" => Some(EventType::Black1),
                "4" => Some(EventType::Black2),
                "5" => Some(EventType::ForceUnnatural),
                "6" => Some(EventType::ForceTap),
                "7" => Some(EventType::Open),
                "8" => Some(EventType::Black3),
                _ => None,
            },
            _ => match value {
                "0" => Some(EventType::Green),
                "1" => Some(EventType::Red),
                "2" => Some(EventType::Yellow),
                "3" => Some(EventType::Blue),
                "4" => Some(EventType::Orange),
                "5" => Some(EventType::ForceUnnatural),
                "6" => Some(EventType::ForceTap),
                "7" => Some(EventType::Open),
                _ => None,
            },
        },
        _ => None,
    }
}

/// Merge `solo` and `soloend` events into `EventType::SoloSection`.
///
/// Note: .chart specs say that notes in the last tick of the solo section are included, unlike most phrases.
/// This is normalized here by increasing the length by 1.
fn merge_solo_events(events: &mut Vec<TrackEvent>) {
    let mut solo_section_start_events: Vec<usize> = Vec::new();

    for i in 0..events.len() {
        match events[i].event_type {
            EventType::SoloSectionStart => solo_section_start_events.push(i),
            EventType::SoloSectionEnd => {
                if let Some(start) = solo_section_start_events.pop() {
                    let end_tick = events[i].tick;
                    let start_event = &mut events[start];
                    start_event.event_type = EventType::SoloSection;
                    start_event.length = end_tick - start_event.tick + 1.0;
                }
            }
            _ => {}
        }
    }

    events.retain(|event| {
        event.event_type != EventType::SoloSectionStart
            && event.event_type != EventType::SoloSectionEnd
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<RawChartData, String> {
        parse_notes_from_chart(text.as_bytes())
    }

    const MINIMAL: &str = "[Song]\r\n{\r\n  Name = \"Test Song\"\r\n  Year = \", 2005\"\r\n  Resolution = 192\r\n  Offset = 0.5\r\n}\r\n[SyncTrack]\r\n{\r\n  0 = TS 4\r\n  0 = B 120000\r\n  768 = TS 3 3\r\n  960 = B 0150500\r\n}\r\n[Events]\r\n{\r\n  0 = E \"section Intro\"\r\n  100 = E \"[prc_verse]\"\r\n  200 = E \"lyric hi\"\r\n  300 = E \"[end]\"\r\n  250 = E \" [coda] \"\r\n}\r\n[ExpertSingle]\r\n{\r\n  192 = N 0 0\r\n  0 = N 1 96\r\n  0 = S 2 400\r\n  10 = E solo\r\n  50 = E soloend\r\n  384 = N 5 0\r\n  384 = N 7 10\r\n  400 = A 0\r\n}\r\n[ExpertDrums]\r\n{\r\n  0 = N 66 0\r\n  0 = E mix_3_drums0d\r\n  0 = E mix_2_drums0d\r\n  300 = S 64 10\r\n}\r\n";

    #[test]
    fn parses_sections_metadata_and_sync_track() {
        let raw = parse(MINIMAL).expect("valid chart");
        assert_eq!(raw.chart_ticks_per_beat, 192.0);
        assert_eq!(raw.metadata.name.as_deref(), Some("Test Song"));
        assert_eq!(raw.metadata.year.as_deref(), Some("2005"));
        assert_eq!(raw.metadata.delay, Some(500.0));
        assert!(raw.has_lyrics);
        assert_eq!(raw.tempos.len(), 2);
        assert_eq!(raw.tempos[1].beats_per_minute, 150.5);
        assert_eq!(raw.time_signatures[1].denominator, 8.0);
        assert_eq!(
            raw.sections,
            vec![(0.0, "Intro".to_string()), (100.0, "verse".to_string())]
        );
        assert_eq!(raw.end_events, vec![300.0]);
    }

    #[test]
    fn parses_track_events() {
        let raw = parse(MINIMAL).expect("valid chart");
        let guitar = &raw.track_data[0];
        assert_eq!(
            (guitar.instrument, guitar.difficulty),
            (Instrument::Guitar, Difficulty::Expert)
        );
        assert_eq!(
            guitar.star_power_sections,
            vec![RawPhrase {
                tick: 0.0,
                length: 400.0
            }]
        );
        assert_eq!(
            guitar.solo_sections,
            vec![RawPhrase {
                tick: 10.0,
                length: 41.0
            }]
        );
        let types: Vec<(f64, EventType)> = guitar
            .track_events
            .iter()
            .map(|e| (e.tick, e.event_type))
            .collect();
        assert_eq!(
            types,
            vec![
                (0.0, EventType::Red),
                (192.0, EventType::Green),
                (384.0, EventType::ForceUnnatural),
                (384.0, EventType::Open)
            ]
        );
        let drums = &raw.track_data[1];
        let types: Vec<EventType> = drums.track_events.iter().map(|e| e.event_type).collect();
        assert_eq!(
            types,
            vec![EventType::YellowCymbalMarker, EventType::DiscoFlipOn]
        );
        assert!(drums.drum_freestyle_sections[0].is_coda);
    }

    #[test]
    fn reports_js_errors() {
        assert_eq!(
            parse("").err().as_deref(),
            Some("Invalid .chart file: no sections were found.")
        );
        assert_eq!(
            parse("[Song]\n{\n}\n").err().as_deref(),
            Some("Invalid .chart file: resolution not found.")
        );
        assert_eq!(
            parse("[So\nng]").err().as_deref(),
            Some("Invalid .chart file: unexpected new line when parsing section at index 3")
        );
        assert_eq!(
            parse("{\n}").err().as_deref(),
            Some(
                "Invalid .chart file: end of section reached before a section name was found at index 2"
            )
        );
        assert_eq!(
            parse("[Song]\n{\nResolution = 192\n}\n[SyncTrack]\n{\n0 = B 0\n}")
                .err()
                .as_deref(),
            Some("Invalid .chart file: Tempo at tick 0 was zero.")
        );
        assert_eq!(
            parse("[Song]\n{\nResolution = 192\n}\n[SyncTrack]\n{\n5 = TS 0\n}")
                .err()
                .as_deref(),
            Some("Invalid .mid file: Time signature numerator at tick 5 was zero.")
        );
    }

    #[test]
    fn song_line_regex_is_lazy_like_js() {
        let captures = SONG_LINE.captures("Name = \"a = b\"").expect("match");
        assert_eq!(&captures[1], "Name");
        assert_eq!(&captures[2], "a = b");
        let captures = SONG_LINE.captures("Artist = \"").expect("match");
        assert_eq!(&captures[2], "");
        assert!(SONG_LINE.captures("Name = a\rb").is_none());
    }

    #[test]
    fn track_line_regex_is_lazy_like_js() {
        let captures = TRACK_EVENT.captures("100 = N 0 5 3").expect("match");
        assert_eq!(&captures[3], "0 5");
        assert_eq!(&captures[4], " 3");
        let captures = TRACK_EVENT.captures("100 = E soloend").expect("match");
        assert_eq!(&captures[3], "soloend");
        assert!(captures.get(4).is_none());
    }
}
