//! Map quest definitions and progress to the campaign journal.
use super::*;
use re_save::nsg::{Quest, QuestItem};

impl SaveGame {
    pub fn progress(&self) -> Result<PersistentRpgState> {
        let quests = self
            .campaign
            .quests
            .iter()
            .map(|q| {
                let mut state = crate::RuntimeQuestState {
                    flags: q.flags,
                    ..Default::default()
                };
                for (index, item) in q.items.iter().enumerate() {
                    state.items.insert(
                        index as i32,
                        crate::RuntimeQuestItemState {
                            flags: item.flags,
                            num_steps: item.num_steps,
                            cur_step: item.cur_step,
                        },
                    );
                }
                crate::LoggedQuest {
                    name: q.name.clone(),
                    state,
                }
            })
            .collect();
        Ok(PersistentRpgState {
            quests,
            game_time_ms: self.campaign.elapsed_ms(),
            ..Default::default()
        })
    }

    pub(super) fn journal(&self, runtime: &GameRuntime) -> Result<Vec<Quest>> {
        let mut progress = self.progress()?;
        progress.capture_from_runtime(runtime);
        let mut quests = self.campaign.quests.clone();
        quests.retain(|q| {
            progress
                .quests
                .iter()
                .any(|kept| kept.name.eq_ignore_ascii_case(&q.name))
        });
        for quest in progress.quests {
            if let Some(existing) = quests
                .iter_mut()
                .find(|q| q.name.eq_ignore_ascii_case(&quest.name))
            {
                existing.flags = quest.state.flags;
                for (i, item) in existing.items.iter_mut().enumerate() {
                    if let Some(s) = quest.state.items.get(&(i as i32)) {
                        item.flags = s.flags;
                        item.num_steps = s.num_steps;
                        item.cur_step = s.cur_step;
                    }
                }
                continue;
            }
            let Some(def) = runtime.sessions.iter().find_map(|s| {
                s.session
                    .script_runtime
                    .host()
                    .quest_definition(&quest.name)
            }) else {
                continue;
            };
            let mut entry = Quest::new(quest.name);
            entry.flags = quest.state.flags;
            entry.text_key = def.text_key.clone();
            entry.detail_key = def.detail_key.clone();
            entry.value = def.value;
            entry.icon_template = def.icon_template.clone();
            for (i, item) in def.items.iter().enumerate() {
                let s = quest.state.items.get(&(i as i32));
                entry.items.push(QuestItem {
                    text_key: item.text_key.clone(),
                    detail_key: item.detail_key.clone(),
                    flags: s.map_or(item.flags as i32, |v| v.flags),
                    value: item.value,
                    icon_template: item.icon_template.clone(),
                    num_steps: item.num_steps as i32,
                    cur_step: s.map_or(0, |v| v.cur_step),
                });
            }
            quests.push(entry);
        }
        Ok(quests)
    }
}
