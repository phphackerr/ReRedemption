//! Tests: actor effect host methods.

use super::*;

pub(crate) fn actor_effect_test_catalog() -> CodexNativeCatalog {
    test_catalog(vec![
        test_native_method(
            0,
            "CodexActor",
            "AddActorEffectByLevel",
            "(Ljava/lang/String;IIIIIF)I",
            false,
        ),
        test_native_method(
            1,
            "CodexActor",
            "AddActorEffectByValue",
            "(Ljava/lang/String;IFIIIF)I",
            false,
        ),
        test_native_method(2, "CodexActor", "FindActorEffect", "(I)I", false),
        test_native_method(
            3,
            "CodexActor",
            "FindActorEffect",
            "(Ljava/lang/String;)I",
            false,
        ),
        test_native_method(4, "CodexActor", "FindActorEffect", "(II)I", false),
        test_native_method(5, "CodexActor", "RemoveActorEffect", "(I)Z", false),
        test_native_method(
            6,
            "CodexActor",
            "RemoveActorEffect",
            "(Ljava/lang/String;)Z",
            false,
        ),
        test_native_method(7, "CodexActor", "GetActorEffectLevel", "(I)I", false),
        test_native_method(
            15,
            "CodexActor",
            "GetActorEffectLevel",
            "(Ljava/lang/String;)I",
            false,
        ),
        test_native_method(11, "CodexActor", "GetActorEffectValue", "(I)F", false),
        test_native_method(
            8,
            "CodexActor",
            "GetActorEffectValue",
            "(Ljava/lang/String;)F",
            false,
        ),
        test_native_method(9, "CodexActor", "GetActorEffectIntParam", "(I)I", false),
        test_native_method(10, "CodexActor", "GetActorEffectFloatParam", "(I)F", false),
        test_native_method(12, "CodexActor", "ComputeActorEffectsValue", "(II)F", false),
        test_native_method(13, "CodexActor", "ExpandActorEffect", "(IIZ)Z", false),
        test_native_method(
            14,
            "CodexActor",
            "ExpandActorEffect",
            "(Ljava/lang/String;IZ)Z",
            false,
        ),
    ])
}

#[test]
pub(crate) fn actor_frenzy_methods_manage_effect_lifecycle() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_frenzy none 0 none 24 0 5 0x40 0 0 0 0 0 0 0 0 0 0\n\
          ef_frz_strength none 0 none 3 0 5 0x0 0 0 0 20 20 20 20 20 20\n\
          ef_frz_dexterity none 0 none 3 1 5 0x0 0 0 0 -10 -10 -10 -10 -10 -10\n\
          ef_decreasefrenzy none 0 none 2 8 5 0x0 2000 0 0 -2 -4 -6 -8 -10 -12\n\
          ef_decreasefrenzyfast none 0 none 2 8 5 0x0 500 0 0 -2 -4 -6 -8 -10 -12\n",
    ));
    host.seed_actor_base_stat_bits(22, 0, 50.0f32.to_bits());
    host.seed_actor_base_stat_bits(22, 1, 50.0f32.to_bits());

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
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 0)), 70.0);
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 1)), 40.0);

    let frenzy_name = Some(host.intern_host_string("ef_frenzy"));
    let strength_name = Some(host.intern_host_string("ef_frz_strength"));
    let dexterity_name = Some(host.intern_host_string("ef_frz_dexterity"));
    let fast_decay_name = Some(host.intern_host_string("ef_decreasefrenzyfast"));
    let normal_decay_name = Some(host.intern_host_string("ef_decreasefrenzy"));
    assert_ne!(host.find_actor_effect_by_name(22, frenzy_name), 0);
    assert_ne!(host.find_actor_effect_by_name(22, strength_name), 0);
    assert_ne!(host.find_actor_effect_by_name(22, dexterity_name), 0);
    let fast_decay_guid = host.find_actor_effect_by_name(22, fast_decay_name);
    assert_ne!(fast_decay_guid, 0);
    assert_eq!(
        host.actor_effects_by_guid
            .get(&fast_decay_guid)
            .map(|effect| effect.level),
        Some(1)
    );
    assert_eq!(host.find_actor_effect_by_name(22, normal_decay_name), 0);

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
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 0)), 50.0);
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 1)), 50.0);
    assert_eq!(host.find_actor_effect_by_name(22, frenzy_name), 0);
    assert_eq!(host.find_actor_effect_by_name(22, strength_name), 0);
    assert_eq!(host.find_actor_effect_by_name(22, dexterity_name), 0);
    assert_eq!(host.find_actor_effect_by_name(22, fast_decay_name), 0);
    let normal_decay_guid = host.find_actor_effect_by_name(22, normal_decay_name);
    assert_ne!(normal_decay_guid, 0);
    assert_eq!(
        host.actor_effects_by_guid
            .get(&normal_decay_guid)
            .map(|effect| effect.level),
        Some(0)
    );
}

