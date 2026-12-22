//! Tests: thing lifecycle, transform and flag host methods.

use super::*;

#[test]
pub(crate) fn thing_collision_dimension_methods_match_validation_and_returns() {
    let mut host = RuntimeCodexHost::new(test_catalog(vec![
        test_native_method(0, "CodexThing", "GetCollideRadius", "()F", false),
        test_native_method(1, "CodexThing", "SetCollideRadius", "(F)F", false),
        test_native_method(2, "CodexThing", "GetCollideHeight", "()F", false),
        test_native_method(3, "CodexThing", "SetCollideHeight", "(F)F", false),
    ]));
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.seed_thing_collision_profile(22, 2, 18.0f32.to_bits(), 48.0f32.to_bits());

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetCollideRadius",
            descriptor: "()F",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(18.0f32.to_bits()))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SetCollideRadius",
            descriptor: "(F)F",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatBits(24.0f32.to_bits())
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(18.0f32.to_bits()))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetCollideHeight",
            descriptor: "()F",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(48.0f32.to_bits()))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SetCollideHeight",
            descriptor: "(F)F",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatBits(64.0f32.to_bits())
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(48.0f32.to_bits()))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SetCollideRadius",
            descriptor: "(F)F",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatBits((-1.0f32).to_bits())
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits((-1.0f32).to_bits()))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetCollideRadius",
            descriptor: "()F",
            static_method: false,
            args: &[CodexHostValue::Object(999)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits((-1.0f32).to_bits()))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingSetCollideHeight {
            thing_guid: 22,
            old_height_bits,
            new_height_bits,
        }) if *old_height_bits == 48.0f32.to_bits() && *new_height_bits == 64.0f32.to_bits()
    ));
}

#[test]
pub(crate) fn unowned_thing_spawn_preserves_absence_of_owner() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    let thing_guid = host
        .spawn_unowned_thing_from_template("Smoke")
        .expect("spawned thing");

    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingSpawn {
            owner_guid: 0,
            spawned_guid,
            ..
        }) if *spawned_guid == thing_guid
    ));
    assert!(!host.thing_owner_by_guid.contains_key(&thing_guid));
}

#[test]
pub(crate) fn spawn_thing_near_forces_move_and_output_flags() {
    let mut host = RuntimeCodexHost::new(test_catalog(vec![test_native_method(
        0,
        "CodexThing",
        "SpawnThingNear",
        "(Ljava/lang/String;FI)I",
        false,
    )]));
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.register_string(77, "Smoke");

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SpawnThingNear",
            descriptor: "(Ljava/lang/String;FI)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(77),
                CodexHostValue::FloatBits(12.0f32.to_bits()),
                CodexHostValue::Int(8),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingSpawn {
            owner_guid: 22,
            spawned_guid: 1,
            near_distance_bits: Some(bits),
            near_flags: Some(11),
            ..
        }) if *bits == 12.0f32.to_bits()
    ));
}

#[test]
pub(crate) fn spawn_thing_inherits_owner_transform_immediately_like_matrix_copy() {
    let mut host = RuntimeCodexHost::new(test_catalog(vec![test_native_method(
        0,
        "CodexThing",
        "SpawnThing",
        "(Ljava/lang/String;)I",
        false,
    )]));
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.register_string(77, "chrisAwakenSheet");
    let owner_position = [116.0f32.to_bits(), 196.0f32.to_bits(), 0.0f32.to_bits()];
    let owner_orientation = [0.0f32.to_bits(), 0.0f32.to_bits(), 90.0f32.to_bits()];
    host.seed_thing_position_bits(22, owner_position);
    host.seed_thing_orientation_bits(22, owner_orientation);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SpawnThing",
            descriptor: "(Ljava/lang/String;)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Object(77)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert_eq!(
        host.thing_positions_by_guid.get(&1).copied(),
        Some(owner_position)
    );
    assert_eq!(
        host.thing_orientations_by_guid.get(&1).copied(),
        Some(owner_orientation)
    );
}

#[test]
pub(crate) fn seeded_thing_flags_are_base_for_first_mutation() {
    let mut host = RuntimeCodexHost::new(test_catalog(Vec::new()));
    host.seed_thing_flags(22, 0x10040);
    assert_eq!(
        host.thing_get_flags(&[CodexHostValue::Object(22)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x10040))
    );
    assert_eq!(
        host.thing_set_flags(&[CodexHostValue::Object(22), CodexHostValue::Int(0x80)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x10040))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingSetFlags {
            thing_guid: 22,
            old_flags: 0x10040,
            new_flags: 0x100c0,
            changed_flags: 0x80,
        })
    ));
}

#[test]
pub(crate) fn thing_remove_sets_remove_flag_word() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Thing);
    host.seed_thing_flags(22, 0x40);

    assert_eq!(
        host.thing_remove(&[CodexHostValue::Object(22)]),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.thing_get_flags(&[CodexHostValue::Object(22)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x40 | THING_FLAG_REMOVE))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingRemove { thing_guid: 22 })
    ));
}

