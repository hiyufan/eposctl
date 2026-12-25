//! What the window shows: navigation, header and one module per page or panel.

mod chat_mix;
mod device;
mod device_switch;
mod mic;
mod official;
mod parametric;
mod per_app;
mod preset_files;
mod settings;
mod shortcuts;
mod sound;

pub use settings::SettingsTab;

pub use chat_mix::mix_text;

use eframe::egui::{
    self, Align2, CornerRadius, Frame, Margin, Rect, RichText, Sense, Stroke, Ui, UiBuilder, pos2, vec2,
};

use super::App;
use crate::icons::{self, Icon};
use crate::motion;
use crate::strings::Strings;
use crate::theme;
use crate::widgets;
use crate::window;
use crate::worker::DevState;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Sound,
    Mic,
    Device,
    Settings,
}

impl Page {
    fn label(self, s: &Strings) -> &'static str {
        match self {
            Self::Sound => s.nav_sound,
            Self::Mic => s.nav_mic,
            Self::Device => s.nav_device,
            Self::Settings => s.nav_settings,
        }
    }

    /// For `EPOSCTL_PAGE` in debug builds; unknown names give the Sound page.
    #[cfg(debug_assertions)]
    pub fn from_name(name: &str) -> Self {
        match name {
            "mic" => Self::Mic,
            "device" => Self::Device,
            "settings" | "automation" | "data" => Self::Settings,
            _ => Self::Sound,
        }
    }
}

/// Normalise what the user typed into a lower-case executable file name.
fn exe_name(input: &str) -> Option<String> {
    let name = input.trim().trim_matches('"').rsplit(['\\', '/']).next()?.trim().to_lowercase();
    if name.is_empty() {
        return None;
    }
    Some(if name.contains('.') { name } else { format!("{name}.exe") })
}

/// A program-name field with an add button: the typed name, normalised, when
/// submitted. The field is cleared then.
fn exe_input(ui: &mut Ui, input: &mut String, hint: &str, button: &str) -> Option<String> {
    let exe = widgets::submit_field(ui, input, hint, button).as_deref().and_then(exe_name)?;
    input.clear();
    Some(exe)
}

impl App {
    /// The current page, scrollable.
    pub(super) fn page(&mut self, ui: &mut Ui, d: &DevState) {
        const SCROLL_GUTTER: i8 = 14;
        let mut viewport = ui.available_rect_before_wrap();
        viewport.max.x += f32::from(SCROLL_GUTTER);
        let area = egui::ScrollArea::vertical()
            .id_salt((self.view.page as u8, self.view.settings_tab as u8))
            .auto_shrink([false, false])
            .content_margin(Margin { right: SCROLL_GUTTER, ..Margin::ZERO });
        #[cfg(debug_assertions)]
        let area = match crate::debug::scroll() {
            Some(y) => area.vertical_scroll_offset(y),
            None => area,
        };
        ui.scope_builder(UiBuilder::new().max_rect(viewport), |ui| {
            area.show(ui, |ui| {
                // A new page fades in while rising into place.
                let entered = motion::entrance(ui, (self.view.page, self.view.settings_tab));
                ui.multiply_opacity(entered);
                ui.add_space(10.0 * (1.0 - entered));
                match self.view.page {
                    Page::Sound => self.page_sound(ui),
                    Page::Mic => self.page_mic(ui, d),
                    Page::Device => self.page_device(ui, d, entered),
                    Page::Settings => self.page_settings(ui),
                }
                ui.add_space(theme::SECTION_GAP);
            });
        });
    }

    fn go_to(&mut self, page: Page) {
        if self.view.page == Page::Mic && page != Page::Mic {
            self.mic_tools.close();
        }
        self.view.page = page;
        self.view.naming = None;
        self.view.recording = None;
        self.editor.stop_compare();
    }

