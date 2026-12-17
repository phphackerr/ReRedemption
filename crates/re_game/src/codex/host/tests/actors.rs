//! Tests: actor state host methods.

use super::*;

#[test]
pub(crate) fn actor_ai_status_methods_return_mode_target_guid() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_actor_ai_mode(22, Some(11));
    host.seed_actor_target(22, 99);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AIIsDazed",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(99))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AIIsMesmerized",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    host.seed_actor_ai_mode(22, Some(10));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AIIsMesmerized",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(99))
    );
}

#[test]
pub(crate) fn actor_ai_frenzied_and_possessed_methods_match_state_fields() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    let call_bool = |host: &mut RuntimeCodexHost, method_name: &'static str| {
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name,
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        })
    };

    host.seed_actor_ai_mode(22, Some(8));
    assert_eq!(
        call_bool(&mut host, "AIIsFrenzied"),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    host.seed_actor_ai_mode(22, Some(9));
    assert_eq!(
        call_bool(&mut host, "AIIsFrenzied"),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );

    assert_eq!(
        call_bool(&mut host, "AIIsPossessed"),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    host.seed_actor_ai_possessed(22, true);
    host.seed_actor_ai_mode(22, Some(3));
    assert_eq!(
        call_bool(&mut host, "AIIsPossessed"),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    host.seed_actor_ai_possessed(22, false);
    assert_eq!(
        call_bool(&mut host, "AIIsPossessed"),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
}

#[test]
pub(crate) fn actor_ai_possessing_and_pet_methods_return_related_guids() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    let call_int = |host: &mut RuntimeCodexHost, actor_guid: i32, method_name: &'static str| {
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name,
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(actor_guid as u32)],
        })
    };

    host.seed_actor_ai_mode(22, None);
    assert_eq!(
        call_int(&mut host, 22, "AIIsPossessing"),
        CodexNativeOutcome::Returned(CodexHostValue::Int(-1))
    );
    assert_eq!(
        call_int(&mut host, 22, "AIIsPet"),
        CodexNativeOutcome::Returned(CodexHostValue::Int(-1))
    );
    host.seed_actor_ai_mode(22, Some(3));
    host.seed_actor_target(22, 99);
    assert_eq!(
        call_int(&mut host, 22, "AIIsPossessing"),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    host.seed_actor_ai_mode(22, Some(13));
    assert_eq!(
        call_int(&mut host, 22, "AIIsPossessing"),
        CodexNativeOutcome::Returned(CodexHostValue::Int(99))
    );

    host.seed_actor_ai_mode(40, Some(2));
    assert_eq!(
        call_int(&mut host, 40, "AIIsPet"),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    host.seed_actor_pet_slots(22, [40, 0, 0, 0]);
    assert_eq!(
        call_int(&mut host, 40, "AIIsPet"),
        CodexNativeOutcome::Returned(CodexHostValue::Int(22))
    );
}

#[test]
pub(crate) fn seeded_actor_target_accessor_tracks_set_same_and_clear() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    assert_eq!(host.actor_target_guid(22), None);
    host.seed_actor_target(22, 99);
    assert_eq!(host.actor_target_guid(22), Some(99));
    host.seed_actor_target(22, 99);
    assert_eq!(host.actor_target_guid(22), Some(99));
    host.seed_actor_target(22, 0);
    assert_eq!(host.actor_target_guid(22), None);
}

#[test]
pub(crate) fn actor_ai_get_num_pets_reads_only_master_slots() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    let call_num_pets = |host: &mut RuntimeCodexHost| {
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AIGetNumPets",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        })
    };

    assert_eq!(
        call_num_pets(&mut host),
        CodexNativeOutcome::Returned(CodexHostValue::Int(-1))
    );
    host.seed_actor_ai_mode(22, Some(1));
    host.thing_owner_by_guid.insert(30, 22);
    host.thing_owner_by_guid.insert(31, 22);
    host.seed_actor_ai_mode(30, Some(2));
    assert_eq!(
        call_num_pets(&mut host),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );

    host.seed_actor_pet_slots(22, [40, 41, 0, 41]);
    assert_eq!(
        call_num_pets(&mut host),
        CodexNativeOutcome::Returned(CodexHostValue::Int(3))
    );
}

#[test]
pub(crate) fn actor_ai_mode_methods_match_raw_lock_contract() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    let actor = [CodexHostValue::Object(22)];
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AIGetMode",
            descriptor: "()I",
            static_method: false,
            args: &actor,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(-1))
    );
    host.seed_actor_ai_mode(22, Some(3));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AIGetMode",
            descriptor: "()I",
            static_method: false,
            args: &actor,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(3))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AIIsModeLocked",
            descriptor: "()Z",
            static_method: false,
            args: &actor,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AILockMode",
            descriptor: "()Z",
            static_method: false,
            args: &actor,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AILockMode",
            descriptor: "()Z",
            static_method: false,
            args: &actor,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AIUnlockMode",
            descriptor: "()Z",
            static_method: false,
            args: &actor,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorSetAiModeLocked {
            actor_guid: 22,
            old_state: true,
            new_state: false,
        })
    ));
}

