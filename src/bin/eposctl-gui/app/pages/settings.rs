//! Settings page, in three tabs: general options and About, automation, data.

use eframe::egui::{ComboBox, RichText, Ui};

use super::super::App;
use super::per_app::preset_combo;
use crate::autostart;
use crate::catalog;
use crate::config::SmartButton;
use crate::motion;
use crate::strings::{Lang, Strings};
use crate::theme::{self, Appearance};
use crate::updates::Found;
use crate::widgets::{self, Segment};
use crate::window;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    General,
    Automation,
    Data,
}

impl SettingsTab {
    /// For `EPOSCTL_PAGE` in debug builds.
    #[cfg(debug_assertions)]
    pub fn from_name(name: &str) -> Self {
        match name {
            "automation" => Self::Automation,
            "data" => Self::Data,
            _ => Self::General,
        }
    }
}

/// A drop-down of what the smart button can do. True when the choice changed.
fn action_combo(ui: &mut Ui, s: &Strings, id: &str, action: &mut SmartButton) -> bool {
    let choices = [
        (SmartButton::Off, s.smart_button_off),
        (SmartButton::PlayPause, s.play_pause),
        (SmartButton::ToggleMic, s.hk_mic),
        (SmartButton::NextPreset, s.hk_next),
        (SmartButton::ToggleSurround, s.hk_surround),
    ];
    let before = *action;
    let text = choices.iter().find(|(a, _)| *a == before).map_or("", |(_, label)| label);
    ComboBox::from_id_salt(id).selected_text(text).width(150.0).icon(widgets::chevrons).show_ui(ui, |ui| {
        for (value, label) in choices {
            ui.selectable_value(action, value, label);
        }
    });
    *action != before
}

impl App {
    pub(super) fn settings_tabs(&mut self, ui: &mut Ui) {
        let s = self.s();
        let tabs = [
            Segment::new(SettingsTab::General, s.settings_general),
            Segment::new(SettingsTab::Automation, s.settings_automation),
            Segment::new(SettingsTab::Data, s.settings_management),
        ];
        if let Some(tab) = widgets::segmented(ui, self.view.settings_tab, &tabs) {
            self.view.settings_tab = tab;
            self.view.recording = None;
        }
    }

    pub(super) fn page_settings(&mut self, ui: &mut Ui) {
        match self.view.settings_tab {
            SettingsTab::General => {
                widgets::card(ui, |ui| self.general(ui));
                ui.add_space(theme::CARD_SPACE);
                widgets::card(ui, |ui| self.about(ui));
            }
            SettingsTab::Automation => {
                self.per_app_panel(ui);
                ui.add_space(theme::CARD_SPACE);
                self.shortcuts_panel(ui);
                ui.add_space(theme::CARD_SPACE);
                widgets::card(ui, |ui| self.smart_button_panel(ui));
                ui.add_space(theme::CARD_SPACE);
                self.anc_panel(ui);
                ui.add_space(theme::CARD_SPACE);
                widgets::card(ui, |ui| self.feedback_panel(ui));
                ui.add_space(theme::CARD_SPACE);
                widgets::card(ui, |ui| self.power_panel(ui));
                ui.add_space(theme::CARD_SPACE);
                self.device_switch_panel(ui);
            }
            SettingsTab::Data => {
                self.preset_files_panel(ui);
                self.official_panel(ui);
            }
        }
    }

