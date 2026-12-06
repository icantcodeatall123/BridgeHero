//! Picks the best Encore chart for one setlist song, by tier:
//! 1. the official rip from this game (icon matches the game), 2. the same song from another official game,
//! 3. a community chart. Variants (Live, Co-op, Mute, Convert...) are never picked automatically.

use std::cmp::Ordering;
use std::collections::HashSet;

use serde::Serialize;

use super::normalize::{artist_key, similarity, title_key, variant_labels, ArtistKey, TitleKey};
use crate::encore::ApiChart;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, PartialOrd, Ord, Hash)]
pub enum Tier {
	#[serde(rename = "official")]
	Official = 1,
	#[serde(rename = "otherOfficial")]
	OtherOfficial = 2,
	#[serde(rename = "custom")]
	Custom = 3,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
	pub chart: ApiChart,
	pub tier: Tier,
	pub exact_title: bool,
	pub exact_artist: bool,
	/// Bracket groups in the chart title that the setlist title doesn't have, e.g. ["co op"].
	pub extra: Vec<String>,
	/// The subset of `extra` that marks an alternate version.
	pub variant: Vec<String>,
	pub full_band: bool,
	pub by_developer: bool,
}

impl Candidate {
	pub fn high_confidence(&self) -> bool {
		self.exact_title && self.exact_artist
	}
}

#[derive(Debug, Clone)]
pub struct MatchPolicy<'a> {
	/// Icons of this game's official rips for the part being matched (disc or DLC).
	pub game_icons: &'a [String],
	/// Icons of every official game.
	pub official_icons: &'a HashSet<String>,
	/// Charter names of the game's developer(s), lowercase.
	pub developers: &'a [String],
	pub prefer_full_band: bool,
	pub allow_other_official: bool,
	pub allow_custom: bool,
	/// Guitar Hero sets prefer charts with 5-fret lead guitar.
	pub wants_guitar: bool,
}

pub struct SongQuery {
	title: TitleKey,
	artist: ArtistKey,
}

impl SongQuery {
	pub fn new(artist: &str, title: &str) -> Self {
		SongQuery { title: title_key(title), artist: artist_key(artist) }
	}
}

fn title_matches(song: &TitleKey, chart: &TitleKey) -> Option<bool> {
	let pairs = [(&song.full, &chart.full), (&song.core, &chart.core), (&song.full, &chart.core), (&song.core, &chart.full)];
	if pairs.iter().any(|(a, b)| !a.is_empty() && a == b) {
		return Some(true);
	}
	// Spelling differences in longer titles ("Fourty" vs "Forty").
	let (a, b) = (&song.core, &chart.core);
	if a.len() >= 8 && b.len() >= 8 && similarity(a, b) >= 0.9 {
		return Some(false);
	}
	None
}

fn artist_matches(song: &ArtistKey, chart: &ArtistKey) -> Option<bool> {
	if song.full.is_empty() || chart.full.is_empty() {
		return None;
	}
	if song.full == chart.full || song.compact == chart.compact || (!song.primary.is_empty() && song.primary == chart.primary) {
		return Some(true);
	}
	let contains = |hay: &str, needle: &str| needle.len() >= 3 && format!(" {hay} ").contains(&format!(" {needle} "));
	if contains(&chart.full, &song.full) || contains(&song.full, &chart.full) || contains(&chart.full, &song.primary) {
		return Some(true);
	}
	if similarity(&song.compact, &chart.compact) >= 0.88 {
		return Some(false);
	}
	None
}

/// Evaluates one chart against the song. `None` = not the same song.
pub fn evaluate(song: &SongQuery, chart: &ApiChart, policy: &MatchPolicy) -> Option<Candidate> {
	let chart_title = title_key(chart.name.as_deref().unwrap_or(""));
	let chart_artist = artist_key(chart.artist.as_deref().unwrap_or(""));
	let exact_title = title_matches(&song.title, &chart_title)?;
	let exact_artist = artist_matches(&song.artist, &chart_artist)?;

	let extra: Vec<String> = if chart_title.full == song.title.full {
		Vec::new()
	} else {
		chart_title.groups.iter().filter(|g| !song.title.groups.contains(g)).cloned().collect()
	};
	let mut variant = variant_labels(&extra);
	let full_band = extra.iter().any(|g| g.contains("full band"));
	if full_band && policy.prefer_full_band {
		// Full-band upgrades are allowed (and preferred) when the setting is on, unless also tagged as something else
		// ("GH3 Full Band" is fine; "Full Band (Live)" is still a variant).
		variant.retain(|g| {
			let rest: String = g
				.replace("full band", " ")
				.split_whitespace()
				.filter(|w| !(w.starts_with("gh") || w.starts_with("rb")))
				.collect::<Vec<_>>()
				.join(" ");
			!variant_labels(&[rest]).is_empty()
		});
	}

	let icon = chart.icon.as_deref().unwrap_or("").to_lowercase();
	let tier = if !icon.is_empty() && policy.game_icons.iter().any(|i| i.eq_ignore_ascii_case(&icon)) {
		Tier::Official
	} else if !icon.is_empty() && policy.official_icons.contains(&icon) {
		Tier::OtherOfficial
	} else {
		Tier::Custom
	};
	let charter = chart.charter.as_deref().unwrap_or("").to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
	let by_developer = policy.developers.iter().any(|d| charter == *d);

	Some(Candidate { chart: chart.clone(), tier, exact_title, exact_artist, extra, variant, full_band, by_developer })
}

