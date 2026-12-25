//! Work done every frame, shown or not: tray and hotkey requests, the driver
//! connection, per-program presets, battery, metering, saving and closing.

use std::time::{Duration, Instant};

use eframe::egui::{self, ViewportCommand};
use eposctl::apo::DeviceId;
use eposctl::headset::H3PRO_DONGLE_PID;
use eposctl::hid::EPOS_VID;

use super::App;
use super::pages::Page;
use crate::autoswitch::{Next, Target};
use crate::catalog::PresetId;
use crate::config::SmartButton;
use crate::devswitch;
use crate::hotkeys::{self, Action, Combo};
use crate::media;
use crate::notify;
use crate::smart_button::Press;

impl App {
    pub(super) fn tick(&mut self, ctx: &egui::Context) {
        if self.flags.quit_requested() && !self.quitting {
            return self.quit(ctx);
        }
        if self.tray.is_some() {
            self.window.keep_hidden_at_start(ctx);
        }
        self.tray_requests(ctx);
        self.hotkey_requests(ctx);
        self.mixer.set(&self.cfg.chat_mix);

        self.connect();
        self.editor.sync(ctx.dragged_id().is_some());
        self.auto_switch(ctx);
        self.anc_switch();
        self.smart_button_requests(ctx);
        self.mic_mute.poll(Instant::now());
        self.headset_status();
        self.meter(ctx);
        self.look_for_update(ctx);

        if self.autosave.due() {
            self.cfg.save();
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            self.close(ctx);
        }
        // Keep polling the driver and config at a relaxed pace.
        ctx.request_repaint_after(Duration::from_millis(1000));
    }

