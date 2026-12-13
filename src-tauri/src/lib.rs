//! Bridge Hero: a Rust (Tauri 2) rebuild of Bridge, the Chorus Encore chart browser/downloader,
//! plus a setlist mode that downloads whole Guitar Hero / Rock Band setlists.

mod art;
mod catalog;
mod chartfs;
mod commands;
mod db;
mod download;
mod encore;
mod error;
mod issues;
mod lyrics;
mod paths;
mod sanitize;
mod setlists;
mod settings;
mod tools;
mod update;
mod video;

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use tauri::{Emitter, Manager, WindowEvent};

use db::Db;
use download::DownloadQueue;
use encore::Encore;
use paths::Paths;
use settings::Settings;

pub struct AppState {
	pub paths: Paths,
	settings: RwLock<Settings>,
	pub http: reqwest::Client,
	pub encore: Encore,
	pub db: Db,
	pub downloads: DownloadQueue,
	setlists: RwLock<Arc<setlists::Catalog>>,
	pub resolve_cancels: Mutex<HashMap<String, Arc<AtomicBool>>>,
	pub update: update::UpdateState,
	pub frontend_ready: AtomicBool,
}

impl AppState {
	pub fn settings(&self) -> Settings {
		self.settings.read().unwrap_or_else(|p| p.into_inner()).clone()
	}

	pub fn replace_settings(&self, settings: Settings) {
		*self.settings.write().unwrap_or_else(|p| p.into_inner()) = settings;
	}

	pub fn setlists(&self) -> Arc<setlists::Catalog> {
		self.setlists.read().unwrap_or_else(|p| p.into_inner()).clone()
	}

	pub fn set_setlists(&self, catalog: setlists::Catalog) {
		*self.setlists.write().unwrap_or_else(|p| p.into_inner()) = Arc::new(catalog);
	}
}

