//! Cutscene camera shots: where a scripted conversation camera looks from and at, worked out
//! once from where the two actors in the shot stand.

use glam::Vec3;

/// Two-actor shot: looking at the first actor from beside the second.
pub const CUTSCENE_SHOT_POV_A: i32 = 6;
/// Two-actor shot: both actors side on, seen from across the line between them.
pub const CUTSCENE_SHOT_ANGULAR_B: i32 = 2;

/// How far each shot height raises (or lowers) the direction the camera looks back from.
const ANGLE_RAISE: [f32; 5] = [-0.3, -0.25, 0.1, 0.5, 0.7];

/// The part of the space between the head and the floor a shot frames: heights are taken
/// this much taller than the head stands.
const HEAD_ROOM: f32 = 1.2;

/// One actor of a cutscene shot: where it stands and where its head is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutsceneShotActor {
    pub position: [f32; 3],
    pub head: [f32; 3],
}

/// Where a shot puts the camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutsceneShot {
    /// The point the camera looks at.
    pub target: [f32; 3],
    /// Where the camera stands.
    pub eye: [f32; 3],
    /// Field of view across the screen frame, in degrees.
    pub fov_degrees: f32,
}

/// The framing a shot kind sets up before a height, distance and side are picked.
struct ShotFrame {
    fov_degrees: f32,
    /// Framing point at the shot's longest reach.
    far_point: Vec3,
    /// Framing point at the shot's closest reach.
    near_point: Vec3,
    /// Direction from the framed point back to the camera, flat.
    back: Vec3,
    max_reach: f32,
    min_reach: f32,
}

impl ShotFrame {
    /// The five distances a script picks from: extreme close-up, close-up, medium, full, long.
    fn reaches(&self) -> [f32; 5] {
        let span = self.max_reach - self.min_reach;
        [
            self.min_reach,
            self.min_reach + span * 0.25,
            self.min_reach + span * 0.5,
            self.max_reach,
            self.max_reach * 2.0,
        ]
    }
}

/// Twice the tangent of half a field of view given in degrees: the width of view per unit of
/// distance.
fn view_width_per_unit(half_fov_degrees: f32) -> f32 {
    2.0 * half_fov_degrees.to_radians().tan()
}

fn two_actor_frame(
    shot: i32,
    first: CutsceneShotActor,
    second: CutsceneShotActor,
) -> Option<ShotFrame> {
    let first_position = Vec3::from_array(first.position);
    let second_position = Vec3::from_array(second.position);
    let first_head = Vec3::from_array(first.head);
    let second_head = Vec3::from_array(second.head);
    let between = second_position - first_position;
    let across = between.cross(Vec3::Z).normalize_or_zero();
    match shot {
        CUTSCENE_SHOT_POV_A => {
            let width = view_width_per_unit(22.556_39);
            let height = (first_head.z - first_position.z) * HEAD_ROOM;
            // The camera looks back along the line between the actors, a quarter turn
            // from across it.
            let back = Vec3::new(-across.y, across.x, across.z);
            Some(ShotFrame {
                fov_degrees: 60.0,
                far_point: first_position + Vec3::Z * (height * 0.5),
                near_point: first_head,
                back,
                max_reach: height / width,
                min_reach: height * 0.2 / width,
            })
        }
        CUTSCENE_SHOT_ANGULAR_B => {
            let width = view_width_per_unit(27.5);
            let span = first_position.distance(second_position) * HEAD_ROOM;
            let head_middle = (first_head + second_head) * 0.5;
            let feet_middle = (first_position + second_position) * 0.5;
            let middle = (head_middle + feet_middle) * 0.5;
            Some(ShotFrame {
                fov_degrees: 55.0,
                far_point: middle,
                near_point: middle,
                back: across,
                max_reach: span * 4.0 / width,
                min_reach: span / width,
            })
        }
        _ => None,
    }
}

