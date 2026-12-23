//! AI under mind effects: afraid, dazed, mesmerized, majesty, possession and frenzy.

use super::*;

impl GameRuntime {
    pub fn advance_majesty_state(
        &mut self,
        now: Instant,
        collision: Option<&crate::WorldCollisionMesh>,
        swinging_actors: &BTreeSet<i32>,
        discipline_casting_actors: &BTreeSet<i32>,
    ) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        let actor_guids = self
            .world_state
            .actors
            .values()
            .filter(|actor| actor.ai_mode_raw == Some(AI_MODE_RAW_MAJESTY))
            .map(|actor| actor.guid)
            .collect::<BTreeSet<_>>();
        self.actor_next_majesty_at
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));
        for actor_guid in actor_guids {
            if self
                .actor_next_majesty_at
                .get(&actor_guid)
                .is_some_and(|next| now < *next)
            {
                continue;
            }
            if !self.ai_dispatch_update_allowed_in_world(actor_guid, collision) {
                continue;
            }
            self.actor_next_majesty_at
                .insert(actor_guid, now + Duration::from_millis(250));
            let Some(actor) = self.world_state.actor(actor_guid).cloned() else {
                continue;
            };
            let Some(target_guid) = actor.target_guid.filter(|guid| *guid != 0) else {
                self.restore_actor_from_majesty(actor_guid);
                continue;
            };
            let Some(actor_position) = self.actor_position(actor_guid) else {
                self.restore_actor_from_majesty(actor_guid);
                continue;
            };
            let Some(target_position) = self.actor_position(target_guid) else {
                self.restore_actor_from_majesty(actor_guid);
                continue;
            };
            if !self.mesmerized_target_visible(
                actor_guid,
                target_guid,
                actor_position,
                target_position,
                collision,
                swinging_actors,
                discipline_casting_actors,
            ) {
                self.restore_actor_from_majesty(actor_guid);
                continue;
            }

            let motion_mode = self
                .world_state
                .thing(actor_guid)
                .and_then(|thing| thing.shown_motion())
                .map(|motion| motion.motion_set_mode);
            if motion_mode.is_some_and(|mode| matches!(mode, 9 | 12 | 19 | 20)) {
                continue;
            }
            let Some((session_index, thing_handle, thing_index, render_position)) =
                self.actor_render_position(actor_guid)
            else {
                continue;
            };
            let Some(orientation) =
                look_at_orientation_from_positions(render_position, target_position)
            else {
                continue;
            };
            let key = (session_index, thing_handle);
            let from_orientation = self
                .render_orientations
                .get(&key)
                .copied()
                .unwrap_or([0.0; 3]);
            let rotation_degrees = [
                angle_delta_degrees(from_orientation[0], orientation[0]),
                angle_delta_degrees(from_orientation[1], orientation[1]),
                angle_delta_degrees(from_orientation[2], orientation[2]),
            ];
            self.render_orientations.insert(key, orientation);
            self.seed_thing_orientation(actor_guid, orientation);
            if rotation_degrees.iter().any(|value| value.abs() > 0.0001) {
                effects
                    .render_updates
                    .push(ScriptRenderUpdate::RotatePivot {
                        thing_index,
                        thing_handle,
                        pivot: render_position,
                        rotation_degrees,
                    });
            }
        }
        effects
    }

    pub(crate) fn restore_actor_from_majesty(&mut self, actor_guid: i32) {
        let Some(current_mode) = self
            .world_state
            .actor(actor_guid)
            .and_then(|actor| actor.ai_mode_raw)
        else {
            return;
        };
        let base_mode = self
            .actor_ai_profiles
            .get(&actor_guid)
            .map(|profile| profile.initial_mode_raw)
            .unwrap_or(AI_MODE_RAW_DONOTHING);
        self.clear_actor_combat_target(actor_guid);
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                actor_guid,
                old_mode: Some(current_mode),
                new_mode: base_mode,
            });
        self.seed_actor_ai_mode(actor_guid, Some(base_mode));
        self.set_ai_update_deadline(
            actor_guid,
            re_core::clock::now() + Duration::from_millis(100),
        );
        self.actor_next_majesty_at.remove(&actor_guid);
    }

    pub(crate) fn apply_majesty_effect_started(
        &mut self,
        recipient_guid: i32,
        effect_guid: i32,
        effect_name: Option<u32>,
        source_guid: i32,
    ) {
        if effect_guid == 0
            || !self.majesty_effect_start_allowed(
                recipient_guid,
                self.effect_type_for_name_handle(effect_name),
                source_guid,
            )
        {
            return;
        }
        let Some(recipient) = self.world_state.actor(recipient_guid) else {
            return;
        };
        let Some(source) = self.world_state.actor(source_guid) else {
            return;
        };
        if !runtime_actor_alive_for_combat(recipient) || !runtime_actor_alive_for_combat(source) {
            return;
        }
        let recipient_previous_mode = recipient.ai_mode_raw.unwrap_or(AI_MODE_RAW_DONOTHING);
        self.actor_majesty_effects.insert(
            effect_guid,
            MajestyEffectState {
                recipient_guid,
                source_guid,
            },
        );

        self.clear_actor_combat_target(source_guid);
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                actor_guid: recipient_guid,
                target_guid: source_guid,
            });
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                actor_guid: recipient_guid,
                old_mode: Some(recipient_previous_mode),
                new_mode: AI_MODE_RAW_MAJESTY,
            });
        self.seed_actor_target(recipient_guid, source_guid);
        self.seed_actor_ai_mode(recipient_guid, Some(AI_MODE_RAW_MAJESTY));
        self.actor_next_majesty_at.insert(
            recipient_guid,
            re_core::clock::now() + Duration::from_millis(100),
        );
    }

    pub(crate) fn majesty_effect_start_allowed(
        &self,
        recipient_guid: i32,
        effect_type: Option<(u32, u32)>,
        source_guid: i32,
    ) -> bool {
        const MAJESTY_EFFECT_TYPE: u32 = 0x20;
        if recipient_guid == 0
            || source_guid == 0
            || recipient_guid == source_guid
            || effect_type != Some((MAJESTY_EFFECT_TYPE, 0))
        {
            return false;
        }
        let Some(recipient) = self.world_state.actor(recipient_guid) else {
            return false;
        };
        if !self.effect_creator_is_actor_or_player(source_guid) {
            return false;
        }
        let Some(current_mode) = recipient.ai_mode_raw else {
            return false;
        };
        let mind_flags = self
            .actor_ai_profiles
            .get(&recipient_guid)
            .map(|profile| profile.mind_flags)
            .unwrap_or(recipient.mind_flags as u32);
        !recipient.ai_mode_locked
            && mind_flags & 0x10 == 0
            && !matches!(
                current_mode,
                AI_MODE_RAW_FRENZIED
                    | AI_MODE_RAW_MESMERIZED
                    | AI_MODE_RAW_DAZED
                    | AI_MODE_RAW_AFRAID
            )
            && runtime_actor_alive_for_combat(recipient)
    }

    pub(crate) fn apply_majesty_effect_ended(&mut self, effect_guid: i32) {
        let Some(state) = self.actor_majesty_effects.remove(&effect_guid) else {
            return;
        };
        self.restore_actor_from_majesty(state.recipient_guid);
        self.actor_next_majesty_at.remove(&state.recipient_guid);
    }

    pub(crate) fn apply_majesty_effect_ended_for_actor(
        &mut self,
        actor_guid: i32,
        effect_guid: i32,
    ) {
        if actor_guid == 0 {
            return;
        }

        if let Some(state) = self.actor_majesty_effects.remove(&effect_guid) {
            self.actor_next_majesty_at.remove(&state.recipient_guid);
        }

        // Effect removal restores the AI mode whenever the recipient still owns
        // AiState, even if the corresponding MAJESTY start was blocked by
        // lock/mindflags/current-mode guards. Therefore restore from the
        // recipient's current mode instead of requiring the side-map entry
        // created by a successful start.
        self.restore_actor_from_majesty(actor_guid);
    }

    /// Whether something has taken an actor's mind over, so that it acts by itself even while
    /// the user controls it.
    pub fn actor_mind_controlled(&self, actor_guid: i32) -> bool {
        self.world_state.actor(actor_guid).is_some_and(|actor| {
            actor.ai_mode_locked
                || matches!(
                    actor.ai_mode_raw,
                    Some(
                        AI_MODE_RAW_FRENZIED
                            | AI_MODE_RAW_MESMERIZED
                            | AI_MODE_RAW_DAZED
                            | AI_MODE_RAW_AFRAID
                    )
                )
        })
    }

    pub(crate) fn mind_effect_start_allowed(&self, actor_guid: i32, effect_type: u32) -> bool {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return false;
        };
        let Some(current_mode) = actor.ai_mode_raw else {
            return false;
        };
        let mind_flags = self
            .actor_ai_profiles
            .get(&actor_guid)
            .map(|profile| profile.mind_flags)
            .unwrap_or(actor.mind_flags as u32);
        if actor.ai_mode_locked || !runtime_actor_alive_for_combat(actor) {
            return false;
        }
        match effect_type {
            // MESMERIZED.
            0x17 => mind_flags & 0x04 == 0 && current_mode != AI_MODE_RAW_FRENZIED,
            // AFRAID.
            0x19 => {
                mind_flags & 0x01 == 0
                    && !matches!(
                        current_mode,
                        AI_MODE_RAW_FRENZIED | AI_MODE_RAW_MESMERIZED | AI_MODE_RAW_DAZED
                    )
            }
            // DAZED.
            0x1a => {
                mind_flags & 0x02 == 0
                    && !matches!(current_mode, AI_MODE_RAW_FRENZIED | AI_MODE_RAW_MESMERIZED)
            }
            _ => false,
        }
    }

    pub(crate) fn stop_mind_effect_locomotion(&mut self, actor_guid: i32) {
        // The current walk action is stopped before each of the three AI
        // mind-effect modes is installed. Runtime locomotion is split into
        // independent ownership sets, so clear every possible walk owner.
        self.npc_chase_locomotion.remove(&actor_guid);
        self.party_chase_locomotion.remove(&actor_guid);
        self.party_follow_locomotion.remove(&actor_guid);
        self.pet_locomotion.remove(&actor_guid);
        self.afraid_locomotion.remove(&actor_guid);
        self.dazed_locomotion.remove(&actor_guid);
        self.mesmerized_locomotion.remove(&actor_guid);
        self.pedwander_locomotion.remove(&actor_guid);
        self.pedfly_locomotion.remove(&actor_guid);
        self.actor_nav_paths.remove(&actor_guid);
    }

    pub(crate) fn apply_mind_effect_started(
        &mut self,
        actor_guid: i32,
        effect_type: u32,
        creator_guid: i32,
        now: Instant,
    ) {
        if creator_guid == 0
            || !self.effect_creator_is_actor_or_player(creator_guid)
            || !self.mind_effect_start_allowed(actor_guid, effect_type)
        {
            return;
        }

        if effect_type == 0x19 {
            // Reuse the AFRAID entry path so effect-driven fear and event-driven
            // fear share target, locomotion and panic-timer semantics.
            let mut ignored_effects = ScriptEffects::default();
            self.apply_afraid_transition(
                actor_guid,
                creator_guid,
                now,
                false,
                &mut ignored_effects,
            );
            return;
        }

        let Some(old_mode) = self
            .world_state
            .actor(actor_guid)
            .and_then(|actor| actor.ai_mode_raw)
        else {
            return;
        };
        let new_mode = match effect_type {
            0x17 => AI_MODE_RAW_MESMERIZED,
            0x1a => AI_MODE_RAW_DAZED,
            _ => return,
        };
        self.stop_mind_effect_locomotion(actor_guid);
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                actor_guid,
                target_guid: creator_guid,
            });
        self.seed_actor_target(actor_guid, creator_guid);
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                actor_guid,
                old_mode: Some(old_mode),
                new_mode,
            });
        self.seed_actor_ai_mode(actor_guid, Some(new_mode));
        self.set_ai_update_deadline(actor_guid, now + Duration::from_millis(100));
        match new_mode {
            AI_MODE_RAW_MESMERIZED => {
                self.actor_mesmerized_destinations.remove(&actor_guid);
            }
            AI_MODE_RAW_DAZED => {
                self.actor_dazed_destinations.remove(&actor_guid);
            }
            _ => {}
        }
    }

    pub(crate) fn apply_possessing_effect_started(
        &mut self,
        target_guid: i32,
        effect_guid: i32,
        effect_type: Option<(u32, u32)>,
        possessor_guid: i32,
        now: Instant,
    ) {
        if effect_guid == 0
            || !self.possessing_effect_start_allowed(target_guid, effect_type, possessor_guid)
        {
            return;
        }
        let target = self
            .world_state
            .actor(target_guid)
            .expect("validated possessing target");
        let possessor = self
            .world_state
            .actor(possessor_guid)
            .expect("validated possessor");
        let target_old_mode = target.ai_mode_raw;
        let target_had_saved_target = target.target_guid.is_some_and(|guid| guid != 0);
        let possessor_old_mode = possessor.ai_mode_raw;
        let target_base_mode = self
            .actor_ai_profiles
            .get(&target_guid)
            .map(|profile| profile.initial_mode_raw)
            .unwrap_or(AI_MODE_RAW_DONOTHING);

        self.clear_actor_combat_target(target_guid);
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                actor_guid: target_guid,
                old_mode: target_old_mode,
                new_mode: target_base_mode,
            });
        self.seed_actor_ai_mode(target_guid, Some(target_base_mode));
        if target_had_saved_target {
            self.mark_ai_update_due(target_guid, now);
        }

        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                actor_guid: possessor_guid,
                target_guid,
            });
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                actor_guid: possessor_guid,
                old_mode: possessor_old_mode,
                new_mode: AI_MODE_RAW_POSSESSING,
            });
        self.seed_actor_target(possessor_guid, target_guid);
        self.seed_actor_ai_mode(possessor_guid, Some(AI_MODE_RAW_POSSESSING));
        self.actor_next_possessing_at
            .insert(possessor_guid, now + Duration::from_millis(100));
        self.actor_possessing_effects.insert(
            effect_guid,
            PossessingEffectState {
                possessor_guid,
                target_guid,
            },
        );
        self.seed_actor_ai_possessed(target_guid, true);
    }

    pub(crate) fn possessing_effect_start_allowed(
        &self,
        target_guid: i32,
        effect_type: Option<(u32, u32)>,
        possessor_guid: i32,
    ) -> bool {
        const POSSESSING_EFFECT_TYPE: u32 = 0x1c;
        if target_guid == 0
            || possessor_guid == 0
            || target_guid == possessor_guid
            || effect_type != Some((POSSESSING_EFFECT_TYPE, 0))
            || self
                .actor_possessing_effects
                .values()
                .any(|state| state.target_guid == target_guid)
        {
            return false;
        }
        let Some(target) = self.world_state.actor(target_guid) else {
            return false;
        };
        let Some(possessor) = self.world_state.actor(possessor_guid) else {
            return false;
        };
        if target.ai_mode_raw.is_none() || possessor.ai_mode_raw.is_none() {
            return false;
        }
        let target_mind_flags = self
            .actor_ai_profiles
            .get(&target_guid)
            .map(|profile| profile.mind_flags)
            .unwrap_or(target.mind_flags as u32);
        // Target and possessor must also belong to the same world.
        // GameRuntime owns one world_state, so that guard is structural
        // here. The target DEAD bit check is already covered by
        // runtime_actor_alive_for_combat(). Bit 3 of the parsed AiClass
        // `mindflags` word is the POSSESSING immunity.
        !possessor.ai_mode_locked
            && target_mind_flags & 0x08 == 0
            && !self
                .actor_possessing_effects
                .values()
                .any(|state| state.target_guid == possessor_guid)
            && runtime_actor_alive_for_combat(target)
            && runtime_actor_alive_for_combat(possessor)
    }

    pub(crate) fn apply_possessing_effect_ended(&mut self, effect_guid: i32, now: Instant) {
        let Some(state) = self.actor_possessing_effects.remove(&effect_guid) else {
            return;
        };
        self.seed_actor_ai_possessed(state.target_guid, false);
        let possessor_base_mode = self
            .actor_ai_profiles
            .get(&state.possessor_guid)
            .map(|profile| profile.initial_mode_raw)
            .unwrap_or(AI_MODE_RAW_DONOTHING);
        if let Some(possessor_mode) = self
            .world_state
            .actor(state.possessor_guid)
            .and_then(|actor| actor.ai_mode_raw)
        {
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                    actor_guid: state.possessor_guid,
                    old_mode: Some(possessor_mode),
                    new_mode: possessor_base_mode,
                });
            self.seed_actor_ai_mode(state.possessor_guid, Some(possessor_base_mode));
            self.set_ai_update_deadline(state.possessor_guid, now + Duration::from_millis(100));
            self.actor_next_possessing_at.remove(&state.possessor_guid);
        }

        let target_base_mode = self
            .actor_ai_profiles
            .get(&state.target_guid)
            .map(|profile| profile.initial_mode_raw)
            .unwrap_or(AI_MODE_RAW_DONOTHING);
        if let Some((target_mode, target_had_saved_target)) =
            self.world_state.actor(state.target_guid).and_then(|actor| {
                actor
                    .ai_mode_raw
                    .map(|mode| (mode, actor.target_guid.is_some_and(|guid| guid != 0)))
            })
        {
            self.clear_actor_combat_target(state.target_guid);
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                    actor_guid: state.target_guid,
                    old_mode: Some(target_mode),
                    new_mode: target_base_mode,
                });
            self.seed_actor_ai_mode(state.target_guid, Some(target_base_mode));
            if target_had_saved_target {
                self.set_ai_update_deadline(state.target_guid, now);
            }
        }
    }

    pub(crate) fn apply_frenzy_state_transition(
        &mut self,
        actor_guid: i32,
        old_state: bool,
        new_state: bool,
        now: Instant,
    ) {
        if actor_guid == 0 || old_state == new_state {
            return;
        }
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return;
        };
        let Some(current_mode) = actor.ai_mode_raw else {
            return;
        };

        if new_state {
            // Frenzy does not replace an AI mode while AiState lock bit 0 is set,
            // and it does not clear the current target on entry. Its separate alert
            // timer is not the shared AiState decision deadline modeled here.
            if actor.ai_mode_locked {
                return;
            }
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                    actor_guid,
                    old_mode: Some(current_mode),
                    new_mode: AI_MODE_RAW_FRENZIED,
                });
            self.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_FRENZIED));
            self.actor_next_frenzied_at
                .insert(actor_guid, now + Duration::from_millis(100));
            return;
        }

        // Ending the effect restores the saved/base mode (or PET via its
        // dedicated state bit), clears the saved target, then explicitly
        // overwrites the shared deadline with now+100.
        let base_mode = if self.actor_pet_linked_flags.contains(&actor_guid) {
            AI_MODE_RAW_PET
        } else {
            self.actor_ai_profiles
                .get(&actor_guid)
                .map(|profile| profile.initial_mode_raw)
                .unwrap_or(AI_MODE_RAW_DONOTHING)
        };
        self.clear_actor_combat_target(actor_guid);
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                actor_guid,
                old_mode: Some(current_mode),
                new_mode: base_mode,
            });
        self.seed_actor_ai_mode(actor_guid, Some(base_mode));
        self.set_ai_update_deadline(actor_guid, now + Duration::from_millis(100));
        self.actor_next_frenzied_at.remove(&actor_guid);
    }

    pub fn advance_mesmerized_locomotion(
        &mut self,
        dt: f32,
        collision: Option<&crate::WorldCollisionMesh>,
        swinging_actors: &BTreeSet<i32>,
        discipline_casting_actors: &BTreeSet<i32>,
    ) -> ChaseTick {
        let now = re_core::clock::now();
        let mesmerized_guids = self
            .world_state
            .actors
            .values()
            .filter(|actor| actor.ai_mode_raw == Some(AI_MODE_RAW_MESMERIZED))
            .map(|actor| actor.guid)
            .collect::<BTreeSet<_>>();
        self.actor_next_mesmerized_at
            .retain(|actor_guid, _| mesmerized_guids.contains(actor_guid));
        self.actor_mesmerized_destinations
            .retain(|actor_guid, _| mesmerized_guids.contains(actor_guid));
        let mut updates = Vec::new();
        let mut moving_actors = BTreeSet::new();

        for actor_guid in mesmerized_guids {
            let Some(profile) = self.actor_ai_profiles.get(&actor_guid).cloned() else {
                continue;
            };
            let Some(actor) = self.world_state.actor(actor_guid).cloned() else {
                continue;
            };
            let Some(leader_guid) = actor.target_guid.filter(|guid| *guid != 0) else {
                self.restore_actor_from_mesmerized(actor_guid);
                continue;
            };
            let Some(actor_position) = self.actor_position(actor_guid) else {
                continue;
            };
            let Some(leader_position) = self.actor_position(leader_guid) else {
                self.restore_actor_from_mesmerized(actor_guid);
                continue;
            };
            if !self.mesmerized_target_visible(
                actor_guid,
                leader_guid,
                actor_position,
                leader_position,
                collision,
                swinging_actors,
                discipline_casting_actors,
            ) {
                self.restore_actor_from_mesmerized(actor_guid);
                continue;
            }

            let decision_due = self
                .actor_next_mesmerized_at
                .get(&actor_guid)
                .is_none_or(|next| now >= *next);
            if decision_due && self.ai_dispatch_update_allowed_in_world(actor_guid, collision) {
                self.actor_next_mesmerized_at
                    .insert(actor_guid, now + Duration::from_millis(800));
                if self.actor_action_permission(actor_guid) == ActorActionPermission::Blocked {
                    continue;
                }
                let actor_radius = self.actor_collision_radius(actor_guid);
                let leader_radius = self.actor_collision_radius(leader_guid);
                let both_players = self.world_state.players.contains_key(&actor_guid)
                    && self.world_state.players.contains_key(&leader_guid);
                let formation_scale = if both_players {
                    self.world_state
                        .players
                        .get(&actor_guid)
                        .map(|player| party_formation_scale(player.party_mode))
                        .unwrap_or(1.0)
                } else {
                    1.0
                };
                let slot = if both_players {
                    let roster = &self.world_state.party_player_guids;
                    roster
                        .iter()
                        .copied()
                        .filter(|guid| *guid != leader_guid)
                        .position(|guid| guid == actor_guid)
                        .unwrap_or(0) as u32
                } else {
                    0
                };
                if let Some(destination) = party_formation_destination(
                    actor_position,
                    leader_position,
                    slot,
                    formation_scale,
                    actor_radius,
                    leader_radius,
                ) {
                    self.actor_mesmerized_destinations
                        .insert(actor_guid, destination);
                } else {
                    self.actor_mesmerized_destinations.remove(&actor_guid);
                }
            }

            let Some(destination) = self.actor_mesmerized_destinations.get(&actor_guid).copied()
            else {
                continue;
            };
            let Some((session_index, thing_handle, thing_index, render_actor_position)) =
                self.actor_render_position(actor_guid)
            else {
                continue;
            };
            let delta =
                glam::Vec3::from_array(destination) - glam::Vec3::from_array(render_actor_position);
            let planar_distance = glam::Vec2::new(delta.x, delta.y).length();
            if !planar_distance.is_finite() || planar_distance <= 1.0 {
                self.actor_mesmerized_destinations.remove(&actor_guid);
                continue;
            }
            let base_speed = if profile.walk_speed.is_finite() && profile.walk_speed > 0.0 {
                profile.walk_speed
            } else {
                NPC_CHASE_SPEED
            };
            let speed = base_speed * self.actor_move_speed_multiplier(actor_guid);
            let step = (speed * dt.clamp(0.0, 0.05)).min(planar_distance);
            if !step.is_finite() || step <= 0.0001 {
                continue;
            }
            let scale = step / planar_distance;
            let desired_to = [
                render_actor_position[0] + delta.x * scale,
                render_actor_position[1] + delta.y * scale,
                render_actor_position[2],
            ];
            if self
                .walker_dynamic_blocker_at(actor_guid, render_actor_position, desired_to)
                .is_some()
            {
                // The walker reports AI event 7 only for a dynamic thing hit.
                // Keep the walk motion active but do not translate this frame.
                moving_actors.insert(actor_guid);
                self.broadcast_party_walker_collision_event(actor_guid, now);
                continue;
            }
            let to = self.resolve_actor_ground_move(
                actor_guid,
                render_actor_position,
                desired_to,
                destination,
                collision,
            );
            if interaction_distance(render_actor_position, to) <= 0.0001 {
                continue;
            }
            if let Some(orientation) = self.walk_orientation(actor_guid, render_actor_position, to)
            {
                let key = (session_index, thing_handle);
                let from_orientation = self
                    .render_orientations
                    .get(&key)
                    .copied()
                    .unwrap_or([0.0; 3]);
                let rotation_degrees = [
                    angle_delta_degrees(from_orientation[0], orientation[0]),
                    angle_delta_degrees(from_orientation[1], orientation[1]),
                    angle_delta_degrees(from_orientation[2], orientation[2]),
                ];
                self.render_orientations.insert(key, orientation);
                self.seed_thing_orientation(actor_guid, orientation);
                if rotation_degrees.iter().any(|value| value.abs() > 0.0001) {
                    updates.push(ScriptRenderUpdate::RotatePivot {
                        thing_index,
                        thing_handle,
                        pivot: render_actor_position,
                        rotation_degrees,
                    });
                }
            }
            moving_actors.insert(actor_guid);
            self.render_positions
                .insert((session_index, thing_handle), to);
            self.seed_thing_position(actor_guid, to);
            updates.push(ScriptRenderUpdate::Translate {
                thing_index,
                thing_handle,
                from: render_actor_position,
                to,
            });
        }

        let previous = std::mem::take(&mut self.mesmerized_locomotion);
        let motion_updates = self.sync_chase_locomotion(&previous, &moving_actors);
        self.mesmerized_locomotion = moving_actors;
        ChaseTick {
            render_updates: updates,
            motion_updates,
        }
    }

    /// Breaks the spell on a mesmerized actor before its time.
    pub(crate) fn end_actor_mesmerize(&mut self, actor_guid: i32, effects: &mut ScriptEffects) {
        let effect_guid = self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .actor_effect_guid_for_type(actor_guid, 0x17, 0)
        });
        if let Some(effect_guid) = effect_guid {
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorRemoveEffect {
                    actor_guid,
                    effect_guid,
                    effect_name: None,
                });
            self.seed_actor_effect_removed(actor_guid, effect_guid, None);
            effects.new_world_commands += 1;
        }
        self.restore_actor_from_mesmerized(actor_guid);
        if let Some(effect_guid) = effect_guid {
            self.dispatch_actor_effect_ended(actor_guid, effect_guid, None, 2, effects, 1);
        }
    }

    pub(crate) fn restore_actor_from_mesmerized(&mut self, actor_guid: i32) {
        let Some(current_mode) = self
            .world_state
            .actor(actor_guid)
            .and_then(|actor| actor.ai_mode_raw)
        else {
            return;
        };
        let previous_mode = self
            .actor_ai_profiles
            .get(&actor_guid)
            .map(|profile| profile.initial_mode_raw)
            .unwrap_or(AI_MODE_RAW_DONOTHING);
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                actor_guid,
                target_guid: 0,
            });
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                actor_guid,
                old_mode: Some(current_mode),
                new_mode: previous_mode,
            });
        self.seed_actor_target(actor_guid, 0);
        self.seed_actor_ai_mode(actor_guid, Some(previous_mode));
        self.set_ai_update_deadline(
            actor_guid,
            re_core::clock::now() + Duration::from_millis(100),
        );
        self.actor_mesmerized_destinations.remove(&actor_guid);
        self.actor_next_mesmerized_at.remove(&actor_guid);
        self.actor_nav_paths.remove(&actor_guid);
    }

    pub fn advance_frenzied_targets(
        &mut self,
        collision: Option<&crate::WorldCollisionMesh>,
        swinging_actors: &BTreeSet<i32>,
        discipline_casting_actors: &BTreeSet<i32>,
    ) -> FrenziedTick {
        let now = re_core::clock::now();
        let frenzied_guids = self
            .world_state
            .actors
            .values()
            .filter(|actor| actor.ai_mode_raw == Some(AI_MODE_RAW_FRENZIED))
            .map(|actor| actor.guid)
            .collect::<BTreeSet<_>>();
        self.actor_next_frenzied_at
            .retain(|actor_guid, _| frenzied_guids.contains(actor_guid));
        let mut tick = FrenziedTick::default();

        for actor_guid in frenzied_guids {
            if self
                .actor_next_frenzied_at
                .get(&actor_guid)
                .is_some_and(|next| now < *next)
            {
                continue;
            }
            if !self.ai_dispatch_update_allowed_in_world(actor_guid, collision) {
                continue;
            }
            self.actor_next_frenzied_at
                .insert(actor_guid, now + Duration::from_millis(2000));
            if self.actor_action_permission(actor_guid) == ActorActionPermission::Blocked {
                continue;
            }
            let Some(actor_position) = self.actor_position(actor_guid) else {
                continue;
            };
            let mut nearest = None::<(i32, f32)>;
            let candidate_guids = self
                .world_state
                .actors
                .values()
                .filter(|target| target.ai_mode_raw.is_some())
                .map(|target| target.guid)
                .collect::<Vec<_>>();
            for target_guid in candidate_guids {
                if target_guid == actor_guid {
                    continue;
                }
                let Some(target_position) = self.actor_position(target_guid) else {
                    continue;
                };
                let distance = interaction_distance(actor_position, target_position);
                if !distance.is_finite() || distance > 500.0 {
                    continue;
                }
                if !self.possessing_target_visible(
                    actor_guid,
                    target_guid,
                    actor_position,
                    target_position,
                    collision,
                    swinging_actors,
                    discipline_casting_actors,
                ) {
                    continue;
                }
                if nearest.is_none_or(|(_, best_distance)| distance < best_distance) {
                    nearest = Some((target_guid, distance));
                }
            }
            let Some((target_guid, _)) = nearest else {
                continue;
            };

            // The target is set before the 90% damage-discipline roll. The fallback
            // attack, including attackAlt RNG, happens only when the discipline path
            // does not start.
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                    actor_guid,
                    target_guid,
                });
            self.seed_actor_target(actor_guid, target_guid);
            tick.effects.new_world_commands += 1;

            let try_damage_discipline = self.game_random.next_unit() <= 0.9;
            if try_damage_discipline
                && let Some((source_session_index, metadata)) =
                    self.actor_ai_discipline_cast_metadata_of_type(actor_guid, 6)
            {
                tick.discipline_requests.push(TargetedDisciplineRequest {
                    source_session_index,
                    actor_guid,
                    target_guid,
                    metadata,
                });
                continue;
            }
            let attack_mode = self.ai_attack_mode(actor_guid);
            self.set_actor_attack_target(
                actor_guid,
                target_guid,
                attack_mode,
                &mut tick.effects,
                0,
            );
        }
        tick
    }

    pub fn advance_dazed_locomotion(
        &mut self,
        dt: f32,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> ChaseTick {
        let now = re_core::clock::now();
        let actor_guids = self
            .world_state
            .actors
            .values()
            .filter(|actor| actor.ai_mode_raw == Some(AI_MODE_RAW_DAZED))
            .map(|actor| actor.guid)
            .collect::<BTreeSet<_>>();
        self.actor_dazed_destinations
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));
        self.actor_next_dazed_at
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));

        let mut updates = Vec::new();
        let mut moving_actors = BTreeSet::new();
        for actor_guid in actor_guids {
            let Some(profile) = self.actor_ai_profiles.get(&actor_guid).cloned() else {
                continue;
            };
            let Some(actor_position) = self.actor_position(actor_guid) else {
                continue;
            };

            let decision_due = self
                .actor_next_dazed_at
                .get(&actor_guid)
                .is_none_or(|next| now >= *next);
            // One still walking thinks of nowhere else.
            if decision_due
                && !self.actor_dazed_destinations.contains_key(&actor_guid)
                && self.ai_dispatch_update_allowed_in_world(actor_guid, collision)
            {
                self.actor_next_dazed_at
                    .insert(actor_guid, now + Duration::from_millis(500));
                if self.actor_action_permission(actor_guid) == ActorActionPermission::Blocked {
                    continue;
                }
                let mut destination = self
                    .game_random
                    .with_mut(|random| dazed_destination(actor_position, random));
                if let (Some(candidate), Some(collision)) = (destination, collision) {
                    destination = self
                        .ground_surface_below(actor_guid, candidate, collision)
                        .map(|floor| [candidate[0], candidate[1], floor.z]);
                }
                if let Some(destination) = destination {
                    self.actor_dazed_destinations
                        .insert(actor_guid, destination);
                } else {
                    self.actor_dazed_destinations.remove(&actor_guid);
                    self.actor_next_dazed_at
                        .insert(actor_guid, now + Duration::from_millis(200));
                }
            }

            let Some(destination) = self.actor_dazed_destinations.get(&actor_guid).copied() else {
                continue;
            };
            let Some((session_index, thing_handle, thing_index, render_actor_position)) =
                self.actor_render_position(actor_guid)
            else {
                continue;
            };
            let actor_position = render_actor_position;
            let delta =
                glam::Vec3::from_array(destination) - glam::Vec3::from_array(actor_position);
            let planar_distance = glam::Vec2::new(delta.x, delta.y).length();
            if !planar_distance.is_finite() || planar_distance <= 1.0 {
                self.actor_dazed_destinations.remove(&actor_guid);
                continue;
            }
            let base_speed = if profile.walk_speed.is_finite() && profile.walk_speed > 0.0 {
                profile.walk_speed
            } else {
                NPC_CHASE_SPEED
            };
            let speed = base_speed * self.actor_move_speed_multiplier(actor_guid);
            let step = (speed * dt.clamp(0.0, 0.05)).min(planar_distance);
            if !step.is_finite() || step <= 0.0001 {
                continue;
            }
            let scale = step / planar_distance;
            let desired_to = [
                actor_position[0] + delta.x * scale,
                actor_position[1] + delta.y * scale,
                actor_position[2],
            ];
            let to = self.resolve_actor_ground_move(
                actor_guid,
                actor_position,
                desired_to,
                destination,
                collision,
            );
            if interaction_distance(actor_position, to) <= 0.0001 {
                continue;
            }
            if let Some(orientation) = self.walk_orientation(actor_guid, actor_position, to) {
                let key = (session_index, thing_handle);
                let from_orientation = self
                    .render_orientations
                    .get(&key)
                    .copied()
                    .unwrap_or([0.0; 3]);
                let rotation_degrees = [
                    angle_delta_degrees(from_orientation[0], orientation[0]),
                    angle_delta_degrees(from_orientation[1], orientation[1]),
                    angle_delta_degrees(from_orientation[2], orientation[2]),
                ];
                self.render_orientations.insert(key, orientation);
                self.seed_thing_orientation(actor_guid, orientation);
                if rotation_degrees.iter().any(|value| value.abs() > 0.0001) {
                    updates.push(ScriptRenderUpdate::RotatePivot {
                        thing_index,
                        thing_handle,
                        pivot: actor_position,
                        rotation_degrees,
                    });
                }
            }
            moving_actors.insert(actor_guid);
            self.render_positions
                .insert((session_index, thing_handle), to);
            self.seed_thing_position(actor_guid, to);
            updates.push(ScriptRenderUpdate::Translate {
                thing_index,
                thing_handle,
                from: actor_position,
                to,
            });
        }

        let previous = std::mem::take(&mut self.dazed_locomotion);
        let motion_updates = self.sync_chase_locomotion(&previous, &moving_actors);
        self.dazed_locomotion = moving_actors;
        ChaseTick {
            render_updates: updates,
            motion_updates,
        }
    }

    /// Has frightened actors run from what they fear.
    pub fn advance_afraid_locomotion(
        &mut self,
        dt: f32,
        collision: Option<&crate::WorldCollisionMesh>,
        swinging_actors: &BTreeSet<i32>,
        discipline_casting_actors: &BTreeSet<i32>,
    ) -> AfraidTick {
        let now = re_core::clock::now();
        let actor_guids = self
            .world_state
            .actors
            .values()
            .filter(|actor| actor.ai_mode_raw == Some(AI_MODE_RAW_AFRAID))
            .map(|actor| actor.guid)
            .collect::<BTreeSet<_>>();
        self.actor_afraid_destinations
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));
        self.actor_next_afraid_at
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));
        self.actor_next_afraid_alert_at
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));
        self.actor_next_afraid_foley_at
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));
        self.actor_afraid_previous_mode
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));

        let mut updates = Vec::new();
        let mut cries = Vec::new();
        let mut moving_actors = BTreeSet::new();
        for actor_guid in actor_guids {
            let decision_due = self
                .actor_next_afraid_at
                .get(&actor_guid)
                .is_none_or(|next| now >= *next);
            if decision_due && self.ai_dispatch_update_allowed_in_world(actor_guid, collision) {
                self.decide_afraid_actor(
                    actor_guid,
                    now,
                    collision,
                    swinging_actors,
                    discipline_casting_actors,
                    &mut updates,
                    &mut cries,
                );
            }

            let Some(profile) = self.actor_ai_profiles.get(&actor_guid).cloned() else {
                continue;
            };
            let Some((session_index, thing_handle, thing_index, actor_position)) =
                self.actor_render_position(actor_guid)
            else {
                continue;
            };
            let Some(destination) = self.actor_afraid_destinations.get(&actor_guid).copied() else {
                continue;
            };
            let delta =
                glam::Vec3::from_array(destination) - glam::Vec3::from_array(actor_position);
            let planar_distance = glam::Vec2::new(delta.x, delta.y).length();
            if !planar_distance.is_finite() || planar_distance <= 1.0 {
                self.actor_afraid_destinations.remove(&actor_guid);
                continue;
            }
            let speed = profile.run_speed * self.actor_move_speed_multiplier(actor_guid);
            let step = (speed.max(0.0) * dt.clamp(0.0, 0.05)).min(planar_distance);
            if !step.is_finite() || step <= 0.0001 {
                self.actor_afraid_destinations.remove(&actor_guid);
                continue;
            }
            let scale = step / planar_distance;
            let desired_to = [
                actor_position[0] + delta.x * scale,
                actor_position[1] + delta.y * scale,
                actor_position[2],
            ];
            let to = self.resolve_actor_ground_move(
                actor_guid,
                actor_position,
                desired_to,
                destination,
                collision,
            );
            if interaction_distance(actor_position, to) <= 0.0001 {
                // Something is in the way: it stops, and picks another way to run.
                self.actor_afraid_destinations.remove(&actor_guid);
                self.actor_nav_paths.remove(&actor_guid);
                continue;
            }
            if let Some(orientation) = self.walk_orientation(actor_guid, actor_position, to) {
                updates.extend(self.turn_actor_render_update(
                    actor_guid,
                    (session_index, thing_handle),
                    thing_index,
                    actor_position,
                    orientation,
                ));
            }
            moving_actors.insert(actor_guid);
            self.render_positions
                .insert((session_index, thing_handle), to);
            self.seed_thing_position(actor_guid, to);
            updates.push(ScriptRenderUpdate::Translate {
                thing_index,
                thing_handle,
                from: actor_position,
                to,
            });
        }

        let previous = std::mem::take(&mut self.afraid_locomotion);
        let motion_updates =
            self.sync_npc_chase_locomotion(&previous, &moving_actors, &moving_actors);
        self.afraid_locomotion = moving_actors;
        AfraidTick {
            render_updates: updates,
            motion_updates,
            cries,
        }
    }

    /// Has a frightened actor decide what to do. One that no longer sees what it fears is over
    /// its fright. One that does may cry out, alarms those near it and picks somewhere to run,
    /// but only once it stands and is free to act.
    #[allow(clippy::too_many_arguments)]
    fn decide_afraid_actor(
        &mut self,
        actor_guid: i32,
        now: Instant,
        collision: Option<&crate::WorldCollisionMesh>,
        swinging_actors: &BTreeSet<i32>,
        discipline_casting_actors: &BTreeSet<i32>,
        updates: &mut Vec<ScriptRenderUpdate>,
        cries: &mut Vec<i32>,
    ) {
        self.actor_next_afraid_at
            .insert(actor_guid, now + AFRAID_DECISION_INTERVAL);
        if self.actor_afraid_destinations.contains_key(&actor_guid)
            || self.has_active_actor_move_animation(actor_guid)
            || self.actor_is_busy(actor_guid, now)
        {
            return;
        }
        let Some(actor_position) = self.actor_position(actor_guid) else {
            return;
        };
        let threat = self
            .world_state
            .actor(actor_guid)
            .and_then(|actor| actor.target_guid)
            .filter(|guid| *guid != 0 && self.world_state.actor(*guid).is_some())
            .and_then(|guid| Some((guid, self.actor_position(guid)?)));
        let seen_at = threat
            .filter(|&(threat_guid, threat_position)| {
                self.possessing_target_visible(
                    actor_guid,
                    threat_guid,
                    actor_position,
                    threat_position,
                    collision,
                    swinging_actors,
                    discipline_casting_actors,
                )
            })
            .map(|(_, threat_position)| threat_position);
        let Some(threat_position) = seen_at else {
            updates.extend(self.restore_actor_from_ai_effect(actor_guid, AI_MODE_RAW_AFRAID, now));
            return;
        };

        let cry_due = self
            .actor_next_afraid_foley_at
            .get(&actor_guid)
            .is_none_or(|next| now >= *next);
        if cry_due {
            let cries_out = self.game_random.next_unit() < 0.5;
            if cries_out {
                cries.push(actor_guid);
            }
            let silence = if cries_out { 5000 } else { 1000 };
            self.actor_next_afraid_foley_at
                .insert(actor_guid, now + Duration::from_millis(silence));
        }
        let alert_due = self
            .actor_next_afraid_alert_at
            .get(&actor_guid)
            .is_none_or(|next| now >= *next);
        if alert_due {
            let _ = self.apply_ai_panic_alert_event(actor_guid, NPC_AFRAID_ALERT_RADIUS);
            self.actor_next_afraid_alert_at
                .insert(actor_guid, now + Duration::from_millis(1000));
        }

        let mut destination = self
            .game_random
            .with_mut(|random| afraid_destination(actor_position, threat_position, random));
        if let Some(collision) = collision {
            let Some(floor) = self.ground_surface_below(actor_guid, destination, collision) else {
                // Nowhere to stand over there, so it looks for another way at once.
                self.actor_next_afraid_at
                    .insert(actor_guid, now + AFRAID_RETRY_INTERVAL);
                return;
            };
            destination[2] = floor.z;
        }
        if !self.walk_destination_taken(actor_guid, destination) {
            self.actor_nav_paths.remove(&actor_guid);
            self.actor_afraid_destinations
                .insert(actor_guid, destination);
        }
    }

    pub fn advance_possessing_state(
        &mut self,
        now: Instant,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> Vec<ActorMotionUpdate> {
        const POSSESSING_TARGET_MOTION: i32 = 0x1c;

        let actor_guids = self
            .world_state
            .actors
            .values()
            .filter(|actor| actor.ai_mode_raw == Some(AI_MODE_RAW_POSSESSING))
            .map(|actor| actor.guid)
            .collect::<BTreeSet<_>>();
        self.actor_next_possessing_at
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));

        let mut motion_updates = Vec::new();
        for actor_guid in actor_guids {
            if self
                .actor_next_possessing_at
                .get(&actor_guid)
                .is_some_and(|next| now < *next)
            {
                continue;
            }
            if !self.ai_dispatch_update_allowed_in_world(actor_guid, collision) {
                continue;
            }
            self.actor_next_possessing_at
                .insert(actor_guid, now + Duration::from_millis(200));

            let Some(profile) = self.actor_ai_profiles.get(&actor_guid) else {
                continue;
            };
            let low_blood_percent = profile.low_blood_percent;
            let Some((_, _, current_resource, max_resource)) =
                self.actor_resource_state(actor_guid)
            else {
                continue;
            };
            let party_mode = self
                .world_state
                .players
                .get(&actor_guid)
                .filter(|player| player.in_party)
                .map(|player| player.party_mode);
            if !possessing_resource_threshold(
                current_resource,
                max_resource,
                low_blood_percent,
                party_mode,
            ) {
                continue;
            }
            let Some(target_guid) = self
                .world_state
                .actor(actor_guid)
                .and_then(|actor| actor.target_guid)
                .filter(|target_guid| *target_guid != 0)
            else {
                continue;
            };
            if self.world_state.thing(target_guid).is_none()
                && self.world_state.actor(target_guid).is_none()
            {
                continue;
            }
            if self.play_actor_motion_set_mode(target_guid, POSSESSING_TARGET_MOTION, true, 1.0) {
                motion_updates.push(ActorMotionUpdate {
                    actor_guid: target_guid,
                    motion_mode: POSSESSING_TARGET_MOTION,
                    speed: 1.0,
                });
            }
        }
        motion_updates
    }

    pub(crate) fn possessing_target_visible(
        &self,
        actor_guid: i32,
        target_guid: i32,
        actor_position: [f32; 3],
        target_position: [f32; 3],
        collision: Option<&crate::WorldCollisionMesh>,
        swinging_actors: &BTreeSet<i32>,
        discipline_casting_actors: &BTreeSet<i32>,
    ) -> bool {
        let Some(profile) = self.actor_ai_profiles.get(&actor_guid) else {
            return false;
        };
        let search_distance = if profile.search_distance.is_finite() {
            profile.search_distance.max(0.0)
        } else {
            0.0
        };
        if interaction_distance(actor_position, target_position) > search_distance {
            return false;
        }
        if self
            .world_state
            .actor(target_guid)
            .is_some_and(|target| target.flags & THING_AF_DEAD != 0)
        {
            return false;
        }
        let target_visibility = actor_effective_visibility(
            self.actor_additive_effect_type_value(target_guid, EFFECT_TYPE_HIDE, 0)
                .unwrap_or(0.0),
            swinging_actors.contains(&target_guid),
            discipline_casting_actors.contains(&target_guid),
            self.actor_has_active_movement(target_guid),
        );
        let actor_sense = self
            .actor_additive_effect_type_value(actor_guid, EFFECT_TYPE_SENSE, 0)
            .unwrap_or(0.0);
        if actor_perception_blocks_target(actor_sense, target_visibility as f32) {
            return false;
        }
        !collision.is_some_and(|collision| {
            !self.actor_in_sight(
                actor_guid,
                actor_position,
                target_guid,
                target_position,
                collision,
            )
        })
    }

    pub(crate) fn mesmerized_target_visible(
        &self,
        actor_guid: i32,
        target_guid: i32,
        actor_position: [f32; 3],
        target_position: [f32; 3],
        collision: Option<&crate::WorldCollisionMesh>,
        swinging_actors: &BTreeSet<i32>,
        discipline_casting_actors: &BTreeSet<i32>,
    ) -> bool {
        // Unlike the possessing/frenzy variant, mesmerized validation has no
        // SearchDistance limit.
        let Some(target) = self.world_state.actor(target_guid) else {
            return false;
        };
        if target.flags & THING_AF_DEAD != 0 {
            return false;
        }
        let target_visibility = actor_effective_visibility(
            self.actor_additive_effect_type_value(target_guid, EFFECT_TYPE_HIDE, 0)
                .unwrap_or(0.0),
            swinging_actors.contains(&target_guid),
            discipline_casting_actors.contains(&target_guid),
            self.actor_has_active_movement(target_guid),
        );
        let actor_sense = self
            .actor_additive_effect_type_value(actor_guid, EFFECT_TYPE_SENSE, 0)
            .unwrap_or(0.0);
        if actor_perception_blocks_target(actor_sense, target_visibility as f32) {
            return false;
        }
        !collision.is_some_and(|collision| {
            !self.actor_in_sight(
                actor_guid,
                actor_position,
                target_guid,
                target_position,
                collision,
            )
        })
    }

    pub(crate) fn apply_afraid_transition(
        &mut self,
        actor_guid: i32,
        threat_guid: i32,
        now: Instant,
        force: bool,
        effects: &mut ScriptEffects,
    ) -> bool {
        let Some(actor) = self.world_state.actor(actor_guid).cloned() else {
            return false;
        };
        let profile = self.actor_ai_profiles.get(&actor_guid).cloned();
        let current_mode = actor.ai_mode_raw.unwrap_or_else(|| {
            profile
                .as_ref()
                .map(|profile| profile.initial_mode_raw)
                .unwrap_or(AI_MODE_RAW_DONOTHING)
        });
        let mind_flags = profile
            .as_ref()
            .map(|profile| profile.mind_flags)
            .unwrap_or(actor.mind_flags as u32);
        if !force
            && (actor.ai_mode_locked
                || mind_flags & 1 != 0
                || matches!(
                    current_mode,
                    AI_MODE_RAW_FRENZIED | AI_MODE_RAW_MESMERIZED | AI_MODE_RAW_DAZED
                ))
        {
            return false;
        }

        // It stops wherever it was going. The walk changes hands, so that the next fleeing step
        // has it stand unless it runs by then.
        let was_walking = [
            &mut self.npc_chase_locomotion,
            &mut self.party_chase_locomotion,
            &mut self.party_follow_locomotion,
            &mut self.pet_locomotion,
            &mut self.mesmerized_locomotion,
            &mut self.dazed_locomotion,
            &mut self.pedwander_locomotion,
            &mut self.pedfly_locomotion,
            &mut self.send_to_pos_locomotion,
        ]
        .into_iter()
        .fold(false, |walking, locomotion| {
            locomotion.remove(&actor_guid) || walking
        });
        if was_walking {
            self.afraid_locomotion.insert(actor_guid);
        }
        self.halt_actor_walk(actor_guid);

        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                actor_guid,
                target_guid: threat_guid,
            });
        self.seed_actor_target(actor_guid, threat_guid);
        effects.new_world_commands += 1;
        if current_mode != AI_MODE_RAW_AFRAID {
            self.actor_afraid_previous_mode
                .insert(actor_guid, current_mode);
        }
        let first_update = now + Duration::from_millis(100);
        self.actor_next_afraid_at.insert(actor_guid, first_update);
        self.actor_next_afraid_alert_at
            .insert(actor_guid, first_update);
        self.actor_next_afraid_foley_at
            .insert(actor_guid, now + Duration::from_millis(1000));
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                actor_guid,
                old_mode: Some(current_mode),
                new_mode: AI_MODE_RAW_AFRAID,
            });
        self.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_AFRAID));
        effects.new_world_commands += 1;
        true
    }

    pub(crate) fn apply_ai_panic_alert_event(
        &mut self,
        sender_guid: i32,
        radius: f32,
    ) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        let Some(sender) = self.world_state.actor(sender_guid).cloned() else {
            return effects;
        };
        let Some(threat_guid) = sender.target_guid.filter(|guid| *guid != 0) else {
            return effects;
        };
        let threat_type = self
            .thing_game_types
            .get(&threat_guid)
            .copied()
            .or_else(|| {
                if self.world_state.players.contains_key(&threat_guid) {
                    Some(THING_TYPE_PLAYER)
                } else if self.world_state.actors.contains_key(&threat_guid) {
                    Some(THING_TYPE_ACTOR)
                } else {
                    None
                }
            });
        if !matches!(threat_type, Some(THING_TYPE_ACTOR | THING_TYPE_PLAYER)) {
            return effects;
        }
        let sender_type = self
            .thing_game_types
            .get(&sender_guid)
            .copied()
            .or_else(|| {
                if self.world_state.players.contains_key(&sender_guid) {
                    Some(THING_TYPE_PLAYER)
                } else if self.world_state.actors.contains_key(&sender_guid) {
                    Some(THING_TYPE_ACTOR)
                } else {
                    None
                }
            });
        let sender_search_style = self
            .actor_ai_profiles
            .get(&sender_guid)
            .map(|profile| profile.search_style);
        if sender_type != Some(THING_TYPE_PLAYER) && sender_search_style != Some(1) {
            return effects;
        }
        let Some(sender_position) = self.actor_position(sender_guid) else {
            return effects;
        };
        let candidate_guids = self
            .actor_ai_profiles
            .keys()
            .chain(self.world_state.players.keys())
            .copied()
            .collect::<BTreeSet<_>>();
        for actor_guid in candidate_guids {
            if actor_guid == sender_guid {
                continue;
            }
            let Some(position) = self.actor_position(actor_guid) else {
                continue;
            };
            if interaction_distance(sender_position, position) > radius {
                continue;
            }
            let Some(actor) = self.world_state.actor(actor_guid).cloned() else {
                continue;
            };
            if actor.target_guid.is_some() {
                continue;
            }
            let profile = self.actor_ai_profiles.get(&actor_guid).cloned();
            let base_mode = profile
                .as_ref()
                .map(|profile| profile.initial_mode_raw)
                .unwrap_or_else(|| {
                    if self.world_state.players.contains_key(&actor_guid) {
                        AI_MODE_RAW_PARTY
                    } else {
                        actor.ai_mode_raw.unwrap_or(AI_MODE_RAW_DONOTHING)
                    }
                });
            if profile
                .as_ref()
                .is_some_and(|profile| profile.search_style == 1)
                && self.ai_main_flags() & AIMAIN_FLAG_BLOCK_EVENT_REACTION == 0
            {
                let current_mode = actor.ai_mode_raw.unwrap_or(base_mode);
                self.world_state
                    .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                        actor_guid,
                        target_guid: threat_guid,
                    });
                self.seed_actor_target(actor_guid, threat_guid);
                self.world_state
                    .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                        actor_guid,
                        old_mode: Some(current_mode),
                        new_mode: AI_MODE_RAW_ENEMY,
                    });
                self.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_ENEMY));
                effects.new_world_commands += 2;
            } else if base_mode == AI_MODE_RAW_PEDWANDER {
                self.apply_afraid_transition(
                    actor_guid,
                    threat_guid,
                    re_core::clock::now(),
                    false,
                    &mut effects,
                );
            }
        }
        effects
    }

    pub(crate) fn seed_actor_ai_possessed(&mut self, actor_guid: i32, possessed: bool) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_actor_ai_possessed(actor_guid, possessed);
        }
    }
}
