//! Single instance: a second launch signals the running one, which shows its
//! window, and exits. `--quit` closes the running one instead.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use eframe::egui;
use eposctl::win::wide;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForMultipleObjects,
};

use crate::tray::Flags;

/// Named event shared by all instances.
const SHOW_EVENT: &str = r"Local\eposctl-gui-show";
/// Set to make the running instance save and exit.
const QUIT_EVENT: &str = r"Local\eposctl-gui-quit";

/// The argument that closes the running instance.
pub const QUIT_ARG: &str = "--quit";

/// The first instance's events: "show yourself" and "quit".
pub struct Events(Option<[isize; 2]>);

/// `None` if another instance is running (it has been told to show itself).
pub fn claim() -> Option<Events> {
    // Debug builds taking a screenshot run next to a normal instance.
    #[cfg(debug_assertions)]
    if std::env::var_os("EPOSCTL_SHOT").is_some() {
        return Some(Events(None));
    }
    let name = wide(SHOW_EVENT);
    // SAFETY: `name` is NUL-terminated and outlives the call.
    let h = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
    if h.is_null() {
        return Some(Events(None)); // can't coordinate; just run
    }
    // SAFETY: plain Win32 calls on the handle just created.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { SetEvent(h) };
        return None;
    }
    let name = wide(QUIT_EVENT);
    // SAFETY: as for the first event.
    let quit = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
    if quit.is_null() {
        return Some(Events(None));
    }
    Some(Events(Some([h as isize, quit as isize])))
}

/// Ask the running instance to quit, and wait up to ten seconds until it has.
pub fn quit_running() {
    let name = wide(QUIT_EVENT);
    for _ in 0..100 {
        // The event lives as long as the instance that made it.
        // SAFETY: `name` is NUL-terminated and outlives the call; the handle is
        // checked and closed.
        unsafe {
            let h = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
            if h.is_null() {
                return;
            }
            SetEvent(h);
            CloseHandle(h);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

impl Events {
    /// Raise the matching flag and wake the UI whenever another launch signals us.
    pub fn watch(self, flags: Arc<Flags>, ctx: egui::Context) {
        let Some(events) = self.0 else { return };
        std::thread::spawn(move || {
            let handles = events.map(|h| h as HANDLE);
            loop {
                // SAFETY: the event handles stay open for the life of the process.
                match unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE) } {
                    WAIT_OBJECT_0 => flags.show.store(true, Ordering::Relaxed),
                    n if n == WAIT_OBJECT_0 + 1 => flags.quit.store(true, Ordering::Relaxed),
                    _ => return,
                }
                ctx.request_repaint();
            }
        });
    }
}
