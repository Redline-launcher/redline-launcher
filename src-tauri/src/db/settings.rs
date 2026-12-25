//! Settings repository: the whole `Settings` tree is one JSON blob under the
//! `"settings"` key; other flags use the generic `get_json`/`set_json`.

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub watched_folders: Vec<String>,
    pub steam_ignored_appids: Vec<String>,
    pub minimize_to_tray: bool,
    pub startup_with_windows: bool,
    pub tray_quick_launch: bool,
    pub shader_warning_ack: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            watched_folders: Vec::new(),
            steam_ignored_appids: Vec::new(),
            minimize_to_tray: true,
            startup_with_windows: false,
            tray_quick_launch: true,
            shader_warning_ack: false,
        }
    }
}

pub fn get_json<T: DeserializeOwned + Default>(conn: &Connection, key: &str) -> Result<T> {
    let raw: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
        .optional()
        .with_context(|| format!("reading setting {key}"))?;
    match raw {
        Some(value) => serde_json::from_str(&value).with_context(|| format!("parsing setting {key}")),
        None => Ok(T::default()),
    }
}

pub fn set_json<T: Serialize>(conn: &Connection, key: &str, value: &T) -> Result<()> {
    let json = serde_json::to_string(value)?;
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, json],
    )?;
    Ok(())
}

pub fn delete_key(conn: &Connection, key: &str) -> Result<()> {
    conn.execute("DELETE FROM settings WHERE key = ?1", [key])?;
    Ok(())
}

pub fn load_settings(conn: &Connection) -> Result<Settings> {
    get_json(conn, "settings")
}

pub fn save_settings(conn: &Connection, settings: &Settings) -> Result<()> {
    set_json(conn, "settings", settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    #[test]
    fn defaults_match_spec() {
        let s = Settings::default();
        assert!(s.minimize_to_tray && s.tray_quick_launch);
        assert!(!s.startup_with_windows && !s.shader_warning_ack);
    }

    #[test]
    fn settings_defaults_and_round_trip() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            let mut s = Settings::default();
            s.minimize_to_tray = false;
            s.watched_folders.push(r"D:\Games".into());
            save_settings(conn, &s)?;
            assert_eq!(load_settings(conn)?, s);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn partial_settings_json_fills_missing_fields_with_defaults() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            set_json(conn, "settings", &serde_json::json!({ "startup_with_windows": true }))?;
            let s = load_settings(conn)?;
            assert!(s.startup_with_windows);
            assert!(s.minimize_to_tray);
            assert!(s.watched_folders.is_empty());
            Ok(())
        })
        .unwrap();
    }
}