/// Deletes leftovers from downloads that were interrupted (e.g. the app was closed mid-download).
fn clean_temp(paths: &Paths) {
	if let Ok(entries) = std::fs::read_dir(&paths.temp) {
		for entry in entries.flatten() {
			let path = entry.path();
			let _ = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
		}
	}
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
	tauri::Builder::default()
		.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
			if let Some(window) = app.get_webview_window("main") {
				let _ = window.unminimize();
				let _ = window.show();
				let _ = window.set_focus();
			}
		}))
		.plugin(tauri_plugin_window_state::Builder::default().build())
		.plugin(tauri_plugin_dialog::init())
		.plugin(tauri_plugin_opener::init())
		.plugin(tauri_plugin_process::init())
		.plugin(tauri_plugin_updater::Builder::new().build())
		.plugin(
			tauri_plugin_log::Builder::new()
				.level(log::LevelFilter::Info)
				.targets([
					tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Stdout),
					tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::LogDir { file_name: None }),
				])
				.max_file_size(5_000_000)
				.build(),
		)
		.setup(|app| {
			let handle = app.handle().clone();
			let paths = Paths::new(&handle)?;
			paths.ensure()?;
			clean_temp(&paths);

			let (settings, source) = settings::load(&paths.settings, &paths::electron_bridge_settings(&handle));
			log::info!("settings: {source}");

			let http = reqwest::Client::builder()
				.user_agent(format!("BridgeHero/{}", handle.package_info().version))
				.connect_timeout(Duration::from_secs(30))
				.gzip(true)
				.build()?;
			let db = Db::open(&paths.database)?;
			let bundled = setlists::Catalog::bundled();
			let catalog = setlists::Catalog::from_cache(&paths.setlist_cache, bundled.index.data_version).unwrap_or(bundled);

			let zoom = settings.zoom_factor;
			app.manage(AppState {
				downloads: DownloadQueue::new(paths.queue.clone()),
				paths,
				settings: RwLock::new(settings),
				encore: Encore::new(http.clone()),
				http,
				db,
				setlists: RwLock::new(Arc::new(catalog)),
				resolve_cancels: Mutex::new(HashMap::new()),
				update: update::UpdateState::default(),
				frontend_ready: AtomicBool::new(false),
			});

			if let Some(window) = app.get_webview_window("main") {
				let _ = window.set_zoom(zoom.clamp(0.3, 3.0));
				let events_window = window.clone();
				let was_maximized = Arc::new(AtomicBool::new(window.is_maximized().unwrap_or(false)));
				window.on_window_event(move |event| {
					if let WindowEvent::Resized(_) = event {
						let now = events_window.is_maximized().unwrap_or(false);
						if was_maximized.swap(now, std::sync::atomic::Ordering::SeqCst) != now {
							// Same event names the Electron build used ("minimized" meant "unmaximized").
							let _ = events_window.emit(if now { "maximized" } else { "minimized" }, ());
						}
					}
				});
			}

			tauri::async_runtime::spawn(setlists::refresh_from_remote(handle.clone()));
			if !cfg!(debug_assertions) {
				tauri::async_runtime::spawn(update::watch(handle));
			}
			Ok(())
		})
		.invoke_handler(tauri::generate_handler![
			commands::get_settings,
			commands::set_settings,
			commands::get_current_version,
			commands::get_platform,
			commands::is_maximized,
			commands::maximize,
			commands::minimize,
			commands::restore,
			commands::quit,
			commands::toggle_dev_tools,
			commands::show_open_dialog,
			commands::get_theme_colors,
			commands::open_url,
			commands::show_folder,
			commands::show_file,
			commands::download,
			commands::frontend_ready,
			update::get_update_available,
			update::get_update_version,
			update::retry_update,
			update::download_update,
			update::quit_and_install,
			setlists::setlists_get_games,
			setlists::setlists_get_songs,
			setlists::setlists_resolve,
			setlists::setlists_cancel,
			setlists::setlists_download,
			setlists::setlists_cancel_downloads,
			setlists::setlists_free_space,
			setlists::setlists_save_queue,
			setlists::setlists_load_queue,
			catalog::commands::catalog_scan,
			catalog::commands::catalog_cancel_scan,
			catalog::commands::catalog_get_charts,
			catalog::commands::catalog_get_chart,
			catalog::commands::catalog_get_stats,
			catalog::commands::catalog_get_charts_count,
			catalog::commands::catalog_update_chart,
			catalog::commands::catalog_get_distinct,
			catalog::commands::catalog_check_charts_exist,
			catalog::commands::catalog_delete_chart,
			catalog::commands::catalog_delete_charts,
			catalog::commands::catalog_find_duplicates,
			catalog::commands::catalog_erase_duplicates,
			catalog::commands::catalog_open_folder,
			art::commands::art_search_album_art,
			art::commands::art_download_image,
			art::commands::art_generate_background,
			art::commands::art_get_charts_missing_album_art,
			art::commands::art_get_charts_missing_background,
			art::commands::art_check_chart_assets,
			art::commands::art_batch_fetch_album_art,
			art::commands::art_batch_generate_backgrounds,
			art::commands::art_delete_background,
			art::commands::art_delete_album_art,
			art::commands::art_get_album_art_data_url,
			art::commands::art_get_background_data_url,
			art::commands::art_batch_delete_backgrounds,
			art::commands::art_batch_regenerate_backgrounds,
			tools::tools_status,
			tools::tools_install,
			issues::scan_issues,
			video::video_search_you_tube,
			video::video_search,
			video::video_get_info,
			video::video_download,
			video::video_download_from_url,
			video::video_select_local_file,
			video::video_import_local,
			video::video_cancel_download,
			video::video_check_tools,
			video::video_get_charts_missing_video,
			video::video_build_search_query,
			video::video_batch_download,
			video::video_delete_from_chart,
			lyrics::lyrics_search,
			lyrics::lyrics_get,
			lyrics::lyrics_get_by_id,
			lyrics::lyrics_download,
			lyrics::lyrics_get_charts_missing,
			lyrics::lyrics_batch_download,
			lyrics::lyrics_check_chart,
			lyrics::lyrics_delete,
			lyrics::lyrics_get_audio_path,
		])
		.build(tauri::generate_context!())
		.expect("error while building Bridge Hero")
		.run(|app, event| {
			// A downloaded update installs as the app closes, so the next launch is the new version.
			if let tauri::RunEvent::Exit = event {
				update::install_on_exit(app);
			}
		});
}
