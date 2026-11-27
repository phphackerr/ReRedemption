//! Tests: discipline host methods.

use super::*;

#[test]
pub(crate) fn discipline_resource_metadata_uses_archetype_stats_and_bloodcost_effect() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    let table = re_formats::parse_ndd(
        b"TestDisc DGRP_Test icon DisciplineTest - 0x01 0 0.0 9999.0 0.0 0 100 10 10 10 10 10 1000 1000 1000 1000 1000 - - - - - -\n",
    );
    let definition = table.definitions.first().expect("discipline");

    host.seed_actor_archetype(22, 0);
    host.seed_actor_base_stat_bits(22, 6, 15.0f32.to_bits());
    let (stat, cost_bits, sufficient) = host.actor_discipline_resource_metadata(22, 0, definition);
    assert_eq!(stat, 6);
    assert_eq!(f32::from_bits(cost_bits), 10.0);
    assert_eq!(sufficient, Some(true));

    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_cost_double none 0 none 31 0 6 0x0 0 0 0 2 2 2 2 2 2\n",
    ));
    host.register_string(110, "ef_cost_double");
    host.seed_actor_effect(22, 1, Some(110), 1, 0, 0, 0);
    let (stat, cost_bits, sufficient) = host.actor_discipline_resource_metadata(22, 0, definition);
    assert_eq!(stat, 6);
    assert_eq!(f32::from_bits(cost_bits), 20.0);
    assert_eq!(sufficient, Some(false));

    host.seed_actor_archetype(22, 2);
    host.seed_actor_base_stat_bits(22, 0x11, 25.0f32.to_bits());
    host.seed_actor_base_stat_bits(22, 0x12, 25.0f32.to_bits());
    let (stat, cost_bits, sufficient) = host.actor_discipline_resource_metadata(22, 0, definition);
    assert_eq!(stat, 0x11);
    assert_eq!(f32::from_bits(cost_bits), 20.0);
    assert_eq!(sufficient, Some(true));
    let (old_bits, new_bits) = host
        .consume_actor_resource(22, stat, cost_bits)
        .expect("consume mana");
    assert_eq!(f32::from_bits(old_bits), 25.0);
    assert_eq!(f32::from_bits(new_bits), 5.0);
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 0x11)), 5.0);
}

#[test]
pub(crate) fn player_discipline_reload_time_uses_selected_slot_definition() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_discipline_definitions(re_formats::parse_ndd(
        b"Fireball DGRP_Fire fireIcon DisciplineFireball - 0x4028 10 0.0 1000.0 0.0 2 500 10 10 10 5 5 1000 900 800 700 600 4 35 - - - -\nFirestorm DGRP_Fire fireIcon DisciplineFirestorm - 0x02 10 0.0 1000.0 0.0 1 500 10 10 10 5 5 1500 1400 1300 1200 1100 - - - - - -\n",
    ));
    host.register_string(100, "Fireball");
    host.register_string(101, "Firestorm");
    host.register_thing_kind(22, RuntimeThingKind::Player);
    host.actor_discipline_levels_by_guid
        .insert((22, Some(100)), 3);
    host.actor_discipline_levels_by_guid
        .insert((22, Some(101)), 2);
    host.actor_discipline_slots_by_guid
        .insert((22, Some(100)), 0);
    host.actor_discipline_slots_by_guid
        .insert((22, Some(101)), 1);

    let reload = |host: &mut RuntimeCodexHost, level| {
        host.call_native(CodexNativeCall {
            class_name: "CodexPlayer",
            method_name: "GetPlayerDisciplineReloadTime",
            descriptor: "(I)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(level)],
        })
    };

    assert_eq!(
        reload(&mut host, 2),
        CodexNativeOutcome::Returned(CodexHostValue::Int(800))
    );
    assert!(host.select_actor_discipline_name(22, "firestorm"));
    assert_eq!(
        reload(&mut host, 2),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1300))
    );
    assert!(host.select_actor_discipline_name(22, "FIREBALL"));
    assert_eq!(
        reload(&mut host, 2),
        CodexNativeOutcome::Returned(CodexHostValue::Int(800))
    );
    assert!(host.select_actor_discipline_slot(22, 1));
    assert_eq!(
        reload(&mut host, 2),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1300))
    );
    assert!(!host.select_actor_discipline_slot(22, 5));
    assert_eq!(
        reload(&mut host, 5),
        CodexNativeOutcome::Returned(CodexHostValue::Int(-1))
    );

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "SetActorDisciplineLevel",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(101),
                CodexHostValue::Int(-1),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        reload(&mut host, 2),
        CodexNativeOutcome::Returned(CodexHostValue::Int(-1))
    );
}

