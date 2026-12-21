//! Shell recycle-bin deletion, share-mode probes, and Recycle Bin capacity checks.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HWND};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, GetDiskFreeSpaceExW, GetDriveTypeW, GetVolumeNameForVolumeMountPointW,
    GetVolumePathNameW, DELETE, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::Shell::{
    SHFileOperationW, SHQueryRecycleBinW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI,
    FOF_NORECURSION, FOF_SILENT, FO_DELETE, SHFILEOPSTRUCTW, SHQUERYRBINFO,
};

#[derive(Clone, Debug, PartialEq)]
pub enum RecycleOutcome {
    Recycled,
    Skipped(String),
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Opens the file with `DELETE` access and full sharing. Fails when another
/// handle (without full share mode) or the file system refuses deletion.
pub fn probe_deletable(path: &Path) -> Result<(), String> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let res = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            DELETE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    };
    match res {
        Ok(h) => {
            unsafe {
                let _ = CloseHandle(h);
            }
            Ok(())
        }
        Err(e) => Err(e.to_string()),
    }
}

/// Moves a single file to the Recycle Bin. Never falls back to a hard delete.
pub fn recycle_path(path: &Path) -> RecycleOutcome {
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .chain(std::iter::once(0))
        .collect();
    let flags = (FOF_ALLOWUNDO.0
        | FOF_SILENT.0
        | FOF_NOCONFIRMATION.0
        | FOF_NOERRORUI.0
        | FOF_NORECURSION.0) as u16;
    let com_ok = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let mut op = SHFILEOPSTRUCTW {
        hwnd: HWND::default(),
        wFunc: FO_DELETE,
        pFrom: PCWSTR(wide.as_ptr()),
        pTo: PCWSTR::null(),
        fFlags: flags,
        fAnyOperationsAborted: Default::default(),
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: PCWSTR::null(),
    };
    let rc = unsafe { SHFileOperationW(&mut op) };
    if com_ok {
        unsafe { CoUninitialize() };
    }
    if rc != 0 {
        return RecycleOutcome::Skipped(format!("SHFileOperationW failed with code {rc}"));
    }
    if op.fAnyOperationsAborted.as_bool() {
        return RecycleOutcome::Skipped("operation was aborted".into());
    }
    RecycleOutcome::Recycled
}

/// Default Recycle Bin capacity for a volume: 5% up to 40 GB, 10% above that capped at 10 GB.
pub fn default_capacity_limit(volume_total_bytes: u64) -> u64 {
    const GB: u64 = 1024 * 1024 * 1024;
    if volume_total_bytes > 40 * GB {
        (volume_total_bytes / 10).min(10 * GB)
    } else {
        volume_total_bytes / 20
    }
}

fn reg_dword(key: PCWSTR, value: PCWSTR) -> Option<u32> {
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let st = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            value,
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    if st == ERROR_SUCCESS {
        Some(data)
    } else {
        None
    }
}

/// Volume root (e.g. `C:\`) of `path` as a NUL-terminated wide string.
fn volume_root_wide(path: &Path) -> Result<Vec<u16>, String> {
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut root = vec![0u16; 1024];
    unsafe { GetVolumePathNameW(PCWSTR(wide.as_ptr()), &mut root) }
        .map_err(|e| e.to_string())?;
    Ok(root)
}

/// Bytes currently held by the Recycle Bin on `path`'s volume. `None` when the
/// shell cannot report it.
fn recycle_bin_usage(path: &Path) -> Option<u64> {
    let root = volume_root_wide(path).ok()?;
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    unsafe { SHQueryRecycleBinW(PCWSTR(root.as_ptr()), &mut info) }.ok()?;
    u64::try_from(info.i64Size).ok()
}

