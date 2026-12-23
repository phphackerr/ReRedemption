//! Thing and actor bookkeeping.

use super::*;

/// The way something turned by `yaw_degrees` faces: along +Y when not turned at all.
fn planar_forward(yaw_degrees: f32) -> Option<glam::Vec2> {
    let (sin, cos) = yaw_degrees.to_radians().sin_cos();
    let forward = glam::Vec2::new(-sin, cos);
    forward.is_finite().then_some(forward)
}

impl GameRuntime {
    pub(crate) fn push_actor_shield_variant_update_if_changed(
        &self,
        actor_guid: i32,
        previous_secondary_armor_guid: Option<i32>,
        effects: &mut ScriptEffects,
    ) {
        let current_secondary_armor_guid = self
            .world_state
            .actor(actor_guid)
            .and_then(|actor| actor.secondary_armor_guid);
        if current_secondary_armor_guid == previous_secondary_armor_guid {
            return;
        }
        effects
            .render_updates
            .push(ScriptRenderUpdate::ActorShieldVariantSet { actor_guid });
    }

    pub(crate) fn push_actor_armor_variant_update_if_changed(
        &self,
        actor_guid: i32,
        previous_visible_armor_guid: Option<i32>,
        effects: &mut ScriptEffects,
    ) {
        let current_visible_armor_guid = self
            .world_state
            .actor(actor_guid)
            .and_then(|actor| actor.visible_armor_guid);
        if current_visible_armor_guid == previous_visible_armor_guid {
            return;
        }
        let armor_name =
            Self::fixed_runtime_name(&self.actor_render_armor_variant_name(actor_guid));
        effects
            .render_updates
            .push(ScriptRenderUpdate::ActorArmorVariantSet {
                actor_guid,
                armor_name,
            });
    }

    pub fn thing_belongs_to_current_location(&self, thing_guid: i32) -> bool {
        let Some(&paired_guid) = self
            .world_state
            .sequence
            .teleporter_destinations
            .get(&thing_guid)
        else {
            return true;
        };
        let Some(&own_location) = self
            .world_state
            .sequence
            .teleporter_destination_locations
            .get(&paired_guid)
        else {
            return true;
        };
        self.current_sequence_location_index()
            .is_none_or(|current_location| current_location == own_location)
    }

    pub(crate) fn thing_planar_forward(&self, thing_guid: i32) -> Option<glam::Vec2> {
        let yaw_degrees = self
            .thing_render_position(thing_guid)
            .and_then(|(session_index, thing_handle, _, _)| {
                self.render_orientations
                    .get(&(session_index, thing_handle))
                    .copied()
                    .or_else(|| {
                        self.sessions
                            .get(session_index)?
                            .frame_aux_vectors
                            .get(&thing_handle)
                            .and_then(|orientations| orientations.first().copied())
                    })
            })
            .or_else(|| {
                self.world_state
                    .thing(thing_guid)
                    .and_then(|thing| thing.orientation_bits)
                    .map(|orientation| orientation.map(f32::from_bits))
            })?[2];
        planar_forward(yaw_degrees)
    }

    pub fn actor_body_planar_clearance(
        &self,
        actor_guid: i32,
        actor_position: [f32; 3],
        target_guid: i32,
        target_position: [f32; 3],
    ) -> Option<f32> {
        let actor_shape = actor_pick_shape_from_render_bounds(
            actor_position,
            self.actor_render_bounds.get(&actor_guid).copied(),
        );
        let target_shape = actor_pick_shape_from_render_bounds(
            target_position,
            self.actor_render_bounds.get(&target_guid).copied(),
        );
        let actor_min_z = actor_shape.base.z;
        let actor_max_z = actor_min_z + actor_shape.height.max(0.0);
        let target_min_z = target_shape.base.z;
        let target_max_z = target_min_z + target_shape.height.max(0.0);
        if target_min_z > actor_max_z || actor_min_z > target_max_z {
            return None;
        }
        let dx = target_shape.base.x - actor_shape.base.x;
        let dy = target_shape.base.y - actor_shape.base.y;
        let planar_distance = (dx * dx + dy * dy).sqrt();
        let actor_radius = self.actor_body_radius(actor_guid, actor_shape.radius);
        let target_radius = self.actor_body_radius(target_guid, target_shape.radius);
        planar_distance
            .is_finite()
            .then_some(planar_distance - actor_radius - target_radius)
    }

