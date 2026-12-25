//! Tells single from double presses of the H3PRO smart button. The headset only
//! reports that the button was pressed, so the time between presses decides.

use std::time::{Duration, Instant};

/// Two presses at most this far apart are a double press.
const WINDOW: Duration = Duration::from_millis(350);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Single,
    Double,
}

#[derive(Default)]
pub struct Presses {
    /// A press that may still become a double press.
    waiting: Option<Instant>,
}

impl Presses {
    /// Sort out new presses, given by their times. With `double` off every press
    /// counts at once; otherwise a single press is only certain after `WINDOW`.
    pub fn poll(&mut self, times: &[Instant], double: bool, now: Instant) -> Vec<Press> {
        let mut done = Vec::new();
        for &t in times {
            match self.waiting.take() {
                Some(first) if t.duration_since(first) <= WINDOW => {
                    done.push(Press::Double);
                    continue;
                }
                Some(_) => done.push(Press::Single),
                None => {}
            }
            self.waiting = Some(t);
        }
        if self.waiting.is_some_and(|t| !double || now.duration_since(t) > WINDOW) {
            self.waiting = None;
            done.push(Press::Single);
        }
        done
    }

    /// When to call `poll` again although nothing was pressed.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        let since = now.duration_since(self.waiting?);
        Some(WINDOW.saturating_sub(since) + Duration::from_millis(5))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Poll at `now` with presses at the given times, all in milliseconds.
    fn poll(p: &mut Presses, start: Instant, times: &[u64], double: bool, now: u64) -> Vec<Press> {
        let at = |ms| start + Duration::from_millis(ms);
        let times: Vec<_> = times.iter().map(|&ms| at(ms)).collect();
        p.poll(&times, double, at(now))
    }

    #[test]
    fn without_a_double_action_presses_count_at_once() {
        let (mut p, t) = (Presses::default(), Instant::now());
        assert_eq!(poll(&mut p, t, &[0], false, 1), [Press::Single]);
        assert_eq!(p.wait(t), None);
        assert_eq!(poll(&mut p, t, &[600, 1200], false, 1201), [Press::Single, Press::Single]);
    }

    #[test]
    fn a_single_press_waits_for_a_second_one() {
        let (mut p, t) = (Presses::default(), Instant::now());
        assert_eq!(poll(&mut p, t, &[0], true, 10), []);
        assert!(p.wait(t).is_some());
        assert_eq!(poll(&mut p, t, &[], true, 300), []);
        assert_eq!(poll(&mut p, t, &[], true, 360), [Press::Single]);
        assert_eq!(poll(&mut p, t, &[], true, 900), []);
    }

    #[test]
    fn two_quick_presses_are_one_double_press() {
        let (mut p, t) = (Presses::default(), Instant::now());
        assert_eq!(poll(&mut p, t, &[0], true, 10), []);
        assert_eq!(poll(&mut p, t, &[250], true, 260), [Press::Double]);
        assert_eq!(poll(&mut p, t, &[], true, 900), []);
        // Seen late, both at once.
        assert_eq!(poll(&mut p, t, &[1000, 1200], true, 2000), [Press::Double]);
        // Too far apart; the second starts over.
        assert_eq!(poll(&mut p, t, &[3000, 3500], true, 3510), [Press::Single]);
        assert_eq!(poll(&mut p, t, &[3700], true, 3710), [Press::Double]);
    }
}
