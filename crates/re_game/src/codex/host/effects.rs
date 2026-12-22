//! Actor effect host methods.

use super::*;

/// On an effect an item gives while it is worn. It stays on an actor who dies.
pub(crate) const EFFECT_FROM_WORN_ITEM: i32 = 1;

/// The effects every actor of a kind has from the moment it is made.
pub(crate) fn standing_effects(archetype: Option<u8>) -> &'static [&'static str] {
    match archetype {
        Some(0) => &["ef_decreasefrenzy"],
        Some(2) => &["ef_increasemanaot", "ef_increasebloodot"],
        _ => &[],
    }
}

impl RuntimeCodexHost {
    pub(crate) fn recompute_actor_effective_stat(
        &mut self,
        actor_guid: i32,
        stat: i32,
    ) -> Option<u32> {
        if actor_guid == 0 || !(0..=18).contains(&stat) {
            return None;
        }
        let max_stat = if stat == 6 { 16 } else { 18 };
        let base = f32::from_bits(self.actor_base_stat_bits(actor_guid, stat));
        if !base.is_finite() {
            return None;
        }
        let modifier = self.actor_effect_type_value(actor_guid, 3, stat as u32);
        if !modifier.is_finite() {
            return None;
        }
        let mut current = (base + modifier).clamp(0.0, 10_000.0);
        if matches!(stat, 6 | 0x11) {
            let max_value = f32::from_bits(self.actor_stat_bits(actor_guid, max_stat));
            if !max_value.is_finite() {
                return None;
            }
            current = current.min(max_value.max(0.0));
        }
        if stat == 8 && matches!(self.actor_archetype(actor_guid), Some(2 | 3)) {
            current = 0.0;
        }
        let bits = current.to_bits();
        self.actor_stats_by_guid.insert((actor_guid, stat), bits);
        Some(bits)
    }

    pub(crate) fn recompute_actor_effective_soak(
        &mut self,
        actor_guid: i32,
        soak_index: i32,
    ) -> Option<u32> {
        let index = usize::try_from(soak_index)
            .ok()
            .filter(|index| *index < 10)?;
        if actor_guid == 0 {
            return None;
        }
        let base = f32::from_bits(self.actor_base_soak_bits(actor_guid)[index]);
        let modifier = self.actor_effect_type_value(actor_guid, 6, index as u32);
        if !base.is_finite() || !modifier.is_finite() {
            return None;
        }
        let bits = (base + modifier).to_bits();
        let base_soak = self.actor_base_soak_bits(actor_guid);
        self.actor_soak_bits_by_guid
            .entry(actor_guid)
            .or_insert(base_soak)[index] = bits;
        Some(bits)
    }

    pub(crate) fn apply_actor_base_stat_effect_delta(
        &mut self,
        actor_guid: i32,
        stat: i32,
    ) -> Option<u32> {
        let delta = self.actor_effect_type_value(actor_guid, 1, stat as u32);
        self.apply_actor_base_stat_delta(actor_guid, stat, delta)
            .map(|_| self.actor_base_stat_bits(actor_guid, stat))
    }

    pub(crate) fn apply_actor_base_soak_effect_delta(
        &mut self,
        actor_guid: i32,
        soak_index: i32,
    ) -> Option<u32> {
        let delta = self.actor_effect_type_value(actor_guid, 4, soak_index as u32);
        self.apply_actor_base_soak_delta(actor_guid, soak_index, delta)
    }

    pub(crate) fn apply_actor_effect_add_side_effect(
        &mut self,
        actor_guid: i32,
        effect_name: Option<u32>,
    ) {
        let Some(effect_name) = effect_name.and_then(|handle| self.strings_by_handle.get(&handle))
        else {
            return;
        };
        let Some(definition) = find_effect_definition(&self.effect_definitions, effect_name) else {
            return;
        };
        let effect_type = definition.effect_type;
        let subtype = definition.subtype;
        match effect_type {
            1 => {
                let _ = self.apply_actor_base_stat_effect_delta(actor_guid, subtype as i32);
            }
            4 => {
                let _ = self.apply_actor_base_soak_effect_delta(actor_guid, subtype as i32);
            }
            _ => {}
        }
    }

    pub(crate) fn refresh_actor_effect_derived_state(
        &mut self,
        actor_guid: i32,
        effect_name: Option<u32>,
    ) {
        let Some(effect_name) = effect_name.and_then(|handle| self.strings_by_handle.get(&handle))
        else {
            return;
        };
        let Some(definition) = find_effect_definition(&self.effect_definitions, effect_name) else {
            return;
        };
        let effect_type = definition.effect_type;
        let subtype = definition.subtype;
        match effect_type {
            3 => {
                let _ = self.recompute_actor_effective_stat(actor_guid, subtype as i32);
            }
            6 => {
                let _ = self.recompute_actor_effective_soak(actor_guid, subtype as i32);
            }
            _ => {}
        }
    }

