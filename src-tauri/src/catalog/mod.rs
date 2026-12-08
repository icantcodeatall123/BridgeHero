//! The local library catalog (port of CatalogDatabase.ts). Types match src-shared/interfaces/catalog.interface.ts.

pub mod commands;
pub mod scanner;

use std::collections::HashMap;

use rusqlite::types::Value as SqlValue;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::db::Db;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ChartRecord {
	pub id: i64,
	pub path: String,
	pub name: String,
	pub artist: String,
	pub album: String,
	pub genre: String,
	pub year: Option<i64>,
	pub charter: String,
	#[serde(rename = "diff_guitar")]
	pub diff_guitar: Option<i64>,
	#[serde(rename = "diff_bass")]
	pub diff_bass: Option<i64>,
	#[serde(rename = "diff_drums")]
	pub diff_drums: Option<i64>,
	#[serde(rename = "diff_keys")]
	pub diff_keys: Option<i64>,
	#[serde(rename = "diff_vocals")]
	pub diff_vocals: Option<i64>,
	#[serde(rename = "diff_rhythm")]
	pub diff_rhythm: Option<i64>,
	#[serde(rename = "diff_guitarghl")]
	pub diff_guitarghl: Option<i64>,
	#[serde(rename = "diff_bassghl")]
	pub diff_bassghl: Option<i64>,
	pub has_guitar: bool,
	pub has_bass: bool,
	pub has_drums: bool,
	pub has_keys: bool,
	pub has_vocals: bool,
	pub has_rhythm: bool,
	#[serde(rename = "hasGHL")]
	pub has_ghl: bool,
	pub guitar_diffs: String,
	pub bass_diffs: String,
	pub drums_diffs: String,
	pub keys_diffs: String,
	pub vocals_diffs: String,
	pub rhythm_diffs: String,
	pub ghl_guitar_diffs: String,
	pub ghl_bass_diffs: String,
	pub chart_type: Option<String>,
	pub has_video: bool,
	pub has_background: bool,
	pub has_album_art: bool,
	pub has_stems: bool,
	pub has_lyrics: bool,
	pub song_length: Option<i64>,
	pub preview_start: Option<i64>,
	pub chorus_id: Option<String>,
	pub folder_hash: String,
	pub last_scanned: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CatalogFilter {
	pub search: Option<String>,
	pub artist: Option<String>,
	pub charter: Option<String>,
	pub genre: Option<String>,
	pub album: Option<String>,
	pub has_video: Option<bool>,
	pub has_background: Option<bool>,
	pub has_album_art: Option<bool>,
	pub has_lyrics: Option<bool>,
	pub chart_type: Option<String>,
	pub has_guitar: Option<bool>,
	pub has_bass: Option<bool>,
	pub has_drums: Option<bool>,
	pub has_keys: Option<bool>,
	pub has_vocals: Option<bool>,
	pub guitar_diff: Option<String>,
	pub bass_diff: Option<String>,
	pub drums_diff: Option<String>,
	pub keys_diff: Option<String>,
	pub min_difficulty: Option<i64>,
	pub max_difficulty: Option<i64>,
	pub instrument: Option<String>,
	pub sort_by: Option<String>,
	pub sort_direction: Option<String>,
	pub limit: Option<i64>,
	pub offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogStats {
	pub total_charts: i64,
	pub with_video: i64,
	pub with_background: i64,
	pub with_album_art: i64,
	pub with_lyrics: i64,
	pub unique_artists: i64,
	pub unique_charters: i64,
}

#[derive(Debug, Clone, Copy)]
pub enum AssetFlag {
	Video,
	Background,
	AlbumArt,
	Lyrics,
}

impl AssetFlag {
	fn column(self) -> &'static str {
		match self {
			AssetFlag::Video => "hasVideo",
			AssetFlag::Background => "hasBackground",
			AssetFlag::AlbumArt => "hasAlbumArt",
			AssetFlag::Lyrics => "hasLyrics",
		}
	}
}

/// Schema migration for the catalog (added to the shared database's migration list).
pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS charts (
	id INTEGER PRIMARY KEY AUTOINCREMENT,
	path TEXT UNIQUE NOT NULL,
	name TEXT NOT NULL DEFAULT '',
	artist TEXT NOT NULL DEFAULT '',
	album TEXT DEFAULT '',
	genre TEXT DEFAULT '',
	year INTEGER,
	charter TEXT DEFAULT '',
	diff_guitar INTEGER, diff_bass INTEGER, diff_drums INTEGER, diff_keys INTEGER, diff_vocals INTEGER,
	diff_rhythm INTEGER, diff_guitarghl INTEGER, diff_bassghl INTEGER,
	hasGuitar INTEGER DEFAULT 0, hasBass INTEGER DEFAULT 0, hasDrums INTEGER DEFAULT 0, hasKeys INTEGER DEFAULT 0,
	hasVocals INTEGER DEFAULT 0, hasRhythm INTEGER DEFAULT 0, hasGHL INTEGER DEFAULT 0,
	guitarDiffs TEXT DEFAULT '', bassDiffs TEXT DEFAULT '', drumsDiffs TEXT DEFAULT '', keysDiffs TEXT DEFAULT '',
	vocalsDiffs TEXT DEFAULT '', rhythmDiffs TEXT DEFAULT '', ghlGuitarDiffs TEXT DEFAULT '', ghlBassDiffs TEXT DEFAULT '',
	chartType TEXT,
	hasVideo INTEGER DEFAULT 0, hasBackground INTEGER DEFAULT 0, hasAlbumArt INTEGER DEFAULT 0,
	hasStems INTEGER DEFAULT 0, hasLyrics INTEGER DEFAULT 0,
	songLength INTEGER, previewStart INTEGER,
	chorusId TEXT, folderHash TEXT, lastScanned TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_charts_artist ON charts(artist);
CREATE INDEX IF NOT EXISTS idx_charts_name ON charts(name);
CREATE INDEX IF NOT EXISTS idx_charts_charter ON charts(charter);
CREATE INDEX IF NOT EXISTS idx_charts_hasVideo ON charts(hasVideo);
CREATE INDEX IF NOT EXISTS idx_charts_hasBackground ON charts(hasBackground);
CREATE INDEX IF NOT EXISTS idx_charts_chartType ON charts(chartType);
CREATE INDEX IF NOT EXISTS idx_charts_existence ON charts(artist COLLATE NOCASE, name COLLATE NOCASE, charter COLLATE NOCASE);
CREATE VIRTUAL TABLE IF NOT EXISTS charts_fts USING fts5(name, artist, album, charter, genre, content='charts', content_rowid='id');
CREATE TRIGGER IF NOT EXISTS charts_ai AFTER INSERT ON charts BEGIN
	INSERT INTO charts_fts(rowid, name, artist, album, charter, genre) VALUES (new.id, new.name, new.artist, new.album, new.charter, new.genre);
END;
CREATE TRIGGER IF NOT EXISTS charts_ad AFTER DELETE ON charts BEGIN
	INSERT INTO charts_fts(charts_fts, rowid, name, artist, album, charter, genre) VALUES ('delete', old.id, old.name, old.artist, old.album, old.charter, old.genre);
END;
CREATE TRIGGER IF NOT EXISTS charts_au AFTER UPDATE ON charts BEGIN
	INSERT INTO charts_fts(charts_fts, rowid, name, artist, album, charter, genre) VALUES ('delete', old.id, old.name, old.artist, old.album, old.charter, old.genre);
	INSERT INTO charts_fts(rowid, name, artist, album, charter, genre) VALUES (new.id, new.name, new.artist, new.album, new.charter, new.genre);
END;
CREATE TABLE IF NOT EXISTS catalog_settings (key TEXT PRIMARY KEY, value TEXT);
";

fn row_to_chart(row: &Row) -> rusqlite::Result<ChartRecord> {
	let b = |name: &str| -> rusqlite::Result<bool> { Ok(row.get::<_, Option<i64>>(name)?.unwrap_or(0) != 0) };
	let s = |name: &str| -> rusqlite::Result<String> { Ok(row.get::<_, Option<String>>(name)?.unwrap_or_default()) };
	Ok(ChartRecord {
		id: row.get("id")?,
		path: row.get("path")?,
		name: s("name")?,
		artist: s("artist")?,
		album: s("album")?,
		genre: s("genre")?,
		year: row.get("year")?,
		charter: s("charter")?,
		diff_guitar: row.get("diff_guitar")?,
		diff_bass: row.get("diff_bass")?,
		diff_drums: row.get("diff_drums")?,
		diff_keys: row.get("diff_keys")?,
		diff_vocals: row.get("diff_vocals")?,
		diff_rhythm: row.get("diff_rhythm")?,
		diff_guitarghl: row.get("diff_guitarghl")?,
		diff_bassghl: row.get("diff_bassghl")?,
		has_guitar: b("hasGuitar")?,
		has_bass: b("hasBass")?,
		has_drums: b("hasDrums")?,
		has_keys: b("hasKeys")?,
		has_vocals: b("hasVocals")?,
		has_rhythm: b("hasRhythm")?,
		has_ghl: b("hasGHL")?,
		guitar_diffs: s("guitarDiffs")?,
		bass_diffs: s("bassDiffs")?,
		drums_diffs: s("drumsDiffs")?,
		keys_diffs: s("keysDiffs")?,
		vocals_diffs: s("vocalsDiffs")?,
		rhythm_diffs: s("rhythmDiffs")?,
		ghl_guitar_diffs: s("ghlGuitarDiffs")?,
		ghl_bass_diffs: s("ghlBassDiffs")?,
		chart_type: row.get("chartType")?,
		has_video: b("hasVideo")?,
		has_background: b("hasBackground")?,
		has_album_art: b("hasAlbumArt")?,
		has_stems: b("hasStems")?,
		has_lyrics: b("hasLyrics")?,
		song_length: row.get("songLength")?,
		preview_start: row.get("previewStart")?,
		chorus_id: row.get("chorusId")?,
		folder_hash: s("folderHash")?,
		last_scanned: s("lastScanned")?,
	})
}

/// Turns free text into a safe FTS5 prefix query: each word quoted and suffixed with `*`.
fn fts_query(search: &str) -> Option<String> {
	let terms: Vec<String> = search
		.split_whitespace()
		.map(|t| t.chars().filter(|c| c.is_alphanumeric()).collect::<String>())
		.filter(|t| !t.is_empty())
		.map(|t| format!("\"{t}\"*"))
		.collect();
	(!terms.is_empty()).then(|| terms.join(" "))
}

fn diff_level(value: &Option<String>) -> Option<&'static str> {
	match value.as_deref() {
		Some("e") => Some("e"),
		Some("m") => Some("m"),
		Some("h") => Some("h"),
		Some("x") => Some("x"),
		_ => None,
	}
}

/// Builds the WHERE clause (beyond the base query) and its parameters. Every column name is a fixed literal.
fn filter_clauses(filter: &CatalogFilter) -> (String, Vec<SqlValue>) {
	let mut conds: Vec<&str> = Vec::new();
	let mut params: Vec<SqlValue> = Vec::new();
	let text = |cond: &'static str, v: &Option<String>, conds: &mut Vec<&str>, params: &mut Vec<SqlValue>| {
		if let Some(v) = v.as_ref().filter(|v| !v.is_empty()) {
			conds.push(cond);
			params.push(SqlValue::Text(v.clone()));
		}
	};
	text("artist = ?", &filter.artist, &mut conds, &mut params);
	text("charter = ?", &filter.charter, &mut conds, &mut params);
	text("genre = ?", &filter.genre, &mut conds, &mut params);
	text("album = ?", &filter.album, &mut conds, &mut params);
	text("chartType = ?", &filter.chart_type, &mut conds, &mut params);
	let flags: [(&'static str, Option<bool>); 9] = [
		("hasVideo = ?", filter.has_video),
		("hasBackground = ?", filter.has_background),
		("hasAlbumArt = ?", filter.has_album_art),
		("hasLyrics = ?", filter.has_lyrics),
		("hasGuitar = ?", filter.has_guitar),
		("hasBass = ?", filter.has_bass),
		("hasDrums = ?", filter.has_drums),
		("hasKeys = ?", filter.has_keys),
		("hasVocals = ?", filter.has_vocals),
	];
	for (cond, value) in flags {
		if let Some(v) = value {
			conds.push(cond);
			params.push(SqlValue::Integer(v as i64));
		}
	}
	let diffs: [(&'static str, &Option<String>); 4] = [
		("guitarDiffs LIKE ?", &filter.guitar_diff),
		("bassDiffs LIKE ?", &filter.bass_diff),
		("drumsDiffs LIKE ?", &filter.drums_diff),
		("keysDiffs LIKE ?", &filter.keys_diff),
	];
	for (cond, value) in diffs {
		if let Some(level) = diff_level(value) {
			conds.push(cond);
			params.push(SqlValue::Text(format!("%{level}%")));
		}
	}
	let diff_col = match filter.instrument.as_deref() {
		Some("guitar") => Some(("diff_guitar >= ?", "diff_guitar <= ?")),
		Some("bass") => Some(("diff_bass >= ?", "diff_bass <= ?")),
		Some("drums") => Some(("diff_drums >= ?", "diff_drums <= ?")),
		Some("keys") => Some(("diff_keys >= ?", "diff_keys <= ?")),
		Some("vocals") => Some(("diff_vocals >= ?", "diff_vocals <= ?")),
		_ => None,
	};
	if let Some((min_cond, max_cond)) = diff_col {
		if let Some(min) = filter.min_difficulty {
			conds.push(min_cond);
			params.push(SqlValue::Integer(min));
		}
		if let Some(max) = filter.max_difficulty {
			conds.push(max_cond);
			params.push(SqlValue::Integer(max));
		}
	}
	let clause = if conds.is_empty() { String::new() } else { format!(" AND {}", conds.join(" AND ")) };
	(clause, params)
}

fn base_query(select: &str, filter: &CatalogFilter) -> (String, Vec<SqlValue>) {
	let (clause, mut params) = filter_clauses(filter);
	match filter.search.as_deref().and_then(fts_query) {
		Some(q) => {
			let mut all = vec![SqlValue::Text(q)];
			all.append(&mut params);
			(format!("SELECT {select} FROM charts INNER JOIN charts_fts ON charts.id = charts_fts.rowid WHERE charts_fts MATCH ?{clause}"), all)
		}
		None => (format!("SELECT {select} FROM charts WHERE 1=1{clause}"), params),
	}
}

pub fn get_charts(db: &Db, filter: &CatalogFilter) -> rusqlite::Result<Vec<ChartRecord>> {
	let (mut sql, mut params) = base_query("charts.*", filter);
	let sort = match filter.sort_by.as_deref() {
		Some("name") => "name",
		Some("album") => "album",
		Some("charter") => "charter",
		Some("year") => "year",
		Some("lastScanned") => "lastScanned",
		Some("chartType") => "chartType",
		_ => "artist",
	};
	let dir = if filter.sort_direction.as_deref() == Some("desc") { "DESC" } else { "ASC" };
	sql.push_str(&format!(" ORDER BY {sort} COLLATE NOCASE {dir}"));
	if let Some(limit) = filter.limit.filter(|l| *l > 0) {
		sql.push_str(" LIMIT ?");
		params.push(SqlValue::Integer(limit));
		if let Some(offset) = filter.offset.filter(|o| *o > 0) {
			sql.push_str(" OFFSET ?");
			params.push(SqlValue::Integer(offset));
		}
	} else if let Some(offset) = filter.offset.filter(|o| *o > 0) {
		sql.push_str(" LIMIT -1 OFFSET ?");
		params.push(SqlValue::Integer(offset));
	}
	db.with(|c| {
		let mut stmt = c.prepare(&sql)?;
		let rows = stmt.query_map(params_from_iter(params.iter()), row_to_chart)?;
		rows.collect()
	})
}

pub fn get_charts_count(db: &Db, filter: &CatalogFilter) -> rusqlite::Result<i64> {
	let (sql, params) = base_query("COUNT(*)", filter);
	db.with(|c| c.query_row(&sql, params_from_iter(params.iter()), |r| r.get(0)))
}

pub fn get_chart(db: &Db, id: i64) -> rusqlite::Result<Option<ChartRecord>> {
	db.with(|c| c.query_row("SELECT * FROM charts WHERE id = ?1", [id], row_to_chart).optional())
}

pub fn get_chart_by_path(db: &Db, path: &str) -> rusqlite::Result<Option<ChartRecord>> {
	db.with(|c| c.query_row("SELECT * FROM charts WHERE path = ?1", [path], row_to_chart).optional())
}

pub fn set_asset_flag(db: &Db, id: i64, flag: AssetFlag, value: bool) -> rusqlite::Result<()> {
	let sql = format!("UPDATE charts SET {} = ?1 WHERE id = ?2", flag.column());
	db.with(|c| c.execute(&sql, params![value as i64, id]).map(|_| ()))
}

pub fn delete_chart_row(db: &Db, id: i64) -> rusqlite::Result<bool> {
	db.with(|c| c.execute("DELETE FROM charts WHERE id = ?1", [id]).map(|n| n > 0))
}

pub fn get_stats(db: &Db) -> rusqlite::Result<CatalogStats> {
	db.with(|c| {
		c.query_row(
			"SELECT COUNT(*), COALESCE(SUM(hasVideo),0), COALESCE(SUM(hasBackground),0), COALESCE(SUM(hasAlbumArt),0),
			        COALESCE(SUM(hasLyrics),0), COUNT(DISTINCT artist), COUNT(DISTINCT charter) FROM charts",
			[],
			|r| {
				Ok(CatalogStats {
					total_charts: r.get(0)?,
					with_video: r.get(1)?,
					with_background: r.get(2)?,
					with_album_art: r.get(3)?,
					with_lyrics: r.get(4)?,
					unique_artists: r.get(5)?,
					unique_charters: r.get(6)?,
				})
			},
		)
	})
}

pub fn get_distinct(db: &Db, column: &str) -> rusqlite::Result<Vec<String>> {
	let column = match column {
		"artist" => "artist",
		"charter" => "charter",
		"genre" => "genre",
		"album" => "album",
		_ => return Ok(Vec::new()),
	};
	let sql = format!("SELECT DISTINCT {column} FROM charts WHERE {column} IS NOT NULL AND {column} != '' ORDER BY {column} COLLATE NOCASE");
	db.with(|c| {
		let mut stmt = c.prepare(&sql)?;
		let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
		rows.collect()
	})
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExistenceKey {
	#[serde(default)]
	pub artist: String,
	#[serde(default)]
	pub name: String,
	#[serde(default)]
	pub charter: String,
}

/// `"artist|name|charter"` (lowercased, trimmed) -> whether a chart with those values is in the library.
pub fn check_charts_exist(db: &Db, keys: &[ExistenceKey]) -> rusqlite::Result<HashMap<String, bool>> {
	let norm = |s: &str| s.trim().to_lowercase();
	let mut result: HashMap<String, bool> =
		keys.iter().map(|k| (format!("{}|{}|{}", norm(&k.artist), norm(&k.name), norm(&k.charter)), false)).collect();
	if keys.is_empty() {
		return Ok(result);
	}
	db.with(|c| {
		let mut stmt = c.prepare_cached(
			"SELECT 1 FROM charts WHERE LOWER(TRIM(artist)) = ?1 AND LOWER(TRIM(name)) = ?2 AND LOWER(TRIM(charter)) = ?3 LIMIT 1",
		)?;
		for k in keys {
			let found = stmt.exists(params![norm(&k.artist), norm(&k.name), norm(&k.charter)])?;
			if found {
				result.insert(format!("{}|{}|{}", norm(&k.artist), norm(&k.name), norm(&k.charter)), true);
			}
		}
		Ok(result)
	})
}

/// path -> folderHash, for incremental scans.
pub fn all_hashes(db: &Db) -> rusqlite::Result<HashMap<String, String>> {
	db.with(|c| {
		let mut stmt = c.prepare("SELECT path, COALESCE(folderHash, '') FROM charts")?;
		let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
		rows.collect()
	})
}

fn upsert_on(c: &Connection, chart: &ChartRecord) -> rusqlite::Result<()> {
	let mut stmt = c.prepare_cached(
		"INSERT INTO charts (path, name, artist, album, genre, year, charter,
			diff_guitar, diff_bass, diff_drums, diff_keys, diff_vocals, diff_rhythm, diff_guitarghl, diff_bassghl,
			hasGuitar, hasBass, hasDrums, hasKeys, hasVocals, hasRhythm, hasGHL,
			guitarDiffs, bassDiffs, drumsDiffs, keysDiffs, vocalsDiffs, rhythmDiffs, ghlGuitarDiffs, ghlBassDiffs,
			chartType, hasVideo, hasBackground, hasAlbumArt, hasStems, hasLyrics,
			songLength, previewStart, chorusId, folderHash, lastScanned)
		VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,?27,?28,?29,?30,?31,?32,?33,?34,?35,?36,?37,?38,?39,?40,?41)
		ON CONFLICT(path) DO UPDATE SET name=excluded.name, artist=excluded.artist, album=excluded.album, genre=excluded.genre,
			year=excluded.year, charter=excluded.charter, diff_guitar=excluded.diff_guitar, diff_bass=excluded.diff_bass,
			diff_drums=excluded.diff_drums, diff_keys=excluded.diff_keys, diff_vocals=excluded.diff_vocals, diff_rhythm=excluded.diff_rhythm,
			diff_guitarghl=excluded.diff_guitarghl, diff_bassghl=excluded.diff_bassghl, hasGuitar=excluded.hasGuitar, hasBass=excluded.hasBass,
			hasDrums=excluded.hasDrums, hasKeys=excluded.hasKeys, hasVocals=excluded.hasVocals, hasRhythm=excluded.hasRhythm, hasGHL=excluded.hasGHL,
			guitarDiffs=excluded.guitarDiffs, bassDiffs=excluded.bassDiffs, drumsDiffs=excluded.drumsDiffs, keysDiffs=excluded.keysDiffs,
			vocalsDiffs=excluded.vocalsDiffs, rhythmDiffs=excluded.rhythmDiffs, ghlGuitarDiffs=excluded.ghlGuitarDiffs, ghlBassDiffs=excluded.ghlBassDiffs,
			chartType=excluded.chartType, hasVideo=excluded.hasVideo, hasBackground=excluded.hasBackground, hasAlbumArt=excluded.hasAlbumArt,
			hasStems=excluded.hasStems, hasLyrics=excluded.hasLyrics, songLength=excluded.songLength, previewStart=excluded.previewStart,
			chorusId=excluded.chorusId, folderHash=excluded.folderHash, lastScanned=excluded.lastScanned",
	)?;
	stmt.execute(params![
		chart.path,
		chart.name,
		chart.artist,
		chart.album,
		chart.genre,
		chart.year,
		chart.charter,
		chart.diff_guitar,
		chart.diff_bass,
		chart.diff_drums,
		chart.diff_keys,
		chart.diff_vocals,
		chart.diff_rhythm,
		chart.diff_guitarghl,
		chart.diff_bassghl,
		chart.has_guitar as i64,
		chart.has_bass as i64,
		chart.has_drums as i64,
		chart.has_keys as i64,
		chart.has_vocals as i64,
		chart.has_rhythm as i64,
		chart.has_ghl as i64,
		chart.guitar_diffs,
		chart.bass_diffs,
		chart.drums_diffs,
		chart.keys_diffs,
		chart.vocals_diffs,
		chart.rhythm_diffs,
		chart.ghl_guitar_diffs,
		chart.ghl_bass_diffs,
		chart.chart_type,
		chart.has_video as i64,
		chart.has_background as i64,
		chart.has_album_art as i64,
		chart.has_stems as i64,
		chart.has_lyrics as i64,
		chart.song_length,
		chart.preview_start,
		chart.chorus_id,
		chart.folder_hash,
		chart.last_scanned,
	])?;
	Ok(())
}

/// Inserts or updates charts (by path) in one transaction.
pub fn upsert_charts(db: &Db, charts: &[ChartRecord]) -> rusqlite::Result<()> {
	db.with(|c| {
		let tx = c.unchecked_transaction()?;
		for chart in charts {
			upsert_on(&tx, chart)?;
		}
		tx.commit()
	})
}

/// Updates `lastScanned` for unchanged charts.
pub fn touch_charts(db: &Db, paths: &[String], timestamp: &str) -> rusqlite::Result<()> {
	db.with(|c| {
		let tx = c.unchecked_transaction()?;
		{
			let mut stmt = tx.prepare_cached("UPDATE charts SET lastScanned = ?1 WHERE path = ?2")?;
			for p in paths {
				stmt.execute(params![timestamp, p])?;
			}
		}
		tx.commit()
	})
}

/// Deletes catalog rows whose paths aren't in `valid` (only rows under one of `roots`, so other library folders are kept).
pub fn delete_orphans(db: &Db, valid: &std::collections::HashSet<String>, roots: &[String]) -> rusqlite::Result<usize> {
	let under_root = |p: &str| {
		let lp = p.replace('\\', "/").to_lowercase();
		roots.iter().any(|r| {
			let lr = r.replace('\\', "/").trim_end_matches('/').to_lowercase();
			lp == lr || lp.starts_with(&format!("{lr}/"))
		})
	};
	let all: Vec<(i64, String)> = db.with(|c| {
		let mut stmt = c.prepare("SELECT id, path FROM charts")?;
		let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
		rows.collect()
	})?;
	let doomed: Vec<i64> = all.into_iter().filter(|(_, p)| !valid.contains(p) && under_root(p)).map(|(id, _)| id).collect();
	db.with(|c| {
		let tx = c.unchecked_transaction()?;
		{
			let mut stmt = tx.prepare_cached("DELETE FROM charts WHERE id = ?1")?;
			for id in &doomed {
				stmt.execute([id])?;
			}
		}
		tx.commit()
	})?;
	Ok(doomed.len())
}

/// How complete a chart is, for choosing which copy of a duplicated song to keep: more charted instruments, then more
/// difficulty levels, then more assets. Higher is better.
fn completeness(c: &ChartRecord) -> (usize, usize, usize) {
	let instruments = [c.has_guitar, c.has_bass, c.has_drums, c.has_keys, c.has_vocals, c.has_rhythm, c.has_ghl].iter().filter(|b| **b).count();
	let levels = [&c.guitar_diffs, &c.bass_diffs, &c.drums_diffs, &c.keys_diffs, &c.vocals_diffs, &c.rhythm_diffs, &c.ghl_guitar_diffs, &c.ghl_bass_diffs]
		.iter()
		.map(|d| d.split(',').filter(|x| !x.trim().is_empty()).count())
		.sum();
	let assets = [c.has_video, c.has_background, c.has_album_art, c.has_stems, c.has_lyrics].iter().filter(|b| **b).count();
	(instruments, levels, assets)
}

/// The key two charts share when they are the same song: artist and name, trimmed and case-insensitive. None for
/// charts without a name, which are never treated as duplicates of each other.
pub fn duplicate_key(artist: &str, name: &str) -> Option<String> {
	let name = name.trim().to_lowercase();
	if name.is_empty() {
		return None;
	}
	Some(format!("{}|{name}", artist.trim().to_lowercase()))
}

/// One extra copy of a duplicated song, and the copy that is kept in its place.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateExtra {
	pub id: i64,
	pub artist: String,
	pub name: String,
	pub path: String,
	pub kept_id: i64,
	pub kept_path: String,
}

