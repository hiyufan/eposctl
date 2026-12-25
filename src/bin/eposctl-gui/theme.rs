//! Shared typography, spacing and colors for the desktop UI.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Ui};
use serde::{Deserialize, Serialize};

pub const GAP: f32 = 16.0;
/// Added between cards, on top of the item spacing, to make `GAP`.
pub const CARD_SPACE: f32 = 8.0;
pub const SECTION_GAP: f32 = 24.0;
/// Buttons, fields and sliders.
pub const CONTROL_HEIGHT: f32 = 32.0;
/// A settings line with a control on the right.
pub const ROW_HEIGHT: f32 = 44.0;
pub const SIDEBAR_WIDTH: f32 = 204.0;
pub const CONTENT_WIDTH: f32 = 880.0;
/// Below this, cards that sit side by side are stacked.
pub const TWO_COLUMNS: f32 = 540.0;
/// Buttons and fields.
pub const R_SMALL: u8 = 8;
pub const R_CARD: u8 = 14;
/// Reaction to the pointer (hover, press).
pub const QUICK: f32 = 0.1;
/// Something opening, closing or appearing. Things that move use `motion`.
pub const MOVE: f32 = 0.22;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub fn apply(self, ctx: &egui::Context) {
        ctx.set_theme(match self {
            Self::System => egui::ThemePreference::System,
            Self::Light => egui::ThemePreference::Light,
            Self::Dark => egui::ThemePreference::Dark,
        });
    }
}

pub struct Palette {
    pub bg: Color32,
    pub sidebar: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub line: Color32,
    pub grid: Color32,
    pub text: Color32,
    pub secondary: Color32,
    pub subdued: Color32,
    /// Filled controls, under `on_accent`.
    pub accent: Color32,
    pub accent_hover: Color32,
    /// The accent as text, curves and outlines on `panel`.
    pub tint: Color32,
    pub accent_dim: Color32,
    pub on_accent: Color32,
    pub success: Color32,
    pub warn: Color32,
    pub danger: Color32,
    /// Under knobs and the selected segment.
    pub shadow: Color32,
    /// The selected segment of a segmented control.
    pub thumb: Color32,
    /// Off switches and slider rails.
    pub track: Color32,
    /// Battery and connection indicators (`success` is for text).
    pub good: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const LIGHT: Palette = Palette {
    bg: rgb(0xF5F5F7),
    sidebar: rgb(0xEAEAED),
    panel: rgb(0xFFFFFF),
    raised: rgb(0xEEEEF0),
    hover: rgb(0xE4E4E7),
    pressed: rgb(0xD8D8DC),
    line: rgb(0xE3E3E6),
    grid: rgb(0xF0F0F2),
    text: rgb(0x1D1D1F),
    secondary: rgb(0x5C5C61),
    subdued: rgb(0x6A6A6F),
    accent: rgb(0x0071E3),
    accent_hover: rgb(0x0066CC),
    tint: rgb(0x0066CC),
    accent_dim: rgb(0xE5F0FC),
    on_accent: rgb(0xFFFFFF),
    success: rgb(0x1B7A36),
    warn: rgb(0x9A4B00),
    danger: rgb(0xC9151E),
    shadow: Color32::from_black_alpha(46),
    thumb: rgb(0xFFFFFF),
    track: rgb(0xDCDCE0),
    good: rgb(0x34C759),
};

const DARK: Palette = Palette {
    bg: rgb(0x1C1C1E),
    sidebar: rgb(0x252528),
    panel: rgb(0x2A2A2D),
    raised: rgb(0x3A3A3E),
    hover: rgb(0x454549),
    pressed: rgb(0x515156),
    line: rgb(0x3B3B3F),
    grid: rgb(0x343438),
    text: rgb(0xF5F5F7),
    secondary: rgb(0xB4B4BA),
    subdued: rgb(0xA0A0A6),
    accent: rgb(0x0071E3),
    accent_hover: rgb(0x0066CC),
    tint: rgb(0x4DA6FF),
    accent_dim: rgb(0x1F3A57),
    on_accent: rgb(0xFFFFFF),
    success: rgb(0x4CD96F),
    warn: rgb(0xFFB454),
    danger: rgb(0xFF7B74),
    shadow: Color32::from_black_alpha(90),
    thumb: rgb(0x68686E),
    track: rgb(0x4A4A4F),
    good: rgb(0x30D158),
};

pub fn palette(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}

pub fn colors(ui: &Ui) -> &'static Palette {
    palette(ui.visuals().dark_mode)
}

/// Semibold face for headings and numbers.
pub fn strong() -> FontFamily {
    FontFamily::Name("strong".into())
}

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_strong(size: f32) -> FontId {
    FontId::new(size, strong())
}

fn load(defs: &mut FontDefinitions, key: &str, file: &str, index: u32) -> bool {
    let dir = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
    match std::fs::read(dir.join("Fonts").join(file)) {
        Ok(bytes) => {
            let mut fd = FontData::from_owned(bytes);
            fd.index = index;
            defs.font_data.insert(key.to_owned(), Arc::new(fd));
            true
        }
        Err(_) => false,
    }
}

