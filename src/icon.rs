use crate::util::wide;
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject,
    DrawTextW, GetGlyphIndicesW, GetTextFaceW, SelectObject, SetBkMode, SetTextColor, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_NOCLIP, DT_SINGLELINE, DT_VCENTER, FF_DONTCARE,
    FW_NORMAL, GGI_MARK_NONEXISTING_GLYPHS, HBITMAP, HFONT, OUT_DEFAULT_PRECIS, TRANSPARENT,
};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

const SETTINGS_GEAR_GLYPH: u16 = 0xE713;
const NON_EXISTING_GLYPH: u16 = 0xFFFF;

/// Reads Windows' `SystemUsesLightTheme` registry value to determine whether the taskbar is light.
pub fn is_system_light_theme() -> bool {
    let subkey = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value_name = wide("SystemUsesLightTheme");
    let mut data: u32 = 0;
    let mut data_size: u32 = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value_name.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut data as *mut u32).cast::<c_void>(),
            &mut data_size,
        )
    };
    status == 0 && data != 0
}

/// Calculates the WORD-aligned byte length required by `CreateBitmap` for a 1bpp mask.
pub(crate) fn monochrome_mask_byte_len(sz: i32) -> usize {
    let s = sz.max(1) as usize;
    let row_bytes = s.div_ceil(16) * 2;
    row_bytes * s
}

/// Renders the Windows Settings gear glyph (U+E713) adapted to the taskbar theme on a transparent background.
pub unsafe fn create_app_icon(size: i32, light_taskbar: bool) -> HICON {
    let sz = size.max(16);
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = sz;
    bmi.bmiHeader.biHeight = -sz; // top-down DIB
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    let mut bits: *mut c_void = null_mut();
    let hbm_color: HBITMAP = CreateDIBSection(
        null_mut(),
        &bmi,
        DIB_RGB_COLORS,
        &mut bits,
        null_mut(),
        0,
    );
    if hbm_color.is_null() || bits.is_null() {
        return null_mut();
    }

    let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (sz * sz) as usize);
    // Start with white opaque background so we can derive exact coverage alpha from black glyph ink.
    pixels.fill(0x00FFFFFF);

    let mut glyph_rendered = false;
    let hdc = CreateCompatibleDC(null_mut());
    if !hdc.is_null() {
        let font_height = -(sz as f32 * 0.92).round() as i32;
        let old_bm = SelectObject(hdc, hbm_color as _);

        for face_name in ["Segoe Fluent Icons", "Segoe MDL2 Assets"] {
            let face_w = wide(face_name);
            let hfont = create_icon_font(font_height, &face_w);
            if hfont.is_null() {
                continue;
            }

            let old_font = SelectObject(hdc, hfont as _);
            let matched = font_matches_and_has_glyph(hdc, face_name, SETTINGS_GEAR_GLYPH);
            if matched {
                SetBkMode(hdc, TRANSPARENT as i32);
                SetTextColor(hdc, 0x00000000); // black

                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: sz,
                    bottom: sz,
                };
                let glyph: [u16; 1] = [SETTINGS_GEAR_GLYPH];
                DrawTextW(
                    hdc,
                    glyph.as_ptr(),
                    1,
                    &mut rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP,
                );
                glyph_rendered = true;
            }

            SelectObject(hdc, old_font);
            DeleteObject(hfont as _);
            if glyph_rendered {
                break;
            }
        }

        SelectObject(hdc, old_bm);
        DeleteDC(hdc);
    }

    // Target foreground color: dark charcoal (#1E1F22) on light taskbars, pure white (#FFFFFF) on dark taskbars.
    let (fg_r, fg_g, fg_b): (u32, u32, u32) = if light_taskbar {
        (0x1E, 0x1F, 0x22)
    } else {
        (0xFF, 0xFF, 0xFF)
    };

    let mut drew_any = false;
    if glyph_rendered {
        for px in pixels.iter_mut() {
            let b = (*px & 0xFF) as u32;
            let g = ((*px >> 8) & 0xFF) as u32;
            let r = ((*px >> 16) & 0xFF) as u32;
            let lum = (r + g + b) / 3;
            let alpha = 255u32.saturating_sub(lum);
            if alpha > 0 {
                drew_any = true;
                *px = premultiply_argb(fg_r, fg_g, fg_b, alpha);
            } else {
                *px = 0x00000000;
            }
        }
    }

    if !drew_any {
        draw_fallback_gear(pixels, sz, fg_r, fg_g, fg_b);
    }

    let mask_bytes = vec![0u8; monochrome_mask_byte_len(sz)];
    let hbm_mask: HBITMAP = CreateBitmap(sz, sz, 1, 1, mask_bytes.as_ptr().cast());
    if hbm_mask.is_null() {
        DeleteObject(hbm_color as _);
        return null_mut();
    }

    let info = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: hbm_mask,
        hbmColor: hbm_color,
    };
    let hicon = CreateIconIndirect(&info);
    DeleteObject(hbm_color as _);
    DeleteObject(hbm_mask as _);
    hicon
}

