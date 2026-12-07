//! Library scanner (port of ChartScanner.ts): discovers chart folders and .sng files, scans changed ones in parallel,
//! and keeps the catalog in sync.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Instant, UNIX_EPOCH};

use rayon::prelude::*;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use scan_chart::{ScanChartFolderConfig, scan_chart_folder_with_config};
use super::{all_hashes, delete_orphans, get_chart_by_path, touch_charts, upsert_charts, ChartRecord};
use crate::db::Db;

const MAX_DEPTH: usize = 20;
const MAX_FILE_SIZE: u64 = 2 * 1024 * 1024 * 1024;
const VIDEO_EXTS: [&str; 5] = [".mp4", ".avi", ".webm", ".mkv", ".mov"];
const IMAGE_EXTS: [&str; 5] = [".png", ".jpg", ".jpeg", ".gif", ".webp"];
const STEM_NAMES: [&str; 8] = ["guitar", "bass", "drums", "vocals", "keys", "rhythm", "crowd", "backing"];
const AUDIO_EXTS: [&str; 4] = [".ogg", ".mp3", ".wav", ".opus"];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
	pub phase: &'static str,
	pub current: usize,
	pub total: usize,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub current_path: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScanError {
	pub path: String,
	pub error: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
	pub added: usize,
	pub updated: usize,
	pub removed: usize,
	pub errors: Vec<ScanError>,
	pub duration: u64,
}

#[derive(Debug, Clone)]
pub(crate) struct Found {
	pub path: PathBuf,
	pub files: Vec<String>,
	pub is_sng: bool,
}

fn ext(name: &str) -> String {
	name.rsplit('.').next().unwrap_or("").to_lowercase()
}

fn appears_to_be_chart_folder(files: &[String]) -> bool {
	files.iter().any(|f| matches!(ext(f).as_str(), "chart" | "mid" | "ogg" | "mp3" | "wav" | "opus"))
}

/// Finds .sng files and chart folders (a folder with chart/audio files and no subfolders) under `root`.
pub(crate) fn discover(root: &Path, cancel: &AtomicBool) -> Vec<Found> {
	let mut found = Vec::new();
	let mut stack = vec![(root.to_path_buf(), 0usize)];
	while let Some((dir, depth)) = stack.pop() {
		if depth > MAX_DEPTH || cancel.load(Ordering::Relaxed) {
			continue;
		}
		let Ok(entries) = std::fs::read_dir(&dir) else { continue };
		let mut files = Vec::new();
		let mut subdirs = Vec::new();
		for entry in entries.flatten() {
			let Ok(ft) = entry.file_type() else { continue };
			let name = entry.file_name().to_string_lossy().into_owned();
			if ft.is_file() {
				if ext(&name) == "sng" {
					found.push(Found { path: dir.join(&name), files: vec![name.clone()], is_sng: true });
				}
				files.push(name);
			} else if ft.is_dir() && !name.starts_with('.') && name != "__MACOSX" {
				subdirs.push(dir.join(&name));
			}
		}
		if appears_to_be_chart_folder(&files) && subdirs.is_empty() {
			found.push(Found { path: dir, files, is_sng: false });
			continue;
		}
		for sub in subdirs {
			stack.push((sub, depth + 1));
		}
	}
	found
}

fn mtime_ms(meta: &std::fs::Metadata) -> u128 {
	meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis()).unwrap_or(0)
}

/// Change-detection hash of a chart from file names, sizes and modification times.
fn folder_hash(found: &Found) -> String {
	let mut hasher = Sha256::new();
	if found.is_sng {
		match std::fs::metadata(&found.path) {
			Ok(m) => hasher.update(format!("{}:{}:{}", found.files[0], m.len(), mtime_ms(&m))),
			Err(_) => hasher.update(found.path.to_string_lossy().as_bytes()),
		}
	} else {
		let mut names = found.files.clone();
		names.sort();
		for name in names {
			match std::fs::metadata(found.path.join(&name)) {
				Ok(m) => hasher.update(format!("{name}:{}:{}", m.len(), mtime_ms(&m))),
				Err(_) => hasher.update(name.as_bytes()),
			}
		}
	}
	format!("{:x}", hasher.finalize())
}

