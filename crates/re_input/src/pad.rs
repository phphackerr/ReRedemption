//! A gamepad: its buttons and sticks, whichever system tells of them.

use std::time::{Duration, Instant};

/// A button that is down this long is held.
const HOLD: Duration = Duration::from_millis(320);
/// A held arrow goes on after the first and then after the second time.
const REPEATS: [Duration; 2] = [Duration::from_millis(380), Duration::from_millis(110)];
/// A stick rests this near to its middle and is all the way out this far from it.
const STICK_REST: f32 = 0.22;
const STICK_FULL: f32 = 0.95;

/// The buttons, by where they are: the letters on them differ between makers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadButton {
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    LeftTrigger,
    RightTrigger,
    LeftStick,
    RightStick,
    Start,
    Select,
    Up,
    Down,
    Left,
    Right,
}

/// Something that changed on a gamepad. The sticks tell where they are, right and up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PadChange {
    Button(PadButton, bool),
    LeftStick([f32; 2]),
    RightStick([f32; 2]),
    /// The gamepad is no longer there.
    Gone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadAct {
    Pressed(PadButton),
    /// A button was let go; whether it was held by then.
    Released(PadButton, bool),
}

#[derive(Debug, Clone, Copy)]
struct Press {
    button: PadButton,
    since: Instant,
    held: bool,
    repeats_at: Instant,
}

/// What is pressed and where the sticks are.
#[derive(Debug, Clone, Default)]
pub struct PadInputState {
    presses: Vec<Press>,
    left: [f32; 2],
    right: [f32; 2],
}

/// Where a stick leads: nowhere near its middle, and evenly from there on.
fn led_out([right, up]: [f32; 2]) -> [f32; 2] {
    let out = right.hypot(up);
    if !out.is_finite() || out <= STICK_REST {
        return [0.0; 2];
    }
    let part = ((out - STICK_REST) / (STICK_FULL - STICK_REST)).min(1.0);
    [right / out * part, up / out * part]
}

impl PadInputState {
    pub fn change(&mut self, change: PadChange, now: Instant) -> Option<PadAct> {
        match change {
            PadChange::Button(button, true) => {
                if self.button_down(button) {
                    return None;
                }
                self.presses.push(Press {
                    button,
                    since: now,
                    held: false,
                    repeats_at: now + REPEATS[0],
                });
                Some(PadAct::Pressed(button))
            }
            PadChange::Button(button, false) => {
                let place = self.presses.iter().position(|it| it.button == button)?;
                let press = self.presses.remove(place);
                Some(PadAct::Released(button, press.held))
            }
            PadChange::LeftStick(at) => {
                self.left = at;
                None
            }
            PadChange::RightStick(at) => {
                self.right = at;
                None
            }
            PadChange::Gone => {
                *self = Self::default();
                None
            }
        }
    }

    /// The buttons that have just been down for long enough to be held.
    pub fn holds(&mut self, now: Instant) -> Vec<PadButton> {
        let mut held = Vec::new();
        for press in &mut self.presses {
            if !press.held && now.saturating_duration_since(press.since) >= HOLD {
                press.held = true;
                held.push(press.button);
            }
        }
        held
    }

    /// The arrows that are due to act once more, being held.
    pub fn repeats(&mut self, now: Instant) -> Vec<PadButton> {
        let mut again = Vec::new();
        for press in &mut self.presses {
            let arrow = matches!(
                press.button,
                PadButton::Up | PadButton::Down | PadButton::Left | PadButton::Right
            );
            if arrow && now >= press.repeats_at {
                press.repeats_at = now + REPEATS[1];
                again.push(press.button);
            }
        }
        again
    }

    pub fn button_down(&self, button: PadButton) -> bool {
        self.presses.iter().any(|press| press.button == button)
    }

    pub fn left_stick(&self) -> [f32; 2] {
        led_out(self.left)
    }

    pub fn right_stick(&self) -> [f32; 2] {
        led_out(self.right)
    }

    /// Whether anything is pressed or led out.
    pub fn is_used(&self) -> bool {
        !self.presses.is_empty() || self.left_stick() != [0.0; 2] || self.right_stick() != [0.0; 2]
    }

    /// Forgets the buttons that are down: letting go of them does nothing any more.
    pub fn let_go(&mut self) {
        self.presses.clear();
    }
}

