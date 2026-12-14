//! The chart download queue: parallel downloads (1-4), automatic retry with backoff, persistence across restarts,
//! and `downloadQueueUpdate` events shaped like the original Electron `DownloadProgress`.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncWriteExt;

use crate::encore::file_url;
use crate::sanitize::{resolve_chart_folder_name, ChartFolderFields};
use crate::AppState;

/// Where a setlist (bulk) download goes, overriding the default library folder.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BulkTarget {
	/// The setlist folder chosen in settings when the download was queued. Must exist.
	pub root: PathBuf,
	/// Folder under `root` the chart folder is created in (e.g. `Guitar Hero III/DLC`).
	pub subfolder: PathBuf,
	pub game_id: String,
	/// Kept for saved queues. A destination that already exists is never an error now: the chart is skipped as already in
	/// the library, for every download.
	pub skip_existing: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueItem {
	pub md5: String,
	pub has_video_background: bool,
	pub chart: ChartFolderFields,
	#[serde(default)]
	pub target: Option<BulkTarget>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
	pub md5: String,
	pub chart: ChartFolderFields,
	pub header: String,
	pub body: String,
	pub percent: Option<f64>,
	#[serde(rename = "type")]
	pub kind: &'static str,
	pub is_path: bool,
}

/// The `Download` message from the frontend (download.interface.ts).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRequest {
	pub action: String,
	pub md5: String,
	pub has_video_background: Option<bool>,
	pub chart: Option<ChartFolderFields>,
}

#[derive(Default)]
struct QueueState {
	waiting: VecDeque<QueueItem>,
	retry: VecDeque<QueueItem>,
	running: HashMap<String, (QueueItem, Arc<AtomicBool>)>,
	errored: HashMap<String, QueueItem>,
}

impl QueueState {
	fn contains(&self, md5: &str) -> bool {
		self.waiting.iter().any(|i| i.md5 == md5)
			|| self.retry.iter().any(|i| i.md5 == md5)
			|| self.running.contains_key(md5)
			|| self.errored.contains_key(md5)
	}
}

pub struct DownloadQueue {
	state: Mutex<QueueState>,
	queue_file: PathBuf,
}

/// A failure the user sees in the download list.
#[derive(Debug)]
struct Failure {
	header: String,
	body: String,
	is_path: bool,
	retryable: bool,
}

impl Failure {
	fn new(header: impl Into<String>, body: impl Into<String>) -> Self {
		Failure { header: header.into(), body: body.into(), is_path: false, retryable: false }
	}
	fn retryable(mut self) -> Self {
		self.retryable = true;
		self
	}
}

enum Outcome {
	Done(PathBuf),
	AlreadyExists(PathBuf),
	Canceled,
}

impl DownloadQueue {
	pub fn new(queue_file: PathBuf) -> Self {
		DownloadQueue { state: Mutex::new(QueueState::default()), queue_file }
	}

