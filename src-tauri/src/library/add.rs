//! Manual game add: name derivation, install size, cover detection.

use crate::db::games::{upsert_game, Game, NewGame};
use crate::db::Db;
use crate::win::fileinfo::file_description;
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Display name for an exe: the file description when non-empty, otherwise a
/// prettified file stem (`hollow_knight` -> `Hollow Knight`, `eldenring` ->
/// `Eldenring`, `HalfLife2` -> `Half Life 2`).
pub fn default_name_from(exe: &Path, file_description: Option<&str>) -> String {
    if let Some(d) = file_description {
        let d = d.trim();
        if !d.is_empty() {
            return d.to_string();
        }
    }
    let stem = exe
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    pretty_stem(&stem)
}

fn pretty_stem(stem: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    for part in stem.split(|c: char| c == '_' || c == '-' || c.is_whitespace() || c == '.') {
        if part.is_empty() {
            continue;
        }
        words.extend(split_camel(part));
    }
    words
        .into_iter()
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => {
                    if w.chars().count() > 1 && w.chars().all(|c| !c.is_lowercase()) {
                        w
                    } else {
                        let mut s = String::new();
                        s.extend(first.to_uppercase());
                        s.push_str(chars.as_str());
                        s
                    }
                }
                None => w,
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn split_camel(part: &str) -> Vec<String> {
    let chars: Vec<char> = part.chars().collect();
    let mut out = Vec::new();
    if chars.is_empty() {
        return out;
    }
    let mut start = 0usize;
    for i in 1..chars.len() {
        let prev = chars[i - 1];
        let cur = chars[i];
        let next_lower = chars.get(i + 1).map(|c| c.is_lowercase()).unwrap_or(false);
        let boundary = (prev.is_lowercase() && cur.is_uppercase())
            || (prev.is_uppercase() && cur.is_uppercase() && next_lower)
            || (prev.is_alphabetic() && cur.is_numeric())
            || (prev.is_numeric() && cur.is_alphabetic());
        if boundary {
            out.push(chars[start..i].iter().collect());
            start = i;
        }
    }
    out.push(chars[start..].iter().collect());
    out
}

/// Sum of file sizes up to `max_depth` levels below `dir` (files directly in
/// `dir` are depth 1). Reparse points/symlinks are not followed.
pub fn dir_size(dir: &Path, max_depth: u32) -> u64 {
    let mut total = 0u64;
    let walker = WalkDir::new(dir)
        .max_depth(max_depth as usize)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !e.path_is_symlink());
    for entry in walker.flatten() {
        if entry.depth() == 0 || !entry.file_type().is_file() {
            continue;
        }
        if let Ok(md) = entry.metadata() {
            total += md.len();
        }
    }
    total
}

