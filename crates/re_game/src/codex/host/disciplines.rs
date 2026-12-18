//! Discipline host methods.

use super::*;

impl RuntimeCodexHost {
    pub(crate) fn set_cast_id(&mut self, cast_id: impl AsRef<str>, thing_guid: i32) {
        let key = normalize_cast_id(cast_id.as_ref());
        if !key.is_empty() && thing_guid != 0 {
            self.cast_ids_by_name.entry(key).or_insert(thing_guid);
        }
    }

    pub(crate) fn seed_discipline_definitions(&mut self, definitions: DisciplineDefinitionTable) {
        self.discipline_definitions = definitions;
    }

    pub(crate) fn discipline_definition(
        &self,
        discipline_name: &str,
    ) -> Option<&DisciplineDefinition> {
        find_discipline_definition(&self.discipline_definitions, discipline_name)
    }

    pub(crate) fn discipline_definitions(&self) -> &[DisciplineDefinition] {
        &self.discipline_definitions.definitions
    }

    pub(crate) fn actor_discipline_levels_named(&self, actor_guid: i32) -> Vec<(String, i32)> {
        self.actor_discipline_levels_by_guid
            .iter()
            .filter_map(|(&(guid, name_handle), &level)| {
                if guid != actor_guid {
                    return None;
                }
                let name = self.strings_by_handle.get(&name_handle?)?;
                Some((name.clone(), level))
            })
            .collect()
    }

    /// The disciplines the actor has or may learn next, with the quick slots they are in.
    pub(crate) fn actor_discipline_states(
        &self,
        actor_guid: i32,
    ) -> Vec<re_save::traits::DisciplineState> {
        self.actor_discipline_levels_with_handles(actor_guid)
            .into_iter()
            .map(|(handle, name, level)| re_save::traits::DisciplineState {
                name,
                level,
                slot: self
                    .actor_discipline_slots_by_guid
                    .get(&(actor_guid, Some(handle)))
                    .copied()
                    .unwrap_or(-1),
            })
            .collect()
    }

    /// Takes up again the disciplines an actor was saved with, in place of those it has.
    pub(crate) fn restore_actor_disciplines(
        &mut self,
        actor_guid: i32,
        disciplines: &[re_save::traits::DisciplineState],
        selected: Option<&str>,
    ) {
        self.actor_discipline_levels_by_guid
            .retain(|&(guid, _), _| guid != actor_guid);
        self.actor_discipline_slots_by_guid
            .retain(|&(guid, _), _| guid != actor_guid);
        for state in disciplines {
            self.seed_actor_discipline_name(actor_guid, &state.name, state.level, Some(state.slot));
        }
        self.actor_selected_discipline_by_guid
            .insert(actor_guid, None);
        if let Some(selected) = selected {
            self.select_actor_discipline_name(actor_guid, selected);
        }
    }

    pub(crate) fn actor_discipline_levels_with_handles(
        &self,
        actor_guid: i32,
    ) -> Vec<(u32, String, i32)> {
        self.actor_discipline_levels_by_guid
            .iter()
            .filter_map(|(&(guid, name_handle), &level)| {
                if guid != actor_guid {
                    return None;
                }
                let handle = name_handle?;
                let name = self.strings_by_handle.get(&handle)?;
                Some((handle, name.clone(), level))
            })
            .collect()
    }

    pub(crate) fn actor_discipline_status_slots(
        &self,
        actor_guid: i32,
    ) -> Vec<(i32, String, i32, String)> {
        let mut slots = self
            .actor_discipline_slots_by_guid
            .iter()
            .filter_map(|(&(guid, name_handle), &slot)| {
                if guid != actor_guid || !(0..6).contains(&slot) {
                    return None;
                }
                let handle = name_handle?;
                let level = self
                    .actor_discipline_levels_by_guid
                    .get(&(actor_guid, Some(handle)))
                    .copied()?;
                if level < 0 {
                    return None;
                }
                let name = self.strings_by_handle.get(&handle)?.clone();
                let icon = self.discipline_definition(&name)?.icon.clone();
                Some((slot, name, level, icon))
            })
            .collect::<Vec<_>>();
        slots.sort_by_key(|(slot, _, _, _)| *slot);
        slots
    }

