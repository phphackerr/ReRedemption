//! Tests: inventory, equipment and item host methods.

use super::*;

pub(crate) fn capture_test_catalog() -> CodexNativeCatalog {
    test_catalog(vec![
        test_native_method(0, "Codex", "CaptureThing", "(III)Z", false),
        test_native_method(1, "Codex", "ReleaseThing", "(II)Z", false),
        test_native_method(2, "Codex", "GetClassThing", "(I)I", false),
    ])
}

#[test]
pub(crate) fn runtime_dispatch_tracks_captures_and_class_thing() {
    let mut host = RuntimeCodexHost::new(capture_test_catalog());
    host.set_script_class_thing(100, 55);
    let receiver = CodexHostValue::Object(1);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "GetClassThing",
            descriptor: "(I)I",
            static_method: false,
            args: &[receiver, CodexHostValue::Int(100)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(55))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "CaptureThing",
            descriptor: "(III)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(100),
                CodexHostValue::Int(77),
                CodexHostValue::Int(9),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.capture_count(), 1);
    assert_eq!(
        host.capture_entries_for_thing(77),
        vec![RuntimeCaptureEntry {
            script_guid: 100,
            thing_guid: 77,
            capture_id: 9,
        }]
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "ReleaseThing",
            descriptor: "(II)Z",
            static_method: false,
            args: &[receiver, CodexHostValue::Int(100), CodexHostValue::Int(77)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.capture_count(), 0);
}

#[test]
pub(crate) fn script_callback_targets_keep_direct_then_capture_order_and_deactivate_transients() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_script_instance(100, "DirectScript", 7, true, ["damaged".to_owned()]);
    host.register_script_instance(
        50,
        "EffectScript",
        7,
        false,
        ["damaged".to_owned(), "soaked".to_owned()],
    );

    assert_eq!(
        host.script_callback_targets_for_thing(7, "damaged"),
        vec![ScriptCallbackTarget {
            script_guid: 100,
            class_name: "DirectScript".to_owned(),
            capture_id: 0,
        }]
    );

    host.seed_capture(7, 50, 42);
    assert_eq!(
        host.script_callback_targets_for_thing(7, "damaged"),
        vec![
            ScriptCallbackTarget {
                script_guid: 100,
                class_name: "DirectScript".to_owned(),
                capture_id: 0,
            },
            ScriptCallbackTarget {
                script_guid: 50,
                class_name: "EffectScript".to_owned(),
                capture_id: 42,
            },
        ]
    );

    host.deactivate_script_instance(50);
    assert_eq!(
        host.script_callback_targets_for_thing(7, "damaged"),
        vec![ScriptCallbackTarget {
            script_guid: 100,
            class_name: "DirectScript".to_owned(),
            capture_id: 0,
        }]
    );
}

#[test]
pub(crate) fn held_category_eleven_item_casts_use_effect_at_zero_based_level() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_discipline_definitions(re_formats::parse_ndd(
        b"Bless DGRP_Test blessIcon DisciplineBless - 0x90 10 0.0 500.0 0.0 2 500 10 20 30 40 50 1000 900 800 700 600 4 35 - - - -\n",
    ));
    host.register_thing_kind(22, RuntimeThingKind::Player);
    host.register_thing_kind(33, RuntimeThingKind::Player);
    host.register_thing_kind(44, RuntimeThingKind::Item);
    host.seed_item_template_profile(44, 0, None, 0x0b, 0, 0, 0, [0; 2]);
    host.seed_item_use_effect_name_str(44, "Bless");
    host.seed_item_use_effect_level(44, 2);

    assert_eq!(host.item_use_effect_targeting(44), Some((0x90, 500.0)));
    assert!(host.actor_action_cast_item_use_effect_target(22, 33, 44));
    let Some(RuntimeWorldCommand::ActorActionCast {
        actor_guid,
        target_guid,
        source_item_guid,
        discipline_name,
        level,
        flags,
        resource_cost_bits,
        recast_time_ms,
        ..
    }) = host.world_commands().last().copied()
    else {
        panic!("carrier cast command");
    };
    assert_eq!(actor_guid, 22);
    assert_eq!(target_guid, 33);
    assert_eq!(source_item_guid, 44);
    assert_eq!(level, 2);
    assert_eq!(flags, 0x90);
    assert_eq!(f32::from_bits(resource_cost_bits), 30.0);
    assert_eq!(recast_time_ms, 800);
    assert_eq!(
        discipline_name.and_then(|handle| host.string_value(handle)),
        Some("Bless")
    );

    host.register_thing_kind(45, RuntimeThingKind::Item);
    host.seed_item_template_profile(45, 0, None, 1, 0, 0, 0, [0; 2]);
    host.seed_item_use_effect_name_str(45, "Bless");
    assert!(!host.actor_action_cast_item_use_effect_target(22, 33, 45));
}

