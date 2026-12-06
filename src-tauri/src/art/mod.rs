//! Art Studio: album art and background images for the charts in the library (port of
//! src-electron/ipc/art-studio). Types match src-shared/interfaces/art-studio.interface.ts.
//!
//! Unlike the Electron build this works for `.sng` charts too (all file access goes through chartfs) and needs no
//! ffmpeg: backgrounds are made with the `image` crate (see [`imaging`]).

pub mod assets;
pub mod commands;
pub mod imaging;
pub mod itunes;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Deserializer, Serialize};

use crate::catalog::{self, AssetFlag, CatalogFilter, ChartRecord};
use crate::chartfs::ChartContainer;
use crate::db::Db;

/// Event carrying [`ArtDownloadProgress`].
pub const PROGRESS_EVENT: &str = "artDownloadProgress";
/// Image download timeout (the TS's `request.setTimeout(30000)`).
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30);
/// Pause between charts in a batch album-art fetch, to stay under iTunes' rate limit.
const BATCH_FETCH_DELAY: Duration = Duration::from_millis(500);
/// Default `limit` of the "missing art" lists.
const DEFAULT_MISSING_LIMIT: i64 = 10_000;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AlbumArtResult {
	pub url: String,
	/// "large" (600×600) or "medium" (300×300).
	pub size: &'static str,
	pub source: &'static str,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
	Downloading,
	Processing,
	Complete,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ArtDownloadProgress {
	pub phase: Phase,
	pub percent: u32,
	pub message: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub chart_id: Option<i64>,
}

/// Receives progress updates (the commands forward them as [`PROGRESS_EVENT`]).
pub type ProgressFn = Arc<dyn Fn(ArtDownloadProgress) + Send + Sync>;

fn report(progress: &ProgressFn, phase: Phase, percent: u32, message: impl Into<String>, chart_id: i64) {
	progress(ArtDownloadProgress { phase, percent, message: message.into(), chart_id: Some(chart_id) });
}

/// `ArtDownloadOptions.type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageKind {
	Album,
	Background,
}

impl ImageKind {
	pub fn stem(self) -> &'static str {
		match self {
			ImageKind::Album => "album",
			ImageKind::Background => "background",
		}
	}

	/// The file Art Studio writes.
	pub fn file_name(self) -> &'static str {
		match self {
			ImageKind::Album => "album.png",
			ImageKind::Background => "background.png",
		}
	}

	fn flag(self) -> AssetFlag {
		match self {
			ImageKind::Album => AssetFlag::AlbumArt,
			ImageKind::Background => AssetFlag::Background,
		}
	}
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct ResizeTo {
	pub width: u32,
	pub height: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtDownloadOptions {
	pub chart_id: i64,
	pub image_url: String,
	/// The chart (folder or `.sng`) to save into; empty = the chart's library path.
	#[serde(default)]
	pub output_path: Option<String>,
	#[serde(rename = "type")]
	pub kind: ImageKind,
	/// Optional: cover-crop the image to exactly this size (declared but ignored by the TS).
	#[serde(default)]
	pub resize: Option<ResizeTo>,
}

/// Accepts a number, a numeric string, or null/absent.
fn lenient_number<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<f64>, D::Error> {
	Ok(match Option::<serde_json::Value>::deserialize(deserializer)? {
		Some(serde_json::Value::Number(n)) => n.as_f64(),
		Some(serde_json::Value::String(s)) => s.trim().parse().ok(),
		_ => None,
	})
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundGenerateOptions {
	pub chart_id: i64,
	#[serde(default)]
	pub output_path: Option<String>,
	/// "blur" uses the album art; "solid" a solid `baseColor`; anything else ("gradient", "pattern") a gradient.
	#[serde(default)]
	pub style: String,
	#[serde(default)]
	pub base_color: Option<String>,
	#[serde(default)]
	pub album_art_path: Option<String>,
	/// Blur sigma in output pixels (default 50).
	#[serde(default, deserialize_with = "lenient_number")]
	pub blur_amount: Option<f64>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChartArtMatch {
	pub chart_id: i64,
	pub chart_name: String,
	pub chart_artist: String,
	pub chart_album: String,
	pub chart_path: String,
	pub has_background: bool,
	pub has_album_art: bool,
	pub suggested_query: String,
}

impl From<ChartRecord> for ChartArtMatch {
	fn from(chart: ChartRecord) -> Self {
		let album_or_name = if chart.album.is_empty() { &chart.name } else { &chart.album };
		ChartArtMatch {
			suggested_query: format!("{} {album_or_name}", chart.artist).trim().to_string(),
			chart_id: chart.id,
			chart_name: chart.name,
			chart_artist: chart.artist,
			chart_album: chart.album,
			chart_path: chart.path,
			has_background: chart.has_background,
			has_album_art: chart.has_album_art,
		}
	}
}

#[derive(Debug, Clone, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChartAssets {
	pub has_album_art: bool,
	pub has_background: bool,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub album_art_path: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub background_path: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Default, PartialEq, Eq)]
pub struct BatchResult {
	pub success: u32,
	pub failed: u32,
	pub skipped: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Default, PartialEq, Eq)]
