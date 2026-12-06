//! Text normalization for matching setlist songs to Encore charts.

use unicode_normalization::UnicodeNormalization;

/// Lowercases, strips accents, unifies punctuation, turns `&`/`+`/`'n'` into "and" and keeps only letters, digits and single spaces.
pub fn words(s: &str) -> String {
	let folded: String = s
		.nfkd()
		.filter(|c| !unicode_normalization::char::is_combining_mark(*c))
		.flat_map(char::to_lowercase)
		.map(|c| match c {
			'’' | '‘' | '`' | '´' => '\'',
			'–' | '—' | '‐' | '‒' => '-',
			_ => c,
		})
		.collect();
	let folded = folded.replace('&', " and ").replace(" + ", " and ").replace("'n'", " and ").replace(" n' ", " and ");
	let mut out = String::with_capacity(folded.len());
	let mut pending_space = false;
	for c in folded.chars() {
		if c.is_alphanumeric() {
			if pending_space && !out.is_empty() {
				out.push(' ');
			}
			pending_space = false;
			out.push(c);
		} else if c == '\'' || c == '.' {
			// Drop apostrophes and periods inside words ("don't" -> "dont", "R.E.M." -> "rem").
		} else {
			pending_space = true;
		}
	}
	// Unify a few common spellings.
	out.split(' ')
		.map(|w| match w {
			"n" => "and",
			"pt" => "part",
			"vs" => "versus",
			_ => w,
		})
		.collect::<Vec<_>>()
		.join(" ")
}

fn strip_leading_the(s: &str) -> &str {
	s.strip_prefix("the ").unwrap_or(s)
}

/// A title split into its main text and any bracketed groups: "Song (Live) [Remix]" -> ("song", ["live", "remix"]).
#[derive(Debug, Clone, PartialEq)]
pub struct TitleKey {
	/// Words with bracket groups removed.
	pub core: String,
	/// Words with bracket characters removed but their contents kept.
	pub full: String,
	/// Each bracket group's words.
	pub groups: Vec<String>,
}

pub fn title_key(title: &str) -> TitleKey {
	let mut core = String::new();
	let mut full = String::new();
	let mut groups = Vec::new();
	let mut depth = 0usize;
	let mut group = String::new();
	for c in title.chars() {
		match c {
			'(' | '[' | '{' => {
				if depth == 0 {
					group.clear();
				} else {
					group.push(' ');
				}
				depth += 1;
				full.push(' ');
			}
			')' | ']' | '}' if depth > 0 => {
				depth -= 1;
				if depth == 0 {
					let g = words(&group);
					if !g.is_empty() {
						groups.push(g);
					}
				} else {
					group.push(' ');
				}
				full.push(' ');
			}
			_ => {
				full.push(c);
				if depth == 0 {
					core.push(c);
				} else {
					group.push(c);
				}
			}
		}
	}
	if depth > 0 {
		// Unbalanced: treat the unclosed group as part of the core.
		core.push(' ');
		core.push_str(&group);
	}
	let core_words = words(&core);
	let full_words = words(&full);
	TitleKey {
		core: strip_leading_the(&core_words).to_string(),
		full: strip_leading_the(&full_words).to_string(),
		groups,
	}
}

/// Artist forms to compare: the whole name, the name without spaces, and the primary artist (before feat./&/with/,).
#[derive(Debug, Clone, PartialEq)]
pub struct ArtistKey {
	pub full: String,
	pub compact: String,
	pub primary: String,
}

pub fn artist_key(artist: &str) -> ArtistKey {
	let w = words(artist);
	let full = strip_leading_the(&w).to_string();
	let compact = full.replace(' ', "");
	let mut primary = full.clone();
	for sep in [" featuring ", " feat ", " ft ", " with ", " and ", " x ", " versus "] {
		if let Some(i) = primary.find(sep) {
			primary.truncate(i);
		}
	}
	if let Some(i) = artist.find(',') {
		let first = words(&artist[..i]);
		let first = strip_leading_the(&first).to_string();
		if !first.is_empty() && first.len() < primary.len() {
			primary = first;
		}
	}
	ArtistKey { full, compact, primary }
}

