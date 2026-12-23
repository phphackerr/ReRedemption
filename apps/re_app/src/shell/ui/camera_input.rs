//! Free camera and keyboard movement.

use super::*;

/// How close a plain walk gets to its spot before it ends.
const MOVE_ARRIVE_DISTANCE: f32 = 0.1;
/// How long the player sent to a thing there is no way to waits before looking again.
const NO_WAY_RETRY: std::time::Duration = std::time::Duration::from_millis(250);
/// The speed above which the player moves with the running motion.
const MOVE_RUN_MOTION_SPEED: f32 = 200.0;

pub(crate) fn planar_distance(from: [f32; 3], to: [f32; 3]) -> f32 {
    (to[0] - from[0]).hypot(to[1] - from[1])
}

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
        if self.script_camera_owned
            || self.console.active
            || self.advancement.is_some()
            || self.read_text.is_some()
            || self.buy_sell.is_some()
            || self.conversation_choices.is_some()
        {
            self.settle_player_walk();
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
            if !has_active_camera_keys {
                self.settle_player_walk();
            } else if dt > 0.0 {
                self.apply_keyboard_player_motion(dt);
            }
            return;
        }
        if dt == 0.0 || !has_active_camera_keys {
            return;
        }

        let [touch_right, touch_forward] = self.walk_stick();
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
        // The way is found anew for each walk, even one to the same spot.
        if self.game_control.move_target.is_none() {
            self.game_control.move_route = None;
        }
        let stick = self.leading_stick();
        // The classic controls move the player by clicking; the movement keys only steer the
        // player under the free scheme.
        let axes = if self.control_scheme == re_input::ControlScheme::Free {
            self.desktop_input.movement.axes(&self.desktop_input.keys)
        } else {
            re_input::MovementAxes::default()
        };
        let local_right = (axes.right - stick[0]).clamp(-1.0, 1.0);
        let local_forward = (axes.forward + stick[1]).clamp(-1.0, 1.0);
        // A player flinching from a wound stands until it is over, and so does one drinking
        // from someone, whom a step makes let go.
        let wants_to_move = local_right.abs() > 0.001 || local_forward.abs() > 0.001;
        let standing = if wants_to_move {
            self.order_ends_player_feeding()
        } else {
            self.player_feeds()
        } || self.player_flinches(re_core::clock::now());
        let manual_move = !standing && wants_to_move;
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
                    self.game_control.pending_feed_target = None;
                    self.game_control.pending_attack_target = None;
                    self.game_control.pending_discipline_approach = None;
                    return;
                }
            }
        }
        self.stick_runs = stick_runs(stick, self.stick_runs);
        let move_speeds = self.current_player_move_speeds();
        let walker_radius = self.script_runtime.as_ref().map_or(0.0, |runtime| {
            runtime.actor_collision_radius(runtime.current_player_guid())
        });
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
                // The stop a walk along a route heads for this step.
                let mut next_stop = None;
                // There is no way to what the player was sent to.
                let mut order_dropped = false;
                let mut stick_led = false;
                let (local_right, local_forward, run, yaw_radians) = if manual_move {
                    self.game_control.move_target = None;
                    self.game_control.pending_interactable = None;
                    self.game_control.pending_teleporter = None;
                    self.game_control.pending_pickup_item = None;
                    self.game_control.pending_drop_item = None;
                    self.game_control.pending_unstake = None;
                    self.game_control.pending_feed_target = None;
                    self.game_control.pending_attack_target = None;
                    self.game_control.pending_discipline_approach = None;
                    if stick != [0.0; 2] && !self.first_person_view {
                        // A stick turns the player to where it points instead of having them
                        // go aside or backwards.
                        stick_led = !player.noclip
                            && player.collision.can_steer_from(player.controller.position);
                        let heading = stick_heading(stick, camera.yaw_radians);
                        let yaw_radians = movement_yaw_from_direction(heading);
                        (0.0, 1.0, self.stick_runs, yaw_radians)
                    } else {
                        let run = self.desktop_input.keys.shift() || self.stick_runs;
                        (local_right, local_forward, run, camera.yaw_radians)
                    }
                } else if let Some(mut target) = self.game_control.move_target {
                    let now = re_core::clock::now();
                    // Having stepped aside around a thing, the player heads on for the spot
                    // the walk is for.
                    if let Some(detour) = self.game_control.move_detour {
                        if detour.aside != target {
                            self.game_control.move_detour = None;
                        } else if planar_distance(player.controller.position, detour.aside)
                            <= MOVE_ARRIVE_DISTANCE
                        {
                            let run = self.game_control.move_pace.is_some_and(|(_, run)| run);
                            target = detour.goal;
                            self.game_control.move_target = Some(target);
                            self.game_control.move_pace = Some((target, run));
                            self.game_control.move_detour = None;
                        }
                    }
                    let mut held = standing
                        || matches!(
                            self.game_control.move_hold,
                            Some((spot, until)) if spot == target && now < until
                        );
                    if !held
                        && self
                            .game_control
                            .move_route
                            .as_ref()
                            .is_none_or(|route| route.goal != target)
                    {
                        let position = player.controller.position;
                        // The walk up to a thing ends on the floor by it.
                        let end = match (
                            self.script_runtime.as_ref(),
                            self.game_control.approached_thing_guid(),
                        ) {
                            (Some(runtime), Some(thing_guid))
                                if self.game_control.move_detour.is_none() =>
                            {
                                runtime.thing_approach_point(
                                    runtime.current_player_guid(),
                                    position,
                                    thing_guid,
                                    target,
                                    &player.collision,
                                )
                            }
                            _ => Some(target),
                        };
                        let route = end.map_or(re_game::WalkRoute::Closed, |end| {
                            player
                                .collision
                                .walk_route(position, end, walker_radius, true)
                        });
                        let stops: Option<std::collections::VecDeque<_>> = match route {
                            re_game::WalkRoute::Through(stops) => Some(stops.into()),
                            re_game::WalkRoute::Unknown => Some(Default::default()),
                            re_game::WalkRoute::Closed => None,
                        };
                        if stops.is_none() {
                            held = true;
                            if self.game_control.pending_attack_target.is_some()
                                || self.game_control.approached_thing_guid().is_none()
                            {
                                order_dropped = true;
                            } else {
                                // The player waits where they are for a way to open.
                                self.game_control.move_hold = Some((target, now + NO_WAY_RETRY));
                            }
                        }
                        self.game_control.move_route = stops.map(|stops| MoveRoute {
                            goal: target,
                            stops,
                        });
                    }
                    if held {
                        (0.0, 0.0, false, standing_yaw)
                    } else {
                        // A stop the player already stands on is passed at once.
                        if let Some(route) = self.game_control.move_route.as_mut() {
                            while route.stops.len() > 1
                                && planar_distance(player.controller.position, route.stops[0])
                                    <= MOVE_ARRIVE_DISTANCE
                            {
                                route.stops.pop_front();
                            }
                        }
                        let stops = self
                            .game_control
                            .move_route
                            .as_ref()
                            .map(|route| &route.stops);
                        next_stop = stops.and_then(|stops| stops.front().copied());
                        // Short of the last stretch the walk is never near enough yet: what it
                        // is for may lie right below a ledge.
                        let on_last_stretch = stops.is_none_or(|stops| stops.len() <= 1);
                        let delta = [
                            target[0] - player.controller.position[0],
                            target[1] - player.controller.position[1],
                        ];
                        let distance = (delta[0] * delta[0] + delta[1] * delta[1]).sqrt();
                        // The pace is set when the walk starts.
                        let run = match self.game_control.move_pace {
                            Some((pace_target, run)) if pace_target == target => run,
                            _ => {
                                let thing_at = self
                                    .game_control
                                    .approached_thing_guid()
                                    .zip(self.script_runtime.as_ref())
                                    .and_then(|(guid, runtime)| runtime.thing_position(guid));
                                let from = glam::Vec3::from_array(player.controller.position);
                                let run = self.game_control.walk_runs(
                                    from.distance(thing_at.unwrap_or(target).into()),
                                    self.desktop_input.keys.shift() || self.middle_click,
                                );
                                self.game_control.move_pace = Some((target, run));
                                run
                            }
                        };
                        // A plain walk ends on the spot, as does one to put something down there,
                        // which happens on the way; walking up to something stops short of it.
                        let walking_to_spot = self.game_control.pending_interactable.is_none()
                            && self.game_control.pending_teleporter.is_none()
                            && self.game_control.pending_pickup_item.is_none()
                            && self.game_control.pending_unstake.is_none()
                            && self.game_control.pending_attack_target.is_none()
                            && self.game_control.pending_discipline_approach.is_none()
                            && self.game_control.pending_feed_target.is_none();
                        // The spot beside the way is walked onto, whatever the walk is for.
                        let stepping_aside = self
                            .game_control
                            .move_detour
                            .is_some_and(|detour| detour.aside == target);
                        let move_stop_radius = if stepping_aside {
                            MOVE_ARRIVE_DISTANCE
                        } else {
                            self.game_control
                                .pending_discipline_approach
                                .map(|pending| {
                                    f32::from_bits(pending.max_distance_bits)
                                        .max(0.0)
                                        .min(MOVE_STOP_RADIUS)
                                })
                                .unwrap_or(if walking_to_spot {
                                    MOVE_ARRIVE_DISTANCE
                                } else {
                                    MOVE_STOP_RADIUS
                                })
                        };
                        if on_last_stretch && distance <= move_stop_radius {
                            next_stop = None;
                            self.game_control.move_target = None;
                            self.game_control.move_pace = None;
                            sync_camera_to_player(camera, Some(player));
                            (0.0, 0.0, false, standing_yaw)
                        } else {
                            let way = next_stop.map_or(delta, |stop| {
                                [
                                    stop[0] - player.controller.position[0],
                                    stop[1] - player.controller.position[1],
                                ]
                            });
                            let yaw_radians = if way[0].hypot(way[1]) > MOVE_ARRIVE_DISTANCE {
                                movement_yaw_from_direction(way)
                            } else {
                                player.controller.yaw_radians
                            };
                            max_distance = Some(distance);
                            (0.0, 1.0, run, yaw_radians)
                        }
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
                let routed = next_stop.filter(|_| !player.noclip);
                let mut stop_reached = false;
                let mut step_part = 1.0;
                let mut report = if stick_led {
                    let is_free = |spot| {
                        self.script_runtime.as_ref().is_none_or(|runtime| {
                            let walker = runtime.current_player_guid();
                            runtime.walker_step_blocker(walker, before, spot).is_none()
                        })
                    };
                    let (report, part) = player.controller.step_with_stick(
                        &player.collision,
                        stick_heading(stick, camera.yaw_radians),
                        run,
                        walker_radius,
                        dt,
                        is_free,
                    );
                    step_part = part;
                    report
                } else if let Some(stop) = routed {
                    player.controller.yaw_radians = yaw_radians;
                    let (report, reached) = player.controller.step_towards(
                        &player.collision,
                        stop,
                        run,
                        walker_radius,
                        dt,
                    );
                    stop_reached = reached;
                    report
                } else {
                    player
                        .controller
                        .step(input, dt, (!player.noclip).then_some(&player.collision))
                };
                // A thing in the way stops the step. The thing being walked up to is reached
                // as it is; a walk to a spot glances off a thing that is not dead ahead, waits
                // once for someone in the way, and otherwise steps aside around it, trying
                // again a little later when no way aside is found.
                let blocker = if !player.noclip && report.moved {
                    self.script_runtime.as_ref().and_then(|runtime| {
                        runtime.walker_step_blocker(
                            runtime.current_player_guid(),
                            before,
                            report.position,
                        )
                    })
                } else {
                    None
                };
                if let Some(blocker) = blocker
                    && let Some(runtime) = self.script_runtime.as_mut()
                {
                    let walker = runtime.current_player_guid();
                    let direction = [
                        report.position[0] - before[0],
                        report.position[1] - before[1],
                        0.0,
                    ];
                    let step = planar_distance(before, report.position);
                    stop_reached = false;
                    player.controller.position = before;
                    report.position = before;
                    report.moved = false;
                    report.blocked = false;
                    report.sector_index = None;
                    let approached = self.game_control.approached_thing_guid() == Some(blocker);
                    match self.game_control.move_target {
                        _ if approached => {}
                        None => report.blocked = true,
                        Some(target) => {
                            let now = re_core::clock::now();
                            let hold = |ms: u64| now + std::time::Duration::from_millis(ms);
                            let remaining = glam::Vec3::from_array(target)
                                .distance(glam::Vec3::from_array(before));
                            let detour = self
                                .game_control
                                .move_detour
                                .filter(|detour| detour.aside == target);
                            let end = self
                                .game_control
                                .move_route
                                .as_ref()
                                .and_then(|route| route.stops.back().copied())
                                .unwrap_or(target);
                            let stand_at = |spot: [f32; 3]| {
                                if routed.is_some() {
                                    player.collision.walker_floor(spot, walker_radius).map(
                                        |floor| ([spot[0], spot[1], floor.z], floor.sector_index),
                                    )
                                } else {
                                    player.controller.straight_walk_to(&player.collision, spot)
                                }
                            };
                            let on_the_way = routed.is_some_and(|stop| stop != target)
                                && self
                                    .game_control
                                    .move_route
                                    .as_ref()
                                    .is_some_and(|route| route.stops.len() > 1);
                            let near_stop = routed.is_some_and(|stop| {
                                glam::Vec3::from_array(stop)
                                    .distance(glam::Vec3::from_array(before))
                                    < walker_radius
                            });
                            let glanced = runtime
                                .walker_glance_off(walker, before, direction, step, blocker)
                                .and_then(stand_at);
                            if on_the_way && near_stop {
                                // Near enough to a stop something stands on: on to the next.
                                stop_reached = true;
                            } else if remaining < player.controller.radius {
                                report.blocked = true;
                            } else if let Some((spot, sector_index)) = glanced {
                                player.controller.position = spot;
                                report.position = spot;
                                report.moved = true;
                                report.sector_index = sector_index;
                                self.game_control.move_waited_for = None;
                            } else if matches!(
                                runtime.thing_game_types.get(&blocker).copied(),
                                Some(THING_TYPE_ACTOR | THING_TYPE_PLAYER)
                            ) && self.game_control.move_waited_for != Some(target)
                            {
                                self.game_control.move_waited_for = Some(target);
                                self.game_control.move_hold = Some((target, hold(300)));
                            } else if let Some(detour) = detour {
                                self.game_control.move_detour = None;
                                self.game_control.move_target = Some(detour.goal);
                                self.game_control.move_pace = Some((detour.goal, run));
                                self.game_control.move_hold = Some((detour.goal, hold(100)));
                            } else if let Some(aside) =
                                runtime.walker_step_aside(walker, before, direction, |spot| {
                                    let (spot, _) = stand_at(spot)?;
                                    // The walk has to be able to go on from there.
                                    (routed.is_none()
                                        || [(before, spot), (spot, end)].into_iter().all(
                                            |(from, to)| {
                                                player.collision.walk_route(
                                                    from,
                                                    to,
                                                    walker_radius,
                                                    true,
                                                ) != re_game::WalkRoute::Closed
                                            },
                                        ))
                                    .then_some(spot)
                                })
                            {
                                self.game_control.move_detour = Some(MoveDetour {
                                    aside,
                                    goal: target,
                                });
                                self.game_control.move_target = Some(aside);
                                self.game_control.move_pace = Some((aside, run));
                            } else {
                                self.game_control.move_hold = Some((target, hold(500)));
                            }
                        }
                    }
                } else if report.moved {
                    self.game_control.move_waited_for = None;
                }
                if stop_reached && let Some(route) = self.game_control.move_route.as_mut() {
                    // The goal itself stays until the walk is told it has arrived.
                    if route.stops.len() > 1 {
                        route.stops.pop_front();
                    }
                }
                if let Some(sector_index) = report.sector_index {
                    player.current_sector_index = Some(sector_index);
                } else if player.noclip {
                    player.current_sector_index = None;
                }
                if order_dropped {
                    self.game_control.reset();
                }
                if self.game_control.move_target.is_some() && report.blocked && !report.moved {
                    self.game_control.move_target = None;
                    self.game_control.pending_interactable = None;
                    self.game_control.pending_teleporter = None;
                    self.game_control.pending_pickup_item = None;
                    self.game_control.pending_drop_item = None;
                    self.game_control.pending_unstake = None;
                    self.game_control.pending_feed_target = None;
                    self.game_control.pending_attack_target = None;
                    self.game_control.pending_discipline_approach = None;
                }
                sync_camera_to_player(camera, Some(player));
                // The running motion goes with the speed, so a slowed runner walks.
                let running_motion = move_speeds.map_or(run, |(walk, run_speed)| {
                    (if run { run_speed } else { walk }) > MOVE_RUN_MOTION_SPEED
                }) && run_shows(step_part);
                (
                    sync_window_player_visual_state_to_controller(player),
                    stop_player_action || order_dropped,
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
    /// state slows it. A player made from the chronicle's template has no scene thing, so
    /// the speeds are read from that template.
    fn current_player_move_speeds(&mut self) -> Option<(f32, f32)> {
        let runtime = self.script_runtime.as_ref()?;
        let guid = runtime.current_player_guid();
        let thing_guid = u32::try_from(guid).ok()?;
        let instance_speeds = self.scene_plan.as_ref().and_then(|plan| {
            let instance = plan
                .instances
                .iter()
                .find(|instance| instance.thing_guid == thing_guid)?;
            let walk = f32::from_bits(instance.actor_walk_speed_bits?);
            let run = instance.actor_run_speed_bits.map_or(walk, f32::from_bits);
            Some((walk, run))
        });
        let multiplier = runtime.actor_move_speed_multiplier(guid);
        let (walk, run) = match instance_speeds {
            Some(speeds) => speeds,
            None => {
                let template_name = runtime.thing_template_name(guid)?;
                self.render_build_cache
                    .actor_template_move_speeds(&self.provider, &template_name)?
            }
        };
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
            || !self.touch_input.is_empty()
            || self.stick_walks()
            || self.game_control.has_pending_action()
    }
}
