//! Port of `chart/track-hasher.ts`.

use base64::Engine;
use serde::{Deserialize, Serialize};

use super::{NoteEvent, ParsedChart};
use crate::interfaces::{Difficulty, Instrument};
use crate::js;
use crate::serde_helpers::js_uint8array;

/// The result of `calculate_track_hash`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrackHash {
    /// base64url (padded) blake3 hash of `bchart`.
    pub hash: String,
    /// The full binary chart representation for this track.
    #[serde(with = "js_uint8array")]
    pub bchart: Vec<u8>,
}

/// Anything with a tick and a length that can be checked for containing notes.
pub(crate) trait TickRange {
    fn tick(&self) -> f64;
    fn length(&self) -> f64;
}

macro_rules! impl_tick_range {
    ($($t:ty),*) => {$(
        impl TickRange for $t {
            fn tick(&self) -> f64 { self.tick }
            fn length(&self) -> f64 { self.length }
        }
    )*};
}
impl_tick_range!(super::Phrase, super::FlexLane, super::DrumFreestyleSection);

/// The indices of the phrases in `phrases` that contain at least one note group. (`pruneEmptyPhrases`)
pub(crate) fn non_empty_phrase_indices<T: TickRange>(
    phrases: &[T],
    notes: &[Vec<NoteEvent>],
) -> Vec<usize> {
    let mut nonempty_phrases = Vec::new();

    let first_tick = |index: usize| {
        notes
            .get(index)
            .and_then(|group| group.first())
            .map(|note| note.tick)
    };
    let mut note_index = 0;
    for (phrase_index, phrase) in phrases.iter().enumerate() {
        while note_index < notes.len()
            && first_tick(note_index).is_some_and(|tick| tick < phrase.tick())
        {
            note_index += 1;
        }

        let length = if js::is_truthy(phrase.length()) {
            phrase.length()
        } else {
            1.0
        };
        if note_index < notes.len()
            && first_tick(note_index).is_some_and(|tick| tick < phrase.tick() + length)
        {
            nonempty_phrases.push(phrase_index);
        }
    }

    nonempty_phrases
}

