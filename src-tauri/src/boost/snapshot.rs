//! The active boost snapshot persisted under `boost.active` in `settings`.
//!
//! It is written *before* the first machine-wide change so that a launcher
//! crash (or a hard kill) can still be recovered on the next start.

use crate::db::settings::{delete_key, get_json, set_json};
use anyhow::Result;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

pub const ACTIVE_KEY: &str = "boost.active";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ThrottleRecord {
    pub pid: u32,
    pub name: String,
    /// Original priority class (`GetPriorityClass` value).
    pub previous: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BoostSnapshot {
    pub game_id: i64,
    pub started_at: i64,
    pub previous_power_guid: Option<String>,
    pub game_mode_changed: bool,
    pub throttled: Vec<ThrottleRecord>,
    pub gpu_pref_written: bool,
}

pub fn save_active(conn: &Connection, snapshot: &BoostSnapshot) -> Result<()> {
    set_json(conn, ACTIVE_KEY, snapshot)
}

pub fn load_active(conn: &Connection) -> Result<Option<BoostSnapshot>> {
    get_json(conn, ACTIVE_KEY)
}

pub fn clear_active(conn: &Connection) -> Result<()> {
    delete_key(conn, ACTIVE_KEY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn sample() -> BoostSnapshot {
        BoostSnapshot {
            game_id: 42,
            started_at: 1_700_000_000,
            previous_power_guid: Some("381b4222-f694-41f0-9685-ff5bb260df2e".into()),
            game_mode_changed: true,
            throttled: vec![
                ThrottleRecord {
                    pid: 1234,
                    name: "chrome.exe".into(),
                    previous: 0x20,
                },
                ThrottleRecord {
                    pid: 5678,
                    name: "spotify.exe".into(),
                    previous: 0x4000,
                },
            ],
            gpu_pref_written: true,
        }
    }

    #[test]
    fn active_key_is_boost_active() {
        assert_eq!(ACTIVE_KEY, "boost.active");
    }

    #[test]
    fn active_snapshot_round_trips_and_clears() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            assert_eq!(load_active(conn)?, None);

            let snap = sample();
            save_active(conn, &snap)?;
            assert_eq!(load_active(conn)?, Some(snap));

            clear_active(conn)?;
            assert_eq!(load_active(conn)?, None);

            // Clearing again is harmless.
            clear_active(conn)?;
            assert_eq!(load_active(conn)?, None);
            Ok(())
        })
        .unwrap();
    }
}
