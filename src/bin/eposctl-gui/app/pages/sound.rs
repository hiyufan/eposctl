//! Sound page: presets, the speaker EQ, surround and reverb.

use eframe::egui::{RichText, Ui};
use eposctl::apo::layout::BANDS;

use super::super::{App, EqTarget};
use crate::catalog::{self, PresetId};
use crate::config::{CustomPreset, Sound};
use crate::eq;
use crate::motion;
use crate::theme;
use crate::widgets::{self, Side};
use crate::window;

const PRESETS_WIDTH: f32 = 212.0;

/// What the preset bar asked for this frame.
#[derive(Default)]
struct PresetEdits {
    apply: Option<PresetId>,
    overwrite: Option<usize>,
    delete: Option<usize>,
}

impl App {
    pub(super) fn page_sound(&mut self, ui: &mut Ui) {
        let Some(sound) = self.editor.sound() else {
            self.apo_missing(ui);
            // Without the EPOS driver, Equalizer APO can still do the EQ.
            if self.view.eqapo_installed {
                ui.add_space(theme::CARD_SPACE);
                self.peq_panel(ui);
            }
            return;
        };
        // The curve is as tall as the preset list next to it.
        let rows = catalog::factory().count() + self.cfg.custom_presets.len() + 3;
        let graph = (rows as f32 * (widgets::LIST_ROW_H + 2.0) - 70.0).clamp(260.0, 420.0);
        widgets::card_pair(ui, PRESETS_WIDTH, |side, ui| match side {
            Side::Left => self.speaker_eq(ui, graph),
            Side::Right => self.preset_list(ui, &sound),
        });
        ui.add_space(theme::CARD_SPACE);
        let peq = self.view.peq_open && !self.editor.is_comparing();
        motion::reveal(ui, "peq", peq, |ui| {
            self.peq_panel(ui);
            ui.add_space(theme::CARD_SPACE);
        });
        let half = (ui.available_width() - theme::GAP) / 2.0;
        widgets::card_pair(ui, half, |side, ui| match side {
            Side::Left => self.surround(ui, &sound),
            Side::Right => self.chat_mix(ui),
        });
        let voice = (self.cfg.chat_mix.enabled || self.cfg.chat_mix.duck) && self.view.voice_open;
        motion::reveal(ui, "voice apps", voice, |ui| {
            ui.add_space(theme::CARD_SPACE);
            widgets::card(ui, |ui| self.voice_apps(ui));
        });
    }

    // ---- presets ----

    fn preset_list(&mut self, ui: &mut Ui, sound: &Sound) {
        let s = self.s();
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut edits = PresetEdits::default();
        for (label, game) in [(s.sound_factory_presets, false), (s.sound_game_presets, true)] {
            widgets::caption(ui, label);
            edits.apply = self.factory_rows(ui, sound, game).or(edits.apply);
            ui.add_space(8.0);
        }
        widgets::caption(ui, s.sound_own_presets);
        self.custom_rows(ui, sound, &mut edits);
        if self.view.naming.is_some() {
            self.save_preset_field(ui, sound);
        } else {
            ui.add_space(4.0);
            if widgets::ghost(ui, &format!("+  {}", s.save_preset)).clicked() {
                self.view.naming = Some(String::new());
            }
        }
        self.apply_preset_edits(edits, sound);
    }

    /// Factory or game presets; returns the one clicked.
    fn factory_rows(&self, ui: &mut Ui, sound: &Sound, game: bool) -> Option<PresetId> {
        let s = self.s();
        let mut chosen = None;
        for p in catalog::factory().filter(|p| catalog::is_game(p) == game) {
            let on = sound.matches(&Sound::of_preset(p));
            let mut r = widgets::list_row(ui, catalog::factory_label(s, p.name), on);
            if game {
                r = r.on_hover_text(s.preset_game_tip);
            }
            if r.clicked() {
                chosen = Some(PresetId::Factory(p));
            }
        }
        chosen
    }

    /// Saved presets, with overwrite and delete in a menu.
    fn custom_rows(&self, ui: &mut Ui, sound: &Sound, edits: &mut PresetEdits) {
        let s = self.s();
        for (i, p) in self.cfg.custom_presets.iter().enumerate() {
            let mut menu = |ui: &mut Ui| {
                if ui.button(s.overwrite).clicked() {
                    edits.overwrite = Some(i);
                    ui.close();
                }
                if ui.button(RichText::new(s.delete).color(theme::colors(ui).danger)).clicked() {
                    edits.delete = Some(i);
                    ui.close();
                }
            };
            let row = widgets::list_row_menu(ui, &p.name, sound.matches(&p.sound), &mut menu);
            row.context_menu(&mut menu);
            if row.clicked() {
                edits.apply = Some(PresetId::Custom(i));
            }
        }
    }

