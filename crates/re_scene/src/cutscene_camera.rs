//! Cutscene camera shots: where a scripted conversation camera looks from and at, worked out
//! once from where the two actors in the shot stand.

use glam::Vec3;

/// Two-actor shot: the second actor's face over the first, seen from off the first one's side.
pub const CUTSCENE_SHOT_ANGULAR_A: i32 = 1;
/// Both actors side on, seen from across the line between them; one actor alone, from its
/// right.
pub const CUTSCENE_SHOT_ANGULAR_B: i32 = 2;
/// Two-actor shot: the first actor over the second, seen from off the second one's side.
pub const CUTSCENE_SHOT_ANGULAR_C: i32 = 3;
/// Looking at the first actor from beside the second; one actor alone, from in front.
pub const CUTSCENE_SHOT_POV_A: i32 = 6;
/// Looking at the second actor from beside the first; one actor alone, from behind.
pub const CUTSCENE_SHOT_POV_C: i32 = 7;

/// How far each shot height raises (or lowers) the direction the camera looks back from.
const ANGLE_RAISE: [f32; 5] = [-0.3, -0.25, 0.1, 0.5, 0.7];

/// The part of the space between the head and the floor a shot frames: heights are taken
/// this much taller than the head stands.
const HEAD_ROOM: f32 = 1.2;

/// The same for a shot of one actor alone.
const LONE_HEAD_ROOM: f32 = 1.25;

/// One actor of a cutscene shot: where it stands, where its head is and which way it faces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutsceneShotActor {
    pub position: [f32; 3],
    pub head: [f32; 3],
    pub forward: [f32; 3],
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
    /// The five distances a script picks from, closest first.
    reaches: [f32; 5],
}

/// The distances most shots offer: extreme close-up, close-up, medium, full, long.
fn spread_reaches(min_reach: f32, max_reach: f32) -> [f32; 5] {
    let span = max_reach - min_reach;
    [
        min_reach,
        min_reach + span * 0.25,
        min_reach + span * 0.5,
        max_reach,
        max_reach * 2.0,
    ]
}

/// Turns a flat direction about the vertical by `degrees`, counter-clockwise seen from above.
fn turn_about_vertical(direction: Vec3, degrees: f32) -> Vec3 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Vec3::new(
        direction.x * cos - direction.y * sin,
        direction.x * sin + direction.y * cos,
        direction.z,
    )
}

fn sin_degrees(degrees: f32) -> f32 {
    degrees.to_radians().sin()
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
    let first_height = (first_head.z - first_position.z) * HEAD_ROOM;
    let second_height = (second_head.z - second_position.z) * HEAD_ROOM;
    match shot {
        CUTSCENE_SHOT_ANGULAR_A => {
            // The camera stands where the second actor's face is seen past the first: the
            // two sight lines and the line between the actors make triangles of fixed angles.
            let apart = first_position.distance(second_position);
            if !(apart > 0.0) {
                return None;
            }
            let first_leg = apart * sin_degrees(97.5) / sin_degrees(45.0);
            let second_leg = first_leg * sin_degrees(22.5) / sin_degrees(120.0);
            let width = view_width_per_unit(16.917_294);
            let min_reach = first_height * 0.2 / width;
            let max_reach = second_leg * sin_degrees(37.5) / sin_degrees(22.5);
            let along = (apart - second_leg) / apart;
            let middle_height = (second_height - first_height) * 0.5 + first_height;
            let far_point = first_position
                + (second_position - first_position) * along
                + Vec3::Z * (middle_height * 0.5);
            let span = max_reach - min_reach;
            Some(ShotFrame {
                fov_degrees: 45.0,
                far_point,
                near_point: second_head,
                back: turn_about_vertical(across, -60.0),
                max_reach,
                min_reach,
                reaches: [
                    min_reach,
                    min_reach + span * 0.5,
                    max_reach,
                    max_reach * 1.5,
                    max_reach * 2.0,
                ],
            })
        }
        CUTSCENE_SHOT_POV_A => {
            let width = view_width_per_unit(22.556_39);
            let height = first_height;
            // The camera looks back along the line between the actors, a quarter turn
            // from across it.
            let back = turn_about_vertical(across, 90.0);
            let (max_reach, min_reach) = (height / width, height * 0.2 / width);
            Some(ShotFrame {
                fov_degrees: 60.0,
                far_point: first_position + Vec3::Z * (height * 0.5),
                near_point: first_head,
                back,
                max_reach,
                min_reach,
                reaches: spread_reaches(min_reach, max_reach),
            })
        }
        CUTSCENE_SHOT_ANGULAR_B => {
            let width = view_width_per_unit(27.5);
            let span = first_position.distance(second_position) * HEAD_ROOM;
            let head_middle = (first_head + second_head) * 0.5;
            let feet_middle = (first_position + second_position) * 0.5;
            let middle = (head_middle + feet_middle) * 0.5;
            let (max_reach, min_reach) = (span * 4.0 / width, span / width);
            Some(ShotFrame {
                fov_degrees: 55.0,
                far_point: middle,
                near_point: middle,
                back: across,
                max_reach,
                min_reach,
                reaches: spread_reaches(min_reach, max_reach),
            })
        }
        CUTSCENE_SHOT_ANGULAR_C => {
            // The triangles of the angular A shot, laid out from the second actor.
            let apart = first_position.distance(second_position);
            if !(apart > 0.0) {
                return None;
            }
            let first_leg = apart * sin_degrees(97.5) / sin_degrees(45.0);
            let second_leg = first_leg * sin_degrees(22.5) / sin_degrees(120.0);
            let min_reach = second_leg * sin_degrees(37.5) / sin_degrees(22.5);
            let max_reach = min_reach * 2.0;
            let along = (apart - second_leg) / apart;
            let middle_height = (second_height - first_height) * 0.5 + first_height;
            let point = second_position
                + (first_position - second_position) * along
                + Vec3::Z * (middle_height * 0.5);
            Some(ShotFrame {
                fov_degrees: 45.0,
                far_point: point,
                near_point: point,
                back: turn_about_vertical(across, 60.0),
                max_reach,
                min_reach,
                reaches: spread_reaches(min_reach, max_reach),
            })
        }
        CUTSCENE_SHOT_POV_C => {
            let width = view_width_per_unit(22.556_39);
            let (max_reach, min_reach) = (second_height / width, second_height * 0.2 / width);
            Some(ShotFrame {
                fov_degrees: 60.0,
                far_point: (second_head + second_position) * 0.5,
                near_point: second_head,
                back: turn_about_vertical(across, -90.0),
                max_reach,
                min_reach,
                reaches: spread_reaches(min_reach, max_reach),
            })
        }
        _ => None,
    }
}

