//! Combat, damage and weapon host methods.

use super::*;

impl RuntimeCodexHost {
    pub fn seed_projectile_profile(
        &mut self,
        projectile_guid: i32,
        flags: i32,
        damage: i32,
        damage_type: i32,
    ) {
        if projectile_guid == 0 || !(0..10).contains(&damage_type) {
            return;
        }
        self.register_thing_kind(projectile_guid, RuntimeThingKind::Projectile);
        self.projectile_flags_by_guid.insert(projectile_guid, flags);
        self.projectile_damage_by_guid
            .insert(projectile_guid, damage);
        self.projectile_damage_type_by_guid
            .insert(projectile_guid, damage_type);
    }

    pub fn actor_health_bits(&self, actor_guid: i32) -> u32 {
        self.actor_health_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or_else(|| self.actor_max_health_bits(actor_guid))
    }

    pub fn actor_max_health_bits(&self, actor_guid: i32) -> u32 {
        self.actor_max_health_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or_else(|| {
                if actor_guid == 0 {
                    0.0f32.to_bits()
                } else {
                    DEFAULT_ACTOR_MAX_HEALTH.to_bits()
                }
            })
    }

    pub(crate) fn seed_actor_health_bits(&mut self, actor_guid: i32, health_bits: u32) {
        if actor_guid == 0 {
            return;
        }
        self.actor_health_by_guid.insert(actor_guid, health_bits);
    }

    pub fn seed_actor_health_profile_bits(
        &mut self,
        actor_guid: i32,
        health_bits: u32,
        max_health_bits: u32,
    ) {
        if actor_guid == 0 {
            return;
        }
        self.actor_max_health_by_guid
            .insert(actor_guid, max_health_bits);
        self.actor_health_by_guid.insert(actor_guid, health_bits);
    }

    pub(crate) fn seed_actor_base_soak_bits(&mut self, actor_guid: i32, soak_bits: [u32; 10]) {
        if actor_guid == 0 {
            return;
        }
        self.register_thing_kind(actor_guid, RuntimeThingKind::Actor);
        self.actor_base_soak_bits_by_guid
            .insert(actor_guid, soak_bits);
        self.actor_soak_bits_by_guid
            .entry(actor_guid)
            .or_insert(soak_bits);
    }

    /// Takes up again how an actor soaked damage when it was saved.
    pub(crate) fn restore_actor_soak_bits(
        &mut self,
        actor_guid: i32,
        base_bits: [u32; 10],
        bits: [u32; 10],
    ) {
        self.seed_actor_base_soak_bits(actor_guid, base_bits);
        if actor_guid != 0 {
            self.actor_soak_bits_by_guid.insert(actor_guid, bits);
        }
    }

    pub(crate) fn actor_base_soak_bits(&self, actor_guid: i32) -> [u32; 10] {
        self.actor_base_soak_bits_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or([0; 10])
    }

    pub fn actor_soak_bits(&self, actor_guid: i32) -> [u32; 10] {
        self.actor_soak_bits_by_guid
            .get(&actor_guid)
            .copied()
            .or_else(|| self.actor_base_soak_bits_by_guid.get(&actor_guid).copied())
            .unwrap_or([0; 10])
    }

    pub(crate) fn apply_actor_base_soak_delta(
        &mut self,
        actor_guid: i32,
        soak_index: i32,
        delta: f32,
    ) -> Option<u32> {
        let index = usize::try_from(soak_index)
            .ok()
            .filter(|index| *index < 10)?;
        if actor_guid == 0 {
            return None;
        }
        let mut base_soak = self.actor_base_soak_bits(actor_guid);
        let base = f32::from_bits(base_soak[index]);
        if !base.is_finite() || !delta.is_finite() {
            return None;
        }
        let bits = (base + delta).to_bits();
        base_soak[index] = bits;
        self.actor_base_soak_bits_by_guid
            .insert(actor_guid, base_soak);
        let _ = self.recompute_actor_effective_soak(actor_guid, soak_index);
        Some(bits)
    }

