//! Cache cleaner: replays a scanned `CachePlan` for the selected categories,
//! re-validating every path against the safety rules, deleting only to the
//! Recycle Bin, and recording the run in SQLite.

use crate::cache::categories::{roots_for, CacheCategory, CacheRoots};
use crate::cache::safety::{is_protected, path_is_under};
use crate::cache::scan::{CachePlan, CacheSkip};
use crate::db::cache_runs::{record_cache_run, CacheRun};
use crate::db::Db;
use crate::win::recycle::{probe_deletable, recycle_path, RecycleOutcome};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CacheResult {
    pub bytes_freed: u64,
    pub files_deleted: u64,
    pub files_skipped: u64,
    pub skipped: Vec<CacheSkip>,
    pub run: CacheRun,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CacheProgress {
    pub category: CacheCategory,
    pub files_done: usize,
    pub files_total: usize,
    pub bytes_done: u64,
}

/// Cleans the selected categories of `plan` using an injectable `deleter`.
///
/// For every entry (in plan order) whose category is in `selected`:
/// 1. re-check `is_protected(entry.path)` and that the path is under one of the
///    category's current roots (a tampered/stale plan can never escape);
/// 2. call `deleter(path)`;
/// 3. report progress cumulatively.
///
/// The run is always recorded in `cache_runs`.
pub fn clean_with(
    plan: &CachePlan,
    ctx: &CacheRoots,
    selected: &[CacheCategory],
    started_at: i64,
    deleter: &mut dyn FnMut(&Path) -> RecycleOutcome,
    progress: &mut dyn FnMut(CacheProgress),
    db: &Db,
) -> CacheResult {
    clean_inner(
        plan,
        ctx,
        selected,
        started_at,
        deleter,
        progress,
        db,
        &|| false,
    )
}

/// Like `clean`, but checks `cancel` before every file so cancelling a pending
/// launch stops the recycle immediately instead of waiting for the full scan.
pub fn clean_cancel(
    plan: &CachePlan,
    ctx: &CacheRoots,
    selected: &[CacheCategory],
    started_at: i64,
    progress: &mut dyn FnMut(CacheProgress),
    db: &Db,
    cancel: &dyn Fn() -> bool,
) -> CacheResult {
    clean_inner(
        plan,
        ctx,
        selected,
        started_at,
        &mut |p| real_deleter(p),
        progress,
        db,
        cancel,
    )
}

fn clean_inner(
    plan: &CachePlan,
    ctx: &CacheRoots,
    selected: &[CacheCategory],
    started_at: i64,
    deleter: &mut dyn FnMut(&Path) -> RecycleOutcome,
    progress: &mut dyn FnMut(CacheProgress),
    db: &Db,
    cancel: &dyn Fn() -> bool,
) -> CacheResult {
    let selected_entries: Vec<_> = plan
        .entries
        .iter()
        .filter(|e| selected.contains(&e.category))
        .collect();
    let files_total = selected_entries.len();

    let mut bytes_freed: u64 = 0;
    let mut files_deleted: u64 = 0;
    let mut files_skipped: u64 = 0;
    let mut skipped: Vec<CacheSkip> = Vec::new();
    let mut files_done: usize = 0;

    for entry in selected_entries {
        if cancel() {
            break;
        }
        let path = Path::new(&entry.path);
        let path_str = entry.path.clone();

        let allowed = !is_protected(path)
            && roots_for(entry.category, ctx)
                .iter()
                .any(|root| path_is_under(path, &root.path));

        if !allowed {
            files_skipped += 1;
            let reason = if is_protected(path) {
                "protected location"
            } else {
                "outside cache root"
            };
            skipped.push(CacheSkip {
                path: path_str,
                reason: reason.to_string(),
            });
        } else {
            match deleter(path) {
                RecycleOutcome::Recycled => {
                    files_deleted += 1;
                    bytes_freed += entry.size;
                }
                RecycleOutcome::Skipped(reason) => {
                    files_skipped += 1;
                    skipped.push(CacheSkip {
                        path: path_str,
                        reason,
                    });
                }
            }
        }

        files_done += 1;
        progress(CacheProgress {
            category: entry.category,
            files_done,
            files_total,
            bytes_done: bytes_freed,
        });
    }

    let run = db
        .with_conn(|conn| {
            record_cache_run(
                conn,
                started_at,
                files_deleted as i64,
                bytes_freed as i64,
                files_skipped as i64,
            )
        })
        .unwrap_or(CacheRun {
            id: 0,
            started_at,
            files: files_deleted as i64,
            bytes_freed: bytes_freed as i64,
            skipped: files_skipped as i64,
        });

    CacheResult {
        bytes_freed,
        files_deleted,
        files_skipped,
        skipped,
        run,
    }
}

/// Real deleter: share-mode probe (skips files in use), Recycle Bin size-limit
/// check (skips files that would be permanently deleted), then Recycle Bin move.
fn real_deleter(path: &Path) -> RecycleOutcome {
    if let Err(e) = probe_deletable(path) {
        return RecycleOutcome::Skipped(format!("in use or locked: {e}"));
    }
    if let Err(reason) = crate::win::recycle::check_recyclable_size(path) {
        return RecycleOutcome::Skipped(reason);
    }
    recycle_path(path)
}

/// Cleans the selected categories using the real Recycle Bin deleter.
pub fn clean(
    plan: &CachePlan,
    ctx: &CacheRoots,
    selected: &[CacheCategory],
    started_at: i64,
    progress: &mut dyn FnMut(CacheProgress),
    db: &Db,
) -> CacheResult {
    clean_with(
        plan,
        ctx,
        selected,
        started_at,
        &mut |p| real_deleter(p),
        progress,
        db,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::categories::{CacheCategory, CacheRoots};
    use crate::cache::scan::{CacheEntry, CachePlan};
    use crate::db::Db;
    use crate::win::recycle::RecycleOutcome;
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    fn ctx() -> CacheRoots {
        CacheRoots {
            local_app_data: PathBuf::from(r"C:\Users\U\AppData\Local"),
            temp: PathBuf::from(r"C:\Users\U\AppData\Local\Temp"),
            steam_root: Some(PathBuf::from(r"D:\Steam")),
            steam_running: false,
            steam_appid: None,
            game_temp_dirs: vec![],
        }
    }

    fn plan_of(entries: Vec<(CacheCategory, &str, u64)>) -> CachePlan {
        let entries: Vec<CacheEntry> = entries
            .into_iter()
            .map(|(category, path, size)| CacheEntry {
                category,
                path: path.to_string(),
                size,
            })
            .collect();
        let total_bytes = entries.iter().map(|e| e.size).sum();
        CachePlan {
            id: "testplan".into(),
            created_at: 1,
            entries,
            skipped: vec![],
            total_bytes,
            totals: BTreeMap::new(),
        }
    }

    #[test]
    fn skips_locked_files_and_reports_them() {
        let db = Db::open_in_memory().unwrap();
        let plan = plan_of(vec![
            (CacheCategory::DirectX, r"C:\Users\U\AppData\Local\D3DSCache\a.bin", 10),
            (CacheCategory::DirectX, r"C:\Users\U\AppData\Local\D3DSCache\b.bin", 20),
        ]);
        let mut calls = 0;
        let mut deleter = |_p: &Path| -> RecycleOutcome {
            calls += 1;
            if calls == 2 {
                RecycleOutcome::Skipped("in use".into())
            } else {
                RecycleOutcome::Recycled
            }
        };
        let mut progress = |_p: CacheProgress| {};
        let res = clean_with(
            &plan,
            &ctx(),
            &[CacheCategory::DirectX, CacheCategory::Nvidia],
            1234,
            &mut deleter,
            &mut progress,
            &db,
        );
        assert_eq!(res.files_deleted, 1);
        assert_eq!(res.files_skipped, 1);
        assert_eq!(res.bytes_freed, 10);
        assert_eq!(res.skipped.len(), 1);
        assert_eq!(res.skipped[0].reason, "in use");
        assert!(res.skipped[0].path.ends_with("b.bin"));
        assert_eq!(res.run.files, 1);
        assert_eq!(res.run.skipped, 1);
        assert_eq!(res.run.bytes_freed, 10);
        assert_eq!(res.run.started_at, 1234);
        let runs = db
            .with_conn(|c| crate::db::cache_runs::list_cache_runs(c, 10))
            .unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].id, res.run.id);
    }

    #[test]
    fn only_deletes_selected_categories() {
        let db = Db::open_in_memory().unwrap();
        let plan = plan_of(vec![
            (CacheCategory::DirectX, r"C:\Users\U\AppData\Local\D3DSCache\a.bin", 10),
            (CacheCategory::Nvidia, r"C:\Users\U\AppData\Local\NVIDIA\DXCache\n.bin", 20),
            (CacheCategory::WindowsTemp, r"C:\Users\U\AppData\Local\Temp\t.tmp", 30),
        ]);
        let mut deleted: Vec<String> = Vec::new();
        let mut deleter = |p: &Path| -> RecycleOutcome {
            deleted.push(p.to_string_lossy().to_string());
            RecycleOutcome::Recycled
        };
        let mut progress = |_p: CacheProgress| {};
        let res = clean_with(
            &plan,
            &ctx(),
            &[CacheCategory::DirectX],
            5,
            &mut deleter,
            &mut progress,
            &db,
        );
        assert_eq!(deleted.len(), 1);
        assert!(deleted[0].ends_with("a.bin"));
        assert_eq!(res.files_deleted, 1);
        assert_eq!(res.bytes_freed, 10);
        assert_eq!(res.files_skipped, 0);
    }

    #[test]
    fn revalidates_protection_and_root_before_deleting() {
        let db = Db::open_in_memory().unwrap();
        let plan = plan_of(vec![
            (CacheCategory::Steam, r"D:\Steam\steamapps\common\G\a.dll", 10),
            (CacheCategory::DirectX, r"C:\Users\U\AppData\Local\Other\evil.bin", 10),
            (CacheCategory::DirectX, r"C:\Users\U\AppData\Local\D3DSCache\ok.bin", 5),
        ]);
        let mut deleted: Vec<String> = Vec::new();
        let mut deleter = |p: &Path| -> RecycleOutcome {
            deleted.push(p.to_string_lossy().to_string());
            RecycleOutcome::Recycled
        };
        let mut progress = |_p: CacheProgress| {};
        let res = clean_with(
            &plan,
            &ctx(),
            &[CacheCategory::Steam, CacheCategory::DirectX],
            7,
            &mut deleter,
            &mut progress,
            &db,
        );
        assert_eq!(deleted.len(), 1, "deleter called for {deleted:?}");
        assert!(deleted[0].ends_with("ok.bin"));
        assert_eq!(res.files_deleted, 1);
        assert_eq!(res.bytes_freed, 5);
        assert_eq!(res.files_skipped, 2);
        assert_eq!(res.skipped.len(), 2);
        assert!(res.skipped.iter().any(|s| s.path.ends_with("a.dll")));
        assert!(res.skipped.iter().any(|s| s.path.ends_with("evil.bin")));
    }

    #[test]
    fn progress_is_reported_after_every_selected_file_with_full_totals() {
        let db = Db::open_in_memory().unwrap();
        let plan = plan_of(vec![
            (CacheCategory::DirectX, r"C:\Users\U\AppData\Local\D3DSCache\a.bin", 10),
            (CacheCategory::DirectX, r"C:\Users\U\AppData\Local\D3DSCache\b.bin", 20),
            (CacheCategory::Nvidia, r"C:\Users\U\AppData\Local\NVIDIA\DXCache\n.bin", 5),
            (CacheCategory::WindowsTemp, r"C:\Users\U\AppData\Local\Temp\not-selected.tmp", 100),
        ]);
        let mut deleter = |_p: &Path| -> RecycleOutcome { RecycleOutcome::Recycled };
        let mut events: Vec<CacheProgress> = Vec::new();
        let mut progress = |p: CacheProgress| events.push(p);
        let res = clean_with(
            &plan,
            &ctx(),
            &[CacheCategory::DirectX, CacheCategory::Nvidia],
            9,
            &mut deleter,
            &mut progress,
            &db,
        );
        assert_eq!(events.len(), 3);
        assert!(events.iter().all(|e| e.files_total == 3));
        assert_eq!(events.iter().map(|e| e.files_done).collect::<Vec<_>>(), vec![1, 2, 3]);
        assert_eq!(events.iter().map(|e| e.bytes_done).collect::<Vec<_>>(), vec![10, 30, 35]);
        assert_eq!(events[0].category, CacheCategory::DirectX);
        assert_eq!(events[2].category, CacheCategory::Nvidia);
        let last = events.last().unwrap();
        assert_eq!(last.files_done, last.files_total);
        assert_eq!(last.bytes_done, res.bytes_freed);
    }

    #[test]
    fn real_clean_skips_missing_files_gracefully() {
        let db = Db::open_in_memory().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("D3DSCache");
        std::fs::create_dir_all(&root).unwrap();
        let missing = root.join("gone.bin");
        let ctx = CacheRoots {
            local_app_data: dir.path().to_path_buf(),
            temp: dir.path().join("Temp"),
            steam_root: None,
            steam_running: false,
            steam_appid: None,
            game_temp_dirs: vec![],
        };
        let plan = CachePlan {
            id: "t".into(),
            created_at: 1,
            entries: vec![CacheEntry {
                category: CacheCategory::DirectX,
                path: missing.to_string_lossy().into(),
                size: 10,
            }],
            skipped: vec![],
            total_bytes: 10,
            totals: BTreeMap::new(),
        };
        let mut progress = |_p: CacheProgress| {};
        let res = clean(&plan, &ctx, &[CacheCategory::DirectX], 42, &mut progress, &db);
        assert_eq!(res.files_deleted, 0);
        assert_eq!(res.files_skipped, 1);
        assert_eq!(res.bytes_freed, 0);
        assert_eq!(res.skipped.len(), 1);
        assert!(!res.skipped[0].reason.is_empty());
    }
}