    /// How far an actor's body reaches out from its centre: the radius of its collide shape,
    /// or, for one with no collide shape set, the width of its model.
    fn actor_body_radius(&self, actor_guid: i32, model_radius: f32) -> f32 {
        self.world_state
            .thing(actor_guid)
            .filter(|thing| {
                (THING_COLLIDE_SPHERE..=THING_COLLIDE_BBOX).contains(&thing.collide_type)
            })
            .map(|thing| f32::from_bits(thing.collide_radius_bits))
            .filter(|radius| radius.is_finite())
            .unwrap_or(model_radius)
            .max(0.0)
    }

    pub fn actor_current_stat_value(&self, actor_guid: i32, stat: i32) -> f32 {
        self.sessions
            .iter()
            .find_map(|session| {
                session
                    .session
                    .script_runtime
                    .host()
                    .actor_stat_bits_if_known(actor_guid, stat)
            })
            .map(f32::from_bits)
            .filter(|value| value.is_finite())
            .unwrap_or(0.0)
    }

    /// The turn an actor's model is drawn with, in degrees.
    pub fn actor_orientation_degrees(&self, actor_guid: i32) -> Option<[f32; 3]> {
        let (session_index, thing_handle, _, _) = self.actor_render_position(actor_guid)?;
        self.render_orientations
            .get(&(session_index, thing_handle))
            .copied()
            .or_else(|| {
                self.sessions
                    .get(session_index)?
                    .frame_aux_vectors
                    .get(&thing_handle)
                    .and_then(|orientations| orientations.first().copied())
            })
            .or_else(|| self.thing_orientation(actor_guid))
    }

    pub fn actor_planar_forward(&self, actor_guid: i32) -> Option<glam::Vec2> {
        planar_forward(self.actor_orientation_degrees(actor_guid)?[2])
    }

    pub fn actor_archetype_value(&self, actor_guid: i32) -> u8 {
        self.sessions
            .iter()
            .find_map(|session| {
                session
                    .session
                    .script_runtime
                    .host()
                    .actor_archetype(actor_guid)
            })
            .unwrap_or(0)
    }

    pub fn apply_actor_base_stat_delta(&mut self, actor_guid: i32, stat: i32, delta: f32) -> bool {
        let mut applied = false;
        for session in &mut self.sessions {
            applied |= session
                .session
                .script_runtime
                .host_mut()
                .apply_actor_base_stat_delta(actor_guid, stat, delta)
                .is_some();
        }
        if applied {
            self.keep_actor_stats(actor_guid);
        }
        applied
    }

    pub(crate) fn actor_resource_state(&self, actor_guid: i32) -> Option<(u8, i32, f32, f32)> {
        self.sessions.iter().find_map(|session| {
            let host = session.session.script_runtime.host();
            let archetype = host.actor_archetype(actor_guid).unwrap_or(0);
            let resource_stat = if archetype == 2 { 0x11 } else { 6 };
            let max_stat = if resource_stat == 6 { 16 } else { 18 };
            let current = f32::from_bits(host.actor_stat_bits_if_known(actor_guid, resource_stat)?);
            let max_value = f32::from_bits(host.actor_stat_bits_if_known(actor_guid, max_stat)?);
            (current.is_finite() && max_value.is_finite() && max_value > 0.0).then_some((
                archetype,
                resource_stat,
                current,
                max_value,
            ))
        })
    }

    pub(crate) fn actor_can_perform_action(&self, actor: &crate::RuntimeActorState) -> bool {
        self.actor_action_permission(actor.guid) == ActorActionPermission::Allowed
    }