    pub(crate) fn seed_actor_override_weapon_started(&mut self, actor_guid: i32) {
        if actor_guid == 0
            || self
                .actor_override_saved_inventory_by_guid
                .contains_key(&actor_guid)
        {
            return;
        }
        let mut saved_weapon = 0;
        let mut saved_secondary_armor = 0;
        let mut cursor = self
            .actor_first_inventory_item_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or(0);
        while cursor != 0 {
            let worn =
                self.item_flags_by_guid.get(&cursor).copied().unwrap_or(0) & 0x0020_0000 != 0;
            if worn
                && saved_weapon == 0
                && self.thing_kinds_by_guid.get(&cursor) == Some(&RuntimeThingKind::Weapon)
            {
                saved_weapon = cursor;
            }
            if worn
                && saved_secondary_armor == 0
                && self.thing_kinds_by_guid.get(&cursor) == Some(&RuntimeThingKind::Armor)
                && self.item_category_by_guid.get(&cursor).copied() == Some(3)
            {
                saved_secondary_armor = cursor;
            }
            cursor = self
                .item_next_inventory_item_by_guid
                .get(&cursor)
                .copied()
                .unwrap_or(0);
        }
        self.actor_override_saved_inventory_by_guid
            .insert(actor_guid, (saved_weapon, saved_secondary_armor));
    }

    pub(crate) fn seed_actor_override_weapon_ended(&mut self, actor_guid: i32) {
        self.actor_override_saved_inventory_by_guid
            .remove(&actor_guid);
    }

    pub(crate) fn seed_projectile_template_defaults(
        &mut self,
        template_name: impl AsRef<str>,
        flags: i32,
        damage: i32,
        damage_type: i32,
    ) {
        let template_name = template_name.as_ref().trim();
        if template_name.is_empty() || !(0..10).contains(&damage_type) {
            return;
        }
        self.projectile_template_defaults.insert(
            template_name.to_ascii_lowercase(),
            (flags, damage, damage_type),
        );
    }

    pub(crate) fn fire_projectile_at_thing(
        &mut self,
        owner_guid: i32,
        template_name: impl AsRef<str>,
        target_guid: i32,
        fire_offset_array: Option<u32>,
    ) -> Option<i32> {
        let template_name = template_name.as_ref().trim();
        if owner_guid == 0 || target_guid == 0 || template_name.is_empty() {
            return None;
        }
        let template_name = Some(self.intern_host_string(template_name));
        self.push_projectile_fire_command(
            owner_guid,
            template_name,
            target_guid,
            fire_offset_array,
            None,
        )
    }

    pub(crate) fn push_projectile_fire_command(
        &mut self,
        owner_guid: i32,
        template_name: Option<u32>,
        target_guid: i32,
        fire_offset_array: Option<u32>,
        fire_offset_bits: Option<[u32; 3]>,
    ) -> Option<i32> {
        if owner_guid == 0 || target_guid == 0 || template_name.is_none() {
            return None;
        }
        let projectile_guid = self.take_thing_guid();
        self.world_commands
            .push(RuntimeWorldCommand::ThingFireProjectileAtThing {
                owner_guid,
                projectile_guid,
                template_name,
                target_guid,
                fire_offset_array,
                fire_offset_bits,
            });
        self.seed_new_projectile_defaults(projectile_guid, owner_guid, template_name);
        Some(projectile_guid)
    }

    pub(crate) fn push_projectile_fire_at_pos_command(
        &mut self,
        owner_guid: i32,
        template_name: Option<u32>,
        target_position_array: Option<u32>,
        target_position_bits: Option<[u32; 3]>,
        fire_offset_array: Option<u32>,
        fire_offset_bits: Option<[u32; 3]>,
    ) -> Option<i32> {
        if owner_guid == 0
            || template_name.is_none()
            || target_position_array.is_none()
            || target_position_bits.is_none()
        {
            return None;
        }
        let projectile_guid = self.take_thing_guid();
        self.world_commands
            .push(RuntimeWorldCommand::ThingFireProjectileAtPos {
                owner_guid,
                projectile_guid,
                template_name,
                target_position_array,
                target_position_bits,
                fire_offset_array,
                fire_offset_bits,
            });
        self.seed_new_projectile_defaults(projectile_guid, owner_guid, template_name);
        Some(projectile_guid)
    }