/// Only include the last entry defined on each tick (`sortBy(tick).reverse().sortedUniqBy(tick).reverse()`).
fn last_per_tick<T: Copy>(items: &[T], tick: impl Fn(&T) -> f64) -> Vec<T> {
    let mut sorted: Vec<T> = items.to_vec();
    sorted.sort_by(|a, b| {
        tick(a)
            .partial_cmp(&tick(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    sorted.reverse();
    // `sortedUniqBy` keeps the first of each run of equal (SameValueZero) values
    let mut unique: Vec<T> = Vec::with_capacity(sorted.len());
    for item in sorted {
        let duplicate = unique.last().is_some_and(|last| {
            let (a, b) = (tick(last), tick(&item));
            a == b || (a.is_nan() && b.is_nan())
        });
        if !duplicate {
            unique.push(item);
        }
    }
    unique.reverse();
    unique
}

/// Calculates the hash of a track. This is specifically designed to change if and only if the chart
/// changes in a way that impacts scoring or difficulty.
///
/// Returns `Err` with the message the JS throws (e.g. if the track doesn't exist).
pub fn calculate_track_hash(
    parsed_chart: &ParsedChart,
    instrument: Instrument,
    difficulty: Difficulty,
) -> Result<TrackHash, String> {
    let track_data = parsed_chart
        .track_data
        .iter()
        .find(|t| t.instrument == instrument && t.difficulty == difficulty)
        .ok_or_else(|| {
            "Track with specified instrument or difficulty was not found.".to_string()
        })?;

    let tempo_data = last_per_tick(&parsed_chart.tempos, |t| t.tick);
    let time_signature_data = last_per_tick(&parsed_chart.time_signatures, |t| t.tick);

    let star_power_data = non_empty_phrase_indices(
        &track_data.star_power_sections,
        &track_data.note_event_groups,
    );
    let solo_section_data =
        non_empty_phrase_indices(&track_data.solo_sections, &track_data.note_event_groups);
    let flex_lanes_data =
        non_empty_phrase_indices(&track_data.flex_lanes, &track_data.note_event_groups);
    let drum_freestyle_section_data = &track_data.drum_freestyle_sections;
    let notes_data: Vec<&NoteEvent> = track_data.note_event_groups.iter().flatten().collect();

    let header_size = 4 + 4 + 4;
    let tempo_size = 4 + (8 + 8) * tempo_data.len();
    let time_signature_size = 4 + (8 + 4 + 4) * time_signature_data.len();
    let star_power_size = 4 + (8 + 8) * star_power_data.len();
    let solo_section_size = 4 + (8 + 8) * solo_section_data.len();
    let flex_lanes_size = 4 + (8 + 8 + 1) * flex_lanes_data.len();
    let drum_freestyle_section_size = 4 + (8 + 8 + 1) * drum_freestyle_section_data.len();
    let notes_size = 4 + (8 + 8 + 4 + 4) * notes_data.len();
    let total_size = header_size
        + tempo_size
        + time_signature_size
        + star_power_size
        + solo_section_size
        + flex_lanes_size
        + drum_freestyle_section_size
        + notes_size;

    let mut buffer: Vec<u8> = Vec::with_capacity(total_size);
    let u32_le = |buffer: &mut Vec<u8>, value: f64| {
        buffer.extend_from_slice(&js::to_uint32(value).to_le_bytes())
    };
    let i32_le = |buffer: &mut Vec<u8>, value: f64| {
        buffer.extend_from_slice(&js::to_int32(value).to_le_bytes())
    };
    let i64_le = |buffer: &mut Vec<u8>, value: f64| -> Result<(), String> {
        buffer.extend_from_slice(&js::to_bigint64(value)?.to_le_bytes());
        Ok(())
    };
    let count = |n: usize| n as f64;

    buffer.extend_from_slice(&0x4348_4e46u32.to_be_bytes()); // Big endian for format header, little endian for everything else
    buffer.extend_from_slice(&20_240_320u32.to_le_bytes());
    u32_le(&mut buffer, parsed_chart.resolution);
    u32_le(&mut buffer, count(tempo_data.len()));
    for tempo in &tempo_data {
        i64_le(&mut buffer, tempo.tick)?;
        buffer.extend_from_slice(&tempo.beats_per_minute.to_le_bytes());
    }
    u32_le(&mut buffer, count(time_signature_data.len()));
    for time_signature in &time_signature_data {
        i64_le(&mut buffer, time_signature.tick)?;
        u32_le(&mut buffer, time_signature.numerator);
        u32_le(&mut buffer, time_signature.denominator);
    }
    u32_le(&mut buffer, count(star_power_data.len()));
    for index in &star_power_data {
        let star_power = &track_data.star_power_sections[*index];
        i64_le(&mut buffer, star_power.tick)?;
        i64_le(&mut buffer, star_power.length)?;
    }
    u32_le(&mut buffer, count(solo_section_data.len()));
    for index in &solo_section_data {
        let solo_section = &track_data.solo_sections[*index];
        i64_le(&mut buffer, solo_section.tick)?;
        i64_le(&mut buffer, solo_section.length)?;
    }
    u32_le(&mut buffer, count(flex_lanes_data.len()));
    for index in &flex_lanes_data {
        let flex_lane = &track_data.flex_lanes[*index];
        i64_le(&mut buffer, flex_lane.tick)?;
        i64_le(&mut buffer, flex_lane.length)?;
        buffer.push(u8::from(flex_lane.is_double));
    }
    i32_le(&mut buffer, count(drum_freestyle_section_data.len()));
    for drum_freestyle_section in drum_freestyle_section_data {
        i64_le(&mut buffer, drum_freestyle_section.tick)?;
        i64_le(&mut buffer, drum_freestyle_section.length)?;
        buffer.push(u8::from(drum_freestyle_section.is_coda));
    }
    i32_le(&mut buffer, count(notes_data.len()));
    for note in &notes_data {
        i64_le(&mut buffer, note.tick)?;
        i64_le(&mut buffer, note.length)?;
        buffer.extend_from_slice(&u32::from(note.note_type).to_le_bytes());
        buffer.extend_from_slice(&note.flags.to_le_bytes());
    }

    Ok(TrackHash {
        hash: base64url_hash(&buffer),
        bchart: buffer,
    })
}

/// `base64url.stringify(blake3(bytes))` (rfc4648 pads by default).
pub(crate) fn base64url_hash(bytes: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE.encode(blake3::hash(bytes).as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::{ChartFormat, IniChartModifiers, parse_chart_file};

    const CHART: &str = "[Song]\n{\nResolution = 192\n}\n[SyncTrack]\n{\n0 = TS 4\n0 = B 120000\n0 = B 140000\n}\n[ExpertSingle]\n{\n0 = N 0 0\n192 = N 1 0\n192 = S 2 10\n400 = S 2 10\n}\n";

    #[test]
    fn hashes_track_with_known_layout() {
        let parsed = parse_chart_file(
            CHART.as_bytes(),
            ChartFormat::Chart,
            &IniChartModifiers::default(),
        )
        .expect("valid chart");
        let hash = calculate_track_hash(&parsed, Instrument::Guitar, Difficulty::Expert)
            .expect("track exists");
        // header + 1 tempo (last of tick 0) + 1 TS + 1 non-empty SP + 0 solos + 0 flex + 0 freestyle + 2 notes
        assert_eq!(
            hash.bchart.len(),
            12 + (4 + 16) + (4 + 16) + (4 + 16) + 4 + 4 + 4 + (4 + 2 * 24)
        );
        assert_eq!(&hash.bchart[0..4], b"CHNF");
        assert_eq!(
            f64::from_le_bytes(hash.bchart[24..32].try_into().expect("8 bytes")),
            140.0
        );
        assert_eq!(hash.hash.len(), 44);
        assert!(hash.hash.ends_with('='));
        assert_eq!(hash.hash, base64url_hash(&hash.bchart));
    }

    #[test]
    fn missing_track_is_an_error() {
        let parsed = parse_chart_file(
            CHART.as_bytes(),
            ChartFormat::Chart,
            &IniChartModifiers::default(),
        )
        .expect("valid chart");
        assert_eq!(
            calculate_track_hash(&parsed, Instrument::Drums, Difficulty::Expert)
                .err()
                .as_deref(),
            Some("Track with specified instrument or difficulty was not found.")
        );
    }
}