#[test]
pub(crate) fn actor_effect_add_is_immediate_and_seed_is_idempotent_with_level_indexing() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_level_zero none 0 none 3 0 5 0x0 0 0 0 5 10 15 20 25 30\n\
          ef_value_delta none 0 none 1 6 5 0x0 0 0 0 1 1 1 1 1 1\n",
    ));
    host.seed_actor_base_stat_bits(22, 0, 20.0f32.to_bits());
    host.seed_actor_base_stat_bits(22, 6, 50.0f32.to_bits());
    host.seed_actor_base_stat_bits(22, 16, 100.0f32.to_bits());

    let level_guid = host
        .add_actor_effect_by_level(22, "ef_level_zero", 0, 0)
        .expect("level effect");
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 0)), 25.0);
    let level_name = host
        .actor_effects_by_guid
        .get(&level_guid)
        .and_then(|effect| effect.effect_name);
    host.seed_actor_effect(
        22,
        level_guid,
        level_name,
        0,
        0.0f32.to_bits(),
        0,
        0.0f32.to_bits(),
    );
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 0)), 25.0);

    let value_guid = host
        .add_actor_effect_by_value(22, "ef_value_delta", 5.0f32.to_bits(), 0)
        .expect("value effect");
    assert_eq!(f32::from_bits(host.actor_base_stat_bits(22, 6)), 55.0);
    let value_name = host
        .actor_effects_by_guid
        .get(&value_guid)
        .and_then(|effect| effect.effect_name);
    host.seed_actor_effect(
        22,
        value_guid,
        value_name,
        -1,
        5.0f32.to_bits(),
        0,
        0.0f32.to_bits(),
    );
    assert_eq!(f32::from_bits(host.actor_base_stat_bits(22, 6)), 55.0);
}

#[test]
pub(crate) fn actor_effect_level_add_clamps_only_above_max_level() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_level none 0 none 19 0 5 0x0 0 0 0 1 2 3 4 5 6\n",
    ));
    host.register_string(100, "ef_level");

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddActorEffectByLevel",
            descriptor: "(Ljava/lang/String;IIIIIF)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(100),
                CodexHostValue::Int(5000),
                CodexHostValue::Int(99),
                CodexHostValue::Int(7),
                CodexHostValue::Int(0),
                CodexHostValue::Int(0),
                CodexHostValue::FloatBits(0.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert_eq!(
        host.actor_effects_by_guid
            .get(&1)
            .map(|effect| effect.level),
        Some(5)
    );
    assert_eq!(
        host.actor_effect_resolved_value(*host.actor_effects_by_guid.get(&1).unwrap()),
        Some(6.0)
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorAddEffect { level: 5, .. })
    ));

    let helper_guid = host
        .add_actor_effect_by_level(22, "ef_level", 42, 5000)
        .expect("helper effect");
    assert_eq!(
        host.actor_effects_by_guid
            .get(&helper_guid)
            .map(|effect| effect.level),
        Some(5)
    );
}

