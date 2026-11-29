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
    let health_mode = args.iter().any(|a| a == "--update-health-check");
    if !health_mode && !args.iter().any(|a| a == "--stop") {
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
