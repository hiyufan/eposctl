//! Persistent settings (`%APPDATA%\eposctl\config.json`) and the autostart entry.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eposctl::apo::{Settings, layout::BANDS};
use eposctl::presets::Preset;
use serde::{Deserialize, Serialize};

use crate::strings::Lang;
use crate::theme::Appearance;

/// A sound setup: everything a preset can carry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sound {
    pub speaker_eq: [f32; BANDS],
    pub reverb: f32,
    pub surround: bool,
}

impl Sound {
    pub fn of(s: &Settings) -> Self {
        Self { speaker_eq: s.speaker_eq(), reverb: s.reverb(), surround: s.surround() }
    }

    pub fn of_preset(p: &Preset) -> Self {
        Self { speaker_eq: p.speaker_eq, reverb: p.reverb, surround: p.surround }
    }

    pub fn write_to(&self, s: &mut Settings) {
        s.set_speaker_eq(&self.speaker_eq);
        s.set_surround(self.surround);
        s.set_reverb(self.reverb);
    }

    /// Sounds the same: equal EQ within rounding, and the same reverb where it
    /// is audible (it only acts with surround on).
    pub fn matches(&self, other: &Sound) -> bool {
        let close = self.speaker_eq.iter().zip(&other.speaker_eq).all(|(x, y)| (x - y).abs() < 0.05);
        close && self.surround == other.surround && (!self.surround || (self.reverb - other.reverb).abs() < 0.01)
    }
}

/// Every setting the GUI edits: what an undo step restores.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub speaker_eq: [f32; BANDS],
    pub mic_eq: [f32; BANDS],
    pub reverb: f32,
    pub noise_gate: f32,
    pub surround: bool,
}

impl Snapshot {
    pub fn of(s: &Settings) -> Self {
        Self {
            speaker_eq: s.speaker_eq(),
            mic_eq: s.mic_eq(),
            reverb: s.reverb(),
            noise_gate: s.noise_gate(),
            surround: s.surround(),
        }
    }

    pub fn write_to(&self, s: &mut Settings) {
        s.set_speaker_eq(&self.speaker_eq);
        s.set_mic_eq(&self.mic_eq);
        s.set_reverb(self.reverb);
        s.set_noise_gate(self.noise_gate);
        s.set_surround(self.surround);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomPreset {
    pub name: String,
    pub sound: Sound,
}

// ---- preset files ----

/// What `export_presets` writes. Import also accepts a bare list or a single preset.
#[derive(Serialize)]
struct PresetFile<'a> {
    eposctl_presets: u32,
    presets: &'a [CustomPreset],
}

pub fn export_presets(presets: &[CustomPreset]) -> String {
    serde_json::to_string_pretty(&PresetFile { eposctl_presets: 1, presets }).unwrap_or_default()
}

/// Parse a preset file, clamping values into the ranges the driver accepts.
pub fn parse_presets(json: &str) -> Result<Vec<CustomPreset>, String> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Any {
        File { presets: Vec<CustomPreset> },
        List(Vec<CustomPreset>),
        One(CustomPreset),
    }
    let any: Any = serde_json::from_str(json.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let list = match any {
        Any::File { presets } | Any::List(presets) => presets,
        Any::One(p) => vec![p],
    };
    let clean = |x: f32, lo: f32, hi: f32| if x.is_finite() { x.clamp(lo, hi) } else { 0.0 };
    Ok(list
        .into_iter()
        .filter_map(|mut p| {
            p.name = p.name.trim().chars().take(40).collect();
            for g in &mut p.sound.speaker_eq {
                *g = clean(*g, crate::eq::MIN_DB, crate::eq::MAX_DB);
            }
            p.sound.reverb = clean(p.sound.reverb, 0.0, 1.0);
            (!p.name.is_empty()).then_some(p)
        })
        .collect())
}

/// Append imported presets and return how many were added. Exact duplicates
/// are skipped; a name already used for a different sound gets a number.
pub fn merge_presets(into: &mut Vec<CustomPreset>, new: Vec<CustomPreset>) -> usize {
    let mut added = 0;
    for mut p in new {
        if into.iter().any(|q| q.name == p.name && q.sound == p.sound) {
            continue;
        }
        if into.iter().any(|q| q.name == p.name) {
            let base = p.name.clone();
            let mut n = 2;
            while into.iter().any(|q| q.name == format!("{base} ({n})")) {
                n += 1;
            }
            p.name = format!("{base} ({n})");
        }
        into.push(p);
        added += 1;
    }
    added
}

/// Last applied values, restored on start if enabled.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Last {
    pub speaker_eq: Option<[f32; BANDS]>,
    pub mic_eq: Option<[f32; BANDS]>,
    pub reverb: Option<f32>,
    pub noise_gate: Option<f32>,
    pub surround: Option<bool>,
}

