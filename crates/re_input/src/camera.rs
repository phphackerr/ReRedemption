//! The gameplay camera's controls: turn and tilt speeds, zoom, and how far the camera sits.
//!
//! Angles follow the game's own convention: pitch is negative while the camera looks down, and
//! yaw changes are in degrees with the same sense as the player's heading.

/// How the player steers the character and the camera.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ControlScheme {
    /// Click to move; the camera turns at the window edges and with the number pad.
    #[default]
    Classic,
    /// WASD movement, right-button drag to look, mouse wheel zoom.
    Free,
}

/// Steepest the camera may look down at the player, in degrees.
pub const PLAYER_CAMERA_PITCH_MIN_DEGREES: f32 = -80.0;
/// Flattest the camera may look at the player, in degrees.
pub const PLAYER_CAMERA_PITCH_MAX_DEGREES: f32 = -20.0;
/// Fastest the camera turns or tilts, in degrees per second.
pub const PLAYER_CAMERA_RATE_LIMIT: f32 = 180.0;
/// Turn or tilt speed a held camera key asks for, in degrees per second.
pub const PLAYER_CAMERA_KEY_RATE: f32 = 180.0;
/// Camera distance at the flattest pitch, before zoom.
pub const PLAYER_CAMERA_NEAR_DISTANCE: f32 = 300.0;
/// Camera distance at the steepest pitch, before zoom.
pub const PLAYER_CAMERA_FAR_DISTANCE: f32 = 512.0;
/// Smallest zoom factor; 1.0 keeps the full distance.
pub const PLAYER_CAMERA_ZOOM_MIN: f32 = 0.1;
/// How fast a held zoom key changes the zoom factor, per second.
pub const PLAYER_CAMERA_ZOOM_PER_SECOND: f32 = 0.5;
/// How fast the camera's distance follows the distance it aims for, in units per second.
pub const PLAYER_CAMERA_DISTANCE_SPEED: f32 = 1000.0;
/// Radius of the sphere that keeps the camera off walls between it and the player.
pub const PLAYER_CAMERA_COLLISION_RADIUS: f32 = 10.0;
/// Degrees the camera turns or tilts per unit of mouse motion while free look is held.
pub const PLAYER_CAMERA_FREE_LOOK_DEGREES_PER_COUNT: f32 = 0.5;

/// The edges of the screen where pushing the mouse turns or tilts the camera.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScreenEdges {
    pub left_or_right: bool,
    pub top_or_bottom: bool,
}

impl ScreenEdges {
    pub fn any(self) -> bool {
        self.left_or_right || self.top_or_bottom
    }
}

/// The edge zones `point` lies in. The zones are two units thick on the 640x480 UI canvas and
/// run along the whole screen.
pub fn screen_edges_at(point: [f32; 2], width: f32, height: f32) -> ScreenEdges {
    if !(width > 0.0 && height > 0.0) {
        return ScreenEdges::default();
    }
    let x = point[0] * 640.0 / width;
    let y = point[1] * 480.0 / height;
    let inside_x = (0.0..=640.0).contains(&x);
    let inside_y = (0.0..=480.0).contains(&y);
    ScreenEdges {
        left_or_right: inside_y && (x <= 2.0 || x >= 638.0),
        top_or_bottom: inside_x && (y <= 2.0 || y >= 478.0),
    }
}

/// Turn and tilt speeds and the zoom factor of the camera that follows the player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerCameraRig {
    /// Degrees per second; positive turns the view to the left.
    pub yaw_rate: f32,
    /// Degrees per second; positive raises the camera's pitch towards level.
    pub pitch_rate: f32,
    /// Scales the camera distance, from [`PLAYER_CAMERA_ZOOM_MIN`] to 1.
    pub zoom: f32,
    /// Pushing the mouse against the top or bottom edge tilts the camera.
    pub mouse_pitch: bool,
}

impl Default for PlayerCameraRig {
    fn default() -> Self {
        Self {
            yaw_rate: 0.0,
            pitch_rate: 0.0,
            zoom: 1.0,
            mouse_pitch: true,
        }
    }
}

impl PlayerCameraRig {
    pub fn add_yaw_rate(&mut self, degrees_per_second: f32) {
        self.yaw_rate = (self.yaw_rate + degrees_per_second)
            .clamp(-PLAYER_CAMERA_RATE_LIMIT, PLAYER_CAMERA_RATE_LIMIT);
    }

    pub fn add_pitch_rate(&mut self, degrees_per_second: f32) {
        self.pitch_rate = (self.pitch_rate + degrees_per_second)
            .clamp(-PLAYER_CAMERA_RATE_LIMIT, PLAYER_CAMERA_RATE_LIMIT);
    }

    pub fn add_zoom(&mut self, amount: f32) {
        self.zoom = (self.zoom + amount).clamp(PLAYER_CAMERA_ZOOM_MIN, 1.0);
    }

