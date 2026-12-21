//! Event names and payloads emitted from the backend to the frontend.
//!
//! Every payload serializes with **snake_case field names** (no `rename_all`):
//! the TypeScript mirrors in `src/lib/types.ts` read them verbatim.

use crate::cache::CacheCategory;
use serde::Serialize;

pub const EVT_GAME_STARTED: &str = "game:started";
pub const EVT_GAME_TICK: &str = "game:tick";
pub const EVT_GAME_EXITED: &str = "game:exited";
pub const EVT_LIBRARY_CHANGED: &str = "library:changed";
pub const EVT_BOOST_STEP: &str = "boost:step";
pub const EVT_CACHE_PROGRESS: &str = "cache:progress";
pub const EVT_CACHE_DONE: &str = "cache:done";
pub const EVT_HELPER_STATUS: &str = "helper:status";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GameStartedEvent {
    pub game_id: i64,
    pub pid: u32,
    pub boosted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GameTickEvent {
    pub game_id: i64,
    pub seconds: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GameExitedEvent {
    pub game_id: i64,
    pub seconds: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LibraryChangedEvent {
    pub reason: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CachePhase {
    Scan,
    Clean,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CacheProgressEvent {
    pub category: CacheCategory,
    pub files_done: usize,
    pub files_total: usize,
    pub bytes_done: u64,
    pub phase: CachePhase,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HelperStatusEvent {
    pub connected: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::CacheCategory;

    #[test]
    fn payloads_serialize_with_snake_case_fields_and_phase() {
        assert_eq!(
            serde_json::to_value(GameStartedEvent {
                game_id: 3,
                pid: 42,
                boosted: true
            })
            .unwrap(),
            serde_json::json!({ "game_id": 3, "pid": 42, "boosted": true })
        );
        assert_eq!(
            serde_json::to_value(GameTickEvent {
                game_id: 3,
                seconds: 30
            })
            .unwrap(),
            serde_json::json!({ "game_id": 3, "seconds": 30 })
        );
        assert_eq!(
            serde_json::to_value(GameExitedEvent {
                game_id: 3,
                seconds: 90
            })
            .unwrap(),
            serde_json::json!({ "game_id": 3, "seconds": 90 })
        );
        assert_eq!(
            serde_json::to_value(LibraryChangedEvent {
                reason: "added".into()
            })
            .unwrap(),
            serde_json::json!({ "reason": "added" })
        );
        assert_eq!(
            serde_json::to_value(HelperStatusEvent { connected: true }).unwrap(),
            serde_json::json!({ "connected": true })
        );

        let progress = serde_json::to_value(CacheProgressEvent {
            category: CacheCategory::DirectX,
            files_done: 1,
            files_total: 2,
            bytes_done: 3,
            phase: CachePhase::Scan,
        })
        .unwrap();
        assert_eq!(
            progress,
            serde_json::json!({
                "category": "directx",
                "files_done": 1,
                "files_total": 2,
                "bytes_done": 3,
                "phase": "scan"
            })
        );
        assert_eq!(serde_json::to_string(&CachePhase::Clean).unwrap(), "\"clean\"");
    }

    #[test]
    fn event_names_match_the_global_contract() {
        assert_eq!(EVT_GAME_STARTED, "game:started");
        assert_eq!(EVT_GAME_TICK, "game:tick");
        assert_eq!(EVT_GAME_EXITED, "game:exited");
        assert_eq!(EVT_LIBRARY_CHANGED, "library:changed");
        assert_eq!(EVT_BOOST_STEP, "boost:step");
        assert_eq!(EVT_CACHE_PROGRESS, "cache:progress");
        assert_eq!(EVT_CACHE_DONE, "cache:done");
        assert_eq!(EVT_HELPER_STATUS, "helper:status");
    }
}
