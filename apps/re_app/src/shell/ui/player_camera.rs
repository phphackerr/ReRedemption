//! The camera that follows the player under the classic controls: number pad keys, pushing the
//! mouse against the window edges, and free look.

use crate::*;
use winit::window::CursorGrabMode;

/// How long the camera takes from one led character to the next, in seconds, and how far
/// apart they may stand for it not to cut.
const GLIDE_SECONDS: f32 = 0.1;
const GLIDE_REACH: f32 = 1000.0;

/// The camera's way from the character led before.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PlayerCameraGlide {
    from: [f32; 3],
    seconds_left: f32,
}

impl WindowShell {
    /// Looks at the player where they stand now, no further off than a wall behind the camera
    /// lets it. A camera a script holds stays as it is.
    pub(crate) fn follow_player_now(&mut self) {
        if self.script_camera_owned {
            return;
        }
        let Some(camera) = &mut self.camera else {
            return;
        };
        aim_at_player(camera, self.player.as_ref(), self.player_camera_glide);
        if let Some(player) = self.player.as_ref().filter(|player| player.enabled) {
            let distance = camera.distance;
            follow_at_distance(camera, distance, 0.0, Some(&player.collision));
        }
    }

    /// The player leads another character now: the camera goes over to it from the one at
    /// `from`.
    pub(crate) fn glide_camera_to_player(&mut self, from: Option<[f32; 3]>) {
        let to = self
            .player
            .as_ref()
            .map(|player| player.controller.position);
        self.player_camera_glide = from
            .zip(to)
            .filter(|(from, to)| {
                glam::Vec3::from_array(*from).distance(glam::Vec3::from_array(*to)) <= GLIDE_REACH
            })
            .map(|(from, _)| PlayerCameraGlide {
                from: [
                    from[0],
                    from[1],
                    from[2] + re_input::PLAYER_CAMERA_AIM_HEIGHT,
                ],
                seconds_left: GLIDE_SECONDS,
            });
        self.follow_player_now();
    }

    /// The player's camera is steered by the player right now: classic controls, a living
    /// player under control, no script holding the camera and no screen taking over the input.
    pub(crate) fn player_camera_steerable(&self) -> bool {
        (self.control_scheme == re_input::ControlScheme::Classic || self.led_without_cursor())
            && self.camera.is_some()
            && !self.script_camera_owned
            && !self.console.active
            && self.frontend_menu.is_none()
            && self.advancement.is_none()
            && self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
            && self.map.is_none()
            && self.escape_menu.is_none()
            && self
                .player
                .as_ref()
                .is_some_and(|player| player.enabled && player.can_accept_control())
    }

    /// Free look is held: the mouse turns and tilts the camera while the cursor stays put.
    pub(crate) fn player_camera_free_look_held(&self) -> bool {
        self.desktop_input.pointer.free_look_button
            || self
                .desktop_input
                .keys
                .any_pressed(&[KeyCode::Numpad5, KeyCode::KeyX])
    }

    /// The first-person view is held, by its key or its mouse button.
    pub(crate) fn first_person_view_held(&self) -> bool {
        self.desktop_input.pointer.first_person_button
            || self.desktop_input.keys.is_pressed(KeyCode::KeyZ)
    }

    /// A camera key is held or the camera is still turning, so frames must keep coming.
    pub(crate) fn player_camera_active(&self) -> bool {
        self.player_camera_steerable()
            && (self.player_camera.is_moving()
                || self.player_camera_auto_slew.is_some()
                || self.first_person_view
                || self.first_person_view_held()
                || self.player_camera_free_look_held()
                || self.desktop_input.keys.any_pressed(&PLAYER_CAMERA_KEYS))
    }

