//! Small safe wrappers around the Win32 calls used outside `display`.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow,
};

use crate::APP_NAME;

const MUTEX_NAME: &str = "ValorantResChanger_SingleInstance_Mutex";

/// NUL-terminated UTF-16 copy of `s` for `*W` APIs.
pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

/// Makes sure only one copy of the app runs.
///
/// Returns `true` for the first instance. A second instance brings the
/// existing window to the front and gets `false`, and should then exit.
/// The mutex is held until the process ends.
pub fn enforce_single_instance() -> bool {
    let name = wide(MUTEX_NAME);
    // SAFETY: `name` is NUL-terminated and outlives the call; null security
    // attributes are allowed. The handle is intentionally never closed so
    // the mutex lives as long as the process.
    let _mutex = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    // SAFETY: reads the calling thread's last-error value; no arguments.
    let already_running = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if !already_running {
        return true;
    }

    let title = wide(APP_NAME);
    // SAFETY: a null class name matches any class; `title` is NUL-terminated.
    let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
    if !hwnd.is_null() {
        // SAFETY: `hwnd` was just returned by FindWindowW; both calls accept
        // any window handle and fail harmlessly if it has gone away.
        unsafe {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
    false
}

/// Opens a URL, file or folder with its default handler. Returns whether
/// Windows accepted the request.
pub fn shell_open(target: &str) -> bool {
    let verb = wide("open");
    let file = wide(target);
    // SAFETY: all string pointers are NUL-terminated and outlive the call;
    // null window, parameters and directory are allowed.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecuteW reports success with a value greater than 32.
    result as usize > 32
}

/// Opens `url` in the default browser on a background thread, so a slow
/// shell never blocks the UI.
pub fn open_url(url: &str) {
    let url = url.to_owned();
    std::thread::spawn(move || {
        shell_open(&url);
    });
}

/// Local time formatted as `[YYYY-MM-DD HH:MM:SS]`.
pub fn timestamp() -> String {
    let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    // SAFETY: `t` is a valid, writable SYSTEMTIME.
    unsafe { GetLocalTime(&raw mut t) };
    format!(
        "[{:04}-{:02}-{:02} {:02}:{:02}:{:02}]",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_is_nul_terminated() {
        assert_eq!(wide("ab"), vec![u16::from(b'a'), u16::from(b'b'), 0]);
    }

    #[test]
    fn timestamp_has_expected_shape() {
        let t = timestamp();
        assert_eq!(t.len(), 21, "{t}");
        assert!(t.starts_with('[') && t.ends_with(']'));
    }
}
