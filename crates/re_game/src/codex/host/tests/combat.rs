//! Tests: combat, damage and weapon host methods.

use super::*;

#[test]
pub(crate) fn seeded_actor_max_health_controls_actor_health_methods() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_actor_health_profile_bits(22, 100.0f32.to_bits(), 350.0f32.to_bits());

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorHealth",
            descriptor: "()F",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(100.0f32.to_bits()))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorMaxHealth",
            descriptor: "()F",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(350.0f32.to_bits()))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "SetActorMaxHealth",
            descriptor: "(F)F",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatBits(400.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(350.0f32.to_bits()))
    );
    assert_eq!(f32::from_bits(host.actor_max_health_bits(22)), 400.0);
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorSetMaxHealth {
            actor_guid: 22,
            old_max_health_bits,
            new_max_health_bits,
        }) if *old_max_health_bits == 350.0f32.to_bits()
            && *new_max_health_bits == 400.0f32.to_bits()
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "DamageActor",
            descriptor: "(FII)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatBits(25.0f32.to_bits()),
                CodexHostValue::Int(DAMAGE_TYPE_NORMAL),
                CodexHostValue::Int(7),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(f32::from_bits(host.actor_health_bits(22)), 75.0);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "HealActor",
            descriptor: "(F)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatBits(1000.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(f32::from_bits(host.actor_health_bits(22)), 400.0);
}

#[test]
pub(crate) fn actor_base_soak_methods_use_seeded_values_and_return_old_value() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    let mut soak = [0u32; 10];
    soak[2] = 7.5f32.to_bits();
    host.seed_actor_base_soak_bits(22, soak);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorBaseSoak",
            descriptor: "(I)F",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(2)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(7.5f32.to_bits()))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "SetActorBaseSoak",
            descriptor: "(IF)F",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Int(2),
                CodexHostValue::FloatBits(11.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(7.5f32.to_bits()))
    );
    assert_eq!(f32::from_bits(host.actor_base_soak_bits(22)[2]), 11.0);
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorSetBaseSoak {
            actor_guid: 22,
            soak_index: 2,
            old_soak_bits,
            new_soak_bits,
        }) if *old_soak_bits == 7.5f32.to_bits() && *new_soak_bits == 11.0f32.to_bits()
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorBaseSoak",
            descriptor: "(I)F",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(10)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(0))
    );
    host.register_thing_kind(33, RuntimeThingKind::Weapon);
    host.actor_base_soak_bits_by_guid.insert(33, soak);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorBaseSoak",
            descriptor: "(I)F",
            static_method: false,
            args: &[CodexHostValue::Object(33), CodexHostValue::Int(2)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(0))
    );
}

#[test]
pub(crate) fn projectile_methods_match_field_contract() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    let projectile_guid = host
        .fire_projectile_at_thing(22, "test_projectile", 33, None)
        .expect("projectile");
    assert_eq!(
        host.thing_kinds_by_guid.get(&projectile_guid),
        Some(&RuntimeThingKind::Projectile)
    );

    let call = |method_name: &'static str, descriptor: &'static str, args: Vec<CodexHostValue>| {
        CodexNativeCall {
            class_name: "CodexProjectile",
            method_name,
            descriptor,
            static_method: false,
            args: Box::leak(args.into_boxed_slice()),
        }
    };

    assert_eq!(
        host.call_native(call(
            "GetProjectileDamage",
            "()I",
            vec![CodexHostValue::Object(projectile_guid as u32)],
        )),
        CodexNativeOutcome::Returned(CodexHostValue::Int(10))
    );
    assert_eq!(
        host.call_native(call(
            "SetProjectileDamage",
            "(I)I",
            vec![
                CodexHostValue::Object(projectile_guid as u32),
                CodexHostValue::Int(37),
            ],
        )),
        CodexNativeOutcome::Returned(CodexHostValue::Int(10))
    );
    assert_eq!(
        host.call_native(call(
            "SetProjectileDamage",
            "(I)I",
            vec![
                CodexHostValue::Object(projectile_guid as u32),
                CodexHostValue::Int(51),
            ],
        )),
        CodexNativeOutcome::Returned(CodexHostValue::Int(37))
    );
    assert_eq!(
        host.call_native(call(
            "GetProjectileDamageType",
            "()I",
            vec![CodexHostValue::Object(projectile_guid as u32)],
        )),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(call(
            "SetProjectileDamageType",
            "(I)I",
            vec![
                CodexHostValue::Object(projectile_guid as u32),
                CodexHostValue::Int(4),
            ],
        )),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    let command_count = host.world_commands().len();
    assert_eq!(
        host.call_native(call(
            "SetProjectileDamageType",
            "(I)I",
            vec![
                CodexHostValue::Object(projectile_guid as u32),
                CodexHostValue::Int(10),
            ],
        )),
        CodexNativeOutcome::Returned(CodexHostValue::Int(-1))
    );
    assert_eq!(host.world_commands().len(), command_count);

    assert_eq!(
        host.call_native(call(
            "SetProjectileFlags",
            "(I)I",
            vec![
                CodexHostValue::Object(projectile_guid as u32),
                CodexHostValue::Int(0x12),
            ],
        )),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(call(
            "ClearProjectileFlags",
            "(I)I",
            vec![
                CodexHostValue::Object(projectile_guid as u32),
                CodexHostValue::Int(0x10),
            ],
        )),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x12))
    );
    assert_eq!(
        host.call_native(call(
            "GetProjectileFlags",
            "()I",
            vec![CodexHostValue::Object(projectile_guid as u32)],
        )),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x02))
    );
    assert_eq!(
        host.call_native(call(
            "GetProjectileOwner",
            "()I",
            vec![CodexHostValue::Object(projectile_guid as u32)],
        )),
        CodexNativeOutcome::Returned(CodexHostValue::Int(22))
    );
    assert_eq!(
        host.call_native(call(
            "SetProjectileOwner",
            "(I)I",
            vec![
                CodexHostValue::Object(projectile_guid as u32),
                CodexHostValue::Int(44),
            ],
        )),
        CodexNativeOutcome::Returned(CodexHostValue::Int(22))
    );
}

