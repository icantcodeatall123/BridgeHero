//! Lyrics in `notes.mid` (port of `injectLyricsIntoMidi`, `buildMidiLyricsTrack` and `encodeVariableLength`).
//!
//! Lyrics go in a `PART VOCALS` track: per word a lyric meta event and a note (C4), and per line a phrase marker
//! (note 105), as Clone Hero and YARG expect. The track is replaced if present, otherwise appended. Every other chunk
//! is copied byte for byte.
//!
//! Differences from the TS, to make sure the file is valid and the lyrics in time:
//! - the file is properly parsed (chunks, running status, meta/sysex events) instead of byte-pattern searches, so
//!   the tempo map, track names and track boundaries can't be confused by data that happens to look like them;
//! - ticks come from the whole tempo map of the first track, not only its first tempo event;
//! - the tempo track (track 0) is never replaced; duplicate `PART VOCALS` tracks are merged into one; a format 0
//!   file becomes format 1 when the track is appended (format 0 allows one track);
//! - notes never overlap: a word's note ends by the time the next word starts (the TS's minimum 16th-note length
//!   could run into the next word), words never share a tick, and each phrase marker covers its notes without
//!   running into the next phrase;
//! - removal deletes the `PART VOCALS` track (the TS reported success without changing the file). The track is what
//!   insertion writes, and vocal notes without lyrics aren't valid, so this undoes an insertion exactly.

use anyhow::{anyhow, bail, Result};

use super::lrc::LyricLine;
use super::tempo::{TempoMap, MAX_TICK};

pub const VOCALS_TRACK: &str = "PART VOCALS";
/// Middle C, inside the vocal range (36-84).
const VOCAL_NOTE: u8 = 60;
/// Phrase marker.
const PHRASE_NOTE: u8 = 105;
const VOCAL_CHANNEL: u8 = 0;
const VELOCITY: u8 = 100;

const META_TRACK_NAME: u8 = 0x03;
const META_LYRIC: u8 = 0x05;
const META_END_OF_TRACK: u8 = 0x2F;
const META_TEMPO: u8 = 0x51;

fn be16(b: &[u8], at: usize) -> Option<u16> {
	Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
	Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// A chunk of a Standard MIDI File: `MTrk` tracks, or any other chunk (kept as is).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chunk<'a> {
	pub id: [u8; 4],
	pub data: &'a [u8],
}

impl Chunk<'_> {
	pub fn is_track(&self) -> bool {
		&self.id == b"MTrk"
	}
}

/// A parsed Standard MIDI File borrowing the original bytes.
#[derive(Debug)]
pub struct Smf<'a> {
	pub format: u16,
	pub division: u16,
	/// The whole `MThd` body (6 bytes or more), written back with the format and track count updated.
	header: &'a [u8],
	pub chunks: Vec<Chunk<'a>>,
}

impl<'a> Smf<'a> {
	pub fn parse(bytes: &'a [u8]) -> Result<Self> {
		if bytes.get(0..4) != Some(b"MThd") {
			bail!("Invalid MIDI file");
		}
		let header_len = be32(bytes, 4).ok_or_else(|| anyhow!("Invalid MIDI file"))? as usize;
		let header = 8usize
			.checked_add(header_len)
			.and_then(|end| bytes.get(8..end))
			.filter(|h| h.len() >= 6)
			.ok_or_else(|| anyhow!("Invalid MIDI header"))?;
		let format = be16(header, 0).unwrap_or(1);
		let division = be16(header, 4).unwrap_or(0);
		let mut chunks = Vec::new();
		let mut pos = 8 + header.len();
		// Anything shorter than a chunk header at the end is junk and is dropped.
		while bytes.len().saturating_sub(pos) >= 8 {
			let id: [u8; 4] = bytes.get(pos..pos + 4).and_then(|s| s.try_into().ok()).ok_or_else(|| anyhow!("Invalid MIDI chunk"))?;
			let len = be32(bytes, pos + 4).ok_or_else(|| anyhow!("Invalid MIDI chunk"))? as usize;
			let start = pos + 8;
			let data = start.checked_add(len).and_then(|end| bytes.get(start..end)).ok_or_else(|| anyhow!("The MIDI file is truncated"))?;
			chunks.push(Chunk { id, data });
			pos = start + len;
		}
		Ok(Smf { format, division, header, chunks })
	}

