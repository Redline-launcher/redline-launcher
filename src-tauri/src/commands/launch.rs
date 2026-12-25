//! Launch commands: plain launch, stop, and running list.

use crate::db::games::{self, Game};
use crate::db::sessions::open_session;
use crate::launch::spawn::{self, LaunchSpec};
use crate::launch::tracker::{self, RunningInfo};
use crate::state::AppState;
use std::path::Path;
use tauri::{AppHandle, Manager, State};

fn load_game(state: &AppState, game_id: i64) -> Result<Game, String> {
    state
        .db
        .with_conn(|conn| games::get_game(conn, game_id))
        .map_err(|e| e.to_string())
}

fn working_dir_for(game: &Game) -> String {
    if let Some(dir) = &game.install_dir {
        if !dir.is_empty() {
            return dir.to_string();
        }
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

/// Shows the exact Redline splash animation while the game starts.
fn show_splash(app: &AppHandle) {
    let Some(splash) = app.get_webview_window("splash") else {
        return;
    };
    // Restart the CSS animations instantly without a page reload.
    let _ = splash.eval(
        "const s=document.getElementById('splash');\
         if(s){s.classList.remove('done');\
         s.querySelectorAll('.tile,.glyph,#wipeRect,.streak').forEach(e=>{\
           e.style.animation='none';void e.offsetWidth;e.style.animation='';});}",
    );
    let _ = splash.show();
    let handle = app.clone();
    std::thread::spawn(move || {
        // The HTML hides itself at 1700 ms; hide the window right after.
        std::thread::sleep(std::time::Duration::from_millis(1800));
        if let Some(window) = handle.get_webview_window("splash") {
            let _ = window.hide();
        }
    });
}

#[tauri::command]
pub fn launch_game(app: AppHandle, state: State<AppState>, game_id: i64) -> Result<(), String> {
    if state.running.contains(game_id) {
        return Err("already running".into());
    }
    let game = load_game(&state, game_id)?;
    show_splash(&app);
    let spawned = spawn::spawn(&launch_spec(&game)).map_err(|e| e.to_string())?;
    let now = crate::clock::now_unix();
    let session_id = match state.db.with_conn(|conn| open_session(conn, game.id, now)) {
        Ok(id) => id,
        Err(e) => {
            let _ = spawn::stop_launched(&spawned.job);
            return Err(e.to_string());
        }
    };
    tracker::track_launched(app, game, spawned, session_id);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn working_dir_prefers_install_dir_then_exe_parent() {
        let mut game = Game {
            id: 1,
            name: "G".into(),
            description: String::new(),
            exe_path: r"D:\Games\G\bin\g.exe".into(),
            args: String::new(),
            cover_path: None,
            install_dir: Some(r"D:\Games\G".into()),
            install_size: 0,
            source: "manual".into(),
            external_id: None,
            temp_dirs: vec![],
            added_at: 0,
            last_played: None,
            playtime_seconds: 0,
            favorite: false,
        };
        assert_eq!(working_dir_for(&game), r"D:\Games\G");
        game.install_dir = None;
        assert_eq!(working_dir_for(&game), r"D:\Games\G\bin");
        game.exe_path = "g.exe".into();
        assert_eq!(working_dir_for(&game), ".");
    }
}
