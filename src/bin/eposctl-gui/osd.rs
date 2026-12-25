//! The on-screen hint: a small pill near the bottom of the screen that says what
//! a hotkey, the smart button or a program switch just did.
//!
//! It is a layered window of its own on a background thread, because the main
//! window is usually hidden in the tray. Clicks pass through it and it never
//! takes the focus. A game in exclusive full screen draws over it.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use eposctl::win::wide;
use windows_sys::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS,
    DT_CALCRECT, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW,
    FW_SEMIBOLD, GdiFlush, GetMonitorInfoW, HBITMAP, HDC, HFONT, HGDIOBJ, HMONITOR, MONITOR_DEFAULTTOPRIMARY,
    MONITORINFO, MonitorFromWindow, OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetForegroundWindow, MSG, PM_REMOVE,
    PeekMessageW, RegisterClassW, SW_SHOWNOACTIVATE, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const FADE_IN: Duration = Duration::from_millis(140);
const HOLD: Duration = Duration::from_millis(1300);
/// For the card, which has more to read.
const CARD_HOLD: Duration = Duration::from_millis(2800);
const FADE_OUT: Duration = Duration::from_millis(260);
const FRAME: Duration = Duration::from_millis(15);

// Sizes in logical pixels.
const HEIGHT: f32 = 52.0;
const CARD_HEIGHT: f32 = 76.0;
const PAD: f32 = 20.0;
const ICON: f32 = 22.0;
/// The card's battery ring around the icon.
const RING: f32 = 46.0;
const RING_WIDTH: f32 = 3.5;
const GAP: f32 = 11.0;
const MAX_TEXT: f32 = 420.0;
const FONT: f32 = 17.0;
const DETAIL_FONT: f32 = 14.0;
/// Distance from the bottom of the area above the taskbar.
const BOTTOM: f32 = 72.0;

type Rgba = [f32; 4];
const FILL: Rgba = [0.11, 0.11, 0.12, 0.94];
const WHITE: Rgba = [1.0, 1.0, 1.0, 1.0];
const RED: Rgba = [1.0, 0.27, 0.23, 1.0];
const YELLOW: Rgba = [1.0, 0.84, 0.04, 1.0];
const GREEN: Rgba = [0.19, 0.82, 0.35, 1.0];
const TRACK: Rgba = [1.0, 1.0, 1.0, 0.16];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Mic,
    MicOff,
    Sound,
    Headset,
}

struct Hint {
    glyph: Glyph,
    text: String,
    card: Option<Card>,
}

/// The second line and battery ring of the larger form.
struct Card {
    detail: String,
    battery: Option<u8>,
}

impl Hint {
    fn hold(&self) -> Duration {
        if self.card.is_some() { CARD_HOLD } else { HOLD }
    }
}

pub struct Osd(Sender<Hint>);

impl Osd {
    pub fn spawn() -> Self {
        let (tx, rx) = channel();
        std::thread::Builder::new().name("eposctl-osd".into()).spawn(move || run(&rx)).ok();
        Self(tx)
    }

    /// Show a hint, replacing the one on screen.
    pub fn show(&self, glyph: Glyph, text: impl Into<String>) {
        let _ = self.0.send(Hint { glyph, text: text.into(), card: None });
    }

    /// The larger form for a headset that just connected: its name, a line about
    /// it, and its battery as a ring around the icon.
    pub fn show_headset(&self, name: &str, detail: String, battery: Option<u8>) {
        let card = Some(Card { detail, battery });
        let _ = self.0.send(Hint { glyph: Glyph::Headset, text: name.to_owned(), card });
    }
}

fn run(rx: &Receiver<Hint>) {
    let class = wide("eposctl-osd");
    // SAFETY: a zeroed WNDCLASSW is valid once it has a name and a procedure.
    unsafe {
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(DefWindowProcW);
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
    }
    while let Ok(hint) = rx.recv() {
        present(rx, &hint, &class);
    }
}

