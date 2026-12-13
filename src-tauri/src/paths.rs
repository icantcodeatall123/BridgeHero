use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

/// Locations of Bridge Hero's own data files.
#[derive(Debug, Clone)]
pub struct Paths {
	pub data: PathBuf,
	pub settings: PathBuf,
	pub temp: PathBuf,
	pub database: PathBuf,
	pub queue: PathBuf,
	/// The Setlists review queue (looked-up songs and the player's picks), kept across restarts and updates.
	pub setlist_queue: PathBuf,
	pub setlist_cache: PathBuf,
	pub tools: PathBuf,
}

impl Paths {
	pub fn new(app: &AppHandle) -> anyhow::Result<Self> {
		let data = app.path().app_data_dir()?;
		Ok(Self::at(&data))
	}

	pub fn at(data: &Path) -> Self {
		Paths {
			data: data.to_path_buf(),
			settings: data.join("settings.json"),
			temp: data.join("temp"),
			database: data.join("bridge-hero.db"),
			queue: data.join("download-queue.json"),
			setlist_queue: data.join("setlist-queue.json"),
			setlist_cache: data.join("setlists"),
			tools: data.join("tools"),
		}
	}

	pub fn ensure(&self) -> std::io::Result<()> {
		for dir in [&self.data, &self.temp, &self.setlist_cache, &self.tools] {
			std::fs::create_dir_all(dir)?;
		}
		Ok(())
	}
}

/// Candidate locations of the original Electron Bridge's `settings.json` (Electron's `userData` is `<config dir>/Bridge`).
pub fn electron_bridge_settings(app: &AppHandle) -> Vec<PathBuf> {
	let Ok(config) = app.path().config_dir() else { return Vec::new() };
	["Bridge", "bridge"].iter().map(|name| config.join(name).join("bridge_data").join("settings.json")).collect()
}
