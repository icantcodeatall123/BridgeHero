//! Library tab commands (port of CatalogHandler.ipc.ts).

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

use super::scanner::{self, ScanResult};
use super::{CatalogFilter, CatalogStats, ChartRecord, DuplicateExtra, ExistenceKey};
use crate::chartfs::ChartContainer;
use crate::error::{AppError, CmdResult};
use crate::AppState;

static SCANNING: AtomicBool = AtomicBool::new(false);
static CANCEL_SCAN: AtomicBool = AtomicBool::new(false);

struct ScanGuard;
impl Drop for ScanGuard {
	fn drop(&mut self) {
		SCANNING.store(false, Ordering::SeqCst);
	}
}

#[tauri::command]
pub async fn catalog_scan(app: AppHandle, input: Vec<String>) -> CmdResult<ScanResult> {
	if input.is_empty() {
		return Err(AppError::msg("No library paths provided. Please configure library folders in Settings."));
	}
	if SCANNING.swap(true, Ordering::SeqCst) {
		return Err(AppError::msg("Scan already in progress"));
	}
	let guard = ScanGuard;
	CANCEL_SCAN.store(false, Ordering::SeqCst);
	let app2 = app.clone();
	let result = tauri::async_runtime::spawn_blocking(move || {
		let _guard = guard;
		let state = tauri::Manager::state::<AppState>(&app2);
		scanner::scan_library(&state.db, &input, &CANCEL_SCAN, &|p| {
			let _ = app2.emit("catalogScanProgress", p);
		})
	})
	.await
	.map_err(|e| AppError::msg(e.to_string()))?;
	Ok(result)
}

