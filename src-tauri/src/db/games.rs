//! Games repository. `temp_dirs` is stored as a JSON TEXT column.

use anyhow::{anyhow, Context, Result};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Game {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub exe_path: String,
    pub args: String,
    pub cover_path: Option<String>,
    pub install_dir: Option<String>,
    pub install_size: i64,
    pub source: String,
    pub external_id: Option<String>,
    pub temp_dirs: Vec<String>,
    pub added_at: i64,
    pub last_played: Option<i64>,
    pub playtime_seconds: i64,
    pub favorite: bool,
}

#[derive(Clone, Debug)]
pub struct NewGame {
    pub name: String,
    pub description: String,
    pub exe_path: String,
    pub args: String,
    pub cover_path: Option<String>,
    pub install_dir: Option<String>,
    pub install_size: i64,
    pub source: String,
    pub external_id: Option<String>,
    pub temp_dirs: Vec<String>,
}

fn deserialize_double_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Some(Option::<T>::deserialize(deserializer)?))
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct GamePatch {
    pub name: Option<String>,
    pub description: Option<String>,
    pub args: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub cover_path: Option<Option<String>>,
    pub temp_dirs: Option<Vec<String>>,
    pub favorite: Option<bool>,
}

const SELECT_COLS: &str = "id, name, description, exe_path, args, cover_path, install_dir, install_size, source, external_id, temp_dirs, added_at, last_played, playtime_seconds, favorite";

fn row_to_game(row: &Row<'_>) -> rusqlite::Result<Game> {
    let temp_dirs_raw: String = row.get(10)?;
    let temp_dirs: Vec<String> = serde_json::from_str(&temp_dirs_raw).unwrap_or_default();
    let favorite: i64 = row.get(14)?;
    Ok(Game {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        exe_path: row.get(3)?,
        args: row.get(4)?,
        cover_path: row.get(5)?,
        install_dir: row.get(6)?,
        install_size: row.get(7)?,
        source: row.get(8)?,
        external_id: row.get(9)?,
        temp_dirs,
        added_at: row.get(11)?,
        last_played: row.get(12)?,
        playtime_seconds: row.get(13)?,
        favorite: favorite != 0,
    })
}

pub fn list_games(conn: &Connection) -> Result<Vec<Game>> {
    let sql = format!("SELECT {SELECT_COLS} FROM games ORDER BY name COLLATE NOCASE ASC, id ASC");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], row_to_game)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn get_game(conn: &Connection, id: i64) -> Result<Game> {
    let sql = format!("SELECT {SELECT_COLS} FROM games WHERE id = ?1");
    conn.query_row(&sql, [id], row_to_game)
        .optional()?
        .ok_or_else(|| anyhow!("game {id} not found"))
}

pub fn find_by_exe(conn: &Connection, exe_path: &str) -> Result<Option<Game>> {
    let sql = format!("SELECT {SELECT_COLS} FROM games WHERE exe_path = ?1 COLLATE NOCASE");
    Ok(conn.query_row(&sql, [exe_path], row_to_game).optional()?)
}

/// Inserts a new game, or updates only the store-owned fields (`name`,
/// `install_dir`, `install_size`, `external_id`) when `exe_path` already exists.
/// User-owned fields (description, args, cover, favorite, temp_dirs, playtime)
/// are never touched on conflict.
pub fn upsert_game(conn: &Connection, new: &NewGame) -> Result<Game> {
    let temp_dirs = serde_json::to_string(&new.temp_dirs)?;
    let now = chrono::Utc::now().timestamp();
    let id: i64 = conn.query_row(
        "INSERT INTO games (name, description, exe_path, args, cover_path, install_dir, install_size, source, external_id, temp_dirs, added_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(exe_path) DO UPDATE SET
             name = excluded.name,
             install_dir = excluded.install_dir,
             install_size = excluded.install_size,
             external_id = excluded.external_id
         RETURNING id",
        params![
            new.name,
            new.description,
            new.exe_path,
            new.args,
            new.cover_path,
            new.install_dir,
            new.install_size,
            new.source,
            new.external_id,
            temp_dirs,
            now
        ],
        |r| r.get(0),
    )
    .context("upserting game")?;
    get_game(conn, id)
}

pub fn update_game(conn: &Connection, id: i64, patch: &GamePatch) -> Result<Game> {
    let mut game = get_game(conn, id)?;
    if let Some(v) = &patch.name {
        game.name = v.clone();
    }
    if let Some(v) = &patch.description {
        game.description = v.clone();
    }
    if let Some(v) = &patch.args {
        game.args = v.clone();
    }
    if let Some(v) = &patch.cover_path {
        game.cover_path = v.clone();
    }
    if let Some(v) = &patch.temp_dirs {
        game.temp_dirs = v.clone();
    }
    if let Some(v) = patch.favorite {
        game.favorite = v;
    }
    let temp_dirs = serde_json::to_string(&game.temp_dirs)?;
    conn.execute(
        "UPDATE games SET name = ?2, description = ?3, args = ?4, cover_path = ?5, temp_dirs = ?6, favorite = ?7 WHERE id = ?1",
        params![
            id,
            game.name,
            game.description,
            game.args,
            game.cover_path,
            temp_dirs,
            game.favorite as i64
        ],
    )?;
    get_game(conn, id)
}