/// Fade a hint in and out; hints that arrive meanwhile take its place at once.
fn present(rx: &Receiver<Hint>, hint: &Hint, class: &[u16]) {
    let Some(mut pill) = Pill::new(hint, class) else { return };
    let fade = crate::window::animations_enabled();
    let mut start = Instant::now();
    let mut hold = hint.hold();
    let mut shown = None;
    while let Some(alpha) = opacity(start.elapsed(), hold, fade) {
        if shown != Some(alpha) {
            pill.draw(alpha);
            shown = Some(alpha);
        }
        pump();
        match rx.recv_timeout(FRAME) {
            Ok(next) => {
                let Some(p) = Pill::new(&next, class) else { return };
                p.draw(255); // before the old one goes, so nothing flickers
                pill = p;
                shown = Some(255);
                hold = next.hold();
                start = Instant::now().checked_sub(FADE_IN).unwrap_or_else(Instant::now);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Opacity `t` after the hint appeared; `None` once it is over.
fn opacity(t: Duration, hold: Duration, fade: bool) -> Option<u8> {
    let end = FADE_IN + hold + FADE_OUT;
    if t >= end {
        return None;
    }
    if !fade {
        return Some(255);
    }
    let share = |part: Duration, whole: Duration| (part.as_secs_f32() / whole.as_secs_f32()).min(1.0);
    let k = share(t, FADE_IN).min(share(end - t, FADE_OUT));
    Some((k * (2.0 - k) * 255.0).round() as u8)
}

/// Let Windows talk to the window, so it does not count as hung.
fn pump() {
    // SAFETY: only handles messages of windows this thread created.
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            DispatchMessageW(&msg);
        }
    }
}

/// The monitor with the window in use, its area above the taskbar, and its scale.
fn monitor() -> Option<(RECT, f32)> {
    // SAFETY: plain queries writing to valid locals; a null window is allowed.
    unsafe {
        let m: HMONITOR = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(m, &mut info) == 0 {
            return None;
        }
        let (mut dpi, mut y) = (96, 96);
        GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut y);
        Some((info.rcWork, dpi as f32 / 96.0))
    }
}

/// One hint: its window and its finished picture.
struct Pill {
    hwnd: HWND,
    canvas: Canvas,
    at: POINT,
}

impl Pill {
    fn new(hint: &Hint, class: &[u16]) -> Option<Self> {
        let (area, scale) = monitor()?;
        let canvas = paint(hint, scale)?;
        let at = POINT {
            x: i32::midpoint(area.left, area.right) - canvas.w / 2,
            y: area.bottom - (BOTTOM * scale) as i32 - canvas.h,
        };
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let null = std::ptr::null_mut();
        // SAFETY: the class name is NUL-terminated; the other pointers may be null.
        let hwnd = unsafe {
            let title = class.as_ptr();
            CreateWindowExW(ex, class.as_ptr(), title, WS_POPUP, 0, 0, 0, 0, null, null, null, std::ptr::null())
        };
        (!hwnd.is_null()).then_some(Self { hwnd, canvas, at })
    }

    fn draw(&self, alpha: u8) {
        let size = SIZE { cx: self.canvas.w, cy: self.canvas.h };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let (screen, origin) = (std::ptr::null_mut(), POINT { x: 0, y: 0 });
        // SAFETY: the window and the canvas DC live as long as `self`.
        unsafe {
            UpdateLayeredWindow(self.hwnd, screen, &self.at, &size, self.canvas.dc, &origin, 0, &blend, ULW_ALPHA);
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
    }
}

impl Drop for Pill {
    fn drop(&mut self) {
        // SAFETY: created by this thread, destroyed once.
        unsafe { DestroyWindow(self.hwnd) };
    }
}

/// A 32-bit picture GDI can draw on, as premultiplied BGRA from the top left.
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    w: i32,
    h: i32,
}

impl Canvas {
    fn new(w: i32, h: i32) -> Option<Self> {
        // SAFETY: the header describes a top-down 32-bit bitmap; failures are checked.
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bitmap.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            Some(Self { dc, bitmap, old, bits: bits.cast(), w, h })
        }
    }

    fn pixels(&mut self) -> &mut [u8] {
        // SAFETY: the bitmap holds w * h four-byte pixels until it is deleted in
        // `drop`; pending GDI drawing is finished before the memory is used.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize)
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: these handles belong to this canvas alone.
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

struct Font(HFONT);

impl Font {
    /// The interface font for `text`: Chinese has its own.
    fn new(text: &str, size: f32, scale: f32) -> Self {
        let chinese = text.chars().any(|c| c >= '\u{2E80}');
        let face = wide(if chinese { "Microsoft YaHei UI" } else { "Segoe UI" });
        let height = -(size * scale).round() as i32;
        let (weight, quality) = (FW_SEMIBOLD as i32, ANTIALIASED_QUALITY as u32);
        let (charset, out, clip) = (DEFAULT_CHARSET as u32, OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32);
        // SAFETY: the face name is NUL-terminated and copied by the call.
        Self(unsafe { CreateFontW(height, 0, 0, 0, weight, 0, 0, 0, charset, out, clip, quality, 0, face.as_ptr()) })
    }

    /// Draw `text` in the current text colour into `rect`, or only measure it with `DT_CALCRECT`.
    fn text(&self, canvas: &Canvas, text: &str, rect: &mut RECT, flags: u32) {
        let text = wide(text);
        // SAFETY: the DC and the font are alive, and the text is NUL-terminated.
        unsafe {
            let old = SelectObject(canvas.dc, self.0);
            SetBkMode(canvas.dc, TRANSPARENT as i32);
            DrawTextW(canvas.dc, text.as_ptr(), -1, rect, DT_SINGLELINE | DT_NOPREFIX | flags);
            SelectObject(canvas.dc, old);
        }
    }
}

impl Drop for Font {
    fn drop(&mut self) {
        // SAFETY: created in `new`, no longer selected into any DC.
        unsafe { DeleteObject(self.0) };
    }
}

/// One line of text and where it goes, in pixels.
struct Line<'a> {
    text: &'a str,
    font: Font,
    /// Grey level, used as the opacity of white text.
    shade: u32,
    top: i32,
    bottom: i32,
}

/// The text of a hint, one or two lines, for a pill `height` pixels high.
fn lines(hint: &Hint, scale: f32, height: i32) -> Vec<Line<'_>> {
    let font = |text, size| Font::new(text, size, scale);
    let Some(card) = &hint.card else {
        return vec![Line { text: &hint.text, font: font(&hint.text, FONT), shade: 255, top: 0, bottom: height }];
    };
    let at = |share: f32| (height as f32 * share).round() as i32;
    vec![
        Line { text: &hint.text, font: font(&hint.text, FONT), shade: 255, top: at(0.16), bottom: at(0.54) },
        Line { text: &card.detail, font: font(&card.detail, DETAIL_FONT), shade: 175, top: at(0.52), bottom: at(0.84) },
    ]
}