fn should_load(name: &str) -> bool {
	matches!(ext(name).as_str(), "chart" | "mid" | "ini") || matches!(name, "album.jpg" | "album.jpeg" | "album.png")
}

pub(crate) fn load_files(found: &Found) -> anyhow::Result<Vec<scan_chart::ChartFile>> {
	if found.is_sng {
		let mut reader = std::io::BufReader::new(std::fs::File::open(&found.path)?);
		let header = sng::read_header(&mut reader)?;
		let mut files = vec![scan_chart::ChartFile { file_name: "song.ini".into(), data: sng::generate_song_ini(&header).into_bytes() }];
		for meta in &header.files {
			let name = &meta.filename;
			let is_video = VIDEO_EXTS.iter().any(|e| name.to_lowercase().ends_with(e));
			let data = if should_load(name) && meta.contents_len < MAX_FILE_SIZE && !is_video {
				sng::read_file(&mut reader, &header, name)?.unwrap_or_default()
			} else {
				Vec::new()
			};
			files.push(scan_chart::ChartFile { file_name: name.clone(), data });
		}
		Ok(files)
	} else {
		Ok(found
			.files
			.iter()
			.map(|name| {
				let path = found.path.join(name);
				let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
				let data = if should_load(name) && size < MAX_FILE_SIZE { std::fs::read(&path).unwrap_or_default() } else { Vec::new() };
				scan_chart::ChartFile { file_name: name.clone(), data }
			})
			.collect())
	}
}

fn find_by_prefix(names: &[String], prefix: &str, exts: &[&str]) -> bool {
	exts.iter().any(|e| names.iter().any(|n| n.eq_ignore_ascii_case(&format!("{prefix}{e}"))))
}

fn diff_code(d: &str) -> Option<char> {
	match d {
		"easy" => Some('e'),
		"medium" => Some('m'),
		"hard" => Some('h'),
		"expert" => Some('x'),
		_ => None,
	}
}

fn opt_i64(v: &Value, key: &str) -> Option<i64> {
	match v.get(key)? {
		Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
		_ => None,
	}
}

fn opt_str(v: &Value, key: &str) -> Option<String> {
	v.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)
}

fn parse_year(v: &Value) -> Option<i64> {
	match v.get("year")? {
		Value::Number(n) => n.as_i64(),
		Value::String(s) => {
			let digits: String = s.trim().chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
			digits.parse().ok()
		}
		_ => None,
	}
}