#[test]
pub(crate) fn queued_effect_removal_by_guid_forgets_effect_and_emits_command() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_actor_effect(22, 77, None, 1, 0, 0, 0);

    assert!(host.queue_remove_actor_effect_by_guid(22, 77));
    let command_count = host.world_commands().len();
    assert!(!host.queue_remove_actor_effect_by_guid(22, 77));
    assert_eq!(host.world_commands().len(), command_count);
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorRemoveEffect {
            actor_guid: 22,
            effect_guid: 77,
            effect_name: None,
        })
    ));
}

#[test]
pub(crate) fn actor_effect_remove_methods_emit_no_command_on_missing_instance() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.register_string(100, "ef_missing");
    let command_count = host.world_commands().len();

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "RemoveActorEffect",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(77)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(host.world_commands().len(), command_count);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "RemoveActorEffect",
            descriptor: "(Ljava/lang/String;)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Object(100)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(host.world_commands().len(), command_count);
}

#[test]
pub(crate) fn actor_effect_removal_by_name_only_removes_first_matching_instance() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_hide none 0 none 19 0 5 0x0 0 0 0 2 2 2 2 2 2\n",
    ));
    host.register_string(100, "ef_hide");
    host.seed_actor_effect(22, 10, Some(100), 0, 0, 0, 0);
    host.seed_actor_effect(22, 11, Some(100), 0, 0, 0, 0);

    assert_eq!(host.find_actor_effect_by_name(22, Some(100)), 10);
    assert_eq!(host.actor_effect_guid_for_type(22, 19, 0), Some(10));
    assert_eq!(host.actor_effect_type_value(22, 19, 0), 4.0);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "RemoveActorEffect",
            descriptor: "(Ljava/lang/String;)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Object(100)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorRemoveEffect {
            actor_guid: 22,
            effect_guid: 10,
            effect_name: Some(100),
        })
    ));
    assert_eq!(host.find_actor_effect_by_name(22, Some(100)), 11);
    assert_eq!(host.actor_effect_guid_for_type(22, 19, 0), Some(11));
    assert_eq!(host.actor_effect_type_value(22, 19, 0), 2.0);
}

#[test]
pub(crate) fn actor_effect_flag_four_purges_weaker_matching_effects_without_adding_instance() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_poison none 0 none 8 8 5 0x0 0 0 0 2 4 6 8 10 12\n\
          ef_cure none 0 none 8 8 5 0x4 0 0 0 2 4 6 8 10 12\n",
    ));
    host.register_string(100, "ef_poison");
    host.register_string(101, "ef_cure");
    host.seed_actor_effect(22, 10, Some(100), 0, 0, 0, 0);
    host.seed_actor_effect(22, 11, Some(100), 1, 0, 0, 0);
    host.seed_actor_effect(22, 12, Some(100), 2, 0, 0, 0);

    let command_start = host.world_commands().len();
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddActorEffectByLevel",
            descriptor: "(Ljava/lang/String;IIIIIF)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(101),
                CodexHostValue::Int(5000),
                CodexHostValue::Int(1),
                CodexHostValue::Int(7),
                CodexHostValue::Int(0),
                CodexHostValue::Int(0),
                CodexHostValue::FloatBits(0.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );

    assert_eq!(host.find_actor_effect_by_name(22, Some(101)), 0);
    assert_eq!(host.find_actor_effect_by_name(22, Some(100)), 12);
    assert_eq!(host.actor_effect_guid_for_type(22, 8, 8), Some(12));
    assert_eq!(
        &host.world_commands()[command_start..],
        &[
            RuntimeWorldCommand::ActorRemoveEffect {
                actor_guid: 22,
                effect_guid: 10,
                effect_name: None,
            },
            RuntimeWorldCommand::ActorRemoveEffect {
                actor_guid: 22,
                effect_guid: 11,
                effect_name: None,
            },
        ]
    );
}

