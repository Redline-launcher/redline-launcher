//! Temperature, best effort and vendor-neutral: no admin rights, no kernel
//! driver, no extra software.
//!
//! - GPU: the vendor driver's own library (NVML for NVIDIA, ADL for AMD).
//! - CPU: the ACPI thermal zone Windows exposes through WMI (any processor).
//!
//! Every source can legitimately be missing, so callers get `None` and the UI
//! says so instead of showing a made-up number.

use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{s, w};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Temperature {
    pub celsius: f32,
    pub source: &'static str,
}

fn plausible(celsius: f32) -> Option<f32> {
    (celsius > 0.0 && celsius < 150.0).then_some(celsius)
}

// ---- GPU: NVIDIA NVML ------------------------------------------------------

type NvmlInit = unsafe extern "C" fn() -> i32;
type NvmlShutdown = unsafe extern "C" fn() -> i32;
type NvmlGetHandle = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
type NvmlGetTemperature = unsafe extern "C" fn(*mut c_void, i32, *mut u32) -> i32;

const NVML_SUCCESS: i32 = 0;
const NVML_TEMPERATURE_GPU: i32 = 0;

fn nvidia_temperature() -> Option<f32> {
    unsafe {
        let lib = LoadLibraryW(w!("nvml.dll")).ok()?;
        let resolve = |name| GetProcAddress(lib, name);
        let init: NvmlInit = std::mem::transmute(
            resolve(s!("nvmlInit_v2")).or_else(|| resolve(s!("nvmlInit")))?,
        );
        let shutdown: NvmlShutdown =
            std::mem::transmute(resolve(s!("nvmlShutdown"))?);
        let get_handle: NvmlGetHandle = std::mem::transmute(
            resolve(s!("nvmlDeviceGetHandleByIndex_v2"))
                .or_else(|| resolve(s!("nvmlDeviceGetHandleByIndex")))?,
        );
        let get_temperature: NvmlGetTemperature =
            std::mem::transmute(resolve(s!("nvmlDeviceGetTemperature"))?);

        if init() != NVML_SUCCESS {
            return None;
        }
        let mut device: *mut c_void = std::ptr::null_mut();
        let mut temperature = 0u32;
        let value = if get_handle(0, &mut device) == NVML_SUCCESS
            && get_temperature(device, NVML_TEMPERATURE_GPU, &mut temperature) == NVML_SUCCESS
        {
            plausible(temperature as f32)
        } else {
            None
        };
        let _ = shutdown();
        value
    }
}

// ---- GPU: AMD ADL ----------------------------------------------------------

type AdlMainControlCreate =
    unsafe extern "C" fn(Option<unsafe extern "C" fn(i32) -> *mut c_void>, i32, *mut *mut c_void) -> i32;
type AdlMainControlDestroy = unsafe extern "C" fn(*mut c_void) -> i32;
type AdlAdapterTemperatureGet =
    unsafe extern "C" fn(*mut c_void, i32, i32, *mut i32) -> i32;

// ADL allocates through this callback; the CRT's malloc is what it expects.
extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

unsafe extern "C" fn adl_malloc(size: i32) -> *mut c_void {
    malloc(size.max(0) as usize)
}

/// ADL exposes several thermal controllers per adapter and the enum values
/// differ between driver generations, so every type is probed and the highest
/// plausible reading is used.
fn amd_temperature() -> Option<f32> {
    unsafe {
        let lib = LoadLibraryW(w!("atiadlxx.dll")).ok()?;
        let resolve = |name| GetProcAddress(lib, name);
        let create: AdlMainControlCreate =
            std::mem::transmute(resolve(s!("ADL2_Main_Control_Create"))?);
        let destroy: AdlMainControlDestroy =
            std::mem::transmute(resolve(s!("ADL2_Main_Control_Destroy"))?);
        let get_temperature: AdlAdapterTemperatureGet =
            std::mem::transmute(resolve(s!("ADL2_Adapter_Temperature_Get"))?);

        let mut context: *mut c_void = std::ptr::null_mut();
        if create(Some(adl_malloc), 1, &mut context) != 0 || context.is_null() {
            return None;
        }
        let mut best: Option<f32> = None;
        for thermal_type in 0..=8 {
            let mut temperature: i32 = 0;
            if get_temperature(context, 0, thermal_type, &mut temperature) == 0 {
                if let Some(celsius) = plausible(temperature as f32) {
                    best = Some(best.map_or(celsius, |b: f32| b.max(celsius)));
                }
            }
        }
        let _ = destroy(context);
        best
    }
}

fn gpu_temperature() -> Option<f32> {
    nvidia_temperature().or_else(amd_temperature)
}

// ---- CPU: ACPI thermal zone via WMI ----------------------------------------

#[derive(serde::Deserialize)]
struct ThermalZone {
    #[serde(rename = "CurrentTemperature")]
    current_temperature: u32,
}

fn query_acpi() -> Option<f32> {
    // WMIConnection is per-thread and not Send, so each query gets its own
    // short-lived thread with its own COM apartment.
    std::thread::spawn(|| -> Option<f32> {
        let connection = wmi::WMIConnection::with_namespace_path("ROOT\\WMI").ok()?;
        let zones: Vec<ThermalZone> = connection
            .raw_query("SELECT CurrentTemperature FROM MSAcpi_ThermalZoneTemperature")
            .ok()?;
        let hottest = zones.iter().map(|z| z.current_temperature).max()?;
        if hottest == 0 {
            return None;
        }
        // Tenths of a Kelvin.
        let celsius = hottest as f32 / 10.0 - 273.15;
        plausible(celsius)
    })
    .join()
    .ok()
    .flatten()
}

/// ACPI queries are slow, so the value is reused for a few seconds.
fn cpu_temperature() -> Option<f32> {
    static CACHE: OnceLock<Mutex<Option<(Instant, Option<f32>)>>> = OnceLock::new();
    const TTL: Duration = Duration::from_secs(5);
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, value)) = *guard {
        if at.elapsed() < TTL {
            return value;
        }
    }
    let value = query_acpi();
    *guard = Some((Instant::now(), value));
    value
}

/// The best available reading: GPU first, then the ACPI CPU zone.
pub fn read() -> Option<Temperature> {
    if let Some(celsius) = gpu_temperature() {
        return Some(Temperature {
            celsius,
            source: "GPU",
        });
    }
    cpu_temperature().map(|celsius| Temperature {
        celsius,
        source: "CPU",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plausibility_filter() {
        assert_eq!(plausible(45.0), Some(45.0));
        assert_eq!(plausible(0.0), None);
        assert_eq!(plausible(-5.0), None);
        assert_eq!(plausible(200.0), None);
    }

    #[test]
    fn reading_is_absent_or_plausible() {
        if let Some(t) = read() {
            assert!(t.celsius > 0.0 && t.celsius < 150.0, "implausible {}", t.celsius);
            assert!(t.source == "GPU" || t.source == "CPU");
        }
    }
}