/// Words in bracket groups / suffixes that mark an alternate version of a song rather than the song itself.
const VARIANT_WORDS: &[&str] = &[
	"live", "remix", "mix", "cover", "extended", "coop", "co op", "mute", "convert", "converted", "full band", "alternate",
	"alternative", "alt", "acoustic", "demo", "instrumental", "karaoke", "remaster", "remastered", "remake", "version",
	"edit", "rerecorded", "re recorded", "rerecord", "re record", "ghl", "6 fret", "six fret", "overchart", "rechart",
	"recharted", "chart", "duet", "2x", "double bass", "harmonies", "harmony", "drum", "drums", "bass", "vocal", "vocals",
	"guitar", "keys", "pro", "real", "test", "practice", "medley", "mashup", "parody", "orchestral", "symphonic", "unplugged",
	"session", "rehearsal", "radio", "single", "intro", "outro", "short", "long", "full", "complete", "end", "encore",
	"bonus", "expert", "hard", "remastered version", "anniversary", "deluxe", "speed", "sped up", "slowed", "nightcore",
	"8 bit", "8bit", "chiptune", "sfx", "custom", "fixed", "fix", "upgrade", "upgraded", "update", "updated", "rb", "rb3",
	"rb4", "gh", "gh3", "gh2", "ghwt", "ghm", "gh5", "ghvh", "ghwor", "ghsh", "gha", "gh80s", "ghl version", "dlc",
];

/// Labels for each group in `extra` that looks like a variant tag.
pub fn variant_labels(extra: &[String]) -> Vec<String> {
	extra
		.iter()
		.filter(|g| {
			let padded = format!(" {g} ");
			VARIANT_WORDS.iter().any(|w| padded.contains(&format!(" {w} ")))
		})
		.cloned()
		.collect()
}

/// Similarity in 0..=1 (normalized Levenshtein).
pub fn similarity(a: &str, b: &str) -> f64 {
	strsim::normalized_levenshtein(a, b)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn words_normalizes() {
		assert_eq!(words("Through The Fire & Flames"), "through the fire and flames");
		assert_eq!(words("Don't Stop Believin'"), "dont stop believin");
		assert_eq!(words("Mötley Crüe"), "motley crue");
		assert_eq!(words("R.E.M."), "rem");
		assert_eq!(words("Rock 'n' Roll"), "rock and roll");
		assert_eq!(words("Rock N Roll"), "rock and roll");
		assert_eq!(words("  AC/DC  "), "ac dc");
		assert_eq!(words("Pt. 2"), "part 2");
	}

	#[test]
	fn title_keys() {
		let k = title_key("Cult Of Personality (Alternative Version) (Mute Test)");
		assert_eq!(k.core, "cult of personality");
		assert_eq!(k.groups, vec!["alternative version", "mute test"]);
		let reaper = title_key("(Don't Fear) The Reaper");
		assert_eq!(reaper.core, "reaper");
		assert_eq!(reaper.full, "dont fear the reaper");
		let plain = title_key("Don't Fear the Reaper");
		assert_eq!(plain.full, reaper.full);
		assert_eq!(title_key("The Trooper").core, "trooper");
	}

	#[test]
	fn artist_keys() {
		assert_eq!(artist_key("Dragonforce").compact, artist_key("DragonForce").compact);
		assert_eq!(artist_key("The Who").full, "who");
		assert_eq!(artist_key("Jay-Z featuring Linkin Park").primary, "jay z");
		assert_eq!(artist_key("Living Colour, GHX").primary, "living colour");
		assert_eq!(artist_key("Simon & Garfunkel").full, "simon and garfunkel");
	}

	#[test]
	fn variants() {
		assert_eq!(variant_labels(&["co op".into()]), vec!["co op"]);
		assert_eq!(variant_labels(&["gh3 full band".into()]), vec!["gh3 full band"]);
		assert!(variant_labels(&["let the bodies hit the floor".into()]).is_empty());
		assert!(variant_labels(&["feat john".into()]).is_empty());
	}
}
