//! Core commands: settings, window controls, dialogs, shell integration and the download queue.
//! Names match the Electron IPC channels in ipc.interface.ts (camelCase there, snake_case here).

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::download::DownloadRequest;
use crate::error::{AppError, CmdResult};
use crate::settings::{self, Settings};
use crate::AppState;

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
	state.settings()
}

#[tauri::command]
pub fn set_settings(app: AppHandle, state: State<'_, AppState>, input: Settings) -> CmdResult<()> {
	let previous = state.settings();
	if (previous.zoom_factor - input.zoom_factor).abs() > f64::EPSILON {
		if let Some(window) = app.get_webview_window("main") {
			let _ = window.set_zoom(input.zoom_factor.clamp(0.3, 3.0));
		}
	}
	settings::save(&state.paths.settings, &input)?;
	let concurrency_changed = previous.download_concurrency != input.download_concurrency;
	state.replace_settings(input);
	if concurrency_changed {
		state.downloads.kick(&app);
	}
	Ok(())
}

#[tauri::command]
pub fn get_current_version(app: AppHandle) -> String {
	app.package_info().version.to_string()
}

/// Node's `process.platform` names, which the frontend expects.
#[tauri::command]
pub fn get_platform() -> &'static str {
	match std::env::consts::OS {
		"windows" => "win32",
		"macos" => "darwin",
		other => other,
	}
}

#[tauri::command]
pub fn is_maximized(window: WebviewWindow) -> bool {
	window.is_maximized().unwrap_or(false)
}

#[tauri::command]
pub fn maximize(window: WebviewWindow) {
	let _ = window.maximize();
}

#[tauri::command]
pub fn minimize(window: WebviewWindow) {
	let _ = window.minimize();
}

#[tauri::command]
pub fn restore(window: WebviewWindow) {
	let _ = window.unmaximize();
}

#[tauri::command]
pub fn quit(app: AppHandle) {
	app.exit(0);
}

#[tauri::command]
pub fn toggle_dev_tools(window: WebviewWindow) {
	if window.is_devtools_open() {
		window.close_devtools();
	} else {
		window.open_devtools();
	}
}

#[derive(Debug, Deserialize)]
pub struct FileFilter {
	pub name: String,
	pub extensions: Vec<String>,
}

/// The subset of Electron's `OpenDialogOptions` the frontend uses.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenDialogOptions {
	pub title: Option<String>,
	pub default_path: Option<String>,
	#[serde(default)]
	pub properties: Vec<String>,
	#[serde(default)]
	pub filters: Vec<FileFilter>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenDialogReturnValue {
	pub canceled: bool,
	pub file_paths: Vec<String>,
}

#[tauri::command]
pub async fn show_open_dialog(app: AppHandle, window: WebviewWindow, input: OpenDialogOptions) -> CmdResult<OpenDialogReturnValue> {
	let mut builder = app.dialog().file().set_parent(&window);
	if let Some(title) = &input.title {
		builder = builder.set_title(title);
	}
	if let Some(path) = input.default_path.as_deref().filter(|p| !p.is_empty() && Path::new(p).exists()) {
		builder = builder.set_directory(path);
	}
	for filter in &input.filters {
		let exts: Vec<&str> = filter.extensions.iter().map(String::as_str).collect();
		builder = builder.add_filter(&filter.name, &exts);
	}
	let directory = input.properties.iter().any(|p| p == "openDirectory");
	let multiple = input.properties.iter().any(|p| p == "multiSelections");
	let (tx, rx) = tokio::sync::oneshot::channel::<Vec<String>>();
	let to_strings = |paths: Vec<tauri_plugin_dialog::FilePath>| -> Vec<String> {
		paths.into_iter().filter_map(|p| p.into_path().ok()).map(|p| p.to_string_lossy().into_owned()).collect()
	};
	match (directory, multiple) {
		(true, true) => builder.pick_folders(move |r| {
			let _ = tx.send(r.map(to_strings).unwrap_or_default());
		}),
		(true, false) => builder.pick_folder(move |r| {
			let _ = tx.send(r.map(|p| to_strings(vec![p])).unwrap_or_default());
		}),
		(false, true) => builder.pick_files(move |r| {
			let _ = tx.send(r.map(to_strings).unwrap_or_default());
		}),
		(false, false) => builder.pick_file(move |r| {
			let _ = tx.send(r.map(|p| to_strings(vec![p])).unwrap_or_default());
		}),
	}
	let file_paths = rx.await.unwrap_or_default();
	Ok(OpenDialogReturnValue { canceled: file_paths.is_empty(), file_paths })
}

#[tauri::command]
pub fn get_theme_colors(input: String) -> Option<Value> {
	let text = std::fs::read_to_string(&input).ok()?;
	let value: Value = serde_json::from_str(&text).ok()?;
	value.is_object().then_some(value)
}

#[tauri::command]
pub fn open_url(app: AppHandle, input: String) -> CmdResult<()> {
	let url = input.trim();
	if !(url.starts_with("https://") || url.starts_with("http://")) {
		return Err(AppError::msg(format!("Refusing to open a non-web link: {url}")));
	}
	app.opener().open_url(url, None::<&str>).map_err(|e| AppError::msg(e.to_string()))
}

#[tauri::command]
pub fn show_folder(app: AppHandle, input: String) -> CmdResult<()> {
	app.opener().open_path(&input, None::<&str>).map_err(|e| AppError::msg(e.to_string()))
}

#[tauri::command]
pub fn show_file(app: AppHandle, input: String) -> CmdResult<()> {
	app.opener().reveal_item_in_dir(&input).map_err(|e| AppError::msg(e.to_string()))
}

#[tauri::command]
pub fn download(app: AppHandle, state: State<'_, AppState>, input: DownloadRequest) {
	state.downloads.handle_request(&app, input);
}

/// Called once by the frontend after its listeners are attached; resumes downloads left from the last session.
#[tauri::command]
pub fn frontend_ready(app: AppHandle, state: State<'_, AppState>) {
	if !state.frontend_ready.swap(true, std::sync::atomic::Ordering::SeqCst) {
		state.downloads.restore(&app);
	}
}