    /// The navigation rail.
    pub(super) fn nav(&mut self, ui: &mut Ui, d: &DevState) {
        let s = self.s();
        let colors = theme::colors(ui);
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            let (mark, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
            ui.painter().image(
                self.brand.id(),
                mark,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
            ui.label(RichText::new("eposctl").font(theme::font_strong(17.0)).color(colors.text));
        });
        ui.add_space(theme::GAP);
        self.sidebar_device(ui, d);
        ui.add_space(theme::GAP);

        ui.spacing_mut().item_spacing.y = 2.0;
        let pages = [
            (Page::Sound, Icon::Sound),
            (Page::Mic, Icon::Mic),
            (Page::Device, Icon::Device),
            (Page::Settings, Icon::Settings),
        ];
        // One highlight that slides to the selected page.
        let index = pages.iter().position(|(p, _)| *p == self.view.page).unwrap_or_default();
        let at = motion::follow(ui, ui.scope_id().with("selected page"), index as f32, 1.0, false);
        let first = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), NAV_ROW_H));
        let highlight = first.translate(vec2(0.0, at * (NAV_ROW_H + 2.0)));
        ui.painter().rect_filled(highlight, CornerRadius::same(theme::R_SMALL), colors.pressed);
        for (page, icon) in pages {
            if nav_item(ui, icon, page.label(s), self.view.page == page) {
                self.go_to(page);
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.spacing_mut().interact_size.y = 18.0;
            let connected = self.editor.device().is_some();
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                widgets::dot(ui, if connected { colors.good } else { colors.subdued });
                let state = if connected { s.linked } else { s.apo_missing_short };
                widgets::desc(ui, &format!("{} · {state}", s.apo_channel));
            });
            if let Some(version) = self.updates.newer() {
                ui.add_space(8.0);
                let label = s.update_found.replace("{v}", &version.to_string());
                if widgets::update_pill(ui, &label).on_hover_text(s.update_get).clicked() {
                    window::open_url(&version.url());
                }
            }
        });
    }

    /// The page's title, with the tabs of the Settings page.
    pub(super) fn header(&mut self, ui: &mut Ui) {
        let s = self.s();
        let colors = theme::colors(ui);
        let page = self.view.page;
        let title = |ui: &mut Ui| {
            ui.set_min_height(36.0);
            ui.label(RichText::new(page.label(s)).font(theme::font_strong(26.0)).color(colors.text));
        };
        widgets::split_row(ui, title, |ui| {
            if page == Page::Settings {
                self.settings_tabs(ui);
            }
        });
    }

    /// The headset's name, link and battery, at the top of the sidebar.
    fn sidebar_device(&self, ui: &mut Ui, d: &DevState) {
        let s = self.s();
        let colors = theme::colors(ui);
        let (status, indicator) = link_status(d, s, colors);
        let frame = Frame::new()
            .fill(colors.panel)
            .corner_radius(CornerRadius::same(theme::R_CARD - 2))
            .inner_margin(Margin::symmetric(12, 10));
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 18.0;
            ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
            let name = RichText::new(d.product.as_deref().unwrap_or(s.headset));
            ui.add(egui::Label::new(name.font(theme::font_strong(14.0)).color(colors.text)).truncate());
            let left = |ui: &mut Ui| {
                widgets::dot(ui, indicator);
                ui.label(RichText::new(status).font(theme::font(12.0)).color(colors.secondary));
            };
            widgets::split_row(ui, left, |ui| {
                if let (true, Some(true), Some(b)) = (d.dongle, d.linked, d.battery) {
                    ui.label(RichText::new(format!("{b}%")).font(theme::font(12.0)).color(colors.secondary));
                    widgets::battery(ui, b);
                }
            });
        });
    }

    /// Placeholder while the EPOS driver's channel is not found.
    fn apo_missing(&self, ui: &mut Ui) {
        let s = self.s();
        let colors = theme::colors(ui);
        widgets::card(ui, |ui| {
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::same(12), colors.accent_dim);
                icons::paint(ui.painter(), r.shrink(12.0), Icon::Sound, colors.tint);
                ui.add_space(8.0);
                ui.vertical(|ui| apo_missing_text(ui, s));
            });
        });
    }
}

/// The link in words, and the colour of its indicator.
fn link_status(d: &DevState, s: &Strings, colors: &theme::Palette) -> (&'static str, egui::Color32) {
    match (d.dongle, d.linked) {
        (false, _) => (s.dongle_missing, colors.subdued),
        (true, Some(true)) => (s.linked, colors.good),
        (true, _) => (s.not_linked, colors.warn),
    }
}

fn apo_missing_text(ui: &mut Ui, s: &Strings) {
    widgets::heading(ui, s.apo_missing_title);
    widgets::desc(ui, s.apo_missing_body);
    ui.horizontal(|ui| {
        widgets::spinner(ui);
        widgets::desc(ui, s.apo_retrying);
    });
}

const NAV_ROW_H: f32 = 34.0;

/// One entry of the sidebar, over the highlight. True when clicked.
fn nav_item(ui: &mut Ui, icon: Icon, label: &str, selected: bool) -> bool {
    const R: u8 = theme::R_SMALL;
    let colors = theme::colors(ui);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), NAV_ROW_H), Sense::click());
    let hot = ui.ctx().animate_bool_responsive(resp.id, resp.hovered() && !selected);
    let chosen = ui.ctx().animate_bool_responsive(resp.id.with("chosen"), selected);
    let icon_color = colors.secondary.lerp_to_gamma(colors.tint, chosen);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(R), colors.pressed.gamma_multiply(hot * 0.5));
    if resp.has_focus() {
        let ring = Stroke::new(2.0, colors.tint.gamma_multiply(0.7));
        p.rect_stroke(rect.expand(1.0), CornerRadius::same(R + 1), ring, egui::StrokeKind::Outside);
    }
    let y = rect.center().y;
    icons::paint(p, Rect::from_center_size(pos2(rect.left() + 20.0, y), vec2(17.0, 17.0)), icon, icon_color);
    let font = if selected { theme::font_strong(14.0) } else { theme::font(14.0) };
    p.text(pos2(rect.left() + 38.0, y), Align2::LEFT_CENTER, label, font, colors.text);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::exe_name;

    #[test]
    fn exe_names_are_normalised() {
        assert_eq!(exe_name(" Valorant ").as_deref(), Some("valorant.exe"));
        assert_eq!(exe_name(r#""C:\Riot Games\VALORANT\Game.EXE""#).as_deref(), Some("game.exe"));
        assert_eq!(exe_name("D:/Games/cs2.exe").as_deref(), Some("cs2.exe"));
        assert_eq!(exe_name("   "), None);
    }
}
