//! Application state managed by Tauri.

use crate::db::settings::{load_settings, Settings};
use crate::db::Db;
use crate::launch::tracker::RunningRegistry;
use crate::library::watcher::FolderWatcher;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct AppState {
    pub db: Db,
    /// In-memory copy of the persisted settings (kept in sync by `save_settings`).
    pub settings: Mutex<Settings>,
    /// Games currently being tracked (launched or attached).
    pub running: RunningRegistry,
    /// Live folder watcher for newly appeared game executables.
    pub watcher: Mutex<Option<FolderWatcher>>,
}

/// `%LOCALAPPDATA%\Redline` (created on first use).
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("Redline");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

impl AppState {
    /// Production state: opens `data_dir()/redline.db` and loads settings.
    pub fn new() -> anyhow::Result<AppState> {
        let db = Db::open(&data_dir().join("redline.db"))?;
        Ok(Self::with_db(db))
    }

    /// Builds state around an existing database (in-memory in tests).
    pub fn with_db(db: Db) -> Self {
        let settings = db.with_conn(load_settings).unwrap_or_default();
        Self {
            db,
            settings: Mutex::new(settings),
            running: RunningRegistry::new(),
            watcher: Mutex::new(None),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::with_db(Db::open_in_memory().expect("in-memory database"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_db_loads_default_settings_and_starts_idle() {
        let state = AppState::with_db(Db::open_in_memory().unwrap());
        assert_eq!(*state.settings.lock().unwrap(), Settings::default());
        assert!(state.running.snapshot().is_empty());
        assert!(state.watcher.lock().unwrap().is_none());
    }

    #[test]
    fn data_dir_ends_with_redline_and_exists() {
        let dir = data_dir();
        assert_eq!(dir.file_name().and_then(|n| n.to_str()), Some("Redline"));
        assert!(dir.is_dir());
    }
}
