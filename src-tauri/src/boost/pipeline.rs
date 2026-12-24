//! Boost pipeline: the ordered pre-launch (steps 1-8) and post-launch (step 9)
//! steps from the design spec §7.4. Every Win32/helper side effect lives in a
//! small `step_*` function below so the ordering reads as the spec list.

use crate::boost::restore::{apply_restore, recover_with, RestoreEnv, RestoreReport};
use crate::boost::snapshot::{clear_active, load_active, save_active, BoostSnapshot, ThrottleRecord};
use crate::boost::throttle::throttle_targets;
use crate::cache::categories::CacheCategory;
use crate::cache::clean::CacheProgress;
use crate::cache::env_roots;
use crate::db::games::Game;
use crate::db::settings::{BoostSettings, PowerTarget};
use crate::db::Db;
use crate::events::{
    CachePhase, CacheProgressEvent, EVT_BOOST_STEP, EVT_CACHE_DONE, EVT_CACHE_PROGRESS,
};
use crate::helper::call_helper;
use crate::helper::protocol::HelperOp;
use crate::state::AppState;
use crate::win::process::{self, PRIORITY_HIGH, PRIORITY_IDLE};
use crate::win::sysstate::HagsMode;
use crate::win::{gpu, power, sysstate, topology};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BoostStep {
    Snapshot,
    PowerPlan,
    RamTrim,
    GameMode,
    Hags,
    GpuBinding,
    BackgroundThrottle,
    CacheClean,
    ProcessTune,
    Restore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pending,
    Running,
    Ok,
    Warning,
    Failed,
    Skipped,
}

#[derive(Clone, Debug, Serialize)]
pub struct BoostStepEvent {
    pub game_id: i64,
    pub step: BoostStep,
    pub status: StepStatus,
    pub detail: String,
}

pub fn emit_step(
    app: &AppHandle,
    game_id: i64,
    step: BoostStep,
    status: StepStatus,
    detail: impl Into<String>,
) {
    let _ = app.emit(
        EVT_BOOST_STEP,
        BoostStepEvent {
            game_id,
            step,
            status,
            detail: detail.into(),
        },
    );
}

/// Live restore environment backed by the real process list, the Win32
/// priority API and the elevated helper.
pub struct LiveRestoreEnv<'a> {
    pub state: &'a AppState,
}

impl RestoreEnv for LiveRestoreEnv<'_> {
    fn current_exe_name(&self, pid: u32) -> Option<String> {
        process::snapshot_processes()
            .into_iter()
            .find(|p| p.pid == pid)
            .map(|p| p.name)
    }

    fn restore_priority(&self, pid: u32, class: u32) -> bool {
        process::set_priority(pid, class).is_ok()
    }

    fn set_power_plan(&self, guid: &str) -> bool {
        call_helper(self.state, HelperOp::PowerSet, Some(guid))
            .map(|r| r.ok)
            .unwrap_or(false)
    }
}

fn emit_restore_report(app: &AppHandle, game_id: i64, report: &RestoreReport) {
    let mut detail = format!(
        "Restored {} throttled process(es) ({} skipped)",
        report.throttles_restored, report.throttles_skipped
    );
    let status = match report.power_plan_restored {
        Some(true) => {
            detail.push_str("; power plan restored");
            StepStatus::Ok
        }
        Some(false) => {
            detail.push_str("; power plan could not be restored (admin helper unavailable)");
            StepStatus::Warning
        }
        None => StepStatus::Ok,
    };
    emit_step(app, game_id, BoostStep::Restore, status, detail);
}

/// Restores the active snapshot (if any) and clears it. Called when a boosted
/// game exits, when the launcher exits, and when "Quit" is chosen from the tray.
pub fn restore_pending(app: &AppHandle, state: &AppState) {
    let snapshot = match state.db.with_conn(load_active) {
        Ok(Some(snapshot)) => snapshot,
        Ok(None) => return,
        Err(e) => {
            eprintln!("[boost] could not read the boost snapshot: {e:#}");
            return;
        }
    };
    let report = apply_restore(&snapshot, &LiveRestoreEnv { state });
    if let Err(e) = state.db.with_conn(clear_active) {
        eprintln!("[boost] could not clear the boost snapshot: {e:#}");
    }
    // A failed helper restore is surfaced as a Warning step (the UI toasts it).
    emit_restore_report(app, snapshot.game_id, &report);
}

