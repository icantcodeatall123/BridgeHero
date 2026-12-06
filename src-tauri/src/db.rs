use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension};

/// Bridge Hero's SQLite database: the download ledger, a search cache and (see catalog) the library catalog.
pub struct Db {
	conn: Mutex<Connection>,
}

const MIGRATIONS: &[&str] = &[
	// 1: download ledger + search cache
	"CREATE TABLE IF NOT EXISTS downloads (
		md5 TEXT PRIMARY KEY,
		path TEXT NOT NULL,
		setlist_game TEXT,
		downloaded_at TEXT NOT NULL DEFAULT (datetime('now'))
	);
	CREATE INDEX IF NOT EXISTS downloads_by_game ON downloads(setlist_game);
	CREATE TABLE IF NOT EXISTS search_cache (
		key TEXT PRIMARY KEY,
		value TEXT NOT NULL,
		fetched_at INTEGER NOT NULL
	);",
	// 2: library catalog
	crate::catalog::SCHEMA,
];

impl Db {
	pub fn open(path: &Path) -> rusqlite::Result<Self> {
		let conn = Connection::open(path)?;
		Self::init(conn)
	}

	pub fn open_in_memory() -> rusqlite::Result<Self> {
		Self::init(Connection::open_in_memory()?)
	}

	fn init(conn: Connection) -> rusqlite::Result<Self> {
		conn.pragma_update(None, "journal_mode", "WAL")?;
		conn.pragma_update(None, "synchronous", "NORMAL")?;
		conn.busy_timeout(std::time::Duration::from_secs(10))?;
		let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
		for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
			conn.execute_batch(sql)?;
			conn.pragma_update(None, "user_version", (i + 1) as i64)?;
		}
		Ok(Db { conn: Mutex::new(conn) })
	}

	/// Runs `f` with the connection. Keep work short; never hold this across an `.await`.
	pub fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> rusqlite::Result<T> {
		let conn = self.conn.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
		f(&conn)
	}

	pub fn record_download(&self, md5: &str, path: &str, setlist_game: Option<&str>) -> rusqlite::Result<()> {
		self.with(|c| {
			c.execute(
				"INSERT INTO downloads (md5, path, setlist_game) VALUES (?1, ?2, ?3)
				 ON CONFLICT(md5) DO UPDATE SET path = excluded.path,
				   setlist_game = COALESCE(excluded.setlist_game, downloads.setlist_game),
				   downloaded_at = datetime('now')",
				params![md5, path, setlist_game],
			)
			.map(|_| ())
		})
	}

	pub fn downloaded_path(&self, md5: &str) -> rusqlite::Result<Option<String>> {
		self.with(|c| c.query_row("SELECT path FROM downloads WHERE md5 = ?1", [md5], |r| r.get(0)).optional())
	}

	/// md5 -> path for every chart in the ledger.
	pub fn all_downloads(&self) -> rusqlite::Result<HashMap<String, String>> {
		self.with(|c| {
			let mut stmt = c.prepare("SELECT md5, path FROM downloads")?;
			let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
			rows.collect()
		})
	}

	pub fn cache_get(&self, key: &str, max_age_secs: i64) -> rusqlite::Result<Option<String>> {
		let now = chrono::Utc::now().timestamp();
		self.with(|c| {
			c.query_row(
				"SELECT value FROM search_cache WHERE key = ?1 AND fetched_at >= ?2",
				params![key, now - max_age_secs],
				|r| r.get(0),
			)
			.optional()
		})
	}

	pub fn cache_put(&self, key: &str, value: &str) -> rusqlite::Result<()> {
		let now = chrono::Utc::now().timestamp();
		self.with(|c| {
			c.execute(
				"INSERT INTO search_cache (key, value, fetched_at) VALUES (?1, ?2, ?3)
				 ON CONFLICT(key) DO UPDATE SET value = excluded.value, fetched_at = excluded.fetched_at",
				params![key, value, now],
			)
			.map(|_| ())
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn ledger_and_cache() {
		let db = Db::open_in_memory().unwrap();
		db.record_download("abc", "D:/x", Some("gh3")).unwrap();
		db.record_download("abc", "D:/y", None).unwrap();
		assert_eq!(db.downloaded_path("abc").unwrap().as_deref(), Some("D:/y"));
		assert_eq!(db.all_downloads().unwrap().len(), 1);
		let game: Option<String> = db.with(|c| c.query_row("SELECT setlist_game FROM downloads", [], |r| r.get(0))).unwrap();
		assert_eq!(game.as_deref(), Some("gh3"), "a later plain download keeps the setlist tag");

		db.cache_put("k", "v").unwrap();
		assert_eq!(db.cache_get("k", 60).unwrap().as_deref(), Some("v"));
		assert_eq!(db.cache_get("missing", 60).unwrap(), None);
	}
}
