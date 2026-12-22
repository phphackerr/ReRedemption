//! Party follower AI.

use super::*;

impl GameRuntime {
    pub fn advance_party_self_preservation(
        &mut self,
        now: Instant,
        swinging_actors: &BTreeSet<i32>,
        discipline_casting_actors: &BTreeSet<i32>,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> PartySelfPreservationTick {
        let mut tick = PartySelfPreservationTick::default();
        let current_player_guid = self.current_player_guid();
        let roster = self.world_state.party_player_guids.clone();
        let actor_guids = self
            .world_state
            .party_player_guids
            .iter()
            .copied()
            .filter(|guid| *guid != 0 && *guid != current_player_guid)
            .filter(|guid| {
                self.world_state
                    .players
                    .get(guid)
                    .is_some_and(|player| player.in_party)
            })
            .collect::<BTreeSet<_>>();
        self.actor_next_item_blood_at
            .retain(|guid, _| actor_guids.contains(guid) || !roster.contains(guid));
        let Some(leader_position) = self.actor_position(current_player_guid) else {
            return tick;
        };

        for actor_guid in actor_guids {
            if !self.ai_dispatch_update_allowed_in_world(actor_guid, collision) {
                continue;
            }
            if self
                .actor_next_party_follow_at
                .get(&actor_guid)
                .is_some_and(|next| now < *next)
            {
                continue;
            }
            if self.actor_party_avoid_guid.contains_key(&actor_guid) {
                continue;
            }
            if discipline_casting_actors.contains(&actor_guid)
                || self.actor_action_permission(actor_guid) == ActorActionPermission::Blocked
            {
                continue;
            }
            let Some(actor) = self.world_state.actor(actor_guid).cloned() else {
                continue;
            };
            if actor.ai_mode_raw != Some(AI_MODE_RAW_PARTY) || actor.action_attack.is_some() {
                continue;
            }
            if self
                .party_mode_zero_search_target(
                    actor_guid,
                    current_player_guid,
                    collision,
                    swinging_actors,
                    discipline_casting_actors,
                    now,
                    &mut tick.effects,
                )
                .is_some()
            {
                continue;
            }
            let Some(profile) = self.actor_ai_profiles.get(&actor_guid) else {
                continue;
            };
            let very_low_health_percent = profile.very_low_health_percent;
            let low_blood_percent = profile.low_blood_percent;
            let item_heal_rate_ms = profile.item_heal_rate_ms;
            let item_blood_rate_ms = profile.item_blood_rate_ms;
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
            let Some(actor_position) = self.actor_position(actor_guid) else {
                continue;
            };
            let actor_radius = self.actor_collision_radius(actor_guid);
            let leader_radius = self.actor_collision_radius(current_player_guid);
            if self
                .follow_formation_destination(
                    actor_guid,
                    actor_position,
                    leader_position,
                    slot,
                    formation_scale,
                    actor_radius,
                    leader_radius,
                    collision,
                )
                .is_some()
            {
                continue;
            }
            let health = f32::from_bits(actor.health_bits);
            let max_health = f32::from_bits(actor.max_health_bits);
            let threshold = very_low_health_percent;
            let party_scale = self
                .world_state
                .players
                .get(&actor_guid)
                .map(|player| party_health_threshold_scale(player.party_mode))
                .unwrap_or(1.0);
            if !health.is_finite()
                || !max_health.is_finite()
                || !threshold.is_finite()
                || max_health <= 0.0
                || health > threshold.max(0.0) * max_health * party_scale
            {
                continue;
            }

            let support_ready = self
                .actor_next_ai_support_at
                .get(&actor_guid)
                .is_none_or(|next| now >= *next);
            let (used_item, item_effects) = if support_ready {
                self.try_use_healing_item(actor_guid, now)
            } else {
                (false, ScriptEffects::default())
            };
            tick.effects.new_world_commands += item_effects.new_world_commands;
            tick.effects
                .render_updates
                .extend(item_effects.render_updates);
            tick.effects
                .sequence_events
                .extend(item_effects.sequence_events);
            if used_item {
                self.actor_next_ai_support_at.insert(
                    actor_guid,
                    now + Duration::from_millis(item_heal_rate_ms.max(0) as u64),
                );
                self.actor_next_party_follow_at
                    .insert(actor_guid, now + Duration::from_millis(500));
                continue;
            }

            if support_ready
                && let Some((source_session_index, metadata)) =
                    self.actor_ai_discipline_cast_metadata_of_type(actor_guid, 1)
                && metadata.resource_sufficient != Some(false)
            {
                tick.discipline_requests.push(PartyDisciplineRequest {
                    source_session_index,
                    actor_guid,
                    metadata,
                });
                continue;
            }

            let Some((actor_archetype, _, resource, max_resource)) =
                self.actor_resource_state(actor_guid)
            else {
                continue;
            };
            if !low_blood_percent.is_finite()
                || resource > low_blood_percent.max(0.0) * max_resource * party_scale
            {
                continue;
            }
            let blood_item_ready = self
                .actor_next_item_blood_at
                .get(&actor_guid)
                .is_none_or(|next| now >= *next);
            if !blood_item_ready {
                continue;
            }
            let (used_item, item_effects) =
                self.try_use_blood_item(actor_guid, actor_archetype, now);
            tick.effects.new_world_commands += item_effects.new_world_commands;
            tick.effects
                .render_updates
                .extend(item_effects.render_updates);
            tick.effects
                .sequence_events
                .extend(item_effects.sequence_events);
            if used_item {
                self.actor_next_item_blood_at.insert(
                    actor_guid,
                    now + Duration::from_millis(item_blood_rate_ms.max(0) as u64),
                );
                self.actor_next_party_follow_at
                    .insert(actor_guid, now + Duration::from_millis(500));
            }
        }
        tick
    }
}