	fn lock(&self) -> std::sync::MutexGuard<'_, QueueState> {
		self.state.lock().unwrap_or_else(|p| p.into_inner())
	}

	/// Adds charts to the queue (skipping any already queued) and starts as many as the concurrency allows.
	/// Returns how many were added.
	pub fn add_many(&self, app: &AppHandle, items: Vec<QueueItem>) -> usize {
		let mut added = Vec::new();
		{
			let mut state = self.lock();
			for item in items {
				if !state.contains(&item.md5) && !added.iter().any(|a: &QueueItem| a.md5 == item.md5) {
					added.push(item.clone());
					state.waiting.push_back(item);
				}
			}
		}
		for item in &added {
			emit(app, item, "Waiting for other downloads to finish...", "", Some(0.0), "good", false);
		}
		self.persist();
		self.pump(app);
		added.len()
	}

	pub fn handle_request(&self, app: &AppHandle, request: DownloadRequest) {
		match request.action.as_str() {
			"add" => {
				if let Some(chart) = request.chart {
					self.add_many(
						app,
						vec![QueueItem { md5: request.md5, has_video_background: request.has_video_background.unwrap_or(false), chart, target: None }],
					);
				}
			}
			"retry" => self.retry(app, &request.md5),
			"remove" => self.remove(app, &request.md5),
			other => log::warn!("unknown download action {other}"),
		}
	}

	pub fn remove(&self, app: &AppHandle, md5: &str) {
		{
			let mut state = self.lock();
			if let Some((_, cancel)) = state.running.remove(md5) {
				cancel.store(true, Ordering::SeqCst);
			}
			state.waiting.retain(|i| i.md5 != md5);
			state.retry.retain(|i| i.md5 != md5);
			state.errored.remove(md5);
		}
		emit_removed(app, md5);
		self.persist();
		self.pump(app);
	}

	/// Cancels every waiting and running download (used by "cancel setlist download").
	pub fn remove_where(&self, app: &AppHandle, predicate: impl Fn(&QueueItem) -> bool) -> usize {
		let md5s: Vec<String> = {
			let state = self.lock();
			state
				.waiting
				.iter()
				.chain(state.retry.iter())
				.chain(state.running.values().map(|(i, _)| i))
				.chain(state.errored.values())
				.filter(|i| predicate(i))
				.map(|i| i.md5.clone())
				.collect()
		};
		for md5 in &md5s {
			self.remove(app, md5);
		}
		md5s.len()
	}

	pub fn retry(&self, app: &AppHandle, md5: &str) {
		{
			let mut state = self.lock();
			if let Some(item) = state.errored.remove(md5) {
				state.retry.push_back(item);
			}
		}
		self.persist();
		self.pump(app);
	}

	/// Re-queues downloads that were pending when the app last closed.
	pub fn restore(&self, app: &AppHandle) {
		let Ok(text) = std::fs::read_to_string(&self.queue_file) else { return };
		match serde_json::from_str::<Vec<QueueItem>>(&text) {
			Ok(items) if !items.is_empty() => {
				log::info!("restoring {} queued downloads", items.len());
				self.add_many(app, items);
			}
			Ok(_) => {}
			Err(err) => log::warn!("ignoring unreadable download queue: {err}"),
		}
	}

	fn persist(&self) {
		let items: Vec<QueueItem> = {
			let state = self.lock();
			state.running.values().map(|(i, _)| i.clone()).chain(state.retry.iter().cloned()).chain(state.waiting.iter().cloned()).collect()
		};
		let tmp = self.queue_file.with_extension("json.tmp");
		let result = serde_json::to_vec(&items)
			.map_err(std::io::Error::other)
			.and_then(|bytes| std::fs::write(&tmp, bytes))
			.and_then(|_| std::fs::rename(&tmp, &self.queue_file));
		if let Err(err) = result {
			log::warn!("couldn't save the download queue: {err}");
		}
	}

	/// Starts more downloads if the concurrency setting went up.
	pub fn kick(&self, app: &AppHandle) {
		self.pump(app);
	}

	/// Starts queued downloads until the concurrency limit is reached.
	fn pump(&self, app: &AppHandle) {
		let concurrency = app.state::<AppState>().settings().concurrency();
		loop {
			let next = {
				let mut state = self.lock();
				if state.running.len() >= concurrency {
					None
				} else if let Some(item) = state.retry.pop_front().or_else(|| state.waiting.pop_front()) {
					let cancel = Arc::new(AtomicBool::new(false));
					state.running.insert(item.md5.clone(), (item.clone(), cancel.clone()));
					Some((item, cancel))
				} else {
					None
				}
			};
			let Some((item, cancel)) = next else { break };
			let app = app.clone();
			tauri::async_runtime::spawn(async move {
				let result = run_with_retries(&app, &item, &cancel).await;
				let queue = &app.state::<AppState>().downloads;
				let was_current = {
					let mut state = queue.lock();
					// Only act if this run wasn't removed/canceled meanwhile.
					match state.running.get(&item.md5) {
						Some((_, c)) if Arc::ptr_eq(c, &cancel) => {
							state.running.remove(&item.md5);
							if result.is_err() {
								state.errored.insert(item.md5.clone(), item.clone());
							}
							true
						}
						_ => false,
					}
				};
				if was_current {
					match result {
						Ok(Outcome::Done(path)) => {
							emit(&app, &item, "Download complete", &path.to_string_lossy(), Some(100.0), "done", true);
						}
						Ok(Outcome::AlreadyExists(path)) => {
							if item.target.is_some() {
								// Setlists count it as owned, so it shows as done there.
								emit(&app, &item, "Already in your library", &path.to_string_lossy(), Some(100.0), "done", true);
							} else {
								// A redundant download: drop it from the list instead of showing it as failed.
								emit_removed(&app, &item.md5);
							}
						}
						Ok(Outcome::Canceled) => {}
						Err(failure) => emit(&app, &item, &failure.header, &failure.body, None, "error", failure.is_path),
					}
					queue.persist();
				}
				queue.pump(&app);
			});
		}
	}
}