#[test]
pub(crate) fn actor_action_cast_matches_wrapper_validation_and_metadata() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_discipline_definitions(re_formats::parse_ndd(
        b"Fireball DGRP_Fire fireIcon DisciplineFireball - 0x4028 10 0.0 1000.0 0.0 2 500 10 10 10 5 5 1000 900 800 700 600 4 35 - - - -\n",
    ));
    host.register_string(100, "Fireball");
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.register_thing_kind(33, RuntimeThingKind::Player);
    host.actor_discipline_levels_by_guid
        .insert((22, Some(100)), 3);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorActionCast",
            descriptor: "(ILjava/lang/String;)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Int(33),
                CodexHostValue::Object(100),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorActionCast {
            actor_guid: 22,
            target_guid: 33,
            source_item_guid: 0,
            discipline_name: Some(100),
            level: 3,
            flags: 0x4028,
            cast_motion_mode: 147,
            max_distance_bits: 0x447A_0000,
            resource_stat: 6,
            resource_cost_bits: 0x40A0_0000,
            resource_sufficient: Some(false),
            recast_time_ms: 700,
        })
    ));

    host.register_thing_kind(44, RuntimeThingKind::Weapon);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorActionCast",
            descriptor: "(ILjava/lang/String;)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Int(44),
                CodexHostValue::Object(100),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
}

#[test]
pub(crate) fn seeded_ai_discipline_name_resolves_owned_type_metadata() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_discipline_definitions(re_formats::parse_ndd(
        b"MindBolt DGRP_Test boltIcon DisciplineMindBolt - 0x08 6 0.0 500.0 0.0 2 500 10 10 10 5 5 1200 1100 1000 900 800 - - - - - -\n",
    ));
    let handle = host
        .seed_actor_discipline_name(22, "MindBolt", 2, None)
        .expect("seeded discipline handle");
    let metadata = host
        .actor_owned_discipline_cast_metadata_of_type(22, 6)
        .expect("type-6 metadata");

    assert_eq!(metadata.discipline_name, handle);
    assert_eq!(metadata.level, 2);
    assert_eq!(metadata.flags, 0x08);
    assert_eq!(metadata.motion_mode, 0x93);
    assert_eq!(f32::from_bits(metadata.max_distance_bits), 500.0);
    assert_eq!(metadata.recast_time_ms, 1000);
    assert!(
        host.actor_owned_discipline_cast_metadata_of_type(22, 7)
            .is_none()
    );
    assert!(host.select_actor_discipline_name(22, "mindbolt"));
}

#[test]
pub(crate) fn selected_actor_discipline_target_reuses_cast_command_path() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_discipline_definitions(re_formats::parse_ndd(
        b"Fireball DGRP_Fire fireIcon DisciplineFireball - 0x40a8 10 0.0 1000.0 0.0 2 500 10 10 10 5 5 1000 900 800 700 600 4 35 - - - -\n",
    ));
    host.register_string(100, "Fireball");
    host.register_thing_kind(22, RuntimeThingKind::Player);
    host.register_thing_kind(33, RuntimeThingKind::Actor);
    host.actor_discipline_levels_by_guid
        .insert((22, Some(100)), 3);
    host.actor_discipline_slots_by_guid
        .insert((22, Some(100)), 0);

    assert!(host.actor_action_cast_selected_target(22, 33));
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorActionCast {
            actor_guid: 22,
            target_guid: 33,
            discipline_name: Some(100),
            level: 3,
            flags: 0x40a8,
            ..
        })
    ));
}

#[test]
pub(crate) fn selected_area_discipline_position_reuses_cast_pos_command_path() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_discipline_definitions(re_formats::parse_ndd(
        b"Firestorm DGRP_Fire fireIcon DisciplineFirestorm - 0x02 10 0.0 1000.0 0.0 1 500 10 10 10 5 5 1000 900 800 700 600 - - - - - -\n",
    ));
    host.register_string(101, "Firestorm");
    host.register_thing_kind(22, RuntimeThingKind::Player);
    host.actor_discipline_levels_by_guid
        .insert((22, Some(101)), 2);
    host.actor_discipline_slots_by_guid
        .insert((22, Some(101)), 0);
    let position = [10.0f32.to_bits(), 20.0f32.to_bits(), 30.0f32.to_bits()];

    assert!(host.actor_action_cast_selected_position(22, position));
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorActionCastPos {
            actor_guid: 22,
            position_array: None,
            position_bits: Some(bits),
            discipline_name: Some(101),
            level: 2,
            ..
        }) if *bits == position
    ));
}

