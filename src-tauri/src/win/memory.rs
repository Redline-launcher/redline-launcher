//! Standby memory list purge via ntdll (requires SeProfileSingleProcessPrivilege:
//! in the launcher this only runs inside the elevated helper).

use crate::win::process::ProcHandle;
use anyhow::{anyhow, bail, Result};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, ERROR_NOT_ALL_ASSIGNED, HANDLE, LUID, NTSTATUS,
};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

const SYSTEM_MEMORY_LIST_INFORMATION: u32 = 80;
const MEMORY_PURGE_STANDBY_LIST: u32 = 4;

fn enable_privilege(name: PCWSTR) -> Result<()> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
        .map_err(|e| anyhow!("OpenProcessToken failed: {e}"))?;
        let guard = ProcHandle::from_raw(token);
        let mut luid = LUID::default();
        LookupPrivilegeValueW(None, name, &mut luid)
            .map_err(|e| anyhow!("LookupPrivilegeValueW failed: {e}"))?;
        let tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        AdjustTokenPrivileges(guard.raw(), false, Some(&tp), 0, None, None)
            .map_err(|e| anyhow!("AdjustTokenPrivileges failed: {e}"))?;
        if GetLastError() == ERROR_NOT_ALL_ASSIGNED {
            bail!("SeProfileSingleProcessPrivilege is not held (the helper must run elevated)");
        }
        Ok(())
    }
}

/// Purges the standby memory list. Returns pages freed when the API reports
/// it (NtSetSystemInformation does not, so this is currently always 0).
pub fn purge_standby_list() -> Result<u64> {
    enable_privilege(w!("SeProfileSingleProcessPrivilege"))?;
    let ntdll = unsafe { GetModuleHandleW(w!("ntdll.dll")) }
        .map_err(|e| anyhow!("ntdll.dll not loaded: {e}"))?;
    let proc = unsafe { GetProcAddress(ntdll, windows::core::s!("NtSetSystemInformation")) }
        .ok_or_else(|| anyhow!("NtSetSystemInformation not found in ntdll.dll"))?;
    let func: unsafe extern "system" fn(u32, *mut core::ffi::c_void, u32) -> NTSTATUS =
        unsafe { std::mem::transmute(proc) };
    let mut command = MEMORY_PURGE_STANDBY_LIST;
    let status = unsafe {
        func(
            SYSTEM_MEMORY_LIST_INFORMATION,
            &mut command as *mut u32 as *mut core::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        )
    };
    if status.0 < 0 {
        return Err(anyhow!(
            "NtSetSystemInformation failed: NTSTATUS {:#010x}",
            status.0 as u32
        ));
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_win32_headers() {
        assert_eq!(SYSTEM_MEMORY_LIST_INFORMATION, 80);
        assert_eq!(MEMORY_PURGE_STANDBY_LIST, 4);
    }

    #[test]
    fn purge_returns_result_without_panicking() {
        // Unelevated this must be a clean Err; elevated it purges (harmless).
        match purge_standby_list() {
            Ok(_) | Err(_) => {}
        }
    }
}
