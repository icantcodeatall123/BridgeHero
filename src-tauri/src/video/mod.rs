//! Video Sync (port of VideoSyncHandler.ipc.ts and YouTubeService.ts): finds a background video for a chart with
//! yt-dlp (YouTube, Vimeo, Dailymotion, archive.org), downloads or imports it as the chart's `video.<ext>`, trims it
//! with ffmpeg, batch-downloads for charts without one, and deletes it. Types match video-sync.interface.ts.
//!
//! Downloads go to a private folder under the app's temp directory and are only then written into the chart through
//! [`ChartContainer`], so chart folders and `.sng` files both work and a chart never holds a partial download.

mod process;
mod ytdlp;

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use crate::catalog::{self, AssetFlag, CatalogFilter, ChartRecord};
use crate::chartfs::{ChartContainer, Edits};
use crate::db::Db;
use crate::error::{AppError, CmdResult};
use crate::tools::{self, Tool};
use crate::AppState;

use process::{ActiveJob, RunError};
use ytdlp::YouTubeSearchResult;

/// Extensions that count as a chart video (the catalog scanner's list, and the TS delete handler's).
const VIDEO_EXTS: [&str; 5] = ["mp4", "avi", "webm", "mkv", "mov"];
const YT_DLP_MISSING: &str = "Failed to run yt-dlp: yt-dlp was not found. Make sure yt-dlp is installed.";
const SEARCH_RESULTS: u32 = 10;
const BATCH_SEARCH_RESULTS: u32 = 3;
const DEFAULT_MISSING_LIMIT: i64 = 10_000;
/// Searches and info lookups that take longer than this are abandoned (the TS waited forever).
const QUERY_TIMEOUT: Duration = Duration::from_secs(120);
const TOOL_CHECK_TIMEOUT: Duration = Duration::from_secs(30);
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
const PROGRESS_EVENT: &str = "videoDownloadProgress";