#[test]
pub(crate) fn selected_inventory_discipline_accepts_item_without_changing_codex_actor_wrapper() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_discipline_definitions(re_formats::parse_ndd(
        b"UseItem DGRP_Fire itemIcon DisciplineUseItem - 0x04 10 0.0 1000.0 0.0 2 500 10 10 10 5 5 1000 900 800 700 600 4 35 - - - -\n",
    ));
    host.register_string(102, "UseItem");
    host.register_thing_kind(22, RuntimeThingKind::Player);
    host.register_thing_kind(44, RuntimeThingKind::Item);
    host.actor_discipline_levels_by_guid
        .insert((22, Some(102)), 1);
    host.actor_discipline_slots_by_guid
        .insert((22, Some(102)), 0);

    assert!(host.actor_action_cast_selected_item_target(22, 44));
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorActionCast {
            actor_guid: 22,
            target_guid: 44,
            discipline_name: Some(102),
            flags: 0x04,
            ..
        })
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorActionCast",
            descriptor: "(ILjava/lang/String;)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Int(44),
                CodexHostValue::Object(102),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
}

#[test]
pub(crate) fn item_requirements_match_numeric_generation_and_clan_rules() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Player);
    host.register_thing_kind(30, RuntimeThingKind::Item);
    host.seed_actor_archetype(22, 0);
    host.actor_stats_by_guid.insert((22, 0), 4.0f32.to_bits());
    host.actor_stats_by_guid.insert((22, 9), 8.0f32.to_bits());
    host.seed_item_requirements(
        30,
        [
            Some(ThingItemRequirementMetadata {
                slot: 2,
                stat_id: 0x13,
                minimum_value: Some(0),
            }),
            Some(ThingItemRequirementMetadata {
                slot: 1,
                stat_id: 10,
                minimum_value: Some(9),
            }),
            Some(ThingItemRequirementMetadata {
                slot: 0,
                stat_id: 1,
                minimum_value: Some(3),
            }),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ],
        3,
    );

    assert_eq!(host.actor_item_requirements_satisfied(22, 30), Some(true));
    host.actor_stats_by_guid.insert((22, 0), 2.0f32.to_bits());
    assert_eq!(host.actor_item_requirements_satisfied(22, 30), Some(false));
    host.actor_stats_by_guid.insert((22, 0), 4.0f32.to_bits());
    host.actor_stats_by_guid.insert((22, 9), 10.0f32.to_bits());
    assert_eq!(host.actor_item_requirements_satisfied(22, 30), Some(false));
    host.actor_stats_by_guid.insert((22, 9), 8.0f32.to_bits());
    host.seed_actor_archetype(22, 1);
    assert_eq!(host.actor_item_requirements_satisfied(22, 30), Some(false));

    host.seed_actor_archetype(22, 0);
    host.seed_item_requirements(
        30,
        [
            Some(ThingItemRequirementMetadata {
                slot: 0,
                stat_id: 1,
                minimum_value: Some((-3i32) as u32),
            }),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ],
        1,
    );
    host.actor_stats_by_guid.insert((22, 0), 4.0f32.to_bits());
    assert_eq!(host.actor_item_requirements_satisfied(22, 30), Some(false));
    host.actor_stats_by_guid.insert((22, 0), 2.0f32.to_bits());
    assert_eq!(host.actor_item_requirements_satisfied(22, 30), Some(true));

    host.register_thing_kind(23, RuntimeThingKind::Actor);
    assert_eq!(host.actor_item_requirements_satisfied(23, 30), Some(true));
    assert_eq!(host.actor_item_requirements_satisfied(22, 31), None);
}

#[test]
pub(crate) fn item_use_grid_gate_allows_only_charge_consuming_weapons_in_inventory_grids() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(30, RuntimeThingKind::Item);
    host.item_inventory_allowed_grid_mask_by_guid
        .insert(30, 0x201);
    assert_eq!(host.item_use_grid_allowed(30), Some(false));

    host.register_thing_kind(31, RuntimeThingKind::Weapon);
    host.item_inventory_allowed_grid_mask_by_guid
        .insert(31, 0x201);
    host.weapon_active_attack_mode_by_guid.insert(31, 1);
    host.weapon_attack_flags_by_guid.insert(31, [0, 0x20]);
    assert_eq!(host.item_use_grid_allowed(31), Some(true));

    host.weapon_attack_flags_by_guid.insert(31, [0, 0]);
    assert_eq!(host.item_use_grid_allowed(31), Some(false));

    host.item_inventory_allowed_grid_mask_by_guid
        .insert(30, 0x200);
    assert_eq!(host.item_use_grid_allowed(30), Some(true));
    assert_eq!(host.item_use_grid_allowed(32), None);
}

#[test]
pub(crate) fn item_use_effect_name_matches_discipline_resolution() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_discipline_definitions(re_formats::parse_ndd(
        b"BloodStrength DGRP_Potence bloodIcon DisciplineBloodStrength - 0x01 1 0.0 0.0 0.0 0 0 0 0 0 0 0 0 0 0 0 0 - - - - - -\n",
    ));
    host.seed_item_use_effect_name_str(30, "BloodStrength");
    assert_eq!(host.item_has_resolved_use_effect(30), Some(true));

    host.seed_item_use_effect_name_str(31, "MissingDiscipline");
    assert_eq!(host.item_has_resolved_use_effect(31), Some(false));
    assert_eq!(host.item_has_resolved_use_effect(32), None);
}

