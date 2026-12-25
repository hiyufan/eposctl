//! Per-program presets panel: a preset for each program, and one for the rest.

use eframe::egui::Ui;

use super::super::App;
use super::chat_mix::mix_text;
use super::exe_input;
use crate::catalog;
use crate::config::{AppRule, VoiceSetup};
use crate::motion;
use crate::strings::Strings;
use crate::widgets;

/// What the rule list asked for this frame.
#[derive(Default)]
struct RuleEdits {
    set: Option<(usize, String)>,
    remove: Option<usize>,
    add: Option<String>,
    /// Record (`true`) or forget (`false`) the voice setup of a rule.
    voice: Option<(usize, bool)>,
}

/// The voice setup in words, e.g. "Noise gate 35% · Sidetone 20%".
fn voice_summary(s: &Strings, v: &VoiceSetup) -> String {
    let percent = |label: &str, share: f32| format!("{label} {:.0}%", share * 100.0);
    let mut parts = Vec::new();
    if let Some(gains) = &v.mic_eq {
        let flat = gains.iter().all(|g| g.abs() < 0.05);
        parts.push(format!("{} {}", s.mic_eq, if flat { s.preset_flat } else { s.preset_custom }));
    }
    parts.extend(v.noise_gate.map(|g| percent(s.noise_gate, g)));
    parts.extend(v.sidetone.map(|l| percent(s.sidetone, f32::from(l) / 255.0)));
    let level = |l: u16| [s.nr_off, s.nr_medium, s.nr_strong].get(usize::from(l)).copied().unwrap_or(s.unknown);
    parts.extend(v.noise_reduction.map(|l| format!("{} {}", s.noise_reduction, level(l))));
    parts.extend(v.balance.map(|b| format!("{} {}", s.mix_title, mix_text(s, b))));
    parts.join(" · ")
}

/// The recorded voice setup under a rule, with buttons to record it again or
/// forget it. Returns what was clicked.
fn voice_line(ui: &mut Ui, s: &Strings, voice: &VoiceSetup) -> Option<bool> {
    let mut edit = None;
    let left = |ui: &mut Ui| {
        ui.vertical(|ui| {
            ui.set_max_width(ui.available_width() - 200.0);
            widgets::desc(ui, &voice_summary(s, voice));
        });
    };
    widgets::split_row(ui, left, |ui| {
        if widgets::ghost(ui, s.voice_forget).clicked() {
            edit = Some(false);
        }
        if widgets::ghost(ui, s.voice_update).on_hover_text(s.voice_tip).clicked() {
            edit = Some(true);
        }
    });
    ui.add_space(8.0);
    edit
}

/// The button of a rule that has no voice setup yet.
fn record_button(ui: &mut Ui, s: &Strings, voice: Option<&VoiceSetup>) -> Option<bool> {
    let clicked = voice.is_none() && widgets::ghost(ui, s.voice_record).on_hover_text(s.voice_tip).clicked();
    clicked.then_some(true)
}

/// A preset drop-down. `none` adds a first entry meaning "no preset". True when
/// the choice changed.
pub(super) fn preset_combo(
    ui: &mut Ui,
    id: impl eframe::egui::AsIdSalt,
    value: &mut Option<String>,
    choices: &[(String, String)],
    none: Option<&str>,
    missing: &str,
) -> bool {
    let before = value.clone();
    let text = match value.as_deref() {
        None => none.unwrap_or_default().to_owned(),
        Some(v) => choices.iter().find(|(k, _)| k == v).map_or_else(|| missing.to_owned(), |(_, l)| l.clone()),
    };
    eframe::egui::ComboBox::from_id_salt(id).selected_text(text).width(150.0).icon(widgets::chevrons).show_ui(
        ui,
        |ui| {
            if let Some(n) = none {
                ui.selectable_value(value, None, n);
            }
            for (k, l) in choices {
                ui.selectable_value(value, Some(k.clone()), l);
            }
        },
    );
    *value != before
}

/// One "+ name" button per program; the one clicked.
fn pick_program(ui: &mut Ui, programs: &[String]) -> Option<String> {
    let mut picked = None;
    for e in programs {
        if widgets::ghost(ui, &format!("+  {e}")).clicked() {
            picked = Some(e.clone());
        }
    }
    picked
}