    fn general(&mut self, ui: &mut Ui) {
        let s = self.s();
        widgets::labeled_row(ui, s.appearance, |ui| {
            let choices = [
                Segment::new(Appearance::System, s.appearance_system),
                Segment::new(Appearance::Light, s.appearance_light),
                Segment::new(Appearance::Dark, s.appearance_dark),
            ];
            if let Some(mode) = widgets::segmented(ui, self.cfg.appearance, &choices) {
                self.cfg.appearance = mode;
                mode.apply(ui.ctx());
                ui.ctx().request_repaint();
                self.mark_dirty();
            }
        });
        widgets::spaced_divider(ui, 0.0, 0.0);
        widgets::labeled_row(ui, s.language, |ui| {
            let choices = [Segment::new(Lang::Zh, "中文"), Segment::new(Lang::En, "English")];
            if let Some(lang) = widgets::segmented(ui, self.cfg.lang, &choices) {
                self.cfg.lang = lang;
                self.presets_changed();
            }
        });
        widgets::spaced_divider(ui, 4.0, 4.0);

        let mut v = self.cfg.close_to_tray;
        if widgets::setting_row(ui, s.close_to_tray, s.close_to_tray_desc, &mut v, false) {
            self.cfg.close_to_tray = v;
            self.mark_dirty();
        }
        widgets::spaced_divider(ui, 4.0, 4.0);

        let mut v = self.autostart;
        if widgets::setting_row(ui, s.autostart, s.autostart_desc, &mut v, false) && autostart::set(v).is_ok() {
            self.autostart = v;
        }
        widgets::spaced_divider(ui, 4.0, 4.0);

        let mut v = self.cfg.restore_on_start;
        if widgets::setting_row(ui, s.restore, s.restore_desc, &mut v, false) {
            self.cfg.restore_on_start = v;
            self.mark_dirty();
        }
        widgets::spaced_divider(ui, 4.0, 4.0);

        let mut v = self.cfg.battery_alerts;
        if widgets::setting_row(ui, s.battery_alerts, s.battery_alerts_desc, &mut v, false) {
            self.cfg.battery_alerts = v;
            self.mark_dirty();
        }
        widgets::spaced_divider(ui, 4.0, 4.0);

        let mut v = self.cfg.update_check;
        if widgets::setting_row(ui, s.update_check, s.update_check_desc, &mut v, false) {
            self.cfg.update_check = v;
            self.mark_dirty();
        }
    }

    /// What the last check found, and the button for what to do next. Laid out
    /// from the right.
    fn update_status(&mut self, ui: &mut Ui) {
        let s = self.s();
        if self.updates.busy() {
            widgets::desc(ui, s.update_checking);
            widgets::spinner(ui);
            return;
        }
        let found = self.updates.found();
        if let Found::Newer(version) = found {
            if widgets::primary(ui, s.update_get).clicked() {
                window::open_url(&version.url());
            }
            widgets::desc(ui, &s.update_found.replace("{v}", &version.to_string()));
            return;
        }
        if widgets::ghost(ui, s.update_now).clicked() {
            self.updates.check(ui.ctx());
        }
        match found {
            Found::UpToDate => widgets::desc(ui, s.update_none),
            Found::Failed => widgets::desc(ui, s.update_failed),
            _ => {}
        }
    }

    fn smart_button_panel(&mut self, ui: &mut Ui) {
        let s = self.s();
        widgets::heading(ui, s.smart_button_title);
        widgets::desc(ui, s.smart_button_desc);
        ui.add_space(4.0);
        let cfg = &mut self.cfg;
        let rows =
            [(s.smart_button_single, &mut cfg.smart_button), (s.smart_button_double, &mut cfg.smart_button_double)];
        let mut dirty = false;
        for (title, action) in rows {
            dirty |= widgets::labeled_row(ui, title, |ui| action_combo(ui, s, title, action));
        }
        if dirty {
            self.mark_dirty();
        }
    }

    /// A preset for each position of the noise cancelling switch.
    fn anc_panel(&mut self, ui: &mut Ui) {
        let s = self.s();
        widgets::card(ui, |ui| {
            let mut on = self.cfg.anc_presets.enabled;
            if widgets::setting_row(ui, s.anc_presets, s.anc_presets_desc, &mut on, true) {
                self.cfg.anc_presets.enabled = on;
                self.mark_dirty();
            }
            motion::reveal(ui, "anc", self.cfg.anc_presets.enabled, |ui| {
                widgets::spaced_divider(ui, 8.0, 4.0);
                self.anc_choices(ui);
            });
        });
    }

    fn anc_choices(&mut self, ui: &mut Ui) {
        let s = self.s();
        let choices = catalog::rule_choices(s, &self.cfg.custom_presets);
        let p = &mut self.cfg.anc_presets;
        let mut dirty = false;
        for (title, preset) in [(s.anc_presets_on, &mut p.on), (s.anc_presets_off, &mut p.off)] {
            dirty |= widgets::labeled_row(ui, title, |ui| {
                preset_combo(ui, title, preset, &choices, Some(s.auto_keep), s.missing_preset)
            });
        }
        if dirty {
            self.mark_dirty();
        }
    }

    fn about(&mut self, ui: &mut Ui) {
        let s = self.s();
        let colors = theme::colors(ui);
        let title = |ui: &mut Ui| {
            widgets::heading(ui, s.about);
            ui.label(RichText::new(format!("eposctl {}", env!("CARGO_PKG_VERSION"))).color(colors.secondary));
        };
        widgets::split_row(ui, title, |ui| self.update_status(ui));
        ui.add_space(2.0);
        widgets::desc(ui, s.about_body);
    }
}
