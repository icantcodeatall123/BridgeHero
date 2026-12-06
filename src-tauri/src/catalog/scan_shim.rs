//! Temporary stand-in for the `scan-chart` crate while it is being ported: reads song.ini metadata only.
//! Same call shape as the real crate (`ChartFile`, `scan_chart_folder`), so switching is a one-line change.

use serde_json::{json, Map, Value};

pub struct ChartFile {
	pub file_name: String,
	pub data: Vec<u8>,
}

pub fn scan_chart_folder(files: &[ChartFile]) -> Value {
	let ini = files.iter().find(|f| f.file_name.eq_ignore_ascii_case("song.ini")).map(|f| String::from_utf8_lossy(&f.data).into_owned()).unwrap_or_default();
	let meta = crate::chartfs::parse_song_ini(&ini);
	let get = |k: &str| meta.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone());
	let num = |k: &str| get(k).and_then(|v| v.trim().parse::<i64>().ok()).filter(|n| *n >= 0);
	let mut out = Map::new();
	for key in ["name", "artist", "album", "genre", "year"] {
		if let Some(v) = get(key) {
			out.insert(key.into(), json!(v));
		}
	}
	if let Some(c) = get("charter").or_else(|| get("frets")) {
		out.insert("charter".into(), json!(c));
	}
	for key in ["diff_guitar", "diff_bass", "diff_drums", "diff_keys", "diff_vocals", "diff_rhythm", "diff_guitarghl", "diff_bassghl", "song_length", "preview_start_time"] {
		if let Some(n) = num(key) {
			out.insert(key.into(), json!(n));
		}
	}
	Value::Object(out)
}
