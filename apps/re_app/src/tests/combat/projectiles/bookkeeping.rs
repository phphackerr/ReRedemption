//! Projectile bookkeeping.

use super::*;

#[test]
pub(crate) fn instant_projectile_trace_uses_shot_direction_without_runtime_speed() {
    let attack = test_pending_player_attack(5, 7);
    let source = match &attack.source {
        WindowPendingCombatSource::Player(source) => {
            let mut source = WindowPlayerProjectileSource::from(source);
            source.projectile_flags = PROJECTILE_FLAG_INSTANT_FIRE;
            source
        }
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    let mut shell = WindowShell::default();
    let result = shell.advance_active_projectile_distance(
        WindowActiveProjectile {
            fired_at: Instant::now(),
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [0.0; 3],
            velocity: [0.0; 3],
            physics_resting: false,
            traveled_distance: 0.0,
            max_distance: Some(100.0),
            expires_at: None,
        },
        100.0,
        Some([1.0, 0.0, 0.0]),
        Instant::now(),
    );
    assert!(result.is_none());
}

#[test]
pub(crate) fn flying_projectile_does_not_use_instant_max_distance_as_lifetime() {
    let attack = test_pending_player_attack(5, 7);
    let source = match &attack.source {
        WindowPendingCombatSource::Player(source) => {
            let mut source = WindowPlayerProjectileSource::from(source);
            source.projectile_flags = 0;
            source
        }
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    let mut shell = WindowShell::default();
    let projectile = shell
        .advance_active_projectile_distance(
            WindowActiveProjectile {
                fired_at: Instant::now(),
                projectile_guid: 99,
                source: WindowProjectileSource::Player(source),
                position: [0.0; 3],
                velocity: [100.0, 0.0, 0.0],
                physics_resting: false,
                traveled_distance: 0.0,
                max_distance: Some(10.0),
                expires_at: None,
            },
            25.0,
            None,
            Instant::now(),
        )
        .expect("ordinary flying projectile survives past modifier 0x88 distance");

    assert!((projectile.position[0] - 25.0).abs() < 0.0001);
    assert!((projectile.traveled_distance - 25.0).abs() < 0.0001);
}

#[test]
pub(crate) fn projectile_snapshot_uses_template_damage_metadata() {
    let mut pending = test_pending_player_attack(5, 7);
    let WindowPendingCombatSource::Player(source) = &mut pending.source else {
        unreachable!();
    };
    source.damage = 11.0;
    source.damage_type = 1;
    source.projectile_damage = Some(37.0);
    source.projectile_damage_type = Some(4);
    source.projectile_explosion_template = Some("blast".to_owned());

    let projectile = WindowPlayerProjectileSource::from(&*source);
    assert_eq!(projectile.damage, 37.0);
    assert_eq!(projectile.damage_type, 4);
    assert_eq!(
        projectile.projectile_explosion_template.as_deref(),
        Some("blast")
    );
    assert_eq!(source.damage, 11.0);
    assert_eq!(source.damage_type, 1);
}

#[test]
pub(crate) fn projectile_does_not_expire_at_exact_deadline() {
    let attack = test_pending_player_attack(5, 7);
    let source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    let now = Instant::now();
    let mut shell = WindowShell::default();
    let result = shell.advance_active_projectile_distance(
        WindowActiveProjectile {
            fired_at: now,
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [10.0, 20.0, 30.0],
            velocity: [0.0; 3],
            physics_resting: false,
            traveled_distance: 0.0,
            max_distance: Some(1000.0),
            expires_at: Some(now),
        },
        100.0,
        None,
        now,
    );
    assert!(result.is_some());
}

#[test]
pub(crate) fn active_projectile_applies_gravity_before_position_integration() {
    let attack = test_pending_player_attack(5, 7);
    let mut source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    source.projectile_physics_flags = 1;
    source.projectile_gravity = 300.0;

    let mut shell = WindowShell::default();
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: Instant::now(),
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [0.0; 3],
            velocity: [100.0, 0.0, 50.0],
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
    assert_eq!(projectile.velocity, [100.0, 0.0, 20.0]);
    assert!((projectile.position[0] - 10.0).abs() < 0.0001);
    assert!(projectile.position[1].abs() < 0.0001);
    assert!((projectile.position[2] - 2.0).abs() < 0.0001);
}

#[test]
pub(crate) fn runtime_velocity_overrides_active_projectile_before_gravity() {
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
    runtime.seed_thing_move_type(99, 3);
    runtime.seed_thing_physics_flags(99, 1);
    runtime.seed_thing_velocity(99, [10.0, 0.0, 100.0]);

    let mut shell = WindowShell::default();
    shell.script_runtime = Some(runtime);
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: Instant::now(),
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [0.0; 3],
            velocity: [999.0, 999.0, 999.0],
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
    assert_eq!(projectile.velocity, [10.0, 0.0, 70.0]);
    assert!((projectile.position[0] - 1.0).abs() < 0.0001);
    assert!((projectile.position[2] - 7.0).abs() < 0.0001);
    let runtime_velocity = shell
        .script_runtime
        .as_ref()
        .and_then(|runtime| runtime.world_state.thing(99))
        .and_then(|thing| thing.velocity_bits)
        .expect("runtime velocity")
        .map(f32::from_bits);
    assert_eq!(runtime_velocity, projectile.velocity);
}

#[test]
pub(crate) fn active_projectile_integrates_rotational_velocity() {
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
    runtime.seed_thing_physics_flags(99, 0);
    runtime.seed_thing_velocity(99, [0.0; 3]);
    runtime.seed_thing_orientation(99, [0.0; 3]);
    runtime.seed_thing_rot_velocity_bits(
        99,
        [10.0f32.to_bits(), 20.0f32.to_bits(), 30.0f32.to_bits()],
    );

    let mut shell = WindowShell::default();
    shell.script_runtime = Some(runtime);
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: Instant::now(),
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [0.0; 3],
            velocity: [0.0; 3],
            physics_resting: false,
            traveled_distance: 0.0,
            max_distance: Some(1000.0),
            expires_at: None,
        });

    shell.advance_active_projectiles(0.5);

    let orientation = shell
        .script_runtime
        .as_ref()
        .and_then(|runtime| runtime.world_state.thing(99))
        .and_then(|thing| thing.orientation_bits)
        .expect("runtime orientation")
        .map(f32::from_bits);
    for (actual, expected) in orientation
        .into_iter()
        .zip([4.9238496, 10.037423, 14.129615])
    {
        assert!((actual - expected).abs() < 0.0002, "{actual} != {expected}");
    }
}