#[test]
pub(crate) fn thing_visual_effect_methods_emit_runtime_commands() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SetScale",
            descriptor: "(FF)V",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatBits(2.5f32.to_bits()),
                CodexHostValue::FloatBits(1.25f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingSetScale {
            thing_guid: 22,
            scale_bits: Some(scale_bits),
            scale_array: None,
            scale_vector_bits: None,
            ramp_time_bits,
        }) if *scale_bits == 2.5f32.to_bits()
            && *ramp_time_bits == 1.25f32.to_bits()
    ));

    let vector_bits = [0.5f32.to_bits(), 2.0f32.to_bits(), 4.0f32.to_bits()];
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SetScale",
            descriptor: "([FF)V",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatArray3Handle(88, vector_bits),
                CodexHostValue::FloatBits(3.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingSetScale {
            thing_guid: 22,
            scale_bits: None,
            scale_array: Some(88),
            scale_vector_bits: Some(bits),
            ramp_time_bits,
        }) if *bits == vector_bits && *ramp_time_bits == 3.0f32.to_bits()
    ));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SetShell",
            descriptor: "(Ljava/lang/String;IFFFF)V",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(77),
                CodexHostValue::Int(3),
                CodexHostValue::FloatBits(0.25f32.to_bits()),
                CodexHostValue::FloatBits(0.75f32.to_bits()),
                CodexHostValue::FloatBits(1.5f32.to_bits()),
                CodexHostValue::FloatBits(2.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingSetShell {
            thing_guid: 22,
            material_name: Some(77),
            flags: 3,
            start_alpha_bits,
            end_alpha_bits,
            ramp_time_bits,
            scale_bits,
        }) if *start_alpha_bits == 0.25f32.to_bits()
            && *end_alpha_bits == 0.75f32.to_bits()
            && *ramp_time_bits == 1.5f32.to_bits()
            && *scale_bits == 2.0f32.to_bits()
    ));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "EndShell",
            descriptor: "()V",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingEndShell { thing_guid: 22 })
    ));
}

#[test]
pub(crate) fn runtime_actor_effect_methods_return_findable_handles() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_poison none 0 none 8 8 5 0x40 2000 0 0 1 2 3 4 5 6\n",
    ));
    host.register_string(100, "ef_poison");

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddActorEffectByLevel",
            descriptor: "(Ljava/lang/String;IIIIIF)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(100),
                CodexHostValue::Int(5000),
                CodexHostValue::Int(2),
                CodexHostValue::Int(7),
                CodexHostValue::Int(0),
                CodexHostValue::Int(0),
                CodexHostValue::FloatBits(0.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorAddEffect {
            actor_guid: 22,
            effect_guid: 1,
            effect_name: Some(100),
            duration: 5000,
            level: 2,
            creator_guid: 7,
            ..
        })
    ));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "FindActorEffect",
            descriptor: "(Ljava/lang/String;)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Object(100)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "FindActorEffect",
            descriptor: "(II)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Int(8),
                CodexHostValue::Int(8),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "FindActorEffect",
            descriptor: "(I)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(1)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorEffectLevel",
            descriptor: "(I)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(1)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(2))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorEffectValue",
            descriptor: "(I)F",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(1)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(3.0f32.to_bits()))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorEffectIntParam",
            descriptor: "(I)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(1)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "RemoveActorEffect",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(1)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorRemoveEffect {
            actor_guid: 22,
            effect_guid: 1,
            effect_name: None,
        })
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "FindActorEffect",
            descriptor: "(Ljava/lang/String;)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Object(100)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "FindActorEffect",
            descriptor: "(II)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Int(8),
                CodexHostValue::Int(8),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
}

#[test]
pub(crate) fn actor_expand_effect_methods_emit_deadline_mode_for_guid_and_name() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.register_string(100, "ef_poison");
    host.seed_actor_effect(22, 77, Some(100), 0, 0, 0, 0);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ExpandActorEffect",
            descriptor: "(IIZ)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Int(77),
                CodexHostValue::Int(500),
                CodexHostValue::Boolean(true),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorExpandEffect {
            actor_guid: 22,
            effect_guid: 77,
            duration: 500,
            append_duration: true,
        })
    ));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ExpandActorEffect",
            descriptor: "(Ljava/lang/String;IZ)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(100),
                CodexHostValue::Int(250),
                CodexHostValue::Boolean(false),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorExpandEffect {
            actor_guid: 22,
            effect_guid: 77,
            duration: 250,
            append_duration: false,
        })
    ));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ExpandActorEffect",
            descriptor: "(IIZ)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Int(999),
                CodexHostValue::Int(100),
                CodexHostValue::Boolean(true),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
}