    /// Mouse motion pushing into the screen edges the cursor sits in speeds up the turn (left
    /// and right edges) or, when mouse pitch is on, the tilt (top and bottom edges).
    pub fn push_edges(&mut self, edges: ScreenEdges, motion: [f32; 2]) {
        if edges.left_or_right && motion[0] != 0.0 {
            self.add_yaw_rate(-motion[0]);
        }
        if edges.top_or_bottom && self.mouse_pitch && motion[1] != 0.0 {
            self.add_pitch_rate(-motion[1]);
        }
    }

    /// Advances `pitch_degrees` by the tilt speed over `dt` seconds, kept within the pitch
    /// limits, and returns how many degrees the camera turns.
    pub fn advance(&self, pitch_degrees: &mut f32, dt: f32) -> f32 {
        *pitch_degrees = clamp_pitch(*pitch_degrees + self.pitch_rate * dt);
        self.yaw_rate * dt
    }

    /// Ends a frame. The speeds the keys and the mouse asked for only last one frame, except
    /// while the cursor rests in an edge zone, where the camera keeps turning.
    pub fn end_frame(&mut self, cursor_in_edge_zone: bool) {
        if !cursor_in_edge_zone {
            self.yaw_rate = 0.0;
            self.pitch_rate = 0.0;
        }
    }

    pub fn is_moving(&self) -> bool {
        self.yaw_rate != 0.0 || self.pitch_rate != 0.0
    }

    /// Distance from the player for `pitch_degrees`: closer as the view flattens, farther as it
    /// looks down, scaled by the zoom.
    pub fn distance(&self, pitch_degrees: f32) -> f32 {
        let span = PLAYER_CAMERA_PITCH_MAX_DEGREES - PLAYER_CAMERA_PITCH_MIN_DEGREES;
        let along = ((clamp_pitch(pitch_degrees) - PLAYER_CAMERA_PITCH_MIN_DEGREES) / span * 90.0)
            .abs()
            .to_radians();
        let distance = PLAYER_CAMERA_NEAR_DISTANCE
            + (PLAYER_CAMERA_FAR_DISTANCE - PLAYER_CAMERA_NEAR_DISTANCE) * along.cos();
        distance * self.zoom
    }
}

/// Turn and tilt, in degrees, for `motion` while free look is held: moving the mouse right
/// turns the view right and moving it down tilts the camera down.
pub fn free_look_degrees(motion: [f32; 2]) -> (f32, f32) {
    (
        -motion[0] * PLAYER_CAMERA_FREE_LOOK_DEGREES_PER_COUNT,
        -motion[1] * PLAYER_CAMERA_FREE_LOOK_DEGREES_PER_COUNT,
    )
}

/// Moves `current` towards `target` at [`PLAYER_CAMERA_DISTANCE_SPEED`] over `dt` seconds.
pub fn ease_camera_distance(current: f32, target: f32, dt: f32) -> f32 {
    let step = PLAYER_CAMERA_DISTANCE_SPEED * dt.max(0.0);
    if current < target {
        (current + step).min(target)
    } else {
        (current - step).max(target)
    }
}

/// Distance the camera may keep when a wall lies `hit_distance` away along its line to the
/// player: the sphere around the camera stops against the wall.
pub fn camera_distance_before_wall(hit_distance: f32) -> f32 {
    (hit_distance - PLAYER_CAMERA_COLLISION_RADIUS).max(0.0)
}

/// Steepest the first-person view may look up or down, in degrees.
pub const FIRST_PERSON_PITCH_LIMIT_DEGREES: f32 = 80.0;
/// Height above the player's position the first-person view uses when the model has no
/// helmet tag, and the height the following camera aims at.
pub const PLAYER_CAMERA_AIM_HEIGHT: f32 = 128.0;

pub fn clamp_first_person_pitch(pitch_degrees: f32) -> f32 {
    pitch_degrees.clamp(
        -FIRST_PERSON_PITCH_LIMIT_DEGREES,
        FIRST_PERSON_PITCH_LIMIT_DEGREES,
    )
}

/// Seconds the player must keep a heading before the camera starts turning behind them.
pub const AUTO_SLEW_DELAY_SECONDS: f32 = 1.0;
/// Seconds the camera takes to turn behind the player.
pub const AUTO_SLEW_DURATION_SECONDS: f32 = 2.0;
/// Cosine of the largest heading change (10 degrees) that still counts as the same heading.
pub const AUTO_SLEW_HEADING_TOLERANCE: f32 = 0.9848;

/// Turns the camera back behind the player once the player has kept a heading for a moment.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AutoSlew {
    heading: Option<[f32; 2]>,
    start: f32,
    started: bool,
    finished: bool,
    from: [f32; 2],
    delta: [f32; 2],
}

