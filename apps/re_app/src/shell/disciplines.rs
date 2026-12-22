use crate::*;

impl WindowShell {
    pub(crate) fn start_actor_discipline_cast(
        &mut self,
        source_session_index: usize,
        source_item_guid: i32,
        actor_guid: i32,
        target_guid: i32,
        target_position_bits: Option<[u32; 3]>,
        discipline_name: Option<u32>,
        level: i32,
        flags: u32,
        motion_mode: i32,
        max_distance_bits: u32,
        resource_stat: i32,
        resource_cost_bits: u32,
        resource_sufficient: Option<bool>,
        recast_time_ms: i32,
    ) -> bool {
        let now = re_core::clock::now();
        let max_distance = f32::from_bits(max_distance_bits);
        if let Err(reason) = self.discipline_cast_scheduler_gate_with_source(
            actor_guid,
            target_guid,
            target_position_bits,
            discipline_name,
            source_item_guid,
            flags,
            max_distance,
            resource_sufficient,
            now,
        ) {
            let current_player_guid = self
                .script_runtime
                .as_ref()
                .map(GameRuntime::current_player_guid)
                .unwrap_or(0);
            if reason == "insufficient_resource"
                && actor_guid == current_player_guid
                && self.script_runtime.as_ref().is_some_and(|runtime| {
                    matches!(
                        runtime.actor_archetype_value(actor_guid),
                        ACTOR_KIND_VAMPIRE | ACTOR_KIND_GHOUL
                    )
                })
            {
                self.actor_remarks(actor_guid, "vox_notenoughblood");
            }
            if reason == "target_out_of_range"
                && !self.stationary_discipline_cast
                && actor_guid == current_player_guid
                && target_guid != 0
                && flags & DISCIPLINE_TARGET_AREA == 0
                && self
                    .script_runtime
                    .as_ref()
                    .and_then(|runtime| runtime.world_state.thing(target_guid))
                    .is_some_and(|thing| thing.flags & THING_FLAG_REMOVE == 0)
                && let Some(target_position) = self
                    .script_runtime
                    .as_ref()
                    .and_then(|runtime| runtime.thing_position(target_guid))
            {
                self.stop_player_action();
                self.game_control.move_target = Some(target_position);
                self.game_control.pending_interactable = None;
                self.game_control.pending_teleporter = None;
                self.game_control.pending_pickup_item = None;
                self.game_control.pending_drop_item = None;
                self.game_control.pending_attack_target = None;
                self.game_control.pending_discipline_approach =
                    Some(WindowPendingDisciplineApproach {
                        source_session_index,
                        source_item_guid,
                        actor_guid,
                        target_guid,
                        discipline_name,
                        level,
                        flags,
                        motion_mode,
                        max_distance_bits,
                        resource_stat,
                        resource_cost_bits,
                        resource_sufficient,
                        recast_time_ms,
                    });
                self.console.runtime.print(format!(
                    "discipline_approach_start actor={} target={} max_distance={:.1}",
                    actor_guid, target_guid, max_distance,
                ));
                return true;
            }
            self.console.runtime.print(format!(
                "discipline_cast_rejected actor={} target={} position={:?} level={} flags=0x{:x} max_distance={:.1} resource_stat={} resource_cost={:.2} resource_ok={:?} reason={}",
                actor_guid, target_guid, target_position_bits.map(|bits| frame_position_from_bits(&bits)), level, flags, max_distance, resource_stat, f32::from_bits(resource_cost_bits), resource_sufficient, reason
            ));
            return false;
        }
        self.face_discipline_target(actor_guid, target_guid, target_position_bits, flags);
        let cancast_result = {
            let Some(script_runtime) = self.script_runtime.as_mut() else {
                self.console.runtime.print(format!(
                    "discipline_cast_rejected actor={} target={} level={} reason=missing_runtime",
                    actor_guid, target_guid, level
                ));
                return false;
            };
            script_runtime.invoke_discipline_cancast(
                source_session_index,
                actor_guid,
                target_guid,
                target_position_bits,
                discipline_name,
                level,
                source_item_guid,
            )
        };
        match cancast_result {
            Ok((allowed, invocation, effects)) => {
                let emitted_commands = effects.new_world_commands;
                self.apply_window_script_effects("discipline_cancast", effects);
                if !allowed {
                    if let Some(runtime) = self.script_runtime.as_mut() {
                        runtime.release_discipline_script_instance(
                            source_session_index,
                            actor_guid,
                            discipline_name,
                            source_item_guid,
                        );
                    }
                    self.console.runtime.print(format!(
                        "discipline_cast_rejected actor={} target={} level={} reason=cancast_false vm_exit={:?} emitted_commands={}",
                        actor_guid,
                        target_guid,
                        level,
                        invocation.as_ref().map(|invocation| invocation.exit),
                        emitted_commands
                    ));
                    return false;
                }
            }
            Err(reason) => {
                if let Some(runtime) = self.script_runtime.as_mut() {
                    runtime.release_discipline_script_instance(
                        source_session_index,
                        actor_guid,
                        discipline_name,
                        source_item_guid,
                    );
                }
                self.console.runtime.print(format!(
                    "discipline_cast_rejected actor={} target={} level={} reason={}",
                    actor_guid, target_guid, level, reason
                ));
                return false;
            }
        }
        let motion_resolution = self.resolve_actor_motion_mode(actor_guid, motion_mode);
        let Some(animation) = self.load_actor_motion_animation(actor_guid, &motion_resolution)
        else {
            // With no clip to wait for the discipline works at once.
            self.console.runtime.print(format!(
                "discipline_cast_start actor={} target={} level={} flags=0x{:x} motion={} animation=missing recast_ms={}",
                actor_guid, target_guid, level, flags, motion_mode, recast_time_ms
            ));
            self.active_discipline_casts.insert(
                actor_guid,
                WindowActiveDisciplineCast {
                    expires_at: now,
                    motion_mode,
                    source_session_index,
                    source_item_guid,
                    target_guid,
                    target_position_bits,
                    discipline_name,
                    level,
                    flags,
                    max_distance_bits,
                },
            );
            if recast_time_ms > 0 {
                self.discipline_cooldowns.insert(
                    (actor_guid, discipline_name),
                    now + Duration::from_millis(recast_time_ms as u64),
                );
            } else {
                self.discipline_cooldowns
                    .remove(&(actor_guid, discipline_name));
            }
            return true;
        };
        let duration = clip_play_duration(&animation, COMBAT_MOTION_SPEED).unwrap_or_default();
        let duration_ms = duration.as_secs_f32() * 1000.0;
        let Some(thing_guid) = self.render_motion_thing_guid_for_actor(actor_guid) else {
            return false;
        };
        self.replace_shown_action(actor_guid);
        self.forget_player_walk(actor_guid);
        let motion_clip_started = self.apply_render_thing_motion_animation(
            thing_guid,
            animation,
            COMBAT_MOTION_SPEED,
            true,
        );
        let motion_started = self.script_runtime.as_mut().is_some_and(|script_runtime| {
            script_runtime.play_actor_motion_set_mode(
                actor_guid,
                motion_mode,
                true,
                COMBAT_MOTION_SPEED,
            )
        });
        if motion_clip_started {
            if !duration.is_zero() {
                self.active_discipline_casts.insert(
                    actor_guid,
                    WindowActiveDisciplineCast {
                        expires_at: now + duration,
                        motion_mode,
                        source_session_index,
                        source_item_guid,
                        target_guid,
                        target_position_bits,
                        discipline_name,
                        level,
                        flags,
                        max_distance_bits,
                    },
                );
            }
            if recast_time_ms > 0 {
                self.discipline_cooldowns.insert(
                    (actor_guid, discipline_name),
                    now + Duration::from_millis(recast_time_ms as u64),
                );
            } else {
                self.discipline_cooldowns
                    .remove(&(actor_guid, discipline_name));
            }
        }
        self.console.runtime.print(format!(
            "discipline_cast_start actor={} target={} discipline={} level={} flags=0x{:x} motion={} motion_name={} motion_set={} motion_entry={} motion_anim={} duration_ms={:.1} max_distance={:.1} recast_ms={} clip_started={} motion_started={}",
            actor_guid,
            target_guid,
            discipline_name
                .and_then(|handle| self.script_runtime.as_ref().and_then(|runtime| runtime.resolve_optional_string_handle(Some(handle))))
                .unwrap_or_else(|| "none".to_owned()),
            level,
            flags,
            motion_mode,
            motion_resolution.mode_name,
            motion_resolution.motion_set_name,
            motion_resolution.entry_mode,
            motion_resolution.animation_name,
            duration_ms,
            max_distance,
            recast_time_ms,
            motion_clip_started,
            motion_started
        ));
        if !motion_clip_started && let Some(runtime) = self.script_runtime.as_mut() {
            runtime.release_discipline_script_instance(
                source_session_index,
                actor_guid,
                discipline_name,
                source_item_guid,
            );
        }
        motion_clip_started
    }