	pub fn tracks(&self) -> impl Iterator<Item = &Chunk<'a>> {
		self.chunks.iter().filter(|c| c.is_track())
	}

	/// Ticks per quarter note. SMPTE time division isn't used by rhythm-game charts and isn't supported.
	pub fn ticks_per_quarter(&self) -> Result<u16> {
		if self.division & 0x8000 != 0 {
			bail!("MIDI files with SMPTE time division aren't supported");
		}
		if self.division == 0 {
			bail!("Invalid MIDI time division");
		}
		Ok(self.division)
	}

	/// The tempo map from every tempo event of the first track.
	pub fn tempo_map(&self) -> Result<TempoMap> {
		let resolution = self.ticks_per_quarter()?;
		let Some(first) = self.tracks().next() else { bail!("The MIDI file has no tracks") };
		let mut changes = Vec::new();
		for event in EventIter::new(first.data) {
			let event = event.map_err(|e| anyhow!("couldn't read the MIDI tempo track: {e}"))?;
			if let Event::Meta { kind: META_TEMPO, data: [a, b, c] } = event.event {
				changes.push((event.tick, f64::from(u32::from_be_bytes([0, *a, *b, *c]))));
			}
		}
		Ok(TempoMap::new(u32::from(resolution), changes))
	}

	/// Serializes with `chunks` in place of the original ones. The track count and (if needed) format are updated.
	fn write(&self, chunks: &[OutChunk]) -> Result<Vec<u8>> {
		let tracks = chunks.iter().filter(|c| c.id() == b"MTrk").count();
		let tracks = u16::try_from(tracks).map_err(|_| anyhow!("too many MIDI tracks"))?;
		// Format 0 holds exactly one track.
		let format = if self.format == 0 && tracks > 1 { 1 } else { self.format };
		let mut out = Vec::with_capacity(14 + chunks.iter().map(|c| 8 + c.data().len()).sum::<usize>());
		out.extend_from_slice(b"MThd");
		out.extend_from_slice(&u32::try_from(self.header.len()).map_err(|_| anyhow!("invalid MIDI header"))?.to_be_bytes());
		out.extend_from_slice(&format.to_be_bytes());
		out.extend_from_slice(&tracks.to_be_bytes());
		out.extend_from_slice(self.header.get(4..).unwrap_or_default());
		for chunk in chunks {
			out.extend_from_slice(chunk.id());
			out.extend_from_slice(&u32::try_from(chunk.data().len()).map_err(|_| anyhow!("MIDI track too long"))?.to_be_bytes());
			out.extend_from_slice(chunk.data());
		}
		Ok(out)
	}

	/// Indices (into `chunks`) of the `PART VOCALS` tracks, never the first track (the tempo track).
	fn vocals_chunks(&self) -> Vec<usize> {
		let first_track = self.chunks.iter().position(Chunk::is_track);
		self.chunks
			.iter()
			.enumerate()
			.filter(|(i, c)| c.is_track() && Some(*i) != first_track && track_name(c.data).is_some_and(|n| n.trim() == VOCALS_TRACK))
			.map(|(i, _)| i)
			.collect()
	}
}

enum OutChunk<'a> {
	Original(Chunk<'a>),
	NewTrack(Vec<u8>),
}

impl OutChunk<'_> {
	fn id(&self) -> &[u8; 4] {
		match self {
			OutChunk::Original(c) => &c.id,
			OutChunk::NewTrack(_) => b"MTrk",
		}
	}
	fn data(&self) -> &[u8] {
		match self {
			OutChunk::Original(c) => c.data,
			OutChunk::NewTrack(d) => d,
		}
	}
}

