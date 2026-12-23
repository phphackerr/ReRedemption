//! Discipline selection, casting and blood costs.

use super::*;

pub(crate) fn discipline_pane_learned_names(levels: Vec<(String, i32)>) -> BTreeSet<String> {
    levels
        .into_iter()
        .filter(|(_, level)| *level >= 0)
        .map(|(name, _)| name.to_ascii_lowercase())
        .collect()
}

impl GameRuntime {
    pub fn discipline_pane_groups(&self, player_guid: i32) -> Vec<String> {
        let Some(session) = self.sessions.first() else {
            return Vec::new();
        };
        let host = session.session.script_runtime.host();
        let learned =
            discipline_pane_learned_names(host.actor_discipline_levels_named(player_guid));
        advancement_discipline_group_order(
            &self.discipline_group_order,
            host.discipline_definitions(),
            &learned,
        )
    }

    pub fn current_player_discipline_pane_navigation(&self) -> (usize, usize) {
        let player_guid = self.current_player_guid();
        let group_count = self.discipline_pane_groups(player_guid).len();
        let Some(player) = self.world_state.player(player_guid) else {
            return (0, 0);
        };
        (
            usize::from(player.discipline_pane_group_index).min(group_count.saturating_sub(1)),
            usize::from(player.discipline_pane_tab_offset).min(group_count.saturating_sub(5)),
        )
    }

    pub fn save_current_player_discipline_pane_group_index(&mut self, group_index: usize) -> bool {
        let player_guid = self.current_player_guid();
        let Some(player) = self.world_state.players.get_mut(&player_guid) else {
            return false;
        };
        // The selected discipline group is stored per player as a byte.
        player.discipline_pane_group_index = group_index as u8;
        true
    }

    pub fn save_current_player_discipline_pane_tab_offset(&mut self, tab_offset: usize) -> bool {
        let player_guid = self.current_player_guid();
        let Some(player) = self.world_state.players.get_mut(&player_guid) else {
            return false;
        };
        // The visible tab-window start is stored per player as a byte.
        player.discipline_pane_tab_offset = tab_offset as u8;
        true
    }

    pub fn discipline_pane_rows_for_group(
        &self,
        player_guid: i32,
        group_index: usize,
    ) -> Vec<(String, String, i32)> {
        let Some(group) = self
            .discipline_pane_groups(player_guid)
            .get(group_index)
            .cloned()
        else {
            return Vec::new();
        };
        let Some(session) = self.sessions.first() else {
            return Vec::new();
        };
        let host = session.session.script_runtime.host();
        let levels = host
            .actor_discipline_levels_named(player_guid)
            .into_iter()
            .map(|(name, level)| (name.to_ascii_lowercase(), level))
            .collect::<BTreeMap<_, _>>();
        host.discipline_definitions()
            .iter()
            .filter(|definition| definition.group.eq_ignore_ascii_case(&group))
            .filter_map(|definition| {
                let level = levels.get(&definition.name).copied()?;
                (level >= 0).then(|| (definition.name.clone(), definition.icon.clone(), level))
            })
            .collect()
    }

    pub fn assign_actor_discipline_hot_slot(
        &mut self,
        actor_guid: i32,
        discipline_name: &str,
        slot: i32,
    ) -> bool {
        let mut changed = false;
        for session in &mut self.sessions {
            changed |= session
                .session
                .script_runtime
                .host_mut()
                .assign_actor_discipline_hot_slot(actor_guid, discipline_name, slot);
        }
        changed
    }

