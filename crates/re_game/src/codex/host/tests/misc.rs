//! Tests: remaining host helpers.

use super::*;

#[test]
pub(crate) fn type_one_resource_delta_clamps_to_pool_size() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_blood_instant none 0 none 1 6 5 0x40 0 0 0 25 25 25 25 25 25\n",
    ));
    host.register_string(150, "ef_blood_instant");
    host.seed_actor_base_stat_bits(22, 6, 50.0f32.to_bits());
    host.seed_actor_base_stat_bits(22, 16, 60.0f32.to_bits());

    host.seed_actor_effect(22, 1, Some(150), 1, 0, 0, 0);
    assert_eq!(f32::from_bits(host.actor_base_stat_bits(22, 6)), 60.0);
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 6)), 60.0);
    host.seed_actor_effect_removed(22, 1, None);
    assert_eq!(f32::from_bits(host.actor_base_stat_bits(22, 6)), 60.0);
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 6)), 60.0);
}

#[test]
pub(crate) fn sequence_portal_location_matches_location_validation_and_getter() {
    let mut host = RuntimeCodexHost::new(test_catalog(vec![
        test_native_method(0, "CodexSequence", "GetPortalLocation", "()I", true),
        test_native_method(1, "CodexSequence", "SetPortalLocation", "(II)Z", true),
    ]));
    host.set_sequence_location_name(0, "Haven");
    host.set_sequence_location_name(1, "Dungeon");

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "SetPortalLocation",
            descriptor: "(II)Z",
            static_method: true,
            args: &[CodexHostValue::Int(7), CodexHostValue::Int(3)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert!(host.chronicle.get().portal.is_none());

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "SetPortalLocation",
            descriptor: "(II)Z",
            static_method: true,
            args: &[CodexHostValue::Int(1), CodexHostValue::Int(7)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.chronicle.get().portal, Some((1, 7)));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "GetPortalLocation",
            descriptor: "()I",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::SequenceSetPortalLocation {
            location: 1,
            entrance: 7,
        })
    ));
}

#[test]
pub(crate) fn sequence_save_game_asks_for_the_save_screen() {
    let mut host = RuntimeCodexHost::new(test_catalog(vec![test_native_method(
        0,
        "CodexSequence",
        "SaveGame",
        "()V",
        true,
    )]));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "SaveGame",
            descriptor: "()V",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::SequenceSaveGame)
    ));
}

#[test]
pub(crate) fn sequence_vault_asks_for_the_vault_screen() {
    let mut host = RuntimeCodexHost::new(test_catalog(vec![test_native_method(
        0,
        "CodexSequence",
        "Vault",
        "(I)V",
        true,
    )]));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "Vault",
            descriptor: "(I)V",
            static_method: true,
            args: &[CodexHostValue::Int(9999000)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::SequenceVault {
            client_guid: 9999000
        })
    ));
}

#[test]
fn a_thing_is_made_where_a_script_wants_it() {
    let mut host = RuntimeCodexHost::new(test_catalog(Vec::new()));
    host.register_string(7, "szlachta");
    host.register_string(8, "nobody");
    host.seed_thing_template_defaults("Szlachta", ThingTemplateMetadata::default());
    let there = CodexHostValue::FloatArray3Handle(3, [1.0f32, 2.0, 3.0].map(f32::to_bits));
    let make = |host: &mut RuntimeCodexHost, template: u32| {
        let world = CodexHostValue::Int(0);
        host.world_create_thing(&[world, CodexHostValue::Object(template), there, there])
    };
    let CodexNativeOutcome::Returned(CodexHostValue::Int(guid)) = make(&mut host, 7) else {
        panic!("nothing made");
    };
    assert_ne!(guid, 0);
    assert_eq!(host.thing_template_name(guid), Some("szlachta"));
    assert!(host.world_commands().iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ThingSetPosition { thing_guid, position_bits: Some(at), .. }
            if *thing_guid == guid && f32::from_bits(at[1]) == 2.0
    )));
    let none = CodexNativeOutcome::Returned(CodexHostValue::Int(0));
    assert_eq!(make(&mut host, 8), none);
}

#[test]
fn scripts_can_tell_players_from_other_things() {
    let mut host = RuntimeCodexHost::new(test_catalog(Vec::new()));
    host.register_thing_kind(5, RuntimeThingKind::Player);
    host.register_thing_kind(6, RuntimeThingKind::Prop);
    let numbers = [5, 6, 7].map(|guid| host.thing_type_number(guid));
    assert_eq!(numbers, [Some(7), Some(2), None]);
}
