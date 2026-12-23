//! Projectile launch and flight.

use super::*;

impl WindowShell {
    pub(crate) fn advance_active_projectile_distance(
        &mut self,
        projectile: WindowActiveProjectile,
        requested_step: f32,
        direction_override: Option<[f32; 3]>,
        now: Instant,
    ) -> Option<WindowActiveProjectile> {
        self.advance_active_projectile_distance_with_velocity_delta(
            projectile,
            requested_step,
            direction_override,
            [0.0; 3],
            now,
        )
    }

    pub(crate) fn advance_active_projectile_distance_with_velocity_delta(
        &mut self,
        mut projectile: WindowActiveProjectile,
        requested_step: f32,
        direction_override: Option<[f32; 3]>,
        tick_velocity_delta: [f32; 3],
        now: Instant,
    ) -> Option<WindowActiveProjectile> {
        if self.expire_active_projectile_if_needed(&projectile, now) {
            return None;
        }
        if projectile.physics_resting {
            return Some(projectile);
        }
        let velocity = glam::Vec3::from_array(projectile.velocity);
        let direction = direction_override
            .and_then(|direction| glam::Vec3::from_array(direction).try_normalize())
            .or_else(|| velocity.try_normalize());
        let Some(direction) = direction else {
            return Some(projectile);
        };
        // Thing modifier 0x88 is consumed only by the InstantFire trace.
        // Ordinary PHYSICS projectiles do not use it as a travelled-distance
        // lifetime/cutoff.
        let instant_fire = projectile.source.projectile_flags() & PROJECTILE_FLAG_INSTANT_FIRE != 0;
        let remaining_distance = instant_fire
            .then(|| {
                projectile
                    .max_distance
                    .filter(|distance| distance.is_finite() && *distance > 0.0)
                    .map(|distance| (distance - projectile.traveled_distance).max(0.0))
            })
            .flatten();
        let step_distance =
            remaining_distance.map_or(requested_step, |remaining| requested_step.min(remaining));
        if !step_distance.is_finite() || step_distance <= 0.0001 {
            self.print_projectile_whiff(
                projectile.source.attacker_guid(),
                projectile.projectile_guid,
                0,
                match projectile.source {
                    WindowProjectileSource::Player(_) => "player",
                    WindowProjectileSource::Npc(_) => "ai",
                    WindowProjectileSource::Script(_) => "script",
                },
                "max_distance",
                projectile.fired_at,
                now,
            );
            self.finish_active_projectile_runtime(projectile.projectile_guid);
            return None;
        }

        let current_player_guid = self
            .script_runtime
            .as_ref()
            .map_or(0, GameRuntime::current_player_guid);
        let current_player_position = self.player_position_for_interaction().unwrap_or([0.0; 3]);
        let collision = self.player.as_ref().map(|player| &player.collision);
        let mut excluded_world_triangles = Vec::new();
        let world_hit = loop {
            let world_hit = collision.as_ref().and_then(|collision| {
                collision.raycast_solid_excluding(
                    projectile.position,
                    direction.to_array(),
                    step_distance,
                    &excluded_world_triangles,
                )
            });
            let Some(world_hit) = world_hit else {
                break None;
            };
            if instant_fire {
                // InstantFire consumes/removes on the first surface result even when
                // the surface hit test would return 0 for a velocity-facing normal.
                break Some(world_hit);
            }
            let normal = glam::Vec3::from_array(world_hit.normal);
            if velocity.dot(normal) <= 1.0 {
                break Some(world_hit);
            }
            // Movement keeps walking the collision result list when SurfaceHit
            // returns 0. Exclude only this triangle and preserve the
            // segment/distance ordering for the next result.
            excluded_world_triangles.push(world_hit.triangle_index);
        };
        let mut excluded_actor_guids = BTreeSet::new();
        let container_hit = self.script_runtime.as_ref().and_then(|runtime| {
            runtime.projectile_first_container_hit(
                projectile.source.attacker_guid(),
                projectile.position,
                direction.to_array(),
                step_distance,
            )
        });
        let prop_hit = (!instant_fire)
            .then(|| {
                self.script_runtime.as_ref().and_then(|runtime| {
                    runtime.projectile_first_prop_hit(
                        projectile.source.attacker_guid(),
                        projectile.position,
                        direction.to_array(),
                        step_distance,
                    )
                })
            })
            .flatten();
        let actor_hit = loop {
            let actor_hit = self.script_runtime.as_ref().and_then(|runtime| {
                runtime.projectile_first_actor_hit_excluding(
                    projectile.source.attacker_guid(),
                    projectile.position,
                    direction.to_array(),
                    step_distance,
                    current_player_guid,
                    current_player_position,
                    &excluded_actor_guids,
                )
            });
            let actor_wins = actor_hit.is_some_and(|(_, actor_distance)| {
                world_hit
                    .as_ref()
                    .is_none_or(|world_hit| actor_distance <= world_hit.distance)
                    && container_hit
                        .is_none_or(|(_, container_distance)| actor_distance <= container_distance)
                    && prop_hit.is_none_or(|(_, prop_distance)| actor_distance <= prop_distance)
            });
            let Some((hit_guid, _)) = actor_hit else {
                break None;
            };
            if !actor_wins {
                break actor_hit;
            }
            let passthrough = self.script_runtime.as_ref().is_some_and(|runtime| {
                runtime.projectile_party_player_passthrough(
                    projectile.source.attacker_guid(),
                    hit_guid,
                )
            });
            if !passthrough {
                break actor_hit;
            }
            if let Some(runtime) = &mut self.script_runtime {
                let _ =
                    runtime.projectile_attack_margin(projectile.source.attacker_guid(), hit_guid);
            }
            excluded_actor_guids.insert(hit_guid);
        };
        let actor_wins = actor_hit.is_some_and(|(_, actor_distance)| {
            world_hit
                .as_ref()
                .is_none_or(|world_hit| actor_distance <= world_hit.distance)
                && container_hit
                    .is_none_or(|(_, container_distance)| actor_distance <= container_distance)
                && prop_hit.is_none_or(|(_, prop_distance)| actor_distance <= prop_distance)
        });
        let prop_wins = prop_hit.is_some_and(|(_, prop_distance)| {
            world_hit
                .as_ref()
                .is_none_or(|world_hit| prop_distance <= world_hit.distance)
                && actor_hit.is_none_or(|(_, actor_distance)| prop_distance < actor_distance)
                && container_hit
                    .is_none_or(|(_, container_distance)| prop_distance <= container_distance)
        });
        let container_wins = container_hit.is_some_and(|(_, container_distance)| {
            world_hit
                .as_ref()
                .is_none_or(|world_hit| container_distance <= world_hit.distance)
                && actor_hit.is_none_or(|(_, actor_distance)| container_distance < actor_distance)
                && prop_hit.is_none_or(|(_, prop_distance)| container_distance < prop_distance)
        });

        if actor_wins {
            let (hit_guid, hit_distance) = actor_hit.expect("actor hit checked");
            if let Some(script_runtime) = &mut self.script_runtime {
                script_runtime.seed_projectile_launch_runtime(
                    projectile.projectile_guid,
                    projectile.position,
                    projectile.velocity,
                );
            }
            match projectile.source.clone() {
                WindowProjectileSource::Player(source) => {
                    self.resolve_player_projectile_impact(
                        source,
                        projectile.clone(),
                        hit_guid,
                        hit_distance,
                        now,
                    );
                }
                WindowProjectileSource::Npc(source) => {
                    self.resolve_npc_projectile_impact(
                        source,
                        projectile.clone(),
                        hit_guid,
                        hit_distance,
                        now,
                    );
                }
                WindowProjectileSource::Script(source) => {
                    self.resolve_script_projectile_impact(
                        source,
                        projectile.clone(),
                        hit_guid,
                        hit_distance,
                        now,
                    );
                }
            }
            let exploded = if projectile.source.explodes_on_actor_contact() {
                self.spawn_active_projectile_explosion(
                    &projectile,
                    PROJECTILE_FLAG_EXPLODE_ON_THING,
                    now,
                )
            } else {
                false
            };
            self.finish_active_projectile_runtime(projectile.projectile_guid);
            if exploded {
                self.console.runtime.print(format!(
                    "combat_projectile_explode_thing actor={} target={} projectile_guid={} explosion={}",
                    projectile.source.attacker_guid(),
                    hit_guid,
                    projectile.projectile_guid,
                    projectile.source.projectile_explosion_template().unwrap_or("none"),
                ));
            }
            return None;
        }

        if prop_wins {
            let (hit_guid, _) = prop_hit.expect("prop hit checked");
            if let Some(script_runtime) = &mut self.script_runtime {
                script_runtime.seed_projectile_launch_runtime(
                    projectile.projectile_guid,
                    projectile.position,
                    projectile.velocity,
                );
            }
            let exploded = if projectile.source.explodes_on_container_contact() {
                self.spawn_active_projectile_explosion(
                    &projectile,
                    PROJECTILE_FLAG_EXPLODE_ON_THING,
                    now,
                )
            } else {
                false
            };
            self.finish_active_projectile_runtime(projectile.projectile_guid);
            self.console.runtime.print(format!(
                "combat_projectile_prop actor={} target={} projectile_guid={} exploded={}",
                projectile.source.attacker_guid(),
                hit_guid,
                projectile.projectile_guid,
                exploded,
            ));
            return None;
        }

        if container_wins {
            let (hit_guid, _) = container_hit.expect("container hit checked");
            let (new_health, hit_sound_class, effects) =
                if let Some(script_runtime) = &mut self.script_runtime {
                    script_runtime.seed_projectile_launch_runtime(
                        projectile.projectile_guid,
                        projectile.position,
                        projectile.velocity,
                    );
                    let (new_health, effects) = script_runtime
                        .damage_container(hit_guid, projectile.source.projectile_damage_rating());
                    let hit_sound_class = script_runtime
                        .world_state
                        .thing(hit_guid)
                        .map_or(0, |thing| thing.hit_sound_class);
                    (new_health, hit_sound_class, effects)
                } else {
                    (None, 0, ScriptEffects::default())
                };
            self.apply_window_script_effects("combat_container_open", effects);
            let _ = self.consume_projectile_hit_foley_rng(&projectile, hit_sound_class);
            let exploded = if projectile.source.explodes_on_container_contact() {
                self.spawn_active_projectile_explosion(
                    &projectile,
                    PROJECTILE_FLAG_EXPLODE_ON_THING,
                    now,
                )
            } else {
                false
            };
            self.finish_active_projectile_runtime(projectile.projectile_guid);
            self.console.runtime.print(format!(
                "combat_projectile_container actor={} target={} projectile_guid={} damage={:.1} health={} exploded={}",
                projectile.source.attacker_guid(),
                hit_guid,
                projectile.projectile_guid,
                projectile.source.projectile_damage_rating(),
                new_health
                    .map(|health| format!("{health:.1}"))
                    .unwrap_or_else(|| "none".to_owned()),
                exploded,
            ));
            return None;
        }

        if let Some(world_hit) = world_hit {
            projectile.velocity = projectile_surface_contact_velocity(
                projectile.velocity,
                tick_velocity_delta,
                world_hit.distance,
                step_distance,
            );
            if instant_fire {
                // InstantFire explicitly moves the projectile to the surface contact
                // point before SurfaceHit.
                projectile.position = world_hit.position;
                projectile.traveled_distance += world_hit.distance;
            }
            if let Some(script_runtime) = &mut self.script_runtime {
                script_runtime.seed_projectile_launch_runtime(
                    projectile.projectile_guid,
                    projectile.position,
                    projectile.velocity,
                );
            }
            let material_foley_id = self.player.as_ref().map_or(7, |player| {
                player.surface_foley_id(world_hit.triangle_index)
            });
            self.leave_hit_mark(&projectile, world_hit.position, world_hit.normal, now);
            if projectile.source.projectile_flags() & PROJECTILE_FLAG_EXPLODE_ON_WALL != 0 {
                // Projectile surface hits dispatch the generic Thing foley event before
                // creating/removing the wall explosion.
                let _ = self.consume_projectile_surface_foley_rng(&projectile, material_foley_id);
                let exploded = self.spawn_active_projectile_explosion(
                    &projectile,
                    PROJECTILE_FLAG_EXPLODE_ON_WALL,
                    now,
                );
                self.finish_active_projectile_runtime(projectile.projectile_guid);
                self.console.runtime.print(format!(
                    "combat_projectile_surface actor={} projectile_guid={} response=explode_wall spawned={} explosion={}",
                    projectile.source.attacker_guid(),
                    projectile.projectile_guid,
                    exploded,
                    projectile.source.projectile_explosion_template().unwrap_or("none"),
                ));
                return None;
            }
            let impact_dot = glam::Vec3::from_array(projectile.velocity)
                .dot(glam::Vec3::from_array(world_hit.normal));
            if impact_dot < -10.0 {
                let _ = self.consume_projectile_surface_foley_rng(&projectile, material_foley_id);
            }
            if projectile.source.projectile_flags() & PROJECTILE_FLAG_INSTANT_FIRE != 0 {
                self.finish_active_projectile_runtime(projectile.projectile_guid);
                self.print_projectile_whiff(
                    projectile.source.attacker_guid(),
                    projectile.projectile_guid,
                    0,
                    match projectile.source {
                        WindowProjectileSource::Player(_) => "player",
                        WindowProjectileSource::Npc(_) => "ai",
                        WindowProjectileSource::Script(_) => "script",
                    },
                    "instant_surface_hit",
                    projectile.fired_at,
                    now,
                );
                return None;
            }
            if let Some(bounced_velocity) = projectile_surface_bounce_velocity(
                projectile.velocity,
                world_hit.normal,
                projectile.source.projectile_restitution(),
            ) {
                projectile.velocity = bounced_velocity;
                projectile.physics_resting = projectile_surface_resting(projectile.velocity);
                if let Some(script_runtime) = &mut self.script_runtime {
                    script_runtime.seed_projectile_launch_runtime(
                        projectile.projectile_guid,
                        projectile.position,
                        projectile.velocity,
                    );
                    if projectile.physics_resting {
                        script_runtime.mark_projectile_physics_resting(projectile.projectile_guid);
                    }
                }
                self.console.runtime.print(format!(
                    "combat_projectile_surface actor={} projectile_guid={} response=bounce normal={:?} restitution={:.3} velocity={:?}",
                    projectile.source.attacker_guid(),
                    projectile.projectile_guid,
                    world_hit.normal,
                    projectile.source.projectile_restitution(),
                    projectile.velocity,
                ));
                return Some(projectile);
            }
            return Some(projectile);
        }

        projectile.position =
            (glam::Vec3::from_array(projectile.position) + direction * step_distance).to_array();
        projectile.traveled_distance += step_distance;
        if let Some(script_runtime) = &mut self.script_runtime {
            script_runtime.seed_projectile_launch_runtime(
                projectile.projectile_guid,
                projectile.position,
                projectile.velocity,
            );
        }
        if remaining_distance.is_some_and(|remaining| requested_step >= remaining) {
            self.print_projectile_whiff(
                projectile.source.attacker_guid(),
                projectile.projectile_guid,
                0,
                match projectile.source {
                    WindowProjectileSource::Player(_) => "player",
                    WindowProjectileSource::Npc(_) => "ai",
                    WindowProjectileSource::Script(_) => "script",
                },
                "max_distance",
                projectile.fired_at,
                now,
            );
            self.finish_active_projectile_runtime(projectile.projectile_guid);
            None
        } else {
            Some(projectile)
        }
    }

