//! System tray icon: quick-launch favorites and "Open Launcher".

use crate::boost::pipeline::restore_pending;
use crate::commands::launch::boost_and_launch_inner;
use crate::db::games::{list_games, Game};
use crate::state::AppState;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

const TRAY_ID: &str = "redline";
const MAX_FAVORITES: usize = 8;

/// Favorites shown in the tray menu: none when the feature is disabled in
/// settings, otherwise favorites sorted by name (case-insensitive), capped
/// at 8.
pub fn favorites_for_tray(games: &[Game], enabled: bool) -> Vec<Game> {
    if !enabled {
        return Vec::new();
    }
    let mut favorites: Vec<Game> = games.iter().filter(|g| g.favorite).cloned().collect();
    favorites.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    favorites.truncate(MAX_FAVORITES);
    favorites
}

/// Shows, unminimizes, and focuses the main window.
pub fn open_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn build_menu(app: &AppHandle, favorites: &[Game]) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    menu.append(&MenuItem::with_id(
        app,
        "open",
        "Open Launcher",
        true,
        None::<&str>,
    )?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    for game in favorites {
        let id = format!("launch:{}", game.id);
        menu.append(&MenuItem::with_id(
            app,
            id,
            &game.name,
            true,
            None::<&str>,
        )?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?)?;
    Ok(menu)
}

fn handle_menu_event(app: &AppHandle, id: &str) {
    match id {
        "open" => open_main_window(app),
        "quit" => {
            let state = app.state::<AppState>();
            restore_pending(app, &state);
            app.exit(0);
        }
        other => {
            if let Some(rest) = other.strip_prefix("launch:") {
                if let Ok(game_id) = rest.parse::<i64>() {
                    let handle = app.clone();
                    // Boosting does blocking work (UAC prompt, cache step), so
                    // it must never run on the tray's event thread.
                    std::thread::spawn(move || {
                        let state = handle.state::<AppState>();
                        if let Err(e) = boost_and_launch_inner(&handle, &state, game_id) {
                            eprintln!("[tray] quick launch of game {game_id} failed: {e}");
                        }
                    });
                }
            }
        }
    }
}

/// Creates the tray icon and its initial menu. Left click opens the window;
/// right click opens the menu ("Open Launcher", favorites, "Quit").
pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let state = app.state::<AppState>();
    let games = state
        .db
        .with_conn(|conn| list_games(conn))
        .unwrap_or_default();
    let enabled = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .tray_quick_launch;
    let favorites = favorites_for_tray(&games, enabled);
    let menu = build_menu(app, &favorites)?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Redline")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| handle_menu_event(app, event.id().0.as_str()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                open_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}

/// Rebuilds the tray menu from the current library and settings. Safe to call
/// from any thread; a no-op before `setup_tray` has run.
pub fn rebuild_tray(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let state = app.state::<AppState>();
    let games = state
        .db
        .with_conn(|conn| list_games(conn))
        .unwrap_or_default();
    let enabled = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .tray_quick_launch;
    let favorites = favorites_for_tray(&games, enabled);
    match build_menu(app, &favorites) {
        Ok(menu) => {
            if let Err(e) = tray.set_menu(Some(menu)) {
                eprintln!("[tray] could not update the menu: {e}");
            }
        }
        Err(e) => eprintln!("[tray] could not build the menu: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::games::Game;

    fn game(id: i64, name: &str, favorite: bool) -> Game {
        Game {
            id,
            name: name.into(),
            description: String::new(),
            exe_path: format!(r"D:\Games\{name}\{name}.exe"),
            args: String::new(),
            cover_path: None,
            install_dir: None,
            install_size: 0,
            source: "manual".into(),
            external_id: None,
            temp_dirs: vec![],
            added_at: 0,
            last_played: None,
            playtime_seconds: 0,
            favorite,
        }
    }

    #[test]
    fn favorites_for_tray_takes_at_most_eight_sorted() {
        let mut games: Vec<Game> = (1..=10)
            .map(|i| game(i, &format!("G{i}"), true))
            .collect();
        games.push(game(99, "Aaa Not Favorite", false));

        let tray = favorites_for_tray(&games, true);
        assert_eq!(tray.len(), 8);
        assert!(tray.iter().all(|g| g.favorite));
        assert!(!tray.iter().any(|g| g.id == 99));

        let mut expected: Vec<String> = games
            .iter()
            .filter(|g| g.favorite)
            .map(|g| g.name.to_lowercase())
            .collect();
        expected.sort();
        expected.truncate(8);
        let actual: Vec<String> = tray.iter().map(|g| g.name.to_lowercase()).collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn favorites_for_tray_sorts_case_insensitively() {
        let mixed = vec![
            game(1, "zeta", true),
            game(2, "Alpha", false),
            game(3, "beta", true),
            game(4, "Gamma", true),
        ];
        let names: Vec<String> = favorites_for_tray(&mixed, true)
            .into_iter()
            .map(|g| g.name)
            .collect();
        assert_eq!(names, vec!["beta", "Gamma", "zeta"]);
    }

    #[test]
    fn favorites_for_tray_empty_when_disabled() {
        let games = vec![game(1, "Alpha", true), game(2, "beta", true)];
        assert!(favorites_for_tray(&games, false).is_empty());
    }
}
