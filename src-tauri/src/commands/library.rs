//! Library commands: listing, adding, editing, removing, covers, and the
//! Steam import.

use crate::cache::safety::{expand_env_vars, path_is_under, validate_game_temp_dir};
use crate::commands::notify_library_changed;
use crate::db::games::{self, Game, GamePatch};
use crate::library::add::add_game_from_path;
use crate::library::detect::{scan_steam_into_db, ScanSummary};
use crate::state::{data_dir, AppState};
use base64::Engine;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

/// Extensions accepted for covers, mapped to the MIME subtype used in the
/// `data:image/<mime>;base64,...` URL returned by `get_cover`.
fn cover_mime(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => Some("jpeg"),
        "png" => Some("png"),
        "webp" => Some("webp"),
        _ => None,
    }
}

/// Only files inside `%LOCALAPPDATA%\Redline\covers` may be served or deleted
/// as covers; `cover_path` from the database is never trusted as-is.
fn is_managed_cover(path: &Path) -> bool {
    path_is_under(path, &data_dir().join("covers"))
}

#[tauri::command]
pub fn list_games(state: State<AppState>) -> Result<Vec<Game>, String> {
    state
        .db
        .with_conn(|conn| games::list_games(conn))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_game(
    app: AppHandle,
    state: State<AppState>,
    exe_path: String,
) -> Result<Game, String> {
    let exe = PathBuf::from(&exe_path);
    let game = add_game_from_path(&state.db, &exe).map_err(|e| e.to_string())?;
    notify_library_changed(&app, "added");
    Ok(game)
}

#[tauri::command]
pub fn add_game_via_dialog(
    app: AppHandle,
    state: State<AppState>,
) -> Result<Option<Game>, String> {
    let Some(picked) = app
        .dialog()
        .file()
        .add_filter("Executable", &["exe"])
        .set_title("Add a game")
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    let game = add_game_from_path(&state.db, &path).map_err(|e| e.to_string())?;
    notify_library_changed(&app, "added");
    Ok(Some(game))
}

/// The folder a game lives in: its install dir, or the exe's parent.
fn game_dir_of(game: &Game) -> PathBuf {
    match &game.install_dir {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => Path::new(&game.exe_path)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default(),
    }
}

#[tauri::command]
pub fn update_game(
    app: AppHandle,
    state: State<AppState>,
    id: i64,
    patch: GamePatch,
) -> Result<Game, String> {
    let mut patch = patch;
    if let Some(dirs) = patch.temp_dirs.as_ref() {
        let game = state
            .db
            .with_conn(|conn| games::get_game(conn, id))
            .map_err(|e| e.to_string())?;
        let game_dir = game_dir_of(&game);
        let mut normalized = Vec::with_capacity(dirs.len());
        for dir in dirs {
            let expanded = expand_env_vars(dir.trim().trim_matches('"'));
            let path = PathBuf::from(&expanded);
            validate_game_temp_dir(&path, &game_dir)?;
            normalized.push(path.to_string_lossy().into_owned());
        }
        patch.temp_dirs = Some(normalized);
    }
    let updated = state
        .db
        .with_conn(|conn| games::update_game(conn, id, &patch))
        .map_err(|e| e.to_string())?;
    // A rename or favorite toggle changes the tray menu.
    crate::tray::rebuild_tray(&app);
    Ok(updated)
}

#[tauri::command]
pub fn remove_game(
    app: AppHandle,
    state: State<AppState>,
    id: i64,
    delete_cover: bool,
) -> Result<(), String> {
    if state.running.contains(id) {
        return Err("game is running".into());
    }
    let cover = state
        .db
        .with_conn(|conn| games::get_game(conn, id))
        .map_err(|e| e.to_string())?
        .cover_path;
    state
        .db
        .with_conn(|conn| games::delete_game(conn, id))
        .map_err(|e| e.to_string())?;
    if delete_cover {
        if let Some(cover) = cover {
            let path = PathBuf::from(cover);
            if is_managed_cover(&path) {
                match std::fs::remove_file(&path) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => {
                        eprintln!("[library] could not delete cover {}: {e}", path.display())
                    }
                }
            }
        }
    }
    notify_library_changed(&app, "removed");
    Ok(())
}