/// Use a system display face with Microsoft YaHei for CJK fallback.
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    let mut regular = Vec::new();
    let mut bold = Vec::new();
    for (key, file, is_bold) in [
        ("sf-pro", "SF-Pro-Display-Regular.otf", false),
        ("segoe-variable", "SegUIVar.ttf", false),
        ("segoe", "segoeui.ttf", false),
        ("yahei", "msyh.ttc", false),
        ("sf-pro-semibold", "SF-Pro-Display-Semibold.otf", true),
        ("segoe-sb", "seguisb.ttf", true),
        ("yahei-b", "msyhbd.ttc", true),
    ] {
        if load(&mut defs, key, file, 0) {
            if is_bold { &mut bold } else { &mut regular }.push(key.to_owned());
        }
    }
    let builtin = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut prop = regular.clone();
    prop.extend(builtin.iter().cloned());
    let mut strong_list = bold;
    strong_list.extend(regular);
    strong_list.extend(builtin);
    let mut families = BTreeMap::new();
    families.insert(FontFamily::Proportional, prop);
    families.insert(strong(), strong_list);
    if let Some(mono) = defs.families.get(&FontFamily::Monospace) {
        families.insert(FontFamily::Monospace, mono.clone());
    }
    defs.families = families;
    ctx.set_fonts(defs);
}

fn visuals(theme: egui::Theme) -> egui::Visuals {
    let mut v = match theme {
        egui::Theme::Light => egui::Visuals::light(),
        egui::Theme::Dark => egui::Visuals::dark(),
    };
    let c = palette(v.dark_mode);
    v.window_fill = c.panel;
    v.panel_fill = c.bg;
    v.extreme_bg_color = c.raised;
    v.faint_bg_color = c.raised;
    v.window_corner_radius = CornerRadius::same(R_CARD);
    v.window_stroke = Stroke::new(1.0, c.line);
    v.selection.bg_fill = c.accent_dim;
    v.selection.stroke = Stroke::new(1.0, c.tint);
    v.hyperlink_color = c.tint;
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;

    let w = &mut v.widgets;
    let r = CornerRadius::same(R_SMALL);
    w.noninteractive.bg_fill = c.panel;
    w.noninteractive.weak_bg_fill = c.panel;
    w.noninteractive.bg_stroke = Stroke::new(1.0, c.line);
    w.noninteractive.fg_stroke = Stroke::new(1.0, c.text);
    w.noninteractive.corner_radius = r;

    w.inactive.bg_fill = c.raised;
    w.inactive.weak_bg_fill = c.raised;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.fg_stroke = Stroke::new(1.0, c.text);
    w.inactive.corner_radius = r;

    w.hovered.bg_fill = c.hover;
    w.hovered.weak_bg_fill = c.hover;
    w.hovered.bg_stroke = Stroke::NONE;
    w.hovered.fg_stroke = Stroke::new(1.5, c.text);
    w.hovered.corner_radius = r;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = c.pressed;
    w.active.weak_bg_fill = c.pressed;
    w.active.bg_stroke = Stroke::NONE;
    w.active.fg_stroke = Stroke::new(1.5, c.text);
    w.active.corner_radius = r;
    w.active.expansion = 0.0;

    w.open = w.active;
    v
}

/// Windows is set to show animations.
pub fn animations() -> bool {
    static ANIMATE: OnceLock<bool> = OnceLock::new();
    *ANIMATE.get_or_init(crate::window::animations_enabled)
}

/// `seconds`, or 0 when Windows is set to show no animations.
pub fn duration(seconds: f32) -> f32 {
    if animations() { seconds } else { 0.0 }
}

pub fn install_style(ctx: &egui::Context) {
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        ctx.set_visuals_of(theme, visuals(theme));
    }
    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Small, font(13.0)),
            (TextStyle::Body, font(14.0)),
            (TextStyle::Button, font(14.0)),
            (TextStyle::Heading, font_strong(19.0)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.slider_rail_height = 4.0;
        s.spacing.interact_size.y = CONTROL_HEIGHT;
        s.spacing.scroll.foreground_color = false;
        s.animation_time = duration(QUICK);
        s.interaction.selectable_labels = false;
    });
}

#[cfg(test)]
mod tests {
    use super::{Color32, DARK, LIGHT};

    fn luminance(c: Color32) -> f32 {
        let lin = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// 4.5:1 is the WCAG AA (and Apple HIG) minimum for text this size.
    #[test]
    fn text_is_readable_in_both_appearances() {
        for (name, p) in [("light", &LIGHT), ("dark", &DARK)] {
            let pairs = [
                ("text on panel", p.text, p.panel),
                ("text on sidebar", p.text, p.sidebar),
                ("text on a button", p.text, p.raised),
                ("text on a pressed button", p.text, p.pressed),
                ("secondary on panel", p.secondary, p.panel),
                ("secondary on background", p.secondary, p.bg),
                ("secondary on sidebar", p.secondary, p.sidebar),
                ("secondary on a segmented control", p.secondary, p.raised),
                ("subdued on panel", p.subdued, p.panel),
                ("tint on panel", p.tint, p.panel),
                ("tint on accent_dim", p.tint, p.accent_dim),
                ("on_accent", p.on_accent, p.accent),
                ("on_accent, hovered", p.on_accent, p.accent_hover),
                ("success", p.success, p.panel),
                ("warn", p.warn, p.panel),
                ("danger", p.danger, p.panel),
            ];
            for (what, fg, bg) in pairs {
                let ratio = contrast(fg, bg);
                assert!(ratio >= 4.5, "{name}: {what} is only {ratio:.2}:1");
            }
        }
    }
}
