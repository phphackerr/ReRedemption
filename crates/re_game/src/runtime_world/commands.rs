//! Applying host world commands to the world state.

use super::*;

impl RuntimeWorldState {
    pub fn seed_starting_inventory_item(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        template_name: Option<u32>,
        kind: RuntimeThingKind,
        item_flags: i32,
        slot_code: u32,
        item_category: u32,
        item_subtype: u32,
        charges: i32,
        effects: &[RuntimeItemTemplateEffectState],
    ) {
        if actor_guid == 0 || item_guid == 0 {
            return;
        }
        if let Some(thing) = self.thing_mut(item_guid) {
            thing.kind = merge_runtime_thing_kind(thing.kind, kind);
            thing.in_world = false;
            thing.owner_guid = Some(actor_guid);
            thing.template_name = template_name;
            thing.item_template_effects = effects.to_vec();
            thing.item_inventory_slot_code = slot_code;
            thing.item_category = item_category;
            thing.item_subtype = item_subtype;
            thing.item_charges = charges;
        }
        self.item_flags.insert(item_guid, item_flags);
        if let Some(actor) = self.actor_mut(actor_guid) {
            actor.inventory.retain(|guid| *guid != item_guid);
            if item_guid != 0 {
                actor.inventory.insert(0, item_guid);
            }
            if item_flags & 0x0020_0000 != 0 {
                match item_category {
                    1 => actor.current_weapon_guid = Some(item_guid),
                    3 => actor.secondary_armor_guid = Some(item_guid),
                    8 => actor.visible_armor_guid = Some(item_guid),
                    10 => actor.utility_item_guid = Some(item_guid),
                    _ => {}
                }
            }
        }
    }

    /// Tells what an item is that lies in the scene or was made in play.
    pub fn seed_item_template_state(&mut self, item_guid: i32, item: RuntimeItemTemplateState) {
        if item_guid == 0 {
            return;
        }
        if let Some(thing) = self.thing_mut(item_guid) {
            thing.item_category = item.category;
            thing.item_subtype = item.subtype;
            thing.item_charges = item.charges;
            thing.item_template_effects = item.effects;
        }
        self.item_flags.insert(item_guid, item.flags);
    }

    /// Gives the actor the weapon its template made for it to fight with when it holds none.
    pub fn seed_unarmed_weapon(
        &mut self,
        actor_guid: i32,
        weapon_guid: i32,
        template_name: Option<u32>,
    ) {
        if actor_guid == 0 || weapon_guid == 0 || self.actor(actor_guid).is_none() {
            return;
        }
        if let Some(thing) = self.thing_mut(weapon_guid) {
            thing.kind = merge_runtime_thing_kind(thing.kind, RuntimeThingKind::Weapon);
            thing.in_world = false;
            thing.owner_guid = Some(actor_guid);
            thing.template_name = template_name;
        }
        if let Some(actor) = self.actor_mut(actor_guid) {
            actor.unarmed_guid = Some(weapon_guid);
        }
    }

    pub fn from_scene_plan(plan: &CodexSceneScriptPlan) -> Self {
        let mut state = Self::default();
        state.seed_scene_plan(plan);
        state
    }

