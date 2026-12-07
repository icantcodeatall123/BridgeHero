//! The sync tool's audio (port of `getAudioAsDataUrl` and `detectAudioStart`).

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use once_cell::sync::Lazy;
use regex::Regex;

const VOCAL_NAMES: [&str; 6] = ["vocals.ogg", "vocals.opus", "vocals.mp3", "vocal.ogg", "vocal.opus", "vocal.mp3"];
const SONG_NAMES: [&str; 7] = ["song.ogg", "song.opus", "song.mp3", "song.wav", "guitar.ogg", "guitar.opus", "guitar.mp3"];
const AUDIO_EXTS: [&str; 5] = [".ogg", ".opus", ".mp3", ".wav", ".flac"];
const DETECT_TIMEOUT: Duration = Duration::from_secs(10);

/// The file to play, in the TS's order of preference: a vocals stem, then the song (or guitar), then any audio file.
/// Returns `(name, is_vocals_track)`.
pub fn choose(names: &[String]) -> Option<(String, bool)> {
	let exact = |wanted: &str| names.iter().find(|n| n.eq_ignore_ascii_case(wanted)).cloned();
	if let Some(name) = VOCAL_NAMES.iter().find_map(|w| exact(w)) {
		return Some((name, true));
	}
	if let Some(name) = SONG_NAMES.iter().find_map(|w| exact(w)) {
		return Some((name, false));
	}
	names.iter().find(|n| AUDIO_EXTS.contains(&extension(n).as_str())).map(|n| (n.clone(), false))
}

/// `path.extname(name).toLowerCase()`: the last `.xxx`, not counting a leading dot.
pub fn extension(name: &str) -> String {
	match name.rfind('.') {
		Some(i) if i > 0 => name[i..].to_lowercase(),
		_ => String::new(),
	}
}

pub fn mime_type(name: &str) -> &'static str {
	match extension(name).as_str() {
		".mp3" => "audio/mpeg",
		".wav" => "audio/wav",
		".flac" => "audio/flac",
		".opus" => "audio/opus",
		_ => "audio/ogg",
	}
}

pub fn data_url(name: &str, bytes: &[u8]) -> String {
	use base64::Engine as _;
	format!("data:{};base64,{}", mime_type(name), base64::engine::general_purpose::STANDARD.encode(bytes))
}

static SILENCE_END: Lazy<Regex> = Lazy::new(|| Regex::new(r"silence_end:\s*([0-9.]+)").unwrap());

/// The first `silence_end` of ffmpeg's silencedetect output in ms; 0 when there's none (no leading silence).
pub fn parse_silence_end(stderr: &str) -> Option<i64> {
	match SILENCE_END.captures(stderr) {
		Some(c) => {
			let seconds: f64 = c.get(1)?.as_str().parse().ok()?;
			Some((seconds * 1000.0 + 0.5).floor() as i64)
		}
		None => Some(0),
	}
}

/// When the audio at `path` starts (the end of its leading silence), with ffmpeg's silencedetect.
/// `None` when ffmpeg can't run, fails or takes longer than 10 s (the TS reported 0 when ffmpeg failed).
pub async fn detect_start(ffmpeg: &Path, path: &Path) -> Option<i64> {
	let mut cmd = crate::tools::tokio_command(ffmpeg);
	cmd.arg("-nostdin")
		.arg("-i")
		.arg(path)
		.args(["-af", "silencedetect=noise=-40dB:d=0.1", "-f", "null", "-"])
		.stdin(Stdio::null())
		.stdout(Stdio::null())
		.stderr(Stdio::piped())
		.kill_on_drop(true);
	let child = match cmd.spawn() {
		Ok(child) => child,
		Err(err) => {
			log::warn!("ffmpeg error detecting audio start: {err}");
			return None;
		}
	};
	let output = match tokio::time::timeout(DETECT_TIMEOUT, child.wait_with_output()).await {
		Ok(Ok(output)) => output,
		Ok(Err(err)) => {
			log::warn!("ffmpeg error detecting audio start: {err}");
			return None;
		}
		Err(_) => {
			log::warn!("ffmpeg took too long detecting audio start");
			return None;
		}
	};
	if !output.status.success() {
		log::warn!("ffmpeg couldn't analyse {}", path.display());
		return None;
	}
	let ms = parse_silence_end(&String::from_utf8_lossy(&output.stderr));
	log::info!("Detected vocal start at {ms:?} ms");
	ms
}

