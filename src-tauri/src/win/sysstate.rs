//! System state checks: Game Mode (HKCU) and HAGS (HKLM, read-only).

use anyhow::{anyhow, Result};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegGetValueW, RegSetKeyValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_DWORD,
    RRF_RT_REG_DWORD,
};

const GAME_BAR_KEY: PCWSTR = w!("Software\\Microsoft\\GameBar");
const GAME_MODE_VALUE: PCWSTR = w!("AutoGameModeEnabled");
const GRAPHICS_DRIVERS_KEY: PCWSTR = w!("SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers");
const HAGS_VALUE: PCWSTR = w!("HwSchMode");

fn read_dword(hkey: HKEY, subkey: PCWSTR, value: PCWSTR) -> Option<u32> {
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            hkey,
            subkey,
            value,
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    if status == ERROR_SUCCESS {
        Some(data)
    } else {
        None
    }
}

pub fn game_mode_enabled() -> bool {
    read_dword(HKEY_CURRENT_USER, GAME_BAR_KEY, GAME_MODE_VALUE) == Some(1)
}

/// Turns Game Mode on if it is off. Returns `true` when it changed the value.
pub fn ensure_game_mode() -> Result<bool> {
    if game_mode_enabled() {
        return Ok(false);
    }
    let data: u32 = 1;
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            GAME_BAR_KEY,
            GAME_MODE_VALUE,
            REG_DWORD.0,
            Some(&data as *const u32 as *const core::ffi::c_void),
            std::mem::size_of::<u32>() as u32,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(anyhow!(
            "writing HKCU GameBar\\AutoGameModeEnabled failed with error {}",
            status.0
        ));
    }
    Ok(true)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HagsMode {
    Enabled,
    Disabled,
    Unknown,
}

/// Maps `HwSchMode` (2 = enabled, 1 = disabled) to `HagsMode`.
pub fn hags_mode_from_value(v: Option<u32>) -> HagsMode {
    match v {
        Some(2) => HagsMode::Enabled,
        Some(1) => HagsMode::Disabled,
        _ => HagsMode::Unknown,
    }
}

/// Reads HAGS state from HKLM (read-only; Redline never changes it).
pub fn hags_mode() -> HagsMode {
    hags_mode_from_value(read_dword(HKEY_LOCAL_MACHINE, GRAPHICS_DRIVERS_KEY, HAGS_VALUE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hags_mode_from_value_maps_2_enabled_1_disabled_else_unknown() {
        assert_eq!(hags_mode_from_value(Some(2)), HagsMode::Enabled);
        assert_eq!(hags_mode_from_value(Some(1)), HagsMode::Disabled);
        assert_eq!(hags_mode_from_value(Some(0)), HagsMode::Unknown);
        assert_eq!(hags_mode_from_value(Some(3)), HagsMode::Unknown);
        assert_eq!(hags_mode_from_value(None), HagsMode::Unknown);
    }

    #[test]
    fn read_only_queries_do_not_panic() {
        let _ = game_mode_enabled();
        let _ = hags_mode();
    }
}
