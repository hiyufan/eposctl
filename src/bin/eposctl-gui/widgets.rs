//! Cards and controls shared by the desktop pages.

use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Key, Layout, Margin, Rect, Response, RichText, Sense, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

use crate::motion;
use crate::theme;

/// The surface used for grouped controls.
pub fn panel(ui: &Ui) -> Frame {
    let colors = theme::colors(ui);
    Frame::new()
        .fill(colors.panel)
        .shadow(egui::epaint::Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(14) })
        .corner_radius(CornerRadius::same(theme::R_CARD))
        .inner_margin(Margin::symmetric(20, 16))
}

/// A `panel` spanning the available width.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    panel(ui)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Which card of a `card_pair` is being filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// Two cards side by side and equally tall, the right one `right` wide; one
/// above the other when there is no room. `add` is called for each.
pub fn card_pair(ui: &mut Ui, right: f32, mut add: impl FnMut(Side, &mut Ui)) {
    let full = ui.available_rect_before_wrap();
    if full.width() < theme::TWO_COLUMNS {
        card(ui, |ui| add(Side::Left, ui));
        ui.add_space(theme::CARD_SPACE);
        card(ui, |ui| add(Side::Right, ui));
        return;
    }
    let split = full.right() - right;
    let id = ui.next_auto_id().with("card_pair");
    // Contents set the height, so the shorter card learns it a pass later.
    let shared: f32 = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let mut tallest = 0.0f32;
    let mut used = Rect::NOTHING;
    for (side, x) in [(Side::Left, full.left()..=split - theme::GAP), (Side::Right, split..=full.right())] {
        let rect = Rect::from_x_y_ranges(x, full.y_range());
        let mut column = ui.new_child(egui::UiBuilder::new().id_salt((id, side == Side::Left)).max_rect(rect));
        card(&mut column, |ui| {
            add(side, ui);
            tallest = tallest.max(ui.min_rect().height());
            ui.expand_to_include_y(ui.min_rect().top() + shared);
        });
        used |= column.min_rect();
    }
    if (tallest - shared).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, tallest));
        if shared == 0.0 {
            // First time here: lay out again now, so uneven cards are never seen.
            ui.ctx().request_discard("card_pair height");
        } else {
            // Contents that unfold change it every frame; one frame late is fine.
            ui.ctx().request_repaint();
        }
    }
    ui.advance_cursor_after_rect(used);
}

/// `left` on the left; `right` laid out from the right edge, vertically centred.
pub fn split_row<R>(ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        left(ui);
        ui.with_layout(Layout::right_to_left(Align::Center), right).inner
    })
    .inner
}

/// A heading with actions on the right, at the top of a panel.
pub fn heading_row<R>(ui: &mut Ui, title: &str, actions: impl FnOnce(&mut Ui) -> R) -> R {
    split_row(ui, |ui| heading(ui, title), actions)
}

/// A settings line: a label with a control on the right.
pub fn labeled_row<R>(ui: &mut Ui, label: &str, control: impl FnOnce(&mut Ui) -> R) -> R {
    let colors = theme::colors(ui);
    let left = |ui: &mut Ui| {
        ui.set_min_height(theme::ROW_HEIGHT);
        ui.label(RichText::new(label).color(colors.text));
    };
    split_row(ui, left, control)
}

/// Title and description with a switch on the right. True when toggled.
pub fn setting_row(ui: &mut Ui, title: &str, desc_text: &str, on: &mut bool, strong: bool) -> bool {
    let colors = theme::colors(ui);
    let left = |ui: &mut Ui| {
        ui.vertical(|ui| {
            ui.set_max_width(ui.available_width() - 70.0);
            if strong {
                heading(ui, title);
            } else {
                ui.label(RichText::new(title).color(colors.text));
            }
            desc(ui, desc_text);
        });
    };
    split_row(ui, left, |ui| switch(ui, on, true).changed())
}

/// A divider with space above and below.
pub fn spaced_divider(ui: &mut Ui, above: f32, below: f32) {
    ui.add_space(above);
    divider(ui);
    ui.add_space(below);
}

/// Single-line text field in the suite's style.
pub fn text_field<'a>(text: &'a mut String, hint: &'a str, width: f32) -> egui::TextEdit<'a> {
    egui::TextEdit::singleline(text).hint_text(hint).desired_width(width).margin(Margin::symmetric(10, 6))
}

