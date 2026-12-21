//! Application state managed by Tauri. Grows as more subsystems land.

use crate::db::Db;
use crate::helper::client::HelperClient;
use crate::launch::tracker::RunningRegistry;
use std::sync::Mutex;

pub struct AppState {
    pub db: Db,
    /// Games currently being tracked (launched or attached).
    pub running: RunningRegistry,
    /// Live connection to the elevated helper, if one has been started.
    pub helper: Mutex<Option<HelperClient>>,
}

impl AppState {
    pub fn with_db(db: Db) -> Self {
        Self {
            db,
            running: RunningRegistry::new(),
            helper: Mutex::new(None),
        }
    }

    /// In-memory state, used by tests until `run()` opens the real database.
    pub fn new() -> Self {
        Self::with_db(Db::open_in_memory().expect("in-memory database"))
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}
