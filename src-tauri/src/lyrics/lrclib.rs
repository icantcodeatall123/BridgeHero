//! LRCLIB API client (port of `searchLyrics`, `getLyrics`, `getLyricsById` and `httpGet`).

use std::fmt::Write as _;
use std::time::Duration;

use anyhow::{bail, Result};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

const LRCLIB_API: &str = "https://lrclib.net/api";

fn null_default<'de, D: Deserializer<'de>, T: Default + Deserialize<'de>>(d: D) -> Result<T, D::Error> {
	Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// `LyricsSearchResult` from src-shared/interfaces/lyrics.interface.ts. Nulls in the API's strings become "".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct LyricsSearchResult {
	pub id: i64,
	#[serde(default, deserialize_with = "null_default")]
	pub name: String,
	#[serde(default, deserialize_with = "null_default")]
	pub track_name: String,
	#[serde(default, deserialize_with = "null_default")]
	pub artist_name: String,
	#[serde(default, deserialize_with = "null_default")]
	pub album_name: String,
	#[serde(default, deserialize_with = "null_default")]
	pub duration: f64,
	#[serde(default, deserialize_with = "null_default")]
	pub instrumental: bool,
	#[serde(default)]
	pub plain_lyrics: Option<String>,
	#[serde(default)]
	pub synced_lyrics: Option<String>,
}

impl LyricsSearchResult {
	/// JavaScript truthiness of `syncedLyrics`.
	pub fn has_synced(&self) -> bool {
		self.synced_lyrics.as_deref().is_some_and(|s| !s.is_empty())
	}
}

/// JavaScript's `encodeURIComponent`.
pub fn encode_uri_component(s: &str) -> String {
	let mut out = String::with_capacity(s.len());
	for b in s.bytes() {
		match b {
			b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => out.push(char::from(b)),
			_ => {
				let _ = write!(out, "%{b:02X}");
			}
		}
	}
	out
}

/// GET returning the body; 404 and other non-200 statuses are errors, as in the TS.
async fn http_get(client: &reqwest::Client, url: &str) -> Result<String> {
	let response = client.get(url).timeout(Duration::from_secs(30)).send().await?;
	let status = response.status();
	if status == reqwest::StatusCode::NOT_FOUND {
		bail!("Not found");
	}
	if status != reqwest::StatusCode::OK {
		bail!("HTTP {}", status.as_u16());
	}
	Ok(response.text().await?)
}

/// Search results with synced lyrics that aren't instrumental. Network or parse failures give an empty list.
/// Entries that don't look like results are skipped rather than failing the whole search.
pub async fn search(client: &reqwest::Client, artist: &str, title: &str) -> Vec<LyricsSearchResult> {
	let url = format!("{LRCLIB_API}/search?q={}", encode_uri_component(&format!("{artist} {title}")));
	let body = match http_get(client, &url).await {
		Ok(body) => body,
		Err(err) => {
			log::warn!("LRCLIB search failed: {err:#}");
			return Vec::new();
		}
	};
	parse_search(&body)
}

pub fn parse_search(body: &str) -> Vec<LyricsSearchResult> {
	match serde_json::from_str::<Vec<Value>>(body) {
		Ok(items) => items
			.into_iter()
			.filter_map(|v| serde_json::from_value::<LyricsSearchResult>(v).ok())
			.filter(|r| r.has_synced() && !r.instrumental)
			.collect(),
		Err(err) => {
			log::warn!("LRCLIB search returned unexpected data: {err}");
			Vec::new()
		}
	}
}

/// Exact match by track details; `None` unless it has synced lyrics.
pub async fn get(client: &reqwest::Client, artist: &str, title: &str, album: Option<&str>, duration: Option<f64>) -> Option<LyricsSearchResult> {
	let mut url = format!("{LRCLIB_API}/get?artist_name={}&track_name={}", encode_uri_component(artist), encode_uri_component(title));
	if let Some(album) = album.filter(|a| !a.is_empty()) {
		url.push_str(&format!("&album_name={}", encode_uri_component(album)));
	}
	// `if (duration)`: 0 and NaN are skipped; Math.round.
	if let Some(duration) = duration.filter(|d| *d != 0.0 && d.is_finite()) {
		url.push_str(&format!("&duration={}", (duration + 0.5).floor() as i64));
	}
	let body = http_get(client, &url).await.ok()?;
	serde_json::from_str::<LyricsSearchResult>(&body).ok().filter(LyricsSearchResult::has_synced)
}

/// By LRCLIB id (returned even without synced lyrics).
pub async fn get_by_id(client: &reqwest::Client, id: i64) -> Option<LyricsSearchResult> {
	let body = http_get(client, &format!("{LRCLIB_API}/get/{id}")).await.ok()?;
	serde_json::from_str(&body).ok()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn encodes_like_encode_uri_component() {
		assert_eq!(encode_uri_component("AC/DC Back in Black"), "AC%2FDC%20Back%20in%20Black");
		assert_eq!(encode_uri_component("Mot\u{f6}rhead & co (live)!*'~_.-"), "Mot%C3%B6rhead%20%26%20co%20(live)!*'~_.-");
		assert_eq!(encode_uri_component("a+b=c?d#e"), "a%2Bb%3Dc%3Fd%23e");
	}

	#[test]
	fn parses_and_filters_search_results() {
		let body = r#"[
			{"id": 1, "name": "A", "trackName": "A", "artistName": "X", "albumName": null, "duration": 200.5, "instrumental": false, "plainLyrics": "a", "syncedLyrics": "[00:01.00]a"},
			{"id": 2, "name": "B", "trackName": "B", "artistName": "X", "albumName": "Al", "duration": 100, "instrumental": false, "plainLyrics": "b", "syncedLyrics": null},
			{"id": 3, "name": "C", "trackName": "C", "artistName": "X", "albumName": "Al", "duration": 100, "instrumental": true, "plainLyrics": null, "syncedLyrics": "[00:01.00]c"},
			{"id": 4, "syncedLyrics": ""},
			{"name": "no id", "syncedLyrics": "[00:01.00]x"},
			"junk"
		]"#;
		let results = parse_search(body);
		assert_eq!(results.len(), 1);
		assert_eq!(results[0].id, 1);
		assert_eq!(results[0].album_name, "");
		let json = serde_json::to_value(&results[0]).unwrap();
		assert_eq!(json["trackName"], "A");
		assert_eq!(json["syncedLyrics"], "[00:01.00]a");
		assert_eq!(json["plainLyrics"], "a");
		assert_eq!(json["duration"], 200.5);
		assert!(parse_search("{\"error\": true}").is_empty());
		assert!(parse_search("not json").is_empty());
	}

	fn client() -> reqwest::Client {
		reqwest::Client::builder().user_agent("lyrics-client-test").build().unwrap()
	}

	#[tokio::test]
	#[ignore = "network: queries lrclib.net"]
	async fn live_search_get_and_get_by_id() {
		let client = client();
		let results = search(&client, "Rick Astley", "Never Gonna Give You Up").await;
		assert!(!results.is_empty());
		assert!(results.iter().all(|r| r.has_synced() && !r.instrumental));
		let by_id = get_by_id(&client, results[0].id).await.expect("lookup by id");
		assert_eq!(by_id.id, results[0].id);
		let exact = get(&client, "Rick Astley", "Never Gonna Give You Up", None, None).await;
		assert!(exact.is_some_and(|r| r.has_synced()));
		assert!(get_by_id(&client, 0).await.is_none());
	}
}