/// A text field with an "add" button. Returns the text when it is submitted
/// (button or Enter); the caller clears the field if it accepts it.
pub fn submit_field(ui: &mut Ui, text: &mut String, hint: &str, button: &str) -> Option<String> {
    ui.horizontal(|ui| {
        let te = ui.add(text_field(text, hint, 240.0));
        let enter = te.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        (primary(ui, button).clicked() || enter).then(|| text.clone())
    })
    .inner
}

/// The result of an action, shown under the control that started it.
#[derive(Clone, Debug)]
pub struct Notice {
    text: String,
    ok: bool,
}

impl Notice {
    pub fn ok(text: impl Into<String>) -> Self {
        Self { text: text.into(), ok: true }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self { text: text.into(), ok: false }
    }

    pub fn show(&self, ui: &mut Ui) {
        let colors = theme::colors(ui);
        let color = if self.ok { colors.success } else { colors.danger };
        ui.label(RichText::new(&self.text).font(theme::font(13.0)).color(color));
    }
}

/// How a button looks while the pointer is on it: the fill (`rest`, eased to
/// `hover`, then `pressed` as soon as the button goes down) and its rectangle,
/// which shrinks slightly under the press.
fn button_look(ui: &Ui, resp: &Response, rect: Rect, [rest, hover, pressed]: [Color32; 3]) -> (Rect, Color32) {
    let ctx = ui.ctx();
    let hot = ctx.animate_bool_responsive(resp.id.with("hot"), resp.enabled() && resp.hovered());
    let down = ctx.animate_bool_responsive(resp.id.with("down"), resp.is_pointer_button_down_on());
    let fill = rest.lerp_to_gamma(hover, hot).lerp_to_gamma(pressed, down);
    (rect.shrink2(rect.size() * 0.015 * down), fill)
}

fn pointing_hand(ui: &Ui, resp: &Response) {
    if resp.enabled() && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

/// The soft shadow under something that sits on top of a track.
fn lift(ui: &Ui, rect: Rect, radius: u8) {
    let shadow = egui::epaint::Shadow { offset: [0, 1], blur: 4, spread: 0, color: theme::colors(ui).shadow };
    ui.painter().add(shadow.as_shape(rect, CornerRadius::same(radius)));
}

/// Round white knob of a switch or slider.
fn knob(ui: &Ui, centre: egui::Pos2, radius: f32, color: Color32) {
    lift(ui, Rect::from_center_size(centre, vec2(radius, radius) * 2.0), radius as u8);
    let edge = Stroke::new(0.5, Color32::from_black_alpha(40));
    ui.painter().circle(centre, radius, color, edge);
}

/// `list_row` with a menu: on the three dots that take the check mark's place
/// under the pointer, while the caller puts
/// the same one on a right click.
pub fn list_row_menu(ui: &mut Ui, text: &str, selected: bool, menu: impl FnOnce(&mut Ui)) -> Response {
    let rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), LIST_ROW_H));
    let dots = Rect::from_center_size(pos2(rect.right() - 6.0, rect.center().y), vec2(28.0, LIST_ROW_H));
    let id = ui.scope_id().with(("row menu", rect.top() as i32));
    let used = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or_default();
    let show = used || ui.rect_contains_pointer(rect.union(dots));
    let row = list_row_marked(ui, text, selected, selected && !show);
    let button = ui.interact(dots, id, Sense::click());
    if show {
        let colors = theme::colors(ui);
        let color = if button.hovered() { colors.text } else { colors.secondary };
        paint_dots(ui, dots.center(), color);
        pointing_hand(ui, &button);
    }
    let on_button = egui::Popup::menu(&button).show(|ui| menu_contents(ui, menu));
    // Stay visible while the menu is open or the keyboard is on it.
    let used = on_button.is_some() || button.has_focus();
    ui.data_mut(|d| d.insert_temp(id, used));
    row
}

/// A line of a pick-one list, with a check mark on the current choice.
pub fn list_row(ui: &mut Ui, text: &str, selected: bool) -> Response {
    list_row_marked(ui, text, selected, selected)
}

