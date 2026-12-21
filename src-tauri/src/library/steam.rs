//! Steam library reading: library folders, app manifests, and exe heuristics.

use crate::library::vdf::Vdf;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Clone, Debug, PartialEq)]
pub struct SteamApp {
    pub appid: String,
    pub name: String,
    pub installdir: String,
    pub size_on_disk: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SteamGame {
    pub appid: String,
    pub name: String,
    pub install_dir: PathBuf,
    pub exe_path: PathBuf,
    pub size_on_disk: u64,
}

const EXCLUDED_EXE: &[&str] = &[
    "unins", "vcredist", "vc_redist", "dxsetup", "dxwebsetup", "dotnet", "oalinst",
    "prereq", "easyanticheat", "battleye", "crash", "redist", "setup", "install",
];

const EXCLUDED_DIRS: &[&str] = &[
    "_commonredist", "redist", "support", "tools", "engine", "directx", "easyanticheat",
    "battleye", "installers",
];

/// Library roots from `libraryfolders.vdf` (not yet joined with `steamapps`).
pub fn parse_library_folders(text: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let vdf = match Vdf::parse(text) {
        Ok(v) => v,
        Err(_) => return out,
    };
    let folders = match vdf.get("libraryfolders") {
        Some(f) => f,
        None => return out,
    };
    if let Vdf::Obj(entries) = folders {
        for (_key, entry) in entries {
            if let Some(path) = entry.get("path").and_then(|p| p.as_str()) {
                let path = path.trim();
                if !path.is_empty() {
                    out.push(PathBuf::from(path));
                }
            }
        }
    }
    out
}

/// Parses `appmanifest_<id>.acf`. Requires appid, name, and installdir.
pub fn parse_appmanifest(text: &str) -> Option<SteamApp> {
    let vdf = Vdf::parse(text).ok()?;
    let st = vdf.get("appstate")?;
    let appid = st.get("appid")?.as_str()?.trim().to_string();
    let name = st.get("name")?.as_str()?.trim().to_string();
    let installdir = st.get("installdir")?.as_str()?.trim().to_string();
    if appid.is_empty() || name.is_empty() || installdir.is_empty() {
        return None;
    }
    let size_on_disk = st
        .get("sizeondisk")
        .and_then(|v| v.as_str())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0);
    Some(SteamApp {
        appid,
        name,
        installdir,
        size_on_disk,
    })
}

fn norm_name(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Picks the most likely game executable under `install_dir`: skips
/// installers/redistributables/helper folders, prefers an exe whose name
/// matches the game or its install folder, then the largest file.
pub fn find_game_exe(install_dir: &Path, name: &str) -> Option<PathBuf> {
    if !install_dir.is_dir() {
        return None;
    }
    let folder_norm = install_dir
        .file_name()
        .map(|f| norm_name(&f.to_string_lossy()))
        .unwrap_or_default();
    let game_norm = norm_name(name);
    let mut best: Option<(u8, u64, PathBuf)> = None;
    let walker = WalkDir::new(install_dir)
        .max_depth(3)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 {
                return true;
            }
            if e.file_type().is_dir() {
                let n = e.file_name().to_string_lossy().to_ascii_lowercase();
                !EXCLUDED_DIRS.contains(&n.as_str())
            } else {
                true
            }
        });
    for entry in walker.flatten() {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let is_exe = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("exe"))
            .unwrap_or(false);
        if !is_exe {
            continue;
        }
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if EXCLUDED_EXE.iter().any(|bad| stem.contains(bad)) {
            continue;
        }
        let stem_norm = norm_name(&stem);
        let name_match =
            !stem_norm.is_empty() && (stem_norm == folder_norm || stem_norm == game_norm);
        let priority = if name_match { 0u8 } else { 1u8 };
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let candidate = (priority, size, path.to_path_buf());
        let better = match &best {
            None => true,
            Some((bp, bs, bpath)) => {
                candidate.0 < *bp
                    || (candidate.0 == *bp
                        && (candidate.1 > *bs
                            || (candidate.1 == *bs && candidate.2 < *bpath)))
            }
        };
        if better {
            best = Some(candidate);
        }
    }
    best.map(|(_, _, p)| p)
}