/// For every song that appears more than once, keeps the most complete copy (ties go to the one scanned first) and
/// returns the others. Returns the number of duplicated songs and the extra copies.
pub fn pick_duplicate_extras(charts: Vec<ChartRecord>) -> (usize, Vec<DuplicateExtra>) {
	let mut groups: HashMap<String, Vec<ChartRecord>> = HashMap::new();
	for c in charts {
		if let Some(key) = duplicate_key(&c.artist, &c.name) {
			groups.entry(key).or_default().push(c);
		}
	}
	let mut songs = 0;
	let mut extras = Vec::new();
	for (_, mut group) in groups {
		if group.len() < 2 {
			continue;
		}
		songs += 1;
		group.sort_by(|a, b| completeness(b).cmp(&completeness(a)).then(a.id.cmp(&b.id)));
		let kept = &group[0];
		for c in &group[1..] {
			extras.push(DuplicateExtra { id: c.id, artist: c.artist.clone(), name: c.name.clone(), path: c.path.clone(), kept_id: kept.id, kept_path: kept.path.clone() });
		}
	}
	extras.sort_by(|a, b| a.artist.to_lowercase().cmp(&b.artist.to_lowercase()).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())).then(a.id.cmp(&b.id)));
	(songs, extras)
}

/// The extra copies of every duplicated song in the whole library, not only the loaded page.
pub fn duplicate_extras(db: &Db) -> rusqlite::Result<(usize, Vec<DuplicateExtra>)> {
	let all = db.with(|c| {
		let mut stmt = c.prepare("SELECT * FROM charts")?;
		let rows = stmt.query_map([], row_to_chart)?;
		rows.collect::<rusqlite::Result<Vec<_>>>()
	})?;
	Ok(pick_duplicate_extras(all))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn sample(path: &str, artist: &str, name: &str) -> ChartRecord {
		ChartRecord {
			path: path.into(),
			artist: artist.into(),
			name: name.into(),
			charter: "C".into(),
			guitar_diffs: "e,m,h,x".into(),
			has_guitar: true,
			diff_guitar: Some(4),
			last_scanned: "2026-01-01".into(),
			..Default::default()
		}
	}

	#[test]
	fn duplicate_extras_keep_the_most_complete_copy() {
		let db = Db::open_in_memory().unwrap();
		let mut full = sample("D:/b", "Living Colour", "Cult of Personality");
		full.has_drums = true;
		full.drums_diffs = "e,m,h,x".into();
		upsert_charts(&db, &[
			sample("D:/a", "Living Colour", "Cult Of Personality "),
			full,
			sample("D:/c", " living colour", "cult of personality"),
			sample("D:/d", "DragonForce", "Through the Fire and Flames"),
			sample("D:/e", "X", ""),
			sample("D:/f", "Y", ""),
		]).unwrap();
		let (songs, extras) = duplicate_extras(&db).unwrap();
		assert_eq!(songs, 1);
		let mut paths: Vec<_> = extras.iter().map(|e| e.path.as_str()).collect();
		paths.sort();
		assert_eq!(paths, ["D:/a", "D:/c"]);
		assert!(extras.iter().all(|e| e.kept_path == "D:/b"));
	}

	#[test]
	fn upsert_query_filter_and_fts() {
		let db = Db::open_in_memory().unwrap();
		upsert_charts(&db, &[sample("D:/a", "Living Colour", "Cult of Personality"), sample("D:/b", "DragonForce", "Through the Fire and Flames")]).unwrap();
		assert_eq!(get_charts_count(&db, &CatalogFilter::default()).unwrap(), 2);
		let found = get_charts(&db, &CatalogFilter { search: Some("cult pers".into()), ..Default::default() }).unwrap();
		assert_eq!(found.len(), 1);
		assert_eq!(found[0].artist, "Living Colour");
		// FTS special characters don't break the query.
		assert_eq!(get_charts(&db, &CatalogFilter { search: Some("\"fire* -( AND".into()), ..Default::default() }).unwrap().len(), 1);
		let filtered = get_charts(&db, &CatalogFilter { guitar_diff: Some("x".into()), sort_by: Some("name".into()), ..Default::default() }).unwrap();
		assert_eq!(filtered[0].name, "Cult of Personality");
		let page = get_charts(&db, &CatalogFilter { limit: Some(1), offset: Some(1), ..Default::default() }).unwrap();
		assert_eq!(page.len(), 1);
		// Update by path keeps one row and FTS in sync.
		let mut changed = sample("D:/a", "Living Colour", "Cult");
		changed.has_video = true;
		upsert_charts(&db, &[changed]).unwrap();
		assert_eq!(get_charts_count(&db, &CatalogFilter::default()).unwrap(), 2);
		assert_eq!(get_charts(&db, &CatalogFilter { search: Some("personality".into()), ..Default::default() }).unwrap().len(), 0);
		assert_eq!(get_stats(&db).unwrap().with_video, 1);
	}

	#[test]
	fn flags_existence_distinct_orphans() {
		let db = Db::open_in_memory().unwrap();
		upsert_charts(&db, &[sample("D:/lib/a", "A", "N1"), sample("E:/other/b", "B", "N2")]).unwrap();
		let a = get_chart_by_path(&db, "D:/lib/a").unwrap().unwrap();
		set_asset_flag(&db, a.id, AssetFlag::Lyrics, true).unwrap();
		assert!(get_chart(&db, a.id).unwrap().unwrap().has_lyrics);
		let exist = check_charts_exist(&db, &[ExistenceKey { artist: " a ".into(), name: "n1".into(), charter: "c".into() }]).unwrap();
		assert_eq!(exist.get("a|n1|c"), Some(&true));
		assert_eq!(get_distinct(&db, "artist").unwrap(), vec!["A", "B"]);
		assert!(get_distinct(&db, "path; DROP TABLE charts").unwrap().is_empty());
		let removed = delete_orphans(&db, &Default::default(), &["D:/lib".into()]).unwrap();
		assert_eq!(removed, 1, "only rows under the scanned root are removed");
		assert_eq!(get_charts_count(&db, &CatalogFilter::default()).unwrap(), 1);
	}
}