impl Last {
    pub fn of(s: &Settings) -> Self {
        let v = Snapshot::of(s);
        Self {
            speaker_eq: Some(v.speaker_eq),
            mic_eq: Some(v.mic_eq),
            reverb: Some(v.reverb),
            noise_gate: Some(v.noise_gate),
            surround: Some(v.surround),
        }
    }

    /// Put back every value that was saved.
    pub fn write_to(&self, s: &mut Settings) {
        if let Some(v) = self.speaker_eq {
            s.set_speaker_eq(&v);
        }
        if let Some(v) = self.mic_eq {
            s.set_mic_eq(&v);
        }
        if let Some(v) = self.reverb {
            s.set_reverb(v);
        }
        if let Some(v) = self.noise_gate {
            s.set_noise_gate(v);
        }
        if let Some(v) = self.surround {
            s.set_surround(v);
        }
    }
}

/// Microphone and voice settings a per-program rule can carry besides its
/// preset. `None` leaves that setting alone.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceSetup {
    pub mic_eq: Option<[f32; BANDS]>,
    pub noise_gate: Option<f32>,
    /// On the UI's 0..=255 scale.
    pub sidetone: Option<u16>,
    /// The headset's own noise reduction, 0..=2.
    pub noise_reduction: Option<u16>,
    /// Game/voice balance; only used while that feature is on.
    pub balance: Option<f32>,
}

/// A program and the preset to use while it is in the foreground.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppRule {
    /// Lower-case executable name, e.g. `valorant-win64-shipping.exe`.
    pub exe: String,
    /// A factory preset name (`music`) or `custom:<name>` for a saved preset.
    pub preset: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<VoiceSetup>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoPresets {
    pub enabled: bool,
    /// Preset for programs without a rule; `None` leaves the sound as it is.
    pub default: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_voice: Option<VoiceSetup>,
    pub rules: Vec<AppRule>,
}

/// Game/voice balance over the per-program volumes in the Windows mixer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatMix {
    pub enabled: bool,
    /// -1 = only game, 0 = both at full volume, 1 = only voice.
    pub balance: f32,
    /// Lower-case executable names of voice chat programs.
    pub voice_apps: Vec<String>,
    /// Lower the game while a voice chat program is making sound. Works with
    /// or without the balance.
    pub duck: bool,
    /// How much lower, 0..=1.
    pub duck_by: f32,
}

impl Default for ChatMix {
    fn default() -> Self {
        let apps = [
            "discord.exe",
            "kook.exe",
            "yy.exe",
            "qq.exe",
            "weixin.exe",
            "wechat.exe",
            "teamspeak.exe",
            "ts3client_win64.exe",
            "mumble.exe",
            "skype.exe",
            "zoom.exe",
            "ms-teams.exe",
        ];
        Self { enabled: false, balance: 0.0, voice_apps: apps.map(String::from).to_vec(), duck: false, duck_by: 0.5 }
    }
}

/// Switch the Windows default devices when the headset is turned off and on.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceSwitch {
    pub enabled: bool,
    /// Endpoint ids to use while the headset is off; `None` leaves that direction alone.
    pub output: Option<String>,
    pub input: Option<String>,
}

