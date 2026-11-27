//! Projectile impacts against things and surfaces.

use super::*;

#[test]
pub(crate) fn script_projectile_impact_uses_projectile_damage_without_weapon_metadata() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 33,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world_state.seed_actor_health_profile_bits(33, 100.0f32.to_bits(), 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 33), [100.0, 0.0, 0.0]);
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };
    let source = WindowScriptProjectileSource {
        owner_guid: 22,
        damage: 50.0,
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
    shell.resolve_script_projectile_impact(
        source,
        WindowActiveProjectile {
            fired_at: Instant::now(),
            projectile_guid: 99,
            source: WindowProjectileSource::Script(WindowScriptProjectileSource {
                owner_guid: 22,
                damage: 50.0,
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
            }),
            position: [100.0, 0.0, 0.0],
            velocity: [100.0, 0.0, 0.0],
            physics_resting: false,
            traveled_distance: 100.0,
            max_distance: Some(1000.0),
            expires_at: None,
        },
        33,
        100.0,
        Instant::now(),
    );
    let health = shell
        .script_runtime
        .as_ref()
        .and_then(|runtime| runtime.world_state.actor(33))
        .map(|actor| f32::from_bits(actor.health_bits))
        .expect("target actor health");
    assert!(health < 100.0);
}

#[test]
pub(crate) fn projectile_tick_damages_container_and_finishes_on_contact() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.seed_thing_kind(80, re_game::RuntimeThingKind::Thing);
    world_state.seed_thing_collision_profile(80, THING_COLLIDE_SPHERE, 10.0f32.to_bits(), 0);
    world_state.seed_container_profile(80, 0x02, 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(80, THING_TYPE_CONTAINER);
    runtime.render_positions.insert((0, 80), [50.0, 0.0, 0.0]);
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
    let container = shell
        .script_runtime
        .as_ref()
        .and_then(|runtime| runtime.world_state.thing(80))
        .expect("container");
    assert_eq!(f32::from_bits(container.container_health_bits), 65.0);
    assert_eq!(container.container_flags & 0x01, 0);
}

