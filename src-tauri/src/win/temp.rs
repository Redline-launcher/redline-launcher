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

/// Slow queries are cached for a few seconds.
fn cached(
    slot: &'static OnceLock<Mutex<Option<(Instant, Option<f32>)>>>,
    read: impl FnOnce() -> Option<f32>,
) -> Option<f32> {
    const TTL: Duration = Duration::from_secs(5);
    let cache = slot.get_or_init(|| Mutex::new(None));
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, value)) = *guard {
        if at.elapsed() < TTL {
            return value;
        }
    }
    let value = read();
    *guard = Some((Instant::now(), value));
    value
}

static ACPI_CACHE: OnceLock<Mutex<Option<(Instant, Option<f32>)>>> = OnceLock::new();
static LHM_CACHE: OnceLock<Mutex<Option<(Instant, Option<f32>)>>> = OnceLock::new();

fn cpu_temperature() -> Option<f32> {
    cached(&ACPI_CACHE, query_acpi)
}

// ---- CPU: LibreHardwareMonitor WMI (when it is running) -------------------

#[derive(serde::Deserialize)]
struct LhmSensor {
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "Value")]
    value: Option<f32>,
    #[serde(rename = "SensorType")]
    sensor_type: String,
    #[serde(rename = "Identifier")]
    identifier: String,
}

/// Picks the hottest plausible CPU temperature, falling back to the hottest
/// plausible temperature of any component.
fn pick_lhm_temperature(sensors: &[(f32, String, String)]) -> Option<f32> {
    let mut cpu: Option<f32> = None;
    let mut any: Option<f32> = None;
    for (value, identifier, name) in sensors {
        if !(*value > 0.0 && *value < 150.0) {
            continue;
        }
        any = Some(any.map_or(*value, |b: f32| b.max(*value)));
        let id = identifier.to_ascii_lowercase();
        let label = name.to_ascii_lowercase();
        if id.contains("/cpu/")
            || label.contains("cpu package")
            || label.contains("core (tctl")
            || label.contains("ccd")
        {
            cpu = Some(cpu.map_or(*value, |b: f32| b.max(*value)));
        }
    }
    cpu.or(any)
}

fn query_lhm() -> Option<f32> {
    // WMIConnection is per-thread and not Send, so the query runs on its own
    // short-lived thread with its own COM apartment.
    std::thread::spawn(|| -> Option<f32> {
        let connection =
            wmi::WMIConnection::with_namespace_path("ROOT\\LibreHardwareMonitor").ok()?;
        let rows: Vec<LhmSensor> = connection
            .raw_query("SELECT Name, Value, SensorType, Identifier FROM Sensor")
            .ok()?;
        let readings: Vec<(f32, String, String)> = rows
            .into_iter()
            .filter(|s| s.sensor_type == "Temperature")
            .filter_map(|s| {
                s.value
                    .map(|v| (v, s.identifier.clone(), s.name.clone()))
            })
            .collect();
        pick_lhm_temperature(&readings)
    })
    .join()
    .ok()
    .flatten()
}

fn lhm_temperature() -> Option<f32> {
    cached(&LHM_CACHE, query_lhm)
}

/// The best available reading: GPU first, then LibreHardwareMonitor, then the
/// ACPI CPU zone.
pub fn read() -> Option<Temperature> {
    if let Some(celsius) = gpu_temperature() {
        return Some(Temperature {
            celsius,
            source: "GPU",
        });
    }
    if let Some(celsius) = lhm_temperature() {
        return Some(Temperature {
            celsius,
            source: "CPU",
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
    fn lhm_prefers_cpu_temperatures_and_filters_bad_values() {
        let sensors = vec![
            (55.0, "/gpu/0/temperature/0".into(), "GPU Core".into()),
            (48.0, "/cpu/0/temperature/0".into(), "CPU Core #1".into()),
            (52.0, "/cpu/0/temperature/1".into(), "CPU Core #2".into()),
            (0.0, "/cpu/0/temperature/2".into(), "Zero".into()),
            (300.0, "/cpu/0/temperature/3".into(), "Huge".into()),
        ];
        assert_eq!(pick_lhm_temperature(&sensors), Some(52.0));
        let gpu_only = vec![(60.0, "/gpu/0/temperature/0".into(), "GPU Core".into())];
        assert_eq!(pick_lhm_temperature(&gpu_only), Some(60.0));
        assert_eq!(pick_lhm_temperature(&[]), None);
    }

    #[test]
    fn reading_is_absent_or_plausible() {
        if let Some(t) = read() {
            assert!(t.celsius > 0.0 && t.celsius < 150.0, "implausible {}", t.celsius);
            assert!(t.source == "GPU" || t.source == "CPU");
        }
    }
}
