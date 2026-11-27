//! Tests: quest state.

use super::*;

#[test]
pub(crate) fn persistent_rpg_state_restores_quest_progress_into_new_scene_host() {
    let persistent = PersistentRpgState {
        quests: vec![PersistentQuestRpgState {
            name: "Anezka1".to_owned(),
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

    persistent.seed_host_for_present_players(&mut host, &BTreeMap::new());

    let quests = host.quest_named_states();
    assert_eq!(quests.len(), 1);
    assert_eq!(quests[0].0, "Anezka1");
    assert_eq!(quests[0].2.flags, 0x5);
    assert_eq!(quests[0].2.items[&2].num_steps, 5);
    assert_eq!(quests[0].2.items[&2].cur_step, 3);
}