/// A track event. (Outside tests only meta events are inspected; the other fields are kept for completeness.)
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(dead_code)]
pub enum Event<'a> {
	Meta { kind: u8, data: &'a [u8] },
	SysEx { data: &'a [u8] },
	/// A channel message: status byte (with channel) and its one or two data bytes.
	Channel { status: u8, data: &'a [u8] },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimedEvent<'a> {
	/// Absolute tick.
	pub tick: u64,
	pub event: Event<'a>,
}

/// Reads a track's events. Stops after End of Track; yields one error and then stops on malformed data.
pub struct EventIter<'a> {
	data: &'a [u8],
	pos: usize,
	tick: u64,
	running_status: Option<u8>,
	done: bool,
}

impl<'a> EventIter<'a> {
	pub fn new(data: &'a [u8]) -> Self {
		EventIter { data, pos: 0, tick: 0, running_status: None, done: false }
	}

	fn byte(&mut self) -> Result<u8> {
		let b = *self.data.get(self.pos).ok_or_else(|| anyhow!("unexpected end of track"))?;
		self.pos += 1;
		Ok(b)
	}

	fn bytes(&mut self, len: usize) -> Result<&'a [u8]> {
		let slice = self.pos.checked_add(len).and_then(|end| self.data.get(self.pos..end)).ok_or_else(|| anyhow!("unexpected end of track"))?;
		self.pos += len;
		Ok(slice)
	}

	/// A variable-length quantity (at most 4 bytes).
	fn vlq(&mut self) -> Result<u32> {
		let mut value = 0u32;
		for _ in 0..4 {
			let b = self.byte()?;
			value = (value << 7) | u32::from(b & 0x7F);
			if b & 0x80 == 0 {
				return Ok(value);
			}
		}
		bail!("invalid variable-length value")
	}

	fn next_event(&mut self) -> Result<TimedEvent<'a>> {
		self.tick = self.tick.saturating_add(u64::from(self.vlq()?));
		let first = self.byte()?;
		let event = match first {
			0xFF => {
				let kind = self.byte()?;
				let len = self.vlq()? as usize;
				Event::Meta { kind, data: self.bytes(len)? }
			}
			0xF0 | 0xF7 => {
				let len = self.vlq()? as usize;
				Event::SysEx { data: self.bytes(len)? }
			}
			0x80..=0xEF => {
				self.running_status = Some(first);
				Event::Channel { status: first, data: self.bytes(channel_data_len(first))? }
			}
			0xF1..=0xFE => bail!("unexpected MIDI status byte {first:#04x}"),
			_ => {
				// Running status: `first` is the first data byte. (Meta and sysex events don't cancel it, as in the
				// lenient readers games use.)
				let status = self.running_status.ok_or_else(|| anyhow!("MIDI data byte without a status"))?;
				let start = self.pos - 1;
				self.bytes(channel_data_len(status) - 1)?;
				Event::Channel { status, data: self.data.get(start..self.pos).unwrap_or_default() }
			}
		};
		Ok(TimedEvent { tick: self.tick, event })
	}
}

fn channel_data_len(status: u8) -> usize {
	match status & 0xF0 {
		0xC0 | 0xD0 => 1,
		_ => 2,
	}
}

impl<'a> Iterator for EventIter<'a> {
	type Item = Result<TimedEvent<'a>>;

	fn next(&mut self) -> Option<Self::Item> {
		if self.done || self.pos >= self.data.len() {
			return None;
		}
		let result = self.next_event();
		match &result {
			Ok(TimedEvent { event: Event::Meta { kind: META_END_OF_TRACK, .. }, .. }) | Err(_) => self.done = true,
			Ok(_) => {}
		}
		Some(result)
	}
}

/// The track's name: its first track-name event. None if it has none or is unreadable before one.
pub fn track_name(data: &[u8]) -> Option<String> {
	EventIter::new(data).map_while(Result::ok).find_map(|e| match e.event {
		Event::Meta { kind: META_TRACK_NAME, data } => Some(String::from_utf8_lossy(data).into_owned()),
		_ => None,
	})
}