fn instrument_count(c: &Candidate) -> usize {
	c.chart.instruments.iter().filter(|i| !i.ends_with("ghl")).count()
}

fn has_guitar(c: &Candidate) -> bool {
	c.chart.instruments.iter().any(|i| i == "guitar")
}

/// Higher is better within a tier.
fn compare(a: &Candidate, b: &Candidate, policy: &MatchPolicy) -> Ordering {
	let key = |c: &Candidate| {
		(
			policy.prefer_full_band && c.full_band,
			c.high_confidence(),
			c.extra.is_empty(),
			c.by_developer,
			!policy.wants_guitar || has_guitar(c),
			instrument_count(c),
		)
	};
	key(a)
		.cmp(&key(b))
		.then_with(|| a.chart.modified_time.cmp(&b.chart.modified_time))
		// Lower chart id first for determinism (reversed because higher = better).
		.then_with(|| b.chart.chart_id.cmp(&a.chart.chart_id))
}

pub struct MatchOutcome {
	pub chosen: Option<Candidate>,
	/// Other plausible charts (including variants), best first.
	pub alternatives: Vec<Candidate>,
}

pub fn choose(song: &SongQuery, charts: &[ApiChart], policy: &MatchPolicy) -> MatchOutcome {
	let mut seen = HashSet::new();
	let mut candidates: Vec<Candidate> = charts
		.iter()
		.filter(|c| seen.insert(c.md5.clone()))
		.filter_map(|c| evaluate(song, c, policy))
		.collect();
	candidates.sort_by(|a, b| a.tier.cmp(&b.tier).then_with(|| compare(b, a, policy)));

	let allowed = |c: &Candidate| match c.tier {
		Tier::Official => true,
		Tier::OtherOfficial => policy.allow_other_official,
		Tier::Custom => policy.allow_custom,
	};
	let chosen_index = candidates.iter().position(|c| c.variant.is_empty() && allowed(c));
	let chosen = chosen_index.map(|i| candidates.remove(i));
	candidates.truncate(8);
	MatchOutcome { chosen, alternatives: candidates }
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	fn chart(name: &str, artist: &str, charter: &str, icon: &str, id: i64, instruments: &[&str]) -> ApiChart {
		serde_json::from_value(json!({
			"name": name, "artist": artist, "charter": charter, "icon": icon, "md5": format!("md5-{id}"), "chartId": id,
			"notesData": { "instruments": instruments }, "modifiedTime": "2022-01-01T00:00:00Z"
		}))
		.unwrap()
	}

	fn policy<'a>(game: &'a [String], official: &'a HashSet<String>, devs: &'a [String]) -> MatchPolicy<'a> {
		MatchPolicy {
			game_icons: game,
			official_icons: official,
			developers: devs,
			prefer_full_band: false,
			allow_other_official: true,
			allow_custom: true,
			wants_guitar: true,
		}
	}

	/// The real Encore rows for "Cult of Personality" (Dec 2026).
	fn cult_rows() -> Vec<ApiChart> {
		vec![
			chart("Cult Of Personality", "Living Colour", "Neversoft & JohnieCanine", "johniecanine", 1, &["guitar"]),
			chart("Cult of Personality", "Living Colour", "FreeStyleGames", "ghtv", 2, &["guitarghl"]),
			chart("Cult of Personality", "Living Colour", "Harmonix", "rbb", 3, &["guitar", "bass", "drums"]),
			chart("Cult Of Personality", "Living Colour", "Neversoft", "gh3", 4, &["guitar", "rhythm"]),
			chart("Cult of Personality", "Living Colour", "Beenox,  Neversoft", "ghsh", 5, &["guitar", "bass", "drums"]),
			chart("Cult Of Personality (Extended)", "Living Colour, GHX", "GHX", "ghx2setlist", 6, &["guitar"]),
			chart("Cult of Personality (Original Version)", "Living Colour", "xX760Xx", "facelift", 7, &["guitar"]),
			chart("Cult Of Personality (GH3 Full Band)", "Living Colour", "Neversoft, 4EverfreeBrony", "gh3", 8, &["guitar", "bass", "drums", "vocals"]),
			chart("Cult Of Personality (Alternative Version) (Mute Test)", "Living Colour", "Neversoft", "gh3", 9, &["guitar"]),
			chart("Cult of Personality (GH3 Convert)", "Living Colour", "Capta1n_GH, Neversoft", "", 10, &["guitar"]),
		]
	}

	#[test]
	fn picks_the_games_own_rip() {
		let game = vec!["gh3".to_string()];
		let official: HashSet<String> = ["gh3", "ghsh", "rbb", "ghtv"].iter().map(|s| s.to_string()).collect();
		let devs = vec!["neversoft".to_string()];
		let out = choose(&SongQuery::new("Living Colour", "Cult of Personality"), &cult_rows(), &policy(&game, &official, &devs));
		let chosen = out.chosen.unwrap();
		assert_eq!(chosen.chart.chart_id, Some(4));
		assert_eq!(chosen.tier, Tier::Official);
		assert!(chosen.high_confidence());
		// Variants are kept as alternatives but never chosen.
		assert!(out.alternatives.iter().any(|c| c.chart.chart_id == Some(9) && !c.variant.is_empty()));
	}

	#[test]
	fn prefers_full_band_when_asked() {
		let game = vec!["gh3".to_string()];
		let official: HashSet<String> = ["gh3"].iter().map(|s| s.to_string()).collect();
		let devs = vec!["neversoft".to_string()];
		let mut p = policy(&game, &official, &devs);
		p.prefer_full_band = true;
		let out = choose(&SongQuery::new("Living Colour", "Cult of Personality"), &cult_rows(), &p);
		assert_eq!(out.chosen.unwrap().chart.chart_id, Some(8));
	}

	#[test]
	fn falls_back_to_other_official_then_custom() {
		let game = vec!["gh2".to_string()]; // pretend the song is on GH2, which has no rip here
		let official: HashSet<String> = ["gh2", "gh3", "ghsh", "rbb", "ghtv"].iter().map(|s| s.to_string()).collect();
		let devs = vec!["harmonix".to_string()];
		let p = policy(&game, &official, &devs);
		let out = choose(&SongQuery::new("Living Colour", "Cult of Personality"), &cult_rows(), &p);
		let chosen = out.chosen.unwrap();
		assert_eq!(chosen.tier, Tier::OtherOfficial);
		// ghsh/rbb have more instruments than gh3 and both have guitar; ghtv (6-fret only) loses.
		assert!(matches!(chosen.chart.chart_id, Some(3) | Some(5)));

		let mut no_official = p.clone();
		no_official.allow_other_official = false;
		let out = choose(&SongQuery::new("Living Colour", "Cult of Personality"), &cult_rows(), &no_official);
		assert_eq!(out.chosen.unwrap().tier, Tier::Custom);

		let mut nothing = no_official.clone();
		nothing.allow_custom = false;
		assert!(choose(&SongQuery::new("Living Colour", "Cult of Personality"), &cult_rows(), &nothing).chosen.is_none());
	}

	#[test]
	fn ignores_covers_by_other_artists_and_other_songs() {
		let game = vec!["gh3".to_string()];
		let official: HashSet<String> = ["gh3"].iter().map(|s| s.to_string()).collect();
		let devs = vec!["neversoft".to_string()];
		let rows = vec![
			chart("Through The Fire And Flames", "Housebound Ska Collective", "Justin?", "justin", 1, &["guitar"]),
			chart("Through the Fire and Flames (DragonForce Cover)", "Melodicka Bros", "x", "indp", 2, &["guitar"]),
			chart("Through The Fire & Flames", "Dragonforce", "Neversoft", "gh3", 3, &["guitar"]),
			chart("Through The Fire & Flames (Co-op)", "Dragonforce", "Neversoft", "gh3", 4, &["guitar"]),
			chart("Fire", "Dragonforce", "x", "", 5, &["guitar"]),
		];
		let out = choose(&SongQuery::new("DragonForce", "Through the Fire and Flames"), &rows, &policy(&game, &official, &devs));
		assert_eq!(out.chosen.unwrap().chart.chart_id, Some(3));
		assert!(out.alternatives.iter().all(|c| c.chart.chart_id != Some(1) && c.chart.chart_id != Some(2) && c.chart.chart_id != Some(5)));
	}

	#[test]
	fn fuzzy_spelling_is_low_confidence() {
		let game = vec!["x".to_string()];
		let official = HashSet::new();
		let devs = vec![];
		let rows = vec![chart("Sweet Child O Mine", "Guns N Roses", "c", "", 1, &["guitar"])];
		let out = choose(&SongQuery::new("Guns N' Roses", "Sweet Child o' Mine"), &rows, &policy(&game, &official, &devs));
		assert!(out.chosen.unwrap().high_confidence());
		let rows = vec![chart("Sweet Child of Mine", "Guns N Roses", "c", "", 1, &["guitar"])];
		let out = choose(&SongQuery::new("Guns N' Roses", "Sweet Child o' Mine"), &rows, &policy(&game, &official, &devs));
		let c = out.chosen.unwrap();
		assert!(!c.exact_title);
		assert!(!c.high_confidence());
	}
}
