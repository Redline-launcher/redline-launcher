//! Settings, system report, monitor sample, benchmarks, FPS records, and
//! opening the data folder.

use crate::db::benchmarks::{self, BenchRecord};
use crate::db::fps::{self, FpsRecord};
use crate::db::settings::{save_settings as persist_settings, Settings};
use crate::state::{data_dir, AppState};
use crate::win::gpu::{self, AdapterInfo};
use crate::win::monitor::SystemSample;
use crate::win::power;
use crate::win::sysstate::{self, HagsMode};
use crate::win::topology::{self, CpuSet};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

/// Everything the app shows about the machine.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct SystemReport {
    pub pcore_count: usize,
    pub logical_cpus: usize,
    pub is_hybrid: bool,
    pub adapters: Vec<AdapterInfo>,
    pub needs_gpu_binding: bool,
    pub hags: HagsMode,
    pub game_mode: bool,
    pub active_power_plan: Option<String>,
    pub steam_root: Option<String>,
    pub steam_running: bool,
}

/// Pure report builder for the hardware summary.
pub fn build_system_report(
    sets: &[CpuSet],
    adapters: &[AdapterInfo],
    hags: HagsMode,
    game_mode: bool,
    active_plan: Option<String>,
    steam_root: Option<String>,
    steam_running: bool,
) -> SystemReport {
    let logical_cpus = sets.len();
    let pcore_count = sets.iter().filter(|s| s.efficiency_class == 1).count();
    SystemReport {
        pcore_count,
        logical_cpus,
        is_hybrid: pcore_count > 0 && pcore_count < logical_cpus,
        adapters: adapters.to_vec(),
        needs_gpu_binding: gpu::needs_gpu_binding(adapters),
        hags,
        game_mode,
        active_power_plan: active_plan,
        steam_root,
        steam_running,
    }
}

fn gather_system_report() -> SystemReport {
    let sets = topology::cpu_sets();
    let adapters = gpu::enumerate_adapters();
    let active_plan = power::active_plan_guid()
        .ok()
        .map(|guid| match power::plan_friendly_name(&guid) {
            Some(name) => name,
            None => guid,
        });
    let steam_root = crate::library::steam::steam_root().map(|p| p.to_string_lossy().into_owned());
    let steam_running = crate::win::process::snapshot_processes()
        .iter()
        .any(|p| p.name.eq_ignore_ascii_case("steam.exe"));
    build_system_report(
        &sets,
        &adapters,
        sysstate::hags_mode(),
        sysstate::game_mode_enabled(),
        active_plan,
        steam_root,
        steam_running,
    )
}

fn lock_settings(state: &AppState) -> Settings {
    state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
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
    Ok(settings)
}

#[tauri::command]
pub fn get_system_report() -> SystemReport {
    gather_system_report()
}

/// One live CPU/RAM/GPU/disk/network sample for the monitor and overlay.
#[tauri::command]
pub async fn sample_system() -> Result<SystemSample, String> {
    tauri::async_runtime::spawn_blocking(crate::win::monitor::sample)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_benchmark(
    app: AppHandle,
    label: String,
) -> Result<BenchRecord, String> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let metrics = crate::bench::run();
        let at = crate::clock::now_unix();
        state
            .db
            .with_conn(|conn| benchmarks::add(conn, at, &label, &metrics))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn list_benchmarks(state: State<AppState>) -> Result<Vec<BenchRecord>, String> {
    state
        .db
        .with_conn(|conn| benchmarks::list(conn, 50))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_benchmark(state: State<AppState>, id: i64) -> Result<(), String> {
    state
        .db
        .with_conn(|conn| benchmarks::delete(conn, id))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_fps_record(
    state: State<AppState>,
    game_id: i64,
    min_fps: f64,
    max_fps: f64,
    avg_fps: f64,
    note: String,
) -> Result<FpsRecord, String> {
    if !(0.0..=1000.0).contains(&min_fps)
        || !(0.0..=1000.0).contains(&avg_fps)
        || !(0.0..=1000.0).contains(&max_fps)
        || !(min_fps <= avg_fps && avg_fps <= max_fps)
    {
        return Err("FPS values must satisfy 0 <= lowest <= average <= highest".into());
    }
    let at = crate::clock::now_unix();
    state
        .db
        .with_conn(|conn| fps::add(conn, game_id, at, min_fps, max_fps, avg_fps, &note))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_fps_records(
    state: State<AppState>,
    game_id: Option<i64>,
) -> Result<Vec<FpsRecord>, String> {
    state
        .db
        .with_conn(|conn| fps::list(conn, game_id))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_fps_record(state: State<AppState>, id: i64) -> Result<(), String> {
    state
        .db
        .with_conn(|conn| fps::delete(conn, id))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn uninstall_app() -> Result<(), String> {
    crate::uninstall::launch_uninstaller().map_err(|e| e.to_string())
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
            CpuSet { id: 0, efficiency_class: 1 },
            CpuSet { id: 1, efficiency_class: 1 },
            CpuSet { id: 2, efficiency_class: 0 },
            CpuSet { id: 3, efficiency_class: 0 },
        ];
        let gpus = [adapter("Intel UHD", 0), adapter("RTX 4070", 12 << 30)];
        let report = build_system_report(
            &hybrid,
            &gpus,
            HagsMode::Enabled,
            true,
            Some("High performance".into()),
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
        assert_eq!(report.steam_root.as_deref(), Some(r"C:\Steam"));
        assert!(!report.steam_running);
    }
}
