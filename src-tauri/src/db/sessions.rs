//! Play sessions repository.

use anyhow::Result;
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Session {
    pub id: i64,
    pub game_id: i64,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub seconds: i64,
}

fn row_to_session(row: &Row<'_>) -> rusqlite::Result<Session> {
    Ok(Session {
        id: row.get(0)?,
        game_id: row.get(1)?,
        started_at: row.get(2)?,
        ended_at: row.get(3)?,
        seconds: row.get(4)?,
    })
}

pub fn open_session(conn: &Connection, game_id: i64, started_at: i64) -> Result<i64> {
    conn.execute(
        "INSERT INTO sessions (game_id, started_at) VALUES (?1, ?2)",
        params![game_id, started_at],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn save_session(conn: &Connection, session_id: i64, seconds: i64) -> Result<()> {
    conn.execute(
        "UPDATE sessions SET seconds = ?2 WHERE id = ?1",
        params![session_id, seconds],
    )?;
    Ok(())
}

pub fn close_session(conn: &Connection, session_id: i64, ended_at: i64, seconds: i64) -> Result<()> {
    conn.execute(
        "UPDATE sessions SET ended_at = ?2, seconds = ?3 WHERE id = ?1",
        params![session_id, ended_at, seconds],
    )?;
    Ok(())
}

pub fn open_sessions(conn: &Connection) -> Result<Vec<Session>> {
    let mut stmt = conn.prepare(
        "SELECT id, game_id, started_at, ended_at, seconds FROM sessions WHERE ended_at IS NULL ORDER BY id ASC",
    )?;
    let rows = stmt.query_map([], row_to_session)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Re-opens an interrupted session: keeps accumulated `seconds`, resets the
/// start time to the moment the process was re-attached.
pub fn resume_session(conn: &Connection, session_id: i64, new_started_at: i64) -> Result<()> {
    conn.execute(
        "UPDATE sessions SET started_at = ?2, ended_at = NULL WHERE id = ?1",
        params![session_id, new_started_at],
    )?;
    Ok(())
}

/// Closes a session at its last saved point (`started_at + seconds`).
pub fn close_session_at_saved(conn: &Connection, session_id: i64) -> Result<()> {
    conn.execute(
        "UPDATE sessions SET ended_at = started_at + seconds WHERE id = ?1",
        [session_id],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn setup() -> (Db, i64) {
        let db = Db::open_in_memory().unwrap();
        let game_id = db
            .with_conn(|conn| {
                let g = crate::db::games::upsert_game(
                    conn,
                    &crate::db::games::NewGame {
                        name: "G".into(),
                        description: String::new(),
                        exe_path: r"C:\Games\G\g.exe".into(),
                        args: String::new(),
                        cover_path: None,
                        install_dir: None,
                        install_size: 0,
                        source: "manual".into(),
                        external_id: None,
                        temp_dirs: vec![],
                    },
                )?;
                Ok(g.id)
            })
            .unwrap();
        (db, game_id)
    }

    #[test]
    fn open_save_and_close_session() {
        let (db, game_id) = setup();
        db.with_conn(|conn| {
            let id = open_session(conn, game_id, 1000)?;
            let open = open_sessions(conn)?;
            assert_eq!(open.len(), 1);
            assert_eq!(open[0].ended_at, None);
            assert_eq!(open[0].seconds, 0);

            save_session(conn, id, 30)?;
            assert_eq!(open_sessions(conn)?[0].seconds, 30);

            close_session(conn, id, 1030, 30)?;
            assert!(open_sessions(conn)?.is_empty());
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn close_session_at_saved_uses_started_plus_seconds() {
        let (db, game_id) = setup();
        db.with_conn(|conn| {
            let id = open_session(conn, game_id, 1000)?;
            save_session(conn, id, 30)?;
            close_session_at_saved(conn, id)?;
            let ended: Option<i64> = conn.query_row("SELECT ended_at FROM sessions WHERE id = ?1", [id], |r| r.get(0))?;
            assert_eq!(ended, Some(1030));
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn resume_session_resets_started_and_reopens() {
        let (db, game_id) = setup();
        db.with_conn(|conn| {
            let id = open_session(conn, game_id, 1000)?;
            save_session(conn, id, 45)?;
            close_session(conn, id, 1090, 45)?;
            assert!(open_sessions(conn)?.is_empty());

            resume_session(conn, id, 5000)?;
            let open = open_sessions(conn)?;
            assert_eq!(open.len(), 1);
            assert_eq!(open[0].started_at, 5000);
            assert_eq!(open[0].ended_at, None);
            assert_eq!(open[0].seconds, 45);
            Ok(())
        })
        .unwrap();
    }
}