/// Tells the UI a download left the queue.
fn emit_removed(app: &AppHandle, md5: &str) {
	let _ = app.emit(
		"downloadQueueUpdate",
		DownloadProgress {
			md5: md5.to_string(),
			chart: ChartFolderFields::default(),
			header: String::new(),
			body: String::new(),
			percent: None,
			kind: "cancel",
			is_path: false,
		},
	);
}

fn emit(app: &AppHandle, item: &QueueItem, header: &str, body: &str, percent: Option<f64>, kind: &'static str, is_path: bool) {
	let _ = app.emit(
		"downloadQueueUpdate",
		DownloadProgress {
			md5: item.md5.clone(),
			chart: item.chart.clone(),
			header: header.to_string(),
			body: body.to_string(),
			percent,
			kind,
			is_path,
		},
	);
}

/// Emits progress at most every 100ms (and always for the final value).
struct Throttle {
	last: Option<Instant>,
}

impl Throttle {
	fn ready(&mut self) -> bool {
		let now = Instant::now();
		if self.last.is_none_or(|l| now.duration_since(l) >= Duration::from_millis(100)) {
			self.last = Some(now);
			true
		} else {
			false
		}
	}
}

async fn run_with_retries(app: &AppHandle, item: &QueueItem, cancel: &Arc<AtomicBool>) -> Result<Outcome, Failure> {
	const BACKOFF_SECS: [u64; 3] = [2, 5, 15];
	let mut attempt = 0;
	loop {
		match run_download(app, item, cancel).await {
			Err(failure) if failure.retryable && attempt < BACKOFF_SECS.len() => {
				let wait = BACKOFF_SECS[attempt];
				attempt += 1;
				log::warn!("download {} failed ({}: {}); retry {attempt} in {wait}s", item.md5, failure.header, failure.body);
				for remaining in (1..=wait).rev() {
					if cancel.load(Ordering::SeqCst) {
						return Ok(Outcome::Canceled);
					}
					emit(app, item, &format!("{} — retrying in {remaining}s (attempt {}/{})", failure.header, attempt + 1, BACKOFF_SECS.len() + 1), &failure.body, None, "good", false);
					tokio::time::sleep(Duration::from_secs(1)).await;
				}
			}
			other => return other,
		}
	}
}

