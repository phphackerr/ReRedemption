//! Pet AI.

use super::*;

impl GameRuntime {
    pub fn advance_pet_self_preservation(
        &mut self,
        now: Instant,
        discipline_casting_actors: &BTreeSet<i32>,
    ) -> Vec<PartyDisciplineRequest> {
        let actor_guids = self
            .world_state
            .actors
            .values()
            .filter(|actor| actor.ai_mode_raw == Some(AI_MODE_RAW_PET))
            .map(|actor| actor.guid)
            .collect::<Vec<_>>();
        let mut requests = Vec::new();
        for actor_guid in actor_guids {
            if !self.ai_dispatch_update_allowed_in_world(actor_guid, None) {
                continue;
            }
            if self
                .actor_next_pet_at
                .get(&actor_guid)
                .is_some_and(|next| now < *next)
                || discipline_casting_actors.contains(&actor_guid)
            {
                continue;
            }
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
            if self
                .actor_next_ai_support_at
                .get(&actor_guid)
                .is_some_and(|next| now < *next)
            {
                continue;
            }
            let Some((source_session_index, metadata)) =
                self.actor_ai_discipline_cast_metadata_of_type(actor_guid, 1)
            else {
                continue;
            };
            if metadata.resource_sufficient == Some(false) {
                continue;
            }

            // The PET update tries a discipline before the follow helper. A
            // successful discipline action returns from the PET update, so consume
            // the same 1000ms mode deadline and discard the current follow order for
            // this update.
            self.actor_next_pet_at
                .insert(actor_guid, now + Duration::from_millis(1000));
            self.actor_pet_destinations.remove(&actor_guid);
            self.actor_nav_paths.remove(&actor_guid);
            requests.push(PartyDisciplineRequest {
                source_session_index,
                actor_guid,
                metadata,
            });
        }
        requests
    }

    pub(crate) fn pet_master_guid(&self, pet_guid: i32) -> Option<i32> {
        self.actor_pet_master_guids
            .get(&pet_guid)
            .copied()
            .or_else(|| {
                self.world_state
                    .thing(pet_guid)
                    .and_then(|thing| thing.owner_guid)
            })
            .filter(|master_guid| *master_guid != 0 && *master_guid != pet_guid)
    }

