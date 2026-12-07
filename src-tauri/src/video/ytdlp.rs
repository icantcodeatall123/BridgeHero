//! Pure helpers for driving yt-dlp and ffmpeg (port of YouTubeService.ts): argument lists, output parsing,
//! progress lines and error messages. Nothing here runs a process, so it is all unit-tested.

use std::ffi::OsString;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;
use serde_json::Value;

/// Format selector for YouTube downloads: best mp4 video up to 1080p with m4a audio, then progressively looser.
pub const YOUTUBE_FORMAT: &str = "bestvideo[height<=1080][ext=mp4]+bestaudio[ext=m4a]/bestvideo[height<=1080]+bestaudio/best[height<=1080]/best";
/// Format selector for downloads from a pasted URL (any site yt-dlp supports).
pub const URL_FORMAT: &str = "bestvideo[ext=mp4]+bestaudio[ext=m4a]/best[ext=mp4]/best";

/// Matches src-shared/interfaces/video-sync.interface.ts `YouTubeSearchResult`.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct YouTubeSearchResult {
	pub video_id: String,
	pub title: String,
	pub channel: String,
	pub duration: String,
	pub duration_seconds: f64,
	pub thumbnail_url: String,
	pub published_at: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub view_count: Option<serde_json::Number>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub url: Option<String>,
}

/// yt-dlp's search "URL" prefix for a source name the UI sends; unknown sources search YouTube.
pub fn search_prefix(source: &str, max_results: u32) -> String {
	match source {
		"vimeo" => format!("vmsearch{max_results}:"),
		"dailymotion" => format!("dailymotionsearch{max_results}:"),
		"archive" => format!("archiveorgsearch{max_results}:"),
		_ => format!("ytsearch{max_results}:"),
	}
}

/// The query the UI pre-fills for a chart (and batch download searches with).
pub fn build_search_query(artist: &str, name: &str) -> String {
	format!("{artist} - {name} official video")
}

/// A YouTube video ID as yt-dlp reports it: letters, digits, `-` and `_` only (so it can't change the URL it goes into).
pub fn is_valid_video_id(id: &str) -> bool {
	!id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn youtube_url(video_id: &str) -> String {
	format!("https://www.youtube.com/watch?v={video_id}")
}

/// Only web links are handed to yt-dlp from the URL box (not local paths, `ytsearch:` pseudo-URLs or bare IDs).
pub fn is_web_url(url: &str) -> bool {
	let lower = url.to_ascii_lowercase();
	let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"));
	rest.is_some_and(|r| !r.is_empty()) && !url.chars().any(char::is_whitespace)
}

pub fn search_args(query: &str, source: &str, max_results: u32) -> Vec<OsString> {
	let mut args: Vec<OsString> = ["--dump-json", "--flat-playlist", "--no-warnings", "--ignore-errors", "--"].map(OsString::from).to_vec();
	args.push(format!("{}{query}", search_prefix(source, max_results)).into());
	args
}

pub fn info_args(video_id: &str) -> Vec<OsString> {
	let mut args: Vec<OsString> = ["--dump-json", "--no-download", "--no-warnings", "--"].map(OsString::from).to_vec();
	args.push(youtube_url(video_id).into());
	args
}

/// yt-dlp treats `%` in `-o` as an output-template field, so literal ones in the path are doubled.
pub fn output_template(path: &Path) -> OsString {
	match path.to_str() {
		Some(s) => s.replace('%', "%%").into(),
		// A non-UTF-8 path can't contain a `%` that matters to yt-dlp's template parser in a way we can escape; pass it as is.
		None => path.as_os_str().to_os_string(),
	}
}

/// Arguments for downloading `url` into exactly `output` (merged into `merge_format` when video and audio are separate).
pub fn download_args(url: &str, format: &str, merge_format: &str, output: &Path, ffmpeg: Option<&Path>) -> Vec<OsString> {
	let mut args: Vec<OsString> = Vec::new();
	if let Some(ffmpeg) = ffmpeg {
		args.push("--ffmpeg-location".into());
		args.push(ffmpeg.as_os_str().to_os_string());
	}
	for a in ["-f", format, "--merge-output-format", merge_format, "-o"] {
		args.push(a.into());
	}
	args.push(output_template(output));
	for a in ["--no-playlist", "--progress", "--newline", "--"] {
		args.push(a.into());
	}
	args.push(url.into());
	args
}

/// A trim point the TS would act on (`if (trimStart)`), minus values ffmpeg would reject anyway.
pub fn trim_point(value: Option<f64>) -> Option<f64> {
	value.filter(|v| v.is_finite() && *v > 0.0)
}

pub fn needs_trim(start: Option<f64>, end: Option<f64>) -> bool {
	trim_point(start).is_some() || trim_point(end).is_some()
}

/// `ffmpeg -i <input> [-ss <start>] [-to <end>] -c copy -y <output>`: a stream copy, as in the TS (`end` is a timestamp).
pub fn trim_args(input: &Path, output: &Path, start: Option<f64>, end: Option<f64>) -> Vec<OsString> {
	let mut args: Vec<OsString> = vec!["-i".into(), input.as_os_str().to_os_string()];
	if let Some(start) = trim_point(start) {
		args.push("-ss".into());
		args.push(start.to_string().into());
	}
	if let Some(end) = trim_point(end) {
		args.push("-to".into());
		args.push(end.to_string().into());
	}
	for a in ["-c", "copy", "-y"] {
		args.push(a.into());
	}
	args.push(output.as_os_str().to_os_string());
	args
}

static PERCENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d+\.?\d*)%").expect("valid regex"));

