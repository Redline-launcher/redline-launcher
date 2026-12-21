//! Cache categories shared between settings, scanner, and cleaner.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum CacheCategory {
    #[serde(rename = "directx")]
    DirectX,
    Nvidia,
    Amd,
    Steam,
    WindowsTemp,
    GameTemp,
}

impl CacheCategory {
    /// All categories in display order.
    pub const ALL: [CacheCategory; 6] = [
        CacheCategory::DirectX,
        CacheCategory::Nvidia,
        CacheCategory::Amd,
        CacheCategory::Steam,
        CacheCategory::WindowsTemp,
        CacheCategory::GameTemp,
    ];

    /// The stable JSON / settings key for this category.
    pub fn as_str(self) -> &'static str {
        match self {
            CacheCategory::DirectX => "directx",
            CacheCategory::Nvidia => "nvidia",
            CacheCategory::Amd => "amd",
            CacheCategory::Steam => "steam",
            CacheCategory::WindowsTemp => "windows_temp",
            CacheCategory::GameTemp => "game_temp",
        }
    }
}

/// Environment facts the scanner needs to resolve cache roots.
#[derive(Clone, Debug, Default)]
pub struct CacheRoots {
    pub local_app_data: PathBuf,
    pub temp: PathBuf,
    pub steam_root: Option<PathBuf>,
    pub steam_running: bool,
    pub steam_appid: Option<String>,
    pub game_temp_dirs: Vec<PathBuf>,
}

/// One directory that belongs to a cache category.
#[derive(Clone, Debug, PartialEq)]
pub struct CacheRoot {
    pub path: PathBuf,
    pub recursive: bool,
}

fn recursive(path: PathBuf) -> CacheRoot {
    CacheRoot {
        path,
        recursive: true,
    }
}

/// Resolves the cache roots for `cat`. Pure: performs no filesystem checks.
pub fn roots_for(cat: CacheCategory, ctx: &CacheRoots) -> Vec<CacheRoot> {
    match cat {
        CacheCategory::DirectX => vec![recursive(ctx.local_app_data.join("D3DSCache"))],
        CacheCategory::Nvidia => vec![
            recursive(ctx.local_app_data.join("NVIDIA").join("DXCache")),
            recursive(ctx.local_app_data.join("NVIDIA").join("GLCache")),
        ],
        CacheCategory::Amd => vec![
            recursive(ctx.local_app_data.join("AMD").join("DxCache")),
            recursive(ctx.local_app_data.join("AMD").join("GLCache")),
            recursive(ctx.local_app_data.join("AMD").join("DxcCache")),
        ],
        CacheCategory::Steam => {
            // Never touch a Steam library while Steam is running, and never
            // touch `workshop/content` (subscribed items) - only `temp` and the
            // in-flight download folder for the given appid.
            if ctx.steam_running {
                return Vec::new();
            }
            let Some(root) = &ctx.steam_root else {
                return Vec::new();
            };
            let steamapps = root.join("steamapps");
            let mut roots = vec![recursive(steamapps.join("workshop").join("temp"))];
            if let Some(appid) = &ctx.steam_appid {
                let appid = appid.trim();
                if !appid.is_empty() && appid.chars().all(|c| c.is_ascii_digit()) {
                    roots.push(recursive(steamapps.join("downloading").join(appid)));
                }
            }
            roots
        }
        CacheCategory::WindowsTemp => vec![recursive(ctx.temp.clone())],
        CacheCategory::GameTemp => ctx.game_temp_dirs.iter().cloned().map(recursive).collect(),
    }
}