fn list_row_marked(ui: &mut Ui, text: &str, selected: bool, mark: bool) -> Response {
    let colors = theme::colors(ui);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), LIST_ROW_H), Sense::click());
    // Text lines up with the captions; the highlight reaches past it.
    let row = rect.expand2(vec2(10.0, 0.0));
    let chosen = ui.ctx().animate_bool_responsive(resp.id.with("chosen"), selected);
    let rest = colors.panel.lerp_to_gamma(colors.accent_dim, chosen);
    let on = colors.raised.lerp_to_gamma(colors.accent_dim, chosen);
    let (visual, fill) = button_look(ui, &resp, row, [rest, on, colors.hover]);
    ui.painter().rect_filled(visual, CornerRadius::same(theme::R_SMALL), fill);
    let fg = if selected { colors.tint } else { colors.text };
    let width = rect.width() - 20.0;
    let galley = RichText::new(text).font(theme::font(14.0));
    let galley = egui::WidgetText::from(galley).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        width,
        egui::TextStyle::Body,
    );
    ui.painter().galley(pos2(rect.left(), rect.center().y - galley.size().y / 2.0), galley, fg);
    // The check mark is drawn stroke by stroke, like a pen would.
    let pen = ui.ctx().animate_bool_with_time(resp.id.with("mark"), mark, theme::duration(theme::MOVE));
    if mark && pen > 0.0 {
        let c = pos2(rect.right() - 6.0, rect.center().y);
        let [start, corner, end] = [vec2(-5.0, 0.0), vec2(-1.5, 3.5), vec2(5.0, -4.0)].map(|v| c + v);
        let mut mark = vec![start, start.lerp(corner, (pen * 3.0).min(1.0))];
        if pen > 1.0 / 3.0 {
            mark.push(corner.lerp(end, (pen * 3.0 - 1.0) / 2.0));
        }
        ui.painter().line(mark, Stroke::new(1.8, colors.tint));
    }
    focus_ring(ui, &resp, row, theme::R_SMALL);
    pointing_hand(ui, &resp);
    resp
}

pub const LIST_ROW_H: f32 = 30.0;

/// Small grey caption above part of a list.
pub fn caption(ui: &mut Ui, text: &str) {
    let color = theme::colors(ui).subdued;
    ui.label(RichText::new(text).font(theme::font(12.0)).color(color));
}

/// A line that opens and closes the details below it.
pub fn disclosure(ui: &mut Ui, text: &str, open: &mut bool) {
    let colors = theme::colors(ui);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), LIST_ROW_H), Sense::click());
    if resp.clicked() {
        *open = !*open;
    }
    let fg = if resp.hovered() { colors.text } else { colors.secondary };
    let font = theme::font(13.0);
    ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, text, font, fg);
    // Points right when closed and turns down when open.
    let turn =
        egui::emath::Rot2::from_angle(ui.ctx().animate_bool_responsive(resp.id, *open) * std::f32::consts::FRAC_PI_2);
    let c = pos2(rect.right() - 6.0, rect.center().y);
    let mark = [vec2(-2.0, -4.0), vec2(2.0, 0.0), vec2(-2.0, 4.0)].map(|v| c + turn * v);
    ui.painter().line(mark.to_vec(), Stroke::new(1.5, fg));
    focus_ring(ui, &resp, rect, theme::R_SMALL);
    pointing_hand(ui, &resp);
}

/// Square button with three dots that opens a menu of less common actions.
pub fn more_menu(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let colors = theme::colors(ui);
    let (rect, resp) = ui.allocate_exact_size(vec2(1.0, 1.0) * theme::CONTROL_HEIGHT, Sense::click());
    let (visual, fill) = button_look(ui, &resp, rect, [colors.raised, colors.hover, colors.pressed]);
    ui.painter().rect_filled(visual, CornerRadius::same(theme::R_SMALL), fill);
    paint_dots(ui, rect.center(), colors.text);
    focus_ring(ui, &resp, rect, theme::R_SMALL);
    pointing_hand(ui, &resp);
    egui::Popup::menu(&resp).show(|ui| menu_contents(ui, add));
}

fn paint_dots(ui: &Ui, centre: egui::Pos2, color: Color32) {
    for dx in [-5.0, 0.0, 5.0] {
        ui.painter().circle_filled(centre + vec2(dx, 0.0), 1.5, color);
    }
}