/// Port of `encodeVariableLength`. Values are clamped to the 4-byte maximum.
fn write_vlq(out: &mut Vec<u8>, value: u64) {
	let mut value = value.min(MAX_TICK);
	let mut bytes = vec![(value & 0x7F) as u8];
	value >>= 7;
	while value > 0 {
		bytes.push(((value & 0x7F) as u8) | 0x80);
		value >>= 7;
	}
	out.extend(bytes.iter().rev());
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Order {
	/// Note-offs first, so a note ending where the next begins never looks like an overlap.
	Off,
	PhraseOn,
	Lyric,
	NoteOn,
}

/// Port of `buildMidiLyricsTrack`: the event data of a `PART VOCALS` track (without the chunk header).
///
/// Each line is a phrase. Its words are spread evenly over 80% of the time to the next line (3 s for the last),
/// each note lasting 90% of the spacing and at least a 16th note, and the phrase marker ends at 95% of that time.
pub fn build_vocals_track(lyrics: &[LyricLine], ticks_per_quarter: u16, tempo: &TempoMap) -> Vec<u8> {
	struct Word<'t> {
		tick: u64,
		end: u64,
		text: &'t str,
		phrase: usize,
	}
	let min_ticks = (u64::from(ticks_per_quarter) + 2) / 4; // Math.round(division / 4)
	let mut words: Vec<Word> = Vec::new();
	let mut phrase_ends: Vec<u64> = Vec::new();
	for (i, line) in lyrics.iter().enumerate() {
		let start_ms = line.time;
		let end_ms = lyrics.get(i + 1).map_or(start_ms + 3000.0, |next| next.time);
		let duration_ms = end_ms - start_ms;
		let line_words: Vec<&str> = line.text.split_whitespace().collect();
		if line_words.is_empty() {
			continue;
		}
		let word_ms = duration_ms * 0.8 / line_words.len() as f64;
		let phrase = phrase_ends.len();
		phrase_ends.push(tempo.ms_to_tick(start_ms + duration_ms * 0.95));
		for (j, text) in line_words.into_iter().enumerate() {
			let word_start = start_ms + j as f64 * word_ms;
			let tick = tempo.ms_to_tick(word_start);
			let end = tempo.ms_to_tick(word_start + word_ms * 0.9).max(tick + min_ticks);
			words.push(Word { tick, end, text, phrase });
		}
	}
	// Already in order (lines are sorted); stable like the TS's sort.
	words.sort_by_key(|w| w.tick);

	// Words never share a tick, and a note ends by the time the next one starts.
	let mut prev: Option<u64> = None;
	for w in &mut words {
		if let Some(p) = prev.filter(|p| w.tick <= *p) {
			w.tick = p + 1;
		}
		prev = Some(w.tick);
	}
	let starts: Vec<u64> = words.iter().map(|w| w.tick).collect();
	for (i, w) in words.iter_mut().enumerate() {
		w.end = w.end.max(w.tick + 1);
		if let Some(next) = starts.get(i + 1) {
			w.end = w.end.min(*next);
		}
	}

	let mut events: Vec<(u64, Order, Vec<u8>)> = Vec::new();
	let note = |on: bool, key: u8| -> Vec<u8> { if on { vec![0x90 | VOCAL_CHANNEL, key, VELOCITY] } else { vec![0x80 | VOCAL_CHANNEL, key, 0] } };
	for (i, w) in words.iter().enumerate() {
		let first_in_phrase = i == 0 || words[i - 1].phrase != w.phrase;
		if first_in_phrase {
			// The marker covers the phrase's notes and stops where the next phrase starts.
			let last_end = words.iter().skip(i).take_while(|o| o.phrase == w.phrase).map(|o| o.end).max().unwrap_or(w.end);
			let next_phrase = words.iter().skip(i).find(|o| o.phrase != w.phrase).map(|o| o.tick);
			let mut end = phrase_ends.get(w.phrase).copied().unwrap_or(last_end).max(last_end);
			if let Some(next) = next_phrase {
				end = end.min(next);
			}
			events.push((w.tick, Order::PhraseOn, note(true, PHRASE_NOTE)));
			events.push((end, Order::Off, note(false, PHRASE_NOTE)));
		}
		let mut lyric = vec![0xFF, META_LYRIC];
		write_vlq(&mut lyric, w.text.len() as u64);
		lyric.extend_from_slice(w.text.as_bytes());
		events.push((w.tick, Order::Lyric, lyric));
		events.push((w.tick, Order::NoteOn, note(true, VOCAL_NOTE)));
		events.push((w.end, Order::Off, note(false, VOCAL_NOTE)));
	}
	events.sort_by_key(|(tick, order, _)| (*tick, *order));

	let mut out = Vec::new();
	out.push(0x00);
	out.extend_from_slice(&[0xFF, META_TRACK_NAME]);
	write_vlq(&mut out, VOCALS_TRACK.len() as u64);
	out.extend_from_slice(VOCALS_TRACK.as_bytes());
	let mut last_tick = 0;
	for (tick, _, data) in events {
		write_vlq(&mut out, tick.saturating_sub(last_tick));
		last_tick = tick;
		out.extend_from_slice(&data);
	}
	out.extend_from_slice(&[0x00, 0xFF, META_END_OF_TRACK, 0x00]);
	out
}

