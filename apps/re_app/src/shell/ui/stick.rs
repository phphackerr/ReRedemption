//! Leading the player with a stick, the one under a finger or a gamepad's.

use super::*;

/// Pushed out this far the player runs, and goes on running until it is let back to
/// `WALKS_AGAIN`.
const RUNS: f32 = 0.8;
const WALKS_AGAIN: f32 = 0.65;
/// Making less than this part of a step along a wall, a runner walks.
const RUN_SLIDES: f32 = 0.45;

impl WindowShell {
    /// Where the stick that leads the player points, right and forward as seen on the screen,
    /// and how far out it is, up to 1.
    pub(crate) fn walk_stick(&self) -> [f32; 2] {
        if self.hands.led_by == LedBy::Pad {
            self.pad_walk_stick()
        } else {
            self.touch_stick()
        }
    }

    /// Whether a stick leads the player.
    pub(crate) fn stick_walks(&self) -> bool {
        self.walk_stick() != [0.0; 2]
    }
}

/// Where a stick leads on the ground, seen by a camera turned to `camera_yaw`.
pub(crate) fn stick_heading([right, forward]: [f32; 2], camera_yaw: f32) -> [f32; 2] {
    let (sin, cos) = camera_yaw.sin_cos();
    let heading = [-cos * forward - sin * right, -sin * forward + cos * right];
    let length = heading[0].hypot(heading[1]).max(0.001);
    heading.map(|axis| axis / length)
}

/// Whether a player led by a stick held at `stick` runs, having run before or not.
pub(crate) fn stick_runs([right, forward]: [f32; 2], ran: bool) -> bool {
    right.hypot(forward) >= if ran { WALKS_AGAIN } else { RUNS }
}

/// Whether a run that makes `part` of its steps still looks like one.
pub(crate) fn run_shows(part: f32) -> bool {
    part >= RUN_SLIDES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stick_leads_the_way_it_points_on_the_screen() {
        // A camera turned to 0 looks along -x, with +y on its left.
        let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.001;
        assert!(near(stick_heading([0.0, 1.0], 0.0), [-1.0, 0.0]));
        assert!(near(stick_heading([0.0, -0.5], 0.0), [1.0, 0.0]));
        let half_turn = std::f32::consts::PI;
        assert!(near(stick_heading([0.0, 1.0], half_turn), [1.0, 0.0]));
    }

    #[test]
    fn a_runner_goes_on_running_until_the_stick_comes_well_back() {
        assert!(!stick_runs([0.0, 0.7], false));
        assert!(stick_runs([0.0, 0.9], false));
        assert!(stick_runs([0.0, 0.7], true));
        assert!(!stick_runs([0.0, 0.6], true));
    }
}