/// Builds `CacheRoots` from `LOCALAPPDATA` and `TEMP`, plus the caller-supplied
/// Steam and game-temp facts.
pub fn roots_from_env(
    steam_root: Option<PathBuf>,
    steam_running: bool,
    steam_appid: Option<String>,
    game_temp_dirs: Vec<PathBuf>,
) -> CacheRoots {
    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_default();
    let temp = std::env::var_os("TEMP")
        .or_else(|| std::env::var_os("TMP"))
        .map(PathBuf::from)
        .unwrap_or_default();
    CacheRoots {
        local_app_data,
        temp,
        steam_root,
        steam_running,
        steam_appid,
        game_temp_dirs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_ctx() -> CacheRoots {
        CacheRoots {
            local_app_data: PathBuf::from(r"C:\Users\U\AppData\Local"),
            temp: PathBuf::from(r"C:\Users\U\AppData\Local\Temp"),
            steam_root: None,
            steam_running: false,
            steam_appid: None,
            game_temp_dirs: vec![],
        }
    }

    fn paths(roots: Vec<CacheRoot>) -> Vec<String> {
        roots
            .into_iter()
            .map(|r| r.path.to_string_lossy().to_string())
            .collect()
    }

    #[test]
    fn directx_nvidia_amd_roots_match_spec() {
        let ctx = base_ctx();
        let dx = roots_for(CacheCategory::DirectX, &ctx);
        assert_eq!(paths(dx.clone()), vec![r"C:\Users\U\AppData\Local\D3DSCache"]);
        assert!(dx[0].recursive);
        assert_eq!(
            paths(roots_for(CacheCategory::Nvidia, &ctx)),
            vec![
                r"C:\Users\U\AppData\Local\NVIDIA\DXCache",
                r"C:\Users\U\AppData\Local\NVIDIA\GLCache",
            ]
        );
        assert_eq!(
            paths(roots_for(CacheCategory::Amd, &ctx)),
            vec![
                r"C:\Users\U\AppData\Local\AMD\DxCache",
                r"C:\Users\U\AppData\Local\AMD\GLCache",
                r"C:\Users\U\AppData\Local\AMD\DxcCache",
            ]
        );
        assert!(roots_for(CacheCategory::Nvidia, &ctx).iter().all(|r| r.recursive));
        let wt = roots_for(CacheCategory::WindowsTemp, &ctx);
        assert_eq!(paths(wt.clone()), vec![r"C:\Users\U\AppData\Local\Temp"]);
        assert!(wt[0].recursive);
    }

    #[test]
    fn steam_roots_empty_when_steam_running_or_no_root() {
        let mut ctx = base_ctx();
        assert!(roots_for(CacheCategory::Steam, &ctx).is_empty());

        ctx.steam_root = Some(PathBuf::from(r"D:\SteamLibrary"));
        ctx.steam_running = true;
        ctx.steam_appid = Some("440".into());
        assert!(roots_for(CacheCategory::Steam, &ctx).is_empty());

        ctx.steam_running = false;
        assert_eq!(
            paths(roots_for(CacheCategory::Steam, &ctx)),
            vec![
                r"D:\SteamLibrary\steamapps\workshop\temp",
                r"D:\SteamLibrary\steamapps\downloading\440",
            ]
        );

        ctx.steam_appid = None;
        assert_eq!(
            paths(roots_for(CacheCategory::Steam, &ctx)),
            vec![r"D:\SteamLibrary\steamapps\workshop\temp"]
        );

        // A non-numeric appid is ignored (never allow path traversal).
        ctx.steam_appid = Some(r"..\..\workshop\content\440".into());
        assert_eq!(
            paths(roots_for(CacheCategory::Steam, &ctx)),
            vec![r"D:\SteamLibrary\steamapps\workshop\temp"]
        );

        // `workshop/content` must never appear in any result.
        for appid in [None, Some("440".to_string())] {
            ctx.steam_appid = appid;
            for root in roots_for(CacheCategory::Steam, &ctx) {
                assert!(!root.path.to_string_lossy().to_ascii_lowercase().contains("content"));
            }
        }
    }

    #[test]
    fn game_temp_roots_are_the_given_dirs() {
        let mut ctx = base_ctx();
        ctx.game_temp_dirs = vec![
            PathBuf::from(r"D:\Games\A\temp"),
            PathBuf::from(r"D:\Games\B\cache"),
        ];
        let roots = roots_for(CacheCategory::GameTemp, &ctx);
        assert_eq!(paths(roots.clone()), vec![r"D:\Games\A\temp", r"D:\Games\B\cache"]);
        assert!(roots.iter().all(|r| r.recursive));
        ctx.game_temp_dirs.clear();
        assert!(roots_for(CacheCategory::GameTemp, &ctx).is_empty());
    }

    #[test]
    fn roots_from_env_uses_localappdata_and_temp() {
        let roots = roots_from_env(
            Some(PathBuf::from(r"D:\Steam")),
            true,
            Some("440".into()),
            vec![PathBuf::from(r"D:\Games\A\temp")],
        );
        assert_eq!(roots.steam_root, Some(PathBuf::from(r"D:\Steam")));
        assert!(roots.steam_running);
        assert_eq!(roots.steam_appid.as_deref(), Some("440"));
        assert_eq!(roots.game_temp_dirs, vec![PathBuf::from(r"D:\Games\A\temp")]);
        assert!(!roots.local_app_data.as_os_str().is_empty());
        assert!(!roots.temp.as_os_str().is_empty());
    }
}