fn menu_contents(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.set_min_width(140.0);
    add(ui);
}

/// Lightweight action button for secondary controls.
pub fn ghost(ui: &mut Ui, text: &str) -> Response {
    ghost_toggle(ui, text, true, false)
}

/// `ghost` with an enabled state and an "on" state (accent tint).
pub fn ghost_toggle(ui: &mut Ui, text: &str, enabled: bool, on: bool) -> Response {
    let colors = theme::colors(ui);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), theme::font(13.0), Color32::PLACEHOLDER);
    let size = vec2((galley.size().x + 24.0).max(theme::CONTROL_HEIGHT), theme::CONTROL_HEIGHT);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let (fills, fg) = if !enabled {
        ([colors.raised.gamma_multiply(0.6); 3], colors.panel.lerp_to_gamma(colors.subdued, 0.65))
    } else if on {
        ([colors.accent_dim; 3], colors.tint)
    } else {
        ([colors.raised, colors.hover, colors.pressed], colors.text)
    };
    let (visual, fill) = button_look(ui, &resp, rect, fills);
    ui.painter().rect_filled(visual, CornerRadius::same(theme::R_SMALL), fill);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    focus_ring(ui, &resp, rect, theme::R_SMALL);
    if enabled {
        pointing_hand(ui, &resp);
    }
    resp
}

/// A full-width notice in the sidebar that can be clicked.
pub fn update_pill(ui: &mut Ui, text: &str) -> Response {
    let colors = theme::colors(ui);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), theme::CONTROL_HEIGHT), Sense::click());
    let hover = colors.accent_dim.lerp_to_gamma(colors.tint, 0.12);
    let (visual, fill) = button_look(ui, &resp, rect, [colors.accent_dim, hover, hover]);
    ui.painter().rect_filled(visual, CornerRadius::same(theme::R_SMALL), fill);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, theme::font(13.0), colors.tint);
    focus_ring(ui, &resp, rect, theme::R_SMALL);
    pointing_hand(ui, &resp);
    resp
}

/// Filled accent button for the primary action in a small form.
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    primary_enabled(ui, text, true)
}

pub fn primary_enabled(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    if !enabled {
        return ghost_toggle(ui, text, false, false);
    }
    let colors = theme::colors(ui);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), theme::font_strong(13.0), colors.on_accent);
    let size = vec2(galley.size().x + 28.0, theme::CONTROL_HEIGHT);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (visual, fill) = button_look(ui, &resp, rect, [colors.accent, colors.accent_hover, colors.accent_hover]);
    ui.painter().rect_filled(visual, CornerRadius::same(theme::R_SMALL), fill);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, colors.on_accent);
    focus_ring(ui, &resp, rect, theme::R_SMALL);
    pointing_hand(ui, &resp);
    resp
}

/// One choice of a `segmented` control.
pub struct Segment<'a, T> {
    value: T,
    label: &'a str,
    /// Why it cannot be picked; `None` = it can.
    unavailable: Option<&'a str>,
}

impl<'a, T> Segment<'a, T> {
    pub fn new(value: T, label: &'a str) -> Self {
        Self { value, label, unavailable: None }
    }

    /// Cannot be picked unless `available`; `why` is shown on hover.
    pub fn available(mut self, available: bool, why: &'a str) -> Self {
        self.unavailable = (!available).then_some(why);
        self
    }
}

