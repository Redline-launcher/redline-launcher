//! Optimizer commands: settings, system report, elevated helper, cache
//! scanner/cleaner, and opening the data folder.

use crate::cache::categories::CacheRoots;
use crate::cache::clean::{clean, CacheProgress, CacheResult};
use crate::cache::scan::{scan, CachePlan};
use crate::boost::pipeline::{apply_prelaunch, prelaunch_guard, restore_pending};
use crate::db::cache_runs::{list_cache_runs, CacheRun};
use crate::db::games::{get_game, Game};
use crate::db::history::{self, HistoryEntry};
use crate::db::settings::{save_settings as persist_settings, BoostSettings, Settings};
use crate::events::{CachePhase, CacheProgressEvent, EVT_CACHE_DONE, EVT_CACHE_PROGRESS};
use crate::helper::protocol::HelperOp;
use crate::helper::{call_helper, ensure_helper as start_helper};
use crate::state::{data_dir, AppState};
use crate::win::gpu::{self, AdapterInfo};
use crate::win::power;
use crate::win::process::{
    current_exe_name, get_priority, memory_bytes, set_priority, snapshot_processes,
    PRIORITY_BELOW_NORMAL, PRIORITY_HIGH, PRIORITY_NORMAL,
};
use serde::Deserialize;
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

// ---- Phase 2: Performance Center -----------------------------------------

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum QuickBoostMode {
    Safe,
    Performance,
}

/// What a quick boost applies: nothing game-specific, and the mode decides how
/// aggressive it is. Safe stays fully reversible (no standby purge, no
/// throttling); Performance adds both.
pub fn quick_boost_settings(base: &BoostSettings, mode: QuickBoostMode) -> BoostSettings {
    let mut s = base.clone();
    s.gpu_binding = false;
    s.cache_before_launch = false;
    s.process_priority = false;
    s.pcore_affinity = false;
    match mode {
        QuickBoostMode::Safe => {
            s.ram_trim = false;
            s.background_throttle = false;
        }
        QuickBoostMode::Performance => {
            s.ram_trim = true;
            s.background_throttle = true;
        }
    }
    s
}

/// Minimal game context for a quick boost. GPU binding and cache cleaning are
/// forced off in `quick_boost_settings`, so the empty paths are never used.
fn quick_boost_game() -> Game {
    Game {
        id: 0,
        name: "Quick Boost".into(),
        description: String::new(),
        exe_path: String::new(),
        args: String::new(),
        cover_path: None,
        install_dir: None,
        install_size: 0,
        source: "manual".into(),
        external_id: None,
        temp_dirs: Vec::new(),
        added_at: 0,
        last_played: None,
        playtime_seconds: 0,
        favorite: false,
    }
}

fn record_history(
    state: &AppState,
    kind: &str,
    summary: &str,
    undo: Option<serde_json::Value>,
) {
    let at = chrono::Utc::now().timestamp();
    let _ = state
        .db
        .with_conn(|conn| history::add(conn, at, kind, summary, undo.as_ref()));
}

/// Applies the boost profile without launching a game.
#[tauri::command]
pub async fn quick_boost(app: AppHandle, mode: QuickBoostMode) -> Result<(), String> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let _guard = state
            .boost_guard
            .try_lock()
            .map_err(|_| "another boost is already in progress".to_string())?;
        prelaunch_guard(&state.db)?;
        let settings = quick_boost_settings(&lock_settings(&state).boost, mode);
        if settings.power_plan || settings.ram_trim {
            start_helper(&handle, &state);
        }
        apply_prelaunch(&handle, &state, &quick_boost_game(), &settings)
            .map_err(|e| e.to_string())?;
        let label = if mode == QuickBoostMode::Safe {
            "safe"
        } else {
            "performance"
        };
        record_history(
            &state,
            "quick_boost",
            &format!("Quick Boost applied ({label})"),
            Some(serde_json::json!({})),
        );
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Restores the snapshot taken by the last boost (game boost or quick boost).
#[tauri::command]
pub fn revert_boost(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let _guard = state
        .boost_guard
        .try_lock()
        .map_err(|_| "another boost is already in progress".to_string())?;
    restore_pending(&app, &state);
    record_history(&state, "revert", "Restored the previous system settings", None);
    Ok(())
}

#[tauri::command]
pub fn get_power_plans() -> Vec<power::PowerPlan> {
    power::list_plans()
}

