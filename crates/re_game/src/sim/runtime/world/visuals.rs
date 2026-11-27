//! Render-facing visual state.

use super::*;

impl GameRuntime {
    pub(crate) fn actor_render_armor_variant_name(&self, actor_guid: i32) -> String {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return String::new();
        };
        if let Some(armor_guid) = actor.visible_armor_guid
            && let Some(name) = self.sessions.iter().find_map(|session| {
                session
                    .session
                    .script_runtime
                    .host()
                    .thing_template_armor_mesh_name(armor_guid)
            })
        {
            return name;
        }
        self.resolve_optional_string_handle(actor.no_item_armor)
            .unwrap_or_default()
    }

    pub fn actor_armor_render_hidden(&self, actor_guid: i32) -> bool {
        self.world_state
            .actor(actor_guid)
            .is_some_and(|actor| actor.armor_enabled == Some(false))
    }

    pub fn actor_secondary_armor_render_hidden(&self, actor_guid: i32) -> bool {
        self.world_state.actor(actor_guid).is_some_and(|actor| {
            actor.shield_enabled == Some(false)
                || actor
                    .override_weapon
                    .is_some_and(|override_weapon| override_weapon.remove_shield)
        })
    }

    pub fn viewer_model_visibility_snapshot(
        &self,
        swinging_actors: &BTreeSet<i32>,
        discipline_casting_actors: &BTreeSet<i32>,
    ) -> Vec<(i32, bool, f32)> {
        let viewer_guid = self.current_player_guid();
        if viewer_guid == 0 {
            return Vec::new();
        }
        let viewer_sense = actor_effect_byte(
            self.actor_additive_effect_type_value(viewer_guid, EFFECT_TYPE_SENSE, 0)
                .unwrap_or(0.0),
        );
        let viewer_team = self
            .actor_ai_profiles
            .get(&viewer_guid)
            .and_then(|profile| profile.team);
        let mut target_guids = self
            .world_state
            .actors
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        target_guids.extend(self.world_state.players.keys().copied());
        target_guids
            .into_iter()
            .filter_map(|target_guid| {
                let target = self.world_state.actor(target_guid)?;
                let visibility = actor_effective_visibility(
                    self.actor_additive_effect_type_value(target_guid, EFFECT_TYPE_HIDE, 0)
                        .unwrap_or(0.0),
                    swinging_actors.contains(&target_guid),
                    discipline_casting_actors.contains(&target_guid),
                    self.actor_has_active_movement(target_guid),
                );
                let target_team = self
                    .actor_ai_profiles
                    .get(&target_guid)
                    .and_then(|profile| profile.team);
                let target_team_override = self
                    .actor_additive_effect_type_value(target_guid, EFFECT_TYPE_TEAMFRIENDLY, 0)
                    .and_then(|value| {
                        if !value.is_finite() {
                            return None;
                        }
                        let team = value as i32;
                        (value == team as f32).then_some(team)
                    });
                let self_or_allied = target_guid == viewer_guid
                    || actor_teams_allied(viewer_team, target_team, target_team_override);
                let scale = viewer_visibility_scale(viewer_sense, visibility, self_or_allied);
                Some((target.guid, scale.is_none(), scale.unwrap_or(1.0)))
            })
            .collect()
    }

    pub fn model_fist_visibility_snapshot(
        &self,
    ) -> Vec<(i32, bool, Option<ModelSurfaceWeaponKey>)> {
        self.world_state
            .actors
            .iter()
            .map(|(&actor_guid, actor)| {
                let override_removes_hands = actor
                    .override_weapon
                    .is_some_and(|override_weapon| override_weapon.remove_hands);
                let weapon = self.model_surface_weapon_key(actor_guid);
                (
                    actor_guid,
                    weapon.is_some() || override_removes_hands,
                    weapon,
                )
            })
            .collect()
    }

    pub(crate) fn seed_thing_render_flags(&mut self, thing_guid: i32, flags: i32) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_thing_render_flags(thing_guid, flags);
        }
    }

    pub(crate) fn look_at_thing_render_update(
        &mut self,
        thing_guid: i32,
        target_guid: i32,
    ) -> Option<ScriptRenderUpdate> {
        let target_position = self.thing_position(target_guid)?;
        self.look_at_position_render_update(thing_guid, target_position)
    }

    pub(crate) fn start_actor_send_to_pos_render_update(
        &mut self,
        _session_index: usize,
        actor_guid: i32,
        to: [f32; 3],
        speed: f32,
    ) -> Option<ScriptRenderUpdate> {
        let Some((render_session_index, thing_handle, thing_index, from)) =
            self.actor_render_position(actor_guid)
        else {
            if let Some(actor) = self.world_state.actors.get_mut(&actor_guid) {
                actor.send_to_pos = None;
            }
            return None;
        };
        let key = (render_session_index, thing_handle);
        let distance = interaction_distance(from, to);
        let duration_ms = if speed.is_finite() && speed.abs() > 0.001 {
            (distance / speed.abs() * 1000.0).clamp(1.0, 120_000.0)
        } else {
            1.0
        };
        self.frame_animations.remove(&key);
        self.pivot_animations.remove(&key);
        self.actor_move_animations.insert(
            key,
            ScriptActorMoveAnimation {
                thing_index,
                thing_handle,
                actor_guid,
                from,
                to,
                duration_ms,
                started_at: Instant::now(),
                last_progress: 0.0,
            },
        );
        None
    }
}
