//! Playtime tracking, the running registry, stop handling, the external-game
//! poller, and startup reconciliation.

use crate::boost::pipeline::restore_pending;
use crate::db::games::{add_playtime, list_games, Game};
use crate::db::sessions::{
    close_session, close_session_at_saved, open_session, open_sessions, resume_session,
    save_session,
};
use crate::events::{
    GameExitedEvent, GameStartedEvent, GameTickEvent, EVT_GAME_EXITED, EVT_GAME_STARTED,
    EVT_GAME_TICK,
};
use crate::launch::reconcile::{decide_reconciliation, ReconcileAction};
use crate::launch::spawn::{self, SpawnedGame};
use crate::state::AppState;
use crate::win::process::{
    current_exe_name, find_by_exe_path, kill_tree, open_process, snapshot_processes, wait_process,
};
use rusqlite::OptionalExtension;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const TICK_INTERVAL_SECS: u64 = 30;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RunningInfo {
    pub game_id: i64,
    pub pid: u32,
    pub seconds: i64,
    pub boosted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StopHandle {
    /// Raw value of the job handle owned by the tracking thread.
    Job(isize),
    /// PID of an externally started game that Redline attached to.
    Attached(u32),
}

#[derive(Clone, Debug)]
pub struct RunningEntry {
    pub pid: u32,
    pub started: Instant,
    pub base_seconds: i64,
    pub boosted: bool,
    pub attached: bool,
    pub stop: StopHandle,
}

#[derive(Default)]
pub struct RunningRegistry {
    inner: Mutex<HashMap<i64, RunningEntry>>,
}

impl RunningRegistry {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<i64, RunningEntry>> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Snapshot of the running games, ordered by game id.
    pub fn snapshot(&self) -> Vec<RunningInfo> {
        let mut out: Vec<RunningInfo> = self
            .lock()
            .iter()
            .map(|(game_id, e)| RunningInfo {
                game_id: *game_id,
                pid: e.pid,
                seconds: elapsed_seconds(e.started, e.base_seconds),
                boosted: e.boosted,
            })
            .collect();
        out.sort_by_key(|r| r.game_id);
        out
    }

    pub fn contains(&self, game_id: i64) -> bool {
        self.lock().contains_key(&game_id)
    }

    pub fn get_stop(&self, game_id: i64) -> Option<StopHandle> {
        self.lock().get(&game_id).map(|e| e.stop.clone())
    }

    /// The game that currently holds the active boost, if any.
    pub fn boosted_game(&self) -> Option<i64> {
        let guard = self.lock();
        let mut ids: Vec<i64> = guard
            .iter()
            .filter(|(_, e)| e.boosted)
            .map(|(id, _)| *id)
            .collect();
        ids.sort_unstable();
        ids.first().copied()
    }

    pub fn insert(&self, game_id: i64, entry: RunningEntry) {
        self.lock().insert(game_id, entry);
    }

    pub fn remove(&self, game_id: i64) -> Option<RunningEntry> {
        self.lock().remove(&game_id)
    }
}

/// Seconds played so far for a session started at `started` with `base`
/// previously saved seconds.
pub fn elapsed_seconds(started: Instant, base: i64) -> i64 {
    base + started.elapsed().as_secs() as i64
}

fn game_exe_file_name(exe_path: &str) -> String {
    exe_path
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(exe_path)
        .to_ascii_lowercase()
}

fn emit_started(app: &AppHandle, game_id: i64, pid: u32, boosted: bool) {
    let _ = app.emit(
        EVT_GAME_STARTED,
        GameStartedEvent {
            game_id,
            pid,
            boosted,
        },
    );
}

fn emit_tick(app: &AppHandle, game_id: i64, seconds: i64) {
    let _ = app.emit(EVT_GAME_TICK, GameTickEvent { game_id, seconds });
}

/// Final bookkeeping when a tracked game exits: close the session, add the
/// playtime, remove it from the registry, restore a boost if one was active,
/// and emit `game:exited`.
fn finish_tracking(
    app: &AppHandle,
    game_id: i64,
    session_id: i64,
    started: Instant,
    base_seconds: i64,
    boosted: bool,
) {
    let now = crate::clock::now_unix();
    let elapsed = elapsed_seconds(started, base_seconds);
    let state = app.state::<AppState>();
    let saved = state.db.with_conn(|conn| {
        close_session(conn, session_id, now, elapsed)?;
        add_playtime(conn, game_id, elapsed, now)
    });
    if let Err(e) = saved {
        eprintln!("[tracker] could not close session {session_id}: {e:#}");
    }
    state.running.remove(game_id);
    if boosted {
        restore_pending(app, &state);
    }
    let _ = app.emit(
        EVT_GAME_EXITED,
        GameExitedEvent {
            game_id,
            seconds: elapsed,
        },
    );
}

/// Registers a freshly launched game, emits `game:started`, and tracks it on
/// a background thread until the process exits.
///
/// The thread owns the process and job handles. The job has no
/// kill-on-close limit, so dropping the handles when the thread ends never
/// kills the game.
pub fn track_launched(
    app: AppHandle,
    game: Game,
    spawned: SpawnedGame,
    boosted: bool,
    session_id: i64,
) {
    let game_id = game.id;
    let pid = spawned.pid;
    let started = Instant::now();
    let job_raw = spawned.job.raw().0 as isize;
    {
        let state = app.state::<AppState>();
        state.running.insert(
            game_id,
            RunningEntry {
                pid,
                started,
                base_seconds: 0,
                boosted,
                attached: false,
                stop: StopHandle::Job(job_raw),
            },
        );
    }
    emit_started(&app, game_id, pid, boosted);

    std::thread::spawn(move || {
        // Automatic FPS capture runs off the launch path so extracting and
        // starting PresentMon never delays the game.
        crate::launch::fps_capture::start_capture(
            app.clone(),
            game_id,
            game.name.clone(),
            pid,
        );

        let mut last_ticked: u64 = 0;
        loop {
            if wait_process(&spawned.process, 500) {
                break;
            }
            let secs = started.elapsed().as_secs();
            if secs - last_ticked >= TICK_INTERVAL_SECS {
                last_ticked = secs;
                let elapsed = secs as i64;
                let state = app.state::<AppState>();
                let saved = state
                    .db
                    .with_conn(|conn| save_session(conn, session_id, elapsed));
                if let Err(e) = saved {
                    eprintln!("[tracker] could not save session {session_id}: {e:#}");
                }
                emit_tick(&app, game_id, elapsed);
            }
        }
        finish_tracking(&app, game_id, session_id, started, 0, boosted);
        drop(spawned);
    });
}

fn session_elapsed_base(state: &AppState, session_id: i64) -> i64 {
    let now = crate::clock::now_unix();
    state
        .db
        .with_conn(|conn| {
            let started_at: Option<i64> = conn
                .query_row(
                    "SELECT started_at FROM sessions WHERE id = ?1",
                    [session_id],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(started_at.map(|s| (now - s).max(0)).unwrap_or(0))
        })
        .unwrap_or(0)
}

/// Attaches to a game that Redline did not launch (e.g. started from Steam).
/// Waits by polling the PID; restores the boost snapshot on exit when the
/// poller managed to boost it.
pub fn start_attached(
    app: AppHandle,
    game: Game,
    pid: u32,
    session_id: i64,
    boosted: bool,
) {
    let game_id = game.id;
    let started = Instant::now();
    let expected = game_exe_file_name(&game.exe_path);
    let base_seconds = {
        let state = app.state::<AppState>();
        session_elapsed_base(&state, session_id)
    };
    {
        let state = app.state::<AppState>();
        state.running.insert(
            game_id,
            RunningEntry {
                pid,
                started,
                base_seconds,
                boosted,
                attached: true,
                stop: StopHandle::Attached(pid),
            },
        );
    }
    emit_started(&app, game_id, pid, boosted);

    std::thread::spawn(move || {
        let mut last_ticked: u64 = 0;
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let alive = matches!(current_exe_name(pid), Some(name) if name == expected);
            if !alive {
                break;
            }
            let secs = started.elapsed().as_secs();
            if secs - last_ticked >= TICK_INTERVAL_SECS {
                last_ticked = secs;
                let elapsed = base_seconds + secs as i64;
                let state = app.state::<AppState>();
                let saved = state
                    .db
                    .with_conn(|conn| save_session(conn, session_id, elapsed));
                if let Err(e) = saved {
                    eprintln!("[tracker] could not save session {session_id}: {e:#}");
                }
                emit_tick(&app, game_id, elapsed);
            }
        }
        finish_tracking(&app, game_id, session_id, started, base_seconds, boosted);
    });
}

/// Stops a running game: terminates the launched game's job, or the process
/// tree of an attached game.
pub fn stop_game(state: &AppState, game_id: i64) -> anyhow::Result<()> {
    match state.running.get_stop(game_id) {
        Some(StopHandle::Job(raw)) => spawn::terminate_job_raw(raw),
        Some(StopHandle::Attached(pid)) => kill_tree(pid),
        None => Err(anyhow::anyhow!("game {game_id} is not running")),
    }
}

/// Background poller: every 2 seconds, picks up library games that are
/// running without being tracked and attaches to them.
pub fn start_poller(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(2));
        let state = app.state::<AppState>();
        let games = match state.db.with_conn(list_games) {
            Ok(games) => games,
            Err(_) => continue,
        };
        if games.is_empty() {
            continue;
        }
        let procs = snapshot_processes();
        for game in games {
            if state.running.contains(game.id) {
                continue;
            }
            let Some(found) = find_by_exe_path(&procs, &game.exe_path) else {
                continue;
            };
            let pid = found.pid;
            if open_process(pid).is_err() {
                continue;
            }
            // Apply the game's boost profile now (no cache cleaning, the game
            // is already running). Skip the tick while a launch is in flight.
            let Some(boosted) =
                crate::commands::launch::auto_boost_external(&app, &state, &game)
            else {
                continue;
            };
            let now = crate::clock::now_unix();
            match state.db.with_conn(|conn| open_session(conn, game.id, now)) {
                Ok(session_id) => {
                    start_attached(app.clone(), game, pid, session_id, boosted)
                }
                Err(e) => {
                    if boosted {
                        restore_pending(&app, &state);
                    }
                    eprintln!("[tracker] could not open session for {}: {e:#}", game.name);
                }
            }
        }
    });
}