/// Writes `lyrics` as the file's `PART VOCALS` track (replacing it, or appending one).
pub fn inject_lyrics(bytes: &[u8], lyrics: &[LyricLine]) -> Result<Vec<u8>> {
	let smf = Smf::parse(bytes)?;
	let tempo = smf.tempo_map()?;
	let track = build_vocals_track(lyrics, smf.ticks_per_quarter()?, &tempo);
	let vocals = smf.vocals_chunks();
	let mut track = Some(track);
	let mut out: Vec<OutChunk> = Vec::with_capacity(smf.chunks.len() + 1);
	for (i, chunk) in smf.chunks.iter().enumerate() {
		if vocals.contains(&i) {
			// The first PART VOCALS track is replaced; any duplicates are dropped.
			if let Some(t) = track.take() {
				out.push(OutChunk::NewTrack(t));
			}
		} else {
			out.push(OutChunk::Original(*chunk));
		}
	}
	if let Some(t) = track {
		out.push(OutChunk::NewTrack(t));
	}
	smf.write(&out)
}

/// Removes the `PART VOCALS` track(s). `None` when there is none (nothing to change).
pub fn remove_lyrics(bytes: &[u8]) -> Result<Option<Vec<u8>>> {
	let smf = Smf::parse(bytes)?;
	let vocals = smf.vocals_chunks();
	if vocals.is_empty() {
		return Ok(None);
	}
	let out: Vec<OutChunk> = smf.chunks.iter().enumerate().filter(|(i, _)| !vocals.contains(i)).map(|(_, c)| OutChunk::Original(*c)).collect();
	smf.write(&out).map(Some)
}

/// Lyric text of a track: lyric events, and text events that aren't `[bracketed]` (like the scan-chart reader).
#[cfg(test)]
pub fn lyrics_of(data: &[u8]) -> Vec<(u64, String)> {
	EventIter::new(data)
		.map_while(Result::ok)
		.filter_map(|e| match e.event {
			Event::Meta { kind: META_LYRIC, data } => Some((e.tick, String::from_utf8_lossy(data).into_owned())),
			Event::Meta { kind: 0x01, data } if !data.starts_with(b"[") => Some((e.tick, String::from_utf8_lossy(data).into_owned())),
			_ => None,
		})
		.collect()
}

#[cfg(test)]
mod tests {
	use super::*;

	fn line(time: f64, text: &str) -> LyricLine {
		LyricLine { time, text: text.into() }
	}

	fn chunk(id: &[u8; 4], data: &[u8]) -> Vec<u8> {
		let mut out = id.to_vec();
		out.extend_from_slice(&(data.len() as u32).to_be_bytes());
		out.extend_from_slice(data);
		out
	}

