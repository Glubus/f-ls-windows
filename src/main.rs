#![cfg_attr(windows, windows_subsystem = "windows")]

//! Binary entry point.

fn main() {
    if let Err(error) = f_ls_windows::run() {
        report_error(&error.to_string());
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn report_error(message: &str) {
    eprintln!("{message}");
}

#[cfg(windows)]
fn report_error(message: &str) {
    use std::ptr;

    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

    let title = wide_null("f-ls-windows");
    let message = wide_null(message);

    // SAFETY: Both strings are null-terminated UTF-16 buffers, and a null HWND
    // displays an application-modal message box.
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_ICONERROR | MB_OK,
        );
    }
}

#[cfg(windows)]
fn wide_null(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}