#[test]
pub(crate) fn instant_projectile_ignores_prop_and_hits_farther_container() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.seed_thing_kind(70, re_game::RuntimeThingKind::Prop);
    world_state.seed_thing_collision_profile(70, THING_COLLIDE_SPHERE, 10.0f32.to_bits(), 0);
    world_state.seed_thing_kind(80, re_game::RuntimeThingKind::Thing);
    world_state.seed_thing_collision_profile(80, THING_COLLIDE_SPHERE, 10.0f32.to_bits(), 0);
    world_state.seed_container_profile(80, 0x02, 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(70, THING_TYPE_PROP);
    runtime.thing_game_types.insert(80, THING_TYPE_CONTAINER);
    runtime.render_positions.insert((0, 70), [30.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 80), [60.0, 0.0, 0.0]);
    let source = WindowScriptProjectileSource {
        owner_guid: 22,
        damage: 35.0,
        damage_type: 0,
        projectile_template_name: Some("instant_bolt".to_owned()),
        projectile_speed: None,
        projectile_velocity: None,
        projectile_flags: PROJECTILE_FLAG_INSTANT_FIRE,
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
            position: [0.0, 0.0, 0.0],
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
    let container = shell
        .script_runtime
        .as_ref()
        .and_then(|runtime| runtime.world_state.thing(80))
        .expect("container");
    assert_eq!(f32::from_bits(container.container_health_bits), 65.0);
}

#[test]
pub(crate) fn projectile_critical_and_bullet_type_follow_hit_margin() {
    assert_eq!(projectile_critical_damage(12.0, 60), 12.0);
    assert_eq!(projectile_critical_damage(12.0, 61), 24.0);
    assert_eq!(
        projectile_bullet_damage_type(PROJECTILE_FLAG_BULLET, 0, 19, 7),
        0
    );
    assert_eq!(
        projectile_bullet_damage_type(PROJECTILE_FLAG_BULLET, 1, 20, 7),
        1
    );
    assert_eq!(
        projectile_bullet_damage_type(PROJECTILE_FLAG_BULLET, 2, 100, 7),
        7
    );
    assert_eq!(projectile_bullet_damage_type(0, 0, 100, 7), 7);
}

#[test]
pub(crate) fn projectile_surface_bounce_matches_generic_thing_response() {
    let bounced = projectile_surface_bounce_velocity([-10.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1.0)
        .expect("incoming surface hit");
    assert!((bounced[0] - 8.08).abs() < 0.0001);
    assert_eq!(bounced[1], 0.0);
    assert_eq!(bounced[2], 0.0);

    let shallow = projectile_surface_bounce_velocity([-0.5, 0.0, 0.0], [1.0, 0.0, 0.0], 1.0)
        .expect("clamped shallow hit");
    assert!((shallow[0] - 1.28).abs() < 0.0001);

    assert!(projectile_surface_bounce_velocity([2.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1.0,).is_none());
}

#[test]
pub(crate) fn projectile_surface_foley_modes_use_material_plus_1c_slots() {
    assert_eq!(projectile_surface_foley_mode(0), Some("walk_carpet"));
    assert_eq!(projectile_surface_foley_mode(5), Some("walk_stone"));
    assert_eq!(projectile_surface_foley_mode(7), Some("walk_wood"));
    assert_eq!(projectile_surface_foley_mode(8), Some("walk_woodcreaky"));
    assert_eq!(projectile_surface_foley_mode(9), Some("run_carpet"));
    assert_eq!(projectile_surface_foley_mode(10), None);
}

#[test]
pub(crate) fn projectile_hit_foley_modes_use_target_sound_class_plus_seven() {
    assert_eq!(projectile_hit_foley_mode(0), Some("hitflesh"));
    assert_eq!(projectile_hit_foley_mode(2), Some("hitmetal"));
    assert_eq!(projectile_hit_foley_mode(8), Some("hitwood"));
    assert_eq!(projectile_hit_foley_mode(9), Some("hitbone"));
    assert_eq!(projectile_hit_foley_mode(-1), None);
    assert_eq!(projectile_hit_foley_mode(10), None);
}

#[test]
pub(crate) fn explode_on_wall_uses_surface_foley_before_projectile_removal() {
    let source = WindowScriptProjectileSource {
        owner_guid: 22,
        damage: 35.0,
        damage_type: 0,
        projectile_template_name: Some("script_bolt".to_owned()),
        projectile_speed: Some(100.0),
        projectile_velocity: Some([100.0, 0.0, 0.0]),
        projectile_flags: PROJECTILE_FLAG_EXPLODE_ON_WALL,
        projectile_explosion_template: None,
        projectile_lifetime_ms: None,
        projectile_max_distance: Some(1000.0),
        projectile_physics_flags: 0,
        projectile_restitution: 1.0,
        projectile_gravity: 200.0,
        projectile_world_effect: None,
    };
    let mut player = test_player_state();
    player.collision = re_game::WorldCollisionMesh::from_indexed_vertices(
        &[
            [50.0, -20.0, -20.0],
            [50.0, -20.0, 20.0],
            [50.0, 20.0, -20.0],
        ],
        &[0, 1, 2],
    );
    player.collision_triangle_foley_ids = vec![Some(7)];
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 22,
        spawned_guid: 99,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    let mut shell = WindowShell {
        script_runtime: Some(GameRuntime::from_world_state(world_state)),
        player: Some(player),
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
    let runtime = shell.script_runtime.as_ref().expect("runtime");
    // No projectile foley is loaded in this synthetic fixture, so the
    // dispatch must not invent a random draw merely because the
    // ExplodeOnWall branch removes the projectile.
    let actual_next = runtime.game_random.next_unit();
    let mut expected = re_core::rng::Random::default();
    assert_eq!(actual_next, expected.next_unit());
}

#[test]
pub(crate) fn projectile_wall_effect_consumes_rand_before_surface_foley() {
    let source = WindowScriptProjectileSource {
        owner_guid: 22,
        damage: 35.0,
        damage_type: 0,
        projectile_template_name: Some("script_bolt".to_owned()),
        projectile_speed: Some(100.0),
        projectile_velocity: Some([100.0, 0.0, 0.0]),
        projectile_flags: PROJECTILE_FLAG_EXPLODE_ON_WALL,
        projectile_explosion_template: None,
        projectile_lifetime_ms: None,
        projectile_max_distance: Some(1000.0),
        projectile_physics_flags: 0,
        projectile_restitution: 1.0,
        projectile_gravity: 200.0,
        projectile_world_effect: Some("impact_spark".to_owned()),
    };
    let mut player = test_player_state();
    player.collision = re_game::WorldCollisionMesh::from_indexed_vertices(
        &[
            [50.0, -20.0, -20.0],
            [50.0, -20.0, 20.0],
            [50.0, 20.0, -20.0],
        ],
        &[0, 1, 2],
    );
    player.collision_triangle_foley_ids = vec![Some(7)];
    let mut shell = WindowShell {
        script_runtime: Some(GameRuntime::from_world_state(
            re_game::RuntimeWorldState::default(),
        )),
        player: Some(player),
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
    let runtime = shell.script_runtime.as_ref().expect("runtime");
    let actual_next = runtime.game_random.next_unit();
    let mut expected = re_core::rng::Random::default();
    let _ = expected.next_unit();
    assert_eq!(actual_next, expected.next_unit());
}

#[test]
pub(crate) fn projectile_wall_effect_rng_also_runs_before_normal_bounce() {
    let source = WindowScriptProjectileSource {
        owner_guid: 22,
        damage: 35.0,
        damage_type: 0,
        projectile_template_name: Some("script_bolt".to_owned()),
        projectile_speed: Some(100.0),
        projectile_velocity: Some([100.0, 0.0, 0.0]),
        projectile_flags: 0,
        projectile_explosion_template: None,
        projectile_lifetime_ms: None,
        projectile_max_distance: Some(1000.0),
        projectile_physics_flags: 0,
        projectile_restitution: 1.0,
        projectile_gravity: 200.0,
        projectile_world_effect: Some("impact_spark".to_owned()),
    };
    let mut player = test_player_state();
    player.collision = re_game::WorldCollisionMesh::from_indexed_vertices(
        &[
            [50.0, -20.0, -20.0],
            [50.0, -20.0, 20.0],
            [50.0, 20.0, -20.0],
        ],
        &[0, 1, 2],
    );
    player.collision_triangle_foley_ids = vec![Some(7)];
    let mut shell = WindowShell {
        script_runtime: Some(GameRuntime::from_world_state(
            re_game::RuntimeWorldState::default(),
        )),
        player: Some(player),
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
    let projectile = result.expect("bounced projectile");
    assert_eq!(projectile.position, [0.0, 0.0, 0.0]);
    assert_eq!(projectile.traveled_distance, 0.0);
    let runtime = shell.script_runtime.as_ref().expect("runtime");
    let actual_next = runtime.game_random.next_unit();
    let mut expected = re_core::rng::Random::default();
    let _ = expected.next_unit();
    assert_eq!(actual_next, expected.next_unit());
}

#[test]
pub(crate) fn projectile_surface_resting_matches_generic_thing_thresholds() {
    assert!(projectile_surface_resting([0.99, 0.99, 9.99]));
    assert!(!projectile_surface_resting([1.0, 0.0, 0.0]));
    assert!(!projectile_surface_resting([0.0, 1.0, 0.0]));
    assert!(!projectile_surface_resting([0.0, 0.0, 10.0]));
    // Each component is compared directly, without fabs.
    assert!(projectile_surface_resting([-100.0, -100.0, -100.0]));
}
