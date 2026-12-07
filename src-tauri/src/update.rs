//! In-app updates from the fork's GitHub Releases via the Tauri updater (signed with the updater key).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::AppState;

#[derive(Default)]
pub struct UpdateState {
	status: Mutex<&'static str>,
	pending: Mutex<Option<Update>>,
	downloaded: Mutex<Option<Vec<u8>>>,
	downloading: AtomicBool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateInfo {
	version: String,
	release_date: Option<String>,
	release_notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateProgress {
	bytes_per_second: f64,
	percent: f64,
	transferred: u64,
	total: u64,
}

fn set_status(state: &AppState, status: &'static str) {
	*state.update.status.lock().unwrap_or_else(|p| p.into_inner()) = status;
}

pub async fn check(app: AppHandle) {
	let state = app.state::<AppState>();
	let result = async { app.updater()?.check().await }.await;
	match result {
		Ok(Some(update)) => {
			set_status(&state, "yes");
			let info = UpdateInfo { version: update.version.clone(), release_date: update.date.map(|d| d.to_string()), release_notes: update.body.clone() };
			*state.update.pending.lock().unwrap_or_else(|p| p.into_inner()) = Some(update);
			let _ = app.emit("updateAvailable", Some(info));
		}
		Ok(None) => {
			set_status(&state, "no");
			let _ = app.emit("updateAvailable", Option::<UpdateInfo>::None);
		}
		// No published release manifest yet (e.g. a fork before its first release): nothing to update to.
		Err(tauri_plugin_updater::Error::ReleaseNotFound) => {
			log::info!("update check: no release manifest published");
			set_status(&state, "no");
			let _ = app.emit("updateAvailable", Option::<UpdateInfo>::None);
		}
		Err(err) => {
			set_status(&state, "error");
			log::warn!("update check failed: {err}");
			let _ = app.emit("updateError", err.to_string());
		}
	}
}

#[tauri::command]
pub fn get_update_available(state: State<'_, AppState>) -> &'static str {
	let status = *state.update.status.lock().unwrap_or_else(|p| p.into_inner());
	if status.is_empty() { "no" } else { status }
}

#[tauri::command]
pub fn retry_update(app: AppHandle) {
	tauri::async_runtime::spawn(check(app));
}

#[tauri::command]
pub fn download_update(app: AppHandle, state: State<'_, AppState>) {
	if state.update.downloading.swap(true, Ordering::SeqCst) {
		return;
	}
	let Some(update) = state.update.pending.lock().unwrap_or_else(|p| p.into_inner()).clone() else {
		state.update.downloading.store(false, Ordering::SeqCst);
		return;
	};
	tauri::async_runtime::spawn(async move {
		let started = Instant::now();
		let mut transferred = 0u64;
		let app2 = app.clone();
		let result = update
			.download(
				move |chunk, total| {
					transferred += chunk as u64;
					let total = total.unwrap_or(0);
					let secs = started.elapsed().as_secs_f64().max(0.001);
					let _ = app2.emit(
						"updateProgress",
						UpdateProgress {
							bytes_per_second: transferred as f64 / secs,
							percent: if total > 0 { transferred as f64 * 100.0 / total as f64 } else { 0.0 },
							transferred,
							total,
						},
					);
				},
				|| {},
			)
			.await;
		let state = app.state::<AppState>();
		state.update.downloading.store(false, Ordering::SeqCst);
		match result {
			Ok(bytes) => {
				*state.update.downloaded.lock().unwrap_or_else(|p| p.into_inner()) = Some(bytes);
				let _ = app.emit("updateDownloaded", ());
			}
			Err(err) => {
				let _ = app.emit("updateError", err.to_string());
			}
		}
	});
}

#[tauri::command]
pub fn quit_and_install(app: AppHandle, state: State<'_, AppState>) {
	let update = state.update.pending.lock().unwrap_or_else(|p| p.into_inner()).clone();
	let bytes = state.update.downloaded.lock().unwrap_or_else(|p| p.into_inner()).take();
	if let (Some(update), Some(bytes)) = (update, bytes) {
		match update.install(bytes) {
			Ok(()) => app.restart(),
			Err(err) => {
				let _ = app.emit("updateError", err.to_string());
			}
		}
	}
}