pub struct DeleteCounts {
	pub success: u32,
	pub failed: u32,
}

/// `{ success: boolean; error?: string }`
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct OpResult {
	pub success: bool,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub error: Option<String>,
}

impl OpResult {
	fn ok() -> Self {
		OpResult { success: true, error: None }
	}
	fn err(message: impl Into<String>) -> Self {
		OpResult { success: false, error: Some(message.into()) }
	}
}

/// What the Art Studio operations need from the app.
pub struct ArtCtx<'a> {
	pub db: &'a Db,
	pub http: &'a reqwest::Client,
	pub progress: ProgressFn,
}

/// Runs file and image work off the async runtime. A panic in there becomes an error instead of taking the app down.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
	tauri::async_runtime::spawn_blocking(f).await.map_err(|e| anyhow!("Art Studio task failed: {e}"))?
}

fn chart_or_err(db: &Db, id: i64) -> Result<ChartRecord> {
	catalog::get_chart(db, id)?.ok_or_else(|| anyhow!("Chart not found: {id}"))
}

fn non_empty(value: Option<String>) -> Option<String> {
	value.filter(|v| !v.is_empty())
}

/// `path.join(outputPath, filename)`. For a `.sng` chart this names the file inside it.
fn output_file(chart_path: &Path, kind: ImageKind) -> String {
	chart_path.join(kind.file_name()).to_string_lossy().into_owned()
}

pub fn percent(done: u64, total: u64) -> u32 {
	if total == 0 {
		return 0;
	}
	((done as f64 / total as f64) * 100.0).round().clamp(0.0, 100.0) as u32
}

fn http_error(err: reqwest::Error) -> anyhow::Error {
	if err.is_timeout() { anyhow!("Download timeout") } else { anyhow::Error::new(err) }
}

/// Reads a response body, refusing more than `max` bytes. `on_chunk(done, total)` is called as data arrives.
pub(crate) async fn read_body_capped(response: reqwest::Response, max: usize, mut on_chunk: impl FnMut(u64, Option<u64>)) -> Result<Vec<u8>> {
	let total = response.content_length();
	if total.is_some_and(|t| t > max as u64) {
		bail!("the file is too large ({:.1} MB)", total.unwrap_or(0) as f64 / 1e6);
	}
	let mut body = Vec::with_capacity(total.unwrap_or(0) as usize);
	let mut stream = response.bytes_stream();
	while let Some(chunk) = stream.next().await {
		let chunk = chunk.map_err(http_error)?;
		if body.len() + chunk.len() > max {
			bail!("the file is too large (over {} MB)", max / 1_000_000);
		}
		body.extend_from_slice(&chunk);
		on_chunk(body.len() as u64, total);
	}
	Ok(body)
}

fn check_image_url(url: &str) -> Result<()> {
	let parsed = reqwest::Url::parse(url).map_err(|_| anyhow!("Invalid image URL: {url}"))?;
	if !matches!(parsed.scheme(), "http" | "https") {
		bail!("Only http and https image URLs can be downloaded");
	}
	Ok(())
}

/// ImageService.downloadImage: downloads `opts.image_url` into the chart at `output` as album.png / background.png.
/// Unlike the TS, the old image is replaced only after the new one downloaded and decoded fine, and non-PNG
/// downloads are converted so the `.png` file really is a PNG.
pub async fn download_image(http: &reqwest::Client, progress: &ProgressFn, opts: &ArtDownloadOptions, output: &str) -> Result<String> {
	check_image_url(&opts.image_url)?;
	let (kind, chart_id) = (opts.kind, opts.chart_id);
	let label = kind.stem();
	report(progress, Phase::Downloading, 0, format!("Downloading {label}..."), chart_id);
	let output = PathBuf::from(output);
	let target = output.clone();
	let chart = blocking(move || ChartContainer::open(&target)).await?;

	let response = http.get(&opts.image_url).timeout(DOWNLOAD_TIMEOUT).send().await.map_err(http_error)?;
	let status = response.status();
	if !status.is_success() {
		bail!("Failed to download: HTTP {}", status.as_u16());
	}
	let mut last = None;
	let bytes = read_body_capped(response, imaging::MAX_IMAGE_BYTES, |done, total| {
		if let Some(total) = total.filter(|t| *t > 0) {
			let p = percent(done, total);
			if last != Some(p) {
				last = Some(p);
				report(progress, Phase::Downloading, p, format!("Downloading {label}: {p}%"), chart_id);
			}
		}
	})
	.await?;

	let resize = opts.resize.map(|r| (r.width, r.height));
	blocking(move || {
		let png = imaging::prepare_download(&bytes, resize).context("the downloaded file isn't a usable image")?;
		assets::save_image(&chart, kind, png)
	})
	.await?;
	report(progress, Phase::Complete, 100, "Complete", chart_id);
	Ok(output_file(&output, kind))
}

