//! Tests: party, player and teleporter host methods.

use super::*;

#[test]
pub(crate) fn player_methods_track_state_contracts() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(10, RuntimeThingKind::Player);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "GetCurrentPlayer",
            descriptor: "()I",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(10))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "GetNumPartyPlayers",
            descriptor: "()I",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "GetPartyPlayer",
            descriptor: "(I)I",
            static_method: true,
            args: &[CodexHostValue::Int(0)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(10))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "GetMaxMPPlayers",
            descriptor: "()I",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "GetMPPlayer",
            descriptor: "(I)I",
            static_method: true,
            args: &[CodexHostValue::Int(0)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "SetPlayerName",
            descriptor: "(Ljava/lang/String;)Z",
            static_method: false,
            args: &[CodexHostValue::Object(10), CodexHostValue::Object(700)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "GetPlayerName",
            descriptor: "()Ljava/lang/String;",
            static_method: false,
            args: &[CodexHostValue::Object(10)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Object(700))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "AwardPlayerExperience",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(10), CodexHostValue::Int(-25)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::PlayerAwardExperience {
            player_guid: 10,
            xp: 25,
        })
    ));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "GetPlayerGroupLevel",
            descriptor: "(Ljava/lang/String;)I",
            static_method: false,
            args: &[CodexHostValue::Object(10), CodexHostValue::Object(701)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "SetPlayerGroupLevel",
            descriptor: "(Ljava/lang/String;I)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(10),
                CodexHostValue::Object(701),
                CodexHostValue::Int(3),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "SetPlayerGroupLevel",
            descriptor: "(Ljava/lang/String;I)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(10),
                CodexHostValue::Object(701),
                CodexHostValue::Int(4),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(3))
    );

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "GetPlayerDisciplineState",
            descriptor: "(Ljava/lang/String;)Z",
            static_method: false,
            args: &[CodexHostValue::Object(10), CodexHostValue::Object(702)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "SetPlayerDisciplineState",
            descriptor: "(Ljava/lang/String;Z)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(10),
                CodexHostValue::Object(702),
                CodexHostValue::Boolean(true),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "SetPlayerDisciplineState",
            descriptor: "(Ljava/lang/String;Z)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(10),
                CodexHostValue::Object(702),
                CodexHostValue::Boolean(false),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "GetPlayerDisciplineReloadTime",
            descriptor: "(I)I",
            static_method: false,
            args: &[CodexHostValue::Object(10), CodexHostValue::Int(4)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(-1))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "GetPlayerDisciplineReloadTime",
            descriptor: "(I)I",
            static_method: false,
            args: &[CodexHostValue::Object(10), CodexHostValue::Int(5)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(-1))
    );

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "AddToParty",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(11)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.party_player_count(), 2);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "RemoveFromParty",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(10)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "GetPartyPlayer",
            descriptor: "(I)I",
            static_method: true,
            args: &[CodexHostValue::Int(0)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(11))
    );
}

#[test]
pub(crate) fn player_head_model_requires_player_and_existing_head_block() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(10, RuntimeThingKind::Player);
    host.register_thing_kind(11, RuntimeThingKind::Actor);
    let call = |host: &mut RuntimeCodexHost, guid| {
        host.player_set_head_model(&[CodexHostValue::Object(guid), CodexHostValue::Object(700)])
    };

    assert_eq!(
        call(&mut host, 10),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    host.seed_player_head_model_present(10);
    assert_eq!(
        call(&mut host, 10),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::PlayerSetHeadModel {
            player_guid: 10,
            head_model_name: Some(700),
        })
    ));
    host.seed_player_head_model_present(11);
    assert_eq!(
        call(&mut host, 11),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
}

