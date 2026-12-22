//! Launch commands: plain launch, Boost & Launch, stop, running list, and
//! cancelling a pending boosted launch.

use crate::boost::pipeline::{apply_postlaunch, apply_prelaunch, prelaunch_guard, restore_pending};
use crate::db::games::{self, Game};
use crate::db::sessions::open_session;
use crate::db::settings::BoostSettings;
use crate::helper::ensure_helper;
use crate::launch::spawn::{self, LaunchSpec};
use crate::launch::tracker::{self, RunningInfo};
use crate::state::AppState;
use std::path::Path;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager, State};

fn load_game(state: &AppState, game_id: i64) -> Result<Game, String> {
    state
        .db
        .with_conn(|conn| games::get_game(conn, game_id))
        .map_err(|e| e.to_string())
}

/// The game's custom profile when it has one, otherwise the global settings.
fn boost_settings(state: &AppState, game_id: i64) -> BoostSettings {
    let custom = state
        .db
        .with_conn(|conn| crate::db::profiles::get(conn, game_id))
        .ok()
        .flatten();
    custom.unwrap_or_else(|| {
        state
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .boost
            .clone()
    })
}

/// Working directory for the spawned process: the game's install dir when
/// known, otherwise the folder containing its exe.
fn working_dir_for(game: &Game) -> String {
    if let Some(dir) = game
        .install_dir
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty())
    {
        return dir.to_string();
    }
    match Path::new(&game.exe_path).parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_string_lossy().into_owned(),
        _ => ".".to_string(),
    }
}

fn launch_spec(game: &Game) -> LaunchSpec {
    LaunchSpec {
        exe_path: game.exe_path.clone(),
        args: game.args.clone(),
        working_dir: working_dir_for(game),
    }
}

/// Boost & Launch. Shared by the `boost_and_launch` command and the tray's
/// quick-launch items.
///
/// Order: guards, helper (only when the power plan or RAM trim needs it),
/// pre-launch steps 1-8, spawn, open session, start tracking, post-launch
/// step 9. Any failure after the snapshot was taken restores the snapshot.
pub fn boost_and_launch_inner(
    app: &AppHandle,
    state: &AppState,
    game_id: i64,
) -> Result<(), String> {
    // One boost at a time: the UI and a tray quick launch can race otherwise,
    // and the loser's cleanup would restore the winner's snapshot.
    let _boost_guard = state
        .boost_guard
        .try_lock()
        .map_err(|_| "another boost is already in progress".to_string())?;

    if state.running.contains(game_id) {
        return Err("already running".into());
    }
    if let Some(other) = state.running.boosted_game() {
        let name = state
            .db
            .with_conn(|conn| games::get_game(conn, other))
            .map(|g| g.name)
            .unwrap_or_else(|_| format!("game {other}"));
        return Err(format!(
            "{name} is already running with a boost active — stop it first"
        ));
    }

    // A Quick Boost (game id 0) is not a running game. Launching a game takes
    // over from it: restore its snapshot first instead of refusing the launch.
    let quick_boost_active = state
        .db
        .with_conn(|conn| crate::boost::snapshot::load_active(conn))
        .ok()
        .flatten()
        .is_some_and(|snapshot| snapshot.game_id == 0);
    if quick_boost_active {
        restore_pending(app, state);
    }

    let game = load_game(state, game_id)?;
    let boost = boost_settings(state, game_id);
    if boost.power_plan || boost.ram_trim {
        ensure_helper(app, state);
    }
    state.launch_cancel.store(false, Ordering::SeqCst);

    // Check the guard before taking the snapshot: a failure here means another
    // boost is active, so its snapshot must NOT be restored by this call.
    if let Err(e) = crate::boost::pipeline::prelaunch_guard(&state.db) {
        return Err(e);
    }
    if let Err(e) = apply_prelaunch(app, state, &game, &boost) {
        restore_pending(app, state);
        return Err(e.to_string());
    }
    if state.launch_cancel.load(Ordering::SeqCst) {
        restore_pending(app, state);
        return Err("launch cancelled".into());
    }

    let spawned = match spawn::spawn(&launch_spec(&game)) {
        Ok(spawned) => spawned,
        Err(e) => {
            restore_pending(app, state);
            return Err(e.to_string());
        }
    };
    let pid = spawned.pid;

    let now = chrono::Utc::now().timestamp();
    let session_id = match state.db.with_conn(|conn| open_session(conn, game.id, now)) {
        Ok(id) => id,
        Err(e) => {
            // Never leave an untracked, boosted game behind.
            let _ = spawn::stop_launched(&spawned.job);
            restore_pending(app, state);
            return Err(e.to_string());
        }
    };

    tracker::track_launched(app.clone(), game.clone(), spawned, true, session_id);
    apply_postlaunch(app, state, &game, pid, &boost);
    Ok(())
}