/// artDownloadImage
pub async fn download_image_for_chart(ctx: &ArtCtx<'_>, opts: ArtDownloadOptions) -> Result<String> {
	let output = match non_empty(opts.output_path.clone()) {
		Some(path) => path,
		None => chart_or_err(ctx.db, opts.chart_id)?.path,
	};
	let file = download_image(ctx.http, &ctx.progress, &opts, &output).await?;
	catalog::set_asset_flag(ctx.db, opts.chart_id, opts.kind.flag(), true)?;
	Ok(file)
}

/// Where the album art for a blurred background comes from.
#[derive(Debug, Clone)]
pub enum ArtSource {
	/// An image file on disk (`albumArtPath`).
	File(PathBuf),
	/// The album.png/jpg/jpeg inside this chart (folder or `.sng`).
	Chart(PathBuf),
}

fn read_art(source: &ArtSource) -> Result<Option<Vec<u8>>> {
	match source {
		ArtSource::File(path) => {
			let len = std::fs::metadata(path).with_context(|| format!("album art not found: {}", path.display()))?.len();
			if len > imaging::MAX_IMAGE_BYTES as u64 {
				bail!("album art is too large: {}", path.display());
			}
			Ok(Some(std::fs::read(path)?))
		}
		ArtSource::Chart(path) => {
			let chart = ChartContainer::open(path)?;
			match assets::find_named(&chart, ImageKind::Album)? {
				Some(name) => chart.read(&name),
				None => Ok(None),
			}
		}
	}
}

/// ImageService.generateBackground: writes a 1920×1080 background.png into the chart at `target` (blurred album art
/// for style "blur" when there is art that decodes, otherwise the gradient / solid fallback). Blocking.
pub fn generate_background_sync(
	target: &Path,
	art: Option<&ArtSource>,
	style: &str,
	base_color: Option<&str>,
	blur_sigma: f64,
	progress: &ProgressFn,
	chart_id: i64,
) -> Result<String> {
	report(progress, Phase::Processing, 0, "Generating background...", chart_id);
	let chart = ChartContainer::open(target)?;
	let blurred = match art.filter(|_| style == "blur") {
		Some(source) => match read_art(source).and_then(|bytes| bytes.map(|b| imaging::blurred_background(&b, blur_sigma)).transpose()) {
			Ok(image) => image,
			Err(err) => {
				log::warn!("Failed to create blurred background, using a gradient: {err:#}");
				None
			}
		},
		None => None,
	};
	let image = blurred.unwrap_or_else(|| imaging::fallback_background(style, base_color));
	let png = imaging::encode_png(&image)?;
	assets::save_image(&chart, ImageKind::Background, png)?;
	report(progress, Phase::Complete, 100, "Background generated", chart_id);
	Ok(output_file(target, ImageKind::Background))
}

/// artGenerateBackground
pub async fn generate_background_for_chart(ctx: &ArtCtx<'_>, opts: BackgroundGenerateOptions) -> Result<String> {
	let chart = chart_or_err(ctx.db, opts.chart_id)?;
	let output = PathBuf::from(non_empty(opts.output_path).unwrap_or_else(|| chart.path.clone()));
	let art = match non_empty(opts.album_art_path) {
		Some(path) => ArtSource::File(path.into()),
		None => ArtSource::Chart(chart.path.into()),
	};
	let (progress, style, base_color) = (ctx.progress.clone(), opts.style, opts.base_color);
	let (blur, id) = (imaging::blur_sigma(opts.blur_amount), opts.chart_id);
	let file = blocking(move || generate_background_sync(&output, Some(&art), &style, base_color.as_deref(), blur, &progress, id)).await?;
	catalog::set_asset_flag(ctx.db, id, AssetFlag::Background, true)?;
	Ok(file)
}

