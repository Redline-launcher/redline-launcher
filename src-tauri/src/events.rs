//! Event names and payloads emitted from the backend to the frontend.
//!
//! Every payload serializes with **snake_case field names** (no `rename_all`):
//! the TypeScript mirrors in `src/lib/types.ts` read them verbatim.

use serde::Serialize;

pub const EVT_GAME_STARTED: &str = "game:started";
pub const EVT_GAME_TICK: &str = "game:tick";
pub const EVT_GAME_EXITED: &str = "game:exited";
pub const EVT_LIBRARY_CHANGED: &str = "library:changed";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GameStartedEvent {
    pub game_id: i64,
    pub pid: u32,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_names_match_the_contract() {
        assert_eq!(EVT_GAME_STARTED, "game:started");
        assert_eq!(EVT_GAME_TICK, "game:tick");
        assert_eq!(EVT_GAME_EXITED, "game:exited");
        assert_eq!(EVT_LIBRARY_CHANGED, "library:changed");
    }

    #[test]
    fn payloads_serialize_with_snake_case_fields() {
        let started = serde_json::to_value(GameStartedEvent { game_id: 3, pid: 42 }).unwrap();
        assert_eq!(started["game_id"], 3);
        assert_eq!(started["pid"], 42);
        let tick = serde_json::to_value(GameTickEvent { game_id: 3, seconds: 90 }).unwrap();
        assert_eq!(tick["seconds"], 90);
        let exited = serde_json::to_value(GameExitedEvent { game_id: 3, seconds: 90 }).unwrap();
        assert_eq!(exited["game_id"], 3);
        let changed =
            serde_json::to_value(LibraryChangedEvent { reason: "added".into() }).unwrap();
        assert_eq!(changed["reason"], "added");
    }
}