fn paint(hint: &Hint, scale: f32) -> Option<Canvas> {
    let px = |v: f32| (v * scale).round() as i32;
    // The space the icon takes, and the pill's height.
    let (icon, height) = if hint.card.is_some() { (RING, px(CARD_HEIGHT)) } else { (ICON, px(HEIGHT)) };
    let lines = lines(hint, scale, height);
    let probe = Canvas::new(1, 1)?;
    let width = |l: &Line| {
        let mut size = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        l.font.text(&probe, l.text, &mut size, DT_CALCRECT);
        size.right.min(px(MAX_TEXT))
    };
    let text = lines.iter().map(width).max()?;
    let left = px(PAD + icon + GAP);
    let mut canvas = Canvas::new(left + text + px(PAD + 2.0), height)?;
    for l in &lines {
        // SAFETY: the canvas DC is alive.
        unsafe { SetTextColor(canvas.dc, l.shade * 0x01_0101) };
        let mut rect = RECT { left, top: l.top, right: left + text, bottom: l.bottom };
        l.font.text(&canvas, l.text, &mut rect, DT_VCENTER | DT_END_ELLIPSIS);
    }
    shade(&mut canvas, hint, scale, icon);
    Some(canvas)
}

/// Turn the text on black into the finished picture: pill, icon, ring and text.
fn shade(canvas: &mut Canvas, hint: &Hint, scale: f32, icon: f32) {
    let (w, h) = (canvas.w as f32 / scale, canvas.h as f32 / scale);
    let centre = (PAD + icon / 2.0, h / 2.0);
    let width = canvas.w as usize;
    for (i, p) in canvas.pixels().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        // GDI drew grey text on black, so any channel is the text's coverage.
        let text = f32::from(p[1]) / 255.0;
        let (x, y) = (((i % width) as f32 + 0.5) / scale, ((i / width) as f32 + 0.5) / scale);
        let edge = |distance: f32| (0.5 - distance * scale).clamp(0.0, 1.0);
        let mut c = over([0.0; 4], FILL, edge(capsule(x, y, (h / 2.0, h / 2.0), (w - h / 2.0, h / 2.0), h / 2.0)));
        let (dx, dy) = (x - centre.0, y - centre.1);
        if let Some(card) = &hint.card {
            let distance = (dx.hypot(dy) - (RING - RING_WIDTH) / 2.0).abs() - RING_WIDTH / 2.0;
            c = over(c, ring_color(card.battery, dx, dy), edge(distance));
        }
        let k = 20.0 / ICON;
        for (distance, color) in glyph(hint.glyph, dx * k + 10.0, dy * k + 10.0) {
            c = over(c, color, edge(distance / k));
        }
        c = over(c, WHITE, text);
        for (out, v) in p.iter_mut().zip([c[2], c[1], c[0], c[3]]) {
            *out = (v * 255.0).round() as u8;
        }
    }
}

/// The battery ring's colour at an offset from its centre: bright clockwise from
/// the top up to the level.
fn ring_color(battery: Option<u8>, dx: f32, dy: f32) -> Rgba {
    let Some(level) = battery else { return TRACK };
    let turn = (dx.atan2(-dy) / std::f32::consts::TAU).rem_euclid(1.0);
    match level {
        _ if turn > f32::from(level) / 100.0 => TRACK,
        0..=10 => RED,
        11..=20 => YELLOW,
        _ => GREEN,
    }
}

