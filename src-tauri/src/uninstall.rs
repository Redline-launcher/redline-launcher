//! Finds and launches the NSIS uninstaller for installed copies.

use anyhow::Result;
use std::path::PathBuf;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
    HKEY_LOCAL_MACHINE, KEY_READ,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn read_string(hive: HKEY, subkey: &str, value: &str) -> Option<String> {
    let k = wide(subkey);
    let v = wide(value);
    let mut handle = HKEY::default();
    if unsafe { RegOpenKeyExW(hive, PCWSTR(k.as_ptr()), Some(0), KEY_READ, &mut handle) }
        != ERROR_SUCCESS
    {
        return None;
    }
    let mut ty = windows::Win32::System::Registry::REG_VALUE_TYPE::default();
    let mut size: u32 = 0;
    let status = unsafe {
        RegQueryValueExW(
            handle,
            PCWSTR(v.as_ptr()),
            None,
            Some(&mut ty),
            None,
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS || size == 0 || (ty != windows::Win32::System::Registry::REG_SZ && ty != windows::Win32::System::Registry::REG_EXPAND_SZ) {
        let _ = unsafe { RegCloseKey(handle) };
        return None;
    }
    let mut buf = vec![0u16; (size as usize).div_ceil(2)];
    let status = unsafe {
        RegQueryValueExW(
            handle,
            PCWSTR(v.as_ptr()),
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut size),
        )
    };
    let _ = unsafe { RegCloseKey(handle) };
    if status != ERROR_SUCCESS {
        return None;
    }
    let text = String::from_utf16_lossy(&buf[..(size as usize / 2).min(buf.len())]);
    let text = text.trim_end_matches('\0').trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// Looks for a Redline uninstall entry in HKCU/HKLM Uninstall keys.
fn from_registry() -> Option<PathBuf> {
    const ROOT: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let key = wide(ROOT);
        let mut handle = HKEY::default();
        if unsafe { RegOpenKeyExW(hive, PCWSTR(key.as_ptr()), Some(0), KEY_READ, &mut handle) }
            != ERROR_SUCCESS
        {
            continue;
        }
        let mut index = 0u32;
        let mut found = None;
        loop {
            let mut name = vec![0u16; 512];
            let mut len = name.len() as u32;
            let status = unsafe {
                RegEnumKeyExW(
                    handle,
                    index,
                    Some(PWSTR(name.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if status != ERROR_SUCCESS {
                break;
            }
            index += 1;
            let subkey = format!("{ROOT}\\{}", String::from_utf16_lossy(&name[..len as usize]));
            let display = read_string(hive, &subkey, "DisplayName").unwrap_or_default();
            if display.eq_ignore_ascii_case("Redline") {
                if let Some(cmd) = read_string(hive, &subkey, "UninstallString") {
                    // NSIS quotes the path; strip surrounding quotes and args.
                    let trimmed = cmd.trim().trim_matches('"');
                    let path = PathBuf::from(trimmed.split(" /").next().unwrap_or(trimmed));
                    if path.is_file() {
                        found = Some(path);
                        break;
                    }
                }
            }
        }
        let _ = unsafe { RegCloseKey(handle) };
        if found.is_some() {
            return found;
        }
    }
    None
}

/// Returns the uninstaller path for an installed copy, or `None` for portable.
pub fn find_uninstaller() -> Option<PathBuf> {
    if let Some(path) = from_registry() {
        return Some(path);
    }
    let exe = std::env::current_exe().ok()?;
    let sibling = exe.parent()?.join("Unins000.exe");
    sibling.is_file().then_some(sibling)
}

/// Starts the uninstaller (it will ask for confirmation) and returns.
pub fn launch_uninstaller() -> Result<()> {
    let path = find_uninstaller().ok_or_else(|| anyhow::anyhow!("no uninstaller found"))?;
    std::process::Command::new(path)
        .spawn()
        .map(|_| ())
        .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_uninstaller_does_not_panic() {
        let _ = find_uninstaller();
    }

    #[test]
    fn wide_is_nul_terminated() {
        assert_eq!(wide("abc"), vec![b'a' as u16, b'b' as u16, b'c' as u16, 0]);
    }
}
