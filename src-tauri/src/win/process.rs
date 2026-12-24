//! Process wrappers: snapshots, priorities, process handles, tree termination.

use anyhow::{anyhow, Result};
use std::collections::HashSet;
use std::time::Duration;
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{
    GetPriorityClass, OpenProcess, QueryFullProcessImageNameW, SetPriorityClass, TerminateProcess,
    WaitForSingleObject, PROCESS_CREATION_FLAGS, PROCESS_NAME_WIN32, PROCESS_QUERY_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SYNCHRONIZE,
    PROCESS_TERMINATE, PROCESS_VM_READ,
};

pub const PRIORITY_IDLE: u32 = 0x40;
pub const PRIORITY_NORMAL: u32 = 0x20;
pub const PRIORITY_HIGH: u32 = 0x80;
pub const PRIORITY_BELOW_NORMAL: u32 = 0x4000;

#[derive(Clone, Debug, PartialEq)]
pub struct ProcessEntry {
    pub pid: u32,
    pub parent_pid: u32,
    pub exe_path: String,
    pub name: String,
}

/// Owned Win32 process handle. Closes the handle on drop.
pub struct ProcHandle(pub HANDLE);

unsafe impl Send for ProcHandle {}
unsafe impl Sync for ProcHandle {}

impl Drop for ProcHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

impl ProcHandle {
    pub fn raw(&self) -> HANDLE {
        self.0
    }

    /// Takes ownership of a raw handle (it will be closed when dropped).
    pub fn from_raw(h: HANDLE) -> ProcHandle {
        ProcHandle(h)
    }
}

fn exe_path_from_handle(h: HANDLE) -> Option<String> {
    let mut buf = vec![0u16; 32768];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) };
    if ok.is_err() || len == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}

pub fn open_process(pid: u32) -> Result<ProcHandle> {
    let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE;
    let h = unsafe { OpenProcess(access, false, pid) }
        .map_err(|e| anyhow!("OpenProcess({pid}) failed: {e}"))?;
    Ok(ProcHandle(h))
}

pub fn wait_process(handle: &ProcHandle, timeout_ms: u32) -> bool {
    unsafe { WaitForSingleObject(handle.raw(), timeout_ms) == WAIT_OBJECT_0 }
}

pub fn current_exe_name(pid: u32) -> Option<String> {
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let handle = ProcHandle(h);
    let path = exe_path_from_handle(handle.raw())?;
    Some(file_name_lower(&path))
}

fn file_name_lower(path: &str) -> String {
    path.rsplit(['\\', '/'])
        .next()
        .unwrap_or(path)
        .to_ascii_lowercase()
}

/// Snapshot of all processes whose image path can be queried. Inaccessible
/// (e.g. elevated / protected) processes are skipped.
pub fn snapshot_processes() -> Vec<ProcessEntry> {
    // A boost takes two snapshots milliseconds apart; reuse the first one so
    // the launch path doesn't enumerate every process twice.
    static CACHE: std::sync::Mutex<Option<(std::time::Instant, Vec<ProcessEntry>)>> =
        std::sync::Mutex::new(None);
    if let Ok(guard) = CACHE.lock() {
        if let Some((at, entries)) = guard.as_ref() {
            if at.elapsed() < std::time::Duration::from_millis(600) {
                return entries.clone();
            }
        }
    }
    let out = snapshot_processes_uncached();
    if let Ok(mut guard) = CACHE.lock() {
        *guard = Some((std::time::Instant::now(), out.clone()));
    }
    out
}

