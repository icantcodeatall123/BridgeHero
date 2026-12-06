//! External tools (ffmpeg, yt-dlp): finds them, and installs official builds into the app's data folder on request,
//! verified against the publisher's SHA-256 checksums.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use futures_util::StreamExt;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::error::{AppError, CmdResult};
use crate::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
	Ffmpeg,
	Ffprobe,
	YtDlp,
}

impl Tool {
	fn exe_name(self) -> &'static str {
		match (self, cfg!(windows)) {
			(Tool::Ffmpeg, true) => "ffmpeg.exe",
			(Tool::Ffmpeg, false) => "ffmpeg",
			(Tool::Ffprobe, true) => "ffprobe.exe",
			(Tool::Ffprobe, false) => "ffprobe",
			(Tool::YtDlp, true) => "yt-dlp.exe",
			(Tool::YtDlp, false) => "yt-dlp",
		}
	}
}

fn on_path(exe: &str) -> Option<PathBuf> {
	let path = std::env::var_os("PATH")?;
	std::env::split_paths(&path).map(|dir| dir.join(exe)).find(|p| p.is_file())
}

/// Where Bridge Hero keeps tools it installed.
fn installed_path(state: &AppState, tool: Tool) -> PathBuf {
	state.paths.tools.join(tool.exe_name())
}

/// The tool to run: Bridge Hero's own copy first, then the system PATH.
pub fn find(state: &AppState, tool: Tool) -> Option<PathBuf> {
	let own = installed_path(state, tool);
	if own.is_file() {
		return Some(own);
	}
	on_path(tool.exe_name())
}

/// A `Command` for the tool with no console window on Windows.
pub fn command(path: &Path) -> std::process::Command {
	let mut cmd = std::process::Command::new(path);
	#[cfg(windows)]
	{
		use std::os::windows::process::CommandExt;
		const CREATE_NO_WINDOW: u32 = 0x0800_0000;
		cmd.creation_flags(CREATE_NO_WINDOW);
	}
	cmd
}

/// Async variant of [`command`].
pub fn tokio_command(path: &Path) -> tokio::process::Command {
	tokio::process::Command::from(command(path))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
	pub installed: bool,
	pub path: Option<String>,
	/// "bridgeHero" (installed by the app), "system" (found on PATH) or null.
	pub source: Option<&'static str>,
	/// Whether the app can install it for you on this platform.
	pub can_install: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsStatus {
	pub yt_dlp: ToolInfo,
	pub ffmpeg: ToolInfo,
}

fn info(state: &AppState, tool: Tool, can_install: bool) -> ToolInfo {
	let own = installed_path(state, tool);
	if own.is_file() {
		return ToolInfo { installed: true, path: Some(own.to_string_lossy().into()), source: Some("bridgeHero"), can_install };
	}
	match on_path(tool.exe_name()) {
		Some(p) => ToolInfo { installed: true, path: Some(p.to_string_lossy().into()), source: Some("system"), can_install },
		None => ToolInfo { installed: false, path: None, source: None, can_install },
	}
}

#[tauri::command]
pub fn tools_status(state: State<'_, AppState>) -> ToolsStatus {
	ToolsStatus { yt_dlp: info(&state, Tool::YtDlp, yt_dlp_asset().is_some()), ffmpeg: info(&state, Tool::Ffmpeg, cfg!(windows)) }
}

fn yt_dlp_asset() -> Option<&'static str> {
	match (std::env::consts::OS, std::env::consts::ARCH) {
		("windows", _) => Some("yt-dlp.exe"),
		("macos", _) => Some("yt-dlp_macos"),
		("linux", "x86_64") => Some("yt-dlp_linux"),
		("linux", "aarch64") => Some("yt-dlp_linux_aarch64"),
		_ => None,
	}
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallProgress<'a> {
	tool: &'a str,
	message: String,
	percent: Option<f64>,
}

async fn fetch_text(client: &reqwest::Client, url: &str) -> Result<String> {
	Ok(client.get(url).timeout(Duration::from_secs(30)).send().await?.error_for_status()?.text().await?)
}

/// Finds `file`'s hash in a `sha256sum`-style listing ("<hex>  <name>" or "<hex> *<name>").
fn checksum_for(listing: &str, file: &str) -> Option<String> {
	listing.lines().find_map(|line| {
		let mut parts = line.split_whitespace();
		let hash = parts.next()?;
		let name = parts.next()?.trim_start_matches('*');
		(name == file && hash.len() == 64).then(|| hash.to_lowercase())
	})
}

