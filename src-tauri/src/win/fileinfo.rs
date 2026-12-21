//! Version-info helper: reads a PE's `FileDescription` string.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::core::{w, PCWSTR};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};

/// Returns the trimmed `FileDescription` from the file's VERSIONINFO resource,
/// or `None` when the file has no version info or an empty description.
pub fn file_description(path: &Path) -> Option<String> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), None);
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        GetFileVersionInfoW(
            PCWSTR(wide.as_ptr()),
            None,
            size,
            buf.as_mut_ptr() as *mut core::ffi::c_void,
        )
        .ok()?;

        let mut trans_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut trans_len: u32 = 0;
        let ok = VerQueryValueW(
            buf.as_ptr() as *const core::ffi::c_void,
            w!("\\VarFileInfo\\Translation"),
            &mut trans_ptr,
            &mut trans_len,
        );
        if !ok.as_bool() || trans_len < 4 || trans_ptr.is_null() {
            return None;
        }
        let lang = *(trans_ptr as *const u16);
        let codepage = *((trans_ptr as *const u16).add(1));
        let sub = format!("\\StringFileInfo\\{lang:04x}{codepage:04x}\\FileDescription");
        let sub_w: Vec<u16> = sub.encode_utf16().chain(std::iter::once(0)).collect();
        let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len: u32 = 0;
        let ok = VerQueryValueW(
            buf.as_ptr() as *const core::ffi::c_void,
            PCWSTR(sub_w.as_ptr()),
            &mut ptr,
            &mut len,
        );
        if !ok.as_bool() || ptr.is_null() || len == 0 {
            return None;
        }
        let slice = std::slice::from_raw_parts(ptr as *const u16, len as usize);
        let s = String::from_utf16_lossy(slice);
        let s = s.trim_matches('\0').trim().to_string();
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn file_description_reads_a_system_exe_and_ignores_resourceless_files() {
        let cmd = Path::new(r"C:\Windows\System32\cmd.exe");
        if cmd.exists() {
            let desc = file_description(cmd).expect("cmd.exe has a FileDescription");
            assert!(!desc.trim().is_empty());
        }
        let own = std::env::current_exe().unwrap();
        let _ = file_description(&own); // must not panic
        let missing = Path::new(r"C:\definitely\missing\file.exe");
        assert_eq!(file_description(missing), None);
    }
}
