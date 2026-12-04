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
        let facing = self.face_actor_towards_render_update(actor_guid, key, thing_index, from, to);
        self.actor_move_animations.insert(
            key,
            ScriptActorMoveAnimation {
                thing_index,
                thing_handle,
                actor_guid,
                from,
                to,
                duration_ms,
                started_at: re_core::clock::now(),
                last_progress: 0.0,
            },
        );
        facing
    }

    /// Turns an actor to look along the line from `from` to `to`.
    pub(crate) fn face_actor_towards_render_update(
        &mut self,
        actor_guid: i32,
        key: (usize, u32),
        thing_index: usize,
        from: [f32; 3],
        to: [f32; 3],
    ) -> Option<ScriptRenderUpdate> {
        let orientation = look_at_orientation_from_positions(from, to)?;
        let (session_index, thing_handle) = key;
        let from_orientation = self
            .render_orientations
            .get(&key)
            .copied()
            .or_else(|| {
                self.sessions
                    .get(session_index)
                    .and_then(|session| session.frame_aux_vectors.get(&thing_handle))
                    .and_then(|orientations| orientations.first().copied())
            })
            .unwrap_or([0.0; 3]);
        let rotation_degrees = [
            angle_delta_degrees(from_orientation[0], orientation[0]),
            angle_delta_degrees(from_orientation[1], orientation[1]),
            angle_delta_degrees(from_orientation[2], orientation[2]),
        ];
        self.render_orientations.insert(key, orientation);
        self.seed_thing_orientation(actor_guid, orientation);
        rotation_degrees
            .iter()
            .any(|value| value.abs() > 0.0001)
            .then_some(ScriptRenderUpdate::RotatePivot {
                thing_index,
                thing_handle,
                pivot: from,
                rotation_degrees,
            })
    }

    /// Plays the walk motion on actors a script sent somewhere and the stand motion once they
    /// arrive. Runs after arrival callbacks, so an actor sent straight on to its next point
    /// keeps walking instead of flickering through the stand motion.
    pub(crate) fn sync_send_to_pos_locomotion(&mut self) -> Vec<ActorMotionUpdate> {
        let moving = self
            .actor_move_animations
            .values()
            .map(|animation| animation.actor_guid)
            .collect::<BTreeSet<_>>();
        let previous = std::mem::replace(&mut self.send_to_pos_locomotion, moving.clone());
        let mut updates = Vec::new();
        for &actor_guid in &moving {
            if matches!(
                self.actor_motion_set_mode(actor_guid),
                Some(MOTION_WALK | MOTION_LIMP | MOTION_RUN)
            ) {
                continue;
            }
            let desired_mode = walk_motion_mode(self.actor_move_speed_multiplier(actor_guid));
            if self.play_actor_motion_set_mode(actor_guid, desired_mode, true, 1.0) {
                updates.push(ActorMotionUpdate {
                    actor_guid,
                    motion_mode: desired_mode,
                    speed: 1.0,
                });
            }
        }
        for &actor_guid in previous.difference(&moving) {
            if self.actor_has_ai_locomotion(actor_guid)
                || !matches!(
                    self.actor_motion_set_mode(actor_guid),
                    Some(MOTION_WALK | MOTION_LIMP | MOTION_RUN)
                )
            {
                continue;
            }
            if self.play_actor_motion_set_mode(actor_guid, MOTION_STAND, true, 1.0) {
                updates.push(ActorMotionUpdate {
                    actor_guid,
                    motion_mode: MOTION_STAND,
                    speed: 1.0,
                });
            }
        }
        updates
    }

    fn actor_motion_set_mode(&self, actor_guid: i32) -> Option<i32> {
        self.world_state
            .thing(actor_guid)
            .and_then(|thing| thing.motion)
            .map(|motion| motion.motion_set_mode)
    }

    /// Whether some AI behavior is currently moving the actor and owns its motion.
    fn actor_has_ai_locomotion(&self, actor_guid: i32) -> bool {
        [
            &self.npc_chase_locomotion,
            &self.party_chase_locomotion,
            &self.party_follow_locomotion,
            &self.pet_locomotion,
            &self.afraid_locomotion,
            &self.dazed_locomotion,
            &self.pedwander_locomotion,
            &self.pedfly_locomotion,
            &self.mesmerized_locomotion,
        ]
        .iter()
        .any(|set| set.contains(&actor_guid))
    }
}