/// artGetChartsMissingAlbumArt / artGetChartsMissingBackground
pub fn charts_missing(db: &Db, kind: ImageKind, limit: Option<i64>) -> Result<Vec<ChartArtMatch>> {
	let mut filter = CatalogFilter {
		limit: Some(limit.unwrap_or(DEFAULT_MISSING_LIMIT)),
		sort_by: Some("artist".into()),
		sort_direction: Some("asc".into()),
		..Default::default()
	};
	match kind {
		ImageKind::Album => filter.has_album_art = Some(false),
		ImageKind::Background => filter.has_background = Some(false),
	}
	Ok(catalog::get_charts(db, &filter)?.into_iter().map(ChartArtMatch::from).collect())
}

fn chart_assets(path: &Path) -> ChartAssets {
	let Ok(chart) = ChartContainer::open(path) else { return ChartAssets::default() };
	let find = |kind| assets::find_named(&chart, kind).ok().flatten().map(|name| path.join(name).to_string_lossy().into_owned());
	let (album, background) = (find(ImageKind::Album), find(ImageKind::Background));
	ChartAssets { has_album_art: album.is_some(), has_background: background.is_some(), album_art_path: album, background_path: background }
}

/// artCheckChartAssets. For `.sng` charts the paths name the files inside the `.sng`.
pub async fn check_chart_assets(db: &Db, id: i64) -> Result<ChartAssets> {
	let chart = chart_or_err(db, id)?;
	blocking(move || Ok(chart_assets(Path::new(&chart.path)))).await
}

fn has_image(path: &Path, kind: ImageKind) -> Result<bool> {
	Ok(assets::find_named(&ChartContainer::open(path)?, kind)?.is_some())
}

async fn fetch_album_art_for(ctx: &ArtCtx<'_>, chart: &ChartRecord) -> Result<bool> {
	let album = if chart.album.is_empty() { &chart.name } else { &chart.album };
	let results = itunes::search_album_art(ctx.http, &chart.artist, album).await;
	let Some(best) = results.first() else { return Ok(false) };
	let opts = ArtDownloadOptions {
		chart_id: chart.id,
		image_url: best.url.clone(),
		output_path: Some(chart.path.clone()),
		kind: ImageKind::Album,
		resize: None,
	};
	download_image(ctx.http, &ctx.progress, &opts, &chart.path).await?;
	catalog::set_asset_flag(ctx.db, chart.id, AssetFlag::AlbumArt, true)?;
	Ok(true)
}

/// artBatchFetchAlbumArt: the first iTunes result for each chart without album art.
pub async fn batch_fetch_album_art(ctx: &ArtCtx<'_>, ids: &[i64]) -> BatchResult {
	let mut result = BatchResult::default();
	for &id in ids {
		let chart = match catalog::get_chart(ctx.db, id) {
			Ok(Some(chart)) => chart,
			Ok(None) => {
				result.skipped += 1;
				continue;
			}
			Err(err) => {
				log::warn!("Art Studio: couldn't read chart {id}: {err}");
				result.failed += 1;
				continue;
			}
		};
		let path = PathBuf::from(&chart.path);
		match blocking(move || has_image(&path, ImageKind::Album)).await {
			Ok(true) => {
				result.skipped += 1;
				continue;
			}
			Ok(false) => {}
			Err(err) => {
				log::warn!("Failed to fetch album art for {} - {}: {err:#}", chart.artist, chart.name);
				result.failed += 1;
				continue;
			}
		}
		match fetch_album_art_for(ctx, &chart).await {
			Ok(true) => result.success += 1,
			Ok(false) => result.failed += 1,
			Err(err) => {
				log::warn!("Failed to fetch album art for {} - {}: {err:#}", chart.artist, chart.name);
				result.failed += 1;
			}
		}
		tokio::time::sleep(BATCH_FETCH_DELAY).await;
	}
	result
}

/// Outcome of one chart in a batch: `Ok(true)` generated, `Ok(false)` skipped.
async fn batch_step(ctx: &ArtCtx<'_>, chart: &ChartRecord, step: impl FnOnce() -> Result<bool> + Send + 'static) -> Result<bool> {
	let generated = blocking(step).await?;
	if generated {
		catalog::set_asset_flag(ctx.db, chart.id, AssetFlag::Background, true)?;
	}
	Ok(generated)
}