#[test]
pub(crate) fn sequence_teleporter_methods_create_linked_endpoints_and_activate_by_player() {
    let mut host = RuntimeCodexHost::new(test_catalog(vec![
        test_native_method(
            0,
            "CodexSequence",
            "CreateTeleporter",
            "(ILjava/lang/String;Ljava/lang/String;II)Z",
            true,
        ),
        test_native_method(1, "CodexSequence", "ActivateTeleporter", "(II)Z", true),
    ]));
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.register_thing_kind(23, RuntimeThingKind::Player);
    host.set_sequence_current_location(7);
    host.chronicle.change(|state| state.portal = Some((1, 9)));
    host.seed_thing_template_defaults(
        "tele_in",
        ThingTemplateMetadata {
            thing_type: Some(2),
            ..ThingTemplateMetadata::default()
        },
    );
    host.seed_thing_template_defaults(
        "tele_out",
        ThingTemplateMetadata {
            thing_type: Some(2),
            ..ThingTemplateMetadata::default()
        },
    );
    let in_template = host.intern_host_string("tele_in");
    let out_template = host.intern_host_string("tele_out");

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "CreateTeleporter",
            descriptor: "(ILjava/lang/String;Ljava/lang/String;II)Z",
            static_method: true,
            args: &[
                CodexHostValue::Int(22),
                CodexHostValue::Object(in_template),
                CodexHostValue::Object(out_template),
                CodexHostValue::Int(5000),
                CodexHostValue::Int(3),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    let (in_guid, out_guid) = match host.world_commands().last() {
        Some(RuntimeWorldCommand::SequenceCreateTeleporter {
            creator_guid: 22,
            in_guid,
            out_guid,
            in_location: 1,
            out_location: 7,
            portal_entrance: 9,
            expire_time: 5000,
            flags: 3,
        }) => (*in_guid, *out_guid),
        other => panic!("unexpected teleporter command: {other:?}"),
    };
    assert_eq!(
        host.thing_kinds_by_guid.get(&in_guid),
        Some(&RuntimeThingKind::Prop)
    );
    assert_eq!(
        host.thing_kinds_by_guid.get(&out_guid),
        Some(&RuntimeThingKind::Prop)
    );

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "ActivateTeleporter",
            descriptor: "(II)Z",
            static_method: true,
            args: &[CodexHostValue::Int(in_guid), CodexHostValue::Int(23)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::SequenceActivateTeleporter {
            teleporter_guid,
            paired_guid,
            destination_location: 7,
            direction: false,
            player_guid: 23,
        }) if *teleporter_guid == in_guid && *paired_guid == out_guid
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "ActivateTeleporter",
            descriptor: "(II)Z",
            static_method: true,
            args: &[CodexHostValue::Int(out_guid), CodexHostValue::Int(23)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::SequenceActivateTeleporter {
            teleporter_guid,
            paired_guid,
            destination_location: 1,
            direction: true,
            player_guid: 23,
        }) if *teleporter_guid == out_guid && *paired_guid == in_guid
    ));
    assert_eq!(
        host.sequence_activate_teleporter(&[CodexHostValue::Int(999), CodexHostValue::Int(23)]),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
}

#[test]
pub(crate) fn seeded_teleporter_endpoint_survives_scene_host_reconstruction() {
    let mut host = RuntimeCodexHost::new(test_catalog(vec![test_native_method(
        0,
        "CodexSequence",
        "ActivateTeleporter",
        "(II)Z",
        true,
    )]));
    host.register_thing_kind(23, RuntimeThingKind::Player);
    host.seed_sequence_teleporter_endpoint(100, 22, 101, 7, false, 5000, 3);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "ActivateTeleporter",
            descriptor: "(II)Z",
            static_method: true,
            args: &[CodexHostValue::Int(100), CodexHostValue::Int(23)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::SequenceActivateTeleporter {
            teleporter_guid: 100,
            paired_guid: 101,
            destination_location: 7,
            direction: false,
            player_guid: 23,
        })
    ));
}

#[test]
pub(crate) fn teleporter_round_trip_consumes_unprotected_slot() {
    let mut host = RuntimeCodexHost::new(test_catalog(vec![test_native_method(
        0,
        "CodexSequence",
        "ActivateTeleporter",
        "(II)Z",
        true,
    )]));
    host.register_thing_kind(23, RuntimeThingKind::Player);
    host.seed_sequence_teleporter_endpoint(100, 22, 101, 7, false, 0, 0);
    host.seed_sequence_teleporter_endpoint(101, 22, 100, 1, true, 0, 0);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "ActivateTeleporter",
            descriptor: "(II)Z",
            static_method: true,
            args: &[CodexHostValue::Int(100), CodexHostValue::Int(23)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().iter().rev().nth(1),
        Some(RuntimeWorldCommand::ThingRemove { thing_guid: 100 })
    ));
    assert_eq!(
        host.teleporters_by_endpoint
            .get(&101)
            .map(|state| state.flags),
        Some(0x100)
    );

    let before_finish = host.world_commands().len();
    assert!(host.finish_sequence_teleporter_arrival(101, false));
    assert!(matches!(
        host.world_commands().get(before_finish),
        Some(RuntimeWorldCommand::ThingRemove { thing_guid: 101 })
    ));
    assert!(matches!(
        host.world_commands().get(before_finish + 1),
        Some(RuntimeWorldCommand::SequenceClearTeleporter {
            endpoint_guid: 101,
            paired_guid: 100,
        })
    ));
    assert!(host.teleporters_by_endpoint.is_empty());
}

