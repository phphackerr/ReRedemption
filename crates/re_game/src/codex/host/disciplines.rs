//! Discipline host methods.

use super::*;
use re_save::traits::DisciplineState;

const QUICK_SLOTS: std::ops::Range<i32> = 0..6;
/// What scripts are told of a discipline an actor does not even have open to learn.
const NO_DISCIPLINE_LEVEL: i32 = -2;

/// A discipline an actor has, or may learn next.
#[derive(Debug, Clone)]
pub(crate) struct ActorDiscipline {
    /// The handle scripts know its name by.
    pub(crate) name: u32,
    pub(crate) state: DisciplineState,
}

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

    pub(crate) fn actor_disciplines(&self, actor_guid: i32) -> &[ActorDiscipline] {
        self.actor_disciplines
            .get(&actor_guid)
            .map_or(&[], Vec::as_slice)
    }

    fn actor_discipline(&self, actor_guid: i32, name_handle: u32) -> Option<&ActorDiscipline> {
        let name = self.strings_by_handle.get(&name_handle)?;
        self.actor_disciplines(actor_guid)
            .iter()
            .find(|discipline| discipline.state.name.eq_ignore_ascii_case(name))
    }

    fn actor_discipline_named_mut(
        &mut self,
        actor_guid: i32,
        name: &str,
    ) -> Option<&mut ActorDiscipline> {
        self.actor_disciplines
            .get_mut(&actor_guid)?
            .iter_mut()
            .find(|discipline| discipline.state.name.eq_ignore_ascii_case(name))
    }

    pub(crate) fn actor_discipline_levels_named(&self, actor_guid: i32) -> Vec<(String, i32)> {
        self.actor_disciplines(actor_guid)
            .iter()
            .map(|discipline| (discipline.state.name.clone(), discipline.state.level))
            .collect()
    }

    /// The disciplines the actor has or may learn next, the one it came by last first.
    pub(crate) fn actor_discipline_states(&self, actor_guid: i32) -> Vec<DisciplineState> {
        self.actor_disciplines(actor_guid)
            .iter()
            .map(|discipline| discipline.state.clone())
            .collect()
    }

    /// Takes up again the disciplines an actor was saved with, in place of those it has.
    pub(crate) fn restore_actor_disciplines(
        &mut self,
        actor_guid: i32,
        disciplines: &[DisciplineState],
        selected: Option<&str>,
    ) {
        self.actor_disciplines.remove(&actor_guid);
        for state in disciplines {
            if self
                .set_actor_discipline_level(actor_guid, &state.name, state.level)
                .is_none()
            {
                continue;
            }
            if let Some(discipline) = self.actor_discipline_named_mut(actor_guid, &state.name) {
                discipline.state.slot = state.slot;
                discipline.state.uses = state.uses;
                discipline.state.new = state.new;
            }
        }
        self.restore_selected_discipline(actor_guid, selected);
    }

    /// Gives an actor the disciplines it had a moment ago, just as they were.
    pub(crate) fn carry_actor_disciplines(
        &mut self,
        actor_guid: i32,
        disciplines: &[DisciplineState],
        selected: Option<&str>,
    ) {
        let disciplines = disciplines
            .iter()
            .map(|state| ActorDiscipline {
                name: self.discipline_name_handle(&state.name),
                state: state.clone(),
            })
            .collect();
        self.actor_disciplines.insert(actor_guid, disciplines);
        self.restore_selected_discipline(actor_guid, selected);
    }

    fn restore_selected_discipline(&mut self, actor_guid: i32, selected: Option<&str>) {
        self.actor_selected_discipline_by_guid
            .insert(actor_guid, None);
        if let Some(selected) = selected {
            self.select_actor_discipline_name(actor_guid, selected);
        }
    }

    pub(crate) fn actor_discipline_status_slots(
        &self,
        actor_guid: i32,
    ) -> Vec<(i32, String, i32, String)> {
        let mut slots = self
            .actor_disciplines(actor_guid)
            .iter()
            .map(|discipline| &discipline.state)
            .filter(|state| QUICK_SLOTS.contains(&state.slot) && state.level >= 0)
            .filter_map(|state| {
                let icon = self.discipline_definition(&state.name)?.icon.clone();
                Some((state.slot, state.name.clone(), state.level, icon))
            })
            .collect::<Vec<_>>();
        slots.sort_by_key(|(slot, _, _, _)| *slot);
        slots
    }

    /// The icon of the discipline `name`, if the actor has it.
    pub(crate) fn actor_discipline_icon(&self, actor_guid: i32, name: &str) -> Option<String> {
        self.actor_disciplines(actor_guid)
            .iter()
            .map(|discipline| &discipline.state)
            .find(|state| state.level != -1 && state.name.eq_ignore_ascii_case(name))
            .and_then(|state| self.discipline_definition(&state.name))
            .map(|definition| definition.icon.clone())
    }

    pub(crate) fn selected_actor_discipline_status(
        &self,
        actor_guid: i32,
    ) -> Option<(String, i32, String)> {
        let handle = self.selected_actor_discipline_name(actor_guid)?;
        let state = &self.actor_discipline(actor_guid, handle)?.state;
        if state.level < 0 {
            return None;
        }
        let icon = self.discipline_definition(&state.name)?.icon.clone();
        Some((state.name.clone(), state.level, icon))
    }

    pub fn assign_actor_discipline_hot_slot(
        &mut self,
        actor_guid: i32,
        discipline_name: &str,
        slot: i32,
    ) -> bool {
        if !QUICK_SLOTS.contains(&slot) {
            return false;
        }
        let Some(disciplines) = self.actor_disciplines.get_mut(&actor_guid) else {
            return false;
        };
        let Some(index) = disciplines
            .iter()
            .position(|discipline| discipline.state.name.eq_ignore_ascii_case(discipline_name))
        else {
            return false;
        };
        if let Some(before) = disciplines
            .iter_mut()
            .find(|discipline| discipline.state.slot == slot)
        {
            before.state.slot = -1;
        }
        disciplines[index].state.slot = slot;
        true
    }

    pub(crate) fn select_actor_discipline_name(
        &mut self,
        actor_guid: i32,
        discipline_name: &str,
    ) -> bool {
        let Some(selected) = self
            .actor_disciplines(actor_guid)
            .iter()
            .find(|discipline| {
                discipline.state.level != -1
                    && discipline.state.name.eq_ignore_ascii_case(discipline_name)
            })
            .map(|discipline| discipline.name)
        else {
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
        if !QUICK_SLOTS.contains(&slot) {
            return false;
        }
        let Some(selected) = self
            .actor_disciplines(actor_guid)
            .iter()
            .find(|discipline| discipline.state.slot == slot)
            .map(|discipline| discipline.name)
        else {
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
        self.actor_disciplines(actor_guid)
            .iter()
            .find(|discipline| discipline.state.slot == 0 && discipline.state.level != -1)
            .map(|discipline| discipline.name)
    }

    pub(crate) fn actor_discipline_definition(
        &self,
        actor_guid: i32,
        discipline_name: Option<u32>,
    ) -> Option<(i32, &DisciplineDefinition)> {
        let state = &self.actor_discipline(actor_guid, discipline_name?)?.state;
        let definition = self.discipline_definition(&state.name)?;
        (state.level >= 0).then_some((state.level, definition))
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
        let handle = self.set_actor_discipline_level(actor_guid, discipline_name, level)?;
        if let Some(slot) = slot.filter(|slot| QUICK_SLOTS.contains(slot))
            && let Some(discipline) = self.actor_discipline_named_mut(actor_guid, discipline_name)
        {
            discipline.state.slot = slot;
        }
        Some(handle)
    }

    /// Gives an actor a level of a discipline, or opens it to be learned with a level of -1.
    /// The first level of one opens the next of its group. `None` when there is no such
    /// discipline.
    pub fn set_actor_discipline_level(
        &mut self,
        actor_guid: i32,
        discipline_name: &str,
        level: i32,
    ) -> Option<u32> {
        if actor_guid == 0 {
            return None;
        }
        let definitions = &self.discipline_definitions.definitions;
        let index = definitions
            .iter()
            .position(|definition| definition.name.eq_ignore_ascii_case(discipline_name))?;
        let next = definitions[index + 1..]
            .iter()
            .find(|next| next.group.eq_ignore_ascii_case(&definitions[index].group))
            .map(|next| next.name.clone());
        let level = level.clamp(-1, 4);
        let discipline = self.actor_discipline_entry(actor_guid, discipline_name);
        discipline.state.level = level;
        if level != -1 {
            discipline.state.new = false;
        }
        let handle = discipline.name;
        if level != -1
            && let Some(next) = next
            && self.actor_discipline_named_mut(actor_guid, &next).is_none()
        {
            self.actor_discipline_entry(actor_guid, &next).state.new = false;
        }
        Some(handle)
    }

    fn actor_discipline_entry(&mut self, actor_guid: i32, name: &str) -> &mut ActorDiscipline {
        let handle = self.discipline_name_handle(name);
        let disciplines = self.actor_disciplines.entry(actor_guid).or_default();
        let known = disciplines
            .iter()
            .position(|discipline| discipline.state.name.eq_ignore_ascii_case(name));
        let index = known.unwrap_or_else(|| {
            disciplines.insert(
                0,
                ActorDiscipline {
                    name: handle,
                    state: DisciplineState {
                        name: name.to_owned(),
                        level: -1,
                        slot: -1,
                        uses: 0,
                        new: true,
                    },
                },
            );
            0
        });
        &mut disciplines[index]
    }

    fn discipline_name_handle(&mut self, name: &str) -> u32 {
        let known = self
            .strings_by_handle
            .iter()
            .find_map(|(&handle, value)| value.eq_ignore_ascii_case(name).then_some(handle));
        known.unwrap_or_else(|| self.intern_host_string(name))
    }

    /// The groups of the disciplines the actor may learn and has not been shown yet, which it
    /// now has been.
    pub(crate) fn show_new_disciplines(&mut self, actor_guid: i32) -> Vec<String> {
        let mut shown = Vec::new();
        for discipline in self
            .actor_disciplines
            .get_mut(&actor_guid)
            .into_iter()
            .flatten()
        {
            if std::mem::take(&mut discipline.state.new) {
                shown.push(discipline.state.name.clone());
            }
        }
        shown
            .iter()
            .filter_map(|name| Some(self.discipline_definition(name)?.group.clone()))
            .collect()
    }

    /// Counts a cast of one of the actor's own disciplines.
    pub(crate) fn count_discipline_use(&mut self, actor_guid: i32, discipline_name: &str) {
        if let Some(discipline) = self.actor_discipline_named_mut(actor_guid, discipline_name) {
            discipline.state.uses = discipline.state.uses.wrapping_add(1);
        }
    }

    /// The casts of the actor's own disciplines whose types are wanted, and whether each is in
    /// a quick slot.
    pub(crate) fn actor_owned_discipline_casts(
        &self,
        actor_guid: i32,
        wanted: impl Fn(u32) -> bool,
    ) -> impl Iterator<Item = (bool, RuntimeActorDisciplineCastMetadata)> {
        self.actor_disciplines(actor_guid)
            .iter()
            .filter_map(move |discipline| {
                let level = discipline.state.level;
                let level_index = usize::try_from(level).ok().filter(|index| *index < 5)?;
                let definition = self
                    .discipline_definition(&discipline.state.name)
                    .filter(|definition| wanted(definition.discipline_type))?;
                let (resource_stat, resource_cost_bits, resource_sufficient) =
                    self.actor_discipline_resource_metadata(actor_guid, level_index, definition);
                let cast = RuntimeActorDisciplineCastMetadata {
                    discipline_name: discipline.name,
                    level,
                    flags: definition.flags,
                    motion_mode: 0x91 + definition.cast_animation as i32,
                    max_distance_bits: definition.max_distance.to_bits(),
                    resource_stat,
                    resource_cost_bits,
                    resource_sufficient,
                    recast_time_ms: definition.recast_times_ms[level_index],
                };
                Some((discipline.state.slot != -1, cast))
            })
    }

    pub(crate) fn actor_owned_discipline_cast_metadata_of_type(
        &self,
        actor_guid: i32,
        discipline_type: u32,
    ) -> Option<RuntimeActorDisciplineCastMetadata> {
        self.actor_owned_discipline_casts(actor_guid, |kind| kind == discipline_type)
            .next()
            .map(|(_, cast)| cast)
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
        let name = discipline_name.and_then(|handle| self.string_value(handle).map(str::to_owned));
        let removing_selected = level == -1
            && discipline_name.is_some()
            && self.selected_actor_discipline_name(actor_guid) == discipline_name;
        let set = (-1..5).contains(&level)
            && name.is_some_and(|name| {
                self.set_actor_discipline_level(actor_guid, &name, level)
                    .is_some()
            });
        if set && removing_selected {
            self.actor_selected_discipline_by_guid
                .insert(actor_guid, None);
        }
        if set {
            self.world_commands
                .push(RuntimeWorldCommand::ActorSetDisciplineLevel {
                    actor_guid,
                    discipline_name,
                    level,
                });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(set))
    }

    pub(crate) fn actor_get_discipline_level(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(discipline_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let discipline = discipline_name.and_then(|name| self.actor_discipline(actor_guid, name));
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            discipline.map_or(NO_DISCIPLINE_LEVEL, |discipline| discipline.state.level),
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
        let name = discipline_name.and_then(|handle| self.string_value(handle).map(str::to_owned));
        let set = slot < QUICK_SLOTS.end
            && name
                .is_some_and(|name| self.set_actor_discipline_slot_named(actor_guid, &name, slot));
        if set {
            self.world_commands
                .push(RuntimeWorldCommand::ActorSetDisciplineSlot {
                    actor_guid,
                    discipline_name,
                    slot,
                });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(set))
    }

    pub(crate) fn set_actor_discipline_slot_named(
        &mut self,
        actor_guid: i32,
        discipline_name: &str,
        slot: i32,
    ) -> bool {
        let discipline = self.actor_discipline_named_mut(actor_guid, discipline_name);
        discipline
            .map(|discipline| discipline.state.slot = slot)
            .is_some()
    }
}