/// Startup recovery: if `boost.active` survived a hard kill, restore from the
/// snapshot and clear it. Emits a `Restore` step only when a snapshot existed.
pub fn recover_on_startup(app: &AppHandle, state: &AppState) {
    let game_id = match state.db.with_conn(load_active) {
        Ok(Some(snapshot)) => snapshot.game_id,
        Ok(None) => return,
        Err(e) => {
            eprintln!("[boost] could not read the boost snapshot: {e:#}");
            return;
        }
    };
    match recover_with(&state.db, &LiveRestoreEnv { state }) {
        Ok(Some(report)) => emit_restore_report(app, game_id, &report),
        Ok(None) => {}
        Err(e) => {
            eprintln!("[boost] startup recovery failed: {e:#}");
            emit_step(
                app,
                game_id,
                BoostStep::Restore,
                StepStatus::Failed,
                format!("Startup restore failed: {e:#}"),
            );
        }
    }
}

/// Pure DB check: refuses a new boost while another one is still active.
pub fn prelaunch_guard(db: &Db) -> Result<(), String> {
    let active = db
        .with_conn(load_active)
        .map_err(|e| e.to_string())?;
    if let Some(snapshot) = active {
        if snapshot.game_id == 0 {
            return Err("a Quick Boost is active - revert it first".into());
        }
        return Err(format!(
            "game {} is already running with a boost active — stop it first",
            snapshot.game_id
        ));
    }
    Ok(())
}

