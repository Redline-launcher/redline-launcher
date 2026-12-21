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

/// Rejects relative paths and any root that is (or is inside) a protected location.
pub fn validate_root(root: &Path) -> Result<(), String> {
    if !root.is_absolute() {
        return Err(format!("cache root is not an absolute path: {}", root.display()));
    }
    if is_protected(root) {
        return Err(format!("cache root is a protected location: {}", root.display()));
    }
    Ok(())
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
        assert!(validate_root(Path::new(r"C:\Users\U\AppData\Local\Temp")).is_ok());
        assert!(validate_root(Path::new(r"C:\Users\U\AppData\Local\D3DSCache")).is_ok());
        assert!(validate_root(Path::new(r"D:\SteamLibrary\steamapps\workshop\temp")).is_ok());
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
