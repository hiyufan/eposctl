//! Watches whether Windows sends the headset 7.1 sound, which the driver's
//! surround needs for directions.
//!
//! COM work runs on short-lived threads, like in `devswitch`.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use eposctl::audio::format::{self, MixFormat};

#[derive(Default)]
pub struct SurroundInput {
    /// Format of an EPOS device that could be 7.1 but is not.
    wrong: Arc<Mutex<Option<MixFormat>>>,
    checked: Option<Instant>,
}

impl SurroundInput {
    const STALE: Duration = Duration::from_secs(5);

    /// The format to warn about. Call while surround is shown and on: it is
    /// read again every few seconds, so the warning goes away once fixed.
    pub fn wrong_format(&mut self, ctx: &egui::Context) -> Option<MixFormat> {
        if self.checked.is_none_or(|t| t.elapsed() > Self::STALE) {
            self.checked = Some(Instant::now());
            let (wrong, ctx) = (self.wrong.clone(), ctx.clone());
            std::thread::spawn(move || {
                let found = format::epos_missing_7_1().ok().flatten().map(|(_, mix)| mix);
                if std::mem::replace(&mut *wrong.lock().unwrap(), found) != found {
                    ctx.request_repaint();
                }
            });
        }
        ctx.request_repaint_after(Self::STALE);
        *self.wrong.lock().unwrap()
    }
}