    /// Turns a caster to whom or what place its discipline is meant for.
    fn face_discipline_target(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
        target_position_bits: Option<[u32; 3]>,
        flags: u32,
    ) {
        const AT_THING: u32 = 0xdc;
        if target_guid == actor_guid || flags & (DISCIPLINE_TARGET_AREA | AT_THING) == 0 {
            return;
        }
        let place = if target_guid != 0 {
            self.script_runtime
                .as_ref()
                .and_then(|runtime| runtime.thing_position(target_guid))
        } else {
            target_position_bits.map(|bits| bits.map(f32::from_bits))
        };
        if let Some(place) = place {
            self.face_actor_towards_position(actor_guid, place);
        }
    }

    pub(crate) fn discipline_cast_scheduler_gate(
        &self,
        actor_guid: i32,
        target_guid: i32,
        target_position_bits: Option<[u32; 3]>,
        discipline_name: Option<u32>,
        flags: u32,
        max_distance: f32,
        resource_sufficient: Option<bool>,
        now: Instant,
    ) -> Result<(), &'static str> {
        self.discipline_cast_scheduler_gate_with_source(
            actor_guid,
            target_guid,
            target_position_bits,
            discipline_name,
            0,
            flags,
            max_distance,
            resource_sufficient,
            now,
        )
    }

    pub(crate) fn discipline_cast_scheduler_gate_with_source(
        &self,
        actor_guid: i32,
        target_guid: i32,
        target_position_bits: Option<[u32; 3]>,
        discipline_name: Option<u32>,
        source_item_guid: i32,
        flags: u32,
        max_distance: f32,
        resource_sufficient: Option<bool>,
        now: Instant,
    ) -> Result<(), &'static str> {
        let Some(script_runtime) = self.script_runtime.as_ref() else {
            return Err("missing_runtime");
        };
        let Some(actor) = script_runtime.world_state.actor(actor_guid) else {
            return Err("missing_actor");
        };
        let health = f32::from_bits(actor.health_bits);
        if !health.is_finite() || health <= 0.0 || actor.flags & THING_AF_DEAD != 0 {
            return Err("actor_dead");
        }
        if actor.flags & THING_AF_NODISC != 0 {
            return Err("actor_no_disciplines");
        }
        if actor.flags & THING_AF_NOSHAPEDISC != 0 && flags & DISCIPLINE_FLAG_CHANGES_SHAPE != 0 {
            return Err("actor_no_shape_disciplines");
        }
        if actor.shape_shift.is_some() {
            return Err("actor_shape_shifted");
        }
        if actor.flags2 & THING_AF2_ISBEHEADED != 0 {
            return Err("actor_beheaded");
        }
        if actor.flags2 & COMBAT_ACTOR_ACTION_LOCKED_FLAG2 != 0 {
            return Err("actor_action_locked");
        }
        if self
            .combat
            .action_recovery_until
            .get(&actor_guid)
            .is_some_and(|expires_at| now < *expires_at)
        {
            return Err("actor_action_recovery");
        }
        if self.active_discipline_casts.contains_key(&actor_guid)
            || self.combat.pending_attacks.contains_key(&actor_guid)
        {
            return Err("actor_busy");
        }
        let stat_requirements_satisfied = if source_item_guid != 0 {
            script_runtime.item_use_effect_stat_requirements_satisfied(actor_guid, source_item_guid)
        } else {
            script_runtime.discipline_stat_requirements_satisfied(actor_guid, discipline_name)
        };
        if stat_requirements_satisfied == Some(false) {
            return Err("discipline_stat_requirements");
        }
        if self
            .discipline_cooldowns
            .get(&(actor_guid, discipline_name))
            .is_some_and(|expires_at| now < *expires_at)
        {
            return Err("discipline_cooldown");
        }
        if resource_sufficient == Some(false) {
            return Err("insufficient_resource");
        }
        self.discipline_cast_target_gate(
            actor_guid,
            target_guid,
            target_position_bits,
            flags,
            max_distance,
        )
    }

    pub(crate) fn discipline_cast_target_gate(
        &self,
        actor_guid: i32,
        target_guid: i32,
        target_position_bits: Option<[u32; 3]>,
        flags: u32,
        max_distance: f32,
    ) -> Result<(), &'static str> {
        const TARGET_NONE: u32 = 0x01;
        const TARGET_AREA: u32 = 0x02;
        const TARGET_INVENTORY: u32 = 0x04;
        const TARGET_ENEMY: u32 = 0x08;
        const TARGET_FRIENDLY: u32 = 0x10;
        const DISCIPLINE_HOSTILE: u32 = 0x20;
        const TARGET_DEAD: u32 = 0x40;
        const ACTOR_TARGET_MASK: u32 = TARGET_ENEMY | TARGET_FRIENDLY | TARGET_DEAD;

        let Some(script_runtime) = self.script_runtime.as_ref() else {
            return Err("missing_runtime");
        };
        if flags & TARGET_AREA != 0 {
            return if target_position_bits.is_some() || target_guid != 0 {
                Ok(())
            } else {
                Err("missing_area_target")
            };
        }
        if target_guid != 0
            && flags & TARGET_INVENTORY != 0
            && script_runtime
                .world_state
                .thing(target_guid)
                .is_some_and(|thing| {
                    matches!(
                        thing.kind,
                        re_game::RuntimeThingKind::Item
                            | re_game::RuntimeThingKind::Armor
                            | re_game::RuntimeThingKind::Weapon
                    )
                })
        {
            let Some(actor_position) = script_runtime.actor_position(actor_guid) else {
                return Err("missing_actor_position");
            };
            let Some(target_position) = script_runtime.thing_position(target_guid) else {
                return Err("missing_inventory_target_position");
            };
            if !max_distance.is_finite() || max_distance < 0.0 {
                return Err("invalid_max_distance");
            }
            let delta =
                glam::Vec3::from_array(target_position) - glam::Vec3::from_array(actor_position);
            return if delta.length() <= max_distance {
                Ok(())
            } else {
                Err("target_out_of_range")
            };
        }
        if flags & TARGET_INVENTORY != 0 && flags & ACTOR_TARGET_MASK == 0 {
            return Err("missing_inventory_target");
        }
        if flags & ACTOR_TARGET_MASK == 0 {
            return if flags & TARGET_NONE != 0 || target_guid == 0 {
                Ok(())
            } else {
                Err("unsupported_target_flags")
            };
        }
        if target_guid == 0 {
            return Err("missing_target");
        }
        let Some(target) = script_runtime.world_state.actor(target_guid) else {
            return Err("missing_target_actor");
        };
        let Some(actor_position) = script_runtime.actor_position(actor_guid) else {
            return Err("missing_actor_position");
        };
        let Some(target_position) = script_runtime.actor_position(target_guid) else {
            return Err("missing_target_position");
        };
        if !max_distance.is_finite() || max_distance < 0.0 {
            return Err("invalid_max_distance");
        }
        let delta =
            glam::Vec3::from_array(target_position) - glam::Vec3::from_array(actor_position);
        if delta.length() > max_distance {
            return Err("target_out_of_range");
        }
        let target_health = f32::from_bits(target.health_bits);
        let target_dead =
            !target_health.is_finite() || target_health <= 0.0 || target.flags & THING_AF_DEAD != 0;
        if target_dead {
            return if flags & TARGET_DEAD != 0 {
                Ok(())
            } else {
                Err("target_dead")
            };
        }
        let actor_team = script_runtime.actor_team(actor_guid);
        let target_team = script_runtime.actor_team(target_guid);
        let target_team_override = script_runtime
            .actor_additive_effect_type_value(target_guid, EFFECT_TYPE_TEAMFRIENDLY, 0)
            .and_then(|value| {
                let team = value as i32;
                (value == team as f32).then_some(team)
            });
        let allied = actor_guid == target_guid
            || actor_teams_allied(actor_team, target_team, target_team_override);
        if allied {
            if flags & TARGET_FRIENDLY != 0 {
                Ok(())
            } else {
                Err("target_not_enemy")
            }
        } else if flags & TARGET_ENEMY != 0 {
            if flags & DISCIPLINE_HOSTILE != 0
                && target.flags & (THING_AF_TALKTO | THING_AF_NEUTRAL) != 0
            {
                Err("hostile_target_inactive")
            } else {
                Ok(())
            }
        } else {
            Err("target_not_friendly")
        }
    }

    pub(crate) fn complete_actor_discipline_cast(
        &mut self,
        actor_guid: i32,
        cast: WindowActiveDisciplineCast,
    ) -> Result<
        (
            re_game::CodexScriptInvocation,
            ScriptEffects,
            Result<Option<(i32, f32, f32)>, &'static str>,
        ),
        &'static str,
    > {
        self.discipline_cast_target_gate(
            actor_guid,
            cast.target_guid,
            cast.target_position_bits,
            cast.flags,
            f32::from_bits(cast.max_distance_bits),
        )?;
        if cast.source_item_guid != 0
            && !self.script_runtime.as_mut().is_some_and(|runtime| {
                runtime.consume_discipline_carrier(actor_guid, cast.source_item_guid)
            })
        {
            return Err("discipline_carrier_missing");
        }
        let resource_to_consume = {
            let script_runtime = self.script_runtime.as_mut().ok_or("missing_runtime")?;
            let session = script_runtime
                .sessions
                .get_mut(cast.source_session_index)
                .ok_or("missing_source_session")?;
            let host = session.session.script_runtime.host_mut();
            let metadata = if cast.source_item_guid != 0 {
                host.actor_item_use_effect_resource_metadata(actor_guid, cast.source_item_guid)
            } else {
                host.actor_discipline_resource_metadata_for_name(actor_guid, cast.discipline_name)
            };
            let Some((_level, resource_stat, cost_bits, sufficient)) = metadata else {
                return Err("missing_discipline_resource_metadata");
            };
            if sufficient == Some(false) {
                return Err("insufficient_resource");
            }
            (sufficient == Some(true) && f32::from_bits(cost_bits) > 0.0)
                .then_some((resource_stat, cost_bits))
        };
        if cast.flags & DISCIPLINE_FLAG_AI_ALERT != 0 {
            let alert_effects = self
                .script_runtime
                .as_mut()
                .map(|runtime| runtime.apply_discipline_ai_alert_event(actor_guid))
                .unwrap_or_default();
            self.apply_window_script_effects("discipline_ai_alert", alert_effects);
        }
        let (invocation, script_effects) = {
            let script_runtime = self.script_runtime.as_mut().ok_or("missing_runtime")?;
            if cast.source_item_guid == 0 {
                script_runtime.count_discipline_use(actor_guid, cast.discipline_name);
            }
            script_runtime.invoke_discipline_cast(
                cast.source_session_index,
                actor_guid,
                cast.target_guid,
                cast.target_position_bits,
                cast.discipline_name,
                cast.level,
                cast.source_item_guid,
            )?
        };
        let resource_result = if let Some((resource_stat, cost_bits)) = resource_to_consume {
            let script_runtime = self.script_runtime.as_mut().ok_or("missing_runtime")?;
            let session = script_runtime
                .sessions
                .get_mut(cast.source_session_index)
                .ok_or("missing_source_session")?;
            let host = session.session.script_runtime.host_mut();
            let Some((old_bits, new_bits)) =
                host.consume_actor_resource(actor_guid, resource_stat, cost_bits)
            else {
                return Err("resource_consume_failed");
            };
            Ok(Some((
                resource_stat,
                f32::from_bits(old_bits),
                f32::from_bits(new_bits),
            )))
        } else {
            Ok(None)
        };
        Ok((invocation, script_effects, resource_result))
    }
    pub(crate) fn cancel_actor_discipline_cast(&mut self, actor_guid: i32, reason: &str) -> bool {
        let Some(cast) = self.active_discipline_casts.remove(&actor_guid) else {
            return false;
        };
        if let Some(runtime) = self.script_runtime.as_mut() {
            runtime.release_discipline_script_instance(
                cast.source_session_index,
                actor_guid,
                cast.discipline_name,
                cast.source_item_guid,
            );
        }
        self.console.runtime.print(format!(
            "discipline_cast_cancel actor={} motion={} reason={}",
            actor_guid, cast.motion_mode, reason
        ));
        true
    }

    pub(crate) fn advance_actor_discipline_casts(&mut self) {
        if self.active_discipline_casts.is_empty() {
            return;
        }
        let now = re_core::clock::now();
        let expired = self
            .active_discipline_casts
            .iter()
            .filter_map(|(&actor_guid, cast)| {
                (now >= cast.expires_at).then_some((actor_guid, *cast))
            })
            .collect::<Vec<_>>();
        for (actor_guid, cast) in expired {
            self.active_discipline_casts.remove(&actor_guid);
            let completion = self.complete_actor_discipline_cast(actor_guid, cast);
            if let Some(runtime) = self.script_runtime.as_mut() {
                runtime.release_discipline_script_instance(
                    cast.source_session_index,
                    actor_guid,
                    cast.discipline_name,
                    cast.source_item_guid,
                );
            }
            if !self.combat.pending_attacks.contains_key(&actor_guid) {
                self.restore_actor_default_animation(actor_guid, COMBAT_MOTION_SPEED);
            }
            match completion {
                Ok((invocation, script_effects, resource_result)) => {
                    let emitted_commands = script_effects.new_world_commands;
                    self.apply_window_script_effects("discipline_cast", script_effects);
                    if cast.flags & 0x20 != 0 && cast.target_guid != 0 {
                        if cast.flags & 0x20000 == 0 {
                            let party_effects = self
                                .script_runtime
                                .as_mut()
                                .map(|runtime| {
                                    runtime.apply_hostile_discipline_party_target(
                                        actor_guid,
                                        cast.target_guid,
                                    )
                                })
                                .unwrap_or_default();
                            self.apply_window_script_effects(
                                "discipline_hostile_party",
                                party_effects,
                            );
                        }
                        let hostile_effects = self
                            .script_runtime
                            .as_mut()
                            .map(|runtime| {
                                runtime.apply_hostile_discipline_event(cast.target_guid, actor_guid)
                            })
                            .unwrap_or_default();
                        self.apply_window_script_effects("discipline_hostile", hostile_effects);
                    }
                    if resource_result.is_ok() {
                        let cast_num = {
                            let use_count = self
                                .discipline_use_counts
                                .entry((actor_guid, cast.discipline_name))
                                .or_insert(0);
                            *use_count = use_count.saturating_add(1);
                            *use_count
                        };
                        let discipline_name = self.script_runtime.as_ref().and_then(|runtime| {
                            runtime.resolve_optional_string_handle(cast.discipline_name)
                        });
                        if let Some(discipline_name) = discipline_name {
                            let actorcast_effects = self
                                .script_runtime
                                .as_mut()
                                .map(|runtime| {
                                    runtime.dispatch_actor_cast(
                                        actor_guid,
                                        &discipline_name,
                                        cast.level,
                                        cast_num,
                                    )
                                })
                                .unwrap_or_default();
                            self.apply_window_script_effects(
                                "discipline_actorcast",
                                actorcast_effects,
                            );
                        }
                    }
                    match resource_result {
                        Ok(Some((resource_stat, old, new))) => self.console.runtime.print(format!(
                            "discipline_cast_end actor={} motion={} vm_exit={:?} vm_native_calls={} emitted_commands={} resource_stat={} resource_old={:.2} resource_new={:.2}",
                            actor_guid, cast.motion_mode, invocation.exit, invocation.native_calls, emitted_commands, resource_stat, old, new
                        )),
                        Ok(None) => self.console.runtime.print(format!(
                            "discipline_cast_end actor={} motion={} vm_exit={:?} vm_native_calls={} emitted_commands={} resource=unchanged",
                            actor_guid, cast.motion_mode, invocation.exit, invocation.native_calls, emitted_commands
                        )),
                        Err(reason) => self.console.runtime.print(format!(
                            "discipline_cast_end actor={} motion={} vm_exit={:?} vm_native_calls={} emitted_commands={} resource_applied=false reason={}",
                            actor_guid, cast.motion_mode, invocation.exit, invocation.native_calls, emitted_commands, reason
                        )),
                    }
                }
                Err(reason) => self.console.runtime.print(format!(
                    "discipline_cast_end actor={} motion={} completed=false reason={}",
                    actor_guid, cast.motion_mode, reason
                )),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisciplinePointerRoute {
    Area,
    Actor,
    Inventory,
    ActorOrInventory,
    None,
    UnsupportedTarget,
}