/// Converts a scan-chart result (as JSON, same shape as the JS library's) to a catalog record.
fn to_record(scanned: &Value, found: &Found, hash: String, file_names: &[String]) -> ChartRecord {
	let notes = scanned.get("notesData").filter(|n| n.is_object());
	let instruments: Vec<String> = notes
		.and_then(|n| n.get("instruments"))
		.and_then(Value::as_array)
		.map(|a| a.iter().filter_map(|i| i.as_str().map(str::to_string)).collect())
		.unwrap_or_default();
	let has = |i: &str| instruments.iter().any(|x| x == i);
	let diffs_for = |inst: &str| -> String {
		let mut codes: Vec<char> = notes
			.and_then(|n| n.get("noteCounts"))
			.and_then(Value::as_array)
			.map(|counts| {
				counts
					.iter()
					.filter(|c| c.get("instrument").and_then(Value::as_str) == Some(inst) && c.get("count").and_then(Value::as_i64).unwrap_or(0) > 0)
					.filter_map(|c| c.get("difficulty").and_then(Value::as_str).and_then(diff_code))
					.collect()
			})
			.unwrap_or_default();
		codes.sort_by_key(|c| "emhx".find(*c));
		codes.dedup();
		codes.iter().map(char::to_string).collect::<Vec<_>>().join(",")
	};
	let has_vocals = notes.and_then(|n| n.get("hasVocals")).and_then(Value::as_bool).unwrap_or(false);
	let has_lyrics = notes.and_then(|n| n.get("hasLyrics")).and_then(Value::as_bool).unwrap_or(has_vocals);
	let path_str = found.path.to_string_lossy().into_owned();
	let chart_file = ["notes.chart", "notes.mid"].iter().find(|p| file_names.iter().any(|n| n.eq_ignore_ascii_case(p)));
	let chart_type = match chart_file {
		Some(f) if f.ends_with(".mid") => Some("mid".to_string()),
		Some(_) => Some("chart".to_string()),
		None if found.is_sng => Some("sng".to_string()),
		None => None,
	};
	let fallback_name = found.path.file_name().map(|n| n.to_string_lossy().trim_end_matches(".sng").to_string()).unwrap_or_default();
	ChartRecord {
		id: 0,
		path: path_str,
		name: opt_str(scanned, "name").unwrap_or(fallback_name),
		artist: opt_str(scanned, "artist").unwrap_or_else(|| "Unknown Artist".into()),
		album: opt_str(scanned, "album").unwrap_or_default(),
		genre: opt_str(scanned, "genre").unwrap_or_default(),
		year: parse_year(scanned),
		charter: opt_str(scanned, "charter").unwrap_or_default(),
		diff_guitar: opt_i64(scanned, "diff_guitar"),
		diff_bass: opt_i64(scanned, "diff_bass"),
		diff_drums: opt_i64(scanned, "diff_drums"),
		diff_keys: opt_i64(scanned, "diff_keys"),
		diff_vocals: opt_i64(scanned, "diff_vocals"),
		diff_rhythm: opt_i64(scanned, "diff_rhythm"),
		diff_guitarghl: opt_i64(scanned, "diff_guitarghl"),
		diff_bassghl: opt_i64(scanned, "diff_bassghl"),
		has_guitar: has("guitar"),
		has_bass: has("bass"),
		has_drums: has("drums"),
		has_keys: has("keys"),
		has_vocals,
		has_rhythm: has("rhythm"),
		has_ghl: has("guitarghl") || has("bassghl"),
		guitar_diffs: diffs_for("guitar"),
		bass_diffs: diffs_for("bass"),
		drums_diffs: diffs_for("drums"),
		keys_diffs: diffs_for("keys"),
		vocals_diffs: String::new(),
		rhythm_diffs: diffs_for("rhythm"),
		ghl_guitar_diffs: diffs_for("guitarghl"),
		ghl_bass_diffs: diffs_for("bassghl"),
		chart_type,
		has_video: scanned.get("hasVideoBackground").and_then(Value::as_bool).unwrap_or(false) || find_by_prefix(file_names, "video", &VIDEO_EXTS),
		has_background: find_by_prefix(file_names, "background", &IMAGE_EXTS),
		has_album_art: scanned.get("albumArt").is_some_and(|a| !a.is_null()) || find_by_prefix(file_names, "album", &IMAGE_EXTS),
		has_stems: STEM_NAMES.iter().any(|s| find_by_prefix(file_names, s, &AUDIO_EXTS)),
		has_lyrics,
		song_length: opt_i64(scanned, "song_length"),
		preview_start: opt_i64(scanned, "preview_start_time"),
		chorus_id: None,
		folder_hash: hash,
		last_scanned: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
	}
}

fn scan_one(found: &Found, hash: String) -> anyhow::Result<ChartRecord> {
	let files = load_files(found)?;
	let names: Vec<String> = files.iter().map(|f| f.file_name.clone()).collect();
	// The folder hash already identifies the chart, and audio isn't loaded, so skip the whole-folder md5.
	let mut chart = scan_chart_folder_with_config(&files, ScanChartFolderConfig { include_md5: false, include_b_chart: false });
	// Album art bytes would serialize as a huge {"0":byte,...} object; only its presence matters here.
	let has_album_art = chart.album_art.take().is_some();
	let mut scanned = serde_json::to_value(&chart)?;
	if has_album_art {
		scanned["albumArt"] = Value::Bool(true);
	}
	Ok(to_record(&scanned, found, hash, &names))
}

