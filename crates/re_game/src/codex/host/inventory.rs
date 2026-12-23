//! Inventory, equipment and item host methods.

use super::*;

impl RuntimeCodexHost {
    #[cfg(test)]
    pub(crate) fn seed_capture(&mut self, thing_guid: i32, script_guid: i32, capture_id: i32) {
        self.captures_by_thing
            .entry(thing_guid)
            .or_default()
            .insert(script_guid, capture_id);
    }

    pub fn capture_count(&self) -> usize {
        self.captures_by_thing.values().map(BTreeMap::len).sum()
    }

    pub(crate) fn capture_entries_for_thing(&self, thing_guid: i32) -> Vec<RuntimeCaptureEntry> {
        self.captures_by_thing
            .get(&thing_guid)
            .into_iter()
            .flat_map(|captures| captures.iter())
            .map(|(&script_guid, &capture_id)| RuntimeCaptureEntry {
                script_guid,
                thing_guid,
                capture_id,
            })
            .collect()
    }

    pub(crate) fn seed_actor_inventory_item(&mut self, actor_guid: i32, item_guid: i32) {
        if actor_guid != 0 && item_guid != 0 {
            self.link_actor_inventory_item(actor_guid, item_guid);
        }
    }

    pub(crate) fn actor_held_inventory_item(&self, actor_guid: i32) -> i32 {
        self.actor_held_item(actor_guid)
    }

    pub(crate) fn first_inventory_item_with_template_in_grid(
        &self,
        actor_guid: i32,
        template_name: &str,
        grid_mask: u32,
    ) -> Option<i32> {
        let mut cursor = self
            .actor_first_inventory_item_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or(0);
        while cursor != 0 {
            if self.item_inventory_slot_by_guid.get(&cursor).copied() == Some(grid_mask)
                && self.thing_template_name(cursor) == Some(template_name)
            {
                return Some(cursor);
            }
            cursor = self
                .item_next_inventory_item_by_guid
                .get(&cursor)
                .copied()
                .unwrap_or(0);
        }
        None
    }

    pub(crate) fn move_inventory_item_to_grid_cell(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        grid_mask: u32,
        grid_x: u32,
        grid_y: u32,
    ) -> bool {
        let dimensions = inventory_grid_dimensions(grid_mask).or_else(|| match grid_mask {
            0x001 => Some((2, 2)),
            0x002 => Some((1, 1)),
            0x004 => Some((2, 3)),
            0x008 | 0x010 => Some((2, 3)),
            0x020 | 0x040 => Some((1, 2)),
            0x080 | 0x100 => Some((1, 1)),
            _ => None,
        });
        let Some((grid_columns, grid_rows)) = dimensions else {
            return false;
        };
        if self.item_inventory_owner_by_guid.get(&item_guid).copied() != Some(actor_guid) {
            return false;
        }
        let allowed_mask = self
            .item_inventory_allowed_grid_mask_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        if allowed_mask & grid_mask == 0 {
            return false;
        }
        let Some(item_width) = self
            .item_inventory_grid_width_by_guid
            .get(&item_guid)
            .copied()
        else {
            return false;
        };
        let Some(item_height) = self
            .item_inventory_grid_height_by_guid
            .get(&item_guid)
            .copied()
        else {
            return false;
        };
        if item_width == 0
            || item_height == 0
            || grid_x.saturating_add(item_width) > grid_columns
            || grid_y.saturating_add(item_height) > grid_rows
        {
            return false;
        }

        let mut cursor = self
            .actor_first_inventory_item_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or(0);
        while cursor != 0 {
            if cursor != item_guid
                && self.item_inventory_slot_by_guid.get(&cursor).copied() == Some(grid_mask)
            {
                let other_x = self
                    .item_inventory_grid_x_by_guid
                    .get(&cursor)
                    .copied()
                    .unwrap_or(0);
                let other_y = self
                    .item_inventory_grid_y_by_guid
                    .get(&cursor)
                    .copied()
                    .unwrap_or(0);
                let other_width = self
                    .item_inventory_grid_width_by_guid
                    .get(&cursor)
                    .copied()
                    .unwrap_or(0);
                let other_height = self
                    .item_inventory_grid_height_by_guid
                    .get(&cursor)
                    .copied()
                    .unwrap_or(0);
                if grid_x < other_x.saturating_add(other_width)
                    && other_x < grid_x.saturating_add(item_width)
                    && grid_y < other_y.saturating_add(other_height)
                    && other_y < grid_y.saturating_add(item_height)
                {
                    return false;
                }
            }
            cursor = self
                .item_next_inventory_item_by_guid
                .get(&cursor)
                .copied()
                .unwrap_or(0);
        }

        self.item_inventory_slot_by_guid
            .insert(item_guid, grid_mask);
        self.item_inventory_grid_x_by_guid.insert(item_guid, grid_x);
        self.item_inventory_grid_y_by_guid.insert(item_guid, grid_y);
        true
    }

    pub(crate) fn inventory_item_overlap_at_grid_cell(
        &self,
        actor_guid: i32,
        item_guid: i32,
        grid_mask: u32,
        grid_x: u32,
        grid_y: u32,
    ) -> Option<i32> {
        self.inventory_item_overlap_summary_at_grid_cell(
            actor_guid, item_guid, grid_mask, grid_x, grid_y,
        )
        .and_then(|(_, first)| first)
    }

    pub(crate) fn inventory_item_overlap_summary_at_grid_cell(
        &self,
        actor_guid: i32,
        item_guid: i32,
        grid_mask: u32,
        grid_x: u32,
        grid_y: u32,
    ) -> Option<(usize, Option<i32>)> {
        let dimensions = inventory_grid_dimensions(grid_mask).or_else(|| match grid_mask {
            0x001 => Some((2, 2)),
            0x002 => Some((1, 1)),
            0x004 => Some((2, 3)),
            0x008 | 0x010 => Some((2, 3)),
            0x020 | 0x040 => Some((1, 2)),
            0x080 | 0x100 => Some((1, 1)),
            _ => None,
        })?;
        let (grid_columns, grid_rows) = dimensions;
        let allowed_mask = self
            .item_inventory_allowed_grid_mask_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        if allowed_mask & grid_mask == 0 {
            return None;
        }
        let item_width = self
            .item_inventory_grid_width_by_guid
            .get(&item_guid)
            .copied()?;
        let item_height = self
            .item_inventory_grid_height_by_guid
            .get(&item_guid)
            .copied()?;
        if item_width == 0
            || item_height == 0
            || grid_x.saturating_add(item_width) > grid_columns
            || grid_y.saturating_add(item_height) > grid_rows
        {
            return None;
        }

        let mut cursor = self
            .actor_first_inventory_item_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or(0);
        let mut overlap_count = 0usize;
        let mut first_overlap = None;
        while cursor != 0 {
            if cursor != item_guid
                && self.item_inventory_slot_by_guid.get(&cursor).copied() == Some(grid_mask)
            {
                let other_x = self
                    .item_inventory_grid_x_by_guid
                    .get(&cursor)
                    .copied()
                    .unwrap_or(0);
                let other_y = self
                    .item_inventory_grid_y_by_guid
                    .get(&cursor)
                    .copied()
                    .unwrap_or(0);
                let other_width = self
                    .item_inventory_grid_width_by_guid
                    .get(&cursor)
                    .copied()
                    .unwrap_or(0);
                let other_height = self
                    .item_inventory_grid_height_by_guid
                    .get(&cursor)
                    .copied()
                    .unwrap_or(0);
                if grid_x < other_x.saturating_add(other_width)
                    && other_x < grid_x.saturating_add(item_width)
                    && grid_y < other_y.saturating_add(other_height)
                    && other_y < grid_y.saturating_add(item_height)
                {
                    overlap_count += 1;
                    if first_overlap.is_none() {
                        first_overlap = Some(cursor);
                    }
                }
            }
            cursor = self
                .item_next_inventory_item_by_guid
                .get(&cursor)
                .copied()
                .unwrap_or(0);
        }
        Some((overlap_count, first_overlap))
    }

