//! Setlist mode: curated song lists of Guitar Hero / Rock Band games, matched to Encore charts and downloaded in bulk.

pub mod matcher;
pub mod normalize;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use include_dir::{include_dir, Dir};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::download::{BulkTarget, QueueItem};
use crate::encore::ApiChart;
use crate::error::{AppError, CmdResult};
use crate::sanitize::resolve_chart_folder_name;
use crate::AppState;
use matcher::{choose, Candidate, MatchPolicy, SongQuery, Tier};

static BUNDLED: Dir = include_dir!("$CARGO_MANIFEST_DIR/data/setlists");

/// Where newer setlist data is published (the repository's copy of `data/setlists`).
const REMOTE_BASE: &str = "https://raw.githubusercontent.com/icantcodeatall123/BridgeHero/master/src-tauri/data/setlists";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DlcFrom {
	pub file: String,
	pub era: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameDef {
	pub id: String,
	pub name: String,
	pub folder: String,
	pub franchise: String,
	pub year: u32,
	pub developers: Vec<String>,
	pub icon: String,
	pub disc_icons: Vec<String>,
	pub dlc_icons: Vec<String>,
	#[serde(default)]
	pub dlc_from: Option<DlcFrom>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Index {
	pub data_version: u32,
	pub games: Vec<GameDef>,
	#[serde(default)]
	pub extra_official_icons: Vec<String>,
}

fn de_opt_i64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
	Ok(match Option::<Value>::deserialize(d)? {
		Some(Value::Number(n)) => n.as_i64(),
		Some(Value::String(s)) => s.trim().parse().ok(),
		_ => None,
	})
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Song {
	pub artist: String,
	pub title: String,
	#[serde(default, deserialize_with = "de_opt_i64")]
	pub year: Option<i64>,
	#[serde(default)]
	pub section: Option<String>,
	#[serde(default)]
	pub bonus: Option<bool>,
	#[serde(default)]
	pub pack: Option<String>,
	#[serde(default)]
	pub released: Option<String>,
	#[serde(default)]
	pub era: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameFile {
	pub id: String,
	#[serde(default)]
	pub name: String,
	#[serde(default)]
	pub sources: Vec<String>,
	#[serde(default)]
	pub disc: Vec<Song>,
	#[serde(default)]
	pub dlc: Vec<Song>,
}

/// All setlist data currently in use.
#[derive(Debug, Clone)]
pub struct Catalog {
	pub index: Index,
	pub files: HashMap<String, GameFile>,
	pub source: String,
}

impl Catalog {
	pub fn bundled() -> Self {
		let index: Index = BUNDLED
			.get_file("index.json")
			.and_then(|f| serde_json::from_slice(f.contents()).ok())
			.expect("bundled setlist index.json must be valid");
		let mut files = HashMap::new();
		for file in BUNDLED.files() {
			let name = file.path().file_name().and_then(|n| n.to_str()).unwrap_or("");
			if name == "index.json" || !name.ends_with(".json") {
				continue;
			}
			match serde_json::from_slice::<GameFile>(file.contents()) {
				Ok(game) => {
					files.insert(game.id.clone(), game);
				}
				Err(err) => log::error!("bundled setlist {name} is invalid: {err}"),
			}
		}
		Catalog { index, files, source: "bundled".into() }
	}

	/// Loads a newer copy previously downloaded into `dir`, if it's valid and newer than `self`.
	pub fn from_cache(dir: &std::path::Path, min_version: u32) -> Option<Self> {
		let index: Index = serde_json::from_slice(&std::fs::read(dir.join("index.json")).ok()?).ok()?;
		if index.data_version <= min_version {
			return None;
		}
		let mut files = HashMap::new();
		for id in required_files(&index) {
			let game: GameFile = serde_json::from_slice(&std::fs::read(dir.join(format!("{id}.json"))).ok()?).ok()?;
			files.insert(id, game);
		}
		Some(Catalog { index, files, source: format!("updated (v{})", index_version(dir)?) })
	}

	pub fn game(&self, id: &str) -> Option<&GameDef> {
		self.index.games.iter().find(|g| g.id == id)
	}

	pub fn disc_songs(&self, id: &str) -> &[Song] {
		self.files.get(id).map(|f| f.disc.as_slice()).unwrap_or(&[])
	}

	pub fn dlc_songs(&self, id: &str) -> Vec<Song> {
		let Some(game) = self.game(id) else { return Vec::new() };
		match &game.dlc_from {
			Some(from) => self
				.files
				.get(&from.file)
				.map(|f| f.dlc.iter().filter(|s| s.era.as_deref() == Some(from.era.as_str())).cloned().collect())
				.unwrap_or_default(),
			None => self.files.get(id).map(|f| f.dlc.clone()).unwrap_or_default(),
		}
	}

	pub fn official_icons(&self) -> HashSet<String> {
		self.index
			.games
			.iter()
			.flat_map(|g| g.disc_icons.iter().chain(g.dlc_icons.iter()))
			.chain(self.index.extra_official_icons.iter())
			.map(|i| i.to_lowercase())
			.collect()
	}
}

fn index_version(dir: &std::path::Path) -> Option<u32> {
	let index: Index = serde_json::from_slice(&std::fs::read(dir.join("index.json")).ok()?).ok()?;
	Some(index.data_version)
}

fn required_files(index: &Index) -> Vec<String> {
	let mut ids: Vec<String> = index.games.iter().map(|g| g.id.clone()).collect();
	for g in &index.games {
		if let Some(from) = &g.dlc_from
			&& !ids.contains(&from.file) {
				ids.push(from.file.clone());
			}
	}
	ids
}

/// Checks the repository for newer setlist data (at most once a day) and switches to it if valid.
pub async fn refresh_from_remote(app: AppHandle) {
	let state = app.state::<AppState>();
	let cache_dir = state.paths.setlist_cache.clone();
	let stamp = cache_dir.join(".last-check");
	let fresh = std::fs::metadata(&stamp)
		.and_then(|m| m.modified())
		.ok()
		.and_then(|t| t.elapsed().ok())
		.is_some_and(|age| age < Duration::from_secs(24 * 3600));
	if fresh {
		return;
	}
	let _ = std::fs::write(&stamp, b"");
	let current_version = state.setlists().index.data_version;
	let result: anyhow::Result<Option<Catalog>> = async {
		let index_text = state.http.get(format!("{REMOTE_BASE}/index.json")).timeout(Duration::from_secs(20)).send().await?.error_for_status()?.text().await?;
		let index: Index = serde_json::from_str(&index_text)?;
		if index.data_version <= current_version {
			return Ok(None);
		}
		let staging = cache_dir.join(".staging");
		let _ = std::fs::remove_dir_all(&staging);
		std::fs::create_dir_all(&staging)?;
		for id in required_files(&index) {
			let text = state.http.get(format!("{REMOTE_BASE}/{id}.json")).timeout(Duration::from_secs(60)).send().await?.error_for_status()?.text().await?;
			serde_json::from_str::<GameFile>(&text)?; // validate before keeping
			std::fs::write(staging.join(format!("{id}.json")), text)?;
		}
		std::fs::write(staging.join("index.json"), index_text)?;
		for entry in std::fs::read_dir(&staging)? {
			let entry = entry?;
			std::fs::rename(entry.path(), cache_dir.join(entry.file_name()))?;
		}
		let _ = std::fs::remove_dir_all(&staging);
		Ok(Catalog::from_cache(&cache_dir, current_version))
	}
	.await;
	match result {
		Ok(Some(catalog)) => {
			log::info!("setlist data updated to v{}", catalog.index.data_version);
			state.set_setlists(catalog);
			let _ = app.emit("setlistsUpdated", ());
		}
		Ok(None) => {}
		Err(err) => log::info!("setlist update check skipped: {err:#}"),
	}
}

// ---------- Commands ----------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSummary {
	#[serde(flatten)]
	pub game: GameDef,
	pub disc_count: usize,
	pub dlc_count: usize,
	pub downloaded_count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GamesResponse {
	pub games: Vec<GameSummary>,
	pub data_version: u32,
	pub data_source: String,
}

#[tauri::command]
pub fn setlists_get_games(state: State<'_, AppState>) -> CmdResult<GamesResponse> {
	let catalog = state.setlists();
	let downloaded: HashMap<String, usize> = state.db.with(|c| {
		let mut stmt = c.prepare("SELECT setlist_game, COUNT(*) FROM downloads WHERE setlist_game IS NOT NULL GROUP BY setlist_game")?;
		let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as usize)))?;
		rows.collect()
	})?;
	let games = catalog
		.index
		.games
		.iter()
		.map(|g| GameSummary {
			game: g.clone(),
			disc_count: catalog.disc_songs(&g.id).len(),
			dlc_count: catalog.dlc_songs(&g.id).len(),
			downloaded_count: downloaded.get(&g.id).copied().unwrap_or(0),
		})
		.collect();
	Ok(GamesResponse { games, data_version: catalog.index.data_version, data_source: catalog.source.clone() })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongsResponse {
	pub disc: Vec<Song>,
	pub dlc: Vec<Song>,
	pub sources: Vec<String>,
}

#[tauri::command]
pub fn setlists_get_songs(state: State<'_, AppState>, input: String) -> CmdResult<SongsResponse> {
	let catalog = state.setlists();
	let game = catalog.game(&input).ok_or_else(|| AppError::msg(format!("Unknown game {input}")))?;
	let mut sources = catalog.files.get(&game.id).map(|f| f.sources.clone()).unwrap_or_default();
	if let Some(from) = &game.dlc_from {
		sources.extend(catalog.files.get(&from.file).map(|f| f.sources.clone()).unwrap_or_default());
	}
	Ok(SongsResponse { disc: catalog.disc_songs(&input).to_vec(), dlc: catalog.dlc_songs(&input), sources })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSelection {
	pub game_id: String,
	pub disc: bool,
	pub dlc: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolveRequest {
	pub request_id: String,
	pub games: Vec<GameSelection>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum Part {
	Disc,
	Dlc,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedSong {
	pub key: String,
	pub game_id: String,
	pub part: Part,
	pub index: usize,
	pub artist: String,
	pub title: String,
	pub section: Option<String>,
	pub pack: Option<String>,
	/// "matched" (game's own rip), "fallback" (other official / custom), "missing", "owned" or "error".
	pub status: &'static str,
	pub tier: Option<Tier>,
	pub high_confidence: bool,
	pub chosen: Option<Candidate>,
	pub alternatives: Vec<Candidate>,
	pub size_bytes: Option<u64>,
	pub owned_path: Option<String>,
	pub error: Option<String>,
	/// Whether the review screen should start with this song checked.
	pub selected: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ResolveProgress<'a> {
	request_id: &'a str,
	done: usize,
	total: usize,
	current: String,
}

/// Normalized (artist, title) keys of songs already in the library catalog (empty until a library scan exists).
fn owned_song_keys(state: &AppState) -> HashSet<(String, String)> {
	let rows: rusqlite::Result<Vec<(String, String)>> = state.db.with(|c| {
		let exists: bool = c.query_row("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='charts'", [], |r| r.get::<_, i64>(0))? > 0;
		if !exists {
			return Ok(Vec::new());
		}
		let mut stmt = c.prepare("SELECT artist, name FROM charts")?;
		let rows = stmt.query_map([], |r| Ok((r.get::<_, Option<String>>(0)?.unwrap_or_default(), r.get::<_, Option<String>>(1)?.unwrap_or_default())))?;
		rows.collect()
	});
	rows.unwrap_or_default()
		.into_iter()
		.map(|(a, t)| (normalize::artist_key(&a).compact, normalize::title_key(&t).full))
		.collect()
}

async fn cached_search(state: &AppState, text: &str, per_page: u32) -> Result<Vec<ApiChart>, String> {
	let key = format!("search:{per_page}:{}", text.to_lowercase());
	if let Ok(Some(json)) = state.db.cache_get(&key, 24 * 3600)
		&& let Ok(rows) = serde_json::from_str::<Vec<ApiChart>>(&json) {
			return Ok(rows);
		}
	let rows = state.encore.search(text, per_page).await.map_err(|e| e.to_string())?;
	if let Ok(json) = serde_json::to_string(&rows) {
		let _ = state.db.cache_put(&key, &json);
	}
	Ok(rows)
}

async fn cached_size(state: &AppState, md5: &str, no_video: bool) -> Option<u64> {
	let key = format!("size:{md5}:{no_video}");
	if let Ok(Some(v)) = state.db.cache_get(&key, 30 * 24 * 3600)
		&& let Ok(n) = v.parse() {
			return Some(n);
		}
	let size = state.encore.file_size(md5, no_video).await?;
	let _ = state.db.cache_put(&key, &size.to_string());
	Some(size)
}

struct Job {
	game: GameDef,
	part: Part,
	index: usize,
	song: Song,
}

/// Where a game's charts go, relative to the setlist folder.
fn game_subfolder(game: &GameDef, part: Part, dlc_subfolder: bool) -> PathBuf {
	let mut p = PathBuf::from(crate::sanitize::sanitize_filename(&game.folder));
	if part == Part::Dlc && dlc_subfolder {
		p.push("DLC");
	}
	p
}

#[tauri::command]
pub async fn setlists_resolve(app: AppHandle, state: State<'_, AppState>, input: ResolveRequest) -> CmdResult<Vec<ResolvedSong>> {
	let catalog = state.setlists();
	let settings = state.settings();
	let cancel = Arc::new(AtomicBool::new(false));
	state.resolve_cancels.lock().unwrap_or_else(|p| p.into_inner()).insert(input.request_id.clone(), cancel.clone());

	let mut jobs = Vec::new();
	for sel in &input.games {
		let game = catalog.game(&sel.game_id).ok_or_else(|| AppError::msg(format!("Unknown game {}", sel.game_id)))?.clone();
		if sel.disc {
			for (i, s) in catalog.disc_songs(&game.id).iter().enumerate() {
				jobs.push(Job { game: game.clone(), part: Part::Disc, index: i, song: s.clone() });
			}
		}
		if sel.dlc {
			for (i, s) in catalog.dlc_songs(&game.id).into_iter().enumerate() {
				jobs.push(Job { game: game.clone(), part: Part::Dlc, index: i, song: s });
			}
		}
	}
	let total = jobs.len();
	let official = catalog.official_icons();
	let owned_songs = if settings.setlist_skip_owned_songs { owned_song_keys(&state) } else { HashSet::new() };
	let ledger = state.db.all_downloads().unwrap_or_default();
	let root = settings.setlist_root();
	let done = AtomicUsize::new(0);
	let last_emit = std::sync::Mutex::new(Instant::now() - Duration::from_secs(1));

	let state_ref: &AppState = &state;
	let results: Vec<ResolvedSong> = futures_util::stream::iter(jobs)
		.map(|job| {
			let (official, owned_songs, ledger, root, settings, cancel) = (&official, &owned_songs, &ledger, &root, &settings, &cancel);
			let (app, done, last_emit, request_id) = (&app, &done, &last_emit, &input.request_id);
			async move {
				let result = resolve_one(state_ref, &job, official, owned_songs, ledger, root.as_ref(), settings, cancel).await;
				let n = done.fetch_add(1, Ordering::SeqCst) + 1;
				let should_emit = {
					let mut last = last_emit.lock().unwrap_or_else(|p| p.into_inner());
					if n == total || last.elapsed() >= Duration::from_millis(150) {
						*last = Instant::now();
						true
					} else {
						false
					}
				};
				if should_emit {
					let _ = app.emit(
						"setlistResolveProgress",
						ResolveProgress { request_id, done: n, total, current: format!("{} — {}", job.song.artist, job.song.title) },
					);
				}
				result
			}
		})
		.buffer_unordered(6)
		.collect()
		.await;

	state.resolve_cancels.lock().unwrap_or_else(|p| p.into_inner()).remove(&input.request_id);
	if cancel.load(Ordering::SeqCst) {
		return Err(AppError::msg("Canceled"));
	}
	let mut results = results;
	// Keep setlist order: by game selection order, part, then index.
	let order: HashMap<&str, usize> = input.games.iter().enumerate().map(|(i, g)| (g.game_id.as_str(), i)).collect();
	results.sort_by_key(|r| (order.get(r.game_id.as_str()).copied().unwrap_or(usize::MAX), r.part == Part::Dlc, r.index));
	Ok(results)
}

#[allow(clippy::too_many_arguments)]
async fn resolve_one(
	state: &AppState,
	job: &Job,
	official: &HashSet<String>,
	owned_songs: &HashSet<(String, String)>,
	ledger: &HashMap<String, String>,
	root: Option<&PathBuf>,
	settings: &crate::settings::Settings,
	cancel: &AtomicBool,
) -> ResolvedSong {
	let game = &job.game;
	let mut out = ResolvedSong {
		key: format!("{}:{}:{}", game.id, if job.part == Part::Disc { "disc" } else { "dlc" }, job.index),
		game_id: game.id.clone(),
		part: job.part,
		index: job.index,
		artist: job.song.artist.clone(),
		title: job.song.title.clone(),
		section: job.song.section.clone(),
		pack: job.song.pack.clone(),
		status: "missing",
		tier: None,
		high_confidence: false,
		chosen: None,
		alternatives: Vec::new(),
		size_bytes: None,
		owned_path: None,
		error: None,
		selected: false,
	};
	if cancel.load(Ordering::SeqCst) {
		out.status = "error";
		out.error = Some("Canceled".into());
		return out;
	}

	let game_icons: Vec<String> = match job.part {
		Part::Disc => game.disc_icons.clone(),
		Part::Dlc => game.dlc_icons.clone(),
	};
	let developers: Vec<String> = game.developers.iter().map(|d| d.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")).collect();
	let policy = MatchPolicy {
		game_icons: &game_icons,
		official_icons: official,
		developers: &developers,
		prefer_full_band: settings.setlist_prefer_full_band,
		allow_other_official: settings.setlist_allow_other_official,
		allow_custom: settings.setlist_allow_custom,
		wants_guitar: game.franchise == "Guitar Hero",
	};
	let query = SongQuery::new(&job.song.artist, &job.song.title);
	let core_title = normalize::title_key(&job.song.title);
	let base_title = if core_title.core.is_empty() { job.song.title.clone() } else { strip_brackets(&job.song.title) };

	let mut charts = match cached_search(state, &format!("{} {}", base_title, job.song.artist), 50).await {
		Ok(rows) => rows,
		Err(err) => {
			out.status = "error";
			out.error = Some(err);
			return out;
		}
	};
	let mut outcome = choose(&query, &charts, &policy);
	if outcome.chosen.as_ref().is_none_or(|c| c.tier != Tier::Official)
		&& let Ok(more) = cached_search(state, &base_title, 100).await {
			charts.extend(more);
			outcome = choose(&query, &charts, &policy);
		}
	out.alternatives = outcome.alternatives;
	let Some(chosen) = outcome.chosen else {
		return out;
	};
	out.tier = Some(chosen.tier);
	out.high_confidence = chosen.high_confidence();
	out.status = if chosen.tier == Tier::Official { "matched" } else { "fallback" };
	out.selected = chosen.high_confidence();

	// Already have it?
	let no_video = chosen.chart.has_video_background && !settings.download_videos;
	if let Some(path) = ledger.get(&chosen.chart.md5).filter(|p| std::path::Path::new(p).exists()) {
		out.owned_path = Some(path.clone());
	} else if let Some(root) = root {
		let relative = resolve_chart_folder_name(&settings.chart_folder_name, &chosen.chart.folder_fields()) + if settings.is_sng { ".sng" } else { "" };
		let dest = root.join(game_subfolder(game, job.part, settings.setlist_dlc_subfolder)).join(relative);
		if dest.exists() {
			out.owned_path = Some(dest.to_string_lossy().into_owned());
		}
	}
	if out.owned_path.is_none() && !owned_songs.is_empty() {
		let key = (normalize::artist_key(&job.song.artist).compact, normalize::title_key(&job.song.title).full);
		if owned_songs.contains(&key) {
			out.owned_path = Some(String::from("(in your library)"));
		}
	}
	if out.owned_path.is_some() {
		out.status = "owned";
		out.selected = false;
	} else {
		out.size_bytes = cached_size(state, &chosen.chart.md5, no_video).await;
	}
	out.chosen = Some(chosen);
	out
}

fn strip_brackets(title: &str) -> String {
	let mut out = String::new();
	let mut depth = 0usize;
	for c in title.chars() {
		match c {
			'(' | '[' | '{' => depth += 1,
			')' | ']' | '}' if depth > 0 => depth -= 1,
			_ if depth == 0 => out.push(c),
			_ => {}
		}
	}
	let trimmed = out.split_whitespace().collect::<Vec<_>>().join(" ");
	if trimmed.is_empty() { title.to_string() } else { trimmed }
}

#[tauri::command]
pub fn setlists_cancel(state: State<'_, AppState>, input: String) {
	if let Some(flag) = state.resolve_cancels.lock().unwrap_or_else(|p| p.into_inner()).get(&input) {
		flag.store(true, Ordering::SeqCst);
	}
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadSelection {
	pub game_id: String,
	pub part: Part,
	pub chart: ApiChart,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadResponse {
	pub queued: usize,
	pub skipped: usize,
	pub folder: String,
}

#[tauri::command]
pub fn setlists_download(app: AppHandle, state: State<'_, AppState>, input: Vec<DownloadSelection>) -> CmdResult<DownloadResponse> {
	let settings = state.settings();
	let root = settings
		.setlist_root()
		.ok_or_else(|| AppError::msg("Choose a library folder (or a setlist folder) in Settings before downloading."))?;
	if !root.is_dir() {
		return Err(AppError::msg(format!("The setlist folder doesn't exist: {}", root.display())));
	}
	let catalog = state.setlists();
	let mut items = Vec::new();
	for sel in &input {
		let game = catalog.game(&sel.game_id).ok_or_else(|| AppError::msg(format!("Unknown game {}", sel.game_id)))?;
		items.push(QueueItem {
			md5: sel.chart.md5.clone(),
			has_video_background: sel.chart.has_video_background,
			chart: sel.chart.folder_fields(),
			target: Some(BulkTarget {
				root: root.clone(),
				subfolder: game_subfolder(game, sel.part, settings.setlist_dlc_subfolder),
				game_id: game.id.clone(),
				skip_existing: true,
			}),
		});
	}
	let requested = items.len();
	let queued = state.downloads.add_many(&app, items);
	Ok(DownloadResponse { queued, skipped: requested - queued, folder: root.to_string_lossy().into_owned() })
}

/// Cancels queued setlist downloads (for the given games, or all setlist downloads).
#[tauri::command]
pub fn setlists_cancel_downloads(app: AppHandle, state: State<'_, AppState>, input: Option<Vec<String>>) -> usize {
	state.downloads.remove_where(&app, |item| match (&item.target, &input) {
		(Some(t), Some(games)) => games.contains(&t.game_id),
		(Some(_), None) => true,
		(None, _) => false,
	})
}

/// Saves the Setlists review queue (an opaque JSON document owned by the frontend) so it survives restarts and updates.
/// `null` deletes it.
#[tauri::command]
pub fn setlists_save_queue(state: State<'_, AppState>, input: serde_json::Value) -> CmdResult<()> {
	let path = &state.paths.setlist_queue;
	if input.is_null() {
		let _ = std::fs::remove_file(path);
		return Ok(());
	}
	let tmp = path.with_extension("json.tmp");
	std::fs::write(&tmp, serde_json::to_vec(&input).map_err(|e| AppError::msg(e.to_string()))?).map_err(|e| AppError::msg(e.to_string()))?;
	std::fs::rename(&tmp, path).map_err(|e| AppError::msg(e.to_string()))?;
	Ok(())
}

/// The saved Setlists review queue, if there is one.
#[tauri::command]
pub fn setlists_load_queue(state: State<'_, AppState>) -> Option<serde_json::Value> {
	let text = std::fs::read_to_string(&state.paths.setlist_queue).ok()?;
	match serde_json::from_str(&text) {
		Ok(v) => Some(v),
		Err(err) => {
			log::warn!("ignoring an unreadable setlist queue: {err}");
			None
		}
	}
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FreeSpace {
	pub folder: Option<String>,
	pub free_bytes: Option<u64>,
}

#[tauri::command]
pub fn setlists_free_space(state: State<'_, AppState>) -> FreeSpace {
	let root = state.settings().setlist_root();
	let free_bytes = root.as_ref().and_then(|r| fs4::available_space(r).ok());
	FreeSpace { folder: root.map(|r| r.to_string_lossy().into_owned()), free_bytes }
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn bundled_index_is_consistent() {
		let catalog = Catalog::bundled();
		let mut ids = HashSet::new();
		for g in &catalog.index.games {
			assert!(ids.insert(g.id.clone()), "duplicate game id {}", g.id);
			assert!(!g.disc_icons.is_empty(), "{} needs disc icons", g.id);
			assert!(!g.folder.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']), "{} folder name must be a valid file name", g.id);
		}
		let official = catalog.official_icons();
		assert!(official.contains("gh3") && official.contains("rb3dlc") && official.contains("ghtv"));
	}

	#[test]
	fn every_bundled_song_file_parses_and_is_clean() {
		let catalog = Catalog::bundled();
		for (id, file) in &catalog.files {
			for song in file.disc.iter().chain(file.dlc.iter()) {
				assert!(!song.artist.trim().is_empty(), "{id}: empty artist for {:?}", song.title);
				assert!(!song.title.trim().is_empty(), "{id}: empty title for {:?}", song.artist);
			}
		}
	}

	#[test]
	fn strips_brackets_for_search_text() {
		assert_eq!(strip_brackets("Song (Live) [Remix]"), "Song");
		assert_eq!(strip_brackets("(Don't Fear) The Reaper"), "The Reaper");
		assert_eq!(strip_brackets("(Untitled)"), "(Untitled)");
	}

	#[test]
	fn dlc_subfolders() {
		let catalog = Catalog::bundled();
		let gh3 = catalog.game("gh3").unwrap();
		assert_eq!(game_subfolder(gh3, Part::Dlc, true), PathBuf::from("Guitar Hero III - Legends of Rock").join("DLC"));
		assert_eq!(game_subfolder(gh3, Part::Disc, true), PathBuf::from("Guitar Hero III - Legends of Rock"));
		assert_eq!(game_subfolder(gh3, Part::Dlc, false), PathBuf::from("Guitar Hero III - Legends of Rock"));
	}
}
