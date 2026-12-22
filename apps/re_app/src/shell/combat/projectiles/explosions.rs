//! Explosions and their damage pulses.

use super::*;

pub(crate) fn explosion_definition_asset_path(path: &str) -> String {
    let leaf = path.rsplit(['\\', '/']).next().unwrap_or(path);
    if leaf.rsplit_once('.').is_some() {
        path.to_owned()
    } else {
        format!("{path}.nex")
    }
}

pub(crate) fn parse_nex_atoi(token: &str) -> i32 {
    let token = token.trim_start();
    let (negative, body) = if let Some(body) = token.strip_prefix('-') {
        (true, body)
    } else if let Some(body) = token.strip_prefix('+') {
        (false, body)
    } else {
        (false, token)
    };
    let mut value = 0i32;
    let mut any = false;
    for byte in body.bytes() {
        if !byte.is_ascii_digit() {
            break;
        }
        any = true;
        value = value.wrapping_mul(10).wrapping_add(i32::from(byte - b'0'));
    }
    if !any {
        return 0;
    }
    if negative {
        value.wrapping_neg()
    } else {
        value
    }
}

pub(crate) fn apply_explosion_set_damage(
    explosion: &mut WindowActiveExplosion,
    event: &re_formats::ExplosionEvent,
    now: Instant,
) {
    let Some(min_damage) = event.arguments.first().map(|value| parse_nex_atoi(value)) else {
        return;
    };
    let Some(max_damage) = event.arguments.get(1).map(|value| parse_nex_atoi(value)) else {
        return;
    };
    let min_damage = min_damage.wrapping_abs();
    let max_damage = if (max_damage as u32) < (min_damage as u32) {
        min_damage.wrapping_add(1)
    } else {
        max_damage
    };
    explosion.min_damage = min_damage as f32;
    explosion.max_damage = max_damage as f32;
    explosion.next_damage_at = None;

    if let Some(pulse_ms) = event.arguments.get(2).map(|value| parse_nex_atoi(value)) {
        explosion.damage_pulse_ms = pulse_ms;
        if pulse_ms != 0 {
            explosion.next_damage_at = Some(now);
        }
    }
    if let Some(damage_type) = event.arguments.get(3).map(|value| parse_nex_atoi(value)) {
        explosion.damage_type = if (0..=9).contains(&damage_type) {
            damage_type
        } else {
            0
        };
    }
    if let Some(radius) = event
        .arguments
        .get(4)
        .and_then(|value| value.parse::<f32>().ok())
        .map(f32::abs)
    {
        explosion.damage_radius = if radius == 0.0 { 64.0 } else { radius };
    }
}

/// The fading or growing of its model that a step of an explosion's script asks for.
pub(crate) fn explosion_model_command(
    thing_guid: i32,
    event: &re_formats::ExplosionEvent,
) -> Option<re_game::RuntimeWorldCommand> {
    use re_formats::ExplosionCommandType as Step;
    let [way, value, rest @ ..] = event.arguments.as_slice() else {
        return None;
    };
    let value = value.parse::<f32>().ok()?;
    let time_ms = match re_formats::explosion_tween_mode_for_name(way) {
        re_formats::ExplosionTweenMode::Instant => 0,
        re_formats::ExplosionTweenMode::Ramp => parse_nex_atoi(rest.first()?),
        _ => return None,
    };
    match re_formats::explosion_command_type_for_name(&event.command) {
        Step::ModelAlpha => Some(re_game::RuntimeWorldCommand::ThingSetAlpha {
            thing_guid,
            alpha_bits: value.to_bits(),
            ramp_time_bits: (time_ms as f32).to_bits(),
        }),
        Step::ModelScale => Some(re_game::RuntimeWorldCommand::ThingSetScale {
            thing_guid,
            scale_bits: Some(value.to_bits()),
            scale_array: None,
            scale_vector_bits: None,
            ramp_time_bits: (time_ms as f32 * 0.001).to_bits(),
        }),
        _ => None,
    }
}

pub(crate) fn runtime_thing_position_for_explosion(
    runtime: &GameRuntime,
    thing: &re_game::RuntimeThingState,
) -> Option<[f32; 3]> {
    runtime.thing_position(thing.guid).or_else(|| {
        thing.position_bits.map(|bits| {
            [
                f32::from_bits(bits[0]),
                f32::from_bits(bits[1]),
                f32::from_bits(bits[2]),
            ]
        })
    })
}

