//! Global hotkey that toggles between the native and stretched resolutions.
//!
//! The hotkey is registered on its own thread, which then runs a Win32
//! message loop waiting for `WM_HOTKEY`. Stopping posts `WM_QUIT` to it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetMessageW, MSG, PostThreadMessageW, WM_HOTKEY, WM_QUIT,
};

use crate::config::log_msg;
use crate::display::set_resolution;
use crate::resolution::Resolution;

const HOTKEY_ID: i32 = 1;

/// Keys offered for the hotkey, in dropdown order, with their virtual-key codes.
pub const HOTKEY_OPTIONS: [(&str, u32); 19] = [
    ("F1", 0x70),
    ("F2", 0x71),
    ("F3", 0x72),
    ("F4", 0x73),
    ("F5", 0x74),
    ("F6", 0x75),
    ("F7", 0x76),
    ("F8", 0x77),
    ("F9", 0x78),
    ("F10", 0x79),
    ("F11", 0x7A),
    ("F12", 0x7B),
    ("Insert", 0x2D),
    ("Delete", 0x2E),
    ("Home", 0x24),
    ("End", 0x23),
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("`", 0xC0),
];

/// The hotkey used when none is saved.
pub const DEFAULT_HOTKEY: &str = "F6";

/// Virtual-key code for `name`, falling back to F6.
pub fn vk_code(name: &str) -> u32 {
    HOTKEY_OPTIONS
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(0x75, |(_, vk)| *vk)
}

/// Whether `name` is one of [`HOTKEY_OPTIONS`].
pub fn is_known_key(name: &str) -> bool {
    HOTKEY_OPTIONS.iter().any(|(n, _)| *n == name)
}

/// A running (or failed) hotkey listener.
#[derive(Debug)]
pub struct HotkeyToggle {
    native: Resolution,
    thread: Option<JoinHandle<()>>,
    /// Win32 id of the listener thread; 0 when it is not listening.
    thread_id: Arc<AtomicU32>,
    is_stretched: Arc<AtomicBool>,
}

impl HotkeyToggle {
    /// Registers `key_name` and starts listening. Waits up to two seconds for
    /// registration; check [`Self::is_listening`] afterwards.
    ///
    /// `on_status` receives every status message, from the listener thread.
    pub fn start(
        key_name: &str,
        native: Resolution,
        stretched: Resolution,
        on_status: impl Fn(String) + Send + 'static,
    ) -> Self {
        let thread_id = Arc::new(AtomicU32::new(0));
        let is_stretched = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = mpsc::channel::<()>();

        let listener = Listener {
            key_name: key_name.to_owned(),
            vk: vk_code(key_name),
            native,
            stretched,
            thread_id: Arc::clone(&thread_id),
            is_stretched: Arc::clone(&is_stretched),
        };
        let thread = std::thread::Builder::new()
            .name("hotkey".into())
            .spawn(move || listener.run(&ready_tx, &on_status))
            .ok();
        if thread.is_some() {
            let _ = ready_rx.recv_timeout(Duration::from_secs(2));
        }

        Self {
            native,
            thread,
            thread_id,
            is_stretched,
        }
    }

    /// Whether the hotkey was registered and is being listened for.
    pub fn is_listening(&self) -> bool {
        self.thread_id.load(Ordering::SeqCst) != 0
    }

    /// Whether the last toggle switched to the stretched resolution.
    pub fn is_stretched(&self) -> bool {
        self.is_stretched.load(Ordering::SeqCst)
    }

    pub fn native(&self) -> Resolution {
        self.native
    }

    /// Unregisters the hotkey and waits for its thread to finish.
    pub fn stop(&mut self) {
        let id = self.thread_id.load(Ordering::SeqCst);
        if id != 0 {
            // SAFETY: posting to a thread id is always memory-safe; it fails
            // harmlessly if the thread has already exited.
            unsafe { PostThreadMessageW(id, WM_QUIT, 0, 0) };
        }
        // WM_QUIT ends the message loop right away, and if registration
        // failed the thread has already returned, so this doesn't block.
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        self.thread_id.store(0, Ordering::SeqCst);
    }
}

impl Drop for HotkeyToggle {
    fn drop(&mut self) {
        self.stop();
    }
}

struct Listener {
    key_name: String,
    vk: u32,
    native: Resolution,
    stretched: Resolution,
    thread_id: Arc<AtomicU32>,
    is_stretched: Arc<AtomicBool>,
}

impl Listener {
    fn run(self, ready: &mpsc::Sender<()>, on_status: &impl Fn(String)) {
        // SAFETY: no arguments; returns the calling thread's id.
        let thread_id = unsafe { GetCurrentThreadId() };
        // SAFETY: a null window ties the hotkey to this thread's message
        // queue; id, modifiers and key code are plain integers.
        let registered =
            unsafe { RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID, MOD_NOREPEAT, self.vk) } != 0;
        if !registered {
            on_status(format!(
                "Could not register {}, it may be in use",
                self.key_name
            ));
            let _ = ready.send(());
            return;
        }

        self.thread_id.store(thread_id, Ordering::SeqCst);
        let _ = ready.send(());

        on_status(format!(
            "Hotkey active: {} toggles resolution",
            self.key_name
        ));
        log_msg(&format!("Hotkey {} registered", self.key_name));

        let mut msg = MSG::default();
        // GetMessageW returns 0 for WM_QUIT and -1 on error; stop on both.
        // SAFETY: `msg` is a valid, writable MSG; a null window reads this
        // thread's queue, which receives WM_HOTKEY for the hotkey above.
        while unsafe { GetMessageW(&raw mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
            if msg.message == WM_HOTKEY {
                let stretched = !self.is_stretched.load(Ordering::SeqCst);
                self.is_stretched.store(stretched, Ordering::SeqCst);
                let target = if stretched {
                    self.stretched
                } else {
                    self.native
                };
                let outcome = set_resolution(target);
                on_status(outcome.message);
                log_msg(&format!(
                    "Hotkey toggle -> {}x{} ({})",
                    target.width,
                    target.height,
                    if outcome.ok { "ok" } else { "fail" }
                ));
            }
        }

        // SAFETY: unregisters the hotkey registered above on this thread.
        unsafe { UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID) };
        self.thread_id.store(0, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vk_codes() {
        assert_eq!(vk_code("F6"), 0x75);
        assert_eq!(vk_code("`"), 0xC0);
        assert_eq!(vk_code("PageDown"), 0x22);
        assert_eq!(vk_code("nope"), 0x75);
        assert!(is_known_key(DEFAULT_HOTKEY));
        assert!(!is_known_key("f6"));
    }
}