    pub(crate) fn advance_active_projectiles(&mut self, simulation_dt: f32) {
        if !simulation_dt.is_finite() || simulation_dt <= 0.0 {
            return;
        }
        let now = re_core::clock::now();
        let mut active = Vec::new();
        let projectiles = std::mem::take(&mut self.combat.active_projectiles);
        for mut projectile in projectiles {
            let runtime_remove_state = self
                .script_runtime
                .as_ref()
                .and_then(|runtime| runtime.world_state.thing(projectile.projectile_guid))
                .map(|thing| (thing.removed, thing.flags));
            if runtime_remove_state
                .is_some_and(|(removed, flags)| removed || flags & THING_FLAG_REMOVE != 0)
            {
                if runtime_remove_state.is_some_and(|(removed, _)| !removed) {
                    self.finish_active_projectile_runtime(projectile.projectile_guid);
                }
                continue;
            }
            if let Some((flags, damage, damage_type, owner_guid, expire_time_ms)) = self
                .script_runtime
                .as_ref()
                .and_then(|runtime| runtime.world_state.thing(projectile.projectile_guid))
                .map(|thing| {
                    (
                        thing.projectile_flags,
                        thing.projectile_damage,
                        thing.projectile_damage_type,
                        thing.owner_guid.unwrap_or(0),
                        thing.expire_time_ms,
                    )
                })
            {
                projectile
                    .source
                    .sync_runtime_projectile_fields(flags, damage, damage_type);
                projectile.source.sync_runtime_projectile_owner(owner_guid);
                projectile.expires_at = self
                    .script_runtime
                    .as_ref()
                    .and_then(|runtime| runtime.instant_for_game_time_ms(expire_time_ms));
            }
            let runtime_move_type = self
                .script_runtime
                .as_ref()
                .and_then(|runtime| runtime.world_state.thing(projectile.projectile_guid))
                .map(|thing| thing.move_type);
            if let Some(runtime_velocity) = self
                .script_runtime
                .as_ref()
                .and_then(|runtime| runtime.world_state.thing(projectile.projectile_guid))
                .and_then(|thing| thing.velocity_bits)
                .map(|bits| bits.map(f32::from_bits))
                .filter(|velocity| velocity.iter().all(|value| value.is_finite()))
            {
                projectile.velocity = runtime_velocity;
            }
            if runtime_move_type.is_some_and(|move_type| move_type != 3) {
                if !self.expire_active_projectile_if_needed(&projectile, now) {
                    active.push(projectile);
                }
                continue;
            }
            let runtime_physics_flags = self
                .script_runtime
                .as_ref()
                .and_then(|runtime| runtime.world_state.thing(projectile.projectile_guid))
                .map(|thing| thing.physics_flags as u32);
            let physics_flags = runtime_physics_flags.unwrap_or_else(|| {
                projectile.source.projectile_physics_flags()
                    | if projectile.physics_resting { 0x08 } else { 0 }
            });
            if runtime_physics_flags.is_some() {
                projectile.physics_resting = physics_flags & 0x08 != 0;
            }
            if !projectile.physics_resting {
                let orientation_updates = self
                    .script_runtime
                    .as_mut()
                    .map(|runtime| {
                        runtime.integrate_thing_rotational_velocity(
                            projectile.projectile_guid,
                            simulation_dt,
                        )
                    })
                    .unwrap_or_default();
                if !orientation_updates.is_empty() {
                    self.apply_script_render_updates(&orientation_updates);
                }
            }
            let mut tick_velocity_delta = [0.0; 3];
            if !projectile.physics_resting && physics_flags & 1 != 0 {
                let gravity = projectile.source.projectile_gravity();
                if gravity.is_finite() {
                    tick_velocity_delta[2] = -gravity * simulation_dt;
                    projectile.velocity[2] += tick_velocity_delta[2];
                }
            }
            let speed = glam::Vec3::from_array(projectile.velocity).length();
            let requested_step = speed * simulation_dt;
            if let Some(projectile) = self.advance_active_projectile_distance_with_velocity_delta(
                projectile,
                requested_step,
                None,
                tick_velocity_delta,
                now,
            ) {
                self.show_flying_thing(projectile.projectile_guid);
                active.push(projectile);
            }
        }
        self.combat.active_projectiles = active;
    }