/// Global hotkeys, stored like `Ctrl+Alt+PageDown`; `None` = not set.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    pub enabled: bool,
    pub next_preset: Option<String>,
    pub prev_preset: Option<String>,
    pub toggle_surround: Option<String>,
    pub mix_voice: Option<String>,
    pub mix_game: Option<String>,
    pub toggle_mic: Option<String>,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            enabled: false,
            next_preset: Some("Ctrl+Alt+PageDown".into()),
            prev_preset: Some("Ctrl+Alt+PageUp".into()),
            toggle_surround: Some("Ctrl+Alt+Home".into()),
            mix_voice: None,
            mix_game: None,
            toggle_mic: Some("Ctrl+Alt+M".into()),
        }
    }
}

impl Hotkeys {
    /// Slot `i`, in the order of `hotkeys::Action::ALL`.
    pub fn slot(&mut self, i: usize) -> &mut Option<String> {
        match i {
            0 => &mut self.next_preset,
            1 => &mut self.prev_preset,
            2 => &mut self.toggle_surround,
            3 => &mut self.mix_voice,
            4 => &mut self.mix_game,
            _ => &mut self.toggle_mic,
        }
    }
}

/// A preset for each position of the headset's noise cancelling switch.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AncPresets {
    pub enabled: bool,
    /// Presets as in `AppRule::preset`; `None` leaves the sound as it is.
    pub on: Option<String>,
    pub off: Option<String>,
}

impl AncPresets {
    /// The preset for a switch that was just moved to `anc`.
    pub fn pick(&self, anc: bool) -> Option<&str> {
        let preset = if anc { &self.on } else { &self.off };
        preset.as_deref().filter(|_| self.enabled)
    }
}

/// Where the parametric EQ goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PeqOutput {
    /// Fitted to the headset's own 9-band EQ.
    #[default]
    Epos,
    /// Written exactly to Equalizer APO (the headset's EQ is set flat).
    EqApo,
}

/// The parametric EQ editor's bands and output.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PeqConfig {
    pub peq: eposctl::peq::Peq,
    pub output: PeqOutput,
}

/// What eposctl does when the H3PRO smart button is pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmartButton {
    #[default]
    Off,
    NextPreset,
    ToggleSurround,
    ToggleMic,
    PlayPause,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub lang: Lang,
    pub appearance: Appearance,
    pub close_to_tray: bool,
    pub restore_on_start: bool,
    pub battery_alerts: bool,
    /// Show on screen what a hotkey, the smart button or a program switch did.
    pub hints: bool,
    /// Play a tone when a hotkey or the smart button mutes the microphone.
    pub mute_tone: bool,
    /// Show the headset's name and battery when it connects.
    pub connect_card: bool,
    /// Pause music and videos when the headset is switched off.
    pub pause_on_off: bool,
    /// Look for new releases on GitHub.
    pub update_check: bool,
    /// The newest version already announced in a notification.
    pub update_told: Option<String>,
    /// Last measured battery drain in percent per hour, for the runtime estimate.
    pub battery_rate: Option<f32>,
    pub custom_presets: Vec<CustomPreset>,
    pub auto: AutoPresets,
    pub hotkeys: Hotkeys,
    pub smart_button: SmartButton,
    /// For two quick presses. While set, a single press acts a moment later.
    pub smart_button_double: SmartButton,
    pub anc_presets: AncPresets,
    pub device_switch: DeviceSwitch,
    pub chat_mix: ChatMix,
    pub peq: PeqConfig,
    pub last: Last,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            lang: Lang::Zh,
            appearance: Appearance::default(),
            close_to_tray: true,
            restore_on_start: true,
            battery_alerts: true,
            hints: true,
            mute_tone: true,
            connect_card: true,
            pause_on_off: true,
            update_check: true,
            update_told: None,
            battery_rate: None,
            custom_presets: Vec::new(),
            auto: AutoPresets::default(),
            hotkeys: Hotkeys::default(),
            smart_button: SmartButton::default(),
            smart_button_double: SmartButton::default(),
            anc_presets: AncPresets::default(),
            device_switch: DeviceSwitch::default(),
            chat_mix: ChatMix::default(),
            peq: PeqConfig::default(),
            last: Last::default(),
        }
    }
}

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("eposctl").join("config.json"))
}

