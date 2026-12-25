//! Showing and hiding the main window (it lives on in the tray), and small
//! questions and requests to the Windows shell.

use eframe::egui::{self, ViewportCommand};
use eposctl::win::wide;

pub struct Window {
    /// We hid the window. Tracked here because the viewport's own visibility
    /// info does not reliably update after `Visible(false)`.
    hidden: bool,
    /// Frames left during which the window is kept hidden (`--minimized`).
    /// eframe shows the window after its first paint, so it is hidden again.
    hide_frames: u8,
}

impl Window {
    pub fn new(start_hidden: bool) -> Self {
        Self { hidden: false, hide_frames: if start_hidden { 3 } else { 0 } }
    }

    /// Call every frame; keeps a window started hidden from showing up.
    pub fn keep_hidden_at_start(&mut self, ctx: &egui::Context) {
        if self.hide_frames > 0 {
            self.hide_frames -= 1;
            self.hidden = true;
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            ctx.request_repaint();
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        self.hide_frames = 0;
        self.hidden = false;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }

    /// Close to the tray instead of exiting.
    pub fn hide(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        self.hidden = true;
    }

    /// On screen: neither hidden nor minimized.
    pub fn is_shown(&self, ctx: &egui::Context) -> bool {
        !self.hidden && !ctx.input(|i| i.viewport().minimized.unwrap_or(false))
    }
}

/// The "Animation effects" switch in the Windows accessibility settings.
pub fn animations_enabled() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
    let mut on = 1i32;
    // SAFETY: this query writes one BOOL to the pointer, which is a valid i32.
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    ok == 0 || on != 0
}

/// Open a web page in the user's browser.
pub fn open_url(url: &str) {
    shell_open(url, None);
}

/// Open the playback tab of the classic Windows sound settings, which is where
/// a device's channels are chosen.
pub fn open_playback_devices() {
    shell_open("control.exe", Some("mmsys.cpl,,0"));
}

fn shell_open(target: &str, args: Option<&str>) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let (verb, target, args) = (wide("open"), wide(target), args.map(wide));
    let args = args.as_ref().map_or(std::ptr::null(), Vec::as_ptr);
    let null = std::ptr::null();
    // SAFETY: the strings are NUL-terminated and outlive the call.
    unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), target.as_ptr(), args, null, SW_SHOWNORMAL) };
}
