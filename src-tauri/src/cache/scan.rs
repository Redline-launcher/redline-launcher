//! Dry-run cache scanner: walks the cache roots for the enabled categories
//! and produces a `CachePlan` (entries to delete + skipped paths with reasons).

use crate::cache::categories::{roots_for, CacheCategory, CacheRoots};
use crate::cache::safety::{is_protected, validate_root};
use crate::db::settings::CacheToggles;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use walkdir::{DirEntry, WalkDir};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CacheEntry {
    pub category: CacheCategory,
    pub path: String,
    pub size: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CacheSkip {
    pub path: String,
    pub reason: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CategoryTotal {
    pub files: usize,
    pub bytes: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CachePlan {
    pub id: String,
    pub created_at: i64,
    pub entries: Vec<CacheEntry>,
    pub skipped: Vec<CacheSkip>,
    pub total_bytes: u64,
    pub totals: BTreeMap<CacheCategory, CategoryTotal>,
}

fn random_plan_id() -> String {
    let bytes: [u8; 8] = rand::random();
    let mut s = String::with_capacity(16);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// True for symlinks, junctions, and any other reparse point. Such entries are
/// never descended into and never treated as cache files.
fn is_reparse_like(entry: &DirEntry) -> bool {
    if entry.path_is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if let Ok(md) = std::fs::symlink_metadata(entry.path()) {
            if md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return true;
            }
        }
    }
    false
}

/// Scans the cache roots for all enabled categories. Pure filesystem read:
/// nothing is deleted. Missing roots are ignored silently; invalid/protected
/// roots and protected files are listed in `skipped`.
pub fn scan(ctx: &CacheRoots, toggles: &CacheToggles) -> CachePlan {
    let mut entries: Vec<CacheEntry> = Vec::new();
    let mut skipped: Vec<CacheSkip> = Vec::new();
    let mut totals: BTreeMap<CacheCategory, CategoryTotal> = BTreeMap::new();
    let mut total_bytes: u64 = 0;

    for cat in CacheCategory::ALL {
        if !toggles.enabled_for(cat) {
            continue;
        }
        for root in roots_for(cat, ctx) {
            if !root.path.exists() {
                continue;
            }
            if let Err(reason) = validate_root(&root.path) {
                skipped.push(CacheSkip {
                    path: root.path.to_string_lossy().to_string(),
                    reason,
                });
                continue;
            }
            let walker = WalkDir::new(&root.path)
                .follow_links(false)
                .into_iter()
                .filter_entry(|e| e.depth() == 0 || !is_reparse_like(e));
            for item in walker {
                let entry = match item {
                    Ok(e) => e,
                    Err(err) => {
                        if let Some(p) = err.path() {
                            skipped.push(CacheSkip {
                                path: p.to_string_lossy().to_string(),
                                reason: err.to_string(),
                            });
                        }
                        continue;
                    }
                };
                if !entry.file_type().is_file() {
                    continue;
                }
                let path = entry.path();
                let path_str = path.to_string_lossy().to_string();
                if is_protected(path) {
                    skipped.push(CacheSkip {
                        path: path_str,
                        reason: "protected location".to_string(),
                    });
                    continue;
                }
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                entries.push(CacheEntry {
                    category: cat,
                    path: path_str,
                    size,
                });
                total_bytes += size;
                let t = totals.entry(cat).or_insert(CategoryTotal {
                    files: 0,
                    bytes: 0,
                });
                t.files += 1;
                t.bytes += size;
            }
        }
    }

    CachePlan {
        id: random_plan_id(),
        created_at: chrono::Utc::now().timestamp(),
        entries,
        skipped,
        total_bytes,
        totals,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::categories::CacheRoots;
    use crate::db::settings::CacheToggles;

    fn toggles_without_steam() -> CacheToggles {
        let mut t = CacheToggles::default();
        t.steam = false;
        t.game_temp = false;
        t
    }

    #[test]
    fn scan_sums_only_enabled_categories_and_reports_missing_roots_silently() {
        let dir = tempfile::tempdir().unwrap();
        let lad = dir.path().join("Local");
        let temp = dir.path().join("Temp");
        std::fs::create_dir_all(lad.join("D3DSCache")).unwrap();
        std::fs::write(lad.join("D3DSCache").join("a.bin"), vec![0u8; 10]).unwrap();
        std::fs::create_dir_all(lad.join("D3DSCache").join("sub")).unwrap();
        std::fs::write(lad.join("D3DSCache").join("sub").join("b.bin"), vec![0u8; 20]).unwrap();
        std::fs::create_dir_all(lad.join("NVIDIA").join("DXCache")).unwrap();
        std::fs::write(lad.join("NVIDIA").join("DXCache").join("c.bin"), vec![0u8; 5]).unwrap();
        std::fs::create_dir_all(&temp).unwrap();
        std::fs::write(temp.join("d.tmp"), vec![0u8; 7]).unwrap();

        let ctx = CacheRoots {
            local_app_data: lad,
            temp,
            steam_root: None,
            steam_running: false,
            steam_appid: None,
            game_temp_dirs: vec![],
        };
        let mut toggles = toggles_without_steam();
        let plan = scan(&ctx, &toggles);

        assert_eq!(plan.entries.len(), 4, "got {plan:?}");
        assert_eq!(plan.total_bytes, 42);
        assert_eq!(
            plan.totals.get(&CacheCategory::Nvidia),
            Some(&CategoryTotal { files: 1, bytes: 5 })
        );
        assert_eq!(
            plan.totals.get(&CacheCategory::DirectX),
            Some(&CategoryTotal { files: 2, bytes: 30 })
        );
        assert_eq!(
            plan.totals.get(&CacheCategory::WindowsTemp),
            Some(&CategoryTotal { files: 1, bytes: 7 })
        );
        assert!(!plan.totals.contains_key(&CacheCategory::Amd));
        assert!(!plan.totals.contains_key(&CacheCategory::Steam));
        assert!(!plan.totals.contains_key(&CacheCategory::GameTemp));
        assert!(plan.skipped.is_empty(), "got {:?}", plan.skipped);
        assert_eq!(plan.id.len(), 16);
        assert!(plan.id.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(plan.created_at > 1_600_000_000);

        toggles.windows_temp = false;
        let plan2 = scan(&ctx, &toggles);
        assert_eq!(plan2.entries.len(), 3);
        assert_eq!(plan2.total_bytes, 35);
        assert!(!plan2.totals.contains_key(&CacheCategory::WindowsTemp));
    }

    #[test]
    fn scan_excludes_protected_files_into_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let lad = dir.path().join("Local");
        let d3d = lad.join("D3DSCache");
        std::fs::create_dir_all(d3d.join("screenshots")).unwrap();
        std::fs::create_dir_all(d3d.join("mods")).unwrap();
        std::fs::write(d3d.join("screenshots").join("keep.png"), vec![0u8; 11]).unwrap();
        std::fs::write(d3d.join("mods").join("x.bin"), vec![0u8; 12]).unwrap();
        std::fs::write(d3d.join("ok.bin"), vec![0u8; 13]).unwrap();

        let ctx = CacheRoots {
            local_app_data: lad,
            temp: dir.path().join("Temp"),
            steam_root: None,
            steam_running: false,
            steam_appid: None,
            game_temp_dirs: vec![],
        };
        let plan = scan(&ctx, &toggles_without_steam());
        let entry_paths: Vec<&str> = plan.entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(entry_paths.len(), 1, "got {entry_paths:?}");
        assert!(entry_paths[0].ends_with("ok.bin"));
        assert_eq!(plan.total_bytes, 13);
        assert_eq!(plan.skipped.len(), 2, "got {:?}", plan.skipped);
        assert!(plan.skipped.iter().any(|s| s.path.ends_with("keep.png")));
        assert!(plan.skipped.iter().any(|s| s.path.ends_with("x.bin")));
        assert!(plan.skipped.iter().all(|s| !s.reason.is_empty()));
    }

    #[test]
    fn scan_does_not_follow_junctions() {
        let dir = tempfile::tempdir().unwrap();
        let outside = dir.path().join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("outside.bin"), vec![0u8; 99]).unwrap();
        let lad = dir.path().join("Local");
        let d3d = lad.join("D3DSCache");
        std::fs::create_dir_all(&d3d).unwrap();
        std::fs::write(d3d.join("inside.bin"), vec![0u8; 3]).unwrap();
        let link = d3d.join("junction");
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        match status {
            Ok(s) if s.success() => {}
            _ => return, // junctions unavailable in this environment
        }

        let ctx = CacheRoots {
            local_app_data: lad,
            temp: dir.path().join("Temp"),
            steam_root: None,
            steam_running: false,
            steam_appid: None,
            game_temp_dirs: vec![],
        };
        let plan = scan(&ctx, &toggles_without_steam());
        assert!(
            !plan.entries.iter().any(|e| e.path.contains("outside.bin")),
            "junction was followed: {:?}",
            plan.entries
        );
        assert_eq!(plan.entries.len(), 1);
        assert!(plan.entries[0].path.ends_with("inside.bin"));
    }

    #[test]
    fn scan_rejects_a_protected_root_with_a_skip_entry() {
        let dir = tempfile::tempdir().unwrap();
        let docs = dir.path().join("Documents").join("cache");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(docs.join("a.bin"), vec![0u8; 4]).unwrap();
        let ctx = CacheRoots {
            local_app_data: dir.path().join("Local"),
            temp: dir.path().join("Temp"),
            steam_root: None,
            steam_running: false,
            steam_appid: None,
            game_temp_dirs: vec![docs.clone()],
        };
        let mut toggles = toggles_without_steam();
        toggles.game_temp = true;
        let plan = scan(&ctx, &toggles);
        assert!(plan.entries.is_empty(), "got {:?}", plan.entries);
        assert_eq!(plan.skipped.len(), 1);
        assert!(plan.skipped[0].path.to_lowercase().contains("documents"));
    }
}