/// One live CPU/RAM/GPU/disk/network sample for the monitor and overlay.
/// Runs off the main thread: DXGI and disk enumeration must never block the UI.
#[tauri::command]
pub async fn sample_system() -> Result<crate::win::monitor::SystemSample, String> {
    tauri::async_runtime::spawn_blocking(crate::win::monitor::sample)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_power_plan(
    app: AppHandle,
    state: State<AppState>,
    guid: String,
) -> Result<(), String> {
    if !power::power_scheme_exists(&guid) {
        return Err("Unknown power plan".into());
    }
    let previous = power::active_plan_guid().ok();
    start_helper(&app, &state);
    let response = call_helper(&state, HelperOp::PowerSet, Some(guid.as_str()))
        .ok_or("Admin helper is not available")?;
    if !response.ok {
        return Err(response
            .error
            .unwrap_or_else(|| "Could not change the power plan".into()));
    }
    let name = power::plan_friendly_name(&guid).unwrap_or(guid);
    record_history(
        &state,
        "power_plan",
        &format!("Power plan set to {name}"),
        previous.map(|g| serde_json::json!({ "guid": g })),
    );
    Ok(())
}

#[derive(Serialize, Clone, Debug)]
pub struct BackgroundApp {
    pub pid: u32,
    pub name: String,
    pub exe_path: String,
    pub priority: Option<u32>,
    pub memory: u64,
}

/// Running processes, biggest memory first, capped so the list stays usable.
#[tauri::command]
pub fn list_background_apps() -> Vec<BackgroundApp> {
    let mut apps: Vec<BackgroundApp> = snapshot_processes()
        .into_iter()
        .map(|p| BackgroundApp {
            priority: get_priority(p.pid).ok(),
            memory: memory_bytes(p.pid),
            pid: p.pid,
            name: p.name,
            exe_path: p.exe_path,
        })
        .collect();
    apps.sort_by(|a, b| b.memory.cmp(&a.memory).then_with(|| a.name.cmp(&b.name)));
    apps.truncate(80);
    apps
}

#[tauri::command]
pub fn set_app_priority(
    state: State<AppState>,
    pid: u32,
    priority: String,
) -> Result<(), String> {
    let class = match priority.as_str() {
        "low" => PRIORITY_BELOW_NORMAL,
        "normal" => PRIORITY_NORMAL,
        "high" => PRIORITY_HIGH,
        other => return Err(format!("Unknown priority: {other}")),
    };
    let previous = get_priority(pid).ok();
    let exe = current_exe_name(pid).unwrap_or_default();
    set_priority(pid, class).map_err(|e| e.to_string())?;
    if let Some(prev) = previous {
        record_history(
            &state,
            "process_priority",
            &format!("{exe} priority changed"),
            Some(serde_json::json!({ "pid": pid, "priority": prev, "name": exe })),
        );
    }
    Ok(())
}

/// Runs the short system benchmark and stores it in the history.
#[tauri::command]
pub async fn run_benchmark(
    app: AppHandle,
    label: String,
) -> Result<crate::db::benchmarks::BenchRecord, String> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let metrics = crate::bench::run();
        let at = chrono::Utc::now().timestamp();
        state
            .db
            .with_conn(|conn| crate::db::benchmarks::add(conn, at, &label, &metrics))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn add_fps_record(
    state: State<AppState>,
    game_id: i64,
    min_fps: f64,
    max_fps: f64,
    avg_fps: f64,
    note: String,
) -> Result<crate::db::fps::FpsRecord, String> {
    if !(0.0..=1000.0).contains(&min_fps)
        || !(0.0..=1000.0).contains(&avg_fps)
        || !(0.0..=1000.0).contains(&max_fps)
        || !(min_fps <= avg_fps && avg_fps <= max_fps)
    {
        return Err("FPS values must satisfy 0 <= lowest <= average <= highest".into());
    }
    let at = chrono::Utc::now().timestamp();
    state
        .db
        .with_conn(|conn| crate::db::fps::add(conn, game_id, at, min_fps, max_fps, avg_fps, &note))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_fps_records(
    state: State<AppState>,
    game_id: Option<i64>,
) -> Result<Vec<crate::db::fps::FpsRecord>, String> {
    state
        .db
        .with_conn(|conn| crate::db::fps::list(conn, game_id))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_fps_record(state: State<AppState>, id: i64) -> Result<(), String> {
    state
        .db
        .with_conn(|conn| crate::db::fps::delete(conn, id))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_benchmarks(
    state: State<AppState>,
) -> Result<Vec<crate::db::benchmarks::BenchRecord>, String> {
    state
        .db
        .with_conn(|conn| crate::db::benchmarks::list(conn, 50))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_benchmark(state: State<AppState>, id: i64) -> Result<(), String> {
    state
        .db
        .with_conn(|conn| crate::db::benchmarks::delete(conn, id))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_startup_apps() -> Vec<crate::startup::StartupApp> {
    crate::startup::list_apps()
}

#[tauri::command]
pub fn set_startup_app(
    state: State<AppState>,
    name: String,
    enabled: bool,
) -> Result<(), String> {
    crate::startup::set_enabled(&name, enabled).map_err(|e| e.to_string())?;
    record_history(
        &state,
        "startup_app",
        &format!(
            "Startup app {name} {}",
            if enabled { "enabled" } else { "disabled" }
        ),
        Some(serde_json::json!({ "name": name, "enabled": !enabled })),
    );
    Ok(())
}

#[tauri::command]
pub fn list_history(state: State<AppState>) -> Result<Vec<HistoryEntry>, String> {
    state
        .db
        .with_conn(|conn| history::list(conn, 50))
        .map_err(|e| e.to_string())
}

fn undo_entry(app: &AppHandle, state: &AppState, entry: &HistoryEntry) -> Result<(), String> {
    let undo = entry.undo.as_ref().ok_or("This change cannot be undone")?;
    match entry.kind.as_str() {
        "quick_boost" => {
            let _guard = state
                .boost_guard
                .try_lock()
                .map_err(|_| "another boost is already in progress".to_string())?;
            restore_pending(app, state);
            Ok(())
        }
        "power_plan" => {
            let guid = undo
                .get("guid")
                .and_then(|v| v.as_str())
                .ok_or("Missing power plan in history")?;
            start_helper(app, state);
            let response = call_helper(state, HelperOp::PowerSet, Some(guid))
                .ok_or("Admin helper is not available")?;
            if !response.ok {
                return Err(response
                    .error
                    .unwrap_or_else(|| "Could not change the power plan".into()));
            }
            Ok(())
        }
        "startup_app" => {
            let name = undo
                .get("name")
                .and_then(|v| v.as_str())
                .ok_or("Missing startup app in history")?;
            let enabled = undo
                .get("enabled")
                .and_then(|v| v.as_bool())
                .ok_or("Missing startup app state in history")?;
            crate::startup::set_enabled(name, enabled).map_err(|e| e.to_string())
        }
        "process_priority" => {
            let pid = undo
                .get("pid")
                .and_then(|v| v.as_u64())
                .ok_or("Missing process in history")? as u32;
            let priority = undo
                .get("priority")
                .and_then(|v| v.as_u64())
                .ok_or("Missing priority in history")? as u32;
            let name = undo.get("name").and_then(|v| v.as_str()).unwrap_or_default();
            if current_exe_name(pid).as_deref() != Some(name) {
                return Err("That process is no longer running".into());
            }
            set_priority(pid, priority).map_err(|e| e.to_string())
        }
        other => Err(format!("Cannot undo a {other} change")),
    }
}

#[tauri::command]
pub fn undo_history(
    app: AppHandle,
    state: State<AppState>,
    id: i64,
) -> Result<(), String> {
    let entry = state
        .db
        .with_conn(|conn| history::get(conn, id))
        .map_err(|e| e.to_string())?
        .ok_or("History entry not found")?;
    undo_entry(&app, &state, &entry)?;
    state
        .db
        .with_conn(|conn| history::remove(conn, id))
        .map_err(|e| e.to_string())?;
    Ok(())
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
    fn quick_boost_modes_are_progressive_and_never_game_specific() {
        let base = BoostSettings::default();
        let safe = quick_boost_settings(&base, QuickBoostMode::Safe);
        let performance = quick_boost_settings(&base, QuickBoostMode::Performance);

        assert!(safe.power_plan && safe.game_mode);
        assert!(!safe.ram_trim && !safe.background_throttle);
        assert!(performance.ram_trim && performance.background_throttle);
        assert!(performance.power_plan && performance.game_mode);

        for s in [&safe, &performance] {
            assert!(!s.gpu_binding);
            assert!(!s.cache_before_launch);
            assert!(!s.process_priority);
            assert!(!s.pcore_affinity);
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
