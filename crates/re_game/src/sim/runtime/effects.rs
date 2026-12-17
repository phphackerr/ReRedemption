//! Timed actor effects and visual shell/alpha/scale ramps.

use super::*;

impl GameRuntime {
    pub fn effect_definition(&self, effect_name: &str) -> Option<re_formats::EffectDefinition> {
        self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .effect_definition(effect_name)
        })
    }

    pub fn actor_additive_effect_type_value(
        &self,
        actor_guid: i32,
        effect_type: u32,
        subtype: u32,
    ) -> Option<f32> {
        if subtype == 0
            && let Some(actor) = self.world_state.actor(actor_guid)
        {
            let level = match effect_type {
                EFFECT_TYPE_SENSE => actor.sense_override,
                EFFECT_TYPE_HIDE => actor.hide_override,
                _ => None,
            };
            if let Some(value) = level {
                return Some(f32::from(value));
            }
        }
        self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .actor_additive_effect_type_value(actor_guid, effect_type, subtype)
        })
    }

    pub(crate) fn actor_effect_type_value(
        &self,
        actor_guid: i32,
        effect_type: u32,
        subtype: u32,
    ) -> Option<f32> {
        self.sessions.first().map(|session| {
            session
                .session
                .script_runtime
                .host()
                .actor_effect_type_value(actor_guid, effect_type, subtype)
        })
    }

    pub fn merge_script_effects(target: &mut ScriptEffects, source: ScriptEffects) {
        target.new_world_commands += source.new_world_commands;
        target.render_updates.extend(source.render_updates);
        target.sequence_events.extend(source.sequence_events);
    }

    pub(crate) fn effect_type_for_name_handle(
        &self,
        effect_name: Option<u32>,
    ) -> Option<(u32, u32)> {
        self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .effect_type_for_name_handle(effect_name)
        })
    }

    pub(crate) fn effect_type_for_name(&self, effect_name: &str) -> Option<(u32, u32)> {
        self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .effect_type_for_name(effect_name)
        })
    }

    pub(crate) fn actor_effect_application_metadata(
        &self,
        effect_name: &str,
        payload: crate::RuntimeActorEffectPayload,
        duration_ms: i32,
    ) -> Option<(u32, u32, f32, i32)> {
        let (level, by_value, value_bits) = match payload {
            crate::RuntimeActorEffectPayload::Level { level, .. } => (level, false, 0),
            crate::RuntimeActorEffectPayload::Value { value_bits, .. } => (-1, true, value_bits),
        };
        self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .effect_application_metadata(effect_name, level, by_value, value_bits, duration_ms)
                .and_then(|(effect_type, subtype, resolved_value_bits, _, tick_ms)| {
                    let resolved_value = f32::from_bits(resolved_value_bits);
                    resolved_value.is_finite().then_some((
                        effect_type,
                        subtype,
                        resolved_value,
                        tick_ms,
                    ))
                })
        })
    }

    /// The lasting effects on an actor, with the game time each has left, to go with the
    /// actor to another scene or into a save. Effects that act once have done so already.
    pub fn carried_effects(&self, actor_guid: i32) -> Vec<re_save::nsg::EffectState> {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return Vec::new();
        };
        let now_ms = self.game_time_ms_at(re_core::clock::now());
        let effects = actor
            .effects
            .iter()
            .filter(|effect| effect.flags & 0x0200_0000 == 0)
            .filter_map(|effect| {
                let name = self.resolve_optional_string_handle(effect.effect_name)?;
                let metadata =
                    self.actor_effect_application_metadata(&name, effect.payload, effect.duration);
                if matches!(metadata.map(|m| m.0), Some(1 | 4 | 7 | 9)) {
                    return None;
                }
                let remaining_ms = if effect.duration <= 0 {
                    0
                } else {
                    match self.actor_effect_runtimes.get(&effect.effect_guid) {
                        Some(runtime) if runtime.expiry_game_time_ms != 0 => {
                            let left = runtime.expiry_game_time_ms.wrapping_sub(now_ms) as i32;
                            u32::try_from(left).ok().filter(|&left| left > 0)?
                        }
                        _ => effect.duration as u32,
                    }
                };
                let (level, value, int_param, float_param) = match effect.payload {
                    crate::RuntimeActorEffectPayload::Level {
                        level,
                        weapon_guid,
                        weapon_value_bits,
                    } => (
                        level,
                        metadata.map_or(0, |m| m.2.to_bits()),
                        weapon_guid,
                        weapon_value_bits,
                    ),
                    crate::RuntimeActorEffectPayload::Value {
                        value_bits,
                        int_param,
                        float_param_bits,
                    } => (-1, value_bits, int_param, float_param_bits),
                };
                Some(re_save::nsg::EffectState {
                    name,
                    remaining_ms,
                    ticks: metadata.is_some_and(|m| m.3 != 0),
                    self_created: effect.creator_guid == actor_guid,
                    flags: effect.flags as u32,
                    level,
                    value,
                    int_param,
                    float_param,
                    script: None,
                })
                .map(|state| (effect.effect_guid, state))
            })
            .collect::<Vec<_>>();
        // What each effect's script keeps, asked of a copy of its scene so the live one is
        // left alone.
        let mut copies = std::collections::BTreeMap::new();
        effects
            .into_iter()
            .map(|(effect_guid, mut state)| {
                if let Some(instance) = self.actor_effect_script_instances.get(&effect_guid) {
                    state.script = self.sessions.get(instance.session_index).and_then(|s| {
                        let session = copies
                            .entry(instance.session_index)
                            .or_insert_with(|| s.session.clone());
                        let guid = session
                            .scene_runtime
                            .instances
                            .get(instance.instance_index)?
                            .script_handle;
                        Some(re_save::nsg::EffectScript {
                            class_name: instance.class_name.clone(),
                            guid,
                            data: session
                                .save_script_data(instance.instance_index, &Default::default())?,
                        })
                    });
                }
                state
            })
            .collect()
    }

    /// Puts carried effects back on an actor. One the actor already has, from its template
    /// say, is not given twice. Their scripts read the guids `guids` lists as the ones given
    /// there.
    pub(crate) fn restore_carried_effects(
        &mut self,
        actor_guid: i32,
        effects: &[re_save::nsg::EffectState],
        guids: &BTreeMap<i32, i32>,
    ) {
        for effect in effects {
            let has = self.world_state.actor(actor_guid).is_some_and(|actor| {
                actor.effects.iter().any(|e| {
                    self.resolve_optional_string_handle(e.effect_name)
                        .is_some_and(|name| name.eq_ignore_ascii_case(&effect.name))
                })
            });
            if has || self.world_state.actor(actor_guid).is_none() {
                continue;
            }
            let Some((first, rest)) = self.sessions.split_first_mut() else {
                return;
            };
            let host = first.session.script_runtime.host_mut();
            let handle = host.intern_host_string(effect.name.clone());
            let effect_guid = host.allocate_actor_effect_guid(actor_guid);
            for session in rest {
                session
                    .session
                    .script_runtime
                    .host_mut()
                    .register_string(handle, effect.name.clone());
            }
            let payload = if effect.level < 0 {
                crate::RuntimeActorEffectPayload::Value {
                    value_bits: effect.value,
                    int_param: effect.int_param,
                    float_param_bits: effect.float_param,
                }
            } else {
                crate::RuntimeActorEffectPayload::Level {
                    level: effect.level,
                    weapon_guid: effect.int_param,
                    weapon_value_bits: effect.float_param,
                }
            };
            if let Some(actor) = self.world_state.actor_mut(actor_guid) {
                actor.effects.push(crate::RuntimeActorEffectState {
                    effect_guid,
                    effect_name: Some(handle),
                    duration: i32::try_from(effect.remaining_ms).unwrap_or(i32::MAX),
                    creator_guid: if effect.self_created { actor_guid } else { 0 },
                    flags: effect.flags as i32,
                    payload,
                });
            }
            self.seed_actor_effect(actor_guid, effect_guid, Some(handle));
            if effect.script.as_ref().is_some_and(|script| {
                self.restore_actor_effect_script(
                    actor_guid,
                    effect_guid,
                    &effect.name,
                    script,
                    guids,
                )
            }) {
                continue;
            }
            // With nothing kept to read, the effect's script starts again in this scene.
            let mut started = ScriptEffects::default();
            self.start_actor_effect_script(
                actor_guid,
                effect_guid,
                &effect.name,
                if effect.self_created { actor_guid } else { 0 },
                i32::try_from(effect.remaining_ms).unwrap_or(i32::MAX),
                &mut started,
                0,
            );
            self.initial_render_updates.extend(started.render_updates);
        }
    }

    /// Brings back the script of an effect an actor came into the scene with, handing it what
    /// it kept, as a script read from a save is.
    fn restore_actor_effect_script(
        &mut self,
        actor_guid: i32,
        effect_guid: i32,
        effect_name: &str,
        script: &re_save::nsg::EffectScript,
        guids: &BTreeMap<i32, i32>,
    ) -> bool {
        let Some((session_index, class_name)) = self.effect_script_class_for_name(effect_name)
        else {
            return false;
        };
        let Some(session) = self.sessions.get_mut(session_index) else {
            return false;
        };
        let session = &mut session.session;
        let class_name = if session.script_runtime.has_class(&script.class_name) {
            script.class_name.clone()
        } else {
            class_name
        };
        let Some(instance_index) = session
            .instantiate_transient_script(&class_name, u32::try_from(actor_guid).unwrap_or(0))
        else {
            return false;
        };
        if !session.restore_script_data(instance_index, &script.data, guids) {
            session.deactivate_transient_script(instance_index);
            return false;
        }
        let creator_guid = self
            .world_state
            .actor(actor_guid)
            .and_then(|actor| actor.effects.iter().find(|e| e.effect_guid == effect_guid))
            .map_or(0, |effect| effect.creator_guid);
        self.actor_effect_script_instances.insert(
            effect_guid,
            ActorEffectScriptInstanceRef {
                session_index,
                instance_index,
                class_name,
                effect_name: Some(effect_name.to_owned()),
                actor_guid,
                creator_guid,
            },
        );
        let (_, updates) = self.apply_new_world_commands_for_session(session_index);
        self.initial_render_updates.extend(updates);
        true
    }

    pub(crate) fn effect_creator_is_actor_or_player(&self, creator_guid: i32) -> bool {
        if creator_guid == 0 {
            return false;
        }
        let game_type = self
            .thing_game_types
            .get(&creator_guid)
            .copied()
            .or_else(|| {
                if self.world_state.players.contains_key(&creator_guid) {
                    Some(THING_TYPE_PLAYER)
                } else if self.world_state.actors.contains_key(&creator_guid) {
                    Some(THING_TYPE_ACTOR)
                } else {
                    None
                }
            });
        matches!(game_type, Some(THING_TYPE_ACTOR | THING_TYPE_PLAYER))
    }

    pub(crate) fn actor_effect_snapshots(&self) -> Vec<ActorEffectSnapshot> {
        self.world_state
            .actors
            .values()
            .flat_map(|actor| {
                actor.effects.iter().map(|effect| {
                    let effect_name = self.resolve_optional_string_handle(effect.effect_name);
                    let application_metadata = effect_name.as_deref().and_then(|name| {
                        self.actor_effect_application_metadata(
                            name,
                            effect.payload,
                            effect.duration,
                        )
                    });
                    ActorEffectSnapshot {
                        actor_guid: actor.guid,
                        effect_guid: effect.effect_guid,
                        effect_name,
                        flags: effect.flags,
                        duration: effect.duration,
                        creator_guid: effect.creator_guid,
                        effect_type: application_metadata.map(|metadata| metadata.0),
                        effect_subtype: application_metadata.map(|metadata| metadata.1),
                        resolved_value: application_metadata.map(|metadata| metadata.2),
                        tick_ms: application_metadata.map_or(0, |metadata| metadata.3),
                    }
                })
            })
            .collect()
    }

    pub(crate) fn actor_effect_expired(
        effect_type: Option<u32>,
        expiry_game_time_ms: u32,
        game_time_ms: u32,
    ) -> bool {
        matches!(effect_type, Some(1 | 4 | 7 | 9))
            || (expiry_game_time_ms != 0 && expiry_game_time_ms <= game_time_ms)
    }

    pub(crate) fn actor_effect_expiry_game_time_ms(game_time_ms: u32, duration_ms: i32) -> u32 {
        (duration_ms != 0)
            .then(|| game_time_ms.wrapping_add(duration_ms as u32))
            .unwrap_or(0)
    }

    pub(crate) fn periodic_effect_tick_due(
        effect_type: Option<u32>,
        next_tick_game_time_ms: u32,
        game_time_ms: u32,
    ) -> bool {
        matches!(effect_type, Some(2 | 5 | 8 | 10))
            && next_tick_game_time_ms != 0
            && next_tick_game_time_ms <= game_time_ms
    }

    pub(crate) fn actor_effect_first_tick_game_time_ms(game_time_ms: u32, tick_ms: i32) -> u32 {
        (tick_ms != 0)
            .then(|| game_time_ms.wrapping_add(1))
            .unwrap_or(0)
    }

    pub(crate) fn actor_effect_next_tick_game_time_ms(game_time_ms: u32, tick_ms: i32) -> u32 {
        game_time_ms.wrapping_add(tick_ms as u32)
    }

    pub(crate) fn effect_script_class_for_name(
        &self,
        effect_name: &str,
    ) -> Option<(usize, String)> {
        let effect_candidates = normalized_effect_script_suffixes(effect_name);
        if effect_candidates.is_empty() {
            return None;
        }
        self.sessions
            .iter()
            .enumerate()
            .find_map(|(session_index, session)| {
                session
                    .session
                    .script_runtime
                    .class_names()
                    .filter(|class_name| class_name.starts_with("Effect"))
                    .find(|class_name| {
                        let class_suffix = normalized_effect_class_suffix(class_name);
                        effect_candidates
                            .iter()
                            .any(|candidate| candidate == &class_suffix)
                    })
                    .map(|class_name| (session_index, class_name.to_owned()))
            })
    }

    pub fn advance_actor_effects(&mut self, now: Instant) -> ActorEffectAdvanceReport {
        let snapshots = self.actor_effect_snapshots();
        let game_time_ms = self.game_time_ms_at(now);
        let active_effect_guids = snapshots
            .iter()
            .map(|effect| effect.effect_guid)
            .collect::<BTreeSet<_>>();
        self.actor_effect_runtimes
            .retain(|effect_guid, _| active_effect_guids.contains(effect_guid));

        let mut report = ActorEffectAdvanceReport::default();
        let mut expired_effects = Vec::new();
        for effect in snapshots {
            if effect.flags & 0x0200_0000 != 0 {
                self.discard_actor_effect_silently(effect.actor_guid, effect.effect_guid);
                continue;
            }
            let effect_expired;
            let should_tick = {
                let runtime = self
                    .actor_effect_runtimes
                    .entry(effect.effect_guid)
                    .or_insert(ActorEffectRuntimeState {
                        expiry_game_time_ms: Self::actor_effect_expiry_game_time_ms(
                            game_time_ms,
                            effect.duration,
                        ),
                        next_tick_game_time_ms: Self::actor_effect_first_tick_game_time_ms(
                            game_time_ms,
                            effect.tick_ms,
                        ),
                    });
                effect_expired = Self::actor_effect_expired(
                    effect.effect_type,
                    runtime.expiry_game_time_ms,
                    game_time_ms,
                );
                let should_tick = Self::periodic_effect_tick_due(
                    effect.effect_type,
                    runtime.next_tick_game_time_ms,
                    game_time_ms,
                );
                if should_tick {
                    runtime.next_tick_game_time_ms =
                        Self::actor_effect_next_tick_game_time_ms(game_time_ms, effect.tick_ms);
                }
                should_tick
            };
            if effect_expired {
                expired_effects.push(effect);
                continue;
            }
            let Some(effect_name) = effect.effect_name.as_deref() else {
                continue;
            };
            if !should_tick {
                continue;
            }

            if effect.effect_type == Some(10) {
                if let Some(value) = effect.resolved_value {
                    self.apply_actor_health_increase(effect.actor_guid, value);
                }
                continue;
            }

            if effect.effect_type == Some(2)
                && let (Some(stat), Some(value)) = (effect.effect_subtype, effect.resolved_value)
                && stat <= 18
            {
                self.apply_actor_base_stat_delta(effect.actor_guid, stat as i32, value);
                if stat as i32 == ACTOR_STAT_BLOOD
                    && let Some(combat_report) = self.kill_actor_bled_dry(effect.actor_guid)
                {
                    report.ticks.push(ActorEffectReport {
                        actor_guid: effect.actor_guid,
                        effect_guid: effect.effect_guid,
                        effect_name: effect_name.to_owned(),
                        damage: combat_report.damage,
                        combat_report,
                    });
                }
                continue;
            }

            if effect.effect_type == Some(5)
                && let (Some(soak_index), Some(value)) =
                    (effect.effect_subtype, effect.resolved_value)
                && soak_index < 10
            {
                self.apply_actor_base_soak_delta(effect.actor_guid, soak_index as i32, value);
                continue;
            }

            if effect.effect_type != Some(8) {
                continue;
            }
            let Some(damage) = effect
                .resolved_value
                .filter(|damage| damage.is_finite() && *damage > 0.0)
            else {
                continue;
            };
            let Some(damage_type) = effect
                .effect_subtype
                .and_then(|subtype| i32::try_from(subtype).ok())
            else {
                continue;
            };
            let Some(target) = self.actor_target_for_guid(effect.actor_guid, [0.0; 3]) else {
                continue;
            };
            let combat_report =
                self.damage_actor(target, damage, damage_type, effect.creator_guid, None);
            report.ticks.push(ActorEffectReport {
                actor_guid: effect.actor_guid,
                effect_guid: effect.effect_guid,
                effect_name: effect_name.to_owned(),
                damage,
                combat_report,
            });
        }

        for effect in expired_effects {
            let remove_command = crate::RuntimeWorldCommand::ActorRemoveEffect {
                actor_guid: effect.actor_guid,
                effect_guid: effect.effect_guid,
                effect_name: None,
            };
            self.world_state.apply_command(&remove_command);
            self.seed_actor_effect_removed(effect.actor_guid, effect.effect_guid, None);
            self.actor_effect_runtimes.remove(&effect.effect_guid);
            match effect.effect_type {
                Some(0x17) => self.restore_actor_from_mesmerized(effect.actor_guid),
                Some(0x19) => {
                    let turn = self.restore_actor_from_ai_effect(
                        effect.actor_guid,
                        AI_MODE_RAW_AFRAID,
                        now,
                    );
                    report.script_effects.render_updates.extend(turn);
                }
                Some(0x1a) => {
                    self.restore_actor_from_ai_effect(effect.actor_guid, AI_MODE_RAW_DAZED, now);
                }
                Some(0x1b) => self.apply_pet_effect_ended(effect.effect_guid, now),
                Some(0x1c) => self.apply_possessing_effect_ended(effect.effect_guid, now),
                Some(0x20) => {
                    self.apply_majesty_effect_ended_for_actor(effect.actor_guid, effect.effect_guid)
                }
                _ => {}
            }
            self.dispatch_actor_effect_ended(
                effect.actor_guid,
                effect.effect_guid,
                None,
                2,
                &mut report.script_effects,
                0,
            );
        }

        report
    }

    pub(crate) fn seed_actor_effect(
        &mut self,
        actor_guid: i32,
        effect_guid: i32,
        effect_name: Option<u32>,
    ) {
        let effect_state = self
            .world_state
            .actor(actor_guid)
            .and_then(|actor| {
                actor
                    .effects
                    .iter()
                    .find(|effect| effect.effect_guid == effect_guid)
            })
            .copied();
        let (duration, level, value_bits, int_param, float_param_bits, flags, by_value) =
            effect_state
                .map(|effect| match effect.payload {
                    crate::RuntimeActorEffectPayload::Level {
                        level,
                        weapon_guid,
                        weapon_value_bits,
                    } => (
                        effect.duration,
                        level,
                        0.0f32.to_bits(),
                        weapon_guid,
                        weapon_value_bits,
                        effect.flags,
                        false,
                    ),
                    crate::RuntimeActorEffectPayload::Value {
                        value_bits,
                        int_param,
                        float_param_bits,
                    } => (
                        effect.duration,
                        -1,
                        value_bits,
                        int_param,
                        float_param_bits,
                        effect.flags,
                        true,
                    ),
                })
                .unwrap_or((0, 0, 0.0f32.to_bits(), 0, 0.0f32.to_bits(), 0, false));
        let tick_ms = effect_state
            .and_then(|effect| {
                self.resolve_optional_string_handle(effect.effect_name)
                    .and_then(|name| {
                        self.actor_effect_application_metadata(
                            &name,
                            effect.payload,
                            effect.duration,
                        )
                    })
            })
            .map_or(0, |metadata| metadata.3);
        if effect_guid != 0 {
            let now = re_core::clock::now();
            let game_time_ms = self.game_time_ms_at(now);
            self.actor_effect_runtimes
                .entry(effect_guid)
                .or_insert(ActorEffectRuntimeState {
                    expiry_game_time_ms: Self::actor_effect_expiry_game_time_ms(
                        game_time_ms,
                        duration,
                    ),
                    next_tick_game_time_ms: Self::actor_effect_first_tick_game_time_ms(
                        game_time_ms,
                        tick_ms,
                    ),
                });
        }
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_actor_effect_with_flags_and_mode(
                    actor_guid,
                    effect_guid,
                    effect_name,
                    level,
                    value_bits,
                    int_param,
                    float_param_bits,
                    flags,
                    by_value,
                );
        }
        self.refresh_composed_actor_effect_state(actor_guid);
    }

    pub(crate) fn seed_actor_effect_removed(
        &mut self,
        actor_guid: i32,
        effect_guid: i32,
        effect_name: Option<u32>,
    ) {
        if effect_guid != 0 {
            self.actor_effect_runtimes.remove(&effect_guid);
        } else if effect_name.is_some() {
            let removed_effects = self
                .world_state
                .actors
                .values()
                .flat_map(|actor| {
                    actor.effects.iter().filter_map(|effect| {
                        (actor.guid == actor_guid && effect.effect_name == effect_name)
                            .then_some(effect.effect_guid)
                    })
                })
                .collect::<Vec<_>>();
            for removed_effect in removed_effects {
                self.actor_effect_runtimes.remove(&removed_effect);
            }
        }
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_actor_effect_removed(actor_guid, effect_guid, effect_name);
        }
        self.refresh_composed_actor_effect_state(actor_guid);
    }

    pub(crate) fn refresh_composed_actor_effect_state(&mut self, actor_guid: i32) {
        let Some(session) = self.sessions.first() else {
            return;
        };
        let host = session.session.script_runtime.host();
        let composed_alpha = host.actor_effect_type_value(actor_guid, 0x1d, 0);
        let composed_scale = host.actor_effect_type_value(actor_guid, 0x1e, 0);
        let disabled = 0.0 < host.actor_effect_type_value(actor_guid, 0x21, 0);

        // Effect types 0x1D/0x1E apply the composed values directly to the
        // actor's sim object with a zero ramp. 0 is treated as the neutral value
        // 1.0; the host composer already uses 1.0 as the neutral value for both
        // multiplicative types.
        self.apply_composed_actor_sim_effect_state(actor_guid, composed_alpha, composed_scale);

        // Effect type 0x21 writes secondary actor flag bit 7 from the
        // already-composed effect value. AI and discipline paths test this bit
        // independently from actor flags, restraint and StopAction.
        if disabled {
            self.actor_effect_action_disabled.insert(actor_guid);
        } else {
            self.actor_effect_action_disabled.remove(&actor_guid);
        }
    }

    pub(crate) fn apply_composed_actor_sim_effect_state(
        &mut self,
        actor_guid: i32,
        composed_alpha: f32,
        composed_scale: f32,
    ) {
        let alpha = if composed_alpha != 0.0 {
            composed_alpha
        } else {
            1.0
        };
        let scale = if composed_scale != 0.0 {
            composed_scale
        } else {
            1.0
        }
        .clamp(0.01, 50.0);
        if let Some(thing) = self.world_state.things.get_mut(&actor_guid) {
            thing.alpha = Some(crate::RuntimeAlphaState {
                alpha_bits: alpha.to_bits(),
                ramp_time_bits: 0.0f32.to_bits(),
            });
            thing.scale = Some(crate::RuntimeScaleState {
                scale_bits: Some(scale.to_bits()),
                scale_array: None,
                scale_vector_bits: None,
                ramp_time_bits: 0.0f32.to_bits(),
            });
        }
    }

    pub(crate) fn collect_post_callback_effects(&mut self, session_index: usize) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        effects
            .sequence_events
            .extend(self.sequence_events_for_recent_world_commands(session_index, 0));
        effects
            .sequence_events
            .extend(self.auto_complete_recent_conversations_for_session(session_index));
        self.collect_new_world_command_effects(session_index, &mut effects, 0);
        effects
    }

    /// Exits are shared by the whole game, but each session's scripts ask their own host. An exit
    /// opened or closed by one session reaches every other session before any script hears
    /// that the exits changed.
    fn share_exit_state(
        &mut self,
        source_session: usize,
        location: Option<u32>,
        exit_num: i32,
        closed: bool,
    ) {
        let Some(location_name) = self.sessions.get(source_session).and_then(|session| {
            location
                .and_then(|handle| session.session.script_runtime.host().string_value(handle))
                .map(str::to_owned)
        }) else {
            return;
        };
        for (index, session) in self.sessions.iter_mut().enumerate() {
            if index != source_session {
                session
                    .session
                    .script_runtime
                    .host_mut()
                    .apply_shared_exit_state(&location_name, exit_num, closed);
            }
        }
    }

    pub(crate) fn collect_new_world_command_effects(
        &mut self,
        session_index: usize,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8 {
            return;
        }
        effects
            .sequence_events
            .extend(self.sequence_events_for_recent_world_commands(session_index, 0));
        self.drain_conversation_weapon_redraws(&mut effects.render_updates);
        let (new_commands, render_updates) =
            self.apply_new_world_commands_for_session(session_index);
        if new_commands.is_empty() {
            return;
        }
        let command_count = new_commands.len();
        effects.new_world_commands += command_count;
        effects.render_updates.extend(render_updates);
        effects
            .sequence_events
            .extend(self.sequence_events_for_recent_world_commands(session_index, command_count));

        for command in &new_commands {
            if let crate::RuntimeWorldCommand::ActorDamage {
                actor_guid,
                old_health_bits,
                new_health_bits,
                damage_bits,
                damage_type,
                ..
            } = *command
            {
                self.note_actor_hurt(
                    actor_guid,
                    old_health_bits,
                    new_health_bits,
                    f32::from_bits(damage_bits),
                    damage_type,
                );
            }
        }
        for command in &new_commands {
            // A script that takes the last of an actor's health kills it without a blow.
            if let crate::RuntimeWorldCommand::ActorSetHealth {
                actor_guid,
                old_health_bits,
                new_health_bits,
            } = *command
                && health_crossed_death_threshold(old_health_bits, new_health_bits)
            {
                let lost = f32::from_bits(old_health_bits) - f32::from_bits(new_health_bits);
                self.note_actor_hurt(actor_guid, old_health_bits, new_health_bits, lost, 0);
            }
        }
        for damage_event in actor_damage_events_from_world_commands(&new_commands) {
            if damage_event.damager_guid != 0 {
                self.dispatch_actor_hit(
                    damage_event.damager_guid,
                    damage_event.actor_guid,
                    damage_event.damage,
                    effects,
                    depth + 1,
                );
            }
        }
        let current_player_guid = self.current_player_guid();
        for (actor_guid, killer_guid) in actor_deaths_from_world_commands(&new_commands) {
            self.mark_actor_corpse_target_window(actor_guid, re_core::clock::now());
            if actor_guid == current_player_guid
                && let Some((outcome, invocations)) = self.close_active_buy_sell(true)
            {
                effects
                    .sequence_events
                    .push(ScriptSequenceEvent::BuySellClosed {
                        script_guid: outcome.script_guid,
                        aborted: outcome.aborted,
                        feedback_requested: outcome.feedback_requested,
                        invocations,
                    });
            }
            self.dispatch_actor_killed(actor_guid, killer_guid, effects, depth + 1);
        }
        for command in new_commands {
            match command {
                crate::RuntimeWorldCommand::ThingSpawn { spawned_guid, .. } => {
                    self.instantiate_spawned_template_script(session_index, spawned_guid);
                    self.dispatch_thing_created(session_index, spawned_guid, effects, depth + 1)
                }
                crate::RuntimeWorldCommand::ThingRemove { thing_guid } => {
                    self.actor_awakened.remove(&thing_guid);
                    self.region_triggers_inside.remove(&thing_guid);
                    self.region_trigger_sectors.remove(&thing_guid);
                    self.region_trigger_dirty_things.remove(&thing_guid);
                    self.dispatch_thing_destroyed(thing_guid, 0, effects, depth + 1)
                }
                crate::RuntimeWorldCommand::ThingTrigger {
                    thing_guid,
                    triggerer_guid,
                    trigger_id,
                    params,
                } => self.dispatch_thing_triggered(
                    session_index,
                    thing_guid,
                    triggerer_guid,
                    trigger_id,
                    params,
                    effects,
                    depth + 1,
                ),
                crate::RuntimeWorldCommand::ActorActionAttack { actor_guid, .. }
                | crate::RuntimeWorldCommand::ActorSendToPos { actor_guid, .. } => {
                    self.dispatch_actor_unstill(actor_guid, effects, depth + 1)
                }
                crate::RuntimeWorldCommand::ActorSetStill {
                    actor_guid,
                    new_state: true,
                    ..
                } => self.dispatch_actor_still(actor_guid, effects, depth + 1),
                crate::RuntimeWorldCommand::ActorSetTarget {
                    actor_guid,
                    target_guid,
                    ..
                } if actor_awaken_target_transition(
                    self.world_state
                        .actor(actor_guid)
                        .is_some_and(|actor| actor.ai_mode_raw.is_some()),
                    target_guid,
                    self.actor_awakened.contains(&actor_guid),
                ) =>
                {
                    self.dispatch_actor_awakened(actor_guid, target_guid, effects, depth + 1);
                    self.actor_awakened.insert(actor_guid);
                }
                crate::RuntimeWorldCommand::SequenceOpenExit { location, exit_num } => {
                    self.share_exit_state(session_index, location, exit_num, false);
                    self.dispatch_exit_state_changed(effects, depth + 1)
                }
                crate::RuntimeWorldCommand::SequenceCloseExit { location, exit_num } => {
                    self.share_exit_state(session_index, location, exit_num, true);
                    self.dispatch_exit_state_changed(effects, depth + 1)
                }
                crate::RuntimeWorldCommand::ActorAddEffect {
                    actor_guid,
                    effect_guid,
                    effect_name,
                    flags,
                    duration,
                    creator_guid,
                    ..
                }
                | crate::RuntimeWorldCommand::ActorAddEffectValue {
                    actor_guid,
                    effect_guid,
                    effect_name,
                    flags,
                    duration,
                    creator_guid,
                    ..
                } => self.dispatch_actor_effect_started(
                    actor_guid,
                    effect_guid,
                    effect_name,
                    flags,
                    duration,
                    creator_guid,
                    effects,
                    depth + 1,
                ),
                crate::RuntimeWorldCommand::ActorRemoveEffect {
                    actor_guid,
                    effect_guid,
                    effect_name,
                } => self.dispatch_actor_effect_ended(
                    actor_guid,
                    effect_guid,
                    effect_name,
                    2,
                    effects,
                    depth + 1,
                ),
                _ => {}
            }
        }
        // Template constructors can emit world commands even when the class has
        // no `created()` callback. Drain any such residual commands now instead
        // of waiting for an unrelated later script event.
        self.collect_new_world_command_effects(session_index, effects, depth + 1);
    }

    pub(crate) fn dispatch_actor_effect_started(
        &mut self,
        actor_guid: i32,
        effect_guid: i32,
        effect_name: Option<u32>,
        flags: i32,
        duration: i32,
        creator_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8 || effect_guid == 0 || flags & 0x0200_0000 != 0 {
            return;
        }
        let effect_type = self.effect_type_for_name_handle(effect_name);
        if let Some((effect_type, 0)) = effect_type
            && matches!(effect_type, 0x17 | 0x19 | 0x1a)
        {
            self.apply_mind_effect_started(
                actor_guid,
                effect_type,
                creator_guid,
                re_core::clock::now(),
            );
        }
        self.apply_majesty_effect_started(actor_guid, effect_guid, effect_name, creator_guid);
        self.apply_pet_effect_started(
            actor_guid,
            effect_guid,
            effect_type,
            creator_guid,
            re_core::clock::now(),
        );
        self.apply_possessing_effect_started(
            actor_guid,
            effect_guid,
            effect_type,
            creator_guid,
            re_core::clock::now(),
        );
        let Some(effect_name_string) = self.resolve_optional_string_handle(effect_name) else {
            return;
        };
        let application_metadata = self
            .world_state
            .actor(actor_guid)
            .and_then(|actor| {
                actor
                    .effects
                    .iter()
                    .find(|effect| effect.effect_guid == effect_guid)
                    .copied()
            })
            .and_then(|effect| {
                self.actor_effect_application_metadata(
                    &effect_name_string,
                    effect.payload,
                    effect.duration,
                )
            });
        if let Some((effect_type, subtype, value, _)) = application_metadata {
            if let Some((damage_type, damage)) =
                Self::instant_damage_effect(effect_type, subtype, value)
            {
                if let Some(target) = self.actor_target_for_guid(actor_guid, [0.0; 3]) {
                    let combat_report =
                        self.damage_actor(target, damage, damage_type, creator_guid, None);
                    effects.new_world_commands += combat_report.new_world_commands;
                    effects.render_updates.extend(combat_report.render_updates);
                    effects
                        .sequence_events
                        .extend(combat_report.sequence_events);
                }
            } else if effect_type == 9 {
                self.apply_actor_health_increase(actor_guid, value);
            }
        }
        self.start_actor_effect_script(
            actor_guid,
            effect_guid,
            &effect_name_string,
            creator_guid,
            duration,
            effects,
            depth,
        );
    }

    /// Runs the script of an effect that has started on an actor, if its kind has one.
    pub(crate) fn start_actor_effect_script(
        &mut self,
        actor_guid: i32,
        effect_guid: i32,
        effect_name_string: &str,
        creator_guid: i32,
        duration: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        let Some((session_index, class_name)) =
            self.effect_script_class_for_name(effect_name_string)
        else {
            return;
        };
        let started = {
            let Some(session) = self.sessions.get_mut(session_index) else {
                return;
            };
            session.session.start_actor_effect(
                &class_name,
                actor_guid,
                effect_guid,
                creator_guid,
                duration,
            )
        };
        let Some((instance_index, _)) = started else {
            return;
        };
        self.actor_effect_script_instances.insert(
            effect_guid,
            ActorEffectScriptInstanceRef {
                session_index,
                instance_index,
                class_name: class_name.clone(),
                effect_name: Some(effect_name_string.to_owned()),
                actor_guid,
                creator_guid,
            },
        );
        effects
            .sequence_events
            .push(ScriptSequenceEvent::ActorEffectStarted {
                class_name,
                actor_guid,
                effect_guid,
                creator_guid,
                duration,
            });
        effects
            .sequence_events
            .extend(self.sequence_events_for_recent_world_commands(session_index, 0));
        effects
            .sequence_events
            .extend(self.auto_complete_recent_conversations_for_session(session_index));
        self.collect_new_world_command_effects(session_index, effects, depth);
    }

    pub(crate) fn dispatch_actor_effect_ended(
        &mut self,
        actor_guid: i32,
        effect_guid: i32,
        effect_name: Option<u32>,
        reason: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8 {
            return;
        }
        if effect_guid != 0 {
            self.apply_majesty_effect_ended(effect_guid);
        }
        let effect_name_string = self.resolve_optional_string_handle(effect_name);
        let ended_guids = if effect_guid != 0 {
            vec![effect_guid]
        } else {
            self.actor_effect_script_instances
                .iter()
                .filter_map(|(&guid, instance)| {
                    (instance.actor_guid == actor_guid
                        && instance.effect_name.as_deref() == effect_name_string.as_deref())
                    .then_some(guid)
                })
                .collect::<Vec<_>>()
        };
        for ended_guid in ended_guids {
            let Some(instance) = self.actor_effect_script_instances.remove(&ended_guid) else {
                continue;
            };
            self.actor_effect_runtimes.remove(&ended_guid);
            let invoked = {
                let Some(session) = self.sessions.get_mut(instance.session_index) else {
                    continue;
                };
                session
                    .session
                    .end_actor_effect(
                        instance.instance_index,
                        actor_guid,
                        ended_guid,
                        instance.creator_guid,
                        reason,
                    )
                    .is_some()
            };
            if !invoked {
                continue;
            }
            effects
                .sequence_events
                .push(ScriptSequenceEvent::ActorEffectEnded {
                    class_name: instance.class_name,
                    actor_guid,
                    effect_guid: ended_guid,
                    creator_guid: instance.creator_guid,
                    reason,
                });
            effects
                .sequence_events
                .extend(self.sequence_events_for_recent_world_commands(instance.session_index, 0));
            effects.sequence_events.extend(
                self.auto_complete_recent_conversations_for_session(instance.session_index),
            );
            self.collect_new_world_command_effects(instance.session_index, effects, depth);
        }
    }

    pub(crate) fn apply_script_session_world_command_side_effects(
        &mut self,
        session_index: usize,
        commands: &[crate::RuntimeWorldCommand],
    ) {
        let Some(session) = self.sessions.get_mut(session_index) else {
            return;
        };
        apply_session_world_command_side_effects(
            session_index,
            session,
            &self.render_positions,
            &self.render_orientations,
            commands,
        );
    }

    pub(crate) fn discard_actor_effect_silently(&mut self, actor_guid: i32, effect_guid: i32) {
        self.actor_effect_runtimes.remove(&effect_guid);
        if let Some(instance) = self.actor_effect_script_instances.remove(&effect_guid)
            && let Some(session) = self.sessions.get_mut(instance.session_index)
        {
            session
                .session
                .discard_actor_effect(instance.instance_index);
        }
        if let Some(actor) = self.world_state.actors.get_mut(&actor_guid) {
            actor
                .effects
                .retain(|effect| effect.effect_guid != effect_guid);
        }
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_actor_effect_removed(actor_guid, effect_guid, None);
        }
    }
}
