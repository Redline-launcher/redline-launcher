//! Steam import into the database.

use crate::db::games::{find_by_exe, upsert_game, NewGame};
use crate::db::Db;
use crate::library::add::detect_cover;
use crate::library::steam::{scan_steam, steam_root, SteamGame};
use anyhow::Result;
use serde::Serialize;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ScanSummary {
    pub found: usize,
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
}

pub fn import_steam_games(
    db: &Db,
    games: &[SteamGame],
    ignored_appids: &[String],
) -> Result<ScanSummary> {
    let mut summary = ScanSummary {
        found: games.len(),
        ..Default::default()
    };
    for g in games {
        if ignored_appids.iter().any(|a| a == &g.appid) {
            summary.skipped += 1;
            continue;
        }
        if g.exe_path.as_os_str().is_empty() {
            summary.skipped += 1;
            continue;
        }
        let exe = g.exe_path.to_string_lossy().to_string();
        let existing = db.with_conn(|conn| find_by_exe(conn, &exe))?;
        let cover = detect_cover(&g.install_dir).map(|p| p.to_string_lossy().to_string());
        let ng = NewGame {
            name: g.name.clone(),
            description: String::new(),
            exe_path: exe,
            args: String::new(),
            cover_path: cover,
            install_dir: Some(g.install_dir.to_string_lossy().to_string()),
            install_size: g.size_on_disk as i64,
            source: "steam".into(),
            external_id: Some(g.appid.clone()),
            temp_dirs: Vec::new(),
        };
        db.with_conn(|conn| upsert_game(conn, &ng))?;
        if existing.is_some() {
            summary.updated += 1;
        } else {
            summary.added += 1;
        }
    }
    Ok(summary)
}

pub fn scan_steam_into_db(db: &Db, ignored_appids: &[String]) -> Result<ScanSummary> {
    match steam_root() {
        None => Ok(ScanSummary::default()),
        Some(root) => {
            let games = scan_steam(&root);
            import_steam_games(db, &games, ignored_appids)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use std::path::PathBuf;

    fn steam_game(appid: &str, name: &str, exe: &str) -> SteamGame {
        SteamGame {
            appid: appid.into(),
            name: name.into(),
            install_dir: PathBuf::from(exe).parent().unwrap().to_path_buf(),
            exe_path: PathBuf::from(exe),
            size_on_disk: 1000,
        }
    }

    #[test]
    fn import_steam_is_idempotent_and_skips_ignored() {
        let db = Db::open_in_memory().unwrap();
        let games = vec![
            steam_game("10", "Alpha", r"C:\SteamLibrary\steamapps\common\Alpha\Alpha.exe"),
            steam_game("20", "Beta", r"C:\SteamLibrary\steamapps\common\Beta\Beta.exe"),
        ];

        let first = import_steam_games(&db, &games, &[]).unwrap();
        assert_eq!(first, ScanSummary { found: 2, added: 2, updated: 0, skipped: 0 });

        let second = import_steam_games(&db, &games, &[]).unwrap();
        assert_eq!(second, ScanSummary { found: 2, added: 0, updated: 2, skipped: 0 });

        let db2 = Db::open_in_memory().unwrap();
        let ignored = import_steam_games(&db2, &games, &["20".into()]).unwrap();
        assert_eq!(ignored, ScanSummary { found: 2, added: 1, updated: 0, skipped: 1 });
        assert_eq!(db2.with_conn(|c| crate::db::games::list_games(c)).unwrap().len(), 1);

        // Pre-existing manual row with the same exe keeps user-owned fields.
        let db3 = Db::open_in_memory().unwrap();
        let existing = db3
            .with_conn(|c| {
                crate::db::games::upsert_game(
                    c,
                    &crate::db::games::NewGame {
                        name: "My Alpha".into(),
                        description: "mine".into(),
                        exe_path: r"C:\SteamLibrary\steamapps\common\Alpha\Alpha.exe".into(),
                        args: "-dx12".into(),
                        cover_path: None,
                        install_dir: None,
                        install_size: 0,
                        source: "manual".into(),
                        external_id: None,
                        temp_dirs: vec![],
                    },
                )
            })
            .unwrap();
        let merged = import_steam_games(&db3, &games[..1], &[]).unwrap();
        assert_eq!(merged, ScanSummary { found: 1, added: 0, updated: 1, skipped: 0 });
        let loaded = db3.with_conn(|c| crate::db::games::get_game(c, existing.id)).unwrap();
        assert_eq!(loaded.args, "-dx12");
        assert_eq!(loaded.description, "mine");
        assert_eq!(loaded.name, "Alpha");
    }
}
