//! Thing lifecycle, transform and flag host methods.

use super::*;

impl RuntimeCodexHost {
    #[cfg(test)]
    pub(crate) fn set_script_class_thing(&mut self, script_guid: i32, thing_guid: i32) {
        self.class_things_by_script.insert(script_guid, thing_guid);
    }

    pub(crate) fn script_callback_targets_for_thing(
        &self,
        thing_guid: i32,
        callback_name: &str,
    ) -> Vec<ScriptCallbackTarget> {
        if thing_guid == 0 {
            return Vec::new();
        }
        let mut targets = Vec::new();
        if let Some(direct_scripts) = self
            .direct_script_callbacks_by_thing
            .get(&(thing_guid, callback_name.to_owned()))
        {
            for &script_guid in direct_scripts {
                if !self
                    .script_callbacks_by_guid
                    .get(&script_guid)
                    .is_some_and(|callbacks| callbacks.contains(callback_name))
                {
                    continue;
                }
                let Some(class_name) = self.script_class_names_by_guid.get(&script_guid) else {
                    continue;
                };
                targets.push(ScriptCallbackTarget {
                    script_guid,
                    class_name: class_name.clone(),
                    capture_id: 0,
                });
            }
        }
        if let Some(captures) = self.captures_by_thing.get(&thing_guid) {
            for (&script_guid, &capture_id) in captures {
                if !self
                    .script_callbacks_by_guid
                    .get(&script_guid)
                    .is_some_and(|callbacks| callbacks.contains(callback_name))
                {
                    continue;
                }
                let Some(class_name) = self.script_class_names_by_guid.get(&script_guid) else {
                    continue;
                };
                targets.push(ScriptCallbackTarget {
                    script_guid,
                    class_name: class_name.clone(),
                    capture_id,
                });
            }
        }
        targets
    }

    pub(crate) fn direct_script_guids_for_thing_callback(
        &self,
        thing_guid: i32,
        callback_name: &str,
    ) -> Vec<i32> {
        self.direct_script_callbacks_by_thing
            .get(&(thing_guid, callback_name.to_owned()))
            .into_iter()
            .flatten()
            .copied()
            .filter(|script_guid| {
                self.script_callbacks_by_guid
                    .get(script_guid)
                    .is_some_and(|callbacks| callbacks.contains(callback_name))
            })
            .collect()
    }

    pub(crate) fn register_thing_kind(&mut self, thing_guid: i32, kind: RuntimeThingKind) {
        if thing_guid == 0 {
            return;
        }
        let old_kind = self.thing_kinds_by_guid.get(&thing_guid).copied();
        let new_kind = merge_runtime_thing_kind(old_kind, kind);
        self.thing_kinds_by_guid.insert(thing_guid, new_kind);
        if new_kind == RuntimeThingKind::Player && self.current_player_guid == 0 {
            self.current_player_guid = thing_guid;
        }
    }

    pub fn seed_thing_collision_profile(
        &mut self,
        thing_guid: i32,
        collide_type: i32,
        radius_bits: u32,
        height_bits: u32,
    ) {
        if thing_guid == 0 {
            return;
        }
        if collide_type == 0 {
            self.thing_collide_type_by_guid.remove(&thing_guid);
        } else {
            self.thing_collide_type_by_guid
                .insert(thing_guid, collide_type);
        }
        if radius_bits == 0 {
            self.thing_collide_radius_bits_by_guid.remove(&thing_guid);
        } else {
            self.thing_collide_radius_bits_by_guid
                .insert(thing_guid, radius_bits);
        }
        if height_bits == 0 {
            self.thing_collide_height_bits_by_guid.remove(&thing_guid);
        } else {
            self.thing_collide_height_bits_by_guid
                .insert(thing_guid, height_bits);
        }
    }

    pub(crate) fn set_thing_frame_positions(&mut self, thing_guid: i32, positions: Vec<[u32; 3]>) {
        if thing_guid == 0 || positions.is_empty() {
            self.thing_frame_positions_by_guid.remove(&thing_guid);
            self.thing_current_frames_by_guid.remove(&thing_guid);
            self.thing_goal_frames_by_guid.remove(&thing_guid);
        } else {
            self.thing_frame_positions_by_guid
                .entry(thing_guid)
                .or_insert(positions);
            self.thing_current_frames_by_guid
                .entry(thing_guid)
                .or_insert(0);
            self.thing_goal_frames_by_guid
                .entry(thing_guid)
                .or_insert(0);
        }
    }

    pub(crate) fn set_thing_frame_aux_vectors(
        &mut self,
        thing_guid: i32,
        aux_vectors: Vec<[u32; 3]>,
    ) {
        if thing_guid == 0 || aux_vectors.is_empty() {
            self.thing_frame_aux_vectors_by_guid.remove(&thing_guid);
        } else {
            self.thing_frame_aux_vectors_by_guid
                .entry(thing_guid)
                .or_insert(aux_vectors);
        }
    }

    pub(crate) fn seed_thing_position_bits(&mut self, thing_guid: i32, position: [u32; 3]) {
        if thing_guid == 0 {
            return;
        }
        let positions = self
            .thing_frame_positions_by_guid
            .entry(thing_guid)
            .or_default();
        if let Some(first) = positions.first_mut() {
            *first = position;
        } else {
            positions.push(position);
        }
    }

    pub(crate) fn seed_thing_orientation_bits(&mut self, thing_guid: i32, orientation: [u32; 3]) {
        if thing_guid == 0 {
            return;
        }
        let aux_vectors = self
            .thing_frame_aux_vectors_by_guid
            .entry(thing_guid)
            .or_default();
        if let Some(first) = aux_vectors.first_mut() {
            *first = orientation;
        } else {
            aux_vectors.push(orientation);
        }
    }

    pub fn seed_thing_flags(&mut self, thing_guid: i32, flags: i32) {
        if thing_guid == 0 || flags == 0 {
            self.thing_flags_by_guid.remove(&thing_guid);
        } else {
            self.thing_flags_by_guid.insert(thing_guid, flags);
        }
    }

    pub(crate) fn seed_thing_render_flags(&mut self, thing_guid: i32, flags: i32) {
        if thing_guid == 0 || flags == 0 {
            self.thing_render_flags_by_guid.remove(&thing_guid);
        } else {
            self.thing_render_flags_by_guid.insert(thing_guid, flags);
        }
    }

    pub fn seed_thing_physics_flags(&mut self, thing_guid: i32, flags: i32) {
        if thing_guid == 0 || flags == 0 {
            self.thing_physics_flags_by_guid.remove(&thing_guid);
        } else {
            self.thing_physics_flags_by_guid.insert(thing_guid, flags);
        }
    }