    /// The icon of the discipline `name`, if the actor has it.
    pub fn actor_discipline_icon(&self, actor_guid: i32, name: &str) -> Option<String> {
        self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .actor_discipline_icon(actor_guid, name)
        })
    }

    pub fn selected_discipline_targeting(&self, actor_guid: i32) -> Option<(u32, f32)> {
        self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .selected_actor_discipline_targeting(actor_guid)
        })
    }

    pub(crate) fn actor_ai_discipline_cast_metadata_of_type(
        &self,
        actor_guid: i32,
        discipline_type: u32,
    ) -> Option<(usize, crate::RuntimeActorDisciplineCastMetadata)> {
        self.sessions
            .iter()
            .enumerate()
            .find_map(|(session_index, session)| {
                session
                    .session
                    .script_runtime
                    .host()
                    .actor_owned_discipline_cast_metadata_of_type(actor_guid, discipline_type)
                    .map(|metadata| (session_index, metadata))
            })
    }

    pub fn discipline_stat_requirements_satisfied(
        &self,
        actor_guid: i32,
        discipline_name: Option<u32>,
    ) -> Option<bool> {
        self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .actor_discipline_stat_requirements_satisfied_for_name(actor_guid, discipline_name)
        })
    }

    pub(crate) fn discipline_object_target_allowed(
        &self,
        actor_guid: i32,
        target_guid: i32,
        kind: crate::RuntimeThingKind,
        flags: u32,
        max_distance: f32,
    ) -> bool {
        if self
            .world_state
            .thing(target_guid)
            .is_some_and(|thing| thing.render_flags & THING_RENDERFLAG_DONTRENDER != 0)
        {
            return false;
        }
        if flags & DISCIPLINE_TARGET_AREA != 0 {
            return true;
        }
        let Some(actor_position) = self.actor_position(actor_guid) else {
            return false;
        };
        let Some(target_position) = self.thing_position(target_guid) else {
            return false;
        };
        if !max_distance.is_finite()
            || max_distance < 0.0
            || (glam::Vec3::from_array(target_position) - glam::Vec3::from_array(actor_position))
                .length()
                > max_distance
        {
            return false;
        }
        if matches!(
            kind,
            crate::RuntimeThingKind::Item
                | crate::RuntimeThingKind::Weapon
                | crate::RuntimeThingKind::Armor
        ) {
            return flags & DISCIPLINE_TARGET_INVENTORY != 0;
        }
        if !matches!(
            kind,
            crate::RuntimeThingKind::Actor | crate::RuntimeThingKind::Player
        ) {
            return false;
        }
        let Some(target) = self.world_state.actor(target_guid) else {
            return false;
        };
        // TALKTO/PICKUP actors are rejected before either the live or corpse
        // discipline-target branch.
        if target.flags & (THING_AF_TALKTO | THING_AF_PICKUP) != 0 {
            return false;
        }
        let target_dead = target.flags & THING_AF_DEAD != 0;
        let actor_team = self.actor_team(actor_guid);
        let target_team = self.actor_team(target_guid);
        let target_team_override = self
            .actor_additive_effect_type_value(target_guid, EFFECT_TYPE_TEAMFRIENDLY, 0)
            .and_then(|value| {
                if !value.is_finite() {
                    return None;
                }
                let team = value as i32;
                (value == team as f32).then_some(team)
            });
        let allied = actor_guid == target_guid
            || actor_teams_allied(actor_team, target_team, target_team_override);
        if target_dead {
            if flags & DISCIPLINE_TARGET_DEAD == 0
                || !self.actor_corpse_targetable(target_guid, kind)
            {
                return false;
            }
            return !allied || flags & DISCIPLINE_TARGET_FRIENDLY != 0;
        }
        if allied {
            return flags & DISCIPLINE_TARGET_FRIENDLY != 0;
        }
        flags & DISCIPLINE_TARGET_ENEMY != 0
            && !(flags & 0x20 != 0 && target.flags & THING_AF_NEUTRAL != 0)
    }

    pub fn screen_discipline_world_target(
        &self,
        camera: &re_scene::SceneDebugCamera,
        collision: &crate::WorldCollisionMesh,
        cursor: [f64; 2],
        width: u32,
        height: u32,
        allow_actor: bool,
        allow_inventory: bool,
        discipline_flags: u32,
        max_distance: f32,
        swinging_actors: &BTreeSet<i32>,
        discipline_casting_actors: &BTreeSet<i32>,
    ) -> Option<(f32, i32, crate::RuntimeThingKind)> {
        let screen_ray = screen_ray_from_camera(camera, cursor, width, height)?;
        let player_guid = self.current_player_guid();

        if discipline_flags & DISCIPLINE_TARGET_AREA != 0 {
            let mut candidates = Vec::new();
            for (&target_guid, &game_type) in &self.thing_game_types {
                if target_guid == 0 || target_guid == player_guid {
                    continue;
                }
                let Some(position) = self.thing_position(target_guid) else {
                    continue;
                };
                let ray_distance =
                    self.ray_distance_to_runtime_thing(screen_ray, target_guid, position);
                let Some(ray_distance) = ray_distance else {
                    continue;
                };
                candidates.push((ray_distance, target_guid, game_type));
            }
            candidates.sort_by(|(a, _, _), (b, _, _)| a.total_cmp(b));
            for (ray_distance, target_guid, game_type) in candidates {
                let thing_flags = self
                    .world_state
                    .thing(target_guid)
                    .map(|thing| thing.flags)
                    .unwrap_or(0);
                let allowed = self.rollover_candidate_allowed(
                    player_guid,
                    target_guid,
                    game_type,
                    discipline_flags,
                    max_distance,
                    swinging_actors,
                    discipline_casting_actors,
                );
                if !allowed {
                    if thing_flags & THING_FLAG_BLOCKSELECT != 0 {
                        return None;
                    }
                    continue;
                }
                if !rollover_world_occlusion_clear(
                    collision,
                    screen_ray.origin,
                    screen_ray.direction,
                    ray_distance,
                ) {
                    continue;
                }
                return Some((
                    ray_distance,
                    target_guid,
                    runtime_kind_for_thing_type(game_type),
                ));
            }
            return None;
        }

        let mut candidates = Vec::new();
        if allow_actor {
            for actor in self.world_state.actors.values() {
                if actor.guid == 0
                    || actor.guid == player_guid
                    || !self.discipline_object_target_allowed(
                        player_guid,
                        actor.guid,
                        crate::RuntimeThingKind::Actor,
                        discipline_flags,
                        f32::MAX,
                    )
                {
                    continue;
                }
                let Some(position) = self.thing_position(actor.guid) else {
                    continue;
                };
                let Some(ray_distance) =
                    self.ray_distance_to_runtime_thing(screen_ray, actor.guid, position)
                else {
                    continue;
                };
                if !rollover_world_occlusion_clear(
                    collision,
                    screen_ray.origin,
                    screen_ray.direction,
                    ray_distance,
                ) {
                    continue;
                }
                candidates.push((ray_distance, actor.guid, crate::RuntimeThingKind::Actor));
            }
        }
        if allow_inventory {
            let reference_position = self.actor_position(player_guid).unwrap_or([0.0; 3]);
            for target in self.item_targets(reference_position) {
                let kind = self
                    .world_state
                    .thing(target.item_guid)
                    .map(|thing| thing.kind)
                    .unwrap_or(crate::RuntimeThingKind::Item);
                if !self.discipline_object_target_allowed(
                    player_guid,
                    target.item_guid,
                    kind,
                    discipline_flags,
                    f32::MAX,
                ) {
                    continue;
                }
                let Some(ray_distance) = self.ray_distance_to_runtime_thing(
                    screen_ray,
                    target.item_guid,
                    target.position,
                ) else {
                    continue;
                };
                if !rollover_world_occlusion_clear(
                    collision,
                    screen_ray.origin,
                    screen_ray.direction,
                    ray_distance,
                ) {
                    continue;
                }
                candidates.push((ray_distance, target.item_guid, kind));
            }
        }
        candidates
            .into_iter()
            .min_by(|(a, _, _), (b, _, _)| a.total_cmp(b))
    }

    pub(crate) fn discipline_script_instance(
        &mut self,
        session_index: usize,
        actor_guid: i32,
        discipline_name: Option<u32>,
        source_item_guid: i32,
    ) -> Result<(String, u32), &'static str> {
        let discipline_name_handle = discipline_name.ok_or("missing_discipline_name")?;
        let key = (
            session_index,
            actor_guid,
            discipline_name_handle,
            source_item_guid,
        );
        if let Some((script_class, object_handle)) = self.discipline_script_instances.get(&key) {
            return Ok((script_class.clone(), *object_handle));
        }
        let script_class = {
            let session = self
                .sessions
                .get(session_index)
                .ok_or("missing_source_session")?;
            let host = session.session.script_runtime.host();
            let discipline_name = host
                .string_value(discipline_name_handle)
                .ok_or("missing_discipline_name_string")?;
            let definition = host
                .discipline_definition(discipline_name)
                .ok_or("missing_discipline_definition")?;
            definition.script.clone()
        };
        if script_class.is_empty() || script_class == "-" {
            return Err("missing_discipline_script");
        }
        let object_handle = {
            let session = self
                .sessions
                .get_mut(session_index)
                .ok_or("missing_source_session")?;
            let runtime = &mut session.session.script_runtime;
            if !runtime.has_class(&script_class) {
                return Err("missing_discipline_script_class");
            }
            let object_handle = runtime.allocate_object_handle();
            let constructor = runtime
                .invoke_instance(&script_class, "<init>", "()V", object_handle, &[])
                .ok_or("missing_discipline_constructor")?;
            if !matches!(
                constructor.exit,
                crate::CodexScriptExit::ReturnedVoid | crate::CodexScriptExit::ReturnedValue
            ) {
                return Err("discipline_constructor_failed");
            }
            object_handle
        };
        self.discipline_script_instances
            .insert(key, (script_class.clone(), object_handle));
        Ok((script_class, object_handle))
    }

    pub fn invoke_discipline_cancast(
        &mut self,
        session_index: usize,
        actor_guid: i32,
        target_guid: i32,
        target_position_bits: Option<[u32; 3]>,
        discipline_name: Option<u32>,
        level: i32,
        source_item_guid: i32,
    ) -> Result<(bool, Option<crate::CodexScriptInvocation>, ScriptEffects), &'static str> {
        let (script_class, object_handle) = self.discipline_script_instance(
            session_index,
            actor_guid,
            discipline_name,
            source_item_guid,
        )?;
        let args =
            discipline_cancast_arguments(level, actor_guid, target_guid, target_position_bits);
        let invocation = {
            let session = self
                .sessions
                .get_mut(session_index)
                .ok_or("missing_source_session")?;
            let runtime = &mut session.session.script_runtime;
            if !runtime.has_method(&script_class, "cancast", "(IIIFFFZ)Z") {
                return Ok((true, None, ScriptEffects::default()));
            }
            runtime
                .invoke_instance(&script_class, "cancast", "(IIIFFFZ)Z", object_handle, &args)
                .ok_or("discipline_cancast_invoke_failed")?
        };
        if !matches!(
            invocation.exit,
            crate::CodexScriptExit::ReturnedVoid | crate::CodexScriptExit::ReturnedValue
        ) {
            return Err("discipline_cancast_execution_failed");
        }
        let allowed = matches!(
            invocation.return_value,
            Some(crate::codex::host::CodexHostValue::Boolean(true))
        );
        let effects = self.collect_post_callback_effects(session_index);
        Ok((allowed, Some(invocation), effects))
    }

    pub fn invoke_discipline_cast(
        &mut self,
        session_index: usize,
        actor_guid: i32,
        target_guid: i32,
        target_position_bits: Option<[u32; 3]>,
        discipline_name: Option<u32>,
        level: i32,
        source_item_guid: i32,
    ) -> Result<(crate::CodexScriptInvocation, ScriptEffects), &'static str> {
        let (script_class, object_handle) = self.discipline_script_instance(
            session_index,
            actor_guid,
            discipline_name,
            source_item_guid,
        )?;
        let descriptor = discipline_cast_method_descriptor(target_guid, target_position_bits);
        let args = if let Some(position_bits) = target_position_bits {
            vec![
                crate::codex::host::CodexHostValue::Int(level),
                crate::codex::host::CodexHostValue::Int(actor_guid),
                crate::codex::host::CodexHostValue::FloatBits(position_bits[0]),
                crate::codex::host::CodexHostValue::FloatBits(position_bits[1]),
                crate::codex::host::CodexHostValue::FloatBits(position_bits[2]),
            ]
        } else if target_guid != 0 {
            vec![
                crate::codex::host::CodexHostValue::Int(level),
                crate::codex::host::CodexHostValue::Int(actor_guid),
                crate::codex::host::CodexHostValue::Int(target_guid),
            ]
        } else {
            vec![
                crate::codex::host::CodexHostValue::Int(level),
                crate::codex::host::CodexHostValue::Int(actor_guid),
            ]
        };
        let invocation = {
            let session = self
                .sessions
                .get_mut(session_index)
                .ok_or("missing_source_session")?;
            let runtime = &mut session.session.script_runtime;
            if !runtime.has_method(&script_class, "cast", descriptor) {
                return Err("missing_discipline_cast_method");
            }
            runtime
                .invoke_instance(&script_class, "cast", descriptor, object_handle, &args)
                .ok_or("discipline_cast_invoke_failed")?
        };
        if !matches!(
            invocation.exit,
            crate::CodexScriptExit::ReturnedVoid | crate::CodexScriptExit::ReturnedValue
        ) {
            return Err("discipline_cast_execution_failed");
        }
        let effects = self.collect_post_callback_effects(session_index);
        Ok((invocation, effects))
    }

    /// The groups of the disciplines the player may learn and has not been shown yet. Opening
    /// the discipline pane shows them.
    pub fn show_new_disciplines(&mut self, player_guid: i32) -> Vec<String> {
        let mut groups = Vec::new();
        for session in &mut self.sessions {
            let host = session.session.script_runtime.host_mut();
            let shown = host.show_new_disciplines(player_guid);
            if groups.is_empty() {
                groups = shown;
            }
        }
        groups
    }

    /// Counts a cast of a discipline of the actor's own.
    pub fn count_discipline_use(&mut self, actor_guid: i32, discipline_name: Option<u32>) {
        let Some(name) = self.resolve_optional_string_handle(discipline_name) else {
            return;
        };
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .count_discipline_use(actor_guid, &name);
        }
    }

    pub fn release_discipline_script_instance(
        &mut self,
        session_index: usize,
        actor_guid: i32,
        discipline_name: Option<u32>,
        source_item_guid: i32,
    ) {
        if source_item_guid == 0 {
            return;
        }
        if let Some(discipline_name) = discipline_name {
            self.discipline_script_instances.remove(&(
                session_index,
                actor_guid,
                discipline_name,
                source_item_guid,
            ));
        }
    }

    pub(crate) fn broadcast_party_walker_collision_event(
        &mut self,
        sender_guid: i32,
        now: Instant,
    ) -> usize {
        let Some(sender_position) = self.actor_position(sender_guid) else {
            return 0;
        };
        let receivers = self
            .world_state
            .players
            .keys()
            .copied()
            .filter(|guid| *guid != sender_guid)
            .filter(|guid| {
                self.actor_position(*guid).is_some_and(|position| {
                    interaction_distance(sender_position, position) <= 120.0
                })
            })
            .collect::<Vec<_>>();
        receivers
            .into_iter()
            .filter(|receiver_guid| {
                self.apply_party_walker_collision_event(*receiver_guid, sender_guid, now)
            })
            .count()
    }

    pub fn mark_ai_support_discipline_started(&mut self, actor_guid: i32, now: Instant) {
        let Some(profile) = self.actor_ai_profiles.get(&actor_guid) else {
            return;
        };
        self.actor_next_ai_support_at.insert(
            actor_guid,
            now + Duration::from_millis(profile.discipline_heal_rate_ms.max(0) as u64),
        );
        if self
            .world_state
            .actor(actor_guid)
            .is_some_and(|actor| actor.ai_mode_raw == Some(AI_MODE_RAW_PARTY))
        {
            // The update seeds +800ms before the discipline attempt. A successful
            // discipline does not overwrite that update deadline.
            self.actor_next_party_follow_at
                .insert(actor_guid, now + Duration::from_millis(800));
        }
    }

    pub fn mark_pet_support_discipline_failed(&mut self, actor_guid: i32, now: Instant) {
        if self
            .world_state
            .actor(actor_guid)
            .is_some_and(|actor| actor.ai_mode_raw == Some(AI_MODE_RAW_PET))
        {
            // The PET update seeds +1000ms before the discipline attempt, but a
            // failed type-1 discipline does not return: the same update falls
            // through the action gates and the follow helper. Make the locomotion
            // pass due again so it can reproduce that same-tick fallthrough later
            // in the frame.
            self.actor_next_pet_at.insert(actor_guid, now);
        }
    }

    pub fn apply_hostile_discipline_party_target(
        &mut self,
        caster_guid: i32,
        target_guid: i32,
    ) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        if caster_guid == 0
            || target_guid == 0
            || caster_guid != self.current_player_guid()
            || caster_guid == target_guid
        {
            return effects;
        }
        if self
            .world_state
            .players
            .get(&target_guid)
            .is_some_and(|player| player.in_party)
        {
            return effects;
        }
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                actor_guid: caster_guid,
                target_guid,
            });
        self.seed_actor_target(caster_guid, target_guid);
        effects.new_world_commands += 1;
        effects
    }

    pub fn apply_hostile_discipline_event(
        &mut self,
        target_guid: i32,
        caster_guid: i32,
    ) -> ScriptEffects {
        self.apply_ai_hostile_event(target_guid, caster_guid)
    }

    pub fn apply_discipline_ai_alert_event(&mut self, caster_guid: i32) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        if caster_guid == 0 {
            return effects;
        }
        let Some(caster_position) = self.actor_position(caster_guid) else {
            return effects;
        };
        let mut candidate_guids = self
            .actor_ai_profiles
            .keys()
            .chain(self.world_state.players.keys())
            .copied()
            .collect::<BTreeSet<_>>();
        candidate_guids.remove(&caster_guid);

        for actor_guid in candidate_guids {
            let Some(position) = self.actor_position(actor_guid) else {
                continue;
            };
            if interaction_distance(caster_position, position) > NPC_DAMAGE_ALERT_RADIUS {
                continue;
            }
            let Some(actor) = self.world_state.actor(actor_guid).cloned() else {
                continue;
            };
            let profile = self.actor_ai_profiles.get(&actor_guid);
            let base_mode = profile
                .map(|profile| profile.initial_mode_raw)
                .unwrap_or_else(|| {
                    if self.world_state.players.contains_key(&actor_guid) {
                        AI_MODE_RAW_PARTY
                    } else {
                        actor.ai_mode_raw.unwrap_or(AI_MODE_RAW_DONOTHING)
                    }
                });

            // AI event 0x0E: the AiState saved mode is the base mode. A PEDWANDER
            // base mode routes through the AFRAID entry, producing the afraid
            // reaction toward the sender.
            if base_mode == AI_MODE_RAW_PEDWANDER {
                self.apply_afraid_transition(
                    actor_guid,
                    caster_guid,
                    re_core::clock::now(),
                    false,
                    &mut effects,
                );
                continue;
            }

            let Some(profile) = profile else {
                continue;
            };
            // AI event 0x0E: ordinary NPC recipients react only when AiClass
            // SearchStyle == 1. BehaviorClass is a separate field.
            if profile.search_style != 1
                || self.ai_main_flags() & AIMAIN_FLAG_BLOCK_EVENT_REACTION != 0
            {
                continue;
            }
            let current_mode = actor.ai_mode_raw.unwrap_or(profile.initial_mode_raw);
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                    actor_guid,
                    target_guid: caster_guid,
                });
            self.seed_actor_target(actor_guid, caster_guid);
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                    actor_guid,
                    old_mode: Some(current_mode),
                    new_mode: AI_MODE_RAW_ENEMY,
                });
            self.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_ENEMY));
            effects.new_world_commands += 2;
        }
        effects
    }

    pub fn dispatch_actor_cast(
        &mut self,
        actor_guid: i32,
        discipline_name: &str,
        level: i32,
        cast_num: i32,
    ) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        let Ok(actor_handle) = u32::try_from(actor_guid) else {
            return effects;
        };
        for session_index in 0..self.sessions.len() {
            let invocations = {
                let session = &mut self.sessions[session_index];
                session
                    .session
                    .actor_cast(actor_handle, discipline_name, level, cast_num)
                    .len()
            };
            if invocations == 0 {
                continue;
            }
            let callback_effects = self.collect_post_callback_effects(session_index);
            effects.new_world_commands += callback_effects.new_world_commands;
            effects
                .render_updates
                .extend(callback_effects.render_updates);
            effects
                .sequence_events
                .extend(callback_effects.sequence_events);
        }
        effects
    }

    pub fn select_actor_named_discipline(&mut self, actor_guid: i32, names: &[&str]) -> bool {
        for &name in names {
            let mut selected = false;
            for session in &mut self.sessions {
                selected |= session
                    .session
                    .script_runtime
                    .host_mut()
                    .select_actor_discipline_name(actor_guid, name);
            }
            if selected {
                return true;
            }
        }
        false
    }

    pub fn select_actor_discipline_slot(&mut self, actor_guid: i32, slot: i32) -> bool {
        let mut selected = false;
        for session in &mut self.sessions {
            selected |= session
                .session
                .script_runtime
                .host_mut()
                .select_actor_discipline_slot(actor_guid, slot);
        }
        selected
    }

    pub fn cast_selected_discipline_target(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
    ) -> Option<ScriptEffects> {
        for session_index in 0..self.sessions.len() {
            let accepted = {
                let session = self.sessions.get_mut(session_index)?;
                session
                    .session
                    .script_runtime
                    .host_mut()
                    .actor_action_cast_selected_target(actor_guid, target_guid)
            };
            if accepted {
                return Some(self.collect_post_callback_effects(session_index));
            }
        }
        None
    }

    pub fn cast_selected_discipline_position(
        &mut self,
        actor_guid: i32,
        position: [f32; 3],
    ) -> Option<ScriptEffects> {
        let position_bits = position.map(f32::to_bits);
        for session_index in 0..self.sessions.len() {
            let accepted = {
                let session = self.sessions.get_mut(session_index)?;
                session
                    .session
                    .script_runtime
                    .host_mut()
                    .actor_action_cast_selected_position(actor_guid, position_bits)
            };
            if accepted {
                return Some(self.collect_post_callback_effects(session_index));
            }
        }
        None
    }

    pub fn current_player_status_disciplines(
        &self,
    ) -> (Vec<DisciplineSlotView>, Option<DisciplineSlotView>) {
        let actor_guid = self.current_player_guid();
        let Some(host) = self
            .sessions
            .first()
            .map(|session| session.session.script_runtime.host())
        else {
            return (Vec::new(), None);
        };
        let slots = host
            .actor_discipline_status_slots(actor_guid)
            .into_iter()
            .map(|(slot, name, level, icon)| DisciplineSlotView {
                slot,
                name,
                level,
                icon,
            })
            .collect();
        let current =
            host.selected_actor_discipline_status(actor_guid)
                .map(|(name, level, icon)| DisciplineSlotView {
                    slot: -1,
                    name,
                    level,
                    icon,
                });
        (slots, current)
    }

    pub fn cast_selected_status_bar_head_target(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
    ) -> Option<ScriptEffects> {
        if actor_guid == 0 || target_guid == 0 {
            return None;
        }
        let held_item_guid = self
            .world_state
            .actor(actor_guid)
            .and_then(|actor| actor.held_item_guid);
        let held_item_category = held_item_guid
            .and_then(|held_guid| self.world_state.thing(held_guid))
            .map(|item| item.item_category);
        if held_item_category == Some(ITEM_CATEGORY_DISCIPLINE_CARRIER) {
            let item_guid = held_item_guid?;
            let carrier_has_head = self.sessions.iter().any(|session| {
                session
                    .session
                    .script_runtime
                    .host()
                    .item_use_effect_targeting(item_guid)
                    .is_some_and(|(flags, _)| flags & DISCIPLINE_TARGET_HEAD != 0)
            });
            if !carrier_has_head {
                return None;
            }
            for session_index in 0..self.sessions.len() {
                let accepted = self.sessions[session_index]
                    .session
                    .script_runtime
                    .host_mut()
                    .actor_action_cast_item_use_effect_target(actor_guid, target_guid, item_guid);
                if accepted {
                    return Some(self.collect_post_callback_effects(session_index));
                }
            }
            return None;
        }
        let selected_flags = self
            .selected_discipline_targeting(actor_guid)
            .map(|(flags, _)| flags);
        if !status_bar_selected_head_target_allowed(held_item_category, selected_flags) {
            return None;
        }
        self.cast_selected_discipline_target(actor_guid, target_guid)
    }
}