    /// Puts the model of a thing in flight where the thing has got to.
    fn show_flying_thing(&mut self, thing_guid: i32) {
        let Some(runtime) = self.script_runtime.as_ref() else {
            return;
        };
        let place = runtime.thing_position(thing_guid);
        let turn = runtime.thing_orientation(thing_guid);
        let moved = place.map(|to| ScriptRenderUpdate::DynamicModelSetPosition { thing_guid, to });
        let turned =
            turn.map(|to| ScriptRenderUpdate::DynamicModelSetOrientation { thing_guid, to });
        let updates = moved.into_iter().chain(turned).collect::<Vec<_>>();
        self.apply_script_render_updates(&updates);
    }

    /// Where a shot leaves an actor's weapon as the actor stands now.
    pub(crate) fn shot_start(
        &mut self,
        actor_guid: i32,
        motion_mode: i32,
        fallback_source_position: [f32; 3],
    ) -> [f32; 3] {
        let motion_resolution = self.resolve_actor_attack_motion_mode(actor_guid, motion_mode);
        let animation = self.load_actor_motion_animation(actor_guid, &motion_resolution);
        let (frame_position, frame_aux_vector) = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.actor_render_transform(actor_guid))
            .unwrap_or((fallback_source_position, [0.0; 3]));
        let contact_time_ms = animation
            .as_ref()
            .and_then(|animation| attack_contact_delay(animation, COMBAT_MOTION_SPEED))
            .map(|delay| delay.as_millis() as u64)
            .unwrap_or(0);
        animation
            .as_ref()
            .and_then(|animation| {
                re_scene::sample_model_animation_motion_tag_position(
                    animation,
                    MOTIONTAG_WEAPON,
                    contact_time_ms,
                    [0.0; 3],
                    Some(frame_position),
                    Some(frame_aux_vector),
                )
            })
            .unwrap_or(frame_position)
    }

    pub(crate) fn projectile_launch_state(
        &mut self,
        actor_guid: i32,
        motion_mode: i32,
        target_position: [f32; 3],
        fallback_source_position: [f32; 3],
        local_velocity: Option<[f32; 3]>,
        fallback_speed: Option<f32>,
        weapon_accuracy: f32,
    ) -> ([f32; 3], [f32; 3], [f32; 3]) {
        // Firing a projectile attack re-faces the attacker toward the freshly
        // resolved target before it builds the shot basis. This matters when the
        // target moved during the attack windup: the attacker re-faces at release.
        let _ = self.face_actor_towards_position(actor_guid, target_position);
        let muzzle_position = self.shot_start(actor_guid, motion_mode, fallback_source_position);
        let mut local_velocity = local_velocity
            .or_else(|| {
                fallback_speed
                    .filter(|speed| speed.is_finite() && *speed > 0.0)
                    .map(|speed| [0.0, speed, 0.0])
            })
            .unwrap_or([0.0; 3]);
        let mut local_forward = [0.0, 1.0, 0.0];
        if let Some(runtime) = &mut self.script_runtime {
            let actor_accuracy = runtime.actor_current_stat_value(actor_guid, 1);
            let accuracy_roll = runtime.next_game_random_unit();
            let spread = 100.0 - (accuracy_roll * 100.0 + weapon_accuracy + actor_accuracy);
            if spread > 0.0 {
                let first_angle_roll = runtime.next_game_random_unit();
                let second_angle_roll = runtime.next_game_random_unit();
                if let Some(angles) = projectile_launch_spread_angles(
                    accuracy_roll,
                    weapon_accuracy,
                    actor_accuracy,
                    first_angle_roll,
                    second_angle_roll,
                ) {
                    local_velocity = projectile_spread_rotate_vector(local_velocity, angles);
                    local_forward = projectile_spread_rotate_vector(local_forward, angles);
                }
            }
        }
        let world_velocity =
            projectile_world_velocity(muzzle_position, target_position, local_velocity)
                .unwrap_or(local_velocity);
        let shot_direction =
            projectile_world_velocity(muzzle_position, target_position, local_forward)
                .and_then(|direction| {
                    glam::Vec3::from_array(direction)
                        .try_normalize()
                        .map(|v| v.to_array())
                })
                .unwrap_or_else(|| {
                    (glam::Vec3::from_array(target_position)
                        - glam::Vec3::from_array(muzzle_position))
                    .try_normalize()
                    .unwrap_or(glam::Vec3::Y)
                    .to_array()
                });
        (muzzle_position, world_velocity, shot_direction)
    }

    pub(crate) fn launch_active_projectile(
        &mut self,
        source: WindowProjectileSource,
        projectile_guid: i32,
        target_guid: i32,
        distance: f32,
        projectile_report: ProjectileFireReport,
        launch_position: [f32; 3],
        world_velocity: [f32; 3],
        shot_direction: [f32; 3],
        now: Instant,
    ) {
        let projectile_flags = source.projectile_flags();
        let projectile_explosion_template = source.projectile_explosion_template();
        let projectile_lifetime_ms = source.projectile_lifetime_ms();
        let (projectile_speed, projectile_velocity, projectile_max_distance) = match &source {
            WindowProjectileSource::Player(source) => (
                source.projectile_speed,
                source.projectile_velocity,
                source.projectile_max_distance,
            ),
            WindowProjectileSource::Npc(source) => (
                source.projectile_speed,
                source.projectile_velocity,
                source.projectile_max_distance,
            ),
            WindowProjectileSource::Script(source) => (
                source.projectile_speed,
                source.projectile_velocity,
                source.projectile_max_distance,
            ),
        };
        let muzzle_flash_template_name = source.muzzle_flash_template_name().map(str::to_owned);
        let actor_guid = source.attacker_guid();
        let actor_orientation = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.thing(actor_guid))
            .and_then(|thing| thing.orientation_bits)
            .map(|bits| bits.map(f32::from_bits))
            .unwrap_or([0.0; 3]);
        let weapon_guid = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.actor_active_weapon_item(actor_guid))
            .map(|(guid, _)| guid);
        let weapon_shot = matches!(
            &source,
            WindowProjectileSource::Player(_) | WindowProjectileSource::Npc(_)
        );
        if weapon_shot {
            self.combat.launching_projectile_guid = Some(projectile_guid);
        }
        let mut moved_drawables =
            self.apply_script_render_updates(&projectile_report.render_updates);
        self.combat.launching_projectile_guid = None;
        if let Some(script_runtime) = &mut self.script_runtime {
            if matches!(
                &source,
                WindowProjectileSource::Player(_) | WindowProjectileSource::Npc(_)
            ) {
                script_runtime.add_thing_flags(projectile_guid, THING_FLAG_SUPPRESS_NETWORK_REMOVE);
            }
            script_runtime.seed_projectile_launch_runtime(
                projectile_guid,
                launch_position,
                world_velocity,
            );
            if let Some(orientation) = re_scene::thing_orientation_for_forward(shot_direction) {
                script_runtime.seed_thing_orientation(projectile_guid, orientation);
            }
            script_runtime.seed_thing_physics_flags(
                projectile_guid,
                source.projectile_physics_flags() as i32,
            );
        }
        let _ = self.hide_arrow_mesh(actor_guid);
        // Spawning a projectile plays Foley mode 0x16 ("use") on the weapon after
        // the main projectile is created and before muzzle flash/ammo.
        if let Some(weapon_guid) = weapon_guid {
            let _ = self.consume_thing_foley_rng(weapon_guid, ITEM_USE_FOLEY_MODE);
        }
        let muzzle_flash_report = if let (Some(template_name), Some(script_runtime)) = (
            muzzle_flash_template_name.as_deref(),
            self.script_runtime.as_mut(),
        ) {
            // Spawning a projectile creates the attack-mode 0x85/0x86 muzzle-flash
            // template with the owner's orientation and the shot matrix translation.
            let report = script_runtime.spawn_unowned_nex_thing(
                actor_guid,
                template_name,
                launch_position,
                actor_orientation,
            );
            if let Some(muzzle_guid) = report.projectile_guid {
                script_runtime.add_thing_flags(muzzle_guid, THING_FLAG_SUPPRESS_NETWORK_REMOVE);
            }
            report
        } else {
            ProjectileFireReport::default()
        };
        moved_drawables += self.apply_script_render_updates(&muzzle_flash_report.render_updates);
        let reloaded_ammo_guid = if let Some(attack_mode) = source.weapon_attack_mode()
            && let Some(script_runtime) = &mut self.script_runtime
        {
            script_runtime
                .consume_weapon_projectile_ammo(actor_guid, attack_mode)
                .and_then(|(_, ammo_guid)| ammo_guid)
        } else {
            None
        };
        if let Some(ammo_guid) = reloaded_ammo_guid {
            let _ = self.consume_thing_foley_rng(ammo_guid, ITEM_USE_FOLEY_MODE);
        }
        if (projectile_report.new_world_commands != 0
            || muzzle_flash_report.new_world_commands != 0)
            && let Some(script_runtime) = &self.script_runtime
        {
            self.sequence_exit_state
                .apply_script_runtime(script_runtime);
        }
        let (actor_guid, kind, weapon_name, projectile_name) = match &source {
            WindowProjectileSource::Player(source) => (
                source.player_guid,
                "player",
                source.weapon_template_name.as_deref().unwrap_or("none"),
                source.projectile_template_name.as_deref().unwrap_or("none"),
            ),
            WindowProjectileSource::Npc(source) => (
                source.actor_guid,
                "ai",
                source.weapon_template_name.as_deref().unwrap_or("none"),
                source.projectile_template_name.as_deref().unwrap_or("none"),
            ),
            WindowProjectileSource::Script(source) => (
                source.owner_guid,
                "script",
                "none",
                source.projectile_template_name.as_deref().unwrap_or("none"),
            ),
        };
        self.console.runtime.print(format!(
            "combat_projectile_fire actor={} target={} kind={} projectile_guid={} projectile={} distance={:.1} speed={} local_velocity={:?} launch={:?} world_velocity={:?} max_distance={} flags=0x{:x} explosion={} lifetime_ms={} weapon={} new_commands={} render_updates={} moved_drawables={}",
            actor_guid,
            target_guid,
            kind,
            projectile_guid,
            projectile_name,
            distance,
            projectile_speed
                .map(|speed| format!("{speed:.1}"))
                .unwrap_or_else(|| "default".to_owned()),
            projectile_velocity,
            launch_position,
            world_velocity,
            projectile_max_distance
                .map(|max_distance| format!("{max_distance:.1}"))
                .unwrap_or_else(|| "none".to_owned()),
            projectile_flags,
            projectile_explosion_template.unwrap_or("none"),
            projectile_lifetime_ms
                .map(|lifetime| lifetime.to_string())
                .unwrap_or_else(|| "none".to_owned()),
            weapon_name,
            projectile_report.new_world_commands,
            projectile_report.render_updates.len(),
            moved_drawables,
        ));
        self.track_projectile(
            source,
            projectile_guid,
            launch_position,
            world_velocity,
            shot_direction,
            now,
        );
        self.emit_pending_console_output();
    }

    pub(crate) fn track_projectile(
        &mut self,
        source: WindowProjectileSource,
        projectile_guid: i32,
        launch_position: [f32; 3],
        world_velocity: [f32; 3],
        shot_direction: [f32; 3],
        now: Instant,
    ) {
        let projectile_flags = source.projectile_flags();
        let projectile_lifetime_ms = source.projectile_lifetime_ms();
        let projectile_max_distance = match &source {
            WindowProjectileSource::Player(p) => p.projectile_max_distance,
            WindowProjectileSource::Npc(p) => p.projectile_max_distance,
            WindowProjectileSource::Script(p) => p.projectile_max_distance,
        };
        let physics_resting = source.projectile_physics_flags() & 0x08 != 0;
        let projectile = WindowActiveProjectile {
            fired_at: now,
            projectile_guid,
            source,
            position: launch_position,
            velocity: world_velocity,
            physics_resting,
            traveled_distance: 0.0,
            max_distance: projectile_max_distance,
            expires_at: None,
        };
        let mut projectile = projectile;
        if projectile_flags & PROJECTILE_FLAG_INSTANT_FIRE == 0
            && let Some(lifetime_ms) = projectile_lifetime_ms
            && let Some(runtime) = &mut self.script_runtime
        {
            let expire_time_ms = runtime
                .game_time_ms_at(now)
                .wrapping_add(lifetime_ms as u32) as i32;
            runtime.seed_thing_expire_time(projectile_guid, expire_time_ms);
            projectile.expires_at = runtime.instant_for_game_time_ms(expire_time_ms);
        }
        if projectile_flags & PROJECTILE_FLAG_INSTANT_FIRE != 0 {
            let trace_distance = projectile_max_distance.unwrap_or(100.0).max(0.0);
            let _ = self.advance_active_projectile_distance(
                projectile,
                trace_distance,
                Some(shot_direction),
                now,
            );
        } else {
            self.combat.active_projectiles.push(projectile);
        }
    }
}