#[test]
pub(crate) fn teleporter_flag_one_preserves_round_trip_slot() {
    let mut host = RuntimeCodexHost::new(test_catalog(vec![test_native_method(
        0,
        "CodexSequence",
        "ActivateTeleporter",
        "(II)Z",
        true,
    )]));
    host.register_thing_kind(23, RuntimeThingKind::Player);
    host.seed_sequence_teleporter_endpoint(100, 22, 101, 7, false, 0, 1);
    host.seed_sequence_teleporter_endpoint(101, 22, 100, 1, true, 0, 1);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "ActivateTeleporter",
            descriptor: "(II)Z",
            static_method: true,
            args: &[CodexHostValue::Int(100), CodexHostValue::Int(23)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(!host.world_commands().iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ThingRemove { thing_guid: 100 }
    )));
    let before_finish = host.world_commands().len();
    assert!(host.finish_sequence_teleporter_arrival(101, false));
    assert_eq!(host.world_commands().len(), before_finish);
    assert_eq!(host.teleporters_by_endpoint.len(), 2);
    assert_eq!(
        host.teleporters_by_endpoint
            .get(&100)
            .map(|state| state.flags),
        Some(0x101)
    );
    assert_eq!(
        host.teleporters_by_endpoint
            .get(&101)
            .map(|state| state.flags),
        Some(0x101)
    );
}

#[test]
pub(crate) fn teleporter_create_replaces_unprotected_creator_slot() {
    let mut host = RuntimeCodexHost::new(test_catalog(vec![test_native_method(
        0,
        "CodexSequence",
        "CreateTeleporter",
        "(ILjava/lang/String;Ljava/lang/String;II)Z",
        true,
    )]));
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.set_sequence_current_location(7);
    host.chronicle.change(|state| state.portal = Some((1, 9)));
    for name in ["tele_in", "tele_out"] {
        host.seed_thing_template_defaults(
            name,
            ThingTemplateMetadata {
                thing_type: Some(2),
                ..ThingTemplateMetadata::default()
            },
        );
    }
    host.seed_sequence_teleporter_endpoint(100, 22, 101, 7, false, 0, 0);
    host.seed_sequence_teleporter_endpoint(101, 22, 100, 1, true, 0, 0);
    let in_template = host.intern_host_string("tele_in");
    let out_template = host.intern_host_string("tele_out");

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "CreateTeleporter",
            descriptor: "(ILjava/lang/String;Ljava/lang/String;II)Z",
            static_method: true,
            args: &[
                CodexHostValue::Int(22),
                CodexHostValue::Object(in_template),
                CodexHostValue::Object(out_template),
                CodexHostValue::Int(0),
                CodexHostValue::Int(0),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(host.world_commands().iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ThingRemove { thing_guid: 100 }
    )));
    assert!(host.world_commands().iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ThingRemove { thing_guid: 101 }
    )));
    assert!(host.world_commands().iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::SequenceClearTeleporter {
            endpoint_guid: 100,
            paired_guid: 101,
        }
    )));
    assert_eq!(host.teleporters_by_endpoint.len(), 2);
    assert!(!host.teleporters_by_endpoint.contains_key(&100));
    assert!(!host.teleporters_by_endpoint.contains_key(&101));
}

