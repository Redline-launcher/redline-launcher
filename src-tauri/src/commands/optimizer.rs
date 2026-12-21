//! Optimizer commands: settings, system report, elevated helper, cache
//! scanner/cleaner, and opening the data folder.

use crate::cache::categories::CacheRoots;
use crate::cache::clean::{clean, CacheProgress, CacheResult};
use crate::cache::scan::{scan, CachePlan};
use crate::db::cache_runs::{list_cache_runs, CacheRun};
use crate::db::games::get_game;
use crate::db::settings::{save_settings as persist_settings, Settings};
use crate::events::{CachePhase, CacheProgressEvent, EVT_CACHE_DONE, EVT_CACHE_PROGRESS};
use crate::helper::protocol::HelperOp;
use crate::helper::{call_helper, ensure_helper as start_helper};
use crate::state::{data_dir, AppState};
use crate::win::gpu::{self, AdapterInfo};
use crate::win::power;
use crate::win::process::snapshot_processes;
use crate::win::sysstate::{self, HagsMode};
use crate::win::topology::{self, CpuSet};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, State};

/// Everything the Optimizer page shows about the machine.
#[derive(Clone, Debug, Serialize)]
pub struct SystemReport {
    pub pcore_count: usize,
    pub logical_cpus: usize,
    pub is_hybrid: bool,
    pub adapters: Vec<AdapterInfo>,
    pub needs_gpu_binding: bool,
    pub hags: HagsMode,
    pub game_mode: bool,
    pub active_power_plan: Option<String>,
    pub helper_connected: bool,
    pub steam_root: Option<String>,
    pub steam_running: bool,
}

/// Pure report builder: `efficiency_class == 1` marks a P-core, the layout is
/// hybrid when some (but not all) logical CPUs are P-cores, and discrete GPU
/// binding is relevant only with two or more hardware adapters.
pub fn build_system_report(
    sets: &[CpuSet],
    adapters: &[AdapterInfo],
    hags: HagsMode,
    game_mode: bool,
    active_plan: Option<String>,
    helper_connected: bool,
    steam_root: Option<String>,
    steam_running: bool,
) -> SystemReport {
    let logical_cpus = sets.len();
    let pcore_count = sets.iter().filter(|s| s.efficiency_class == 1).count();
    let is_hybrid = pcore_count > 0 && pcore_count < logical_cpus;
    SystemReport {
        pcore_count,
        logical_cpus,
        is_hybrid,
        adapters: adapters.to_vec(),
        needs_gpu_binding: gpu::needs_gpu_binding(adapters),
        hags,
        game_mode,
        active_power_plan: active_plan,
        helper_connected,
        steam_root,
        steam_running,
    }
}

fn steam_running_now() -> bool {
    snapshot_processes()
        .iter()
        .any(|p| p.name.eq_ignore_ascii_case("steam.exe"))
}