/// Put `color` at `coverage` over the premultiplied `under`.
fn over(under: Rgba, color: Rgba, coverage: f32) -> Rgba {
    let a = color[3] * coverage;
    let mix = |i: usize| color[i] * a + under[i] * (1.0 - a);
    [mix(0), mix(1), mix(2), a + under[3] * (1.0 - a)]
}

/// Distance from (`x`, `y`) to a line from `a` to `b` with round ends of radius `r`.
fn capsule(x: f32, y: f32, a: (f32, f32), b: (f32, f32), r: f32) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 { (((x - a.0) * dx + (y - a.1) * dy) / length).clamp(0.0, 1.0) } else { 0.0 };
    (x - a.0 - t * dx).hypot(y - a.1 - t * dy) - r
}

/// The icon's shapes at a point on its 20×20 grid, back to front: the distance
/// to each and its colour.
fn glyph(glyph: Glyph, x: f32, y: f32) -> Vec<(f32, Rgba)> {
    let line = |a, b, width: f32| capsule(x, y, a, b, width / 2.0);
    let mic = |color| {
        let body = line((10.0, 5.0), (10.0, 9.5), 6.4);
        // The lower half of a ring around the body.
        let holder = if y >= 9.5 {
            ((x - 10.0).hypot(y - 9.5) - 6.0).abs() - 0.8
        } else {
            line((4.0, 9.5), (4.0, 9.5), 1.6).min(line((16.0, 9.5), (16.0, 9.5), 1.6))
        };
        let stand = line((10.0, 15.5), (10.0, 18.2), 1.6).min(line((7.0, 18.2), (13.0, 18.2), 1.6));
        (body.min(holder).min(stand), color)
    };
    match glyph {
        Glyph::Mic => vec![mic(WHITE)],
        // A gap in the pill's colour keeps the slash apart from the microphone.
        Glyph::MicOff => {
            vec![mic(RED), (line((3.0, 2.0), (17.0, 18.0), 4.6), FILL), (line((3.0, 2.0), (17.0, 18.0), 1.8), RED)]
        }
        Glyph::Sound => [(3.0, 3.0), (7.67, 7.0), (12.33, 4.5), (17.0, 2.0)]
            .map(|(at, half): (f32, f32)| (line((at, 10.0 - half), (at, 10.0 + half), 2.0), WHITE))
            .to_vec(),
        Glyph::Headset => {
            // The upper half of a ring, and two cups.
            let band = if y <= 11.0 { ((x - 10.0).hypot(y - 11.0) - 7.0).abs() - 0.8 } else { f32::INFINITY };
            let cups = line((3.6, 12.5), (3.6, 15.5), 3.6).min(line((16.4, 12.5), (16.4, 15.5), 3.6));
            vec![(band.min(cups), WHITE)]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hint_fades_in_holds_and_ends() {
        let at = |ms| opacity(Duration::from_millis(ms), HOLD, true);
        assert_eq!(at(0), Some(0));
        assert!(at(60).unwrap() < 255);
        assert_eq!(at(800), Some(255));
        assert!(at(1600).unwrap() < 255);
        assert_eq!(at(1700), None);
        assert_eq!(opacity(Duration::ZERO, HOLD, false), Some(255), "no fade when Windows animations are off");
    }

    #[test]
    fn battery_ring_fills_clockwise_from_the_top() {
        assert_eq!(ring_color(Some(50), 5.0, 0.0), GREEN, "right side");
        assert_eq!(ring_color(Some(50), -5.0, 0.0), TRACK, "left side");
        assert_eq!(ring_color(Some(100), -0.01, -5.0), GREEN);
        assert_eq!(ring_color(Some(8), 0.1, -5.0), RED);
        assert_eq!(ring_color(None, 5.0, 0.0), TRACK);
    }

    #[test]
    fn pill_is_opaque_inside_clear_outside_and_grows_with_the_text() {
        let hint = |text: &str| Hint { glyph: Glyph::MicOff, text: text.into(), card: None };
        let mut short = paint(&hint("Muted"), 1.0).unwrap();
        let long = paint(&hint(&"long name ".repeat(40)), 1.0).unwrap();
        assert!(short.w < long.w && long.w < 520, "{} {}", short.w, long.w);
        let (w, h) = (short.w as usize, short.h as usize);
        let px = short.pixels();
        assert_eq!(px[3], 0, "corner");
        assert_eq!(px[(h / 2 * w + w - 8) * 4 + 3], 240, "inside");
        // Premultiplied: no channel above the alpha.
        assert!(px.as_chunks::<4>().0.iter().all(|p| p[..3].iter().all(|&c| c <= p[3])));
    }
}
