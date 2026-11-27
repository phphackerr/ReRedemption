//! Quest host methods.

use super::*;

impl RuntimeCodexHost {
    pub(crate) fn seed_quest_definition(
        &mut self,
        quest_name: impl AsRef<str>,
        definition: QuestDefinition,
    ) {
        let quest_name = quest_name.as_ref().trim();
        if !quest_name.is_empty() {
            self.quest_definitions
                .insert(quest_name.to_ascii_lowercase(), definition);
        }
    }

    pub(crate) fn quest_named_states(&self) -> Vec<(&str, i32, &RuntimeQuestState)> {
        let mut entries = self
            .quests_by_name_handle
            .iter()
            .filter_map(|(&name_handle, &guid)| {
                Some((
                    self.string_value(name_handle)?,
                    guid,
                    self.quests.get(&guid)?,
                ))
            })
            .collect::<Vec<_>>();
        entries.sort_by_key(|(_, guid, _)| *guid);
        entries
    }

    pub(crate) fn quest_definition(&self, quest_name: &str) -> Option<&QuestDefinition> {
        self.quest_definitions.get(&quest_name.to_ascii_lowercase())
    }

    pub(crate) fn restore_quest_state(
        &mut self,
        quest_name: impl AsRef<str>,
        state: RuntimeQuestState,
    ) -> Option<i32> {
        let quest_name = quest_name.as_ref().trim();
        if quest_name.is_empty() {
            return None;
        }
        let name_handle = self.intern_host_string(quest_name.to_owned());
        if let Some(&guid) = self.quests_by_name_handle.get(&name_handle) {
            self.quests.insert(guid, state);
            return Some(guid);
        }
        let guid = self.next_quest_guid;
        self.next_quest_guid = self.next_quest_guid.saturating_add(1);
        self.quests_by_name_handle.insert(name_handle, guid);
        self.quests.insert(guid, state);
        Some(guid)
    }

    pub(crate) fn quest_flags(&self, guid: i32) -> Option<i32> {
        self.quests.get(&guid).map(|quest| quest.flags)
    }

    pub(crate) fn quest_load(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let name_handle = match args[0] {
            CodexHostValue::Object(value) | CodexHostValue::Array(value) => value,
            CodexHostValue::Null => return CodexNativeOutcome::Returned(CodexHostValue::Int(-1)),
            _ => return CodexNativeOutcome::Fault,
        };
        if let Some(&guid) = self.quests_by_name_handle.get(&name_handle) {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(guid));
        }
        let definition = self
            .string_value(name_handle)
            .and_then(|name| self.quest_definitions.get(&name.to_ascii_lowercase()))
            .cloned();
        let guid = self.next_quest_guid;
        self.next_quest_guid += 1;
        self.quests_by_name_handle.insert(name_handle, guid);
        let quest =
            definition.map_or_else(RuntimeQuestState::default, |definition| RuntimeQuestState {
                flags: definition.flags as i32,
                items: definition
                    .items
                    .into_iter()
                    .enumerate()
                    .map(|(index, item)| {
                        (
                            index as i32,
                            RuntimeQuestItemState {
                                flags: item.flags as i32,
                                num_steps: item.num_steps as i32,
                                cur_step: 0,
                            },
                        )
                    })
                    .collect(),
            });
        self.quests.insert(guid, quest);
        CodexNativeOutcome::Returned(CodexHostValue::Int(guid))
    }

    pub(crate) fn quest_destroy(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some(guid) = receiver_guid(args) else {
            return CodexNativeOutcome::Fault;
        };
        let removed = self.quests.remove(&guid).is_some();
        if removed {
            self.quests_by_name_handle
                .retain(|_, mapped_guid| *mapped_guid != guid);
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(removed))
    }

    pub(crate) fn quest_get_flags(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some(quest) = self.quest_from_receiver(args) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        };
        CodexNativeOutcome::Returned(CodexHostValue::Int(quest.flags))
    }

    pub(crate) fn quest_set_flags(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some(guid) = receiver_guid(args) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(flags) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(quest) = self.quests.get_mut(&guid) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        };
        let old = quest.flags;
        quest.flags |= flags;
        CodexNativeOutcome::Returned(CodexHostValue::Int(old))
    }

    pub(crate) fn quest_clear_flags(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some(guid) = receiver_guid(args) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(flags) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(quest) = self.quests.get_mut(&guid) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        };
        let old = quest.flags;
        quest.flags &= !flags;
        CodexNativeOutcome::Returned(CodexHostValue::Int(old))
    }

    pub(crate) fn quest_get_num_items(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some(quest) = self.quest_from_receiver(args) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        };
        CodexNativeOutcome::Returned(CodexHostValue::Int(quest.items.len() as i32))
    }

    pub(crate) fn quest_get_item_flags(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some((quest, item_num)) = self.quest_item_from_args(args) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        };
        let flags = quest
            .items
            .get(&item_num)
            .map(|item| item.flags)
            .unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(flags))
    }

    pub(crate) fn quest_set_item_flags(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some((guid, item_num, flags)) = quest_item_mutation_args(args) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(quest) = self.quests.get_mut(&guid) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        };
        let item = quest.items.entry(item_num).or_default();
        let old = item.flags;
        item.flags |= flags;
        CodexNativeOutcome::Returned(CodexHostValue::Int(old))
    }

    pub(crate) fn quest_clear_item_flags(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some((guid, item_num, flags)) = quest_item_mutation_args(args) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(quest) = self.quests.get_mut(&guid) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        };
        let item = quest.items.entry(item_num).or_default();
        let old = item.flags;
        item.flags &= !flags;
        CodexNativeOutcome::Returned(CodexHostValue::Int(old))
    }

    pub(crate) fn quest_get_item_num_steps(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some((quest, item_num)) = self.quest_item_from_args(args) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        };
        let value = quest
            .items
            .get(&item_num)
            .map(|item| item.num_steps)
            .unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(value))
    }

    pub(crate) fn quest_set_item_num_steps(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        let Some((guid, item_num, value)) = quest_item_mutation_args(args) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(quest) = self.quests.get_mut(&guid) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        };
        let item = quest.items.entry(item_num).or_default();
        let old = item.num_steps;
        item.num_steps = value.max(0);
        if item.cur_step > item.num_steps {
            item.cur_step = item.num_steps;
        }
        CodexNativeOutcome::Returned(CodexHostValue::Int(old))
    }

    pub(crate) fn quest_get_item_cur_step(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some((quest, item_num)) = self.quest_item_from_args(args) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        };
        let value = quest
            .items
            .get(&item_num)
            .map(|item| item.cur_step)
            .unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(value))
    }

    pub(crate) fn quest_set_item_cur_step(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        let Some((guid, item_num, value)) = quest_item_mutation_args(args) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(quest) = self.quests.get_mut(&guid) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        };
        let item = quest.items.entry(item_num).or_default();
        let old = item.cur_step;
        item.cur_step = value.max(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(old))
    }

    pub(crate) fn quest_from_receiver(
        &self,
        args: &[CodexHostValue],
    ) -> Option<&RuntimeQuestState> {
        let guid = receiver_guid(args)?;
        self.quests.get(&guid)
    }

    pub(crate) fn quest_item_from_args(
        &self,
        args: &[CodexHostValue],
    ) -> Option<(&RuntimeQuestState, i32)> {
        let quest = self.quest_from_receiver(args)?;
        let item_num = int_arg(args, 1)?;
        Some((quest, item_num))
    }
}