#[test]
pub(crate) fn thing_move_type_methods_match_validation_and_old_value_return() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Projectile);
    host.seed_thing_move_type(22, 3);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetMoveType",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(3))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SetMoveType",
            descriptor: "(I)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(1)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(3))
    );
    assert_eq!(
        host.thing_get_move_type(&[CodexHostValue::Object(22)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert_eq!(
        host.thing_set_move_type(&[CodexHostValue::Object(22), CodexHostValue::Int(4)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(-1))
    );
    assert_eq!(
        host.thing_get_move_type(&[CodexHostValue::Object(999)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(-1))
    );
}

#[test]
pub(crate) fn is_moving_uses_walk_track_physics_flag_branch() {
    let mut host = RuntimeCodexHost::new(test_catalog(Vec::new()));
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    for move_type in [1, 2] {
        host.seed_thing_move_type(22, move_type);
        host.seed_thing_physics_flags(22, 0);
        assert_eq!(
            host.thing_is_moving(&[CodexHostValue::Object(22)]),
            CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
        );
        host.seed_thing_physics_flags(22, 1);
        assert_eq!(
            host.thing_is_moving(&[CodexHostValue::Object(22)]),
            CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
        );
    }
}

#[test]
pub(crate) fn starting_armor_template_exposes_mesh_suffix() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    let mut armor_mesh_name = [0u8; 32];
    armor_mesh_name[..6].copy_from_slice(b"plateA");
    host.seed_thing_template_defaults(
        "testarmor",
        ThingTemplateMetadata {
            thing_type: Some(6),
            item_category: 8,
            armor_mesh_name,
            ..ThingTemplateMetadata::default()
        },
    );
    host.seed_starting_inventory_item(
        22,
        900_001,
        "testarmor",
        RuntimeThingKind::Armor,
        0,
        0x200,
        0,
        Some(0),
        [0; 2],
        8,
        0,
        0,
    );

    assert_eq!(
        host.thing_template_armor_mesh_name(900_001).as_deref(),
        Some("plateA")
    );
}

#[test]
pub(crate) fn attachment_rejects_already_attached_child_and_autoremoves_on_detach() {
    let mut host = RuntimeCodexHost::default();
    let attach = [
        CodexHostValue::Int(10),
        CodexHostValue::Int(20),
        CodexHostValue::Int(-1),
        CodexHostValue::Null,
        CodexHostValue::Int(1),
    ];
    assert_eq!(
        host.thing_attach(&attach),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    let second_parent = [
        CodexHostValue::Int(11),
        CodexHostValue::Int(20),
        CodexHostValue::Int(-1),
        CodexHostValue::Null,
        CodexHostValue::Int(0),
    ];
    assert_eq!(
        host.thing_attach(&second_parent),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );

    let before = host.world_commands.len();
    assert_eq!(
        host.thing_detach(&[CodexHostValue::Int(10), CodexHostValue::Int(20)]),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands.get(before),
        Some(RuntimeWorldCommand::ThingDetach {
            thing_guid: 10,
            detach_guid: 20,
            autoremove: true,
        })
    ));
    assert!(matches!(
        host.world_commands.get(before + 1),
        Some(RuntimeWorldCommand::ThingRemove { thing_guid: 20 })
    ));
}

#[test]
pub(crate) fn remove_detaches_children_and_only_autoremoves_flagged_ones() {
    let mut host = RuntimeCodexHost::default();
    host.thing_attachment_by_child.insert(20, (10, 0));
    host.thing_attachment_by_child.insert(21, (10, 1));
    host.thing_attachment_by_child.insert(30, (99, 1));

    assert!(host.queue_thing_remove(10));

    assert!(!host.thing_attachment_by_child.contains_key(&20));
    assert!(!host.thing_attachment_by_child.contains_key(&21));
    assert_eq!(host.thing_attachment_by_child.get(&30), Some(&(99, 1)));
    assert!(host.removed_thing_guids.contains(&10));
    assert!(!host.removed_thing_guids.contains(&20));
    assert!(host.removed_thing_guids.contains(&21));
    assert!(!host.removed_thing_guids.contains(&30));
}

#[test]
pub(crate) fn attachment_getters_keep_head_first_link_order() {
    let mut host = RuntimeCodexHost::default();
    for child_guid in [20, 21] {
        assert_eq!(
            host.thing_attach(&[
                CodexHostValue::Int(10),
                CodexHostValue::Int(child_guid),
                CodexHostValue::Int(-1),
                CodexHostValue::Null,
                CodexHostValue::Int(0),
            ]),
            CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
        );
    }

    assert_eq!(
        host.thing_get_num_attachments(&[CodexHostValue::Int(10)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(2))
    );
    assert_eq!(
        host.thing_get_nth_attachment(&[CodexHostValue::Int(10), CodexHostValue::Int(0)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(21))
    );
    assert_eq!(
        host.thing_get_nth_attachment(&[CodexHostValue::Int(10), CodexHostValue::Int(1)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(20))
    );
    assert_eq!(
        host.thing_get_nth_attachment(&[CodexHostValue::Int(10), CodexHostValue::Int(2)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.thing_get_attached_to(&[CodexHostValue::Int(21)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(10))
    );
}

#[test]
pub(crate) fn things_start_with_their_seeded_description_key() {
    let mut host = RuntimeCodexHost::new(CodexNativeCatalog::default());
    host.seed_thing_description_id(8, "CNVT_EXIT_DESC_1");
    host.seed_thing_description_id(0, "IGNORED");
    host.seed_thing_description_id(9, "");

    assert_eq!(host.thing_description_key(8), Some("CNVT_EXIT_DESC_1"));
    assert_eq!(host.thing_description_key(0), None);
    assert_eq!(host.thing_description_key(9), None);
}

#[test]
pub(crate) fn a_weapon_with_a_trail_takes_a_guid_for_it_as_it_becomes_the_weapon() {
    let mut host = RuntimeCodexHost::new(test_catalog(Vec::new()));
    host.seed_thing_template_defaults(
        "Claymore",
        re_scene::ThingTemplateMetadata {
            thing_type: Some(5),
            weapon_makes_overlay: true,
            ..Default::default()
        },
    );
    host.seed_thing_template_defaults(
        "punch",
        re_scene::ThingTemplateMetadata {
            thing_type: Some(5),
            ..Default::default()
        },
    );
    host.seed_thing_template_defaults(
        "christof",
        re_scene::ThingTemplateMetadata {
            thing_type: Some(7),
            actor_weapon_tag: true,
            ..Default::default()
        },
    );
    host.seed_thing_template_defaults(
        "rat",
        re_scene::ThingTemplateMetadata {
            thing_type: Some(0),
            ..Default::default()
        },
    );
    let christof = host.intern_host_string("christof");
    host.seed_thing_template_name(7, Some(christof));
    let rat = host.intern_host_string("rat");
    host.seed_thing_template_name(8, Some(rat));
    host.thing_guids().set(40);
    host.make_unarmed_weapon(7, 6, "punch");
    // An actor that moves with no weapon tag makes no trail.
    host.weapon_became_current(8, "claymore");
    assert_eq!(host.thing_guids().next(), 40);

    host.weapon_became_current(7, "claymore");
    assert_eq!(host.thing_guids().next(), 41);
    assert_eq!(host.actor_weapon_overlay_by_guid.get(&7), Some(&40));
    // Back to the fists, which leave no trail: the trail goes and nothing takes a guid.
    assert_eq!(
        host.actor_current_weapon_template(7).as_deref(),
        Some("punch")
    );
    host.weapon_became_current(7, "punch");
    assert_eq!(host.thing_guids().next(), 41);
    assert_eq!(host.actor_weapon_overlay_by_guid.get(&7), None);
}

#[test]
pub(crate) fn a_saved_override_and_shape_come_back_without_taking_guids() {
    let mut host = RuntimeCodexHost::new(test_catalog(Vec::new()));
    host.seed_thing_template_defaults(
        "wolf",
        re_scene::ThingTemplateMetadata {
            thing_type: Some(0),
            ..Default::default()
        },
    );
    host.thing_guids().set(50);
    host.restore_override_weapon(7, 44, "torch_weapon", true);
    host.restore_shape(7, "wolf", 0);
    assert_eq!(host.thing_guids().next(), 50);
    assert!(host.world_commands().iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ActorOverrideWeapon {
            actor_guid: 7,
            weapon_guid: 44,
            remove_shield: true,
            ..
        }
    )));
    assert!(host.world_commands().iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ActorShapeShift { actor_guid: 7, .. }
    )));
}

#[test]
fn frames_stay_where_they_are_as_a_thing_moves() {
    let place = |x: f32| [x, 0.0, 0.0].map(f32::to_bits);
    let given = |x| CodexNativeOutcome::Returned(CodexHostValue::FloatArray3(place(x)));
    let int = CodexHostValue::Int;
    let mut host = RuntimeCodexHost::new(test_catalog(Vec::new()));
    host.set_thing_frame_positions(5, vec![place(1.0), place(2.0)]);
    host.seed_thing_position_bits(5, place(9.0));
    assert_eq!(host.thing_get_position(&[int(5)]), given(9.0));
    assert_eq!(host.thing_get_frame_position(&[int(5), int(0)]), given(1.0));
    assert_eq!(host.thing_get_frame_position(&[int(5), int(2)]), given(0.0));

    // Only what has no frames can be given some, and they start out where it is.
    let answer = |yes| CodexNativeOutcome::Returned(CodexHostValue::Boolean(yes));
    assert_eq!(host.thing_allocate_frames(&[int(5), int(3)]), answer(false));
    host.seed_thing_position_bits(6, place(4.0));
    assert_eq!(host.thing_allocate_frames(&[int(6), int(2)]), answer(true));
    assert_eq!(host.thing_get_frame_position(&[int(6), int(1)]), given(4.0));
}
