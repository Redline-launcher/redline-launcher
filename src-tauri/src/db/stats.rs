//! Library statistics for the Stats page, aggregated from `games` and
//! `sessions`.

use anyhow::Result;
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;
use time::{Date, Duration, OffsetDateTime};

const DAY: i64 = 86_400;
const CHART_DAYS: i64 = 14;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct GameStat {
    pub game_id: i64,
    pub name: String,
    pub playtime_seconds: i64,
    pub favorite: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct DayStat {
    /// `YYYY-MM-DD` (UTC).
    pub date: String,
    pub seconds: i64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct RecentSession {
    pub game_id: i64,
    pub name: String,
    pub started_at: i64,
    pub seconds: i64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Stats {
    pub total_playtime_seconds: i64,
    pub games: i64,
    pub favorites: i64,
    pub sessions: i64,
    pub avg_session_seconds: i64,
    pub longest_session_seconds: i64,
    pub last_7_days_seconds: i64,
    pub prev_7_days_seconds: i64,
    pub install_bytes: i64,
    /// Ranked by playtime, highest first.
    pub per_game: Vec<GameStat>,
    /// Oldest first, ending with today.
    pub daily: Vec<DayStat>,
    /// Newest first.
    pub recent: Vec<RecentSession>,
}

fn date_of(ts: i64) -> Option<Date> {
    OffsetDateTime::from_unix_timestamp(ts)
        .ok()
        .map(|dt| dt.date())
}

fn date_label(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

/// Aggregates everything the Stats page shows. `now` is a Unix timestamp, so
/// the windows are deterministic in tests.
pub fn compute_stats(conn: &Connection, now: i64) -> Result<Stats> {
    let mut per_game: Vec<GameStat> = Vec::new();
    let mut total_playtime = 0i64;
    let mut favorites = 0i64;
    let mut install_bytes = 0i64;
    {
        let mut stmt = conn.prepare(
            "SELECT id, name, playtime_seconds, favorite, install_size FROM games ORDER BY playtime_seconds DESC, name COLLATE NOCASE ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, bool>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })?;
        for row in rows {
            let (game_id, name, playtime_seconds, favorite, install_size) = row?;
            total_playtime += playtime_seconds;
            install_bytes += install_size;
            if favorite {
                favorites += 1;
            }
            per_game.push(GameStat {
                game_id,
                name,
                playtime_seconds,
                favorite,
            });
        }
    }

    let (sessions, session_seconds, longest): (i64, i64, i64) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(seconds), 0), COALESCE(MAX(seconds), 0) FROM sessions WHERE seconds > 0",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;

    let window_sum = |from: i64, to: i64| -> Result<i64> {
        Ok(conn.query_row(
            "SELECT COALESCE(SUM(seconds), 0) FROM sessions WHERE started_at >= ?1 AND started_at < ?2",
            [from, to],
            |r| r.get(0),
        )?)
    };
    let last_7_days = window_sum(now - 7 * DAY, now + 1)?;
    let prev_7_days = window_sum(now - 14 * DAY, now - 7 * DAY)?;

    // Daily chart: bucket sessions by UTC date over the last 14 days.
    let today = date_of(now)
        .unwrap_or(Date::from_calendar_date(1970, time::Month::January, 1).unwrap());
    let first_day = today - Duration::days(CHART_DAYS - 1);
    let mut buckets: HashMap<Date, i64> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT started_at, seconds FROM sessions WHERE started_at >= ?1 AND seconds > 0",
        )?;
        let first_ts = first_day.midnight().assume_utc().unix_timestamp();
        let rows = stmt.query_map([first_ts], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })?;
        for row in rows {
            let (started_at, seconds) = row?;
            if let Some(date) = date_of(started_at) {
                *buckets.entry(date).or_insert(0) += seconds;
            }
        }
    }
    let daily: Vec<DayStat> = (0..CHART_DAYS)
        .map(|offset| {
            let date = first_day + Duration::days(offset);
            DayStat {
                date: date_label(date),
                seconds: buckets.get(&date).copied().unwrap_or(0),
            }
        })
        .collect();

    let mut recent: Vec<RecentSession> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT s.game_id, g.name, s.started_at, s.seconds FROM sessions s JOIN games g ON g.id = s.game_id ORDER BY s.started_at DESC LIMIT 5",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(RecentSession {
                game_id: r.get(0)?,
                name: r.get(1)?,
                started_at: r.get(2)?,
                seconds: r.get(3)?,
            })
        })?;
        for row in rows {
            recent.push(row?);
        }
    }

    Ok(Stats {
        total_playtime_seconds: total_playtime,
        games: per_game.len() as i64,
        favorites,
        sessions,
        avg_session_seconds: if sessions > 0 { session_seconds / sessions } else { 0 },
        longest_session_seconds: longest,
        last_7_days_seconds: last_7_days,
        prev_7_days_seconds: prev_7_days,
        install_bytes,
        per_game,
        daily,
        recent,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::sessions::{close_session, open_session};
    use crate::db::Db;
    use crate::db::games::{upsert_game, NewGame};

    fn add_game(db: &Db, name: &str, exe: &str, playtime: i64, favorite: bool, size: i64) -> i64 {
        db.with_conn(|conn| {
            let g = upsert_game(
                conn,
                &NewGame {
                    name: name.into(),
                    description: String::new(),
                    exe_path: exe.into(),
                    args: String::new(),
                    cover_path: None,
                    install_dir: None,
                    install_size: size,
                    source: "manual".into(),
                    external_id: None,
                    temp_dirs: vec![],
                },
            )?;
            conn.execute(
                "UPDATE games SET playtime_seconds = ?2, favorite = ?3 WHERE id = ?1",
                rusqlite::params![g.id, playtime, favorite],
            )?;
            Ok(g.id)
        })
        .unwrap()
    }

    fn add_session(db: &Db, game_id: i64, started_at: i64, seconds: i64) {
        db.with_conn(|conn| {
            let id = open_session(conn, game_id, started_at)?;
            close_session(conn, id, started_at + seconds, seconds)?;
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn aggregates_totals_windows_ranking_and_recent() {
        let db = Db::open_in_memory().unwrap();
        // Fixed "now": 2026-12-21 12:00 UTC.
        let now = 1_797_854_400;
        let a = add_game(&db, "Alpha", r"C:\Games\A\a.exe", 7200, true, 1000);
        let b = add_game(&db, "Beta", r"C:\Games\B\b.exe", 3600, false, 2000);

        add_session(&db, a, now - 2 * DAY, 1800); // this week
        add_session(&db, a, now - 9 * DAY, 600); // previous week
        add_session(&db, b, now - DAY, 300);
        add_session(&db, b, now - 20 * DAY, 120); // outside both windows

        let stats = db.with_conn(|conn| compute_stats(conn, now)).unwrap();
        assert_eq!(stats.total_playtime_seconds, 10800);
        assert_eq!(stats.games, 2);
        assert_eq!(stats.favorites, 1);
        assert_eq!(stats.sessions, 4);
        assert_eq!(stats.avg_session_seconds, (1800 + 600 + 300 + 120) / 4);
        assert_eq!(stats.longest_session_seconds, 1800);
        assert_eq!(stats.last_7_days_seconds, 1800 + 300);
        assert_eq!(stats.prev_7_days_seconds, 600);
        assert_eq!(stats.install_bytes, 3000);
        assert_eq!(stats.per_game[0].name, "Alpha");
        assert_eq!(stats.per_game[1].name, "Beta");
        assert_eq!(stats.daily.len(), CHART_DAYS as usize);
        assert_eq!(stats.daily.last().unwrap().seconds, 0); // today, no session
        assert_eq!(stats.recent.first().unwrap().name, "Beta");
        assert_eq!(stats.recent.first().unwrap().seconds, 300);
    }

    #[test]
    fn empty_library_produces_zeroes_and_a_full_chart() {
        let db = Db::open_in_memory().unwrap();
        let stats = db.with_conn(|conn| compute_stats(conn, 1_797_854_400)).unwrap();
        assert_eq!(stats.total_playtime_seconds, 0);
        assert_eq!(stats.games, 0);
        assert_eq!(stats.sessions, 0);
        assert_eq!(stats.avg_session_seconds, 0);
        assert!(stats.per_game.is_empty());
        assert!(stats.recent.is_empty());
        assert_eq!(stats.daily.len(), CHART_DAYS as usize);
        assert!(stats.daily.iter().all(|d| d.seconds == 0));
    }
}
