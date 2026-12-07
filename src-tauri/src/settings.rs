use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryFolder {
	pub path: String,
	pub is_default: bool,
}

/// Bridge Hero's user settings. Field names match the TypeScript `Settings` interface (src-shared/Settings.ts).
/// Unknown keys are preserved in `extra` so a newer/older frontend never loses data.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
	pub download_videos: bool,
	pub theme: String,
	pub custom_theme: Option<Value>,
	pub custom_theme_path: Option<String>,
	/// Deprecated single library folder (migrated into `library_folders` by the frontend).
	#[serde(skip_serializing_if = "Option::is_none")]
	pub library_path: Option<String>,
	pub library_folders: Vec<LibraryFolder>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub issue_scan_path: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub spreadsheet_output_path: Option<String>,
	pub chart_folder_name: String,
	pub is_sng: bool,
	pub is_compact_table: bool,
	pub visible_columns: Vec<String>,
	pub zoom_factor: f64,
	pub instrument: Option<String>,
	pub difficulty: Option<String>,
	pub volume: f64,

	/// How many charts download at the same time (1-4).
	pub download_concurrency: u8,
	/// Where setlist downloads go. `None` = the default library folder.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub setlist_folder: Option<String>,
	/// Put each game's DLC in a `DLC` subfolder of the game folder.
	pub setlist_dlc_subfolder: bool,
	/// Prefer community "Full Band" upgrades of official rips when they exist.
	pub setlist_prefer_full_band: bool,
	/// Allow picking the same song from a different official game when the game's own rip is missing.
	pub setlist_allow_other_official: bool,
	/// Allow picking a custom (community) chart when no official chart exists.
	pub setlist_allow_custom: bool,
	/// Skip songs already in your library from a different chart.
	pub setlist_skip_owned_songs: bool,

	#[serde(flatten)]
	pub extra: Map<String, Value>,
}

impl Default for Settings {
	fn default() -> Self {
		Settings {
			download_videos: true,
			theme: "headliner".into(),
			custom_theme: None,
			custom_theme_path: None,
			library_path: None,
			library_folders: Vec::new(),
			issue_scan_path: None,
			spreadsheet_output_path: None,
			chart_folder_name: "{artist} - {name} ({charter})".into(),
			is_sng: false,
			is_compact_table: false,
			visible_columns: vec!["artist".into(), "album".into(), "genre".into(), "year".into()],
			zoom_factor: 1.0,
			instrument: Some("guitar".into()),
			difficulty: None,
			volume: 50.0,
			download_concurrency: 2,
			setlist_folder: None,
			setlist_dlc_subfolder: true,
			setlist_prefer_full_band: false,
			setlist_allow_other_official: true,
			setlist_allow_custom: true,
			setlist_skip_owned_songs: true,
			extra: Map::new(),
		}
	}
}

impl Settings {
	/// The folder downloads go to: the default library folder, else the first one, else the legacy `libraryPath`.
	pub fn default_library_path(&self) -> Option<PathBuf> {
		self.library_folders
			.iter()
			.find(|f| f.is_default)
			.or_else(|| self.library_folders.first())
			.map(|f| PathBuf::from(&f.path))
			.or_else(|| self.library_path.as_ref().map(PathBuf::from))
			.filter(|p| !p.as_os_str().is_empty())
	}

	pub fn setlist_root(&self) -> Option<PathBuf> {
		self.setlist_folder
			.as_ref()
			.filter(|p| !p.trim().is_empty())
			.map(PathBuf::from)
			.or_else(|| self.default_library_path())
	}

	pub fn concurrency(&self) -> usize {
		self.download_concurrency.clamp(1, 4) as usize
	}

	fn sanitized(mut self) -> Self {
		self.download_concurrency = self.download_concurrency.clamp(1, 4);
		if !self.zoom_factor.is_finite() || self.zoom_factor <= 0.0 {
			self.zoom_factor = 1.0;
		}
		// One-time move from Bridge's old default theme to Bridge Hero's. A theme picked later is left alone.
		if !self.extra.contains_key(THEME_MIGRATED) {
			if self.theme == "dark" {
				self.theme = "headliner".into();
			}
			self.extra.insert(THEME_MIGRATED.into(), Value::Bool(true));
		}
		// The first house themes were renamed with the stage redesign; carry their users across.
		match self.theme.as_str() {
			"marquee" => self.theme = "headliner".into(),
			"matinee" => self.theme = "soundcheck".into(),
			_ => {}
		}
		self
	}
}

const THEME_MIGRATED: &str = "bridgeHeroThemeMigrated";