unsafe fn font_matches_and_has_glyph(
    hdc: windows_sys::Win32::Graphics::Gdi::HDC,
    expected_face: &str,
    glyph: u16,
) -> bool {
    let mut actual_buf = [0u16; 64];
    let len = GetTextFaceW(hdc, actual_buf.len() as i32, actual_buf.as_mut_ptr());
    if len <= 0 {
        return false;
    }
    let actual_name = String::from_utf16_lossy(&actual_buf[..(len as usize - 1).min(actual_buf.len())]);
    if !actual_name.eq_ignore_ascii_case(expected_face) {
        return false;
    }

    let chars = [glyph];
    let mut indices = [NON_EXISTING_GLYPH];
    let count = GetGlyphIndicesW(
        hdc,
        chars.as_ptr(),
        1,
        indices.as_mut_ptr(),
        GGI_MARK_NONEXISTING_GLYPHS,
    );
    count != u32::MAX && indices[0] != NON_EXISTING_GLYPH
}

fn premultiply_argb(r: u32, g: u32, b: u32, alpha: u32) -> u32 {
    let pr = (r * alpha + 127) / 255;
    let pg = (g * alpha + 127) / 255;
    let pb = (b * alpha + 127) / 255;
    (alpha << 24) | (pr << 16) | (pg << 8) | pb
}

unsafe fn create_icon_font(height: i32, face: &[u16]) -> HFONT {
    CreateFontW(
        height,
        0,
        0,
        0,
        FW_NORMAL as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        (DEFAULT_PITCH | FF_DONTCARE) as u32,
        face.as_ptr(),
    )
}

fn draw_fallback_gear(pixels: &mut [u32], sz: i32, fg_r: u32, fg_g: u32, fg_b: u32) {
    let s = sz as f32;
    for y in 0..sz {
        for x in 0..sz {
            let mut hits = 0u32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let nx = (x as f32 + (sx as f32 + 0.5) / 4.0) / s - 0.5;
                    let ny = (y as f32 + (sy as f32 + 0.5) / 4.0) / s - 0.5;
                    let dist = nx.hypot(ny);
                    let angle = ny.atan2(nx);
                    let outer_r = if (angle * 8.0).cos() > 0.15 { 0.44 } else { 0.34 };
                    let inner_r = 0.16;
                    if dist <= outer_r && dist >= inner_r {
                        hits += 1;
                    }
                }
            }
            let alpha = (hits * 255 + 8) / 16;
            pixels[(y * sz + x) as usize] = if alpha > 0 {
                premultiply_argb(fg_r, fg_g, fg_b, alpha)
            } else {
                0x00000000
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monochrome_mask_is_word_aligned() {
        assert_eq!(monochrome_mask_byte_len(16), 2 * 16);
        assert_eq!(monochrome_mask_byte_len(20), 4 * 20);
        assert_eq!(monochrome_mask_byte_len(24), 4 * 24);
        assert_eq!(monochrome_mask_byte_len(32), 4 * 32);
    }

    #[test]
    fn premultiply_produces_expected_argb() {
        assert_eq!(premultiply_argb(255, 255, 255, 255), 0xFFFFFFFF);
        assert_eq!(premultiply_argb(255, 255, 255, 0), 0x00000000);
        assert_eq!(premultiply_argb(0x1E, 0x1F, 0x22, 255), 0xFF1E1F22);
    }
}