#[test]
pub(crate) fn fired_projectile_inherits_seeded_template_defaults() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_projectile_template_defaults("Bolt", 0x140, 35, 2);

    let projectile_guid = host
        .fire_projectile_at_thing(22, "bolt", 33, None)
        .expect("projectile");
    assert_eq!(
        host.projectile_flags_by_guid.get(&projectile_guid),
        Some(&0x140)
    );
    assert_eq!(
        host.projectile_damage_by_guid.get(&projectile_guid),
        Some(&35)
    );
    assert_eq!(
        host.projectile_damage_type_by_guid.get(&projectile_guid),
        Some(&2)
    );
    assert!(host.world_commands().iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ProjectileSetFlags {
            projectile_guid: guid,
            old_flags: 0,
            new_flags: 0x140,
            changed_flags: 0x140,
        } if *guid == projectile_guid
    )));
    assert!(host.world_commands().iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ProjectileSetDamage {
            projectile_guid: guid,
            old_damage: 10,
            new_damage: 35,
        } if *guid == projectile_guid
    )));
    assert!(host.world_commands().iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ProjectileSetDamageType {
            projectile_guid: guid,
            old_damage_type: 0,
            new_damage_type: 2,
        } if *guid == projectile_guid
    )));
}

#[test]
pub(crate) fn projectile_fire_methods_preserve_array_payloads() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.register_string(100, "Bolt");
    let offset = [1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()];
    let target = [40.0f32.to_bits(), 50.0f32.to_bits(), 60.0f32.to_bits()];

    let at_thing = host.call_native(CodexNativeCall {
        class_name: "CodexThing",
        method_name: "FireProjectileAtThing",
        descriptor: "(Ljava/lang/String;I[F)I",
        static_method: false,
        args: &[
            CodexHostValue::Object(22),
            CodexHostValue::Object(100),
            CodexHostValue::Int(33),
            CodexHostValue::FloatArray3Handle(201, offset),
        ],
    });
    let CodexNativeOutcome::Returned(CodexHostValue::Int(at_thing_guid)) = at_thing else {
        panic!("unexpected AtThing result: {at_thing:?}");
    };
    assert_ne!(at_thing_guid, 0);
    assert!(matches!(
        host.world_commands().iter().find(|command| matches!(
            command,
            RuntimeWorldCommand::ThingFireProjectileAtThing { projectile_guid, .. }
                if *projectile_guid == at_thing_guid
        )),
        Some(RuntimeWorldCommand::ThingFireProjectileAtThing {
            fire_offset_array: Some(201),
            fire_offset_bits: Some(bits),
            ..
        }) if *bits == offset
    ));

    let at_pos = host.call_native(CodexNativeCall {
        class_name: "CodexThing",
        method_name: "FireProjectileAtPos",
        descriptor: "(Ljava/lang/String;[F[F)I",
        static_method: false,
        args: &[
            CodexHostValue::Object(22),
            CodexHostValue::Object(100),
            CodexHostValue::FloatArray3Handle(202, target),
            CodexHostValue::FloatArray3Handle(203, offset),
        ],
    });
    let CodexNativeOutcome::Returned(CodexHostValue::Int(at_pos_guid)) = at_pos else {
        panic!("unexpected AtPos result: {at_pos:?}");
    };
    assert_ne!(at_pos_guid, 0);
    assert!(matches!(
        host.world_commands().iter().find(|command| matches!(
            command,
            RuntimeWorldCommand::ThingFireProjectileAtPos { projectile_guid, .. }
                if *projectile_guid == at_pos_guid
        )),
        Some(RuntimeWorldCommand::ThingFireProjectileAtPos {
            target_position_array: Some(202),
            target_position_bits: Some(target_bits),
            fire_offset_array: Some(203),
            fire_offset_bits: Some(offset_bits),
            ..
        }) if *target_bits == target && *offset_bits == offset
    ));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "FireProjectileAtPos",
            descriptor: "(Ljava/lang/String;[F[F)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(100),
                CodexHostValue::Null,
                CodexHostValue::Null,
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
}

