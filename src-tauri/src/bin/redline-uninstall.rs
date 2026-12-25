#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Standalone Redline uninstaller.
//!
//! 1. Asks for confirmation.
//! 2. Closes any running Redline.exe processes so files aren't locked.
//! 3. Runs the NSIS uninstaller if Redline was installed with the setup.
//! 4. Otherwise removes the portable exe, startup entry and local data folder.
//! 5. Reports what was removed.

use std::path::PathBuf;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteKeyValueW, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_EXPAND_SZ, REG_SZ,
};
use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, MB_ICONINFORMATION, MB_ICONWARNING, MB_YESNO,
    IDYES,
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const UNINSTALL_ROOT: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn msg(text: &str, caption: &str, flags: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(wide(text).as_ptr()),
            PCWSTR(wide(caption).as_ptr()),
            flags,
        )
    }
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
    if unsafe {
        RegQueryValueExW(
            handle,
            PCWSTR(v.as_ptr()),
            None,
            Some(&mut ty),
            None,
            Some(&mut size),
        )
    } != ERROR_SUCCESS
        || size == 0
        || (ty != REG_SZ && ty != REG_EXPAND_SZ)
    {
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

fn find_nsis_uninstaller() -> Option<PathBuf> {
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let key = wide(UNINSTALL_ROOT);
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
            if unsafe {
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
            } != ERROR_SUCCESS
            {
                break;
            }
            index += 1;
            let subkey = format!(
                "{UNINSTALL_ROOT}\\{}",
                String::from_utf16_lossy(&name[..len as usize])
            );
            if read_string(hive, &subkey, "DisplayName")
                .unwrap_or_default()
                .eq_ignore_ascii_case("Redline")
            {
                if let Some(cmd) = read_string(hive, &subkey, "UninstallString") {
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
    std::env::current_exe()
        .ok()?
        .parent()
        .map(|p| p.join("Unins000.exe"))
        .filter(|p| p.is_file())
}

/// Terminates running Redline.exe instances (not this uninstaller) so their
/// executable and database files can be deleted.
fn close_running_redline() -> usize {
    let me = std::process::id();
    let mut killed = 0usize;
    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return killed;
    };
    let mut pe = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut ok = unsafe { Process32FirstW(snap, &mut pe) }.is_ok();
    while ok {
        let pid = pe.th32ProcessID;
        let name = String::from_utf16_lossy(&pe.szExeFile)
            .trim_end_matches('\0')
            .to_ascii_lowercase();
        if pid != me && name == "redline.exe" {
            let handle: HANDLE = unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) }.unwrap_or_default();
            if !handle.is_invalid() {
                let terminated = unsafe { TerminateProcess(handle, 0) }.is_ok();
                unsafe {
                    let _ = CloseHandle(handle);
                }
                if terminated {
                    killed += 1;
                }
            }
        }
        ok = unsafe { Process32NextW(snap, &mut pe) }.is_ok();
    }
    unsafe {
        let _ = CloseHandle(snap);
    }
    killed
}

fn remove_run_entry() {
    let key = wide(RUN_KEY);
    let name = wide("Redline");
    let _ = unsafe {
        RegDeleteKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
        )
    };
}

fn main() {
    if msg(
        "Remove Redline from this PC?\n\nYour game library, settings and playtime will be deleted.",
        "Uninstall Redline",
        MB_YESNO | MB_ICONWARNING,
    ) != IDYES
    {
        return;
    }

    close_running_redline();
    std::thread::sleep(std::time::Duration::from_millis(300));
    remove_run_entry();

    let mut notes: Vec<String> = Vec::new();
    if let Some(uninstaller) = find_nsis_uninstaller() {
        match std::process::Command::new(&uninstaller).status() {
            Ok(status) => notes.push(format!("Installer uninstaller finished ({status}).")),
            Err(e) => notes.push(format!("Installer uninstaller failed: {e}")),
        }
    } else {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                for file in ["Redline.exe", "Redline-Setup.exe"] {
                    let target = dir.join(file);
                    if target.exists() {
                        match std::fs::remove_file(&target) {
                            Ok(()) => notes.push(format!("Removed {file}.")),
                            Err(e) => notes.push(format!("Could not remove {file}: {e}")),
                        }
                    }
                }
            }
        }
    }

    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let data = PathBuf::from(local).join("Redline");
        if data.exists() {
            match std::fs::remove_dir_all(&data) {
                Ok(()) => notes.push("Removed Redline data folder.".into()),
                Err(e) => notes.push(format!("Could not remove data folder: {e}")),
            }
        }
    }

    let text = if notes.is_empty() {
        "Redline was already removed.".to_string()
    } else {
        notes.join("\n")
    };
    let _ = msg(&text, "Uninstall Redline", MB_ICONINFORMATION);
}