/// The camera a script's shot asks for, framed on `first` and `second`. `side` set looks
/// from the other side of the actors. `None` for a shot this camera cannot frame.
pub fn cutscene_shot(
    shot: i32,
    angle: i32,
    distance: i32,
    side: bool,
    first: CutsceneShotActor,
    second: CutsceneShotActor,
) -> Option<CutsceneShot> {
    let angle_raise = *ANGLE_RAISE.get(usize::try_from(angle).ok()?)?;
    let frame = two_actor_frame(shot, first, second)?;
    let reach = *frame.reaches().get(usize::try_from(distance).ok()?)?;
    let span = frame.max_reach - frame.min_reach;
    let framing = if span.is_finite() && span != 0.0 {
        (reach.clamp(frame.min_reach, frame.max_reach) - frame.min_reach) / span
    } else {
        0.0
    };
    let target = (frame.far_point - frame.near_point) * framing + frame.near_point;
    let mut back = if side { -frame.back } else { frame.back };
    back.z += angle_raise;
    let back = back.normalize_or_zero();
    let eye = target + back * reach;
    if !target.is_finite() || !eye.is_finite() {
        return None;
    }
    Some(CutsceneShot {
        target: target.to_array(),
        eye: eye.to_array(),
        fov_degrees: frame.fov_degrees.clamp(0.0, 360.0),
    })
}

/// How far along a camera move is, eased in and out: `elapsed_ms` of `total_ms`.
pub fn cutscene_move_progress(elapsed_ms: i32, total_ms: i32) -> f32 {
    if total_ms <= 0 {
        return 1.0;
    }
    let part = elapsed_ms.clamp(0, total_ms) as f32 / total_ms as f32;
    let angle = (180.0 - part * 180.0).to_radians();
    (angle.cos() + 1.0) * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(x: f32, y: f32) -> CutsceneShotActor {
        CutsceneShotActor {
            position: [x, y, 0.0],
            head: [x, y, 60.0],
        }
    }

    #[test]
    fn an_angular_shot_looks_across_the_middle_of_the_pair() {
        let shot = cutscene_shot(
            CUTSCENE_SHOT_ANGULAR_B,
            2,
            0,
            false,
            actor(0.0, 0.0),
            actor(100.0, 0.0),
        )
        .expect("shot");
        // Halfway between the feet and the heads, halfway between the actors.
        assert_eq!(shot.target, [50.0, 0.0, 30.0]);
        assert_eq!(shot.fov_degrees, 55.0);
        // Extreme close-up stands as far off as the pair's span fills the view.
        let reach = 120.0 / (2.0 * 27.5f32.to_radians().tan());
        let back = Vec3::new(0.0, -1.0, 0.1).normalize();
        let eye = Vec3::from_array(shot.target) + back * reach;
        assert!(Vec3::from_array(shot.eye).distance(eye) < 1.0e-3);
    }

    #[test]
    fn a_point_of_view_shot_looks_back_along_the_pair_and_side_turns_it_round() {
        let first = actor(0.0, 0.0);
        let second = actor(100.0, 0.0);
        let near = cutscene_shot(CUTSCENE_SHOT_POV_A, 2, 0, false, first, second).expect("shot");
        // The closest shot frames the head; the camera stands towards the second actor.
        assert_eq!(near.target, [0.0, 0.0, 60.0]);
        assert!(near.eye[0] > 0.0);
        assert_eq!(near.fov_degrees, 60.0);
        let far = cutscene_shot(CUTSCENE_SHOT_POV_A, 2, 3, true, first, second).expect("shot");
        // The full shot frames the middle of the body, from beyond the first actor.
        assert_eq!(far.target, [0.0, 0.0, 36.0]);
        assert!(far.eye[0] < 0.0);
    }

    #[test]
    fn other_shots_and_out_of_range_picks_frame_nothing() {
        let (first, second) = (actor(0.0, 0.0), actor(100.0, 0.0));
        assert!(cutscene_shot(4, 2, 2, false, first, second).is_none());
        assert!(cutscene_shot(CUTSCENE_SHOT_POV_A, 5, 2, false, first, second).is_none());
        assert!(cutscene_shot(CUTSCENE_SHOT_POV_A, 2, 5, false, first, second).is_none());
    }

    #[test]
    fn a_camera_move_eases_in_and_out() {
        assert_eq!(cutscene_move_progress(0, 5000), 0.0);
        assert!((cutscene_move_progress(2500, 5000) - 0.5).abs() < 1.0e-6);
        assert!((cutscene_move_progress(5000, 5000) - 1.0).abs() < 1.0e-6);
        assert!(cutscene_move_progress(1000, 5000) < 0.2);
        assert_eq!(cutscene_move_progress(0, 0), 1.0);
    }
}