    pub(crate) fn queue_thing_remove(&mut self, thing_guid: i32) -> bool {
        if thing_guid == 0 || self.removed_thing_guids.contains(&thing_guid) {
            return false;
        }

        // Destroying a thing detaches it from its parent first, then
        // detaches every child. Attachment flag bit 0 destroys the child when
        // the parent-side link is detached.
        if let Some((parent_guid, _flags)) = self.thing_attachment_by_child.remove(&thing_guid) {
            self.remove_attachment_child_from_parent(parent_guid, thing_guid);
            self.world_commands.push(RuntimeWorldCommand::ThingDetach {
                thing_guid: parent_guid,
                detach_guid: thing_guid,
                autoremove: false,
            });
        }
        let children = self
            .thing_attachment_by_child
            .iter()
            .filter_map(|(&child_guid, &(parent_guid, flags))| {
                (parent_guid == thing_guid).then_some((child_guid, flags))
            })
            .collect::<Vec<_>>();
        for (child_guid, flags) in children {
            self.thing_attachment_by_child.remove(&child_guid);
            self.remove_attachment_child_from_parent(thing_guid, child_guid);
            let autoremove = flags & 1 != 0;
            self.world_commands.push(RuntimeWorldCommand::ThingDetach {
                thing_guid,
                detach_guid: child_guid,
                autoremove,
            });
            if autoremove {
                self.queue_thing_remove(child_guid);
            }
        }

        self.removed_thing_guids.insert(thing_guid);
        let flags = flags_value(&self.thing_flags_by_guid, thing_guid) | THING_FLAG_REMOVE;
        self.seed_thing_flags(thing_guid, flags);
        self.world_commands
            .push(RuntimeWorldCommand::ThingRemove { thing_guid });
        true
    }

    pub fn seed_thing_move_type(&mut self, thing_guid: i32, move_type: i32) {
        if thing_guid == 0 || move_type == 0 {
            self.thing_move_type_by_guid.remove(&thing_guid);
        } else {
            self.thing_move_type_by_guid.insert(thing_guid, move_type);
        }
    }

    pub(crate) fn seed_thing_velocity_bits(
        &mut self,
        thing_guid: i32,
        velocity_bits: [u32; 3],
        rotational: bool,
    ) {
        if thing_guid == 0 {
            return;
        }
        let target = if rotational {
            &mut self.thing_rot_velocity_bits_by_guid
        } else {
            &mut self.thing_velocity_bits_by_guid
        };
        target.insert(thing_guid, velocity_bits);
    }

    /// Tells the scripts which frame a loaded thing stands at and which it goes to.
    pub(crate) fn seed_thing_frames(&mut self, thing_guid: i32, current: i32, goal: i32) {
        self.thing_current_frames_by_guid
            .insert(thing_guid, current);
        self.thing_goal_frames_by_guid.insert(thing_guid, goal);
    }

    pub(crate) fn set_thing_current_frame(&mut self, thing_guid: i32, frame_num: i32) {
        if thing_guid == 0 || frame_num < 0 {
            return;
        }
        self.thing_current_frames_by_guid
            .insert(thing_guid, frame_num);
        self.thing_goal_frames_by_guid.insert(thing_guid, frame_num);
    }

    pub(crate) fn class_thing(&self, script_guid: i32) -> Option<i32> {
        self.class_things_by_script.get(&script_guid).copied()
    }

    pub fn chronicle_info_flags(&self) -> i32 {
        self.chronicle_info_flags
    }

    pub(crate) fn template_buy_price(
        &self,
        template_name: &str,
        buy_rate_bits: u32,
        shopper_guid: i32,
    ) -> Option<i32> {
        let metadata = self
            .thing_template_defaults
            .get(&template_name.trim().to_ascii_lowercase())?;
        self.buy_price_from_parts(
            self.template_item_value(*metadata),
            metadata.item_flags as i32,
            buy_rate_bits,
            shopper_guid,
        )
    }

    pub(crate) fn seed_thing_template_name(&mut self, thing_guid: i32, template_name: Option<u32>) {
        if thing_guid == 0 {
            return;
        }
        self.thing_template_names_by_guid
            .insert(thing_guid, template_name);
    }

    pub(crate) fn seed_existing_thing_from_template(
        &mut self,
        thing_guid: i32,
        template_name: impl AsRef<str>,
    ) -> Option<u32> {
        let template_name = template_name.as_ref().trim();
        if thing_guid == 0 || template_name.is_empty() {
            return None;
        }
        let template_handle = self.intern_host_string(template_name);
        let template_name = Some(template_handle);
        if let Some(metadata) = self.thing_template_defaults_for_handle(template_name) {
            self.seed_spawned_thing_template_metadata(thing_guid, metadata);
        }
        self.thing_template_names_by_guid
            .insert(thing_guid, template_name);
        Some(template_handle)
    }

    /// The handle of the thing's template name in this host's strings.
    pub fn thing_template_name_handle(&self, thing_guid: i32) -> Option<u32> {
        self.thing_template_names_by_guid
            .get(&thing_guid)
            .copied()
            .flatten()
    }

    pub fn thing_template_name(&self, thing_guid: i32) -> Option<&str> {
        let handle = self
            .thing_template_names_by_guid
            .get(&thing_guid)
            .copied()
            .flatten()?;
        self.string_value(handle)
    }

    pub(crate) fn set_sequence_location_name(
        &mut self,
        location_num: i32,
        name: impl Into<String>,
    ) {
        let handle = self.intern_host_string(name);
        self.sequence_location_names_by_num
            .insert(location_num, Some(handle));
    }

    pub fn unhandled_native_calls(&self) -> &[RuntimeEvent] {
        &self.unhandled_native_calls
    }

    pub(crate) fn seed_thing_template_defaults(
        &mut self,
        template_name: impl AsRef<str>,
        metadata: ThingTemplateMetadata,
    ) {
        let template_name = template_name.as_ref().trim();
        if template_name.is_empty() {
            return;
        }
        self.thing_template_defaults
            .insert(template_name.to_ascii_lowercase(), metadata);
    }

    pub(crate) fn thing_template_defaults_for_handle(
        &self,
        template_name: Option<u32>,
    ) -> Option<ThingTemplateMetadata> {
        let template_name = self.string_value(template_name?)?;
        self.thing_template_defaults
            .get(&template_name.to_ascii_lowercase())
            .copied()
    }

    /// What a thing of the template leaves when it dies or is opened: always the same where its
    /// template says so, else a draw from a treasure class, its template's unless `class` is
    /// given. An amount drawn with it is set as its charges.
    pub(crate) fn roll_drop(
        &mut self,
        holder_template: &str,
        class: Option<u32>,
    ) -> Option<(String, ThingTemplateMetadata)> {
        let holder = self.template_metadata(holder_template)?;
        if let Some(name) = holder.drop_template_name() {
            return Some((name.to_owned(), self.template_metadata(name)?));
        }
        let class = class.unwrap_or(holder.treasure_class);
        let (name, row) = self
            .treasure_catalog
            .select_item(class, &mut self.treasure_random_state)?;
        let mut drop = self.template_metadata(name)?;
        if drop.item_flags & 0x20 == 0
            && drop.item_flags & 0x81 != 0
            && let Some(amount) = self
                .treasure_catalog
                .roll_amount(row, &mut self.treasure_random_state)
        {
            drop.item_charges = amount;
        }
        Some((name.to_owned(), drop))
    }

    /// Roll one drop without spawning an item or adding it to the inventory.
    pub(crate) fn roll_actor_drop(
        &mut self,
        actor_name: &str,
    ) -> Option<(String, ThingTemplateMetadata)> {
        self.roll_drop(actor_name, None)
            .filter(|(_, drop)| matches!(drop.thing_type, Some(1 | 5 | 6)))
    }

    pub(crate) fn template_metadata(&self, template_name: &str) -> Option<ThingTemplateMetadata> {
        self.thing_template_defaults
            .get(&template_name.trim().to_ascii_lowercase())
            .copied()
    }

    pub fn thing_template_metadata(&self, thing_guid: i32) -> Option<ThingTemplateMetadata> {
        let template_name = *self.thing_template_names_by_guid.get(&thing_guid)?;
        self.thing_template_defaults_for_handle(template_name)
    }

