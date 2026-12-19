//! Quest host methods.

use super::*;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How many quests the log holds.
const MAX_QUESTS: i32 = 64;
const QUEST_COMPLETE: i32 = 0x1;
/// The quest's icon shows beside it.
const QUEST_ICON_SHOWN: i32 = 0x4;

/// The quests of the chronicle by guid, in the order they show in. Every script of a scene
/// sees the same log, whichever layer it belongs to: a clone is the same log.
#[derive(Debug, Clone, Default)]
pub(crate) struct QuestLog(Arc<Mutex<BTreeMap<i32, LoggedQuest>>>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LoggedQuest {
    pub name: String,
    pub state: RuntimeQuestState,
}

impl QuestLog {
    fn quests(&self) -> MutexGuard<'_, BTreeMap<i32, LoggedQuest>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A log of its own holding the same quests.
    pub(crate) fn detached_clone(&self) -> Self {
        Self(Arc::new(Mutex::new(self.quests().clone())))
    }

    fn guid(&self, name: &str) -> Option<i32> {
        self.quests()
            .iter()
            .find(|(_, quest)| quest.name == name)
            .map(|(&guid, _)| guid)
    }

    /// Puts a quest in the log, in the place of one of the same name if there is one.
    pub(crate) fn put(&self, name: &str, state: RuntimeQuestState) -> Option<i32> {
        let name = logged_quest_name(name);
        if name.is_empty() {
            return None;
        }
        let known = self.guid(&name);
        let mut quests = self.quests();
        let guid = known.or_else(|| (1..=MAX_QUESTS).find(|guid| !quests.contains_key(guid)))?;
        quests.insert(guid, LoggedQuest { name, state });
        Some(guid)
    }
}

/// The name a quest goes by, in the log and in saves.
fn logged_quest_name(name: &str) -> String {
    name.trim()
        .chars()
        .take(31)
        .collect::<String>()
        .to_ascii_lowercase()
}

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

    /// Gives the scripts the quest log they share.
    pub(crate) fn share_quest_log(&mut self, log: &QuestLog) {
        self.quest_log = log.clone();
    }

    /// The quests of the log in order.
    pub(crate) fn logged_quests(&self) -> Vec<LoggedQuest> {
        self.quest_log.quests().values().cloned().collect()
    }

    /// What the game's data says of a quest. Some scripts name the file with its extension.
    pub(crate) fn quest_definition(&self, quest_name: &str) -> Option<&QuestDefinition> {
        let name = quest_name.to_ascii_lowercase();
        self.quest_definitions
            .get(name.strip_suffix(".nqd").unwrap_or(&name))
    }

    pub(crate) fn quest_flags(&self, guid: i32) -> Option<i32> {
        Some(self.quest_log.quests().get(&guid)?.state.flags)
    }

    /// Tells the player that the quest log has changed.
    fn announce_quest_change(&mut self) {
        let message = self.intern_host_string("UI_QUESTCHANGED");
        self.console_print_events.push(RuntimeConsolePrintEvent {
            operation: crate::ConsoleOperation::QuestsChanged,
            client_guid: 0,
            flags: 0,
            message: Some(message),
            color: 0x00f0_f0f0,
            localized: true,
        });
    }

    pub(crate) fn quest_load(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        const NO_QUEST: CodexNativeOutcome = CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let name_handle = match args[0] {
            CodexHostValue::Object(value) | CodexHostValue::Array(value) => value,
            CodexHostValue::Null => return NO_QUEST,
            _ => return CodexNativeOutcome::Fault,
        };
        let Some(name) = self.string_value(name_handle).map(logged_quest_name) else {
            return NO_QUEST;
        };
        if let Some(guid) = self.quest_log.guid(&name) {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(guid));
        }
        let Some(definition) = self.quest_definition(&name) else {
            return NO_QUEST;
        };
        let state = RuntimeQuestState {
            flags: definition.flags as i32,
            items: (0..)
                .zip(&definition.items)
                .map(|(index, item)| {
                    (
                        index,
                        RuntimeQuestItemState {
                            flags: item.flags as i32,
                            num_steps: item.num_steps as i32,
                            cur_step: 0,
                        },
                    )
                })
                .collect(),
        };
        let Some(guid) = self.quest_log.put(&name, state) else {
            return NO_QUEST;
        };
        self.announce_quest_change();
        CodexNativeOutcome::Returned(CodexHostValue::Int(guid))
    }

    pub(crate) fn quest_destroy(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some(guid) = receiver_guid(args) else {
            return CodexNativeOutcome::Fault;
        };
        let removed = self.quest_log.quests().remove(&guid).is_some();
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(removed))
    }

    pub(crate) fn quest_get_flags(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let flags = receiver_guid(args).and_then(|guid| self.quest_flags(guid));
        CodexNativeOutcome::Returned(CodexHostValue::Int(flags.unwrap_or(-1)))
    }

    /// Changes a quest's flags and gives what they were. A quest completed this way shows its
    /// icon and is worth experience to the party.
    fn change_quest_flags(
        &mut self,
        args: &[CodexHostValue],
        change: impl Fn(i32, i32) -> i32,
    ) -> CodexNativeOutcome {
        let (Some(guid), Some(flags)) = (receiver_guid(args), int_arg(args, 1)) else {
            return CodexNativeOutcome::Fault;
        };
        let changed = self.quest_log.quests().get_mut(&guid).map(|quest| {
            let old = quest.state.flags;
            quest.state.flags = change(old, flags);
            (quest.name.clone(), old, quest.state.flags)
        });
        let Some((name, old, new)) = changed else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        };
        if old & QUEST_COMPLETE == 0 && new & QUEST_COMPLETE != 0 {
            let value = self.quest_definition(&name).map_or(0, |quest| quest.value);
            self.award_quest_experience(value);
        }
        if old != new {
            self.announce_quest_change();
        }
        CodexNativeOutcome::Returned(CodexHostValue::Int(old))
    }

    fn award_quest_experience(&mut self, value: u32) {
        if value != 0 {
            self.world_commands
                .push(RuntimeWorldCommand::PlayerAwardPartyExperience { xp: value as i32 });
        }
    }

    pub(crate) fn quest_set_flags(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        self.change_quest_flags(args, with_flags)
    }

    pub(crate) fn quest_clear_flags(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        self.change_quest_flags(args, without_flags)
    }

    pub(crate) fn quest_get_num_items(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let quests = self.quest_log.quests();
        let count = receiver_guid(args)
            .and_then(|guid| quests.get(&guid))
            .map_or(-1, |quest| quest.state.items.len() as i32);
        CodexNativeOutcome::Returned(CodexHostValue::Int(count))
    }

    /// Reads something of a quest's item; -1 when there is no such item.
    fn quest_item_value(
        &self,
        args: &[CodexHostValue],
        read: impl Fn(&RuntimeQuestItemState) -> i32,
    ) -> CodexNativeOutcome {
        let quests = self.quest_log.quests();
        let value = receiver_guid(args)
            .and_then(|guid| quests.get(&guid))
            .zip(int_arg(args, 1))
            .and_then(|(quest, item)| quest.state.items.get(&item))
            .map_or(-1, read);
        CodexNativeOutcome::Returned(CodexHostValue::Int(value))
    }

    /// Changes a quest's item and gives what `change` returns; -1 when there is no such item.
    fn change_quest_item(
        &mut self,
        args: &[CodexHostValue],
        change: impl Fn(&mut RuntimeQuestItemState, i32) -> QuestItemChange,
    ) -> CodexNativeOutcome {
        let (Some(guid), Some(item_num), Some(value)) =
            (receiver_guid(args), int_arg(args, 1), int_arg(args, 2))
        else {
            return CodexNativeOutcome::Fault;
        };
        let changed = self.quest_log.quests().get_mut(&guid).and_then(|quest| {
            let item = quest.state.items.get_mut(&item_num)?;
            let was_complete = item.flags & QUEST_COMPLETE != 0;
            let change = change(item, value);
            let completed = !was_complete && item.flags & QUEST_COMPLETE != 0;
            Some((quest.name.clone(), change, completed))
        });
        let Some((name, change, completed)) = changed else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        };
        if completed {
            let value = self
                .quest_definition(&name)
                .and_then(|quest| quest.items.get(usize::try_from(item_num).ok()?))
                .map_or(0, |item| item.value);
            self.award_quest_experience(value);
        }
        if change.announced {
            self.announce_quest_change();
        }
        CodexNativeOutcome::Returned(CodexHostValue::Int(change.old))
    }

    pub(crate) fn quest_get_item_flags(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        self.quest_item_value(args, |item| item.flags)
    }

    pub(crate) fn quest_set_item_flags(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        self.change_quest_item(args, |item, flags| {
            let old = item.flags;
            item.flags = with_flags(old, flags);
            QuestItemChange {
                old,
                announced: true,
            }
        })
    }

    pub(crate) fn quest_clear_item_flags(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        self.change_quest_item(args, |item, flags| {
            let old = item.flags;
            item.flags = without_flags(old, flags);
            QuestItemChange {
                old,
                announced: true,
            }
        })
    }

    pub(crate) fn quest_get_item_num_steps(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        self.quest_item_value(args, |item| item.num_steps)
    }

    pub(crate) fn quest_set_item_num_steps(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        self.change_quest_item(args, |item, value| {
            let old = item.num_steps;
            if old != value {
                item.num_steps = value.wrapping_abs();
                item.cur_step = item.cur_step.min(item.num_steps - 1);
            }
            QuestItemChange {
                old,
                announced: old != value,
            }
        })
    }

    pub(crate) fn quest_get_item_cur_step(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        self.quest_item_value(args, |item| item.cur_step)
    }

    /// Moves a quest's item to a step, if it has that many.
    pub(crate) fn quest_set_item_cur_step(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        self.change_quest_item(args, |item, value| {
            let old = item.cur_step;
            let step = value.wrapping_abs();
            if step < item.num_steps {
                item.cur_step = step;
            }
            QuestItemChange {
                old,
                announced: old != value,
            }
        })
    }
}

struct QuestItemChange {
    old: i32,
    announced: bool,
}

/// `old` with `flags` set. What is completed shows its icon.
fn with_flags(old: i32, flags: i32) -> i32 {
    let new = old | flags;
    if old & QUEST_COMPLETE == 0 && new & QUEST_COMPLETE != 0 {
        new | QUEST_ICON_SHOWN
    } else {
        new
    }
}

/// `old` with `flags` cleared. What is no longer complete hides its icon.
fn without_flags(old: i32, flags: i32) -> i32 {
    let new = old & !flags;
    if old & QUEST_COMPLETE != 0 && new & QUEST_COMPLETE == 0 {
        new & !QUEST_ICON_SHOWN
    } else {
        new
    }
}