    /// Fires a projectile from `owner_guid` at a point instead of at a thing, as a ranged
    /// weapon shot at the ground does.
    pub(crate) fn fire_projectile_at_position(
        &mut self,
        owner_guid: i32,
        template_name: impl AsRef<str>,
        position: [f32; 3],
    ) -> Option<i32> {
        let template_name = template_name.as_ref().trim();
        if owner_guid == 0
            || template_name.is_empty()
            || !position.iter().all(|value| value.is_finite())
        {
            return None;
        }
        let template_name = Some(self.intern_host_string(template_name));
        let projectile_guid = self.take_thing_guid();
        self.world_commands
            .push(RuntimeWorldCommand::ThingFireProjectileAtPos {
                owner_guid,
                projectile_guid,
                template_name,
                target_position_array: None,
                target_position_bits: Some(position.map(f32::to_bits)),
                fire_offset_array: None,
                fire_offset_bits: None,
            });
        self.seed_new_projectile_defaults(projectile_guid, owner_guid, template_name);
        Some(projectile_guid)
    }

    pub(crate) fn seed_new_projectile_defaults(
        &mut self,
        projectile_guid: i32,
        owner_guid: i32,
        template_name: Option<u32>,
    ) {
        self.thing_template_names_by_guid
            .insert(projectile_guid, template_name);
        self.register_thing_kind(projectile_guid, RuntimeThingKind::Projectile);
        let (flags, damage, damage_type) = template_name
            .and_then(|handle| self.strings_by_handle.get(&handle))
            .and_then(|name| {
                self.projectile_template_defaults
                    .get(&name.to_ascii_lowercase())
            })
            .copied()
            .unwrap_or((0, 10, 0));
        self.projectile_flags_by_guid.insert(projectile_guid, flags);
        self.projectile_damage_by_guid
            .insert(projectile_guid, damage);
        self.projectile_damage_type_by_guid
            .insert(projectile_guid, damage_type);
        self.projectile_owner_by_guid
            .insert(projectile_guid, owner_guid);
        if flags != 0 {
            self.world_commands
                .push(RuntimeWorldCommand::ProjectileSetFlags {
                    projectile_guid,
                    old_flags: 0,
                    new_flags: flags,
                    changed_flags: flags,
                });
        }
        if damage != 10 {
            self.world_commands
                .push(RuntimeWorldCommand::ProjectileSetDamage {
                    projectile_guid,
                    old_damage: 10,
                    new_damage: damage,
                });
        }
        if damage_type != 0 {
            self.world_commands
                .push(RuntimeWorldCommand::ProjectileSetDamageType {
                    projectile_guid,
                    old_damage_type: 0,
                    new_damage_type: damage_type,
                });
        }
    }

    pub(crate) fn kill_timer(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let Some(script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(timer_id) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let removed = self.timers.remove(&(script_guid, timer_id)).is_some();
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(removed))
    }

