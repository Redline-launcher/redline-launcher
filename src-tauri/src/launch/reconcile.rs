//! Startup reconciliation of sessions that were open when the launcher last
//! exited (or crashed).

use crate::db::games::Game;
use crate::db::sessions::Session;
use crate::win::process::{find_by_exe_path, ProcessEntry};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReconcileAction {
    Resume,
    CloseAtSaved,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReconcileDecision {
    pub session_id: i64,
    pub game_id: i64,
    pub action: ReconcileAction,
}

/// For every open session: `Resume` when the game's exe is still running,
/// otherwise `CloseAtSaved`. Unknown game ids are closed at their saved point.
pub fn decide_reconciliation(
    open: &[Session],
    games: &[Game],
    procs: &[ProcessEntry],
) -> Vec<ReconcileDecision> {
    open.iter()
        .map(|session| {
            let action = match games.iter().find(|g| g.id == session.game_id) {
                Some(game) if find_by_exe_path(procs, &game.exe_path).is_some() => {
                    ReconcileAction::Resume
                }
                _ => ReconcileAction::CloseAtSaved,
            };
            ReconcileDecision {
                session_id: session.id,
                game_id: session.game_id,
                action,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::games::Game;
    use crate::db::sessions::Session;
    use crate::win::process::ProcessEntry;

    fn game(id: i64, exe: &str) -> Game {
        Game {
            id,
            name: format!("Game {id}"),
            description: String::new(),
            exe_path: exe.into(),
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
            favorite: false,
        }
    }

    fn session(id: i64, game_id: i64, seconds: i64) -> Session {
        Session {
            id,
            game_id,
            started_at: 1000,
            ended_at: None,
            seconds,
        }
    }

    fn proc(pid: u32, exe: &str, name: &str) -> ProcessEntry {
        ProcessEntry {
            pid,
            parent_pid: 0,
            exe_path: exe.into(),
            name: name.into(),
        }
    }

    #[test]
    fn resumes_running_games_and_closes_the_rest() {
        let open = vec![session(1, 10, 50), session(2, 11, 70), session(3, 99, 5)];
        let games = vec![
            game(10, r"D:\Games\A\a.exe"),
            game(11, r"D:\Games\B\b.exe"),
        ];
        let procs = vec![proc(500, r"d:\games\a\A.EXE", "a.exe")];

        let decisions = decide_reconciliation(&open, &games, &procs);
        assert_eq!(
            decisions,
            vec![
                ReconcileDecision {
                    session_id: 1,
                    game_id: 10,
                    action: ReconcileAction::Resume,
                },
                ReconcileDecision {
                    session_id: 2,
                    game_id: 11,
                    action: ReconcileAction::CloseAtSaved,
                },
                ReconcileDecision {
                    session_id: 3,
                    game_id: 99,
                    action: ReconcileAction::CloseAtSaved,
                },
            ]
        );
    }

    #[test]
    fn empty_inputs_produce_no_decisions() {
        assert!(decide_reconciliation(&[], &[], &[]).is_empty());
    }
}
