//! LRC parsing (port of `LyricsService.parseLrc`).

use once_cell::sync::Lazy;
use regex::Regex;

/// One timed lyric line. `time` is in milliseconds (fractional after a fractional user offset).
#[derive(Debug, Clone, PartialEq)]
pub struct LyricLine {
	pub time: f64,
	pub text: String,
}

/// `[mm:ss.xx]`, `[mm:ss.xxx]` or `[mm:ss:xx]`. ASCII digits only, like JavaScript's `\d`.
static TIMESTAMP: Lazy<Regex> = Lazy::new(|| Regex::new(r"\[([0-9]{2}):([0-9]{2})[.:]([0-9]{2,3})\]").unwrap());

/// JavaScript's `String.prototype.trim` also strips a byte order mark; Rust's `trim` doesn't.
fn js_trim(s: &str) -> &str {
	s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// Parses LRC text into lines sorted by time. A line with several timestamps yields one entry per timestamp;
/// lines without a timestamp (`[ar:...]` tags, plain text) or without text are skipped.
///
/// Differs from the TS only in also splitting on lone `\r` (old Mac line endings), which the TS treated as one line.
pub fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
	let mut lines = Vec::new();
	for raw in lrc.split(['\n', '\r']) {
		let line = js_trim(raw);
		if line.is_empty() {
			continue;
		}
		let times: Vec<f64> = TIMESTAMP
			.captures_iter(line)
			.filter_map(|c| {
				let minutes: u32 = c.get(1)?.as_str().parse().ok()?;
				let seconds: u32 = c.get(2)?.as_str().parse().ok()?;
				let frac = c.get(3)?.as_str();
				let mut ms: u32 = frac.parse().ok()?;
				// .xx is centiseconds, .xxx milliseconds.
				if frac.len() == 2 {
					ms *= 10;
				}
				Some(f64::from((minutes * 60 + seconds) * 1000 + ms))
			})
			.collect();
		let text = TIMESTAMP.replace_all(line, "");
		let text = js_trim(&text);
		if text.is_empty() {
			continue;
		}
		for time in times {
			lines.push(LyricLine { time, text: text.to_string() });
		}
	}
	// Stable, like Array.prototype.sort.
	lines.sort_by(|a, b| a.time.total_cmp(&b.time));
	lines
}

/// Shifts every line by `offset_ms`, never before 0 (as the TS did). Keeps the order.
pub fn apply_offset(lines: &mut [LyricLine], offset_ms: f64) {
	if offset_ms != 0.0 && offset_ms.is_finite() {
		for line in lines {
			line.time = (line.time + offset_ms).max(0.0);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn l(time: f64, text: &str) -> LyricLine {
		LyricLine { time, text: text.into() }
	}

	#[test]
	fn parses_timestamps_formats_and_sorts() {
		let lrc = "\u{feff}[ar:Someone]\r\n[ti:Song]\r\n[00:12.34]Second line\r\n[00:01.500] First line \r\n\r\n[01:02:05]Colon form\n[00:20.00][00:40.00]Chorus\n[00:30.00]\n[00:31.0]one digit is not a timestamp\nplain text\n";
		let parsed = parse_lrc(lrc);
		assert_eq!(
			parsed,
			vec![l(1500.0, "First line"), l(12340.0, "Second line"), l(20000.0, "Chorus"), l(40000.0, "Chorus"), l(62050.0, "Colon form")]
		);
	}

	#[test]
	fn keeps_inner_text_and_handles_lone_cr() {
		let parsed = parse_lrc("[00:01.00]a [00:02.00] b\r[00:03.00]c");
		assert_eq!(parsed, vec![l(1000.0, "a  b"), l(2000.0, "a  b"), l(3000.0, "c")]);
		assert!(parse_lrc("").is_empty());
		assert!(parse_lrc("[99:99.999]").is_empty());
	}

	#[test]
	fn offset_never_goes_negative() {
		let mut lines = vec![l(1000.0, "a"), l(5000.0, "b")];
		apply_offset(&mut lines, -2000.0);
		assert_eq!(lines, vec![l(0.0, "a"), l(3000.0, "b")]);
		apply_offset(&mut lines, 250.5);
		assert_eq!(lines, vec![l(250.5, "a"), l(3250.5, "b")]);
	}
}
