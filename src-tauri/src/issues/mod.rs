//! Tools tab "Scan for chart issues" (port of IssueScanHandler.ipc.ts + ExcelBuilder.ts): scans every chart under
//! a folder with scan-chart and writes the problems it finds to an .xlsx spreadsheet.

mod xlsx;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use rayon::prelude::*;
use scan_chart::{remove_style_tags, scan_chart_folder_with_config, ScanChartFolderConfig, ScannedChart};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

use crate::catalog::scanner::{discover, load_files};
use crate::AppState;

static RUNNING: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize)]
pub struct IssueScanUpdate {
	pub status: &'static str,
	pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartIssueRow {
	pub path: String,
	pub artist: String,
	pub name: String,
	pub charter: String,
	pub error_name: String,
	pub error_description: String,
	pub fix_mandatory: bool,
}

const MANDATORY_FOLDER_ISSUES: [&str; 7] = ["noMetadata", "invalidMetadata", "noAudio", "badAudio", "noChart", "invalidChart", "badChart"];

/// The JS enum value of a scan-chart enum (they serialize as their JS strings).
fn js_name<T: Serialize>(value: &T) -> String {
	match serde_json::to_value(value) {
		Ok(Value::String(s)) => s,
		_ => String::new(),
	}
}

/// Flattens scan-chart results into spreadsheet rows, with the same rules as Bridge's ExcelBuilder.
pub fn chart_issues(charts: &[(String, ScannedChart)]) -> Vec<ChartIssueRow> {
	let mut rows = Vec::new();
	for (path, chart) in charts {
		let mut add = |error_name: String, error_description: String, fix_mandatory: bool| {
			rows.push(ChartIssueRow {
				path: path.clone(),
				artist: remove_style_tags(chart.artist.as_deref().unwrap_or("")),
				name: remove_style_tags(chart.name.as_deref().unwrap_or("")),
				charter: remove_style_tags(chart.charter.as_deref().unwrap_or("")),
				error_name,
				error_description,
				fix_mandatory,
			})
		};
		for issue in &chart.folder_issues {
			let kind = js_name(&issue.folder_issue);
			if kind == "albumArtSize" {
				continue; // Ignored; .sng conversion fixes this
			}
			let mandatory = MANDATORY_FOLDER_ISSUES.contains(&kind.as_str());
			add(kind, issue.description.clone(), mandatory);
		}
		for issue in &chart.metadata_issues {
			let mandatory = ["\"name\"", "\"artist\"", "\"charter\""].iter().any(|p| issue.description.contains(p));
			add(js_name(&issue.metadata_issue), issue.description.clone(), mandatory);
		}
		if let Some(notes) = &chart.notes_data {
			for issue in &notes.chart_issues {
				let kind = js_name(&issue.note_issue);
				let instrument = issue.instrument.as_ref().map(|i| format!("[{}]", js_name(i))).unwrap_or_default();
				let difficulty = issue.difficulty.as_ref().map(|d| format!("[{}]", js_name(d))).unwrap_or_default();
				let mandatory = kind == "noNotes";
				add(kind, format!("{instrument}{difficulty} {}", issue.description), mandatory);
			}
		}
	}
	rows
}

/// Scans `root` and returns every chart's path and scan result. `progress(done, total)` is called as charts finish.
pub fn scan_folder(root: &Path, progress: &(dyn Fn(usize, usize) + Sync)) -> Vec<(String, ScannedChart)> {
	let cancel = AtomicBool::new(false);
	let found = discover(root, &cancel);
	let total = found.len();
	let done = AtomicUsize::new(0);
	found
		.par_iter()
		.filter_map(|f| {
			let files = load_files(f).ok()?;
			let mut chart = scan_chart_folder_with_config(&files, ScanChartFolderConfig { include_md5: false, include_b_chart: false });
			chart.album_art = None;
			progress(done.fetch_add(1, Ordering::Relaxed) + 1, total);
			Some((f.path.to_string_lossy().into_owned(), chart))
		})
		.collect()
}

fn emit(app: &AppHandle, status: &'static str, message: impl Into<String>) {
	let _ = app.emit("updateIssueScan", IssueScanUpdate { status, message: message.into() });
}

/// Runs the scan described by the issue-scan settings and opens the spreadsheet. Reports through `updateIssueScan`.
#[tauri::command]
pub async fn scan_issues(app: AppHandle) {
	let settings = app.state::<AppState>().settings();
	let (Some(scan_path), Some(output_path)) = (
		settings.issue_scan_path.filter(|p| !p.trim().is_empty()),
		settings.spreadsheet_output_path.filter(|p| !p.trim().is_empty()),
	) else {
		emit(&app, "error", "Scan path or output path were not properly defined.");
		return;
	};
	if RUNNING.swap(true, Ordering::SeqCst) {
		emit(&app, "error", "An issue scan is already running.");
		return;
	}
	let worker_app = app.clone();
	let result = tauri::async_runtime::spawn_blocking(move || -> anyhow::Result<(usize, usize, Option<PathBuf>)> {
		let root = PathBuf::from(&scan_path);
		anyhow::ensure!(root.is_dir(), "The scan folder doesn't exist: {scan_path}");
		emit(&worker_app, "progress", "Looking for charts...");
		let last = AtomicUsize::new(0);
		let charts = scan_folder(&root, &|done, total| {
			// Throttle events: every 25 charts and the last one.
			if done == total || done - last.load(Ordering::Relaxed) >= 25 {
				last.store(done, Ordering::Relaxed);
				emit(&worker_app, "progress", format!("{done}/{total} scanned..."));
			}
		});
		let mut issues = chart_issues(&charts);
		issues.sort_by(|a, b| a.path.cmp(&b.path));
		let file = if issues.is_empty() {
			None
		} else {
			let name = format!("chart_issues_{}.xlsx", chrono::Local::now().format("%Y.%m.%d_%H.%M.%S"));
			let file = PathBuf::from(&output_path).join(name);
			std::fs::create_dir_all(&output_path)?;
			std::fs::write(&file, xlsx::issues_workbook(&issues)?)?;
			Some(file)
		};
		Ok((issues.len(), charts.len(), file))
	})
	.await;
	RUNNING.store(false, Ordering::SeqCst);

	match result {
		Ok(Ok((issue_count, chart_count, file))) => {
			if let Some(file) = file {
				let _ = app.opener().open_path(file.to_string_lossy(), None::<&str>);
			}
			emit(&app, "done", format!("{issue_count} issues found in {chart_count} charts."));
		}
		Ok(Err(e)) => emit(&app, "error", e.to_string()),
		Err(e) => emit(&app, "error", e.to_string()),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn rows_follow_bridge_rules() {
		let dir = tempfile::tempdir().unwrap();
		let song = dir.path().join("Band - Song");
		std::fs::create_dir_all(&song).unwrap();
		// No audio, no charter, an empty chart: folder, metadata and notes issues.
		std::fs::write(song.join("song.ini"), "[song]\nname = <color=#FFFFFF>Song</color>\nartist = Band\n").unwrap();
		std::fs::write(song.join("notes.chart"), "[Song]\n{\n  Resolution = 192\n}\n[SyncTrack]\n{\n  0 = B 120000\n}\n[ExpertSingle]\n{\n}\n").unwrap();
		let charts = scan_folder(dir.path(), &|_, _| {});
		assert_eq!(charts.len(), 1);
		let rows = chart_issues(&charts);
		assert!(rows.iter().all(|r| r.name == "Song" && r.artist == "Band"), "style tags stripped");
		let no_audio = rows.iter().find(|r| r.error_name == "noAudio").expect("noAudio issue");
		assert!(no_audio.fix_mandatory);
		let charter = rows.iter().find(|r| r.error_description.contains("\"charter\"")).expect("missing charter issue");
		assert!(charter.fix_mandatory);
		let bytes = xlsx::issues_workbook(&rows).unwrap();
		assert_eq!(&bytes[..2], b"PK");
	}
}
