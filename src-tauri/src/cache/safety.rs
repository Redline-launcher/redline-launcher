//! Safety rules for the cache cleaner. Every candidate path is checked here
//! before it can be planned or deleted.

use std::path::{Component, Path};

/// Lowercase components equal to any of these are never deleted.
const PROTECTED_COMPONENTS: &[&str] = &["screenshots", "save", "saves", "savegames", "mods"];

/// File extensions that are never deleted (save files).
const PROTECTED_EXTENSIONS: &[&str] = &["sav", "save", "sfs", "slot"];

/// Normalized (lowercase, backslash-separated, no trailing separator) form of a path.
fn normalize(path: &Path) -> String {
    let s = path.to_string_lossy().replace('/', "\\").to_ascii_lowercase();
    s.trim_end_matches('\\').to_string()
}

/// True when `path` is, or lives inside, a location Redline must never touch:
/// game installs, Steam workshop content, user data folders, screenshots,
/// saves, and mods.
pub fn is_protected(path: &Path) -> bool {
    let norm = normalize(path);
    if norm.is_empty() {
        return false;
    }

    // Wrap in separators so segment-pair checks also match at the ends.
    let wrapped = format!("\\{norm}\\");
    const PROTECTED_PAIRS: &[&str] = &[
        "\\steamapps\\common\\",
        "\\steamapps\\workshop\\content\\",
        "\\userdata\\",
        "\\documents\\",
        "\\saved games\\",
        "\\appdata\\roaming\\",
        // System and application locations: never walked as cache roots.
        "\\windows\\",
        "\\program files\\",
        "\\program files (x86)\\",
        "\\programdata\\",
        "\\desktop\\",
        "\\downloads\\",
        "\\appdata\\local\\packages\\",
    ];
    if PROTECTED_PAIRS.iter().any(|pair| wrapped.contains(pair)) {
        return true;
    }

    if norm
        .split('\\')
        .any(|seg| PROTECTED_COMPONENTS.contains(&seg))
    {
        return true;
    }

    if let Some(ext) = Path::new(&norm).extension().and_then(|e| e.to_str()) {
        if PROTECTED_EXTENSIONS.contains(&ext) {
            return true;
        }
    }
    false
}

/// Rejects relative paths, drive roots, and any root that is (or is inside) a
/// protected location.
pub fn validate_root(root: &Path) -> Result<(), String> {
    if !root.is_absolute() {
        return Err(format!("cache root is not an absolute path: {}", root.display()));
    }
    // `C:\` (prefix + root) would walk the whole drive.
    if components_lower(root).len() <= 2 {
        return Err(format!("cache root cannot be a drive root: {}", root.display()));
    }
    if is_protected(root) {
        return Err(format!("cache root is a protected location: {}", root.display()));
    }
    Ok(())
}

/// Like `validate_root`, and additionally refuses a game temp folder that is
/// the game's install folder or one of its parents, so the cache cleaner can
/// never recycle the game itself. A cache subfolder inside the install folder
/// is allowed, since that is where many shader caches live.
pub fn validate_game_temp_dir(dir: &Path, game_dir: &Path) -> Result<(), String> {
    validate_root(dir)?;
    if path_is_under(game_dir, dir) {
        return Err(format!(
            "cache root contains the game folder: {}",
            dir.display()
        ));
    }
    Ok(())
}

/// Expands `%NAME%` environment references (`%LOCALAPPDATA%\Game\Cache`).
/// Unknown names are left as-is so nothing is silently dropped.
pub fn expand_env_vars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) if !after[..end].is_empty() => {
                let name = &after[..end];
                match std::env::var(name) {
                    Ok(value) => out.push_str(&value),
                    Err(_) => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Lowercased components with `.` removed and `..` resolved lexically (never
/// climbing above the prefix/root). The first entries keep prefix and root
/// components so `D:` and `D:\` never compare equal to `C:` / `C:\`.
fn components_lower(path: &Path) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut locked: usize = 0;
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if out.len() > locked {
                    out.pop();
                }
            }
            Component::Prefix(_) => {
                out.push(c.as_os_str().to_string_lossy().to_ascii_lowercase());
                locked = out.len();
            }
            Component::RootDir => {
                out.push("\\".to_string());
                locked = out.len();
            }
            Component::Normal(s) => out.push(s.to_string_lossy().to_ascii_lowercase()),
        }
    }
    out
}

