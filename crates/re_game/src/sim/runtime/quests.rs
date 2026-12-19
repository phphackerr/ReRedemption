//! Quest state.

use super::*;

/// How many lines the quest pane has.
const QUEST_PANE_ROWS: usize = 8;

/// A line of the quest pane: a quest, or a part of one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestJournalRow {
    pub text_key: String,
    pub detail_key: String,
    pub icon: Option<String>,
    pub complete: bool,
}

impl QuestJournalRow {
    fn new(text_key: &str, detail_key: &str, icon: &str, flags: i32) -> Self {
        Self {
            text_key: text_key.to_owned(),
            detail_key: detail_key.to_owned(),
            icon: (flags & 0x4 != 0 && icon != "-").then(|| icon.to_owned()),
            complete: flags & 0x1 != 0,
        }
    }
}

impl GameRuntime {
    pub fn quest_journal_rows(&self) -> Vec<QuestJournalRow> {
        let mut rows = Vec::new();
        let Some(session) = self.sessions.first() else {
            return rows;
        };
        let host = session.session.script_runtime.host();
        for quest in host.logged_quests() {
            let Some(definition) = host.quest_definition(&quest.name) else {
                continue;
            };
            rows.push(QuestJournalRow::new(
                &definition.text_key,
                &definition.detail_key,
                &definition.icon_template,
                quest.state.flags,
            ));
            for (index, item) in (0..).zip(&definition.items) {
                let flags = quest
                    .state
                    .items
                    .get(&index)
                    .map_or(item.flags as i32, |state| state.flags);
                if flags & 0x2 == 0 {
                    rows.push(QuestJournalRow::new(
                        &item.text_key,
                        &item.detail_key,
                        &item.icon_template,
                        flags,
                    ));
                }
            }
        }
        rows.truncate(QUEST_PANE_ROWS);
        rows
    }
}