pub fn delete_game(conn: &Connection, id: i64) -> Result<()> {
    let n = conn.execute("DELETE FROM games WHERE id = ?1", [id])?;
    if n == 0 {
        return Err(anyhow!("game {id} not found"));
    }
    Ok(())
}

pub fn add_playtime(conn: &Connection, id: i64, seconds: i64, now: i64) -> Result<()> {
    conn.execute(
        "UPDATE games SET playtime_seconds = playtime_seconds + ?2, last_played = ?3 WHERE id = ?1",
        params![id, seconds, now],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn new_game(exe: &str) -> NewGame {
        NewGame {
            name: "My Game".into(),
            description: "A test game".into(),
            exe_path: exe.into(),
            args: String::new(),
            cover_path: None,
            install_dir: Some(r"C:\Récré Games\My Game".into()),
            install_size: 1234,
            source: "manual".into(),
            external_id: None,
            temp_dirs: vec![],
        }
    }

    #[test]
    fn round_trips_unicode_paths_and_json_temp_dirs() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            let mut ng = new_game(r"C:\Récré Games\My Game\game.exe");
            ng.temp_dirs = vec![
                r"D:\tmp\spiel".into(),
                r"C:\Users\Jörg\AppData\Local\Temp\Game".into(),
            ];
            let saved = upsert_game(conn, &ng)?;
            assert_eq!(saved.temp_dirs, ng.temp_dirs);
            let loaded = get_game(conn, saved.id)?;
            assert_eq!(loaded, saved);
            assert_eq!(loaded.exe_path, r"C:\Récré Games\My Game\game.exe");
            assert_eq!(loaded.temp_dirs.len(), 2);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn upsert_on_exe_path_preserves_manual_fields() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            let saved = upsert_game(conn, &new_game(r"C:\Games\A\a.exe"))?;
            update_game(
                conn,
                saved.id,
                &GamePatch {
                    args: Some("-dx12".into()),
                    favorite: Some(true),
                    ..Default::default()
                },
            )?;
            let mut again = new_game(r"C:\Games\A\a.exe");
            again.name = "Renamed By Store".into();
            again.install_size = 9999;
            again.description = "Store description".into();
            let merged = upsert_game(conn, &again)?;
            assert_eq!(merged.id, saved.id);
            assert_eq!(merged.name, "Renamed By Store");
            assert_eq!(merged.install_size, 9999);
            assert_eq!(merged.description, "A test game");
            assert_eq!(merged.args, "-dx12");
            assert!(merged.favorite);
            assert_eq!(list_games(conn)?.len(), 1);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn update_game_patch_only_touches_some_fields() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            let saved = upsert_game(conn, &new_game(r"C:\Games\A\a.exe"))?;
            update_game(
                conn,
                saved.id,
                &GamePatch {
                    args: Some("-nojoy".into()),
                    ..Default::default()
                },
            )?;
            let loaded = get_game(conn, saved.id)?;
            assert_eq!(loaded.args, "-nojoy");
            assert_eq!(loaded.name, "My Game");
            assert_eq!(loaded.description, "A test game");
            assert!(!loaded.favorite);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn patch_deserializes_cover_path_null_as_clear_and_missing_as_unchanged() {
        let missing: GamePatch = serde_json::from_str(r#"{"args":"-x"}"#).unwrap();
        assert_eq!(missing.cover_path, None);
        let cleared: GamePatch = serde_json::from_str(r#"{"cover_path":null}"#).unwrap();
        assert_eq!(cleared.cover_path, Some(None));
        let set: GamePatch = serde_json::from_str(r#"{"cover_path":"C:/c.png"}"#).unwrap();
        assert_eq!(set.cover_path, Some(Some("C:/c.png".into())));
    }

    #[test]
    fn delete_game_cascades_sessions() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            let saved = upsert_game(conn, &new_game(r"C:\Games\A\a.exe"))?;
            crate::db::sessions::open_session(conn, saved.id, 100)?;
            delete_game(conn, saved.id)?;
            assert!(get_game(conn, saved.id).is_err());
            let n: i64 = conn.query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))?;
            assert_eq!(n, 0);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn find_by_exe_is_case_insensitive() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            let saved = upsert_game(conn, &new_game(r"C:\Games\A\Game.exe"))?;
            let found = find_by_exe(conn, r"c:\games\a\game.exe")?.expect("case-insensitive match");
            assert_eq!(found.id, saved.id);
            assert!(find_by_exe(conn, r"C:\Games\A\Other.exe")?.is_none());
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn add_playtime_accumulates_and_sets_last_played() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            let saved = upsert_game(conn, &new_game(r"C:\Games\A\a.exe"))?;
            add_playtime(conn, saved.id, 30, 1000)?;
            add_playtime(conn, saved.id, 45, 2000)?;
            let loaded = get_game(conn, saved.id)?;
            assert_eq!(loaded.playtime_seconds, 75);
            assert_eq!(loaded.last_played, Some(2000));
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn list_games_is_sorted_by_name_case_insensitively() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            for (name, exe) in [("zeta", r"C:\g\z.exe"), ("Alpha", r"C:\g\a.exe"), ("beta", r"C:\g\b.exe")] {
                let mut g = new_game(exe);
                g.name = name.into();
                upsert_game(conn, &g)?;
            }
            let names: Vec<String> = list_games(conn)?.into_iter().map(|g| g.name).collect();
            assert_eq!(names, vec!["Alpha", "beta", "zeta"]);
            Ok(())
        })
        .unwrap();
    }
}