#[cfg(test)]
mod tests {
	use super::*;

	fn names(list: &[&str]) -> Vec<String> {
		list.iter().map(|s| s.to_string()).collect()
	}

	#[test]
	fn chooses_audio_in_ts_order() {
		assert_eq!(choose(&names(&["song.ogg", "Vocal.MP3", "vocals.opus"])), Some(("vocals.opus".into(), true)));
		assert_eq!(choose(&names(&["guitar.ogg", "Song.Opus", "notes.chart"])), Some(("Song.Opus".into(), false)));
		assert_eq!(choose(&names(&["notes.mid", "drums_1.FLAC", "crowd.ogg"])), Some(("drums_1.FLAC".into(), false)));
		assert_eq!(choose(&names(&["notes.chart", ".ogg", "album.png"])), None);
	}

	#[test]
	fn mime_types_and_data_url() {
		assert_eq!(mime_type("a.MP3"), "audio/mpeg");
		assert_eq!(mime_type("a.wav"), "audio/wav");
		assert_eq!(mime_type("a.flac"), "audio/flac");
		assert_eq!(mime_type("a.opus"), "audio/opus");
		assert_eq!(mime_type("a.ogg"), "audio/ogg");
		assert_eq!(data_url("v.ogg", b"hi!"), "data:audio/ogg;base64,aGkh");
	}

	#[test]
	fn parses_silencedetect_output() {
		let out = "[silencedetect @ 0x1] silence_start: 0\n[silencedetect @ 0x1] silence_end: 5.1234 | silence_duration: 5.1234\n[silencedetect @ 0x1] silence_start: 60\n[silencedetect @ 0x1] silence_end: 61.5 | silence_duration: 1.5\n";
		assert_eq!(parse_silence_end(out), Some(5123));
		assert_eq!(parse_silence_end("size=N/A time=00:03:00.00"), Some(0));
		assert_eq!(parse_silence_end("silence_end: ."), None);
	}

	#[tokio::test]
	async fn missing_ffmpeg_degrades_to_none() {
		assert_eq!(detect_start(Path::new("definitely-not-a-real-ffmpeg-binary"), Path::new("x.ogg")).await, None);
	}

	#[tokio::test]
	#[ignore = "needs ffmpeg on PATH"]
	async fn detects_leading_silence_with_ffmpeg() {
		let exe = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
		let ffmpeg = std::env::split_paths(&std::env::var_os("PATH").unwrap()).map(|d| d.join(exe)).find(|p| p.is_file()).expect("ffmpeg on PATH");
		let dir = tempfile::tempdir().unwrap();
		let wav = dir.path().join("vocals.wav");
		// 1.5 s of silence, then a 1 s tone.
		let status = std::process::Command::new(&ffmpeg)
			.args(["-nostdin", "-v", "error", "-f", "lavfi", "-i", "sine=frequency=440:duration=1", "-af", "adelay=1500"])
			.arg(&wav)
			.status()
			.unwrap();
		assert!(status.success());
		let start = detect_start(&ffmpeg, &wav).await.expect("detected");
		assert!((1450..=1550).contains(&start), "{start}");
		// Not audio: ffmpeg fails, so nothing is detected (the TS said 0).
		let bogus = dir.path().join("vocals.ogg");
		std::fs::write(&bogus, b"not audio").unwrap();
		assert_eq!(detect_start(&ffmpeg, &bogus).await, None);
	}
}