/// Chooses the power plan GUID for the requested target. Ultimate falls back
/// to High Performance when the Ultimate scheme is not installed.
pub fn pick_power_guid(target: PowerTarget, ultimate_available: bool) -> &'static str {
    match target {
        PowerTarget::High => power::PLAN_HIGH_PERFORMANCE,
        PowerTarget::Ultimate if ultimate_available => power::PLAN_ULTIMATE_PERFORMANCE,
        PowerTarget::Ultimate => power::PLAN_HIGH_PERFORMANCE,
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

fn save_snapshot(state: &AppState, snapshot: &BoostSnapshot) -> anyhow::Result<()> {
    state.db.with_conn(|conn| save_active(conn, snapshot))
}

// ---- Step 8 helpers -------------------------------------------------------

fn emit_cache_progress(
    app: &AppHandle,
    category: CacheCategory,
    files_done: usize,
    files_total: usize,
    bytes_done: u64,
    phase: CachePhase,
) {
    let _ = app.emit(
        EVT_CACHE_PROGRESS,
        CacheProgressEvent {
            category,
            files_done,
            files_total,
            bytes_done,
            phase,
        },
    );
}

// ---- Step bodies (each handles its own errors and emits its own events) ----

fn step_snapshot(
    app: &AppHandle,
    state: &AppState,
    game: &Game,
    settings: &BoostSettings,
) -> anyhow::Result<BoostSnapshot> {
    let game_id = game.id;
    emit_step(
        app,
        game_id,
        BoostStep::Snapshot,
        StepStatus::Running,
        "Capturing the current power plan and background processes",
    );
    let previous_power_guid = power::active_plan_guid().ok();
    let procs = process::snapshot_processes();
    // The helper runs as `redline.exe` from an elevated process, so it is
    // never in the throttle lists; `helper_pid` stays None.
    let targets = throttle_targets(&procs, settings, &game.exe_path, std::process::id(), None);
    let mut throttled: Vec<ThrottleRecord> = Vec::new();
    for p in &targets {
        if let Ok(previous) = process::get_priority(p.pid) {
            throttled.push(ThrottleRecord {
                pid: p.pid,
                name: p.name.to_ascii_lowercase(),
                previous,
            });
        }
    }
    let snapshot = BoostSnapshot {
        game_id,
        started_at: crate::clock::now_unix(),
        previous_power_guid: previous_power_guid.clone(),
        game_mode_changed: false,
        throttled,
        gpu_pref_written: false,
    };
    // Persist before the first machine-wide change so a crash is recoverable.
    save_snapshot(state, &snapshot)?;
    emit_step(
        app,
        game_id,
        BoostStep::Snapshot,
        StepStatus::Ok,
        format!(
            "{} background target(s); previous power plan {}",
            snapshot.throttled.len(),
            previous_power_guid.as_deref().unwrap_or("unknown")
        ),
    );
    Ok(snapshot)
}

fn step_power_plan(app: &AppHandle, state: &AppState, game_id: i64, settings: &BoostSettings) {
    if !settings.power_plan {
        emit_step(app, game_id, BoostStep::PowerPlan, StepStatus::Skipped, "disabled in settings");
        return;
    }
    emit_step(
        app,
        game_id,
        BoostStep::PowerPlan,
        StepStatus::Running,
        "Switching to the performance power plan",
    );
    let ultimate_available = power::power_scheme_exists(power::PLAN_ULTIMATE_PERFORMANCE);
    let guid = pick_power_guid(settings.power_target, ultimate_available);
    let name = if guid == power::PLAN_ULTIMATE_PERFORMANCE {
        "Ultimate Performance"
    } else {
        "High Performance"
    };
    match call_helper(state, HelperOp::PowerSet, Some(guid)) {
        Some(resp) if resp.ok => emit_step(
            app,
            game_id,
            BoostStep::PowerPlan,
            StepStatus::Ok,
            format!("Active plan: {name}"),
        ),
        Some(resp) => emit_step(
            app,
            game_id,
            BoostStep::PowerPlan,
            StepStatus::Failed,
            format!(
                "Power plan change failed: {}",
                resp.error.unwrap_or_else(|| "unknown error".into())
            ),
        ),
        None => emit_step(
            app,
            game_id,
            BoostStep::PowerPlan,
            StepStatus::Failed,
            "Admin helper unavailable — power plan unchanged",
        ),
    }
}

fn step_ram_trim(app: &AppHandle, state: &AppState, game_id: i64, settings: &BoostSettings) {
    if !settings.ram_trim {
        emit_step(app, game_id, BoostStep::RamTrim, StepStatus::Skipped, "disabled in settings");
        return;
    }
    emit_step(
        app,
        game_id,
        BoostStep::RamTrim,
        StepStatus::Running,
        "Trimming the standby memory list",
    );
    match call_helper(state, HelperOp::MemoryPurge, None) {
        Some(resp) if resp.ok => {
            let pages = resp.value.as_ref().and_then(|v| v.as_u64()).unwrap_or(0);
            let mb = pages as f64 * 4096.0 / (1024.0 * 1024.0);
            emit_step(
                app,
                game_id,
                BoostStep::RamTrim,
                StepStatus::Ok,
                format!("Freed {pages} pages (~{mb:.0} MB) of standby memory"),
            );
        }
        Some(resp) => emit_step(
            app,
            game_id,
            BoostStep::RamTrim,
            StepStatus::Warning,
            format!(
                "RAM trim failed: {}",
                resp.error.unwrap_or_else(|| "unknown error".into())
            ),
        ),
        None => emit_step(
            app,
            game_id,
            BoostStep::RamTrim,
            StepStatus::Warning,
            "Admin helper unavailable — standby memory left alone",
        ),
    }
}

fn step_game_mode(
    app: &AppHandle,
    state: &AppState,
    game_id: i64,
    settings: &BoostSettings,
    snapshot: &mut BoostSnapshot,
) {
    if !settings.game_mode {
        emit_step(app, game_id, BoostStep::GameMode, StepStatus::Skipped, "disabled in settings");
        return;
    }
    emit_step(app, game_id, BoostStep::GameMode, StepStatus::Running, "Checking Windows Game Mode");
    match sysstate::ensure_game_mode() {
        Ok(true) => {
            snapshot.game_mode_changed = true;
            if let Err(e) = save_snapshot(state, snapshot) {
                eprintln!("[boost] could not persist the snapshot: {e:#}");
            }
            emit_step(app, game_id, BoostStep::GameMode, StepStatus::Ok, "Game Mode turned on");
        }
        Ok(false) => emit_step(app, game_id, BoostStep::GameMode, StepStatus::Ok, "Game Mode already on"),
        Err(e) => emit_step(
            app,
            game_id,
            BoostStep::GameMode,
            StepStatus::Warning,
            format!("Could not enable Game Mode: {e}"),
        ),
    }
}

fn step_hags(app: &AppHandle, game_id: i64) {
    emit_step(
        app,
        game_id,
        BoostStep::Hags,
        StepStatus::Running,
        "Checking hardware-accelerated GPU scheduling",
    );
    match sysstate::hags_mode() {
        HagsMode::Enabled => emit_step(app, game_id, BoostStep::Hags, StepStatus::Ok, "HAGS is enabled"),
        HagsMode::Disabled => emit_step(
            app,
            game_id,
            BoostStep::Hags,
            StepStatus::Warning,
            "HAGS is disabled — turn it on in Windows Settings > System > Display > Graphics",
        ),
        HagsMode::Unknown => emit_step(
            app,
            game_id,
            BoostStep::Hags,
            StepStatus::Warning,
            "HAGS state is unknown",
        ),
    }
}

fn step_gpu_binding(
    app: &AppHandle,
    state: &AppState,
    game_id: i64,
    game: &Game,
    settings: &BoostSettings,
    snapshot: &mut BoostSnapshot,
) {
    if !settings.gpu_binding {
        emit_step(app, game_id, BoostStep::GpuBinding, StepStatus::Skipped, "disabled in settings");
        return;
    }
    emit_step(app, game_id, BoostStep::GpuBinding, StepStatus::Running, "Checking GPU adapters");
    let adapters = gpu::enumerate_adapters_cached();
    if !gpu::needs_gpu_binding(&adapters) {
        emit_step(
            app,
            game_id,
            BoostStep::GpuBinding,
            StepStatus::Skipped,
            "Single GPU detected — no binding needed",
        );
        return;
    }
    match gpu::set_gpu_preference(&game.exe_path) {
        Ok(()) => {
            snapshot.gpu_pref_written = true;
            if let Err(e) = save_snapshot(state, snapshot) {
                eprintln!("[boost] could not persist the snapshot: {e:#}");
            }
            emit_step(
                app,
                game_id,
                BoostStep::GpuBinding,
                StepStatus::Ok,
                format!("High-performance GPU requested for {}", game.exe_path),
            );
        }
        Err(e) => emit_step(
            app,
            game_id,
            BoostStep::GpuBinding,
            StepStatus::Failed,
            format!("GPU preference could not be written: {e}"),
        ),
    }
}

fn step_background_throttle(
    app: &AppHandle,
    state: &AppState,
    game_id: i64,
    settings: &BoostSettings,
    snapshot: &mut BoostSnapshot,
) {
    if !settings.background_throttle {
        emit_step(
            app,
            game_id,
            BoostStep::BackgroundThrottle,
            StepStatus::Skipped,
            "disabled in settings",
        );
        return;
    }
    if snapshot.throttled.is_empty() {
        emit_step(
            app,
            game_id,
            BoostStep::BackgroundThrottle,
            StepStatus::Ok,
            "No background throttle targets are running",
        );
        return;
    }
    emit_step(
        app,
        game_id,
        BoostStep::BackgroundThrottle,
        StepStatus::Running,
        format!(
            "Lowering {} background process(es) to Idle priority",
            snapshot.throttled.len()
        ),
    );
    let mut applied: Vec<ThrottleRecord> = Vec::new();
    for record in &snapshot.throttled {
        if process::set_priority(record.pid, PRIORITY_IDLE).is_ok() {
            applied.push(record.clone());
        }
    }
    let exited = snapshot.throttled.len() - applied.len();
    snapshot.throttled = applied;
    if let Err(e) = save_snapshot(state, snapshot) {
        eprintln!("[boost] could not persist the snapshot: {e:#}");
    }
    let lowered = snapshot.throttled.len();
    let (status, detail) = if lowered == 0 {
        (
            StepStatus::Warning,
            format!("No background processes could be lowered ({exited} exited first)"),
        )
    } else if exited == 0 {
        (
            StepStatus::Ok,
            format!("{lowered} background process(es) lowered to Idle priority"),
        )
    } else {
        (
            StepStatus::Ok,
            format!("{lowered} background process(es) lowered to Idle priority ({exited} exited first)"),
        )
    };
    emit_step(app, game_id, BoostStep::BackgroundThrottle, status, detail);
}

fn step_cache_clean(
    app: &AppHandle,
    state: &AppState,
    game_id: i64,
    game: &Game,
    settings: &BoostSettings,
) {
    if !settings.cache_before_launch {
        emit_step(app, game_id, BoostStep::CacheClean, StepStatus::Skipped, "disabled in settings");
        return;
    }
    emit_step(
        app,
        game_id,
        BoostStep::CacheClean,
        StepStatus::Running,
        "Scanning caches before launch",
    );

    let procs = process::snapshot_processes();
    let steam_running = procs.iter().any(|p| p.name.eq_ignore_ascii_case("steam.exe"));
    let steam_root = crate::library::steam::steam_root();
    let steam_appid = if game.source == "steam" {
        game.external_id.clone()
    } else {
        None
    };
    let game_temp_dirs: Vec<PathBuf> = game.temp_dirs.iter().map(PathBuf::from).collect();
    let ctx = env_roots(steam_root, steam_running, steam_appid, game_temp_dirs);
    let toggles = &settings.cache;

    for cat in CacheCategory::ALL {
        if toggles.enabled_for(cat) {
            emit_cache_progress(app, cat, 0, 0, 0, CachePhase::Scan);
        }
    }
    let plan = crate::cache::scan::scan(&ctx, toggles);

    let selected: Vec<CacheCategory> = CacheCategory::ALL
        .into_iter()
        .filter(|c| toggles.enabled_for(*c))
        .collect();
    let mut progress = |p: CacheProgress| {
        emit_cache_progress(app, p.category, p.files_done, p.files_total, p.bytes_done, CachePhase::Clean);
    };
    let started_at = crate::clock::now_unix();
    let result = crate::cache::clean::clean_cancel(
        &plan,
        &ctx,
        &selected,
        started_at,
        &mut progress,
        &state.db,
        &|| state.launch_cancel.load(std::sync::atomic::Ordering::SeqCst),
    );
    let _ = app.emit(EVT_CACHE_DONE, &result);

    let mut detail = format!(
        "Freed {} from {} file(s)",
        format_bytes(result.bytes_freed),
        result.files_deleted
    );
    if result.files_skipped > 0 {
        detail.push_str(&format!(" ({} skipped)", result.files_skipped));
    }
    emit_step(app, game_id, BoostStep::CacheClean, StepStatus::Ok, detail);
}

// ---- Pipeline entry points -------------------------------------------------

/// Runs the pre-launch steps 1-8 in order. Fails only when the boost cannot
/// start at all (another boost is active, or the snapshot cannot be saved).
pub fn apply_prelaunch(
    app: &AppHandle,
    state: &AppState,
    game: &Game,
    settings: &BoostSettings,
) -> anyhow::Result<BoostSnapshot> {
    prelaunch_guard(&state.db).map_err(|e| anyhow::anyhow!(e))?;
    let game_id = game.id;

    // 1. Snapshot (always on), persisted before the first change.
    let mut snapshot = step_snapshot(app, state, game, settings)?;
    // 2. Power plan via helper.
    step_power_plan(app, state, game_id, settings);
    // 3. RAM trim runs after the game is spawned (see apply_postlaunch):
    //    purging the standby list can take seconds and must never delay the
    //    game from opening.
    // 4. Game Mode (HKCU, unelevated).
    step_game_mode(app, state, game_id, settings, &mut snapshot);
    // 5. HAGS check (read-only).
    step_hags(app, game_id);
    // 6. GPU binding (HKCU, unelevated).
    step_gpu_binding(app, state, game_id, game, settings, &mut snapshot);
    // 7. Background throttle (point-in-time).
    step_background_throttle(app, state, game_id, settings, &mut snapshot);
    // 8. Cache cleaning can walk ~1000 files; it runs after the game is
    //    spawned (see apply_postlaunch) so it never delays the launch.

    Ok(snapshot)
}

/// Runs the post-launch step 9 (process tune: priority and P-core affinity)
/// for the freshly spawned game process.
pub fn apply_postlaunch(
    app: &AppHandle,
    state: &AppState,
    game: &Game,
    pid: u32,
    settings: &BoostSettings,
) {
    let game_id = game.id;
    // The game is now running and visible: do the slow standby-list purge and
    // the cache clean here so neither delays the game from opening.
    step_ram_trim(app, state, game_id, settings);
    step_cache_clean(app, state, game_id, game, settings);
    if !settings.process_priority && !settings.pcore_affinity {
        emit_step(app, game_id, BoostStep::ProcessTune, StepStatus::Skipped, "disabled in settings");
        return;
    }
    emit_step(
        app,
        game_id,
        BoostStep::ProcessTune,
        StepStatus::Running,
        format!("Tuning {} (pid {pid})", game.name),
    );

    let mut details: Vec<String> = Vec::new();
    let mut failures: Vec<String> = Vec::new();
    let mut attempted = 0usize;

    // 9a. High priority.
    if settings.process_priority {
        attempted += 1;
        match process::set_priority(pid, PRIORITY_HIGH) {
            Ok(()) => details.push("High priority".to_string()),
            Err(e) => failures.push(format!("priority: {e}")),
        }
    }
    // 9b. P-core affinity.
    if settings.pcore_affinity {
        attempted += 1;
        match topology::apply_pcore_affinity(pid) {
            Ok(result) if result.applied => details.push(format!("P-cores: {}", result.detail)),
            Ok(result) => details.push(format!("P-cores untouched ({})", result.detail)),
            Err(e) => failures.push(format!("P-cores: {e}")),
        }
    }

    if failures.is_empty() {
        emit_step(app, game_id, BoostStep::ProcessTune, StepStatus::Ok, details.join("; "));
    } else {
        let status = if failures.len() == attempted {
            StepStatus::Failed
        } else {
            StepStatus::Warning
        };
        let mut detail = failures.join("; ");
        if !details.is_empty() {
            detail.push_str("; ");
            detail.push_str(&details.join("; "));
        }
        emit_step(app, game_id, BoostStep::ProcessTune, status, detail);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boost::snapshot::{save_active, BoostSnapshot, ThrottleRecord};
    use crate::db::Db;

    #[test]
    fn prelaunch_guard_refuses_when_snapshot_exists() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(prelaunch_guard(&db), Ok(()));

        let snap = BoostSnapshot {
            game_id: 7,
            started_at: 1,
            previous_power_guid: None,
            game_mode_changed: false,
            throttled: vec![ThrottleRecord {
                pid: 1,
                name: "chrome.exe".into(),
                previous: 0x20,
            }],
            gpu_pref_written: false,
        };
        db.with_conn(|conn| save_active(conn, &snap)).unwrap();

        let err = prelaunch_guard(&db).unwrap_err();
        assert!(err.contains('7'), "message was: {err}");
        assert!(err.contains("boost active"), "message was: {err}");
        assert!(err.contains("stop it first"), "message was: {err}");

        // A Quick Boost snapshot has no running game behind it.
        db.with_conn(|conn| save_active(conn, &BoostSnapshot { game_id: 0, ..snap }))
            .unwrap();
        let err = prelaunch_guard(&db).unwrap_err();
        assert!(err.contains("Quick Boost"), "message was: {err}");
        assert!(err.contains("revert"), "message was: {err}");
    }

    #[test]
    fn step_enums_serialize_snake_case() {
        assert_eq!(serde_json::to_string(&BoostStep::PowerPlan).unwrap(), "\"power_plan\"");
        assert_eq!(serde_json::to_string(&BoostStep::RamTrim).unwrap(), "\"ram_trim\"");
        assert_eq!(serde_json::to_string(&BoostStep::GameMode).unwrap(), "\"game_mode\"");
        assert_eq!(serde_json::to_string(&BoostStep::GpuBinding).unwrap(), "\"gpu_binding\"");
        assert_eq!(
            serde_json::to_string(&BoostStep::BackgroundThrottle).unwrap(),
            "\"background_throttle\""
        );
        assert_eq!(serde_json::to_string(&BoostStep::CacheClean).unwrap(), "\"cache_clean\"");
        assert_eq!(serde_json::to_string(&BoostStep::ProcessTune).unwrap(), "\"process_tune\"");
        assert_eq!(
            serde_json::to_string(&StepStatus::Warning).unwrap(),
            "\"warning\""
        );
        assert_eq!(serde_json::to_string(&StepStatus::Skipped).unwrap(), "\"skipped\"");
        assert_eq!(serde_json::to_string(&StepStatus::Running).unwrap(), "\"running\"");
    }

    #[test]
    fn power_plan_choice_falls_back_from_ultimate_to_high() {
        assert_eq!(
            pick_power_guid(crate::db::settings::PowerTarget::High, false),
            crate::win::power::PLAN_HIGH_PERFORMANCE
        );
        assert_eq!(
            pick_power_guid(crate::db::settings::PowerTarget::Ultimate, true),
            crate::win::power::PLAN_ULTIMATE_PERFORMANCE
        );
        assert_eq!(
            pick_power_guid(crate::db::settings::PowerTarget::Ultimate, false),
            crate::win::power::PLAN_HIGH_PERFORMANCE
        );
    }

    #[test]
    fn format_bytes_is_human_readable() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(999), "999 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1024 * 1024 * 3 / 2), "1.5 MB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.0 GB");
    }
}