#[test]
pub(crate) fn actor_action_cast_pos_matches_wrapper_metadata() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_discipline_definitions(re_formats::parse_ndd(
        b"Firestorm DGRP_Fire fireIcon DisciplineFirestorm - 0x02 10 0.0 1000.0 0.0 1 500 10 10 10 5 5 1000 900 800 700 600 - - - - - -\n",
    ));
    host.register_string(101, "Firestorm");
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.actor_discipline_levels_by_guid
        .insert((22, Some(101)), 2);
    let position = [10.0f32.to_bits(), 20.0f32.to_bits(), 30.0f32.to_bits()];

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorActionCastPos",
            descriptor: "([FLjava/lang/String;)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatArray3Handle(77, position),
                CodexHostValue::Object(101),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorActionCastPos {
            actor_guid: 22,
            position_array: Some(77),
            position_bits: Some(bits),
            discipline_name: Some(101),
            level: 2,
            flags: 0x02,
            cast_motion_mode: 146,
            max_distance_bits: 0x447A_0000,
            resource_stat: 6,
            resource_cost_bits: 0x4120_0000,
            resource_sufficient: Some(false),
            recast_time_ms: 800,
        }) if *bits == position
    ));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorActionCastPos",
            descriptor: "([FLjava/lang/String;)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Null,
                CodexHostValue::Object(101),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
}

#[test]
pub(crate) fn actor_action_cast_rejects_unowned_discipline_but_allows_null_target() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_discipline_definitions(re_formats::parse_ndd(
        b"CloakOfShadows DGRP_Obfuscate cloakIcon DisciplineCloakOfShadows - 0x01 4 0.0 9999.0 0.0 0 750 7 11 13 17 19 901 902 903 904 905 5 25 - - - -\n",
    ));
    host.register_string(101, "CloakOfShadows");
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorActionCast",
            descriptor: "(ILjava/lang/String;)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Int(0),
                CodexHostValue::Object(101)
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    host.actor_discipline_levels_by_guid
        .insert((22, Some(101)), 0);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorActionCast",
            descriptor: "(ILjava/lang/String;)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Int(0),
                CodexHostValue::Object(101)
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands.last(),
        Some(RuntimeWorldCommand::ActorActionCast {
            actor_guid: 22,
            target_guid: 0,
            level: 0,
            resource_cost_bits,
            recast_time_ms: 901,
            ..
        }) if f32::from_bits(*resource_cost_bits) == 7.0
    ));
}

#[test]
pub(crate) fn actor_discipline_definition_requires_owned_nonnegative_level() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_discipline_definitions(re_formats::parse_ndd(
        b"Fireball DGRP_Fire fireIcon DisciplineFireball - 0x4028 10 0.0 1000.0 0.0 2 500 10 10 10 5 5 1000 1000 1000 1000 1000 4 35 - - - -\n",
    ));
    host.register_string(100, "Fireball");
    assert!(host.actor_discipline_definition(22, Some(100)).is_none());
    host.actor_discipline_levels_by_guid
        .insert((22, Some(100)), -1);
    assert!(host.actor_discipline_definition(22, Some(100)).is_none());
    host.actor_discipline_levels_by_guid
        .insert((22, Some(100)), 0);

    let (level, definition) = host
        .actor_discipline_definition(22, Some(100))
        .expect("owned fireball");
    assert_eq!(level, 0);
    assert_eq!(definition.name, "fireball");
    assert_eq!(definition.flags, 0x4028);
    assert_eq!(definition.cast_animation, 2);
    assert_eq!(definition.recast_times_ms[2], 1000);
}

#[test]
pub(crate) fn actor_discipline_stat_requirements_match_min_and_max_checks() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_discipline_definitions(re_formats::parse_ndd(
        b"Decay DGRP_Thau decayIcon DisciplineDecay - 0x28 10 0.0 200.0 0.0 2 250 5 5 5 5 5 2000 2000 2000 1000 1000 4 35 7 -60 - -\n",
    ));
    host.register_string(100, "Decay");
    host.register_thing_kind(22, RuntimeThingKind::Player);
    host.actor_discipline_levels_by_guid
        .insert((22, Some(100)), 1);
    host.seed_actor_base_stat_bits(22, 4, 35.0f32.to_bits());
    host.seed_actor_base_stat_bits(22, 7, 60.0f32.to_bits());

    assert_eq!(
        host.actor_discipline_stat_requirements_satisfied_for_name(22, Some(100)),
        Some(true)
    );

    host.actor_stats_by_guid.insert((22, 4), 34.0f32.to_bits());
    assert_eq!(
        host.actor_discipline_stat_requirements_satisfied_for_name(22, Some(100)),
        Some(false)
    );

    host.actor_stats_by_guid.insert((22, 4), 35.0f32.to_bits());
    host.actor_stats_by_guid.insert((22, 7), 61.0f32.to_bits());
    assert_eq!(
        host.actor_discipline_stat_requirements_satisfied_for_name(22, Some(100)),
        Some(false)
    );
}