    pub(crate) fn seed_remove_inventory_item(&mut self, item_guid: i32) {
        if item_guid != 0 {
            self.unlink_inventory_item(item_guid);
            self.actor_held_item_by_guid
                .retain(|_, held_item_guid| *held_item_guid != item_guid);
        }
    }

    pub(crate) fn seed_item_flags(&mut self, item_guid: i32, flags: i32) {
        if item_guid == 0 || flags == 0 {
            self.item_flags_by_guid.remove(&item_guid);
        } else {
            self.item_flags_by_guid.insert(item_guid, flags);
        }
    }

    pub(crate) fn item_charges(&self, item_guid: i32) -> Option<i32> {
        self.item_charges_by_guid.get(&item_guid).copied()
    }

    pub(crate) fn seed_item_charges(&mut self, item_guid: i32, charges: i32) {
        if item_guid == 0 {
            return;
        }
        self.item_charges_by_guid.insert(item_guid, charges);
    }

    pub(crate) fn seed_item_value(&mut self, item_guid: i32, value: i32) {
        if item_guid == 0 {
            return;
        }
        self.item_value_by_guid.insert(item_guid, value);
    }

    pub fn item_value(&self, item_guid: i32) -> Option<i32> {
        self.item_value_by_guid.get(&item_guid).copied()
    }

    pub(crate) fn seed_item_template_effects(
        &mut self,
        item_guid: i32,
        effects: &[RuntimeItemTemplateEffectState],
    ) {
        if item_guid == 0 {
            return;
        }
        self.item_template_effects_by_guid
            .insert(item_guid, effects.to_vec());
    }

    pub(crate) fn seed_item_template_effects_from_metadata(
        &mut self,
        item_guid: i32,
        metadata: ThingTemplateMetadata,
    ) {
        let effects = RuntimeItemTemplateEffectState::of_template(&metadata);
        self.seed_item_template_effects(item_guid, &effects);
    }

    pub(crate) fn item_effect_value_contribution(
        &self,
        effect: &RuntimeItemTemplateEffectState,
        charges: i32,
    ) -> i32 {
        let Some(definition) = find_effect_definition(&self.effect_definitions, &effect.name)
        else {
            return 0;
        };
        let scale = f32::from_bits(effect.value_bits) as f64;
        if !scale.is_finite() {
            return 0;
        }
        let value = if effect.duration_ms != 0 {
            (definition.duration_cost as f64)
                * scale
                * (effect.duration_ms as f64)
                * (charges as f64)
        } else {
            (definition.permanent_cost as f64) * scale
        };
        value.trunc() as i32
    }

    pub(crate) fn live_item_value(&self, item_guid: i32) -> Option<i32> {
        let mut value = self.item_value_by_guid.get(&item_guid).copied()?;
        let flags = self
            .item_flags_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        if flags & 0x0c != 0 || flags & 0x2 == 0 {
            return Some(value);
        }
        let charges = self
            .item_charges_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        for effect in self
            .item_template_effects_by_guid
            .get(&item_guid)
            .into_iter()
            .flatten()
        {
            value = value.wrapping_add(self.item_effect_value_contribution(effect, charges));
        }
        // Live item value uses an unsigned comparison against 1.
        Some(if (value as u32) > 1 { value } else { 1 })
    }

    pub(crate) fn template_item_value(&self, metadata: ThingTemplateMetadata) -> i32 {
        let mut value = metadata.item_value;
        if metadata.item_flags & 0x0c != 0 {
            return value;
        }
        for effect in metadata
            .item_effects
            .iter()
            .flatten()
            .take(metadata.item_effect_count as usize)
        {
            let end = effect
                .name
                .iter()
                .position(|byte| *byte == 0)
                .unwrap_or(effect.name.len());
            let Ok(name) = std::str::from_utf8(&effect.name[..end]) else {
                continue;
            };
            let runtime_effect = RuntimeItemTemplateEffectState {
                name: name.to_owned(),
                level: effect.level,
                value_bits: effect.value_bits,
                duration_ms: effect.duration_ms,
            };
            value = value.wrapping_add(
                self.item_effect_value_contribution(&runtime_effect, metadata.item_charges),
            );
        }
        // Definition item value uses a signed comparison against 1.
        if value > 1 { value } else { 1 }
    }

    pub(crate) fn seed_actor_gold(&mut self, actor_guid: i32, gold: i32) {
        if actor_guid == 0 {
            return;
        }
        self.actor_gold_by_guid.insert(actor_guid, gold);
    }

    pub(crate) fn actor_gold(&self, actor_guid: i32) -> i32 {
        self.actor_gold_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or(0)
    }

    /// Buy price performs a float-to-int conversion after the shop buy-rate
    /// multiplication and then a second conversion after applying shopper
    /// stat 13, so the intermediate truncation is observable and must not be
    /// folded into one expression.
    #[cfg(test)]
    pub(crate) fn item_buy_price(
        &self,
        item_guid: i32,
        buy_rate_bits: u32,
        shopper_guid: i32,
    ) -> Option<i32> {
        if item_guid == 0 {
            return None;
        }
        let value = self.live_item_value(item_guid)?;
        let item_flags = self
            .item_flags_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        self.buy_price_from_parts(value, item_flags, buy_rate_bits, shopper_guid)
    }

    pub(crate) fn seed_item_requirements(
        &mut self,
        item_guid: i32,
        requirements: [Option<ThingItemRequirementMetadata>; 10],
        requirement_count: u8,
    ) {
        if item_guid == 0 {
            return;
        }
        self.item_requirements_by_guid.insert(
            item_guid,
            (
                requirements,
                requirement_count.min(requirements.len() as u8),
            ),
        );
    }

