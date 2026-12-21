//! Folder watcher: adds new game executables that appear in watched folders.
//!
//! `sync` (re)builds a recursive `notify` watcher over the configured folders.
//! Events are funnelled to one worker thread that debounces for 2 seconds
//! after the last event, then runs each unique path through `handle_new_path`.

use crate::cache::safety::path_is_under;
use crate::commands::notify_library_changed;
use crate::db::games::{list_games, Game};
use crate::db::Db;
use crate::library::add::add_game_from_path;
use crate::state::AppState;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// Debounce window: wait this long after the last event before acting.
const DEBOUNCE: Duration = Duration::from_secs(2);

/// Substrings that mark an executable as an installer/helper/crash handler
/// rather than a game (matched against the lowercased file stem).
const REJECTED_STEM_PARTS: &[&str] = &[
    "unins",
    "vcredist",
    "vc_redist",
    "dxsetup",
    "dxwebsetup",
    "setup",
    "install",
    "crash",
    "update",
    "redist",
];

/// Keeps the `notify` watcher alive; dropping it stops watching and lets the
/// debounce worker thread exit.
pub struct FolderWatcher {
    _watcher: RecommendedWatcher,
}

/// Pure filename filter: an `.exe` whose lowercased stem does not contain any
/// installer/helper marker.
pub fn is_candidate_exe(path: &Path) -> bool {
    let is_exe = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("exe"))
        .unwrap_or(false);
    if !is_exe {
        return false;
    }
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    !REJECTED_STEM_PARTS.iter().any(|part| stem.contains(part))
}

/// Adds `path` to the library when it is a plausible new game executable:
/// a candidate `.exe` that exists and is not inside any known game's install
/// directory. Returns the added (or matched) game, or `None` when ignored.
pub fn handle_new_path(db: &Db, path: &Path) -> anyhow::Result<Option<Game>> {
    if !is_candidate_exe(path) || !path.is_file() {
        return Ok(None);
    }
    let games = db.with_conn(|conn| list_games(conn))?;
    for game in &games {
        if let Some(dir) = game
            .install_dir
            .as_deref()
            .map(str::trim)
            .filter(|d| !d.is_empty())
        {
            if path_is_under(path, Path::new(dir)) {
                return Ok(None);
            }
        }
    }
    add_game_from_path(db, path).map(Some)
}

/// Replaces the active watcher with one covering the current
/// `settings.watched_folders` (existing directories only). With no folders
/// the watcher is dropped and the worker exits.
pub fn sync(app: &AppHandle, state: &AppState) {
    let folders: Vec<PathBuf> = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .watched_folders
        .iter()
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .collect();

    if folders.is_empty() {
        *state.watcher.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return;
    }

    let (tx, rx) = mpsc::channel::<PathBuf>();
    let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(event) = res {
            for path in event.paths {
                let _ = tx.send(path);
            }
        }
    });
    let mut watcher = match watcher {
        Ok(w) => w,
        Err(e) => {
            eprintln!("[watcher] could not start the folder watcher: {e}");
            return;
        }
    };
    for folder in &folders {
        if let Err(e) = watcher.watch(folder, RecursiveMode::Recursive) {
            eprintln!("[watcher] could not watch {}: {e}", folder.display());
        }
    }

    *state.watcher.lock().unwrap_or_else(|e| e.into_inner()) = Some(FolderWatcher {
        _watcher: watcher,
    });
    spawn_worker(app.clone(), rx);
}

fn spawn_worker(app: AppHandle, rx: mpsc::Receiver<PathBuf>) {
    std::thread::spawn(move || loop {
        // Block until the first event of a burst; exit once every sender is
        // gone (the watcher was dropped or replaced).
        let first = match rx.recv() {
            Ok(p) => p,
            Err(_) => return,
        };
        let mut pending: Vec<PathBuf> = vec![first];
        // Debounce: keep collecting until 2 s pass without a new event.
        loop {
            match rx.recv_timeout(DEBOUNCE) {
                Ok(p) => pending.push(p),
                Err(mpsc::RecvTimeoutError::Timeout) => break,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    process_batch(&app, &pending);
                    return;
                }
            }
        }
        process_batch(&app, &pending);
    });
}

fn process_batch(app: &AppHandle, pending: &[PathBuf]) {
    let mut seen: Vec<String> = Vec::new();
    for path in pending {
        let key = path.to_string_lossy().to_ascii_lowercase();
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let state = app.state::<AppState>();
        match handle_new_path(&state.db, path) {
            Ok(Some(_game)) => notify_library_changed(app, "watcher"),
            Ok(None) => {}
            Err(e) => eprintln!("[watcher] could not add {}: {e:#}", path.display()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::games::{get_game, upsert_game, NewGame};
    use crate::db::Db;

    #[test]
    fn accepts_plain_game_exe_and_rejects_installers_and_helpers() {
        for name in ["NewGame.exe", "notepad.exe", "My.Game.EXE"] {
            assert!(
                is_candidate_exe(Path::new(name)),
                "{name} should be accepted"
            );
        }
        for name in [
            "unins000.exe",
            "vcredist_x64.exe",
            "DXSETUP.exe",
            "UnityCrashHandler64.exe",
            "UE4PrereqSetup.exe",
            "update.exe",
            "notes.txt",
            "game.exe.bak",
        ] {
            assert!(
                !is_candidate_exe(Path::new(name)),
                "{name} should be rejected"
            );
        }
    }

    #[test]
    fn handle_new_path_ignores_exe_inside_known_game_dir() {
        let dir = tempfile::tempdir().unwrap();
        let install = dir.path().join("KnownGame");
        std::fs::create_dir_all(install.join("bin")).unwrap();
        let main_exe = install.join("known.exe");
        std::fs::write(&main_exe, b"MZ").unwrap();
        let tool = install.join("bin").join("tool.exe");
        std::fs::write(&tool, b"MZ").unwrap();

        let db = Db::open_in_memory().unwrap();
        let ng = NewGame {
            name: "Known".into(),
            description: String::new(),
            exe_path: main_exe.to_string_lossy().into(),
            args: String::new(),
            cover_path: None,
            install_dir: Some(install.to_string_lossy().into()),
            install_size: 0,
            source: "manual".into(),
            external_id: None,
            temp_dirs: vec![],
        };
        db.with_conn(|conn| upsert_game(conn, &ng)).unwrap();

        assert_eq!(handle_new_path(&db, &tool).unwrap(), None);
        assert_eq!(handle_new_path(&db, &main_exe).unwrap(), None);

        let missing = dir.path().join("Missing.exe");
        assert_eq!(handle_new_path(&db, &missing).unwrap(), None);

        let txt = dir.path().join("notes.txt");
        std::fs::write(&txt, b"hi").unwrap();
        assert_eq!(handle_new_path(&db, &txt).unwrap(), None);
    }

    #[test]
    fn handle_new_path_adds_outside_exe() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("NewGame").join("NewGame.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, b"MZ").unwrap();

        let db = Db::open_in_memory().unwrap();
        let added = handle_new_path(&db, &exe).unwrap().expect("should add");
        assert_eq!(added.source, "manual");
        assert_eq!(
            added.exe_path.to_lowercase(),
            exe.to_string_lossy().to_lowercase()
        );
        let stored = db.with_conn(|conn| get_game(conn, added.id)).unwrap();
        assert_eq!(stored.id, added.id);

        // The new game's own install dir now shields everything inside it.
        let second = dir.path().join("NewGame").join("Helper.exe");
        std::fs::write(&second, b"MZ").unwrap();
        assert_eq!(handle_new_path(&db, &second).unwrap(), None);
    }
}