#[test]
pub(crate) fn actor_effect_level_getters_use_missing_and_by_value_sentinels() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.register_string(100, "ef_value");

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorEffectLevel",
            descriptor: "(I)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(77)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(-2))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorEffectLevel",
            descriptor: "(Ljava/lang/String;)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Object(100)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(-2))
    );

    host.seed_actor_effect(22, 77, Some(100), -1, 3.5f32.to_bits(), 0, 0);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorEffectLevel",
            descriptor: "(I)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(77)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(-1))
    );
}

#[test]
pub(crate) fn runtime_actor_effects_aggregate_hide_and_sense_levels() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_hide none 0 none 19 0 5 0x0 0 0 0 1 2 3 4 5 6\n\
          ef_sense none 0 none 20 0 5 0x0 0 0 0 1 2 3 4 5 6\n",
    ));
    host.register_string(100, "ef_hide");
    host.register_string(101, "ef_sense");

    let add_level = |host: &mut RuntimeCodexHost, effect_name: u32, level: i32| {
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddActorEffectByLevel",
            descriptor: "(Ljava/lang/String;IIIIIF)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(effect_name),
                CodexHostValue::Int(5000),
                CodexHostValue::Int(level),
                CodexHostValue::Int(7),
                CodexHostValue::Int(0),
                CodexHostValue::Int(0),
                CodexHostValue::FloatBits(0.0f32.to_bits()),
            ],
        })
    };

    assert!(matches!(
        add_level(&mut host, 100, 2),
        CodexNativeOutcome::Returned(_)
    ));
    assert!(matches!(
        add_level(&mut host, 100, 3),
        CodexNativeOutcome::Returned(_)
    ));
    assert!(matches!(
        add_level(&mut host, 101, 4),
        CodexNativeOutcome::Returned(_)
    ));
    assert_eq!(host.actor_additive_effect_type_value(22, 19, 0), Some(7.0));
    assert_eq!(host.actor_additive_effect_type_value(22, 20, 0), Some(5.0));
}