/// The one of `places` (left, top, width and height) that an arrow pointing `way` leads to
/// from `from`: a near one straight ahead before those further off or aside.
pub fn next_place(from: [f32; 2], way: [f32; 2], places: &[[f32; 4]]) -> Option<usize> {
    const ASIDE: f32 = 2.5;
    let far = |[x, y, width, height]: [f32; 4]| {
        let middle = [x + width * 0.5 - from[0], y + height * 0.5 - from[1]];
        let ahead = middle[0] * way[0] + middle[1] * way[1];
        // What `from` is on lies nowhere from it.
        let on = from[0] >= x && from[0] < x + width && from[1] >= y && from[1] < y + height;
        // A place as wide as the way to it is not aside.
        let half = (width * way[1].abs() + height * way[0].abs()) * 0.5;
        let aside = (middle[0] * way[1] - middle[1] * way[0]).abs();
        let gap = (aside - half).max(0.0);
        (!on && ahead > 1.0 && gap <= ahead * 3.0)
            .then_some(ahead + gap * ASIDE + aside.min(half) * 0.3)
    };
    places
        .iter()
        .enumerate()
        .filter_map(|(index, &place)| Some((far(place)?, index)))
        .min_by(|(a, _), (b, _)| a.total_cmp(b))
        .map(|(_, index)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_is_pressed_once_and_tells_whether_it_was_held() {
        let mut pad = PadInputState::default();
        let start = Instant::now();
        let down = PadChange::Button(PadButton::North, true);
        let up = PadChange::Button(PadButton::North, false);
        assert_eq!(
            pad.change(down, start),
            Some(PadAct::Pressed(PadButton::North))
        );
        assert_eq!(pad.change(down, start), None);
        assert!(pad.holds(start).is_empty());
        assert_eq!(pad.holds(start + HOLD), [PadButton::North]);
        assert!(pad.holds(start + HOLD * 2).is_empty());
        assert_eq!(
            pad.change(up, start + HOLD * 2),
            Some(PadAct::Released(PadButton::North, true))
        );
        assert_eq!(pad.change(up, start + HOLD * 2), None);
        pad.change(down, start);
        assert_eq!(
            pad.change(up, start),
            Some(PadAct::Released(PadButton::North, false))
        );
    }

    #[test]
    fn only_arrows_repeat() {
        let mut pad = PadInputState::default();
        let start = Instant::now();
        pad.change(PadChange::Button(PadButton::Left, true), start);
        pad.change(PadChange::Button(PadButton::South, true), start);
        assert!(pad.repeats(start).is_empty());
        let later = start + REPEATS[0];
        assert_eq!(pad.repeats(later), [PadButton::Left]);
        assert!(pad.repeats(later).is_empty());
        assert_eq!(pad.repeats(later + REPEATS[1]), [PadButton::Left]);
    }

    #[test]
    fn a_stick_rests_round_its_middle() {
        let mut pad = PadInputState::default();
        let now = Instant::now();
        pad.change(PadChange::LeftStick([0.15, -0.1]), now);
        assert_eq!(pad.left_stick(), [0.0; 2]);
        assert!(!pad.is_used());
        pad.change(PadChange::LeftStick([0.0, -1.0]), now);
        assert_eq!(pad.left_stick(), [0.0, -1.0]);
        pad.change(PadChange::LeftStick([0.8, 0.8]), now);
        let [x, y] = pad.left_stick();
        assert!((x.hypot(y) - 1.0).abs() < 0.001);
        pad.change(PadChange::Gone, now);
        assert!(!pad.is_used());
    }

    #[test]
    fn arrows_go_to_the_nearest_place_ahead() {
        // Two rows of three cells and a wide button under them.
        let mut places: Vec<_> = (0..6)
            .map(|cell| {
                [
                    (cell % 3) as f32 * 30.0,
                    (cell / 3) as f32 * 30.0,
                    28.0,
                    28.0,
                ]
            })
            .collect();
        places.push([0.0, 80.0, 90.0, 20.0]);
        let from = |place: usize| {
            let [x, y, w, h]: [f32; 4] = places[place];
            [x + w * 0.5, y + h * 0.5]
        };
        assert_eq!(next_place(from(0), [1.0, 0.0], &places), Some(1));
        assert_eq!(next_place(from(1), [0.0, 1.0], &places), Some(4));
        assert_eq!(next_place(from(5), [0.0, 1.0], &places), Some(6));
        assert_eq!(next_place(from(3), [0.0, 1.0], &places), Some(6));
        assert_eq!(next_place(from(6), [0.0, -1.0], &places), Some(4));
        assert_eq!(next_place(from(2), [1.0, 0.0], &places), None);
        assert_eq!(next_place(from(0), [0.0, -1.0], &places), None);
    }
}
