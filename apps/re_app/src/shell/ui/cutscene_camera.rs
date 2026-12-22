//! The cutscene camera a script takes for a conversation: shots framed on its actors, each
//! reached by an eased move.

use super::*;

/// The shot a cutscene opens on: looking at the first actor from beside the second, a little
/// below the head, at medium distance, reached in a tenth of a second.
const CUTSCENE_OPENING_SHOT: (i32, i32, i32, bool, i32) =
    (re_scene::CUTSCENE_SHOT_POV_A, 1, 2, false, 100);

/// How many shot kinds a script can number.
const CUTSCENE_SHOT_KINDS: usize = 10;

/// How far an actor moves before the shots on it are framed anew.
const CUTSCENE_FRAMING_DRIFT: f32 = 1.0;

/// The cutscene camera a script holds, framed on up to two actors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WindowCutsceneCamera {
    pub(crate) first_guid: i32,
    pub(crate) second_guid: i32,
    /// The framings worked out so far, by shot kind: a shot asked for again keeps its framing
    /// while the actors stand where they did, whatever their poses and facing have become.
    pub(crate) framings: [Option<WindowCutsceneFraming>; CUTSCENE_SHOT_KINDS],
    pub(crate) shot_move: Option<WindowCutsceneCameraMove>,
}

/// A shot kind's framing and where the actors stood when it was worked out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WindowCutsceneFraming {
    frame: re_scene::CutsceneShotFrame,
    first_position: [f32; 3],
    second_position: Option<[f32; 3]>,
}

impl WindowCutsceneFraming {
    /// Whether the actors still stand where the framing was worked out for.
    fn holds(&self, first_position: [f32; 3], second_position: Option<[f32; 3]>) -> bool {
        let stayed = |then: [f32; 3], now: [f32; 3]| {
            glam::Vec3::from_array(then).distance(glam::Vec3::from_array(now))
                <= CUTSCENE_FRAMING_DRIFT
        };
        stayed(self.first_position, first_position)
            && second_position.is_none_or(|position| {
                self.second_position
                    .is_some_and(|then| stayed(then, position))
            })
    }
}

/// A move from where the camera was to the shot last asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WindowCutsceneCameraMove {
    pub(crate) start_target: [f32; 3],
    pub(crate) start_eye: [f32; 3],
    pub(crate) fov_degrees: f32,
    pub(crate) shot: re_scene::CutsceneShot,
    pub(crate) total_ms: i32,
    pub(crate) remaining_ms: i32,
}

impl WindowShell {
    /// Takes the camera from the player. The status bar goes, its panes with it.
    pub(crate) fn take_camera(&mut self) {
        self.script_camera_owned = true;
        self.close_status_bar_panes();
        self.desktop_input.keys.clear();
        self.desktop_input.pointer.looking = false;
        self.touch_input.joystick_touch = None;
        self.touch_input.look_touch = None;
        self.touch_input.last_look_position = None;
    }

    /// Takes the camera for a cutscene framed on `first_guid` and `second_guid` (0 for
    /// none), opening on its first shot.
    pub(crate) fn setup_cutscene_camera(&mut self, first_guid: i32, second_guid: i32) {
        if first_guid == 0 || self.cutscene_actor_position(first_guid).is_none() {
            return;
        }
        self.cutscene_camera = Some(WindowCutsceneCamera {
            first_guid,
            second_guid,
            framings: [None; CUTSCENE_SHOT_KINDS],
            shot_move: None,
        });
        self.camera_path = None;
        self.take_camera();
        let (shot, angle, distance, side, lerp_ms) = CUTSCENE_OPENING_SHOT;
        self.set_cutscene_camera_shot(shot, angle, distance, side, lerp_ms);
    }

    /// Moves the cutscene camera to a shot over `lerp_ms`; a shot it cannot frame leaves the
    /// camera where it is.
    pub(crate) fn set_cutscene_camera_shot(
        &mut self,
        shot: i32,
        angle: i32,
        distance: i32,
        side: bool,
        lerp_ms: i32,
    ) {
        let Some(cutscene) = self.cutscene_camera else {
            return;
        };
        let framed = self
            .cutscene_framing(shot)
            .and_then(|frame| frame.shot(angle, distance, side));
        let Some(framed) = framed else {
            self.console.runtime.print(format!(
                "cutscene_camera_shot_unframed shot={shot} angle={angle} distance={distance} side={side} first={} second={}",
                cutscene.first_guid, cutscene.second_guid,
            ));
            return;
        };
        let Some(camera) = self.camera else {
            return;
        };
        let total_ms = lerp_ms.max(0);
        let shot_move = WindowCutsceneCameraMove {
            start_target: camera.target,
            start_eye: camera.eye_position(),
            // Only a cut takes on the shot's field of view; a move keeps the one there was.
            fov_degrees: if total_ms == 0 {
                framed.fov_degrees
            } else {
                camera.horizontal_fov_degrees
            },
            shot: framed,
            total_ms,
            remaining_ms: total_ms,
        };
        if let Some(cutscene) = &mut self.cutscene_camera {
            cutscene.shot_move = Some(shot_move);
        }
        self.console.runtime.print(format!(
            "cutscene_camera_shot shot={shot} angle={angle} distance={distance} side={side} lerp_ms={total_ms} target=({:.1},{:.1},{:.1}) eye=({:.1},{:.1},{:.1}) fov={:.1}",
            framed.target[0],
            framed.target[1],
            framed.target[2],
            framed.eye[0],
            framed.eye[1],
            framed.eye[2],
            framed.fov_degrees,
        ));
        self.apply_cutscene_camera_pose();
    }