#[test]
pub(crate) fn projectile_is_moving_matches_dynamic_velocity_threshold() {
    let mut host = RuntimeCodexHost::new(test_catalog(Vec::new()));
    host.register_thing_kind(22, RuntimeThingKind::Projectile);
    host.seed_thing_move_type(22, 3);

    host.seed_thing_velocity_bits(
        22,
        [0.001f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()],
        false,
    );
    assert_eq!(
        host.thing_is_moving(&[CodexHostValue::Object(22)]),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );

    host.seed_thing_velocity_bits(
        22,
        [0.00101f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()],
        false,
    );
    assert_eq!(
        host.thing_is_moving(&[CodexHostValue::Object(22)]),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );

    host.seed_thing_velocity_bits(22, [0.0f32.to_bits(); 3], false);
    host.seed_thing_velocity_bits(
        22,
        [0.0f32.to_bits(), (-0.01f32).to_bits(), 0.0f32.to_bits()],
        true,
    );
    assert_eq!(
        host.thing_is_moving(&[CodexHostValue::Object(22)]),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
}

#[test]
pub(crate) fn thing_expire_time_methods_match_absolute_deadline_and_old_value_return() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Projectile);
    assert_eq!(
        host.thing_get_expire_time(&[CodexHostValue::Object(22)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.thing_set_expire_time(&[CodexHostValue::Object(22), CodexHostValue::Int(1234)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.thing_get_expire_time(&[CodexHostValue::Object(22)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1234))
    );
    assert_eq!(
        host.thing_set_expire_time(&[CodexHostValue::Object(22), CodexHostValue::Int(-50)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1234))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingSetExpireTime {
            thing_guid: 22,
            old_expire_time: 1234,
            new_expire_time: -50,
        })
    ));
    assert_eq!(
        host.thing_get_expire_time(&[CodexHostValue::Object(999)]),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
}

#[test]
fn soak_roll_draws_nothing_without_soak_and_two_rolls_with_soak() {
    let mut draws = 0;
    let none = RuntimeActorDamageSoakInputs {
        soak_bits: [0; 10],
        stamina_bits: 0.0f32.to_bits(),
        fortitude: 0.0,
        xsoak: 0.0,
        archetype: 0,
    };
    assert_eq!(
        roll_actor_damage_soak(&none, 0, || {
            draws += 1;
            Some(0.5)
        }),
        Some(None)
    );
    assert_eq!(draws, 0);

    let mut soak_bits = [0; 10];
    soak_bits[0] = 10.0f32.to_bits();
    let bash = RuntimeActorDamageSoakInputs { soak_bits, ..none };
    let mut rolls = [0.5, 0.0].into_iter();
    assert_eq!(
        roll_actor_damage_soak(&bash, 0, || rolls.next()),
        Some(Some(5.0))
    );
    assert_eq!(rolls.next(), None);
}

#[test]
pub(crate) fn weapon_shot_at_a_point_fires_at_that_position() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    let point = [10.0f32, 20.0, 30.0];

    assert_eq!(host.fire_projectile_at_position(0, "arrow", point), None);
    assert_eq!(host.fire_projectile_at_position(22, " ", point), None);
    let guid = host
        .fire_projectile_at_position(22, "arrow", point)
        .expect("shot at the point");

    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingFireProjectileAtPos {
            owner_guid: 22,
            projectile_guid,
            template_name: Some(_),
            target_position_array: None,
            target_position_bits: Some(bits),
            fire_offset_array: None,
            fire_offset_bits: None,
        }) if *projectile_guid == guid && *bits == point.map(f32::to_bits)
    ));
}

#[test]
pub(crate) fn lowering_an_actors_max_health_lowers_its_health_and_none_left_kills_it() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_actor_health_profile_bits(22, 100.0f32.to_bits(), 100.0f32.to_bits());
    let set_max_health = |host: &mut RuntimeCodexHost, max_health: f32| {
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "SetActorMaxHealth",
            descriptor: "(F)F",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatBits(max_health.to_bits()),
            ],
        })
    };

    set_max_health(&mut host, 40.0);
    assert_eq!(f32::from_bits(host.actor_health_bits(22)), 40.0);
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorSetMaxHealth { .. })
    ));

    set_max_health(&mut host, 0.0);
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorSetHealth {
            actor_guid: 22,
            old_health_bits,
            new_health_bits,
        }) if *old_health_bits == 40.0f32.to_bits() && *new_health_bits == 0.0f32.to_bits()
    ));
}
