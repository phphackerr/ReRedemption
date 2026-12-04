//! Free camera and keyboard movement.

use super::*;

/// How far a spot must be for the player to run there without being told to.
const MOVE_RUN_DISTANCE: f32 = 300.0;
/// How close a plain walk gets to its spot before it ends.
const MOVE_ARRIVE_DISTANCE: f32 = 0.1;
/// The speed above which the player moves with the running motion.
const MOVE_RUN_MOTION_SPEED: f32 = 200.0;

#[cfg(test)]
#[test]
pub(crate) fn ui_string_lookup_matches_casefold_and_raw_fallback() {
    let strings = BTreeMap::from([
        ("dgrp_presence".to_owned(), "Presence".to_owned()),
        ("awe".to_owned(), "Awe".to_owned()),
    ]);
    assert_eq!(localized_ui_string(&strings, "DGRP_Presence"), "Presence");
    assert_eq!(localized_ui_string(&strings, "AWE"), "Awe");
    assert_eq!(
        localized_ui_string(&strings, "UnknownDiscipline"),
        "UnknownDiscipline"
    );
}

impl WindowShell {
    pub(crate) fn console_camera_speed(&mut self, value: Option<&str>) {
        let Some(camera) = &mut self.camera else {
            self.console.runtime.print_error("camera is not ready");
            return;
        };
        let Some(value) = value else {
            self.console
                .runtime
                .print(format!("cam_speed={:.3}", camera.move_speed));
            return;
        };
        match parse_console_f32(value, "cam_speed") {
            Ok(speed) if speed.is_finite() && speed > 0.0 => {
                camera.move_speed = speed;
                self.console
                    .runtime
                    .print(format!("cam_speed={:.3}", camera.move_speed));
            }
            Ok(_) => self
                .console
                .runtime
                .print_error("cam_speed must be a finite positive number"),
            Err(error) => self.console.runtime.print_error(error),
        }
    }

    pub(crate) fn console_look_at(&mut self, args: &[String]) {
        let Ok(target) = parse_console_vec3(args, "lookat") else {
            self.console
                .runtime
                .print_error("usage: lookat <x> <y> <z>");
            return;
        };
        let Some(camera) = &mut self.camera else {
            self.console.runtime.print_error("camera is not ready");
            return;
        };
        camera.target = target;
        self.console.runtime.print(format!(
            "lookat target={:.3},{:.3},{:.3}",
            target[0], target[1], target[2]
        ));
    }

    pub(crate) fn apply_keyboard_camera_motion(&mut self) {
        if self.script_camera_owned {
            return;
        }
        if self.console.active
            || self.advancement.is_some()
            || self.read_text.is_some()
            || self.buy_sell.is_some()
            || self.conversation_choices.is_some()
        {
            return;
        }
        let has_active_camera_keys = self.has_active_camera_input();
        if self.camera.is_none() {
            return;
        };
        let now = Instant::now();
        let dt = self
            .desktop_input
            .last_frame
            .replace(now)
            .map_or(0.0, |last| (now - last).as_secs_f32().min(0.05));
        if self.player.as_ref().is_some_and(|player| player.enabled) {
            // The player walks on the game clock and stands still while the game is paused.
            let dt = self.game_frame_dt;
            if dt > 0.0 && has_active_camera_keys {
                self.apply_keyboard_player_motion(dt);
            }
            return;
        }
        if dt == 0.0 || !has_active_camera_keys {
            return;
        }

        let [touch_right, touch_forward] = self.touch_movement_axis();
        let Some(camera) = &mut self.camera else {
            return;
        };
        let boost = if self.desktop_input.keys.shift() {
            2.5
        } else {
            1.0
        };
        let amount = camera.move_speed * boost * dt;
        let axes = self.desktop_input.movement.axes(&self.desktop_input.keys);
        let right = axes.right;
        let forward = axes.forward;
        let up = axes.up * amount;

        camera.move_local(
            (right - touch_right).clamp(-1.0, 1.0) * amount,
            (forward + touch_forward).clamp(-1.0, 1.0) * amount,
            up,
        );
    }