/// Component-wise, case-insensitive "is `path` inside (or equal to) `root`".
/// `D3DSCache2\x` is not under `D3DSCache`, and `..` cannot escape the root.
pub fn path_is_under(path: &Path, root: &Path) -> bool {
    let p = components_lower(path);
    let r = components_lower(root);
    if r.is_empty() || p.len() < r.len() {
        return false;
    }
    p[..r.len()] == r[..]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn rejects_protected_locations() {
        let protected = [
            r"D:\Steam\steamapps\common\X\a.bin",
            r"D:\Steam\steamapps\workshop\content\440\x",
            r"D:\SteamLibrary\steamapps\workshop\temp\mods\x",
            r"C:\Users\U\Documents\tmp\a",
            r"C:\Users\U\Saved Games\G\a",
            r"C:\Users\U\AppData\Roaming\Spotify\a",
            r"C:\Games\Game\Screenshots\a.png",
            r"C:\Games\Game\Screenshots\a",
            r"C:\Games\Game\save\a",
            r"C:\Games\Game\saves\a",
            r"C:\Games\Game\MODS\a",
            r"C:\Windows\System32\x.dll",
            r"C:\Program Files\Game\x",
            r"C:\ProgramData\Game\x",
            r"C:\Users\U\Downloads\x",
            r"C:\Users\U\Desktop\x",
            r"C:\Cache\x.SAV",
            r"C:\Cache\x.save",
            r"C:\Cache\x.sfs",
            r"C:\Cache\x.slot",
            r"C:\Games\Game\screenshots",
        ];
        for p in protected {
            assert!(is_protected(Path::new(p)), "expected protected: {p}");
        }

        let allowed = [
            r"C:\Users\U\AppData\Local\Temp\a.tmp",
            r"C:\Users\U\AppData\Local\D3DSCache\ab\cd",
            r"C:\Users\U\AppData\Local\NVIDIA\DXCache\x",
            r"C:\Users\U\AppData\Local\Temp\mods_backup\a.bin",
            r"C:\Users\U\AppData\Local\Temp\saves2\a.bin",
            r"C:\Users\U\AppData\Local\Temp\x.sav.bak",
        ];
        for p in allowed {
            assert!(!is_protected(Path::new(p)), "expected allowed: {p}");
        }
    }

    #[test]
    fn validate_root_rejects_documents_and_relative_paths() {
        assert!(validate_root(Path::new(r"C:\Users\U\Documents\tmp")).is_err());
        assert!(validate_root(Path::new(r"C:\Users\U\Saved Games\G")).is_err());
        assert!(validate_root(Path::new(r"C:\Users\U\AppData\Roaming\Spotify")).is_err());
        assert!(validate_root(Path::new(r"D:\Steam\steamapps\common\X")).is_err());
        assert!(validate_root(Path::new(r"relative\temp")).is_err());
        assert!(validate_root(Path::new(r"Temp")).is_err());
        assert!(validate_root(Path::new(r"C:\")).is_err());
        assert!(validate_root(Path::new(r"C:\Windows\Temp")).is_err());
        assert!(validate_root(Path::new(r"C:\Program Files\Game")).is_err());
        assert!(validate_root(Path::new(r"C:\Users\U\AppData\Local\Temp")).is_ok());
        assert!(validate_root(Path::new(r"C:\Users\U\AppData\Local\D3DSCache")).is_ok());
        assert!(validate_root(Path::new(r"D:\SteamLibrary\steamapps\workshop\temp")).is_ok());
    }

    #[test]
    fn expand_env_vars_expands_known_names_and_keeps_unknown_ones() {
        let local = std::env::var("LOCALAPPDATA").unwrap();
        assert_eq!(
            expand_env_vars(r"%LOCALAPPDATA%\Game\Cache"),
            format!(r"{local}\Game\Cache")
        );
        assert_eq!(expand_env_vars(r"100%_done"), "100%_done");
        assert_eq!(
            expand_env_vars(r"%REDLINE_TEST_UNKNOWN_VAR%\x"),
            r"%REDLINE_TEST_UNKNOWN_VAR%\x"
        );
        assert_eq!(expand_env_vars(r"D:\plain"), r"D:\plain");
    }

    #[test]
    fn game_temp_dir_must_not_overlap_the_game_folder() {
        let game = Path::new(r"D:\Games\MyGame");
        assert!(validate_game_temp_dir(Path::new(r"D:\Games\MyGame\cache"), game).is_ok());
        assert!(validate_game_temp_dir(Path::new(r"D:\Games\MyGame"), game).is_err());
        assert!(validate_game_temp_dir(Path::new(r"D:\Games"), game).is_err());
        assert!(validate_game_temp_dir(Path::new(r"D:\"), game).is_err());
        assert!(validate_game_temp_dir(
            Path::new(r"C:\Users\U\AppData\Local\MyGame\Cache"),
            game
        )
        .is_ok());
    }

    #[test]
    fn path_is_under_is_component_wise() {
        let root = Path::new(r"C:\Users\U\AppData\Local\D3DSCache");
        assert!(path_is_under(root, root));
        assert!(path_is_under(
            Path::new(r"C:\Users\U\AppData\Local\D3DSCache\ab\cd.bin"),
            root
        ));
        assert!(path_is_under(
            Path::new(r"c:\users\u\appdata\local\d3dscache\AB\CD.BIN"),
            root
        ));
        assert!(!path_is_under(
            Path::new(r"C:\Users\U\AppData\Local\D3DSCache2\x"),
            root
        ));
        assert!(!path_is_under(
            Path::new(r"C:\Users\U\AppData\Local\D3DSCache\..\Other\x"),
            root
        ));
        assert!(!path_is_under(Path::new(r"D:\Users\U\AppData\Local\D3DSCache\x"), root));
        assert!(!path_is_under(Path::new(r"C:\Users\U\AppData\Local"), root));
        assert!(!path_is_under(Path::new(r"C:\Users\U\AppData\Local\D3DSCache\..\..\..\Windows\x"), root));
    }
}
