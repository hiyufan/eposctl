//! eposctl GUI: tray app with sound, microphone, device and settings pages.
//!
//! Layout (see docs/architecture.md):
//! - `app`: the `App` that wires everything together, and its pages;
//! - models without UI: `editor` (driver settings, undo, A/B), `catalog`
//!   (presets), `config`, `history`, `autoswitch`, `battery`, `meters`;
//! - background services: `worker` (HID), `foreground`, `hotkeys`, `chatmix`,
//!   `devswitch`, `tray`, `updates`, `mic_mute`, `media`, `smart_button`, `osd` (the on-screen hint);
//! - drawing: `widgets`, `motion`, `eq`, `peq`, `icons`, `theme`;
//! - Windows plumbing: `instance`, `window`, `autostart`, `dialog`, `notify`;
//! - `official`: the official EPOS Gaming Suite next to eposctl.

#![windows_subsystem = "windows"]

mod app;
mod autostart;
mod autoswitch;
mod battery;
mod catalog;
mod chatmix;
mod config;
#[cfg(debug_assertions)]
mod debug;
mod devswitch;
mod dialog;
mod editor;
mod eq;
mod foreground;
mod history;
mod hotkeys;
mod icons;
mod instance;
mod media;
mod meters;
mod mic_calibration;
mod mic_mute;
mod mic_tools;
mod motion;
mod notify;
mod official;
mod osd;
mod peq;
mod smart_button;
mod strings;
mod theme;
mod tray;
mod updates;
mod widgets;
mod window;
mod worker;

use eframe::egui;

fn main() -> eframe::Result {
    // `--suite on|off`: the elevated helper for the Settings page; no window.
    if let Some(code) = official::helper_mode() {
        std::process::exit(code);
    }
    // `--quit`: the uninstaller closes the copy in the tray, so its file can go.
    if std::env::args().any(|a| a == instance::QUIT_ARG) {
        instance::quit_running();
        return Ok(());
    }
    let Some(events) = instance::claim() else { return Ok(()) };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("eposctl")
            .with_inner_size([1080.0, 740.0])
            .with_min_inner_size([920.0, 600.0])
            .with_icon(icons::brand().clone()),
        ..Default::default()
    };
    eframe::run_native("eposctl", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, events)))))
}