    pub(crate) fn thing_template_script_class_name(&self, thing_guid: i32) -> Option<String> {
        let template_name = *self.thing_template_names_by_guid.get(&thing_guid)?;
        let metadata = self.thing_template_defaults_for_handle(template_name)?;
        metadata.script_class().map(str::to_owned)
    }

    pub(crate) fn thing_template_armor_mesh_name(&self, thing_guid: i32) -> Option<String> {
        let template_name = *self.thing_template_names_by_guid.get(&thing_guid)?;
        let metadata = self.thing_template_defaults_for_handle(template_name)?;
        let end = metadata
            .armor_mesh_name
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(metadata.armor_mesh_name.len());
        (end != 0)
            .then(|| std::str::from_utf8(&metadata.armor_mesh_name[..end]).ok())
            .flatten()
            .map(str::to_owned)
    }

    pub(crate) fn seed_spawned_thing_template_metadata(
        &mut self,
        thing_guid: i32,
        metadata: ThingTemplateMetadata,
    ) {
        if thing_guid == 0 {
            return;
        }
        if let Some(game_type) = metadata.thing_type {
            self.register_thing_kind(thing_guid, runtime_thing_kind_from_type(game_type));
        }
        if let Some(start) = &metadata.actor_start {
            self.seed_actor_start(thing_guid, start);
            if let Some(ai) = self.made_actor_ai(thing_guid) {
                ai.seed(self, thing_guid);
            }
        }
        self.seed_thing_flags(thing_guid, metadata.thing_flags.unwrap_or(0) as i32);
        self.thing_move_type_by_guid
            .insert(thing_guid, metadata.move_type);
        self.seed_thing_collision_profile(
            thing_guid,
            metadata.collide_type,
            metadata.collide_radius_bits,
            metadata.collide_height_bits,
        );
        if matches!(metadata.thing_type, Some(1 | 5 | 6)) {
            self.seed_item_template_profile(
                thing_guid,
                metadata.item_equip_slot_mask,
                metadata.item_icon_size_code,
                metadata.item_category,
                metadata.item_subtype,
                metadata.item_flags,
                metadata.item_charges,
                metadata.weapon_attack_flags,
            );
            self.seed_item_value(thing_guid, metadata.item_value);
            self.seed_item_sell_mask(thing_guid, metadata.item_sell_mask);
            self.seed_item_template_effects_from_metadata(thing_guid, metadata);
            self.seed_item_use_effect_name(thing_guid, metadata.item_use_effect_name);
            self.seed_item_use_effect_level(thing_guid, metadata.item_use_effect_level);
            self.seed_item_read_text_name(thing_guid, metadata.item_read_text_name);
            self.seed_item_requirements(
                thing_guid,
                metadata.item_requirements,
                metadata.item_requirement_count,
            );
        }
        if metadata.thing_type == Some(4) {
            self.seed_projectile_profile(
                thing_guid,
                metadata.projectile_flags as i32,
                metadata.projectile_damage,
                metadata.projectile_damage_type,
            );
        }
    }

    /// The weapon an actor of the template fights with when it holds none, if the template
    /// names one that exists.
    pub(crate) fn template_unarmed_weapon(&self, template_name: &str) -> Option<String> {
        let metadata = self
            .thing_template_defaults
            .get(&template_name.to_ascii_lowercase())?;
        let end = metadata
            .actor_unarmed_weapon
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(metadata.actor_unarmed_weapon.len());
        let weapon = std::str::from_utf8(&metadata.actor_unarmed_weapon[..end])
            .ok()?
            .trim();
        (!weapon.is_empty()
            && self
                .thing_template_defaults
                .contains_key(&weapon.to_ascii_lowercase()))
        .then(|| weapon.to_owned())
    }

    /// Whether a weapon of the template makes a thing of its overlay template, such as a trail,
    /// when it becomes its wearer's weapon.
    pub(crate) fn weapon_template_makes_overlay(&self, template_name: &str) -> bool {
        self.thing_template_defaults
            .get(&template_name.trim().to_ascii_lowercase())
            .is_some_and(|metadata| metadata.weapon_makes_overlay)
    }

    /// The template of the weapon the actor fights with: the weapon it wears, else the one its
    /// template gave it to fight with unarmed.
    pub(crate) fn actor_current_weapon_template(&self, actor_guid: i32) -> Option<String> {
        let mut cursor = self
            .actor_first_inventory_item_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or(0);
        while cursor != 0 {
            if self.item_flags_by_guid.get(&cursor).copied().unwrap_or(0) & 0x0020_0000 != 0
                && self.thing_kinds_by_guid.get(&cursor) == Some(&RuntimeThingKind::Weapon)
            {
                return self.thing_template_name_string(cursor);
            }
            cursor = self
                .item_next_inventory_item_by_guid
                .get(&cursor)
                .copied()
                .unwrap_or(0);
        }
        let unarmed = *self.actor_unarmed_weapon_by_guid.get(&actor_guid)?;
        self.thing_template_name_string(unarmed)
    }

    fn thing_template_name_string(&self, thing_guid: i32) -> Option<String> {
        let handle = self
            .thing_template_names_by_guid
            .get(&thing_guid)
            .copied()
            .flatten()?;
        self.string_value(handle).map(|name| name.to_string())
    }

    /// The overlay, such as a trail, the actor's weapon made as the scene began.
    pub fn seed_weapon_overlay(&mut self, actor_guid: i32, overlay_guid: i32) {
        self.actor_weapon_overlay_by_guid
            .insert(actor_guid, overlay_guid);
    }

    /// Whether the actor moves with a weapon tag, where an overlay of its weapon is made.
    fn actor_has_weapon_tag(&self, actor_guid: i32) -> bool {
        self.thing_template_name_string(actor_guid)
            .and_then(|name| {
                self.thing_template_defaults
                    .get(&name.trim().to_ascii_lowercase())
            })
            .is_some_and(|metadata| metadata.actor_weapon_tag)
    }

    /// A weapon of `weapon_template` became the actor's weapon. One with an overlay, such as a
    /// trail, makes it where the actor moves with a weapon tag, and the overlay takes a guid.
    pub(crate) fn weapon_became_current(&mut self, actor_guid: i32, weapon_template: &str) {
        if actor_guid == 0
            || !self.weapon_template_makes_overlay(weapon_template)
            || !self.actor_has_weapon_tag(actor_guid)
        {
            self.actor_weapon_overlay_by_guid.remove(&actor_guid);
            return;
        }
        let overlay = self.take_thing_guid();
        self.actor_weapon_overlay_by_guid
            .insert(actor_guid, overlay);
    }

    /// Makes the weapon the actor's template gives it to fight with when it holds none, under
    /// `weapon_guid`. Returns the weapon template's handle.
    pub fn make_unarmed_weapon(
        &mut self,
        actor_guid: i32,
        weapon_guid: i32,
        weapon_template: &str,
    ) -> Option<u32> {
        if actor_guid == 0 || weapon_guid == 0 {
            return None;
        }
        let handle = self.intern_host_string(weapon_template.trim());
        self.register_thing_kind(weapon_guid, RuntimeThingKind::Weapon);
        self.thing_template_names_by_guid
            .insert(weapon_guid, Some(handle));
        if let Some(metadata) = self.thing_template_defaults_for_handle(Some(handle)) {
            self.seed_spawned_thing_template_metadata(weapon_guid, metadata);
        }
        self.thing_owner_by_guid.insert(weapon_guid, actor_guid);
        self.actor_unarmed_weapon_by_guid
            .insert(actor_guid, weapon_guid);
        Some(handle)
    }