    pub(crate) fn apply_keyboard_player_motion(&mut self, dt: f32) {
        let [touch_right, touch_forward] = self.touch_movement_axis();
        // The classic controls move the player by clicking; the movement keys only steer the
        // player under the free scheme.
        let axes = if self.control_scheme == re_input::ControlScheme::Free {
            self.desktop_input.movement.axes(&self.desktop_input.keys)
        } else {
            re_input::MovementAxes::default()
        };
        let local_right = (axes.right - touch_right).clamp(-1.0, 1.0);
        let local_forward = (axes.forward + touch_forward).clamp(-1.0, 1.0);
        let manual_move = local_right.abs() > 0.001 || local_forward.abs() > 0.001;
        if manual_move || self.game_control.move_target.is_some() {
            let action_permission = self
                .script_runtime
                .as_ref()
                .map(|script_runtime| {
                    let player_guid = script_runtime.current_player_guid();
                    if self.game_control.pending_attack_target.is_some() {
                        script_runtime.actor_attack_permission(player_guid)
                    } else {
                        script_runtime.actor_action_permission(player_guid)
                    }
                })
                .unwrap_or(ActorActionPermission::Allowed);
            match action_permission {
                ActorActionPermission::Allowed => {}
                ActorActionPermission::Unstill => {
                    if let Some(script_runtime) = &mut self.script_runtime {
                        let player_guid = script_runtime.current_player_guid();
                        let mut effects = ScriptEffects::default();
                        script_runtime.dispatch_actor_unstill(player_guid, &mut effects, 0);
                        self.apply_window_script_effects("script_actor_unstill", effects);
                    }
                }
                ActorActionPermission::Blocked => {
                    self.game_control.move_target = None;
                    self.game_control.pending_interactable = None;
                    self.game_control.pending_teleporter = None;
                    self.game_control.pending_pickup_item = None;
                    self.game_control.pending_drop_item = None;
                    self.game_control.pending_unstake = None;
                    self.game_control.pending_attack_target = None;
                    self.game_control.pending_discipline_approach = None;
                    return;
                }
            }
        }
        let move_speeds = self.current_player_move_speeds();
        let (
            visual_update,
            stop_player_action,
            advance_pending_action,
            locomotion_moved,
            locomotion_run,
        ) = {
            let Some(camera) = &mut self.camera else {
                return;
            };
            let Some(player) = &mut self.player else {
                return;
            };
            if !player.can_accept_control() {
                self.game_control = WindowControlState::default();
                sync_camera_to_player(camera, Some(player));
                (
                    sync_window_player_visual_state_to_controller(player),
                    false,
                    false,
                    false,
                    false,
                )
            } else {
                if let Some((walk, run)) = move_speeds {
                    player.controller.set_move_speeds(walk, run);
                }
                let stop_player_action = manual_move;
                // Standing still, the player keeps facing the way they last moved; only the
                // first-person view turns them with the camera.
                let standing_yaw = if self.first_person_view {
                    camera.yaw_radians
                } else {
                    player.controller.yaw_radians
                };
                let mut max_distance = None;
                let (local_right, local_forward, run, yaw_radians) = if manual_move {
                    self.game_control.move_target = None;
                    self.game_control.pending_interactable = None;
                    self.game_control.pending_teleporter = None;
                    self.game_control.pending_pickup_item = None;
                    self.game_control.pending_drop_item = None;
                    self.game_control.pending_unstake = None;
                    self.game_control.pending_attack_target = None;
                    self.game_control.pending_discipline_approach = None;
                    (
                        local_right,
                        local_forward,
                        self.desktop_input.keys.shift(),
                        camera.yaw_radians,
                    )
                } else if let Some(target) = self.game_control.move_target {
                    let delta = [
                        target[0] - player.controller.position[0],
                        target[1] - player.controller.position[1],
                    ];
                    let distance = (delta[0] * delta[0] + delta[1] * delta[1]).sqrt();
                    // The pace is set when the walk starts: running with Shift (or the
                    // middle button) or when the spot is far, walking otherwise.
                    let run = match self.game_control.move_pace {
                        Some((pace_target, run)) if pace_target == target => run,
                        _ => {
                            let height = target[2] - player.controller.position[2];
                            let run = self.desktop_input.keys.shift()
                                || self.middle_click
                                || (distance * distance + height * height).sqrt()
                                    >= MOVE_RUN_DISTANCE;
                            self.game_control.move_pace = Some((target, run));
                            run
                        }
                    };
                    // A plain walk ends on the spot; walking up to something stops short of it.
                    let walking_to_spot = self.game_control.pending_interactable.is_none()
                        && self.game_control.pending_teleporter.is_none()
                        && self.game_control.pending_pickup_item.is_none()
                        && self.game_control.pending_drop_item.is_none()
                        && self.game_control.pending_unstake.is_none()
                        && self.game_control.pending_attack_target.is_none()
                        && self.game_control.pending_discipline_approach.is_none();
                    let move_stop_radius = self
                        .game_control
                        .pending_drop_item
                        .map(|_| 50.0)
                        .or_else(|| {
                            self.game_control
                                .pending_discipline_approach
                                .map(|pending| {
                                    f32::from_bits(pending.max_distance_bits)
                                        .max(0.0)
                                        .min(MOVE_STOP_RADIUS)
                                })
                        })
                        .unwrap_or(if walking_to_spot {
                            MOVE_ARRIVE_DISTANCE
                        } else {
                            MOVE_STOP_RADIUS
                        });
                    if distance <= move_stop_radius {
                        self.game_control.move_target = None;
                        self.game_control.move_pace = None;
                        sync_camera_to_player(camera, Some(player));
                        (0.0, 0.0, false, standing_yaw)
                    } else {
                        let yaw_radians = movement_yaw_from_direction(delta);
                        max_distance = Some(distance);
                        (0.0, 1.0, run, yaw_radians)
                    }
                } else {
                    (0.0, 0.0, false, standing_yaw)
                };
                let up = if player.noclip { axes.up } else { 0.0 };
                let input = re_game::PlayerMoveInput {
                    local_right,
                    local_forward,
                    up,
                    run,
                    noclip: player.noclip,
                    yaw_radians,
                    max_distance,
                };
                let before = player.controller.position;
                let mut report = player.controller.step(
                    input,
                    dt,
                    (!player.noclip).then_some(&player.collision),
                );
                // A thing in the way stops the step. Someone standing in the way is waited
                // for, and the thing being walked up to is reached; anything else ends the
                // walk.
                if !player.noclip
                    && report.moved
                    && let Some(runtime) = self.script_runtime.as_ref()
                    && let Some(blocker) = runtime.walker_step_blocker(
                        runtime.current_player_guid(),
                        before,
                        report.position,
                    )
                {
                    let keep_walking = self.game_control.approached_thing_guid() == Some(blocker)
                        || matches!(
                            runtime.thing_game_types.get(&blocker).copied(),
                            Some(THING_TYPE_ACTOR | THING_TYPE_PLAYER)
                        );
                    player.controller.position = before;
                    report.position = before;
                    report.moved = false;
                    report.blocked = !keep_walking;
                    report.sector_index = None;
                }
                if let Some(sector_index) = report.sector_index {
                    player.current_sector_index = Some(sector_index);
                } else if player.noclip {
                    player.current_sector_index = None;
                }
                if self.game_control.move_target.is_some() && report.blocked && !report.moved {
                    self.game_control.move_target = None;
                    self.game_control.pending_interactable = None;
                    self.game_control.pending_teleporter = None;
                    self.game_control.pending_pickup_item = None;
                    self.game_control.pending_drop_item = None;
                    self.game_control.pending_unstake = None;
                    self.game_control.pending_attack_target = None;
                    self.game_control.pending_discipline_approach = None;
                }
                sync_camera_to_player(camera, Some(player));
                // The running motion goes with the speed, so a slowed runner walks.
                let running_motion = move_speeds.map_or(run, |(walk, run_speed)| {
                    (if run { run_speed } else { walk }) > MOVE_RUN_MOTION_SPEED
                });
                (
                    sync_window_player_visual_state_to_controller(player),
                    stop_player_action,
                    true,
                    report.moved,
                    running_motion,
                )
            }
        };
        self.apply_player_visual_update(visual_update);
        self.update_player_visual_locomotion(
            locomotion_moved,
            locomotion_run,
            if locomotion_run { 1.2 } else { 1.0 },
        );
        if !advance_pending_action {
            return;
        }
        if stop_player_action {
            self.stop_player_action();
        }
        self.advance_pending_mouse_action();
    }

