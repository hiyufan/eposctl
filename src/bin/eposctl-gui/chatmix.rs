//! Software game/voice balance, like the ChatMix dial on some headsets.
//!
//! Works through the per-program volumes in the Windows volume mixer. Each stream's
//! volume when first seen is its *baseline*; the balance multiplies it by a factor,
//! so volumes set by hand are kept in proportion. Changing a volume in the mixer
//! makes that the new baseline. Turning the feature off (or quitting) puts the
//! baselines back.
//!
//! Ducking lowers the game further while a voice chat program is making sound. It
//! only reads how loud that program's stream is, never what is in it.
//!
//! Windows remembers per-program volumes across restarts, so baselines are saved
//! to `%APPDATA%\eposctl\chatmix.json`; otherwise an attenuated volume would be
//! taken as the baseline next time and attenuated again.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use eposctl::audio::{self, Flow};
use serde::{Deserialize, Serialize};

use crate::config::ChatMix;

/// How often the list of streams is read, and the voice level while ducking.
const TICK: Duration = Duration::from_millis(1500);
const DUCK_TICK: Duration = Duration::from_millis(40);
/// Volume differences below this are rounding, not a change by the user.
const SAME: f32 = 0.01;

/// (game factor, voice factor) for a balance in -1 (all game) ..= 1 (all voice).
pub fn factors(balance: f32) -> (f32, f32) {
    let b = balance.clamp(-1.0, 1.0);
    (1.0 - b.max(0.0), 1.0 + b.min(0.0))
}

/// Voice louder than this (about -40 dBFS) counts as someone talking.
const TALKING: f32 = 0.01;
/// Shorter sounds, such as a click, are ignored.
const CONFIRM: Duration = Duration::from_millis(60);
/// Pauses between words shorter than this keep the game down.
const HOLD: Duration = Duration::from_millis(900);
/// Time for the full way down and back up.
const DOWN: Duration = Duration::from_millis(200);
const UP: Duration = Duration::from_millis(700);

/// Turns the voice level into a smooth factor for the game's volume.
struct Ducker {
    /// 0 = game untouched, 1 = lowered all the way.
    amount: f32,
    loud: Duration,
    hold: Duration,
}

impl Ducker {
    fn new() -> Self {
        Self { amount: 0.0, loud: Duration::ZERO, hold: Duration::ZERO }
    }

    /// The game's factor `dt` later, lowered by up to `by` while `peak` is voice.
    fn step(&mut self, peak: f32, by: f32, dt: Duration) -> f32 {
        self.loud = if peak >= TALKING { self.loud + dt } else { Duration::ZERO };
        self.hold = if self.loud >= CONFIRM { HOLD } else { self.hold.saturating_sub(dt) };
        let share = |whole: Duration| dt.as_secs_f32() / whole.as_secs_f32();
        self.amount = if self.hold.is_zero() { self.amount - share(UP) } else { self.amount + share(DOWN) };
        self.amount = self.amount.clamp(0.0, 1.0);
        1.0 - self.amount * by.clamp(0.0, 1.0)
    }

