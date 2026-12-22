//! Party members, current player and formation.

use super::*;

impl GameRuntime {
    /// The counter things made in the game take their guids from.
    pub fn thing_guid_counter(&self) -> Option<&crate::codex::host::GuidCounter> {
        self.sessions
            .first()
            .map(|layer| layer.session.script_runtime.host().thing_guids())
    }

    pub fn current_player_guid(&self) -> i32 {
        self.sessions
            .iter()
            .map(|session| session.session.script_runtime.host().current_player_guid())
            .find(|guid| *guid != 0)
            .or(self.world_state.sequence.current_player_guid)
            .or_else(|| {
                self.world_state
                    .party_player_guids
                    .iter()
                    .copied()
                    .find(|guid| *guid != 0)
            })
            .or_else(|| {
                self.world_state
                    .players
                    .keys()
                    .copied()
                    .find(|guid| *guid != 0)
            })
            .unwrap_or(0)
    }

    pub fn teleport_party_near_endpoint(
        &mut self,
        endpoint_guid: i32,
        fallback_player_guid: i32,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> Vec<ScriptRenderUpdate> {
        let mut party = self.world_state.party_player_guids.clone();
        if party.is_empty() && fallback_player_guid != 0 {
            party.push(fallback_player_guid);
        }
        party.sort_unstable();
        party.dedup();

        let mut updates = Vec::new();
        for actor_guid in party {
            let render_session = self
                .actor_render_position(actor_guid)
                .map(|(session_index, _, _, _)| session_index);
            let Some((position, _)) =
                self.move_near_candidate(actor_guid, endpoint_guid, 0.0, 3, collision)
            else {
                continue;
            };
            self.seed_thing_position(actor_guid, position);
            if let Some(session_index) = render_session
                && let Some(update) =
                    self.set_position_render_update(session_index, actor_guid, position)
            {
                updates.push(update);
            }
        }
        updates
    }

    pub(crate) fn follow_formation_destination(
        &self,
        actor_guid: i32,
        actor_position: [f32; 3],
        leader_position: [f32; 3],
        start_slot: u32,
        scale: f32,
        actor_radius: f32,
        leader_radius: f32,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> Option<[f32; 3]> {
        let first = party_formation_destination(
            actor_position,
            leader_position,
            start_slot,
            scale,
            actor_radius,
            leader_radius,
        )?;
        let Some(collision) = collision else {
            return Some(first);
        };
        let shape = actor_pick_shape_from_render_bounds(
            actor_position,
            self.actor_render_bounds.get(&actor_guid).copied(),
        );
        let radius = shape.radius.clamp(10.0, 24.0);
        let height = shape.height.clamp(48.0, 128.0);

        for offset in 0..6 {
            let slot = (start_slot + offset) % 6;
            let Some(candidate) = party_formation_destination(
                actor_position,
                leader_position,
                slot,
                scale,
                actor_radius,
                leader_radius,
            ) else {
                return None;
            };
            if collision.has_sector_topology()
                && collision
                    .find_containing_sector_with_hint(candidate, None)
                    .is_none()
            {
                // A failed sector lookup in the follow helper immediately falls back to
                // issuing the move at the leader.
                return Some(leader_position);
            }
            if !collision.blocks_capsule_at(candidate, radius, height) {
                return Some(candidate);
            }
        }
        None
    }

    pub(crate) fn apply_party_walker_collision_event(
        &mut self,
        actor_guid: i32,
        sender_guid: i32,
        now: Instant,
    ) -> bool {
        if actor_guid == 0 || sender_guid == 0 || actor_guid == sender_guid {
            return false;
        }
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return false;
        };
        let Some(sender) = self.world_state.actor(sender_guid) else {
            return false;
        };
        if !self.world_state.players.contains_key(&actor_guid)
            || !self
                .world_state
                .players
                .get(&sender_guid)
                .is_some_and(|player| player.in_party)
            || sender.ai_mode_raw != Some(AI_MODE_RAW_PARTY)
            || matches!(
                actor.ai_mode_raw,
                Some(AI_MODE_RAW_PEDFLY | AI_MODE_RAW_DAZED)
            )
        {
            return false;
        }

        self.actor_party_avoid_guid.insert(actor_guid, sender_guid);
        self.actor_next_party_follow_at
            .insert(actor_guid, now + Duration::from_millis(1));
        true
    }

    pub(crate) fn party_collision_escape_destination(
        &self,
        actor_guid: i32,
        actor_position: [f32; 3],
        other_position: [f32; 3],
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> Option<[f32; 3]> {
        let away = glam::Vec2::new(
            actor_position[0] - other_position[0],
            actor_position[1] - other_position[1],
        )
        .try_normalize()?;
        let shape = actor_pick_shape_from_render_bounds(
            actor_position,
            self.actor_render_bounds.get(&actor_guid).copied(),
        );
        let radius = shape.radius.clamp(10.0, 24.0);
        let height = shape.height.clamp(48.0, 128.0);

        for distance in [80.0f32, 40.0, 20.0] {
            let candidate = [
                actor_position[0] + away.x * distance,
                actor_position[1] + away.y * distance,
                actor_position[2],
            ];
            if let Some(collision) = collision {
                if collision.has_sector_topology()
                    && collision
                        .find_containing_sector_with_hint(candidate, None)
                        .is_none()
                {
                    continue;
                }
                if collision.blocks_capsule_at(candidate, radius, height) {
                    continue;
                }
            }
            return Some(candidate);
        }
        None
    }

    pub fn advance_party_follow_locomotion(
        &mut self,
        current_player_guid: i32,
        dt: f32,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> ChaseTick {
        if current_player_guid == 0 {
            self.actor_party_follow_destinations.clear();
            self.actor_next_party_follow_at.clear();
            let previous = std::mem::take(&mut self.party_follow_locomotion);
            let motion_updates = self.sync_chase_locomotion(&previous, &BTreeSet::new());
            return ChaseTick {
                render_updates: Vec::new(),
                motion_updates,
            };
        }

        let now = re_core::clock::now();
        let roster = self.world_state.party_player_guids.clone();
        let actor_guids = roster
            .iter()
            .copied()
            .filter(|actor_guid| *actor_guid != 0 && *actor_guid != current_player_guid)
            .filter(|actor_guid| {
                self.world_state.actor(*actor_guid).is_some_and(|actor| {
                    actor.ai_mode_raw == Some(AI_MODE_RAW_PARTY)
                        && actor.action_attack.is_none()
                        && self.actor_can_perform_action(actor)
                })
            })
            .filter(|actor_guid| !self.has_active_actor_move_animation(*actor_guid))
            .collect::<BTreeSet<_>>();

        self.actor_party_follow_destinations
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));
        self.actor_next_party_follow_at
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));
        self.actor_party_avoid_guid
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));
        self.actor_party_skip_follow_once
            .retain(|actor_guid| actor_guids.contains(actor_guid));

        let Some(leader_position) = self.actor_position(current_player_guid) else {
            self.actor_party_follow_destinations.clear();
            let previous = std::mem::take(&mut self.party_follow_locomotion);
            let motion_updates = self.sync_chase_locomotion(&previous, &BTreeSet::new());
            return ChaseTick {
                render_updates: Vec::new(),
                motion_updates,
            };
        };

        let mut updates = Vec::new();
        let mut moving_actors = BTreeSet::new();
        for actor_guid in actor_guids {
            if self.actor_party_skip_follow_once.remove(&actor_guid) {
                continue;
            }
            let Some(profile) = self.actor_ai_profiles.get(&actor_guid).cloned() else {
                continue;
            };
            let Some(actor_position) = self.actor_position(actor_guid) else {
                continue;
            };
            let slot = roster
                .iter()
                .copied()
                .filter(|guid| *guid != current_player_guid)
                .position(|guid| guid == actor_guid)
                .unwrap_or(0) as u32;
            let formation_scale = self
                .world_state
                .players
                .get(&actor_guid)
                .map(|player| party_formation_scale(player.party_mode))
                .unwrap_or(1.0);

            let decision_due = self
                .actor_next_party_follow_at
                .get(&actor_guid)
                .is_none_or(|next| now >= *next);
            if decision_due && self.ai_dispatch_update_allowed_in_world(actor_guid, collision) {
                self.actor_next_party_follow_at
                    .insert(actor_guid, now + Duration::from_millis(800));
                if let Some(other_guid) = self.actor_party_avoid_guid.remove(&actor_guid) {
                    if let Some(other_position) = self.actor_position(other_guid)
                        && let Some(destination) = self.party_collision_escape_destination(
                            actor_guid,
                            actor_position,
                            other_position,
                            collision,
                        )
                    {
                        self.actor_party_follow_destinations
                            .insert(actor_guid, destination);
                        self.actor_next_party_follow_at
                            .insert(actor_guid, now + Duration::from_millis(500));
                        continue;
                    }
                }
                if self.actor_action_permission(actor_guid) == ActorActionPermission::Blocked {
                    continue;
                }
                let actor_radius = self.actor_collision_radius(actor_guid);
                let leader_radius = self.actor_collision_radius(current_player_guid);
                if let Some(destination) = self.follow_formation_destination(
                    actor_guid,
                    actor_position,
                    leader_position,
                    slot,
                    formation_scale,
                    actor_radius,
                    leader_radius,
                    collision,
                ) {
                    self.actor_party_follow_destinations
                        .insert(actor_guid, destination);
                } else {
                    self.actor_party_follow_destinations.remove(&actor_guid);
                }
            }

            let Some(destination) = self
                .actor_party_follow_destinations
                .get(&actor_guid)
                .copied()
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
                self.actor_party_follow_destinations.remove(&actor_guid);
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

        let previous = std::mem::take(&mut self.party_follow_locomotion);
        let motion_updates =
            self.sync_npc_chase_locomotion(&previous, &moving_actors, &BTreeSet::new());
        self.party_follow_locomotion = moving_actors;
        ChaseTick {
            render_updates: updates,
            motion_updates,
        }
    }

    pub fn toggle_party_active(&mut self, player_guid: i32) -> bool {
        if player_guid == 0 || !self.world_state.party_player_guids.contains(&player_guid) {
            return false;
        }
        let Some(actor) = self.world_state.actor(player_guid) else {
            return false;
        };
        let old_flags = actor.flags2;
        let new_flags = old_flags ^ THING_AF2_PARTY_ACTIVE;
        let command = crate::RuntimeWorldCommand::ActorSetFlags {
            actor_guid: player_guid,
            old_flags,
            new_flags,
            changed_flags: THING_AF2_PARTY_ACTIVE,
            flags2: true,
        };
        self.world_state.apply_command(&command);
        self.seed_actor_flags(player_guid, new_flags, true);
        true
    }

    pub fn current_player_party_mode(&self) -> Option<i32> {
        let player_guid = self.current_player_guid();
        self.world_state
            .players
            .get(&player_guid)
            .map(|player| player.party_mode)
            .filter(|mode| (0..=2).contains(mode))
    }

    pub fn set_party_mode_all(&mut self, mode: i32) -> bool {
        if !(0..=2).contains(&mode) {
            return false;
        }
        let party_guids = self.world_state.party_player_guids.clone();
        let mut changed = false;
        for player_guid in party_guids {
            let Some(old_mode) = self
                .world_state
                .players
                .get(&player_guid)
                .map(|player| player.party_mode)
            else {
                continue;
            };
            if old_mode == mode {
                continue;
            }
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::PlayerSetPartyMode {
                    player_guid,
                    old_mode,
                    new_mode: mode,
                });
            changed = true;
        }
        changed
    }

    pub fn set_party_mode_current(&mut self, mode: i32) -> bool {
        if !(0..=2).contains(&mode) {
            return false;
        }
        let player_guid = self.current_player_guid();
        if player_guid == 0 || !self.world_state.party_player_guids.contains(&player_guid) {
            return false;
        }
        let Some(old_mode) = self
            .world_state
            .players
            .get(&player_guid)
            .map(|player| player.party_mode)
        else {
            return false;
        };
        if old_mode == mode {
            return false;
        }
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::PlayerSetPartyMode {
                player_guid,
                old_mode,
                new_mode: mode,
            });
        true
    }

    /// Party members who travel with the leader drop what they are doing so they follow the
    /// leader again, as when the ground is clicked with Ctrl held. Returns who was recalled.
    pub fn recall_active_party(&mut self) -> Vec<i32> {
        let current_player_guid = self.current_player_guid();
        let party_guids = self.world_state.party_player_guids.clone();
        let mut recalled = Vec::new();
        for player_guid in party_guids {
            if player_guid == current_player_guid
                || !self
                    .world_state
                    .actor(player_guid)
                    .is_some_and(|actor| actor.flags2 & THING_AF2_PARTY_ACTIVE != 0)
            {
                continue;
            }
            self.clear_actor_combat_target(player_guid);
            self.cancel_actor_move_animation(player_guid);
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorStopAction {
                    actor_guid: player_guid,
                });
            self.actor_nav_paths.remove(&player_guid);
            self.actor_party_follow_destinations.remove(&player_guid);
            self.actor_next_party_follow_at.remove(&player_guid);
            self.party_chase_locomotion.remove(&player_guid);
            self.party_follow_locomotion.remove(&player_guid);
            recalled.push(player_guid);
        }
        recalled
    }

    pub fn regroup_party(&mut self, active: bool) -> Vec<i32> {
        let party_guids = self.world_state.party_player_guids.clone();
        let mut affected = Vec::new();
        for player_guid in party_guids {
            if self.world_state.actor(player_guid).is_none() {
                continue;
            }
            self.clear_actor_combat_target(player_guid);
            self.cancel_actor_move_animation(player_guid);
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorStopAction {
                    actor_guid: player_guid,
                });
            self.actor_nav_paths.remove(&player_guid);
            self.actor_party_follow_destinations.remove(&player_guid);
            self.actor_next_party_follow_at.remove(&player_guid);
            self.party_chase_locomotion.remove(&player_guid);
            self.party_follow_locomotion.remove(&player_guid);

            let old_flags = self
                .world_state
                .actor(player_guid)
                .map(|actor| actor.flags2)
                .unwrap_or(0);
            let new_flags = if active {
                old_flags | THING_AF2_PARTY_ACTIVE
            } else {
                old_flags & !THING_AF2_PARTY_ACTIVE
            };
            if old_flags != new_flags {
                let command = crate::RuntimeWorldCommand::ActorSetFlags {
                    actor_guid: player_guid,
                    old_flags,
                    new_flags,
                    changed_flags: THING_AF2_PARTY_ACTIVE,
                    flags2: true,
                };
                self.world_state.apply_command(&command);
                self.seed_actor_flags(player_guid, new_flags, true);
            }
            affected.push(player_guid);
        }
        affected
    }

    /// The member still alive that comes after the current one, or the first from the start.
    pub fn next_living_party_member(&self) -> Option<i32> {
        let party = &self.world_state.party_player_guids;
        let current = self.current_player_guid();
        let after = party
            .iter()
            .position(|&guid| guid == current)
            .map_or(0, |index| index + 1);
        party[after..]
            .iter()
            .chain(party)
            .copied()
            .find(|&guid| self.party_member_lives(guid))
    }

    fn party_member_lives(&self, guid: i32) -> bool {
        self.world_state
            .actor(guid)
            .is_some_and(|actor| actor.flags & THING_AF_DEAD == 0)
    }

    /// A living member that minds its humanity and has none left.
    pub fn member_without_humanity(&self) -> Option<i32> {
        let party = &self.world_state.party_player_guids;
        party.iter().copied().find(|&guid| {
            let minds = self
                .world_state
                .actor(guid)
                .is_some_and(|actor| actor.flags & THING_AF_HUMANITYTRACK != 0);
            let left = self.sessions.iter().find_map(|session| {
                let host = session.session.script_runtime.host();
                host.actor_stat_bits_if_known(guid, ACTOR_STAT_HUMANITY)
            });
            minds && self.party_member_lives(guid) && left.map(f32::from_bits) == Some(0.0)
        })
    }

    /// Marks the whole party as dead without anyone having killed it.
    pub fn lay_party_dead(&mut self) {
        for guid in self.world_state.party_player_guids.clone() {
            if let Some(actor) = self.world_state.actors.get_mut(&guid) {
                actor.flags |= THING_AF_DEAD;
                let flags = actor.flags;
                self.seed_actor_flags(guid, flags, false);
            }
        }
    }

    pub fn switch_status_bar_player(
        &mut self,
        player_guid: i32,
    ) -> Option<([f32; 3], Option<[f32; 3]>, f32, f32)> {
        if player_guid == 0
            || !self.world_state.party_player_guids.contains(&player_guid)
            || self.current_player_guid() == player_guid
        {
            return None;
        }
        let actor = self.world_state.actor(player_guid)?;
        let health = f32::from_bits(actor.health_bits);
        let max_health = f32::from_bits(actor.max_health_bits);
        let position = self.actor_position(player_guid)?;
        let orientation = self.thing_orientation(player_guid);
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid });
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_current_player_guid(player_guid);
        }
        Some((position, orientation, health, max_health))
    }
}
