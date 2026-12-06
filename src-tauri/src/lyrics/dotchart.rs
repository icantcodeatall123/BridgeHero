//! Lyrics in `.chart` files (port of `lyricsToChartEvents`, `injectLyricsIntoChart` and `removeLyricsFromChart`).
//!
//! Lyrics live in the `[Events]` section as `tick = E "lyric <text>"`, grouped by `phrase_start` / `phrase_end` events.
//! Differences from the TS, all to keep files valid and unchanged apart from the lyrics:
//! - ticks come from the whole `[SyncTrack]` tempo map, not just the first `B` event;
//! - the file is processed line by line (the TS regex ended the section at the first `}` anywhere, so a lyric
//!   containing `}` broke the next write), keeps its line endings and its text encoding (UTF-8, UTF-16 with a BOM,
//!   or any other single-byte encoding is preserved byte for byte outside the new lyric lines);
//! - the new events are merged into `[Events]` in tick order rather than appended after the existing ones.

use super::lrc::LyricLine;
use super::tempo::TempoMap;

/// A phrase ends when the next line is more than this far away (TS: 3000 ms).
const PHRASE_GAP_MS: f64 = 3000.0;
/// `phrase_end` is placed this long after the phrase's last lyric (TS: 500 ms).
const PHRASE_END_AFTER_MS: f64 = 500.0;
const DEFAULT_RESOLUTION: u32 = 192;

/// How the file's bytes map to text, so it can be written back in the same encoding.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Encoding {
	Utf8,
	Utf16Le,
	Utf16Be,
	/// Not valid UTF-8: each byte is held as the char U+0000..=U+00FF and written back unchanged.
	Bytes,
}

fn decode(bytes: &[u8]) -> (String, Encoding) {
	if let Ok(text) = std::str::from_utf8(bytes) {
		return (text.to_string(), Encoding::Utf8);
	}
	let utf16 = |be: bool| {
		let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|&p| if be { u16::from_be_bytes(p) } else { u16::from_le_bytes(p) }).collect();
		String::from_utf16(&units).ok()
	};
	if bytes.len().is_multiple_of(2) {
		if bytes.starts_with(&[0xFF, 0xFE])
			&& let Some(text) = utf16(false)
		{
			return (text, Encoding::Utf16Le);
		}
		if bytes.starts_with(&[0xFE, 0xFF])
			&& let Some(text) = utf16(true)
		{
			return (text, Encoding::Utf16Be);
		}
	}
	(bytes.iter().map(|&b| char::from(b)).collect(), Encoding::Bytes)
}

fn encode(text: &str, encoding: Encoding) -> Vec<u8> {
	match encoding {
		Encoding::Utf8 => text.as_bytes().to_vec(),
		Encoding::Utf16Le => text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
		Encoding::Utf16Be => text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
		// Every char is <= U+00FF: the original bytes, plus new text that `new_text` already turned into bytes.
		Encoding::Bytes => text.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).collect(),
	}
}

/// New text for a file in `encoding`: in `Bytes` mode it is stored as its UTF-8 bytes (one char per byte).
fn new_text(text: &str, encoding: Encoding) -> String {
	match encoding {
		Encoding::Bytes => text.bytes().map(char::from).collect(),
		_ => text.to_string(),
	}
}