/// Scans `roots`, reporting progress through `progress`. Only one scan runs at a time (enforced by the caller).
pub fn scan_library(db: &Db, roots: &[String], cancel: &AtomicBool, progress: &(dyn Fn(ScanProgress) + Sync)) -> ScanResult {
	let started = Instant::now();
	let mut result = ScanResult::default();
	progress(ScanProgress { phase: "discovering", current: 0, total: 0, current_path: None, message: Some("Discovering chart folders...".into()) });

	let mut found = Vec::new();
	let mut valid_roots = Vec::new();
	for root in roots {
		let path = Path::new(root);
		if path.is_dir() {
			found.extend(discover(path, cancel));
			valid_roots.push(root.clone());
		} else {
			result.errors.push(ScanError { path: root.clone(), error: "Cannot access folder".into() });
		}
	}
	let total = found.len();
	progress(ScanProgress { phase: "discovering", current: total, total, current_path: None, message: Some(format!("Found {total} chart folders")) });
	if cancel.load(Ordering::Relaxed) {
		result.duration = started.elapsed().as_millis() as u64;
		return result;
	}

	let existing = all_hashes(db).unwrap_or_default();
	let done = AtomicUsize::new(0);
	let errors = Mutex::new(Vec::new());
	let last_emit = Mutex::new(Instant::now());
	let batch: Mutex<Vec<ChartRecord>> = Mutex::new(Vec::new());
	let unchanged: Mutex<Vec<String>> = Mutex::new(Vec::new());
	let added = AtomicUsize::new(0);
	let updated = AtomicUsize::new(0);

	let flush = |force: bool| {
		let mut b = batch.lock().unwrap_or_else(|p| p.into_inner());
		if force || b.len() >= 200 {
			let records = std::mem::take(&mut *b);
			drop(b);
			if let Err(e) = upsert_charts(db, &records) {
				errors.lock().unwrap_or_else(|p| p.into_inner()).push(ScanError { path: String::new(), error: format!("database: {e}") });
			}
		}
	};

	found.par_iter().for_each(|f| {
		if cancel.load(Ordering::Relaxed) {
			return;
		}
		let path = f.path.to_string_lossy().into_owned();
		let hash = folder_hash(f);
		match existing.get(&path) {
			Some(old) if *old == hash => {
				unchanged.lock().unwrap_or_else(|p| p.into_inner()).push(path.clone());
				updated.fetch_add(1, Ordering::Relaxed);
			}
			previous => match scan_one(f, hash) {
				Ok(record) => {
					batch.lock().unwrap_or_else(|p| p.into_inner()).push(record);
					if previous.is_some() { updated.fetch_add(1, Ordering::Relaxed) } else { added.fetch_add(1, Ordering::Relaxed) };
					flush(false);
				}
				Err(e) => errors.lock().unwrap_or_else(|p| p.into_inner()).push(ScanError { path: path.clone(), error: e.to_string() }),
			},
		}
		let n = done.fetch_add(1, Ordering::Relaxed) + 1;
		let mut last = last_emit.lock().unwrap_or_else(|p| p.into_inner());
		if n == total || last.elapsed().as_millis() >= 100 {
			*last = Instant::now();
			progress(ScanProgress { phase: "scanning", current: n, total, current_path: Some(path), message: Some(format!("Scanned {n}/{total} charts")) });
		}
	});
	flush(true);
	let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
	let _ = touch_charts(db, &unchanged.into_inner().unwrap_or_default(), &now);

	if !cancel.load(Ordering::Relaxed) {
		let valid: HashSet<String> = found.iter().map(|f| f.path.to_string_lossy().into_owned()).collect();
		result.removed = delete_orphans(db, &valid, &valid_roots).unwrap_or(0);
	}
	result.added = added.into_inner();
	result.updated = updated.into_inner();
	result.errors.extend(errors.into_inner().unwrap_or_default());
	result.duration = started.elapsed().as_millis() as u64;
	progress(ScanProgress { phase: "complete", current: total, total, current_path: None, message: Some("Scan complete".into()) });
	result
}

