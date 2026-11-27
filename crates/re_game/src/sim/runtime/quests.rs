//! Quest state.

use super::*;

impl GameRuntime {
    pub fn quest_journal_rows(&self) -> Vec<(String, Option<String>)> {
        let mut rows = Vec::new();
        let mut seen = BTreeSet::new();
        for session in &self.sessions {
            let host = session.session.script_runtime.host();
            for (quest_name, _, state) in host.quest_named_states() {
                let quest_key = quest_name.to_ascii_lowercase();
                if !seen.insert(quest_key) {
                    continue;
                }
                let Some(definition) = host.quest_definition(quest_name) else {
                    continue;
                };
                rows.push((
                    definition.text_key.clone(),
                    ((state.flags & 0x4) != 0 && definition.icon_template != "-")
                        .then(|| definition.icon_template.clone()),
                ));
                if rows.len() == 8 {
                    return rows;
                }
                for (index, item) in definition.items.iter().enumerate() {
                    let item_flags = state
                        .items
                        .get(&(index as i32))
                        .map(|state| state.flags)
                        .unwrap_or(item.flags as i32);
                    if item_flags & 0x2 != 0 {
                        continue;
                    }
                    rows.push((
                        item.text_key.clone(),
                        ((item_flags & 0x4) != 0 && item.icon_template != "-")
                            .then(|| item.icon_template.clone()),
                    ));
                    if rows.len() == 8 {
                        return rows;
                    }
                }
            }
        }
        rows
    }

    pub fn game_quest_state_snapshot(&self) -> Vec<(String, crate::RuntimeQuestState)> {
        let mut states = BTreeMap::new();
        for session in &self.sessions {
            for (name, _, state) in session.session.script_runtime.host().quest_named_states() {
                states.insert(name.to_ascii_lowercase(), state.clone());
            }
        }
        states.into_iter().collect()
    }
}