pub(crate) fn explosion_query_distance(
    explosion_position: [f32; 3],
    damage_radius: f32,
    thing_position: [f32; 3],
    collide_type: i32,
    collide_radius: f32,
    collide_height: f32,
) -> Option<f32> {
    match collide_type {
        THING_COLLIDE_SPHERE => {
            let distance = glam::Vec3::from_array(thing_position)
                .distance(glam::Vec3::from_array(explosion_position));
            (distance <= damage_radius + collide_radius).then_some(distance)
        }
        THING_COLLIDE_CYL => {
            let explosion_min_z = explosion_position[2] - damage_radius;
            let explosion_max_z = explosion_position[2] + damage_radius;
            let thing_min_z = thing_position[2];
            let thing_max_z = thing_position[2] + collide_height;
            if thing_max_z < explosion_min_z || explosion_max_z < thing_min_z {
                return None;
            }
            let delta = glam::Vec2::new(
                thing_position[0] - explosion_position[0],
                thing_position[1] - explosion_position[1],
            );
            let distance = delta.length();
            (distance <= damage_radius + collide_radius).then_some(distance)
        }
        // BBOX queries use a sphere/OBB overlap and store result distance 0.
        // RuntimeThingState does not yet preserve the OBB axes/bounds, so do not
        // approximate this branch with a radius and silently change damage/falloff.
        THING_COLLIDE_BBOX | THING_COLLIDE_NONE => None,
        _ => None,
    }
}

pub(crate) fn explosion_bbox_overlap(
    explosion_position: [f32; 3],
    damage_radius: f32,
    thing_position: [f32; 3],
    orientation_degrees: [f32; 3],
    local_bounds: TriggerBounds,
) -> bool {
    if !damage_radius.is_finite()
        || damage_radius < 0.0
        || !explosion_position.iter().all(|value| value.is_finite())
        || !thing_position.iter().all(|value| value.is_finite())
        || !orientation_degrees.iter().all(|value| value.is_finite())
        || !local_bounds.min.iter().all(|value| value.is_finite())
        || !local_bounds.max.iter().all(|value| value.is_finite())
    {
        return false;
    }
    let world_delta = [
        explosion_position[0] - thing_position[0],
        explosion_position[1] - thing_position[1],
        explosion_position[2] - thing_position[2],
    ];
    let Some(local_center) =
        re_scene::thing_inverse_transform_vector_for_orientation(orientation_degrees, world_delta)
    else {
        return false;
    };
    let min = glam::Vec3::from_array(local_bounds.min);
    let max = glam::Vec3::from_array(local_bounds.max);
    (0..3).all(|axis| {
        local_center[axis] - damage_radius <= max[axis]
            && local_center[axis] + damage_radius >= min[axis]
    })
}

pub(crate) fn runtime_explosion_query_distance(
    runtime: &GameRuntime,
    explosion: &WindowActiveExplosion,
    thing: &re_game::RuntimeThingState,
    thing_position: [f32; 3],
) -> Option<f32> {
    if thing.collide_type == THING_COLLIDE_BBOX {
        let bounds = runtime.thing_render_bounds.get(&thing.guid).copied()?;
        let orientation = thing
            .orientation_bits
            .map(|bits| bits.map(f32::from_bits))
            .unwrap_or([0.0; 3]);
        return explosion_bbox_overlap(
            explosion.position,
            explosion.damage_radius,
            thing_position,
            orientation,
            bounds,
        )
        .then_some(0.0);
    }
    explosion_query_distance(
        explosion.position,
        explosion.damage_radius,
        thing_position,
        thing.collide_type,
        f32::from_bits(thing.collide_radius_bits),
        f32::from_bits(thing.collide_height_bits),
    )
}

pub(crate) fn explosion_damage_value(explosion: &WindowActiveExplosion, distance: f32) -> f32 {
    explosion.min_damage
        + ((explosion.damage_radius - distance) / explosion.damage_radius)
            * (explosion.max_damage - explosion.min_damage)
}