/// Rescans one chart (after an edit). Removes it from the catalog if it no longer exists.
pub fn rescan_chart(db: &Db, path: &str) -> anyhow::Result<Option<ChartRecord>> {
	let p = Path::new(path);
	if !p.exists() {
		if let Some(existing) = get_chart_by_path(db, path)? {
			super::delete_chart_row(db, existing.id)?;
		}
		return Ok(None);
	}
	let is_sng = p.is_file();
	let files = if is_sng {
		vec![p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()]
	} else {
		std::fs::read_dir(p)?
			.flatten()
			.filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
			.map(|e| e.file_name().to_string_lossy().into_owned())
			.collect()
	};
	let found = Found { path: p.to_path_buf(), files, is_sng };
	let record = scan_one(&found, folder_hash(&found))?;
	upsert_charts(db, std::slice::from_ref(&record))?;
	Ok(get_chart_by_path(db, path)?)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn discovers_folders_and_sng_files() {
		let dir = tempfile::tempdir().unwrap();
		let root = dir.path();
		std::fs::create_dir_all(root.join("Artist - Song")).unwrap();
		std::fs::write(root.join("Artist - Song/notes.chart"), b"").unwrap();
		std::fs::write(root.join("Artist - Song/song.ogg"), b"").unwrap();
		std::fs::create_dir_all(root.join("pack/sub")).unwrap();
		std::fs::write(root.join("pack/x.sng"), b"").unwrap();
		std::fs::write(root.join("pack/sub/notes.mid"), b"").unwrap();
		std::fs::create_dir_all(root.join(".hidden")).unwrap();
		std::fs::write(root.join(".hidden/notes.chart"), b"").unwrap();
		let cancel = AtomicBool::new(false);
		let mut found: Vec<String> = discover(root, &cancel).iter().map(|f| f.path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/")).collect();
		found.sort();
		assert_eq!(found, vec!["Artist - Song", "pack/sub", "pack/x.sng"]);
	}

	#[test]
	fn record_conversion() {
		let scanned = serde_json::json!({
			"name": "Song", "artist": "Band", "year": "1999 (remaster)", "diff_guitar": 4, "song_length": 1000,
			"albumArt": { "md5": "x" }, "hasVideoBackground": false,
			"notesData": { "instruments": ["guitar", "drums", "guitarghl"], "hasVocals": true, "hasLyrics": false,
				"noteCounts": [ { "instrument": "guitar", "difficulty": "expert", "count": 10 }, { "instrument": "guitar", "difficulty": "easy", "count": 5 },
					{ "instrument": "drums", "difficulty": "hard", "count": 0 } ] }
		});
		let found = Found { path: PathBuf::from("D:/Lib/Band - Song"), files: vec![], is_sng: false };
		let names = vec!["notes.mid".to_string(), "Background.JPG".to_string(), "drums.ogg".to_string()];
		let r = to_record(&scanned, &found, "h".into(), &names);
		assert_eq!(r.year, Some(1999));
		assert_eq!(r.guitar_diffs, "e,x");
		assert_eq!(r.drums_diffs, "");
		assert!(r.has_ghl && r.has_vocals && !r.has_lyrics && r.has_album_art && r.has_background && r.has_stems);
		assert_eq!(r.chart_type.as_deref(), Some("mid"));
	}

	#[test]
	fn scans_a_real_chart_with_scan_chart() {
		let dir = tempfile::tempdir().unwrap();
		let song = dir.path().join("Band - Song");
		std::fs::create_dir_all(&song).unwrap();
		std::fs::write(song.join("song.ini"), "[song]\nname = Song\nartist = Band\ncharter = Me\ndiff_guitar = 3\nyear = 2001\n").unwrap();
		std::fs::write(
			song.join("notes.chart"),
			"[Song]\n{\n  Resolution = 192\n}\n[SyncTrack]\n{\n  0 = TS 4\n  0 = B 120000\n}\n[Events]\n{\n}\n[ExpertSingle]\n{\n  0 = N 0 0\n  192 = N 1 0\n  384 = N 2 0\n}\n[EasySingle]\n{\n  0 = N 0 0\n}\n",
		)
		.unwrap();
		std::fs::write(song.join("song.ogg"), b"").unwrap();
		let found = discover(dir.path(), &AtomicBool::new(false)).pop().unwrap();
		let r = scan_one(&found, "h".into()).unwrap();
		assert_eq!((r.name.as_str(), r.artist.as_str(), r.charter.as_str()), ("Song", "Band", "Me"));
		assert_eq!((r.diff_guitar, r.year), (Some(3), Some(2001)));
		assert!(r.has_guitar && !r.has_drums);
		assert_eq!(r.guitar_diffs, "e,x");
		assert_eq!(r.chart_type.as_deref(), Some("chart"));
	}
}
