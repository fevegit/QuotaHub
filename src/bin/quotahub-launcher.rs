//! SPDX-License-Identifier: GPL-3.0-or-later
//! GUI launcher. Native package offers an explicit first-use symbol download.
//! No build tools or script execution-policy override required.
#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
#[path = "../win_privilege.rs"]
mod win_privilege;
#[cfg(windows)]
fn main() {
    use std::{os::windows::process::CommandExt, path::PathBuf, process::{Command, Stdio}};
    let args: Vec<_> = std::env::args_os().collect();
    let health_mode = args.iter().any(|a| a == "--update-health-check");
    if !health_mode && !args.iter().any(|a| a == "--stop") {
        if let Err(error) = quotahub::update::recover_interrupted_update() {
            use windows::{core::HSTRING, Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK}};
            unsafe { let _ = MessageBoxW(None, &HSTRING::from(format!("QuotaHub update recovery failed:\n\n{error}")), &HSTRING::from("QuotaHub"), MB_OK | MB_ICONERROR); }
            std::process::exit(5);
        }
    }
    let Ok(exe) = std::env::current_exe() else { return; };
    let Some(root) = exe.parent() else { return; };
    let app = root.join("target/xaml-preview/candidate/run/QuotaHub-Xaml.exe");
    if !app.is_file() { return; }
    let mut launch = Command::new(&app);
    launch.current_dir(app.parent().unwrap_or(root));
    launch.env("QUOTAHUB_INSTALL_ROOT", root);
    if let Some(pair) = args.windows(2).find(|pair| pair[0] == "--update-health-check") {
        launch.args(["--update-health-check", pair[1].to_string_lossy().as_ref()]);
    }
    if std::env::args().any(|arg| arg == "--stop") {
        let code = launch.arg("--stop").status().ok().and_then(|s| s.code()).unwrap_or(1);
        std::process::exit(code);
    }
    if !win_privilege::normal_token() {
        win_privilege::warn();
        std::process::exit(4);
    }
    // Run the existing constant discovery function once, not on every quota read.
    // The absolute system PowerShell path avoids searching the working directory.
    if let Some(ps) = std::env::var_os("SystemRoot").map(PathBuf::from)
        .filter(|p| p.is_absolute()).map(|p| p.join("System32/WindowsPowerShell/v1.0/powershell.exe")) {
        let command = concat!("[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false);\n",
            include_str!("../../scripts/Resolve-Codex.ps1"),
            "\nInitialize-QuotaHubCodex; if ($env:QUOTAHUB_CODEX_EXE) { [Console]::WriteLine('QUOTAHUB_CODEX_PATH=' + $env:QUOTAHUB_CODEX_EXE) }");
        if let Ok(out) = Command::new(ps).args(["-NoProfile", "-NonInteractive", "-Command", command])
            .creation_flags(0x08000000).stdin(Stdio::null()).stderr(Stdio::null()).output() {
            if out.status.success() {
                launch.env_remove("QUOTAHUB_CODEX_EXE");
                for line in String::from_utf8_lossy(&out.stdout).lines() {
                    if let Some(value) = line.strip_prefix("QUOTAHUB_CODEX_PATH=") {
                        let p = PathBuf::from(value.trim());
                        if p.is_absolute() && p.is_file() && p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("codex.exe")) {
                            launch.env("QUOTAHUB_CODEX_EXE", p); break;
                        }
                    }
                }
            }
        }
    }
    // The normal package has no host files and never requests a symbol.
    let host_dir = root.join("target/xaml-preview/candidate/host");
    let host = host_dir.join("QuotaHubTaskbarHostTest.exe");
    let tray_only = std::env::args().any(|a| a == "--tray-only");
    let host_files = host.is_file() && host_dir.join("QuotaHubExplorerXamlAdapter.dll").is_file();
    let dll_ok = !tray_only && host_files && std::env::var_os("SystemRoot").map(PathBuf::from)
        .filter(|p| p.is_absolute()).is_some_and(|p| file_matches(&p.join("System32/taskbar.dll"), DLL_HASH));
    let pdb = host_dir.join("Taskbar.pdb");
    if dll_ok && !file_matches(&pdb, PDB_HASH) {
        let marker = host_dir.join(".symbol-prompted");
        let retry = std::env::args().any(|a| a == "--download-symbols");
        // Prompt only once per extracted package; explicit retry is always available.
        let first = std::fs::OpenOptions::new().write(true).create_new(true).open(&marker).is_ok();
        if retry || first {
            use windows::{core::w, Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_YESNO, MB_ICONQUESTION, MB_DEFBUTTON2, IDYES, MB_OK, MB_ICONWARNING}};
            let consent = unsafe { MessageBoxW(None, w!("Download the matching Windows symbol from Microsoft (about 7 MB) to enable the experimental taskbar widget? No keeps notification-area mode. You can retry later with --download-symbols."), w!("QuotaHub"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES };
            if consent && !download_symbol(&host_dir) {
                unsafe { let _ = MessageBoxW(None, w!("The exact Windows symbol could not be provisioned. QuotaHub will use notification-area mode."), w!("QuotaHub"), MB_OK | MB_ICONWARNING); }
            }
        }
    }
    let native = native_requested(tray_only, host_files, || file_matches(&pdb, PDB_HASH), || dll_ok);
    launch.env_remove("QUOTAHUB_XAML_TRACE_PATH");
    if native { launch.arg("--xaml-preview"); }
    if let Ok(child) = launch.spawn() {
        if native {
            // The existing host validates build, symbols and publisher PID itself.
            // Failure to start the host leaves the tray fallback available.
            let _ = Command::new(host).current_dir(host_dir)
                .args(["--serve", &child.id().to_string()])
                .env_remove("QUOTAHUB_XAML_TRACE_PATH")
                .creation_flags(0x08000000).stdin(Stdio::null())
                .stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        }
    }
}
#[cfg(not(windows))]
fn main() { eprintln!("QuotaHub launcher requires Windows."); }