    pub(crate) fn advance_player_camera(&mut self) {
        let now = Instant::now();
        let dt = self
            .player_camera_last_frame
            .replace(now)
            .map_or(0.0, |last| (now - last).as_secs_f32().min(0.05));
        let motion = self.desktop_input.pointer.take_raw_motion();
        if !self.player_camera_steerable() {
            self.player_camera.end_frame(false);
            self.player_camera_free_look_anchor = None;
            self.player_camera_glide = None;
            self.first_person_view = false;
            if let Some(slew) = &mut self.player_camera_auto_slew {
                slew.reset();
            }
            return;
        }
        if self.advance_first_person_view(motion) {
            return;
        }

        let keys = &self.desktop_input.keys;
        let rig = &mut self.player_camera;
        if keys.is_pressed(KeyCode::Numpad4) {
            rig.add_yaw_rate(re_input::PLAYER_CAMERA_KEY_RATE);
        }
        if keys.is_pressed(KeyCode::Numpad6) {
            rig.add_yaw_rate(-re_input::PLAYER_CAMERA_KEY_RATE);
        }
        if keys.is_pressed(KeyCode::Numpad8) {
            rig.add_pitch_rate(-re_input::PLAYER_CAMERA_KEY_RATE);
        }
        if keys.is_pressed(KeyCode::Numpad2) {
            rig.add_pitch_rate(re_input::PLAYER_CAMERA_KEY_RATE);
        }
        let zoom_step = re_input::PLAYER_CAMERA_ZOOM_PER_SECOND * dt;
        if keys.any_pressed(&[KeyCode::Minus, KeyCode::NumpadSubtract]) {
            rig.add_zoom(zoom_step);
        }
        if keys.any_pressed(&[KeyCode::Equal, KeyCode::NumpadAdd]) {
            rig.add_zoom(-zoom_step);
        }

        let free_look = self.player_camera_free_look_held();
        let (free_yaw, free_pitch) = if free_look {
            re_input::free_look_degrees(motion)
        } else {
            (0.0, 0.0)
        };
        let edges = match (
            free_look,
            self.desktop_input.pointer.last_cursor,
            self.surface_size(),
        ) {
            (false, Some(cursor), Some((width, height))) if !self.led_without_cursor() => {
                re_input::screen_edges_at(
                    [cursor.x as f32, cursor.y as f32],
                    width as f32,
                    height as f32,
                )
            }
            _ => re_input::ScreenEdges::default(),
        };
        self.player_camera.push_edges(edges, motion);

        let stick_walks = self.stick_walks();
        let Some(camera) = &mut self.camera else {
            return;
        };
        // The game's pitch is negative while looking down; the camera's is positive.
        let mut pitch_degrees = -camera.pitch_radians.to_degrees() + free_pitch;
        let yaw_degrees = self.player_camera.advance(&mut pitch_degrees, dt) + free_yaw;
        camera.yaw_radians += yaw_degrees.to_radians();
        // The AutoSlew option turns the view back to the player's heading once the player
        // holds it, overriding the turn asked for this frame.
        self.player_camera_clock += dt;
        // It would have a player led by a stick walk in circles.
        if stick_walks && let Some(slew) = &mut self.player_camera_auto_slew {
            slew.reset();
        } else if let (Some(slew), Some(player)) = (&mut self.player_camera_auto_slew, &self.player)
        {
            let player_yaw = player.controller.yaw_radians;
            let player_forward = [-player_yaw.cos(), -player_yaw.sin()];
            let view_forward = [-camera.yaw_radians.cos(), -camera.yaw_radians.sin()];
            if let Some(heading) =
                slew.update(self.player_camera_clock, player_forward, view_forward)
            {
                camera.yaw_radians = (-heading[1]).atan2(-heading[0]);
            }
        }
        camera.pitch_radians = (-pitch_degrees).to_radians();
        let target_distance = self.player_camera.distance(pitch_degrees);
        camera.max_distance = camera.max_distance.max(target_distance);
        if let Some(glide) = &mut self.player_camera_glide {
            glide.seconds_left -= dt;
        }
        self.player_camera_glide = self
            .player_camera_glide
            .filter(|glide| glide.seconds_left > 0.0);
        aim_at_player(camera, self.player.as_ref(), self.player_camera_glide);
        let collision = self.player.as_ref().map(|player| &player.collision);
        follow_at_distance(camera, target_distance, dt, collision);
        self.player_camera.end_frame(edges.any());

        // Free look keeps the cursor where it was when the look began.
        if free_look {
            let anchor = *self
                .player_camera_free_look_anchor
                .get_or_insert_with(|| self.desktop_input.pointer.last_cursor.unwrap_or_default());
            if let Some(window) = &self.window {
                let _ = window.set_cursor_position(anchor);
            }
        } else {
            self.player_camera_free_look_anchor = None;
        }
    }

    /// Runs the first-person view while its key or button is held: the camera sits at the
    /// player's head and the mouse turns and tilts it. Letting go puts the camera back behind
    /// the player, still facing where the view looked. Returns whether the view ran this frame.
    fn advance_first_person_view(&mut self, motion: [f32; 2]) -> bool {
        let held = self.first_person_view_held();
        if !held {
            if self.first_person_view {
                self.first_person_view = false;
                self.player_camera_free_look_anchor = None;
                if let Some(camera) = &mut self.camera {
                    camera.pitch_radians = PLAYER_CAMERA_PITCH_DEGREES.to_radians();
                    camera.distance = PLAYER_CAMERA_RELEASE_DISTANCE;
                    sync_camera_to_player(camera, self.player.as_ref());
                }
            }
            return false;
        }
        self.first_person_view = true;
        let eye = self.player_first_person_eye();
        let Some(camera) = &mut self.camera else {
            return true;
        };
        let (yaw, pitch) = re_input::free_look_degrees(motion);
        // The game's pitch is negative while looking down; the camera's is positive.
        let pitch_degrees =
            re_input::clamp_first_person_pitch(-camera.pitch_radians.to_degrees() + pitch);
        camera.yaw_radians += yaw.to_radians();
        camera.pitch_radians = (-pitch_degrees).to_radians();
        if let Some(eye) = eye {
            // Keep the eye at the head and look along the view, a short step ahead.
            camera.up_direction = None;
            camera.distance = 1.0;
            let offset = camera.eye_offset();
            camera.target = (glam::Vec3::from_array(eye) - offset).to_array();
        }
        let anchor = *self
            .player_camera_free_look_anchor
            .get_or_insert_with(|| self.desktop_input.pointer.last_cursor.unwrap_or_default());
        if let Some(window) = &self.window {
            let _ = window.set_cursor_position(anchor);
        }
        true
    }

