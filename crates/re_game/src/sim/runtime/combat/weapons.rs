//! Weapons and ammo.

use super::*;

impl GameRuntime {
    pub(crate) fn push_actor_weapon_variant_update_if_changed(
        &mut self,
        actor_guid: i32,
        previous_weapon_guid: Option<i32>,
        effects: &mut ScriptEffects,
    ) {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return;
        };
        let current_weapon_guid = actor.current_weapon_guid;
        if current_weapon_guid == previous_weapon_guid {
            return;
        }
        // The weapon the actor fights with now: the one it wears, else its unarmed one. One
        // with an overlay, such as a trail, makes it as it becomes the actor's weapon.
        let weapon = current_weapon_guid
            .or(actor.unarmed_guid)
            .and_then(|guid| self.thing_template_name(guid));
        if let (Some(weapon), Some(layer)) = (weapon, self.sessions.first_mut()) {
            layer
                .session
                .script_runtime
                .host_mut()
                .weapon_became_current(actor_guid, &weapon);
        }
        effects
            .render_updates
            .push(ScriptRenderUpdate::ActorWeaponVariantSet { actor_guid });
    }

    pub fn model_surface_weapon_key(&self, actor_guid: i32) -> Option<ModelSurfaceWeaponKey> {
        if let Some(template_name) = self.actor_shape_shift_weapon_templates.get(&actor_guid) {
            return template_name.clone().map(ModelSurfaceWeaponKey::Template);
        }
        if let Some((item_guid, _)) = self.thrown_weapon_item(actor_guid) {
            return Some(ModelSurfaceWeaponKey::Inventory(item_guid));
        }
        let actor = self.world_state.actor(actor_guid)?;
        if let Some(template_name) = actor
            .override_weapon
            .and_then(|override_weapon| override_weapon.weapon_template)
            .and_then(|handle| self.resolve_optional_string_handle(Some(handle)))
        {
            return Some(ModelSurfaceWeaponKey::Template(template_name));
        }
        actor
            .current_weapon_guid
            .map(ModelSurfaceWeaponKey::Inventory)
    }

    /// How far the actor's weapon moves its walk / run / stand / limp motions from the
    /// bare-handed ones (1 one hand, 2 two-handed axe, ...); 0 with no weapon.
    pub fn actor_weapon_motion_class(&self, actor_guid: i32) -> i32 {
        self.actor_active_weapon_template_name(actor_guid)
            .and_then(|name| self.weapon_combat_stats.get(&name.to_ascii_lowercase()))
            .map_or(0, |stats| stats.motion_class)
    }

    pub(crate) fn actor_active_weapon_template_name(&self, actor_guid: i32) -> Option<String> {
        if let Some(template_name) = self.actor_shape_shift_weapon_templates.get(&actor_guid) {
            return template_name.clone().or_else(|| Some("punch".to_owned()));
        }
        if let Some((_, template_name)) = self.thrown_weapon_item(actor_guid) {
            return Some(template_name);
        }
        let actor = self.world_state.actor(actor_guid)?;
        if actor.weapon_enabled == Some(false) {
            return Some("punch".to_owned());
        }
        if let Some(template_name) = actor
            .override_weapon
            .and_then(|override_weapon| override_weapon.weapon_template)
            .and_then(|handle| self.resolve_optional_string_handle(Some(handle)))
        {
            return Some(template_name);
        }
        if let Some(item_guid) = actor.current_weapon_guid
            && let Some(thing) = self.world_state.thing(item_guid)
            && runtime_thing_is_weapon_item(thing)
            && self
                .world_state
                .item_flags
                .get(&item_guid)
                .copied()
                .unwrap_or(0)
                & ITEM_FLAG_BEINGWORN
                != 0
            && let Some(template_name) = thing
                .template_name
                .and_then(|handle| self.resolve_optional_string_handle(Some(handle)))
        {
            return Some(template_name);
        }
        for item_guid in &actor.inventory {
            let Some(thing) = self.world_state.thing(*item_guid) else {
                continue;
            };
            if !runtime_thing_is_weapon_item(thing) {
                continue;
            }
            if self
                .world_state
                .item_flags
                .get(item_guid)
                .copied()
                .unwrap_or(0)
                & ITEM_FLAG_BEINGWORN
                == 0
            {
                continue;
            }
            let Some(template_name) = thing
                .template_name
                .and_then(|handle| self.resolve_optional_string_handle(Some(handle)))
            else {
                continue;
            };
            return Some(template_name);
        }
        self.actor_template_weapon(actor_guid)
    }

    /// What the actor's template has it fight with when it holds nothing else.
    pub(crate) fn actor_template_weapon(&self, actor_guid: i32) -> Option<String> {
        self.actor_weapon_templates
            .get(&actor_guid)
            .cloned()
            .or_else(|| {
                self.sessions.iter().find_map(|session| {
                    let host = session.session.script_runtime.host();
                    host.template_unarmed_weapon(host.thing_template_name(actor_guid)?)
                })
            })
    }

    pub fn direct_weapon_hit_roll(
        &mut self,
        attacker_guid: i32,
        target_guid: i32,
        weapon_damage_rating: f32,
        weapon_attack_flags: u32,
        damage_type: i32,
    ) -> (i32, f32, bool, ScriptEffects) {
        // Projectile-hit resolution uses the projectile-style offense/defense
        // margin, but rolls damage from the weapon/attacker.
        let hit_margin = self.projectile_attack_margin(attacker_guid, target_guid);
        if hit_margin <= 0 {
            return (hit_margin, 0.0, false, ScriptEffects::default());
        }

        let damage =
            self.melee_weapon_damage(attacker_guid, weapon_damage_rating, weapon_attack_flags);
        let damage =
            self.melee_damage_with_criticals(target_guid, weapon_attack_flags, hit_margin, damage);
        let (staked, mut effects) =
            self.try_stake_actor(target_guid, weapon_attack_flags, hit_margin);
        if staked {
            return (hit_margin, 0.0, true, effects);
        }

        let (damage, soak_effects) =
            self.melee_damage_after_soak(target_guid, attacker_guid, damage_type, damage);
        Self::merge_script_effects(&mut effects, soak_effects);
        (hit_margin, damage, false, effects)
    }

    pub(crate) fn dispatch_weapon_hit(
        &mut self,
        class_name: &str,
        damager_guid: i32,
        damaged_guid: i32,
        damage: f32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8 {
            return;
        }
        let Some(session_index) = self
            .sessions
            .iter()
            .position(|session| session.session.script_runtime.has_class(class_name))
        else {
            return;
        };
        let invoked = {
            let session = &mut self.sessions[session_index];
            session
                .session
                .transient_hit(class_name, damager_guid, damaged_guid, damage)
                .is_some()
        };
        if !invoked {
            return;
        }
        effects
            .sequence_events
            .push(ScriptSequenceEvent::WeaponHit {
                class_name: class_name.to_owned(),
                damager_guid,
                damaged_guid,
                damage_bits: damage.to_bits(),
                invocations: 1,
            });
        effects
            .sequence_events
            .extend(self.sequence_events_for_recent_world_commands(session_index, &[]));
        effects
            .sequence_events
            .extend(self.auto_complete_recent_conversations_for_session(session_index));
        self.collect_new_world_command_effects(session_index, effects, depth);
    }
}