pub fn snapshot_processes_uncached() -> Vec<ProcessEntry> {
    let mut out = Vec::new();
    let snap = match unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) } {
        Ok(h) => h,
        Err(_) => return out,
    };
    let snap = ProcHandle(snap);
    let mut pe = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut ok = unsafe { Process32FirstW(snap.raw(), &mut pe) }.is_ok();
    while ok {
        let pid = pe.th32ProcessID;
        let name = {
            let end = pe
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(pe.szExeFile.len());
            String::from_utf16_lossy(&pe.szExeFile[..end]).to_ascii_lowercase()
        };
        if let Ok(h) = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
            let handle = ProcHandle(h);
            if let Some(exe_path) = exe_path_from_handle(handle.raw()) {
                out.push(ProcessEntry {
                    pid,
                    parent_pid: pe.th32ParentProcessID,
                    exe_path,
                    name,
                });
            }
        }
        ok = unsafe { Process32NextW(snap.raw(), &mut pe) }.is_ok();
    }
    out
}

fn normalize_path(p: &str) -> String {
    p.trim()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

/// Finds a process whose image path equals `exe_path` (case-insensitive).
pub fn find_by_exe_path<'a>(procs: &'a [ProcessEntry], exe_path: &str) -> Option<&'a ProcessEntry> {
    let want = normalize_path(exe_path);
    if want.is_empty() {
        return None;
    }
    procs.iter().find(|p| normalize_path(&p.exe_path) == want)
}

/// All transitive child PIDs of `root_pid`, sorted ascending, excluding the
/// root itself. Cycle-safe.
pub fn descendants_of(procs: &[ProcessEntry], root_pid: u32) -> Vec<u32> {
    let mut seen: HashSet<u32> = HashSet::new();
    seen.insert(root_pid);
    let mut frontier = vec![root_pid];
    let mut out = Vec::new();
    while let Some(parent) = frontier.pop() {
        for p in procs {
            if p.parent_pid == parent && seen.insert(p.pid) {
                out.push(p.pid);
                frontier.push(p.pid);
            }
        }
    }
    out.sort_unstable();
    out
}

pub fn get_priority(pid: u32) -> Result<u32> {
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .map_err(|e| anyhow!("OpenProcess({pid}) failed: {e}"))?;
    let handle = ProcHandle(h);
    let class = unsafe { GetPriorityClass(handle.raw()) };
    if class == 0 {
        return Err(anyhow!("GetPriorityClass({pid}) failed: {}", std::io::Error::last_os_error()));
    }
    Ok(class)
}

pub fn set_priority(pid: u32, class: u32) -> Result<()> {
    let access = PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION;
    let h = unsafe { OpenProcess(access, false, pid) }
        .map_err(|e| anyhow!("OpenProcess({pid}) failed: {e}"))?;
    let handle = ProcHandle(h);
    unsafe { SetPriorityClass(handle.raw(), PROCESS_CREATION_FLAGS(class)) }
        .map_err(|e| anyhow!("SetPriorityClass({pid}, {class:#x}) failed: {e}"))
}

/// Working-set bytes of `pid`, or 0 when the process cannot be queried.
pub fn memory_bytes(pid: u32) -> u64 {
    let access = PROCESS_QUERY_INFORMATION | PROCESS_VM_READ;
    let Ok(h) = (unsafe { OpenProcess(access, false, pid) }) else {
        return 0;
    };
    let handle = ProcHandle(h);
    let mut counters = PROCESS_MEMORY_COUNTERS::default();
    let ok = unsafe {
        K32GetProcessMemoryInfo(
            handle.raw(),
            &mut counters,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        )
    };
    if ok.as_bool() {
        counters.WorkingSetSize as u64
    } else {
        0
    }
}

fn terminate_pid(pid: u32) -> Result<()> {
    let handle = open_process(pid)?;
    unsafe { TerminateProcess(handle.raw(), 1) }
        .map_err(|e| anyhow!("TerminateProcess({pid}) failed: {e}"))
}

