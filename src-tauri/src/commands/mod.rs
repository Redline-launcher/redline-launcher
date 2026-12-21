//! Tauri commands grouped by area.

pub mod launch;
pub mod library;
pub mod optimizer;

use crate::events::{LibraryChangedEvent, EVT_LIBRARY_CHANGED};
use tauri::{AppHandle, Emitter};

/// Tells the frontend that the game library changed (and, once the tray is
/// wired up, refreshes the tray's quick-launch entries).
pub fn notify_library_changed(app: &AppHandle, reason: &str) {
    let _ = app.emit(
        EVT_LIBRARY_CHANGED,
        LibraryChangedEvent {
            reason: reason.to_string(),
        },
    );
    crate::tray::rebuild_tray(app);
}
