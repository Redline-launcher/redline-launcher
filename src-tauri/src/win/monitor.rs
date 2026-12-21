//! Lightweight live system sampling for the monitor and its overlay.

use serde::Serialize;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_SUCCESS, FILETIME};
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIfTable2, MIB_IF_TABLE2,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives,
};

/// `DRIVE_FIXED` from the Win32 header (not exported by this windows version).
const DRIVE_FIXED: u32 = 3;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct DiskSample {
    pub mount: String,
    pub total: u64,
    pub free: u64,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct SystemSample {
    /// 0-100. The first sample after start is 0 (no previous reading yet).
    pub cpu_percent: f32,
    pub ram_total: u64,
    pub ram_used: u64,
    pub gpu_name: Option<String>,
    pub gpu_vram_total: u64,
    pub disks: Vec<DiskSample>,
    pub net_rx_per_sec: u64,
    pub net_tx_per_sec: u64,
    /// Filled when a temperature source is available.
    pub temperature_c: Option<f32>,
    /// Human-readable source for `temperature_c` (e.g. "GPU").
    pub temperature_source: Option<String>,
}

#[derive(Default)]
struct MonitorState {
    cpu: Option<(u64, u64, u64)>,
    net: Option<(u64, u64, Instant)>,
}

fn state() -> &'static Mutex<MonitorState> {
    static STATE: OnceLock<Mutex<MonitorState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(MonitorState::default()))
}

fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64
}

/// CPU load from two `GetSystemTimes` readings. Kernel time includes idle.
pub fn cpu_percent(prev: (u64, u64, u64), now: (u64, u64, u64)) -> f32 {
    let idle = now.0.saturating_sub(prev.0) as f64;
    let total = (now.1.saturating_sub(prev.1) + now.2.saturating_sub(prev.2)) as f64;
    if total <= 0.0 {
        return 0.0;
    }
    (((total - idle) / total) * 100.0).clamp(0.0, 100.0) as f32
}

/// Per-second rate between two cumulative counters.
pub fn rate_per_sec(prev: u64, now: u64, elapsed_secs: f64) -> u64 {
    if elapsed_secs <= 0.0 || now < prev {
        return 0;
    }
    ((now - prev) as f64 / elapsed_secs) as u64
}

fn cpu_times() -> Option<(u64, u64, u64)> {
    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    Some((
        filetime_to_u64(idle),
        filetime_to_u64(kernel),
        filetime_to_u64(user),
    ))
}

fn memory() -> (u64, u64) {
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut status) }.is_err() {
        return (0, 0);
    }
    (
        status.ullTotalPhys,
        status.ullTotalPhys.saturating_sub(status.ullAvailPhys),
    )
}

fn disks() -> Vec<DiskSample> {
    let mut out = Vec::new();
    let mask = unsafe { GetLogicalDrives() };
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let mount = format!("{}:\\", (b'A' + i as u8) as char);
        let wide: Vec<u16> = mount.encode_utf16().chain(std::iter::once(0)).collect();
        if unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) } != DRIVE_FIXED {
            continue;
        }
        let mut total = 0u64;
        let mut free = 0u64;
        if unsafe {
            GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), None, Some(&mut total), Some(&mut free))
        }
        .is_ok()
        {
            out.push(DiskSample { mount, total, free });
        }
    }
    out
}

fn network_totals() -> (u64, u64) {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    if unsafe { GetIfTable2(&mut table) } != ERROR_SUCCESS || table.is_null() {
        return (0, 0);
    }
    let t = unsafe { &*table };
    let rows = unsafe { std::slice::from_raw_parts(t.Table.as_ptr(), t.NumEntries as usize) };
    let mut rx = 0u64;
    let mut tx = 0u64;
    for row in rows {
        // 24 = IF_TYPE_SOFTWARE_LOOPBACK
        if row.Type == 24 || row.OperStatus != IfOperStatusUp {
            continue;
        }
        rx += row.InOctets;
        tx += row.OutOctets;
    }
    unsafe { FreeMibTable(table as *const core::ffi::c_void) };
    (rx, tx)
}

/// One live sample. Deltas (CPU load, network rates) use the previous call.
pub fn sample() -> SystemSample {
    let mut s = SystemSample::default();

    if let Some(now) = cpu_times() {
        let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(prev) = guard.cpu {
            s.cpu_percent = cpu_percent(prev, now);
        }
        guard.cpu = Some(now);
    }

    let (ram_total, ram_used) = memory();
    s.ram_total = ram_total;
    s.ram_used = ram_used;

    if let Some(adapter) = crate::win::gpu::enumerate_adapters()
        .into_iter()
        .find(|a| !a.is_software)
    {
        s.gpu_name = Some(adapter.name);
        s.gpu_vram_total = adapter.dedicated_vram;
    }

    s.disks = disks();

    let (rx, tx) = network_totals();
    let now = Instant::now();
    {
        let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
        if let Some((prev_rx, prev_tx, prev_at)) = guard.net {
            let elapsed = now.duration_since(prev_at).as_secs_f64();
            s.net_rx_per_sec = rate_per_sec(prev_rx, rx, elapsed);
            s.net_tx_per_sec = rate_per_sec(prev_tx, tx, elapsed);
        }
        guard.net = Some((rx, tx, now));
    }

    // Best-effort GPU temperature from the vendor driver; CPU package
    // temperature needs a hardware-access driver, so it is not read here.
    s.temperature_c = crate::win::temp::gpu_temperature();
    s.temperature_source = s.temperature_c.map(|_| "GPU".to_string());
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_percent_uses_idle_and_total_deltas() {
        // 100 idle, 300 busy of 400 total -> 75% busy.
        let prev = (1_000, 1_100, 1_000);
        let now = (1_100, 1_300, 1_200);
        let pct = cpu_percent(prev, now);
        assert!((pct - 75.0).abs() < 0.01, "got {pct}");
        assert_eq!(cpu_percent(now, now), 0.0);
    }

    #[test]
    fn rate_per_sec_handles_resets_and_zero_time() {
        assert_eq!(rate_per_sec(100, 1100, 2.0), 500);
        assert_eq!(rate_per_sec(1100, 100, 2.0), 0);
        assert_eq!(rate_per_sec(100, 1100, 0.0), 0);
    }

    #[test]
    fn sample_reports_memory_disks_and_gpu() {
        let s = sample();
        assert!(s.ram_total > 0);
        assert!(s.ram_used <= s.ram_total);
        assert!(!s.disks.is_empty(), "expected at least one fixed disk");
        assert!(s.disks.iter().all(|d| d.total > 0 && d.free <= d.total));
        assert!(s.gpu_name.is_some());
        assert!(s.cpu_percent >= 0.0 && s.cpu_percent <= 100.0);
        // Second sample has a CPU delta and a network delta window.
        let s2 = sample();
        assert!(s2.cpu_percent >= 0.0 && s2.cpu_percent <= 100.0);
    }
}