async fn run_download(app: &AppHandle, item: &QueueItem, cancel: &Arc<AtomicBool>) -> Result<Outcome, Failure> {
	let state = app.state::<AppState>();
	let settings = state.settings();

	// 1. Destination
	emit(app, item, "Checking library path...", "", None, "good", false);
	let folder = match &item.target {
		Some(target) => {
			if !target.root.is_dir() {
				return Err(Failure::new("Setlist folder not found", target.root.to_string_lossy()));
			}
			let folder = target.root.join(&target.subfolder);
			std::fs::create_dir_all(&folder).map_err(|e| Failure::new("Failed to create the game folder", format!("{}: {e}", folder.display())))?;
			folder
		}
		None => settings
			.default_library_path()
			.ok_or_else(|| Failure::new("Library folder not specified", "Please go to the settings to set your library folder."))?,
	};
	check_writable(&folder).map_err(|e| Failure::new("Failed to access library folder", e))?;

	let relative = resolve_chart_folder_name(&settings.chart_folder_name, &item.chart) + if settings.is_sng { ".sng" } else { "" };
	let destination = folder.join(&relative);
	if destination.exists() {
		// Already in the library: nothing to download, and not a failure.
		record(app, item, &destination);
		return Ok(Outcome::AlreadyExists(destination));
	}
	if cancel.load(Ordering::SeqCst) {
		return Ok(Outcome::Canceled);
	}

	// 2. Download the .sng to a temp file
	let temp_base = state.paths.temp.join(uuid::Uuid::new_v4().to_string());
	let temp_sng = temp_base.with_extension("sng");
	let _cleanup = TempCleanup(vec![temp_sng.clone(), temp_base.clone()]);
	let no_video = item.has_video_background && !settings.download_videos;
	let response = state
		.http
		.get(file_url(&item.md5, no_video))
		.timeout(Duration::from_secs(60 * 60))
		.send()
		.await
		.map_err(|e| Failure::new("Failed to download the chart file", e.to_string()).retryable())?;
	let status = response.status();
	if !status.is_success() {
		let failure = Failure::new("Failed to download the chart file", format!("Response code {}: {}", status.as_u16(), status.canonical_reason().unwrap_or("")));
		return Err(if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS { failure.retryable() } else { failure });
	}
	let total = response.content_length().filter(|&n| n > 0);
	let mut file = tokio::fs::File::create(&temp_sng).await.map_err(|e| Failure::new("Failed to create a temporary file", e.to_string()))?;
	let mut stream = response.bytes_stream();
	let mut downloaded: u64 = 0;
	let mut throttle = Throttle { last: None };
	loop {
		let next = tokio::time::timeout(Duration::from_secs(60), stream.next())
			.await
			.map_err(|_| Failure::new("Download stalled", "No data received for 60 seconds.").retryable())?;
		let Some(chunk) = next else { break };
		let chunk = chunk.map_err(|e| Failure::new("Download interrupted", e.to_string()).retryable())?;
		if cancel.load(Ordering::SeqCst) {
			return Ok(Outcome::Canceled);
		}
		file.write_all(&chunk).await.map_err(|e| Failure::new("Failed to write the chart file", e.to_string()))?;
		downloaded += chunk.len() as u64;
		if throttle.ready() {
			let percent = total.map(|t| (downloaded as f64 * 90.0 / t as f64).min(90.0));
			let label = match total {
				Some(t) => format!("Downloading... ({:.1}%)", downloaded as f64 * 100.0 / t as f64),
				None => format!("Downloading... ({:.1} MB)", downloaded as f64 / 1e6),
			};
			emit(app, item, &label, "", percent.map(|p| (p * 10.0).round() / 10.0), "good", false);
		}
	}
	file.flush().await.map_err(|e| Failure::new("Failed to write the chart file", e.to_string()))?;
	drop(file);
	if let Some(t) = total
		&& downloaded != t {
			return Err(Failure::new("Download incomplete", format!("Received {downloaded} of {t} bytes.")).retryable());
		}

	// 3. Extract (folder mode) and move into place
	let staged = if settings.is_sng {
		temp_sng.clone()
	} else {
		let app2 = app.clone();
		let item2 = item.clone();
		let cancel2 = cancel.clone();
		let (src, dst) = (temp_sng.clone(), temp_base.clone());
		let finished = tokio::task::spawn_blocking(move || {
			let mut throttle = Throttle { last: None };
			sng::extract_to_dir(&src, &dst, true, &mut |done, total| {
				if throttle.ready() && total > 0 {
					let p = 90.0 + done as f64 * 10.0 / total as f64;
					emit(&app2, &item2, "Extracting chart files...", "", Some((p * 10.0).round() / 10.0), "good", false);
				}
				!cancel2.load(Ordering::SeqCst)
			})
		})
		.await
		.map_err(|e| Failure::new("Failed to extract the chart", e.to_string()))?
		.map_err(|e| Failure::new("Failed to extract the chart", e.to_string()))?;
		if !finished {
			return Ok(Outcome::Canceled);
		}
		temp_base.clone()
	};
	if cancel.load(Ordering::SeqCst) {
		return Ok(Outcome::Canceled);
	}

	emit(app, item, "Moving chart to library folder...", "", Some(100.0), "good", false);
	if destination.exists() {
		// Another download put it there meanwhile: the temp copy is dropped by `_cleanup`.
		record(app, item, &destination);
		return Ok(Outcome::AlreadyExists(destination));
	}
	let (staged2, destination2) = (staged.clone(), destination.clone());
	tokio::task::spawn_blocking(move || move_path(&staged2, &destination2))
		.await
		.map_err(|e| Failure::new("Failed to move chart to library folder", e.to_string()))?
		.map_err(|e| Failure::new("Failed to move chart to library folder", e.to_string()))?;

	record(app, item, &destination);
	Ok(Outcome::Done(destination))
}