#[test]
pub(crate) fn actor_inventory_and_item_methods_track_runtime_links() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(101, RuntimeThingKind::Item);
    host.register_thing_kind(102, RuntimeThingKind::Weapon);
    for item_guid in [101, 102] {
        host.item_inventory_allowed_grid_mask_by_guid
            .insert(item_guid, 0x4600);
        host.item_inventory_grid_width_by_guid.insert(item_guid, 1);
        host.item_inventory_grid_height_by_guid.insert(item_guid, 1);
    }

    host.register_thing_kind(900_103, RuntimeThingKind::Prop);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddToActorInventory",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(900_103)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddToActorInventory",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(101)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddToActorInventory",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(102)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorFirstInventoryItem",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(102))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorHeldItem",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexItem",
            method_name: "GetNextInventoryItem",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(102)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(101))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexItem",
            method_name: "GetPrevInventoryItem",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(101)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(102))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexItem",
            method_name: "SetItemFlags",
            descriptor: "(I)I",
            static_method: false,
            args: &[CodexHostValue::Object(101), CodexHostValue::Int(0x12)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexItem",
            method_name: "ClearItemFlags",
            descriptor: "(I)I",
            static_method: false,
            args: &[CodexHostValue::Object(101), CodexHostValue::Int(0x10)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x12))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexItem",
            method_name: "GetItemFlags",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(101)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x02))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexItem",
            method_name: "RemoveItemFromInventory",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(102)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(22))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorFirstInventoryItem",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(101))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "EnableActorArmor",
            descriptor: "(Z)V",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Boolean(false)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "SetActorNoItemArmor",
            descriptor: "(Ljava/lang/String;)V",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Object(200)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "DestroyActorHeldItem",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert!(!host.removed_thing_guids.contains(&101));

    host.register_thing_kind(104, RuntimeThingKind::Item);
    host.seed_actor_held_item(22, 104);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorHeldItem",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(104))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "DestroyActorHeldItem",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.actor_held_item(22), 0);
    assert!(host.removed_thing_guids.contains(&104));
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingRemove { thing_guid: 104 })
    ));
}

#[test]
pub(crate) fn remove_item_from_inventory_also_clears_held_owner() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.register_thing_kind(105, RuntimeThingKind::Item);
    let owner_position = [11.0f32.to_bits(), 22.0f32.to_bits(), 33.0f32.to_bits()];
    let owner_orientation = [1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()];
    host.seed_thing_position_bits(22, owner_position);
    host.seed_thing_orientation_bits(22, owner_orientation);
    host.seed_thing_render_flags(105, 0x0000_0002);
    host.seed_item_flags(105, 0x0020_0040);
    host.seed_actor_held_item(22, 105);

    assert_eq!(host.actor_held_item(22), 105);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexItem",
            method_name: "RemoveItemFromInventory",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(105)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(22))
    );
    assert_eq!(host.actor_held_item(22), 0);
    assert_eq!(host.item_flags_by_guid.get(&105), Some(&0x40));
    assert_eq!(
        host.thing_frame_positions_by_guid
            .get(&105)
            .and_then(|positions| positions.first().copied()),
        Some(owner_position)
    );
    assert_eq!(
        host.thing_frame_aux_vectors_by_guid
            .get(&105)
            .and_then(|orientations| orientations.first().copied()),
        Some(owner_orientation)
    );
    let commands = host.world_commands();
    let foley_index = commands
        .iter()
        .position(|command| {
            matches!(
                command,
                RuntimeWorldCommand::ThingFoley {
                    thing_guid: 22,
                    mode: 0x15,
                }
            )
        })
        .expect("remove foley");
    let unlink_index = commands
        .iter()
        .position(|command| {
            matches!(
                command,
                RuntimeWorldCommand::ActorRemoveFromInventory {
                    actor_guid: 22,
                    item_guid: 105,
                }
            )
        })
        .expect("inventory unlink");
    assert!(foley_index < unlink_index);
    assert!(commands.iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ActorRemoveFromInventory {
            actor_guid: 22,
            item_guid: 105,
        }
    )));
    assert!(commands.iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ThingReturnToWorld { thing_guid: 105 }
    )));
    assert!(commands.iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ThingClearRenderFlags {
            thing_guid: 105,
            new_flags: 0,
            changed_flags: 0x0000_0002,
            ..
        }
    )));
    assert!(commands.iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ItemClearFlags {
            item_guid: 105,
            old_flags: 0x0020_0040,
            new_flags: 0x40,
            changed_flags: 0x0020_0000,
        }
    )));
    assert!(!host.removed_thing_guids.contains(&105));
}