/// Applies the boost profile to a game that was started outside Redline.
/// Returns `None` when another Redline launch is in progress (the poller then
/// skips this tick), `Some(boosted)` otherwise - `true` means a snapshot was
/// taken and the game's exit must restore it.
pub fn auto_boost_external(
    app: &AppHandle,
    state: &AppState,
    game: &Game,
) -> Option<bool> {
    let _guard = state.boost_guard.try_lock().ok()?;
    // Another boost (game or quick boost) is active: attach silently.
    if prelaunch_guard(&state.db).is_err() {
        return Some(false);
    }
    let mut boost = boost_settings(state, game.id);
    // The game is already running: skip launch-only and pre-launch steps.
    boost.cache_before_launch = false;
    boost.process_priority = false;
    boost.pcore_affinity = false;
    if boost.power_plan || boost.ram_trim {
        ensure_helper(app, state);
    }
    match apply_prelaunch(app, state, game, &boost) {
        Ok(_) => Some(true),
        Err(e) => {
            eprintln!("[tracker] auto boost of {} failed: {e}", game.name);
            Some(false)
        }
    }
}

/// Runs on the async runtime's blocking pool so the main thread stays free
/// (the UI must be able to deliver `cancel_pending_launch` while the cache
/// step is running, and the helper's UAC prompt may wait for the user).
#[tauri::command]
pub async fn boost_and_launch(app: AppHandle, game_id: i64) -> Result<(), String> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        boost_and_launch_inner(&handle, &state, game_id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn launch_game(app: AppHandle, state: State<AppState>, game_id: i64) -> Result<(), String> {
    if state.running.contains(game_id) {
        return Err("already running".into());
    }
    let game = load_game(&state, game_id)?;
    let spawned = spawn::spawn(&launch_spec(&game)).map_err(|e| e.to_string())?;
    let now = chrono::Utc::now().timestamp();
    let session_id = match state.db.with_conn(|conn| open_session(conn, game.id, now)) {
        Ok(id) => id,
        Err(e) => {
            let _ = spawn::stop_launched(&spawned.job);
            return Err(e.to_string());
        }
    };
    tracker::track_launched(app, game, spawned, false, session_id);
    Ok(())
}

#[tauri::command]
pub fn stop_game(state: State<AppState>, game_id: i64) -> Result<(), String> {
    tracker::stop_game(&state, game_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn running_games(state: State<AppState>) -> Vec<RunningInfo> {
    state.running.snapshot()
}

#[tauri::command]
pub fn cancel_pending_launch(state: State<AppState>) {
    state.launch_cancel.store(true, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::games::Game;

    fn game(install_dir: Option<&str>, exe: &str) -> Game {
        Game {
            id: 1,
            name: "Game".into(),
            description: String::new(),
            exe_path: exe.into(),
            args: String::new(),
            cover_path: None,
            install_dir: install_dir.map(|s| s.into()),
            install_size: 0,
            source: "manual".into(),
            external_id: None,
            temp_dirs: vec![],
            added_at: 0,
            last_played: None,
            playtime_seconds: 0,
            favorite: false,
        }
    }

    #[test]
    fn working_dir_prefers_install_dir_then_exe_parent() {
        assert_eq!(
            working_dir_for(&game(Some(r"D:\Games\A"), r"D:\Games\A\bin\a.exe")),
            r"D:\Games\A"
        );
        assert_eq!(
            working_dir_for(&game(None, r"D:\Games\A\bin\a.exe")),
            r"D:\Games\A\bin"
        );
        assert_eq!(
            working_dir_for(&game(Some(""), r"D:\Games\A\a.exe")),
            r"D:\Games\A"
        );
        assert_eq!(working_dir_for(&game(None, "a.exe")), ".");
    }
}