#[tauri::command]
pub fn set_cover_via_dialog(
    app: AppHandle,
    state: State<AppState>,
    id: i64,
) -> Result<Option<Game>, String> {
    let game = state
        .db
        .with_conn(|conn| games::get_game(conn, id))
        .map_err(|e| e.to_string())?;
    let Some(picked) = app
        .dialog()
        .file()
        .add_filter("Images", &["jpg", "jpeg", "png", "webp"])
        .set_title("Choose a cover image")
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let src = picked.into_path().map_err(|e| e.to_string())?;
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if cover_mime(&ext).is_none() {
        return Err(format!("unsupported cover image type: {ext}"));
    }

    let covers = data_dir().join("covers");
    std::fs::create_dir_all(&covers).map_err(|e| e.to_string())?;
    let dest = covers.join(format!("{id}.{ext}"));
    std::fs::copy(&src, &dest).map_err(|e| e.to_string())?;

    let patch = GamePatch {
        cover_path: Some(Some(dest.to_string_lossy().to_string())),
        ..Default::default()
    };
    let updated = state
        .db
        .with_conn(|conn| games::update_game(conn, id, &patch))
        .map_err(|e| e.to_string())?;

    // Remove a previous managed cover that used a different extension.
    if let Some(old) = game.cover_path {
        let old_path = PathBuf::from(old);
        if old_path != dest && path_is_under(&old_path, &covers) {
            let _ = std::fs::remove_file(&old_path);
        }
    }
    notify_library_changed(&app, "updated");
    Ok(Some(updated))
}

#[tauri::command]
pub fn scan_steam(app: AppHandle, state: State<AppState>) -> Result<ScanSummary, String> {
    let ignored = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .steam_ignored_appids
        .clone();
    let summary = scan_steam_into_db(&state.db, &ignored).map_err(|e| e.to_string())?;
    if summary.added > 0 || summary.updated > 0 {
        notify_library_changed(&app, "steam");
    }
    Ok(summary)
}

/// Lets the user pick a folder to watch for new game executables and saves it
/// to `watched_folders` (the watcher is re-synced immediately).
#[tauri::command]
pub fn pick_watched_folder(
    app: AppHandle,
    state: State<AppState>,
) -> Result<Option<String>, String> {
    let Some(picked) = app
        .dialog()
        .file()
        .set_title("Choose a folder to watch for new games")
        .blocking_pick_folder()
    else {
        return Ok(None);
    };
    let dir = picked.into_path().map_err(|e| e.to_string())?;
    let dir_string = dir.to_string_lossy().to_string();

    let mut settings = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let already = settings
        .watched_folders
        .iter()
        .any(|f| f.eq_ignore_ascii_case(&dir_string));
    if !already {
        settings.watched_folders.push(dir_string.clone());
        state
            .db
            .with_conn(|conn| crate::db::settings::save_settings(conn, &settings))
            .map_err(|e| e.to_string())?;
        *state.settings.lock().unwrap_or_else(|e| e.into_inner()) = settings;
    }
    crate::library::watcher::sync(&app, &state);
    Ok(Some(dir_string))
}

/// The game's custom boost profile, or `None` when it uses the global one.
#[tauri::command]
pub fn get_game_profile(
    state: State<AppState>,
    game_id: i64,
) -> Result<Option<crate::db::settings::BoostSettings>, String> {
    state
        .db
        .with_conn(|conn| crate::db::profiles::get(conn, game_id))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_game_profile(
    state: State<AppState>,
    game_id: i64,
    boost: crate::db::settings::BoostSettings,
) -> Result<(), String> {
    let now = chrono::Utc::now().timestamp();
    state
        .db
        .with_conn(|conn| crate::db::profiles::save(conn, game_id, &boost, now))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn clear_game_profile(state: State<AppState>, game_id: i64) -> Result<(), String> {
    state
        .db
        .with_conn(|conn| crate::db::profiles::clear(conn, game_id))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_cover(state: State<AppState>, id: i64) -> Option<String> {
    let cover = state
        .db
        .with_conn(|conn| games::get_game(conn, id))
        .ok()?
        .cover_path?;
    let path = PathBuf::from(cover);
    if !is_managed_cover(&path) {
        return None;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())?;
    let mime = cover_mime(&ext)?;
    let bytes = std::fs::read(&path).ok()?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:image/{mime};base64,{encoded}"))
}

/// Aggregated library statistics for the Stats page.
#[tauri::command]
pub fn get_stats(state: State<AppState>) -> Result<crate::db::stats::Stats, String> {
    let now = chrono::Utc::now().timestamp();
    state
        .db
        .with_conn(|conn| crate::db::stats::compute_stats(conn, now))
        .map_err(|e| e.to_string())
}

/// The game's own icon (the one its desktop shortcut shows), taken from its
/// executable and returned as a PNG data URL. `None` when it has no icon.
#[tauri::command]
pub fn get_game_icon(state: State<AppState>, id: i64) -> Option<String> {
    let exe = state
        .db
        .with_conn(|conn| games::get_game(conn, id))
        .ok()?
        .exe_path;
    let png = crate::win::icon::exe_icon_png(Path::new(&exe))?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(png);
    Some(format!("data:image/png;base64,{encoded}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_mime_maps_supported_extensions() {
        assert_eq!(cover_mime("jpg"), Some("jpeg"));
        assert_eq!(cover_mime("JPEG"), Some("jpeg"));
        assert_eq!(cover_mime("png"), Some("png"));
        assert_eq!(cover_mime("webp"), Some("webp"));
        assert_eq!(cover_mime("exe"), None);
        assert_eq!(cover_mime(""), None);
    }
}
