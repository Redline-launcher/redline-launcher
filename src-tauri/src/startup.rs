//! Start-with-Windows: HKCU `Software\Microsoft\Windows\CurrentVersion\Run`.
//! Unelevated (per-user), no scheduled task or service involved.

use anyhow::{anyhow, Context, Result};
use serde::Serialize;
use std::path::Path;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegEnumValueW, RegOpenKeyExW, RegSetKeyValueW,
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE,
    REG_SZ, REG_VALUE_TYPE,
};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const DISABLED_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run-Redline-Disabled";
const VALUE_NAME: &str = "Redline";

/// Command line stored in the Run value: the exe path, always quoted.
pub fn startup_command_line(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Adds or removes the `Redline` value under the current user's Run key.
pub fn apply(enabled: bool) -> Result<()> {
    let key = wide(RUN_KEY);
    let name = wide(VALUE_NAME);
    if enabled {
        let exe = std::env::current_exe().context("locating the Redline executable")?;
        let cmd = wide(&startup_command_line(&exe));
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
                REG_SZ.0,
                Some(cmd.as_ptr() as *const core::ffi::c_void),
                (cmd.len() * std::mem::size_of::<u16>()) as u32,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(anyhow!(
                "writing HKCU Run\\{VALUE_NAME} failed with error {}",
                status.0
            ));
        }
    } else {
        let status = unsafe {
            RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
            )
        };
        if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND {
            return Err(anyhow!(
                "removing HKCU Run\\{VALUE_NAME} failed with error {}",
                status.0
            ));
        }
    }
    Ok(())
}

/// One entry of the Windows startup list.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct StartupApp {
    pub name: String,
    pub command: String,
    /// `"hkcu"` (per-user, togglable) or `"hklm"` (machine, read-only here).
    pub hive: String,
    pub enabled: bool,
    /// Redline's own start-with-Windows entry.
    pub own: bool,
}

/// Reads every string value of `subkey`, skipping the default value.
fn read_values(hive: HKEY, subkey: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let key = wide(subkey);
    let mut handle = HKEY::default();
    let opened = unsafe { RegOpenKeyExW(hive, PCWSTR(key.as_ptr()), Some(0), KEY_READ, &mut handle) };
    if opened != ERROR_SUCCESS {
        return out;
    }
    let mut index = 0u32;
    loop {
        let mut name = vec![0u16; 512];
        let mut name_len = name.len() as u32;
        let mut data = vec![0u8; 8192];
        let mut data_len = data.len() as u32;
        let mut ty: u32 = 0;
        let status = unsafe {
            RegEnumValueW(
                handle,
                index,
                Some(PWSTR(name.as_mut_ptr())),
                &mut name_len,
                None,
                Some(&mut ty),
                Some(data.as_mut_ptr()),
                Some(&mut data_len),
            )
        };
        if status != ERROR_SUCCESS {
            break;
        }
        index += 1;
        let n = String::from_utf16_lossy(&name[..name_len as usize]);
        if n.is_empty() {
            continue;
        }
        if ty == REG_SZ.0 || ty == REG_EXPAND_SZ.0 {
            let units: Vec<u16> = data[..data_len as usize]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let value = String::from_utf16_lossy(&units)
                .trim_end_matches('\0')
                .to_string();
            out.push((n, value));
        }
    }
    unsafe {
        let _ = RegCloseKey(handle);
    }
    out
}

/// Startup entries from HKCU and HKLM Run, plus entries Redline disabled
/// (kept in a backup key so they can be enabled again).
pub fn list_apps() -> Vec<StartupApp> {
    let mut apps = Vec::new();
    for (hive, hive_name) in [(HKEY_CURRENT_USER, "hkcu"), (HKEY_LOCAL_MACHINE, "hklm")] {
        for (name, command) in read_values(hive, RUN_KEY) {
            let own = hive_name == "hkcu" && name == VALUE_NAME;
            apps.push(StartupApp {
                name,
                command,
                hive: hive_name.into(),
                enabled: true,
                own,
            });
        }
    }
    for (name, command) in read_values(HKEY_CURRENT_USER, DISABLED_KEY) {
        let own = name == VALUE_NAME;
        apps.push(StartupApp {
            name,
            command,
            hive: "hkcu".into(),
            enabled: false,
            own,
        });
    }
    apps.sort_by(|a, b| {
        b.enabled
            .cmp(&a.enabled)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    apps
}

fn write_value(hive: HKEY, subkey: &str, name: &str, value: &str) -> Result<()> {
    let k = wide(subkey);
    let n = wide(name);
    let v: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let mut handle = HKEY::default();
    let opened = unsafe {
        RegCreateKeyExW(
            hive,
            PCWSTR(k.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut handle,
            None,
        )
    };
    if opened != ERROR_SUCCESS {
        return Err(anyhow!("opening {subkey} failed with error {}", opened.0));
    }
    let status = unsafe {
        RegSetKeyValueW(
            handle,
            PCWSTR::null(),
            PCWSTR(n.as_ptr()),
            REG_SZ.0,
            Some(v.as_ptr() as *const core::ffi::c_void),
            (v.len() * std::mem::size_of::<u16>()) as u32,
        )
    };
    unsafe {
        let _ = RegCloseKey(handle);
    }
    if status != ERROR_SUCCESS {
        return Err(anyhow!("writing {subkey}\\{name} failed with error {}", status.0));
    }
    Ok(())
}

fn delete_value(hive: HKEY, subkey: &str, name: &str) -> Result<()> {
    let k = wide(subkey);
    let n = wide(name);
    let status = unsafe { RegDeleteKeyValueW(hive, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr())) };
    if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND {
        return Err(anyhow!("removing {subkey}\\{name} failed with error {}", status.0));
    }
    Ok(())
}

/// Enables or disables a per-user startup entry by moving it between the Run
/// key and Redline's backup key. Machine-wide (HKLM) entries are refused.
pub fn set_enabled(name: &str, enabled: bool) -> Result<()> {
    if name.is_empty() {
        return Err(anyhow!("empty startup entry name"));
    }
    if enabled {
        let command = read_values(HKEY_CURRENT_USER, DISABLED_KEY)
            .into_iter()
            .find(|(n, _)| n == name)
            .map(|(_, c)| c)
            .ok_or_else(|| anyhow!("{name} is not in the disabled list"))?;
        write_value(HKEY_CURRENT_USER, RUN_KEY, name, &command)?;
        delete_value(HKEY_CURRENT_USER, DISABLED_KEY, name)?;
    } else {
        let command = read_values(HKEY_CURRENT_USER, RUN_KEY)
            .into_iter()
            .find(|(n, _)| n == name)
            .map(|(_, c)| c)
            .ok_or_else(|| anyhow!("{name} is not a per-user startup entry"))?;
        write_value(HKEY_CURRENT_USER, DISABLED_KEY, name, &command)?;
        delete_value(HKEY_CURRENT_USER, RUN_KEY, name)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_command_line_quotes_exe_path() {
        assert_eq!(
            startup_command_line(Path::new(r"C:\Program Files\Redline\redline.exe")),
            "\"C:\\Program Files\\Redline\\redline.exe\""
        );
        assert_eq!(
            startup_command_line(Path::new(r"D:\redline.exe")),
            "\"D:\\redline.exe\""
        );
    }
}