pub(crate) fn explosion_type_filtered(flags: u32, game_type: u32) -> bool {
    match game_type {
        THING_TYPE_PLAYER => flags & EXPLOSION_FLAG_SKIP_PLAYERS != 0,
        THING_TYPE_ACTOR => flags & EXPLOSION_FLAG_SKIP_ACTORS != 0,
        THING_TYPE_CONTAINER => flags & EXPLOSION_FLAG_SKIP_CONTAINERS != 0,
        THING_TYPE_PROJECTILE => flags & EXPLOSION_FLAG_SKIP_PROJECTILES != 0,
        THING_TYPE_PROP => flags & EXPLOSION_FLAG_SKIP_PROPS != 0,
        _ => false,
    }
}

impl WindowShell {
    pub(crate) fn finish_active_explosion_runtime(&mut self, explosion_guid: i32) {
        if let Some(script_runtime) = &mut self.script_runtime {
            script_runtime.mark_thing_removed(explosion_guid);
        }
        self.apply_particle_control_update(&ScriptRenderUpdate::ParticleThingRemoved {
            thing_guid: explosion_guid,
        });
    }

    pub(crate) fn spawn_active_projectile_explosion(
        &mut self,
        projectile: &WindowActiveProjectile,
        required_flag: u32,
        now: Instant,
    ) -> bool {
        if projectile.source.projectile_flags() & required_flag == 0 {
            return false;
        }
        let Some(explosion_template) = projectile.source.projectile_explosion_template() else {
            return false;
        };
        let report = self.script_runtime.as_mut().map(|runtime| {
            runtime.spawn_projectile_explosion(
                projectile.projectile_guid,
                explosion_template,
                projectile.position,
            )
        });
        if let Some(report) = report {
            self.apply_script_render_updates(&report.render_updates);
            if let Some(explosion_guid) = report.projectile_guid {
                self.start_active_explosion(
                    explosion_guid,
                    projectile.source.attacker_guid(),
                    explosion_template,
                    projectile.position,
                    now,
                );
                return true;
            }
        }
        false
    }

    pub(crate) fn start_active_explosion(
        &mut self,
        explosion_guid: i32,
        source_guid: i32,
        template_name: &str,
        position: [f32; 3],
        started_at: Instant,
    ) {
        let Some(explosion) = self.load_active_explosion(
            explosion_guid,
            source_guid,
            template_name,
            position,
            started_at,
        ) else {
            return;
        };
        // Whoever set it off is known better than by the thing that made it.
        self.combat
            .active_explosions
            .retain(|active| active.explosion_guid != explosion_guid);
        self.combat.active_explosions.push(explosion);
    }

    pub(crate) fn load_active_explosion(
        &mut self,
        explosion_guid: i32,
        source_guid: i32,
        template_name: &str,
        position: [f32; 3],
        started_at: Instant,
    ) -> Option<WindowActiveExplosion> {
        let template_files = self
            .render_build_cache
            .template_files(&self.provider)
            .ok()?;
        let template = re_formats::find_not_template(&template_files, template_name)?;
        let modifiers =
            re_formats::flatten_not_template_modifiers(&template_files, template).ok()?;
        let definition_name = modifiers
            .iter()
            .find(|modifier| modifier.modifier_type == 0x81 && !modifier.payload_string.is_empty())?
            .payload_string
            .clone();
        let flags = modifiers
            .iter()
            .find(|modifier| modifier.modifier_type == 0x82)
            .map(re_formats::not_modifier_payload_u32)
            .unwrap_or(0);
        let mark_material = modifiers
            .iter()
            .find(|modifier| modifier.modifier_type == 0xf4 && !modifier.payload_string.is_empty())
            .map(|modifier| modifier.payload_string.clone());
        let path = explosion_definition_asset_path(&definition_name);
        let blob = self
            .provider
            .open(&path, re_assets::AssetClass::Explosion)
            .ok()?;
        let definition = re_formats::parse_nex(&blob.resolved_path, &blob.bytes).ok()?;
        Some(WindowActiveExplosion {
            explosion_guid,
            source_guid,
            position,
            flags,
            started_at,
            events: definition.events,
            mark_material,
            next_event_index: 0,
            min_damage: 0.0,
            max_damage: 0.0,
            damage_type: 0,
            damage_radius: 100.0,
            damage_pulse_ms: 0,
            next_damage_at: None,
        })
    }

