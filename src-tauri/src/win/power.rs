//! Power plan control via powrprof (no powercfg subprocess).

use anyhow::{anyhow, Result};
use serde::Serialize;
use windows::core::GUID;
use windows::Win32::Foundation::{LocalFree, ERROR_MORE_DATA, ERROR_SUCCESS, HLOCAL};
use windows::Win32::System::Power::{
    PowerEnumerate, PowerGetActiveScheme, PowerReadFriendlyName, PowerSetActiveScheme, ACCESS_SCHEME,
};

pub const PLAN_HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
pub const PLAN_ULTIMATE_PERFORMANCE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

fn parse_guid(s: &str) -> Option<GUID> {
    let hex: String = s
        .trim()
        .trim_start_matches('{')
        .trim_end_matches('}')
        .chars()
        .filter(|c| *c != '-')
        .collect();
    if hex.len() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u128::from_str_radix(&hex, 16).ok().map(GUID::from_u128)
}

fn guid_to_string(g: &GUID) -> String {
    let v = g.to_u128();
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        (v >> 96) as u32,
        ((v >> 80) & 0xffff) as u16,
        ((v >> 64) & 0xffff) as u16,
        ((v >> 48) & 0xffff) as u16,
        v & 0xffff_ffff_ffff
    )
}

fn scheme_guids() -> Vec<GUID> {
    let mut out = Vec::new();
    for index in 0u32..512 {
        let mut buf = [0u8; 16];
        let mut size = buf.len() as u32;
        let status = unsafe {
            PowerEnumerate(
                None,
                None,
                None,
                ACCESS_SCHEME,
                index,
                Some(buf.as_mut_ptr()),
                &mut size,
            )
        };
        if status == ERROR_SUCCESS && size as usize == std::mem::size_of::<GUID>() {
            let g = unsafe { std::ptr::read_unaligned(buf.as_ptr() as *const GUID) };
            out.push(g);
        } else if status == ERROR_MORE_DATA {
            continue;
        } else {
            break;
        }
    }
    out
}

/// GUID of the active power plan, lowercase and without braces.
pub fn active_plan_guid() -> Result<String> {
    let mut p: *mut GUID = std::ptr::null_mut();
    let status = unsafe { PowerGetActiveScheme(None, &mut p) };
    if status != ERROR_SUCCESS || p.is_null() {
        return Err(anyhow!("PowerGetActiveScheme failed with error {}", status.0));
    }
    let g = unsafe { *p };
    unsafe {
        LocalFree(Some(HLOCAL(p as *mut core::ffi::c_void)));
    }
    Ok(guid_to_string(&g))
}

pub fn set_active_plan(guid: &str) -> Result<()> {
    let g = parse_guid(guid).ok_or_else(|| anyhow!("invalid power plan GUID: {guid}"))?;
    let status = unsafe { PowerSetActiveScheme(None, Some(&g)) };
    if status != ERROR_SUCCESS {
        return Err(anyhow!(
            "PowerSetActiveScheme({guid}) failed with error {}",
            status.0
        ));
    }
    Ok(())
}

/// One installed power plan, as the Performance page lists it.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PowerPlan {
    pub guid: String,
    pub name: String,
    pub active: bool,
}

/// Every installed power plan with friendly names, active flag included.
pub fn list_plans() -> Vec<PowerPlan> {
    let active = active_plan_guid().unwrap_or_default();
    scheme_guids()
        .iter()
        .map(|g| {
            let guid = guid_to_string(g);
            PowerPlan {
                name: plan_friendly_name(&guid).unwrap_or_else(|| guid.clone()),
                active: guid == active,
                guid,
            }
        })
        .collect()
}

pub fn power_scheme_exists(guid: &str) -> bool {
    // Installed schemes don't change during a session; enumerate once.
    static SCHEMES: std::sync::OnceLock<Vec<GUID>> = std::sync::OnceLock::new();
    match parse_guid(guid) {
        Some(g) => SCHEMES.get_or_init(scheme_guids).contains(&g),
        None => false,
    }
}

pub fn plan_friendly_name(guid: &str) -> Option<String> {
    let g = parse_guid(guid)?;
    let mut size: u32 = 0;
    unsafe {
        let _ = PowerReadFriendlyName(None, Some(&g), None, None, None, &mut size);
    }
    if size == 0 {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let status =
        unsafe { PowerReadFriendlyName(None, Some(&g), None, None, Some(buf.as_mut_ptr()), &mut size) };
    if status != ERROR_SUCCESS {
        return None;
    }
    let units: Vec<u16> = buf[..size as usize]
        .as_chunks::<2>().0.iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let s = String::from_utf16_lossy(&units);
    let s = s.trim_end_matches('\0').trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_guids_are_lowercase_braced_less() {
        for g in [PLAN_HIGH_PERFORMANCE, PLAN_ULTIMATE_PERFORMANCE] {
            assert_eq!(g.len(), 36, "bad guid {g}");
            assert_eq!(g, g.to_ascii_lowercase());
            assert!(!g.contains('{') && !g.contains('}'));
            assert_eq!(g.chars().filter(|c| *c == '-').count(), 4);
        }
        assert_ne!(PLAN_HIGH_PERFORMANCE, PLAN_ULTIMATE_PERFORMANCE);
    }

    #[test]
    fn guid_string_round_trip() {
        let s = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
        let g = parse_guid(s).unwrap();
        assert_eq!(guid_to_string(&g), s);
        let up = parse_guid("{8C5E7FDA-E8BF-4A96-9A85-A6E23A8C635C}").unwrap();
        assert_eq!(up, g);
        assert!(parse_guid("nope").is_none());
        assert!(parse_guid("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635").is_none());
    }

    #[test]
    fn active_plan_guid_returns_a_guid() {
        let g = active_plan_guid().expect("active power plan");
        assert_eq!(g.len(), 36, "got {g}");
        assert_eq!(g, g.to_ascii_lowercase());
        assert!(power_scheme_exists(&g), "{g} should be an existing scheme");
        let name = plan_friendly_name(&g).expect("friendly name");
        assert!(!name.is_empty());
    }

    #[test]
    fn high_performance_scheme_has_a_name_when_installed() {
        // Users (or tools like Razer Cortex) can delete the scheme, so only
        // check the name when it is present; the boost falls back otherwise.
        if power_scheme_exists(PLAN_HIGH_PERFORMANCE) {
            assert!(plan_friendly_name(PLAN_HIGH_PERFORMANCE).is_some());
        }
    }

    #[test]
    fn list_plans_includes_the_active_plan() {
        let plans = list_plans();
        assert!(!plans.is_empty());
        assert!(plans.iter().all(|p| p.guid.len() == 36 && !p.name.is_empty()));
        let active = plans.iter().filter(|p| p.active).count();
        assert!(active <= 1, "at most one active plan");
        if let Ok(current) = active_plan_guid() {
            assert!(plans.iter().any(|p| p.guid == current && p.active));
        }
    }

    #[test]
    fn bogus_guid_is_not_a_scheme() {
        assert!(!power_scheme_exists("00000000-0000-0000-0000-000000000000"));
        assert!(!power_scheme_exists("not-a-guid"));
        assert!(plan_friendly_name("not-a-guid").is_none());
    }
}
