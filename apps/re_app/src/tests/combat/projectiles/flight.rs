//! Projectile launch and flight.

use super::*;

#[test]
pub(crate) fn projectile_launch_seeds_forward_orientation() {
    let attack = test_pending_player_attack(5, 7);
    let mut source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    source.projectile_flags = 0;

    let mut runtime = GameRuntime::from_world_state(re_game::RuntimeWorldState::default());
    runtime
        .world_state
        .apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
            owner_guid: 5,
            spawned_guid: 99,
            template_name: None,
            near_distance_bits: None,
            near_flags: None,
        });
    runtime
        .world_state
        .seed_thing_flags(99, THING_FLAG_NOHIGHLIGHT);

    let mut shell = WindowShell::default();
    shell.script_runtime = Some(runtime);
    shell.launch_active_projectile(
        WindowProjectileSource::Player(source),
        99,
        7,
        100.0,
        ProjectileFireReport::default(),
        [10.0, 20.0, 30.0],
        [100.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        Instant::now(),
    );

    let thing = shell
        .script_runtime
        .as_ref()
        .and_then(|runtime| runtime.world_state.thing(99))
        .expect("launched projectile");
    assert_eq!(
        thing.flags,
        THING_FLAG_NOHIGHLIGHT | THING_FLAG_SUPPRESS_NETWORK_REMOVE
    );
    let orientation = thing
        .orientation_bits
        .expect("launch orientation")
        .map(f32::from_bits);
    assert!(orientation[0].abs() < 0.0001);
    assert!(orientation[1].abs() < 0.0001);
    assert!((orientation[2] + 90.0).abs() < 0.0001);
}

#[test]
pub(crate) fn script_projectile_launch_does_not_get_weapon_network_flag() {
    let mut runtime = GameRuntime::from_world_state(re_game::RuntimeWorldState::default());
    runtime
        .world_state
        .apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
            owner_guid: 22,
            spawned_guid: 99,
            template_name: None,
            near_distance_bits: None,
            near_flags: None,
        });
    runtime
        .world_state
        .seed_thing_flags(99, THING_FLAG_NOHIGHLIGHT);
    let source = WindowScriptProjectileSource {
        owner_guid: 22,
        damage: 10.0,
        damage_type: 0,
        projectile_template_name: Some("script_bolt".to_owned()),
        projectile_speed: Some(100.0),
        projectile_velocity: Some([0.0, 100.0, 0.0]),
        projectile_flags: 0,
        projectile_explosion_template: None,
        projectile_lifetime_ms: None,
        projectile_max_distance: Some(1000.0),
        projectile_physics_flags: 0,
        projectile_restitution: 1.0,
        projectile_gravity: 200.0,
        projectile_world_effect: None,
    };
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };

    shell.launch_active_projectile(
        WindowProjectileSource::Script(source),
        99,
        0,
        100.0,
        ProjectileFireReport::default(),
        [0.0, 0.0, 0.0],
        [100.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        Instant::now(),
    );

    let flags = shell
        .script_runtime
        .as_ref()
        .and_then(|runtime| runtime.world_state.thing(99))
        .expect("launched script projectile")
        .flags;
    assert_eq!(flags, THING_FLAG_NOHIGHLIGHT);
}

#[test]
pub(crate) fn expired_projectile_is_removed_before_swept_motion() {
    let attack = test_pending_player_attack(5, 7);
    let source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    let now = Instant::now();
    let mut shell = WindowShell::default();
    let result = shell.advance_active_projectile_distance(
        WindowActiveProjectile {
            fired_at: now - Duration::from_millis(100),
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [10.0, 20.0, 30.0],
            velocity: [800.0, 0.0, 0.0],
            physics_resting: false,
            traveled_distance: 0.0,
            max_distance: Some(1000.0),
            expires_at: now.checked_sub(Duration::from_millis(1)),
        },
        100.0,
        None,
        now,
    );
    assert!(result.is_none());
    assert!(shell.combat.active_projectiles.is_empty());
}

#[test]
pub(crate) fn non_physics_move_type_skips_projectile_physics_dispatch() {
    let attack = test_pending_player_attack(5, 7);
    let mut source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    source.projectile_physics_flags = 1;
    source.projectile_gravity = 300.0;

    let mut runtime = GameRuntime::from_world_state(re_game::RuntimeWorldState::default());
    runtime
        .world_state
        .apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
            owner_guid: 5,
            spawned_guid: 99,
            template_name: None,
            near_distance_bits: None,
            near_flags: None,
        });
    runtime.seed_thing_move_type(99, 0);
    runtime.seed_thing_physics_flags(99, 1);
    runtime.seed_thing_velocity(99, [100.0, 0.0, 50.0]);

    let mut shell = WindowShell::default();
    shell.script_runtime = Some(runtime);
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: Instant::now(),
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [10.0, 20.0, 30.0],
            velocity: [100.0, 0.0, 50.0],
            physics_resting: false,
            traveled_distance: 25.0,
            max_distance: Some(1000.0),
            expires_at: None,
        });

    shell.advance_active_projectiles(0.1);

    let projectile = shell
        .combat
        .active_projectiles
        .first()
        .expect("non-physics projectile");
    assert_eq!(projectile.position, [10.0, 20.0, 30.0]);
    assert_eq!(projectile.velocity, [100.0, 0.0, 50.0]);
    assert_eq!(projectile.traveled_distance, 25.0);
}