    pub(crate) fn seed_effect_definitions(&mut self, definitions: EffectDefinitionTable) {
        self.effect_definitions = definitions;
    }

    pub fn effect_definition(&self, effect_name: &str) -> Option<re_formats::EffectDefinition> {
        find_effect_definition(&self.effect_definitions, effect_name).cloned()
    }

    pub(crate) fn actor_effect_type_value(
        &self,
        actor_guid: i32,
        effect_type: u32,
        subtype: u32,
    ) -> f32 {
        // 1.0 is the neutral value for multiplicative effect families, including
        // BLOODCOST (0x1f).
        let mut result = if matches!(
            effect_type,
            0x11 | 0x12 | 0x1d | 0x1e | 0x1f | 0x24 | 0x25 | 0x26 | 0x27 | 0x28
        ) {
            1.0
        } else {
            0.0
        };
        let Some(effect_guids) = self.actor_effect_guids_by_actor.get(&actor_guid) else {
            return result;
        };
        let mut compose_mode = None;
        let mut average_count = 0u32;
        for effect_guid in effect_guids {
            if self.actor_hidden_effect_guids.contains(effect_guid) {
                continue;
            }
            if self
                .actor_consumed_instant_effect_guids
                .contains(effect_guid)
            {
                continue;
            }
            let Some(effect) = self.actor_effects_by_guid.get(effect_guid) else {
                continue;
            };
            let Some(effect_name_handle) = effect.effect_name else {
                continue;
            };
            let Some(effect_name) = self.strings_by_handle.get(&effect_name_handle) else {
                continue;
            };
            let Some(definition) = find_effect_definition(&self.effect_definitions, effect_name)
            else {
                continue;
            };
            if definition.effect_type != effect_type || definition.subtype != subtype {
                continue;
            }
            // These effect types are skipped entirely.
            if matches!(effect_type, 2 | 5 | 8 | 10) {
                continue;
            }
            let value = self.actor_effect_resolved_value(*effect).unwrap_or(0.0);
            if !value.is_finite() {
                continue;
            }
            let mode = *compose_mode.get_or_insert(definition.compose);
            match mode {
                0 => return 0.0,
                1 => return value,
                2 => result = value,
                3 => result = result.min(value),
                4 => result = result.max(value),
                5 => result += value,
                6 => result *= value,
                7 => {
                    average_count += 1;
                    let count = average_count as f32;
                    result = (count * result + value) / count;
                }
                _ => {}
            }
        }
        result
    }

    pub(crate) fn mark_actor_effect_consumed_if_instant(
        &mut self,
        effect_guid: i32,
        effect_name: Option<u32>,
    ) {
        let Some(effect_name) = effect_name.and_then(|handle| self.strings_by_handle.get(&handle))
        else {
            return;
        };
        let Some(definition) = find_effect_definition(&self.effect_definitions, effect_name) else {
            return;
        };
        if matches!(definition.effect_type, 1 | 4 | 7 | 9) {
            self.actor_consumed_instant_effect_guids.insert(effect_guid);
        }
    }

    pub(crate) fn sync_actor_effect_flags(&mut self, effect_guid: i32, flags: i32) {
        if let Some(effect) = self.actor_effects_by_guid.get_mut(&effect_guid) {
            effect.flags = flags;
        }
        if flags as u32 & 0x0200_0000 != 0 {
            self.actor_hidden_effect_guids.insert(effect_guid);
        } else {
            self.actor_hidden_effect_guids.remove(&effect_guid);
        }
    }

    pub(crate) fn actor_effect_resolved_value(
        &self,
        effect: RuntimeActorEffectHostState,
    ) -> Option<f32> {
        if effect.by_value {
            let value = f32::from_bits(effect.value_bits);
            return value.is_finite().then_some(value);
        }
        let effect_name = self.strings_by_handle.get(&effect.effect_name?)?;
        let definition = find_effect_definition(&self.effect_definitions, effect_name)?;
        Self::effect_definition_level_value(definition, effect.level)
            .filter(|value| value.is_finite())
    }

    pub(crate) fn effect_definition_level_value(
        definition: &EffectDefinition,
        level: i32,
    ) -> Option<f32> {
        match level {
            -1 => Some(f32::from_bits(definition.tick_ms as u32)),
            -2 => Some(f32::from_bits(definition.row as u32)),
            level => definition
                .level_values
                .get(usize::try_from(level).ok()?)
                .copied(),
        }
    }

