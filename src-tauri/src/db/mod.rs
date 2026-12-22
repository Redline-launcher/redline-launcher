//! SQLite persistence: one connection guarded by a mutex, schema migrations
//! keyed off `PRAGMA user_version`.

pub mod benchmarks;
pub mod cache_runs;
pub mod fps;
pub mod games;
pub mod history;
pub mod profiles;
pub mod sessions;
pub mod settings;
pub mod stats;

use anyhow::{anyhow, Context, Result};
use rusqlite::Connection;
use std::path::Path;
use std::sync::Mutex;

pub struct Db {
    conn: Mutex<Connection>,
}

const SCHEMA_V1: &str = r#"
BEGIN;
CREATE TABLE IF NOT EXISTS games (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    exe_path TEXT NOT NULL UNIQUE,
    args TEXT NOT NULL DEFAULT '',
    cover_path TEXT,
    install_dir TEXT,
    install_size INTEGER NOT NULL DEFAULT 0,
    source TEXT NOT NULL DEFAULT 'manual',
    external_id TEXT,
    temp_dirs TEXT NOT NULL DEFAULT '[]',
    added_at INTEGER NOT NULL,
    last_played INTEGER,
    playtime_seconds INTEGER NOT NULL DEFAULT 0,
    favorite INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS sessions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    started_at INTEGER NOT NULL,
    ended_at INTEGER,
    seconds INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_sessions_game ON sessions(game_id);
CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS cache_runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    started_at INTEGER NOT NULL,
    files INTEGER NOT NULL,
    bytes_freed INTEGER NOT NULL,
    skipped INTEGER NOT NULL
);
PRAGMA user_version = 1;
COMMIT;
"#;

const SCHEMA_V2: &str = r#"
BEGIN;
CREATE TABLE IF NOT EXISTS history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at INTEGER NOT NULL,
    kind TEXT NOT NULL,
    summary TEXT NOT NULL,
    undo TEXT
);
PRAGMA user_version = 2;
COMMIT;
"#;

const SCHEMA_V3: &str = r#"
BEGIN;
CREATE TABLE IF NOT EXISTS game_profiles (
    game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    boost TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
PRAGMA user_version = 3;
COMMIT;
"#;

const SCHEMA_V4: &str = r#"
BEGIN;
CREATE TABLE IF NOT EXISTS benchmarks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at INTEGER NOT NULL,
    label TEXT NOT NULL,
    cpu_single INTEGER NOT NULL,
    cpu_multi INTEGER NOT NULL,
    memory_mb_s INTEGER NOT NULL,
    disk_write_mb_s INTEGER NOT NULL,
    disk_read_mb_s INTEGER NOT NULL,
    score INTEGER NOT NULL
);
PRAGMA user_version = 4;
COMMIT;
"#;

const SCHEMA_V5: &str = r#"
BEGIN;
CREATE TABLE IF NOT EXISTS fps_records (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    min_fps REAL NOT NULL,
    max_fps REAL NOT NULL,
    avg_fps REAL NOT NULL,
    note TEXT NOT NULL DEFAULT ''
);
PRAGMA user_version = 5;
COMMIT;
"#;

fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version < 1 {
        conn.execute_batch(SCHEMA_V1)
            .context("applying schema v1")?;
    }
    if version < 2 {
        conn.execute_batch(SCHEMA_V2)
            .context("applying schema v2")?;
    }
    if version < 3 {
        conn.execute_batch(SCHEMA_V3)
            .context("applying schema v3")?;
    }
    if version < 4 {
        conn.execute_batch(SCHEMA_V4)
            .context("applying schema v4")?;
    }
    if version < 5 {
        conn.execute_batch(SCHEMA_V5)
            .context("applying schema v5")?;
    }
    Ok(())
}

impl Db {
    pub fn open(path: &Path) -> Result<Db> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("creating {}", parent.display()))?;
            }
        }
        let conn = Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")
            .context("configuring journal")?;
        let db = Db {
            conn: Mutex::new(conn),
        };
        db.with_conn(migrate)?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Db> {
        let conn = Connection::open_in_memory()?;
        let db = Db {
            conn: Mutex::new(conn),
        };
        db.with_conn(migrate)?;
        Ok(db)
    }

    pub fn with_conn<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| anyhow!("database mutex poisoned"))?;
        f(&guard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_creates_schema_and_sets_user_version() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            let v: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
            assert_eq!(v, 5);
            for table in [
                "games",
                "sessions",
                "settings",
                "cache_runs",
                "history",
                "game_profiles",
                "benchmarks",
                "fps_records",
            ] {
                let n: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                    [table],
                    |r| r.get(0),
                )?;
                assert_eq!(n, 1, "missing table {table}");
            }
            let fk: i64 = conn.pragma_query_value(None, "foreign_keys", |r| r.get(0))?;
            assert_eq!(fk, 1);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn open_creates_missing_parent_directories() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("data").join("redline.db");
        let _db = Db::open(&path).unwrap();
        assert!(path.exists());
        assert!(path.metadata().unwrap().len() > 0);
    }

    #[test]
    fn opening_twice_does_not_rerun_migrations() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("redline.db");
        {
            let db = Db::open(&path).unwrap();
            db.with_conn(|conn| {
                crate::db::settings::set_json(conn, "probe", &"kept")?;
                Ok(())
            })
            .unwrap();
        }
        let db = Db::open(&path).unwrap();
        let probe: String = db
            .with_conn(|conn| crate::db::settings::get_json(conn, "probe"))
            .unwrap();
        assert_eq!(probe, "kept");
    }
}