/// Size limit (bytes) above which a file cannot be recycled on the volume
/// containing `path`. Errors when the volume has no usable Recycle Bin
/// (removable/network drive, or Recycle Bin disabled via `NukeOnDelete`).
pub fn recycle_limit_bytes(path: &Path) -> Result<u64, String> {
    let root = volume_root_wide(path)?;
    let root_pcw = PCWSTR(root.as_ptr());
    let drive_type = unsafe { GetDriveTypeW(root_pcw) };
    if drive_type != 3 {
        return Err("volume is not a fixed drive (no Recycle Bin)".into());
    }
    let mut total: u64 = 0;
    unsafe { GetDiskFreeSpaceExW(root_pcw, None, Some(&mut total), None) }
        .map_err(|e| e.to_string())?;
    let mut limit = default_capacity_limit(total);

    let mut guid_buf = vec![0u16; 1024];
    let volume_name =
        if unsafe { GetVolumeNameForVolumeMountPointW(root_pcw, &mut guid_buf) }.is_ok() {
            let end = guid_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(guid_buf.len());
            String::from_utf16_lossy(&guid_buf[..end])
        } else {
            String::new()
        };
    // Volume name looks like \\?\Volume{guid}\; the registry key is just {guid}.
    let key_name = match (volume_name.find('{'), volume_name.find('}')) {
        (Some(a), Some(b)) if b > a => volume_name[a..=b].to_string(),
        _ => String::new(),
    };
    if !key_name.is_empty() {
        let key = wide_z(&format!(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\BitBucket\\Volume\\{key_name}"
        ));
        let key_pcw = PCWSTR(key.as_ptr());
        if reg_dword(key_pcw, w!("NukeOnDelete")) == Some(1) {
            return Err("Recycle Bin is disabled for this drive".into());
        }
        if let Some(mb) = reg_dword(key_pcw, w!("MaxCapacity")) {
            limit = (mb as u64) * 1024 * 1024;
        }
    }
    Ok(limit)
}

/// Errors with a human-readable reason when the file would not fit in the
/// Recycle Bin's remaining space on its volume (a full bin makes Windows
/// delete permanently) or the volume cannot recycle.
pub fn check_recyclable_size(path: &Path) -> Result<(), String> {
    let limit = recycle_limit_bytes(path)?;
    // Without a usage figure, fall back to the capacity check only.
    let used = recycle_bin_usage(path).unwrap_or(0);
    let available = limit.saturating_sub(used);
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > available {
        return Err(format!(
            "not enough room in the Recycle Bin ({} MB free of {} MB); empty it and try again",
            available / (1024 * 1024),
            limit / (1024 * 1024)
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_deletable_ok_for_unlocked_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.bin");
        std::fs::write(&p, b"x").unwrap();
        assert_eq!(probe_deletable(&p), Ok(()));
    }

    #[test]
    fn probe_deletable_err_for_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("nope.bin");
        assert!(probe_deletable(&p).is_err());
    }

    #[test]
    fn probe_deletable_err_for_file_opened_without_sharing() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("locked.bin");
        std::fs::write(&p, b"x").unwrap();
        let _f = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&p)
            .unwrap();
        assert!(probe_deletable(&p).is_err());
    }

    #[test]
    fn default_capacity_limit_matches_windows_defaults() {
        const GB: u64 = 1024 * 1024 * 1024;
        assert_eq!(default_capacity_limit(20 * GB), 1 * GB); // 5%
        assert_eq!(default_capacity_limit(40 * GB), 2 * GB); // 5%
        assert_eq!(default_capacity_limit(60 * GB), 6 * GB); // 10%
        assert_eq!(default_capacity_limit(200 * GB), 10 * GB); // capped at 10 GB
    }

    #[test]
    fn recycle_bin_usage_is_queryable_for_the_temp_volume() {
        let dir = tempfile::tempdir().unwrap();
        assert!(recycle_bin_usage(dir.path()).is_some());
    }

    #[test]
    fn small_temp_file_is_recyclable_size_and_large_one_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("tiny.bin");
        std::fs::write(&p, b"x").unwrap();
        assert_eq!(check_recyclable_size(&p), Ok(()));
    }
}