#[test]
pub(crate) fn actor_discipline_stat_requirements_only_gate_players() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_discipline_definitions(re_formats::parse_ndd(
        b"Decay DGRP_Thau decayIcon DisciplineDecay - 0x28 10 0.0 200.0 0.0 2 250 5 5 5 5 5 2000 2000 2000 1000 1000 4 35 7 -60 - -\n",
    ));
    host.register_string(100, "Decay");
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.actor_discipline_levels_by_guid
        .insert((22, Some(100)), 1);
    host.seed_actor_base_stat_bits(22, 4, 0.0f32.to_bits());
    host.seed_actor_base_stat_bits(22, 7, 999.0f32.to_bits());

    assert_eq!(
        host.actor_discipline_stat_requirements_satisfied_for_name(22, Some(100)),
        Some(true)
    );
}

#[test]
pub(crate) fn actor_discipline_resource_gate_uses_zero_default_stat() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_discipline_definitions(re_formats::parse_ndd(
        b"Fireball DGRP_Fire fireIcon DisciplineFireball - 0x4028 10 0.0 1000.0 0.0 2 500 7 11 13 17 19 1000 1000 1000 1000 1000 - - - - - -\n",
    ));
    host.register_string(100, "Fireball");
    host.actor_discipline_levels_by_guid
        .insert((22, Some(100)), 0);

    let (level, resource_stat, cost_bits, sufficient) = host
        .actor_discipline_resource_metadata_for_name(22, Some(100))
        .expect("owned fireball");
    assert_eq!(level, 0);
    assert_eq!(resource_stat, 6);
    assert_eq!(f32::from_bits(cost_bits), 7.0);
    assert_eq!(sufficient, Some(false));

    host.seed_actor_base_stat_bits(22, 6, 7.0f32.to_bits());
    let (_, _, _, sufficient) = host
        .actor_discipline_resource_metadata_for_name(22, Some(100))
        .expect("owned fireball");
    assert_eq!(sufficient, Some(true));
}

#[test]
pub(crate) fn actor_discipline_level_and_slot_methods_track_runtime_state() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "SetActorDisciplineLevel",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(100),
                CodexHostValue::Int(3),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorDisciplineLevel",
            descriptor: "(Ljava/lang/String;)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Object(100)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(3))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "SetActorDisciplineSlot",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(100),
                CodexHostValue::Int(2),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
}

#[test]
pub(crate) fn actor_discipline_status_slots_match_hot_slot_and_selected_state() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_discipline_definitions(re_formats::parse_ndd(
        b"Fireball DGRP_Fire fireIcon DisciplineFireball - 0x4028 10 0.0 1000.0 0.0 2 500 10 10 10 5 5 1000 1000 1000 1000 1000 - - - - - -\n\
          Decay DGRP_Thau decayIcon DisciplineDecay - 0x28 10 0.0 200.0 0.0 2 250 5 5 5 5 5 2000 2000 2000 1000 1000 - - - - - -\n",
    ));
    let decay_handle = host
        .seed_actor_discipline_name(22, "Decay", 2, Some(4))
        .expect("decay handle");
    host.seed_actor_discipline_name(22, "Fireball", 0, Some(1));
    assert!(host.select_actor_discipline_slot(22, 4));

    assert_eq!(
        host.actor_discipline_status_slots(22),
        vec![
            (1, "Fireball".to_owned(), 0, "fireIcon".to_owned()),
            (4, "Decay".to_owned(), 2, "decayIcon".to_owned()),
        ]
    );
    assert_eq!(
        host.selected_actor_discipline_status(22),
        Some(("Decay".to_owned(), 2, "decayIcon".to_owned()))
    );

    assert!(host.assign_actor_discipline_hot_slot(22, "Fireball", 4));
    assert_eq!(
        host.actor_discipline_status_slots(22),
        vec![(4, "Fireball".to_owned(), 0, "fireIcon".to_owned())]
    );
    assert_eq!(
        host.actor_discipline_slots_by_guid
            .get(&(22, Some(decay_handle))),
        Some(&-1)
    );
    assert_eq!(
        host.selected_actor_discipline_status(22),
        Some(("Decay".to_owned(), 2, "decayIcon".to_owned()))
    );
}
