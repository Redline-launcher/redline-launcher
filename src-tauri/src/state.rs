//! Application state managed by Tauri. Grows as more subsystems land.

use crate::helper::client::HelperClient;
use std::sync::Mutex;

pub struct AppState {
    /// Live connection to the elevated helper, if one has been started.
    pub helper: Mutex<Option<HelperClient>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            helper: Mutex::new(None),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}