/// Steam root from `HKCU\Software\Valve\Steam\SteamPath`.
pub fn steam_root() -> Option<PathBuf> {
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let subkey = w!("Software\\Valve\\Steam");
    let value = w!("SteamPath");
    let mut size: u32 = 0;
    let st = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey,
            value,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
    };
    if st != ERROR_SUCCESS || size == 0 {
        return None;
    }
    let mut buf = vec![0u16; (size as usize).div_ceil(2)];
    let st = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey,
            value,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    if st != ERROR_SUCCESS {
        return None;
    }
    let n = ((size as usize) / 2).min(buf.len());
    let s = String::from_utf16_lossy(&buf[..n]);
    let s = s.trim_end_matches('\0').trim();
    if s.is_empty() {
        None
    } else {
        Some(PathBuf::from(s.replace('/', "\\")))
    }
}

/// Scans the Steam root and every library in `libraryfolders.vdf`.
pub fn scan_steam(root: &Path) -> Vec<SteamGame> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut seen_roots: HashSet<String> = HashSet::new();
    let lf = root.join("steamapps").join("libraryfolders.vdf");
    if let Ok(text) = std::fs::read_to_string(&lf) {
        for p in parse_library_folders(&text) {
            let key = p.to_string_lossy().to_ascii_lowercase();
            if seen_roots.insert(key) {
                roots.push(p);
            }
        }
    }
    let root_key = root.to_string_lossy().to_ascii_lowercase();
    if seen_roots.insert(root_key) {
        roots.insert(0, root.to_path_buf());
    }

    let mut games = Vec::new();
    let mut seen_appids: HashSet<String> = HashSet::new();
    for r in roots {
        let steamapps = r.join("steamapps");
        let rd = match std::fs::read_dir(&steamapps) {
            Ok(rd) => rd,
            Err(_) => continue,
        };
        for ent in rd.flatten() {
            let fname = ent.file_name().to_string_lossy().to_string();
            let lower = fname.to_ascii_lowercase();
            if !lower.starts_with("appmanifest_") || !lower.ends_with(".acf") {
                continue;
            }
            let text = match std::fs::read_to_string(ent.path()) {
                Ok(t) => t,
                Err(_) => continue,
            };
            let app = match parse_appmanifest(&text) {
                Some(a) => a,
                None => continue,
            };
            if !seen_appids.insert(app.appid.clone()) {
                continue;
            }
            let install_dir = steamapps.join("common").join(&app.installdir);
            let exe = match find_game_exe(&install_dir, &app.name) {
                Some(e) => e,
                None => continue,
            };
            games.push(SteamGame {
                appid: app.appid,
                name: app.name,
                install_dir,
                exe_path: exe,
                size_on_disk: app.size_on_disk,
            });
        }
    }
    games.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.appid.cmp(&b.appid))
    });
    games
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    #[test]
    fn parses_library_folders_with_escaped_windows_paths() {
        let text = r#"
"libraryfolders"
{
    "0"
    {
        "path"        "C:\\Program Files (x86)\\Steam"
        "label"       ""
        "apps"
        {
            "228980"  "123"
        }
    }
    "1"
    {
        "path"        "D:\\SteamLibrary"
        "apps"
        {
            "570"  "123"
        }
    }
}
"#;
        assert_eq!(
            parse_library_folders(text),
            vec![
                PathBuf::from(r"C:\Program Files (x86)\Steam"),
                PathBuf::from(r"D:\SteamLibrary"),
            ]
        );
    }

    #[test]
    fn parses_appmanifest_fields() {
        let text = r#"
"AppState"
{
    "appid"      "570"
    "Universe"   "1"
    "name"       "Dota 2"
    "installdir" "dota 2 beta"
    "SizeOnDisk" "51234567890"
}
"#;
        let app = parse_appmanifest(text).expect("app");
        assert_eq!(
            app,
            SteamApp {
                appid: "570".into(),
                name: "Dota 2".into(),
                installdir: "dota 2 beta".into(),
                size_on_disk: 51_234_567_890,
            }
        );
        let no_name = r#""AppState" { "appid" "1" "installdir" "x" "SizeOnDisk" "5" }"#;
        assert!(parse_appmanifest(no_name).is_none());
        assert!(parse_appmanifest("garbage {{{").is_none());
    }

    #[test]
    fn find_game_exe_skips_redist_and_picks_folder_match() {
        let dir = tempfile::tempdir().unwrap();
        let hades = dir.path().join("Hades");
        std::fs::create_dir_all(hades.join("_CommonRedist").join("vcredist")).unwrap();
        std::fs::write(hades.join("Hades.exe"), vec![0u8; 40]).unwrap();
        std::fs::write(hades.join("UnityCrashHandler64.exe"), vec![0u8; 400]).unwrap();
        std::fs::write(hades.join("unins000.exe"), vec![0u8; 300]).unwrap();
        std::fs::write(hades.join("_CommonRedist").join("vcredist").join("vc_redist.x64.exe"), vec![0u8; 900]).unwrap();
        let found = find_game_exe(&hades, "Hades").expect("exe");
        assert_eq!(found, hades.join("Hades.exe"));

        let e = dir.path().join("Elden Ring");
        std::fs::create_dir_all(e.join("Game")).unwrap();
        std::fs::write(e.join("Game").join("eldenring.exe"), vec![0u8; 40]).unwrap();
        std::fs::write(e.join("start_protected_game.exe"), vec![0u8; 400]).unwrap();
        assert_eq!(find_game_exe(&e, "Elden Ring"), Some(e.join("Game").join("eldenring.exe")));

        let mystery = dir.path().join("Mystery Game");
        std::fs::create_dir_all(&mystery).unwrap();
        std::fs::write(mystery.join("alpha.exe"), vec![0u8; 10]).unwrap();
        std::fs::write(mystery.join("beta.exe"), vec![0u8; 500]).unwrap();
        std::fs::write(mystery.join("readme.txt"), vec![0u8; 5000]).unwrap();
        assert_eq!(find_game_exe(&mystery, "Completely Different"), Some(mystery.join("beta.exe")));

        let empty = dir.path().join("Nothing");
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::write(empty.join("unins000.exe"), vec![0u8; 10]).unwrap();
        assert_eq!(find_game_exe(&empty, "Nothing"), None);
        let _ = Path::new("x");
    }

    #[test]
    fn scan_steam_reads_all_libraries() {
        let root = tempfile::tempdir().unwrap();
        let lib2 = tempfile::tempdir().unwrap();

        // Library 1 (root)
        let apps1 = root.path().join("steamapps");
        std::fs::create_dir_all(apps1.join("common").join("GameOne")).unwrap();
        std::fs::write(apps1.join("common").join("GameOne").join("GameOne.exe"), b"x").unwrap();
        std::fs::write(
            apps1.join("appmanifest_100.acf"),
            r#""AppState" { "appid" "100" "name" "Game One" "installdir" "GameOne" "SizeOnDisk" "111" }"#,
        )
        .unwrap();
        // Library 2
        let apps2 = lib2.path().join("steamapps");
        std::fs::create_dir_all(apps2.join("common").join("GameTwo")).unwrap();
        std::fs::write(apps2.join("common").join("GameTwo").join("game_two.exe"), b"x").unwrap();
        std::fs::write(
            apps2.join("appmanifest_200.acf"),
            r#""AppState" { "appid" "200" "name" "Game Two" "installdir" "GameTwo" "SizeOnDisk" "222" }"#,
        )
        .unwrap();

        let esc = |p: &std::path::Path| p.to_string_lossy().replace('\\', "\\\\");
        let lf = format!(
            "\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" }} \"1\" {{ \"path\" \"{}\" }} }}",
            esc(root.path()),
            esc(lib2.path())
        );
        std::fs::write(apps1.join("libraryfolders.vdf"), lf).unwrap();

        let games = scan_steam(root.path());
        assert_eq!(games.len(), 2, "got {games:?}");
        let g1 = games.iter().find(|g| g.appid == "100").expect("app 100");
        assert_eq!(g1.exe_path, apps1.join("common").join("GameOne").join("GameOne.exe"));
        assert_eq!(g1.size_on_disk, 111);
        let g2 = games.iter().find(|g| g.appid == "200").expect("app 200");
        assert_eq!(g2.exe_path, apps2.join("common").join("GameTwo").join("game_two.exe"));
    }
}