#[test]
pub(crate) fn non_physics_move_type_still_runs_projectile_lifetime() {
    let attack = test_pending_player_attack(5, 7);
    let source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    let now = Instant::now();
    let mut runtime = GameRuntime::from_world_state(re_game::RuntimeWorldState::default());
    runtime
        .world_state
        .apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
            owner_guid: 5,
            spawned_guid: 99,
            template_name: None,
            near_distance_bits: None,
            near_flags: None,
        });
    runtime.seed_thing_move_type(99, 0);
    runtime.started_at = now - Duration::from_millis(100);
    runtime.seed_thing_expire_time(99, 50);

    let mut shell = WindowShell::default();
    shell.script_runtime = Some(runtime);
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: now - Duration::from_millis(100),
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [10.0, 20.0, 30.0],
            velocity: [100.0, 0.0, 50.0],
            physics_resting: false,
            traveled_distance: 25.0,
            max_distance: Some(1000.0),
            expires_at: now.checked_sub(Duration::from_millis(1)),
        });

    shell.advance_active_projectiles(0.1);

    assert!(shell.combat.active_projectiles.is_empty());
}

#[test]
pub(crate) fn live_zero_expire_time_cancels_projectile_launch_deadline() {
    let attack = test_pending_player_attack(5, 7);
    let source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    let mut runtime = GameRuntime::from_world_state(re_game::RuntimeWorldState::default());
    runtime
        .world_state
        .apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
            owner_guid: 5,
            spawned_guid: 99,
            template_name: None,
            near_distance_bits: None,
            near_flags: None,
        });
    runtime.seed_thing_move_type(99, 0);
    runtime.seed_thing_expire_time(99, 0);

    let now = Instant::now();
    let mut shell = WindowShell::default();
    shell.script_runtime = Some(runtime);
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: now,
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [0.0; 3],
            velocity: [0.0; 3],
            physics_resting: false,
            traveled_distance: 0.0,
            max_distance: Some(1000.0),
            expires_at: now.checked_sub(Duration::from_millis(1)),
        });

    shell.advance_active_projectiles(0.1);
    let projectile = shell
        .combat
        .active_projectiles
        .first()
        .expect("live projectile");
    assert_eq!(projectile.expires_at, None);
}

#[test]
pub(crate) fn live_absolute_expire_time_overrides_projectile_launch_deadline() {
    let attack = test_pending_player_attack(5, 7);
    let source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    let mut runtime = GameRuntime::from_world_state(re_game::RuntimeWorldState::default());
    runtime
        .world_state
        .apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
            owner_guid: 5,
            spawned_guid: 99,
            template_name: None,
            near_distance_bits: None,
            near_flags: None,
        });
    runtime.seed_thing_move_type(99, 0);
    let deadline_ms = runtime.game_time_ms_at(Instant::now()).wrapping_add(60_000) as i32;
    let expected_deadline = runtime
        .instant_for_game_time_ms(deadline_ms)
        .expect("deadline");
    runtime.seed_thing_expire_time(99, deadline_ms);

    let now = Instant::now();
    let mut shell = WindowShell::default();
    shell.script_runtime = Some(runtime);
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: now,
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [0.0; 3],
            velocity: [0.0; 3],
            physics_resting: false,
            traveled_distance: 0.0,
            max_distance: Some(1000.0),
            expires_at: now.checked_sub(Duration::from_millis(1)),
        });

    shell.advance_active_projectiles(0.1);
    let projectile = shell
        .combat
        .active_projectiles
        .first()
        .expect("live projectile");
    assert_eq!(projectile.expires_at, Some(expected_deadline));
}

#[test]
pub(crate) fn zero_velocity_projectile_remains_active_until_lifecycle_removes_it() {
    let attack = test_pending_player_attack(5, 7);
    let source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    let mut shell = WindowShell::default();
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: Instant::now(),
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [10.0, 20.0, 30.0],
            velocity: [0.0; 3],
            physics_resting: false,
            traveled_distance: 12.0,
            max_distance: Some(1000.0),
            expires_at: None,
        });

    shell.advance_active_projectiles(0.1);

    let projectile = shell
        .combat
        .active_projectiles
        .first()
        .expect("stationary projectile");
    assert_eq!(projectile.position, [10.0, 20.0, 30.0]);
    assert_eq!(projectile.velocity, [0.0; 3]);
    assert_eq!(projectile.traveled_distance, 12.0);
}