/// A single choice from a few closely related options, all equally wide.
/// Returns the option picked, if it is not the current one.
pub fn segmented<T: Copy + PartialEq>(ui: &mut Ui, current: T, segments: &[Segment<'_, T>]) -> Option<T> {
    const INSET: f32 = 2.0;
    let colors = theme::colors(ui);
    let galleys: Vec<_> = segments
        .iter()
        .map(|s| ui.painter().layout_no_wrap(s.label.to_owned(), theme::font(13.0), Color32::PLACEHOLDER))
        .collect();
    let width = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max).ceil() + 28.0;
    let size = vec2(width * segments.len() as f32 + INSET * 2.0, theme::CONTROL_HEIGHT);
    let (rect, group) = ui.allocate_exact_size(size, Sense::hover());
    let cell = |i: f32| {
        Rect::from_min_size(rect.min + vec2(INSET + width * i, INSET), vec2(width, rect.height() - INSET * 2.0))
    };
    ui.painter().rect_filled(rect, CornerRadius::same(theme::R_SMALL), colors.raised);
    let selected = segments.iter().position(|s| s.value == current);
    if let Some(i) = selected {
        // The selection slides to its new place instead of jumping.
        let thumb = cell(motion::follow(ui, group.id.with("thumb"), i as f32, 1.0, false));
        lift(ui, thumb, theme::R_SMALL - 2);
        ui.painter().rect_filled(thumb, CornerRadius::same(theme::R_SMALL - 2), colors.thumb);
    }
    let mut picked = None;
    for (i, (segment, galley)) in segments.iter().zip(galleys).enumerate() {
        let sense = if segment.unavailable.is_some() { Sense::hover() } else { Sense::click() };
        let mut resp = ui.interact(cell(i as f32), group.id.with(i), sense);
        let fg = if segment.unavailable.is_some() {
            colors.panel.lerp_to_gamma(colors.subdued, 0.65)
        } else if selected == Some(i) || resp.hovered() {
            colors.text
        } else {
            colors.secondary
        };
        ui.painter().galley(resp.rect.center() - galley.size() / 2.0, galley, fg);
        focus_ring(ui, &resp, resp.rect, theme::R_SMALL - 2);
        if let Some(why) = segment.unavailable {
            resp = resp.on_hover_text(why);
        } else {
            pointing_hand(ui, &resp);
        }
        if resp.clicked() && selected != Some(i) {
            picked = Some(segment.value);
        }
    }
    picked
}

fn focus_ring(ui: &Ui, resp: &Response, rect: Rect, r: u8) {
    let colors = theme::colors(ui);
    if resp.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            CornerRadius::same(r + 2),
            Stroke::new(2.0, colors.tint.gamma_multiply(0.7)),
            StrokeKind::Outside,
        );
    }
}

/// On/off switch. Returns a response that is `changed()` when toggled.
pub fn switch(ui: &mut Ui, on: &mut bool, enabled: bool) -> Response {
    let colors = theme::colors(ui);
    let size = vec2(42.0, theme::CONTROL_HEIGHT);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, mut resp) = ui.allocate_exact_size(size, sense);
    if enabled && resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = motion::follow(ui, resp.id.with("on"), f32::from(u8::from(*on)), 1.0, false).clamp(0.0, 1.0);
    let pill = Rect::from_center_size(rect.center(), vec2(42.0, 25.0));
    let track = if enabled { colors.track.lerp_to_gamma(colors.accent, t) } else { colors.raised };
    ui.painter().rect_filled(pill, CornerRadius::same(13), track);
    // Pressed, the knob stretches towards the side it is about to move to.
    let press = ui.ctx().animate_bool_responsive(resp.id.with("press"), resp.is_pointer_button_down_on());
    let size = vec2(21.0 + 5.0 * press, 21.0);
    let x = egui::lerp((pill.left() + 2.0 + size.x / 2.0)..=(pill.right() - 2.0 - size.x / 2.0), t);
    let knob = Rect::from_center_size(pos2(x, pill.center().y), size);
    lift(ui, knob, 10);
    let edge = Stroke::new(0.5, Color32::from_black_alpha(40));
    let fill = if enabled { Color32::WHITE } else { colors.panel };
    ui.painter().rect(knob, CornerRadius::same(10), fill, edge, StrokeKind::Middle);
    focus_ring(ui, &resp, pill, 13);
    if enabled {
        pointing_hand(ui, &resp);
    }
    resp
}

/// Horizontal slider over 0..=1 with an accent fill. Arrow keys step 1%.
pub fn slider(ui: &mut Ui, value: &mut f32, enabled: bool) -> Response {
    slider_from(ui, value, 0.0, enabled)
}

