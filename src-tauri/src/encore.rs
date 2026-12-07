//! Client for the Chorus Encore API (api.enchor.us) and file host (files.enchor.us).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use tokio::sync::{Mutex, Semaphore};

use crate::sanitize::{album_track_text, ChartFolderFields};

pub const API_URL: &str = "https://api.enchor.us";
pub const FILES_URL: &str = "https://files.enchor.us";

fn de_lenient_string<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
	Ok(match Option::<Value>::deserialize(d)? {
		Some(Value::String(s)) => Some(s),
		Some(Value::Number(n)) => Some(n.to_string()),
		Some(Value::Bool(b)) => Some(b.to_string()),
		_ => None,
	})
}

fn de_lenient_i64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
	Ok(match Option::<Value>::deserialize(d)? {
		Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
		Some(Value::String(s)) => s.trim().parse().ok(),
		_ => None,
	})
}

/// The subset of an Encore search result row that Bridge Hero's backend uses.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ApiChart {
	#[serde(default, deserialize_with = "de_lenient_string")]
	pub name: Option<String>,
	#[serde(default, deserialize_with = "de_lenient_string")]
	pub artist: Option<String>,
	#[serde(default, deserialize_with = "de_lenient_string")]
	pub album: Option<String>,
	#[serde(default, deserialize_with = "de_lenient_string")]
	pub genre: Option<String>,
	#[serde(default, deserialize_with = "de_lenient_string")]
	pub year: Option<String>,
	#[serde(default, deserialize_with = "de_lenient_string")]
	pub charter: Option<String>,
	pub md5: String,
	#[serde(default, deserialize_with = "de_lenient_i64")]
	pub chart_id: Option<i64>,
	#[serde(default, deserialize_with = "de_lenient_i64")]
	pub song_id: Option<i64>,
	#[serde(default, deserialize_with = "de_lenient_string")]
	pub icon: Option<String>,
	#[serde(default)]
	pub has_video_background: bool,
	#[serde(default, rename = "album_track", alias = "albumTrack", deserialize_with = "de_lenient_i64")]
	pub album_track: Option<i64>,
	#[serde(default, rename = "song_length", alias = "songLength", deserialize_with = "de_lenient_i64")]
	pub song_length: Option<i64>,
	#[serde(default, deserialize_with = "de_lenient_string")]
	pub modified_time: Option<String>,
	#[serde(default, deserialize_with = "de_lenient_string")]
	pub album_art_md5: Option<String>,
	/// Instruments that have notes, derived from `notesData.instruments` (+ "vocals" when `notesData.hasVocals`).
	#[serde(
		default,
		deserialize_with = "de_instruments",
		rename(serialize = "instruments", deserialize = "notesData"),
		alias = "instruments"
	)]
	pub instruments: Vec<String>,
}

fn de_instruments<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
	let value = Option::<Value>::deserialize(d)?;
	let mut out = Vec::new();
	match value {
		Some(Value::Object(notes)) => {
			if let Some(Value::Array(list)) = notes.get("instruments") {
				out.extend(list.iter().filter_map(|v| v.as_str().map(str::to_string)));
			}
			if notes.get("hasVocals").and_then(Value::as_bool) == Some(true) && !out.iter().any(|i| i == "vocals") {
				out.push("vocals".into());
			}
		}
		// Already-flattened form (when re-reading our own serialized results).
		Some(Value::Array(list)) => out.extend(list.iter().filter_map(|v| v.as_str().map(str::to_string))),
		_ => {}
	}
	Ok(out)
}

impl ApiChart {
	/// The same placeholders download.service.ts uses when building `ChartFolderFields`.
	pub fn folder_fields(&self) -> ChartFolderFields {
		ChartFolderFields {
			name: self.name.clone().unwrap_or_else(|| "Unknown Name".into()),
			artist: self.artist.clone().unwrap_or_else(|| "Unknown Artist".into()),
			album: self.album.clone().unwrap_or_else(|| "Unknown Album".into()),
			genre: self.genre.clone().unwrap_or_else(|| "Unknown Genre".into()),
			year: self.year.clone().unwrap_or_else(|| "Unknown Year".into()),
			charter: self.charter.clone().unwrap_or_else(|| "Unknown Charter".into()),
			album_track: album_track_text(self.album_track),
		}
	}
}