#[test]
pub(crate) fn remove_item_from_inventory_suppresses_remove_foley_for_empty_destroy_item() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.register_thing_kind(106, RuntimeThingKind::Item);
    host.seed_item_flags(106, 0x1);
    host.seed_item_charges(106, 0);
    host.seed_actor_inventory_item(22, 106);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexItem",
            method_name: "RemoveItemFromInventory",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(106)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(22))
    );
    assert!(
        !host
            .world_commands()
            .iter()
            .any(|command| matches!(command, RuntimeWorldCommand::ThingFoley { mode: 0x15, .. }))
    );
}

#[test]
pub(crate) fn remove_item_from_inventory_rejects_non_item_receivers() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.register_thing_kind(106, RuntimeThingKind::Actor);
    host.item_inventory_owner_by_guid.insert(106, 22);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexItem",
            method_name: "RemoveItemFromInventory",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(106)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(host.item_inventory_owner_by_guid.get(&106), Some(&22));
    assert!(host.world_commands().is_empty());
}

#[test]
pub(crate) fn remove_unowned_worn_item_keeps_worn_flag_and_state() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(107, RuntimeThingKind::Armor);
    host.seed_item_flags(107, 0x0020_0040);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexItem",
            method_name: "RemoveItemFromInventory",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(107)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(host.item_flags_by_guid.get(&107), Some(&0x0020_0040));
    assert!(host.world_commands().is_empty());
}

#[test]
pub(crate) fn remove_worn_item_is_blocked_while_actor_shape_shift_overlay_is_active() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.register_thing_kind(108, RuntimeThingKind::Armor);
    host.link_actor_inventory_item(22, 108);
    host.seed_item_flags(108, 0x0020_0040);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorShapeShift",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(700),
                CodexHostValue::Int(0),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    let command_count = host.world_commands().len();

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexItem",
            method_name: "RemoveItemFromInventory",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(108)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(host.item_inventory_owner_by_guid.get(&108), Some(&22));
    assert_eq!(host.item_flags_by_guid.get(&108), Some(&0x0020_0040));
    assert_eq!(host.world_commands().len(), command_count);

    host.register_thing_kind(111, RuntimeThingKind::Item);
    host.link_actor_inventory_item(22, 111);
    host.seed_item_flags(111, 0x40);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexItem",
            method_name: "RemoveItemFromInventory",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(111)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(host.item_inventory_owner_by_guid.get(&111), Some(&22));
    assert_eq!(host.item_flags_by_guid.get(&111), Some(&0x40));
}

#[test]
pub(crate) fn remove_saved_equipment_is_blocked_during_temporary_weapon_override() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.register_thing_kind(109, RuntimeThingKind::Weapon);
    host.register_thing_kind(110, RuntimeThingKind::Armor);
    host.item_category_by_guid.insert(109, 1);
    host.item_category_by_guid.insert(110, 3);
    host.seed_item_flags(109, 0x0020_0000);
    host.seed_item_flags(110, 0x0020_0000);
    host.link_actor_inventory_item(22, 109);
    host.link_actor_inventory_item(22, 110);

    assert_eq!(
        host.actor_override_weapon(&[
            CodexHostValue::Object(22),
            CodexHostValue::Object(701),
            CodexHostValue::Boolean(true),
            CodexHostValue::Boolean(false),
        ]),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.actor_override_saved_inventory_by_guid.get(&22),
        Some(&(109, 110))
    );
    let command_count = host.world_commands.len();
    assert_eq!(
        host.actor_override_weapon(&[
            CodexHostValue::Object(22),
            CodexHostValue::Object(702),
            CodexHostValue::Boolean(false),
            CodexHostValue::Boolean(true),
        ]),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.world_commands.len(), command_count);
    assert_eq!(
        host.actor_override_saved_inventory_by_guid.get(&22),
        Some(&(109, 110))
    );

    for item_guid in [109_i32, 110_i32] {
        assert_eq!(
            host.call_native(CodexNativeCall {
                class_name: "CodexItem",
                method_name: "RemoveItemFromInventory",
                descriptor: "()I",
                static_method: false,
                args: &[CodexHostValue::Object(item_guid as u32)],
            }),
            CodexNativeOutcome::Returned(CodexHostValue::Int(0))
        );
        assert_eq!(host.item_inventory_owner_by_guid.get(&item_guid), Some(&22));
    }

    assert_eq!(
        host.actor_cancel_override_weapon(&[CodexHostValue::Object(22)]),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(
        !host
            .actor_override_saved_inventory_by_guid
            .contains_key(&22)
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexItem",
            method_name: "RemoveItemFromInventory",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(109)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(22))
    );
}

