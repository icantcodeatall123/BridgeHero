//! In-app updates from the fork's GitHub Releases via the Tauri updater (signed with the updater key).
//!
//! Updates need no clicks: the app checks at startup and every few hours, downloads a new version in the background,
//! and installs it the next time the app closes (silently, it opens as the new version next time) or right away when
//! the player presses "Restart now".

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::AppState;

const RECHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// "" (not checked yet), "no", "yes" (found, downloading), "ready" (downloaded, installs on restart) or "error".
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

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
	m.lock().unwrap_or_else(|p| p.into_inner())
}

fn status(state: &AppState) -> &'static str {
	*lock(&state.update.status)
}

fn set_status(state: &AppState, status: &'static str) {
	*lock(&state.update.status) = status;
}

/// Checks now, then again every few hours while the app stays open.
pub async fn watch(app: AppHandle) {
	loop {
		check(app.clone()).await;
		tokio::time::sleep(RECHECK_EVERY).await;
	}
}

/// Looks for a newer release and, when there is one, downloads it in the background.
pub async fn check(app: AppHandle) {
	let state = app.state::<AppState>();
	if status(&state) == "ready" || state.update.downloading.load(Ordering::SeqCst) {
		return;
	}
	let result = async { app.updater()?.check().await }.await;
	match result {
		Ok(Some(update)) => {
			set_status(&state, "yes");
			let info = UpdateInfo { version: update.version.clone(), release_date: update.date.map(|d| d.to_string()), release_notes: update.body.clone() };
			*lock(&state.update.pending) = Some(update);
			let _ = app.emit("updateAvailable", Some(info));
			download(app.clone()).await;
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

/// Downloads (and verifies the signature of) the pending update, keeping it in memory until the app closes.
async fn download(app: AppHandle) {
	let state = app.state::<AppState>();
	if state.update.downloading.swap(true, Ordering::SeqCst) {
		return;
	}
	let Some(update) = lock(&state.update.pending).clone() else {
		state.update.downloading.store(false, Ordering::SeqCst);
		return;
	};
	let started = Instant::now();
	let mut transferred = 0u64;
	let progress_app = app.clone();
	let result = update
		.download(
			move |chunk, total| {
				transferred += chunk as u64;
				let total = total.unwrap_or(0);
				let secs = started.elapsed().as_secs_f64().max(0.001);
				let _ = progress_app.emit(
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
	state.update.downloading.store(false, Ordering::SeqCst);
	match result {
		Ok(bytes) => {
			*lock(&state.update.downloaded) = Some(bytes);
			set_status(&state, "ready");
			log::info!("update {} downloaded; it installs when the app closes", update.version);
			let _ = app.emit("updateDownloaded", ());
		}
		Err(err) => {
			set_status(&state, "error");
			log::warn!("update download failed: {err}");
			let _ = app.emit("updateError", err.to_string());
		}
	}
}

/// Installs the downloaded update, if there is one. On Windows the installer runs silently and this process exits.
fn install(app: &AppHandle, relaunch: bool) -> bool {
	let state = app.state::<AppState>();
	let update = lock(&state.update.pending).clone();
	let bytes = lock(&state.update.downloaded).take();
	let (Some(update), Some(bytes)) = (update, bytes) else {
		return false;
	};
	// The installer replaces the running app, so keep the window size and position first.
	use tauri_plugin_window_state::{AppHandleExt, StateFlags};
	let _ = app.save_window_state(StateFlags::all());
	let version = update.version.clone();
	match update.restart_after_install(relaunch).install(bytes) {
		Ok(()) => true,
		Err(err) => {
			log::error!("installing update {version} failed: {err}");
			set_status(&state, "error");
			let _ = app.emit("updateError", err.to_string());
			false
		}
	}
}

/// Called as the app exits: a downloaded update installs now, so the next launch is the new version.
pub fn install_on_exit(app: &AppHandle) {
	install(app, false);
}

#[tauri::command]
pub fn get_update_available(state: State<'_, AppState>) -> &'static str {
	match status(&state) {
		"" => "no",
		s => s,
	}
}

/// The version being downloaded or ready to install, without a leading "v".
#[tauri::command]
pub fn get_update_version(state: State<'_, AppState>) -> Option<String> {
	lock(&state.update.pending).as_ref().map(|u| u.version.trim_start_matches('v').to_string())
}

#[tauri::command]
pub fn retry_update(app: AppHandle) {
	let state = app.state::<AppState>();
	if status(&state) == "error" {
		set_status(&state, "");
	}
	tauri::async_runtime::spawn(check(app));
}

/// Kept for the frontend's retry path: downloads the pending update if it isn't downloaded yet.
#[tauri::command]
pub fn download_update(app: AppHandle) {
	tauri::async_runtime::spawn(download(app));
}

/// "Restart now": installs the downloaded update and reopens the app.
#[tauri::command]
pub fn quit_and_install(app: AppHandle) {
	// Windows exits inside `install` and the installer reopens the app; elsewhere the bundle is replaced in place.
	if install(&app, true) {
		app.restart();
	}
}
