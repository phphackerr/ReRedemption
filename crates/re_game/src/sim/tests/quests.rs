//! Tests: quest state.

use super::*;

#[test]
pub(crate) fn persistent_rpg_state_restores_quest_progress_into_new_scene_host() {
    let persistent = PersistentRpgState {
        quests: vec![crate::LoggedQuest {
            name: "anezka1".to_owned(),
            state: crate::RuntimeQuestState {
                flags: 0x5,
                items: BTreeMap::from([(
                    2,
                    crate::RuntimeQuestItemState {
                        flags: 0x4,
                        num_steps: 5,
                        cur_step: 3,
                    },
                )]),
            },
        }],
        ..PersistentRpgState::default()
    };
    let mut host = crate::RuntimeCodexHost::new(Default::default());

    host.share_quest_log(&persistent.quest_log());

    let quests = host.logged_quests();
    assert_eq!(quests.len(), 1);
    assert_eq!(quests[0].name, "anezka1");
    assert_eq!(quests[0].state.flags, 0x5);
    assert_eq!(quests[0].state.items[&2].num_steps, 5);
    assert_eq!(quests[0].state.items[&2].cur_step, 3);
}