    pub(crate) fn kill_all_timers(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let before = self.timers.len();
        self.timers
            .retain(|(timer_script_guid, _), _| *timer_script_guid != script_guid);
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(self.timers.len() != before))
    }

    pub(crate) fn thing_fire_projectile_at_thing(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 4 {
            return CodexNativeOutcome::Fault;
        }
        let owner_guid = receiver_guid(args).unwrap_or(0);
        let Some(template_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(target_guid) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(fire_offset_array) = nullable_handle_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(fire_offset_bits) = float_array3_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let projectile_guid = self
            .push_projectile_fire_command(
                owner_guid,
                template_name,
                target_guid,
                fire_offset_array,
                fire_offset_bits,
            )
            .unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(projectile_guid))
    }

    pub(crate) fn thing_fire_projectile_at_pos(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 4 {
            return CodexNativeOutcome::Fault;
        }
        let owner_guid = receiver_guid(args).unwrap_or(0);
        let Some(template_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(target_position_array) = nullable_handle_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(target_position_bits) = float_array3_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(fire_offset_array) = nullable_handle_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(fire_offset_bits) = float_array3_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let projectile_guid = self
            .push_projectile_fire_at_pos_command(
                owner_guid,
                template_name,
                target_position_array,
                target_position_bits,
                fire_offset_array,
                fire_offset_bits,
            )
            .unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(projectile_guid))
    }

    pub(crate) fn projectile_guid(&self, args: &[CodexHostValue]) -> Option<i32> {
        let projectile_guid = receiver_guid(args).unwrap_or(0);
        (projectile_guid != 0
            && self
                .thing_kinds_by_guid
                .get(&projectile_guid)
                .is_some_and(|kind| *kind == RuntimeThingKind::Projectile))
        .then_some(projectile_guid)
    }

    pub(crate) fn projectile_get_flags(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let value = self
            .projectile_guid(args)
            .and_then(|guid| self.projectile_flags_by_guid.get(&guid).copied())
            .unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(value))
    }

    pub(crate) fn projectile_set_flags(
        &mut self,
        args: &[CodexHostValue],
        clear: bool,
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(changed_flags) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(projectile_guid) = self.projectile_guid(args) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(0));
        };
        let old_flags = self
            .projectile_flags_by_guid
            .get(&projectile_guid)
            .copied()
            .unwrap_or(0);
        let new_flags = if clear {
            old_flags & !changed_flags
        } else {
            old_flags | changed_flags
        };
        self.projectile_flags_by_guid
            .insert(projectile_guid, new_flags);
        self.world_commands
            .push(RuntimeWorldCommand::ProjectileSetFlags {
                projectile_guid,
                old_flags,
                new_flags,
                changed_flags,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_flags))
    }

    pub(crate) fn projectile_get_damage(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let value = self
            .projectile_guid(args)
            .and_then(|guid| self.projectile_damage_by_guid.get(&guid).copied())
            .unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(value))
    }

    pub(crate) fn projectile_set_damage(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(new_damage) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(projectile_guid) = self.projectile_guid(args) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(0));
        };
        let old_damage = self
            .projectile_damage_by_guid
            .insert(projectile_guid, new_damage)
            .unwrap_or(0);
        self.world_commands
            .push(RuntimeWorldCommand::ProjectileSetDamage {
                projectile_guid,
                old_damage,
                new_damage,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_damage))
    }

    pub(crate) fn projectile_get_damage_type(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let value = self
            .projectile_guid(args)
            .map(|guid| {
                self.projectile_damage_type_by_guid
                    .get(&guid)
                    .copied()
                    .unwrap_or(-1)
            })
            .unwrap_or(-1);
        CodexNativeOutcome::Returned(CodexHostValue::Int(value))
    }

    pub(crate) fn projectile_set_damage_type(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(new_damage_type) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(projectile_guid) = self.projectile_guid(args) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        };
        if !(0..10).contains(&new_damage_type) {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        }
        let old_damage_type = self
            .projectile_damage_type_by_guid
            .insert(projectile_guid, new_damage_type)
            .unwrap_or(-1);
        self.world_commands
            .push(RuntimeWorldCommand::ProjectileSetDamageType {
                projectile_guid,
                old_damage_type,
                new_damage_type,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_damage_type))
    }

    pub(crate) fn projectile_get_owner(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let value = self
            .projectile_guid(args)
            .and_then(|guid| self.projectile_owner_by_guid.get(&guid).copied())
            .unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(value))
    }

    pub(crate) fn projectile_set_owner(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(new_owner_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(projectile_guid) = self.projectile_guid(args) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(0));
        };
        let old_owner_guid = self
            .projectile_owner_by_guid
            .insert(projectile_guid, new_owner_guid)
            .unwrap_or(0);
        self.world_commands
            .push(RuntimeWorldCommand::ProjectileSetOwner {
                projectile_guid,
                old_owner_guid,
                new_owner_guid,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_owner_guid))
    }

    /// The weapon a script made the actor fight with in place of its own when it was saved.
    /// Loading makes nothing that takes a guid, and no trail.
    pub fn restore_override_weapon(
        &mut self,
        actor_guid: i32,
        weapon_guid: i32,
        weapon_template: &str,
        remove_shield: bool,
    ) {
        if actor_guid == 0
            || self
                .actor_override_saved_inventory_by_guid
                .contains_key(&actor_guid)
        {
            return;
        }
        let weapon_template = Some(self.intern_host_string(weapon_template.trim()));
        self.seed_actor_override_weapon_started(actor_guid);
        self.world_commands
            .push(RuntimeWorldCommand::ActorOverrideWeapon {
                actor_guid,
                weapon_guid,
                weapon_template,
                remove_shield,
                remove_hands: false,
            });
    }

    pub(crate) fn actor_override_weapon(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 4 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(weapon_template) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(remove_shield) = bool_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(remove_hands) = bool_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let override_already_active = self
            .actor_override_saved_inventory_by_guid
            .contains_key(&actor_guid);
        // The override weapon is made as a thing, which takes a guid, and becomes the actor's
        // weapon unless one already overrides it.
        let mut weapon_guid = 0;
        if let Some(name) = weapon_template
            .and_then(|handle| self.string_value(handle))
            .map(|name| name.trim().to_ascii_lowercase())
            && let Some(metadata) = self.thing_template_defaults.get(&name).copied()
        {
            weapon_guid = self.take_thing_guid();
            if metadata.thing_type == Some(5) && !override_already_active {
                self.weapon_became_current(actor_guid, &name);
            }
        }
        self.seed_actor_override_weapon_started(actor_guid);
        if !override_already_active {
            self.world_commands
                .push(RuntimeWorldCommand::ActorOverrideWeapon {
                    actor_guid,
                    weapon_guid,
                    weapon_template,
                    remove_shield,
                    remove_hands,
                });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn actor_get_health(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let health_bits = self.actor_health_bits(actor_guid);
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(health_bits))
    }

    pub(crate) fn actor_set_health(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(new_health_bits) = float_bits_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let old_health_bits = self.actor_health_bits(actor_guid);
        if actor_guid != 0 {
            self.actor_health_by_guid
                .insert(actor_guid, new_health_bits);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ActorSetHealth {
                actor_guid,
                old_health_bits,
                new_health_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(old_health_bits))
    }

    pub(crate) fn actor_get_max_health(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(
            self.actor_max_health_bits(actor_guid),
        ))
    }

    pub(crate) fn actor_set_max_health(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(new_max_health_bits) = float_bits_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let old_max_health_bits = self.actor_max_health_bits(actor_guid);
        if actor_guid != 0 {
            self.actor_max_health_by_guid
                .insert(actor_guid, new_max_health_bits);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ActorSetMaxHealth {
                actor_guid,
                old_max_health_bits,
                new_max_health_bits,
            });
        if actor_guid != 0 {
            let new_max_health = f32::from_bits(new_max_health_bits);
            let old_health_bits = self.actor_health_bits(actor_guid);
            if new_max_health == 0.0
                && flags_value(&self.actor_flags_by_guid, actor_guid) & THING_AF_INVUL == 0
            {
                // Left no health at all, the actor dies.
                self.actor_health_by_guid
                    .insert(actor_guid, new_max_health_bits);
                self.world_commands
                    .push(RuntimeWorldCommand::ActorSetHealth {
                        actor_guid,
                        old_health_bits,
                        new_health_bits: new_max_health_bits,
                    });
            } else if new_max_health != 0.0 && new_max_health < f32::from_bits(old_health_bits) {
                self.actor_health_by_guid
                    .insert(actor_guid, new_max_health_bits);
            }
        }
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(old_max_health_bits))
    }

    pub(crate) fn actor_get_base_soak(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(soak_index) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Ok(index) = usize::try_from(soak_index) else {
            return CodexNativeOutcome::Returned(CodexHostValue::FloatBits(0));
        };
        if !self
            .thing_kinds_by_guid
            .get(&actor_guid)
            .is_some_and(|kind| kind.matches_query(RuntimeThingKind::Actor))
        {
            return CodexNativeOutcome::Returned(CodexHostValue::FloatBits(0));
        }
        let bits = self
            .actor_base_soak_bits_by_guid
            .get(&actor_guid)
            .and_then(|values| values.get(index))
            .copied()
            .unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(bits))
    }

    pub(crate) fn actor_set_base_soak(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(soak_index) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(new_soak_bits) = float_bits_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Ok(index) = usize::try_from(soak_index) else {
            return CodexNativeOutcome::Returned(CodexHostValue::FloatBits(0));
        };
        if actor_guid == 0
            || index >= 10
            || !self
                .thing_kinds_by_guid
                .get(&actor_guid)
                .is_some_and(|kind| kind.matches_query(RuntimeThingKind::Actor))
        {
            return CodexNativeOutcome::Returned(CodexHostValue::FloatBits(0));
        }
        let values = self
            .actor_base_soak_bits_by_guid
            .entry(actor_guid)
            .or_insert([0; 10]);
        let old_soak_bits = values[index];
        values[index] = new_soak_bits;
        self.world_commands
            .push(RuntimeWorldCommand::ActorSetBaseSoak {
                actor_guid,
                soak_index,
                old_soak_bits,
                new_soak_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(old_soak_bits))
    }

    pub(crate) fn actor_damage(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 4 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(damage_bits) = float_bits_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(damage_type) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(damager_guid) = int_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        if actor_guid == 0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }

        let actor_flags = flags_value(&self.actor_flags_by_guid, actor_guid);
        let physical_damage = matches!(
            damage_type,
            DAMAGE_TYPE_NORMAL | DAMAGE_TYPE_LETHAL | DAMAGE_TYPE_AGGRAVATED
        );
        if actor_flags & THING_AF_INVUL != 0
            || (physical_damage && actor_flags & THING_AF_INVULTOPHYSICAL != 0)
        {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(true));
        }

        let old_health_bits = self.actor_health_bits(actor_guid);
        let old_health = f32::from_bits(old_health_bits);
        let damage = f32::from_bits(damage_bits).max(0.0);
        let new_health = if old_health.is_finite() {
            (old_health - damage).max(0.0)
        } else {
            0.0
        };
        let new_health_bits = new_health.to_bits();
        self.actor_health_by_guid
            .insert(actor_guid, new_health_bits);
        self.world_commands.push(RuntimeWorldCommand::ActorDamage {
            actor_guid,
            old_health_bits,
            new_health_bits,
            damage_bits,
            damage_type,
            damager_guid,
        });

        if health_crossed_death_threshold_bits(old_health_bits, new_health_bits) {
            let (old_flags, new_flags) =
                set_flags_value(&mut self.actor_flags_by_guid, actor_guid, THING_AF_DEAD);
            if old_flags != new_flags {
                self.world_commands
                    .push(RuntimeWorldCommand::ActorSetFlags {
                        actor_guid,
                        old_flags,
                        new_flags,
                        changed_flags: THING_AF_DEAD,
                        flags2: false,
                    });
            }
        }

        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn actor_action_attack(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 4 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(target_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(attack_mode) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(control_mod) = int_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        if actor_guid == 0 || target_guid == 0 {
            self.actor_targets_by_guid.remove(&actor_guid);
        } else {
            self.actor_targets_by_guid.insert(actor_guid, target_guid);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ActorActionAttack {
                actor_guid,
                target_guid,
                attack_mode,
                control_mod,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(actor_guid != 0 && target_guid != 0))
    }

    pub(crate) fn actor_enable_weapon(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(enable) = bool_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::ActorEnableWeapon { actor_guid, enable });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn actor_cancel_override_weapon(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        // The weapon the override put aside becomes the actor's weapon again.
        if self
            .actor_override_saved_inventory_by_guid
            .contains_key(&actor_guid)
            && let Some(weapon) = self.actor_current_weapon_template(actor_guid)
        {
            self.weapon_became_current(actor_guid, &weapon);
        }
        self.seed_actor_override_weapon_ended(actor_guid);
        self.world_commands
            .push(RuntimeWorldCommand::ActorCancelOverrideWeapon { actor_guid });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(actor_guid != 0))
    }
}
