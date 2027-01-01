#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)] mod win_icons;
#[cfg(windows)] mod win_tray;
#[cfg(windows)] mod win_startup;
#[cfg(windows)] mod win_monitor;
#[cfg(windows)] mod win_panel;
#[cfg(windows)] #[allow(dead_code)] mod cardfx;
#[cfg(windows)] #[allow(dead_code)] mod gui;
#[cfg(windows)] mod ui;
#[cfg(windows)] mod win_menu;
#[cfg(windows)] mod win_card;
#[cfg(windows)] mod util;
#[cfg(all(windows, feature="experimental-xaml"))] mod experimental_xaml;
#[cfg(all(windows, feature="experimental-xaml"))] mod win_xaml;
#[cfg(windows)] mod win_privilege;
#[cfg(windows)] fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    let design_preview = args.iter().any(|a| a == "--design-preview");
    if design_preview {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(root) = exe.parent() {
                let preview_root=root.join("preview-data");
                let _=std::fs::remove_dir_all(&preview_root);
                unsafe { std::env::set_var("LOCALAPPDATA", preview_root); }
            }
        }
        unsafe { std::env::set_var("QUOTAHUB_DESIGN_PREVIEW", "1"); }
        if args.iter().any(|a| a == "--design-preview-offscreen") { unsafe { std::env::set_var("QUOTAHUB_PREVIEW_OFFSCREEN", "1"); } }
        if let Some(page)=args.iter().filter_map(|a|a.to_str()).find_map(|a|a.strip_prefix("--preview-page=")) {
            unsafe { std::env::set_var("QUOTAHUB_PREVIEW_PAGE", page); }
        }
        if let Some(variant)=args.iter().filter_map(|a|a.to_str()).find_map(|a|a.strip_prefix("--preview-variant=")) {
            unsafe { std::env::set_var("QUOTAHUB_PREVIEW_VARIANT", variant); }
        }
        if let Some(language)=args.iter().filter_map(|a|a.to_str()).find_map(|a|a.strip_prefix("--preview-language=")) {
            unsafe { std::env::set_var("QUOTAHUB_PREVIEW_LANGUAGE", language); }
        }
        if let Some(dpi)=args.iter().filter_map(|a|a.to_str()).find_map(|a|a.strip_prefix("--preview-dpi=")) {
            if dpi.parse::<u32>().is_ok_and(|value|(96..=480).contains(&value)) {
                unsafe { std::env::set_var("QUOTAHUB_PREVIEW_DPI", dpi); }
            }
        }
    }
    let health_mode = args.iter().any(|a| a == "--update-health-check");
    if !health_mode && !design_preview && !args.iter().any(|a| a == "--stop") {
        if let Err(error) = quotahub::update::recover_interrupted_update() {
            use windows::{core::HSTRING, Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK}};
            unsafe { let _ = MessageBoxW(None, &HSTRING::from(format!("QuotaHub update recovery failed:\n\n{error}")), &HSTRING::from("QuotaHub"), MB_OK | MB_ICONERROR); }
            std::process::exit(5);
        }
    }
    if !std::env::args().any(|a| a == "--stop") && !win_privilege::normal_token() {
        win_privilege::warn();
        std::process::exit(4);
    }
    win_tray::run();
}
#[cfg(not(windows))] fn main() { eprintln!("QuotaHub's tray preview requires Windows. Use quotahub-probe for the CLI."); }
