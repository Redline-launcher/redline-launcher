//! DXGI adapter enumeration and per-exe GPU preference (HKCU, no admin).

use anyhow::{anyhow, Result};
use serde::Serialize;
use std::sync::OnceLock;
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter3, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
    DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO,
};
use windows::Win32::System::Registry::{RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ};

const GPU_PREFS_KEY: PCWSTR = w!("Software\\Microsoft\\DirectX\\UserGpuPreferences");

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AdapterInfo {
    pub name: String,
    pub dedicated_vram: u64,
    pub is_software: bool,
}

pub fn enumerate_adapters() -> Vec<AdapterInfo> {
    let mut out = Vec::new();
    let factory: IDXGIFactory1 = match unsafe { CreateDXGIFactory1() } {
        Ok(f) => f,
        Err(_) => return out,
    };
    for i in 0u32.. {
        match unsafe { factory.EnumAdapters1(i) } {
            Ok(adapter) => {
                if let Ok(desc) = unsafe { adapter.GetDesc1() } {
                    let end = desc
                        .Description
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(desc.Description.len());
                    let name = String::from_utf16_lossy(&desc.Description[..end]);
                    let is_software =
                        (desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32)) != 0;
                    out.push(AdapterInfo {
                        name,
                        dedicated_vram: desc.DedicatedVideoMemory as u64,
                        is_software,
                    });
                }
            }
            Err(_) => break,
        }
    }
    out
}

/// Adapter list cached for the session; hardware does not change while the app
/// runs and DXGI enumeration costs ~8 ms on every call.
pub fn enumerate_adapters_cached() -> Vec<AdapterInfo> {
    static CACHE: OnceLock<Vec<AdapterInfo>> = OnceLock::new();
    CACHE.get_or_init(enumerate_adapters).clone()
}

/// The first hardware adapter, cached: adapter enumeration is expensive and
/// the hardware does not change while the app runs.
pub fn primary_adapter() -> Option<AdapterInfo> {
    static CACHE: OnceLock<Option<AdapterInfo>> = OnceLock::new();
    CACHE
        .get_or_init(|| enumerate_adapters().into_iter().find(|a| !a.is_software))
        .clone()
}

/// (used, budget) local video memory of the primary adapter, in bytes.
pub fn vram_usage() -> Option<(u64, u64)> {
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
    let adapter = unsafe { factory.EnumAdapters1(0) }.ok()?;
    let adapter3: IDXGIAdapter3 = adapter.cast().ok()?;
    let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
    unsafe {
        adapter3.QueryVideoMemoryInfo(
            0,
            DXGI_MEMORY_SEGMENT_GROUP_LOCAL,
            &mut info,
        )
    }
    .ok()?;
    Some((info.CurrentUsage, info.Budget))
}

/// True when there are at least two hardware adapters (hybrid laptop).
pub fn needs_gpu_binding(adapters: &[AdapterInfo]) -> bool {
    adapters.iter().filter(|a| !a.is_software).count() >= 2
}

pub fn gpu_preference_value() -> &'static str {
    "GpuPreference=2;"
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Writes `HKCU\Software\Microsoft\DirectX\UserGpuPreferences\<exe_path> = "GpuPreference=2;"`.
pub fn set_gpu_preference(exe_path: &str) -> Result<()> {
    let name = wide(exe_path);
    let data = wide(gpu_preference_value());
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            GPU_PREFS_KEY,
            PCWSTR(name.as_ptr()),
            REG_SZ.0,
            Some(data.as_ptr() as *const core::ffi::c_void),
            (data.len() * 2) as u32,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(anyhow!(
            "writing UserGpuPreferences for {exe_path} failed with error {}",
            status.0
        ));
    }
    Ok(())
}

pub fn get_gpu_preference(exe_path: &str) -> Option<String> {
    let name = wide(exe_path);
    let mut size: u32 = 0;
    let st = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            GPU_PREFS_KEY,
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
    };
    if st != ERROR_SUCCESS || size == 0 {
        return None;
    }
    let mut buf = vec![0u16; (size as usize).div_ceil(2)];
    let st = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            GPU_PREFS_KEY,
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    if st != ERROR_SUCCESS {
        return None;
    }
    let n = ((size as usize) / 2).min(buf.len());
    let s = String::from_utf16_lossy(&buf[..n]);
    Some(s.trim_end_matches('\0').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapter(name: &str, is_software: bool) -> AdapterInfo {
        AdapterInfo {
            name: name.into(),
            dedicated_vram: if is_software { 0 } else { 1 << 30 },
            is_software,
        }
    }

    #[test]
    fn needs_gpu_binding_true_for_igpu_plus_dgpu() {
        let a = vec![adapter("Intel Iris Xe", false), adapter("NVIDIA RTX", false)];
        assert!(needs_gpu_binding(&a));
    }

    #[test]
    fn needs_gpu_binding_false_for_single_adapter_or_software_only() {
        assert!(!needs_gpu_binding(&[adapter("NVIDIA RTX", false)]));
        assert!(!needs_gpu_binding(&[adapter("Microsoft Basic Render Driver", true)]));
        assert!(!needs_gpu_binding(&[
            adapter("NVIDIA RTX", false),
            adapter("Microsoft Basic Render Driver", true),
        ]));
        assert!(!needs_gpu_binding(&[]));
    }

    #[test]
    fn gpu_preference_value_is_exact() {
        assert_eq!(gpu_preference_value(), "GpuPreference=2;");
    }

    #[test]
    fn enumerate_adapters_finds_a_hardware_adapter() {
        let adapters = enumerate_adapters();
        assert!(
            adapters.iter().any(|a| !a.is_software && !a.name.is_empty()),
            "expected at least one hardware adapter, got {adapters:?}"
        );
    }
}
