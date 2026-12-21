//! Short, repeatable system benchmark: CPU (single + multi thread), memory
//! copy, and disk write/read throughput. The score is for comparing runs on the
//! same machine (before/after a boost), never across machines.

use serde::{Deserialize, Serialize};
use std::time::Instant;

const CPU_ITERATIONS: u64 = 4_000_000;
const MEMORY_BYTES: usize = 64 * 1024 * 1024;
const DISK_BYTES: usize = 32 * 1024 * 1024;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BenchMetrics {
    /// Spin-loop iterations per second on one core.
    pub cpu_single: u64,
    /// Spin-loop iterations per second across all cores.
    pub cpu_multi: u64,
    /// Memory copy throughput in MB/s.
    pub memory_mb_s: u64,
    pub disk_write_mb_s: u64,
    pub disk_read_mb_s: u64,
    /// Weighted combination used for before/after comparison.
    pub score: u64,
}

fn spin(iterations: u64) -> u64 {
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    for _ in 0..iterations {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
    }
    x
}

fn per_second(amount: u64, seconds: f64) -> u64 {
    if seconds <= 0.0 {
        return 0;
    }
    (amount as f64 / seconds) as u64
}

fn cpu() -> (u64, u64) {
    let start = Instant::now();
    let _ = spin(CPU_ITERATIONS);
    let single = per_second(CPU_ITERATIONS, start.elapsed().as_secs_f64());

    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let start = Instant::now();
    let handles: Vec<_> = (0..threads)
        .map(|_| std::thread::spawn(|| spin(CPU_ITERATIONS)))
        .collect();
    for handle in handles {
        let _ = handle.join();
    }
    let multi = per_second(CPU_ITERATIONS * threads as u64, start.elapsed().as_secs_f64());
    (single, multi)
}

fn memory_copy() -> u64 {
    let src = vec![1u8; MEMORY_BYTES];
    let mut dst = vec![0u8; MEMORY_BYTES];
    let start = Instant::now();
    dst.copy_from_slice(&src);
    let seconds = start.elapsed().as_secs_f64();
    let moved = (MEMORY_BYTES * 2) as f64; // read + write
    if seconds <= 0.0 {
        return 0;
    }
    (moved / seconds / (1024.0 * 1024.0)) as u64
}

fn disk() -> (u64, u64) {
    let dir = std::env::temp_dir().join("redline-bench");
    if std::fs::create_dir_all(&dir).is_err() {
        return (0, 0);
    }
    let path = dir.join("bench.bin");
    let data = vec![7u8; DISK_BYTES];

    let start = Instant::now();
    if std::fs::write(&path, &data).is_err() {
        return (0, 0);
    }
    let write = per_second(DISK_BYTES as u64, start.elapsed().as_secs_f64());

    let start = Instant::now();
    let read_ok = std::fs::read(&path).is_ok();
    let read = if read_ok {
        per_second(DISK_BYTES as u64, start.elapsed().as_secs_f64())
    } else {
        0
    };
    let _ = std::fs::remove_file(&path);
    (write, read)
}

/// Score from the raw metrics: dominated by CPU, then memory and disk.
pub fn score(m: &BenchMetrics) -> u64 {
    let cpu = (m.cpu_single + m.cpu_multi) / 1_000_000;
    let mem = m.memory_mb_s / 100;
    let disk = (m.disk_write_mb_s + m.disk_read_mb_s) / 200;
    cpu + mem + disk
}

pub fn run() -> BenchMetrics {
    let (cpu_single, cpu_multi) = cpu();
    let memory_mb_s = memory_copy();
    let (disk_write_mb_s, disk_read_mb_s) = disk();
    let mut metrics = BenchMetrics {
        cpu_single,
        cpu_multi,
        memory_mb_s,
        disk_write_mb_s,
        disk_read_mb_s,
        score: 0,
    };
    metrics.score = score(&metrics);
    metrics
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_weights_all_components() {
        let base = BenchMetrics {
            cpu_single: 10_000_000,
            cpu_multi: 50_000_000,
            memory_mb_s: 5_000,
            disk_write_mb_s: 1_000,
            disk_read_mb_s: 2_000,
            score: 0,
        };
        let higher = BenchMetrics {
            cpu_single: 20_000_000,
            ..base.clone()
        };
        assert!(score(&higher) > score(&base));
        assert_eq!(score(&base), 60 + 50 + 15);
        // The score is stored consistently by run().
        let m = run();
        assert_eq!(m.score, score(&m));
    }

    #[test]
    fn run_produces_nonzero_metrics() {
        let m = run();
        assert!(m.cpu_single > 0);
        assert!(m.cpu_multi >= m.cpu_single);
        assert!(m.memory_mb_s > 0);
        assert!(m.score > 0);
    }
}