/// artBatchGenerateBackgrounds: for charts without a background, blurred album art (or a gradient if they have none).
pub async fn batch_generate_backgrounds(ctx: &ArtCtx<'_>, ids: &[i64]) -> BatchResult {
	let mut result = BatchResult::default();
	for &id in ids {
		let chart = match catalog::get_chart(ctx.db, id) {
			Ok(Some(chart)) => chart,
			Ok(None) => {
				result.skipped += 1;
				continue;
			}
			Err(err) => {
				log::warn!("Art Studio: couldn't read chart {id}: {err}");
				result.failed += 1;
				continue;
			}
		};
		let (path, progress) = (PathBuf::from(&chart.path), ctx.progress.clone());
		let step = move || {
			if has_image(&path, ImageKind::Background)? {
				return Ok(false);
			}
			let art = has_image(&path, ImageKind::Album)?.then(|| ArtSource::Chart(path.clone()));
			let style = if art.is_some() { "blur" } else { "gradient" };
			generate_background_sync(&path, art.as_ref(), style, None, imaging::DEFAULT_BLUR, &progress, id)?;
			Ok(true)
		};
		match batch_step(ctx, &chart, step).await {
			Ok(true) => result.success += 1,
			Ok(false) => result.skipped += 1,
			Err(err) => {
				log::warn!("Failed to generate background for {} - {}: {err:#}", chart.artist, chart.name);
				result.failed += 1;
			}
		}
	}
	result
}

/// artBatchRegenerateBackgrounds: replaces the background of each chart that has album art with a new blurred one.
/// Charts without album art are skipped and keep their background (the TS deleted it before skipping).
pub async fn batch_regenerate_backgrounds(ctx: &ArtCtx<'_>, ids: &[i64], blur_amount: Option<f64>) -> BatchResult {
	let blur = imaging::blur_sigma(blur_amount);
	let mut result = BatchResult::default();
	for &id in ids {
		let chart = match catalog::get_chart(ctx.db, id) {
			Ok(Some(chart)) => chart,
			Ok(None) => {
				result.failed += 1;
				continue;
			}
			Err(err) => {
				log::warn!("Art Studio: couldn't read chart {id}: {err}");
				result.failed += 1;
				continue;
			}
		};
		let (path, progress) = (PathBuf::from(&chart.path), ctx.progress.clone());
		let step = move || {
			if !has_image(&path, ImageKind::Album)? {
				return Ok(false);
			}
			generate_background_sync(&path, Some(&ArtSource::Chart(path.clone())), "blur", None, blur, &progress, id)?;
			Ok(true)
		};
		match batch_step(ctx, &chart, step).await {
			Ok(true) => result.success += 1,
			Ok(false) => result.skipped += 1,
			Err(err) => {
				log::warn!("Failed to regenerate background for {} - {}: {err:#}", chart.artist, chart.name);
				result.failed += 1;
			}
		}
	}
	result
}

/// artDeleteBackground / artDeleteAlbumArt
pub async fn delete_art(db: &Db, id: i64, kind: ImageKind) -> OpResult {
	let chart = match catalog::get_chart(db, id) {
		Ok(Some(chart)) => chart,
		Ok(None) => return OpResult::err("Chart not found"),
		Err(err) => return OpResult::err(err.to_string()),
	};
	let path = PathBuf::from(&chart.path);
	match blocking(move || assets::delete_images(&ChartContainer::open(&path)?, kind)).await {
		Ok(true) => match catalog::set_asset_flag(db, id, kind.flag(), false) {
			Ok(()) => OpResult::ok(),
			Err(err) => OpResult::err(err.to_string()),
		},
		Ok(false) => OpResult::ok(),
		Err(err) => OpResult::err(format!("{err:#}")),
	}
}

/// artBatchDeleteBackgrounds
pub async fn batch_delete_backgrounds(db: &Db, ids: &[i64]) -> DeleteCounts {
	let mut counts = DeleteCounts::default();
	for &id in ids {
		if delete_art(db, id, ImageKind::Background).await.success {
			counts.success += 1;
		} else {
			counts.failed += 1;
		}
	}
	counts
}

/// artGetAlbumArtDataUrl / artGetBackgroundDataUrl: the image as a data URL, or None (also on any error).
pub async fn image_data_url(chart_path: String, kind: ImageKind) -> Option<String> {
	let result = blocking(move || {
		let chart = ChartContainer::open(Path::new(&chart_path))?;
		let Some(name) = assets::find_image(&chart, kind)? else { return Ok(None) };
		let Some(bytes) = chart.read(&name)? else { return Ok(None) };
		if bytes.len() > imaging::MAX_IMAGE_BYTES {
			bail!("{name} is too large to show");
		}
		Ok(Some(imaging::data_url(&bytes, &name)))
	})
	.await;
	result.unwrap_or_else(|err| {
		log::warn!("Failed to get {} data URL: {err:#}", kind.stem());
		None
	})
}

#[cfg(test)]
mod tests;