#[test]
pub(crate) fn inventory_full_falls_back_to_separate_held_item_state() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    let seed_one_by_one = |host: &mut RuntimeCodexHost, item_guid: i32, category: u32| {
        host.register_thing_kind(item_guid, RuntimeThingKind::Item);
        host.item_inventory_allowed_grid_mask_by_guid
            .insert(item_guid, item_icon_allowed_grid_mask(category, 1, 1));
        host.item_inventory_grid_width_by_guid.insert(item_guid, 1);
        host.item_inventory_grid_height_by_guid.insert(item_guid, 1);
    };

    for item_guid in 1_000..1_005 {
        seed_one_by_one(&mut host, item_guid, 9);
        assert!(host.try_place_inventory_item_in_grid(22, item_guid, 0x200));
    }
    for item_guid in 2_000..2_040 {
        seed_one_by_one(&mut host, item_guid, 2);
        assert!(host.try_place_inventory_item_in_grid(22, item_guid, 0x400));
    }

    seed_one_by_one(&mut host, 3_000, 9);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddToActorInventory",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(3_000)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.actor_held_item(22), 3_000);
    assert_eq!(host.item_inventory_owner_by_guid.get(&3_000), None);
    assert_eq!(host.item_inventory_slot_by_guid.get(&3_000), None);
    assert!(matches!(
        host.world_commands.last(),
        Some(RuntimeWorldCommand::ActorHoldItem {
            actor_guid: 22,
            item_guid: 3_000
        })
    ));

    seed_one_by_one(&mut host, 3_001, 9);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddToActorInventory",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(3_001)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(host.actor_held_item(22), 3_000);
    assert_eq!(host.item_inventory_owner_by_guid.get(&3_001), None);
}

#[test]
pub(crate) fn inventory_local_player_holds_before_repack_but_nonlocal_repacks_first() {
    let seed_fragmented_backpack = |host: &mut RuntimeCodexHost, actor_guid: i32| {
        let mut positions = Vec::new();
        for y in 0..4 {
            for x in 0..10 {
                if (x + y) % 2 == 0 {
                    positions.push((x, y));
                }
            }
        }
        for (index, (x, y)) in positions.into_iter().enumerate() {
            let item_guid = 5_000 + index as i32;
            host.register_thing_kind(item_guid, RuntimeThingKind::Item);
            host.item_inventory_allowed_grid_mask_by_guid
                .insert(item_guid, 0x400);
            host.item_inventory_grid_width_by_guid.insert(item_guid, 1);
            host.item_inventory_grid_height_by_guid.insert(item_guid, 1);
            assert!(host.try_place_inventory_item_in_grid(actor_guid, item_guid, 0x400));
            host.item_inventory_grid_x_by_guid.insert(item_guid, x);
            host.item_inventory_grid_y_by_guid.insert(item_guid, y);
        }
    };
    let seed_two_by_one = |host: &mut RuntimeCodexHost, item_guid: i32| {
        host.register_thing_kind(item_guid, RuntimeThingKind::Item);
        host.item_inventory_allowed_grid_mask_by_guid
            .insert(item_guid, 0x400);
        host.item_inventory_grid_width_by_guid.insert(item_guid, 2);
        host.item_inventory_grid_height_by_guid.insert(item_guid, 1);
    };

    let mut local_host = RuntimeCodexHost::new(world_state_test_catalog());
    local_host.register_thing_kind(22, RuntimeThingKind::Player);
    seed_fragmented_backpack(&mut local_host, 22);
    seed_two_by_one(&mut local_host, 5_100);
    assert_eq!(
        local_host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddToActorInventory",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(5_100)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(local_host.actor_held_item(22), 5_100);
    assert_eq!(local_host.item_inventory_owner_by_guid.get(&5_100), None);
    assert_eq!(
        local_host.item_inventory_grid_x_by_guid.get(&5_001),
        Some(&2)
    );

    let mut remote_host = RuntimeCodexHost::new(world_state_test_catalog());
    remote_host.register_thing_kind(22, RuntimeThingKind::Player);
    remote_host.register_thing_kind(23, RuntimeThingKind::Actor);
    seed_fragmented_backpack(&mut remote_host, 23);
    seed_two_by_one(&mut remote_host, 5_100);
    assert_eq!(
        remote_host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddToActorInventory",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(23), CodexHostValue::Int(5_100)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(remote_host.actor_held_item(23), 0);
    assert_eq!(
        remote_host.item_inventory_owner_by_guid.get(&5_100),
        Some(&23)
    );
    assert_eq!(
        remote_host.item_inventory_slot_by_guid.get(&5_100),
        Some(&0x400)
    );
    assert_ne!(
        remote_host.item_inventory_grid_x_by_guid.get(&5_001),
        Some(&2)
    );
}

#[test]
pub(crate) fn item_template_profile_seeds_spawned_inventory_metadata() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.register_thing_kind(30, RuntimeThingKind::Weapon);
    host.seed_item_template_profile(30, 0x12, Some(0), 9, 7, 0x40, 3, [0x20, 0x55]);

    assert_eq!(host.item_equip_slot_mask_by_guid.get(&30), Some(&0x12));
    assert_eq!(host.item_category_by_guid.get(&30), Some(&9));
    assert_eq!(host.item_subtype_by_guid.get(&30), Some(&7));
    assert_eq!(host.item_flags_by_guid.get(&30), Some(&0x40));
    assert_eq!(host.item_charges_by_guid.get(&30), Some(&3));
    assert_eq!(host.item_inventory_grid_width_by_guid.get(&30), Some(&1));
    assert_eq!(host.item_inventory_grid_height_by_guid.get(&30), Some(&1));
    assert_eq!(host.weapon_active_attack_mode_by_guid.get(&30), Some(&0));
    assert_eq!(
        host.weapon_attack_flags_by_guid.get(&30),
        Some(&[0x20, 0x55])
    );

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddToActorInventory",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(30)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.item_inventory_owner_by_guid.get(&30), Some(&22));
    assert_eq!(host.item_inventory_slot_by_guid.get(&30), Some(&0x200));
    assert_eq!(host.actor_held_item(22), 0);
}

#[test]
pub(crate) fn nonlocal_item_acceptance_reassigns_unique_held_owner_when_grids_reject() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    for actor_guid in [5, 6] {
        host.register_thing_kind(actor_guid, RuntimeThingKind::Actor);
    }
    host.register_thing_kind(30, RuntimeThingKind::Item);
    host.seed_item_template_profile(30, 0, Some(0), 9, 0, 0, 0, [0, 0]);
    host.item_inventory_allowed_grid_mask_by_guid.insert(30, 0);
    host.seed_actor_held_item(5, 30);

    assert_eq!(
        host.accept_detached_item_for_nonlocal_actor(6, 30),
        Some(RuntimeItemAcceptance::Held)
    );
    assert_eq!(host.actor_held_item(5), 0);
    assert_eq!(host.actor_held_item(6), 30);

    host.register_thing_kind(31, RuntimeThingKind::Item);
    host.seed_item_template_profile(31, 0, Some(0), 9, 0, 0, 0, [0, 0]);
    host.seed_actor_held_item(5, 30);
    host.seed_actor_held_item(6, 31);
    assert_eq!(host.accept_detached_item_for_nonlocal_actor(6, 30), None);
    assert_eq!(host.actor_held_item(5), 30);
    assert_eq!(host.actor_held_item(6), 31);
}

