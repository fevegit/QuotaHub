//! Detached, per-user updater. It runs from the verified staging folder so the installed files
//! can be replaced only after the tray widget and its native host have exited.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
#[path = "../win_privilege.rs"]
mod win_privilege;

#[cfg(windows)]
fn main() {
    use std::path::PathBuf;
    use windows::{core::HSTRING, Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK}};
    let args: Vec<_> = std::env::args_os().collect();
    if args.len() == 3 && args[1] == "--verify-manifest" {
        if quotahub::update::verify_local_manifest(&PathBuf::from(&args[2])).is_ok() {
            std::process::exit(0);
        }
        std::process::exit(3);
    }
    if args.len() != 5 || args[1] != "--apply" {
        std::process::exit(2);
    }
    if !win_privilege::normal_token() {
        win_privilege::warn();
        std::process::exit(4);
    }
    let payload = PathBuf::from(&args[2]);
    let install = PathBuf::from(&args[3]);
    let pid = args[4].to_string_lossy().parse::<u32>().unwrap_or(0);
    let result = if pid == 0 { Err("invalid previous QuotaHub process identity".to_string()) }
        else { quotahub::update::apply_local_update_from_helper(&payload, &install, pid) };
    if let Err(error) = result {
        unsafe { let _ = MessageBoxW(None, &HSTRING::from(format!("QuotaHub could not complete the update. The previous files were restored when possible.\n\n{error}")), &HSTRING::from("QuotaHub update"), MB_OK | MB_ICONERROR); }
        let _ = std::process::Command::new(install.join("QuotaHub.exe")).spawn();
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() { eprintln!("QuotaHub updater requires Windows."); }