#[test]
pub(crate) fn teleporter_create_fails_when_creator_slot_has_bit_one() {
    let mut host = RuntimeCodexHost::new(test_catalog(vec![test_native_method(
        0,
        "CodexSequence",
        "CreateTeleporter",
        "(ILjava/lang/String;Ljava/lang/String;II)Z",
        true,
    )]));
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    for name in ["tele_in", "tele_out"] {
        host.seed_thing_template_defaults(
            name,
            ThingTemplateMetadata {
                thing_type: Some(2),
                ..ThingTemplateMetadata::default()
            },
        );
    }
    host.seed_sequence_teleporter_endpoint(100, 22, 101, 7, false, 0, 1);
    host.seed_sequence_teleporter_endpoint(101, 22, 100, 1, true, 0, 1);
    let in_template = host.intern_host_string("tele_in");
    let out_template = host.intern_host_string("tele_out");
    let before = host.world_commands().len();

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "CreateTeleporter",
            descriptor: "(ILjava/lang/String;Ljava/lang/String;II)Z",
            static_method: true,
            args: &[
                CodexHostValue::Int(22),
                CodexHostValue::Object(in_template),
                CodexHostValue::Object(out_template),
                CodexHostValue::Int(0),
                CodexHostValue::Int(0),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(host.world_commands().len(), before);
    assert_eq!(host.teleporters_by_endpoint.len(), 2);
    assert!(host.teleporters_by_endpoint.contains_key(&100));
    assert!(host.teleporters_by_endpoint.contains_key(&101));
}

#[test]
pub(crate) fn teleporter_create_replaces_other_party_players_slot() {
    let mut host = RuntimeCodexHost::new(test_catalog(vec![test_native_method(
        0,
        "CodexSequence",
        "CreateTeleporter",
        "(ILjava/lang/String;Ljava/lang/String;II)Z",
        true,
    )]));
    for guid in [22, 23] {
        host.register_thing_kind(guid, RuntimeThingKind::Player);
    }
    host.party_roster_explicit = true;
    host.party_player_guids = vec![22, 23];
    host.set_sequence_current_location(7);
    host.chronicle.change(|state| state.portal = Some((1, 9)));
    for name in ["tele_in", "tele_out"] {
        host.seed_thing_template_defaults(
            name,
            ThingTemplateMetadata {
                thing_type: Some(2),
                ..ThingTemplateMetadata::default()
            },
        );
    }
    host.seed_sequence_teleporter_endpoint(100, 22, 101, 7, false, 4321, 0);
    host.seed_sequence_teleporter_endpoint(101, 22, 100, 1, true, 4321, 0);
    let in_template = host.intern_host_string("tele_in");
    let out_template = host.intern_host_string("tele_out");

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "CreateTeleporter",
            descriptor: "(ILjava/lang/String;Ljava/lang/String;II)Z",
            static_method: true,
            args: &[
                CodexHostValue::Int(23),
                CodexHostValue::Object(in_template),
                CodexHostValue::Object(out_template),
                CodexHostValue::Int(9999),
                CodexHostValue::Int(0),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(host.world_commands().iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::SequenceClearTeleporter {
            endpoint_guid: 100,
            paired_guid: 101,
        }
    )));
    assert!(!host.teleporters_by_endpoint.contains_key(&100));
    assert!(!host.teleporters_by_endpoint.contains_key(&101));
    assert!(
        host.teleporters_by_endpoint
            .values()
            .all(|state| state.creator_guid == 23)
    );
}

#[test]
pub(crate) fn teleporter_create_does_not_share_nonparty_player_slot() {
    let mut host = RuntimeCodexHost::new(test_catalog(vec![test_native_method(
        0,
        "CodexSequence",
        "CreateTeleporter",
        "(ILjava/lang/String;Ljava/lang/String;II)Z",
        true,
    )]));
    for guid in [22, 23] {
        host.register_thing_kind(guid, RuntimeThingKind::Player);
    }
    host.party_roster_explicit = true;
    host.party_player_guids = vec![23];
    host.set_sequence_current_location(7);
    host.chronicle.change(|state| state.portal = Some((1, 9)));
    for name in ["tele_in", "tele_out"] {
        host.seed_thing_template_defaults(
            name,
            ThingTemplateMetadata {
                thing_type: Some(2),
                ..ThingTemplateMetadata::default()
            },
        );
    }
    host.seed_sequence_teleporter_endpoint(100, 22, 101, 7, false, 1, 0);
    host.seed_sequence_teleporter_endpoint(101, 22, 100, 1, true, 1, 0);
    let in_template = host.intern_host_string("tele_in");
    let out_template = host.intern_host_string("tele_out");

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "CreateTeleporter",
            descriptor: "(ILjava/lang/String;Ljava/lang/String;II)Z",
            static_method: true,
            args: &[
                CodexHostValue::Int(23),
                CodexHostValue::Object(in_template),
                CodexHostValue::Object(out_template),
                CodexHostValue::Int(2),
                CodexHostValue::Int(0),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(host.teleporters_by_endpoint.contains_key(&100));
    assert!(host.teleporters_by_endpoint.contains_key(&101));
    assert_eq!(host.teleporters_by_endpoint.len(), 4);
}