    pub fn actor_action_permission(&self, actor_guid: i32) -> ActorActionPermission {
        if self
            .world_state
            .actor(actor_guid)
            .is_some_and(|actor| actor.send_to_pos.is_some())
        {
            return ActorActionPermission::Blocked;
        }
        self.actor_permission_on_errand(actor_guid)
    }

    /// As [`Self::actor_action_permission`], but an actor a script sent somewhere may act.
    pub(crate) fn actor_permission_on_errand(&self, actor_guid: i32) -> ActorActionPermission {
        self.actor_action_permission_with_recovery(actor_guid, true)
    }

    /// Whether an actor is still taken up by a blow, a cast or a flinch, or held from any
    /// action: its AI starts no walk until that is over.
    pub(crate) fn actor_is_busy(&self, actor_guid: i32, now: Instant) -> bool {
        self.actor_action_recovery_deadlines
            .get(&actor_guid)
            .is_some_and(|&until| now < until)
            || self
                .world_state
                .actor(actor_guid)
                .is_some_and(|actor| actor.flags2 & COMBAT_ACTOR_ACTION_LOCKED_FLAG2 != 0)
    }

    /// Whether an actor in the middle of an attack can still land a blow: as for any action,
    /// except that the recovery the attack began does not hold it back.
    pub fn actor_can_land_blow(&self, actor: &crate::RuntimeActorState) -> bool {
        actor.guid != 0
            && actor.target_guid.is_some()
            && self.actor_action_permission_with_recovery(actor.guid, false)
                == ActorActionPermission::Allowed
    }