fn lock_settings(state: &AppState) -> Settings {
    state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

fn gather_system_report(state: &AppState) -> SystemReport {
    let sets = topology::cpu_sets();
    let adapters = gpu::enumerate_adapters();
    let hags = sysstate::hags_mode();
    let game_mode = sysstate::game_mode_enabled();
    let active_plan =
        power::active_plan_guid()
            .ok()
            .map(|guid| match power::plan_friendly_name(&guid) {
                Some(name) => name,
                None => guid,
            });
    let helper_connected = call_helper(state, HelperOp::Ping, None)
        .map(|r| r.ok)
        .unwrap_or(false);
    let steam_root =
        crate::library::steam::steam_root().map(|p| p.to_string_lossy().into_owned());
    let steam_running = steam_running_now();
    build_system_report(
        &sets,
        &adapters,
        hags,
        game_mode,
        active_plan,
        helper_connected,
        steam_root,
        steam_running,
    )
}

/// Cache roots for the current environment, scoped to `game_id` when given
/// (Steam appid for the Steam downloading cache and the game's temp dirs).
fn cache_roots_for(state: &AppState, game_id: Option<i64>) -> CacheRoots {
    let steam_root = crate::library::steam::steam_root();
    let steam_running = steam_running_now();
    let mut steam_appid = None;
    let mut game_temp_dirs: Vec<PathBuf> = Vec::new();
    if let Some(id) = game_id {
        if let Ok(game) = state.db.with_conn(|conn| get_game(conn, id)) {
            if game.source == "steam" {
                steam_appid = game.external_id.clone();
            }
            let game_dir = game
                .install_dir
                .clone()
                .map(PathBuf::from)
                .or_else(|| Path::new(&game.exe_path).parent().map(Path::to_path_buf))
                .unwrap_or_default();
            game_temp_dirs = game
                .temp_dirs
                .iter()
                .map(|d| PathBuf::from(crate::cache::safety::expand_env_vars(d)))
                .filter(|dir| {
                    // Defensive re-check for rows stored before validation existed.
                    match crate::cache::safety::validate_game_temp_dir(dir, &game_dir) {
                        Ok(()) => true,
                        Err(e) => {
                            eprintln!("[cache] skipping temp folder: {e}");
                            false
                        }
                    }
                })
                .collect();
        }
    }
    crate::cache::env_roots(steam_root, steam_running, steam_appid, game_temp_dirs)
}

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Settings {
    lock_settings(&state)
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<AppState>,
    settings: Settings,
) -> Result<Settings, String> {
    let previous = lock_settings(&state);
    let startup_changed = settings.startup_with_windows != previous.startup_with_windows;

    // Apply the registry change first so a failure leaves nothing persisted.
    if startup_changed {
        crate::startup::apply(settings.startup_with_windows).map_err(|e| e.to_string())?;
    }
    if let Err(e) = state
        .db
        .with_conn(|conn| persist_settings(conn, &settings))
    {
        if startup_changed {
            let _ = crate::startup::apply(previous.startup_with_windows);
        }
        return Err(e.to_string());
    }
    *state.settings.lock().unwrap_or_else(|e| e.into_inner()) = settings.clone();

    if settings.watched_folders != previous.watched_folders {
        crate::library::watcher::sync(&app, &state);
    }
    if settings.tray_quick_launch != previous.tray_quick_launch {
        crate::tray::rebuild_tray(&app);
    }
    Ok(settings)
}

#[tauri::command]
pub fn get_system_report(state: State<AppState>) -> SystemReport {
    gather_system_report(&state)
}

#[tauri::command]
pub fn ensure_helper(app: AppHandle, state: State<AppState>) -> bool {
    start_helper(&app, &state)
}

#[tauri::command]
pub fn scan_caches(state: State<AppState>, game_id: Option<i64>) -> Result<CachePlan, String> {
    let roots = cache_roots_for(&state, game_id);
    let toggles = lock_settings(&state).boost.cache;
    let plan = scan(&roots, &toggles);
    *state.cache_plan.lock().unwrap_or_else(|e| e.into_inner()) = Some(plan.clone());
    Ok(plan)
}

#[tauri::command]
pub async fn clean_caches(
    app: AppHandle,
    state: State<'_, AppState>,
    plan_id: String,
    categories: Vec<crate::cache::CacheCategory>,
    game_id: Option<i64>,
) -> Result<CacheResult, String> {
    let plan = {
        let guard = state.cache_plan.lock().unwrap_or_else(|e| e.into_inner());
        match guard.as_ref() {
            Some(plan) if plan.id == plan_id => plan.clone(),
            _ => return Err("cache plan expired — scan again".into()),
        }
    };
    // Roots are re-resolved now so the cleaner validates every path against
    // the live environment, never against a plan from an earlier session.
    let roots = cache_roots_for(&state, game_id);
    *state.cache_plan.lock().unwrap_or_else(|e| e.into_inner()) = None;

    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let started_at = chrono::Utc::now().timestamp();
        let mut progress = |p: CacheProgress| {
            let _ = handle.emit(
                EVT_CACHE_PROGRESS,
                CacheProgressEvent {
                    category: p.category,
                    files_done: p.files_done,
                    files_total: p.files_total,
                    bytes_done: p.bytes_done,
                    phase: CachePhase::Clean,
                },
            );
        };
        let result = clean(&plan, &roots, &categories, started_at, &mut progress, &state.db);
        let _ = handle.emit(EVT_CACHE_DONE, &result);
        result
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_cache_history(state: State<AppState>) -> Result<Vec<CacheRun>, String> {
    state
        .db
        .with_conn(|conn| list_cache_runs(conn, 20))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_data_folder(_state: State<AppState>) -> Result<(), String> {
    std::process::Command::new("explorer")
        .arg(data_dir())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::gpu::AdapterInfo;
    use crate::win::sysstate::HagsMode;
    use crate::win::topology::CpuSet;

    fn adapter(name: &str, vram: u64) -> AdapterInfo {
        AdapterInfo {
            name: name.into(),
            dedicated_vram: vram,
            is_software: false,
        }
    }

    #[test]
    fn build_system_report_reports_pcores_hybrid_and_gpu_binding() {
        let hybrid = [
            CpuSet {
                id: 0,
                efficiency_class: 1,
            },
            CpuSet {
                id: 1,
                efficiency_class: 1,
            },
            CpuSet {
                id: 2,
                efficiency_class: 0,
            },
            CpuSet {
                id: 3,
                efficiency_class: 0,
            },
        ];
        let gpus = [adapter("Intel UHD", 0), adapter("RTX 4070", 12 << 30)];
        let report = build_system_report(
            &hybrid,
            &gpus,
            HagsMode::Enabled,
            true,
            Some("High performance".into()),
            true,
            Some(r"C:\Steam".into()),
            false,
        );
        assert_eq!(report.pcore_count, 2);
        assert_eq!(report.logical_cpus, 4);
        assert!(report.is_hybrid);
        assert_eq!(report.adapters.len(), 2);
        assert!(report.needs_gpu_binding);
        assert_eq!(report.hags, HagsMode::Enabled);
        assert!(report.game_mode);
        assert_eq!(report.active_power_plan.as_deref(), Some("High performance"));
        assert!(report.helper_connected);
        assert_eq!(report.steam_root.as_deref(), Some(r"C:\Steam"));
        assert!(!report.steam_running);

        let uniform = [
            CpuSet {
                id: 0,
                efficiency_class: 1,
            },
            CpuSet {
                id: 1,
                efficiency_class: 1,
            },
            CpuSet {
                id: 2,
                efficiency_class: 1,
            },
            CpuSet {
                id: 3,
                efficiency_class: 1,
            },
        ];
        let one_gpu = [adapter("RTX 4070", 12 << 30)];
        let report = build_system_report(
            &uniform,
            &one_gpu,
            HagsMode::Disabled,
            false,
            None,
            false,
            None,
            true,
        );
        assert_eq!(report.pcore_count, 4);
        assert_eq!(report.logical_cpus, 4);
        assert!(!report.is_hybrid);
        assert!(!report.needs_gpu_binding);
        assert!(!report.helper_connected);
        assert!(report.steam_running);

        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["hags"], "disabled");
        assert_eq!(json["pcore_count"], 4);
        assert_eq!(json["logical_cpus"], 4);
        assert_eq!(json["is_hybrid"], false);
        assert_eq!(json["needs_gpu_binding"], false);
        assert!(json["active_power_plan"].is_null());
        assert_eq!(json["adapters"][0]["name"], "RTX 4070");
    }
}
