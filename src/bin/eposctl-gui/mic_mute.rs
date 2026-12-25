//! Muting the EPOS microphone in Windows, and the tones that confirm it.
//!
//! This is the mute switch from the Windows sound settings, so it holds for
//! every program and stays in step with changes made there.

use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use eposctl::audio::microphone::{InputVolume, play_mono};
use eposctl::audio::{self, Flow};

/// How often the switch is read, and a missing microphone looked for.
const READ_EVERY: Duration = Duration::from_millis(500);
const FIND_EVERY: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct MicMute {
    mic: Option<InputVolume>,
    muted: Option<bool>,
    next: Option<Instant>,
}

impl MicMute {
    /// Whether the microphone is muted; `None` while there is none.
    pub fn state(&self) -> Option<bool> {
        self.muted
    }

    /// Keep up with changes made elsewhere. Cheap to call every frame.
    pub fn poll(&mut self, now: Instant) {
        if self.next.is_none_or(|t| t <= now) {
            self.read();
            self.next = Some(now + if self.mic.is_some() { READ_EVERY } else { FIND_EVERY });
        }
    }

    /// Flip the switch. Returns the new state, `None` if there is no microphone.
    pub fn toggle(&mut self) -> Option<bool> {
        self.read();
        let want = !self.muted?;
        self.set(want).then_some(want)
    }

    /// True if Windows accepted the change.
    pub fn set(&mut self, muted: bool) -> bool {
        let done = self.mic.as_ref().is_some_and(|m| m.set_muted(muted).is_ok());
        self.read();
        done && self.muted == Some(muted)
    }

    fn read(&mut self) {
        if self.mic.is_none() {
            let found = audio::epos_endpoint(Flow::Input).ok().flatten();
            self.mic = found.and_then(|ep| InputVolume::open(&ep.id).ok());
        }
        self.muted = self.mic.as_ref().and_then(|m| m.muted().ok());
        if self.muted.is_none() {
            self.mic = None; // unplugged: look for it again
        }
    }
}

const RATE: u32 = 48_000;
const NOTE_SECONDS: f32 = 0.07;
const LOUDNESS: f32 = 0.12;

/// Two short notes: falling when muted, rising when live again.
fn tone(muted: bool) -> Vec<f32> {
    let notes = if muted { [660.0, 440.0] } else { [440.0, 660.0] };
    let len = (NOTE_SECONDS * RATE as f32) as usize;
    let note = |hz: f32| {
        (0..len).map(move |i| {
            // A half sine as the envelope, so the notes start and end without clicks.
            let envelope = (TAU / 2.0 * i as f32 / len as f32).sin();
            (TAU * hz * i as f32 / RATE as f32).sin() * envelope * LOUDNESS
        })
    };
    notes.into_iter().flat_map(note).collect()
}

/// Play the tone on the default playback device without waiting for it.
pub fn play_tone(muted: bool) {
    let play = move || {
        let _ = play_mono(&tone(muted), RATE, || true);
    };
    let _ = std::thread::Builder::new().name("eposctl-mute-tone".into()).spawn(play);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tones_differ_are_quiet_and_do_not_click() {
        let (off, on) = (tone(true), tone(false));
        assert_ne!(off, on);
        for t in [off, on] {
            assert!(t.iter().all(|s| s.abs() <= LOUDNESS));
            assert!(t.windows(2).all(|w| (w[1] - w[0]).abs() < 0.02));
            assert!(t.last().unwrap().abs() < 0.001);
        }
    }

    #[test]
    fn without_a_microphone_nothing_is_claimed() {
        let mut m = MicMute::default();
        assert!(!m.set(true));
        assert_eq!(m.state(), None);
    }
}