#[test]
pub(crate) fn resting_projectile_skips_rotational_velocity() {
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
    runtime.seed_thing_physics_flags(99, 0x08);
    runtime.seed_thing_orientation(99, [1.0, 2.0, 3.0]);
    runtime.seed_thing_rot_velocity_bits(
        99,
        [10.0f32.to_bits(), 20.0f32.to_bits(), 30.0f32.to_bits()],
    );

    let mut shell = WindowShell::default();
    shell.script_runtime = Some(runtime);
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: Instant::now(),
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [0.0; 3],
            velocity: [0.0; 3],
            physics_resting: false,
            traveled_distance: 0.0,
            max_distance: Some(1000.0),
            expires_at: None,
        });

    shell.advance_active_projectiles(0.5);

    let orientation = shell
        .script_runtime
        .as_ref()
        .and_then(|runtime| runtime.world_state.thing(99))
        .and_then(|thing| thing.orientation_bits)
        .expect("runtime orientation")
        .map(f32::from_bits);
    assert_eq!(orientation, [1.0, 2.0, 3.0]);
}

#[test]
pub(crate) fn runtime_projectile_owner_change_switches_weapon_source_to_generic_projectile() {
    let pending = test_pending_player_attack(5, 7);
    let WindowPendingCombatSource::Player(player_source) = pending.source else {
        panic!("player source");
    };
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 44,
        spawned_guid: 99,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world_state.seed_thing_move_type(99, 3);
    world_state.seed_projectile_profile(99, 0, 10, 0);
    let runtime = GameRuntime::from_world_state(world_state);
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
            source: WindowProjectileSource::Player(WindowPlayerProjectileSource::from(
                &player_source,
            )),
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
    let WindowProjectileSource::Script(source) = &projectile.source else {
        panic!("owner mutation should drop launch weapon context");
    };
    assert_eq!(source.owner_guid, 44);
    assert_eq!(
        source.damage,
        player_source
            .projectile_damage
            .unwrap_or(player_source.damage)
    );
    assert_eq!(
        source.damage_type,
        player_source
            .projectile_damage_type
            .unwrap_or(player_source.damage_type)
    );
}

#[test]
pub(crate) fn stop_zeroes_projectile_velocity_without_clearing_gravity() {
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
    if let Some(thing) = runtime.world_state.things.get_mut(&99) {
        thing.kind = re_game::RuntimeThingKind::Projectile;
    }
    runtime.seed_thing_move_type(99, 3);
    runtime.seed_thing_physics_flags(99, 1);
    runtime.seed_thing_velocity(99, [100.0, 0.0, 50.0]);
    let stop = re_game::RuntimeWorldCommand::ThingStop { thing_guid: 99 };
    runtime.world_state.apply_command(&stop);
    runtime.sync_actor_state_from_world_commands(&[stop]);

    let mut shell = WindowShell::default();
    shell.script_runtime = Some(runtime);
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: Instant::now(),
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [0.0; 3],
            velocity: [100.0, 0.0, 50.0],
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
        .expect("falling projectile");
    assert_eq!(projectile.velocity, [0.0, 0.0, -30.0]);
    assert!((projectile.position[2] + 3.0).abs() < 0.0001);
    assert_eq!(
        shell
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.thing(99))
            .and_then(|thing| thing.velocity_bits)
            .expect("runtime velocity")
            .map(f32::from_bits),
        projectile.velocity
    );
}