impl App {
    pub(super) fn per_app_panel(&mut self, ui: &mut Ui) {
        let s = self.s();
        widgets::card(ui, |ui| {
            let mut on = self.cfg.auto.enabled;
            if widgets::setting_row(ui, s.auto_title, s.auto_desc, &mut on, true) {
                self.cfg.auto.enabled = on;
                self.auto.restart();
                self.mark_dirty();
            }
            let open = self.cfg.auto.enabled;
            motion::reveal(ui, "rules", open, |ui| {
                widgets::spaced_divider(ui, 8.0, 4.0);
                let choices = catalog::rule_choices(s, &self.cfg.custom_presets);
                self.default_rule(ui, &choices);
                let mut edits = self.rule_list(ui, &choices);
                widgets::spaced_divider(ui, 8.0, 10.0);
                edits.add = self.add_rule(ui);
                self.apply_rule_edits(edits, &choices);
            });
        });
    }

    /// The preset for programs without a rule.
    fn default_rule(&mut self, ui: &mut Ui, choices: &[(String, String)]) {
        let s = self.s();
        let mut default = self.cfg.auto.default.clone();
        let voice = self.cfg.auto.default_voice.clone();
        let (changed, mut edit) = widgets::labeled_row(ui, s.auto_other, |ui| {
            let changed = preset_combo(ui, "auto-default", &mut default, choices, Some(s.auto_keep), s.missing_preset);
            (changed, record_button(ui, s, voice.as_ref()))
        });
        if let Some(v) = &voice {
            edit = voice_line(ui, s, v);
        } else if self.cfg.auto.rules.iter().any(|r| r.voice.is_some()) {
            widgets::desc(ui, s.voice_no_default);
            ui.add_space(8.0);
        }
        if let Some(record) = edit {
            self.cfg.auto.default_voice = if record { self.current_voice() } else { None };
            self.auto.rules_changed();
            self.mark_dirty();
        }
        if changed {
            self.cfg.auto.default = default;
            self.mark_dirty();
        }
    }

    fn rule_list(&self, ui: &mut Ui, choices: &[(String, String)]) -> RuleEdits {
        let s = self.s();
        let mut edits = RuleEdits::default();
        for (i, rule) in self.cfg.auto.rules.iter().enumerate() {
            widgets::labeled_row(ui, &rule.exe, |ui| {
                if widgets::ghost(ui, s.delete).clicked() {
                    edits.remove = Some(i);
                }
                let mut v = Some(rule.preset.clone());
                if preset_combo(ui, ("auto-rule", i), &mut v, choices, None, s.missing_preset)
                    && let Some(v) = v
                {
                    edits.set = Some((i, v));
                }
                if let Some(record) = record_button(ui, s, rule.voice.as_ref()) {
                    edits.voice = Some((i, record));
                }
            });
            if let Some(v) = &rule.voice
                && let Some(record) = voice_line(ui, s, v)
            {
                edits.voice = Some((i, record));
            }
        }
        if self.cfg.auto.rules.is_empty() {
            ui.add_space(4.0);
            widgets::desc(ui, s.auto_empty);
        }
        edits
    }

    /// Recently used programs to pick from, and a field for any other.
    fn add_rule(&mut self, ui: &mut Ui) -> Option<String> {
        let s = self.s();
        let recent = self.auto.recent_without_rule(&self.cfg.auto);
        let mut add = None;
        if !recent.is_empty() {
            widgets::desc(ui, s.auto_recent);
            ui.add_space(6.0);
            add = ui.horizontal_wrapped(|ui| pick_program(ui, &recent)).inner;
            ui.add_space(8.0);
        }
        exe_input(ui, &mut self.view.rule_input, s.auto_exe_hint, s.add).or(add)
    }

    fn apply_rule_edits(&mut self, edits: RuleEdits, choices: &[(String, String)]) {
        let current = self.current_voice();
        let rules = &mut self.cfg.auto.rules;
        let mut dirty = false;
        if let Some((i, v)) = edits.set {
            rules[i].preset = v;
            dirty = true;
        }
        if let Some((i, record)) = edits.voice {
            rules[i].voice = current.filter(|_| record);
            dirty = true;
        }
        if let Some(i) = edits.remove {
            rules.remove(i);
            dirty = true;
        }
        if let Some(exe) = edits.add
            && !rules.iter().any(|r| r.exe == exe)
        {
            let preset = choices.first().map(|c| c.0.clone()).unwrap_or_default();
            rules.push(AppRule { exe, preset, voice: None });
            dirty = true;
        }
        if dirty {
            self.auto.rules_changed();
            self.mark_dirty();
        }
    }
}