// ---------------------------------------------------------------------------------------------------------------
// Types (video-sync.interface.ts / ipc.interface.ts)

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
	Downloading,
	Converting,
	Complete,
	Error,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoDownloadProgress {
	pub phase: Phase,
	pub percent: f64,
	pub message: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub video_id: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub chart_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoDownloadOptions {
	pub chart_id: i64,
	pub video_id: String,
	/// The chart folder or `.sng` file; when empty the chart's catalog path is used.
	#[serde(default)]
	pub output_path: Option<String>,
	#[serde(default)]
	pub trim_start: Option<f64>,
	/// Passed to ffmpeg as `-to` (an end timestamp), as the TS did.
	#[serde(default)]
	pub trim_end: Option<f64>,
	#[serde(default)]
	pub target_format: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadFromUrlInput {
	pub chart_id: i64,
	pub url: String,
	#[serde(default)]
	pub output_path: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportLocalInput {
	pub chart_id: i64,
	pub source_path: String,
	#[serde(default)]
	pub output_path: Option<String>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ToolsCheck {
	pub yt_dlp: bool,
	pub ffmpeg: bool,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MissingVideoChart {
	pub id: i64,
	pub name: String,
	pub artist: String,
	pub path: String,
	pub song_length: Option<i64>,
	pub suggested_query: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BatchError {
	pub chart_id: i64,
	pub error: String,
}

#[derive(Debug, Serialize, Default, PartialEq)]
pub struct BatchResult {
	pub success: u32,
	pub failed: u32,
	pub skipped: u32,
	pub errors: Vec<BatchError>,
}

impl BatchResult {
	fn fail(&mut self, chart_id: i64, error: String) {
		self.failed += 1;
		self.errors.push(BatchError { chart_id, error });
	}
}

#[derive(Debug, Serialize, PartialEq)]
pub struct DeleteResult {
	pub success: bool,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub error: Option<String>,
}

impl DeleteResult {
	fn failed(error: impl Into<String>) -> Self {
		DeleteResult { success: false, error: Some(error.into()) }
	}
}

// ---------------------------------------------------------------------------------------------------------------
// Chart files

/// Names a new chart video replaces: every `video.<ext>` except `keep` (so a chart doesn't end up with two videos).
fn replaced_names(keep: &str) -> Vec<String> {
	VIDEO_EXTS.iter().map(|e| format!("video.{e}")).filter(|n| !n.eq_ignore_ascii_case(keep)).collect()
}

/// Writes `source` into the chart as `name`, removing any other `video.<ext>`, in one edit.
fn replace_video(container: &ChartContainer, name: &str, source: &Path) -> anyhow::Result<()> {
	let mut edits = Edits::default();
	for old in replaced_names(name) {
		edits.remove(&old);
	}
	edits.put_file(name, source);
	container.edit(edits)
}

/// The TS delete rule: files whose lowercase name starts with `video` and ends with a video extension.
fn is_video_file(name: &str) -> bool {
	let lower = name.to_lowercase();
	lower.starts_with("video") && VIDEO_EXTS.iter().any(|e| lower.ends_with(&format!(".{e}")))
}

/// Removes every video file from the chart. Returns whether there was any.
fn delete_videos(container: &ChartContainer) -> anyhow::Result<bool> {
	let doomed: Vec<String> = container.list()?.into_iter().filter(|n| is_video_file(n)).collect();
	if doomed.is_empty() {
		return Ok(false);
	}
	let mut edits = Edits::default();
	for name in &doomed {
		edits.remove(name);
	}
	container.edit(edits)?;
	Ok(true)
}

/// What the commands return as "the output file": the video's path in a folder chart, or the `.sng` file itself.
fn location(container: &ChartContainer, name: &str) -> String {
	match container {
		ChartContainer::Folder(dir) => dir.join(name),
		ChartContainer::Sng(path) => path.clone(),
	}
	.to_string_lossy()
	.into_owned()
}

/// `video<.ext>` for an imported file: its own extension (lowercase), or `.mp4` when it has none (or a strange one).
fn import_name(source: &Path) -> String {
	let ext = source
		.extension()
		.and_then(|e| e.to_str())
		.map(str::to_lowercase)
		.filter(|e| !e.is_empty() && e.len() <= 8 && e.chars().all(|c| c.is_ascii_alphanumeric()))
		.unwrap_or_else(|| "mp4".into());
	format!("video.{ext}")
}

fn same_dir(a: &Path, b: &Path) -> bool {
	matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

/// Copies a local video into the chart (folder or `.sng`), replacing its current video.
fn import_video(chart_path: &Path, source: &Path, temp_root: &Path) -> anyhow::Result<String> {
	let container = ChartContainer::open(chart_path)?;
	let name = import_name(source);
	// A file picked from inside the chart folder could be removed by the edit before it is copied, so copy it out first.
	let inside = match &container {
		ChartContainer::Folder(dir) => source.parent().is_some_and(|parent| same_dir(parent, dir)),
		ChartContainer::Sng(_) => false,
	};
	let staging = if inside { Some(JobDir::create(temp_root)?) } else { None };
	let from = match &staging {
		Some(dir) => {
			let staged = dir.path().join(&name);
			std::fs::copy(source, &staged)?;
			staged
		}
		None => source.to_path_buf(),
	};
	replace_video(&container, &name, &from)?;
	Ok(location(&container, &name))
}

/// The chart to write into: `output_path` when given (as the TS did), else the catalog's path for `chart_id`.
fn chart_path(db: &Db, chart_id: i64, output_path: Option<&str>) -> Result<PathBuf, String> {
	if let Some(path) = output_path.filter(|p| !p.trim().is_empty()) {
		return Ok(PathBuf::from(path));
	}
	match catalog::get_chart(db, chart_id) {
		Ok(Some(chart)) => Ok(PathBuf::from(chart.path)),
		Ok(None) => Err(format!("Chart not found: {chart_id}")),
		Err(e) => Err(e.to_string()),
	}
}

/// A private working folder under the app's temp directory, deleted when dropped.
struct JobDir(PathBuf);

impl JobDir {
	fn create(temp_root: &Path) -> std::io::Result<Self> {
		let dir = temp_root.join(format!("video-{}", uuid::Uuid::new_v4()));
		std::fs::create_dir_all(&dir)?;
		Ok(JobDir(dir))
	}

	fn path(&self) -> &Path {
		&self.0
	}

	/// Deletes the folder, retrying for a few seconds: on Windows a just-killed process can hold its files briefly.
	async fn remove(&self) {
		for _ in 0..15 {
			match tokio::fs::remove_dir_all(&self.0).await {
				Ok(()) => return,
				Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
				Err(_) => tokio::time::sleep(Duration::from_millis(200)).await,
			}
		}
		log::warn!("couldn't delete {}; it will be removed on the next start", self.0.display());
	}
}

impl Drop for JobDir {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.0);
	}
}

// ---------------------------------------------------------------------------------------------------------------
// Catalog helpers

fn charts_missing_video(db: &Db, limit: i64) -> rusqlite::Result<Vec<MissingVideoChart>> {
	let filter = CatalogFilter {
		has_video: Some(false),
		limit: Some(limit),
		sort_by: Some("artist".into()),
		sort_direction: Some("asc".into()),
		..Default::default()
	};
	Ok(catalog::get_charts(db, &filter)?
		.into_iter()
		.map(|c| MissingVideoChart {
			suggested_query: ytdlp::build_search_query(&c.artist, &c.name),
			id: c.id,
			name: c.name,
			artist: c.artist,
			path: c.path,
			song_length: c.song_length,
		})
		.collect())
}

#[derive(Debug)]
enum BatchItem {
	Download(Box<ChartRecord>),
	Skip,
	Failed(String),
}

/// What batch download does with one chart ID: download, skip (it already has a video) or fail.
fn batch_item(db: &Db, chart_id: i64) -> BatchItem {
	match catalog::get_chart(db, chart_id) {
		Ok(Some(chart)) if chart.has_video => BatchItem::Skip,
		Ok(Some(chart)) => BatchItem::Download(Box::new(chart)),
		Ok(None) => BatchItem::Failed("Chart not found".into()),
		Err(e) => BatchItem::Failed(e.to_string()),
	}
}

// ---------------------------------------------------------------------------------------------------------------
// yt-dlp

fn yt_dlp_command(path: &Path) -> tokio::process::Command {
	let mut cmd = tools::tokio_command(path);
	// Ask yt-dlp's Python for UTF-8 so titles and error messages survive the trip on Windows.
	cmd.env("PYTHONIOENCODING", "utf-8");
	cmd
}

fn require_yt_dlp(state: &AppState) -> Result<PathBuf, String> {
	tools::find(state, Tool::YtDlp).ok_or_else(|| YT_DLP_MISSING.to_string())
}

async fn search_with(yt_dlp: &Path, query: &str, max_results: u32, source: &str) -> Result<Vec<YouTubeSearchResult>, String> {
	if query.trim().is_empty() {
		return Ok(Vec::new());
	}
	let mut cmd = yt_dlp_command(yt_dlp);
	cmd.args(ytdlp::search_args(query, source, max_results));
	let out = match tokio::time::timeout(QUERY_TIMEOUT, process::run(cmd, None, true, |_, _| {})).await {
		Err(_) => return Err("yt-dlp search failed: timed out".into()),
		Ok(Err(RunError::Spawn(e))) => return Err(format!("Failed to run yt-dlp: {e}. Make sure yt-dlp is installed.")),
		Ok(Err(e)) => return Err(format!("yt-dlp search failed: {e}")),
		Ok(Ok(out)) => out,
	};
	if !out.status.success() && out.stdout.trim().is_empty() {
		return Err(format!("yt-dlp search failed: {}", out.stderr.trim()));
	}
	Ok(ytdlp::parse_search_output(&out.stdout, source))
}

async fn search_videos(state: &AppState, query: &str, max_results: u32, source: &str) -> Result<Vec<YouTubeSearchResult>, String> {
	let yt_dlp = require_yt_dlp(state)?;
	search_with(&yt_dlp, query, max_results, source).await
}

/// Sends `videoDownloadProgress` events for one download.
struct Reporter {
	app: AppHandle,
	chart_id: i64,
	video_id: Option<String>,
}

impl Reporter {
	fn send(&self, phase: Phase, percent: f64, message: impl Into<String>) {
		let progress = VideoDownloadProgress { phase, percent, message: message.into(), video_id: self.video_id.clone(), chart_id: Some(self.chart_id) };
		let _ = self.app.emit(PROGRESS_EVENT, progress);
	}

	/// Reports `message` as an error event and returns it.
	fn fail(&self, message: String) -> String {
		self.send(Phase::Error, 0.0, message.clone());
		message
	}
}

struct Download {
	chart_id: i64,
	/// Sent with progress events (YouTube downloads only, as in the TS).
	video_id: Option<String>,
	/// What `videoCancelDownload` is called with: the video ID, or the URL for pasted links.
	key: String,
	url: String,
	format: &'static str,
	merge_format: &'static str,
	trim_start: Option<f64>,
	trim_end: Option<f64>,
	/// Map known YouTube failures to friendly messages.
	detailed_errors: bool,
	start_message: &'static str,
	chart_path: PathBuf,
}

impl Download {
	fn youtube(chart_id: i64, video_id: String, chart_path: PathBuf, merge_format: &'static str, trim: (Option<f64>, Option<f64>)) -> Self {
		Download {
			chart_id,
			key: video_id.clone(),
			url: ytdlp::youtube_url(&video_id),
			video_id: Some(video_id),
			format: ytdlp::YOUTUBE_FORMAT,
			merge_format,
			trim_start: trim.0,
			trim_end: trim.1,
			detailed_errors: true,
			start_message: "Starting download...",
			chart_path,
		}
	}

	fn from_url(chart_id: i64, url: String, chart_path: PathBuf) -> Self {
		Download {
			chart_id,
			key: url.clone(),
			url,
			video_id: None,
			format: ytdlp::URL_FORMAT,
			merge_format: "mp4",
			trim_start: None,
			trim_end: None,
			detailed_errors: false,
			start_message: "Starting download from URL...",
			chart_path,
		}
	}
}

enum Stop {
	Cancelled,
	Failed(String),
}

fn target_format(requested: Option<&str>) -> Result<&'static str, String> {
	match requested.unwrap_or("mp4") {
		"" | "mp4" => Ok("mp4"),
		"webm" => Ok("webm"),
		"avi" => Ok("avi"),
		other => Err(format!("Unsupported video format: {other}")),
	}
}

/// Downloads with yt-dlp into `work` (then trims with ffmpeg if asked); returns the file to put into the chart.
async fn fetch(state: &AppState, job: &Download, yt_dlp: &Path, active: &ActiveJob, work: &Path, report: &Reporter) -> Result<PathBuf, Stop> {
	let downloaded = work.join(format!("video.{}", job.merge_format));
	let ffmpeg = tools::find(state, Tool::Ffmpeg);
	let mut cmd = yt_dlp_command(yt_dlp);
	cmd.args(ytdlp::download_args(&job.url, job.format, job.merge_format, &downloaded, ffmpeg.as_deref()));
	let mut last_emit: Option<Instant> = None;
	let finished = process::run(cmd, Some(active.cancel_signal()), false, |_, line| {
		if let Some(percent) = ytdlp::parse_progress(line)
			&& last_emit.is_none_or(|t| t.elapsed() >= PROGRESS_INTERVAL)
		{
			last_emit = Some(Instant::now());
			report.send(Phase::Downloading, percent.min(99.0), format!("Downloading: {percent:.1}%"));
		}
	})
	.await
	.map_err(|e| match e {
		RunError::Cancelled => Stop::Cancelled,
		RunError::Spawn(e) => Stop::Failed(format!("Failed to run yt-dlp: {e}")),
		RunError::Io(e) => Stop::Failed(format!("Download failed: {e}")),
	})?;
	if active.is_cancelled() {
		return Err(Stop::Cancelled);
	}
	if !finished.status.success() {
		log::error!("yt-dlp error: {}", finished.stderr);
		return Err(Stop::Failed(ytdlp::error_message(&finished.stderr, job.detailed_errors)));
	}
	if !downloaded.is_file() {
		return Err(Stop::Failed("Download completed but file not found".into()));
	}
	if !ytdlp::needs_trim(job.trim_start, job.trim_end) {
		return Ok(downloaded);
	}

	report.send(Phase::Converting, 50.0, "Trimming video...");
	let Some(ffmpeg) = ffmpeg else {
		log::warn!("ffmpeg not found; keeping the untrimmed video");
		return Ok(downloaded);
	};
	let trimmed = work.join(format!("video_trimmed.{}", job.merge_format));
	let mut cmd = tools::tokio_command(&ffmpeg);
	cmd.args(ytdlp::trim_args(&downloaded, &trimmed, job.trim_start, job.trim_end));
	match process::run(cmd, Some(active.cancel_signal()), false, |_, _| {}).await {
		Ok(f) if f.status.success() && trimmed.is_file() => Ok(trimmed),
		Err(RunError::Cancelled) => Err(Stop::Cancelled),
		// Like the TS, a failed trim keeps the whole video instead of failing the download.
		Ok(f) => {
			log::warn!("ffmpeg trim failed, keeping the untrimmed video: {}", f.stderr.trim());
			Ok(downloaded)
		}
		Err(e) => {
			log::warn!("ffmpeg trim failed, keeping the untrimmed video: {e}");
			Ok(downloaded)
		}
	}
}

/// Downloads a video into a chart: progress events, cancellation, saving through [`ChartContainer`], and the
/// catalog's `hasVideo` flag. Returns the output location, or the error message (already sent as an error event).
async fn run_download(app: &AppHandle, state: &AppState, job: Download) -> Result<String, String> {
	let report = Reporter { app: app.clone(), chart_id: job.chart_id, video_id: job.video_id.clone() };
	let yt_dlp = require_yt_dlp(state).map_err(|e| report.fail(e))?;
	ChartContainer::open(&job.chart_path).map_err(|e| report.fail(format!("{e:#}")))?;
	let active = ActiveJob::register(&job.key).ok_or_else(|| "This video is already being downloaded".to_string())?;
	let work = JobDir::create(&state.paths.temp).map_err(|e| report.fail(format!("Couldn't create a temporary folder: {e}")))?;

	report.send(Phase::Downloading, 0.0, job.start_message);
	let file = match fetch(state, &job, &yt_dlp, &active, work.path(), &report).await {
		Ok(file) => file,
		Err(Stop::Cancelled) => {
			drop(active);
			work.remove().await;
			return Err(report.fail("Download cancelled".into()));
		}
		Err(Stop::Failed(message)) => return Err(report.fail(message)),
	};
	// From here on the download can't be cancelled (videoCancelDownload returns false).
	drop(active);

	report.send(Phase::Converting, 99.0, "Saving video...");
	let name = format!("video.{}", job.merge_format);
	let chart = job.chart_path.clone();
	let saved = tauri::async_runtime::spawn_blocking(move || -> anyhow::Result<String> {
		let container = ChartContainer::open(&chart)?;
		replace_video(&container, &name, &file)?;
		Ok(location(&container, &name))
	})
	.await;
	work.remove().await;
	let output = match saved {
		Ok(Ok(output)) => output,
		Ok(Err(e)) => return Err(report.fail(format!("Couldn't save the video into the chart: {e:#}"))),
		Err(e) => return Err(report.fail(format!("Couldn't save the video into the chart: {e}"))),
	};
	if let Err(e) = catalog::set_asset_flag(&state.db, job.chart_id, AssetFlag::Video, true) {
		log::warn!("couldn't mark chart {} as having a video: {e}", job.chart_id);
	}
	report.send(Phase::Complete, 100.0, "Complete");
	Ok(output)
}

async fn runs_ok(path: Option<PathBuf>, arg: &str) -> bool {
	let Some(path) = path else { return false };
	let mut cmd = tools::tokio_command(&path);
	cmd.arg(arg).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true);
	matches!(tokio::time::timeout(TOOL_CHECK_TIMEOUT, cmd.status()).await, Ok(Ok(status)) if status.success())
}

// ---------------------------------------------------------------------------------------------------------------
// Commands

#[tauri::command]
pub async fn video_search_you_tube(state: State<'_, AppState>, input: String) -> CmdResult<Vec<YouTubeSearchResult>> {
	search_videos(&state, &input, SEARCH_RESULTS, "youtube").await.map_err(AppError::msg)
}

/// `input` is `[query, source]` with source "youtube", "vimeo", "dailymotion" or "archive".
#[tauri::command]
pub async fn video_search(state: State<'_, AppState>, input: (String, String)) -> CmdResult<Vec<YouTubeSearchResult>> {
	let (query, source) = input;
	search_videos(&state, &query, SEARCH_RESULTS, &source).await.map_err(AppError::msg)
}

#[tauri::command]
pub async fn video_get_info(state: State<'_, AppState>, input: String) -> CmdResult<Option<YouTubeSearchResult>> {
	if !ytdlp::is_valid_video_id(&input) {
		return Err(AppError::msg(format!("Invalid video ID: {input}")));
	}
	let yt_dlp = require_yt_dlp(&state).map_err(AppError::msg)?;
	let mut cmd = yt_dlp_command(&yt_dlp);
	cmd.args(ytdlp::info_args(&input));
	let out = match tokio::time::timeout(QUERY_TIMEOUT, process::run(cmd, None, true, |_, _| {})).await {
		Err(_) => return Err(AppError::msg("Failed to get video info: timed out")),
		Ok(Err(RunError::Spawn(e))) => return Err(AppError::msg(format!("Failed to run yt-dlp: {e}"))),
		Ok(Err(e)) => return Err(AppError::msg(format!("Failed to get video info: {e}"))),
		Ok(Ok(out)) => out,
	};
	if !out.status.success() {
		return Err(AppError::msg(format!("Failed to get video info: {}", out.stderr.trim())));
	}
	ytdlp::parse_info_output(&out.stdout).map_err(AppError::msg)
}

#[tauri::command]
pub async fn video_download(app: AppHandle, state: State<'_, AppState>, input: VideoDownloadOptions) -> CmdResult<String> {
	if !ytdlp::is_valid_video_id(&input.video_id) {
		return Err(AppError::msg(format!("Invalid video ID: {}", input.video_id)));
	}
	let format = target_format(input.target_format.as_deref()).map_err(AppError::msg)?;
	let chart = chart_path(&state.db, input.chart_id, input.output_path.as_deref()).map_err(AppError::msg)?;
	let job = Download::youtube(input.chart_id, input.video_id, chart, format, (input.trim_start, input.trim_end));
	run_download(&app, &state, job).await.map_err(AppError::msg)
}

/// Downloads from any web link yt-dlp supports. Cancel it with `videoCancelDownload(url)`.
#[tauri::command]
pub async fn video_download_from_url(app: AppHandle, state: State<'_, AppState>, input: DownloadFromUrlInput) -> CmdResult<String> {
	let url = input.url.trim().to_string();
	if !ytdlp::is_web_url(&url) {
		return Err(AppError::msg("Please enter a web link starting with http:// or https://"));
	}
	let chart = chart_path(&state.db, input.chart_id, input.output_path.as_deref()).map_err(AppError::msg)?;
	run_download(&app, &state, Download::from_url(input.chart_id, url, chart)).await.map_err(AppError::msg)
}

#[tauri::command]
pub async fn video_select_local_file(app: AppHandle, window: WebviewWindow) -> CmdResult<Option<String>> {
	let (tx, rx) = tokio::sync::oneshot::channel();
	app.dialog()
		.file()
		.set_parent(&window)
		.set_title("Select Video File")
		.add_filter("Video Files", &["mp4", "avi", "webm", "mkv", "mov", "wmv", "flv"])
		.add_filter("All Files", &["*"])
		.pick_file(move |file| {
			let _ = tx.send(file.and_then(|f| f.into_path().ok()));
		});
	Ok(rx.await.ok().flatten().map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn video_import_local(state: State<'_, AppState>, input: ImportLocalInput) -> CmdResult<String> {
	let source = PathBuf::from(&input.source_path);
	if !source.is_file() {
		return Err(AppError::msg(format!("Video file not found: {}", input.source_path)));
	}
	let chart = chart_path(&state.db, input.chart_id, input.output_path.as_deref()).map_err(AppError::msg)?;
	let temp_root = state.paths.temp.clone();
	let output = tauri::async_runtime::spawn_blocking(move || import_video(&chart, &source, &temp_root))
		.await
		.map_err(|e| AppError::msg(e.to_string()))??;
	catalog::set_asset_flag(&state.db, input.chart_id, AssetFlag::Video, true)?;
	Ok(output)
}

/// Stops the download started for `input` (a video ID, or the URL of a pasted-link download).
#[tauri::command]
pub fn video_cancel_download(input: String) -> bool {
	process::cancel(&input)
}

#[tauri::command]
pub async fn video_check_tools(state: State<'_, AppState>) -> CmdResult<ToolsCheck> {
	let (yt_dlp, ffmpeg) = (tools::find(&state, Tool::YtDlp), tools::find(&state, Tool::Ffmpeg));
	let (yt_dlp, ffmpeg) = tokio::join!(runs_ok(yt_dlp, "--version"), runs_ok(ffmpeg, "-version"));
	Ok(ToolsCheck { yt_dlp, ffmpeg })
}

#[tauri::command]
pub async fn video_get_charts_missing_video(state: State<'_, AppState>, input: Option<i64>) -> CmdResult<Vec<MissingVideoChart>> {
	Ok(charts_missing_video(&state.db, input.unwrap_or(DEFAULT_MISSING_LIMIT))?)
}

#[tauri::command]
pub async fn video_build_search_query(state: State<'_, AppState>, input: i64) -> CmdResult<String> {
	let chart = catalog::get_chart(&state.db, input)?.ok_or_else(|| AppError::msg(format!("Chart not found: {input}")))?;
	Ok(ytdlp::build_search_query(&chart.artist, &chart.name))
}

/// For each chart without a video: search YouTube and download the first result.
#[tauri::command]
pub async fn video_batch_download(app: AppHandle, state: State<'_, AppState>, input: Vec<i64>) -> CmdResult<BatchResult> {
	let mut results = BatchResult::default();
	for chart_id in input {
		let chart = match batch_item(&state.db, chart_id) {
			BatchItem::Download(chart) => chart,
			BatchItem::Skip => {
				results.skipped += 1;
				continue;
			}
			BatchItem::Failed(error) => {
				results.fail(chart_id, error);
				continue;
			}
		};
		let query = ytdlp::build_search_query(&chart.artist, &chart.name);
		let first = match search_videos(&state, &query, BATCH_SEARCH_RESULTS, "youtube").await {
			Ok(found) => found.into_iter().find(|v| ytdlp::is_valid_video_id(&v.video_id)),
			Err(error) => {
				results.fail(chart_id, error);
				continue;
			}
		};
		let Some(video) = first else {
			results.fail(chart_id, "No videos found".into());
			continue;
		};
		let job = Download::youtube(chart.id, video.video_id, PathBuf::from(&chart.path), "mp4", (None, None));
		match run_download(&app, &state, job).await {
			Ok(_) => {
				results.success += 1;
				// A short pause between downloads, as the TS did.
				tokio::time::sleep(Duration::from_secs(1)).await;
			}
			Err(error) => results.fail(chart_id, error),
		}
	}
	Ok(results)
}

#[tauri::command]
pub async fn video_delete_from_chart(state: State<'_, AppState>, input: i64) -> CmdResult<DeleteResult> {
	let chart = match catalog::get_chart(&state.db, input) {
		Ok(Some(chart)) => chart,
		Ok(None) => return Ok(DeleteResult::failed("Chart not found")),
		Err(e) => return Ok(DeleteResult::failed(e.to_string())),
	};
	let path = PathBuf::from(&chart.path);
	let deleted = tauri::async_runtime::spawn_blocking(move || ChartContainer::open(&path).and_then(|c| delete_videos(&c))).await;
	Ok(match deleted {
		// Like the TS, the flag is only cleared when a file was actually deleted.
		Ok(Ok(true)) => match catalog::set_asset_flag(&state.db, input, AssetFlag::Video, false) {
			Ok(()) => DeleteResult { success: true, error: None },
			Err(e) => DeleteResult::failed(e.to_string()),
		},
		Ok(Ok(false)) => DeleteResult { success: true, error: None },
		Ok(Err(e)) => DeleteResult::failed(format!("{e:#}")),
		Err(e) => DeleteResult::failed(e.to_string()),
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::catalog::upsert_charts;

	fn chart(path: &str, artist: &str, name: &str, has_video: bool) -> ChartRecord {
		ChartRecord {
			path: path.into(),
			artist: artist.into(),
			name: name.into(),
			has_video,
			song_length: Some(200_000),
			last_scanned: "2026-01-01".into(),
			..Default::default()
		}
	}

	#[test]
	fn missing_video_list_and_batch_filtering() {
		let db = Db::open_in_memory().unwrap();
		upsert_charts(
			&db,
			&[chart("D:/c/zz", "ZZ Top", "La Grange", false), chart("D:/c/acdc", "AC/DC", "Thunderstruck", true), chart("D:/c/a", "aerosmith", "Dream On", false)],
		)
		.unwrap();
		let missing = charts_missing_video(&db, DEFAULT_MISSING_LIMIT).unwrap();
		assert_eq!(missing.iter().map(|c| c.artist.as_str()).collect::<Vec<_>>(), ["aerosmith", "ZZ Top"], "only charts without video, by artist");
		assert_eq!(missing[0].suggested_query, "aerosmith - Dream On official video");
		assert_eq!(missing[0].song_length, Some(200_000));
		assert_eq!(charts_missing_video(&db, 1).unwrap().len(), 1);
		let json = serde_json::to_value(&missing[0]).unwrap();
		assert_eq!(json["suggestedQuery"], "aerosmith - Dream On official video");
		assert_eq!(json["songLength"], 200_000);

		let id = |p: &str| catalog::get_chart_by_path(&db, p).unwrap().unwrap().id;
		assert!(matches!(batch_item(&db, id("D:/c/acdc")), BatchItem::Skip));
		assert!(matches!(batch_item(&db, id("D:/c/zz")), BatchItem::Download(c) if c.name == "La Grange"));
		assert!(matches!(batch_item(&db, 9999), BatchItem::Failed(e) if e == "Chart not found"));

		// After a download sets the flag, the chart leaves the list and batch skips it.
		catalog::set_asset_flag(&db, id("D:/c/zz"), AssetFlag::Video, true).unwrap();
		assert_eq!(charts_missing_video(&db, DEFAULT_MISSING_LIMIT).unwrap().len(), 1);
		assert!(matches!(batch_item(&db, id("D:/c/zz")), BatchItem::Skip));

		assert_eq!(chart_path(&db, id("D:/c/a"), None).unwrap(), PathBuf::from("D:/c/a"));
		assert_eq!(chart_path(&db, id("D:/c/a"), Some("")).unwrap(), PathBuf::from("D:/c/a"));
		assert_eq!(chart_path(&db, 1, Some("E:/given")).unwrap(), PathBuf::from("E:/given"));
		assert_eq!(chart_path(&db, 9999, None).unwrap_err(), "Chart not found: 9999");
	}

	#[test]
	fn result_shapes_match_the_ts_interfaces() {
		let mut batch = BatchResult::default();
		batch.fail(7, "No videos found".into());
		assert_eq!(
			serde_json::to_value(&batch).unwrap(),
			serde_json::json!({"success": 0, "failed": 1, "skipped": 0, "errors": [{"chartId": 7, "error": "No videos found"}]})
		);
		assert_eq!(serde_json::to_value(DeleteResult { success: true, error: None }).unwrap(), serde_json::json!({"success": true}));
		assert_eq!(serde_json::to_value(ToolsCheck { yt_dlp: true, ffmpeg: false }).unwrap(), serde_json::json!({"ytDlp": true, "ffmpeg": false}));
		let progress = VideoDownloadProgress { phase: Phase::Downloading, percent: 12.5, message: "m".into(), video_id: None, chart_id: Some(3) };
		assert_eq!(serde_json::to_value(progress).unwrap(), serde_json::json!({"phase": "downloading", "percent": 12.5, "message": "m", "chartId": 3}));
		let options: VideoDownloadOptions = serde_json::from_value(serde_json::json!({"chartId": 1, "videoId": "abc", "outputPath": "D:/x"})).unwrap();
		assert_eq!((options.output_path.as_deref(), options.trim_start, options.target_format), (Some("D:/x"), None, None));
		let search_input: (String, String) = serde_json::from_value(serde_json::json!(["q", "vimeo"])).unwrap();
		assert_eq!(search_input.1, "vimeo");
	}

	#[test]
	fn target_formats() {
		assert_eq!(target_format(None), Ok("mp4"));
		assert_eq!(target_format(Some("webm")), Ok("webm"));
		assert_eq!(target_format(Some("avi")), Ok("avi"));
		assert!(target_format(Some("../x")).is_err());
	}

	#[test]
	fn video_file_names() {
		assert!(is_video_file("video.mp4"));
		assert!(is_video_file("VIDEO.WEBM"));
		assert!(is_video_file("video_background.mov"));
		assert!(!is_video_file("video.png"));
		assert!(!is_video_file("background.mp4"));
		assert_eq!(replaced_names("VIDEO.MP4"), ["video.avi", "video.webm", "video.mkv", "video.mov"]);
		assert_eq!(import_name(Path::new("C:/x/Clip.MKV")), "video.mkv");
		assert_eq!(import_name(Path::new("/x/clip")), "video.mp4");
		assert_eq!(import_name(Path::new("/x/.hidden")), "video.mp4");
		assert_eq!(import_name(Path::new("/x/clip.m p4")), "video.mp4");
	}

	#[test]
	fn sng_put_and_remove_video() {
		let dir = tempfile::tempdir().unwrap();
		let path = dir.path().join("c.sng");
		let files = [("notes.chart".to_string(), b"x".to_vec()), ("video.webm".into(), b"old".to_vec()), ("Video_Background.MOV".into(), b"bg".to_vec())];
		sng::write_sng(&path, &[("name".into(), "Song".into())], &files, None).unwrap();
		let container = ChartContainer::open(&path).unwrap();
		let download = dir.path().join("download.mp4");
		std::fs::write(&download, b"new video").unwrap();

		replace_video(&container, "video.mp4", &download).unwrap();
		assert_eq!(container.list().unwrap(), ["notes.chart", "Video_Background.MOV", "video.mp4"]);
		assert_eq!(container.read("VIDEO.mp4").unwrap().unwrap(), b"new video");
		assert_eq!(container.metadata().unwrap(), [("name".to_string(), "Song".to_string())]);
		assert_eq!(location(&container, "video.mp4"), path.to_string_lossy());

		assert!(delete_videos(&container).unwrap());
		assert_eq!(container.list().unwrap(), ["notes.chart"]);
		assert!(!delete_videos(&container).unwrap(), "nothing left to delete");
	}

	#[test]
	fn folder_import_replaces_video_even_from_inside_the_chart() {
		let chart_dir = tempfile::tempdir().unwrap();
		let temp_root = tempfile::tempdir().unwrap();
		std::fs::write(chart_dir.path().join("VIDEO.MP4"), b"picked").unwrap();
		std::fs::write(chart_dir.path().join("video.webm"), b"old").unwrap();
		std::fs::write(chart_dir.path().join("notes.mid"), b"n").unwrap();

		let output = import_video(chart_dir.path(), &chart_dir.path().join("VIDEO.MP4"), temp_root.path()).unwrap();
		assert_eq!(PathBuf::from(output), chart_dir.path().join("video.mp4"));
		let container = ChartContainer::open(chart_dir.path()).unwrap();
		assert_eq!(container.list().unwrap(), ["notes.mid", "video.mp4"]);
		assert_eq!(std::fs::read(chart_dir.path().join("video.mp4")).unwrap(), b"picked");
		assert_eq!(std::fs::read_dir(temp_root.path()).unwrap().count(), 0, "staging folder cleaned up");

		let outside = temp_root.path().join("clip.webm");
		std::fs::write(&outside, b"webm").unwrap();
		import_video(chart_dir.path(), &outside, temp_root.path()).unwrap();
		assert_eq!(container.list().unwrap(), ["notes.mid", "video.webm"]);
		assert!(outside.exists(), "the source is copied, not moved");

		assert!(delete_videos(&container).unwrap());
		assert_eq!(container.list().unwrap(), ["notes.mid"]);
	}

	#[test]
	fn sng_import() {
		let dir = tempfile::tempdir().unwrap();
		let path = dir.path().join("c.sng");
		sng::write_sng(&path, &[], &[("notes.mid".to_string(), b"n".to_vec()), ("video.mp4".into(), b"old".to_vec())], None).unwrap();
		let source = dir.path().join("new.AVI");
		std::fs::write(&source, b"avi").unwrap();
		assert_eq!(import_video(&path, &source, dir.path()).unwrap(), path.to_string_lossy());
		let container = ChartContainer::open(&path).unwrap();
		assert_eq!(container.list().unwrap(), ["notes.mid", "video.avi"]);
		assert!(import_video(&dir.path().join("missing.sng"), &source, dir.path()).is_err());
	}

	#[tokio::test]
	async fn job_dir_removal() {
		let root = tempfile::tempdir().unwrap();
		let job = JobDir::create(root.path()).unwrap();
		std::fs::write(job.path().join("video.f137.mp4.part"), b"partial").unwrap();
		let path = job.path().to_path_buf();
		job.remove().await;
		assert!(!path.exists());
		drop(job);
		let dropped = JobDir::create(root.path()).unwrap();
		let path = dropped.path().to_path_buf();
		drop(dropped);
		assert!(!path.exists());
	}

	fn on_path(name: &str) -> Option<PathBuf> {
		let exe = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
		std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(&exe)).find(|p| p.is_file())
	}

	fn yt_dlp_on_path() -> Option<PathBuf> {
		on_path("yt-dlp")
	}

	#[tokio::test]
	#[ignore = "needs ffmpeg on PATH"]
	async fn live_ffmpeg_trim() {
		let ffmpeg = on_path("ffmpeg").expect("ffmpeg on PATH");
		let dir = tempfile::tempdir().unwrap();
		let (input, output) = (dir.path().join("in.mp4"), dir.path().join("out.mp4"));
		let mut make = tools::tokio_command(&ffmpeg);
		make.args(["-f", "lavfi", "-i", "testsrc=duration=6:size=64x64:rate=10", "-y"]).arg(&input);
		assert!(process::run(make, None, false, |_, _| {}).await.unwrap().status.success());
		let mut trim = tools::tokio_command(&ffmpeg);
		trim.args(ytdlp::trim_args(&input, &output, Some(1.0), Some(3.5)));
		let finished = process::run(trim, None, false, |_, _| {}).await.unwrap();
		assert!(finished.status.success(), "{}", finished.stderr);
		let (full, cut) = (std::fs::metadata(&input).unwrap().len(), std::fs::metadata(&output).unwrap().len());
		assert!(cut > 0 && cut < full, "trimmed file is smaller ({cut} < {full})");
	}

	#[tokio::test]
	#[ignore = "needs yt-dlp on PATH and network access"]
	async fn live_youtube_search() {
		let yt_dlp = yt_dlp_on_path().expect("yt-dlp on PATH");
		let results = search_with(&yt_dlp, "Rick Astley - Never Gonna Give You Up official video", 3, "youtube").await.unwrap();
		assert!(!results.is_empty());
		assert!(results.iter().all(|r| !r.video_id.is_empty() && !r.title.is_empty()));
	}
}