    pub(crate) fn seed_scene_plan(&mut self, plan: &CodexSceneScriptPlan) {
        for thing_index in 0..plan.thing_count {
            let Ok(thing_guid) = i32::try_from(plan.thing_handle(thing_index)) else {
                continue;
            };
            let Some(thing) = self.thing_mut(thing_guid) else {
                continue;
            };
            if let Some(positions) = plan.thing_frame_positions.get(thing_index) {
                thing.frame_count = i32::try_from(positions.len()).unwrap_or(i32::MAX);
                thing.frame_position_bits = positions
                    .iter()
                    .enumerate()
                    .filter_map(|(frame_index, position)| {
                        i32::try_from(frame_index)
                            .ok()
                            .map(|frame_index| (frame_index, *position))
                    })
                    .collect();
            }
            if let Some(orientations) = plan.thing_frame_aux_vectors.get(thing_index) {
                thing.frame_count = thing
                    .frame_count
                    .max(i32::try_from(orientations.len()).unwrap_or(i32::MAX));
                thing.frame_orientation_bits = orientations
                    .iter()
                    .enumerate()
                    .filter_map(|(frame_index, orientation)| {
                        i32::try_from(frame_index)
                            .ok()
                            .map(|frame_index| (frame_index, *orientation))
                    })
                    .collect();
            }
        }

        for binding in &plan.script_bindings {
            for arg in &binding.constructor_args {
                let CodexSceneConstructorArg::SceneThing {
                    thing_handle,
                    class_name,
                    ..
                } = arg
                else {
                    continue;
                };
                let Ok(thing_guid) = i32::try_from(*thing_handle) else {
                    continue;
                };
                let kind = RuntimeThingKind::from_codex_class_name(class_name);
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.kind = merge_runtime_thing_kind(thing.kind, kind);
                }
                match kind {
                    RuntimeThingKind::Player => {
                        self.player_mut(thing_guid);
                    }
                    RuntimeThingKind::Actor => {
                        self.actor_mut(thing_guid);
                    }
                    _ => {}
                }
            }
        }
    }

    pub fn seed_container_profile(
        &mut self,
        thing_guid: i32,
        container_flags: i32,
        health_bits: u32,
    ) {
        if let Some(thing) = self.thing_mut(thing_guid) {
            thing.container_flags = container_flags;
            thing.container_health_bits = health_bits;
        }
    }

    #[cfg(test)]
    pub(crate) fn mark_container_opened(&mut self, thing_guid: i32) {
        if let Some(thing) = self.thing_mut(thing_guid) {
            thing.open_container();
        }
    }

    /// Takes health from a closed container that can be broken, and tells what is left of it.
    pub(crate) fn damage_container(&mut self, thing_guid: i32, damage: f32) -> Option<f32> {
        if !damage.is_finite() {
            return None;
        }
        let thing = self.things.get_mut(&thing_guid)?;
        if !thing.is_breakable_container() {
            return None;
        }
        let health = f32::from_bits(thing.container_health_bits) - damage;
        thing.container_health_bits = health.to_bits();
        Some(health)
    }

    pub fn apply_host_commands(&mut self, host: &RuntimeCodexHost) {
        self.apply_command_log(host.world_commands());
    }

    pub(crate) fn apply_command_log(&mut self, commands: &[RuntimeWorldCommand]) {
        let start = self.applied_host_command_count.min(commands.len());
        for command in &commands[start..] {
            self.apply_command(command);
        }
        self.applied_host_command_count = commands.len();
    }

    pub(crate) fn apply_commands<'a>(
        &mut self,
        commands: impl IntoIterator<Item = &'a RuntimeWorldCommand>,
    ) {
        for command in commands {
            self.apply_command(command);
        }
    }

    pub fn apply_command(&mut self, command: &RuntimeWorldCommand) {
        self.applied_command_count = self.applied_command_count.saturating_add(1);
        match *command {
            RuntimeWorldCommand::ModelPreload { model_name } => {
                self.preloaded_models.insert(model_name);
            }
            RuntimeWorldCommand::TeleportPartyToConversation {
                actor_guid,
                entrance_num,
            } => {
                self.sequence.last_party_teleport = Some(RuntimePartyTeleportState {
                    kind: RuntimePartyTeleportKind::Conversation,
                    actor_guid,
                    entrance_num,
                });
            }
            RuntimeWorldCommand::TeleportPartyToEntrance {
                actor_guid,
                entrance_num,
            } => {
                self.sequence.last_party_teleport = Some(RuntimePartyTeleportState {
                    kind: RuntimePartyTeleportKind::Entrance,
                    actor_guid,
                    entrance_num,
                });
            }
            RuntimeWorldCommand::SoundCreateAtThing {
                sound_guid,
                script_guid,
                name,
                min_dist_bits,
                max_dist_bits,
                volume,
                pan,
                flags,
                thing_guid,
            } => {
                self.sounds.insert(
                    sound_guid,
                    RuntimeSoundState {
                        sound_guid,
                        script_guid,
                        name,
                        min_dist_bits,
                        max_dist_bits,
                        volume,
                        pan,
                        flags,
                        thing_guid,
                    },
                );
            }
            RuntimeWorldCommand::SoundCreateLocal {
                sound_guid,
                script_guid,
                name,
                volume,
                pan,
                flags,
                ..
            } => {
                self.sounds.insert(
                    sound_guid,
                    RuntimeSoundState {
                        sound_guid,
                        script_guid,
                        name,
                        min_dist_bits: 0.0f32.to_bits(),
                        max_dist_bits: 0.0f32.to_bits(),
                        volume,
                        pan,
                        flags,
                        thing_guid: 0,
                    },
                );
            }
            RuntimeWorldCommand::SoundCreateAtPos {
                sound_guid,
                script_guid,
                name,
                min_dist_bits,
                max_dist_bits,
                volume,
                pan,
                flags,
                ..
            } => {
                self.sounds.insert(
                    sound_guid,
                    RuntimeSoundState {
                        sound_guid,
                        script_guid,
                        name,
                        min_dist_bits,
                        max_dist_bits,
                        volume,
                        pan,
                        flags,
                        thing_guid: 0,
                    },
                );
            }
            RuntimeWorldCommand::SoundPlayVoice {
                source_guid,
                voice_id,
                volume,
            } => {
                let sound = self.sounds.entry(source_guid).or_insert(RuntimeSoundState {
                    sound_guid: source_guid,
                    script_guid: 0,
                    name: voice_id,
                    min_dist_bits: 0.0f32.to_bits(),
                    max_dist_bits: 0.0f32.to_bits(),
                    volume,
                    pan: 0,
                    flags: 0,
                    thing_guid: source_guid,
                });
                sound.name = voice_id;
                sound.volume = volume;
            }
            RuntimeWorldCommand::SoundStop { sound_guid } => {
                self.sounds.remove(&sound_guid);
            }
            RuntimeWorldCommand::SoundStartMusic { .. }
            | RuntimeWorldCommand::SoundStopMusic
            | RuntimeWorldCommand::SoundSetMusicVolume { .. }
            | RuntimeWorldCommand::SoundStartAmbient { .. }
            | RuntimeWorldCommand::SoundStopAmbient
            | RuntimeWorldCommand::SoundSetAmbientVolume { .. } => {}
            RuntimeWorldCommand::MaterialSetFrame { material, frame } => {
                self.materials.entry(material).or_default().frame = frame;
            }
            RuntimeWorldCommand::LightStyleSetEnabled {
                light_style,
                enabled,
            } => {
                self.light_styles.insert(light_style, enabled);
            }
            RuntimeWorldCommand::ThingLookAtThing {
                thing_guid,
                target_guid,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.look_at_guid = Some(target_guid);
                    thing.look_at_position_array = None;
                    thing.look_at_position_bits = None;
                }
            }
            RuntimeWorldCommand::ThingLookAtPos {
                thing_guid,
                position_array,
                position_bits,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.look_at_guid = None;
                    thing.look_at_position_array = position_array;
                    thing.look_at_position_bits = position_bits;
                }
            }
            RuntimeWorldCommand::ThingPlayMotionSetMode {
                thing_guid,
                motion_set_mode,
                motion,
                speed_bits,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    let state = Some(RuntimeMotionState {
                        motion_set_mode,
                        motion,
                        speed_bits,
                    });
                    if motion {
                        thing.motion = state;
                    } else {
                        thing.action = state;
                    }
                    thing.stopped = false;
                    thing.stopped_motion = false;
                }
            }
            RuntimeWorldCommand::ThingRotatePivot {
                thing_guid,
                frame_num,
                duration_bits,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.rotate_pivot = Some(RuntimeRotatePivotState {
                        frame_num,
                        duration_bits,
                    });
                    thing.stopped = false;
                    thing.stopped_motion = false;
                }
            }
            RuntimeWorldCommand::ThingMoveToFrame {
                thing_guid,
                frame_num,
                speed_bits,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.goal_frame = frame_num.max(0);
                    thing.move_to_frame = Some(RuntimeMoveToFrameState {
                        frame_num,
                        speed_bits,
                    });
                    thing.stopped = false;
                    thing.stopped_motion = false;
                }
            }
            RuntimeWorldCommand::ThingAllocateFrames {
                thing_guid,
                new_frame_count,
                ..
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.frame_count = new_frame_count.max(0);
                    if thing.frame_count == 0 {
                        thing.current_frame = 0;
                        thing.goal_frame = 0;
                    } else {
                        thing.current_frame = thing.current_frame.clamp(0, thing.frame_count - 1);
                        thing.goal_frame = thing.goal_frame.clamp(0, thing.frame_count - 1);
                    }
                }
            }
            RuntimeWorldCommand::ThingClearFrames { thing_guid, .. } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.frame_count = 0;
                    thing.current_frame = 0;
                    thing.goal_frame = 0;
                    thing.frame_positions.clear();
                    thing.frame_position_bits.clear();
                    thing.frame_orientations.clear();
                    thing.frame_orientation_bits.clear();
                    thing.move_to_frame = None;
                }
            }
            RuntimeWorldCommand::ThingSetFramePosition {
                thing_guid,
                frame_num,
                position_array,
                position_bits,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.frame_positions.insert(frame_num, position_array);
                    if let Some(position_bits) = position_bits {
                        thing.frame_position_bits.insert(frame_num, position_bits);
                    }
                    thing.frame_count = thing.frame_count.max(frame_num.saturating_add(1));
                }
            }
            RuntimeWorldCommand::ThingSetFrameOrientation {
                thing_guid,
                frame_num,
                orientation_array,
                orientation_bits,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing
                        .frame_orientations
                        .insert(frame_num, orientation_array);
                    if let Some(orientation_bits) = orientation_bits {
                        thing
                            .frame_orientation_bits
                            .insert(frame_num, orientation_bits);
                    }
                    thing.frame_count = thing.frame_count.max(frame_num.saturating_add(1));
                }
            }
            RuntimeWorldCommand::ThingStop { thing_guid } => {
                // Stopping a thing halts its movement; what its model plays is left alone.
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.goal_frame = thing.current_frame;
                    thing.stopped = true;
                    thing.move_to_frame = None;
                    thing.rotate_pivot = None;
                }
            }
            RuntimeWorldCommand::ThingStopMotion { thing_guid } => {
                // Only the motion channel stops; an action, and any movement, carry on.
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.stopped_motion = true;
                    thing.motion = None;
                }
            }
            RuntimeWorldCommand::ThingStopAction { thing_guid } => {
                // Only the action on the model goes; the thing stays free to act.
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.action = None;
                }
            }
            RuntimeWorldCommand::ThingSetAnimationsFrozen {
                thing_guid,
                new_state,
                ..
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.animations_frozen = new_state;
                }
            }
            RuntimeWorldCommand::ThingSetEmitterEnabled {
                thing_guid,
                enabled,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.emitter_enabled = Some(enabled);
                }
            }
            RuntimeWorldCommand::ThingTrigger {
                thing_guid,
                triggerer_guid,
                trigger_id,
                params,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.last_trigger = Some(RuntimeTriggerState {
                        triggerer_guid,
                        trigger_id,
                        params,
                    });
                    thing.trigger_count = thing.trigger_count.saturating_add(1);
                }
            }
            RuntimeWorldCommand::ThingAttach {
                thing_guid,
                attach_guid,
                attach_bone,
                offset_array,
                offset_bits,
                flags,
            } => {
                if let Some(thing) = self.thing_mut(attach_guid) {
                    thing.attachment = Some(RuntimeAttachmentState {
                        attach_guid: thing_guid,
                        attach_bone,
                        offset_array,
                        offset_bits,
                        flags,
                    });
                }
            }
            RuntimeWorldCommand::ThingDetach {
                thing_guid: _,
                detach_guid,
                autoremove: _,
            } => {
                if let Some(thing) = self.thing_mut(detach_guid) {
                    thing.attachment = None;
                }
            }
            RuntimeWorldCommand::ThingFireProjectileAtThing {
                owner_guid,
                projectile_guid,
                template_name,
                target_guid,
                fire_offset_array,
                fire_offset_bits,
            } => {
                if let Some(projectile) = self.thing_mut(projectile_guid) {
                    projectile.kind = RuntimeThingKind::Projectile;
                    projectile.owner_guid = Some(owner_guid);
                    projectile.template_name = template_name;
                    projectile.projectile_flags = 0;
                    projectile.projectile_damage = 10;
                    projectile.projectile_damage_type = 0;
                }
                if let Some(owner) = self.thing_mut(owner_guid) {
                    owner.fired_projectiles.push(RuntimeProjectileFireState {
                        projectile_guid,
                        template_name,
                        target_guid,
                        target_position_array: None,
                        target_position_bits: None,
                        fire_offset_array,
                        fire_offset_bits,
                    });
                }
            }
            RuntimeWorldCommand::ThingFireProjectileAtPos {
                owner_guid,
                projectile_guid,
                template_name,
                target_position_array,
                target_position_bits,
                fire_offset_array,
                fire_offset_bits,
            } => {
                if let Some(projectile) = self.thing_mut(projectile_guid) {
                    projectile.kind = RuntimeThingKind::Projectile;
                    projectile.owner_guid = Some(owner_guid);
                    projectile.template_name = template_name;
                    projectile.projectile_flags = 0;
                    projectile.projectile_damage = 10;
                    projectile.projectile_damage_type = 0;
                }
                if let Some(owner) = self.thing_mut(owner_guid) {
                    owner.fired_projectiles.push(RuntimeProjectileFireState {
                        projectile_guid,
                        template_name,
                        target_guid: 0,
                        target_position_array,
                        target_position_bits,
                        fire_offset_array,
                        fire_offset_bits,
                    });
                }
            }
            RuntimeWorldCommand::ProjectileSetFlags {
                projectile_guid,
                new_flags,
                ..
            } => {
                if let Some(projectile) = self.thing_mut(projectile_guid) {
                    projectile.kind = RuntimeThingKind::Projectile;
                    projectile.projectile_flags = new_flags;
                }
            }
            RuntimeWorldCommand::ProjectileSetDamage {
                projectile_guid,
                new_damage,
                ..
            } => {
                if let Some(projectile) = self.thing_mut(projectile_guid) {
                    projectile.kind = RuntimeThingKind::Projectile;
                    projectile.projectile_damage = new_damage;
                }
            }
            RuntimeWorldCommand::ProjectileSetDamageType {
                projectile_guid,
                new_damage_type,
                ..
            } => {
                if let Some(projectile) = self.thing_mut(projectile_guid) {
                    projectile.kind = RuntimeThingKind::Projectile;
                    projectile.projectile_damage_type = new_damage_type;
                }
            }
            RuntimeWorldCommand::ProjectileSetOwner {
                projectile_guid,
                new_owner_guid,
                ..
            } => {
                if let Some(projectile) = self.thing_mut(projectile_guid) {
                    projectile.kind = RuntimeThingKind::Projectile;
                    projectile.owner_guid = (new_owner_guid != 0).then_some(new_owner_guid);
                }
            }
            RuntimeWorldCommand::ActorOverrideWeapon {
                actor_guid,
                weapon_guid,
                weapon_template,
                remove_shield,
                remove_hands,
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.override_weapon = Some(RuntimeActorOverrideWeaponState {
                        weapon_guid,
                        weapon_template,
                        remove_shield,
                        remove_hands,
                    });
                }
            }
            RuntimeWorldCommand::ThingSpawn {
                owner_guid,
                spawned_guid,
                template_name,
                near_distance_bits,
                near_flags,
            } => {
                let owner_transform = (owner_guid != 0)
                    .then(|| {
                        self.thing(owner_guid)
                            .map(|owner| (owner.position_bits, owner.orientation_bits))
                    })
                    .flatten();
                if let Some(thing) = self.thing_mut(spawned_guid) {
                    thing.owner_guid = (owner_guid != 0).then_some(owner_guid);
                    thing.template_name = template_name;
                    thing.near_distance_bits = near_distance_bits;
                    thing.near_flags = near_flags;
                    thing.removed = false;
                    if let Some((position_bits, orientation_bits)) = owner_transform {
                        thing.position_bits = position_bits;
                        thing.orientation_bits = orientation_bits;
                    }
                }
                self.removed_thing_guids.remove(&spawned_guid);
            }
            RuntimeWorldCommand::ThingSetFlags {
                thing_guid,
                new_flags,
                ..
            }
            | RuntimeWorldCommand::ThingClearFlags {
                thing_guid,
                new_flags,
                ..
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.flags = new_flags;
                }
            }
            RuntimeWorldCommand::ThingSetRenderFlags {
                thing_guid,
                new_flags,
                ..
            }
            | RuntimeWorldCommand::ThingClearRenderFlags {
                thing_guid,
                new_flags,
                ..
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.render_flags = new_flags;
                }
            }
            RuntimeWorldCommand::ThingSetPhysicsFlags {
                thing_guid,
                new_flags,
                ..
            }
            | RuntimeWorldCommand::ThingClearPhysicsFlags {
                thing_guid,
                new_flags,
                ..
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.physics_flags = new_flags;
                }
            }
            RuntimeWorldCommand::ThingSetExpireTime {
                thing_guid,
                new_expire_time,
                ..
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.expire_time_ms = new_expire_time;
                }
            }
            RuntimeWorldCommand::ThingSetMoveType {
                thing_guid,
                new_move_type,
                ..
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.move_type = new_move_type;
                }
            }
            RuntimeWorldCommand::ThingSetCollideType {
                thing_guid,
                new_collide_type,
                ..
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.collide_type = new_collide_type;
                }
            }
            RuntimeWorldCommand::ThingSetCollideRadius {
                thing_guid,
                new_radius_bits,
                ..
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.collide_radius_bits = new_radius_bits;
                }
            }
            RuntimeWorldCommand::ThingSetCollideHeight {
                thing_guid,
                new_height_bits,
                ..
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.collide_height_bits = new_height_bits;
                }
            }
            RuntimeWorldCommand::ThingSetVelocity {
                thing_guid,
                velocity_array,
                velocity_bits,
                rotational,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    if rotational {
                        thing.rot_velocity_array = velocity_array;
                        thing.rot_velocity_bits = velocity_bits;
                    } else {
                        thing.velocity_array = velocity_array;
                        thing.velocity_bits = velocity_bits;
                    }
                }
            }
            RuntimeWorldCommand::ThingSetDescriptionId {
                thing_guid,
                new_description_id,
                ..
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.description_id = new_description_id;
                }
            }
            RuntimeWorldCommand::ItemSetFlags {
                item_guid,
                new_flags,
                ..
            }
            | RuntimeWorldCommand::ItemClearFlags {
                item_guid,
                new_flags,
                ..
            } => {
                if item_guid == 0 || new_flags == 0 {
                    self.item_flags.remove(&item_guid);
                } else {
                    self.item_flags.insert(item_guid, new_flags);
                }
            }
            RuntimeWorldCommand::ActorSetFlags {
                actor_guid,
                new_flags,
                flags2,
                ..
            }
            | RuntimeWorldCommand::ActorClearFlags {
                actor_guid,
                new_flags,
                flags2,
                ..
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    if flags2 {
                        actor.flags2 = new_flags;
                    } else {
                        actor.flags = new_flags;
                    }
                }
            }
            RuntimeWorldCommand::ActorSendToPos {
                actor_guid,
                position_array,
                position_bits: _,
                speed_bits,
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.send_to_pos = Some(RuntimeActorMoveState {
                        position_array,
                        speed_bits,
                    });
                    actor.stopped_action = false;
                }
            }
            RuntimeWorldCommand::ActorStopAction { actor_guid } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    // StopActorAction cancels the actor's current action object; it does not
                    // install a persistent action lock. The active action is cleared and the
                    // actor immediately returns to a state where a later action may be
                    // accepted.
                    actor.stopped_action = false;
                    actor.send_to_pos = None;
                    actor.action_attack = None;
                    actor.action_cast = None;
                }
                // It also takes its action off the actor's model.
                if let Some(thing) = self.thing_mut(actor_guid) {
                    thing.action = None;
                }
            }
            // Whoever shows the world makes the actor drink, and tells it how that goes.
            RuntimeWorldCommand::ActorFeed { .. }
            | RuntimeWorldCommand::ActorStopFeeding { .. }
            | RuntimeWorldCommand::ActorUse { .. }
            | RuntimeWorldCommand::CameraHold { .. } => {}
            RuntimeWorldCommand::ActorEnableWeapon { actor_guid, enable } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.weapon_enabled = Some(enable);
                }
            }
            RuntimeWorldCommand::ActorEnableShield { actor_guid, enable } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.shield_enabled = Some(enable);
                }
            }
            RuntimeWorldCommand::ActorEnableArmor { actor_guid, enable } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.armor_enabled = Some(enable);
                }
            }
            RuntimeWorldCommand::ActorSetNoItemArmor {
                actor_guid,
                armor_template,
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.no_item_armor = armor_template;
                }
            }
            RuntimeWorldCommand::ActorCancelOverrideWeapon { actor_guid } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.override_weapon = None;
                }
            }
            RuntimeWorldCommand::ActorAddToInventory {
                actor_guid,
                item_guid,
            } => {
                if let Some(thing) = self.thing_mut(item_guid) {
                    thing.in_world = false;
                    // Only its owner can use it.
                    thing.owner_guid = Some(actor_guid);
                }
                if let Some(actor) = self.actor_mut(actor_guid) {
                    if actor.held_item_guid == Some(item_guid) {
                        actor.held_item_guid = None;
                    }
                    if item_guid != 0 && !actor.inventory.contains(&item_guid) {
                        actor.inventory.push(item_guid);
                    }
                }
            }
            RuntimeWorldCommand::ActorHoldItem {
                actor_guid,
                item_guid,
            } => {
                if let Some(thing) = self.thing_mut(item_guid) {
                    thing.in_world = false;
                    thing.item_inventory_slot_code = 0;
                }
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.inventory.retain(|&item| item != item_guid);
                    actor.held_item_guid = (item_guid != 0).then_some(item_guid);
                }
            }
            RuntimeWorldCommand::ActorAddGold { actor_guid, delta } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.gold = actor.gold.wrapping_add(delta);
                }
            }
            RuntimeWorldCommand::ActorRemoveFromInventory {
                actor_guid,
                item_guid,
            } => {
                if let Some(thing) = self.thing_mut(item_guid) {
                    thing.item_inventory_slot_code = 0;
                    if thing.owner_guid == Some(actor_guid) {
                        thing.owner_guid = None;
                    }
                }
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.inventory.retain(|&item| item != item_guid);
                    if actor.held_item_guid == Some(item_guid) {
                        actor.held_item_guid = None;
                    }
                    if actor.current_weapon_guid == Some(item_guid) {
                        actor.current_weapon_guid = None;
                    }
                    if actor.secondary_armor_guid == Some(item_guid) {
                        actor.secondary_armor_guid = None;
                    }
                    if actor.visible_armor_guid == Some(item_guid) {
                        actor.visible_armor_guid = None;
                    }
                    if actor.utility_item_guid == Some(item_guid) {
                        actor.utility_item_guid = None;
                    }
                }
            }
            RuntimeWorldCommand::ThingFoley { .. } => {}
            RuntimeWorldCommand::ThingReturnToWorld { thing_guid } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.in_world = true;
                    thing.flags |= THING_FLAG_PLACED;
                }
            }
            RuntimeWorldCommand::ActorSetHealth {
                actor_guid,
                new_health_bits,
                ..
            }
            | RuntimeWorldCommand::ActorDamage {
                actor_guid,
                new_health_bits,
                ..
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.health_bits = new_health_bits;
                }
            }
            RuntimeWorldCommand::ActorSetMaxHealth {
                actor_guid,
                new_max_health_bits,
                ..
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.max_health_bits = new_max_health_bits;
                    let new_max_health = f32::from_bits(new_max_health_bits);
                    // Health never stays above the most it can be. One left with none is
                    // killed by the command that follows.
                    if new_max_health != 0.0 && new_max_health < f32::from_bits(actor.health_bits) {
                        actor.health_bits = new_max_health_bits;
                    }
                }
            }
            RuntimeWorldCommand::ActorSetBaseSoak {
                actor_guid,
                soak_index,
                new_soak_bits,
                ..
            } => {
                if let Ok(index) = usize::try_from(soak_index)
                    && let Some(actor) = self.actor_mut(actor_guid)
                    && let Some(value) = actor.base_soak_bits.get_mut(index)
                {
                    *value = new_soak_bits;
                }
            }
            RuntimeWorldCommand::ActorSetStat {
                actor_guid,
                stat,
                new_stat_bits,
                ..
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.stat_bits.insert(stat, new_stat_bits);
                }
            }
            RuntimeWorldCommand::ActorSetBaseStat {
                actor_guid,
                stat,
                new_stat_bits,
                ..
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.base_stat_bits.insert(stat, new_stat_bits);
                }
            }
            // The script hosts keep what disciplines an actor has.
            RuntimeWorldCommand::ActorSetDisciplineLevel { .. }
            | RuntimeWorldCommand::ActorSetDisciplineSlot { .. } => {}
            RuntimeWorldCommand::ActorSetFrenzyState {
                actor_guid,
                new_state,
                ..
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.frenzied = new_state;
                }
            }
            RuntimeWorldCommand::ActorSetRestrained {
                actor_guid,
                new_state,
                ..
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.restrained = new_state;
                }
            }
            RuntimeWorldCommand::ActorSetStill {
                actor_guid,
                new_state,
                ..
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.still = new_state;
                }
            }
            RuntimeWorldCommand::ActorSetTarget {
                actor_guid,
                target_guid,
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.target_guid = (target_guid != 0).then_some(target_guid);
                    actor.target_since = Some(re_core::clock::now());
                    actor.has_struck = false;
                    if target_guid == 0 {
                        actor.action_attack = None;
                    }
                }
            }
            RuntimeWorldCommand::ActorSetAiMode {
                actor_guid,
                new_mode,
                ..
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.ai_mode_raw = Some(new_mode);
                }
            }
            RuntimeWorldCommand::ActorSetAiModeLocked {
                actor_guid,
                new_state,
                ..
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.ai_mode_locked = new_state;
                }
            }
            RuntimeWorldCommand::ActorActionAttack {
                actor_guid,
                target_guid,
                attack_mode,
                control_mod,
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.target_guid = (target_guid != 0).then_some(target_guid);
                    actor.action_attack = Some(RuntimeActorActionAttackState {
                        target_guid,
                        attack_mode,
                        control_mod,
                    });
                    actor.stopped_action = false;
                }
            }
            RuntimeWorldCommand::ActorActionCast {
                actor_guid,
                target_guid,
                discipline_name,
                level,
                flags,
                cast_motion_mode,
                max_distance_bits,
                resource_stat,
                resource_cost_bits,
                resource_sufficient,
                recast_time_ms,
                ..
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.action_cast = Some(RuntimeActorActionCastState {
                        target_guid,
                        target_position_bits: None,
                        discipline_name,
                        level,
                        flags,
                        cast_motion_mode,
                        max_distance_bits,
                        resource_stat,
                        resource_cost_bits,
                        resource_sufficient,
                        recast_time_ms,
                    });
                    actor.stopped_action = false;
                }
            }
            RuntimeWorldCommand::ActorActionCastPos {
                actor_guid,
                position_bits,
                discipline_name,
                level,
                flags,
                cast_motion_mode,
                max_distance_bits,
                resource_stat,
                resource_cost_bits,
                resource_sufficient,
                recast_time_ms,
                ..
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.action_cast = Some(RuntimeActorActionCastState {
                        target_guid: 0,
                        target_position_bits: position_bits,
                        discipline_name,
                        level,
                        flags,
                        cast_motion_mode,
                        max_distance_bits,
                        resource_stat,
                        resource_cost_bits,
                        resource_sufficient,
                        recast_time_ms,
                    });
                    actor.stopped_action = false;
                }
            }
            RuntimeWorldCommand::AiSetMainFlags { new_flags, .. }
            | RuntimeWorldCommand::AiClearMainFlags { new_flags, .. } => {
                self.ai_main_flags = new_flags;
            }
            // Kept with how the actors behave.
            RuntimeWorldCommand::ActorSetTeam { .. } => {}
            RuntimeWorldCommand::ActorSetType {
                actor_guid,
                new_type,
                ..
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.actor_type = new_type;
                }
            }
            RuntimeWorldCommand::ActorShapeShift {
                actor_guid,
                template_name,
                flags,
                original_template_name,
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.shape_shift = Some(RuntimeActorShapeShiftState {
                        template_name,
                        flags,
                        original_template_name,
                    });
                }
                if let Some(thing) = self.thing_mut(actor_guid) {
                    thing.template_name = template_name;
                }
            }
            RuntimeWorldCommand::ActorEndShapeShift { actor_guid, .. } => {
                let original_template_name = self
                    .actor_mut(actor_guid)
                    .and_then(|actor| actor.shape_shift.take())
                    .and_then(|shape_shift| shape_shift.original_template_name);
                if let Some(thing) = self.thing_mut(actor_guid) {
                    thing.template_name = original_template_name;
                }
            }
            RuntimeWorldCommand::ActorAddEffect {
                actor_guid,
                effect_guid,
                effect_name,
                duration,
                level,
                creator_guid,
                flags,
                weapon_guid,
                weapon_value_bits,
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.effects.push(RuntimeActorEffectState {
                        effect_guid,
                        effect_name,
                        duration,
                        creator_guid,
                        flags,
                        payload: RuntimeActorEffectPayload::Level {
                            level,
                            weapon_guid,
                            weapon_value_bits,
                        },
                    });
                }
            }
            RuntimeWorldCommand::ActorAddEffectValue {
                actor_guid,
                effect_guid,
                effect_name,
                duration,
                value_bits,
                creator_guid,
                flags,
                int_param,
                float_param_bits,
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    actor.effects.push(RuntimeActorEffectState {
                        effect_guid,
                        effect_name,
                        duration,
                        creator_guid,
                        flags,
                        payload: RuntimeActorEffectPayload::Value {
                            value_bits,
                            int_param,
                            float_param_bits,
                        },
                    });
                }
            }
            RuntimeWorldCommand::ActorRemoveEffect {
                actor_guid,
                effect_guid,
                effect_name,
            } => {
                if let Some(actor) = self.actor_mut(actor_guid) {
                    if effect_guid != 0 {
                        actor
                            .effects
                            .retain(|effect| effect.effect_guid != effect_guid);
                    } else if let Some(index) = actor
                        .effects
                        .iter()
                        .position(|effect| effect.effect_name == effect_name)
                    {
                        actor.effects.remove(index);
                    }
                }
            }
            RuntimeWorldCommand::ActorExpandEffect {
                actor_guid,
                effect_guid,
                duration,
                append_duration,
            } => {
                if let Some(effect) = self.actor_mut(actor_guid).and_then(|actor| {
                    actor
                        .effects
                        .iter_mut()
                        .find(|effect| effect.effect_guid == effect_guid)
                }) {
                    effect.duration = if append_duration {
                        effect.duration.wrapping_add(duration)
                    } else {
                        duration
                    };
                }
            }
            RuntimeWorldCommand::ThingRemove { thing_guid } => {
                self.removed_thing_guids.insert(thing_guid);
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.in_world = false;
                    thing.removed = true;
                    thing.flags |= THING_FLAG_REMOVE;
                }
            }
            RuntimeWorldCommand::ThingSetPosition {
                thing_guid,
                position_array,
                position_bits,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.position_array = position_array;
                    thing.position_bits = position_bits;
                }
            }
            RuntimeWorldCommand::ThingSetOrientation {
                thing_guid,
                orientation_array,
                orientation_bits,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.orientation_array = orientation_array;
                    thing.orientation_bits = orientation_bits;
                }
            }
            RuntimeWorldCommand::ThingSetModel {
                thing_guid,
                model_name,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.model_name = model_name;
                }
            }
            RuntimeWorldCommand::ThingSetFoley {
                thing_guid,
                foley_name,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.foley_name = foley_name;
                }
            }
            RuntimeWorldCommand::ThingSetAlpha {
                thing_guid,
                alpha_bits,
                ramp_time_bits,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.alpha = Some(RuntimeAlphaState {
                        alpha_bits,
                        ramp_time_bits,
                    });
                }
            }
            RuntimeWorldCommand::ThingSetShell {
                thing_guid,
                material_name,
                flags,
                start_alpha_bits,
                end_alpha_bits,
                ramp_time_bits,
                scale_bits,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.shell = Some(RuntimeShellState {
                        material_name,
                        flags,
                        start_alpha_bits,
                        end_alpha_bits,
                        ramp_time_bits,
                        scale_bits,
                    });
                }
            }
            RuntimeWorldCommand::ThingEndShell { thing_guid } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.shell = None;
                }
            }
            RuntimeWorldCommand::ThingSetScale {
                thing_guid,
                scale_bits,
                scale_array,
                scale_vector_bits,
                ramp_time_bits,
            } => {
                if let Some(thing) = self.thing_mut(thing_guid) {
                    thing.scale = Some(RuntimeScaleState {
                        scale_bits,
                        scale_array,
                        scale_vector_bits,
                        ramp_time_bits,
                    });
                }
            }
            RuntimeWorldCommand::PlayerSetCurrent { player_guid } => {
                if player_guid != 0 {
                    self.sequence.current_player_guid = Some(player_guid);
                    self.player_mut(player_guid);
                }
            }
            RuntimeWorldCommand::PlayerSetPartyMode {
                player_guid,
                new_mode,
                ..
            } => {
                if (0..=2).contains(&new_mode)
                    && let Some(player) = self.player_mut(player_guid)
                {
                    player.party_mode = new_mode;
                }
            }
            RuntimeWorldCommand::PlayerSetHeadModel {
                player_guid,
                head_model_name,
            } => {
                if let Some(player) = self.player_mut(player_guid) {
                    player.head_model_name = head_model_name;
                }
            }
            RuntimeWorldCommand::PlayerSetName { player_guid, name } => {
                if let Some(player) = self.player_mut(player_guid) {
                    player.name = name;
                }
            }
            RuntimeWorldCommand::PlayerAwardExperience { player_guid, xp } => {
                if let Some(player) = self.player_mut(player_guid) {
                    player.experience_awards.push(xp);
                    player.unspent_experience =
                        player_experience_add(player.unspent_experience, xp);
                    player.total_experience_awarded =
                        player_experience_add(player.total_experience_awarded, xp);
                }
            }
            RuntimeWorldCommand::PlayerAwardPartyExperience { xp } => {
                self.party_xp_awards.push(xp);
                let player_guids = self.party_player_guids.clone();
                for player_guid in player_guids {
                    if self
                        .actors
                        .get(&player_guid)
                        .is_some_and(|actor| actor.flags & THING_AF_DEAD != 0)
                    {
                        continue;
                    }
                    if let Some(player) = self.player_mut(player_guid) {
                        let award = xp.wrapping_abs();
                        player.experience_awards.push(award);
                        player.unspent_experience =
                            player_experience_add(player.unspent_experience, award);
                        player.total_experience_awarded =
                            player_experience_add(player.total_experience_awarded, award);
                    }
                }
            }
            RuntimeWorldCommand::PlayerSetGroupLevel {
                player_guid,
                group_name,
                new_level,
                ..
            } => {
                if let Some(player) = self.player_mut(player_guid) {
                    player.group_levels.insert(group_name, new_level);
                }
            }
            RuntimeWorldCommand::PlayerSetDisciplineState {
                player_guid,
                discipline_name,
                new_state,
                ..
            } => {
                if let Some(player) = self.player_mut(player_guid) {
                    player.discipline_states.insert(discipline_name, new_state);
                }
            }
            RuntimeWorldCommand::PlayerAddToParty { player_guid } => {
                if let Some(player) = self.player_mut(player_guid) {
                    player.in_party = true;
                }
                if let Some(actor) = self.actor_mut(player_guid) {
                    // Adding a party player sets actorFlags 0x20000000 on party members. Keep
                    // the runtime mirror coherent with the actor state instead of storing
                    // membership only in PlayerState.
                    actor.flags |= 0x2000_0000;
                }
                if player_guid != 0 && !self.party_player_guids.contains(&player_guid) {
                    self.party_player_guids.push(player_guid);
                }
            }
            RuntimeWorldCommand::PlayerRemoveFromParty { player_guid } => {
                if let Some(player) = self.player_mut(player_guid) {
                    player.in_party = false;
                }
                if let Some(actor) = self.actor_mut(player_guid) {
                    actor.flags &= !0x2000_0000;
                }
                self.party_player_guids
                    .retain(|&party_guid| party_guid != player_guid);
            }
            RuntimeWorldCommand::SequenceChangeChronicle { chronicle_name } => {
                self.sequence.chronicle_name = chronicle_name;
            }
            RuntimeWorldCommand::SequenceCreateTeleporter {
                creator_guid,
                in_guid,
                out_guid,
                in_location,
                out_location,
                portal_entrance,
                expire_time,
                flags,
            } => {
                self.sequence
                    .teleporter_destinations
                    .insert(in_guid, out_guid);
                self.sequence
                    .teleporter_destinations
                    .insert(out_guid, in_guid);
                self.sequence
                    .teleporter_destination_locations
                    .insert(in_guid, out_location);
                self.sequence
                    .teleporter_destination_locations
                    .insert(out_guid, in_location);
                self.sequence.teleporter_directions.insert(in_guid, false);
                self.sequence.teleporter_directions.insert(out_guid, true);
                self.sequence
                    .teleporter_portal_entrances
                    .insert(in_guid, portal_entrance);
                self.sequence
                    .teleporter_portal_entrances
                    .insert(out_guid, portal_entrance);
                for endpoint_guid in [in_guid, out_guid] {
                    self.sequence
                        .teleporter_creator_guids
                        .insert(endpoint_guid, creator_guid);
                    self.sequence.teleporter_flags.insert(endpoint_guid, flags);
                    self.sequence
                        .teleporter_expire_times
                        .insert(endpoint_guid, expire_time);
                    if let Some(endpoint) = self.thing_mut(endpoint_guid)
                        && endpoint.kind == RuntimeThingKind::Prop
                    {
                        endpoint.prop_linked_guid = creator_guid;
                    }
                }
            }
            RuntimeWorldCommand::SequenceActivateTeleporter {
                teleporter_guid,
                paired_guid,
                destination_location,
                direction,
                player_guid,
            } => {
                self.sequence.last_teleporter_activation = Some((
                    teleporter_guid,
                    paired_guid,
                    destination_location,
                    direction,
                    player_guid,
                ));
                if !direction {
                    let flags = self
                        .sequence
                        .teleporter_flags
                        .get(&teleporter_guid)
                        .copied()
                        .unwrap_or_default()
                        | 0x100;
                    self.sequence
                        .teleporter_flags
                        .insert(teleporter_guid, flags);
                    self.sequence.teleporter_flags.insert(paired_guid, flags);
                }
            }
            RuntimeWorldCommand::SequenceClearTeleporter {
                endpoint_guid,
                paired_guid,
            } => {
                for guid in [endpoint_guid, paired_guid] {
                    self.sequence.teleporter_destinations.remove(&guid);
                    self.sequence.teleporter_destination_locations.remove(&guid);
                    self.sequence.teleporter_directions.remove(&guid);
                    self.sequence.teleporter_portal_entrances.remove(&guid);
                    self.sequence.teleporter_creator_guids.remove(&guid);
                    self.sequence.teleporter_flags.remove(&guid);
                    self.sequence.teleporter_expire_times.remove(&guid);
                }
            }
            RuntimeWorldCommand::SequenceChangeScene { location, scene } => {
                self.sequence.current_location = location;
                self.sequence.current_scene = scene;
                self.sequence.changed_scenes.insert(location, scene);
            }
            RuntimeWorldCommand::SequenceChangeExit {
                location,
                exit_num,
                to_location,
                entrance_num,
            } => {
                self.sequence
                    .changed_exits
                    .insert((location, exit_num), (to_location, entrance_num));
            }
            RuntimeWorldCommand::SequenceCloseExit { location, exit_num } => {
                self.sequence.open_exits.remove(&(location, exit_num));
                self.sequence.closed_exits.insert((location, exit_num));
            }
            RuntimeWorldCommand::SequenceOpenExit { location, exit_num } => {
                self.sequence.closed_exits.remove(&(location, exit_num));
                self.sequence.open_exits.insert((location, exit_num));
            }
            RuntimeWorldCommand::SequenceJump {
                location,
                entrance_num,
            } => {
                self.sequence.last_jump = Some(RuntimeSequenceJumpState {
                    location,
                    entrance_num,
                });
            }
            RuntimeWorldCommand::SequenceTakeExit {
                exit_num,
                actor_guid,
            } => {
                self.sequence.last_take_exit = Some(RuntimeSequenceTakeExitState {
                    exit_num,
                    actor_guid,
                });
            }
            RuntimeWorldCommand::SequenceEndGame => {
                self.sequence.end_game_requested = true;
            }
            RuntimeWorldCommand::SequenceSetupAdvance {
                location,
                scene,
                entrance_num,
            } => {
                self.sequence.setup_advance = Some(RuntimeSequenceSetupAdvanceState {
                    location,
                    scene,
                    entrance_num,
                });
            }
            // The chronicle remembers the weather, and scripts show it.
            RuntimeWorldCommand::WeatherChanged => {}
            RuntimeWorldCommand::SequenceSetReviveLocation { location, entrance } => {
                self.sequence.revive_location = Some((location, entrance));
            }
            RuntimeWorldCommand::SequenceSetPortalLocation { location, entrance } => {
                self.sequence.portal_location = Some((location, entrance));
            }
            RuntimeWorldCommand::SequenceSetNssIndex { new_index, .. } => {
                self.sequence.nss_index = new_index;
            }
            RuntimeWorldCommand::SequenceAdvance { player_guid } => {
                self.sequence.current_player_guid = (player_guid != 0).then_some(player_guid);
            }
            // The vault and save screens are the shell's; the world is not changed by opening
            // them.
            RuntimeWorldCommand::SequenceVault { .. } | RuntimeWorldCommand::SequenceSaveGame => {}
            RuntimeWorldCommand::MessageRemoveBySystemId { system_id } => {
                self.removed_messages.push(system_id);
            }
            // The flags are the chronicle's own, shared by its scripts.
            RuntimeWorldCommand::ChronicleSetFlag { .. }
            | RuntimeWorldCommand::ChronicleClearFlag { .. }
            | RuntimeWorldCommand::ChronicleToggleFlag { .. }
            | RuntimeWorldCommand::ChronicleClearAllFlags => {}
            RuntimeWorldCommand::CameraFade {
                fade_guid,
                client_guid,
                initial_bits,
                target_bits,
                fade_time_bits,
                bounce,
            } => {
                self.camera.effects.insert(
                    fade_guid,
                    RuntimeCameraEffectState::Fade {
                        client_guid,
                        initial_bits,
                        target_bits,
                        fade_time_bits,
                        bounce,
                    },
                );
            }
            RuntimeWorldCommand::CameraFlash {
                flash_guid,
                client_guid,
                initial_bits,
                target_bits,
                fade_time_bits,
                color,
                bounce,
            } => {
                self.camera.effects.insert(
                    flash_guid,
                    RuntimeCameraEffectState::Flash {
                        client_guid,
                        initial_bits,
                        target_bits,
                        fade_time_bits,
                        color,
                        bounce,
                    },
                );
            }
            RuntimeWorldCommand::CameraFilter {
                filter_guid,
                client_guid,
                filter_time_bits,
                color,
            } => {
                self.camera.effects.insert(
                    filter_guid,
                    RuntimeCameraEffectState::Filter {
                        client_guid,
                        filter_time_bits,
                        color,
                    },
                );
            }
            RuntimeWorldCommand::CameraSetupCutscene {
                client_guid,
                target0_guid,
                target1_guid,
            } => {
                self.camera.cutscene = Some(RuntimeCameraCutsceneState {
                    client_guid,
                    target0_guid,
                    target1_guid,
                });
            }
            RuntimeWorldCommand::CameraSetShot {
                client_guid,
                shot,
                angle,
                distance,
                side,
                lerp_time_bits,
            } => {
                self.camera.shot = Some(RuntimeCameraShotState {
                    client_guid,
                    shot,
                    angle,
                    distance,
                    side,
                    lerp_time_bits,
                });
            }
            RuntimeWorldCommand::CameraRelease { client_guid } => {
                self.camera.released_clients.insert(client_guid);
            }
            RuntimeWorldCommand::CameraPlayPath {
                client_guid,
                script_guid,
                path_name,
                speed_bits,
            } => {
                self.camera.path = Some(RuntimeCameraPathState {
                    client_guid,
                    script_guid,
                    path_name,
                    speed_bits,
                });
            }
            RuntimeWorldCommand::CameraClearAllEffects { client_guid } => {
                self.camera
                    .effects
                    .retain(|_, effect| effect.client_guid() != client_guid);
            }
        }
    }
}