impl Config {
    pub fn load() -> Self {
        path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(p) = path() else { return };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_vec_pretty(self) {
            // Write then rename so a crash never leaves a half-written file.
            let tmp = p.with_extension("json.tmp");
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
    }
}

/// Saves the config a moment after the last change, so a slider drag is one write.
#[derive(Default)]
pub struct Autosave {
    changed_at: Option<Instant>,
}

impl Autosave {
    const DELAY: Duration = Duration::from_millis(800);

    pub fn touch(&mut self) {
        self.changed_at = Some(Instant::now());
    }

    /// True once per batch of changes, when it is time to save.
    pub fn due(&mut self) -> bool {
        let due = self.changed_at.is_some_and(|t| t.elapsed() > Self::DELAY);
        if due {
            self.changed_at = None;
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preset(name: &str, g: f32) -> CustomPreset {
        CustomPreset { name: name.into(), sound: Sound { speaker_eq: [g; BANDS], reverb: 0.5, surround: true } }
    }

    #[test]
    fn presets_round_trip_and_merge() {
        let mine = vec![preset("Game", 1.0), preset("Voice", -2.0)];
        let json = export_presets(&mine);
        let back = parse_presets(&json).unwrap();
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].sound, mine[0].sound);

        let mut have = mine.clone();
        // Same name and sound: skipped. Same name, other sound: numbered.
        let added = merge_presets(&mut have, vec![preset("Game", 1.0), preset("Voice", 3.0), preset("New", 0.0)]);
        assert_eq!(added, 2);
        let names: Vec<_> = have.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Game", "Voice", "Voice (2)", "New"]);
    }

    #[test]
    fn rules_from_before_voice_setups_still_load() {
        let old = r#"{"enabled":true,"default":"flat","rules":[{"exe":"a.exe","preset":"music"}]}"#;
        let mut auto: AutoPresets = serde_json::from_str(old).unwrap();
        assert!(auto.enabled && auto.default_voice.is_none() && auto.rules[0].voice.is_none());

        auto.rules[0].voice = Some(VoiceSetup { sidetone: Some(40), ..Default::default() });
        let back: AutoPresets = serde_json::from_str(&serde_json::to_string(&auto).unwrap()).unwrap();
        assert_eq!(back.rules, auto.rules);
    }

    #[test]
    fn anc_presets_only_act_when_enabled() {
        let mut p = AncPresets { enabled: true, on: Some("music".into()), off: None };
        assert_eq!((p.pick(true), p.pick(false)), (Some("music"), None));
        p.enabled = false;
        assert_eq!(p.pick(true), None);
    }

    #[test]
    fn import_accepts_list_and_single_and_clamps() {
        let one = r#"{"name":"  Loud ","sound":{"speaker_eq":[99,0,0,0,0,0,0,0,-99],"reverb":7,"surround":false}}"#;
        let p = parse_presets(one).unwrap();
        assert_eq!(p[0].name, "Loud");
        assert_eq!(p[0].sound.speaker_eq[0], crate::eq::MAX_DB);
        assert_eq!(p[0].sound.speaker_eq[8], crate::eq::MIN_DB);
        assert_eq!(p[0].sound.reverb, 1.0);
        assert_eq!(parse_presets(&format!("[{one},{one}]")).unwrap().len(), 2);
        assert!(parse_presets("{\"presets\": 3}").is_err());
        assert!(
            parse_presets(r#"[{"name":"","sound":{"speaker_eq":[0,0,0,0,0,0,0,0,0],"reverb":0,"surround":false}}]"#)
                .unwrap()
                .is_empty()
        );
    }
}
