//! Background throttle target selection.
//!
//! The throttle is a point-in-time action: only processes that are running
//! when the boost is applied are considered. Redline itself, the elevated
//! helper and the game being launched are never throttled.

use crate::db::settings::BoostSettings;
use crate::win::process::ProcessEntry;

pub const BROWSERS: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
];
pub const SPOTIFY: &[&str] = &["spotify.exe"];
pub const ONEDRIVE: &[&str] = &["onedrive.exe"];
pub const RGB: &[&str] = &[
    "lightingservice.exe",
    "rgbfusion.exe",
    "openrgb.exe",
    "icue.exe",
];
pub const LAUNCHERS: &[&str] = &[
    "steam.exe",
    "epicgameslauncher.exe",
    "battle.net.exe",
    "eadesktop.exe",
    "ubisoftconnect.exe",
    "galaxyclient.exe",
];

fn normalize_path(p: &str) -> String {
    p.trim()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

/// Picks the processes to lower to Idle priority for a boost.
///
/// A process is included when `boost.background_throttle` is on, its
/// lowercase `name` is in one of the enabled lists (or in
/// `boost.throttle_extra`), and it is not Redline (`self_pid`), not the
/// helper (`helper_pid`), and not the game itself (`exe_path` compared
/// case-insensitively with `game_exe`).
pub fn throttle_targets(
    procs: &[ProcessEntry],
    boost: &BoostSettings,
    game_exe: &str,
    self_pid: u32,
    helper_pid: Option<u32>,
) -> Vec<ProcessEntry> {
    if !boost.background_throttle {
        return Vec::new();
    }

    let mut names: Vec<&str> = Vec::new();
    if boost.throttle_browsers {
        names.extend_from_slice(BROWSERS);
    }
    if boost.throttle_spotify {
        names.extend_from_slice(SPOTIFY);
    }
    if boost.throttle_onedrive {
        names.extend_from_slice(ONEDRIVE);
    }
    if boost.throttle_rgb {
        names.extend_from_slice(RGB);
    }
    if boost.throttle_launchers {
        names.extend_from_slice(LAUNCHERS);
    }
    let extras: Vec<String> = boost
        .throttle_extra
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    let game = normalize_path(game_exe);

    procs
        .iter()
        .filter(|p| {
            if p.pid == self_pid || Some(p.pid) == helper_pid {
                return false;
            }
            if normalize_path(&p.exe_path) == game {
                return false;
            }
            let name = p.name.to_ascii_lowercase();
            names.iter().any(|n| *n == name) || extras.iter().any(|n| *n == name)
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::settings::BoostSettings;
    use crate::win::process::ProcessEntry;

    fn proc(pid: u32, name: &str, exe: &str) -> ProcessEntry {
        ProcessEntry {
            pid,
            parent_pid: 0,
            exe_path: exe.to_string(),
            name: name.to_ascii_lowercase(),
        }
    }

    #[test]
    fn throttle_lists_match_spec() {
        assert_eq!(
            BROWSERS,
            &["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe"]
        );
        assert_eq!(SPOTIFY, &["spotify.exe"]);
        assert_eq!(ONEDRIVE, &["onedrive.exe"]);
        assert_eq!(
            RGB,
            &["lightingservice.exe", "rgbfusion.exe", "openrgb.exe", "icue.exe"]
        );
        assert_eq!(
            LAUNCHERS,
            &[
                "steam.exe",
                "epicgameslauncher.exe",
                "battle.net.exe",
                "eadesktop.exe",
                "ubisoftconnect.exe",
                "galaxyclient.exe"
            ]
        );
    }

    #[test]
    fn throttles_only_enabled_categories() {
        let mut boost = BoostSettings::default();
        boost.throttle_spotify = false;
        boost.throttle_extra = vec!["OBS64.exe".into(), "   ".into(), "".into()];
        let procs = vec![
            proc(10, "chrome.exe", r"C:\Program Files\Google\Chrome\chrome.exe"),
            proc(11, "spotify.exe", r"C:\Users\U\AppData\Roaming\Spotify\spotify.exe"),
            proc(12, "code.exe", r"C:\Program Files\VSCode\code.exe"),
            proc(13, "obs64.exe", r"C:\Program Files\obs-studio\bin\obs64.exe"),
        ];
        let out = throttle_targets(&procs, &boost, r"D:\Games\Game\game.exe", 100, Some(101));
        let names: Vec<&str> = out.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["chrome.exe", "obs64.exe"]);
    }

    #[test]
    fn never_throttles_game_self_or_helper() {
        let boost = BoostSettings::default();
        let self_pid = 2;
        let helper_pid = 3;
        let procs = vec![
            // The game itself, even when it happens to be called chrome.exe.
            proc(1, "chrome.exe", r"D:\Games\ChromeClone\chrome.exe"),
            // Redline itself.
            proc(self_pid, "chrome.exe", r"C:\Other\chrome.exe"),
            // The elevated helper.
            proc(helper_pid, "chrome.exe", r"C:\Other\chrome.exe"),
            // A real browser.
            proc(4, "chrome.exe", r"C:\Program Files\Google\Chrome\chrome.exe"),
        ];
        let out = throttle_targets(
            &procs,
            &boost,
            r"d:\games\chromeclone\CHROME.EXE",
            self_pid,
            Some(helper_pid),
        );
        let pids: Vec<u32> = out.iter().map(|p| p.pid).collect();
        assert_eq!(pids, vec![4]);
    }

    #[test]
    fn disabled_master_toggle_returns_empty() {
        let mut boost = BoostSettings::default();
        boost.background_throttle = false;
        let procs = vec![
            proc(10, "chrome.exe", r"C:\Program Files\Google\Chrome\chrome.exe"),
            proc(11, "spotify.exe", r"C:\Users\U\AppData\Roaming\Spotify\spotify.exe"),
        ];
        assert!(throttle_targets(&procs, &boost, r"D:\Games\Game\game.exe", 100, None).is_empty());
    }

    #[test]
    fn defaults_leave_rgb_and_launchers_out() {
        let boost = BoostSettings::default();
        let procs = vec![
            proc(10, "chrome.exe", r"C:\Program Files\Google\Chrome\chrome.exe"),
            proc(11, "icue.exe", r"C:\Program Files\Corsair\iCUE\iCUE.exe"),
            proc(12, "steam.exe", r"C:\Program Files (x86)\Steam\steam.exe"),
            proc(13, "onedrive.exe", r"C:\Users\U\AppData\Local\Microsoft\OneDrive\OneDrive.exe"),
        ];
        let out = throttle_targets(&procs, &boost, r"D:\Games\Game\game.exe", 100, None);
        let pids: Vec<u32> = out.iter().map(|p| p.pid).collect();
        assert_eq!(pids, vec![10, 13]);
    }
}