    pub(crate) fn selected_actor_discipline_status(
        &self,
        actor_guid: i32,
    ) -> Option<(String, i32, String)> {
        let handle = self.selected_actor_discipline_name(actor_guid)?;
        let level = self
            .actor_discipline_levels_by_guid
            .get(&(actor_guid, Some(handle)))
            .copied()
            .filter(|level| *level >= 0)?;
        let name = self.strings_by_handle.get(&handle)?.clone();
        let icon = self.discipline_definition(&name)?.icon.clone();
        Some((name, level, icon))
    }

    pub fn assign_actor_discipline_hot_slot(
        &mut self,
        actor_guid: i32,
        discipline_name: &str,
        slot: i32,
    ) -> bool {
        if actor_guid == 0 || discipline_name.is_empty() || !(0..6).contains(&slot) {
            return false;
        }
        let Some(handle) =
            self.actor_discipline_levels_by_guid
                .keys()
                .find_map(|&(guid, handle)| {
                    if guid != actor_guid {
                        return None;
                    }
                    let handle = handle?;
                    self.strings_by_handle
                        .get(&handle)
                        .is_some_and(|name| name.eq_ignore_ascii_case(discipline_name))
                        .then_some(handle)
                })
        else {
            return false;
        };

        if let Some(old_handle) = self.actor_discipline_slots_by_guid.iter().find_map(
            |(&(guid, candidate), &candidate_slot)| {
                (guid == actor_guid && candidate_slot == slot)
                    .then_some(candidate)
                    .flatten()
            },
        ) {
            self.actor_discipline_slots_by_guid
                .insert((actor_guid, Some(old_handle)), -1);
        }
        self.actor_discipline_slots_by_guid
            .insert((actor_guid, Some(handle)), slot);
        true
    }

    pub(crate) fn select_actor_discipline_name(
        &mut self,
        actor_guid: i32,
        discipline_name: &str,
    ) -> bool {
        if actor_guid == 0 || discipline_name.is_empty() {
            return false;
        }
        let selected = self.actor_discipline_levels_by_guid.iter().find_map(
            |(&(guid, name_handle), &level)| {
                if guid != actor_guid || level == -1 {
                    return None;
                }
                let name_handle = name_handle?;
                self.strings_by_handle
                    .get(&name_handle)
                    .is_some_and(|name| name.eq_ignore_ascii_case(discipline_name))
                    .then_some(name_handle)
            },
        );
        let Some(selected) = selected else {
            return false;
        };
        self.actor_selected_discipline_by_guid
            .insert(actor_guid, Some(selected));
        true
    }

    pub(crate) fn actor_action_cast_selected_target(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
    ) -> bool {
        let Some(discipline_name) = self.selected_actor_discipline_name(actor_guid) else {
            return false;
        };
        let Ok(actor_handle) = u32::try_from(actor_guid) else {
            return false;
        };
        matches!(
            self.actor_action_cast(&[
                CodexHostValue::Object(actor_handle),
                CodexHostValue::Int(target_guid),
                CodexHostValue::Object(discipline_name),
            ]),
            CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
        )
    }

    pub(crate) fn selected_actor_discipline_targeting(
        &self,
        actor_guid: i32,
    ) -> Option<(u32, f32)> {
        let discipline_name = self.selected_actor_discipline_name(actor_guid)?;
        let (_, definition) =
            self.actor_discipline_definition(actor_guid, Some(discipline_name))?;
        Some((definition.flags, definition.max_distance))
    }