    /// Not on its way up or down.
    fn settled(&self) -> bool {
        self.amount <= 0.0 || self.amount >= 1.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Track {
    baseline: f32,
    /// Volume we last saw or set.
    last: f32,
    /// Factor `last` was set with.
    factor: f32,
}

impl Track {
    fn new(volume: f32) -> Self {
        Self { baseline: volume, last: volume, factor: 1.0 }
    }

    /// The stream is at `cur`. If that is not what we left it at, it was changed
    /// in the Windows mixer: that is the new level at the current factor.
    fn follow_mixer(&mut self, cur: f32) {
        if (cur - self.last).abs() <= SAME {
            return;
        }
        if self.factor > SAME {
            self.baseline = (cur / self.factor).min(1.0);
        } else {
            self.baseline = cur;
            self.factor = 1.0;
        }
        self.last = cur;
    }

    /// Scale to `factor`; `set` applies a volume and says whether it worked.
    fn scale(&mut self, factor: f32, set: impl FnOnce(f32) -> bool) {
        if (factor - self.factor).abs() <= 0.001 {
            return;
        }
        let want = (self.baseline * factor).clamp(0.0, 1.0);
        if set(want) {
            self.last = want;
            self.factor = factor;
        }
    }
}

enum Msg {
    Set(ChatMix),
    Stop(Sender<()>),
}

pub struct Mixer {
    tx: Sender<Msg>,
    current: Option<ChatMix>,
}

impl Mixer {
    pub fn spawn() -> Self {
        let (tx, rx) = channel();
        std::thread::Builder::new().name("eposctl-chatmix".into()).spawn(move || run(rx)).ok();
        Self { tx, current: None }
    }

    /// Hand over the settings; cheap when nothing changed.
    pub fn set(&mut self, m: &ChatMix) {
        if self.current.as_ref() != Some(m) {
            self.current = Some(m.clone());
            let _ = self.tx.send(Msg::Set(m.clone()));
        }
    }

    /// Put the baselines back before the program exits (waits up to a second).
    pub fn shutdown(&self) {
        let (ack, done) = channel();
        if self.tx.send(Msg::Stop(ack)).is_ok() {
            let _ = done.recv_timeout(Duration::from_secs(1));
        }
    }
}

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("eposctl").join("chatmix.json"))
}

/// A program's stream, as found by the last scan.
struct Stream {
    /// `device|exe`
    program: String,
    session: audio::Session,
    voice: bool,
}

struct State {
    streams: Vec<Stream>,
    /// Per stream (session instance id).
    tracks: HashMap<String, Track>,
    /// Per device and program, saved across restarts.
    saved: HashMap<String, Track>,
    dirty: bool,
}

impl State {
    fn load() -> Self {
        let saved = path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self { streams: Vec::new(), tracks: HashMap::new(), saved, dirty: false }
    }

    fn save(&mut self) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let Some(p) = path() else { return };
        if self.saved.is_empty() {
            let _ = std::fs::remove_file(p);
        } else if let Ok(json) = serde_json::to_vec_pretty(&self.saved) {
            let _ = std::fs::write(p, json);
        }
    }

    /// List the streams that play now.
    fn scan(&mut self, voice_apps: &[String]) {
        self.streams.clear();
        for ep in audio::endpoints(Flow::Output).unwrap_or_default() {
            for session in audio::sessions(Some(&ep.id)).unwrap_or_default() {
                let Some(exe) = session.exe.as_deref() else { continue };
                let voice = voice_apps.iter().any(|a| a == exe);
                self.streams.push(Stream { program: format!("{}|{exe}", ep.id), session, voice });
            }
        }
        let streams = &self.streams;
        self.tracks.retain(|id, _| streams.iter().any(|s| s.session.id == *id));
    }

    /// Bring every stream to `baseline * factor`. Runs the COM calls on this thread.
    fn balance(&mut self, game: f32, voice: f32) {
        let streams = std::mem::take(&mut self.streams);
        for s in &streams {
            self.tick_stream(&s.program, &s.session, if s.voice { voice } else { game });
        }
        self.streams = streams;
    }

    /// How loud the loudest voice chat program is right now.
    fn voice_peak(&self) -> f32 {
        self.streams.iter().filter(|s| s.voice).map(|s| s.session.peak()).fold(0.0, f32::max)
    }

    /// One stream of `program`. Left alone if its volume is unreadable.
    fn tick_stream(&mut self, program: &str, s: &audio::Session, factor: f32) {
        let Ok(cur) = s.volume() else { return };
        let saved = self.saved.get(program).copied();
        let t = self.tracks.entry(s.id.clone()).or_insert_with(|| match saved {
            // Same volume we left it at: it is still scaled from that baseline.
            Some(p) if (cur - p.last).abs() < SAME => p,
            _ => Track::new(cur),
        });
        let before = *t;
        t.follow_mixer(cur);
        t.scale(factor, |v| s.set_volume(v).is_ok());
        if *t != before || saved != Some(*t) {
            self.saved.insert(program.to_owned(), *t);
            self.dirty = true;
        }
    }

    fn restore(&mut self) {
        if self.saved.is_empty() && self.tracks.is_empty() {
            return;
        }
        self.scan(&[]);
        self.balance(1.0, 1.0);
        self.streams.clear();
        self.tracks.clear();
        self.saved.clear();
        self.dirty = true;
        self.save();
    }
}

