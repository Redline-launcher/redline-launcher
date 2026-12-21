//! Change history: every reversible system change Redline makes, with the
//! data needed to undo it.

use anyhow::Result;
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

const MAX_ENTRIES: i64 = 100;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct HistoryEntry {
    pub id: i64,
    pub at: i64,
    pub kind: String,
    pub summary: String,
    /// Opaque per-kind undo payload; `None` means the change is not undoable.
    pub undo: Option<serde_json::Value>,
}

fn row_to_entry(row: &Row<'_>) -> rusqlite::Result<HistoryEntry> {
    let undo_raw: Option<String> = row.get(4)?;
    Ok(HistoryEntry {
        id: row.get(0)?,
        at: row.get(1)?,
        kind: row.get(2)?,
        summary: row.get(3)?,
        undo: undo_raw.and_then(|raw| serde_json::from_str(&raw).ok()),
    })
}

pub fn add(
    conn: &Connection,
    at: i64,
    kind: &str,
    summary: &str,
    undo: Option<&serde_json::Value>,
) -> Result<i64> {
    let undo_raw = undo.map(|v| v.to_string());
    conn.execute(
        "INSERT INTO history (at, kind, summary, undo) VALUES (?1, ?2, ?3, ?4)",
        params![at, kind, summary, undo_raw],
    )?;
    // Keep only the newest entries.
    conn.execute(
        "DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY id DESC LIMIT ?1)",
        [MAX_ENTRIES],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn list(conn: &Connection, limit: i64) -> Result<Vec<HistoryEntry>> {
    let mut stmt = conn.prepare(
        "SELECT id, at, kind, summary, undo FROM history ORDER BY id DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map([limit], row_to_entry)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn get(conn: &Connection, id: i64) -> Result<Option<HistoryEntry>> {
    let mut stmt =
        conn.prepare("SELECT id, at, kind, summary, undo FROM history WHERE id = ?1")?;
    let mut rows = stmt.query_map([id], row_to_entry)?;
    match rows.next() {
        Some(row) => Ok(Some(row?)),
        None => Ok(None),
    }
}

pub fn remove(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM history WHERE id = ?1", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    #[test]
    fn entries_round_trip_with_undo_payloads() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            let undo = serde_json::json!({ "guid": "abc" });
            let id = add(conn, 100, "power_plan", "Power plan changed", Some(&undo))?;
            let log_only = add(conn, 101, "revert", "Restored", None)?;

            let entries = list(conn, 10)?;
            assert_eq!(entries.len(), 2);
            assert_eq!(entries[0].id, log_only);
            assert_eq!(entries[0].undo, None);
            assert_eq!(entries[1].id, id);
            assert_eq!(entries[1].undo, Some(undo));

            assert_eq!(get(conn, id)?.unwrap().kind, "power_plan");
            assert!(get(conn, 999)?.is_none());

            remove(conn, id)?;
            assert_eq!(list(conn, 10)?.len(), 1);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn history_is_capped() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            for i in 0..(MAX_ENTRIES + 5) {
                add(conn, i, "test", &format!("entry {i}"), None)?;
            }
            let entries = list(conn, 1000)?;
            assert_eq!(entries.len() as i64, MAX_ENTRIES);
            // Newest first, oldest dropped.
            assert_eq!(entries[0].summary, format!("entry {}", MAX_ENTRIES + 4));
            Ok(())
        })
        .unwrap();
    }
}
