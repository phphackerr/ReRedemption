//! Tests: quest host methods.

use super::*;

pub(crate) fn quest_test_catalog() -> CodexNativeCatalog {
    test_catalog(vec![
        test_native_method(0, "CodexQuest", "Load", "(Ljava/lang/String;)I", true),
        test_native_method(1, "CodexQuest", "GetFlags", "()I", false),
        test_native_method(2, "CodexQuest", "SetFlags", "(I)I", false),
        test_native_method(3, "CodexQuest", "ClearFlags", "(I)I", false),
    ])
}

#[test]
pub(crate) fn runtime_dispatch_tracks_quest_flags() {
    let mut host = RuntimeCodexHost::new(quest_test_catalog());
    host.seed_quest_definition("tracked", QuestDefinition::default());
    let load_args = [CodexHostValue::Object(host.intern_host_string("Tracked"))];
    let CodexNativeOutcome::Returned(CodexHostValue::Int(quest_guid)) =
        host.call_native(CodexNativeCall {
            class_name: "CodexQuest",
            method_name: "Load",
            descriptor: "(Ljava/lang/String;)I",
            static_method: true,
            args: &load_args,
        })
    else {
        panic!("quest load failed");
    };
    let quest_ref = CodexHostValue::Object(quest_guid as u32);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexQuest",
            method_name: "SetFlags",
            descriptor: "(I)I",
            static_method: false,
            args: &[quest_ref, CodexHostValue::Int(0x03)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(host.quest_flags(quest_guid), Some(0x07));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexQuest",
            method_name: "ClearFlags",
            descriptor: "(I)I",
            static_method: false,
            args: &[quest_ref, CodexHostValue::Int(0x01)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x07))
    );
    assert_eq!(host.quest_flags(quest_guid), Some(0x02));
}

#[test]
pub(crate) fn runtime_quest_load_seeds_authored_flags_steps_and_order() {
    let mut host = RuntimeCodexHost::new(quest_test_catalog());
    host.seed_quest_definition(
        "firstquest",
        QuestDefinition {
            item_count: 2,
            flags: 0x4,
            text_key: "QUEST_FIRST".to_owned(),
            detail_key: "QUEST_FIRST_L".to_owned(),
            icon_template: "questIcon".to_owned(),
            value: 0,
            items: vec![
                re_formats::QuestItemDefinition {
                    num_steps: 3,
                    flags: 0x1,
                    text_key: "ITEM_ONE".to_owned(),
                    detail_key: "ITEM_ONE_L".to_owned(),
                    icon_template: "itemIcon".to_owned(),
                    value: 0,
                },
                re_formats::QuestItemDefinition {
                    num_steps: 1,
                    flags: 0x2,
                    text_key: "ITEM_TWO".to_owned(),
                    detail_key: "ITEM_TWO_L".to_owned(),
                    icon_template: "-".to_owned(),
                    value: 0,
                },
            ],
        },
    );
    let name_handle = host.intern_host_string("FirstQuest");
    let CodexNativeOutcome::Returned(CodexHostValue::Int(guid)) =
        host.call_native(CodexNativeCall {
            class_name: "CodexQuest",
            method_name: "Load",
            descriptor: "(Ljava/lang/String;)I",
            static_method: true,
            args: &[CodexHostValue::Object(name_handle)],
        })
    else {
        panic!("quest load failed");
    };

    assert_eq!(host.quest_flags(guid), Some(0x4));
    let entries = host.logged_quests();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "firstquest");
    assert_eq!(entries[0].state.items[&0].flags, 0x1);
    assert_eq!(entries[0].state.items[&0].num_steps, 3);
    assert_eq!(entries[0].state.items[&1].flags, 0x2);
    assert_eq!(entries[0].state.items[&1].num_steps, 1);
}

fn load_quest(host: &mut RuntimeCodexHost, name: &str) -> i32 {
    let name = CodexHostValue::Object(host.intern_host_string(name));
    match host.quest_load(&[name]) {
        CodexNativeOutcome::Returned(CodexHostValue::Int(guid)) => guid,
        other => panic!("quest load gave {other:?}"),
    }
}

fn quest_changes_told(host: &RuntimeCodexHost) -> usize {
    host.console_print_events()
        .iter()
        .filter(|event| event.operation == crate::ConsoleOperation::QuestsChanged)
        .inspect(|event| {
            let message = event.message.and_then(|handle| host.string_value(handle));
            assert_eq!(message, Some("UI_QUESTCHANGED"));
        })
        .count()
}

#[test]
pub(crate) fn a_completed_quest_shows_its_icon_and_gives_experience_once() {
    let mut host = RuntimeCodexHost::new(quest_test_catalog());
    host.seed_quest_definition(
        "mines",
        QuestDefinition {
            value: 1200,
            ..Default::default()
        },
    );
    let guid = load_quest(&mut host, "Mines");
    assert_eq!(quest_changes_told(&host), 1);
    let complete = [CodexHostValue::Object(guid as u32), CodexHostValue::Int(1)];
    host.quest_set_flags(&complete);
    host.quest_set_flags(&complete);
    assert_eq!(host.quest_flags(guid), Some(0x5));
    assert_eq!(quest_changes_told(&host), 2);
    let awards = host
        .world_commands
        .iter()
        .filter(|command| {
            matches!(
                command,
                RuntimeWorldCommand::PlayerAwardPartyExperience { xp: 1200 }
            )
        })
        .count();
    assert_eq!(awards, 1);
    host.quest_clear_flags(&complete);
    assert_eq!(host.quest_flags(guid), Some(0));
}

#[test]
pub(crate) fn scripts_share_one_quest_log() {
    let mut first = RuntimeCodexHost::new(quest_test_catalog());
    first.seed_quest_definition("codes", QuestDefinition::default());
    let mut second = first.clone();
    let log = QuestLog::default();
    first.share_quest_log(&log);
    second.share_quest_log(&log);

    let guid = load_quest(&mut first, "Codes.nqd");
    assert_eq!(load_quest(&mut second, "codes.NQD"), guid);
    assert_eq!(quest_changes_told(&second), 0);
    second.quest_set_flags(&[CodexHostValue::Object(guid as u32), CodexHostValue::Int(1)]);
    assert_eq!(first.quest_flags(guid), Some(0x5));
    assert_eq!(load_quest(&mut first, "Unknown"), -1);
    assert_eq!(first.logged_quests().len(), 1);
}
