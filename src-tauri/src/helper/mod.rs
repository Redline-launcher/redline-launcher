//! Elevated helper: named-pipe protocol, server, and client.
//!
//! The launcher itself never elevates. A handful of admin-only Win32 calls
//! (switching the power plan, purging the standby list) are performed by a
//! short-lived elevated copy of this executable
//! (`redline.exe --helper --pipe <name> --token <token>`), which serves
//! requests over a named pipe. One UAC prompt per session, on demand.

pub mod client;
pub mod protocol;
pub mod server;

use crate::events::{HelperStatusEvent, EVT_HELPER_STATUS};
use crate::helper::client::{spawn_helper, HelperClient};
use crate::helper::protocol::{HelperOp, HelperResponse};
use crate::state::AppState;
use std::time::Duration;
use tauri::Emitter;

/// Extracts `--pipe <name>` and `--token <token>` from process arguments.
pub fn parse_helper_args(args: &[String]) -> Option<(String, String)> {
    let mut pipe = None;
    let mut token = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--pipe" => {
                pipe = args.get(i + 1).cloned().filter(|s| !s.is_empty());
                i += 2;
            }
            "--token" => {
                token = args.get(i + 1).cloned().filter(|s| !s.is_empty());
                i += 2;
            }
            _ => i += 1,
        }
    }
    match (pipe, token) {
        (Some(p), Some(t)) => Some((p, t)),
        _ => None,
    }
}

/// 32 random bytes as 64 lowercase hex characters.
fn random_token() -> String {
    let bytes: [u8; 32] = rand::random();
    let mut out = String::with_capacity(64);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn emit_status(app: &tauri::AppHandle, connected: bool) {
    let _ = app.emit(EVT_HELPER_STATUS, HelperStatusEvent { connected });
}

fn lock_helper(state: &AppState) -> std::sync::MutexGuard<'_, Option<HelperClient>> {
    state.helper.lock().unwrap_or_else(|e| e.into_inner())
}

/// Returns true when a live helper connection is available, starting the
/// elevated helper (one UAC prompt) if needed. Emits `helper:status`.
pub fn ensure_helper(app: &tauri::AppHandle, state: &AppState) -> bool {
    {
        let mut guard = lock_helper(state);
        if let Some(client) = guard.as_mut() {
            if client.call(HelperOp::Ping, None).map(|r| r.ok).unwrap_or(false) {
                return true;
            }
            // Stale connection: drop it and start a fresh helper.
            *guard = None;
        }
    }

    let connected = start_helper(state);
    emit_status(app, connected);
    connected
}

fn start_helper(state: &AppState) -> bool {
    let pipe_name = format!("redline-helper-{}", std::process::id());
    let token = random_token();
    if spawn_helper(&pipe_name, &token).is_err() {
        return false;
    }
    match HelperClient::connect(&pipe_name, &token, Duration::from_secs(20)) {
        Ok(client) => {
            *lock_helper(state) = Some(client);
            true
        }
        Err(_) => false,
    }
}

/// Calls an op on the live helper. Returns `None` when no helper is connected
/// or the call fails; a failed call drops the dead client.
pub fn call_helper(state: &AppState, op: HelperOp, guid: Option<&str>) -> Option<HelperResponse> {
    let mut guard = lock_helper(state);
    let client = guard.as_mut()?;
    match client.call(op, guid) {
        Ok(resp) => Some(resp),
        Err(_) => {
            *guard = None;
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parse_helper_args_reads_pipe_and_token_in_any_order() {
        assert_eq!(
            parse_helper_args(&args(&["redline.exe", "--helper", "--pipe", "p1", "--token", "t1"])),
            Some(("p1".into(), "t1".into()))
        );
        assert_eq!(
            parse_helper_args(&args(&["redline.exe", "--token", "t2", "--helper", "--pipe", "p2"])),
            Some(("p2".into(), "t2".into()))
        );
        assert_eq!(parse_helper_args(&args(&["redline.exe", "--helper", "--pipe", "p1"])), None);
        assert_eq!(parse_helper_args(&args(&["redline.exe"])), None);
    }

    #[test]
    fn random_token_is_64_hex_chars_and_unique() {
        let a = random_token();
        let b = random_token();
        assert_eq!(a.len(), 64);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        assert_ne!(a, b);
    }

    #[test]
    fn call_helper_without_helper_returns_none() {
        let state = AppState::with_db(crate::db::Db::open_in_memory().unwrap());
        assert!(call_helper(&state, HelperOp::Ping, None).is_none());
    }
}