#[tauri::command]
pub fn catalog_cancel_scan() {
	CANCEL_SCAN.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub fn catalog_get_charts(state: State<'_, AppState>, input: Option<CatalogFilter>) -> CmdResult<Vec<ChartRecord>> {
	Ok(super::get_charts(&state.db, &input.unwrap_or_default())?)
}

#[tauri::command]
pub fn catalog_get_chart(state: State<'_, AppState>, input: i64) -> CmdResult<Option<ChartRecord>> {
	Ok(super::get_chart(&state.db, input)?)
}

#[tauri::command]
pub fn catalog_get_stats(state: State<'_, AppState>) -> CmdResult<CatalogStats> {
	Ok(super::get_stats(&state.db)?)
}

#[tauri::command]
pub fn catalog_get_charts_count(state: State<'_, AppState>, input: Option<CatalogFilter>) -> CmdResult<i64> {
	Ok(super::get_charts_count(&state.db, &input.unwrap_or_default())?)
}

#[derive(Debug, Deserialize)]
pub struct UpdateChartInput {
	pub id: i64,
	pub updates: serde_json::Map<String, Value>,
}

/// Writes metadata edits into the chart (song.ini, or the .sng header) and rescans it.
#[tauri::command]
pub async fn catalog_update_chart(state: State<'_, AppState>, input: UpdateChartInput) -> CmdResult<Option<ChartRecord>> {
	let chart = super::get_chart(&state.db, input.id)?.ok_or_else(|| AppError::msg(format!("Chart not found: {}", input.id)))?;
	let mut updates = Vec::new();
	for key in ["name", "artist", "album", "genre", "year", "charter"] {
		match input.updates.get(key) {
			Some(Value::String(s)) => updates.push((key.to_string(), s.clone())),
			Some(Value::Number(n)) => updates.push((key.to_string(), n.to_string())),
			_ => {}
		}
	}
	let path = chart.path.clone();
	let container = ChartContainer::open(Path::new(&path))?;
	tauri::async_runtime::spawn_blocking(move || container.update_metadata(&updates)).await.map_err(|e| AppError::msg(e.to_string()))??;
	Ok(scanner::rescan_chart(&state.db, &path)?)
}

#[tauri::command]
pub fn catalog_get_distinct(state: State<'_, AppState>, input: String) -> CmdResult<Vec<String>> {
	Ok(super::get_distinct(&state.db, &input)?)
}

#[tauri::command]
pub fn catalog_check_charts_exist(state: State<'_, AppState>, input: Vec<ExistenceKey>) -> CmdResult<HashMap<String, bool>> {
	Ok(super::check_charts_exist(&state.db, &input)?)
}

#[derive(Debug, Serialize)]
pub struct DeleteResult {
	pub success: bool,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub error: Option<String>,
}

/// Moves a chart to the Recycle Bin / Trash (recoverable) and removes it from the catalog.
fn delete_one(state: &AppState, id: i64) -> DeleteResult {
	let chart = match super::get_chart(&state.db, id) {
		Ok(Some(c)) => c,
		Ok(None) => return DeleteResult { success: false, error: Some(format!("Chart not found (ID: {id})")) },
		Err(e) => return DeleteResult { success: false, error: Some(e.to_string()) },
	};
	let path = Path::new(&chart.path);
	if path.exists()
		&& let Err(err) = trash::delete(path) {
			return DeleteResult { success: false, error: Some(format!("Failed to move the chart to the Recycle Bin: {err}\nPath: {}", chart.path)) };
		}
	match super::delete_chart_row(&state.db, id) {
		Ok(_) => DeleteResult { success: true, error: None },
		Err(e) => DeleteResult { success: false, error: Some(e.to_string()) },
	}
}

#[tauri::command]
pub async fn catalog_delete_chart(state: State<'_, AppState>, input: i64) -> CmdResult<DeleteResult> {
	Ok(delete_one(&state, input))
}

#[derive(Debug, Serialize)]
pub struct DeleteManyResult {
	pub success: usize,
	pub failed: usize,
	pub errors: Vec<String>,
}

#[tauri::command]
pub async fn catalog_delete_charts(state: State<'_, AppState>, input: Vec<i64>) -> CmdResult<DeleteManyResult> {
	let mut out = DeleteManyResult { success: 0, failed: 0, errors: Vec::new() };
	for id in input {
		let r = delete_one(&state, id);
		if r.success {
			out.success += 1;
		} else {
			out.failed += 1;
			out.errors.extend(r.error);
		}
	}
	Ok(out)
}

#[tauri::command]
pub fn catalog_open_folder(app: AppHandle, state: State<'_, AppState>, input: i64) -> CmdResult<()> {
	if let Some(chart) = super::get_chart(&state.db, input)? {
		let p = Path::new(&chart.path);
		let result = if p.is_dir() { app.opener().open_path(&chart.path, None::<&str>) } else { app.opener().reveal_item_in_dir(p) };
		result.map_err(|e| AppError::msg(e.to_string()))?;
	}
	Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicatesSummary {
	/// Songs that appear more than once in the whole library.
	pub songs: usize,
	/// Every copy but the one kept for each of those songs.
	pub extras: Vec<DuplicateExtra>,
}

/// Finds duplicated songs across the whole library (not only the loaded page) and the copies that would be removed.
#[tauri::command]
pub async fn catalog_find_duplicates(state: State<'_, AppState>) -> CmdResult<DuplicatesSummary> {
	let (songs, extras) = super::duplicate_extras(&state.db)?;
	Ok(DuplicatesSummary { songs, extras })
}

/// Moves the extra copy of every duplicated song in the whole library to the Recycle Bin, keeping the most complete copy.
#[tauri::command]
pub async fn catalog_erase_duplicates(state: State<'_, AppState>) -> CmdResult<DeleteManyResult> {
	let (_, extras) = super::duplicate_extras(&state.db)?;
	let mut out = DeleteManyResult { success: 0, failed: 0, errors: Vec::new() };
	for e in extras {
		let r = delete_one(&state, e.id);
		if r.success {
			out.success += 1;
		} else {
			out.failed += 1;
			out.errors.extend(r.error);
		}
	}
	Ok(out)
}
