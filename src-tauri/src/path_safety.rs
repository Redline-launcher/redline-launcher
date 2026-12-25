//! Component-wise path containment and `%VAR%` expansion.

use std::path::{Component, Path};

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
pub fn path_is_under(path: &Path, root: &Path) -> bool {
    let p = components_lower(path);
    let r = components_lower(root);
    if r.is_empty() || p.len() < r.len() {
        return false;
    }
    p[..r.len()] == r[..]
}

/// Expands `%NAME%` environment references; unknown names are left as-is.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_is_under_is_component_wise() {
        let root = Path::new(r"C:\Users\U\AppData\Local\D3DSCache");
        assert!(path_is_under(root, root));
        assert!(path_is_under(
            Path::new(r"c:\users\u\appdata\local\d3dscache\AB\CD.BIN"),
            root
        ));
        assert!(!path_is_under(
            Path::new(r"C:\Users\U\AppData\Local\D3DSCache2\x"),
            root
        ));
        assert!(!path_is_under(Path::new(r"D:\Users\U\AppData\Local\D3DSCache\x"), root));
    }

    #[test]
    fn expand_env_vars_expands_known_names_and_keeps_unknown_ones() {
        let local = std::env::var("LOCALAPPDATA").unwrap();
        assert_eq!(
            expand_env_vars(r"%LOCALAPPDATA%\Game\Cache"),
            format!(r"{local}\Game\Cache")
        );
        assert_eq!(expand_env_vars(r"100%_done"), "100%_done");
    }
}