#[test]
pub(crate) fn explicit_inventory_grid_move_preserves_cell_and_rejects_overlap() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    for item_guid in [30, 31] {
        host.register_thing_kind(item_guid, RuntimeThingKind::Item);
        host.seed_item_template_profile(item_guid, 0, Some(0), 9, 0, 0, 0, [0, 0]);
        assert!(host.try_pickup_item_into_grids_once(22, item_guid));
    }

    assert!(host.move_inventory_item_to_grid_cell(22, 30, 0x400, 2, 1));
    assert_eq!(
        host.item_inventory_placement(30),
        Some(RuntimeInventoryPlacement {
            slot_code: 0x400,
            grid_x: Some(2),
            grid_y: Some(1),
        })
    );
    assert!(!host.move_inventory_item_to_grid_cell(22, 31, 0x400, 2, 1));
    assert!(!host.move_inventory_item_to_grid_cell(22, 31, 0x400, 10, 3));
}

#[test]
pub(crate) fn held_inventory_item_replaces_detached_wear_cell_after_overlap_query() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    for item_guid in [30, 31] {
        host.register_thing_kind(item_guid, RuntimeThingKind::Item);
        host.seed_item_template_profile(item_guid, 0x001, Some(0), 2, 0, 0, 0, [0, 0]);
    }
    let wear_placement = RuntimeInventoryPlacement {
        slot_code: 0x001,
        grid_x: Some(0),
        grid_y: Some(0),
    };
    host.seed_actor_inventory_item_placement(22, 30, wear_placement);
    host.seed_actor_held_item(22, 31);

    assert_eq!(
        host.inventory_item_overlap_at_grid_cell(22, 31, 0x001, 0, 0),
        Some(30)
    );
    assert!(!host.place_held_inventory_item_to_grid_cell(22, 31, 0x001, 0, 0));

    host.seed_remove_inventory_item(30);
    assert_eq!(
        host.inventory_item_overlap_at_grid_cell(22, 31, 0x001, 0, 0),
        None
    );
    assert!(host.place_held_inventory_item_to_grid_cell(22, 31, 0x001, 0, 0));
    assert_eq!(host.actor_held_inventory_item(22), 0);
    assert_eq!(host.item_inventory_placement(31), Some(wear_placement));
    assert_eq!(host.item_inventory_placement(30), None);
}

#[test]
pub(crate) fn held_inventory_item_rejects_multiple_overlaps_before_detach() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    for item_guid in [30, 31] {
        host.register_thing_kind(item_guid, RuntimeThingKind::Item);
        host.seed_item_template_profile(item_guid, 0, Some(0), 9, 0, 0, 0, [0, 0]);
    }
    host.register_thing_kind(32, RuntimeThingKind::Item);
    host.seed_item_template_profile(32, 0, Some(4), 9, 0, 0, 0, [0, 0]);
    let left = RuntimeInventoryPlacement {
        slot_code: 0x400,
        grid_x: Some(0),
        grid_y: Some(0),
    };
    let right = RuntimeInventoryPlacement {
        slot_code: 0x400,
        grid_x: Some(1),
        grid_y: Some(0),
    };
    host.seed_actor_inventory_item_placement(22, 30, left);
    host.seed_actor_inventory_item_placement(22, 31, right);
    host.seed_actor_held_item(22, 32);

    let summary = host
        .inventory_item_overlap_summary_at_grid_cell(22, 32, 0x400, 0, 0)
        .expect("valid backpack placement query");
    assert_eq!(summary.0, 2);
    assert!(summary.1 == Some(30) || summary.1 == Some(31));
    assert!(!host.place_held_inventory_item_to_grid_cell(22, 32, 0x400, 0, 0));
    assert_eq!(host.actor_held_inventory_item(22), 32);
    assert_eq!(host.item_inventory_placement(30), Some(left));
    assert_eq!(host.item_inventory_placement(31), Some(right));
}

