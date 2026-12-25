//! Device page: what the headset and the driver report.

use std::f32::consts::{FRAC_PI_2, TAU};

use eframe::egui::{Align2, Color32, Rect, Sense, Stroke, Ui, vec2};

use super::super::App;
use crate::icons::{self, Icon};
use crate::theme::{self, Palette};
use crate::widgets::{self, Side};
use crate::worker::{Cmd, DevState};

impl App {
    pub(super) fn page_device(&mut self, ui: &mut Ui, d: &DevState, entered: f32) {
        let rows = self.device_rows(d, theme::colors(ui));
        let details = ui.available_width() * 0.6;
        widgets::card_pair(ui, details, |side, ui| match side {
            Side::Left => self.device_battery(ui, d, entered),
            Side::Right => {
                for (i, (label, value, color)) in rows.iter().enumerate() {
                    if i > 0 {
                        widgets::divider(ui);
                    }
                    widgets::info_row(ui, label, value, *color);
                }
            }
        });
        if let Some(mut on) = d.auto_power_off.filter(|_| d.linked == Some(true)) {
            ui.add_space(theme::CARD_SPACE);
            widgets::card(ui, |ui| {
                let s = self.s();
                if widgets::setting_row(ui, s.auto_power_off, s.auto_power_off_desc, &mut on, false) {
                    let _ = self.tx.send(Cmd::SetAutoPowerOff(on));
                }
            });
        }
    }

    /// The headset inside a ring that shows its battery, filling as the page enters.
    fn device_battery(&self, ui: &mut Ui, d: &DevState, entered: f32) {
        const RING: f32 = 148.0;
        let s = self.s();
        let colors = theme::colors(ui);
        ui.vertical_centered(|ui| {
            ui.add_space(12.0);
            let (rect, _) = ui.allocate_exact_size(vec2(RING, RING), Sense::hover());
            let (p, c, r) = (ui.painter(), rect.center(), RING / 2.0 - 5.0);
            icons::arc(p, c, r, 0.0, TAU, Stroke::new(9.0, colors.track));
            if let Some(level) = d.battery.filter(|&l| l > 0) {
                let color = match level {
                    0..=10 => colors.danger,
                    11..=20 => colors.warn,
                    _ => colors.good,
                };
                let sweep = TAU * f32::from(level.min(100)) / 100.0 * entered;
                icons::arc(p, c, r, -FRAC_PI_2, sweep - FRAC_PI_2, Stroke::new(9.0, color));
            }
            let icon = Rect::from_center_size(c - vec2(0.0, 18.0), vec2(34.0, 34.0));
            icons::paint(p, icon, Icon::Device, colors.secondary);
            let text = d.battery.map_or_else(|| s.unknown.to_owned(), |b| format!("{b}%"));
            p.text(c + vec2(0.0, 24.0), Align2::CENTER_CENTER, text, theme::font_strong(28.0), colors.text);
            ui.add_space(8.0);
            let left = d.battery.and_then(|b| self.battery_left(b));
            widgets::desc(ui, left.as_deref().unwrap_or(s.battery));
            ui.add_space(8.0);
            if widgets::ghost(ui, s.refresh).clicked() {
                let _ = self.tx.send(Cmd::Refresh);
            }
        });
    }

    /// (label, value, value colour) for each line.
    fn device_rows(&self, d: &DevState, colors: &Palette) -> Vec<(&'static str, String, Color32)> {
        let s = self.s();
        let or_dash = |v: &Option<String>| v.clone().unwrap_or_else(|| s.unknown.to_owned());
        let (link, link_color) = match (d.dongle, d.linked) {
            (false, _) => (s.dongle_missing, colors.secondary),
            (true, Some(true)) => (s.linked, colors.success),
            (true, _) => (s.not_linked, colors.warn),
        };
        let (anc, anc_color) = match d.anc {
            Some(true) => (s.anc_on, colors.success),
            Some(false) => (s.anc_off, colors.text),
            None => (s.anc_unknown, colors.subdued),
        };
        let apo = match self.editor.device() {
            Some(dev) => (dev.to_string(), colors.text),
            None => (s.apo_missing_short.to_owned(), colors.secondary),
        };
        vec![
            (s.link, link.to_owned(), link_color),
            (s.product, or_dash(&d.product), colors.text),
            (s.serial, or_dash(&d.serial), colors.text),
            (s.firmware, or_dash(&d.firmware), colors.text),
            (s.anc, anc.to_owned(), anc_color),
            (s.apo_channel, apo.0, apo.1),
        ]
    }
}