/// First existing cover candidate directly inside `install_dir`.
pub fn detect_cover(install_dir: &Path) -> Option<PathBuf> {
    const CANDIDATES: &[&str] = &[
        "cover.jpg", "cover.jpeg", "cover.png", "cover.webp", "folder.jpg", "folder.png",
        "header.jpg", "header.png",
    ];
    for name in CANDIDATES {
        let p = install_dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// Adds (or refreshes) a game from a manually picked `.exe`.
pub fn add_game_from_path(db: &Db, exe: &Path) -> Result<Game> {
    let is_exe_ext = exe
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("exe"))
        .unwrap_or(false);
    if !is_exe_ext {
        bail!("not an .exe file: {}", exe.display());
    }
    let meta = std::fs::metadata(exe).with_context(|| format!("reading {}", exe.display()))?;
    if !meta.is_file() {
        bail!("not a file: {}", exe.display());
    }
    let install_dir = exe.parent().map(|p| p.to_path_buf());
    let desc = file_description(exe).unwrap_or_default();
    let name = default_name_from(exe, if desc.is_empty() { None } else { Some(&desc) });
    let size = install_dir
        .as_ref()
        .map(|d| dir_size(d, 2) as i64)
        .unwrap_or(0);
    let cover = install_dir
        .as_ref()
        .and_then(|d| detect_cover(d))
        .map(|p| p.to_string_lossy().to_string());
    let ng = NewGame {
        name,
        description: desc,
        exe_path: exe.to_string_lossy().to_string(),
        args: String::new(),
        cover_path: cover,
        install_dir: install_dir.map(|d| d.to_string_lossy().to_string()),
        install_size: size,
        source: "manual".into(),
        external_id: None,
        temp_dirs: Vec::new(),
    };
    db.with_conn(|conn| upsert_game(conn, &ng))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    #[test]
    fn default_name_prefers_file_description_then_pretty_stem() {
        assert_eq!(
            default_name_from(Path::new(r"C:\Games\hollow_knight.exe"), Some("Hollow Knight")),
            "Hollow Knight"
        );
        assert_eq!(
            default_name_from(Path::new(r"C:\Games\hollow_knight.exe"), None),
            "Hollow Knight"
        );
        assert_eq!(
            default_name_from(Path::new(r"C:\Games\eldenring.exe"), Some("  ")),
            "Eldenring"
        );
        assert_eq!(
            default_name_from(Path::new(r"C:\Games\HalfLife2.exe"), None),
            "Half Life 2"
        );
        assert_eq!(
            default_name_from(Path::new(r"C:\Games\DOOM.EXE"), None),
            "DOOM"
        );
    }

    #[test]
    fn dir_size_sums_files_within_depth() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.bin"), vec![0u8; 100]).unwrap();
        std::fs::create_dir_all(dir.path().join("sub")).unwrap();
        std::fs::write(dir.path().join("sub").join("b.bin"), vec![0u8; 200]).unwrap();
        std::fs::create_dir_all(dir.path().join("a").join("b").join("c")).unwrap();
        std::fs::write(dir.path().join("a").join("b").join("c").join("deep.bin"), vec![0u8; 50]).unwrap();
        assert_eq!(dir_size(dir.path(), 2), 300);
        assert_eq!(dir_size(dir.path(), 4), 350);
    }

    #[test]
    fn detect_cover_picks_first_known_image() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(detect_cover(dir.path()), None);
        std::fs::write(dir.path().join("folder.jpg"), b"x").unwrap();
        std::fs::write(dir.path().join("cover.png"), b"x").unwrap();
        assert_eq!(detect_cover(dir.path()), Some(dir.path().join("cover.png")));
    }

    #[test]
    fn add_game_from_path_rejects_non_exe_and_missing() {
        let db = Db::open_in_memory().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let txt = dir.path().join("notes.txt");
        std::fs::write(&txt, b"x").unwrap();
        assert!(add_game_from_path(&db, &txt).is_err());
        assert!(add_game_from_path(&db, Path::new(&dir.path().join("missing.exe"))).is_err());
        let _ = PathBuf::new();
    }

    #[test]
    fn add_game_from_path_adds_a_manual_game() {
        let db = Db::open_in_memory().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let game_dir = dir.path().join("My_Game");
        std::fs::create_dir_all(&game_dir).unwrap();
        let exe = game_dir.join("my_game.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        std::fs::write(game_dir.join("data.pak"), vec![0u8; 1234]).unwrap();
        std::fs::write(game_dir.join("cover.jpg"), b"img").unwrap();
        let g = add_game_from_path(&db, &exe).unwrap();
        assert_eq!(g.name, "My Game");
        assert_eq!(g.source, "manual");
        assert_eq!(g.install_size, 2 + 1234 + 3);
        assert_eq!(g.cover_path.as_deref(), Some(game_dir.join("cover.jpg").to_string_lossy().as_ref()));
        assert_eq!(g.install_dir.as_deref(), Some(game_dir.to_string_lossy().as_ref()));
    }
}