#[test]
pub(crate) fn runtime_actor_effect_composer_matches_neutral_and_modes() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_cost_mul none 0 none 31 0 6 0x0 0 0 0 0.5 0.5 0.5 0.5 0.5 0.5\n\
          ef_cost_add none 0 none 31 0 5 0x0 0 0 0 0.25 0.25 0.25 0.25 0.25 0.25\n\
          ef_hide_add none 0 none 19 0 5 0x0 0 0 0 2 2 2 2 2 2\n\
          ef_move_mul none 0 none 17 0 6 0x0 0 0 0 0.5 0.5 0.5 0.5 0.5 0.5\n\
          ef_move_mul_b none 0 none 17 0 6 0x0 0 0 0 0.5 0.5 0.5 0.5 0.5 0.5\n\
          ef_attack_mul none 0 none 18 0 6 0x0 0 0 0 1.5 1.5 1.5 1.5 1.5 1.5\n",
    ));
    host.register_string(110, "ef_cost_mul");
    host.register_string(111, "ef_cost_add");
    host.register_string(112, "ef_hide_add");
    host.register_string(113, "ef_move_mul");
    host.register_string(114, "ef_move_mul_b");
    host.register_string(115, "ef_attack_mul");

    assert_eq!(host.effect_type_for_name("ef_move_mul"), Some((17, 0)));
    assert_eq!(host.actor_effect_type_value(22, 31, 0), 1.0);
    assert_eq!(host.actor_effect_type_value(22, 17, 0), 1.0);
    assert_eq!(host.actor_effect_type_value(22, 19, 0), 0.0);

    host.seed_actor_effect(22, 1, Some(110), 1, 0, 0, 0);
    assert_eq!(host.actor_effect_type_value(22, 31, 0), 0.5);

    // The compose mode is taken from the first matching effect and applied
    // to the rest of that type/subtype chain.
    host.seed_actor_effect(22, 2, Some(111), 1, 0, 0, 0);
    assert_eq!(host.actor_effect_type_value(22, 31, 0), 0.125);

    host.seed_actor_effect(22, 3, Some(112), 1, 0, 0, 0);
    assert_eq!(host.actor_effect_type_value(22, 19, 0), 2.0);
    assert_eq!(host.actor_additive_effect_type_value(22, 19, 0), Some(2.0));

    host.seed_actor_effect(22, 4, Some(113), 1, 0, 0, 0);
    assert_eq!(host.actor_effect_type_value(22, 17, 0), 0.5);
    assert_eq!(host.actor_additive_effect_type_value(22, 17, 0), None);
    host.seed_actor_effect(22, 5, Some(114), 1, 0, 0, 0);
    assert_eq!(host.actor_effect_type_value(22, 17, 0), 0.25);
    host.seed_actor_effect(22, 6, Some(115), 1, 0, 0, 0);
    assert_eq!(host.actor_effect_type_value(22, 18, 0), 1.5);
    assert_eq!(host.actor_additive_effect_type_value(22, 18, 0), None);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ComputeActorEffectsValue",
            descriptor: "(II)F",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Int(17),
                CodexHostValue::Int(0),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(0.25f32.to_bits()))
    );
}

#[test]
pub(crate) fn runtime_actor_effect_composer_keeps_type_21_active_until_last_overlap_is_removed() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_action_disable_a none 0 none 33 0 5 0x0 0 0 0 1 1 1 1 1 1\n\
          ef_action_disable_b none 0 none 33 0 5 0x0 0 0 0 1 1 1 1 1 1\n",
    ));
    host.register_string(120, "ef_action_disable_a");
    host.register_string(121, "ef_action_disable_b");

    assert_eq!(host.actor_effect_type_value(22, 0x21, 0), 0.0);
    host.seed_actor_effect(22, 1, Some(120), 1, 0, 0, 0);
    host.seed_actor_effect(22, 2, Some(121), 1, 0, 0, 0);
    assert_eq!(host.actor_effect_type_value(22, 0x21, 0), 2.0);

    host.seed_actor_effect_removed(22, 1, None);
    assert_eq!(host.actor_effect_type_value(22, 0x21, 0), 1.0);
    host.seed_actor_effect_removed(22, 2, None);
    assert_eq!(host.actor_effect_type_value(22, 0x21, 0), 0.0);
}

#[test]
pub(crate) fn actor_effect_add_remove_recomposes_effective_stats_and_soak() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_dex_a none 0 none 3 1 5 0x0 0 0 0 5 5 5 5 5 5\n\
          ef_dex_b none 0 none 3 1 5 0x0 0 0 0 7 7 7 7 7 7\n\
          ef_soak_a none 0 none 6 1 5 0x0 0 0 0 10 10 10 10 10 10\n\
          ef_soak_b none 0 none 6 1 5 0x0 0 0 0 15 15 15 15 15 15\n",
    ));
    host.register_string(130, "ef_dex_a");
    host.register_string(131, "ef_dex_b");
    host.register_string(132, "ef_soak_a");
    host.register_string(133, "ef_soak_b");
    host.seed_actor_base_stat_bits(22, 1, 20.0f32.to_bits());
    let mut base_soak = [0u32; 10];
    base_soak[1] = 3.0f32.to_bits();
    host.seed_actor_base_soak_bits(22, base_soak);

    host.seed_actor_effect(22, 1, Some(130), 1, 0, 0, 0);
    host.seed_actor_effect(22, 2, Some(132), 1, 0, 0, 0);
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 1)), 25.0);
    assert_eq!(f32::from_bits(host.actor_soak_bits(22)[1]), 13.0);

    host.seed_actor_effect(22, 3, Some(131), 1, 0, 0, 0);
    host.seed_actor_effect(22, 4, Some(133), 1, 0, 0, 0);
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 1)), 32.0);
    assert_eq!(f32::from_bits(host.actor_soak_bits(22)[1]), 28.0);
    assert_eq!(
        f32::from_bits(
            host.actor_damage_soak_inputs(22)
                .expect("soak inputs")
                .soak_bits[1]
        ),
        28.0
    );

    host.seed_actor_effect_removed(22, 1, None);
    host.seed_actor_effect_removed(22, 2, None);
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 1)), 27.0);
    assert_eq!(f32::from_bits(host.actor_soak_bits(22)[1]), 18.0);

    host.seed_actor_effect_removed(22, 3, None);
    host.seed_actor_effect_removed(22, 4, None);
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 1)), 20.0);
    assert_eq!(f32::from_bits(host.actor_soak_bits(22)[1]), 3.0);
}