    pub(crate) fn purge_actor_effects_for_definition(
        &mut self,
        actor_guid: i32,
        effect_name: &str,
        level: i32,
        by_value: bool,
        value_bits: u32,
    ) -> bool {
        let Some(definition) = find_effect_definition(&self.effect_definitions, effect_name) else {
            return false;
        };
        if definition.flags & 0x4 == 0 {
            return false;
        }
        let incoming_value = if by_value {
            f32::from_bits(value_bits)
        } else {
            Self::effect_definition_level_value(definition, level.min(5)).unwrap_or(0.0)
        };
        if !incoming_value.is_finite() {
            return true;
        }
        let effect_type = definition.effect_type;
        let subtype = definition.subtype;
        let matching_effect_guids = self
            .actor_effect_guids_by_actor
            .get(&actor_guid)
            .into_iter()
            .flat_map(|effect_guids| effect_guids.iter().copied())
            .filter(|effect_guid| {
                let Some(effect) = self.actor_effects_by_guid.get(effect_guid).copied() else {
                    return false;
                };
                let Some(existing_name_handle) = effect.effect_name else {
                    return false;
                };
                let Some(existing_name) = self.strings_by_handle.get(&existing_name_handle) else {
                    return false;
                };
                let Some(existing_definition) =
                    find_effect_definition(&self.effect_definitions, existing_name)
                else {
                    return false;
                };
                existing_definition.effect_type == effect_type
                    && existing_definition.subtype == subtype
                    && self
                        .actor_effect_resolved_value(effect)
                        .is_some_and(|value| value <= incoming_value)
            })
            .collect::<Vec<_>>();
        for effect_guid in matching_effect_guids {
            self.queue_remove_actor_effect_by_guid(actor_guid, effect_guid);
        }
        true
    }

    pub fn actor_additive_effect_type_value(
        &self,
        actor_guid: i32,
        effect_type: u32,
        subtype: u32,
    ) -> Option<f32> {
        let effect_guids = self.actor_effect_guids_by_actor.get(&actor_guid)?;
        let found = effect_guids.iter().any(|effect_guid| {
            if self.actor_hidden_effect_guids.contains(effect_guid)
                || self
                    .actor_consumed_instant_effect_guids
                    .contains(effect_guid)
            {
                return false;
            }
            let Some(effect) = self.actor_effects_by_guid.get(effect_guid) else {
                return false;
            };
            let Some(effect_name_handle) = effect.effect_name else {
                return false;
            };
            let Some(effect_name) = self.strings_by_handle.get(&effect_name_handle) else {
                return false;
            };
            find_effect_definition(&self.effect_definitions, effect_name).is_some_and(
                |definition| {
                    definition.effect_type == effect_type
                        && definition.subtype == subtype
                        && definition.compose == 5
                },
            )
        });
        found.then(|| self.actor_effect_type_value(actor_guid, effect_type, subtype))
    }

    pub(crate) fn actor_effect_guid_for_type(
        &self,
        actor_guid: i32,
        effect_type: u32,
        subtype: u32,
    ) -> Option<i32> {
        self.actor_effect_guids_by_actor
            .get(&actor_guid)?
            .iter()
            .copied()
            .find(|effect_guid| {
                if self.actor_hidden_effect_guids.contains(effect_guid) {
                    return false;
                }
                let Some(effect) = self.actor_effects_by_guid.get(effect_guid) else {
                    return false;
                };
                let Some(effect_name_handle) = effect.effect_name else {
                    return false;
                };
                let Some(effect_name) = self.strings_by_handle.get(&effect_name_handle) else {
                    return false;
                };
                find_effect_definition(&self.effect_definitions, effect_name).is_some_and(
                    |definition| {
                        definition.effect_type == effect_type && definition.subtype == subtype
                    },
                )
            })
    }

    pub(crate) fn effect_type_for_name_handle(
        &self,
        effect_name: Option<u32>,
    ) -> Option<(u32, u32)> {
        let effect_name = self.strings_by_handle.get(&effect_name?)?;
        let definition = find_effect_definition(&self.effect_definitions, effect_name)?;
        Some((definition.effect_type, definition.subtype))
    }

    pub(crate) fn effect_type_for_name(&self, effect_name: &str) -> Option<(u32, u32)> {
        let definition = find_effect_definition(&self.effect_definitions, effect_name)?;
        Some((definition.effect_type, definition.subtype))
    }

    pub(crate) fn effect_application_metadata(
        &self,
        effect_name: &str,
        level: i32,
        by_value: bool,
        value_bits: u32,
        duration_ms: i32,
    ) -> Option<(u32, u32, u32, i32, i32)> {
        let definition = find_effect_definition(&self.effect_definitions, effect_name)?;
        let resolved_value = if by_value {
            f32::from_bits(value_bits)
        } else {
            Self::effect_definition_level_value(definition, level.min(5))?
        };
        resolved_value.is_finite().then_some((
            definition.effect_type,
            definition.subtype,
            resolved_value.to_bits(),
            duration_ms,
            definition.tick_ms,
        ))
    }