    pub(crate) fn seed_item_use_effect_name(&mut self, item_guid: i32, name: [u8; 32]) {
        if item_guid != 0 {
            self.item_use_effect_names_by_guid.insert(item_guid, name);
        }
    }

    pub(crate) fn seed_item_use_effect_name_str(&mut self, item_guid: i32, name: &str) {
        if item_guid == 0 {
            return;
        }
        let mut game_name = [0u8; 32];
        for (dst, src) in game_name
            .iter_mut()
            .take(31)
            .zip(name.as_bytes().iter().copied())
        {
            *dst = src;
        }
        self.seed_item_use_effect_name(item_guid, game_name);
    }

    pub(crate) fn seed_item_use_effect_level(&mut self, item_guid: i32, level: i32) {
        if item_guid != 0 {
            self.item_use_effect_levels_by_guid
                .insert(item_guid, level.clamp(0, 4));
        }
    }

    /// Whether an item is money, which goes to the purse of whoever picks it up.
    fn item_is_money(&self, item_guid: i32) -> bool {
        self.item_flags_by_guid
            .get(&item_guid)
            .is_some_and(|flags| flags & 0x80 != 0)
    }

    /// Whether an item is gone once picked up, never to be carried: money, and things of the
    /// category that is only there to be picked up.
    pub fn item_is_spent_by_pickup(&self, item_guid: i32) -> bool {
        self.item_is_money(item_guid) || self.item_category(item_guid) == Some(7)
    }

    pub fn item_category(&self, item_guid: i32) -> Option<u32> {
        self.item_category_by_guid.get(&item_guid).copied()
    }

    pub(crate) fn item_use_effect_name(&self, item_guid: i32) -> Option<&str> {
        let name = self.item_use_effect_names_by_guid.get(&item_guid)?;
        let end = name
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(name.len());
        std::str::from_utf8(&name[..end])
            .ok()
            .map(str::trim)
            .filter(|name| !name.is_empty())
    }

    pub(crate) fn item_use_effect_targeting(&self, item_guid: i32) -> Option<(u32, f32)> {
        let definition = self.discipline_definition(self.item_use_effect_name(item_guid)?)?;
        Some((definition.flags, definition.max_distance))
    }

    pub(crate) fn item_has_resolved_use_effect(&self, item_guid: i32) -> Option<bool> {
        let Some(name) = self.item_use_effect_name(item_guid) else {
            return self
                .item_use_effect_names_by_guid
                .contains_key(&item_guid)
                .then_some(false);
        };
        Some(self.discipline_definition(name).is_some())
    }

    pub(crate) fn actor_item_requirements_satisfied(
        &self,
        actor_guid: i32,
        item_guid: i32,
    ) -> Option<bool> {
        if actor_guid == 0 || item_guid == 0 {
            return None;
        }
        if self.thing_kinds_by_guid.get(&actor_guid) != Some(&RuntimeThingKind::Player) {
            return Some(true);
        }
        let (requirements, count) = self.item_requirements_by_guid.get(&item_guid)?;
        let count = usize::from(*count).min(requirements.len());
        Some(self.actor_meets_requirements(actor_guid, &requirements[..count]))
    }

    /// What the world has to know of the item `item_guid` this host made from its template.
    pub(crate) fn item_template_state(
        &self,
        item_guid: i32,
    ) -> Option<crate::RuntimeItemTemplateState> {
        Some(crate::RuntimeItemTemplateState {
            category: *self.item_category_by_guid.get(&item_guid)?,
            subtype: self
                .item_subtype_by_guid
                .get(&item_guid)
                .copied()
                .unwrap_or(0),
            flags: self
                .item_flags_by_guid
                .get(&item_guid)
                .copied()
                .unwrap_or(0),
            charges: self.item_charges(item_guid).unwrap_or(0),
            effects: self
                .item_template_effects_by_guid
                .get(&item_guid)
                .cloned()
                .unwrap_or_default(),
        })
    }

    pub(crate) fn knows_thing(&self, thing_guid: i32) -> bool {
        self.thing_kinds_by_guid.contains_key(&thing_guid)
    }

    /// Whether a player meets all of an item's `requirements`; other actors have none to meet.
    pub(crate) fn actor_meets_requirements(
        &self,
        actor_guid: i32,
        requirements: &[Option<ThingItemRequirementMetadata>],
    ) -> bool {
        if self.thing_kinds_by_guid.get(&actor_guid) != Some(&RuntimeThingKind::Player) {
            return true;
        }
        let archetype = self.actor_archetype(actor_guid).unwrap_or(0) as u32;
        requirements.iter().flatten().all(|requirement| {
            let stat_id = requirement.stat_id;
            if (0x13..=0x18).contains(&stat_id) {
                return match stat_id {
                    0x13 => archetype == 0,
                    0x14 => archetype == 1,
                    0x15 => archetype == 2,
                    0x16 => archetype != 0,
                    0x17 => archetype != 1,
                    0x18 => archetype != 2,
                    _ => false,
                };
            }

            let current = match stat_id {
                1..=17 => f32::from_bits(self.actor_stat_bits(actor_guid, stat_id as i32 - 1)),
                0x12 => f32::from_bits(self.actor_health_bits(actor_guid)),
                0x19 => f32::from_bits(self.actor_stat_bits(actor_guid, 17)),
                0x1a => f32::from_bits(self.actor_stat_bits(actor_guid, 18)),
                _ => return false,
            };
            if !current.is_finite() {
                return false;
            }
            let required = requirement.value();
            if stat_id == 10 {
                if required < current {
                    return false;
                }
            } else if current < required {
                return false;
            }
            if required < 0.0 && -current < required {
                return false;
            }
            true
        })
    }

