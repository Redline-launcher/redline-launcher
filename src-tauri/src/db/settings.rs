//! Settings repository: the whole `Settings` tree is one JSON blob under the
//! `"settings"` key; snapshots and flags use the generic `get_json`/`set_json`.

use crate::cache::categories::CacheCategory;
use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PowerTarget {
    #[default]
    Ultimate,
    High,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct CacheToggles {
    pub directx: bool,
    pub nvidia: bool,
    pub amd: bool,
    pub steam: bool,
    pub windows_temp: bool,
    pub game_temp: bool,
}

impl Default for CacheToggles {
    fn default() -> Self {
        Self {
            directx: true,
            nvidia: true,
            amd: true,
            steam: true,
            windows_temp: true,
            game_temp: true,
        }
    }
}

impl CacheToggles {
    pub fn enabled_for(&self, cat: CacheCategory) -> bool {
        match cat {
            CacheCategory::DirectX => self.directx,
            CacheCategory::Nvidia => self.nvidia,
            CacheCategory::Amd => self.amd,
            CacheCategory::Steam => self.steam,
            CacheCategory::WindowsTemp => self.windows_temp,
            CacheCategory::GameTemp => self.game_temp,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct BoostSettings {
    pub power_plan: bool,
    pub process_priority: bool,
    pub pcore_affinity: bool,
    pub background_throttle: bool,
    pub throttle_browsers: bool,
    pub throttle_spotify: bool,
    pub throttle_onedrive: bool,
    pub throttle_rgb: bool,
    pub throttle_launchers: bool,
    pub game_mode: bool,
    pub gpu_binding: bool,
    pub ram_trim: bool,
    pub cache_before_launch: bool,
    pub power_target: PowerTarget,
    pub throttle_extra: Vec<String>,
    pub cache: CacheToggles,
}

impl Default for BoostSettings {
    fn default() -> Self {
        Self {
            power_plan: true,
            process_priority: true,
            pcore_affinity: true,
            background_throttle: true,
            throttle_browsers: true,
            throttle_spotify: true,
            throttle_onedrive: true,
            throttle_rgb: false,
            throttle_launchers: false,
            game_mode: true,
            gpu_binding: true,
            ram_trim: true,
            cache_before_launch: false,
            power_target: PowerTarget::Ultimate,
            throttle_extra: Vec::new(),
            cache: CacheToggles::default(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub boost: BoostSettings,
    pub watched_folders: Vec<String>,
    pub steam_ignored_appids: Vec<String>,
    pub minimize_to_tray: bool,
    pub startup_with_windows: bool,
    pub tray_quick_launch: bool,
    pub shader_warning_ack: bool,
    pub helper_consent: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            boost: BoostSettings::default(),
            watched_folders: Vec::new(),
            steam_ignored_appids: Vec::new(),
            minimize_to_tray: true,
            startup_with_windows: false,
            tray_quick_launch: true,
            shader_warning_ack: false,
            helper_consent: false,
        }
    }
}

pub fn get_json<T: DeserializeOwned + Default>(conn: &Connection, key: &str) -> Result<T> {
    let raw: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
        .optional()?;
    match raw {
        Some(s) => serde_json::from_str(&s).with_context(|| format!("parsing setting '{key}'")),
        None => Ok(T::default()),
    }
}

pub fn set_json<T: Serialize>(conn: &Connection, key: &str, value: &T) -> Result<()> {
    let raw = serde_json::to_string(value)?;
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, raw],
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
    use serde_json::json;

    #[test]
    fn defaults_match_spec() {
        let s = Settings::default();
        let b = &s.boost;
        assert!(b.power_plan && b.process_priority && b.pcore_affinity && b.background_throttle);
        assert!(b.throttle_browsers && b.throttle_spotify && b.throttle_onedrive);
        assert!(!b.throttle_rgb && !b.throttle_launchers);
        assert!(!b.cache_before_launch);
        assert_eq!(b.power_target, PowerTarget::Ultimate);
        assert!(b.cache.directx && b.cache.nvidia && b.cache.amd && b.cache.steam && b.cache.windows_temp && b.cache.game_temp);
        assert!(b.game_mode && b.gpu_binding && b.ram_trim);
        assert!(s.minimize_to_tray && s.tray_quick_launch);
        assert!(!s.startup_with_windows && !s.shader_warning_ack && !s.helper_consent);
        assert!(s.watched_folders.is_empty() && s.steam_ignored_appids.is_empty() && b.throttle_extra.is_empty());
    }

    #[test]
    fn settings_defaults_and_round_trip() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            assert_eq!(load_settings(conn)?, Settings::default());
            let mut s = Settings::default();
            s.boost.throttle_rgb = true;
            s.boost.throttle_extra = vec!["obs64.exe".into()];
            s.boost.power_target = PowerTarget::High;
            s.watched_folders = vec![r"D:\Games\New".into()];
            s.steam_ignored_appids = vec!["228980".into()];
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
            set_json(conn, "settings", &json!({ "minimize_to_tray": false }))?;
            let s = load_settings(conn)?;
            assert!(!s.minimize_to_tray);
            assert!(s.boost.power_plan);
            assert_eq!(s.boost.power_target, PowerTarget::Ultimate);
            assert!(s.boost.cache.directx);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn power_target_serializes_snake_case() {
        assert_eq!(serde_json::to_string(&PowerTarget::High).unwrap(), "\"high\"");
        assert_eq!(serde_json::to_string(&PowerTarget::Ultimate).unwrap(), "\"ultimate\"");
    }

    #[test]
    fn cache_toggles_enabled_for_maps_every_category() {
        let mut t = CacheToggles::default();
        t.amd = false;
        t.game_temp = false;
        assert!(t.enabled_for(CacheCategory::DirectX));
        assert!(t.enabled_for(CacheCategory::Nvidia));
        assert!(!t.enabled_for(CacheCategory::Amd));
        assert!(t.enabled_for(CacheCategory::Steam));
        assert!(t.enabled_for(CacheCategory::WindowsTemp));
        assert!(!t.enabled_for(CacheCategory::GameTemp));
    }

    #[test]
    fn json_setting_round_trip_and_delete() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            assert_eq!(get_json::<Option<serde_json::Value>>(conn, "boost.active")?, None);
            set_json(conn, "boost.active", &json!({ "game_id": 3 }))?;
            let v: Option<serde_json::Value> = get_json(conn, "boost.active")?;
            assert_eq!(v, Some(json!({ "game_id": 3 })));
            delete_key(conn, "boost.active")?;
            assert_eq!(get_json::<Option<serde_json::Value>>(conn, "boost.active")?, None);
            Ok(())
        })
        .unwrap();
    }
}
