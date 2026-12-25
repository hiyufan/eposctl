//! Per-program presets: which preset and voice setup the program in front asks for.

use std::time::Duration;

use eframe::egui;

use crate::config::{AutoPresets, VoiceSetup};
use crate::foreground;

/// What a program asks for. `None` leaves that part alone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Target {
    /// A rule reference, see `catalog::PresetId::from_rule`.
    pub preset: Option<String>,
    pub voice: Option<VoiceSetup>,
}

impl Target {
    /// The rule for `exe`, or the one for all other programs.
    fn of(cfg: &AutoPresets, exe: &str) -> Self {
        match cfg.rules.iter().find(|r| r.exe == exe) {
            Some(r) => Self { preset: Some(r.preset.clone()), voice: r.voice.clone() },
            None => Self { preset: cfg.default.clone(), voice: cfg.default_voice.clone() },
        }
    }

    /// The parts of `self` that `before` did not ask for already.
    fn changes_from(&self, before: &Self) -> Self {
        Self {
            preset: self.preset.clone().filter(|_| self.preset != before.preset),
            voice: self.voice.clone().filter(|_| self.voice != before.voice),
        }
    }
}

/// What to do after looking at the foreground program.
pub enum Next {
    Nothing,
    /// A program just came to the front; look again after this long.
    WaitFor(Duration),
    Apply(Target),
}

pub struct AutoSwitch {
    fg: foreground::Shared,
    /// Foreground program the rules were last evaluated for.
    app: Option<String>,
    /// What those rules picked.
    target: Target,
}

impl AutoSwitch {
    pub fn spawn(ctx: egui::Context) -> Self {
        Self { fg: foreground::spawn(ctx), app: None, target: Target::default() }
    }

    /// Act on the program in front once it has stayed there a moment. Only a
    /// change of *target* applies anything, so hand-made changes survive
    /// switching between programs that share a preset.
    pub fn poll(&mut self, cfg: &AutoPresets) -> Next {
        let Some((exe, since)) = self.fg.lock().unwrap().current.clone() else { return Next::Nothing };
        if self.app.as_deref() == Some(exe.as_str()) {
            return Next::Nothing;
        }
        let wait = foreground::SETTLE.saturating_sub(since.elapsed());
        if !wait.is_zero() {
            return Next::WaitFor(wait);
        }
        let target = Target::of(cfg, &exe);
        self.app = Some(exe);
        let changes = target.changes_from(&self.target);
        self.target = target;
        if changes == Target::default() { Next::Nothing } else { Next::Apply(changes) }
    }

    /// The voice setup of the rule in effect.
    pub fn voice(&self) -> Option<&VoiceSetup> {
        self.target.voice.as_ref()
    }

    /// Switched on: take effect from the next switch rather than changing the
    /// sound right now.
    pub fn restart(&mut self) {
        self.app = self.fg.lock().unwrap().current.as_ref().map(|(e, _)| e.clone());
        self.target = Target::default();
    }

    /// The rules changed: re-evaluate on the next switch.
    pub fn rules_changed(&mut self) {
        self.target = Target::default();
    }

    /// Recently focused programs that have no rule yet, most recent first.
    pub fn recent_without_rule(&self, cfg: &AutoPresets) -> Vec<String> {
        let fg = self.fg.lock().unwrap();
        fg.recent.iter().filter(|e| !cfg.rules.iter().any(|r| r.exe == **e)).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppRule;

    fn setup(sidetone: u16) -> Option<VoiceSetup> {
        Some(VoiceSetup { sidetone: Some(sidetone), ..Default::default() })
    }

    #[test]
    fn only_the_parts_that_differ_are_applied() {
        let rule = |exe: &str, voice| AppRule { exe: exe.into(), preset: "esport".into(), voice };
        let cfg = AutoPresets {
            enabled: true,
            default: None,
            default_voice: setup(0),
            rules: vec![rule("a.exe", setup(90)), rule("b.exe", setup(20)), rule("c.exe", None)],
        };
        let of = |exe| Target::of(&cfg, exe);
        // Same preset, other voice setup.
        assert_eq!(of("b.exe").changes_from(&of("a.exe")), Target { preset: None, voice: setup(20) });
        // A rule without a voice setup leaves those settings alone.
        assert_eq!(of("c.exe").changes_from(&of("a.exe")), Target::default());
        // Any other program: no preset, but its own voice setup.
        assert_eq!(of("x.exe").changes_from(&of("a.exe")), Target { preset: None, voice: setup(0) });
        assert_eq!(of("a.exe").changes_from(&of("x.exe")), of("a.exe"));
    }
}