    fn quit(&mut self, ctx: &egui::Context) {
        self.quitting = true;
        self.shut_down();
        self.tray = None; // remove the icon now rather than leaving a ghost
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    /// The window's close button: to the tray if enabled, else exit.
    fn close(&mut self, ctx: &egui::Context) {
        self.mic_tools.close();
        if self.cfg.close_to_tray && self.tray.is_some() {
            self.window.hide(ctx);
            self.editor.stop_compare();
            self.editor.set_metering(false);
        } else {
            self.cfg.save();
        }
    }

    fn tray_requests(&mut self, ctx: &egui::Context) {
        if self.flags.take_show() {
            self.window.show(ctx);
        }
        if self.flags.take_toggle_surround() {
            self.toggle_surround();
        }
        if self.flags.take_toggle_mic() {
            self.toggle_mic();
        }
        if let Some(id) = self.flags.take_preset().as_deref().and_then(PresetId::from_key) {
            self.connect();
            self.apply_preset(id);
        }
    }

    fn smart_button_requests(&mut self, ctx: &egui::Context) {
        let times = std::mem::take(&mut self.dev.lock().unwrap().smart_button_presses);
        let double = self.cfg.smart_button_double != SmartButton::Off;
        let now = Instant::now();
        for press in self.smart_button.poll(&times, double, now) {
            let action = match press {
                Press::Single => self.cfg.smart_button,
                Press::Double => self.cfg.smart_button_double,
            };
            self.smart_button_action(action);
        }
        if let Some(wait) = self.smart_button.wait(now) {
            ctx.request_repaint_after(wait);
        }
    }

    fn smart_button_action(&mut self, action: SmartButton) {
        let h3pro = DeviceId { vid: EPOS_VID, pid: H3PRO_DONGLE_PID };
        // These go through Windows; the other actions need the headset's driver.
        let windows = matches!(action, SmartButton::ToggleMic | SmartButton::PlayPause);
        if action == SmartButton::Off || !(windows || self.editor.device() == Some(h3pro)) {
            return;
        }
        // The official app also acts on the press. Leave it in charge while running.
        if self.official.busy() || eposctl::suite::status().app_running {
            return;
        }
        match action {
            SmartButton::Off => {}
            SmartButton::NextPreset => self.step_preset(1),
            SmartButton::ToggleSurround => self.toggle_surround(),
            SmartButton::ToggleMic => self.toggle_mic(),
            SmartButton::PlayPause => media::play_pause(),
        }
    }

    /// Follow the noise cancelling switch. The headset only reports its position
    /// when it is moved, so the first report after connecting counts as a move.
    fn anc_switch(&mut self) {
        let anc = self.dev.lock().unwrap().anc;
        if std::mem::replace(&mut self.anc, anc) == anc {
            return;
        }
        let rule = anc.and_then(|on| self.cfg.anc_presets.pick(on));
        let preset = rule.and_then(|rule| PresetId::from_rule(rule, &self.cfg.custom_presets));
        if let Some(id) = preset
            && self.apply_preset(id)
        {
            self.preset_hint(id);
        }
    }

    fn hotkey_requests(&mut self, ctx: &egui::Context) {
        if self.view.recording.is_some() && !ctx.input(|i| i.focused) {
            self.view.recording = None;
        }
        self.register_hotkeys();
        let fired = self.hotkeys.as_ref().map(super::super::hotkeys::Hotkeys::take_fired).unwrap_or_default();
        for a in fired {
            match a {
                Action::NextPreset => self.step_preset(1),
                Action::PrevPreset => self.step_preset(-1),
                Action::ToggleSurround => self.toggle_surround(),
                Action::MixVoice => self.nudge_mix(0.2),
                Action::MixGame => self.nudge_mix(-0.2),
                Action::ToggleMic => self.toggle_mic(),
            }
        }
    }

    /// Register the configured hotkeys; none while disabled or recording one.
    fn register_hotkeys(&mut self) {
        let hk = &mut self.cfg.hotkeys;
        let wanted = if hk.enabled && self.view.recording.is_none() {
            Action::ALL.map(|a| hk.slot(a.index()).as_deref().and_then(Combo::parse))
        } else {
            [None; hotkeys::N]
        };
        if let Some(h) = &mut self.hotkeys {
            h.set(wanted);
        }
    }

    fn auto_switch(&mut self, ctx: &egui::Context) {
        if !self.cfg.auto.enabled || self.editor.device().is_none() {
            return;
        }
        match self.auto.poll(&self.cfg.auto) {
            Next::Nothing => {}
            Next::WaitFor(wait) => ctx.request_repaint_after(wait),
            Next::Apply(target) => self.apply_target(target),
        }
    }

    /// Switch to what the program in front asks for, and say so on screen.
    fn apply_target(&mut self, target: Target) {
        let preset = target.preset.and_then(|rule| PresetId::from_rule(&rule, &self.cfg.custom_presets));
        let applied = preset.filter(|&id| self.apply_preset(id));
        let voice = target.voice.is_some();
        if let Some(v) = target.voice {
            self.apply_voice(&v);
        }
        match applied {
            Some(id) => self.preset_hint(id),
            None if voice => self.voice_hint(),
            None => {}
        }
    }

    /// Follow the headset's link and battery: default devices, the runtime
    /// estimate, low-battery warnings and the tray icon.
    fn headset_status(&mut self) {
        let d = self.dev.lock().unwrap().clone();
        let linked = d.linked == Some(true);
        let battery = d.battery.filter(|_| linked);

        if let Some(event) = self.follower.observe(d.linked) {
            self.headset_power(event);
        }
        if let Some(rate) = self.battery.observe(battery, Instant::now()) {
            self.cfg.battery_rate = Some(rate);
            self.mark_dirty();
        }
        let name = d.product.clone().unwrap_or_else(|| self.s().headset.to_owned());
        if let Some(b) = battery
            && self.low_battery.check(b)
        {
            self.warn_low_battery(&name, b);
        }
        self.greet(&name, battery);
        let tip = self.tray_tooltip(name, linked, battery);
        let surround = self.editor.settings().map(eposctl::apo::Settings::surround);
        if let Some(t) = &mut self.tray {
            t.set_surround(surround);
            t.set_muted(self.mic_mute.state());
            t.update(battery, linked, tip);
        }
    }

    /// Show the card for a headset that just connected, once its battery level
    /// is known or has taken too long.
    fn greet(&mut self, name: &str, battery: Option<u8>) {
        const PATIENCE: Duration = Duration::from_secs(5);
        let Some(since) = self.connected else { return };
        if battery.is_none() && since.elapsed() < PATIENCE {
            return;
        }
        self.connected = None;
        if !self.cfg.connect_card {
            return;
        }
        let s = self.s();
        let mut detail = s.linked.to_owned();
        if let Some(b) = battery {
            detail = format!("{detail} · {} {b}%", s.battery);
            if let Some(left) = self.battery_left(b) {
                detail = format!("{detail} · {left}");
            }
        }
        self.osd.show_headset(name, detail, battery);
    }

    fn headset_power(&mut self, event: devswitch::Event) {
        self.connected = (event == devswitch::Event::On).then(Instant::now);
        let pause = self.cfg.pause_on_off && event == devswitch::Event::Off { was_on: true };
        let switch = self.cfg.device_switch.enabled.then(|| self.cfg.device_switch.clone());
        if pause || switch.is_some() {
            // On a thread of its own: COM work must not touch the UI thread's apartment.
            std::thread::spawn(move || {
                // Before the default device moves on: it tells whether the headset was in use.
                if pause && media::plays_on_headset() {
                    let _ = media::pause_all();
                }
                if let Some(cfg) = switch {
                    devswitch::apply(event, &cfg);
                }
            });
        }
        // A rule applied while the headset was off could not reach it.
        if event == devswitch::Event::On
            && self.cfg.auto.enabled
            && let Some(v) = self.auto.voice().cloned()
        {
            self.send_voice(&v);
        }
    }

    /// Check for a release once a day and announce each new one once.
    fn look_for_update(&mut self, ctx: &egui::Context) {
        self.updates.poll();
        if !self.cfg.update_check {
            return;
        }
        if self.updates.due() {
            self.updates.check(ctx);
        }
        let Some(version) = self.updates.newer().map(|v| v.to_string()) else { return };
        if self.cfg.update_told.as_ref() != Some(&version) {
            let s = self.s();
            let _ = notify::toast(&s.update_found.replace("{v}", &version), s.update_toast_body);
            self.cfg.update_told = Some(version);
            self.mark_dirty();
        }
    }

    fn warn_low_battery(&self, name: &str, percent: u8) {
        if self.cfg.battery_alerts {
            let s = self.s();
            let body = s.low_battery_body.replace("{name}", name).replace("{pct}", &percent.to_string());
            let _ = notify::toast(s.low_battery_title, &body);
        }
    }

    fn tray_tooltip(&self, name: String, linked: bool, battery: Option<u8>) -> String {
        let s = self.s();
        let mut tip = match (linked, battery) {
            (true, Some(b)) => match self.battery_left(b) {
                Some(left) => format!("{name}\n{} {b}% ({left})", s.tray_battery),
                None => format!("{name}\n{} {b}%", s.tray_battery),
            },
            (true, None) => name,
            _ => format!("{name}\n{}", s.tray_no_headset),
        };
        if self.mic_mute.state() == Some(true) {
            tip = format!("{tip}\n{}", s.mic_muted);
        }
        tip
    }

    /// Mic capture and the APO spectrum run while the Mic page is on screen.
    fn meter(&mut self, ctx: &egui::Context) {
        let wanted = self.view.page == Page::Mic && self.window.is_shown(ctx) && !self.quitting;
        self.mic_tools.tick(ctx, wanted);
        self.editor.set_metering(wanted);
        if !wanted || !self.editor.is_metering() {
            return;
        }
        if let Some(raw) = self.editor.meters() {
            let dt = ctx.input(|i| i.stable_dt).min(0.1);
            self.meters.update(&raw, dt);
        }
        ctx.request_repaint_after(Duration::from_millis(33));
    }
}