/// The settings in effect and where the ducking is.
struct Control {
    st: State,
    mix: Option<ChatMix>,
    ducker: Ducker,
    next_scan: Instant,
    last_step: Instant,
}

impl Control {
    /// Until the next look. Frequent also while the game still has to come back up
    /// after ducking was switched off.
    fn wait(&self) -> Duration {
        let ducking = self.ducker.amount > 0.0 || self.mix.as_ref().is_some_and(|m| m.duck);
        if ducking { DUCK_TICK } else { TICK }
    }

    fn step(&mut self) {
        let now = Instant::now();
        // Capped, so a stall or sleep does not count as a long silence or voice.
        let dt = (now - self.last_step).min(DUCK_TICK * 3);
        self.last_step = now;
        let Some(m) = &self.mix else { return };
        if !m.enabled && !m.duck {
            // Undo anything left from last time.
            self.ducker = Ducker::new();
            return self.st.restore();
        }
        let scan = now >= self.next_scan;
        if scan {
            self.next_scan = now + TICK;
            self.st.scan(&m.voice_apps);
        }
        let (game, voice) = factors(if m.enabled { m.balance } else { 0.0 });
        let before = self.ducker.amount;
        let peak = if m.duck { self.st.voice_peak() } else { 0.0 };
        let lowered = self.ducker.step(peak, m.duck_by, dt);
        if scan || self.ducker.amount != before {
            self.st.balance(game * lowered, voice);
        }
        // Not on every step of a fade: this writes a file.
        if self.ducker.settled() {
            self.st.save();
        }
    }
}

fn run(rx: Receiver<Msg>) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let now = Instant::now();
        let mut c = Control { st: State::load(), mix: None, ducker: Ducker::new(), next_scan: now, last_step: now };
        loop {
            match rx.recv_timeout(c.wait()) {
                Ok(Msg::Set(m)) => {
                    c.mix = Some(m);
                    c.next_scan = Instant::now(); // take effect now
                }
                Ok(Msg::Stop(ack)) => {
                    c.st.restore();
                    let _ = ack.send(());
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    c.st.restore();
                    return;
                }
            }
            c.step();
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run the ducker for `ms` with a steady level; returns the last factor.
    fn hear(d: &mut Ducker, peak: f32, ms: u64) -> f32 {
        let dt = Duration::from_millis(20);
        (0..ms / 20).map(|_| d.step(peak, 0.6, dt)).last().unwrap()
    }

    #[test]
    fn game_goes_down_for_speech_and_comes_back() {
        let mut d = Ducker::new();
        assert_eq!(hear(&mut d, 0.001, 500), 1.0, "background noise");
        assert_eq!(hear(&mut d, 0.3, 40), 1.0, "a click");
        assert_eq!(hear(&mut d, 0.0, 500), 1.0);
        assert!((hear(&mut d, 0.3, 400) - 0.4).abs() < 1e-3, "speech lowers it by 60 %");
        assert!((hear(&mut d, 0.0, 600) - 0.4).abs() < 1e-3, "a pause between words");
        let rising = hear(&mut d, 0.0, 600);
        assert!(rising > 0.4 && rising < 1.0 && !d.settled(), "{rising}");
        assert_eq!(hear(&mut d, 0.0, 800), 1.0);
        assert!(d.settled());
    }

    #[test]
    fn a_volume_set_by_hand_while_lowered_stays_in_proportion() {
        let mut t = Track::new(0.8);
        t.scale(0.5, |_| true);
        assert!((t.last - 0.4).abs() < 1e-6);
        t.follow_mixer(0.3);
        t.scale(1.0, |_| true);
        assert!((t.last - 0.6).abs() < 1e-6);
    }

    #[test]
    fn balance_factors() {
        assert_eq!(factors(0.0), (1.0, 1.0));
        assert_eq!(factors(1.0), (0.0, 1.0));
        assert_eq!(factors(-1.0), (1.0, 0.0));
        assert_eq!(factors(0.4), (0.6, 1.0));
        assert_eq!(factors(-0.25), (1.0, 0.75));
        assert_eq!(factors(3.0), (0.0, 1.0));
    }
}