#[test]
pub(crate) fn runtime_projectile_fields_override_launch_snapshot() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 22,
        spawned_guid: 99,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world_state.seed_thing_move_type(99, 3);
    world_state.seed_projectile_profile(99, 0x202, 17, 4);
    let runtime = GameRuntime::from_world_state(world_state);
    let source = WindowScriptProjectileSource {
        owner_guid: 22,
        damage: 50.0,
        damage_type: 0,
        projectile_template_name: Some("script_bolt".to_owned()),
        projectile_speed: Some(0.0),
        projectile_velocity: Some([0.0; 3]),
        projectile_flags: 0,
        projectile_explosion_template: None,
        projectile_lifetime_ms: None,
        projectile_max_distance: Some(1000.0),
        projectile_physics_flags: 0,
        projectile_restitution: 1.0,
        projectile_gravity: 200.0,
        projectile_world_effect: None,
    };
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: Instant::now(),
            projectile_guid: 99,
            source: WindowProjectileSource::Script(source),
            position: [0.0; 3],
            velocity: [0.0; 3],
            physics_resting: false,
            traveled_distance: 0.0,
            max_distance: Some(1000.0),
            expires_at: None,
        });

    shell.advance_active_projectiles(0.1);

    let projectile = shell
        .combat
        .active_projectiles
        .first()
        .expect("active projectile");
    assert_eq!(projectile.source.projectile_flags(), 0x202);
    assert_eq!(projectile.source.projectile_damage_rating(), 17.0);
    match &projectile.source {
        WindowProjectileSource::Script(source) => assert_eq!(source.damage_type, 4),
        _ => panic!("expected script projectile"),
    }
}

#[test]
pub(crate) fn remove_flag_finishes_projectile_before_physics_update() {
    let attack = test_pending_player_attack(5, 7);
    let source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    let mut runtime = GameRuntime::from_world_state(re_game::RuntimeWorldState::default());
    runtime
        .world_state
        .apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
            owner_guid: 5,
            spawned_guid: 99,
            template_name: None,
            near_distance_bits: None,
            near_flags: None,
        });
    runtime.seed_thing_move_type(99, 3);
    runtime.world_state.seed_thing_flags(99, THING_FLAG_REMOVE);
    runtime.seed_projectile_launch_runtime(99, [10.0, 20.0, 30.0], [100.0, 0.0, 50.0]);

    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: Instant::now(),
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [10.0, 20.0, 30.0],
            velocity: [100.0, 0.0, 50.0],
            physics_resting: false,
            traveled_distance: 0.0,
            max_distance: Some(1000.0),
            expires_at: None,
        });

    shell.advance_active_projectiles(0.1);

    assert!(shell.combat.active_projectiles.is_empty());
    let runtime = shell.script_runtime.as_ref().expect("runtime");
    let thing = runtime.world_state.thing(99).expect("projectile thing");
    assert!(thing.removed);
    assert_eq!(
        thing.position_bits.map(|bits| bits.map(f32::from_bits)),
        Some([10.0, 20.0, 30.0])
    );
}

#[test]
pub(crate) fn projectile_tick_finishes_on_prop_without_damaging_it() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.seed_thing_kind(70, re_game::RuntimeThingKind::Prop);
    world_state.seed_thing_collision_profile(70, THING_COLLIDE_SPHERE, 10.0f32.to_bits(), 0);
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(70, THING_TYPE_PROP);
    runtime.render_positions.insert((0, 70), [50.0, 0.0, 0.0]);
    let source = WindowScriptProjectileSource {
        owner_guid: 22,
        damage: 35.0,
        damage_type: 0,
        projectile_template_name: Some("script_bolt".to_owned()),
        projectile_speed: Some(100.0),
        projectile_velocity: Some([0.0, 100.0, 0.0]),
        projectile_flags: 0,
        projectile_explosion_template: None,
        projectile_lifetime_ms: None,
        projectile_max_distance: Some(1000.0),
        projectile_physics_flags: 0,
        projectile_restitution: 1.0,
        projectile_gravity: 200.0,
        projectile_world_effect: None,
    };
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };
    let result = shell.advance_active_projectile_distance(
        WindowActiveProjectile {
            fired_at: Instant::now(),
            projectile_guid: 99,
            source: WindowProjectileSource::Script(source),
            position: [0.0, 0.0, 0.0],
            velocity: [100.0, 0.0, 0.0],
            physics_resting: false,
            traveled_distance: 0.0,
            max_distance: Some(1000.0),
            expires_at: None,
        },
        100.0,
        None,
        Instant::now(),
    );
    assert!(result.is_none());
    let prop = shell
        .script_runtime
        .as_ref()
        .and_then(|runtime| runtime.world_state.thing(70))
        .expect("prop");
    assert!(!prop.removed);
}

