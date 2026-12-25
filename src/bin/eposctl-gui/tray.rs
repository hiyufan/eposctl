//! System tray icon and menu. Event handlers only set flags and wake the UI;
//! the UI thread acts on them.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use eframe::egui;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::icons;
use crate::strings::Strings;

#[derive(Default)]
pub struct Flags {
    pub show: AtomicBool,
    pub quit: AtomicBool,
    pub toggle_surround: AtomicBool,
    pub toggle_mic: AtomicBool,
    pub preset: Mutex<Option<String>>,
}

impl Flags {
    pub fn take_show(&self) -> bool {
        self.show.swap(false, Ordering::Relaxed)
    }
    pub fn quit_requested(&self) -> bool {
        self.quit.load(Ordering::Relaxed)
    }
    pub fn take_toggle_surround(&self) -> bool {
        self.toggle_surround.swap(false, Ordering::Relaxed)
    }
    pub fn take_toggle_mic(&self) -> bool {
        self.toggle_mic.swap(false, Ordering::Relaxed)
    }
    pub fn take_preset(&self) -> Option<String> {
        self.preset.lock().unwrap().take()
    }
}

pub struct Tray {
    icon: TrayIcon,
    checks: Checks,
    /// States shown in the menu: surround (`None` = no APO channel) and mic mute
    /// (`None` = no microphone). `None` disables the item.
    surround: Option<bool>,
    muted: Option<bool>,
    /// What the icon shows: battery, connected, mic muted.
    state: (Option<u8>, bool, bool),
    tooltip: String,
}

/// The menu items with a check mark.
struct Checks {
    surround: CheckMenuItem,
    muted: CheckMenuItem,
}

fn check_item(id: &str, label: &str, state: Option<bool>) -> CheckMenuItem {
    CheckMenuItem::with_id(id, label, state.is_some(), state == Some(true), None)
}

/// Re-applied every time: muda flips the check itself when clicked.
fn show_check(item: &CheckMenuItem, state: Option<bool>) {
    item.set_enabled(state.is_some());
    item.set_checked(state == Some(true));
}

fn icon((battery, connected, muted): (Option<u8>, bool, bool)) -> Option<Icon> {
    Icon::from_rgba(icons::tray_bitmap(32, battery, connected, muted), 32, 32).ok()
}

/// Menu entries: (id, label). Preset ids are prefixed with `preset:`.
fn menu(s: &Strings, presets: &[(String, String)], surround: Option<bool>, muted: Option<bool>) -> (Menu, Checks) {
    let m = Menu::new();
    let _ = m.append(&MenuItem::with_id("show", s.tray_open, true, None));
    let _ = m.append(&PredefinedMenuItem::separator());
    for (id, label) in presets {
        let _ = m.append(&MenuItem::with_id(format!("preset:{id}"), label, true, None));
    }
    let _ = m.append(&PredefinedMenuItem::separator());
    let checks =
        Checks { surround: check_item("surround", s.surround, surround), muted: check_item("mic", s.mic_mute, muted) };
    let _ = m.append(&checks.surround);
    let _ = m.append(&checks.muted);
    let _ = m.append(&PredefinedMenuItem::separator());
    let _ = m.append(&MenuItem::with_id("quit", s.tray_quit, true, None));
    (m, checks)
}

impl Tray {
    pub fn new(ctx: &egui::Context, flags: Arc<Flags>, s: &Strings, presets: &[(String, String)]) -> Option<Self> {
        let (m, checks) = menu(s, presets, None, None);
        let state = (None, false, false);
        let icon = TrayIconBuilder::new()
            .with_icon(icon(state)?)
            .with_tooltip("eposctl")
            .with_menu(Box::new(m))
            .with_menu_on_left_click(false)
            .build()
            .ok()?;

        let (c, f) = (ctx.clone(), flags.clone());
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            let open = matches!(
                e,
                TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }
                    | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. }
            );
            if open {
                f.show.store(true, Ordering::Relaxed);
                c.request_repaint();
            }
        }));
        let (c, f) = (ctx.clone(), flags);
        MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
            let id = e.id().0.as_str();
            match id {
                "show" => f.show.store(true, Ordering::Relaxed),
                "quit" => f.quit.store(true, Ordering::Relaxed),
                "mic" => f.toggle_mic.store(true, Ordering::Relaxed),
                "surround" => f.toggle_surround.store(true, Ordering::Relaxed),
                _ => {
                    if let Some(p) = id.strip_prefix("preset:") {
                        *f.preset.lock().unwrap() = Some(p.to_owned());
                    }
                }
            }
            c.request_repaint();
        }));

        Some(Self { icon, checks, surround: None, muted: None, state, tooltip: String::new() })
    }

    pub fn set_menu(&mut self, s: &Strings, presets: &[(String, String)]) {
        let (m, checks) = menu(s, presets, self.surround, self.muted);
        self.icon.set_menu(Some(Box::new(m)));
        self.checks = checks;
    }

    /// Keep the menu's surround check in sync with the driver (`None` disables it).
    pub fn set_surround(&mut self, state: Option<bool>) {
        show_check(&self.checks.surround, state);
        self.surround = state;
    }

    /// The same for the microphone's mute check. The icon follows with `update`.
    pub fn set_muted(&mut self, state: Option<bool>) {
        show_check(&self.checks.muted, state);
        self.muted = state;
    }

    pub fn update(&mut self, battery: Option<u8>, connected: bool, tooltip: String) {
        let state = (battery, connected, self.muted == Some(true));
        if self.state != state {
            self.state = state;
            let _ = self.icon.set_icon(icon(state));
        }
        if self.tooltip != tooltip {
            let _ = self.icon.set_tooltip(Some(&tooltip));
            self.tooltip = tooltip;
        }
    }
}
