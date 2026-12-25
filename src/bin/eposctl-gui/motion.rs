//! Motion shared by the widgets: a spring that can be redirected at any time,
//! parts that open and close, and the fade when a page appears.

use eframe::egui::{Id, Rect, Ui, UiBuilder, emath::easing::cubic_out, pos2, vec2};

use crate::theme;

/// Seconds a spring takes to cover most of the way.
const RESPONSE: f32 = 0.3;
/// Longer frames (the window was busy or hidden) count as this long.
const MAX_STEP: f32 = 1.0 / 30.0;

/// A critically damped spring: it keeps its speed when its target changes and
/// does not overshoot from rest.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spring {
    at: f32,
    speed: f32,
}

impl Spring {
    fn resting(at: f32) -> Self {
        Self { at, speed: 0.0 }
    }

    fn step(self, target: f32, seconds: f32) -> Self {
        let omega = std::f32::consts::TAU / RESPONSE;
        let away = self.at - target;
        let pull = self.speed + omega * away;
        let decay = (-omega * seconds).exp();
        Self { at: target + (away + pull * seconds) * decay, speed: (self.speed - omega * pull * seconds) * decay }
    }

    /// Too close and too slow to see, on something that spans about `range`.
    fn settled(self, target: f32, range: f32) -> bool {
        (self.at - target).abs() < range * 0.002 && self.speed.abs() < range * 0.02
    }
}

/// `target`, approached by a spring over the coming frames. `range` is the
/// size of a full move. With `direct` (under the pointer) it is followed exactly.
pub fn follow(ui: &Ui, id: Id, target: f32, range: f32, direct: bool) -> f32 {
    let from: Spring = ui.data(|d| d.get_temp(id)).unwrap_or(Spring::resting(target));
    let mut spring = Spring::resting(target);
    if !direct && theme::animations() && !from.settled(target, range) {
        spring = from.step(target, ui.input(|i| i.stable_dt).min(MAX_STEP));
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(id, spring));
    spring.at
}

/// Contents that unfold when `open` and fold away when not.
pub fn reveal(ui: &mut Ui, id: &str, open: bool, add: impl FnOnce(&mut Ui)) {
    let id = ui.scope_id().with(id);
    let t = ui.ctx().animate_bool_with_time_and_easing(id, open, theme::duration(theme::MOVE), cubic_out);
    if t <= 0.0 {
        return;
    }
    let area = ui.available_rect_before_wrap();
    let height: f32 = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let shown = Rect::from_min_max(area.min, pos2(area.right(), area.top() + height * t));
    let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(area));
    if t < 1.0 {
        // Highlights reach a little past the contents on both sides.
        child.set_clip_rect(shown.expand2(vec2(theme::GAP, 0.0)).intersect(ui.clip_rect()));
        child.multiply_opacity(t);
    }
    if !open {
        child.disable();
    }
    add(&mut child);
    let height = child.min_rect().height();
    ui.data_mut(|d| d.insert_temp(id, height));
    if open && t < 1.0 {
        // What was just asked for may open below the edge of the window.
        let seen = height.min(ui.clip_rect().height());
        ui.scroll_to_rect(Rect::from_min_size(area.min, vec2(area.width(), seen)), None);
    }
    ui.advance_cursor_after_rect(Rect::from_min_size(area.min, vec2(area.width(), height * t)));
}

/// How far the entrance of `what` (a page, a tab) has come, 0..=1. It starts
/// over whenever `what` changes.
pub fn entrance<T: Copy + PartialEq + Send + Sync + 'static>(ui: &Ui, what: T) -> f32 {
    let id = Id::unique("entrance");
    let now = ui.input(|i| i.time);
    let (since, _) = match ui.data(|d| d.get_temp::<(f64, T)>(id)) {
        Some(state) if state.1 == what => state,
        _ => {
            ui.data_mut(|d| d.insert_temp(id, (now, what)));
            (now, what)
        }
    };
    let time = theme::duration(theme::MOVE);
    if time <= 0.0 {
        return 1.0;
    }
    let t = ((now - since) as f32 / time).clamp(0.0, 1.0);
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
    cubic_out(t)
}

#[cfg(test)]
mod tests {
    use super::Spring;

    const FRAME: f32 = 1.0 / 60.0;

    #[test]
    fn a_spring_arrives_without_overshooting() {
        let mut s = Spring::resting(0.0);
        for _ in 0..40 {
            s = s.step(1.0, FRAME);
            assert!(s.at <= 1.0, "{s:?}");
        }
        assert!(s.settled(1.0, 1.0), "{s:?}");
    }

    #[test]
    fn a_new_target_keeps_the_speed() {
        let mut s = Spring::resting(0.0);
        for _ in 0..4 {
            s = s.step(1.0, FRAME);
        }
        // Turned round mid-way, it slows down before going back.
        assert!(s.speed > 0.0);
        assert!(s.step(0.0, 0.001).speed > 0.0);
    }

    #[test]
    fn the_path_does_not_depend_on_the_frame_rate() {
        let once = Spring::resting(0.0).step(1.0, 0.05);
        let twice = Spring::resting(0.0).step(1.0, 0.025).step(1.0, 0.025);
        assert!((once.at - twice.at).abs() < 1e-4 && (once.speed - twice.speed).abs() < 1e-2);
    }
}