/// The first `NN.N%` in a yt-dlp output line, as the TS matched it.
pub fn parse_progress(line: &str) -> Option<f64> {
	let caps = PERCENT.captures(line)?;
	caps.get(1)?.as_str().parse::<f64>().ok().filter(|p| p.is_finite())
}

/// The message for a failed yt-dlp run. `detailed` adds the known-cause messages the YouTube download used.
pub fn error_message(stderr: &str, detailed: bool) -> String {
	if detailed {
		let known = [
			("Video unavailable", "Video unavailable or region-locked"),
			("Private video", "Video is private"),
			("Sign in to confirm your age", "Age-restricted video (requires login)"),
			("copyright", "Video blocked due to copyright"),
			("HTTP Error 403", "Access forbidden (403)"),
			("HTTP Error 404", "Video not found (404)"),
			("unable to extract", "Unable to extract video data - try updating yt-dlp"),
		];
		if let Some((_, message)) = known.iter().find(|(needle, _)| stderr.contains(needle)) {
			return (*message).to_string();
		}
	}
	stderr
		.trim()
		.lines()
		.map(str::trim_end)
		.rfind(|l| !l.trim().is_empty() && !l.contains('%'))
		.map(|l| l.chars().take(200).collect())
		.unwrap_or_else(|| "Download failed".to_string())
}

/// Seconds as `M:SS` or `H:MM:SS` (`0:00` for missing, zero or nonsensical values).
pub fn format_duration(seconds: f64) -> String {
	if !seconds.is_finite() || seconds <= 0.0 {
		return "0:00".into();
	}
	let total = seconds as u64;
	let (hrs, mins, secs) = (total / 3600, (total % 3600) / 60, total % 60);
	if hrs > 0 { format!("{hrs}:{mins:02}:{secs:02}") } else { format!("{mins}:{secs:02}") }
}

/// A non-empty string field (JS truthiness for strings).
fn text(v: Option<&Value>) -> Option<String> {
	match v? {
		Value::String(s) if !s.is_empty() => Some(s.clone()),
		_ => None,
	}
}

fn id_text(v: Option<&Value>) -> Option<String> {
	match v? {
		Value::Number(n) => Some(n.to_string()),
		other => text(Some(other)),
	}
}

fn thumbnail_url(data: &Value, source: &str, id: &str) -> String {
	if let Some(t) = text(data.get("thumbnail")) {
		return t;
	}
	if let Some(first) = data.get("thumbnails").and_then(Value::as_array).and_then(|a| a.first()) {
		let url = match first {
			Value::Object(o) => text(o.get("url")),
			Value::String(s) if !s.is_empty() => Some(s.clone()),
			_ => None,
		};
		if let Some(url) = url {
			return url;
		}
	}
	if source == "youtube" && is_valid_video_id(id) {
		return format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg");
	}
	String::new()
}