    /// The name field shown while saving a preset.
    fn save_preset_field(&mut self, ui: &mut Ui, sound: &Sound) {
        let s = self.s();
        let Some(name) = &mut self.view.naming else {
            return;
        };
        ui.add_space(4.0);
        let te = ui.add(widgets::text_field(name, s.preset_name_hint, f32::INFINITY));
        if !te.has_focus() && name.is_empty() && !te.lost_focus() {
            te.request_focus();
        }
        ui.add_space(6.0);
        let enter = te.lost_focus() && ui.input(|i| i.key_pressed(eframe::egui::Key::Enter));
        let esc = ui.input(|i| i.key_pressed(eframe::egui::Key::Escape));
        let (save, cancel) =
            ui.horizontal(|ui| (widgets::primary(ui, s.save).clicked(), widgets::ghost(ui, s.cancel).clicked())).inner;
        let trimmed = name.trim().to_owned();
        if (save || enter) && !trimmed.is_empty() {
            self.cfg.custom_presets.push(CustomPreset { name: trimmed, sound: sound.clone() });
            self.view.naming = None;
            self.presets_changed();
        } else if cancel || esc {
            self.view.naming = None;
        }
    }

    fn apply_preset_edits(&mut self, edits: PresetEdits, sound: &Sound) {
        if let Some(i) = edits.overwrite {
            self.cfg.custom_presets[i].sound = sound.clone();
            self.mark_dirty();
        }
        if let Some(i) = edits.delete {
            self.cfg.custom_presets.remove(i);
            self.presets_changed();
        }
        if let Some(id) = edits.apply {
            self.apply_preset(id);
        }
    }

    // ---- equalizer ----

    fn speaker_eq(&mut self, ui: &mut Ui, height: f32) {
        let s = self.s();
        widgets::heading_row(ui, s.equalizer, |ui| self.speaker_eq_actions(ui));
        ui.add_space(8.0);
        let editable = !self.editor.is_comparing();
        ui.add_enabled_ui(editable, |ui| {
            let mut g = self.editor.settings().map(eposctl::apo::Settings::speaker_eq).unwrap_or_default();
            if eq::editor(ui, "speaker", &mut g, height, None) && editable {
                self.apply(|st| st.set_speaker_eq(&g));
            }
        });
        self.eq_notice_line(ui, EqTarget::Speaker);
        widgets::caption(ui, s.eq_hint);
    }

    /// Right to left: the menu, then what is used while tuning.
    fn speaker_eq_actions(&mut self, ui: &mut Ui) {
        let s = self.s();
        let comparing = self.editor.is_comparing();
        widgets::more_menu(ui, |ui| ui.add_enabled_ui(!comparing, |ui| self.speaker_eq_menu(ui)).inner);
        if widgets::ghost_toggle(ui, s.undo, self.editor.can_undo(), false).on_hover_text(s.undo_tip).clicked() {
            self.undo();
        }
        let label = if comparing { s.comparing } else { s.compare };
        let enabled = comparing || self.editor.differs_from_reference();
        if widgets::ghost_toggle(ui, label, enabled, comparing).on_hover_text(s.compare_tip).clicked() {
            if comparing {
                self.editor.stop_compare();
            } else {
                self.editor.start_compare();
            }
        }
    }

    fn speaker_eq_menu(&mut self, ui: &mut Ui) {
        let s = self.s();
        if ui.button(s.peq_button).clicked() {
            self.view.peq_open = !self.view.peq_open;
            self.view.eqapo_installed = eposctl::eqapo::config_dir().is_some();
        }
        if ui.button(s.import).on_hover_text(s.eq_import_tip).clicked() {
            self.import_eq(EqTarget::Speaker);
        }
        if ui.button(s.reset).clicked() {
            self.apply(|st| st.set_speaker_eq(&[0.0; BANDS]));
        }
    }

    /// The last EQ import's result, under the EQ it was for.
    pub(super) fn eq_notice_line(&self, ui: &mut Ui, target: EqTarget) {
        if let Some((t, notice)) = &self.view.eq_notice
            && *t == target
        {
            notice.show(ui);
            ui.add_space(4.0);
        }
    }

    // ---- surround ----

    /// Surround, with reverb beneath it because it only works with surround on.
    fn surround(&mut self, ui: &mut Ui, sound: &Sound) {
        let s = self.s();
        if self.editor.is_comparing() {
            ui.disable();
        }
        let mut on = sound.surround;
        if widgets::setting_row(ui, s.surround, s.surround_desc, &mut on, true) {
            self.apply(|st| st.set_surround(on));
        }
        if sound.surround {
            self.surround_input_warning(ui);
        }
        ui.add_space(12.0);
        let enabled = sound.surround;
        let value = if enabled { format!("{:.0}%", sound.reverb * 100.0) } else { s.reverb_off_hint.to_owned() };
        widgets::value_row(ui, s.reverb, &value);
        let mut v = sound.reverb;
        if widgets::slider(ui, &mut v, enabled).changed() {
            self.apply(|st| st.set_reverb(v));
        }
    }

    /// Shown while Windows sends the headset something other than 7.1.
    fn surround_input_warning(&mut self, ui: &mut Ui) {
        let Some(mix) = self.surround_input.wrong_format(ui.ctx()) else { return };
        let s = self.s();
        let text = s.surround_not_7_1.replace("{channels}", &mix.channels.to_string());
        ui.add_space(6.0);
        ui.label(RichText::new(text).font(theme::font(13.0)).color(theme::colors(ui).warn));
        widgets::desc(ui, s.surround_7_1_steps);
        ui.add_space(4.0);
        if widgets::ghost(ui, s.surround_open_settings).clicked() {
            window::open_playback_devices();
        }
    }
}