    /// Where the first-person view sits: the player model's helmet tag in its current pose,
    /// or a fixed height above the player when the model has none.
    fn player_first_person_eye(&mut self) -> Option<[f32; 3]> {
        let player = self.player.as_ref()?;
        let fallback = {
            let position = player.controller.position;
            [
                position[0],
                position[1],
                position[2] + re_input::PLAYER_CAMERA_AIM_HEIGHT,
            ]
        };
        let Some(thing_guid) = player.visual.as_ref().map(|visual| visual.thing_guid) else {
            return Some(fallback);
        };
        Some(self.thing_helmet_point(thing_guid).unwrap_or(fallback))
    }

    /// Where a model's helmet tag is in its current pose, if the model has one.
    pub(crate) fn thing_helmet_point(&mut self, thing_guid: u32) -> Option<[f32; 3]> {
        let (bone_index, offset) = self.scene_plan.as_ref().and_then(|plan| {
            plan.drawables
                .iter()
                .filter(|drawable| drawable.thing_guid == thing_guid)
                .filter_map(|drawable| drawable.animation.as_ref())
                .flat_map(|animation| animation.tags.iter())
                .find(|tag| tag.tag_id == Some(HELMET_MOTION_TAG))
                .map(|tag| (tag.bone_index, tag.offset))
        })?;
        let matrix = self.scene_renderer.as_mut().and_then(|renderer| {
            renderer.model_bone_world_matrix_for_thing_guid(thing_guid, bone_index as usize)
        })?;
        Some(re_scene::mat34_transform_point(matrix, offset))
    }

    /// Keeps the cursor inside the window while the classic controls steer the camera, so the
    /// mouse can push against the window edges; frees it everywhere else.
    pub(crate) fn sync_cursor_confinement(&mut self) {
        let confine = self.window_focused && self.player_camera_steerable();
        if confine == self.cursor_confined {
            return;
        }
        let Some(window) = &self.window else {
            return;
        };
        let mode = if confine {
            CursorGrabMode::Confined
        } else {
            CursorGrabMode::None
        };
        if window.set_cursor_grab(mode).is_ok() {
            self.cursor_confined = confine;
            if confine {
                // The cursor may have just been pulled in from outside the window: forget the
                // motion and the position gathered before, until the cursor reports where it is.
                self.desktop_input.pointer.raw_motion = [0.0; 2];
                self.desktop_input.pointer.last_cursor = None;
                self.player_camera.end_frame(false);
            }
        }
    }
}

/// Looks at the player, or at the point between them and the one led before.
fn aim_at_player(
    camera: &mut re_scene::SceneDebugCamera,
    player: Option<&WindowPlayerState>,
    glide: Option<PlayerCameraGlide>,
) {
    sync_camera_to_player(camera, player);
    if let Some(glide) = glide {
        let to = glam::Vec3::from_array(camera.target);
        let left = (glide.seconds_left / GLIDE_SECONDS).clamp(0.0, 1.0);
        camera.target = to.lerp(glam::Vec3::from_array(glide.from), left).to_array();
    }
}

/// Eases the camera towards `target_distance` from what it looks at. A wall in between stops
/// the sphere around the camera where they touch; the camera eases back out once the view
/// clears.
pub(crate) fn follow_at_distance(
    camera: &mut re_scene::SceneDebugCamera,
    target_distance: f32,
    dt: f32,
    collision: Option<&re_game::WorldCollisionMesh>,
) {
    camera.distance = re_input::ease_camera_distance(camera.distance, target_distance, dt);
    if let Some(stop) = collision.and_then(|collision| {
        collision.sweep_sphere_facing(
            camera.target,
            camera.eye_offset().to_array(),
            camera.distance,
            re_input::PLAYER_CAMERA_COLLISION_RADIUS,
        )
    }) {
        camera.distance = stop;
    }
}

/// Motion tag the first-person view looks out of.
const HELMET_MOTION_TAG: u32 = 20;

/// Keys that steer the player's camera under the classic controls.
pub(crate) const PLAYER_CAMERA_KEYS: [KeyCode; 9] = [
    KeyCode::Numpad2,
    KeyCode::Numpad4,
    KeyCode::Numpad6,
    KeyCode::Numpad8,
    KeyCode::Minus,
    KeyCode::NumpadSubtract,
    KeyCode::Equal,
    KeyCode::NumpadAdd,
    KeyCode::Numpad5,
];