    /// Takes the guid of a thing a script makes from a template. An actor's template makes the
    /// weapon it fights with unarmed while the actor is being made, so the weapon takes the guid
    /// just before the actor's; the actor takes it up as it starts.
    fn take_spawned_thing_guid(&mut self, template_name: Option<u32>) -> i32 {
        let weapon = template_name
            .and_then(|handle| self.string_value(handle))
            .map(|name| name.to_string())
            .and_then(|name| self.template_unarmed_weapon(&name));
        let weapon_guid = weapon.as_ref().map(|_| self.take_thing_guid());
        let spawned_guid = self.take_thing_guid();
        if let (Some(weapon), Some(weapon_guid)) = (weapon, weapon_guid) {
            self.make_unarmed_weapon(spawned_guid, weapon_guid, &weapon);
            self.weapon_became_current(spawned_guid, &weapon);
        }
        self.thing_template_names_by_guid
            .insert(spawned_guid, template_name);
        spawned_guid
    }

    /// The weapon the actor's template made for it to fight with unarmed, and its template.
    pub(crate) fn actor_unarmed_weapon(&self, actor_guid: i32) -> Option<(i32, Option<u32>)> {
        let weapon = *self.actor_unarmed_weapon_by_guid.get(&actor_guid)?;
        Some((
            weapon,
            self.thing_template_names_by_guid
                .get(&weapon)
                .copied()
                .flatten(),
        ))
    }

    /// Gives an actor made just now the effects its kind always has.
    fn give_effects_to_made_actor(&mut self, spawned_guid: i32) {
        if self
            .thing_template_metadata(spawned_guid)
            .is_some_and(|template| template.actor_start.is_some())
        {
            self.give_standing_effects(spawned_guid);
        }
    }

    pub(crate) fn spawn_thing_from_template(
        &mut self,
        owner_guid: i32,
        template_name: impl AsRef<str>,
    ) -> Option<i32> {
        let template_name = template_name.as_ref().trim();
        if owner_guid == 0 || template_name.is_empty() {
            return None;
        }
        let template_name = Some(self.intern_host_string(template_name));
        let spawned_guid = self.take_spawned_thing_guid(template_name);
        let template_defaults = self.thing_template_defaults_for_handle(template_name);
        if let Some(metadata) = template_defaults {
            self.seed_spawned_thing_template_metadata(spawned_guid, metadata);
        }
        self.world_commands.push(RuntimeWorldCommand::ThingSpawn {
            owner_guid,
            spawned_guid,
            template_name,
            near_distance_bits: None,
            near_flags: None,
        });
        self.thing_template_names_by_guid
            .insert(spawned_guid, template_name);
        self.thing_owner_by_guid.insert(spawned_guid, owner_guid);
        self.give_effects_to_made_actor(spawned_guid);
        Some(spawned_guid)
    }

    pub(crate) fn spawn_unowned_thing_from_template(
        &mut self,
        template_name: impl AsRef<str>,
    ) -> Option<i32> {
        let template_name = template_name.as_ref().trim();
        if template_name.is_empty() {
            return None;
        }
        let template_name = Some(self.intern_host_string(template_name));
        let spawned_guid = self.take_spawned_thing_guid(template_name);
        if let Some(metadata) = self.thing_template_defaults_for_handle(template_name) {
            self.seed_spawned_thing_template_metadata(spawned_guid, metadata);
        }
        self.world_commands.push(RuntimeWorldCommand::ThingSpawn {
            owner_guid: 0,
            spawned_guid,
            template_name,
            near_distance_bits: None,
            near_flags: None,
        });
        self.thing_template_names_by_guid
            .insert(spawned_guid, template_name);
        self.give_effects_to_made_actor(spawned_guid);
        Some(spawned_guid)
    }

