//! CPU topology helpers: P-core detection via `GetSystemCpuSetInformation`
//! and affinity of a process to its P-cores.

use anyhow::{anyhow, Result};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::SystemInformation::{
    GetSystemCpuSetInformation, SYSTEM_CPU_SET_INFORMATION,
};
use windows::Win32::System::Threading::{
    GetActiveProcessorGroupCount, OpenProcess, SetProcessAffinityMask, SetProcessDefaultCpuSets,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CpuSet {
    pub id: u32,
    pub efficiency_class: u8,
}

/// All CPU sets (logical processors) in the system.
pub fn cpu_sets() -> Vec<CpuSet> {
    let mut needed: u32 = 0;
    unsafe {
        let _ = GetSystemCpuSetInformation(None, 0, &mut needed, None, None);
    }
    if needed == 0 {
        return Vec::new();
    }
    let elem = std::mem::size_of::<SYSTEM_CPU_SET_INFORMATION>();
    let count = (needed as usize).div_ceil(elem) + 1;
    let mut buf: Vec<SYSTEM_CPU_SET_INFORMATION> = vec![Default::default(); count];
    let bytes = (buf.len() * elem) as u32;
    let mut returned: u32 = 0;
    let ok = unsafe { GetSystemCpuSetInformation(Some(buf.as_mut_ptr()), bytes, &mut returned, None, None) };
    if !ok.as_bool() {
        return Vec::new();
    }
    let n = (returned as usize) / elem;
    let mut out = Vec::with_capacity(n);
    for info in buf.iter().take(n) {
        let c = unsafe { info.Anonymous.CpuSet };
        out.push(CpuSet {
            id: c.Id,
            efficiency_class: c.EfficiencyClass,
        });
    }
    out
}

/// Returns the IDs of the highest-efficiency-class CPU sets (P-cores), or
/// `None` when the CPU is not hybrid (one class, or the top class covers all).
pub fn select_pcore_sets(sets: &[CpuSet]) -> Option<Vec<u32>> {
    if sets.len() < 2 {
        return None;
    }
    let mut classes: Vec<u8> = sets.iter().map(|s| s.efficiency_class).collect();
    classes.sort_unstable();
    classes.dedup();
    if classes.len() < 2 {
        return None;
    }
    let max = *classes.last()?;
    let mut ids: Vec<u32> = sets
        .iter()
        .filter(|s| s.efficiency_class == max)
        .map(|s| s.id)
        .collect();
    ids.sort_unstable();
    if ids.len() == sets.len() {
        return None;
    }
    Some(ids)
}

#[derive(Clone, Debug, PartialEq)]
pub struct PcoreResult {
    pub applied: bool,
    pub detail: String,
}

/// Restricts `pid` to its P-cores. On non-hybrid CPUs returns
/// `applied: false` with detail `"not a hybrid CPU"`.
pub fn apply_pcore_affinity(pid: u32) -> Result<PcoreResult> {
    let sets = cpu_sets();
    let ids = match select_pcore_sets(&sets) {
        Some(v) => v,
        None => {
            return Ok(PcoreResult {
                applied: false,
                detail: "not a hybrid CPU".into(),
            })
        }
    };
    let access = PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION;
    let h: HANDLE = unsafe { OpenProcess(access, false, pid) }
        .map_err(|e| anyhow!("OpenProcess({pid}) failed: {e}"))?;
    let handle = crate::win::process::ProcHandle::from_raw(h);

    let group_count = unsafe { GetActiveProcessorGroupCount() };
    let mut multi_group = false;
    if group_count > 1 {
        multi_group = true;
    }

    if ids.len() > 64 || multi_group {
        let ok = unsafe { SetProcessDefaultCpuSets(handle.raw(), Some(&ids)) };
        if !ok.as_bool() {
            return Err(anyhow!(
                "SetProcessDefaultCpuSets({pid}) failed: {}",
                std::io::Error::last_os_error()
            ));
        }
    } else {
        let mut mask: usize = 0;
        for id in &ids {
            if *id < 64 {
                mask |= 1usize << *id;
            }
        }
        unsafe { SetProcessAffinityMask(handle.raw(), mask) }
            .map_err(|e| anyhow!("SetProcessAffinityMask({pid}) failed: {e}"))?;
    }

    Ok(PcoreResult {
        applied: true,
        detail: format!("{} P-cores", ids.len()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sets(pairs: &[(u32, u8)]) -> Vec<CpuSet> {
        pairs
            .iter()
            .map(|&(id, efficiency_class)| CpuSet { id, efficiency_class })
            .collect()
    }

    #[test]
    fn select_pcore_ignores_smt_siblings_and_ecores() {
        let s = sets(&[(0, 1), (1, 1), (2, 0), (3, 0), (4, 0), (5, 0), (6, 0), (7, 0)]);
        assert_eq!(select_pcore_sets(&s), Some(vec![0, 1]));
    }

    #[test]
    fn select_pcore_returns_none_for_uniform_cpu() {
        let s = sets(&[(0, 0), (1, 0), (2, 0), (3, 0)]);
        assert_eq!(select_pcore_sets(&s), None);
    }

    #[test]
    fn select_pcore_returns_none_when_single_class_covers_all() {
        let s = sets(&[(0, 1), (1, 1)]);
        assert_eq!(select_pcore_sets(&s), None);
    }

    #[test]
    fn select_pcore_none_for_empty_and_single() {
        assert_eq!(select_pcore_sets(&[]), None);
        assert_eq!(select_pcore_sets(&sets(&[(0, 1)])), None);
    }

    #[test]
    fn select_pcore_sorted_ascending_across_classes() {
        // P-cores are class 2 here and listed out of order.
        let s = sets(&[(5, 2), (0, 0), (3, 2), (1, 0), (7, 0), (2, 2)]);
        assert_eq!(select_pcore_sets(&s), Some(vec![2, 3, 5]));
    }

    #[test]
    fn cpu_sets_is_non_empty_on_windows() {
        let s = cpu_sets();
        assert!(!s.is_empty(), "expected at least one CPU set");
    }

    #[test]
    fn apply_pcore_on_own_process_does_not_error() {
        let me = std::process::id();
        let res = apply_pcore_affinity(me).expect("apply_pcore_affinity");
        // On a hybrid CPU this applies; otherwise it reports not-hybrid.
        if !res.applied {
            assert_eq!(res.detail, "not a hybrid CPU");
        } else {
            assert!(res.detail.contains("P-cores"));
        }
    }
}