async fn download_verified(app: &AppHandle, tool: &str, url: &str, expected_sha256: &str, dest: &Path) -> Result<()> {
	let client = app.state::<AppState>().http.clone();
	let response = client.get(url).send().await?.error_for_status()?;
	let total = response.content_length();
	let mut file = tokio::fs::File::create(dest).await?;
	let mut hasher = Sha256::new();
	let mut done = 0u64;
	let mut stream = response.bytes_stream();
	let mut last = std::time::Instant::now();
	while let Some(chunk) = stream.next().await {
		let chunk = chunk?;
		hasher.update(&chunk);
		tokio::io::AsyncWriteExt::write_all(&mut file, &chunk).await?;
		done += chunk.len() as u64;
		if last.elapsed() >= Duration::from_millis(150) {
			last = std::time::Instant::now();
			let _ = app.emit(
				"toolInstallProgress",
				InstallProgress { tool, message: format!("Downloading {tool}... {:.1} MB", done as f64 / 1e6), percent: total.map(|t| done as f64 * 100.0 / t as f64) },
			);
		}
	}
	tokio::io::AsyncWriteExt::flush(&mut file).await?;
	let actual = format!("{:x}", hasher.finalize());
	if actual != expected_sha256 {
		let _ = tokio::fs::remove_file(dest).await;
		bail!("checksum mismatch for {tool} (expected {expected_sha256}, got {actual}); the download was discarded");
	}
	Ok(())
}

async fn install_yt_dlp(app: &AppHandle) -> Result<PathBuf> {
	let asset = yt_dlp_asset().ok_or_else(|| anyhow!("yt-dlp has no official build for this platform"))?;
	let state = app.state::<AppState>();
	let base = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";
	let sums = fetch_text(&state.http, &format!("{base}/SHA2-256SUMS")).await.context("couldn't fetch yt-dlp checksums")?;
	let expected = checksum_for(&sums, asset).ok_or_else(|| anyhow!("no checksum published for {asset}"))?;
	let dest = installed_path(&state, Tool::YtDlp);
	let partial = dest.with_extension("partial");
	download_verified(app, "yt-dlp", &format!("{base}/{asset}"), &expected, &partial).await?;
	#[cfg(unix)]
	{
		use std::os::unix::fs::PermissionsExt;
		std::fs::set_permissions(&partial, std::fs::Permissions::from_mode(0o755))?;
	}
	std::fs::rename(&partial, &dest)?;
	Ok(dest)
}

async fn install_ffmpeg(app: &AppHandle) -> Result<PathBuf> {
	if !cfg!(windows) {
		bail!("Install ffmpeg with your package manager (e.g. `brew install ffmpeg` or `apt install ffmpeg`); Bridge Hero will find it automatically.");
	}
	let state = app.state::<AppState>();
	let base = "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest";
	let asset = "ffmpeg-master-latest-win64-gpl.zip";
	let sums = fetch_text(&state.http, &format!("{base}/checksums.sha256")).await.context("couldn't fetch ffmpeg checksums")?;
	let expected = checksum_for(&sums, asset).ok_or_else(|| anyhow!("no checksum published for {asset}"))?;
	let zip_path = state.paths.temp.join(format!("ffmpeg-{}.zip", uuid::Uuid::new_v4()));
	download_verified(app, "ffmpeg", &format!("{base}/{asset}"), &expected, &zip_path).await?;
	let _ = app.emit("toolInstallProgress", InstallProgress { tool: "ffmpeg", message: "Unpacking ffmpeg...".into(), percent: None });
	let tools_dir = state.paths.tools.clone();
	let result = tokio::task::spawn_blocking(move || -> Result<PathBuf> {
		let mut archive = zip::ZipArchive::new(std::fs::File::open(&zip_path)?)?;
		let mut extracted = 0;
		for i in 0..archive.len() {
			let mut entry = archive.by_index(i)?;
			let name = entry.name().replace('\\', "/");
			let file_name = name.rsplit('/').next().unwrap_or("");
			if name.contains("/bin/") && (file_name == "ffmpeg.exe" || file_name == "ffprobe.exe") {
				let target = tools_dir.join(file_name);
				let partial = target.with_extension("partial");
				let mut out = std::fs::File::create(&partial)?;
				let mut buf = Vec::new();
				entry.read_to_end(&mut buf)?;
				std::io::Write::write_all(&mut out, &buf)?;
				drop(out);
				std::fs::rename(&partial, &target)?;
				extracted += 1;
			}
		}
		let _ = std::fs::remove_file(&zip_path);
		if extracted < 2 {
			bail!("the ffmpeg download didn't contain ffmpeg.exe and ffprobe.exe");
		}
		Ok(tools_dir.join("ffmpeg.exe"))
	})
	.await??;
	Ok(result)
}

/// Installs "yt-dlp" or "ffmpeg". Emits `toolInstallProgress` while downloading.
#[tauri::command]
pub async fn tools_install(app: AppHandle, input: String) -> CmdResult<String> {
	let result = match input.as_str() {
		"yt-dlp" => install_yt_dlp(&app).await,
		"ffmpeg" => install_ffmpeg(&app).await,
		other => return Err(AppError::msg(format!("Unknown tool {other}"))),
	};
	match result {
		Ok(path) => {
			let _ = app.emit("toolInstallProgress", InstallProgress { tool: &input, message: format!("{input} installed"), percent: Some(100.0) });
			Ok(path.to_string_lossy().into_owned())
		}
		Err(err) => Err(AppError::msg(format!("{err:#}"))),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn parses_checksum_listings() {
		let listing = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  yt-dlp\nBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB *yt-dlp.exe\n";
		assert_eq!(checksum_for(listing, "yt-dlp.exe").unwrap(), "b".repeat(64));
		assert_eq!(checksum_for(listing, "yt-dlp").unwrap(), "a".repeat(64));
		assert!(checksum_for(listing, "other").is_none());
	}
}