#[derive(Debug, Deserialize)]
struct SearchResponse {
	#[serde(default)]
	data: Vec<Value>,
}

const BASE_INTERVAL_MS: u64 = 120;
const MAX_INTERVAL_MS: u64 = 2_000;

/// Spaces out requests so bulk work stays polite to a community-funded server. The spacing doubles whenever the
/// server says "too many requests" and eases back towards the base rate as requests succeed.
struct RateLimiter {
	next: Mutex<Instant>,
	interval_ms: AtomicU64,
}

impl RateLimiter {
	fn new() -> Self {
		RateLimiter { next: Mutex::new(Instant::now()), interval_ms: AtomicU64::new(BASE_INTERVAL_MS) }
	}

	async fn wait(&self) {
		let interval = Duration::from_millis(self.interval_ms.load(Ordering::Relaxed));
		let wait_until = {
			let mut next = self.next.lock().await;
			let now = Instant::now();
			let slot = (*next).max(now);
			*next = slot + interval;
			slot
		};
		tokio::time::sleep_until(wait_until.into()).await;
	}

	fn slow_down(&self) {
		// A lost update between concurrent callers only nudges the spacing; no need for a CAS loop.
		let ms = self.interval_ms.load(Ordering::Relaxed);
		self.interval_ms.store((ms * 2).min(MAX_INTERVAL_MS), Ordering::Relaxed);
	}

	fn speed_up(&self) {
		let ms = self.interval_ms.load(Ordering::Relaxed);
		self.interval_ms.store(ms.saturating_sub(ms / 20).max(BASE_INTERVAL_MS), Ordering::Relaxed);
	}
}

#[derive(Clone)]
pub struct Encore {
	client: reqwest::Client,
	limiter: Arc<RateLimiter>,
	in_flight: Arc<Semaphore>,
}

#[derive(Debug, thiserror::Error)]
pub enum EncoreError {
	#[error("Encore rejected the search: {0}")]
	Rejected(String),
	#[error("Couldn't reach Chorus Encore: {0}")]
	Network(String),
}

impl Encore {
	pub fn new(client: reqwest::Client) -> Self {
		Encore {
			client,
			limiter: Arc::new(RateLimiter::new()),
			in_flight: Arc::new(Semaphore::new(3)),
		}
	}

	pub fn client(&self) -> &reqwest::Client {
		&self.client
	}

	/// General search (`POST /search`), all instruments/difficulties. Returns the raw rows that parsed.
	pub async fn search(&self, text: &str, per_page: u32) -> Result<Vec<ApiChart>, EncoreError> {
		let body = json!({
			"search": text,
			"per_page": per_page.clamp(1, 250),
			"page": 1,
			"instrument": null,
			"difficulty": null,
			"drumType": null,
			"drumsReviewed": false,
			"sort": null,
			"source": "bridge",
		});
		let rows = self.post_with_retry("/search", &body).await?;
		Ok(rows.into_iter().filter_map(|v| serde_json::from_value::<ApiChart>(v).ok()).collect())
	}