    /// How fast the current player walks and runs, as their template sets it and their
    /// state slows it.
    fn current_player_move_speeds(&self) -> Option<(f32, f32)> {
        let runtime = self.script_runtime.as_ref()?;
        let guid = runtime.current_player_guid();
        let thing_guid = u32::try_from(guid).ok()?;
        let instance = self
            .scene_plan
            .as_ref()?
            .instances
            .iter()
            .find(|instance| instance.thing_guid == thing_guid)?;
        let walk = f32::from_bits(instance.actor_walk_speed_bits?);
        let run = instance.actor_run_speed_bits.map_or(walk, f32::from_bits);
        let multiplier = runtime.actor_move_speed_multiplier(guid);
        Some((walk * multiplier, run * multiplier))
    }

    pub(crate) fn has_active_camera_keys(&self) -> bool {
        let player_controlled = self.player.as_ref().is_some_and(|player| player.enabled);
        (!player_controlled || self.control_scheme == re_input::ControlScheme::Free)
            && self
                .desktop_input
                .movement
                .is_active(&self.desktop_input.keys)
    }

    pub(crate) fn has_active_camera_input(&self) -> bool {
        self.has_active_camera_keys()
            || self.touch_input.has_active_joystick()
            || self.game_control.has_pending_action()
    }
}