#[test]
pub(crate) fn actor_stat_methods_use_seeded_base_stats() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_actor_base_stat_bits(22, 6, 80.0f32.to_bits());

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorBaseStat",
            descriptor: "(I)F",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(6)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(80.0f32.to_bits()))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorStat",
            descriptor: "(I)F",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(6)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(80.0f32.to_bits()))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "SetActorStat",
            descriptor: "(IF)F",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Int(6),
                CodexHostValue::FloatBits(30.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(80.0f32.to_bits()))
    );
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 6)), 30.0);
    assert_eq!(f32::from_bits(host.actor_base_stat_bits(22, 6)), 80.0);
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorSetStat {
            actor_guid: 22,
            stat: 6,
            old_stat_bits,
            new_stat_bits,
        }) if *old_stat_bits == 80.0f32.to_bits() && *new_stat_bits == 30.0f32.to_bits()
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "SetActorBaseStat",
            descriptor: "(IF)F",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Int(6),
                CodexHostValue::FloatBits(100.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(80.0f32.to_bits()))
    );
    assert_eq!(f32::from_bits(host.actor_base_stat_bits(22, 6)), 100.0);
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 6)), 30.0);
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorSetBaseStat {
            actor_guid: 22,
            stat: 6,
            old_stat_bits,
            new_stat_bits,
        }) if *old_stat_bits == 80.0f32.to_bits() && *new_stat_bits == 100.0f32.to_bits()
    ));
}

#[test]
pub(crate) fn actor_resource_stat_delta_recomputes_current_with_type_three_modifier() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_resource_bonus none 0 none 3 6 5 0x0 0 0 0 5 5 5 5 5 5\n",
    ));
    host.register_string(100, "ef_resource_bonus");
    host.seed_actor_base_stat_bits(22, 6, 50.0f32.to_bits());
    host.seed_actor_base_stat_bits(22, 16, 100.0f32.to_bits());
    host.seed_actor_effect(22, 1, Some(100), 1, 0.0f32.to_bits(), 0, 0.0f32.to_bits());

    assert_eq!(
        host.recompute_actor_resource_stat_current(22, 6),
        Some(55.0f32.to_bits())
    );
    assert_eq!(
        host.apply_actor_resource_stat_delta(22, 6, 30.0),
        Some((55.0f32.to_bits(), 85.0f32.to_bits()))
    );
    assert_eq!(host.actor_base_stat_bits(22, 6), 80.0f32.to_bits());
    assert_eq!(host.actor_stat_bits(22, 6), 85.0f32.to_bits());

    assert_eq!(
        host.apply_actor_resource_stat_delta(22, 6, 100.0),
        Some((85.0f32.to_bits(), 100.0f32.to_bits()))
    );
    assert_eq!(host.actor_base_stat_bits(22, 6), 100.0f32.to_bits());
    assert_eq!(host.actor_stat_bits(22, 6), 100.0f32.to_bits());
}

#[test]
pub(crate) fn actor_status_methods_track_frenzy_restrain_and_still() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorFrenzy",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorSetFrenzyState {
            actor_guid: 22,
            old_state: false,
            new_state: true,
        })
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorUnfrenzy",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "IsActorRestrained",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorRestrain",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "IsActorRestrained",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorUnrestrain",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorStill",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorSetStill {
            actor_guid: 22,
            old_state: false,
            new_state: true,
        })
    ));
}