	fn named(name: &str, body: &[u8]) -> Vec<u8> {
		let mut data = vec![0x00, 0xFF, 0x03, name.len() as u8];
		data.extend_from_slice(name.as_bytes());
		data.extend_from_slice(body);
		data.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);
		data
	}

	/// A format 1 chart: tempo track (120 BPM, then 60 BPM at tick 1920 = 2000 ms) and a guitar track using running
	/// status, at 480 ticks per quarter.
	fn sample(extra_tracks: &[Vec<u8>]) -> Vec<u8> {
		let tempo = named(
			"Song",
			&[
				0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20, // 500000 us/quarter
				0x8F, 0x00, 0xFF, 0x51, 0x03, 0x0F, 0x42, 0x40, // delta 1920: 1000000 us/quarter
			],
		);
		let guitar = named(
			"PART GUITAR",
			&[
				0x00, 0x90, 0x60, 0x64, // note on 96
				0x83, 0x60, 0x60, 0x00, // running status: delta 480, note 96 velocity 0
				0x00, 0xFF, 0x01, 0x05, b'[', b'm', b'i', b'x', b']', // a text event in between
				0x00, 0x61, 0x64, // running status continues after a meta event
				0x10, 0x61, 0x00,
			],
		);
		let mut header = vec![0x00, 0x01, 0x00, 0x00, 0x01, 0xE0];
		header[2..4].copy_from_slice(&(2 + extra_tracks.len() as u16).to_be_bytes());
		let mut out = chunk(b"MThd", &header);
		out.extend(chunk(b"MTrk", &tempo));
		out.extend(chunk(b"MTrk", &guitar));
		for t in extra_tracks {
			out.extend(chunk(b"MTrk", t));
		}
		out
	}

	fn notes(data: &[u8]) -> Vec<(u64, u64, u8)> {
		// (on tick, off tick, key), checking that no key is switched on twice before it's switched off.
		let mut open: Vec<(u8, u64)> = Vec::new();
		let mut out = Vec::new();
		for e in EventIter::new(data) {
			let e = e.unwrap();
			if let Event::Channel { status, data } = e.event {
				let key = data[0];
				let on = status & 0xF0 == 0x90 && data[1] > 0;
				if on {
					assert!(!open.iter().any(|(k, _)| *k == key), "overlapping notes on key {key} at {}", e.tick);
					open.push((key, e.tick));
				} else {
					let i = open.iter().position(|(k, _)| *k == key).expect("note off without note on");
					let (_, start) = open.remove(i);
					assert!(e.tick > start, "zero-length note at {start}");
					out.push((start, e.tick, key));
				}
			}
		}
		assert!(open.is_empty(), "notes left on");
		out.sort();
		out
	}

	#[test]
	fn parses_chunks_running_status_and_tempo() {
		let bytes = sample(&[]);
		let smf = Smf::parse(&bytes).unwrap();
		assert_eq!((smf.format, smf.ticks_per_quarter().unwrap(), smf.tracks().count()), (1, 480, 2));
		let guitar = smf.tracks().nth(1).unwrap();
		assert_eq!(track_name(guitar.data).as_deref(), Some("PART GUITAR"));
		assert_eq!(notes(guitar.data), vec![(0, 480, 0x60), (480, 496, 0x61)]);
		let tempo = smf.tempo_map().unwrap();
		assert_eq!(tempo.ms_to_tick(2000.0), 1920);
		assert_eq!(tempo.ms_to_tick(3000.0), 2400);
	}

	#[test]
	fn vlq_encoding() {
		for (value, expected) in [(0u64, vec![0x00]), (0x7F, vec![0x7F]), (0x80, vec![0x81, 0x00]), (0x3FFF, vec![0xFF, 0x7F]), (0x0FFF_FFFF, vec![0xFF, 0xFF, 0xFF, 0x7F])] {
			let mut out = Vec::new();
			write_vlq(&mut out, value);
			assert_eq!(out, expected);
			let mut it = EventIter::new(&out);
			assert_eq!(it.vlq().unwrap() as u64, value);
		}
		let mut out = Vec::new();
		write_vlq(&mut out, u64::MAX);
		assert_eq!(out, vec![0xFF, 0xFF, 0xFF, 0x7F], "clamped");
	}

	#[test]
	fn insert_replace_and_remove_round_trip() {
		let original = sample(&[]);
		let lyrics = [line(1000.0, "Hello big world"), line(2500.0, "Again"), line(2500.0, "Same time")];
		let written = inject_lyrics(&original, &lyrics).unwrap();

		let smf = Smf::parse(&written).unwrap();
		assert_eq!(smf.format, 1);
		let tracks: Vec<_> = smf.tracks().collect();
		assert_eq!(tracks.len(), 3);
		assert_eq!(be16(&written, 10), Some(3), "header track count");
		let orig = Smf::parse(&original).unwrap();
		assert_eq!(tracks[0].data, orig.chunks[0].data, "tempo track untouched");
		assert_eq!(tracks[1].data, orig.chunks[1].data, "guitar track untouched");
		let vocals = tracks[2].data;
		assert_eq!(track_name(vocals).as_deref(), Some(VOCALS_TRACK));

		// 1000 ms = tick 960. The line runs to 2500 ms: words every 400 ms (0.8 * 1500 / 3).
		// "Again" (2500 ms) is past the tempo change at 2000 ms: 1920 + 0.5 s * 480 = 2160.
		// "Same time" has the same timestamp as "Again", so it starts one tick later.
		let lyric_events = lyrics_of(vocals);
		assert_eq!(
			lyric_events,
			vec![(960, "Hello".into()), (1344, "big".into()), (1728, "world".into()), (2160, "Again".into()), (2161, "Same".into()), (2736, "time".into())]
		);
		let all = notes(vocals);
		let phrases: Vec<_> = all.iter().filter(|n| n.2 == PHRASE_NOTE).copied().collect();
		let words: Vec<_> = all.iter().filter(|n| n.2 == VOCAL_NOTE).copied().collect();
		assert_eq!(words.len(), 6);
		assert_eq!(phrases.len(), 3);
		// Every word note starts with its lyric and ends by the next word.
		for (w, (tick, _)) in words.iter().zip(&lyric_events) {
			assert_eq!(w.0, *tick);
		}
		for pair in words.windows(2) {
			assert!(pair[0].1 <= pair[1].0);
		}
		// Phrase markers: line 1 ends at 95% of 1000..2500 ms = 2425 ms -> 1920 + 0.425 * 480 = 2124.
		assert_eq!(phrases[0], (960, 2124, PHRASE_NOTE));
		assert_eq!(phrases[1], (2160, 2161, PHRASE_NOTE), "cut where the next phrase starts");
		assert!(phrases[2].0 == 2161 && phrases[2].1 >= words[5].1);

		// Writing again replaces the track instead of adding one.
		let again = inject_lyrics(&written, &[line(0.0, "x")]).unwrap();
		let smf = Smf::parse(&again).unwrap();
		assert_eq!(smf.tracks().count(), 3);
		assert_eq!(lyrics_of(smf.tracks().nth(2).unwrap().data), vec![(0, "x".into())]);

		// Removing gives back the original file exactly.
		assert_eq!(remove_lyrics(&written).unwrap().unwrap(), original);
		assert_eq!(remove_lyrics(&original).unwrap(), None);
	}

	#[test]
	fn dense_words_never_overlap_and_short_words_get_min_length() {
		let tempo = TempoMap::new(480, []); // 120 BPM: 0.96 ticks per ms
		// Eight words in 100 ms: with the 16th-note minimum (120 ticks) the TS's notes overlapped.
		let lyrics = [line(1000.0, "a b c d e f g h"), line(1100.0, "next")];
		let all = notes(&build_vocals_track(&lyrics, 480, &tempo));
		let words: Vec<_> = all.iter().filter(|n| n.2 == VOCAL_NOTE).collect();
		assert_eq!(words.len(), 9);
		for pair in words.windows(2) {
			assert!(pair[0].1 <= pair[1].0, "{pair:?}");
		}
		// The last line lasts 3 s: its note is 90% of 80% of it (2160 ms, 1100..3260 ms = ticks 1056..3130).
		assert_eq!((words[8].0, words[8].1), (1056, 3130));
		// A word whose 90% spacing (108 ms = 104 ticks) is under a 16th note gets 120 ticks when there's room.
		let all = notes(&build_vocals_track(&[line(1000.0, "a"), line(1150.0, "b")], 480, &tempo));
		assert_eq!(all.iter().find(|n| n.2 == VOCAL_NOTE).map(|n| (n.0, n.1)), Some((960, 1080)));
	}

	#[test]
	fn replaces_existing_vocals_merges_duplicates_and_spares_track_zero() {
		let old_vocals = named(VOCALS_TRACK, &[0x00, 0xFF, 0x05, 0x03, b'o', b'l', b'd']);
		let original = sample(&[old_vocals.clone(), named("EVENTS", &[]), old_vocals]);
		let written = inject_lyrics(&original, &[line(0.0, "new")]).unwrap();
		let smf = Smf::parse(&written).unwrap();
		let names: Vec<_> = smf.tracks().map(|t| track_name(t.data).unwrap()).collect();
		assert_eq!(names, ["Song", "PART GUITAR", VOCALS_TRACK, "EVENTS"]);
		assert_eq!(lyrics_of(smf.tracks().nth(2).unwrap().data), vec![(0, "new".into())]);

		// A tempo track that happens to be called PART VOCALS is never replaced.
		let mut tricky = chunk(b"MThd", &[0, 1, 0, 1, 0x01, 0xE0]);
		tricky.extend(chunk(b"MTrk", &named(VOCALS_TRACK, &[])));
		let written = inject_lyrics(&tricky, &[line(0.0, "x")]).unwrap();
		assert_eq!(Smf::parse(&written).unwrap().tracks().count(), 2);
		assert_eq!(remove_lyrics(&written).unwrap().unwrap(), tricky);
	}

	#[test]
	fn format_zero_becomes_format_one_and_other_chunks_are_kept() {
		let mut bytes = chunk(b"MThd", &[0, 0, 0, 1, 0x00, 0x60]);
		bytes.extend(chunk(b"MTrk", &named("x", &[])));
		bytes.extend(chunk(b"XFIH", b"alien"));
		bytes.extend_from_slice(b"junk"); // shorter than a chunk header: dropped
		let written = inject_lyrics(&bytes, &[line(0.0, "x")]).unwrap();
		let smf = Smf::parse(&written).unwrap();
		assert_eq!((smf.format, smf.chunks.len(), smf.tracks().count()), (1, 3, 2));
		assert_eq!(smf.chunks[1], Chunk { id: *b"XFIH", data: b"alien" });
	}

	#[test]
	fn rejects_bad_files_without_panicking() {
		assert!(inject_lyrics(b"", &[line(0.0, "x")]).is_err());
		assert!(inject_lyrics(b"RIFF....", &[line(0.0, "x")]).is_err());
		let smpte = {
			let mut b = chunk(b"MThd", &[0, 1, 0, 1, 0xE7, 0x28]);
			b.extend(chunk(b"MTrk", &named("t", &[])));
			b
		};
		assert!(inject_lyrics(&smpte, &[line(0.0, "x")]).unwrap_err().to_string().contains("SMPTE"));
		// Every truncation and a sweep of single-byte corruptions of a valid file: errors, never panics.
		let valid = inject_lyrics(&sample(&[]), &[line(100.0, "some words here"), line(900.0, "more")]).unwrap();
		for len in 0..valid.len() {
			let _ = inject_lyrics(&valid[..len], &[line(0.0, "x")]);
			let _ = remove_lyrics(&valid[..len]);
		}
		for i in 0..valid.len() {
			for b in [0x00, 0x7F, 0x80, 0xF0, 0xFF] {
				let mut bad = valid.clone();
				bad[i] = b;
				let _ = inject_lyrics(&bad, &[line(0.0, "x")]);
				let _ = remove_lyrics(&bad);
			}
		}
	}
}
