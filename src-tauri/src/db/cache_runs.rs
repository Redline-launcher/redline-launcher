//! Cache-cleaner run history.

use anyhow::Result;
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CacheRun {
    pub id: i64,
    pub started_at: i64,
    pub files: i64,
    pub bytes_freed: i64,
    pub skipped: i64,
}

fn row_to_run(row: &Row<'_>) -> rusqlite::Result<CacheRun> {
    Ok(CacheRun {
        id: row.get(0)?,
        started_at: row.get(1)?,
        files: row.get(2)?,
        bytes_freed: row.get(3)?,
        skipped: row.get(4)?,
    })
}

pub fn record_cache_run(
    conn: &Connection,
    started_at: i64,
    files: i64,
    bytes_freed: i64,
    skipped: i64,
) -> Result<CacheRun> {
    conn.execute(
        "INSERT INTO cache_runs (started_at, files, bytes_freed, skipped) VALUES (?1, ?2, ?3, ?4)",
        params![started_at, files, bytes_freed, skipped],
    )?;
    Ok(CacheRun {
        id: conn.last_insert_rowid(),
        started_at,
        files,
        bytes_freed,
        skipped,
    })
}

pub fn list_cache_runs(conn: &Connection, limit: u32) -> Result<Vec<CacheRun>> {
    let mut stmt = conn.prepare(
        "SELECT id, started_at, files, bytes_freed, skipped FROM cache_runs ORDER BY started_at DESC, id DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map([limit], row_to_run)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    #[test]
    fn records_and_lists_newest_first() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            let first = record_cache_run(conn, 100, 3, 300, 1)?;
            let second = record_cache_run(conn, 200, 5, 500, 0)?;
            let third = record_cache_run(conn, 300, 7, 700, 2)?;
            assert!(first.id < second.id && second.id < third.id);
            let top2 = list_cache_runs(conn, 2)?;
            assert_eq!(top2.len(), 2);
            assert_eq!(top2[0], third);
            assert_eq!(top2[1], second);
            assert_eq!(list_cache_runs(conn, 10)?.len(), 3);
            assert_eq!(top2[0].bytes_freed, 700);
            assert_eq!(top2[0].skipped, 2);
            Ok(())
        })
        .unwrap();
    }
}
