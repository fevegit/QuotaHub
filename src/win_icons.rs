// SPDX-License-Identifier: GPL-3.0-or-later
//! Derived from BatteryHub (ferloom), src/ui.rs, commit 33350cdcaa00fe284f19d7f4e4373209f5ea720a.
use std::ffi::c_void;

use windows::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, GetTextExtentPoint32W, HDC, HFONT,
    HGDIOBJ, OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};
use windows::core::{HSTRING};

/// Windows "apps / taskbar use light theme" setting.
pub fn light_theme(value: &str) -> bool {
    let mut v: u32 = 0;
    let mut size = 4u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            &HSTRING::from(value),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut u32 as *mut c_void),
            Some(&mut size),
        )
    };
    r.is_ok() && v != 0
}

pub fn taskbar_is_light() -> bool {
    light_theme("SystemUsesLightTheme")
}

pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

pub fn split(c: COLORREF) -> (u8, u8, u8) {
    (c.0 as u8, (c.0 >> 8) as u8, (c.0 >> 16) as u8)
}

pub fn font(height: i32, weight: i32, face: &str) -> HFONT {
    unsafe {
        CreateFontW(-height, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, &HSTRING::from(face))
    }
}

pub fn text_width(dc: HDC, text: &str) -> i32 {
    let w: Vec<u16> = text.encode_utf16().collect();
    let mut sz = SIZE::default();
    unsafe {
        let _ = GetTextExtentPoint32W(dc, &w, &mut sz);
    }
    sz.cx
}

/// Draws `text` with DrawTextW into `rc`.
pub fn draw_text(dc: HDC, text: &str, rc: &mut RECT, flags: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT) {
    let mut w: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        DrawTextW(dc, &mut w, rc, flags | DT_NOPREFIX);
    }
}

/// Renders a square tray icon: the level number (or `?`) in `color`, with a thin level bar below.
/// GDI text has no alpha, so it is drawn white-on-black and the luminance becomes the alpha.
pub fn number_icon(text: &str, color: COLORREF, level: i32, size: i32, light: bool) -> Option<HICON> {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            return None;
        };
        let old = SelectObject(dc, HGDIOBJ(bmp.0));
        let px = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
        px.fill(0);

        // Leave room for the level bar at the bottom.
        let bar_h = (size / 8).max(2);
        let text_h = size - bar_h - 1;
        let mut height = text_h + size / 6;
        let mut f = font(height, 700, "Segoe UI");
        let mut prev = SelectObject(dc, HGDIOBJ(f.0));
        while height > 6 && text_width(dc, text) > size {
            SelectObject(dc, prev);
            let _ = DeleteObject(HGDIOBJ(f.0));
            height -= 1;
            f = font(height, 700, "Segoe UI");
            prev = SelectObject(dc, HGDIOBJ(f.0));
        }
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, rgb(255, 255, 255));
        let mut rc = RECT { left: -2, top: -1, right: size + 2, bottom: text_h };
        draw_text(dc, text, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SelectObject(dc, prev);
        let _ = DeleteObject(HGDIOBJ(f.0));

        let (r, g, b) = split(color);
        for p in px.iter_mut() {
            let a = (*p & 0xFF).max((*p >> 8) & 0xFF).max((*p >> 16) & 0xFF);
            *p = premul(r, g, b, a as u8);
        }
        // Level bar: faint track plus a filled part.
        if level >= 0 {
            let track = if light { (0u8, 0u8, 0u8, 70u8) } else { (255, 255, 255, 70) };
            let fill_w = ((size - 2) * level.clamp(0, 100) + 50) / 100;
            for y in size - bar_h..size {
                for x in 1..size - 1 {
                    px[(y * size + x) as usize] = if x - 1 < fill_w.max(1) { premul(r, g, b, 255) } else { premul(track.0, track.1, track.2, track.3) };
                }
            }
        }
        SelectObject(dc, old);
        let _ = DeleteDC(dc);

        let mask = CreateBitmap(size, size, 1, 1, None);
        let info = ICONINFO { fIcon: true.into(), hbmColor: bmp, hbmMask: mask, ..Default::default() };
        let icon = CreateIconIndirect(&info).ok();
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteObject(HGDIOBJ(mask.0));
        icon
    }
}

fn premul(r: u8, g: u8, b: u8, a: u8) -> u32 {
    let m = |c: u8| (c as u32 * a as u32 / 255) & 0xFF;
    (a as u32) << 24 | m(r) << 16 | m(g) << 8 | m(b)
}

/// Copies `s` into a fixed UTF-16 buffer (truncating), as NOTIFYICONDATAW wants.
pub fn fill_wide<const N: usize>(dst: &mut [u16; N], s: &str) {
    dst.fill(0);
    for (i, c) in s.encode_utf16().take(N - 1).enumerate() {
        dst[i] = c;
    }
}