    pub(crate) fn item_use_grid_allowed(&self, item_guid: i32) -> Option<bool> {
        let allowed_grid_mask = self
            .item_inventory_allowed_grid_mask_by_guid
            .get(&item_guid)
            .copied()?;
        if allowed_grid_mask & 0x1ff == 0 {
            return Some(true);
        }
        if self.thing_kinds_by_guid.get(&item_guid) != Some(&RuntimeThingKind::Weapon) {
            return Some(false);
        }
        let attack_mode = self
            .weapon_active_attack_mode_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0)
            .min(1) as usize;
        Some(
            self.weapon_attack_flags_by_guid
                .get(&item_guid)
                .copied()
                .unwrap_or([0; 2])[attack_mode]
                & 0x20
                != 0,
        )
    }

    pub(crate) fn item_active_weapon_attack_flags(&self, item_guid: i32) -> Option<u32> {
        if self.thing_kinds_by_guid.get(&item_guid) != Some(&RuntimeThingKind::Weapon) {
            return None;
        }
        let attack_mode = self
            .weapon_active_attack_mode_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0)
            .min(1) as usize;
        Some(
            self.weapon_attack_flags_by_guid
                .get(&item_guid)
                .copied()
                .unwrap_or([0; 2])[attack_mode],
        )
    }

    pub(crate) fn seed_item_template_profile(
        &mut self,
        item_guid: i32,
        equip_slot_mask: u32,
        icon_size_code: Option<u32>,
        item_category: u32,
        item_subtype: u32,
        item_flags: u32,
        charges: i32,
        weapon_attack_flags: [u32; 2],
    ) {
        if item_guid == 0 {
            return;
        }
        self.item_equip_slot_mask_by_guid
            .insert(item_guid, equip_slot_mask);
        self.item_category_by_guid.insert(item_guid, item_category);
        self.item_subtype_by_guid.insert(item_guid, item_subtype);
        self.seed_item_flags(item_guid, item_flags as i32);
        self.seed_item_charges(item_guid, charges);
        if let Some((width, height)) = icon_size_code.and_then(item_icon_grid_dimensions) {
            self.item_inventory_allowed_grid_mask_by_guid.insert(
                item_guid,
                item_icon_allowed_grid_mask(item_category, width, height),
            );
            self.item_inventory_grid_width_by_guid
                .insert(item_guid, width);
            self.item_inventory_grid_height_by_guid
                .insert(item_guid, height);
        }
        if self.thing_kinds_by_guid.get(&item_guid) == Some(&RuntimeThingKind::Weapon) {
            self.weapon_active_attack_mode_by_guid.insert(item_guid, 0);
            self.weapon_attack_flags_by_guid
                .insert(item_guid, weapon_attack_flags);
        }
    }

    pub(crate) fn actor_action_cast_selected_item_target(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
    ) -> bool {
        if target_guid == 0
            || !self
                .thing_kinds_by_guid
                .get(&target_guid)
                .is_some_and(|kind| kind.matches_query(RuntimeThingKind::Item))
        {
            return false;
        }
        let Some(discipline_name) = self.selected_actor_discipline_name(actor_guid) else {
            return false;
        };
        let Some((level, definition)) =
            self.actor_discipline_definition(actor_guid, Some(discipline_name))
        else {
            return false;
        };
        if definition.flags & 0x04 == 0 {
            return false;
        }
        let Some(level_index) = usize::try_from(level).ok().filter(|index| *index < 5) else {
            return false;
        };
        let (resource_stat, resource_cost_bits, resource_sufficient) =
            self.actor_discipline_resource_metadata(actor_guid, level_index, definition);
        self.world_commands
            .push(RuntimeWorldCommand::ActorActionCast {
                actor_guid,
                target_guid,
                source_item_guid: 0,
                discipline_name: Some(discipline_name),
                level,
                flags: definition.flags,
                cast_motion_mode: 0x91 + definition.cast_animation as i32,
                max_distance_bits: definition.max_distance.to_bits(),
                resource_stat,
                resource_cost_bits,
                resource_sufficient,
                recast_time_ms: definition.recast_times_ms[level_index],
            });
        true
    }

    pub(crate) fn actor_item_use_effect_stat_requirements_satisfied(
        &self,
        actor_guid: i32,
        item_guid: i32,
    ) -> Option<bool> {
        let definition = self.discipline_definition(self.item_use_effect_name(item_guid)?)?;
        if self.thing_kinds_by_guid.get(&actor_guid) != Some(&RuntimeThingKind::Player) {
            return Some(true);
        }
        Some(definition.stat_checks.iter().flatten().all(|check| {
            let stat = f32::from_bits(self.actor_stat_bits(actor_guid, check.stat));
            if !stat.is_finite() {
                return false;
            }
            if check.value <= 0 {
                stat <= check.value.saturating_abs() as f32
            } else {
                stat >= check.value as f32
            }
        }))
    }

    pub fn actor_item_use_effect_resource_metadata(
        &self,
        actor_guid: i32,
        item_guid: i32,
    ) -> Option<(i32, i32, u32, Option<bool>)> {
        let definition = self.discipline_definition(self.item_use_effect_name(item_guid)?)?;
        let level = self
            .item_use_effect_levels_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0)
            .clamp(0, 4);
        let (resource_stat, resource_cost_bits, sufficient) =
            self.actor_discipline_resource_metadata(actor_guid, level as usize, definition);
        Some((level, resource_stat, resource_cost_bits, sufficient))
    }

    pub(crate) fn actor_action_cast_item_use_effect_target(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
        item_guid: i32,
    ) -> bool {
        const ITEM_CATEGORY_DISCIPLINE_CARRIER: u32 = 0x0b;
        if actor_guid == 0
            || target_guid == 0
            || item_guid == 0
            || self.item_category(item_guid) != Some(ITEM_CATEGORY_DISCIPLINE_CARRIER)
            || !self
                .thing_kinds_by_guid
                .get(&target_guid)
                .is_some_and(|kind| kind.matches_query(RuntimeThingKind::Actor))
        {
            return false;
        }
        let Some(name) = self.item_use_effect_name(item_guid).map(str::to_owned) else {
            return false;
        };
        let Some((level, resource_stat, resource_cost_bits, resource_sufficient)) =
            self.actor_item_use_effect_resource_metadata(actor_guid, item_guid)
        else {
            return false;
        };
        let Some((flags, cast_animation, max_distance, recast_time_ms)) =
            self.discipline_definition(&name).map(|definition| {
                (
                    definition.flags,
                    definition.cast_animation,
                    definition.max_distance,
                    definition.recast_times_ms[level as usize],
                )
            })
        else {
            return false;
        };
        let discipline_name = self.intern_host_string(&name);
        self.world_commands
            .push(RuntimeWorldCommand::ActorActionCast {
                actor_guid,
                target_guid,
                source_item_guid: item_guid,
                discipline_name: Some(discipline_name),
                level,
                flags,
                cast_motion_mode: 0x91 + cast_animation as i32,
                max_distance_bits: max_distance.to_bits(),
                resource_stat,
                resource_cost_bits,
                resource_sufficient,
                recast_time_ms,
            });
        true
    }

    pub(crate) fn item_effect_application_metadata(
        &self,
        effect_name: &str,
        level: i32,
        value_bits: u32,
        duration_ms: i32,
    ) -> Option<(u32, u32, u32, i32, i32)> {
        self.effect_application_metadata(effect_name, level, level == -1, value_bits, duration_ms)
    }

    #[cfg(test)]
    pub(crate) fn add_item_actor_effect(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        effect_name: &str,
        level: i32,
        value_bits: u32,
        duration_ms: i32,
    ) -> Option<i32> {
        self.add_item_actor_effect_mode(
            actor_guid,
            item_guid,
            effect_name,
            level,
            value_bits,
            duration_ms,
            2,
        )
    }

    pub(crate) fn add_item_actor_effect_mode(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        effect_name: &str,
        level: i32,
        value_bits: u32,
        duration_ms: i32,
        mode: i32,
    ) -> Option<i32> {
        if actor_guid == 0 || item_guid == 0 || effect_name.trim().is_empty() {
            return None;
        }
        let level = if level == -1 { -1 } else { level.min(5) };
        self.item_effect_application_metadata(effect_name, level, value_bits, duration_ms)?;
        if self.purge_actor_effects_for_definition(
            actor_guid,
            effect_name,
            level,
            level == -1,
            value_bits,
        ) {
            return None;
        }
        let effect_name = Some(self.intern_host_string(effect_name.trim()));
        let effect_guid = self.allocate_actor_effect_guid(actor_guid);
        if effect_guid == 0 {
            return None;
        }
        if level == -1 {
            self.remember_actor_effect(
                actor_guid,
                effect_guid,
                effect_name,
                -1,
                true,
                value_bits,
                0,
                0.0f32.to_bits(),
            );
            self.sync_actor_effect_flags(effect_guid, mode);
            self.apply_actor_effect_add_side_effect(actor_guid, effect_name);
            self.mark_actor_effect_consumed_if_instant(effect_guid, effect_name);
            self.refresh_actor_effect_derived_state(actor_guid, effect_name);
            self.world_commands
                .push(RuntimeWorldCommand::ActorAddEffectValue {
                    actor_guid,
                    effect_guid,
                    effect_name,
                    duration: duration_ms,
                    value_bits,
                    creator_guid: item_guid,
                    flags: mode,
                    int_param: 0,
                    float_param_bits: 0.0f32.to_bits(),
                });
        } else {
            self.remember_actor_effect(
                actor_guid,
                effect_guid,
                effect_name,
                level,
                false,
                0.0f32.to_bits(),
                0,
                0.0f32.to_bits(),
            );
            self.sync_actor_effect_flags(effect_guid, mode);
            self.apply_actor_effect_add_side_effect(actor_guid, effect_name);
            self.mark_actor_effect_consumed_if_instant(effect_guid, effect_name);
            self.refresh_actor_effect_derived_state(actor_guid, effect_name);
            self.world_commands
                .push(RuntimeWorldCommand::ActorAddEffect {
                    actor_guid,
                    effect_guid,
                    effect_name,
                    duration: duration_ms,
                    level,
                    creator_guid: item_guid,
                    flags: mode,
                    weapon_guid: 0,
                    weapon_value_bits: 0.0f32.to_bits(),
                });
        }
        Some(effect_guid)
    }

    #[cfg(test)]
    pub(crate) fn add_item_actor_effect_at_node(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        node_index: usize,
        effect_name: &str,
        level: i32,
        value_bits: u32,
        duration_ms: i32,
    ) -> Option<i32> {
        self.add_item_actor_effect_at_node_mode(
            actor_guid,
            item_guid,
            effect_name,
            level,
            value_bits,
            duration_ms,
            node_index,
            2,
        )
    }

    pub(crate) fn add_item_actor_effect_at_node_mode(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        effect_name: &str,
        level: i32,
        value_bits: u32,
        duration_ms: i32,
        node_index: usize,
        mode: i32,
    ) -> Option<i32> {
        let effect_guid = self.add_item_actor_effect_mode(
            actor_guid,
            item_guid,
            effect_name,
            level,
            value_bits,
            duration_ms,
            mode,
        );
        let key = (item_guid, node_index);
        if let Some(effect_guid) = effect_guid {
            self.item_effect_guid_by_node
                .insert(key, (actor_guid, effect_guid));
        } else {
            self.item_effect_guid_by_node.remove(&key);
        }
        effect_guid
    }

    /// For each effect an item's template gives, in order, the guid of the one it gave its
    /// wearer, or 0.
    pub(crate) fn item_effect_links(&self, item_guid: i32) -> Vec<i32> {
        let mut links = Vec::new();
        for (&(_, node), &(_, effect_guid)) in self
            .item_effect_guid_by_node
            .range((item_guid, 0)..=(item_guid, usize::MAX))
        {
            links.resize(links.len().max(node + 1), 0);
            links[node] = effect_guid;
        }
        links
    }

    /// Ties effects already on an actor to the item that gave them, so that they end when it
    /// is taken off. A guid of an effect the actor does not have is passed over.
    pub(crate) fn restore_item_effect_links(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        links: &[i32],
    ) {
        for (node, &effect_guid) in links.iter().enumerate() {
            if self
                .actor_effects_by_guid
                .get(&effect_guid)
                .is_some_and(|effect| effect.actor_guid == actor_guid)
            {
                self.item_effect_guid_by_node
                    .insert((item_guid, node), (actor_guid, effect_guid));
            }
        }
    }

    pub(crate) fn remove_item_actor_effect_nodes(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
    ) -> usize {
        let keys = self
            .item_effect_guid_by_node
            .range((item_guid, 0)..=(item_guid, usize::MAX))
            .map(|(&key, _)| key)
            .collect::<Vec<_>>();
        let mut removed = 0usize;
        for key in keys {
            if let Some((effect_actor_guid, effect_guid)) =
                self.item_effect_guid_by_node.remove(&key)
                && effect_actor_guid == actor_guid
            {
                removed +=
                    usize::from(self.queue_remove_actor_effect_by_guid(actor_guid, effect_guid));
            }
        }
        removed
    }

    pub fn seed_starting_inventory_item(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        template_name: &str,
        kind: RuntimeThingKind,
        item_flags: i32,
        slot_code: u32,
        equip_slot_mask: u32,
        icon_size_code: Option<u32>,
        weapon_attack_flags: [u32; 2],
        item_category: u32,
        item_subtype: u32,
        charges: i32,
    ) -> Option<u32> {
        if actor_guid == 0 || item_guid == 0 || template_name.trim().is_empty() {
            return None;
        }
        let template_handle = self.intern_host_string(template_name.trim());
        self.register_thing_kind(item_guid, kind);
        self.thing_template_names_by_guid
            .insert(item_guid, Some(template_handle));
        self.seed_item_flags(item_guid, item_flags);
        self.item_charges_by_guid.insert(item_guid, charges);
        self.item_equip_slot_mask_by_guid
            .insert(item_guid, equip_slot_mask);
        if kind == RuntimeThingKind::Weapon {
            self.weapon_active_attack_mode_by_guid.insert(item_guid, 0);
            self.weapon_attack_flags_by_guid
                .insert(item_guid, weapon_attack_flags);
        }
        if let Some(icon_size_code) = icon_size_code {
            if let Some((grid_width, grid_height)) = item_icon_grid_dimensions(icon_size_code) {
                self.item_inventory_allowed_grid_mask_by_guid.insert(
                    item_guid,
                    item_icon_allowed_grid_mask(item_category, grid_width, grid_height),
                );
                self.item_inventory_grid_width_by_guid
                    .insert(item_guid, grid_width);
                self.item_inventory_grid_height_by_guid
                    .insert(item_guid, grid_height);
            }
        }
        self.item_category_by_guid.insert(item_guid, item_category);
        self.item_subtype_by_guid.insert(item_guid, item_subtype);
        if inventory_grid_dimensions(slot_code).is_some()
            && self.try_place_inventory_item_in_grid(actor_guid, item_guid, slot_code)
        {
            return Some(template_handle);
        }
        self.link_actor_inventory_item(actor_guid, item_guid);
        self.item_inventory_slot_by_guid
            .insert(item_guid, slot_code);
        Some(template_handle)
    }

    /// Moves a starting item to the cell of its slot's grid it was carried in, when the cell is
    /// on the grid.
    pub(crate) fn seed_starting_inventory_cell(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        slot_code: u32,
        [grid_x, grid_y]: [u32; 2],
    ) {
        let Some((columns, rows)) = inventory_grid_dimensions(slot_code) else {
            return;
        };
        if grid_x < columns && grid_y < rows {
            self.seed_actor_inventory_item_placement(
                actor_guid,
                item_guid,
                RuntimeInventoryPlacement {
                    slot_code,
                    grid_x: Some(grid_x),
                    grid_y: Some(grid_y),
                },
            );
        }
    }

    pub(crate) fn seed_actor_held_item(&mut self, actor_guid: i32, item_guid: i32) {
        if actor_guid == 0 {
            return;
        }
        if item_guid == 0 {
            self.actor_held_item_by_guid.remove(&actor_guid);
            return;
        }
        self.unlink_inventory_item(item_guid);
        self.actor_held_item_by_guid
            .retain(|_, held_item_guid| *held_item_guid != item_guid);
        let old_kind = self.thing_kinds_by_guid.get(&item_guid).copied();
        self.thing_kinds_by_guid.insert(
            item_guid,
            merge_runtime_thing_kind(old_kind, RuntimeThingKind::Item),
        );
        self.actor_held_item_by_guid.insert(actor_guid, item_guid);
    }

    pub(crate) fn accept_detached_item_for_nonlocal_actor(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
    ) -> Option<RuntimeItemAcceptance> {
        if actor_guid == 0 || item_guid == 0 {
            return None;
        }
        if self.try_pickup_item_into_grids_once(actor_guid, item_guid) {
            return self
                .item_inventory_placement(item_guid)
                .map(RuntimeItemAcceptance::Inventory);
        }
        self.repack_actor_backpack_grid(actor_guid);
        if self.try_pickup_item_into_grids_once(actor_guid, item_guid) {
            return self
                .item_inventory_placement(item_guid)
                .map(RuntimeItemAcceptance::Inventory);
        }
        if self.actor_held_item(actor_guid) != 0 {
            return None;
        }
        self.seed_actor_held_item(actor_guid, item_guid);
        Some(RuntimeItemAcceptance::Held)
    }

    pub(crate) fn capture_thing(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 4 {
            return CodexNativeOutcome::Fault;
        }
        let Some(script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(thing_guid) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(capture_id) = int_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        self.captures_by_thing
            .entry(thing_guid)
            .or_default()
            .insert(script_guid, capture_id);
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn actor_set_no_item_armor(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(armor_template) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if actor_guid != 0 {
            self.actor_no_item_armor_by_guid
                .insert(actor_guid, armor_template);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ActorSetNoItemArmor {
                actor_guid,
                armor_template,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn actor_add_to_inventory(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(item_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let valid_item = item_guid != 0
            && self
                .thing_kinds_by_guid
                .get(&item_guid)
                .copied()
                .is_some_and(|kind| kind.matches_query(RuntimeThingKind::Item));
        if actor_guid == 0 || !valid_item {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        if self.item_is_money(item_guid) {
            let delta = self
                .item_charges_by_guid
                .get(&item_guid)
                .copied()
                .unwrap_or(0);
            let gold = self
                .actor_gold_by_guid
                .get(&actor_guid)
                .copied()
                .unwrap_or(0)
                .wrapping_add(delta);
            self.actor_gold_by_guid.insert(actor_guid, gold);
            self.world_commands.push(RuntimeWorldCommand::ActorAddGold {
                actor_guid,
                delta,
                picked_up: true,
            });
            self.remove_picked_up_item(item_guid);
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(true));
        }
        if self.item_category_by_guid.get(&item_guid).copied() == Some(7) {
            self.remove_picked_up_item(item_guid);
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(true));
        }
        if self.try_pickup_item_into_grids_once(actor_guid, item_guid) {
            self.world_commands
                .push(RuntimeWorldCommand::ActorAddToInventory {
                    actor_guid,
                    item_guid,
                });
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(true));
        }

        let is_local_player = actor_guid == self.current_player_guid && actor_guid != 0;
        if is_local_player && self.actor_held_item(actor_guid) == 0 {
            self.seed_actor_held_item(actor_guid, item_guid);
            self.world_commands
                .push(RuntimeWorldCommand::ActorHoldItem {
                    actor_guid,
                    item_guid,
                });
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(true));
        }

        self.repack_actor_backpack_grid(actor_guid);
        if self.try_pickup_item_into_grids_once(actor_guid, item_guid) {
            self.world_commands
                .push(RuntimeWorldCommand::ActorAddToInventory {
                    actor_guid,
                    item_guid,
                });
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(true));
        }
        if self.actor_held_item(actor_guid) != 0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        self.seed_actor_held_item(actor_guid, item_guid);
        self.world_commands
            .push(RuntimeWorldCommand::ActorHoldItem {
                actor_guid,
                item_guid,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn remove_picked_up_item(&mut self, item_guid: i32) {
        self.unlink_inventory_item(item_guid);
        self.actor_held_item_by_guid
            .retain(|_, held_item_guid| *held_item_guid != item_guid);
        self.removed_thing_guids.insert(item_guid);
        self.world_commands.push(RuntimeWorldCommand::ThingRemove {
            thing_guid: item_guid,
        });
    }

    pub(crate) fn actor_get_held_item(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(self.actor_held_item(actor_guid)))
    }

    pub(crate) fn actor_destroy_held_item(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let item_guid = self.actor_held_item(actor_guid);
        if actor_guid == 0 || item_guid == 0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        self.actor_held_item_by_guid.remove(&actor_guid);
        self.removed_thing_guids.insert(item_guid);
        self.world_commands.push(RuntimeWorldCommand::ThingRemove {
            thing_guid: item_guid,
        });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn actor_get_first_inventory_item(
        &self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.actor_first_inventory_item_by_guid
                .get(&actor_guid)
                .copied()
                .unwrap_or(0),
        ))
    }

    pub(crate) fn item_get_flags(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let item_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.item_flags_by_guid
                .get(&item_guid)
                .copied()
                .unwrap_or(0),
        ))
    }

    pub(crate) fn item_set_flags(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let item_guid = receiver_guid(args).unwrap_or(0);
        let Some(flags) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let old = self
            .item_flags_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        let new = old | flags;
        if item_guid != 0 {
            self.item_flags_by_guid.insert(item_guid, new);
            self.world_commands.push(RuntimeWorldCommand::ItemSetFlags {
                item_guid,
                old_flags: old,
                new_flags: new,
                changed_flags: flags,
            });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Int(old))
    }

    pub(crate) fn item_clear_flags(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let item_guid = receiver_guid(args).unwrap_or(0);
        let Some(flags) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let old = self
            .item_flags_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        let new = old & !flags;
        if item_guid != 0 {
            self.item_flags_by_guid.insert(item_guid, new);
            self.world_commands
                .push(RuntimeWorldCommand::ItemClearFlags {
                    item_guid,
                    old_flags: old,
                    new_flags: new,
                    changed_flags: flags,
                });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Int(old))
    }

    pub(crate) fn item_get_prev_inventory_item(
        &self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let item_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.item_prev_inventory_item_by_guid
                .get(&item_guid)
                .copied()
                .unwrap_or(0),
        ))
    }

    pub(crate) fn item_get_next_inventory_item(
        &self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let item_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.item_next_inventory_item_by_guid
                .get(&item_guid)
                .copied()
                .unwrap_or(0),
        ))
    }

    pub(crate) fn item_remove_from_inventory(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let item_guid = receiver_guid(args).unwrap_or(0);
        if !matches!(
            self.thing_kinds_by_guid.get(&item_guid),
            Some(RuntimeThingKind::Item | RuntimeThingKind::Weapon | RuntimeThingKind::Armor)
        ) {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(0));
        }
        let inventory_owner_guid = self
            .item_inventory_owner_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        let held_owner_guid = self
            .actor_held_item_by_guid
            .iter()
            .find_map(|(&actor_guid, &held_item_guid)| {
                (held_item_guid == item_guid).then_some(actor_guid)
            })
            .unwrap_or(0);
        let actor_guid = if inventory_owner_guid != 0 {
            inventory_owner_guid
        } else {
            held_owner_guid
        };
        if actor_guid == 0 || item_guid == 0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(0));
        }
        let old_item_flags = self
            .item_flags_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        if self
            .actor_shape_shift_templates_by_guid
            .contains_key(&actor_guid)
            || (old_item_flags & 0x0020_0000 != 0
                && self
                    .actor_override_saved_inventory_by_guid
                    .get(&actor_guid)
                    .is_some_and(|&(saved_weapon, saved_secondary_armor)| {
                        item_guid == saved_weapon || item_guid == saved_secondary_armor
                    }))
        {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(0));
        }
        if old_item_flags & 0x0020_0000 != 0 {
            let new_item_flags = old_item_flags & !0x0020_0000;
            self.seed_item_flags(item_guid, new_item_flags);
            self.world_commands
                .push(RuntimeWorldCommand::ItemClearFlags {
                    item_guid,
                    old_flags: old_item_flags,
                    new_flags: new_item_flags,
                    changed_flags: 0x0020_0000,
                });
        }
        self.remove_item_actor_effect_nodes(actor_guid, item_guid);
        if old_item_flags & 0x1 == 0
            || self
                .item_charges_by_guid
                .get(&item_guid)
                .copied()
                .unwrap_or(0)
                > 0
        {
            self.world_commands.push(RuntimeWorldCommand::ThingFoley {
                thing_guid: actor_guid,
                mode: 0x15,
            });
        }
        let owner_position = self
            .thing_positions_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or([0.0f32.to_bits(); 3]);
        let owner_orientation = self
            .thing_orientations_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or([0.0f32.to_bits(); 3]);
        self.seed_remove_inventory_item(item_guid);
        self.seed_thing_position_bits(item_guid, owner_position);
        self.seed_thing_orientation_bits(item_guid, owner_orientation);
        self.world_commands
            .push(RuntimeWorldCommand::ActorRemoveFromInventory {
                actor_guid,
                item_guid,
            });
        self.world_commands
            .push(RuntimeWorldCommand::ThingReturnToWorld {
                thing_guid: item_guid,
            });
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetPosition {
                thing_guid: item_guid,
                position_array: None,
                position_bits: Some(owner_position),
            });
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetOrientation {
                thing_guid: item_guid,
                orientation_array: None,
                orientation_bits: Some(owner_orientation),
            });
        let old_render_flags = self
            .thing_render_flags_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        let new_render_flags = old_render_flags & !0x0000_0002;
        self.seed_thing_render_flags(item_guid, new_render_flags);
        if new_render_flags != old_render_flags {
            self.world_commands
                .push(RuntimeWorldCommand::ThingClearRenderFlags {
                    thing_guid: item_guid,
                    old_flags: old_render_flags,
                    new_flags: new_render_flags,
                    changed_flags: 0x0000_0002,
                });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Int(actor_guid))
    }

    pub(crate) fn actor_held_item(&self, actor_guid: i32) -> i32 {
        self.actor_held_item_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or(0)
    }

    #[cfg(test)]
    pub(crate) fn inventory_grid_has_room_for_item_icon(
        &self,
        actor_guid: i32,
        item_guid: i32,
        grid_mask: u32,
    ) -> bool {
        let Some(item_width) = self
            .item_inventory_grid_width_by_guid
            .get(&item_guid)
            .copied()
        else {
            return false;
        };
        let Some(item_height) = self
            .item_inventory_grid_height_by_guid
            .get(&item_guid)
            .copied()
        else {
            return false;
        };
        self.inventory_grid_has_room_for_dimensions(actor_guid, item_width, item_height, grid_mask)
    }

    pub(crate) fn inventory_grid_has_room_for_dimensions(
        &self,
        actor_guid: i32,
        item_width: u32,
        item_height: u32,
        grid_mask: u32,
    ) -> bool {
        let Some((grid_columns, grid_rows)) = inventory_grid_dimensions(grid_mask) else {
            return false;
        };
        if item_width == 0
            || item_height == 0
            || item_width > grid_columns
            || item_height > grid_rows
        {
            return false;
        }

        let mut inventory_items = Vec::new();
        let mut cursor = self
            .actor_first_inventory_item_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or(0);
        while cursor != 0 {
            inventory_items.push(cursor);
            cursor = self
                .item_next_inventory_item_by_guid
                .get(&cursor)
                .copied()
                .unwrap_or(0);
        }

        for y in 0..=(grid_rows - item_height) {
            for x in 0..=(grid_columns - item_width) {
                let overlaps = inventory_items.iter().copied().any(|other_guid| {
                    if self.item_inventory_slot_by_guid.get(&other_guid).copied() != Some(grid_mask)
                    {
                        return false;
                    }
                    let Some(other_x) =
                        self.item_inventory_grid_x_by_guid.get(&other_guid).copied()
                    else {
                        return false;
                    };
                    let Some(other_y) =
                        self.item_inventory_grid_y_by_guid.get(&other_guid).copied()
                    else {
                        return false;
                    };
                    let Some(other_width) = self
                        .item_inventory_grid_width_by_guid
                        .get(&other_guid)
                        .copied()
                    else {
                        return false;
                    };
                    let Some(other_height) = self
                        .item_inventory_grid_height_by_guid
                        .get(&other_guid)
                        .copied()
                    else {
                        return false;
                    };
                    x < other_x.saturating_add(other_width)
                        && other_x < x.saturating_add(item_width)
                        && y < other_y.saturating_add(other_height)
                        && other_y < y.saturating_add(item_height)
                });
                if !overlaps {
                    return true;
                }
            }
        }
        false
    }

    pub(crate) fn repack_actor_backpack_grid(&mut self, actor_guid: i32) {
        let mut inventory_items = Vec::new();
        let mut cursor = self
            .actor_first_inventory_item_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or(0);
        while cursor != 0 {
            inventory_items.push(cursor);
            cursor = self
                .item_next_inventory_item_by_guid
                .get(&cursor)
                .copied()
                .unwrap_or(0);
        }

        for item_guid in inventory_items.iter().copied() {
            if self.item_inventory_slot_by_guid.get(&item_guid).copied() == Some(0x400) {
                self.item_inventory_slot_by_guid.insert(item_guid, 0);
                self.item_inventory_grid_x_by_guid.remove(&item_guid);
                self.item_inventory_grid_y_by_guid.remove(&item_guid);
            }
        }

        for height in (1..=3).rev() {
            for width in (1..=3).rev() {
                for item_guid in inventory_items.iter().copied() {
                    if self
                        .item_inventory_slot_by_guid
                        .get(&item_guid)
                        .copied()
                        .unwrap_or(0)
                        != 0
                        || self
                            .item_inventory_grid_width_by_guid
                            .get(&item_guid)
                            .copied()
                            != Some(width)
                        || self
                            .item_inventory_grid_height_by_guid
                            .get(&item_guid)
                            .copied()
                            != Some(height)
                    {
                        continue;
                    }
                    if !self.try_place_inventory_item_in_grid(actor_guid, item_guid, 0x400)
                        && width == 1
                        && height == 1
                    {
                        self.try_place_inventory_item_in_grid(actor_guid, item_guid, 0x200);
                    }
                }
            }
        }
    }

    pub(crate) fn try_pickup_item_into_grids_once(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
    ) -> bool {
        let allowed_mask = self
            .item_inventory_allowed_grid_mask_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        let active_weapon_flags =
            if self.thing_kinds_by_guid.get(&item_guid) == Some(&RuntimeThingKind::Weapon) {
                let active_mode = self
                    .weapon_active_attack_mode_by_guid
                    .get(&item_guid)
                    .copied()
                    .unwrap_or(0) as usize;
                self.weapon_attack_flags_by_guid
                    .get(&item_guid)
                    .and_then(|flags| flags.get(active_mode))
                    .copied()
                    .unwrap_or(0)
            } else {
                0
            };
        let backpack_first = allowed_mask & 0x1ff != 0
            && (self.thing_kinds_by_guid.get(&item_guid) != Some(&RuntimeThingKind::Weapon)
                || active_weapon_flags & 0x20 == 0);
        let try_once = |this: &mut Self| {
            if backpack_first {
                this.try_place_inventory_item_in_grid(actor_guid, item_guid, 0x400)
                    || this.try_place_inventory_item_in_grid(actor_guid, item_guid, 0x200)
            } else {
                this.try_place_inventory_item_in_grid(actor_guid, item_guid, 0x200)
                    || this.try_place_inventory_item_in_grid(actor_guid, item_guid, 0x400)
            }
        };
        try_once(self)
    }

    pub(crate) fn link_actor_inventory_item(&mut self, actor_guid: i32, item_guid: i32) {
        self.unlink_inventory_item(item_guid);
        self.actor_held_item_by_guid
            .retain(|_, held_item_guid| *held_item_guid != item_guid);
        let old_kind = self.thing_kinds_by_guid.get(&item_guid).copied();
        self.thing_kinds_by_guid.insert(
            item_guid,
            merge_runtime_thing_kind(old_kind, RuntimeThingKind::Item),
        );
        let old_first = self
            .actor_first_inventory_item_by_guid
            .insert(actor_guid, item_guid)
            .unwrap_or(0);
        self.item_inventory_owner_by_guid
            .insert(item_guid, actor_guid);
        self.item_prev_inventory_item_by_guid.insert(item_guid, 0);
        self.item_next_inventory_item_by_guid
            .insert(item_guid, old_first);
        if old_first != 0 {
            self.item_prev_inventory_item_by_guid
                .insert(old_first, item_guid);
        }
    }

    pub(crate) fn unlink_inventory_item(&mut self, item_guid: i32) {
        self.item_inventory_slot_by_guid.remove(&item_guid);
        self.item_inventory_grid_x_by_guid.remove(&item_guid);
        self.item_inventory_grid_y_by_guid.remove(&item_guid);
        let actor_guid = self
            .item_inventory_owner_by_guid
            .remove(&item_guid)
            .unwrap_or(0);
        let prev_item = self
            .item_prev_inventory_item_by_guid
            .remove(&item_guid)
            .unwrap_or(0);
        let next_item = self
            .item_next_inventory_item_by_guid
            .remove(&item_guid)
            .unwrap_or(0);
        if prev_item != 0 {
            self.item_next_inventory_item_by_guid
                .insert(prev_item, next_item);
        }
        if next_item != 0 {
            self.item_prev_inventory_item_by_guid
                .insert(next_item, prev_item);
        }
        if actor_guid != 0 {
            if self.actor_first_inventory_item_by_guid.get(&actor_guid) == Some(&item_guid) {
                if next_item == 0 {
                    self.actor_first_inventory_item_by_guid.remove(&actor_guid);
                } else {
                    self.actor_first_inventory_item_by_guid
                        .insert(actor_guid, next_item);
                }
            }
        }
    }
}

impl RuntimeItemTemplateEffectState {
    /// The effects every thing of a template has.
    pub fn of_template(metadata: &ThingTemplateMetadata) -> Vec<Self> {
        metadata
            .item_effects
            .iter()
            .flatten()
            .take(metadata.item_effect_count as usize)
            .filter_map(|effect| {
                let end = effect
                    .name
                    .iter()
                    .position(|byte| *byte == 0)
                    .unwrap_or(effect.name.len());
                let name = std::str::from_utf8(&effect.name[..end]).ok()?.to_owned();
                Some(RuntimeItemTemplateEffectState {
                    name,
                    level: effect.level,
                    value_bits: effect.value_bits,
                    duration_ms: effect.duration_ms,
                })
            })
            .collect()
    }
}