	async fn post_with_retry(&self, path: &str, body: &Value) -> Result<Vec<Value>, EncoreError> {
		let _permit = self.in_flight.acquire().await.map_err(|e| EncoreError::Network(e.to_string()))?;
		let mut last_err = String::new();
		let mut retry_after: Option<Duration> = None;
		for attempt in 0..8u32 {
			if attempt > 0 {
				let backoff = Duration::from_millis(1000 * 2u64.pow((attempt - 1).min(4)));
				tokio::time::sleep(retry_after.take().unwrap_or(backoff).min(Duration::from_secs(30))).await;
			}
			self.limiter.wait().await;
			let response = self
				.client
				.post(format!("{API_URL}{path}"))
				.json(body)
				.timeout(Duration::from_secs(30))
				.send()
				.await;
			match response {
				Ok(r) if r.status() == reqwest::StatusCode::TOO_MANY_REQUESTS => {
					self.limiter.slow_down();
					retry_after = r
						.headers()
						.get(reqwest::header::RETRY_AFTER)
						.and_then(|v| v.to_str().ok())
						.and_then(|v| v.trim().parse::<u64>().ok())
						.map(Duration::from_secs);
					last_err = "Chorus Encore is busy (too many requests); try again in a minute".into();
				}
				Ok(r) if r.status().is_success() => match r.json::<SearchResponse>().await {
					Ok(parsed) => {
						self.limiter.speed_up();
						return Ok(parsed.data);
					}
					Err(e) => last_err = format!("invalid response: {e}"),
				},
				Ok(r) if r.status() == reqwest::StatusCode::BAD_REQUEST => {
					let text = r.text().await.unwrap_or_default();
					return Err(EncoreError::Rejected(text));
				}
				Ok(r) => last_err = format!("HTTP {}", r.status()),
				Err(e) => last_err = e.to_string(),
			}
		}
		Err(EncoreError::Network(last_err))
	}

	/// Size in bytes of a chart's .sng on the file host, via HEAD.
	pub async fn file_size(&self, md5: &str, no_video: bool) -> Option<u64> {
		let _permit = self.in_flight.acquire().await.ok()?;
		self.limiter.wait().await;
		let response = self.client.head(file_url(md5, no_video)).timeout(Duration::from_secs(20)).send().await.ok()?;
		if !response.status().is_success() {
			return None;
		}
		response.headers().get(reqwest::header::CONTENT_LENGTH)?.to_str().ok()?.parse().ok()
	}
}

pub fn file_url(md5: &str, no_video: bool) -> String {
	format!("{FILES_URL}/{md5}{}.sng", if no_video { "_novideo" } else { "" })
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn parses_real_search_rows() {
		let row = json!({
			"name": "Cult Of Personality", "artist": "Living Colour", "album": "Vivid", "genre": "Rock", "year": "1988",
			"charter": "Neversoft", "md5": "2111165cc84dbd26fd285cc9320ed9d1", "chartId": 12, "songId": null, "icon": "gh3",
			"hasVideoBackground": false, "album_track": 16000, "song_length": 296000, "modifiedTime": "2023-01-01T00:00:00.000Z",
			"albumArtMd5": "x", "notesData": { "instruments": ["guitar", "rhythm"], "hasVocals": true }
		});
		let chart: ApiChart = serde_json::from_value(row).unwrap();
		assert_eq!(chart.icon.as_deref(), Some("gh3"));
		assert_eq!(chart.instruments, vec!["guitar", "rhythm", "vocals"]);
		let fields = chart.folder_fields();
		assert_eq!(fields.album_track, "");
		assert_eq!(fields.charter, "Neversoft");

		// Our own serialization round-trips (instruments flattened).
		let back: ApiChart = serde_json::from_value(serde_json::to_value(&chart).unwrap()).unwrap();
		assert_eq!(back, chart);
	}

	#[test]
	fn tolerates_numbers_and_nulls() {
		let chart: ApiChart = serde_json::from_value(json!({ "md5": "a", "year": 1999, "name": null })).unwrap();
		assert_eq!(chart.year.as_deref(), Some("1999"));
		assert_eq!(chart.folder_fields().name, "Unknown Name");
	}

	#[test]
	fn builds_file_urls() {
		assert_eq!(file_url("abc", false), "https://files.enchor.us/abc.sng");
		assert_eq!(file_url("abc", true), "https://files.enchor.us/abc_novideo.sng");
	}
}
