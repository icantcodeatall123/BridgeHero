//! Album art search through the iTunes Search API (free, no key), as in ImageService.ts.

use std::time::Duration;

use anyhow::{Context, Result};
use serde_json::Value;

use super::{read_body_capped, AlbumArtResult};

/// Largest search response read (ten results are a few KB).
const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

/// JavaScript's `encodeURIComponent`: everything except `A-Z a-z 0-9 - _ . ! ~ * ' ( )` is percent-encoded as UTF-8.
pub fn encode_uri_component(s: &str) -> String {
	let mut out = String::with_capacity(s.len() * 3);
	for b in s.bytes() {
		if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')') {
			out.push(b as char);
		} else {
			out.push_str(&format!("%{b:02X}"));
		}
	}
	out
}

/// `album ? \`${artist} ${album}\`.trim() : artist.trim()`
pub fn build_query(artist: &str, album: &str) -> String {
	if album.is_empty() { artist.trim().to_string() } else { format!("{artist} {album}").trim().to_string() }
}

pub fn search_url(query: &str) -> String {
	format!("https://itunes.apple.com/search?term={}&entity=album&limit=10", encode_uri_component(query))
}

/// Each result's `artworkUrl100` becomes a 600×600 "large" and a 300×300 "medium" entry. Like JavaScript's
/// `String.replace` with a string pattern, only the first `100x100` is rewritten.
pub fn parse_results(json: &Value) -> Vec<AlbumArtResult> {
	let mut results = Vec::new();
	let Some(items) = json.get("results").and_then(Value::as_array) else { return results };
	for item in items {
		let Some(art) = item.get("artworkUrl100").and_then(Value::as_str).filter(|s| !s.is_empty()) else { continue };
		// Then the TS's second replace ("100x100bb" -> "600x600bb"), which only matches a second occurrence.
		let large = art.replacen("100x100", "600x600", 1).replacen("100x100bb", "600x600bb", 1);
		results.push(AlbumArtResult { url: large, size: "large", source: "itunes" });
		results.push(AlbumArtResult { url: art.replacen("100x100", "300x300", 1), size: "medium", source: "itunes" });
	}
	results
}

async fn search_itunes(http: &reqwest::Client, artist: &str, album: &str) -> Result<Vec<AlbumArtResult>> {
	let url = search_url(&build_query(artist, album));
	let response = http.get(&url).timeout(Duration::from_secs(30)).send().await?.error_for_status()?;
	let body = read_body_capped(response, MAX_RESPONSE_BYTES, |_, _| {}).await?;
	let json: Value = serde_json::from_slice(&body).context("iTunes returned invalid JSON")?;
	Ok(parse_results(&json))
}

/// Searches `artist album`; if that finds nothing (or fails), searches the artist alone. Never fails: errors are
/// logged and give an empty list, like the TS.
pub async fn search_album_art(http: &reqwest::Client, artist: &str, album: &str) -> Vec<AlbumArtResult> {
	let mut results = match search_itunes(http, artist, album).await {
		Ok(r) => r,
		Err(err) => {
			log::warn!("iTunes search failed: {err:#}");
			Vec::new()
		}
	};
	if results.is_empty() {
		match search_itunes(http, artist, "").await {
			Ok(r) => results = r,
			Err(err) => log::warn!("iTunes artist search failed: {err:#}"),
		}
	}
	results
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn encodes_like_encode_uri_component() {
		assert_eq!(encode_uri_component("AC/DC Back in Black"), "AC%2FDC%20Back%20in%20Black");
		assert_eq!(encode_uri_component("Guns N' Roses (Live)!*~._-"), "Guns%20N'%20Roses%20(Live)!*~._-");
		assert_eq!(encode_uri_component("Mötley Crüe & co?=#+"), "M%C3%B6tley%20Cr%C3%BCe%20%26%20co%3F%3D%23%2B");
		assert_eq!(encode_uri_component(""), "");
	}

	#[test]
	fn builds_queries_and_urls() {
		assert_eq!(build_query("  Muse ", "Absolution "), "Muse  Absolution");
		assert_eq!(build_query(" Muse ", ""), "Muse");
		assert_eq!(build_query("", "Absolution"), "Absolution");
		assert_eq!(
			search_url(&build_query("Muse", "Black Holes & Revelations")),
			"https://itunes.apple.com/search?term=Muse%20Black%20Holes%20%26%20Revelations&entity=album&limit=10"
		);
	}

	#[test]
	fn rewrites_artwork_urls() {
		let json = serde_json::json!({
			"resultCount": 3,
			"results": [
				{ "artworkUrl100": "https://is1.mzstatic.com/image/thumb/a/100x100bb.jpg" },
				{ "collectionName": "no art" },
				{ "artworkUrl100": "https://x/100x100/100x100bb.png" },
				{ "artworkUrl100": 42 }
			]
		});
		let results = parse_results(&json);
		let urls: Vec<(&str, &str)> = results.iter().map(|r| (r.url.as_str(), r.size)).collect();
		assert_eq!(
			urls,
			vec![
				("https://is1.mzstatic.com/image/thumb/a/600x600bb.jpg", "large"),
				("https://is1.mzstatic.com/image/thumb/a/300x300bb.jpg", "medium"),
				("https://x/600x600/600x600bb.png", "large"),
				("https://x/300x300/100x100bb.png", "medium"),
			]
		);
		assert!(results.iter().all(|r| r.source == "itunes"));
		assert!(parse_results(&serde_json::json!({ "errorMessage": "x" })).is_empty());
		assert_eq!(
			serde_json::to_value(&results[0]).unwrap(),
			serde_json::json!({ "url": "https://is1.mzstatic.com/image/thumb/a/600x600bb.jpg", "size": "large", "source": "itunes" })
		);
	}

	#[tokio::test]
	#[ignore = "needs the network (iTunes Search API)"]
	async fn live_itunes_search() {
		let http = reqwest::Client::builder().user_agent("BridgeHero-test").build().unwrap();
		let results = search_album_art(&http, "Muse", "Absolution").await;
		assert!(!results.is_empty());
		assert!(results[0].url.contains("600x600"));
	}
}