/// One yt-dlp JSON entry as a search result, or `None` when it lacks an id or title (or isn't an object).
pub fn parse_entry(data: &Value, source: &str) -> Option<YouTubeSearchResult> {
	if !data.is_object() {
		return None;
	}
	let video_id = id_text(data.get("id"))?;
	let title = text(data.get("title"))?;
	let duration = data.get("duration").and_then(Value::as_f64).filter(|d| d.is_finite() && *d > 0.0).unwrap_or(0.0);
	Some(YouTubeSearchResult {
		thumbnail_url: thumbnail_url(data, source, &video_id),
		channel: text(data.get("channel")).or_else(|| text(data.get("uploader"))).unwrap_or_else(|| "Unknown".into()),
		duration: format_duration(duration),
		duration_seconds: duration,
		published_at: text(data.get("upload_date")).unwrap_or_default(),
		view_count: match data.get("view_count") {
			Some(Value::Number(n)) => Some(n.clone()),
			_ => None,
		},
		url: text(data.get("url")).or_else(|| text(data.get("webpage_url"))),
		video_id,
		title,
	})
}

/// `--dump-json --flat-playlist` output: one JSON object per line; malformed lines are skipped.
pub fn parse_search_output(stdout: &str, source: &str) -> Vec<YouTubeSearchResult> {
	stdout
		.lines()
		.map(str::trim)
		.filter(|l| !l.is_empty())
		.filter_map(|l| serde_json::from_str::<Value>(l).ok())
		.filter_map(|v| parse_entry(&v, source))
		.collect()
}

