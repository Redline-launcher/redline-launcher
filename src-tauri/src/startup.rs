//! Start-with-Windows: HKCU `Software\Microsoft\Windows\CurrentVersion\Run`.
//! Unelevated (per-user), no scheduled task or service involved.

use anyhow::{anyhow, Context, Result};
use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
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