    /// Makes a thing of a template at a place in the scene.
    pub(crate) fn world_create_thing(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let &[_, CodexHostValue::Object(template), position, orientation] = args else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(0));
        };
        let known = self.string_value(template).filter(|name| {
            let name = name.trim().to_ascii_lowercase();
            self.thing_template_defaults.contains_key(&name)
        });
        let known = known.map(str::to_owned);
        let made = known.and_then(|name| self.spawn_unowned_thing_from_template(name));
        let guid = CodexHostValue::Int(made.unwrap_or(0));
        if made.is_some() {
            self.thing_set_position(&[guid, position]);
            self.thing_set_orientation(&[guid, orientation]);
        }
        CodexNativeOutcome::Returned(guid)
    }

    pub(crate) fn record_unhandled_native_call(&mut self, call: CodexNativeCall<'_>) {
        self.unhandled_native_calls.push(RuntimeEvent {
            class_name: call.class_name.to_owned(),
            method_name: call.method_name.to_owned(),
            descriptor: call.descriptor.to_owned(),
            args: call.args.to_vec(),
        });
    }

    pub(crate) fn release_thing(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let Some(script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(thing_guid) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let removed = self
            .captures_by_thing
            .get_mut(&thing_guid)
            .is_some_and(|captures| captures.remove(&script_guid).is_some());
        if self
            .captures_by_thing
            .get(&thing_guid)
            .is_some_and(BTreeMap::is_empty)
        {
            self.captures_by_thing.remove(&thing_guid);
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(removed))
    }

    pub(crate) fn get_class_thing(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.class_thing(script_guid).unwrap_or(0),
        ))
    }

    pub(crate) fn is_guid_kind(
        &self,
        args: &[CodexHostValue],
        kind: RuntimeThingKind,
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let matches_kind = if kind == RuntimeThingKind::Player
            && self.current_player_guid != 0
            && guid == self.current_player_guid
        {
            true
        } else {
            self.thing_kinds_by_guid
                .get(&guid)
                .is_some_and(|thing_kind| thing_kind.matches_query(kind))
        };
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(matches_kind))
    }

    pub(crate) fn thing_look_at_thing(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(target_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::ThingLookAtThing {
                thing_guid,
                target_guid,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn thing_look_at_pos(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(position_array) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(position_bits) = float_array3_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::ThingLookAtPos {
                thing_guid,
                position_array,
                position_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            thing_guid != 0 && position_array.is_some(),
        ))
    }

    pub(crate) fn thing_rotate_pivot(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(frame_num) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(duration_bits) = float_bits_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::ThingRotatePivot {
                thing_guid,
                frame_num,
                duration_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(thing_guid != 0))
    }

    pub(crate) fn thing_move_to_frame(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(frame_num) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(speed_bits) = float_bits_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        if thing_guid != 0 && frame_num >= 0 {
            self.thing_current_frames_by_guid
                .entry(thing_guid)
                .or_insert(0);
            self.thing_goal_frames_by_guid.insert(thing_guid, frame_num);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ThingMoveToFrame {
                thing_guid,
                frame_num,
                speed_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(thing_guid != 0))
    }

    pub(crate) fn thing_stop(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        if thing_guid != 0
            && let Some(current_frame) = self.thing_current_frames_by_guid.get(&thing_guid).copied()
        {
            self.thing_goal_frames_by_guid
                .insert(thing_guid, current_frame);
        }
        if self.thing_velocity_bits_by_guid.contains_key(&thing_guid) {
            self.thing_velocity_bits_by_guid
                .insert(thing_guid, [0.0f32.to_bits(); 3]);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ThingStop { thing_guid });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(thing_guid != 0))
    }

    pub(crate) fn thing_stop_action(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        self.world_commands
            .push(RuntimeWorldCommand::ThingStopAction { thing_guid });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn thing_trigger(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 7 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(triggerer_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(trigger_id) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(p0) = float_bits_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(p1) = float_bits_arg(args, 4) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(p2) = float_bits_arg(args, 5) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(p3) = float_bits_arg(args, 6) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands.push(RuntimeWorldCommand::ThingTrigger {
            thing_guid,
            triggerer_guid,
            trigger_id,
            params: [p0, p1, p2, p3],
        });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(thing_guid != 0))
    }

    pub(crate) fn thing_attach(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 5 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(attach_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(attach_bone) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(offset_array) = nullable_handle_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(offset_bits) = float_array3_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(flags) = int_arg(args, 4) else {
            return CodexNativeOutcome::Fault;
        };
        if thing_guid == 0
            || attach_guid == 0
            || self.thing_attachment_by_child.contains_key(&attach_guid)
        {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        self.thing_attachment_by_child
            .insert(attach_guid, (thing_guid, flags));
        self.thing_attachment_children_by_parent
            .entry(thing_guid)
            .or_default()
            .insert(0, attach_guid);
        self.world_commands.push(RuntimeWorldCommand::ThingAttach {
            thing_guid,
            attach_guid,
            attach_bone,
            offset_array,
            offset_bits,
            flags,
        });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn thing_detach(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(detach_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some((parent_guid, flags)) = self.thing_attachment_by_child.get(&detach_guid).copied()
        else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        if parent_guid != thing_guid {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        self.thing_attachment_by_child.remove(&detach_guid);
        self.remove_attachment_child_from_parent(thing_guid, detach_guid);
        let autoremove = flags & 1 != 0;
        self.world_commands.push(RuntimeWorldCommand::ThingDetach {
            thing_guid,
            detach_guid,
            autoremove,
        });
        if autoremove {
            self.removed_thing_guids.insert(detach_guid);
            self.world_commands.push(RuntimeWorldCommand::ThingRemove {
                thing_guid: detach_guid,
            });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn thing_detach_all(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        if thing_guid == 0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        let children = self
            .thing_attachment_by_child
            .iter()
            .filter_map(|(&child_guid, &(parent_guid, flags))| {
                (parent_guid == thing_guid).then_some((child_guid, flags))
            })
            .collect::<Vec<_>>();
        for (detach_guid, flags) in children {
            self.thing_attachment_by_child.remove(&detach_guid);
            self.remove_attachment_child_from_parent(thing_guid, detach_guid);
            let autoremove = flags & 1 != 0;
            self.world_commands.push(RuntimeWorldCommand::ThingDetach {
                thing_guid,
                detach_guid,
                autoremove,
            });
            if autoremove {
                self.removed_thing_guids.insert(detach_guid);
                self.world_commands.push(RuntimeWorldCommand::ThingRemove {
                    thing_guid: detach_guid,
                });
            }
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn thing_get_num_attachments(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        if thing_guid == 0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        }
        let count = self
            .thing_attachment_children_by_parent
            .get(&thing_guid)
            .map(Vec::len)
            .unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            i32::try_from(count).unwrap_or(i32::MAX),
        ))
    }

    pub(crate) fn thing_get_nth_attachment(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(index) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if thing_guid == 0 || index < 0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(0));
        }
        let child_guid = usize::try_from(index)
            .ok()
            .and_then(|index| {
                self.thing_attachment_children_by_parent
                    .get(&thing_guid)
                    .and_then(|children| children.get(index))
            })
            .copied()
            .unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(child_guid))
    }

    pub(crate) fn thing_get_attached_to(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        if thing_guid == 0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        }
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.thing_attachment_by_child
                .get(&thing_guid)
                .map(|entry| entry.0)
                .unwrap_or(0),
        ))
    }

    pub(crate) fn remove_attachment_child_from_parent(
        &mut self,
        parent_guid: i32,
        child_guid: i32,
    ) {
        let mut empty = false;
        if let Some(children) = self
            .thing_attachment_children_by_parent
            .get_mut(&parent_guid)
        {
            children.retain(|guid| *guid != child_guid);
            empty = children.is_empty();
        }
        if empty {
            self.thing_attachment_children_by_parent
                .remove(&parent_guid);
        }
    }

    pub(crate) fn thing_find_bone(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(tag_id) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if !(1..44).contains(&tag_id) {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        }
        let bone_index = self
            .thing_motion_tags_by_guid
            .get(&(thing_guid, tag_id))
            .map(|entry| entry.0)
            .unwrap_or(-1);
        CodexNativeOutcome::Returned(CodexHostValue::Int(bone_index))
    }

    pub(crate) fn thing_find_bone_offset(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(tag_id) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let offset = if (1..44).contains(&tag_id) {
            self.thing_motion_tags_by_guid
                .get(&(thing_guid, tag_id))
                .map(|entry| entry.1)
                .unwrap_or([0; 3])
        } else {
            [0; 3]
        };
        CodexNativeOutcome::Returned(CodexHostValue::FloatArray3(offset))
    }

    /// What the thing is called: the key of the line with its name, else its template.
    pub(crate) fn thing_name(&self, thing_guid: i32) -> String {
        let described = self.thing_description_ids_by_guid.get(&thing_guid);
        let described = described.and_then(|handle| self.string_value((*handle)?));
        let metadata = self.thing_template_metadata(thing_guid);
        described
            .or_else(|| metadata.as_ref()?.display_name_key())
            .or_else(|| self.thing_template_name(thing_guid))
            .unwrap_or("***ERR:Bad Thing***")
            .to_owned()
    }

    pub(crate) fn thing_get_template_name(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(optional_object_value(
            self.thing_template_names_by_guid
                .get(&thing_guid)
                .copied()
                .flatten(),
        ))
    }

    pub(crate) fn spawn_thing(
        &mut self,
        args: &[CodexHostValue],
        near: bool,
    ) -> CodexNativeOutcome {
        let expected_arg_count = if near { 4 } else { 2 };
        if args.len() != expected_arg_count {
            return CodexNativeOutcome::Fault;
        }
        let owner_guid = receiver_guid(args).unwrap_or(0);
        let Some(template_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let (near_distance_bits, near_flags) = if near {
            let Some(distance_bits) = float_bits_arg(args, 2) else {
                return CodexNativeOutcome::Fault;
            };
            let Some(flags) = int_arg(args, 3) else {
                return CodexNativeOutcome::Fault;
            };
            // SpawnThingNear ORs caller flags with 3 before entering MoveNear.
            (Some(distance_bits), Some(flags | 3))
        } else {
            (None, None)
        };
        if owner_guid == 0 || template_name.is_none() {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(0));
        }
        let spawned_guid = self.take_spawned_thing_guid(template_name);
        if let Some(metadata) = self.thing_template_defaults_for_handle(template_name) {
            self.seed_spawned_thing_template_metadata(spawned_guid, metadata);
        }
        // SpawnThing creates the child with the owner's complete thing transform
        // (the owner's 3x4 matrix is copied). Preserve that state immediately so
        // host calls made later in the same script callback observe the spawned
        // thing at the owner's position and orientation.
        if let Some(position) = self
            .thing_frame_positions_by_guid
            .get(&owner_guid)
            .and_then(|positions| positions.first())
            .copied()
        {
            self.seed_thing_position_bits(spawned_guid, position);
        }
        if let Some(orientation) = self
            .thing_frame_aux_vectors_by_guid
            .get(&owner_guid)
            .and_then(|orientations| orientations.first())
            .copied()
        {
            self.seed_thing_orientation_bits(spawned_guid, orientation);
        }
        self.world_commands.push(RuntimeWorldCommand::ThingSpawn {
            owner_guid,
            spawned_guid,
            template_name,
            near_distance_bits,
            near_flags,
        });
        self.thing_template_names_by_guid
            .insert(spawned_guid, template_name);
        self.thing_owner_by_guid.insert(spawned_guid, owner_guid);
        self.give_effects_to_made_actor(spawned_guid);
        CodexNativeOutcome::Returned(CodexHostValue::Int(spawned_guid))
    }

    pub(crate) fn thing_remove(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(self.queue_thing_remove(thing_guid)))
    }

    pub(crate) fn thing_get_flags(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(flags_value(
            &self.thing_flags_by_guid,
            thing_guid,
        )))
    }

    pub(crate) fn thing_set_flags(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(changed_flags) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let (old_flags, new_flags) =
            set_flags_value(&mut self.thing_flags_by_guid, thing_guid, changed_flags);
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetFlags {
                thing_guid,
                old_flags,
                new_flags,
                changed_flags,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_flags))
    }

    pub(crate) fn thing_clear_flags(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(changed_flags) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let (old_flags, new_flags) =
            clear_flags_value(&mut self.thing_flags_by_guid, thing_guid, changed_flags);
        self.world_commands
            .push(RuntimeWorldCommand::ThingClearFlags {
                thing_guid,
                old_flags,
                new_flags,
                changed_flags,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_flags))
    }

    pub(crate) fn thing_get_render_flags(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(flags_value(
            &self.thing_render_flags_by_guid,
            thing_guid,
        )))
    }

    pub(crate) fn thing_set_render_flags(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(changed_flags) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let (old_flags, new_flags) = set_flags_value(
            &mut self.thing_render_flags_by_guid,
            thing_guid,
            changed_flags,
        );
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetRenderFlags {
                thing_guid,
                old_flags,
                new_flags,
                changed_flags,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_flags))
    }

    pub(crate) fn thing_clear_render_flags(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(changed_flags) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let (old_flags, new_flags) = clear_flags_value(
            &mut self.thing_render_flags_by_guid,
            thing_guid,
            changed_flags,
        );
        self.world_commands
            .push(RuntimeWorldCommand::ThingClearRenderFlags {
                thing_guid,
                old_flags,
                new_flags,
                changed_flags,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_flags))
    }

    pub(crate) fn thing_get_physics_flags(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(flags_value(
            &self.thing_physics_flags_by_guid,
            thing_guid,
        )))
    }

    pub(crate) fn thing_set_physics_flags(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(changed_flags) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let (old_flags, new_flags) = set_flags_value(
            &mut self.thing_physics_flags_by_guid,
            thing_guid,
            changed_flags,
        );
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetPhysicsFlags {
                thing_guid,
                old_flags,
                new_flags,
                changed_flags,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_flags))
    }

    pub(crate) fn thing_clear_physics_flags(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(changed_flags) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let (old_flags, new_flags) = clear_flags_value(
            &mut self.thing_physics_flags_by_guid,
            thing_guid,
            changed_flags,
        );
        self.world_commands
            .push(RuntimeWorldCommand::ThingClearPhysicsFlags {
                thing_guid,
                old_flags,
                new_flags,
                changed_flags,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_flags))
    }

    pub(crate) fn thing_get_move_type(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        if thing_guid == 0 || !self.thing_kinds_by_guid.contains_key(&thing_guid) {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        }
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.thing_move_type_by_guid
                .get(&thing_guid)
                .copied()
                .unwrap_or(0),
        ))
    }

    pub(crate) fn thing_set_move_type(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(new_move_type) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if thing_guid == 0
            || !self.thing_kinds_by_guid.contains_key(&thing_guid)
            || !(0..=3).contains(&new_move_type)
        {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        }
        let old_move_type = self
            .thing_move_type_by_guid
            .get(&thing_guid)
            .copied()
            .unwrap_or(0);
        self.seed_thing_move_type(thing_guid, new_move_type);
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetMoveType {
                thing_guid,
                old_move_type,
                new_move_type,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_move_type))
    }

    pub(crate) fn thing_get_collide_type(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        if thing_guid == 0 || !self.thing_kinds_by_guid.contains_key(&thing_guid) {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        }
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.thing_collide_type_by_guid
                .get(&thing_guid)
                .copied()
                .unwrap_or(0),
        ))
    }

    pub(crate) fn thing_set_collide_type(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(new_collide_type) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if thing_guid == 0
            || !self.thing_kinds_by_guid.contains_key(&thing_guid)
            || !(0..4).contains(&new_collide_type)
        {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        }
        let old_collide_type = self
            .thing_collide_type_by_guid
            .get(&thing_guid)
            .copied()
            .unwrap_or(0);
        if new_collide_type == 0 {
            self.thing_collide_type_by_guid.remove(&thing_guid);
        } else {
            self.thing_collide_type_by_guid
                .insert(thing_guid, new_collide_type);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetCollideType {
                thing_guid,
                old_collide_type,
                new_collide_type,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_collide_type))
    }

    pub(crate) fn thing_get_collide_radius(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        if thing_guid == 0 || !self.thing_kinds_by_guid.contains_key(&thing_guid) {
            return CodexNativeOutcome::Returned(CodexHostValue::FloatBits((-1.0f32).to_bits()));
        }
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(
            self.thing_collide_radius_bits_by_guid
                .get(&thing_guid)
                .copied()
                .unwrap_or(0),
        ))
    }

    pub(crate) fn thing_set_collide_radius(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(new_radius_bits) = float_bits_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let new_radius = f32::from_bits(new_radius_bits);
        if thing_guid == 0
            || !self.thing_kinds_by_guid.contains_key(&thing_guid)
            || !new_radius.is_finite()
            || new_radius < 0.0
        {
            return CodexNativeOutcome::Returned(CodexHostValue::FloatBits((-1.0f32).to_bits()));
        }
        let old_radius_bits = self
            .thing_collide_radius_bits_by_guid
            .get(&thing_guid)
            .copied()
            .unwrap_or(0);
        if new_radius_bits == 0 {
            self.thing_collide_radius_bits_by_guid.remove(&thing_guid);
        } else {
            self.thing_collide_radius_bits_by_guid
                .insert(thing_guid, new_radius_bits);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetCollideRadius {
                thing_guid,
                old_radius_bits,
                new_radius_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(old_radius_bits))
    }

    pub(crate) fn thing_get_collide_height(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        if thing_guid == 0 || !self.thing_kinds_by_guid.contains_key(&thing_guid) {
            return CodexNativeOutcome::Returned(CodexHostValue::FloatBits((-1.0f32).to_bits()));
        }
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(
            self.thing_collide_height_bits_by_guid
                .get(&thing_guid)
                .copied()
                .unwrap_or(0),
        ))
    }

    pub(crate) fn thing_set_collide_height(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(new_height_bits) = float_bits_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let new_height = f32::from_bits(new_height_bits);
        if thing_guid == 0
            || !self.thing_kinds_by_guid.contains_key(&thing_guid)
            || !new_height.is_finite()
            || new_height < 0.0
        {
            return CodexNativeOutcome::Returned(CodexHostValue::FloatBits((-1.0f32).to_bits()));
        }
        let old_height_bits = self
            .thing_collide_height_bits_by_guid
            .get(&thing_guid)
            .copied()
            .unwrap_or(0);
        if new_height_bits == 0 {
            self.thing_collide_height_bits_by_guid.remove(&thing_guid);
        } else {
            self.thing_collide_height_bits_by_guid
                .insert(thing_guid, new_height_bits);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetCollideHeight {
                thing_guid,
                old_height_bits,
                new_height_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(old_height_bits))
    }

    pub(crate) fn thing_get_frame_position(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(frame_index) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let position = self
            .thing_frame_positions_by_guid
            .get(&thing_guid)
            .and_then(|positions| {
                usize::try_from(frame_index)
                    .ok()
                    .and_then(|index| positions.get(index).copied())
                    .or_else(|| positions.first().copied())
            })
            .unwrap_or([0.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()]);
        CodexNativeOutcome::Returned(CodexHostValue::FloatArray3(position))
    }

    pub(crate) fn thing_get_frame_orientation(
        &self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(frame_index) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let orientation = self
            .thing_frame_aux_vectors_by_guid
            .get(&thing_guid)
            .and_then(|orientations| {
                usize::try_from(frame_index)
                    .ok()
                    .and_then(|index| orientations.get(index).copied())
                    .or_else(|| orientations.first().copied())
            })
            .unwrap_or([0.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()]);
        CodexNativeOutcome::Returned(CodexHostValue::FloatArray3(orientation))
    }

    pub(crate) fn thing_get_num_frames(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let frame_count = self
            .thing_frame_positions_by_guid
            .get(&thing_guid)
            .map_or(0, Vec::len);
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            i32::try_from(frame_count).unwrap_or(i32::MAX),
        ))
    }

    pub(crate) fn thing_get_cur_frame(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.thing_current_frames_by_guid
                .get(&thing_guid)
                .copied()
                .unwrap_or(0),
        ))
    }

    pub(crate) fn thing_get_goal_frame(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.thing_goal_frames_by_guid
                .get(&thing_guid)
                .copied()
                .unwrap_or_else(|| {
                    self.thing_current_frames_by_guid
                        .get(&thing_guid)
                        .copied()
                        .unwrap_or(0)
                }),
        ))
    }

    pub(crate) fn thing_clear_frames(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        if thing_guid == 0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        let old_frame_count = self
            .thing_frame_positions_by_guid
            .remove(&thing_guid)
            .map_or(0, |positions| {
                i32::try_from(positions.len()).unwrap_or(i32::MAX)
            });
        self.thing_frame_aux_vectors_by_guid.remove(&thing_guid);
        self.thing_current_frames_by_guid.remove(&thing_guid);
        self.thing_goal_frames_by_guid.remove(&thing_guid);
        self.world_commands
            .push(RuntimeWorldCommand::ThingClearFrames {
                thing_guid,
                old_frame_count,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn thing_allocate_frames(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(num_frames) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if thing_guid == 0 || num_frames < 0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }

        let old_frame_count = self
            .thing_frame_positions_by_guid
            .get(&thing_guid)
            .map_or(0, Vec::len);
        let new_frame_count = usize::try_from(num_frames).unwrap_or(usize::MAX);
        let origin = self
            .thing_frame_positions_by_guid
            .get(&thing_guid)
            .and_then(|positions| positions.first().copied())
            .unwrap_or([0.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()]);
        let positions = self
            .thing_frame_positions_by_guid
            .entry(thing_guid)
            .or_default();
        positions.resize(new_frame_count, origin);
        let origin_orientation = self
            .thing_frame_aux_vectors_by_guid
            .get(&thing_guid)
            .and_then(|orientations| orientations.first().copied())
            .unwrap_or([0.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()]);
        let orientations = self
            .thing_frame_aux_vectors_by_guid
            .entry(thing_guid)
            .or_default();
        orientations.resize(new_frame_count, origin_orientation);
        self.thing_current_frames_by_guid
            .entry(thing_guid)
            .or_insert(0);
        self.thing_goal_frames_by_guid
            .entry(thing_guid)
            .or_insert(0);
        self.world_commands
            .push(RuntimeWorldCommand::ThingAllocateFrames {
                thing_guid,
                old_frame_count: i32::try_from(old_frame_count).unwrap_or(i32::MAX),
                new_frame_count: num_frames,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn thing_set_frame_position(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(frame_num) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(position_array) = nullable_handle_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(position_bits) = float_array3_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        if thing_guid != 0 && frame_num >= 0 && position_array.is_some() {
            if let Ok(frame_index) = usize::try_from(frame_num) {
                let positions = self
                    .thing_frame_positions_by_guid
                    .entry(thing_guid)
                    .or_default();
                if positions.len() <= frame_index {
                    positions.resize(
                        frame_index + 1,
                        [0.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()],
                    );
                }
                if let Some(position_bits) = position_bits
                    && let Some(position) = positions.get_mut(frame_index)
                {
                    *position = position_bits;
                }
            }
        }
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetFramePosition {
                thing_guid,
                frame_num,
                position_array,
                position_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            thing_guid != 0 && frame_num >= 0 && position_array.is_some(),
        ))
    }

    pub(crate) fn thing_set_frame_orientation(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(frame_num) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(orientation_array) = nullable_handle_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(orientation_bits) = float_array3_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        if thing_guid != 0 && frame_num >= 0 && orientation_array.is_some() {
            if let Ok(frame_index) = usize::try_from(frame_num) {
                let orientations = self
                    .thing_frame_aux_vectors_by_guid
                    .entry(thing_guid)
                    .or_default();
                if orientations.len() <= frame_index {
                    orientations.resize(
                        frame_index + 1,
                        [0.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()],
                    );
                }
                if let Some(orientation_bits) = orientation_bits
                    && let Some(orientation) = orientations.get_mut(frame_index)
                {
                    *orientation = orientation_bits;
                }
            }
        }
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetFrameOrientation {
                thing_guid,
                frame_num,
                orientation_array,
                orientation_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            thing_guid != 0 && frame_num >= 0 && orientation_array.is_some(),
        ))
    }

    pub(crate) fn thing_get_position(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let position = self
            .thing_frame_positions_by_guid
            .get(&thing_guid)
            .and_then(|positions| positions.first().copied())
            .unwrap_or([0.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()]);
        CodexNativeOutcome::Returned(CodexHostValue::FloatArray3(position))
    }

    pub(crate) fn thing_get_orientation(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let orientation = self
            .thing_frame_aux_vectors_by_guid
            .get(&thing_guid)
            .and_then(|orientations| orientations.first().copied())
            .unwrap_or([0.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()]);
        CodexNativeOutcome::Returned(CodexHostValue::FloatArray3(orientation))
    }

    pub(crate) fn thing_get_velocity(
        &self,
        args: &[CodexHostValue],
        rotational: bool,
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let velocity = if rotational {
            self.thing_rot_velocity_bits_by_guid.get(&thing_guid)
        } else {
            self.thing_velocity_bits_by_guid.get(&thing_guid)
        }
        .copied()
        .unwrap_or([0.0f32.to_bits(); 3]);
        CodexNativeOutcome::Returned(CodexHostValue::FloatArray3(velocity))
    }

    pub(crate) fn thing_is_moving(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let move_type = self
            .thing_move_type_by_guid
            .get(&thing_guid)
            .copied()
            .unwrap_or(0);
        let moving = match move_type {
            1 | 2 => flags_value(&self.thing_physics_flags_by_guid, thing_guid) & 1 != 0,
            3 => self
                .thing_velocity_bits_by_guid
                .get(&thing_guid)
                .into_iter()
                .chain(self.thing_rot_velocity_bits_by_guid.get(&thing_guid))
                .flatten()
                .map(|bits| f32::from_bits(*bits))
                .any(|value| value.abs() > 0.001),
            _ => false,
        };
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(moving))
    }

    pub(crate) fn thing_get_location_num(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let _thing_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(self.current_location))
    }

    pub(crate) fn thing_set_position(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(position_array) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(position_bits) = float_array3_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if let Some(position_bits) = position_bits {
            self.seed_thing_position_bits(thing_guid, position_bits);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetPosition {
                thing_guid,
                position_array,
                position_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            thing_guid != 0 && position_array.is_some(),
        ))
    }

    pub(crate) fn thing_set_orientation(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(orientation_array) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(orientation_bits) = float_array3_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if let Some(orientation_bits) = orientation_bits {
            self.seed_thing_orientation_bits(thing_guid, orientation_bits);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetOrientation {
                thing_guid,
                orientation_array,
                orientation_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            thing_guid != 0 && orientation_array.is_some(),
        ))
    }

    pub(crate) fn thing_set_model(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(model_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetModel {
                thing_guid,
                model_name,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            thing_guid != 0 && model_name.is_some(),
        ))
    }

    pub(crate) fn thing_set_emitter(
        &mut self,
        args: &[CodexHostValue],
        enabled: bool,
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetEmitterEnabled {
                thing_guid,
                enabled,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(thing_guid != 0))
    }

    pub(crate) fn thing_set_velocity(
        &mut self,
        args: &[CodexHostValue],
        rotational: bool,
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(velocity_array) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let velocity_bits = float_array3_arg(args, 1).flatten();
        if let Some(velocity_bits) = velocity_bits {
            self.seed_thing_velocity_bits(thing_guid, velocity_bits, rotational);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetVelocity {
                thing_guid,
                velocity_array,
                velocity_bits,
                rotational,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            thing_guid != 0 && velocity_array.is_some(),
        ))
    }

    /// Gives a thing the description key it starts the scene with.
    pub(crate) fn seed_thing_description_id(&mut self, thing_guid: i32, key: &str) {
        if thing_guid == 0 || key.is_empty() {
            return;
        }
        let handle = self.intern_host_string(key);
        self.thing_description_ids_by_guid
            .insert(thing_guid, Some(handle));
    }

    /// The thing's current description key, as scripts last set it.
    pub fn thing_description_key(&self, thing_guid: i32) -> Option<&str> {
        let handle = self
            .thing_description_ids_by_guid
            .get(&thing_guid)
            .copied()
            .flatten()?;
        self.string_value(handle)
    }

    pub(crate) fn thing_get_description_id(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(optional_object_value(
            self.thing_description_ids_by_guid
                .get(&thing_guid)
                .copied()
                .flatten(),
        ))
    }

    pub(crate) fn thing_set_description_id(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(new_description_id) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let old_description_id = self
            .thing_description_ids_by_guid
            .get(&thing_guid)
            .copied()
            .flatten();
        if thing_guid == 0 || new_description_id.is_none() {
            self.thing_description_ids_by_guid.remove(&thing_guid);
        } else {
            self.thing_description_ids_by_guid
                .insert(thing_guid, new_description_id);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetDescriptionId {
                thing_guid,
                old_description_id,
                new_description_id,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(thing_guid != 0))
    }

    /// Gives the scripts the flags of the chronicle they belong to.
    /// The scripts of every scene layer are to be given the same memory.
    pub(crate) fn share_chronicle(&mut self, memory: &ChronicleMemory) {
        self.chronicle = memory.clone();
    }

    pub(crate) fn share_chronicle_flags(&mut self, flags: &ChronicleFlags) {
        self.chronicle_flags = flags.clone();
    }

    pub(crate) fn chronicle_flag(&self, flag_num: i32) -> bool {
        self.chronicle_flags.get(flag_num)
    }

    pub(crate) fn get_chronicle_flag(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(flag_num) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(self.chronicle_flags.get(flag_num)))
    }

    pub(crate) fn set_chronicle_flag(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(flag_num) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let old_value = self.chronicle_flags.set(flag_num, true);
        self.world_commands
            .push(RuntimeWorldCommand::ChronicleSetFlag {
                flag_num,
                old_value,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(old_value))
    }

    pub(crate) fn clear_chronicle_flag(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(flag_num) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let old_value = self.chronicle_flags.set(flag_num, false);
        self.world_commands
            .push(RuntimeWorldCommand::ChronicleClearFlag {
                flag_num,
                old_value,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(old_value))
    }

    pub(crate) fn toggle_chronicle_flag(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(flag_num) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let new_value = !self.chronicle_flags.get(flag_num);
        let old_value = self.chronicle_flags.set(flag_num, new_value);
        self.world_commands
            .push(RuntimeWorldCommand::ChronicleToggleFlag {
                flag_num,
                old_value,
                new_value,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(old_value))
    }

    pub(crate) fn clear_all_chronicle_flags(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if !args.is_empty() {
            return CodexNativeOutcome::Fault;
        }
        self.chronicle_flags.clear();
        self.world_commands
            .push(RuntimeWorldCommand::ChronicleClearAllFlags);
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn sequence_location_key_from_handle(
        &self,
        location: Option<u32>,
    ) -> Option<String> {
        location
            .and_then(|handle| self.string_value(handle))
            .map(sequence_location_key)
            .filter(|key| !key.is_empty())
    }

    pub(crate) fn sequence_get_location_name(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(location_num) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let handle = self
            .sequence_location_names_by_num
            .get(&location_num)
            .copied()
            .flatten()
            .unwrap_or_else(|| self.intern_host_string("*** ERROR : Invalid Location ***"));
        CodexNativeOutcome::Returned(CodexHostValue::Object(handle))
    }

    pub(crate) fn share_location_flags(&mut self, flags: &LocationFlags) {
        self.location_flags = flags.clone();
    }

    /// The location's flags after `set` and `clear` are done to them, -1 for an unknown place.
    pub(crate) fn sequence_location_flags(
        &mut self,
        args: &[CodexHostValue],
        change: impl FnOnce(u32) -> (u32, u32),
    ) -> CodexNativeOutcome {
        let Some(location) = nullable_handle_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let (set, clear) = change(int_arg(args, 1).unwrap_or(0) as u32);
        let flags = location
            .and_then(|handle| self.string_value(handle))
            .and_then(|name| self.location_flags.change(name, set, clear));
        CodexNativeOutcome::Returned(CodexHostValue::Int(flags.map_or(-1, |flags| flags as i32)))
    }

    pub(crate) fn message_remove_by_system_id(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(system_id) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::MessageRemoveBySystemId { system_id });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn set_light_style(
        &mut self,
        args: &[CodexHostValue],
        enabled: bool,
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(light_style) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::LightStyleSetEnabled {
                light_style,
                enabled,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }
}