/// A line with its ending stripped. The BOM (if any) stays on the first line, so it is written back.
fn clean(line: &str) -> &str {
	line.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// Splits on `\n`, keeping any `\r` on its line so untouched lines are written back exactly. Also returns the
/// suffix new lines need to match the file (`"\r"` for CRLF files).
fn split_lines(text: &str) -> (Vec<String>, &'static str) {
	let suffix = if text.contains("\r\n") { "\r" } else { "" };
	(text.split('\n').map(str::to_string).collect(), suffix)
}

/// A `[Name]` section: the indices of its `{` and `}` lines when present.
#[derive(Debug, Clone)]
struct Section {
	name: String,
	open: Option<usize>,
	close: Option<usize>,
}

impl Section {
	/// Indices of the body lines (between the braces).
	fn body(&self) -> std::ops::Range<usize> {
		match (self.open, self.close) {
			(Some(open), Some(close)) => open + 1..close,
			_ => 0..0,
		}
	}
}

fn sections(lines: &[String]) -> Vec<Section> {
	let mut out: Vec<Section> = Vec::new();
	let mut current: Option<Section> = None;
	for (i, line) in lines.iter().enumerate() {
		let t = clean(line);
		match current.as_mut() {
			Some(section) if section.open.is_some() => {
				if t == "}" {
					section.close = Some(i);
					out.extend(current.take());
				}
			}
			Some(section) if t == "{" => section.open = Some(i),
			_ if t.len() >= 2 && t.starts_with('[') && t.ends_with(']') => {
				out.extend(current.take());
				current = Some(Section { name: t[1..t.len() - 1].trim().to_string(), open: None, close: None });
			}
			_ => {}
		}
	}
	out.extend(current);
	out
}

/// `tick = <type> <values...>` -> (tick, type, rest).
fn parse_event(line: &str) -> Option<(u64, &str, &str)> {
	let (tick, rest) = clean(line).split_once('=')?;
	let tick = tick.trim().parse().ok()?;
	let rest = rest.trim();
	let (kind, values) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
	Some((tick, kind, values.trim()))
}

fn resolution(lines: &[String]) -> u32 {
	lines
		.iter()
		.find_map(|l| {
			let (key, value) = clean(l).split_once('=')?;
			if !key.trim().eq_ignore_ascii_case("resolution") {
				return None;
			}
			value.trim().trim_matches('"').parse::<u32>().ok().filter(|r| *r > 0)
		})
		.unwrap_or(DEFAULT_RESOLUTION)
}

/// The chart's tempo map from its `Resolution` and every `B` event of `[SyncTrack]`.
fn tempo_map(lines: &[String], all: &[Section]) -> TempoMap {
	let bpms: Vec<(u64, u64)> = all
		.iter()
		.filter(|s| s.name.eq_ignore_ascii_case("SyncTrack"))
		.flat_map(|s| s.body())
		.filter_map(|i| {
			let (tick, kind, values) = parse_event(lines.get(i)?)?;
			if kind != "B" {
				return None;
			}
			Some((tick, values.split_whitespace().next()?.parse().ok()?))
		})
		.collect();
	TempoMap::from_chart_bpm(resolution(lines), bpms)
}

/// Lines (in `[Events]`) that this feature writes and removes.
fn is_lyric_event(line: &str) -> bool {
	line.contains("\"lyric ") || line.contains("\"phrase_start\"") || line.contains("\"phrase_end\"")
}

/// Event text can't span lines.
fn single_line(text: &str) -> String {
	text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// Port of `lyricsToChartEvents`: one `lyric` event per line; a phrase runs until a gap of more than 3 s, and its
/// `phrase_end` comes 500 ms after its last lyric. Returns `(tick, line)` pairs in order.
pub fn lyric_events(lyrics: &[LyricLine], tempo: &TempoMap) -> Vec<(u64, String)> {
	let mut events = Vec::new();
	let mut phrase_start = true;
	for (i, line) in lyrics.iter().enumerate() {
		let tick = tempo.ms_to_tick(line.time);
		if phrase_start {
			events.push((tick, format!("  {tick} = E \"phrase_start\"")));
			phrase_start = false;
		}
		events.push((tick, format!("  {tick} = E \"lyric {}\"", single_line(&line.text))));
		let next = lyrics.get(i + 1);
		if next.is_none_or(|n| n.time - line.time > PHRASE_GAP_MS) {
			let end_tick = tempo.ms_to_tick(line.time + PHRASE_END_AFTER_MS).max(tick);
			events.push((end_tick, format!("  {end_tick} = E \"phrase_end\"")));
			phrase_start = true;
		}
	}
	events
}

/// Writes `lyrics` into the chart's `[Events]` section, replacing any lyrics already there. Creates the section
/// after `[SyncTrack]` (or at the end) when it's missing.
pub fn inject_lyrics(bytes: &[u8], lyrics: &[LyricLine]) -> Vec<u8> {
	let (text, encoding) = decode(bytes);
	let (mut lines, suffix) = split_lines(&text);
	let all = sections(&lines);
	let tempo = tempo_map(&lines, &all);
	let line = |l: &str| new_text(&format!("{l}{suffix}"), encoding);
	let new_events: Vec<(u64, String)> = lyric_events(lyrics, &tempo).into_iter().map(|(t, l)| (t, line(&l))).collect();

	let events_sections: Vec<&Section> = all.iter().filter(|s| s.name.eq_ignore_ascii_case("Events") && s.close.is_some()).collect();
	if !events_sections.is_empty() {
		// Rebuild every [Events] body without lyric events (the first also gets the new ones), back to front so the
		// indices of earlier sections stay valid.
		for (n, section) in events_sections.iter().enumerate().rev() {
			let body = section.body();
			let mut keyed: Vec<(u64, String)> = Vec::new();
			let mut last_tick = 0;
			for line in lines[body.clone()].iter().filter(|l| !clean(l).is_empty() && !is_lyric_event(l)) {
				// Lines without a tick (comments) stay after the line before them.
				last_tick = parse_event(line).map_or(last_tick, |(tick, _, _)| tick);
				keyed.push((last_tick, line.clone()));
			}
			if n == 0 {
				keyed.extend(new_events.iter().cloned());
				// Stable: existing events keep their order and come before new ones at the same tick.
				keyed.sort_by_key(|(tick, _)| *tick);
			}
			lines.splice(body, keyed.into_iter().map(|(_, l)| l));
		}
	} else {
		let mut block = vec![line("[Events]"), line("{")];
		block.extend(new_events.into_iter().map(|(_, l)| l));
		block.push(line("}"));
		let sync_end = all.iter().find(|s| s.name.eq_ignore_ascii_case("SyncTrack")).and_then(|s| s.close);
		match sync_end {
			Some(close) => {
				lines.splice(close + 1..close + 1, block);
			}
			None => {
				// Append, keeping a final line ending if the file had one.
				let at = if lines.last().is_some_and(|l| l.is_empty()) { lines.len() - 1 } else { lines.len() };
				lines.splice(at..at, block);
			}
		}
	}
	encode(&lines.join("\n"), encoding)
}

/// Port of `removeLyricsFromChart`: drops `lyric`, `phrase_start` and `phrase_end` events from `[Events]`.
pub fn remove_lyrics(bytes: &[u8]) -> Vec<u8> {
	let (text, encoding) = decode(bytes);
	let (lines, _) = split_lines(&text);
	let all = sections(&lines);
	let doomed: Vec<std::ops::Range<usize>> = all.iter().filter(|s| s.name.eq_ignore_ascii_case("Events")).map(Section::body).collect();
	let kept: Vec<String> = lines
		.into_iter()
		.enumerate()
		.filter(|(i, line)| !(doomed.iter().any(|r| r.contains(i)) && is_lyric_event(line)))
		.map(|(_, line)| line)
		.collect();
	encode(&kept.join("\n"), encoding)
}

#[cfg(test)]
pub fn has_lyrics(bytes: &[u8]) -> bool {
	let (text, _) = decode(bytes);
	let (lines, _) = split_lines(&text);
	sections(&lines)
		.iter()
		.filter(|s| s.name.eq_ignore_ascii_case("Events"))
		.flat_map(Section::body)
		.any(|i| lines.get(i).is_some_and(|l| l.contains("\"lyric ")))
}

#[cfg(test)]
mod tests {
	use super::*;

	const CHART: &str = "\u{feff}[Song]\r\n{\r\n  Name = \"Test\"\r\n  Resolution = 192\r\n}\r\n[SyncTrack]\r\n{\r\n  0 = TS 4\r\n  0 = B 120000\r\n  768 = B 60000\r\n}\r\n[Events]\r\n{\r\n  0 = E \"section Intro\"\r\n  1500 = E \"section Verse\"\r\n}\r\n[ExpertSingle]\r\n{\r\n  0 = N 0 0\r\n}\r\n";

	fn line(time: f64, text: &str) -> LyricLine {
		LyricLine { time, text: text.into() }
	}

	fn events_body(text: &str) -> Vec<String> {
		let (lines, _) = split_lines(text);
		let all = sections(&lines);
		let s = all.iter().find(|s| s.name == "Events").unwrap();
		lines[s.body()].iter().map(|l| l.trim().to_string()).collect()
	}

	#[test]
	fn reads_resolution_and_tempo_map() {
		let (lines, suffix) = split_lines(CHART);
		assert_eq!(suffix, "\r");
		let all = sections(&lines);
		assert_eq!(all.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Song", "SyncTrack", "Events", "ExpertSingle"]);
		assert_eq!(resolution(&lines), 192);
		let tempo = tempo_map(&lines, &all);
		// 768 ticks at 120 BPM = 2000 ms, then 60 BPM (192 ticks per second).
		assert_eq!(tempo.ms_to_tick(2000.0), 768);
		assert_eq!(tempo.ms_to_tick(3000.0), 960);
	}

	#[test]
	fn builds_phrases_like_the_ts() {
		let tempo = TempoMap::from_chart_bpm(192, [(0, 120_000)]);
		let events = lyric_events(&[line(1000.0, "Hello there"), line(2500.0, "World"), line(10_000.0, "Again")], &tempo);
		let text: Vec<&str> = events.iter().map(|(_, l)| l.as_str()).collect();
		assert_eq!(
			text,
			[
				"  384 = E \"phrase_start\"",
				"  384 = E \"lyric Hello there\"",
				"  960 = E \"lyric World\"",
				"  1152 = E \"phrase_end\"",
				"  3840 = E \"phrase_start\"",
				"  3840 = E \"lyric Again\"",
				"  4032 = E \"phrase_end\"",
			]
		);
	}

	#[test]
	fn inject_merges_sorted_keeps_format_and_round_trips() {
		let lyrics = [line(500.0, "One"), line(2500.0, "Two"), line(9000.0, "Three\r\"quoted\"")];
		let written = inject_lyrics(CHART.as_bytes(), &lyrics);
		let text = String::from_utf8(written.clone()).unwrap();
		assert!(text.starts_with('\u{feff}'), "BOM kept");
		assert!(!text.replace("\r\n", "").contains('\n'), "CRLF line endings kept");
		// 2500 ms is past the tempo change at 2000 ms: 768 + 0.5 s * 192 ticks/s = 864 (the TS would have said 960).
		// 9000 ms = 768 + 7 s * 192 = 2112.
		assert_eq!(
			events_body(&text),
			[
				"0 = E \"section Intro\"",
				"192 = E \"phrase_start\"",
				"192 = E \"lyric One\"",
				"864 = E \"lyric Two\"",
				"960 = E \"phrase_end\"",
				"1500 = E \"section Verse\"",
				"2112 = E \"phrase_start\"",
				"2112 = E \"lyric Three \"quoted\"\"",
				"2208 = E \"phrase_end\"",
			]
		);
		assert!(has_lyrics(&written));
		// Writing again replaces rather than duplicates.
		let again = inject_lyrics(&written, &lyrics);
		assert_eq!(again, written);
		// Removing gives back the original file exactly.
		let removed = remove_lyrics(&written);
		assert_eq!(String::from_utf8(removed.clone()).unwrap(), CHART);
		assert!(!has_lyrics(&removed));
	}

	#[test]
	fn creates_events_section_after_sync_track_or_at_end() {
		let chart = "[Song]\n{\n  Resolution = 480\n}\n[SyncTrack]\n{\n  0 = B 120000\n}\n[ExpertSingle]\n{\n}\n";
		let text = String::from_utf8(inject_lyrics(chart.as_bytes(), &[line(1000.0, "Hi")])).unwrap();
		assert_eq!(
			text,
			"[Song]\n{\n  Resolution = 480\n}\n[SyncTrack]\n{\n  0 = B 120000\n}\n[Events]\n{\n  960 = E \"phrase_start\"\n  960 = E \"lyric Hi\"\n  1440 = E \"phrase_end\"\n}\n[ExpertSingle]\n{\n}\n"
		);
		let removed = String::from_utf8(remove_lyrics(text.as_bytes())).unwrap();
		assert_eq!(removed, "[Song]\n{\n  Resolution = 480\n}\n[SyncTrack]\n{\n  0 = B 120000\n}\n[Events]\n{\n}\n[ExpertSingle]\n{\n}\n");
		// No [SyncTrack]: appended (default resolution 192, 120 BPM).
		let text = String::from_utf8(inject_lyrics(b"[Song]\n{\n}\n", &[line(1000.0, "Hi")])).unwrap();
		assert_eq!(text, "[Song]\n{\n}\n[Events]\n{\n  384 = E \"phrase_start\"\n  384 = E \"lyric Hi\"\n  576 = E \"phrase_end\"\n}\n");
	}

	#[test]
	fn lyric_with_brace_doesnt_break_the_section() {
		let first = inject_lyrics(CHART.as_bytes(), &[line(500.0, "{chorus}")]);
		let second = inject_lyrics(&first, &[line(500.0, "new")]);
		let body = events_body(&String::from_utf8(second).unwrap());
		assert!(body.iter().all(|l| !l.contains("chorus")), "old lyrics fully replaced: {body:?}");
		assert_eq!(body.iter().filter(|l| l.contains("\"lyric ")).count(), 1);
	}

	#[test]
	fn keeps_non_utf8_and_utf16_encodings() {
		// Windows-1252 "Motörhead": not UTF-8. The original bytes survive; lyrics are written as UTF-8.
		let mut latin1 = b"[Song]\n{\n  Artist = \"Mot".to_vec();
		latin1.push(0xF6);
		latin1.extend_from_slice(b"rhead\"\n}\n[Events]\n{\n}\n");
		let written = inject_lyrics(&latin1, &[line(0.0, "caf\u{e9}")]);
		assert!(written.windows(9).any(|w| w == b"Mot\xF6rhead"));
		assert!(written.windows(5).any(|w| w == "caf\u{e9}".as_bytes()));
		assert_eq!(remove_lyrics(&written), latin1);

		let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("[Events]\r\n{\r\n}\r\n".encode_utf16().flat_map(u16::to_le_bytes)).collect();
		let written = inject_lyrics(&utf16, &[line(0.0, "x")]);
		assert!(written.starts_with(&[0xFF, 0xFE]));
		assert!(has_lyrics(&written));
		assert_eq!(remove_lyrics(&written), utf16);
	}

	#[test]
	fn garbage_doesnt_panic() {
		for input in [&b""[..], b"[", b"[]", b"{\n}\n}", b"[Events]\n{", b"[Events]\n{\n 5 = E \"lyric x\"", b"\xFF\xFE\x00", b"[SyncTrack]\n{\n x = B\n 5 = B 0\n}"] {
			let _ = inject_lyrics(input, &[line(1.0, "a")]);
			let _ = remove_lyrics(input);
			let _ = has_lyrics(input);
		}
	}
}