/// `--dump-json` output for a single video. Like the TS, the info result carries no `url`.
pub fn parse_info_output(stdout: &str) -> Result<Option<YouTubeSearchResult>, String> {
	let value = stdout
		.lines()
		.map(str::trim)
		.filter(|l| !l.is_empty())
		.find_map(|l| serde_json::from_str::<Value>(l).ok())
		.ok_or_else(|| "Failed to parse video info: yt-dlp returned no JSON".to_string())?;
	Ok(parse_entry(&value, "youtube").map(|r| YouTubeSearchResult { url: None, ..r }))
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;
	use std::path::PathBuf;

	fn strs(args: &[OsString]) -> Vec<String> {
		args.iter().map(|a| a.to_string_lossy().into_owned()).collect()
	}

	#[test]
	fn source_prefixes() {
		assert_eq!(search_prefix("youtube", 10), "ytsearch10:");
		assert_eq!(search_prefix("vimeo", 10), "vmsearch10:");
		assert_eq!(search_prefix("dailymotion", 3), "dailymotionsearch3:");
		assert_eq!(search_prefix("archive", 10), "archiveorgsearch10:");
		assert_eq!(search_prefix("something-else", 5), "ytsearch5:");
		assert_eq!(search_prefix("", 10), "ytsearch10:");
	}

	#[test]
	fn search_and_info_args_put_user_text_after_double_dash() {
		let args = strs(&search_args("-o evil --exec rm", "vimeo", 10));
		assert_eq!(args, ["--dump-json", "--flat-playlist", "--no-warnings", "--ignore-errors", "--", "vmsearch10:-o evil --exec rm"]);
		let info = strs(&info_args("dQw4w9WgXcQ"));
		assert_eq!(info.last().unwrap(), "https://www.youtube.com/watch?v=dQw4w9WgXcQ");
		assert_eq!(info[info.len() - 2], "--");
	}

	#[test]
	fn query_building() {
		assert_eq!(build_search_query("Living Colour", "Cult of Personality"), "Living Colour - Cult of Personality official video");
		assert_eq!(build_search_query("", ""), " -  official video");
	}

	#[test]
	fn validates_ids_and_urls() {
		assert!(is_valid_video_id("dQw4w9WgXcQ"));
		assert!(is_valid_video_id("a-b_C9"));
		assert!(!is_valid_video_id(""));
		assert!(!is_valid_video_id("abc&list=x"));
		assert!(!is_valid_video_id("../x"));
		assert!(!is_valid_video_id(&"a".repeat(65)));
		assert!(is_web_url("https://vimeo.com/123"));
		assert!(is_web_url("HTTP://example.com/v"));
		assert!(!is_web_url("https://"));
		assert!(!is_web_url("file:///C:/x.mp4"));
		assert!(!is_web_url("ytsearch:foo"));
		assert!(!is_web_url("--exec calc"));
		assert!(!is_web_url("https://a.com/x y"));
	}

	#[test]
	fn download_args_layout() {
		let out = PathBuf::from("C:/tmp/100%/video.mp4");
		let args = strs(&download_args("https://youtu.be/x", YOUTUBE_FORMAT, "mp4", &out, Some(Path::new("C:/tools/ffmpeg.exe"))));
		assert_eq!(
			args,
			[
				"--ffmpeg-location",
				"C:/tools/ffmpeg.exe",
				"-f",
				YOUTUBE_FORMAT,
				"--merge-output-format",
				"mp4",
				"-o",
				"C:/tmp/100%%/video.mp4",
				"--no-playlist",
				"--progress",
				"--newline",
				"--",
				"https://youtu.be/x"
			]
		);
		let without_ffmpeg = strs(&download_args("u", URL_FORMAT, "webm", Path::new("v.webm"), None));
		assert_eq!(without_ffmpeg[0], "-f");
		assert_eq!(without_ffmpeg.last().unwrap(), "u");
	}

	#[test]
	fn trim_argument_building() {
		let (i, o) = (Path::new("in.mp4"), Path::new("out.mp4"));
		assert_eq!(strs(&trim_args(i, o, Some(5.0), Some(90.5))), ["-i", "in.mp4", "-ss", "5", "-to", "90.5", "-c", "copy", "-y", "out.mp4"]);
		assert_eq!(strs(&trim_args(i, o, None, Some(30.0))), ["-i", "in.mp4", "-to", "30", "-c", "copy", "-y", "out.mp4"]);
		assert_eq!(strs(&trim_args(i, o, Some(1.25), None)), ["-i", "in.mp4", "-ss", "1.25", "-c", "copy", "-y", "out.mp4"]);
		// Zero, negative and non-finite values mean "no trim", like the TS's truthiness check.
		assert_eq!(strs(&trim_args(i, o, Some(0.0), Some(-3.0))), ["-i", "in.mp4", "-c", "copy", "-y", "out.mp4"]);
		assert!(!needs_trim(Some(f64::NAN), Some(0.0)));
		assert!(!needs_trim(None, None));
		assert!(needs_trim(None, Some(12.0)));
	}

	#[test]
	fn progress_lines() {
		assert_eq!(parse_progress("[download]  45.3% of ~  10.00MiB at    1.00MiB/s ETA 00:05"), Some(45.3));
		assert_eq!(parse_progress("[download] 100% of 10.00MiB in 00:00:03"), Some(100.0));
		assert_eq!(parse_progress("[download]   0.0% of 3.2MiB"), Some(0.0));
		assert_eq!(parse_progress("[download] 7.% of x"), Some(7.0));
		assert_eq!(parse_progress("[Merger] Merging formats into \"video.mp4\""), None);
		assert_eq!(parse_progress("%"), None);
		assert_eq!(parse_progress(""), None);
		// A huge number doesn't panic; it parses to a large finite value or is rejected.
		assert!(parse_progress(&format!("{}%", "9".repeat(400))).is_none());
	}

	#[test]
	fn error_messages() {
		assert_eq!(error_message("ERROR: [youtube] x: Video unavailable. This video is not available", true), "Video unavailable or region-locked");
		assert_eq!(error_message("ERROR: Private video. Sign in", true), "Video is private");
		assert_eq!(error_message("ERROR: HTTP Error 403: Forbidden", true), "Access forbidden (403)");
		assert_eq!(error_message("ERROR: unable to extract uploader id", true), "Unable to extract video data - try updating yt-dlp");
		// The generic form: last non-empty line without a percent sign, at most 200 characters.
		let stderr = "WARNING: something\r\nERROR: Unsupported URL: https://x\r\n[download]  10.0%\r\n\r\n";
		assert_eq!(error_message(stderr, false), "ERROR: Unsupported URL: https://x");
		assert_eq!(error_message("ERROR: HTTP Error 404: Not Found", false), "ERROR: HTTP Error 404: Not Found");
		assert_eq!(error_message("", true), "Download failed");
		assert_eq!(error_message("  \n 50%\n", false), "Download failed");
		let long = format!("ERROR: {}", "é".repeat(300));
		assert_eq!(error_message(&long, false).chars().count(), 200);
	}

	#[test]
	fn durations() {
		assert_eq!(format_duration(0.0), "0:00");
		assert_eq!(format_duration(f64::NAN), "0:00");
		assert_eq!(format_duration(-5.0), "0:00");
		assert_eq!(format_duration(213.7), "3:33");
		assert_eq!(format_duration(59.0), "0:59");
		assert_eq!(format_duration(3725.5), "1:02:05");
		assert_eq!(format_duration(f64::MAX), format_duration(u64::MAX as f64));
	}

	#[test]
	fn parses_flat_playlist_search_output() {
		let stdout = [
			json!({"id": "dQw4w9WgXcQ", "title": "Song (Official Video)", "channel": "Artist", "duration": 213.0, "view_count": 1500000000u64,
				"url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ", "thumbnails": [{"url": "https://i.ytimg.com/a.jpg"}, {"url": "b"}]})
			.to_string(),
			"not json at all".into(),
			json!({"id": "noTitle"}).to_string(),
			json!({"id": "abc", "title": "T", "uploader": "U", "duration": null, "upload_date": "20200101", "webpage_url": "https://vimeo.com/1"}).to_string(),
			json!(["an", "array"]).to_string(),
			json!({"id": 12345, "title": "Numeric id", "thumbnail": "https://t", "duration": "3:00", "view_count": "lots"}).to_string(),
			json!({"id": "", "title": "empty id"}).to_string(),
			String::new(),
		]
		.join("\n");
		let results = parse_search_output(&stdout, "youtube");
		assert_eq!(results.len(), 3);
		let first = &results[0];
		assert_eq!(first.video_id, "dQw4w9WgXcQ");
		assert_eq!(first.channel, "Artist");
		assert_eq!(first.duration, "3:33");
		assert_eq!(first.duration_seconds, 213.0);
		assert_eq!(first.thumbnail_url, "https://i.ytimg.com/a.jpg");
		assert_eq!(first.view_count.as_ref().and_then(|n| n.as_u64()), Some(1_500_000_000));
		assert_eq!(first.url.as_deref(), Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
		let second = &results[1];
		assert_eq!((second.channel.as_str(), second.duration.as_str(), second.published_at.as_str()), ("U", "0:00", "20200101"));
		assert_eq!(second.thumbnail_url, "https://i.ytimg.com/vi/abc/mqdefault.jpg");
		assert_eq!(second.url.as_deref(), Some("https://vimeo.com/1"));
		assert_eq!(second.view_count, None);
		let third = &results[2];
		assert_eq!(third.video_id, "12345");
		assert_eq!(third.thumbnail_url, "https://t");
		assert_eq!(third.duration_seconds, 0.0);
		assert_eq!(third.channel, "Unknown");
	}

	#[test]
	fn serializes_like_the_ts_interface() {
		let r = parse_entry(&json!({"id": "x", "title": "T"}), "vimeo").unwrap();
		let v = serde_json::to_value(&r).unwrap();
		assert_eq!(
			v,
			json!({"videoId": "x", "title": "T", "channel": "Unknown", "duration": "0:00", "durationSeconds": 0.0, "thumbnailUrl": "", "publishedAt": ""})
		);
		// Non-YouTube sources get no ytimg fallback thumbnail; odd thumbnail entries are ignored.
		let odd = parse_entry(&json!({"id": "x", "title": "T", "thumbnails": [{"width": 1}]}), "vimeo").unwrap();
		assert_eq!(odd.thumbnail_url, "");
		let string_thumb = parse_entry(&json!({"id": "x", "title": "T", "thumbnails": ["https://s"]}), "vimeo").unwrap();
		assert_eq!(string_thumb.thumbnail_url, "https://s");
	}

	#[test]
	fn parses_info_output() {
		let stdout = format!("{}\n", json!({"id": "dQw4w9WgXcQ", "title": "T", "thumbnail": "https://t", "webpage_url": "https://w"}));
		let info = parse_info_output(&stdout).unwrap().unwrap();
		assert_eq!(info.video_id, "dQw4w9WgXcQ");
		assert_eq!(info.url, None);
		assert_eq!(parse_info_output(&json!({"title": "no id"}).to_string()).unwrap(), None);
		assert!(parse_info_output("garbage").is_err());
		assert!(parse_info_output("").is_err());
	}
}