/// Loads settings from `path`. If it doesn't exist, imports from the first existing Electron Bridge settings file.
/// Returns the settings and a note describing where they came from.
pub fn load(path: &Path, import_candidates: &[PathBuf]) -> (Settings, String) {
	match std::fs::read_to_string(path) {
		Ok(text) => match serde_json::from_str::<Settings>(&text) {
			Ok(settings) => return (settings.sanitized(), "loaded".into()),
			Err(err) => {
				// Keep the unreadable file for inspection rather than silently overwriting it.
				let backup = path.with_extension("json.corrupt");
				let _ = std::fs::copy(path, &backup);
				log::error!("settings.json is invalid ({err}); using defaults. A copy was kept at {}", backup.display());
				return (Settings::default(), format!("invalid settings ({err}); defaults used"));
			}
		},
		Err(err) if err.kind() != std::io::ErrorKind::NotFound => {
			log::error!("could not read settings.json: {err}");
			return (Settings::default(), format!("unreadable settings ({err}); defaults used"));
		}
		Err(_) => {}
	}
	for candidate in import_candidates {
		if let Ok(text) = std::fs::read_to_string(candidate)
			&& let Ok(settings) = serde_json::from_str::<Settings>(&text) {
				let settings = settings.sanitized();
				let _ = save(path, &settings);
				return (settings, format!("imported from {}", candidate.display()));
			}
	}
	let settings = Settings::default();
	let _ = save(path, &settings);
	(settings, "defaults".into())
}

/// Atomically writes settings to `path`.
pub fn save(path: &Path, settings: &Settings) -> std::io::Result<()> {
	if let Some(parent) = path.parent() {
		std::fs::create_dir_all(parent)?;
	}
	let tmp = path.with_extension("json.tmp");
	std::fs::write(&tmp, serde_json::to_vec_pretty(settings)?)?;
	std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn round_trips_electron_settings_and_keeps_unknown_keys() {
		let electron = r#"{
			"downloadVideos": false, "theme": "nord", "customTheme": null, "customThemePath": null,
			"libraryFolders": [{"path": "D:/Songs", "isDefault": true}], "chartFolderName": "{artist}/{name}",
			"isSng": true, "isCompactTable": true, "visibleColumns": ["artist"], "zoomFactor": 1.2,
			"instrument": null, "difficulty": "expert", "volume": 30, "somethingNew": {"a": 1}
		}"#;
		let s: Settings = serde_json::from_str(electron).unwrap();
		assert!(!s.download_videos);
		assert_eq!(s.theme, "nord", "a chosen theme survives the migration");
		assert_eq!(s.default_library_path().unwrap(), PathBuf::from("D:/Songs"));
		assert_eq!(s.download_concurrency, 2, "new fields get defaults");
		assert_eq!(s.extra.get("somethingNew").unwrap()["a"], 1);
		let back: Value = serde_json::to_value(&s).unwrap();
		assert_eq!(back["somethingNew"]["a"], 1);
		assert_eq!(back["instrument"], Value::Null);
		assert!(back.get("libraryPath").is_none(), "undefined stays undefined like JSON.stringify");
	}

	#[test]
	fn imports_from_electron_bridge_once() {
		let dir = tempfile::tempdir().unwrap();
		let ours = dir.path().join("ours/settings.json");
		let theirs = dir.path().join("Bridge/bridge_data/settings.json");
		std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
		std::fs::write(&theirs, r#"{"libraryFolders":[{"path":"E:/CH","isDefault":true}],"theme":"dim"}"#).unwrap();
		let (s, note) = load(&ours, std::slice::from_ref(&theirs));
		assert!(note.starts_with("imported"));
		assert_eq!(s.theme, "dim");
		assert!(ours.exists());
		// Second load reads our own file, not the import source.
		std::fs::write(&theirs, r#"{"theme":"winter"}"#).unwrap();
		let (s2, note2) = load(&ours, &[theirs]);
		assert_eq!(note2, "loaded");
		assert_eq!(s2.theme, "dim");
	}

	#[test]
	fn renamed_house_themes_carry_over() {
		let dir = tempfile::tempdir().unwrap();
		let ours = dir.path().join("settings.json");
		std::fs::write(&ours, r#"{"theme":"marquee","bridgeHeroThemeMigrated":true}"#).unwrap();
		assert_eq!(load(&ours, &[]).0.theme, "headliner");
		std::fs::write(&ours, r#"{"theme":"matinee","bridgeHeroThemeMigrated":true}"#).unwrap();
		assert_eq!(load(&ours, &[]).0.theme, "soundcheck");
		std::fs::write(&ours, r#"{"theme":"nord","bridgeHeroThemeMigrated":true}"#).unwrap();
		assert_eq!(load(&ours, &[]).0.theme, "nord");
	}

	#[test]
	fn corrupt_settings_are_backed_up_not_lost() {
		let dir = tempfile::tempdir().unwrap();
		let ours = dir.path().join("settings.json");
		std::fs::write(&ours, "{ not json").unwrap();
		let (s, note) = load(&ours, &[]);
		assert!(note.starts_with("invalid"));
		assert_eq!(s.theme, "headliner");
		assert!(dir.path().join("settings.json.corrupt").exists());
	}
}
