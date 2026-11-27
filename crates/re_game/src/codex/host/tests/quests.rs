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
    let load_args = [CodexHostValue::Object(10)];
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
    assert_eq!(host.quest_flags(quest_guid), Some(0x03));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexQuest",
            method_name: "ClearFlags",
            descriptor: "(I)I",
            static_method: false,
            args: &[quest_ref, CodexHostValue::Int(0x01)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x03))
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
    let entries = host.quest_named_states();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].0, "FirstQuest");
    assert_eq!(entries[0].1, guid);
    assert_eq!(entries[0].2.items[&0].flags, 0x1);
    assert_eq!(entries[0].2.items[&0].num_steps, 3);
    assert_eq!(entries[0].2.items[&1].flags, 0x2);
    assert_eq!(entries[0].2.items[&1].num_steps, 1);
}
