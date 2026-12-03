//! The camera that follows the player under the classic controls: number pad keys, pushing the
//! mouse against the window edges, and free look.

use crate::*;
use winit::window::CursorGrabMode;

impl WindowShell {
    /// The player's camera is steered by the player right now: classic controls, a living
    /// player under control, no script holding the camera and no screen taking over the input.
    pub(crate) fn player_camera_steerable(&self) -> bool {
        self.control_scheme == re_input::ControlScheme::Classic
            && self.camera.is_some()
            && !self.script_camera_owned
            && !self.console.active
            && self.frontend_menu.is_none()
            && self.advancement.is_none()
            && self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
            && self.map.is_none()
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

    /// A camera key is held or the camera is still turning, so frames must keep coming.
    pub(crate) fn player_camera_active(&self) -> bool {
        self.player_camera_steerable()
            && (self.player_camera.is_moving()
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
            (false, Some(cursor), Some((width, height))) => re_input::screen_edges_at(
                [cursor.x as f32, cursor.y as f32],
                width as f32,
                height as f32,
            ),
            _ => re_input::ScreenEdges::default(),
        };
        self.player_camera.push_edges(edges, motion);

        let Some(camera) = &mut self.camera else {
            return;
        };
        // The game's pitch is negative while looking down; the camera's is positive.
        let mut pitch_degrees = -camera.pitch_radians.to_degrees() + free_pitch;
        let yaw_degrees = self.player_camera.advance(&mut pitch_degrees, dt) + free_yaw;
        camera.yaw_radians += yaw_degrees.to_radians();
        camera.pitch_radians = (-pitch_degrees).to_radians();
        let target_distance = self.player_camera.distance(pitch_degrees);
        camera.max_distance = camera.max_distance.max(target_distance);
        camera.distance = re_input::ease_camera_distance(camera.distance, target_distance, dt);
        sync_camera_to_player(camera, self.player.as_ref());
        // A wall between the player and the camera pulls the camera in front of it; the
        // camera eases back out once the view clears.
        if let Some(player) = &self.player
            && let Some(direction) = camera.eye_offset().try_normalize()
            && let Some(hit) =
                player
                    .collision
                    .raycast_solid(camera.target, direction.to_array(), camera.distance)
        {
            camera.distance = re_input::camera_distance_before_wall(hit.distance);
        }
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
        }
    }
}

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