impl AutoSlew {
    /// Forgets the heading, e.g. when the camera starts following the player afresh.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Updates the slew at `now` seconds for the player's heading `player_forward` and the
    /// view's heading `view_forward`, both horizontal. Returns the heading the view takes this
    /// frame while the camera is turning.
    pub fn update(
        &mut self,
        now: f32,
        player_forward: [f32; 2],
        view_forward: [f32; 2],
    ) -> Option<[f32; 2]> {
        let forward = normalize2(player_forward)?;
        let same_heading = self
            .heading
            .is_some_and(|heading| dot2(heading, forward) >= AUTO_SLEW_HEADING_TOLERANCE);
        if !same_heading {
            *self = Self {
                heading: Some(forward),
                start: now + AUTO_SLEW_DELAY_SECONDS,
                ..Self::default()
            };
            return None;
        }
        if now < self.start || self.finished {
            return None;
        }
        if !self.started {
            let from = normalize2(view_forward)?;
            self.from = from;
            self.delta = [forward[0] - from[0], forward[1] - from[1]];
            self.started = true;
        }
        let remaining = AUTO_SLEW_DURATION_SECONDS - (now - self.start);
        let angle = (remaining / AUTO_SLEW_DURATION_SECONDS * 180.0).to_radians();
        let along = (angle.cos() + 1.0) * 0.5;
        if now >= self.start + AUTO_SLEW_DURATION_SECONDS {
            self.finished = true;
        }
        normalize2([
            self.from[0] + self.delta[0] * along,
            self.from[1] + self.delta[1] * along,
        ])
    }
}

fn dot2(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

fn normalize2(v: [f32; 2]) -> Option<[f32; 2]> {
    let length = dot2(v, v).sqrt();
    (length > 1e-6 && length.is_finite()).then(|| [v[0] / length, v[1] / length])
}

pub fn clamp_pitch(pitch_degrees: f32) -> f32 {
    pitch_degrees.clamp(
        PLAYER_CAMERA_PITCH_MIN_DEGREES,
        PLAYER_CAMERA_PITCH_MAX_DEGREES,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_follows_pitch_and_zoom() {
        let rig = PlayerCameraRig::default();
        assert!((rig.distance(-30.0) - 354.87).abs() < 0.01);
        assert!((rig.distance(-20.0) - PLAYER_CAMERA_NEAR_DISTANCE).abs() < 0.01);
        assert!((rig.distance(-80.0) - PLAYER_CAMERA_FAR_DISTANCE).abs() < 0.01);
        let zoomed = PlayerCameraRig { zoom: 0.5, ..rig };
        assert!((zoomed.distance(-20.0) - 150.0).abs() < 0.01);
    }

    #[test]
    fn key_speeds_last_one_frame_but_edge_pushes_keep_turning() {
        let mut rig = PlayerCameraRig::default();
        rig.add_yaw_rate(PLAYER_CAMERA_KEY_RATE);
        rig.add_yaw_rate(PLAYER_CAMERA_KEY_RATE);
        assert_eq!(rig.yaw_rate, PLAYER_CAMERA_RATE_LIMIT);
        rig.end_frame(false);
        assert!(!rig.is_moving());

        let right = screen_edges_at([1279.0, 300.0], 1280.0, 720.0);
        assert!(right.left_or_right && !right.top_or_bottom);
        rig.push_edges(right, [12.0, 0.0]);
        assert_eq!(rig.yaw_rate, -12.0);
        rig.end_frame(right.any());
        assert_eq!(rig.yaw_rate, -12.0);
        let mut pitch = -30.0;
        assert_eq!(rig.advance(&mut pitch, 0.5), -6.0);
    }

    #[test]
    fn pitch_stays_within_limits() {
        let rig = PlayerCameraRig {
            pitch_rate: -180.0,
            ..PlayerCameraRig::default()
        };
        let mut pitch = -30.0;
        rig.advance(&mut pitch, 1.0);
        assert_eq!(pitch, PLAYER_CAMERA_PITCH_MIN_DEGREES);
    }

    #[test]
    fn distance_eases_out_and_stops_at_walls() {
        assert_eq!(ease_camera_distance(100.0, 354.0, 0.1), 200.0);
        assert_eq!(ease_camera_distance(300.0, 354.0, 0.1), 354.0);
        assert_eq!(ease_camera_distance(400.0, 354.0, 0.01), 390.0);
        assert_eq!(camera_distance_before_wall(60.0), 50.0);
        assert_eq!(camera_distance_before_wall(4.0), 0.0);
    }

    #[test]
    fn auto_slew_waits_for_a_steady_heading_then_eases_behind_the_player() {
        let mut slew = AutoSlew::default();
        let player = [1.0, 0.0];
        let view = [0.0, 1.0];
        assert_eq!(slew.update(0.0, player, view), None);
        assert_eq!(slew.update(0.5, player, view), None);
        let first = slew.update(1.0, player, view).expect("turning starts");
        assert!((first[0] - 0.0).abs() < 1e-5 && (first[1] - 1.0).abs() < 1e-5);
        let middle = slew.update(2.0, player, view).expect("turning");
        assert!((middle[0] - middle[1]).abs() < 1e-5);
        let last = slew.update(3.0, player, view).expect("turn ends");
        assert!((last[0] - 1.0).abs() < 1e-5);
        assert_eq!(slew.update(3.5, player, view), None);
        // A new heading starts the wait again.
        assert_eq!(slew.update(4.0, [0.0, -1.0], view), None);
    }

    #[test]
    fn middle_of_the_screen_is_no_edge() {
        assert!(!screen_edges_at([640.0, 360.0], 1280.0, 720.0).any());
        assert!(screen_edges_at([640.0, 0.0], 1280.0, 720.0).top_or_bottom);
    }
}