/// A shot of one actor alone, seen from around it by the way it faces.
fn lone_actor_frame(shot: i32, actor: CutsceneShotActor) -> Option<ShotFrame> {
    let position = Vec3::from_array(actor.position);
    let head = Vec3::from_array(actor.head);
    let forward = Vec3::from_array(actor.forward);
    let right = turn_about_vertical(forward, -90.0);
    let height = (head.z - position.z) * LONE_HEAD_ROOM;
    // Field of view, half the angle the actor's height fills, the closest and the longest
    // reach as parts of the one at which it does, and where the camera stands.
    let (fov_degrees, half_angle, nearest, farthest, back) = match shot {
        CUTSCENE_SHOT_ANGULAR_A => (
            45.0,
            16.917_294,
            0.2,
            1.0,
            turn_about_vertical(right, -50.0),
        ),
        CUTSCENE_SHOT_ANGULAR_B => (45.0, 22.5, 1.0, 4.0, right),
        CUTSCENE_SHOT_ANGULAR_C => (45.0, 16.917_294, 0.2, 1.0, turn_about_vertical(right, 50.0)),
        CUTSCENE_SHOT_POV_A => (60.0, 22.556_39, 0.25, 1.0, forward),
        CUTSCENE_SHOT_POV_C => (60.0, 22.556_39, 0.2, 1.0, -forward),
        _ => return None,
    };
    let filled = height / view_width_per_unit(half_angle);
    let (min_reach, max_reach) = (filled * nearest, filled * farthest);
    let mut reaches = spread_reaches(min_reach, max_reach);
    if shot == CUTSCENE_SHOT_POV_A {
        let span = max_reach - min_reach;
        reaches[1] = min_reach + span * 0.35;
        reaches[2] = min_reach + span * 0.75;
    }
    Some(ShotFrame {
        fov_degrees,
        far_point: (head + position) * 0.5,
        near_point: head,
        back,
        max_reach,
        min_reach,
        reaches,
    })
}