    pub(crate) fn actor_action_cast_selected_position(
        &mut self,
        actor_guid: i32,
        position_bits: [u32; 3],
    ) -> bool {
        let Some(discipline_name) = self.selected_actor_discipline_name(actor_guid) else {
            return false;
        };
        let Some((level, definition)) =
            self.actor_discipline_definition(actor_guid, Some(discipline_name))
        else {
            return false;
        };
        if definition.flags & 0x02 == 0 {
            return false;
        }
        let Some(level_index) = usize::try_from(level).ok().filter(|index| *index < 5) else {
            return false;
        };
        let (resource_stat, resource_cost_bits, resource_sufficient) =
            self.actor_discipline_resource_metadata(actor_guid, level_index, definition);
        self.world_commands
            .push(RuntimeWorldCommand::ActorActionCastPos {
                actor_guid,
                position_array: None,
                position_bits: Some(position_bits),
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

    pub fn select_actor_discipline_slot(&mut self, actor_guid: i32, slot: i32) -> bool {
        if actor_guid == 0 || !(0..6).contains(&slot) {
            return false;
        }
        let selected = self
            .actor_discipline_slots_by_guid
            .iter()
            .find_map(|(&(guid, discipline_name), &candidate_slot)| {
                (guid == actor_guid && candidate_slot == slot).then_some(discipline_name)
            })
            .flatten();
        let Some(selected) = selected else {
            return false;
        };
        self.actor_selected_discipline_by_guid
            .insert(actor_guid, Some(selected));
        true
    }

    pub(crate) fn selected_actor_discipline_name(&self, actor_guid: i32) -> Option<u32> {
        if let Some(selected) = self.actor_selected_discipline_by_guid.get(&actor_guid) {
            return *selected;
        }
        self.actor_discipline_slots_by_guid
            .iter()
            .find_map(|(&(guid, discipline_name), &slot)| {
                if guid != actor_guid || slot != 0 {
                    return None;
                }
                let discipline_name = discipline_name?;
                let level = self
                    .actor_discipline_levels_by_guid
                    .get(&(actor_guid, Some(discipline_name)))
                    .copied()
                    .unwrap_or(-1);
                (level != -1).then_some(discipline_name)
            })
    }

    pub(crate) fn actor_discipline_definition(
        &self,
        actor_guid: i32,
        discipline_name: Option<u32>,
    ) -> Option<(i32, &DisciplineDefinition)> {
        let discipline_name_handle = discipline_name?;
        let discipline_name = self.strings_by_handle.get(&discipline_name_handle)?;
        let definition = self.discipline_definition(discipline_name)?;
        let level = self
            .actor_discipline_levels_by_guid
            .get(&(actor_guid, Some(discipline_name_handle)))
            .copied()
            .unwrap_or(-1);
        (level >= 0).then_some((level, definition))
    }

    pub(crate) fn actor_discipline_resource_metadata(
        &self,
        actor_guid: i32,
        level_index: usize,
        definition: &DisciplineDefinition,
    ) -> (i32, u32, Option<bool>) {
        const RPG_STAT_BLOOD: i32 = 6;
        const RPG_STAT_MANA: i32 = 0x11;
        const EFFECT_TYPE_BLOODCOST: u32 = 0x1f;
        // Actor archetype: 0=Vampire, 1=Ghoul, 2=Human. Humans spend mana;
        // Vampire/Ghoul actors spend blood. Actor construction defaults this to
        // Vampire when no 0x8a modifier is present.
        let resource_stat = if self.actor_archetype(actor_guid).unwrap_or(0) == 2 {
            RPG_STAT_MANA
        } else {
            RPG_STAT_BLOOD
        };
        let base_cost = definition
            .blood_costs
            .get(level_index)
            .copied()
            .unwrap_or(0) as f32;
        let multiplier = self.actor_effect_type_value(actor_guid, EFFECT_TYPE_BLOODCOST, 0);
        let resource_cost = if self.free_casting && actor_guid == self.current_player_guid() {
            0.0
        } else {
            base_cost * multiplier
        };
        let sufficient = if resource_cost <= 0.0 {
            Some(true)
        } else {
            let current = f32::from_bits(self.actor_stat_bits(actor_guid, resource_stat));
            Some(current.is_finite() && current >= resource_cost)
        };
        (resource_stat, resource_cost.to_bits(), sufficient)
    }

    pub(crate) fn actor_discipline_stat_requirements_satisfied_for_name(
        &self,
        actor_guid: i32,
        discipline_name: Option<u32>,
    ) -> Option<bool> {
        let (_, definition) = self.actor_discipline_definition(actor_guid, discipline_name)?;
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

    pub fn actor_discipline_resource_metadata_for_name(
        &self,
        actor_guid: i32,
        discipline_name: Option<u32>,
    ) -> Option<(i32, i32, u32, Option<bool>)> {
        let (level, definition) = self.actor_discipline_definition(actor_guid, discipline_name)?;
        let level_index = usize::try_from(level).ok().filter(|index| *index < 5)?;
        let (resource_stat, resource_cost_bits, sufficient) =
            self.actor_discipline_resource_metadata(actor_guid, level_index, definition);
        Some((level, resource_stat, resource_cost_bits, sufficient))
    }

    pub(crate) fn seed_actor_discipline_name(
        &mut self,
        actor_guid: i32,
        discipline_name: &str,
        level: i32,
        slot: Option<i32>,
    ) -> Option<u32> {
        if actor_guid == 0 || discipline_name.is_empty() || !(-1..=4).contains(&level) {
            return None;
        }
        let handle = self
            .strings_by_handle
            .iter()
            .find_map(|(&handle, value)| {
                value
                    .eq_ignore_ascii_case(discipline_name)
                    .then_some(handle)
            })
            .unwrap_or_else(|| {
                let mut handle = 0xE000_0000u32;
                while self.strings_by_handle.contains_key(&handle) {
                    handle = handle.wrapping_add(1);
                }
                self.strings_by_handle
                    .insert(handle, discipline_name.to_owned());
                handle
            });
        self.actor_discipline_levels_by_guid
            .insert((actor_guid, Some(handle)), level);
        if let Some(slot) = slot.filter(|slot| (0..6).contains(slot)) {
            self.actor_discipline_slots_by_guid
                .insert((actor_guid, Some(handle)), slot);
        }
        Some(handle)
    }

    pub(crate) fn actor_owned_discipline_of_type(
        &self,
        actor_guid: i32,
        discipline_type: u32,
    ) -> Option<(u32, i32, &DisciplineDefinition)> {
        self.actor_discipline_levels_by_guid
            .iter()
            .filter_map(|(&(guid, name_handle), &level)| {
                if guid != actor_guid || level < 0 {
                    return None;
                }
                let name_handle = name_handle?;
                let name = self.strings_by_handle.get(&name_handle)?;
                let definition = self.discipline_definition(name)?;
                (definition.discipline_type == discipline_type).then_some((
                    name_handle,
                    level,
                    definition,
                ))
            })
            .next()
    }

    pub(crate) fn actor_owned_discipline_cast_metadata_of_type(
        &self,
        actor_guid: i32,
        discipline_type: u32,
    ) -> Option<RuntimeActorDisciplineCastMetadata> {
        let (discipline_name, level, definition) =
            self.actor_owned_discipline_of_type(actor_guid, discipline_type)?;
        let level_index = usize::try_from(level).ok().filter(|index| *index < 5)?;
        let (resource_stat, resource_cost_bits, resource_sufficient) =
            self.actor_discipline_resource_metadata(actor_guid, level_index, definition);
        Some(RuntimeActorDisciplineCastMetadata {
            discipline_name,
            level,
            flags: definition.flags,
            motion_mode: 0x91 + definition.cast_animation as i32,
            max_distance_bits: definition.max_distance.to_bits(),
            resource_stat,
            resource_cost_bits,
            resource_sufficient,
            recast_time_ms: definition.recast_times_ms[level_index],
        })
    }

    pub(crate) fn player_get_discipline_state(
        &self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let player_guid = receiver_guid(args).unwrap_or(0);
        let Some(discipline_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let state = self
            .player_discipline_states_by_guid
            .get(&(player_guid, discipline_name))
            .copied()
            .unwrap_or(false);
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(state))
    }

    pub(crate) fn player_set_discipline_state(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let player_guid = receiver_guid(args).unwrap_or(0);
        let Some(discipline_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(new_state) = bool_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let key = (player_guid, discipline_name);
        let old_state = self
            .player_discipline_states_by_guid
            .get(&key)
            .copied()
            .unwrap_or(false);
        if player_guid != 0 && discipline_name.is_some() {
            self.register_thing_kind(player_guid, RuntimeThingKind::Player);
            self.player_discipline_states_by_guid.insert(key, new_state);
            self.world_commands
                .push(RuntimeWorldCommand::PlayerSetDisciplineState {
                    player_guid,
                    discipline_name,
                    old_state,
                    new_state,
                });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(old_state))
    }

    pub(crate) fn player_get_discipline_reload_time(
        &self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let player_guid = receiver_guid(args).unwrap_or(0);
        let Some(level) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let reload_time = usize::try_from(level)
            .ok()
            .filter(|&level| level < 5)
            .and_then(|level| {
                let discipline_name = self.selected_actor_discipline_name(player_guid)?;
                let discipline_name = self.strings_by_handle.get(&discipline_name)?;
                let definition = self.discipline_definition(discipline_name)?;
                definition.recast_times_ms.get(level).copied()
            })
            .unwrap_or(-1);
        CodexNativeOutcome::Returned(CodexHostValue::Int(reload_time))
    }

    pub(crate) fn guid_from_cast_id(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(cast_id_handle) = nullable_handle_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(cast_id) = cast_id_handle.and_then(|handle| self.string_value(handle)) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(0));
        };
        let guid = self
            .cast_ids_by_name
            .get(&normalize_cast_id(cast_id))
            .copied()
            .unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(guid))
    }

    pub(crate) fn actor_action_cast(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(target_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(discipline_name) = nullable_handle_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        if actor_guid == 0 || discipline_name.is_none() {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        if target_guid != 0
            && !self
                .thing_kinds_by_guid
                .get(&target_guid)
                .is_some_and(|kind| kind.matches_query(RuntimeThingKind::Actor))
        {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        let Some((level, definition)) =
            self.actor_discipline_definition(actor_guid, discipline_name)
        else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        let Some(level_index) = usize::try_from(level).ok().filter(|index| *index < 5) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        let flags = definition.flags;
        let cast_motion_mode = 0x91 + definition.cast_animation as i32;
        let max_distance_bits = definition.max_distance.to_bits();
        let (resource_stat, resource_cost_bits, resource_sufficient) =
            self.actor_discipline_resource_metadata(actor_guid, level_index, definition);
        let recast_time_ms = definition.recast_times_ms[level_index];
        self.world_commands
            .push(RuntimeWorldCommand::ActorActionCast {
                actor_guid,
                target_guid,
                source_item_guid: 0,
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
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn actor_action_cast_pos(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(position_array) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(position_bits) = float_array3_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(discipline_name) = nullable_handle_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        if actor_guid == 0 || position_bits.is_none() || discipline_name.is_none() {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        let Some((level, definition)) =
            self.actor_discipline_definition(actor_guid, discipline_name)
        else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        let Some(level_index) = usize::try_from(level).ok().filter(|index| *index < 5) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        let (resource_stat, resource_cost_bits, resource_sufficient) =
            self.actor_discipline_resource_metadata(actor_guid, level_index, definition);
        self.world_commands
            .push(RuntimeWorldCommand::ActorActionCastPos {
                actor_guid,
                position_array,
                position_bits,
                discipline_name,
                level,
                flags: definition.flags,
                cast_motion_mode: 0x91 + definition.cast_animation as i32,
                max_distance_bits: definition.max_distance.to_bits(),
                resource_stat,
                resource_cost_bits,
                resource_sufficient,
                recast_time_ms: definition.recast_times_ms[level_index],
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn actor_set_discipline_level(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(discipline_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(level) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        if actor_guid != 0 && discipline_name.is_some() {
            let removing_selected =
                level == -1 && self.selected_actor_discipline_name(actor_guid) == discipline_name;
            self.actor_discipline_levels_by_guid
                .insert((actor_guid, discipline_name), level);
            if removing_selected {
                self.actor_selected_discipline_by_guid
                    .insert(actor_guid, None);
            }
        }
        self.world_commands
            .push(RuntimeWorldCommand::ActorSetDisciplineLevel {
                actor_guid,
                discipline_name,
                level,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            actor_guid != 0 && discipline_name.is_some(),
        ))
    }

    pub(crate) fn actor_get_discipline_level(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(discipline_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.actor_discipline_levels_by_guid
                .get(&(actor_guid, discipline_name))
                .copied()
                .unwrap_or(0),
        ))
    }

    pub(crate) fn actor_set_discipline_slot(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(discipline_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(slot) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        if actor_guid != 0 && discipline_name.is_some() {
            self.actor_discipline_slots_by_guid
                .insert((actor_guid, discipline_name), slot);
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            actor_guid != 0 && discipline_name.is_some(),
        ))
    }
}