#[test]
pub(crate) fn spawned_item_template_defaults_are_available_before_world_sync() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.seed_thing_template_defaults(
        "spawnedweapon",
        ThingTemplateMetadata {
            thing_type: Some(5),
            item_equip_slot_mask: 0x12,
            item_icon_size_code: Some(0),
            item_category: 9,
            item_subtype: 7,
            item_flags: 0x40,
            item_charges: 3,
            item_value: 125,
            item_read_text_name: {
                let mut name = [0u8; 32];
                name[..9].copy_from_slice(b"BookEntry");
                name
            },
            weapon_attack_flags: [0x20, 0],
            ..ThingTemplateMetadata::default()
        },
    );
    let template_handle = host.intern_host_string("spawnedweapon");

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SpawnThing",
            descriptor: "(Ljava/lang/String;)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(template_handle),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1_000_000))
    );
    assert_eq!(
        host.thing_kinds_by_guid.get(&1_000_000),
        Some(&RuntimeThingKind::Weapon)
    );
    assert_eq!(host.item_flags_by_guid.get(&1_000_000), Some(&0x40));
    assert_eq!(host.item_charges_by_guid.get(&1_000_000), Some(&3));
    assert_eq!(host.item_value(1_000_000), Some(125));
    assert_eq!(host.item_read_text_name(1_000_000), Some("BookEntry"));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddToActorInventory",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(1_000_000),],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.item_inventory_owner_by_guid.get(&1_000_000), Some(&22));
    assert_eq!(
        host.item_inventory_slot_by_guid.get(&1_000_000),
        Some(&0x200)
    );
    assert_eq!(host.actor_held_item(22), 0);
}

#[test]
pub(crate) fn inventory_special_pickups_consume_cash_and_category_seven_items() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());

    host.register_thing_kind(4_000, RuntimeThingKind::Item);
    host.item_flags_by_guid.insert(4_000, 0x80);
    host.item_charges_by_guid.insert(4_000, 37);
    host.item_category_by_guid.insert(4_000, 7);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddToActorInventory",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(4_000)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.actor_gold_by_guid.get(&22), Some(&37));
    assert!(host.removed_thing_guids.contains(&4_000));
    assert_eq!(host.item_inventory_owner_by_guid.get(&4_000), None);
    assert_eq!(host.actor_held_item(22), 0);
    assert!(host.world_commands.iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ActorAddGold {
            actor_guid: 22,
            delta: 37
        }
    )));

    host.register_thing_kind(4_001, RuntimeThingKind::Item);
    host.item_category_by_guid.insert(4_001, 7);
    let commands_before = host.world_commands.len();
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddToActorInventory",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(4_001)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.actor_gold_by_guid.get(&22), Some(&37));
    assert!(host.removed_thing_guids.contains(&4_001));
    assert!(
        host.world_commands[commands_before..]
            .iter()
            .all(|command| !matches!(command, RuntimeWorldCommand::ActorAddGold { .. }))
    );
}

#[test]
pub(crate) fn item_add_marks_instant_effect_consumed_after_side_effect() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_item_instant none 0 none 1 1 5 0x0 0 0 0 10 10 10 10 10 10\n",
    ));
    host.seed_actor_base_stat_bits(22, 1, 20.0f32.to_bits());

    assert_eq!(
        host.add_item_actor_effect(22, 900, "ef_item_instant", 0, 0.0f32.to_bits(), 5000),
        Some(1)
    );
    assert_eq!(f32::from_bits(host.actor_base_stat_bits(22, 1)), 30.0);
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 1)), 30.0);
    assert_eq!(host.actor_effect_type_value(22, 1, 1), 0.0);
    assert_eq!(host.actor_additive_effect_type_value(22, 1, 1), None);
    assert_eq!(host.find_actor_effect_by_guid(22, 1), 1);
}