#[test]
pub(crate) fn resting_projectile_skips_gravity_and_motion() {
    let attack = test_pending_player_attack(5, 7);
    let mut source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    source.projectile_physics_flags = 1;
    source.projectile_gravity = 300.0;

    let mut shell = WindowShell::default();
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: Instant::now(),
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [10.0, 20.0, 30.0],
            velocity: [100.0, 0.0, 50.0],
            physics_resting: true,
            traveled_distance: 25.0,
            max_distance: Some(1000.0),
            expires_at: None,
        });

    shell.advance_active_projectiles(0.1);

    let projectile = shell
        .combat
        .active_projectiles
        .first()
        .expect("resting projectile");
    assert_eq!(projectile.position, [10.0, 20.0, 30.0]);
    assert_eq!(projectile.velocity, [100.0, 0.0, 50.0]);
    assert_eq!(projectile.traveled_distance, 25.0);
    assert!(projectile.physics_resting);
}

#[test]
pub(crate) fn resting_projectile_still_expires_before_physics_skip() {
    let attack = test_pending_player_attack(5, 7);
    let source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    let now = Instant::now();
    let mut shell = WindowShell::default();
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: now - Duration::from_millis(100),
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [10.0, 20.0, 30.0],
            velocity: [100.0, 0.0, 50.0],
            physics_resting: true,
            traveled_distance: 25.0,
            max_distance: Some(1000.0),
            expires_at: Some(now),
        });

    shell.advance_active_projectiles(0.1);

    assert!(shell.combat.active_projectiles.is_empty());
}

#[test]
pub(crate) fn runtime_physics_flags_can_wake_resting_projectile() {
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
    runtime.seed_thing_move_type(99, 3);
    runtime.seed_thing_physics_flags(99, 0x09);

    let mut shell = WindowShell::default();
    shell.script_runtime = Some(runtime);
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: Instant::now(),
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [0.0; 3],
            velocity: [100.0, 0.0, 50.0],
            physics_resting: true,
            traveled_distance: 0.0,
            max_distance: Some(1000.0),
            expires_at: None,
        });

    shell.advance_active_projectiles(0.1);
    let projectile = shell
        .combat
        .active_projectiles
        .first()
        .expect("resting projectile");
    assert_eq!(projectile.position, [0.0; 3]);
    assert!(projectile.physics_resting);

    shell
        .script_runtime
        .as_mut()
        .expect("runtime")
        .seed_thing_physics_flags(99, 0x01);
    shell.advance_active_projectiles(0.1);

    let projectile = shell
        .combat
        .active_projectiles
        .first()
        .expect("woken projectile");
    assert!(!projectile.physics_resting);
    assert_eq!(projectile.velocity, [100.0, 0.0, 20.0]);
    assert!((projectile.position[0] - 10.0).abs() < 0.0001);
    assert!((projectile.position[2] - 2.0).abs() < 0.0001);
}

#[test]
pub(crate) fn projectile_ignores_actor_flag_10000000_before_margin_rng() {
    let mut world_state = re_game::RuntimeWorldState::default();
    for guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(guid, 100.0f32.to_bits(), 100.0f32.to_bits());
        world_state.seed_thing_collision_profile(
            guid,
            THING_COLLIDE_CYL,
            10.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.actors.get_mut(&7).expect("ignored actor").flags |= 0x1000_0000;
    world_state.seed_thing_kind(80, re_game::RuntimeThingKind::Thing);
    world_state.seed_thing_collision_profile(80, THING_COLLIDE_SPHERE, 10.0f32.to_bits(), 0);
    world_state.seed_container_profile(80, 0x02, 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(5, THING_TYPE_ACTOR);
    runtime.thing_game_types.insert(7, THING_TYPE_ACTOR);
    runtime.thing_game_types.insert(80, THING_TYPE_CONTAINER);
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [30.0, 0.0, 48.0]);
    runtime.render_positions.insert((0, 80), [60.0, 0.0, 48.0]);

    let source = WindowScriptProjectileSource {
        owner_guid: 5,
        damage: 0.0,
        damage_type: 0,
        projectile_template_name: Some("ignored_actor_test".to_owned()),
        projectile_speed: Some(100.0),
        projectile_velocity: Some([100.0, 0.0, 0.0]),
        projectile_flags: 0,
        projectile_explosion_template: None,
        projectile_lifetime_ms: None,
        projectile_max_distance: Some(100.0),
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
            position: [0.0, 0.0, 48.0],
            velocity: [100.0, 0.0, 0.0],
            physics_resting: false,
            traveled_distance: 0.0,
            max_distance: Some(100.0),
            expires_at: None,
        },
        100.0,
        None,
        Instant::now(),
    );
    assert!(result.is_none());
    let runtime = shell.script_runtime.as_mut().expect("runtime");
    let actual_next = runtime.game_random.next_unit();
    let mut expected = re_core::rng::Random::default();
    assert_eq!(actual_next, expected.next_unit());
}