#[test]
pub(crate) fn hidden_actor_effect_flag_excludes_instance_from_codex_lookup_and_composition() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_hidden none 0 none 17 0 5 0x0 0 0 0 2 2 2 2 2 2\n",
    ));
    host.register_string(170, "ef_hidden");

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddActorEffectByLevel",
            descriptor: "(Ljava/lang/String;IIIIIF)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(170),
                CodexHostValue::Int(5000),
                CodexHostValue::Int(0),
                CodexHostValue::Int(7),
                CodexHostValue::Int(0x0200_0000),
                CodexHostValue::Int(0),
                CodexHostValue::FloatBits(0.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert_eq!(host.find_actor_effect_by_guid(22, 1), 0);
    assert_eq!(host.find_actor_effect_by_name(22, Some(170)), 0);
    assert_eq!(host.actor_effect_guid_for_type(22, 17, 0), None);
    assert_eq!(host.actor_effect_type_value(22, 17, 0), 1.0);
    assert_eq!(host.actor_additive_effect_type_value(22, 17, 0), None);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "RemoveActorEffect",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(1)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
}

#[test]
pub(crate) fn actor_effect_name_lookup_matches_case_insensitive_string_semantics() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_poison none 0 none 8 8 5 0x0 0 0 0 1 1 1 1 1 1\n",
    ));
    host.register_string(180, "ef_poison");
    host.register_string(181, "EF_POISON");
    host.seed_actor_effect(22, 77, Some(180), 0, 0, 0, 0);

    assert_eq!(host.find_actor_effect_by_name(22, Some(181)), 77);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "FindActorEffect",
            descriptor: "(Ljava/lang/String;)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Object(181)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(77))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "RemoveActorEffect",
            descriptor: "(Ljava/lang/String;)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Object(181)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
}

#[test]
pub(crate) fn codex_add_marks_instant_effect_consumed_after_side_effect() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_instant_stat none 0 none 1 1 5 0x0 0 0 0 10 10 10 10 10 10\n",
    ));
    host.register_string(190, "ef_instant_stat");
    host.seed_actor_base_stat_bits(22, 1, 20.0f32.to_bits());

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddActorEffectByLevel",
            descriptor: "(Ljava/lang/String;IIIIIF)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(190),
                CodexHostValue::Int(5000),
                CodexHostValue::Int(0),
                CodexHostValue::Int(7),
                CodexHostValue::Int(0),
                CodexHostValue::Int(0),
                CodexHostValue::FloatBits(0.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert_eq!(f32::from_bits(host.actor_base_stat_bits(22, 1)), 30.0);
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 1)), 30.0);
    assert_eq!(host.actor_effect_type_value(22, 1, 1), 0.0);
    assert_eq!(host.actor_additive_effect_type_value(22, 1, 1), None);
    assert_eq!(host.find_actor_effect_by_guid(22, 1), 1);
}