#[test]
pub(crate) fn starting_inventory_seed_links_item_and_template() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    let template_handle = host
        .seed_starting_inventory_item(
            22,
            900_000,
            "bloodpack",
            RuntimeThingKind::Item,
            0x40,
            0x200,
            0x240,
            Some(0),
            [0, 0],
            9,
            7,
            3,
        )
        .expect("template handle");

    assert_eq!(host.string_value(template_handle), Some("bloodpack"));
    assert_eq!(
        host.thing_kinds_by_guid.get(&900_000),
        Some(&RuntimeThingKind::Item)
    );
    assert_eq!(
        host.thing_template_names_by_guid.get(&900_000),
        Some(&Some(template_handle))
    );
    assert_eq!(host.item_flags_by_guid.get(&900_000), Some(&0x40));
    assert_eq!(host.item_inventory_slot_by_guid.get(&900_000), Some(&0x200));
    assert_eq!(
        host.item_equip_slot_mask_by_guid.get(&900_000),
        Some(&0x240)
    );
    assert_eq!(
        host.item_inventory_allowed_grid_mask_by_guid.get(&900_000),
        Some(&0x4600)
    );
    assert_eq!(
        host.item_inventory_grid_width_by_guid.get(&900_000),
        Some(&1)
    );
    assert_eq!(
        host.item_inventory_grid_height_by_guid.get(&900_000),
        Some(&1)
    );
    assert_eq!(host.item_category_by_guid.get(&900_000), Some(&9));
    assert_eq!(host.item_subtype_by_guid.get(&900_000), Some(&7));
    assert_eq!(host.item_charges_by_guid.get(&900_000), Some(&3));
    assert_eq!(
        host.actor_first_inventory_item_by_guid.get(&22),
        Some(&900_000)
    );
    assert_eq!(host.item_inventory_owner_by_guid.get(&900_000), Some(&22));
}

#[test]
pub(crate) fn item_effect_metadata_and_creation_match_item_use_contract() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"heal_test none 0 none 10 0 5 0x0 250 0 0 10 20 30 40 50 60\n",
    ));

    assert_eq!(
        host.item_effect_application_metadata("heal_test", 2, 0.0f32.to_bits(), 1500,),
        Some((10, 0, 30.0f32.to_bits(), 1500, 250))
    );
    assert_eq!(
        host.item_effect_application_metadata("heal_test", -1, 7.5f32.to_bits(), 500,),
        Some((10, 0, 7.5f32.to_bits(), 500, 250))
    );

    let effect_guid = host
        .add_item_actor_effect(22, 900_000, "heal_test", -1, 7.5f32.to_bits(), 500)
        .expect("item actor effect");
    assert_ne!(effect_guid, 0);
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorAddEffectValue {
            actor_guid: 22,
            effect_guid: command_effect_guid,
            duration: 500,
            creator_guid: 900_000,
            flags: 2,
            value_bits,
            ..
        }) if *command_effect_guid == effect_guid && *value_bits == 7.5f32.to_bits()
    ));
}

#[test]
pub(crate) fn removing_item_from_inventory_clears_only_latest_effect_handle_per_node() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"heal_test none 0 none 10 0 5 0x0 250 0 0 10 20 30 40 50 60\n",
    ));
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.seed_starting_inventory_item(
        22,
        900_000,
        "test_item",
        RuntimeThingKind::Item,
        0,
        0x200,
        0,
        Some(0),
        [0, 0],
        10,
        0,
        2,
    );

    let first = host
        .add_item_actor_effect_at_node(22, 900_000, 0, "heal_test", -1, 2.0f32.to_bits(), 5000)
        .expect("first item effect");
    let second = host
        .add_item_actor_effect_at_node(22, 900_000, 0, "heal_test", -1, 3.0f32.to_bits(), 5000)
        .expect("second item effect");
    assert_ne!(first, second);
    assert!(host.actor_effects_by_guid.contains_key(&first));
    assert!(host.actor_effects_by_guid.contains_key(&second));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexItem",
            method_name: "RemoveItemFromInventory",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(900_000)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(22))
    );

    assert!(host.actor_effects_by_guid.contains_key(&first));
    assert!(!host.actor_effects_by_guid.contains_key(&second));
    assert!(!host.item_effect_guid_by_node.contains_key(&(900_000, 0)));
    assert!(host.world_commands().iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ActorRemoveEffect {
            actor_guid: 22,
            effect_guid,
            ..
        } if *effect_guid == second
    )));
}

#[test]
pub(crate) fn worn_item_effect_nodes_use_mode_one_and_clear_on_unwear() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"wear_test none 0 none 10 0 5 0x0 250 0 0 10 20 30 40 50 60\n",
    ));

    let effect_guid = host
        .add_item_actor_effect_at_node_mode(
            22,
            900_000,
            "wear_test",
            1,
            0.0f32.to_bits(),
            5000,
            0,
            1,
        )
        .expect("worn item effect");
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorAddEffect {
            actor_guid: 22,
            effect_guid: command_effect_guid,
            creator_guid: 900_000,
            flags: 1,
            ..
        }) if *command_effect_guid == effect_guid
    ));

    assert_eq!(host.remove_item_actor_effect_nodes(22, 900_000), 1);
    assert!(!host.actor_effects_by_guid.contains_key(&effect_guid));
    assert!(!host.item_effect_guid_by_node.contains_key(&(900_000, 0)));
    assert!(host.world_commands().iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ActorRemoveEffect {
            actor_guid: 22,
            effect_guid: removed_guid,
            ..
        } if *removed_guid == effect_guid
    )));
}
