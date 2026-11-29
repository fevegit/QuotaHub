//! SPDX-License-Identifier: GPL-3.0-or-later
//! Reject elevated interactive launches. Stop requests may run at matching integrity.
use std::ffi::c_void;

type Handle = *mut c_void;
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> Handle;
    fn CloseHandle(handle: Handle) -> i32;
}
#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenProcessToken(process: Handle, access: u32, token: *mut Handle) -> i32;
    fn GetTokenInformation(token: Handle, class: i32, info: *mut c_void, len: u32, returned: *mut u32) -> i32;
}

pub fn normal_token() -> bool {
    const TOKEN_QUERY: u32 = 0x0008;
    const TOKEN_ELEVATION: i32 = 20;
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 { return false; }
        let mut elevated: u32 = 0;
        let mut returned: u32 = 0;
        let size = std::mem::size_of::<u32>() as u32;
        let ok = GetTokenInformation(token, TOKEN_ELEVATION, (&mut elevated as *mut u32).cast(), size, &mut returned) != 0;
        let _ = CloseHandle(token);
        ok && returned == size && elevated == 0
    }
}

pub fn warn() {
    use windows::{core::w, Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_OK, MB_ICONWARNING}};
    unsafe { let _ = MessageBoxW(None, w!("QuotaHub requires a normal, non-administrator Windows session. Close this window and start QuotaHub normally."), w!("QuotaHub"), MB_OK | MB_ICONWARNING); }
}