    pub(crate) fn advance_active_explosions(&mut self, now: Instant) {
        let explosions = std::mem::take(&mut self.combat.active_explosions);
        let mut active = Vec::with_capacity(explosions.len());
        for mut explosion in explosions {
            // Explosion update checks the periodic damage deadline before it
            // advances the NEX command stream. A SETDAMAGE command that enables a
            // pulse therefore cannot trigger that pulse until a later update.
            if explosion
                .next_damage_at
                .is_some_and(|next_damage_at| now > next_damage_at)
            {
                self.apply_active_explosion_damage(&explosion, now);
                if explosion.damage_pulse_ms != 0 {
                    explosion.next_damage_at = explosion
                        .next_damage_at
                        .and_then(|deadline| shift_instant_ms(deadline, explosion.damage_pulse_ms));
                } else {
                    explosion.next_damage_at = None;
                }
            }

            let elapsed_ms = now
                .saturating_duration_since(explosion.started_at)
                .as_millis()
                .min(u32::MAX as u128) as u32;
            while let Some(event) = explosion.events.get(explosion.next_event_index).cloned() {
                if event.time_ms > elapsed_ms {
                    break;
                }
                explosion.next_event_index += 1;
                match re_formats::explosion_command_type_for_name(&event.command) {
                    re_formats::ExplosionCommandType::Create => {
                        self.execute_active_explosion_create(&explosion, &event, now);
                    }
                    re_formats::ExplosionCommandType::SetDamage => {
                        apply_explosion_set_damage(&mut explosion, &event, now);
                    }
                    re_formats::ExplosionCommandType::ApplyDamage => {
                        self.apply_active_explosion_damage(&explosion, now);
                    }
                    re_formats::ExplosionCommandType::ModelAlpha
                    | re_formats::ExplosionCommandType::ModelScale => {
                        self.change_explosion_model(explosion.explosion_guid, &event, now);
                    }
                    re_formats::ExplosionCommandType::Wallmark => {
                        self.leave_explosion_mark(&explosion, &event, now);
                    }
                    _ => self.change_explosion_light(explosion.explosion_guid, &event, now),
                }
            }

            if explosion.next_event_index >= explosion.events.len() {
                // The explosion Thing is removed as soon as the NEX command cursor
                // reaches the end. A periodic damage pulse does not keep an
                // otherwise-finished explosion alive.
                self.finish_active_explosion_runtime(explosion.explosion_guid);
                continue;
            }
            active.push(explosion);
        }
        active.extend(std::mem::take(&mut self.combat.active_explosions));
        self.combat.active_explosions = active;
    }

    /// Lets a step of an explosion's script fade or grow the model of the explosion.
    pub(crate) fn change_explosion_model(
        &mut self,
        thing_guid: i32,
        event: &re_formats::ExplosionEvent,
        now: Instant,
    ) {
        let Some(command) = explosion_model_command(thing_guid, event) else {
            return;
        };
        let Some(runtime) = &mut self.script_runtime else {
            return;
        };
        runtime.world_state.apply_command(&command);
        let Some(thing) = runtime.world_state.thing(thing_guid) else {
            return;
        };
        match command {
            re_game::RuntimeWorldCommand::ThingSetAlpha { .. } => {
                if let Some(alpha) = thing.alpha {
                    self.start_runtime_model_alpha_ramp(thing_guid, alpha, now);
                }
            }
            _ => {
                if let Some(scale) = thing.scale {
                    self.start_runtime_model_scale_ramp(thing_guid, scale, now);
                }
            }
        }
    }

    pub(crate) fn execute_active_explosion_create(
        &mut self,
        explosion: &WindowActiveExplosion,
        event: &re_formats::ExplosionEvent,
        now: Instant,
    ) {
        let Ok(runtime_event) = re_formats::build_explosion_runtime_event(event) else {
            return;
        };
        if runtime_event.template_name.trim().is_empty() || runtime_event.repeat_count == 0 {
            return;
        }
        let orientation = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.thing(explosion.explosion_guid))
            .and_then(|thing| thing.orientation_bits)
            .map(|bits| bits.map(f32::from_bits))
            .unwrap_or([0.0; 3]);