    pub(crate) fn sync_pet_slots_to_hosts(&mut self, master_guid: i32) {
        let slots = self
            .actor_pet_master_slots
            .get(&master_guid)
            .copied()
            .unwrap_or([0; 4]);
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_actor_pet_slots(master_guid, slots);
        }
    }

    pub(crate) fn pet_effect_start_allowed(
        &self,
        pet_guid: i32,
        effect_type: Option<(u32, u32)>,
        master_guid: i32,
    ) -> bool {
        if effect_type != Some((0x1b, 0))
            || pet_guid == 0
            || master_guid == 0
            || !self.effect_creator_is_actor_or_player(master_guid)
        {
            return false;
        }
        self.world_state
            .actor(pet_guid)
            .is_some_and(|actor| actor.ai_mode_raw.is_some())
            && self
                .world_state
                .actor(master_guid)
                .is_some_and(|actor| actor.ai_mode_raw.is_some())
    }

    pub(crate) fn apply_pet_effect_started(
        &mut self,
        pet_guid: i32,
        effect_guid: i32,
        effect_type: Option<(u32, u32)>,
        master_guid: i32,
        now: Instant,
    ) {
        if effect_guid == 0 || !self.pet_effect_start_allowed(pet_guid, effect_type, master_guid) {
            return;
        }

        let slot_index = {
            let slots = self
                .actor_pet_master_slots
                .entry(master_guid)
                .or_insert([0; 4]);
            let Some(slot_index) = slots.iter().position(|pet| *pet == 0) else {
                return;
            };
            slots[slot_index] = pet_guid;
            slot_index
        };
        debug_assert!(slot_index < 4);
        self.sync_pet_slots_to_hosts(master_guid);

        let Some(old_mode) = self
            .world_state
            .actor(pet_guid)
            .and_then(|actor| actor.ai_mode_raw)
        else {
            return;
        };
        let inherited_target = self
            .world_state
            .actor(master_guid)
            .and_then(|actor| actor.target_guid)
            .filter(|guid| *guid != 0);

        self.actor_pet_master_guids.insert(pet_guid, master_guid);
        self.actor_pet_linked_flags.insert(pet_guid);
        self.actor_pet_effects.insert(
            effect_guid,
            PetEffectState {
                master_guid,
                pet_guid,
            },
        );
        if self
            .world_state
            .actor(pet_guid)
            .is_some_and(|actor| actor.flags & 0x1000 != 0)
        {
            let new_render_flags = self
                .world_state
                .thing(pet_guid)
                .map(|thing| thing.render_flags | 1)
                .unwrap_or(1);
            if let Some(thing) = self.world_state.things.get_mut(&pet_guid) {
                thing.render_flags = new_render_flags;
            }
            self.seed_thing_render_flags(pet_guid, new_render_flags);
        }
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                actor_guid: pet_guid,
                old_mode: Some(old_mode),
                new_mode: AI_MODE_RAW_PET,
            });
        self.seed_actor_ai_mode(pet_guid, Some(AI_MODE_RAW_PET));
        self.set_ai_update_deadline(pet_guid, now + Duration::from_millis(100));
        self.actor_pet_destinations.remove(&pet_guid);
        self.actor_nav_paths.remove(&pet_guid);
        if let Some(target_guid) = inherited_target {
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                    actor_guid: pet_guid,
                    target_guid,
                });
            self.seed_actor_target(pet_guid, target_guid);
        }
    }

    pub(crate) fn apply_pet_effect_ended(&mut self, effect_guid: i32, now: Instant) {
        let Some(state) = self.actor_pet_effects.remove(&effect_guid) else {
            return;
        };
        if let Some(slots) = self.actor_pet_master_slots.get_mut(&state.master_guid)
            && let Some(slot_index) = slots.iter().position(|pet| *pet == state.pet_guid)
        {
            slots[slot_index] = 0;
        }
        self.sync_pet_slots_to_hosts(state.master_guid);

        self.unlink_pet_from_master(state.pet_guid, state.master_guid, now);
    }

    pub(crate) fn unlink_pet_from_master(&mut self, pet_guid: i32, master_guid: i32, now: Instant) {
        if self.actor_pet_master_guids.get(&pet_guid).copied() != Some(master_guid) {
            return;
        }
        self.actor_pet_master_guids.remove(&pet_guid);

        let Some(actor) = self.world_state.actor(pet_guid).cloned() else {
            return;
        };
        let Some(current_mode) = actor.ai_mode_raw else {
            return;
        };
        if actor.flags & 0x1000 != 0 {
            // This branch intentionally keeps the AiState lock bit 2 set and forces
            // AFRAID regardless of normal immunity or mode-lock gates.
            self.actor_corpse_target_until
                .insert(pet_guid, now + Duration::from_millis(5000));
            let mut ignored_effects = ScriptEffects::default();
            self.apply_afraid_transition(pet_guid, master_guid, now, true, &mut ignored_effects);
            return;
        }

        self.actor_pet_linked_flags.remove(&pet_guid);
        let base_mode = self
            .actor_ai_profiles
            .get(&pet_guid)
            .map(|profile| profile.initial_mode_raw)
            .unwrap_or(AI_MODE_RAW_DONOTHING);
        self.clear_actor_combat_target(pet_guid);
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                actor_guid: pet_guid,
                old_mode: Some(current_mode),
                new_mode: base_mode,
            });
        self.seed_actor_ai_mode(pet_guid, Some(base_mode));
        self.set_ai_update_deadline(pet_guid, now + Duration::from_millis(100));
        self.actor_pet_destinations.remove(&pet_guid);
        self.actor_nav_paths.remove(&pet_guid);
    }

    pub(crate) fn destroy_pet_master(&mut self, master_guid: i32, now: Instant) {
        let Some(slots) = self.actor_pet_master_slots.remove(&master_guid) else {
            return;
        };
        self.sync_pet_slots_to_hosts(master_guid);
        for pet_guid in slots.into_iter().filter(|pet_guid| *pet_guid != 0) {
            self.unlink_pet_from_master(pet_guid, master_guid, now);
        }
    }

    pub fn advance_pet_locomotion(
        &mut self,
        dt: f32,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> ChaseTick {
        let now = re_core::clock::now();
        let actor_guids = self
            .world_state
            .actors
            .values()
            .filter(|actor| actor.ai_mode_raw == Some(AI_MODE_RAW_PET))
            .map(|actor| actor.guid)
            .collect::<BTreeSet<_>>();
        self.actor_pet_destinations
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));
        self.actor_next_pet_at
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));

        let mut updates = Vec::new();
        let mut moving_actors = BTreeSet::new();
        for actor_guid in actor_guids {
            let combat_target_active = self.world_state.actor(actor_guid).is_some_and(|actor| {
                actor.target_guid.is_some()
                    || actor
                        .action_attack
                        .is_some_and(|action| action.target_guid != 0)
            });
            if combat_target_active {
                // The PET update runs the combat helper before follow. A validated
                // combat target is consumed by that helper through its approach/attack
                // states, so the PET update returns without calling the follow helper.
                // Invalid targets are pruned earlier in the frame and therefore still
                // fall through to follow here.
                self.actor_pet_destinations.remove(&actor_guid);
                self.actor_nav_paths.remove(&actor_guid);
                continue;
            }
            let Some(profile) = self.actor_ai_profiles.get(&actor_guid).cloned() else {
                continue;
            };
            let Some(master_guid) = self.pet_master_guid(actor_guid) else {
                self.actor_pet_destinations.remove(&actor_guid);
                continue;
            };
            let Some(actor_position) = self.actor_position(actor_guid) else {
                continue;
            };
            let Some(master_position) = self.actor_position(master_guid) else {
                self.actor_pet_destinations.remove(&actor_guid);
                continue;
            };

            let decision_due = self
                .actor_next_pet_at
                .get(&actor_guid)
                .is_none_or(|next| now >= *next);
            if decision_due && self.ai_dispatch_update_allowed_in_world(actor_guid, collision) {
                self.actor_next_pet_at
                    .insert(actor_guid, now + Duration::from_millis(1000));
                if self.actor_action_permission(actor_guid) == ActorActionPermission::Blocked {
                    continue;
                }
                let actor_radius = self.actor_collision_radius(actor_guid);
                let master_radius = self.actor_collision_radius(master_guid);
                if let Some(destination) = self.follow_formation_destination(
                    actor_guid,
                    actor_position,
                    master_position,
                    0,
                    1.0,
                    actor_radius,
                    master_radius,
                    collision,
                ) {
                    self.actor_pet_destinations.insert(actor_guid, destination);
                } else {
                    self.actor_pet_destinations.remove(&actor_guid);
                }
            }

            let Some(destination) = self.actor_pet_destinations.get(&actor_guid).copied() else {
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
                self.actor_pet_destinations.remove(&actor_guid);
                continue;
            }
            let requested_speed = profile.walk_speed;
            let base_speed = if requested_speed.is_finite() && requested_speed > 0.0 {
                requested_speed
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
            if let Some(orientation) = look_at_orientation_from_positions(render_actor_position, to)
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

        let previous = std::mem::take(&mut self.pet_locomotion);
        let motion_updates =
            self.sync_npc_chase_locomotion(&previous, &moving_actors, &BTreeSet::new());
        self.pet_locomotion = moving_actors;
        ChaseTick {
            render_updates: updates,
            motion_updates,
        }
    }
}