/// `slider` whose fill starts at `origin`: 0.5 for a balance.
pub fn slider_from(ui: &mut Ui, value: &mut f32, origin: f32, enabled: bool) -> Response {
    const KNOB: f32 = 10.0;
    let colors = theme::colors(ui);
    let sense = if enabled { Sense::click_and_drag() } else { Sense::hover() };
    let (rect, mut resp) = ui.allocate_exact_size(vec2(ui.available_width(), theme::CONTROL_HEIGHT), sense);
    let rail = Rect::from_center_size(rect.center(), vec2(rect.width() - KNOB * 2.0, 4.0));
    if enabled && slider_input(ui, &resp, rail, value) {
        resp.mark_changed();
    }
    let x_of = |v: f32| egui::lerp(rail.left()..=rail.right(), v.clamp(0.0, 1.0));
    // Under the pointer the knob follows exactly; a preset makes it glide.
    let held = resp.dragged() || resp.is_pointer_button_down_on();
    let shown = motion::follow(ui, resp.id.with("value"), *value, 1.0, held);
    let (x, from) = (x_of(shown), x_of(origin));
    let full = Rect::from_x_y_ranges(rect.x_range(), rail.y_range());
    ui.painter().rect_filled(full, CornerRadius::same(2), if enabled { colors.track } else { colors.raised });
    if enabled {
        // A fill from the start covers the rail's rounded end too.
        let from = if origin <= 0.0 { full.left() } else { from };
        let fill = Rect::from_x_y_ranges(from.min(x)..=from.max(x), rail.y_range());
        ui.painter().rect_filled(fill, CornerRadius::same(2), colors.accent);
    }
    let grow = ui.ctx().animate_bool_responsive(resp.id.with("grow"), enabled && held);
    let centre = pos2(x, rail.center().y);
    knob(ui, centre, KNOB + grow, if enabled { Color32::WHITE } else { colors.thumb });
    if resp.has_focus() {
        ui.painter().circle_stroke(centre, KNOB + 3.0, Stroke::new(2.0, colors.tint.gamma_multiply(0.6)));
    }
    resp
}

/// Pointer and arrow keys on a slider. True if they changed `value`.
fn slider_input(ui: &Ui, resp: &Response, rail: Rect, value: &mut f32) -> bool {
    let before = *value;
    if let Some(p) = resp.interact_pointer_pos() {
        if resp.dragged() || resp.clicked() {
            let v = egui::remap_clamp(p.x, rail.left()..=rail.right(), 0.0..=1.0);
            *value = (v * 100.0).round() / 100.0;
        }
        resp.request_focus();
    }
    if resp.has_focus() {
        let (l, r) = ui.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
        if l != r {
            let step = if r { 0.01 } else { -0.01 };
            *value = ((*value + step) * 100.0).round().clamp(0.0, 100.0) / 100.0;
        }
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(resp.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() });
        });
    }
    *value != before
}

/// Small label and value above a slider that belongs to the card's heading.
pub fn value_row(ui: &mut Ui, label: &str, value: &str) {
    let color = theme::colors(ui).secondary;
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 18.0;
        let text = |t: &str| RichText::new(t).font(theme::font(13.0)).color(color);
        split_row(ui, |ui| _ = ui.label(text(label)), |ui| _ = ui.label(text(value)));
    });
}

/// Title on the left, optional right-aligned value, used above a slider.
pub fn row_title(ui: &mut Ui, title: &str, value: Option<String>, enabled: bool) {
    let colors = theme::colors(ui);
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 22.0;
        let title_color = if enabled { colors.text } else { colors.secondary };
        let label = RichText::new(title).font(theme::font_strong(16.0)).color(title_color);
        if let Some(v) = value {
            let value_color = if enabled { colors.secondary } else { colors.subdued };
            split_row(
                ui,
                |ui| {
                    ui.label(label);
                },
                |ui| {
                    ui.label(RichText::new(v).font(theme::font(14.0)).color(value_color));
                },
            );
        } else {
            ui.set_min_height(22.0);
            ui.label(label);
        }
    });
}

pub fn desc(ui: &mut Ui, text: &str) {
    let colors = theme::colors(ui);
    ui.label(egui::RichText::new(text).font(theme::font(13.0)).color(colors.secondary));
}