    /// Steps the cutscene camera's move on by one frame.
    pub(crate) fn advance_cutscene_camera(&mut self, frame_seconds: f32) {
        let frame_ms = (frame_seconds * 1000.0).round() as i32;
        let Some(shot_move) = self
            .cutscene_camera
            .as_mut()
            .and_then(|cutscene| cutscene.shot_move.as_mut())
        else {
            return;
        };
        shot_move.remaining_ms = (shot_move.remaining_ms - frame_ms).max(0);
        self.apply_cutscene_camera_pose();
    }

    /// Whether a script holding the camera keeps the player's input away. A conversation
    /// under it can still be read on and answered.
    pub(crate) fn script_camera_holds_input(&self) -> bool {
        self.script_camera_owned && !self.conversation_ui_open
    }

    /// Lets go of the cutscene camera, back at the usual field of view.
    pub(crate) fn release_cutscene_camera(&mut self) {
        self.cutscene_camera = None;
        if let Some(camera) = &mut self.camera {
            camera.horizontal_fov_degrees = re_scene::CAMERA_HORIZONTAL_FOV_DEGREES;
        }
    }

    fn apply_cutscene_camera_pose(&mut self) {
        let Some(shot_move) = self.cutscene_camera.and_then(|cutscene| cutscene.shot_move) else {
            return;
        };
        let Some(camera) = &mut self.camera else {
            return;
        };
        let progress = re_scene::cutscene_move_progress(
            shot_move.total_ms - shot_move.remaining_ms,
            shot_move.total_ms,
        );
        let start_target = glam::Vec3::from_array(shot_move.start_target);
        let start_eye = glam::Vec3::from_array(shot_move.start_eye);
        let target = start_target.lerp(glam::Vec3::from_array(shot_move.shot.target), progress);
        let eye = start_eye.lerp(glam::Vec3::from_array(shot_move.shot.eye), progress);
        let offset = eye - target;
        let mut distance = offset.length().max(0.0001);
        // A wall between the camera and what it looks at brings the camera up to the wall.
        if let Some(player) = &self.player
            && let Some(hit) =
                player
                    .collision
                    .raycast_facing(target.to_array(), offset.to_array(), distance)
        {
            distance = hit;
        }
        let horizontal = glam::Vec2::new(offset.x, offset.y).length().max(0.0001);
        camera.target = target.to_array();
        camera.up_direction = None;
        camera.yaw_radians = offset.y.atan2(offset.x);
        camera.pitch_radians = offset.z.atan2(horizontal);
        camera.distance = distance;
        camera.min_distance = camera.min_distance.min(distance);
        camera.max_distance = camera.max_distance.max(distance);
        camera.horizontal_fov_degrees = shot_move.fov_degrees;
    }

    fn cutscene_actor_position(&self, actor_guid: i32) -> Option<[f32; 3]> {
        let runtime = self.script_runtime.as_ref()?;
        if actor_guid == runtime.current_player_guid()
            && let Some(player) = &self.player
        {
            return Some(player.controller.position);
        }
        runtime.actor_position(actor_guid)
    }

    fn cutscene_actor_orientation(&self, actor_guid: i32) -> Option<[f32; 3]> {
        let runtime = self.script_runtime.as_ref()?;
        if actor_guid == runtime.current_player_guid()
            && let Some(player) = &self.player
        {
            return Some([
                0.0,
                0.0,
                player_controller_yaw_to_visual_yaw_degrees(player.controller.yaw_radians),
            ]);
        }
        runtime.actor_orientation_degrees(actor_guid)
    }

    /// The framing of a shot kind: the one already worked out while the actors stay put, or a
    /// new one from where they stand now.
    fn cutscene_framing(&mut self, shot: i32) -> Option<re_scene::CutsceneShotFrame> {
        let cutscene = self.cutscene_camera?;
        let kind = usize::try_from(shot)
            .ok()
            .filter(|kind| *kind < CUTSCENE_SHOT_KINDS)?;
        let first_position = self.cutscene_actor_position(cutscene.first_guid)?;
        let second_position = (cutscene.second_guid != 0)
            .then(|| self.cutscene_actor_position(cutscene.second_guid))
            .flatten();
        if let Some(framing) = &cutscene.framings[kind]
            && framing.holds(first_position, second_position)
        {
            return Some(framing.frame);
        }
        let first = self.cutscene_shot_actor(cutscene.first_guid)?;
        let second = second_position.and_then(|_| self.cutscene_shot_actor(cutscene.second_guid));
        let frame = re_scene::cutscene_shot_frame(shot, first, second)?;
        if let Some(cutscene) = &mut self.cutscene_camera {
            cutscene.framings[kind] = Some(WindowCutsceneFraming {
                frame,
                first_position,
                second_position,
            });
        }
        Some(frame)
    }

    /// Where an actor stands, which way it faces and where its head is: its model's helmet tag
    /// in its current pose, or the top of the space it takes up when the model has none.
    fn cutscene_shot_actor(&mut self, actor_guid: i32) -> Option<re_scene::CutsceneShotActor> {
        let position = self.cutscene_actor_position(actor_guid)?;
        let top = self
            .script_runtime
            .as_ref()
            .map_or(0.0, |runtime| runtime.thing_top_height(actor_guid));
        let head = self
            .render_actor_thing_guid(actor_guid)
            .and_then(|thing_guid| self.thing_helmet_point(thing_guid))
            .unwrap_or([position[0], position[1], position[2] + top]);
        let forward = self
            .cutscene_actor_orientation(actor_guid)
            .and_then(|orientation| {
                re_scene::thing_transform_vector_for_orientation(orientation, [0.0, 1.0, 0.0])
            })
            .unwrap_or([0.0, 1.0, 0.0]);
        Some(re_scene::CutsceneShotActor {
            position,
            head,
            forward,
        })
    }
}