/// Reconciles sessions left open from the previous run: resume tracking for
/// games that are still running, close the rest at their last saved point.
pub fn resume_sessions_on_startup(app: &AppHandle) {
    let state = app.state::<AppState>();
    let open = match state.db.with_conn(open_sessions) {
        Ok(open) => open,
        Err(e) => {
            eprintln!("[tracker] could not read open sessions: {e:#}");
            return;
        }
    };
    if open.is_empty() {
        return;
    }
    let games = state.db.with_conn(list_games).unwrap_or_default();
    let procs = snapshot_processes();
    let decisions = decide_reconciliation(&open, &games, &procs);
    let now = crate::clock::now_unix();

    for decision in decisions {
        match decision.action {
            ReconcileAction::Resume => {
                let Some(game) = games.iter().find(|g| g.id == decision.game_id).cloned() else {
                    continue;
                };
                let Some(found) = find_by_exe_path(&procs, &game.exe_path) else {
                    continue;
                };
                let pid = found.pid;
                let saved_seconds = open
                    .iter()
                    .find(|s| s.id == decision.session_id)
                    .map(|s| s.seconds)
                    .unwrap_or(0);
                if let Err(e) = state
                    .db
                    .with_conn(|conn| resume_session(conn, decision.session_id, now - saved_seconds))
                {
                    eprintln!("[tracker] could not resume session {}: {e:#}", decision.session_id);
                    continue;
                }
                start_attached(app.clone(), game, pid, decision.session_id, false);
            }
            ReconcileAction::CloseAtSaved => {
                if let Err(e) = state
                    .db
                    .with_conn(|conn| close_session_at_saved(conn, decision.session_id))
                {
                    eprintln!("[tracker] could not close session {}: {e:#}", decision.session_id);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn entry(boosted: bool) -> RunningEntry {
        RunningEntry {
            pid: 4242,
            started: Instant::now() - Duration::from_secs(5),
            base_seconds: 90,
            boosted,
            attached: false,
            stop: StopHandle::Job(123),
        }
    }

    #[test]
    fn registry_snapshot_uses_base_plus_elapsed_and_reports_boosted() {
        let reg = RunningRegistry::new();
        assert!(reg.snapshot().is_empty());
        assert_eq!(reg.boosted_game(), None);

        reg.insert(7, entry(true));
        reg.insert(8, entry(false));

        let snap = reg.snapshot();
        assert_eq!(snap.len(), 2);
        let seven = snap.iter().find(|r| r.game_id == 7).unwrap();
        assert_eq!(seven.pid, 4242);
        assert!(seven.seconds >= 95, "seconds was {}", seven.seconds);
        assert!(seven.boosted);
        let eight = snap.iter().find(|r| r.game_id == 8).unwrap();
        assert!(!eight.boosted);

        assert_eq!(reg.boosted_game(), Some(7));
        assert!(reg.contains(7));
        assert_eq!(reg.get_stop(7), Some(StopHandle::Job(123)));
        assert_eq!(reg.get_stop(8), Some(StopHandle::Job(123)));

        let removed = reg.remove(7).unwrap();
        assert_eq!(removed.pid, 4242);
        assert!(!reg.contains(7));
        assert_eq!(reg.get_stop(7), None);
        assert_eq!(reg.boosted_game(), None);
        assert_eq!(reg.snapshot().len(), 1);
    }

    #[test]
    fn elapsed_seconds_adds_base() {
        assert_eq!(elapsed_seconds(Instant::now(), 90), 90);
        assert!(elapsed_seconds(Instant::now() - Duration::from_secs(3), 10) >= 13);
    }

    #[test]
    fn exe_file_name_is_lowercased() {
        assert_eq!(game_exe_file_name(r"D:\Games\Game\Game.EXE"), "game.exe");
        assert_eq!(game_exe_file_name("game.exe"), "game.exe");
    }
}
