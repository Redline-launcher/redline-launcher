pub mod bench;
pub mod boost;
pub mod cache;
pub mod clock;
pub mod commands;
pub mod db;
pub mod events;
pub mod helper;
pub mod launch;
pub mod library;
pub mod startup;
pub mod state;
pub mod tray;
pub mod win;

use state::AppState;
use tauri::Manager;

/// Writes panics to `%LOCALAPPDATA%\Redline\crash.log` for later inspection.
/// Nothing is ever uploaded: reporting is local and opt-in by the user.
fn install_crash_log() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let line = format!("[{}] {info}\n", clock::now_unix());
        let path = state::data_dir().join("crash.log");
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            use std::io::Write;
            let _ = file.write_all(line.as_bytes());
        }
        previous(info);
    }));
}

pub fn run() {
    install_crash_log();
    // Managed before any window loads: webviews created from the config can
    // invoke commands before `setup` runs, which used to race with
    // `app.manage` and produce "state not managed" errors.
    let state = AppState::new()
        .unwrap_or_else(|e| panic!("could not open the Redline database: {e:#}"));

    tauri::Builder::default()
        .manage(state)
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let handle = app.handle().clone();
            {
                let state = handle.state::<AppState>();
                // Restore a boost snapshot left behind by a hard kill before
                // anything else looks at the machine state.
                boost::pipeline::recover_on_startup(&handle, &state);
            }
            launch::tracker::resume_sessions_on_startup(&handle);
            launch::tracker::start_poller(handle.clone());

            tray::setup_tray(&handle)?;
            {
                let state = handle.state::<AppState>();
                library::watcher::sync(&handle, &state);
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let minimize = state
                    .settings
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .minimize_to_tray;
                if minimize {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::library::list_games,
            commands::library::add_game,
            commands::library::add_game_via_dialog,
            commands::library::update_game,
            commands::library::remove_game,
            commands::library::set_cover_via_dialog,
            commands::library::scan_steam,
            commands::library::get_cover,
            commands::library::get_game_icon,
            commands::library::get_stats,
            commands::library::get_game_profile,
            commands::library::save_game_profile,
            commands::library::clear_game_profile,
            commands::library::pick_watched_folder,
            commands::launch::boost_and_launch,
            commands::launch::launch_game,
            commands::launch::stop_game,
            commands::launch::running_games,
            commands::launch::cancel_pending_launch,
            commands::optimizer::get_settings,
            commands::optimizer::save_settings,
            commands::optimizer::get_system_report,
            commands::optimizer::ensure_helper,
            commands::optimizer::scan_caches,
            commands::optimizer::clean_caches,
            commands::optimizer::get_cache_history,
            commands::optimizer::open_data_folder,
            commands::optimizer::quick_boost,
            commands::optimizer::revert_boost,
            commands::optimizer::get_power_plans,
            commands::optimizer::set_power_plan,
            commands::optimizer::list_background_apps,
            commands::optimizer::set_app_priority,
            commands::optimizer::list_history,
            commands::optimizer::undo_history,
            commands::optimizer::list_startup_apps,
            commands::optimizer::set_startup_app,
            commands::optimizer::sample_system,
            commands::optimizer::run_benchmark,
            commands::optimizer::list_benchmarks,
            commands::optimizer::delete_benchmark,
            commands::optimizer::add_fps_record,
            commands::optimizer::list_fps_records,
            commands::optimizer::delete_fps_record,
        ])
        .build(tauri::generate_context!())
        .expect("error while running Redline")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // Leaving the launcher must never leave the machine boosted.
                boost::pipeline::restore_pending(app, &app.state::<AppState>());
            }
        });
}