    pub(crate) fn add_actor_effect_by_level(
        &mut self,
        actor_guid: i32,
        effect_name: &str,
        level: i32,
        duration_ms: i32,
    ) -> Option<i32> {
        if actor_guid == 0 || effect_name.trim().is_empty() {
            return None;
        }
        let level = level.min(5);
        if self.purge_actor_effects_for_definition(
            actor_guid,
            effect_name,
            level,
            false,
            0.0f32.to_bits(),
        ) {
            return None;
        }
        let effect_name = Some(self.intern_host_string(effect_name.trim()));
        let effect_guid = self.allocate_actor_effect_guid(actor_guid);
        if effect_guid == 0 {
            return None;
        }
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
                creator_guid: 0,
                flags: 0,
                weapon_guid: 0,
                weapon_value_bits: 0.0f32.to_bits(),
            });
        Some(effect_guid)
    }

    /// Gives an actor the effects its kind always has.
    pub(crate) fn give_standing_effects(&mut self, actor_guid: i32) {
        for name in standing_effects(self.actor_archetype(actor_guid)) {
            self.add_actor_effect_by_level(actor_guid, name, 0, 0);
        }
    }

    /// The effects on an actor, in the order they were given.
    pub(crate) fn actor_effect_guids(&self, actor_guid: i32) -> Vec<i32> {
        self.actor_effect_guids_by_actor
            .get(&actor_guid)
            .cloned()
            .unwrap_or_default()
    }

    /// Ends every effect on an actor but those the items it wears give, as death and revival
    /// do.
    pub(crate) fn end_passing_effects(&mut self, actor_guid: i32) -> bool {
        let passing: Vec<i32> = self
            .actor_effect_guids(actor_guid)
            .into_iter()
            .filter(|guid| {
                self.actor_effects_by_guid
                    .get(guid)
                    .is_some_and(|effect| effect.flags & EFFECT_FROM_WORN_ITEM == 0)
            })
            .collect();
        for &effect_guid in &passing {
            self.queue_remove_actor_effect_by_guid(actor_guid, effect_guid);
        }
        !passing.is_empty()
    }

    pub(crate) fn add_actor_effect_by_value(
        &mut self,
        actor_guid: i32,
        effect_name: &str,
        value_bits: u32,
        duration_ms: i32,
    ) -> Option<i32> {
        if actor_guid == 0 || effect_name.trim().is_empty() {
            return None;
        }
        if self.purge_actor_effects_for_definition(actor_guid, effect_name, -1, true, value_bits) {
            return None;
        }
        let effect_name = Some(self.intern_host_string(effect_name.trim()));
        let effect_guid = self.allocate_actor_effect_guid(actor_guid);
        if effect_guid == 0 {
            return None;
        }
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
                creator_guid: 0,
                flags: 0,
                int_param: 0,
                float_param_bits: 0.0f32.to_bits(),
            });
        Some(effect_guid)
    }

    pub(crate) fn remove_actor_effect_by_name(
        &mut self,
        actor_guid: i32,
        effect_name: &str,
    ) -> bool {
        if actor_guid == 0 || effect_name.trim().is_empty() {
            return false;
        }
        let effect_name = Some(self.intern_host_string(effect_name.trim()));
        let effect_guid = self.find_actor_effect_by_name(actor_guid, effect_name);
        let removed = effect_guid != 0 && self.forget_actor_effect_by_guid(actor_guid, effect_guid);
        if removed {
            self.refresh_actor_effect_derived_state(actor_guid, effect_name);
            self.world_commands
                .push(RuntimeWorldCommand::ActorRemoveEffect {
                    actor_guid,
                    effect_guid,
                    effect_name,
                });
        }
        removed
    }

    pub(crate) fn remove_actor_effect_if_present_by_name(
        &mut self,
        actor_guid: i32,
        effect_name: &str,
    ) -> bool {
        if actor_guid == 0 || effect_name.trim().is_empty() {
            return false;
        }
        let effect_name = Some(self.intern_host_string(effect_name.trim()));
        let effect_guid = self.find_actor_effect_by_name(actor_guid, effect_name);
        effect_guid != 0 && self.queue_remove_actor_effect_by_guid(actor_guid, effect_guid)
    }

    pub(crate) fn queue_remove_actor_effect_by_guid(
        &mut self,
        actor_guid: i32,
        effect_guid: i32,
    ) -> bool {
        if actor_guid == 0 || effect_guid == 0 {
            return false;
        }
        let removed_effect_name = self
            .actor_effects_by_guid
            .get(&effect_guid)
            .filter(|effect| effect.actor_guid == actor_guid)
            .and_then(|effect| effect.effect_name);
        let removed = self.forget_actor_effect_by_guid(actor_guid, effect_guid);
        if removed {
            self.refresh_actor_effect_derived_state(actor_guid, removed_effect_name);
            self.world_commands
                .push(RuntimeWorldCommand::ActorRemoveEffect {
                    actor_guid,
                    effect_guid,
                    effect_name: None,
                });
        }
        removed
    }

    #[cfg(test)]
    pub(crate) fn seed_actor_effect(
        &mut self,
        actor_guid: i32,
        effect_guid: i32,
        effect_name: Option<u32>,
        level: i32,
        value_bits: u32,
        int_param: i32,
        float_param_bits: u32,
    ) {
        self.seed_actor_effect_with_flags(
            actor_guid,
            effect_guid,
            effect_name,
            level,
            value_bits,
            int_param,
            float_param_bits,
            0,
        );
    }

    #[cfg(test)]
    pub(crate) fn seed_actor_effect_with_flags(
        &mut self,
        actor_guid: i32,
        effect_guid: i32,
        effect_name: Option<u32>,
        level: i32,
        value_bits: u32,
        int_param: i32,
        float_param_bits: u32,
        flags: i32,
    ) {
        self.seed_actor_effect_with_flags_and_mode(
            actor_guid,
            effect_guid,
            effect_name,
            level,
            value_bits,
            int_param,
            float_param_bits,
            flags,
            level == -1,
        );
    }

    pub(crate) fn seed_actor_effect_with_flags_and_mode(
        &mut self,
        actor_guid: i32,
        effect_guid: i32,
        effect_name: Option<u32>,
        level: i32,
        value_bits: u32,
        int_param: i32,
        float_param_bits: u32,
        flags: i32,
        by_value: bool,
    ) {
        let is_new = self.remember_actor_effect(
            actor_guid,
            effect_guid,
            effect_name,
            level,
            by_value,
            value_bits,
            int_param,
            float_param_bits,
        );
        self.sync_actor_effect_flags(effect_guid, flags);
        if is_new {
            self.apply_actor_effect_add_side_effect(actor_guid, effect_name);
            self.mark_actor_effect_consumed_if_instant(effect_guid, effect_name);
            self.refresh_actor_effect_derived_state(actor_guid, effect_name);
        }
    }

    pub(crate) fn seed_actor_effect_removed(
        &mut self,
        actor_guid: i32,
        effect_guid: i32,
        effect_name: Option<u32>,
    ) {
        let removed_effect_name = if effect_guid != 0 {
            self.actor_effects_by_guid
                .get(&effect_guid)
                .filter(|effect| effect.actor_guid == actor_guid)
                .and_then(|effect| effect.effect_name)
        } else {
            effect_name
        };
        if effect_guid != 0 {
            self.forget_actor_effect_by_guid(actor_guid, effect_guid);
        } else {
            self.forget_actor_effect_by_name(actor_guid, effect_name);
        }
        self.refresh_actor_effect_derived_state(actor_guid, removed_effect_name);
    }

    pub(crate) fn effective_party_players(&self) -> Vec<i32> {
        if self.party_roster_explicit {
            self.party_player_guids.clone()
        } else if self.current_player_guid != 0 {
            vec![self.current_player_guid]
        } else {
            Vec::new()
        }
    }

    pub(crate) fn thing_set_alpha(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(alpha_bits) = float_bits_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(ramp_time_bits) = float_bits_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetAlpha {
                thing_guid,
                alpha_bits,
                ramp_time_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn thing_set_scale_scalar(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(scale_bits) = float_bits_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(ramp_time_bits) = float_bits_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetScale {
                thing_guid,
                scale_bits: Some(scale_bits),
                scale_array: None,
                scale_vector_bits: None,
                ramp_time_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn thing_set_scale_vector(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let scale_array = match args[1] {
            CodexHostValue::FloatArray3(_) => None,
            _ => {
                let Some(handle) = nullable_handle_arg(args, 1) else {
                    return CodexNativeOutcome::Fault;
                };
                handle
            }
        };
        let Some(scale_vector_bits) = float_array3_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(ramp_time_bits) = float_bits_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetScale {
                thing_guid,
                scale_bits: None,
                scale_array,
                scale_vector_bits,
                ramp_time_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn thing_set_shell(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 7 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(material_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(flags) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(start_alpha_bits) = float_bits_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(end_alpha_bits) = float_bits_arg(args, 4) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(ramp_time_bits) = float_bits_arg(args, 5) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(scale_bits) = float_bits_arg(args, 6) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetShell {
                thing_guid,
                material_name,
                flags,
                start_alpha_bits,
                end_alpha_bits,
                ramp_time_bits,
                scale_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn thing_end_shell(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        self.world_commands
            .push(RuntimeWorldCommand::ThingEndShell { thing_guid });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn allocate_actor_effect_guid(&mut self, actor_guid: i32) -> i32 {
        if actor_guid == 0 {
            return 0;
        }
        i32::try_from(self.effect_guids.take()).unwrap_or(i32::MAX)
    }

    pub(crate) fn remember_actor_effect(
        &mut self,
        actor_guid: i32,
        effect_guid: i32,
        effect_name: Option<u32>,
        level: i32,
        by_value: bool,
        value_bits: u32,
        int_param: i32,
        float_param_bits: u32,
    ) -> bool {
        if actor_guid == 0 || effect_guid == 0 {
            return false;
        }
        let is_new = !self.actor_effects_by_guid.contains_key(&effect_guid);
        self.actor_effects_by_guid.insert(
            effect_guid,
            RuntimeActorEffectHostState {
                actor_guid,
                effect_name,
                level,
                by_value,
                value_bits,
                int_param,
                float_param_bits,
                flags: 0,
            },
        );
        let actor_effects = self
            .actor_effect_guids_by_actor
            .entry(actor_guid)
            .or_default();
        if !actor_effects.contains(&effect_guid) {
            actor_effects.push(effect_guid);
        }
        if let Ok(guid) = u32::try_from(effect_guid)
            && self.effect_guids.next() <= guid
        {
            self.effect_guids.set(guid.saturating_add(1));
        }
        is_new
    }

    pub(crate) fn forget_actor_effect_by_guid(
        &mut self,
        actor_guid: i32,
        effect_guid: i32,
    ) -> bool {
        if actor_guid == 0 || effect_guid == 0 {
            return false;
        }
        let Some(effect) = self.actor_effects_by_guid.get(&effect_guid).copied() else {
            return false;
        };
        if effect.actor_guid != actor_guid {
            return false;
        }
        self.actor_effects_by_guid.remove(&effect_guid);
        self.actor_consumed_instant_effect_guids
            .remove(&effect_guid);
        self.actor_hidden_effect_guids.remove(&effect_guid);
        if let Some(actor_effects) = self.actor_effect_guids_by_actor.get_mut(&actor_guid) {
            actor_effects.retain(|&candidate| candidate != effect_guid);
            if actor_effects.is_empty() {
                self.actor_effect_guids_by_actor.remove(&actor_guid);
            }
        }
        true
    }

    pub(crate) fn forget_actor_effect_by_name(
        &mut self,
        actor_guid: i32,
        effect_name: Option<u32>,
    ) -> bool {
        if actor_guid == 0 {
            return false;
        }
        let effect_guid = self.find_actor_effect_by_name(actor_guid, effect_name);
        effect_guid != 0 && self.forget_actor_effect_by_guid(actor_guid, effect_guid)
    }

    pub(crate) fn find_actor_effect_by_guid(&self, actor_guid: i32, effect_guid: i32) -> i32 {
        if actor_guid == 0 || effect_guid == 0 {
            return 0;
        }
        if self.actor_hidden_effect_guids.contains(&effect_guid) {
            return 0;
        }
        self.actor_effects_by_guid
            .get(&effect_guid)
            .filter(|effect| effect.actor_guid == actor_guid)
            .map_or(0, |_| effect_guid)
    }

    pub(crate) fn find_actor_effect_by_name(
        &self,
        actor_guid: i32,
        effect_name: Option<u32>,
    ) -> i32 {
        if actor_guid == 0 {
            return 0;
        }
        let Some(effect_name) = effect_name.and_then(|handle| self.strings_by_handle.get(&handle))
        else {
            return 0;
        };
        self.actor_effect_guids_by_actor
            .get(&actor_guid)
            .and_then(|actor_effects| {
                actor_effects.iter().copied().find(|effect_guid| {
                    if self.actor_hidden_effect_guids.contains(effect_guid) {
                        return false;
                    }
                    let Some(candidate_name) = self
                        .actor_effects_by_guid
                        .get(effect_guid)
                        .and_then(|effect| effect.effect_name)
                        .and_then(|handle| self.strings_by_handle.get(&handle))
                    else {
                        return false;
                    };
                    candidate_name.eq_ignore_ascii_case(effect_name)
                })
            })
            .unwrap_or(0)
    }

    pub(crate) fn actor_find_effect_by_guid(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(effect_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.find_actor_effect_by_guid(actor_guid, effect_guid),
        ))
    }

    pub(crate) fn actor_find_effect_by_name(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(effect_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.find_actor_effect_by_name(actor_guid, effect_name),
        ))
    }

    pub(crate) fn actor_find_effect_by_type(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(effect_type) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(subtype) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let effect_guid = match (u32::try_from(effect_type), u32::try_from(subtype)) {
            (Ok(effect_type), Ok(subtype)) => self
                .actor_effect_guid_for_type(actor_guid, effect_type, subtype)
                .unwrap_or(0),
            _ => 0,
        };
        CodexNativeOutcome::Returned(CodexHostValue::Int(effect_guid))
    }

    pub(crate) fn actor_effect_by_guid_arg(
        &self,
        args: &[CodexHostValue],
    ) -> Option<RuntimeActorEffectHostState> {
        if args.len() != 2 {
            return None;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let effect_guid = int_arg(args, 1)?;
        let effect_guid = self.find_actor_effect_by_guid(actor_guid, effect_guid);
        self.actor_effects_by_guid.get(&effect_guid).copied()
    }

    pub(crate) fn actor_effect_by_name_arg(
        &self,
        args: &[CodexHostValue],
    ) -> Option<RuntimeActorEffectHostState> {
        if args.len() != 2 {
            return None;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let effect_name = nullable_handle_arg(args, 1)?;
        let effect_guid = self.find_actor_effect_by_name(actor_guid, effect_name);
        self.actor_effects_by_guid.get(&effect_guid).copied()
    }

    pub(crate) fn actor_get_effect_level_by_guid(
        &self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        match self.actor_effect_by_guid_arg(args) {
            Some(effect) => CodexNativeOutcome::Returned(CodexHostValue::Int(effect.level)),
            None if args.len() == 2 => CodexNativeOutcome::Returned(CodexHostValue::Int(-2)),
            None => CodexNativeOutcome::Fault,
        }
    }

    pub(crate) fn actor_get_effect_level_by_name(
        &self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        match self.actor_effect_by_name_arg(args) {
            Some(effect) => CodexNativeOutcome::Returned(CodexHostValue::Int(effect.level)),
            None if args.len() == 2 => CodexNativeOutcome::Returned(CodexHostValue::Int(-2)),
            None => CodexNativeOutcome::Fault,
        }
    }

    pub(crate) fn actor_get_effect_value_by_guid(
        &self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        match self.actor_effect_by_guid_arg(args) {
            Some(effect) => CodexNativeOutcome::Returned(CodexHostValue::FloatBits(
                self.actor_effect_resolved_value(effect)
                    .unwrap_or(0.0)
                    .to_bits(),
            )),
            None if args.len() == 2 => {
                CodexNativeOutcome::Returned(CodexHostValue::FloatBits(0.0f32.to_bits()))
            }
            None => CodexNativeOutcome::Fault,
        }
    }

    pub(crate) fn actor_get_effect_value_by_name(
        &self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        match self.actor_effect_by_name_arg(args) {
            Some(effect) => CodexNativeOutcome::Returned(CodexHostValue::FloatBits(
                self.actor_effect_resolved_value(effect)
                    .unwrap_or(0.0)
                    .to_bits(),
            )),
            None if args.len() == 2 => {
                CodexNativeOutcome::Returned(CodexHostValue::FloatBits(0.0f32.to_bits()))
            }
            None => CodexNativeOutcome::Fault,
        }
    }

    pub(crate) fn actor_get_effect_int_param_by_guid(
        &self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        match self.actor_effect_by_guid_arg(args) {
            Some(effect) => CodexNativeOutcome::Returned(CodexHostValue::Int(effect.int_param)),
            None if args.len() == 2 => CodexNativeOutcome::Returned(CodexHostValue::Int(0)),
            None => CodexNativeOutcome::Fault,
        }
    }

    pub(crate) fn actor_get_effect_int_param_by_name(
        &self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        match self.actor_effect_by_name_arg(args) {
            Some(effect) => CodexNativeOutcome::Returned(CodexHostValue::Int(effect.int_param)),
            None if args.len() == 2 => CodexNativeOutcome::Returned(CodexHostValue::Int(0)),
            None => CodexNativeOutcome::Fault,
        }
    }

    pub(crate) fn actor_get_effect_float_param_by_guid(
        &self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        match self.actor_effect_by_guid_arg(args) {
            Some(effect) => {
                CodexNativeOutcome::Returned(CodexHostValue::FloatBits(effect.float_param_bits))
            }
            None if args.len() == 2 => {
                CodexNativeOutcome::Returned(CodexHostValue::FloatBits(0.0f32.to_bits()))
            }
            None => CodexNativeOutcome::Fault,
        }
    }

    pub(crate) fn actor_get_effect_float_param_by_name(
        &self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        match self.actor_effect_by_name_arg(args) {
            Some(effect) => {
                CodexNativeOutcome::Returned(CodexHostValue::FloatBits(effect.float_param_bits))
            }
            None if args.len() == 2 => {
                CodexNativeOutcome::Returned(CodexHostValue::FloatBits(0.0f32.to_bits()))
            }
            None => CodexNativeOutcome::Fault,
        }
    }

    pub(crate) fn actor_add_effect_by_level(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 8 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(effect_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(duration) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(level) = int_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let level = level.min(5);
        let Some(creator_guid) = int_arg(args, 4) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(flags) = int_arg(args, 5) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(weapon_guid) = int_arg(args, 6) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(weapon_value_bits) = float_bits_arg(args, 7) else {
            return CodexNativeOutcome::Fault;
        };
        let effect_name_string = effect_name
            .and_then(|handle| self.strings_by_handle.get(&handle))
            .cloned();
        if effect_name_string.as_deref().is_some_and(|name| {
            self.purge_actor_effects_for_definition(
                actor_guid,
                name,
                level,
                false,
                0.0f32.to_bits(),
            )
        }) {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(0));
        }
        let effect_guid = self.allocate_actor_effect_guid(actor_guid);
        self.remember_actor_effect(
            actor_guid,
            effect_guid,
            effect_name,
            level,
            false,
            0.0f32.to_bits(),
            weapon_guid,
            weapon_value_bits,
        );
        self.sync_actor_effect_flags(effect_guid, flags);
        self.apply_actor_effect_add_side_effect(actor_guid, effect_name);
        self.mark_actor_effect_consumed_if_instant(effect_guid, effect_name);
        self.refresh_actor_effect_derived_state(actor_guid, effect_name);
        self.world_commands
            .push(RuntimeWorldCommand::ActorAddEffect {
                actor_guid,
                effect_guid,
                effect_name,
                duration,
                level,
                creator_guid,
                flags,
                weapon_guid,
                weapon_value_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(effect_guid))
    }

    pub(crate) fn actor_add_effect_by_value(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 8 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(effect_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(duration) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(value_bits) = float_bits_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(creator_guid) = int_arg(args, 4) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(flags) = int_arg(args, 5) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(int_param) = int_arg(args, 6) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(float_param_bits) = float_bits_arg(args, 7) else {
            return CodexNativeOutcome::Fault;
        };
        let effect_name_string = effect_name
            .and_then(|handle| self.strings_by_handle.get(&handle))
            .cloned();
        if effect_name_string.as_deref().is_some_and(|name| {
            self.purge_actor_effects_for_definition(actor_guid, name, -1, true, value_bits)
        }) {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(0));
        }
        let effect_guid = self.allocate_actor_effect_guid(actor_guid);
        self.remember_actor_effect(
            actor_guid,
            effect_guid,
            effect_name,
            -1,
            true,
            value_bits,
            int_param,
            float_param_bits,
        );
        self.sync_actor_effect_flags(effect_guid, flags);
        self.apply_actor_effect_add_side_effect(actor_guid, effect_name);
        self.mark_actor_effect_consumed_if_instant(effect_guid, effect_name);
        self.refresh_actor_effect_derived_state(actor_guid, effect_name);
        self.world_commands
            .push(RuntimeWorldCommand::ActorAddEffectValue {
                actor_guid,
                effect_guid,
                effect_name,
                duration,
                value_bits,
                creator_guid,
                flags,
                int_param,
                float_param_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(effect_guid))
    }

    pub(crate) fn actor_remove_effect_by_name(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(effect_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let effect_guid = self.find_actor_effect_by_name(actor_guid, effect_name);
        let removed = effect_guid != 0 && self.forget_actor_effect_by_guid(actor_guid, effect_guid);
        if removed {
            self.refresh_actor_effect_derived_state(actor_guid, effect_name);
            self.world_commands
                .push(RuntimeWorldCommand::ActorRemoveEffect {
                    actor_guid,
                    effect_guid,
                    effect_name,
                });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(actor_guid != 0 && removed))
    }

    pub(crate) fn actor_remove_effect_by_guid(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(effect_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if self.find_actor_effect_by_guid(actor_guid, effect_guid) == 0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        let removed_effect_name = self
            .actor_effects_by_guid
            .get(&effect_guid)
            .filter(|effect| effect.actor_guid == actor_guid)
            .and_then(|effect| effect.effect_name);
        let removed = self.forget_actor_effect_by_guid(actor_guid, effect_guid);
        if removed {
            self.refresh_actor_effect_derived_state(actor_guid, removed_effect_name);
            self.world_commands
                .push(RuntimeWorldCommand::ActorRemoveEffect {
                    actor_guid,
                    effect_guid,
                    effect_name: None,
                });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(actor_guid != 0 && removed))
    }

    pub(crate) fn queue_actor_expand_effect(
        &mut self,
        actor_guid: i32,
        effect_guid: i32,
        duration: i32,
        append_duration: bool,
    ) -> bool {
        if self.find_actor_effect_by_guid(actor_guid, effect_guid) == 0 {
            return false;
        }
        self.world_commands
            .push(RuntimeWorldCommand::ActorExpandEffect {
                actor_guid,
                effect_guid,
                duration,
                append_duration,
            });
        true
    }

    pub(crate) fn actor_expand_effect_by_guid(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 4 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(effect_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(duration) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(append_duration) = bool_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(self.queue_actor_expand_effect(
            actor_guid,
            effect_guid,
            duration,
            append_duration,
        )))
    }

    pub(crate) fn actor_expand_effect_by_name(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 4 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(effect_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(duration) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(append_duration) = bool_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let effect_guid = self.find_actor_effect_by_name(actor_guid, effect_name);
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(self.queue_actor_expand_effect(
            actor_guid,
            effect_guid,
            duration,
            append_duration,
        )))
    }

    pub(crate) fn actor_compute_effects_value(
        &self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(effect_type) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(subtype) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let value = match (u32::try_from(effect_type), u32::try_from(subtype)) {
            (Ok(effect_type), Ok(subtype)) => {
                self.actor_effect_type_value(actor_guid, effect_type, subtype)
            }
            _ => 0.0,
        };
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(value.to_bits()))
    }

    pub(crate) fn camera_clear_all_effects(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(client_guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::CameraClearAllEffects { client_guid });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn set_weather_effect(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        // A longer name would not fit.
        let name = optional_handle_arg(args, 0).and_then(|handle| self.string_value(handle));
        let name = name.unwrap_or_default().chars().take(31).collect();
        self.chronicle.change(|state| state.weather = name);
        self.world_commands
            .push(RuntimeWorldCommand::WeatherChanged);
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }
}
