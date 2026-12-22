//! Extracts a file's shell icon and encodes it as PNG, so the library can show
//! each game's real icon (the same one its desktop shortcut shows).

use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
use windows::Win32::UI::Shell::{
    SHGetFileInfoW, SHGetImageList, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_SYSICONINDEX,
    SHIL_EXTRALARGE, SHIL_JUMBO,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

/// Converts 32-bit BGRA pixels (top-down) to RGBA.
fn bgra_to_rgba(bgra: &[u8]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(bgra.len());
    for px in bgra.as_chunks::<4>().0 {
        rgba.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
    }
    rgba
}

fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, png::EncodingError> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(rgba)?;
    }
    Ok(out)
}

/// Draws `hicon` into a 32-bit top-down buffer and returns (width, height, RGBA).
fn icon_to_rgba(hicon: windows::Win32::UI::WindowsAndMessaging::HICON) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut info = ICONINFO::default();
        GetIconInfo(hicon, &mut info).ok()?;

        let color = info.hbmColor;
        let mask = info.hbmMask;
        let cleanup = || {
            if !color.is_invalid() {
                let _ = DeleteObject(color.into());
            }
            if !mask.is_invalid() {
                let _ = DeleteObject(mask.into());
            }
        };
        if color.is_invalid() {
            cleanup();
            return None;
        }

        let mut bitmap = BITMAP::default();
        let got_object = GetObjectW(
            color.into(),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bitmap as *mut _ as *mut _),
        );
        if got_object == 0 || bitmap.bmWidth <= 0 || bitmap.bmHeight <= 0 {
            cleanup();
            return None;
        }
        let width = bitmap.bmWidth as u32;
        let height = bitmap.bmHeight as u32;

        let mut header = BITMAPINFO::default();
        header.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        header.bmiHeader.biWidth = width as i32;
        header.bmiHeader.biHeight = -(height as i32); // top-down rows
        header.bmiHeader.biPlanes = 1;
        header.bmiHeader.biBitCount = 32;
        header.bmiHeader.biCompression = BI_RGB.0;

        let mut buf = vec![0u8; width as usize * height as usize * 4];
        let hdc = GetDC(None);
        let lines = GetDIBits(
            hdc,
            color,
            0,
            height,
            Some(buf.as_mut_ptr() as *mut _),
            &mut header,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, hdc);
        cleanup();
        if lines == 0 {
            return None;
        }

        // Icons without an alpha channel come back fully transparent; show them.
        if buf.as_chunks::<4>().0.iter().all(|px| px[3] == 0) {
            for px in buf.as_chunks_mut::<4>().0 {
                px[3] = 255;
            }
        }
        Some((width, height, bgra_to_rgba(&buf)))
    }
}

fn wide_z(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

/// The sharpest shell icon for `exe`: the jumbo (256 px) system image list
/// first, then extra-large (48 px), then the plain 32 px large icon. Using the
/// system list keeps the icon identical to the one Explorer shows.
fn shell_hicon(exe: &Path) -> Option<HICON> {
    let wide = wide_z(exe);
    let mut info = SHFILEINFOW::default();
    let ok = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_ATTRIBUTE_NORMAL,
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_SYSICONINDEX,
        )
    };
    if ok != 0 {
        for list_id in [SHIL_JUMBO, SHIL_EXTRALARGE] {
            let Ok(list) = (unsafe { SHGetImageList::<IImageList>(list_id as i32) }) else {
                continue;
            };
            if let Ok(hicon) = unsafe { list.GetIcon(info.iIcon, ILD_TRANSPARENT.0) } {
                if !hicon.is_invalid() {
                    return Some(hicon);
                }
            }
        }
    }

    let mut info = SHFILEINFOW::default();
    let ok = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_ATTRIBUTE_NORMAL,
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if ok == 0 || info.hIcon.is_invalid() {
        return None;
    }
    Some(info.hIcon)
}

/// PNG bytes of the sharpest shell icon for `exe`, or `None` when it has none.
pub fn exe_icon_png(exe: &Path) -> Option<Vec<u8>> {
    let hicon = shell_hicon(exe)?;
    let png = icon_to_rgba(hicon).and_then(|(w, h, rgba)| encode_png(w, h, &rgba).ok());
    unsafe {
        let _ = DestroyIcon(hicon);
    }
    png
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bgra_becomes_rgba() {
        assert_eq!(bgra_to_rgba(&[1, 2, 3, 4, 5, 6, 7, 8]), vec![3, 2, 1, 4, 7, 6, 5, 8]);
    }

    #[test]
    fn encoded_png_has_the_png_signature() {
        let png = encode_png(1, 1, &[10, 20, 30, 255]).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn reads_a_system_exe_icon() {
        let exe = Path::new(r"C:\Windows\explorer.exe");
        if !exe.exists() {
            return;
        }
        let png = exe_icon_png(exe).expect("explorer.exe has a shell icon");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        // IHDR width: the jumbo image list should give a sharp 256 px icon.
        let width = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
        assert!(width >= 256, "expected a jumbo icon, got {width}px");
    }
}