#[test]
pub(crate) fn find_bone_and_offset_use_seeded_motion_tag_table() {
    let mut host = RuntimeCodexHost::default();
    let offset = [1.25f32.to_bits(), (-2.5f32).to_bits(), 3.75f32.to_bits()];
    host.seed_thing_motion_tag(10, 17, 6, offset);

    assert_eq!(
        host.thing_find_bone(&[CodexHostValue::Int(10), CodexHostValue::Int(17)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(6))
    );
    assert_eq!(
        host.thing_find_bone_offset(&[CodexHostValue::Int(10), CodexHostValue::Int(17)]),
        CodexNativeOutcome::Returned(CodexHostValue::FloatArray3(offset))
    );
    assert_eq!(
        host.thing_find_bone(&[CodexHostValue::Int(10), CodexHostValue::Int(0)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(-1))
    );
    assert_eq!(
        host.thing_find_bone_offset(&[CodexHostValue::Int(10), CodexHostValue::Int(44)]),
        CodexNativeOutcome::Returned(CodexHostValue::FloatArray3([0; 3]))
    );
}

#[test]
pub(crate) fn actor_type_is_the_actor_archetype() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Player);
    host.register_thing_kind(44, RuntimeThingKind::Prop);
    let call = |host: &mut RuntimeCodexHost, guid: u32, new_type: Option<i32>| {
        let set_args = [
            CodexHostValue::Object(guid),
            CodexHostValue::Int(new_type.unwrap_or(0)),
        ];
        let get_args = [CodexHostValue::Object(guid)];
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: if new_type.is_some() {
                "SetActorType"
            } else {
                "GetActorType"
            },
            descriptor: if new_type.is_some() { "(I)I" } else { "()I" },
            static_method: false,
            args: if new_type.is_some() {
                &set_args
            } else {
                &get_args
            },
        })
    };
    let int = |value| CodexNativeOutcome::Returned(CodexHostValue::Int(value));

    assert_eq!(call(&mut host, 22, None), int(0));
    assert_eq!(call(&mut host, 22, Some(2)), int(0));
    assert_eq!(host.actor_archetype(22), Some(2));
    assert_eq!(call(&mut host, 22, None), int(2));
    assert_eq!(call(&mut host, 22, Some(4)), int(-1));
    assert_eq!(call(&mut host, 22, Some(0)), int(2));
    assert_eq!(host.actor_archetype(22), Some(0));
    assert_eq!(call(&mut host, 44, Some(2)), int(-1));
    assert_eq!(call(&mut host, 44, None), int(-1));
}

#[test]
pub(crate) fn pointing_an_actor_at_another_sets_its_enemy_mode() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.register_thing_kind(23, RuntimeThingKind::Actor);
    host.register_thing_kind(44, RuntimeThingKind::Prop);
    host.seed_actor_ai_mode(22, Some(4));
    let set_target = |host: &mut RuntimeCodexHost, target: i32| {
        host.actor_set_target(&[CodexHostValue::Object(22), CodexHostValue::Int(target)])
    };

    // Neither nothing nor a thing that is no actor can be the target.
    for target in [0, 44] {
        assert_eq!(
            set_target(&mut host, target),
            CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
        );
    }
    assert!(host.world_commands().is_empty());

    assert_eq!(
        set_target(&mut host, 23),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.world_commands(),
        &[
            RuntimeWorldCommand::ActorSetTarget {
                actor_guid: 22,
                target_guid: 23,
            },
            RuntimeWorldCommand::ActorSetAiMode {
                actor_guid: 22,
                old_mode: Some(4),
                new_mode: 3,
            },
        ]
    );
    assert_eq!(
        host.actor_ai_get_mode(&[CodexHostValue::Object(22)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(3))
    );
}

#[test]
pub(crate) fn stopping_an_actors_action_only_takes_it_off_the_model() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.register_thing_kind(44, RuntimeThingKind::Prop);
    for guid in [22, 44] {
        assert_eq!(
            host.actor_stop_action(&[CodexHostValue::Object(guid)]),
            CodexNativeOutcome::Returned(CodexHostValue::Void)
        );
    }
    // Nothing the actor was told to do is dropped, and a thing that is no actor is left alone.
    assert_eq!(
        host.world_commands(),
        &[RuntimeWorldCommand::ThingStopAction { thing_guid: 22 }]
    );

    assert_eq!(
        host.actor_stop_action_bool(&[CodexHostValue::Object(22)]),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.world_commands().last(),
        Some(&RuntimeWorldCommand::ActorStopAction { actor_guid: 22 })
    );
}

#[test]
fn script_aura_switches_between_localized_and_custom_text() {
    use CodexHostValue::{Int, Object};
    let mut host = RuntimeCodexHost::new(test_catalog(vec![
        test_native_method(
            0,
            "CodexActor",
            "GetActorAura",
            "()Ljava/lang/String;",
            false,
        ),
        test_native_method(
            1,
            "CodexActor",
            "SetActorAura",
            "(Ljava/lang/String;)V",
            false,
        ),
        test_native_method(2, "CodexActor", "SetActorPredefinedAura", "(I)V", false),
    ]));
    host.aura_names = vec!["none".into(), "afraid".into()];
    host.register_string(42, "custom");
    for (method_name, descriptor, value, expected) in [
        (
            "SetActorAura",
            "(Ljava/lang/String;)V",
            Object(42),
            "custom",
        ),
        ("SetActorPredefinedAura", "(I)V", Int(1), "afraid"),
    ] {
        assert_eq!(
            host.call_native(CodexNativeCall {
                class_name: "CodexActor",
                method_name,
                descriptor,
                static_method: false,
                args: &[Object(12), value]
            }),
            CodexNativeOutcome::Returned(CodexHostValue::Void)
        );
        let CodexNativeOutcome::Returned(Object(h)) = host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorAura",
            descriptor: "()Ljava/lang/String;",
            static_method: false,
            args: &[Object(12)],
        }) else {
            panic!("expected aura string")
        };
        assert_eq!(host.string_value(h), Some(expected));
        assert_eq!(host.actor_aura(13), "none");
    }
}