fn record(app: &AppHandle, item: &QueueItem, destination: &Path) {
	let game = item.target.as_ref().map(|t| t.game_id.as_str());
	if let Err(err) = app.state::<AppState>().db.record_download(&item.md5, &destination.to_string_lossy(), game) {
		log::warn!("couldn't record download in ledger: {err}");
	}
}

fn check_writable(folder: &Path) -> Result<(), String> {
	if !folder.is_dir() {
		return Err(format!("{} is not a folder or doesn't exist", folder.display()));
	}
	let probe = folder.join(format!(".bridgehero-write-test-{}", uuid::Uuid::new_v4()));
	std::fs::write(&probe, b"").map_err(|e| format!("{}: {e}", folder.display()))?;
	let _ = std::fs::remove_file(&probe);
	Ok(())
}

/// Removes temporary files/folders when a download ends, however it ends.
struct TempCleanup(Vec<PathBuf>);

impl Drop for TempCleanup {
	fn drop(&mut self) {
		for path in &self.0 {
			if path.is_dir() {
				let _ = std::fs::remove_dir_all(path);
			} else if path.exists() {
				let _ = std::fs::remove_file(path);
			}
		}
	}
}

/// Moves a file or folder, falling back to copy + delete across drives.
pub fn move_path(from: &Path, to: &Path) -> std::io::Result<()> {
	if let Some(parent) = to.parent() {
		std::fs::create_dir_all(parent)?;
	}
	match std::fs::rename(from, to) {
		Ok(()) => Ok(()),
		Err(_) => {
			copy_recursive(from, to).inspect_err(|_| {
				let _ = if to.is_dir() { std::fs::remove_dir_all(to) } else { std::fs::remove_file(to) };
			})?;
			if from.is_dir() { std::fs::remove_dir_all(from) } else { std::fs::remove_file(from) }
		}
	}
}

fn copy_recursive(from: &Path, to: &Path) -> std::io::Result<()> {
	if from.is_dir() {
		std::fs::create_dir_all(to)?;
		for entry in std::fs::read_dir(from)? {
			let entry = entry?;
			copy_recursive(&entry.path(), &to.join(entry.file_name()))?;
		}
		Ok(())
	} else {
		std::fs::copy(from, to).map(|_| ())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn move_path_moves_folders() {
		let dir = tempfile::tempdir().unwrap();
		let src = dir.path().join("a");
		std::fs::create_dir_all(src.join("sub")).unwrap();
		std::fs::write(src.join("sub/f.txt"), b"x").unwrap();
		let dst = dir.path().join("deep/b");
		move_path(&src, &dst).unwrap();
		assert!(!src.exists());
		assert_eq!(std::fs::read(dst.join("sub/f.txt")).unwrap(), b"x");
	}

	#[test]
	fn copy_recursive_copies_tree() {
		let dir = tempfile::tempdir().unwrap();
		let src = dir.path().join("a");
		std::fs::create_dir_all(src.join("x/y")).unwrap();
		std::fs::write(src.join("x/y/z.bin"), [1, 2, 3]).unwrap();
		copy_recursive(&src, &dir.path().join("c")).unwrap();
		assert_eq!(std::fs::read(dir.path().join("c/x/y/z.bin")).unwrap(), [1, 2, 3]);
	}

	#[test]
	fn writable_check() {
		let dir = tempfile::tempdir().unwrap();
		assert!(check_writable(dir.path()).is_ok());
		assert!(check_writable(&dir.path().join("missing")).is_err());
		assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0, "probe file is cleaned up");
	}

	#[test]
	fn queue_item_round_trips() {
		let item = QueueItem {
			md5: "m".into(),
			has_video_background: true,
			chart: ChartFolderFields { name: "n".into(), ..Default::default() },
			target: Some(BulkTarget { root: PathBuf::from("D:/x"), subfolder: PathBuf::from("Guitar Hero III"), game_id: "gh3".into(), skip_existing: true }),
		};
		let back: QueueItem = serde_json::from_str(&serde_json::to_string(&item).unwrap()).unwrap();
		assert_eq!(back.target, item.target);
	}
}