        for _ in 0..runtime_event.repeat_count {
            if runtime_event.chance != 1.0 {
                let Some(runtime) = &mut self.script_runtime else {
                    return;
                };
                if runtime.next_game_random_unit() > runtime_event.chance {
                    continue;
                }
            }

            let mut local_direction = runtime_event.offset.map(|token| token.value);
            for (component, token) in local_direction.iter_mut().zip(runtime_event.offset) {
                if token.random {
                    let Some(runtime) = &mut self.script_runtime else {
                        return;
                    };
                    *component *= 1.0 - 2.0 * runtime.next_game_random_unit();
                }
            }
            let local_direction = glam::Vec3::from_array(local_direction).normalize_or_zero();
            let transformed_direction = re_scene::thing_transform_vector_for_orientation(
                orientation,
                local_direction.to_array(),
            )
            .unwrap_or([0.0; 3]);

            let mut distance = runtime_event.distance.value;
            if runtime_event.distance.random {
                let Some(runtime) = &mut self.script_runtime else {
                    return;
                };
                distance *= runtime.next_game_random_unit();
            }
            let position = (glam::Vec3::from_array(explosion.position)
                + glam::Vec3::from_array(transformed_direction) * distance)
                .to_array();

            let report = self.script_runtime.as_mut().map(|runtime| {
                runtime.spawn_unowned_nex_thing(
                    explosion.explosion_guid,
                    &runtime_event.template_name,
                    position,
                    orientation,
                )
            });
            let Some(report) = report else {
                return;
            };
            self.apply_script_render_updates(&report.render_updates);
            let Some(thing_guid) = report.projectile_guid else {
                continue;
            };

            let thing_type = self
                .render_build_cache
                .thing_template_metadata(&self.provider, &runtime_event.template_name)
                .ok()
                .flatten()
                .and_then(|metadata| metadata.thing_type);
            if thing_type == Some(THING_TYPE_EXPLOSION) {
                self.start_active_explosion(
                    thing_guid,
                    0,
                    &runtime_event.template_name,
                    position,
                    now,
                );
            }
            let timer_ms = event
                .arguments
                .get(2)
                .map(|value| parse_nex_atoi(value).wrapping_abs() as u32)
                .unwrap_or(runtime_event.timer_ms);
            if timer_ms != 0 {
                self.combat.active_nex_things.push(WindowActiveNexThing {
                    thing_guid,
                    expires_at: now + Duration::from_millis(u64::from(timer_ms)),
                });
            }
            self.console.runtime.print(format!(
                "combat_explosion_create explosion={} thing={} template={} position=({:.1},{:.1},{:.1}) timer_ms={}",
                explosion.explosion_guid,
                thing_guid,
                runtime_event.template_name,
                position[0],
                position[1],
                position[2],
                timer_ms,
            ));
        }
    }

    pub(crate) fn advance_active_nex_things(&mut self, now: Instant) {
        let things = std::mem::take(&mut self.combat.active_nex_things);
        let mut active = Vec::with_capacity(things.len());
        for thing in things {
            let already_removed = self
                .script_runtime
                .as_ref()
                .and_then(|runtime| runtime.world_state.thing(thing.thing_guid))
                .is_some_and(|state| state.removed || state.flags & THING_FLAG_REMOVE != 0);
            if already_removed {
                continue;
            }
            if now < thing.expires_at {
                active.push(thing);
                continue;
            }
            self.finish_active_explosion_runtime(thing.thing_guid);
            self.combat
                .active_explosions
                .retain(|explosion| explosion.explosion_guid != thing.thing_guid);
        }
        self.combat.active_nex_things = active;
    }

    pub(crate) fn apply_active_explosion_damage(
        &mut self,
        explosion: &WindowActiveExplosion,
        now: Instant,
    ) {
        if !explosion.damage_radius.is_finite() || explosion.damage_radius <= 0.0 {
            return;
        }

        let resolved_source_guid = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.thing(explosion.source_guid))
            .filter(|thing| !thing.removed && thing.flags & THING_FLAG_REMOVE == 0)
            .map(|thing| thing.guid)
            .unwrap_or(0);

        let actor_candidates = self
            .script_runtime
            .as_ref()
            .map(|runtime| {
                runtime
                    .world_state
                    .things
                    .values()
                    .filter(|thing| {
                        matches!(
                            runtime.thing_game_types.get(&thing.guid).copied(),
                            Some(THING_TYPE_ACTOR | THING_TYPE_PLAYER)
                        ) && runtime.world_state.actor(thing.guid).is_some()
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        for thing in actor_candidates {
            let game_type = self
                .script_runtime
                .as_ref()
                .and_then(|runtime| runtime.thing_game_types.get(&thing.guid).copied());
            if thing.flags & THING_FLAG_REMOVE != 0
                || (explosion.flags & EXPLOSION_FLAG_SKIP_SOURCE != 0
                    && thing.guid == explosion.source_guid)
                || game_type
                    .is_some_and(|game_type| explosion_type_filtered(explosion.flags, game_type))
            {
                continue;
            }

            let Some((position, distance, allied)) =
                self.script_runtime.as_ref().and_then(|runtime| {
                    let position = runtime_thing_position_for_explosion(runtime, &thing)?;
                    let distance =
                        runtime_explosion_query_distance(runtime, explosion, &thing, position)?;
                    let allied = if explosion.flags & EXPLOSION_FLAG_SKIP_ALLIES != 0 {
                        let source_thing = runtime.world_state.thing(resolved_source_guid);
                        if source_thing.is_some()
                            && matches!(
                                runtime.thing_game_types.get(&resolved_source_guid).copied(),
                                Some(THING_TYPE_ACTOR | THING_TYPE_PLAYER)
                            )
                        {
                            let source_team = runtime.actor_team(resolved_source_guid);
                            let target_team = runtime.actor_team(thing.guid);
                            let target_team_override = runtime
                                .actor_additive_effect_type_value(
                                    thing.guid,
                                    EFFECT_TYPE_TEAMFRIENDLY,
                                    0,
                                )
                                .and_then(|value| {
                                    if !value.is_finite() {
                                        return None;
                                    }
                                    let team = value as i32;
                                    (value == team as f32).then_some(team)
                                });
                            actor_teams_allied(source_team, target_team, target_team_override)
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    Some((position, distance, allied))
                })
            else {
                continue;
            };
            if allied
                || !self
                    .active_explosion_line_of_sight_clear(explosion, thing.guid, position, distance)
            {
                continue;
            }

            let damage = explosion_damage_value(explosion, distance);
            let report = {
                let Some(runtime) = &mut self.script_runtime else {
                    continue;
                };
                let Some(target) = runtime.actor_target_for_guid(thing.guid, explosion.position)
                else {
                    continue;
                };
                runtime.damage_actor(
                    target,
                    damage,
                    explosion.damage_type,
                    resolved_source_guid,
                    None,
                )
            };
            if let Some(runtime) = &mut self.script_runtime {
                runtime.tell_what_hurt(report.target.actor_guid, HurtBy::Blast);
            }
            if self
                .script_runtime
                .as_ref()
                .is_some_and(|runtime| runtime.current_player_guid() == report.target.actor_guid)
                && let Some(player) = &mut self.player
            {
                player.health = report.new_health.clamp(0.0, player.max_health);
            }
            self.apply_script_render_updates(&report.render_updates);
            if report.new_world_commands != 0
                && let Some(runtime) = &self.script_runtime
            {
                self.sequence_exit_state.apply_script_runtime(runtime);
            }
            self.console_print_script_sequence_events(&report.sequence_events);
            self.apply_script_sequence_events(&report.sequence_events);
            self.console.runtime.print(format!(
                "combat_explosion_actor source={} explosion={} target={} damage={:.1} damage_type={} health={:.1}->{:.1} killed={}",
                explosion.source_guid,
                explosion.explosion_guid,
                report.target.actor_guid,
                report.damage,
                explosion.damage_type,
                report.old_health,
                report.new_health,
                report.killed,
            ));
        }

        if !explosion_type_filtered(explosion.flags, THING_TYPE_CONTAINER) {
            let container_candidates = self
                .script_runtime
                .as_ref()
                .map(|runtime| {
                    runtime
                        .world_state
                        .things
                        .values()
                        .filter(|thing| {
                            runtime.thing_game_types.get(&thing.guid).copied()
                                == Some(THING_TYPE_CONTAINER)
                        })
                        .cloned()
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            for thing in container_candidates {
                if thing.flags & THING_FLAG_REMOVE != 0
                    || (explosion.flags & EXPLOSION_FLAG_SKIP_SOURCE != 0
                        && thing.guid == explosion.source_guid)
                {
                    continue;
                }
                let Some((position, distance)) = self.script_runtime.as_ref().and_then(|runtime| {
                    let position = runtime_thing_position_for_explosion(runtime, &thing)?;
                    let distance =
                        runtime_explosion_query_distance(runtime, explosion, &thing, position)?;
                    Some((position, distance))
                }) else {
                    continue;
                };
                if !self
                    .active_explosion_line_of_sight_clear(explosion, thing.guid, position, distance)
                {
                    continue;
                }
                let damage = explosion_damage_value(explosion, distance);
                let (new_health, effects) = self
                    .script_runtime
                    .as_mut()
                    .map(|runtime| runtime.damage_container(thing.guid, damage))
                    .unwrap_or_default();
                self.apply_window_script_effects("combat_container_open", effects);
                self.console.runtime.print(format!(
                    "combat_explosion_container source={} explosion={} target={} damage={:.1} health={}",
                    explosion.source_guid,
                    explosion.explosion_guid,
                    thing.guid,
                    damage,
                    new_health
                        .map(|health| format!("{health:.1}"))
                        .unwrap_or_else(|| "none".to_owned()),
                ));
            }
        }

        if !explosion_type_filtered(explosion.flags, THING_TYPE_PROP) {
            let prop_candidates = self
                .script_runtime
                .as_ref()
                .map(|runtime| {
                    runtime
                        .thing_game_types
                        .iter()
                        .filter(|(_, game_type)| **game_type == THING_TYPE_PROP)
                        .filter_map(|(&guid, _)| runtime.world_state.thing(guid).cloned())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            for thing in prop_candidates {
                if thing.removed
                    || thing.flags & THING_FLAG_REMOVE != 0
                    || (explosion.flags & EXPLOSION_FLAG_SKIP_SOURCE != 0
                        && thing.guid == explosion.source_guid)
                {
                    continue;
                }
                let Some((position, distance)) = self.script_runtime.as_ref().and_then(|runtime| {
                    let position = runtime_thing_position_for_explosion(runtime, &thing)?;
                    let distance =
                        runtime_explosion_query_distance(runtime, explosion, &thing, position)?;
                    Some((position, distance))
                }) else {
                    continue;
                };
                if !self
                    .active_explosion_line_of_sight_clear(explosion, thing.guid, position, distance)
                {
                    continue;
                }
                let damage = explosion_damage_value(explosion, distance);
                let Some(runtime) = &mut self.script_runtime else {
                    continue;
                };
                let (filtered_damage, invocations, effects) = runtime.invoke_prop_damage_filter(
                    thing.guid,
                    resolved_source_guid,
                    damage,
                    explosion.damage_type,
                );
                self.apply_window_script_effects("combat_explosion_prop", effects);
                self.console.runtime.print(format!(
                    "combat_explosion_prop source={} explosion={} target={} damage={:.1} filtered={:.1} damage_type={} invocations={}",
                    resolved_source_guid,
                    explosion.explosion_guid,
                    thing.guid,
                    damage,
                    filtered_damage,
                    explosion.damage_type,
                    invocations,
                ));
            }
        }

        if explosion_type_filtered(explosion.flags, THING_TYPE_PROJECTILE) {
            return;
        }

        let projectiles = std::mem::take(&mut self.combat.active_projectiles);
        let mut active = Vec::with_capacity(projectiles.len());
        for projectile in projectiles {
            if explosion.flags & EXPLOSION_FLAG_SKIP_SOURCE != 0
                && projectile.projectile_guid == explosion.source_guid
            {
                active.push(projectile);
                continue;
            }
            let distance = self
                .script_runtime
                .as_ref()
                .and_then(|runtime| runtime.world_state.thing(projectile.projectile_guid))
                .and_then(|thing| {
                    self.script_runtime.as_ref().and_then(|runtime| {
                        runtime_explosion_query_distance(
                            runtime,
                            explosion,
                            thing,
                            projectile.position,
                        )
                    })
                })
                .or_else(|| {
                    let distance = glam::Vec3::from_array(projectile.position)
                        .distance(glam::Vec3::from_array(explosion.position));
                    (distance <= explosion.damage_radius).then_some(distance)
                });
            let Some(distance) = distance else {
                active.push(projectile);
                continue;
            };
            if !self.active_explosion_line_of_sight_clear(
                explosion,
                projectile.projectile_guid,
                projectile.position,
                distance,
            ) {
                active.push(projectile);
                continue;
            }
            if projectile.source.projectile_flags() & PROJECTILE_FLAG_EXPLODE_ON_DAMAGE == 0
                || projectile.source.projectile_explosion_template().is_none()
            {
                active.push(projectile);
                continue;
            }

            let projectile_guid = projectile.projectile_guid;
            let spawned = self.spawn_active_projectile_explosion(
                &projectile,
                PROJECTILE_FLAG_EXPLODE_ON_DAMAGE,
                now,
            );
            self.finish_active_projectile_runtime(projectile_guid);
            self.console.runtime.print(format!(
                "combat_projectile_explode_damage source_explosion={} projectile_guid={} spawned={}",
                explosion.explosion_guid, projectile_guid, spawned,
            ));
        }
        self.combat.active_projectiles = active;
    }

    pub(crate) fn active_explosion_line_of_sight_clear(
        &self,
        explosion: &WindowActiveExplosion,
        target_guid: i32,
        target_position: [f32; 3],
        query_distance: f32,
    ) -> bool {
        if self.active_explosion_ray_clear(
            target_guid,
            explosion.position,
            target_position,
            query_distance,
        ) {
            return true;
        }
        let top_offset = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.thing(explosion.explosion_guid))
            .map(|thing| {
                if thing.collide_type == THING_COLLIDE_CYL {
                    f32::from_bits(thing.collide_height_bits)
                } else {
                    f32::from_bits(thing.collide_radius_bits)
                }
            })
            .filter(|value| value.is_finite())
            .unwrap_or(0.0);
        let top = [
            explosion.position[0],
            explosion.position[1],
            explosion.position[2] + top_offset,
        ];
        let distance =
            glam::Vec3::from_array(target_position).distance(glam::Vec3::from_array(top));
        self.active_explosion_ray_clear(target_guid, top, target_position, distance)
    }

    pub(crate) fn active_explosion_ray_clear(
        &self,
        target_guid: i32,
        from: [f32; 3],
        to: [f32; 3],
        max_distance: f32,
    ) -> bool {
        if !max_distance.is_finite() || max_distance <= 0.0 {
            return true;
        }
        let delta = glam::Vec3::from_array(to) - glam::Vec3::from_array(from);
        let Some(direction) = delta.try_normalize() else {
            return true;
        };
        let ray = ScreenRay {
            origin: glam::Vec3::from_array(from),
            direction,
            max_distance,
        };

        let target_hit = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.ray_distance_to_runtime_thing(ray, target_guid, to));
        let blocker_hit = self.script_runtime.as_ref().and_then(|runtime| {
            runtime
                .world_state
                .things
                .values()
                .filter(|thing| {
                    thing.guid != target_guid
                        && !thing.removed
                        && thing.flags & THING_FLAG_REMOVE == 0
                        && thing.flags & THING_FLAG_BLOCKS_EXPLOSION_LOS != 0
                })
                .filter_map(|thing| {
                    let position = runtime.thing_position(thing.guid)?;
                    runtime.ray_distance_to_runtime_thing(ray, thing.guid, position)
                })
                .min_by(|left, right| left.total_cmp(right))
        });
        let world_hit = self
            .player
            .as_ref()
            .and_then(|player| {
                player
                    .collision
                    .raycast_solid(from, direction.to_array(), max_distance)
            })
            .map(|hit| hit.distance);
        let blocking_hit = match (blocker_hit, world_hit) {
            (Some(left), Some(right)) => Some(left.min(right)),
            (Some(distance), None) | (None, Some(distance)) => Some(distance),
            (None, None) => None,
        };

        match target_hit {
            Some(target_distance) => {
                blocking_hit.is_none_or(|distance| target_distance <= distance)
            }
            None => blocking_hit.is_none(),
        }
    }
}