    fn actor_action_permission_with_recovery(
        &self,
        actor_guid: i32,
        count_recovery: bool,
    ) -> ActorActionPermission {
        if actor_guid == 0 {
            return ActorActionPermission::Allowed;
        }
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return ActorActionPermission::Allowed;
        };
        if actor.restrained
            || self.feed_bites.contains_key(&actor_guid)
            || self.feed_chasers.contains(&actor_guid)
            || actor.stopped_action
            || actor.flags & THING_AF_STAKED != 0
            || actor.flags2 & COMBAT_ACTOR_ACTION_LOCKED_FLAG2 != 0
            || self.actor_effect_action_disabled.contains(&actor_guid)
            || (count_recovery
                && self
                    .actor_action_recovery_deadlines
                    .contains_key(&actor_guid))
        {
            return ActorActionPermission::Blocked;
        }
        let health = f32::from_bits(actor.health_bits);
        if !health.is_finite()
            || health <= 0.0
            || actor.flags & (THING_AF_AIPAUSED | THING_AF_NEUTRAL | THING_AF_DEAD) != 0
        {
            return ActorActionPermission::Blocked;
        }
        if self
            .world_state
            .thing(actor.guid)
            .is_some_and(|thing| thing.stopped_action || thing.animations_frozen)
        {
            return ActorActionPermission::Blocked;
        }
        if actor.still {
            ActorActionPermission::Unstill
        } else {
            ActorActionPermission::Allowed
        }
    }

    pub fn spawn_unowned_nex_thing(
        &mut self,
        anchor_guid: i32,
        template_name: &str,
        position: [f32; 3],
        orientation: [f32; 3],
    ) -> ProjectileFireReport {
        let template_name = template_name.trim();
        if anchor_guid == 0 || template_name.is_empty() {
            return ProjectileFireReport::default();
        }
        let Some(session_index) = self
            .sessions
            .iter()
            .position(|_| self.world_state.thing(anchor_guid).is_some())
        else {
            return ProjectileFireReport::default();
        };
        let Some(thing_guid) = self.sessions[session_index]
            .session
            .script_runtime
            .host_mut()
            .spawn_unowned_thing_from_template(template_name)
        else {
            return ProjectileFireReport::default();
        };
        let (new_commands, render_updates) =
            self.apply_new_world_commands_for_session(session_index);
        self.seed_thing_position(thing_guid, position);
        self.seed_thing_orientation(thing_guid, orientation);
        let place = crate::sim::save::origins::thing_matrix(position, orientation);
        self.first_places.insert(thing_guid, place);
        ProjectileFireReport {
            projectile_guid: Some(thing_guid),
            new_world_commands: new_commands.len(),
            render_updates,
        }
    }

    /// Has a thing stay where another's bone is until one of them goes. Returns what that
    /// changes on screen.
    pub fn fasten_thing(&mut self, parent_guid: i32, child_guid: i32, bone: i32) -> ScriptEffects {
        const GOES_WITH_PARENT: i32 = 0x1;
        const TURNS_WITH_PARENT: i32 = 0x8000;
        let mut effects = ScriptEffects::default();
        if let Some(session) = self.sessions.first_mut() {
            let host = session.session.script_runtime.host_mut();
            host.thing_attach(&[
                crate::CodexHostValue::Int(parent_guid),
                crate::CodexHostValue::Int(child_guid),
                crate::CodexHostValue::Int(bone),
                crate::CodexHostValue::Null,
                crate::CodexHostValue::Int(GOES_WITH_PARENT | TURNS_WITH_PARENT),
            ]);
            self.collect_new_world_command_effects(0, &mut effects, 0);
        }
        effects
    }

    /// Has a thing leave the world `lifetime_ms` from now.
    pub fn limit_thing_life(&mut self, thing_guid: i32, lifetime_ms: u32) {
        let now_ms = self.game_time_ms_at(re_core::clock::now());
        self.seed_thing_expire_time(thing_guid, now_ms.wrapping_add(lifetime_ms) as i32);
    }

    pub fn thing_foley_name(&self, thing_guid: i32) -> Option<String> {
        let handle = self
            .world_state
            .thing(thing_guid)
            .and_then(|thing| thing.foley_name);
        self.resolve_optional_string_handle(handle)
            .or_else(|| self.carried_looks.get(&thing_guid)?.foley_name.clone())
    }

    /// How scripts have made a thing look: what this scene's gave it, over what it came in
    /// with.
    pub fn thing_look(&self, player_guid: i32) -> PersistentPlayerLook {
        // A name's handle means something only to the script session that gave it.
        let name_given =
            |current: Option<u32>,
             given: fn(&crate::RuntimeWorldCommand) -> Option<(i32, Option<u32>)>| {
                current?;
                self.sessions.iter().rev().find_map(|session| {
                    let host = session.session.script_runtime.host();
                    let (_, handle) = host
                        .world_commands()
                        .iter()
                        .rev()
                        .filter_map(given)
                        .find(|&(guid, _)| guid == player_guid)?;
                    (handle == current)
                        .then(|| host.string_value(current?).map(str::to_owned))
                        .flatten()
                })
            };
        let thing = self.world_state.thing(player_guid);
        let player = self.world_state.players.get(&player_guid);
        let carried = self
            .carried_looks
            .get(&player_guid)
            .cloned()
            .unwrap_or_default();
        PersistentPlayerLook {
            model_name: name_given(thing.and_then(|thing| thing.model_name), |command| {
                match *command {
                    crate::RuntimeWorldCommand::ThingSetModel {
                        thing_guid,
                        model_name,
                    } => Some((thing_guid, model_name)),
                    _ => None,
                }
            })
            .or(carried.model_name),
            head_model_name: name_given(
                player.and_then(|player| player.head_model_name),
                |command| match *command {
                    crate::RuntimeWorldCommand::PlayerSetHeadModel {
                        player_guid,
                        head_model_name,
                    } => Some((player_guid, head_model_name)),
                    _ => None,
                },
            )
            .or(carried.head_model_name),
            foley_name: name_given(thing.and_then(|thing| thing.foley_name), |command| {
                match *command {
                    crate::RuntimeWorldCommand::ThingSetFoley {
                        thing_guid,
                        foley_name,
                    } => Some((thing_guid, foley_name)),
                    _ => None,
                }
            })
            .or(carried.foley_name),
        }
    }

    /// The thing's current description key (its display name in the string tables), as the
    /// scene gave it or a script last set it.
    pub fn thing_description_key(&self, thing_guid: i32) -> Option<String> {
        self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .thing_description_key(thing_guid)
                .map(str::to_owned)
        })
    }

    /// The guid and template of the weapon the actor fights with when it holds none.
    pub(crate) fn actor_unarmed_weapon_record(&self, actor_guid: i32) -> Option<(u32, String)> {
        let weapon = self.world_state.actor(actor_guid)?.unarmed_guid?;
        Some((
            u32::try_from(weapon).ok()?,
            self.thing_template_name(weapon)?,
        ))
    }

    /// The guids of what the actor has on, in the slots the game saves them in: the weapon it
    /// fights with, the one an override put aside, its visible armour, its secondary armour,
    /// the shield an override put aside and its utility item.
    pub(crate) fn actor_equipped_guids(&self, actor_guid: i32) -> [u32; 6] {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return [0; 6];
        };
        let guid = |guid: Option<i32>| guid.and_then(|g| u32::try_from(g).ok()).unwrap_or(0);
        let own_weapon = guid(actor.current_weapon_guid.or(actor.unarmed_guid));
        let secondary_armor = guid(actor.secondary_armor_guid);
        match actor.override_weapon {
            // An override puts the actor's own weapon aside, and its shield when it says so.
            Some(state) => [
                guid(Some(state.weapon_guid)),
                own_weapon,
                guid(actor.visible_armor_guid),
                if state.remove_shield {
                    0
                } else {
                    secondary_armor
                },
                if state.remove_shield {
                    secondary_armor
                } else {
                    0
                },
                guid(actor.utility_item_guid),
            ],
            None => [
                own_weapon,
                0,
                guid(actor.visible_armor_guid),
                secondary_armor,
                0,
                guid(actor.utility_item_guid),
            ],
        }
    }

    /// The guid and template of the weapon a script made the actor fight with in place of its
    /// own.
    pub(crate) fn actor_override_weapon_record(
        &self,
        actor_guid: i32,
    ) -> Option<re_save::nsg::OverrideWeapon> {
        let state = self.world_state.actor(actor_guid)?.override_weapon?;
        Some(re_save::nsg::OverrideWeapon {
            guid: u32::try_from(state.weapon_guid)
                .ok()
                .filter(|&guid| guid != 0)?,
            template: self.resolve_optional_string_handle(state.weapon_template)?,
            attack_mode: self
                .weapon_active_attack_modes
                .get(&state.weapon_guid)
                .map(|&mode| mode as u8),
        })
    }

    /// The template of the shape the actor took, and the flags it took it with.
    pub(crate) fn actor_shape_record(&self, actor_guid: i32) -> Option<(String, u32)> {
        let state = self.world_state.actor(actor_guid)?.shape_shift?;
        Some((
            self.resolve_optional_string_handle(state.template_name)?,
            state.flags as u32,
        ))
    }

    pub fn thing_template_name(&self, thing_guid: i32) -> Option<String> {
        let handle = self.world_state.thing(thing_guid)?.template_name?;
        self.resolve_optional_string_handle(Some(handle))
    }

    pub(crate) fn seed_actor_flags(&mut self, actor_guid: i32, flags: i32, flags2: bool) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_actor_flags(actor_guid, flags, flags2);
        }
    }

    pub(crate) fn seed_actor_still(&mut self, actor_guid: i32, still: bool) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_actor_still(actor_guid, still);
        }
    }

    pub fn seed_thing_velocity(&mut self, thing_guid: i32, velocity: [f32; 3]) {
        let velocity_bits = velocity.map(f32::to_bits);
        if let Some(thing) = self.world_state.things.get_mut(&thing_guid) {
            thing.velocity_bits = Some(velocity_bits);
        }
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_thing_velocity_bits(thing_guid, velocity_bits, false);
        }
    }

    pub fn seed_thing_rot_velocity_bits(&mut self, thing_guid: i32, velocity_bits: [u32; 3]) {
        if let Some(thing) = self.world_state.things.get_mut(&thing_guid) {
            thing.rot_velocity_bits = Some(velocity_bits);
        }
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_thing_velocity_bits(thing_guid, velocity_bits, true);
        }
    }

    pub fn seed_thing_physics_flags(&mut self, thing_guid: i32, flags: i32) {
        if let Some(thing) = self.world_state.things.get_mut(&thing_guid) {
            thing.physics_flags = flags;
        }
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_thing_physics_flags(thing_guid, flags);
        }
    }

    pub fn seed_thing_expire_time(&mut self, thing_guid: i32, expire_time_ms: i32) {
        self.world_state
            .seed_thing_expire_time(thing_guid, expire_time_ms);
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_thing_expire_time(thing_guid, expire_time_ms);
        }
    }

    pub fn integrate_thing_rotational_velocity(
        &mut self,
        thing_guid: i32,
        simulation_dt: f32,
    ) -> Vec<ScriptRenderUpdate> {
        let Some(thing) = self.world_state.thing(thing_guid) else {
            return Vec::new();
        };
        let orientation = thing
            .orientation_bits
            .map(|bits| bits.map(f32::from_bits))
            .unwrap_or([0.0; 3]);
        let Some(rotational_velocity) = thing
            .rot_velocity_bits
            .map(|bits| bits.map(f32::from_bits))
            .filter(|velocity| velocity.iter().all(|value| value.is_finite()))
        else {
            return Vec::new();
        };
        let next_orientation = re_scene::integrate_game_thing_rotational_velocity(
            orientation,
            rotational_velocity,
            simulation_dt,
        );
        if next_orientation == orientation {
            return Vec::new();
        }
        let Ok(thing_handle) = u32::try_from(thing_guid) else {
            return Vec::new();
        };
        let mut updates = Vec::new();
        for (session_index, session) in self.sessions.iter().enumerate() {
            if let Some(update) = set_orientation_render_update_for_session(
                session_index,
                session,
                &self.render_positions,
                &mut self.render_orientations,
                thing_handle,
                next_orientation,
            ) {
                updates.push(update);
            }
        }
        self.seed_thing_orientation(thing_guid, next_orientation);
        updates
    }

    pub fn seed_thing_template_metadata(
        &mut self,
        thing_guid: i32,
        metadata: re_scene::ThingTemplateMetadata,
    ) {
        // The renderer replays spawn events after loading. Applying template defaults
        // twice would reset the flags, charges and container state just restored.
        if self.saved_spawns.values().any(|&id| id == thing_guid)
            && self.thing_game_types.contains_key(&thing_guid)
        {
            return;
        }
        if let Some(game_type) = metadata.thing_type {
            self.thing_game_types.insert(thing_guid, game_type);
            let kind = runtime_kind_for_thing_type(game_type);
            self.world_state.seed_thing_kind(thing_guid, kind);
            for session in &mut self.sessions {
                session
                    .session
                    .script_runtime
                    .host_mut()
                    .register_thing_kind(thing_guid, kind);
            }
        }
        if matches!(metadata.thing_type, Some(1 | 5 | 6)) {
            // The spawn may already have assigned an amount before the renderer
            // resolves the template. Use it in every session that can pick up the item.
            let charges = self
                .sessions
                .iter()
                .find_map(|s| s.session.script_runtime.host().item_charges(thing_guid))
                .unwrap_or(metadata.item_charges);
            // Its flags may have changed since it was made too.
            let flags = self
                .world_state
                .item_flags
                .get(&thing_guid)
                .map_or(metadata.item_flags, |&flags| flags as u32);
            for session in &mut self.sessions {
                let host = session.session.script_runtime.host_mut();
                host.seed_item_template_profile(
                    thing_guid,
                    metadata.item_equip_slot_mask,
                    metadata.item_icon_size_code,
                    metadata.item_category,
                    metadata.item_subtype,
                    flags,
                    charges,
                    metadata.weapon_attack_flags,
                );
                host.seed_item_value(thing_guid, metadata.item_value);
                host.seed_item_sell_mask(thing_guid, metadata.item_sell_mask);
                host.seed_item_template_effects_from_metadata(thing_guid, metadata);
                host.seed_item_use_effect_name(thing_guid, metadata.item_use_effect_name);
                host.seed_item_use_effect_level(thing_guid, metadata.item_use_effect_level);
                host.seed_item_requirements(
                    thing_guid,
                    metadata.item_requirements,
                    metadata.item_requirement_count,
                );
            }
        }
        let flags = metadata.thing_flags.unwrap_or(0) as i32;
        self.world_state.seed_thing_flags(thing_guid, flags);
        self.seed_thing_flags(thing_guid, flags);
        self.seed_thing_move_type(thing_guid, metadata.move_type);
        self.world_state.seed_thing_collision_profile(
            thing_guid,
            metadata.collide_type,
            metadata.collide_radius_bits,
            metadata.collide_height_bits,
        );
        self.thing_proximity_radius_bits
            .insert(thing_guid, metadata.proximity_radius_bits);
        self.seed_thing_collision_profile(
            thing_guid,
            metadata.collide_type,
            metadata.collide_radius_bits,
            metadata.collide_height_bits,
        );
        self.world_state.seed_container_profile(
            thing_guid,
            metadata.container_flags,
            metadata.container_health_bits,
        );
        self.world_state
            .seed_thing_hit_sound_class(thing_guid, metadata.hit_sound_class);
        self.seed_thing_velocity(
            thing_guid,
            metadata.linear_velocity_bits.map(f32::from_bits),
        );
        self.seed_thing_rot_velocity_bits(thing_guid, metadata.rotational_velocity_bits);
        if metadata.thing_type == Some(4) {
            let flags = i32::try_from(metadata.projectile_flags).unwrap_or(i32::MAX);
            self.world_state.seed_projectile_profile(
                thing_guid,
                flags,
                metadata.projectile_damage,
                metadata.projectile_damage_type,
            );
            for session in &mut self.sessions {
                session
                    .session
                    .script_runtime
                    .host_mut()
                    .seed_projectile_profile(
                        thing_guid,
                        flags,
                        metadata.projectile_damage,
                        metadata.projectile_damage_type,
                    );
            }
        }
    }

    pub fn add_thing_flags(&mut self, thing_guid: i32, flags_to_add: i32) {
        let flags = match self.world_state.things.get_mut(&thing_guid) {
            Some(thing) => {
                thing.flags |= flags_to_add;
                thing.flags
            }
            None => return,
        };
        self.seed_thing_flags(thing_guid, flags);
    }

    pub fn seed_thing_flags(&mut self, thing_guid: i32, flags: i32) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_thing_flags(thing_guid, flags);
        }
    }

    pub(crate) fn seed_thing_template_name(&mut self, thing_guid: i32, template_name: Option<u32>) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_thing_template_name(thing_guid, template_name);
        }
    }

    pub(crate) fn seed_actor_shape_shift(&mut self, actor_guid: i32, template_name: Option<u32>) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_actor_shape_shift(actor_guid, template_name);
        }
    }

    pub(crate) fn seed_actor_shape_shift_ended(&mut self, actor_guid: i32) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_actor_shape_shift_ended(actor_guid);
        }
    }

    pub(crate) fn advance_expired_things(
        &mut self,
        now: Instant,
        report: &mut ScriptAdvanceReport,
    ) {
        if self.sessions.is_empty() {
            return;
        }
        let game_time_ms = self.game_time_ms_at(now);
        let expired = self
            .world_state
            .things
            .values()
            .filter(|thing| runtime_thing_expire_deadline_passed(thing, game_time_ms))
            .map(|thing| thing.guid)
            .collect::<Vec<_>>();
        for thing_guid in expired {
            if !self.sessions[0]
                .session
                .script_runtime
                .host_mut()
                .queue_thing_remove(thing_guid)
            {
                continue;
            }
            let effects = self.collect_post_callback_effects(0);
            report.new_world_commands += effects.new_world_commands;
            report.render_updates.extend(effects.render_updates);
            report.sequence_events.extend(effects.sequence_events);
        }
    }
}
