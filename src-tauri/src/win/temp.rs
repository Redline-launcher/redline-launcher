//! GPU temperature from the graphics driver, best effort: no admin rights, no
//! kernel driver, no extra software. Returns `None` when the vendor library or
//! the sensor is not available.

use std::ffi::c_void;
use windows::core::{s, w};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

type NvmlInit = unsafe extern "C" fn() -> i32;
type NvmlShutdown = unsafe extern "C" fn() -> i32;
type NvmlGetHandle = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
type NvmlGetTemperature = unsafe extern "C" fn(*mut c_void, i32, *mut u32) -> i32;

const NVML_SUCCESS: i32 = 0;
const NVML_TEMPERATURE_GPU: i32 = 0;

/// Celsius from NVML (NVIDIA driver), if present.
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
            Some(temperature as f32)
        } else {
            None
        };
        let _ = shutdown();
        value
    }
}

/// GPU temperature in Celsius, or `None` when no supported sensor answers.
pub fn gpu_temperature() -> Option<f32> {
    nvidia_temperature().filter(|t| *t > 0.0 && *t < 150.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temperature_is_absent_or_plausible() {
        if let Some(t) = gpu_temperature() {
            assert!(t > 0.0 && t < 150.0, "implausible temperature {t}");
        }
    }
}