/// Battery glyph with level fill; colour warns when low.
pub fn battery(ui: &mut Ui, level: u8) {
    let colors = theme::colors(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(28.0, 14.0), Sense::hover());
    let body = Rect::from_min_size(rect.min, vec2(25.0, 14.0));
    let p = ui.painter();
    p.rect_stroke(body, CornerRadius::same(3), Stroke::new(1.2, colors.secondary), StrokeKind::Inside);
    p.rect_filled(
        Rect::from_min_size(pos2(body.right() + 1.0, body.center().y - 3.0), vec2(2.0, 6.0)),
        CornerRadius::same(1),
        colors.secondary,
    );
    let color = match level {
        0..=10 => colors.danger,
        11..=20 => colors.warn,
        _ => colors.good,
    };
    let inner = body.shrink(2.5);
    let w = inner.width() * level.min(100) as f32 / 100.0;
    p.rect_filled(Rect::from_min_size(inner.min, vec2(w.max(1.0), inner.height())), CornerRadius::same(1), color);
}

/// Status dot.
pub fn dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
}

/// Thin divider spanning the available width.
pub fn divider(ui: &mut Ui) {
    let colors = theme::colors(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([rect.left_center(), rect.right_center()], Stroke::new(1.0, colors.line));
}

/// Label/value line for the device page.
pub fn info_row(ui: &mut Ui, label: &str, value: &str, value_color: Color32) {
    let colors = theme::colors(ui);
    ui.horizontal(|ui| {
        ui.set_min_height(36.0);
        ui.label(egui::RichText::new(label).color(colors.secondary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).color(value_color));
        });
    });
}

/// Small rotating arc used while waiting.
pub fn spinner(ui: &mut Ui) {
    let colors = theme::colors(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
    let t = ui.input(|i| i.time) as f32;
    let c = rect.center();
    let pts: Vec<_> = (0..=16)
        .map(|i| {
            let a = t * 4.0 + i as f32 / 16.0 * 4.0;
            c + vec2(a.cos(), a.sin()) * 6.0
        })
        .collect();
    ui.painter().line(pts, Stroke::new(1.8, colors.secondary));
    ui.ctx().request_repaint();
}

/// Up and down chevrons for a drop-down, which opens over the button.
pub fn chevrons(ui: &Ui, rect: Rect, _: &egui::style::WidgetVisuals, _: bool) {
    let stroke = Stroke::new(1.5, theme::colors(ui).secondary);
    let c = rect.center();
    for dir in [-1.0, 1.0] {
        let y = c.y + dir * 2.5;
        ui.painter().line(vec![pos2(c.x - 3.0, y), pos2(c.x, y + dir * 3.0), pos2(c.x + 3.0, y)], stroke);
    }
}

/// Left-aligned heading inside a card.
pub fn heading(ui: &mut Ui, text: &str) {
    let colors = theme::colors(ui);
    ui.label(egui::RichText::new(text).font(theme::font_strong(16.0)).color(colors.text));
}

/// Height of `level_meter`, so a neighbouring panel can reserve the same space.
pub const LEVEL_ROW_H: f32 = 20.0;

/// Live input level under a slider, on one row: a bar aligned with the slider
/// rail, a peak tick, and the value in dB. `floor..=0` dB spans the bar.
pub fn level_meter(ui: &mut Ui, label: &str, level: f32, peak: f32, floor: f32) {
    let colors = theme::colors(ui);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), LEVEL_ROW_H), Sense::hover());
    let value = if level > floor { format!("{level:.0} dB") } else { format!("< {floor:.0} dB") };
    let galley = ui.painter().layout_no_wrap(value, theme::font(12.0), colors.subdued);
    let text_w = 56.0;
    // Same left inset as the slider rail so the two line up.
    let bar = Rect::from_min_max(
        pos2(rect.left(), rect.center().y - 3.0),
        pos2(rect.right() - text_w, rect.center().y + 3.0),
    );
    let x = |db: f32| egui::lerp(bar.left()..=bar.right(), ((db - floor) / -floor).clamp(0.0, 1.0));
    let p = ui.painter();
    p.rect_filled(bar, CornerRadius::same(3), colors.track);
    if level > floor {
        p.rect_filled(Rect::from_min_max(bar.min, pos2(x(level), bar.max.y)), CornerRadius::same(3), colors.good);
    }
    if peak > floor {
        let px = x(peak);
        p.line_segment([pos2(px, bar.top() - 2.0), pos2(px, bar.bottom() + 2.0)], Stroke::new(2.0, colors.text));
    }
    p.galley(pos2(rect.right() - galley.size().x, rect.center().y - galley.size().y / 2.0), galley, colors.subdued);
    resp.on_hover_text(label);
}
