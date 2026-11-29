//! Compatibility layer for BatteryHub's unmodified drawing toolkit.
pub use crate::win_icons::{rgb,font};
use windows::Win32::Foundation::COLORREF;
pub fn split(c:COLORREF)->(u8,u8,u8){(c.0 as u8,(c.0>>8) as u8,(c.0>>16) as u8)}
pub fn apps_are_light()->bool{crate::win_icons::light_theme("AppsUseLightTheme")}
pub fn icon_font_face()->&'static str {
    use windows::Win32::Graphics::Gdi::*;
    static HAS:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    let has=*HAS.get_or_init(|| unsafe {
        let f=font(16,400,"Segoe Fluent Icons");
        let dc=CreateCompatibleDC(None);
        if dc.0.is_null() { let _=DeleteObject(HGDIOBJ(f.0)); return false; }
        let old=SelectObject(dc,HGDIOBJ(f.0)); let mut face=[0u16;64];
        GetTextFaceW(dc,Some(&mut face)); SelectObject(dc,old);
        let _=DeleteDC(dc); let _=DeleteObject(HGDIOBJ(f.0));
        crate::util::from_wide(&face).eq_ignore_ascii_case("Segoe Fluent Icons")
    });
    if has {"Segoe Fluent Icons"}else{"Segoe MDL2 Assets"}
}