#[test]
pub(crate) fn type_one_effect_applies_permanent_base_stat_delta_without_remove_rollback() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_dex_bonus none 0 none 3 1 5 0x0 0 0 0 7 7 7 7 7 7\n\
          ef_dex_instant none 0 none 1 1 5 0x40 0 0 0 10 10 10 10 10 10\n",
    ));
    host.register_string(140, "ef_dex_bonus");
    host.register_string(141, "ef_dex_instant");
    host.seed_actor_base_stat_bits(22, 1, 20.0f32.to_bits());

    host.seed_actor_effect(22, 1, Some(140), 1, 0, 0, 0);
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 1)), 27.0);

    host.seed_actor_effect(22, 2, Some(141), 1, 0, 0, 0);
    assert_eq!(f32::from_bits(host.actor_base_stat_bits(22, 1)), 30.0);
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 1)), 37.0);

    host.seed_actor_effect_removed(22, 2, None);
    assert_eq!(f32::from_bits(host.actor_base_stat_bits(22, 1)), 30.0);
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 1)), 37.0);

    host.seed_actor_effect_removed(22, 1, None);
    assert_eq!(f32::from_bits(host.actor_base_stat_bits(22, 1)), 30.0);
    assert_eq!(f32::from_bits(host.actor_stat_bits(22, 1)), 30.0);
}

#[test]
pub(crate) fn type_four_effect_applies_permanent_base_soak_delta_without_remove_rollback() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_soak_bonus none 0 none 6 1 5 0x0 0 0 0 10 10 10 10 10 10\n\
          ef_soak_instant none 0 none 4 1 5 0x0 0 0 0 5 5 5 5 5 5\n",
    ));
    host.register_string(160, "ef_soak_bonus");
    host.register_string(161, "ef_soak_instant");
    let mut base_soak = [0u32; 10];
    base_soak[1] = 3.0f32.to_bits();
    host.seed_actor_base_soak_bits(22, base_soak);

    host.seed_actor_effect(22, 1, Some(160), 1, 0, 0, 0);
    host.seed_actor_effect(22, 2, Some(161), 1, 0, 0, 0);
    assert_eq!(f32::from_bits(host.actor_base_soak_bits(22)[1]), 8.0);
    assert_eq!(f32::from_bits(host.actor_soak_bits(22)[1]), 18.0);

    host.seed_actor_effect_removed(22, 2, None);
    assert_eq!(f32::from_bits(host.actor_base_soak_bits(22)[1]), 8.0);
    assert_eq!(f32::from_bits(host.actor_soak_bits(22)[1]), 18.0);

    host.seed_actor_effect_removed(22, 1, None);
    assert_eq!(f32::from_bits(host.actor_base_soak_bits(22)[1]), 8.0);
    assert_eq!(f32::from_bits(host.actor_soak_bits(22)[1]), 8.0);
}

#[test]
pub(crate) fn runtime_actor_effects_aggregate_team_friendly_by_value() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_team none 0 none 35 0 5 0x0 0 0 0 0 0 0 0 0 0\n",
    ));
    host.register_string(100, "ef_team");

    let add = |host: &mut RuntimeCodexHost, value: f32| {
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddActorEffectByValue",
            descriptor: "(Ljava/lang/String;IFIIIF)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(100),
                CodexHostValue::Int(5000),
                CodexHostValue::FloatBits(value.to_bits()),
                CodexHostValue::Int(7),
                CodexHostValue::Int(0),
                CodexHostValue::Int(0),
                CodexHostValue::FloatBits(0.0f32.to_bits()),
            ],
        })
    };

    assert_eq!(
        add(&mut host, 4.0),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert_eq!(
        add(&mut host, 6.0),
        CodexNativeOutcome::Returned(CodexHostValue::Int(2))
    );
    assert_eq!(host.actor_additive_effect_type_value(22, 35, 0), Some(10.0));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "RemoveActorEffect",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(1)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.actor_additive_effect_type_value(22, 35, 0), Some(6.0));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "RemoveActorEffect",
            descriptor: "(I)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(2)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.actor_additive_effect_type_value(22, 35, 0), None);
}
