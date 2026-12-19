//! Shell icon extraction: EXE/resource icon -> 32-bit RGBA pixels.
//!
//! One shell call per unique image path, called from the sampler thread's
//! snapshot handling and cached by the UI. No COM/GDI+ runtime needed.

use std::ffi::c_void;
use std::mem::size_of;

use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::{
    BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDIBits, GetObjectW, HGDIOBJ, RGBQUAD,
};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
use windows::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_SMALLICON, SHGetFileInfoW};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

/// Extracts the small shell icon for `path` (an executable or file path).
/// Returns `(width, height, rgba8)` where alpha is straight (non-premultiplied).
pub fn icon_rgba(path: &str) -> Option<(u32, u32, Vec<u8>)> {
    if path.is_empty() {
        return None;
    }
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut shfi = SHFILEINFOW::default();
        let ok = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_ATTRIBUTE_NORMAL,
            Some(&mut shfi),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_SMALLICON,
        );
        if ok == 0 || shfi.hIcon.0.is_null() {
            return None;
        }
        let hicon = shfi.hIcon;
        let mut result = None;

        let mut info = ICONINFO::default();
        if GetIconInfo(hicon, &mut info).is_ok() {
            if !info.hbmColor.0.is_null() {
                let mut bitmap = BITMAP::default();
                let got = GetObjectW(
                    HGDIOBJ(info.hbmColor.0),
                    size_of::<BITMAP>() as i32,
                    Some(&mut bitmap as *mut _ as *mut c_void),
                );
                if got > 0 && bitmap.bmWidth > 0 && bitmap.bmHeight > 0 {
                    let (w, h) = (bitmap.bmWidth as u32, bitmap.bmHeight as u32);
                    let mut bmi = BITMAPINFO {
                        bmiHeader: BITMAPINFOHEADER {
                            biSize: size_of::<BITMAPINFOHEADER>() as u32,
                            biWidth: bitmap.bmWidth,
                            biHeight: -bitmap.bmHeight, // top-down
                            biPlanes: 1,
                            biBitCount: 32,
                            biCompression: BI_RGB.0,
                            ..Default::default()
                        },
                        bmiColors: [RGBQUAD::default()],
                    };
                    let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
                    let hdc = CreateCompatibleDC(None);
                    let lines = GetDIBits(
                        hdc,
                        info.hbmColor,
                        0,
                        h,
                        Some(pixels.as_mut_ptr() as *mut c_void),
                        &mut bmi,
                        DIB_RGB_COLORS,
                    );
                    let _ = DeleteDC(hdc);
                    if lines > 0 {
                        // Color bitmap of an icon is BGRA (usually straight alpha).
                        // Icons that predate per-pixel alpha have an all-zero alpha
                        // channel; treat those as opaque instead of invisible.
                        let has_alpha = pixels.chunks_exact(4).any(|px| px[3] != 0);
                        for px in pixels.chunks_exact_mut(4) {
                            px.swap(0, 2); // BGRA -> RGBA
                            if !has_alpha {
                                px[3] = 255;
                            }
                        }
                        result = Some((w, h, pixels));
                    }
                }
            }
            if !info.hbmMask.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
            }
            if !info.hbmColor.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
            }
        }
        let _ = DestroyIcon(hicon);
        result
    }
}
