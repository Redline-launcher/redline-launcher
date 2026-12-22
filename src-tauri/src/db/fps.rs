//! FPS records: highest, lowest, and average FPS per game and per session.

use anyhow::Result;
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FpsRecord {
    pub id: i64,
    pub game_id: i64,
    pub game_name: String,
    pub at: i64,
    pub min_fps: f64,
    pub max_fps: f64,
    pub avg_fps: f64,
    pub note: String,
}

fn row_to_record(row: &Row<'_>) -> rusqlite::Result<FpsRecord> {
    Ok(FpsRecord {
        id: row.get(0)?,
        game_id: row.get(1)?,
        game_name: row.get(2)?,
        at: row.get(3)?,
        min_fps: row.get(4)?,
        max_fps: row.get(5)?,
        avg_fps: row.get(6)?,
        note: row.get(7)?,
    })
}

pub fn add(
    conn: &Connection,
    game_id: i64,
    at: i64,
    min_fps: f64,
    max_fps: f64,
    avg_fps: f64,
    note: &str,
) -> Result<FpsRecord> {
    conn.execute(
        "INSERT INTO fps_records (game_id, at, min_fps, max_fps, avg_fps, note) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![game_id, at, min_fps, max_fps, avg_fps, note],
    )?;
    let id = conn.last_insert_rowid();
    let game_name: String =
        conn.query_row("SELECT name FROM games WHERE id = ?1", [game_id], |r| r.get(0))?;
    Ok(FpsRecord {
        id,
        game_id,
        game_name,
        at,
        min_fps,
        max_fps,
        avg_fps,
        note: note.to_string(),
    })
}

pub fn list(conn: &Connection, game_id: Option<i64>) -> Result<Vec<FpsRecord>> {
    let sql = "SELECT f.id, f.game_id, g.name, f.at, f.min_fps, f.max_fps, f.avg_fps, f.note
               FROM fps_records f JOIN games g ON g.id = f.game_id
               WHERE (?1 IS NULL OR f.game_id = ?1)
               ORDER BY f.id DESC LIMIT 200";
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([game_id], row_to_record)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn delete(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM fps_records WHERE id = ?1", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::games::{upsert_game, NewGame};
    use crate::db::Db;

    fn game(db: &Db, name: &str) -> i64 {
        db.with_conn(|conn| {
            Ok(upsert_game(
                conn,
                &NewGame {
                    name: name.into(),
                    description: String::new(),
                    exe_path: format!(r"C:\Games\{name}\{name}.exe"),
                    args: String::new(),
                    cover_path: None,
                    install_dir: None,
                    install_size: 0,
                    source: "manual".into(),
                    external_id: None,
                    temp_dirs: vec![],
                },
            )?
            .id)
        })
        .unwrap()
    }

    #[test]
    fn records_round_trip_filter_and_delete() {
        let db = Db::open_in_memory().unwrap();
        let a = game(&db, "Alpha");
        let b = game(&db, "Beta");
        db.with_conn(|conn| {
            add(conn, a, 100, 40.0, 144.0, 96.5, "before")?;
            add(conn, a, 200, 55.0, 160.0, 110.0, "after")?;
            add(conn, b, 300, 30.0, 60.0, 45.0, "")?;

            let all = list(conn, None)?;
            assert_eq!(all.len(), 3);
            assert_eq!(all[0].game_name, "Beta");

            let only_a = list(conn, Some(a))?;
            assert_eq!(only_a.len(), 2);
            assert_eq!(only_a[0].avg_fps, 110.0);
            assert_eq!(only_a[0].note, "after");

            delete(conn, only_a[0].id)?;
            assert_eq!(list(conn, Some(a))?.len(), 1);
            Ok(())
        })
        .unwrap();
    }
}