#[test]
pub(crate) fn actor_death_cleanup_does_not_cancel_in_flight_projectile() {
    let attack = test_pending_player_attack(5, 7);
    let source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    let mut shell = WindowShell::default();
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: Instant::now(),
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [0.0; 3],
            velocity: [800.0, 0.0, 0.0],
            physics_resting: false,
            traveled_distance: 10.0,
            max_distance: Some(1000.0),
            expires_at: None,
        });

    shell.clear_actor_combat_state(7);
    assert_eq!(shell.combat.active_projectiles.len(), 1);

    shell.clear_actor_combat_state(5);
    assert_eq!(shell.combat.active_projectiles.len(), 1);
}

#[test]
pub(crate) fn projectile_launch_spread_matches_accuracy_formula_and_euler_axes() {
    let angles =
        projectile_launch_spread_angles(0.25, 20.0, 30.0, 0.2, 0.8).expect("positive spread");
    assert!((angles[0] - 2.25).abs() < 0.0001);
    assert_eq!(angles[1], 0.0);
    assert!((angles[2] + 2.25).abs() < 0.0001);
    assert!(projectile_launch_spread_angles(0.5, 50.0, 10.0, 0.2, 0.8,).is_none());

    let rotated = projectile_spread_rotate_vector([0.0, 1.0, 0.0], angles);
    assert!(rotated.iter().all(|value| value.is_finite()));
    assert!((glam::Vec3::from_array(rotated).length() - 1.0).abs() < 0.0001);
    assert_ne!(rotated, [0.0, 1.0, 0.0]);
}

#[test]
pub(crate) fn projectile_launch_spread_consumes_one_or_three_random_draws() {
    let mut accurate_shell = WindowShell {
        script_runtime: Some(GameRuntime::from_world_state(
            re_game::RuntimeWorldState::default(),
        )),
        ..WindowShell::default()
    };
    let (_, accurate_velocity, accurate_direction) = accurate_shell.projectile_launch_state(
        5,
        0,
        [100.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        Some([0.0, 800.0, 0.0]),
        None,
        100.0,
    );
    assert!((accurate_velocity[0] - 800.0).abs() < 0.001);
    assert!(accurate_velocity[1].abs() < 0.001);
    assert!(accurate_velocity[2].abs() < 0.001);
    assert!((accurate_direction[0] - 1.0).abs() < 0.001);
    let actual_after_one = accurate_shell
        .script_runtime
        .as_mut()
        .expect("runtime")
        .next_game_random_unit();
    let mut expected_one = re_core::rng::Random::default();
    let _ = expected_one.next_unit();
    assert_eq!(actual_after_one, expected_one.next_unit());

    let mut spread_shell = WindowShell {
        script_runtime: Some(GameRuntime::from_world_state(
            re_game::RuntimeWorldState::default(),
        )),
        ..WindowShell::default()
    };
    let (_, spread_velocity, spread_direction) = spread_shell.projectile_launch_state(
        5,
        0,
        [100.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        Some([0.0, 800.0, 0.0]),
        None,
        0.0,
    );
    assert_ne!(spread_velocity, [800.0, 0.0, 0.0]);
    assert_ne!(spread_direction, [1.0, 0.0, 0.0]);
    let actual_after_three = spread_shell
        .script_runtime
        .as_mut()
        .expect("runtime")
        .next_game_random_unit();
    let mut expected_three = re_core::rng::Random::default();
    let _ = expected_three.next_unit();
    let _ = expected_three.next_unit();
    let _ = expected_three.next_unit();
    assert_eq!(actual_after_three, expected_three.next_unit());
}

#[test]
pub(crate) fn weapon_shot_is_not_launched_again_as_a_script_projectile() {
    let mut shell = WindowShell::default();
    shell.combat.launching_projectile_guid = Some(99);
    assert!(!shell.activate_script_projectile(0, 99, 5, Some(1), Some(7), None, None));
    assert!(shell.combat.active_projectiles.is_empty());

    let attack = test_pending_player_attack(5, 7);
    let source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    shell.combat.launching_projectile_guid = None;
    shell.launch_active_projectile(
        WindowProjectileSource::Player(source),
        99,
        7,
        100.0,
        ProjectileFireReport::default(),
        [0.0; 3],
        [100.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        Instant::now(),
    );
    assert_eq!(shell.combat.launching_projectile_guid, None);
    assert_eq!(shell.combat.active_projectiles.len(), 1);
}
