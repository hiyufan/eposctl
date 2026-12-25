//! Game/voice balance panel (software ChatMix over the Windows mixer).

use eframe::egui::{RichText, Ui};

use super::super::App;
use super::exe_input;
use crate::motion;
use crate::strings::Strings;
use crate::theme;
use crate::widgets;

/// Near the middle the slider snaps to the centre so "both full" is easy to hit.
const SNAP: f32 = 0.04;

/// Which side of the balance is lowered, and by how much.
pub fn mix_text(s: &Strings, balance: f32) -> String {
    if balance.abs() < 0.005 {
        return s.mix_center.to_owned();
    }
    let side = if balance > 0.0 { s.mix_game } else { s.mix_voice };
    s.mix_lowered.replace("{side}", side).replace("{pct}", &format!("{:.0}", balance.abs() * 100.0))
}

impl App {
    pub(super) fn chat_mix(&mut self, ui: &mut Ui) {
        let s = self.s();
        let mut on = self.cfg.chat_mix.enabled;
        if widgets::setting_row(ui, s.mix_title, s.mix_brief, &mut on, true) {
            self.cfg.chat_mix.enabled = on;
            self.mark_dirty();
        }
        ui.add_space(12.0);
        self.mix_balance(ui, on);
        widgets::spaced_divider(ui, 8.0, 8.0);
        self.ducking(ui);
        let used = on || self.cfg.chat_mix.duck;
        motion::reveal(ui, "voice row", used, |ui| widgets::disclosure(ui, s.mix_apps, &mut self.view.voice_open));
    }

    /// Lower the game while someone talks: the switch and by how much.
    fn ducking(&mut self, ui: &mut Ui) {
        let s = self.s();
        let mut on = self.cfg.chat_mix.duck;
        if widgets::setting_row(ui, s.duck_title, s.duck_brief, &mut on, true) {
            self.cfg.chat_mix.duck = on;
            self.mark_dirty();
        }
        motion::reveal(ui, "duck by", on, |ui| {
            let mut by = self.cfg.chat_mix.duck_by;
            ui.add_space(6.0);
            widgets::row_title(ui, s.duck_by, Some(format!("{:.0}%", by * 100.0)), true);
            if widgets::slider(ui, &mut by, true).changed() {
                self.cfg.chat_mix.duck_by = by;
                self.mark_dirty();
            }
        });
    }

    fn mix_balance(&mut self, ui: &mut Ui, enabled: bool) {
        let s = self.s();
        let b = self.cfg.chat_mix.balance;
        let value = mix_text(s, b);
        let label = |t: &str, ui: &Ui| RichText::new(t).font(theme::font(13.0)).color(theme::colors(ui).secondary);
        ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = 18.0;
            ui.horizontal(|ui| {
                let row = ui.max_rect();
                ui.label(label(s.mix_game, ui));
                ui.with_layout(eframe::egui::Layout::right_to_left(eframe::egui::Align::Center), |ui| {
                    ui.label(label(s.mix_voice, ui));
                });
                let color = theme::colors(ui).subdued;
                let centre = eframe::egui::pos2(row.center().x, ui.min_rect().center().y);
                ui.painter().text(centre, eframe::egui::Align2::CENTER_CENTER, value, theme::font(12.0), color);
            });
        });
        if let Some(nb) = balance_slider(ui, b, enabled) {
            self.cfg.chat_mix.balance = nb;
            self.mark_dirty();
        }
    }

    /// The voice chat programs, removable, and a field to add one.
    pub(super) fn voice_apps(&mut self, ui: &mut Ui) {
        let s = self.s();
        widgets::heading(ui, s.mix_apps);
        ui.add_space(6.0);
        let mut remove = None;
        ui.horizontal_wrapped(|ui| {
            for (i, app) in self.cfg.chat_mix.voice_apps.iter().enumerate() {
                if widgets::ghost(ui, &format!("{app}  ×")).clicked() {
                    remove = Some(i);
                }
            }
        });
        ui.add_space(6.0);
        let add = exe_input(ui, &mut self.view.voice_input, s.mix_app_hint, s.add);

        ui.add_space(6.0);
        widgets::caption(ui, s.mix_desc);

        let apps = &mut self.cfg.chat_mix.voice_apps;
        let mut dirty = false;
        if let Some(i) = remove {
            apps.remove(i);
            dirty = true;
        }
        if let Some(exe) = add
            && !apps.contains(&exe)
        {
            apps.push(exe);
            dirty = true;
        }
        if dirty {
            self.mark_dirty();
        }
    }
}

/// The balance as a 0..1 slider; the new balance (-1..1) when moved.
fn balance_slider(ui: &mut Ui, balance: f32, enabled: bool) -> Option<f32> {
    let mut v = (balance + 1.0) / 2.0;
    let r = widgets::slider_from(ui, &mut v, 0.5, enabled);
    if r.double_clicked() {
        return Some(0.0);
    }
    let nb = v * 2.0 - 1.0;
    r.changed().then_some(if nb.abs() < SNAP { 0.0 } else { nb })
}