/// Terminates all descendants of `pid` (re-scanning up to 8 times to catch
/// children spawned while we were killing) and then `pid` itself.
pub fn kill_tree(pid: u32) -> Result<()> {
    for _ in 0..8 {
        let procs = snapshot_processes();
        let descs = descendants_of(&procs, pid);
        if descs.is_empty() {
            break;
        }
        for d in descs {
            let _ = terminate_pid(d);
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    terminate_pid(pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(pid: u32, parent_pid: u32, exe_path: &str) -> ProcessEntry {
        ProcessEntry {
            pid,
            parent_pid,
            exe_path: exe_path.into(),
            name: exe_path
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or(exe_path)
                .to_ascii_lowercase(),
        }
    }

    #[test]
    fn descendants_returns_children_and_grandchildren_only() {
        // 1 -> 2 -> 3, 2 -> 4, and 5 is an unrelated sibling.
        let procs = vec![
            entry(1, 0, r"C:\Games\Root.exe"),
            entry(2, 1, r"C:\Games\Child.exe"),
            entry(3, 2, r"C:\Games\Grandchild.exe"),
            entry(4, 2, r"C:\Games\Grandchild2.exe"),
            entry(5, 0, r"C:\Other\Unrelated.exe"),
        ];
        assert_eq!(descendants_of(&procs, 2), vec![3, 4]);
        assert_eq!(descendants_of(&procs, 1), vec![2, 3, 4]);
        assert!(descendants_of(&procs, 5).is_empty());
        assert!(descendants_of(&procs, 999).is_empty());
    }

    #[test]
    fn descendants_terminates_with_malformed_cycle() {
        let procs = vec![entry(1, 2, r"C:\a.exe"), entry(2, 1, r"C:\b.exe")];
        let d = descendants_of(&procs, 1);
        assert_eq!(d, vec![2]);
    }

    #[test]
    fn find_by_exe_path_is_case_insensitive_and_exact() {
        let procs = vec![
            entry(10, 0, r"C:\Games\A\Game.exe.bak"),
            entry(11, 0, r"C:\Games\A\OtherGame.exe"),
            entry(12, 0, r"C:\Games\A\Game.exe"),
        ];
        let found = find_by_exe_path(&procs, r"c:\games\a\game.exe").expect("match");
        assert_eq!(found.pid, 12);
        assert!(find_by_exe_path(&procs, r"C:\Games\A\Missing.exe").is_none());
    }

    #[test]
    fn priority_constants_match_win32() {
        assert_eq!(PRIORITY_IDLE, 0x40);
        assert_eq!(PRIORITY_NORMAL, 0x20);
        assert_eq!(PRIORITY_HIGH, 0x80);
        assert_eq!(PRIORITY_BELOW_NORMAL, 0x4000);
    }

    #[test]
    fn memory_bytes_reads_our_own_process() {
        assert!(memory_bytes(std::process::id()) > 0);
        assert_eq!(memory_bytes(999_999_999), 0);
    }

    #[test]
    fn current_process_exe_name_is_our_own_binary() {
        let pid = std::process::id();
        let name = current_exe_name(pid).expect("own exe name");
        assert!(name.ends_with(".exe"), "got {name}");
        assert_eq!(name, name.to_ascii_lowercase());
    }

    #[test]
    fn snapshot_contains_our_own_process_with_path() {
        let me = std::process::id();
        let procs = snapshot_processes();
        let ours = procs.iter().find(|p| p.pid == me).expect("own process in snapshot");
        assert!(ours.exe_path.to_ascii_lowercase().ends_with(".exe"));
        assert!(!ours.name.is_empty());
    }

    #[test]
    fn priority_round_trips_on_own_process() {
        let me = std::process::id();
        let before = get_priority(me).unwrap();
        set_priority(me, PRIORITY_HIGH).unwrap();
        assert_eq!(get_priority(me).unwrap(), PRIORITY_HIGH);
        set_priority(me, PRIORITY_NORMAL).unwrap();
        assert_eq!(get_priority(me).unwrap(), PRIORITY_NORMAL);
        let _ = set_priority(me, before);
    }
}
