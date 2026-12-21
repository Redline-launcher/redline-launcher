//! Per-game boost profiles. A game without a row uses the global settings.

use crate::db::settings::BoostSettings;
use anyhow::Result;
use rusqlite::{params, Connection};

pub fn get(conn: &Connection, game_id: i64) -> Result<Option<BoostSettings>> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT boost FROM game_profiles WHERE game_id = ?1",
            [game_id],
            |r| r.get(0),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })?;
    match raw {
        Some(json) => Ok(Some(serde_json::from_str(&json)?)),
        None => Ok(None),
    }
}

pub fn save(
    conn: &Connection,
    game_id: i64,
    boost: &BoostSettings,
    updated_at: i64,
) -> Result<()> {
    let json = serde_json::to_string(boost)?;
    conn.execute(
        "INSERT INTO game_profiles (game_id, boost, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(game_id) DO UPDATE SET boost = excluded.boost, updated_at = excluded.updated_at",
        params![game_id, json, updated_at],
    )?;
    Ok(())
}

pub fn clear(conn: &Connection, game_id: i64) -> Result<()> {
    conn.execute("DELETE FROM game_profiles WHERE game_id = ?1", [game_id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::games::{upsert_game, NewGame};
    use crate::db::Db;

    fn game(db: &Db, path: &str) -> i64 {
        db.with_conn(|conn| {
            Ok(upsert_game(
                conn,
                &NewGame {
                    name: "G".into(),
                    description: String::new(),
                    exe_path: path.into(),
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
    fn profile_round_trips_and_clears() {
        let db = Db::open_in_memory().unwrap();
        let id = game(&db, r"C:\Games\A\a.exe");
        db.with_conn(|conn| {
            assert_eq!(get(conn, id)?, None);

            let mut boost = BoostSettings::default();
            boost.ram_trim = false;
            boost.power_target = crate::db::settings::PowerTarget::High;
            save(conn, id, &boost, 100)?;
            assert_eq!(get(conn, id)?, Some(boost.clone()));

            // Updating replaces the row.
            boost.gpu_binding = false;
            save(conn, id, &boost, 200)?;
            assert_eq!(get(conn, id)?, Some(boost));

            clear(conn, id)?;
            assert_eq!(get(conn, id)?, None);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn deleting_a_game_cascades_to_its_profile() {
        let db = Db::open_in_memory().unwrap();
        let id = game(&db, r"C:\Games\B\b.exe");
        db.with_conn(|conn| {
            save(conn, id, &BoostSettings::default(), 1)?;
            crate::db::games::delete_game(conn, id)?;
            assert_eq!(get(conn, id)?, None);
            Ok(())
        })
        .unwrap();
    }
}
