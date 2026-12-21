//! Cache cleaner: categories, safety rules, dry-run scanner, and cleaner.

pub mod categories;
pub mod clean;
pub mod safety;
pub mod scan;

pub use categories::{CacheCategory, CacheRoots};

/// Parses a category key as used in settings / the frontend.
pub fn parse_category(s: &str) -> Option<CacheCategory> {
    CacheCategory::ALL
        .into_iter()
        .find(|c| c.as_str() == s)
}

/// Builds [`CacheRoots`] from the process environment plus the supplied facts.
pub fn env_roots(
    steam_root: Option<std::path::PathBuf>,
    steam_running: bool,
    steam_appid: Option<String>,
    game_temp_dirs: Vec<std::path::PathBuf>,
) -> CacheRoots {
    categories::roots_from_env(steam_root, steam_running, steam_appid, game_temp_dirs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_category_accepts_exact_snake_case_names() {
        assert_eq!(parse_category("directx"), Some(CacheCategory::DirectX));
        assert_eq!(parse_category("nvidia"), Some(CacheCategory::Nvidia));
        assert_eq!(parse_category("amd"), Some(CacheCategory::Amd));
        assert_eq!(parse_category("steam"), Some(CacheCategory::Steam));
        assert_eq!(parse_category("windows_temp"), Some(CacheCategory::WindowsTemp));
        assert_eq!(parse_category("game_temp"), Some(CacheCategory::GameTemp));
        assert_eq!(parse_category("DirectX"), None);
        assert_eq!(parse_category(""), None);
        assert_eq!(parse_category("steam_workshop"), None);
    }

    #[test]
    fn category_json_names_are_exact() {
        let names: Vec<String> = CacheCategory::ALL
            .iter()
            .map(|c| serde_json::to_string(c).unwrap())
            .collect();
        assert_eq!(
            names,
            vec![
                "\"directx\"",
                "\"nvidia\"",
                "\"amd\"",
                "\"steam\"",
                "\"windows_temp\"",
                "\"game_temp\"",
            ]
        );
        for c in CacheCategory::ALL {
            assert_eq!(parse_category(c.as_str()), Some(c));
        }
    }
}