#[cfg(windows)]
fn download_symbol(dir: &std::path::Path) -> bool {
    use std::{os::windows::process::CommandExt, path::PathBuf, process::{Command, Stdio}};
    let Some(ps) = std::env::var_os("SystemRoot").map(PathBuf::from).filter(|p| p.is_absolute())
        .map(|p| p.join("System32/WindowsPowerShell/v1.0/powershell.exe")) else { return false; };
    let command = concat!(include_str!("../../scripts/Get-QuotaHubSymbols.ps1"),
        "\n$ErrorActionPreference = 'Stop'; Get-QuotaHubSymbols -Directory $env:QUOTAHUB_SYMBOL_DIR -LauncherPid ([int]$env:QUOTAHUB_SYMBOL_LAUNCHER_PID)");
    Command::new(ps).args(["-NoProfile", "-NonInteractive", "-Command", command])
        .env("QUOTAHUB_SYMBOL_DIR", dir).env("QUOTAHUB_SYMBOL_LAUNCHER_PID", std::process::id().to_string()).creation_flags(0x08000000)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status()
        .is_ok_and(|s| s.success()) && file_matches(&dir.join("Taskbar.pdb"), PDB_HASH)
}
#[cfg(windows)]
const PDB_HASH: &str = "8931A245D372B301976135B6FEDAD2B6C26F3DD4DBA10E9E9BFAD3BEA45C108D";
#[cfg(windows)]
const DLL_HASH: &str = "A52F99F7BE8CC1EE360025D1C06C1480A489B1D309BEF230C05EB21A106CCF34";
#[cfg(windows)]
fn file_matches(path: &std::path::Path, expected: &str) -> bool {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let Ok(mut file) = std::fs::File::open(path) else { return false; };
    let Ok(meta) = file.metadata() else { return false; };
    if !meta.is_file() || meta.len() > 64 * 1024 * 1024 { return false; }
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 16384];
    let mut total = 0u64;
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => { total += n as u64; if total > 64 * 1024 * 1024 { return false; } hasher.update(&buf[..n]); },
            Err(_) => return false,
        }
    }
    total == meta.len()
        && hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
            .eq_ignore_ascii_case(expected)
}
#[cfg(any(windows, test))]
fn native_requested(tray_only: bool, host_files: bool, pdb_ok: impl FnOnce() -> bool, dll_ok: impl FnOnce() -> bool) -> bool {
    !tray_only && host_files && pdb_ok() && dll_ok()
}
#[cfg(test)]
mod tests {
    use super::native_requested;
    #[test] fn tray_only_and_missing_host_short_circuit() {
        assert!(!native_requested(true, true, || panic!(), || panic!()));
        assert!(!native_requested(false, false, || panic!(), || panic!()));
    }
    #[test] fn both_hashes_required() {
        assert!(!native_requested(false, true, || false, || panic!()));
        assert!(!native_requested(false, true, || true, || false));
        assert!(native_requested(false, true, || true, || true));
    }
}
