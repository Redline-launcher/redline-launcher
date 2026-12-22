//! Automatic FPS capture with PresentMon (bundled, MIT licensed).
//!
//! PresentMon needs either administrator rights or membership in the
//! "Performance Log Users" group. When neither is available it simply exits
//! with an error and nothing is recorded - the app never blocks or fails
//! because of it. The capture runs as a separate process for the game's PID,
//! parses the CSV on a background thread after the game exits, and stores one
//! FPS record.

use crate::state::AppState;
use std::path::PathBuf;
use std::process::Stdio;
use tauri::{AppHandle, Manager};

// Bundled so the launcher stays a single exe.
const PRESENTMON: &[u8] = include_bytes!("../../resources/PresentMon.exe");

/// Extracts the bundled PresentMon into the data folder (once per version).
fn presentmon_path() -> Option<PathBuf> {
    let dir = crate::state::data_dir().join("bin");
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join("PresentMon.exe");
    let stale = std::fs::metadata(&path)
        .map(|m| m.len() != PRESENTMON.len() as u64)
        .unwrap_or(true);
    if stale {
        std::fs::write(&path, PRESENTMON).ok()?;
    }
    Some(path)
}

/// Lowest, average and highest FPS from PresentMon's 1.x metrics CSV.
/// The first frames are ignored (startup shader compilation is not gameplay).
pub fn parse_fps_csv(csv: &str) -> Option<(f64, f64, f64)> {
    const WARMUP_FRAMES: usize = 10;
    const MIN_FRAMES: usize = 60;
    let mut lines = csv.lines();
    let header = lines.next()?;
    let column = header
        .split(',')
        .position(|c| c == "msBetweenPresents")?;
    let mut times: Vec<f64> = Vec::new();
    for line in lines {
        let field = line.split(',').nth(column)?;
        if let Ok(ms) = field.trim().parse::<f64>() {
            if ms > 0.0 && ms.is_finite() {
                times.push(ms);
            }
        }
    }
    if times.len() < MIN_FRAMES {
        return None;
    }
    let times = &times[WARMUP_FRAMES..];
    let min_ms = times.iter().cloned().fold(f64::INFINITY, f64::min);
    let max_ms = times.iter().cloned().fold(0.0, f64::max);
    let mean_ms = times.iter().sum::<f64>() / times.len() as f64;
    Some((
        (1000.0 / max_ms * 10.0).round() / 10.0,
        (1000.0 / mean_ms * 10.0).round() / 10.0,
        (1000.0 / min_ms * 10.0).round() / 10.0,
    ))
}

/// Starts a capture for `pid`; records the result when the game exits.
pub fn start_capture(app: AppHandle, game_id: i64, game_name: String, pid: u32) {
    let Some(presentmon) = presentmon_path() else {
        return;
    };
    let dir = crate::state::data_dir().join("fps");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let csv = dir.join(format!(
        "capture-{game_id}-{}.csv",
        chrono::Utc::now().timestamp()
    ));
    let child = std::process::Command::new(&presentmon)
        .arg("--process_id")
        .arg(pid.to_string())
        .arg("--output_file")
        .arg(&csv)
        .arg("--v1_metrics")
        .arg("--terminate_on_proc_exit")
        .arg("--no_console_stats")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return;
    };

    std::thread::spawn(move || {
        let _ = child.wait();
        if let Ok(text) = std::fs::read_to_string(&csv) {
            if let Some((min, avg, max)) = parse_fps_csv(&text) {
                let at = chrono::Utc::now().timestamp();
                let note = format!("Auto capture - {game_name}");
                let state = app.state::<AppState>();
                let _ = state.db.with_conn(|conn| {
                    crate::db::fps::add(conn, game_id, at, min, max, avg, &note)
                });
            }
        }
        let _ = std::fs::remove_file(&csv);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_min_avg_max_from_ms_between_presents() {
        let mut csv = String::from("Application,ProcessID,msBetweenPresents,msInPresentAPI\nGame,42,");
        for _ in 0..20 {
            csv.push_str("10.0,1.0\nGame,42,");
        }
        csv.push_str("20.0,1.0\n");
        for _ in 0..40 {
            csv.push_str("Game,42,5.0,1.0\n");
        }
        // 71 frames total: warmup 10 dropped, max frame 20 ms, min 5 ms.
        let (min, avg, max) = parse_fps_csv(&csv).unwrap();
        assert_eq!(max, 200.0); // fastest frame: 5 ms
        assert_eq!(min, 50.0); // slowest frame: 20 ms
        assert!(avg > 50.0 && avg < 200.0);
    }

    #[test]
    fn rejects_short_or_malformed_captures() {
        assert_eq!(parse_fps_csv(""), None);
        assert_eq!(parse_fps_csv("Application,ProcessID\nGame,1\n"), None);
        let header = "Application,ProcessID,msBetweenPresents\n";
        let rows = "Game,1,16.6\n".repeat(20);
        assert_eq!(parse_fps_csv(&format!("{header}{rows}")), None);
    }
}