/// The camera a script's shot asks for, framed on `first` and `second`, or on `first` alone.
/// `side` set looks from the other side. `None` for a shot this camera cannot frame.
pub fn cutscene_shot(
    shot: i32,
    angle: i32,
    distance: i32,
    side: bool,
    first: CutsceneShotActor,
    second: Option<CutsceneShotActor>,
) -> Option<CutsceneShot> {
    let angle_raise = *ANGLE_RAISE.get(usize::try_from(angle).ok()?)?;
    let frame = match second {
        Some(second) => two_actor_frame(shot, first, second)?,
        None => lone_actor_frame(shot, first)?,
    };
    let reach = *frame.reaches.get(usize::try_from(distance).ok()?)?;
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
            forward: [0.0, 1.0, 0.0],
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
            Some(actor(100.0, 0.0)),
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
        let second = Some(actor(100.0, 0.0));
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
    fn an_angular_a_shot_frames_the_second_face_past_the_first() {
        let first = actor(0.0, 0.0);
        let second = Some(actor(100.0, 0.0));
        let close =
            cutscene_shot(CUTSCENE_SHOT_ANGULAR_A, 2, 0, false, first, second).expect("shot");
        // The closest shot frames the second actor's head.
        assert_eq!(close.target, [100.0, 0.0, 60.0]);
        assert_eq!(close.fov_degrees, 45.0);
        let full =
            cutscene_shot(CUTSCENE_SHOT_ANGULAR_A, 2, 2, false, first, second).expect("shot");
        // The full shot frames a point on the line between them, at half the pair's height.
        let first_leg = 100.0 * 97.5f32.to_radians().sin() / 45.0f32.to_radians().sin();
        let second_leg = first_leg * 22.5f32.to_radians().sin() / 120.0f32.to_radians().sin();
        let target = Vec3::new(100.0 - second_leg, 0.0, 36.0);
        assert!(Vec3::from_array(full.target).distance(target) < 1.0e-3);
        // Looking back from across the pair turned a sixth of a turn clockwise, which puts
        // the camera behind the first actor.
        let back = turn_about_vertical(Vec3::new(0.0, -1.0, 0.0), -60.0);
        assert!(back.x < 0.0 && back.y < 0.0);
        let reach = second_leg * 37.5f32.to_radians().sin() / 22.5f32.to_radians().sin();
        let eye = target + Vec3::new(back.x, back.y, 0.1).normalize() * reach;
        assert!(Vec3::from_array(full.eye).distance(eye) < 1.0e-3);
    }

    #[test]
    fn an_angular_c_shot_mirrors_angular_a_onto_the_first_actor() {
        let first = actor(0.0, 0.0);
        let second = Some(actor(100.0, 0.0));
        let a = cutscene_shot(CUTSCENE_SHOT_ANGULAR_A, 2, 2, false, first, second).expect("shot");
        let c = cutscene_shot(CUTSCENE_SHOT_ANGULAR_C, 2, 0, false, first, second).expect("shot");
        // Its closest shot is the angular A full shot with the actors changed about.
        assert!((c.target[0] - (100.0 - a.target[0])).abs() < 1.0e-3);
        assert!((c.eye[0] - (100.0 - a.eye[0])).abs() < 1.0e-3);
        assert!((c.eye[1] - a.eye[1]).abs() < 1.0e-3);
    }

    #[test]
    fn a_point_of_view_c_shot_looks_at_the_second_actor() {
        let first = actor(0.0, 0.0);
        let second = Some(actor(100.0, 0.0));
        let near = cutscene_shot(CUTSCENE_SHOT_POV_C, 2, 0, false, first, second).expect("shot");
        assert_eq!(near.target, [100.0, 0.0, 60.0]);
        assert!(near.eye[0] < 100.0);
        let full = cutscene_shot(CUTSCENE_SHOT_POV_C, 2, 3, false, first, second).expect("shot");
        assert_eq!(full.target, [100.0, 0.0, 30.0]);
    }

    #[test]
    fn an_actor_alone_is_framed_by_the_way_it_faces() {
        let lone = actor(0.0, 0.0);
        let front = cutscene_shot(CUTSCENE_SHOT_POV_A, 1, 1, false, lone, None).expect("shot");
        assert!(front.eye[1] > 0.0 && front.eye[0].abs() < 1.0e-3);
        assert_eq!(front.fov_degrees, 60.0);
        // A close-up stands a little over a third of the way out to the full shot.
        let filled = 75.0 / (2.0 * 22.556_39f32.to_radians().tan());
        let reach = filled * (0.25 + 0.75 * 0.35);
        let eye = Vec3::from_array(front.eye);
        assert!((eye.distance(Vec3::from_array(front.target)) - reach).abs() < 1.0e-3);
        assert!((front.target[2] - (60.0 - 30.0 * 0.35)).abs() < 1.0e-3);
        let behind = cutscene_shot(CUTSCENE_SHOT_POV_C, 1, 1, false, lone, None).expect("shot");
        assert!(behind.eye[1] < 0.0);
        let right = cutscene_shot(CUTSCENE_SHOT_ANGULAR_B, 1, 0, false, lone, None).expect("shot");
        assert!(right.eye[0] > 0.0);
    }

    #[test]
    fn other_shots_and_out_of_range_picks_frame_nothing() {
        let (first, second) = (actor(0.0, 0.0), Some(actor(100.0, 0.0)));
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
