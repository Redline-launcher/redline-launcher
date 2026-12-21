//! Benchmark history repository.

use crate::bench::BenchMetrics;
use anyhow::Result;
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BenchRecord {
    pub id: i64,
    pub at: i64,
    pub label: String,
    #[serde(flatten)]
    pub metrics: BenchMetrics,
}

fn row_to_record(row: &Row<'_>) -> rusqlite::Result<BenchRecord> {
    Ok(BenchRecord {
        id: row.get(0)?,
        at: row.get(1)?,
        label: row.get(2)?,
        metrics: BenchMetrics {
            cpu_single: row.get::<_, i64>(3)? as u64,
            cpu_multi: row.get::<_, i64>(4)? as u64,
            memory_mb_s: row.get::<_, i64>(5)? as u64,
            disk_write_mb_s: row.get::<_, i64>(6)? as u64,
            disk_read_mb_s: row.get::<_, i64>(7)? as u64,
            score: row.get::<_, i64>(8)? as u64,
        },
    })
}

pub fn add(
    conn: &Connection,
    at: i64,
    label: &str,
    m: &BenchMetrics,
) -> Result<BenchRecord> {
    conn.execute(
        "INSERT INTO benchmarks (at, label, cpu_single, cpu_multi, memory_mb_s, disk_write_mb_s, disk_read_mb_s, score)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            at,
            label,
            m.cpu_single as i64,
            m.cpu_multi as i64,
            m.memory_mb_s as i64,
            m.disk_write_mb_s as i64,
            m.disk_read_mb_s as i64,
            m.score as i64
        ],
    )?;
    Ok(BenchRecord {
        id: conn.last_insert_rowid(),
        at,
        label: label.to_string(),
        metrics: m.clone(),
    })
}

pub fn list(conn: &Connection, limit: i64) -> Result<Vec<BenchRecord>> {
    let mut stmt = conn.prepare(
        "SELECT id, at, label, cpu_single, cpu_multi, memory_mb_s, disk_write_mb_s, disk_read_mb_s, score
         FROM benchmarks ORDER BY id DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map([limit], row_to_record)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn delete(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM benchmarks WHERE id = ?1", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn metrics(score: u64) -> BenchMetrics {
        BenchMetrics {
            cpu_single: 11,
            cpu_multi: 22,
            memory_mb_s: 33,
            disk_write_mb_s: 44,
            disk_read_mb_s: 55,
            score,
        }
    }

    #[test]
    fn benchmarks_round_trip_newest_first_and_delete() {
        let db = Db::open_in_memory().unwrap();
        db.with_conn(|conn| {
            let first = add(conn, 100, "Before boost", &metrics(10))?;
            let second = add(conn, 200, "After boost", &metrics(20))?;

            let all = list(conn, 10)?;
            assert_eq!(all.len(), 2);
            assert_eq!(all[0].id, second.id);
            assert_eq!(all[0].label, "After boost");
            assert_eq!(all[0].metrics, metrics(20));
            assert_eq!(all[1].id, first.id);

            delete(conn, first.id)?;
            assert_eq!(list(conn, 10)?.len(), 1);
            Ok(())
        })
        .unwrap();
    }
}
