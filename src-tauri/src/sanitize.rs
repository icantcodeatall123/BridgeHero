//! Port of the `sanitize-filename` npm package (with Bridge's replacement characters) and `resolveChartFolderName`.

use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};

static RESERVED: Lazy<Regex> = Lazy::new(|| Regex::new(r"^\.+$").unwrap());
static WINDOWS_RESERVED: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)^(con|prn|aux|nul|com[0-9]|lpt[0-9])(\..*)?$").unwrap());
static WINDOWS_TRAILING: Lazy<Regex> = Lazy::new(|| Regex::new(r"[\. ]+$").unwrap());

/// The chart properties a chart folder name template can use (matches `ChartFolderFields` in download.interface.ts).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ChartFolderFields {
	pub name: String,
	pub artist: String,
	pub album: String,
	pub genre: String,
	pub year: String,
	pub charter: String,
	#[serde(default)]
	pub album_track: String,
}

fn is_illegal(c: char) -> bool {
	matches!(c, '/' | '?' | '<' | '>' | '\\' | ':' | '*' | '|' | '"')
}
fn is_control(c: char) -> bool {
	matches!(c as u32, 0x00..=0x1f | 0x80..=0x9f)
}

fn bridge_replacement(matched: &str) -> String {
	let mut chars = matched.chars();
	match (chars.next(), chars.next()) {
		(Some(c), None) => match c {
			'<' => "❮".into(),
			'>' => "❯".into(),
			':' => "꞉".into(),
			'"' => "'".into(),
			'/' => "／".into(),
			'\\' => "⧵".into(),
			'|' => "⏐".into(),
			'?' => "？".into(),
			'*' => "⁎".into(),
			_ => "_".into(),
		},
		_ => "_".into(),
	}
}

fn sanitize_pass(input: &str, replace: &dyn Fn(&str) -> String) -> String {
	let mut s = String::with_capacity(input.len());
	for c in input.chars() {
		if is_illegal(c) {
			s.push_str(&replace(c.encode_utf8(&mut [0u8; 4])));
		} else {
			s.push(c);
		}
	}
	let mut t = String::with_capacity(s.len());
	for c in s.chars() {
		if is_control(c) {
			t.push_str(&replace(c.encode_utf8(&mut [0u8; 4])));
		} else {
			t.push(c);
		}
	}
	let t = if RESERVED.is_match(&t) { replace(&t) } else { t };
	let t = if WINDOWS_RESERVED.is_match(&t) { replace(&t) } else { t };
	let t = match WINDOWS_TRAILING.find(&t) {
		Some(m) => format!("{}{}", &t[..m.start()], replace(m.as_str())),
		None => t,
	};
	truncate_utf8(&t, 255)
}

fn truncate_utf8(s: &str, max_bytes: usize) -> String {
	if s.len() <= max_bytes {
		return s.to_string();
	}
	let mut end = 0;
	for (i, c) in s.char_indices() {
		if i + c.len_utf8() > max_bytes {
			break;
		}
		end = i + c.len_utf8();
	}
	s[..end].to_string()
}

/// `sanitize(filename, { replacement: bridgeReplacement })`, including the library's second pass with `''`.
pub fn sanitize_filename(filename: &str) -> String {
	let first = sanitize_pass(filename, &bridge_replacement);
	sanitize_pass(&first, &|_| String::new())
}

/// Resolves the chart folder name template (e.g. `{artist} - {name} ({charter})`) into a relative path using `/`.
pub fn resolve_chart_folder_name(template: &str, chart: &ChartFolderFields) -> String {
	let template = if template.split('/').map(str::len).sum::<usize>() == 0 { "{artist} - {name} ({charter})" } else { template };
	template
		.split('/')
		.filter_map(|part| {
			let resolved = sanitize_filename(
				&part
					.replace("{name}", &chart.name)
					.replace("{artist}", &chart.artist)
					.replace("{album}", &chart.album)
					.replace("{genre}", &chart.genre)
					.replace("{year}", &chart.year)
					.replace("{charter}", &chart.charter)
					.replace("{album_track}", &chart.album_track),
			);
			(!resolved.is_empty()).then_some(resolved)
		})
		.collect::<Vec<_>>()
		.join("/")
}

/// `albumTrackText` from UtilFunctions.ts: 0 and 16000 mean "no track".
pub fn album_track_text(album_track: Option<i64>) -> String {
	match album_track {
		None | Some(0) | Some(16000) => String::new(),
		Some(n) => n.to_string(),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn fields() -> ChartFolderFields {
		ChartFolderFields {
			name: "Cult of Personality".into(),
			artist: "Living Colour".into(),
			album: "Vivid".into(),
			genre: "Rock".into(),
			year: "1988".into(),
			charter: "Neversoft".into(),
			album_track: "1".into(),
		}
	}

	#[test]
	fn replaces_illegal_characters_like_bridge() {
		assert_eq!(sanitize_filename(r#"AC/DC: "Back" <in> Black? * | \"#), "AC／DC꞉ 'Back' ❮in❯ Black？ ⁎ ⏐ ⧵");
		assert_eq!(sanitize_filename("a\u{0001}b"), "a_b");
	}

	#[test]
	fn handles_reserved_and_trailing() {
		assert_eq!(sanitize_filename(".."), "_");
		assert_eq!(sanitize_filename("CON"), "_");
		assert_eq!(sanitize_filename("con.txt"), "_");
		assert_eq!(sanitize_filename("Song..  "), "Song_");
		assert_eq!(sanitize_filename("Conan"), "Conan");
	}

	#[test]
	fn truncates_to_255_bytes_on_char_boundary() {
		let long = "é".repeat(200); // 400 bytes
		let out = sanitize_filename(&long);
		assert!(out.len() <= 255);
		assert_eq!(out.len(), 254);
	}

	#[test]
	fn resolves_templates() {
		let f = fields();
		assert_eq!(resolve_chart_folder_name("{artist} - {name} ({charter})", &f), "Living Colour - Cult of Personality (Neversoft)");
		assert_eq!(resolve_chart_folder_name("{artist}/{album}/{album_track} {name}", &f), "Living Colour/Vivid/1 Cult of Personality");
		assert_eq!(resolve_chart_folder_name("", &f), "Living Colour - Cult of Personality (Neversoft)");
		let mut no_track = f.clone();
		no_track.album_track = String::new();
		assert_eq!(resolve_chart_folder_name("{album_track}/{name}", &no_track), "Cult of Personality");
	}

	#[test]
	fn album_track_text_matches_ts() {
		assert_eq!(album_track_text(Some(16000)), "");
		assert_eq!(album_track_text(Some(0)), "");
		assert_eq!(album_track_text(None), "");
		assert_eq!(album_track_text(Some(7)), "7");
	}
}
