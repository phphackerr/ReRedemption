//! Explosions and their damage pulses.

use super::*;

#[test]
pub(crate) fn projectile_party_player_passthrough_consumes_margin_rng_and_reaches_next_contact() {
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
    world_state.seed_thing_kind(80, re_game::RuntimeThingKind::Thing);
    world_state.seed_thing_collision_profile(80, THING_COLLIDE_SPHERE, 10.0f32.to_bits(), 0);
    world_state.seed_container_profile(80, 0x02, 100.0f32.to_bits());
    world_state.actors.get_mut(&5).expect("owner").flags |= THING_AF_INPARTY;
    world_state.actors.get_mut(&7).expect("party target").flags |= THING_AF_INPARTY;
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(5, THING_TYPE_PLAYER);
    runtime.thing_game_types.insert(7, THING_TYPE_PLAYER);
    runtime.thing_game_types.insert(80, THING_TYPE_CONTAINER);
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [30.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 80), [60.0, 0.0, 48.0]);

    let mut expected_random = re_core::rng::Random::default();
    let _ = expected_random.next_unit();
    let _ = expected_random.next_unit();
    let expected_after_passthrough = expected_random.next_unit();

    let source = WindowScriptProjectileSource {
        owner_guid: 5,
        damage: 0.0,
        damage_type: 0,
        projectile_template_name: Some("party_test".to_owned()),
        projectile_speed: Some(100.0),
        projectile_velocity: Some([0.0, 100.0, 0.0]),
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
    assert_eq!(
        runtime
            .world_state
            .thing(80)
            .map(|thing| f32::from_bits(thing.container_health_bits)),
        Some(100.0)
    );
    assert_eq!(runtime.game_random.next_unit(), expected_after_passthrough);
}

#[test]
pub(crate) fn explosion_set_damage_restores_optional_damage_state() {
    let now = Instant::now();
    let mut explosion = WindowActiveExplosion {
        explosion_guid: 70,
        source_guid: 5,
        position: [0.0; 3],
        flags: 0,
        started_at: now,
        events: Vec::new(),
        next_event_index: 0,
        mark_material: None,
        min_damage: 0.0,
        max_damage: 0.0,
        damage_type: 0,
        damage_radius: 100.0,
        damage_pulse_ms: 0,
        next_damage_at: None,
    };
    let event = re_formats::ExplosionEvent {
        time_ms: 0,
        command: "SETDAMAGE".to_owned(),
        arguments: vec![
            "10".to_owned(),
            "30".to_owned(),
            "250".to_owned(),
            "4".to_owned(),
            "64".to_owned(),
        ],
    };

    apply_explosion_set_damage(&mut explosion, &event, now);

    assert_eq!(explosion.min_damage, 10.0);
    assert_eq!(explosion.max_damage, 30.0);
    assert_eq!(explosion.damage_pulse_ms, 250);
    assert_eq!(explosion.damage_type, 4);
    assert_eq!(explosion.damage_radius, 64.0);
    assert_eq!(explosion.next_damage_at, Some(now));
}

#[test]
pub(crate) fn explosion_set_damage_preserves_signed_pulse() {
    let now = Instant::now();
    let mut explosion = WindowActiveExplosion {
        explosion_guid: 70,
        source_guid: 5,
        position: [0.0; 3],
        flags: 0,
        started_at: now,
        events: Vec::new(),
        next_event_index: 0,
        mark_material: None,
        min_damage: 0.0,
        max_damage: 0.0,
        damage_type: 0,
        damage_radius: 100.0,
        damage_pulse_ms: 0,
        next_damage_at: None,
    };
    let event = re_formats::ExplosionEvent {
        time_ms: 0,
        command: "SETDAMAGE".to_owned(),
        arguments: vec!["10".to_owned(), "30".to_owned(), "-25".to_owned()],
    };

    apply_explosion_set_damage(&mut explosion, &event, now);

    assert_eq!(explosion.damage_pulse_ms, -25);
    assert_eq!(explosion.next_damage_at, Some(now));
    assert_eq!(
        shift_instant_ms(now, explosion.damage_pulse_ms),
        now.checked_sub(Duration::from_millis(25))
    );
}

#[test]
pub(crate) fn explosion_pulse_starts_after_set_damage_update() {
    let started_at = Instant::now();
    let now = started_at + Duration::from_millis(1);
    let mut shell = WindowShell::default();
    shell.combat.active_explosions.push(WindowActiveExplosion {
        explosion_guid: 70,
        source_guid: 5,
        position: [0.0; 3],
        flags: 0,
        started_at,
        events: vec![
            re_formats::ExplosionEvent {
                time_ms: 0,
                command: "SETDAMAGE".to_owned(),
                arguments: vec!["10".to_owned(), "30".to_owned(), "250".to_owned()],
            },
            re_formats::ExplosionEvent {
                time_ms: 1000,
                command: "NOP".to_owned(),
                arguments: Vec::new(),
            },
        ],
        next_event_index: 0,
        mark_material: None,
        min_damage: 0.0,
        max_damage: 0.0,
        damage_type: 0,
        damage_radius: 100.0,
        damage_pulse_ms: 0,
        next_damage_at: None,
    });

    shell.advance_active_explosions(now);

    let explosion = shell.combat.active_explosions.first().unwrap();
    assert_eq!(explosion.next_event_index, 1);
    assert_eq!(explosion.next_damage_at, Some(now));
}

#[test]
pub(crate) fn explosion_end_of_nex_removes_thing_even_with_damage_pulse() {
    let now = Instant::now();
    let mut shell = WindowShell::default();
    shell.combat.active_explosions.push(WindowActiveExplosion {
        explosion_guid: 70,
        source_guid: 5,
        position: [0.0; 3],
        flags: 0,
        started_at: now,
        events: vec![re_formats::ExplosionEvent {
            time_ms: 0,
            command: "SETDAMAGE".to_owned(),
            arguments: vec!["10".to_owned(), "30".to_owned(), "250".to_owned()],
        }],
        next_event_index: 0,
        mark_material: None,
        min_damage: 0.0,
        max_damage: 0.0,
        damage_type: 0,
        damage_radius: 100.0,
        damage_pulse_ms: 0,
        next_damage_at: None,
    });

    shell.advance_active_explosions(now);

    assert!(shell.combat.active_explosions.is_empty());
}

#[test]
pub(crate) fn explosion_set_damage_integer_parser_matches_atoi_shape() {
    assert_eq!(parse_nex_atoi("  +12tail"), 12);
    assert_eq!(parse_nex_atoi("-7"), -7);
    assert_eq!(parse_nex_atoi("0x10"), 0);
    assert_eq!(parse_nex_atoi("nonnumeric"), 0);
}

#[test]
pub(crate) fn explosion_damage_triggers_projectile_explode_on_damage() {
    let attack = test_pending_player_attack(5, 7);
    let mut source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    source.projectile_flags = PROJECTILE_FLAG_EXPLODE_ON_DAMAGE;
    source.projectile_explosion_template = Some("blast".to_owned());
    let now = Instant::now();
    let mut shell = WindowShell::default();
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: now,
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [20.0, 0.0, 0.0],
            velocity: [0.0; 3],
            physics_resting: false,
            traveled_distance: 0.0,
            max_distance: None,
            expires_at: None,
        });
    let explosion = WindowActiveExplosion {
        explosion_guid: 70,
        source_guid: 5,
        position: [0.0; 3],
        flags: 0,
        started_at: now,
        events: Vec::new(),
        next_event_index: 0,
        mark_material: None,
        min_damage: 10.0,
        max_damage: 30.0,
        damage_type: 0,
        damage_radius: 64.0,
        damage_pulse_ms: 0,
        next_damage_at: None,
    };

    shell.apply_active_explosion_damage(&explosion, now);

    assert!(shell.combat.active_projectiles.is_empty());
}

#[test]
pub(crate) fn explosion_projectile_filter_preserves_explode_on_damage_projectile() {
    let attack = test_pending_player_attack(5, 7);
    let mut source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    source.projectile_flags = PROJECTILE_FLAG_EXPLODE_ON_DAMAGE;
    source.projectile_explosion_template = Some("blast".to_owned());
    let now = Instant::now();
    let mut shell = WindowShell::default();
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: now,
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [20.0, 0.0, 0.0],
            velocity: [0.0; 3],
            physics_resting: false,
            traveled_distance: 0.0,
            max_distance: None,
            expires_at: None,
        });
    let explosion = WindowActiveExplosion {
        explosion_guid: 70,
        source_guid: 5,
        position: [0.0; 3],
        flags: EXPLOSION_FLAG_SKIP_PROJECTILES,
        started_at: now,
        events: Vec::new(),
        next_event_index: 0,
        mark_material: None,
        min_damage: 10.0,
        max_damage: 30.0,
        damage_type: 0,
        damage_radius: 64.0,
        damage_pulse_ms: 0,
        next_damage_at: None,
    };

    shell.apply_active_explosion_damage(&explosion, now);

    assert_eq!(shell.combat.active_projectiles.len(), 1);
}

#[test]
pub(crate) fn explosion_query_distance_matches_sphere_and_cylinder_metrics() {
    assert_eq!(
        explosion_query_distance(
            [0.0, 0.0, 0.0],
            64.0,
            [30.0, 40.0, 0.0],
            THING_COLLIDE_SPHERE,
            10.0,
            0.0,
        ),
        Some(50.0)
    );
    assert_eq!(
        explosion_query_distance(
            [0.0, 0.0, 50.0],
            64.0,
            [30.0, 40.0, 0.0],
            THING_COLLIDE_CYL,
            10.0,
            100.0,
        ),
        Some(50.0)
    );
    assert_eq!(
        explosion_query_distance(
            [0.0, 0.0, 200.0],
            32.0,
            [0.0, 0.0, 0.0],
            THING_COLLIDE_CYL,
            10.0,
            100.0,
        ),
        None
    );
    assert_eq!(
        explosion_query_distance(
            [0.0, 0.0, 0.0],
            64.0,
            [0.0, 0.0, 0.0],
            THING_COLLIDE_BBOX,
            10.0,
            10.0,
        ),
        None
    );
}

#[test]
pub(crate) fn explosion_bbox_overlap_matches_axis_interval_test() {
    let bounds = TriggerBounds {
        min: [-1.0, -1.0, -1.0],
        max: [1.0, 1.0, 1.0],
    };
    assert!(explosion_bbox_overlap(
        [1.9, 1.9, 0.0],
        1.0,
        [0.0; 3],
        [0.0; 3],
        bounds,
    ));
    assert!(!explosion_bbox_overlap(
        [2.01, 0.0, 0.0],
        1.0,
        [0.0; 3],
        [0.0; 3],
        bounds,
    ));

    let long_x = TriggerBounds {
        min: [-4.0, -1.0, -1.0],
        max: [4.0, 1.0, 1.0],
    };
    assert!(!explosion_bbox_overlap(
        [0.0, 3.0, 0.0],
        1.0,
        [0.0; 3],
        [0.0; 3],
        long_x,
    ));
    assert!(explosion_bbox_overlap(
        [0.0, 3.0, 0.0],
        1.0,
        [0.0; 3],
        [0.0, 0.0, 90.0],
        long_x,
    ));

    let orientation = [20.0, -30.0, 40.0];
    let world_offset =
        re_scene::thing_transform_vector_for_orientation(orientation, [3.5, 0.0, 0.0])
            .expect("mixed-axis orientation");
    assert!(explosion_bbox_overlap(
        world_offset,
        1.0,
        [0.0; 3],
        orientation,
        long_x,
    ));
    let world_offset =
        re_scene::thing_transform_vector_for_orientation(orientation, [0.0, 2.1, 0.0])
            .expect("mixed-axis orientation");
    assert!(!explosion_bbox_overlap(
        world_offset,
        1.0,
        [0.0; 3],
        orientation,
        long_x,
    ));
}

#[test]
pub(crate) fn explosion_bbox_query_uses_zero_falloff_distance() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 80,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world_state.seed_thing_collision_profile(80, THING_COLLIDE_BBOX, 0, 0);
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_render_bounds.insert(
        80,
        TriggerBounds {
            min: [-2.0, -2.0, -2.0],
            max: [2.0, 2.0, 2.0],
        },
    );
    let now = Instant::now();
    let explosion = WindowActiveExplosion {
        explosion_guid: 70,
        source_guid: 5,
        position: [3.0, 0.0, 0.0],
        flags: 0,
        started_at: now,
        events: Vec::new(),
        next_event_index: 0,
        mark_material: None,
        min_damage: 10.0,
        max_damage: 30.0,
        damage_type: 0,
        damage_radius: 1.0,
        damage_pulse_ms: 0,
        next_damage_at: None,
    };
    let thing = runtime.world_state.thing(80).expect("thing");

    assert_eq!(
        runtime_explosion_query_distance(&runtime, &explosion, thing, [0.0; 3]),
        Some(0.0)
    );
    assert_eq!(explosion_damage_value(&explosion, 0.0), 30.0);
}

#[test]
pub(crate) fn explosion_bbox_prop_dispatches_damaged_callback_path() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 80,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world_state.seed_thing_collision_profile(80, THING_COLLIDE_BBOX, 0, 0);
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(80, THING_TYPE_PROP);
    runtime.render_positions.insert((0, 80), [0.0; 3]);
    runtime.thing_render_bounds.insert(
        80,
        TriggerBounds {
            min: [-2.0, -2.0, -2.0],
            max: [2.0, 2.0, 2.0],
        },
    );
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };
    let now = Instant::now();
    let explosion = WindowActiveExplosion {
        explosion_guid: 70,
        source_guid: 99,
        position: [3.0, 0.0, 0.0],
        flags: 0,
        started_at: now,
        events: Vec::new(),
        next_event_index: 0,
        mark_material: None,
        min_damage: 10.0,
        max_damage: 30.0,
        damage_type: 4,
        damage_radius: 1.0,
        damage_pulse_ms: 0,
        next_damage_at: None,
    };

    shell.apply_active_explosion_damage(&explosion, now);

    assert!(shell.console.runtime.output().iter().any(|line| {
            line.text.contains(
                "combat_explosion_prop source=0 explosion=70 target=80 damage=30.0 filtered=30.0 damage_type=4 invocations=0",
            )
        }));
}

#[test]
pub(crate) fn explosion_dynamic_los_matches_blocker_flag_and_hit_order() {
    let mut world_state = re_game::RuntimeWorldState::default();
    for guid in [20, 30] {
        world_state.apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
            owner_guid: 0,
            spawned_guid: guid,
            template_name: None,
            near_distance_bits: None,
            near_flags: None,
        });
        world_state.seed_thing_collision_profile(guid, THING_COLLIDE_SPHERE, 1.0f32.to_bits(), 0);
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 20), [10.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 30), [5.0, 0.0, 0.0]);
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };

    // Ordinary dynamic things are transparent to explosion line-of-sight.
    assert!(shell.active_explosion_ray_clear(20, [0.0, 0.0, 0.0], [10.0, 0.0, 0.0], 10.0,));

    shell
        .script_runtime
        .as_mut()
        .and_then(|runtime| runtime.world_state.things.get_mut(&30))
        .expect("blocker")
        .flags |= THING_FLAG_BLOCKS_EXPLOSION_LOS;
    assert!(!shell.active_explosion_ray_clear(20, [0.0, 0.0, 0.0], [10.0, 0.0, 0.0], 10.0,));

    // Result iteration returns clear as soon as the target hit appears,
    // even when a flagged blocker exists farther along the same ray.
    if let Some(runtime) = &mut shell.script_runtime {
        runtime.render_positions.insert((0, 20), [5.0, 0.0, 0.0]);
        runtime.render_positions.insert((0, 30), [9.0, 0.0, 0.0]);
    }
    assert!(shell.active_explosion_ray_clear(20, [0.0, 0.0, 0.0], [5.0, 0.0, 0.0], 10.0,));
}

#[test]
pub(crate) fn explosion_damage_falloff_uses_unclamped_result_distance() {
    let now = Instant::now();
    let explosion = WindowActiveExplosion {
        explosion_guid: 70,
        source_guid: 5,
        position: [0.0; 3],
        flags: 0,
        started_at: now,
        events: Vec::new(),
        next_event_index: 0,
        mark_material: None,
        min_damage: 10.0,
        max_damage: 30.0,
        damage_type: 0,
        damage_radius: 100.0,
        damage_pulse_ms: 0,
        next_damage_at: None,
    };

    assert_eq!(explosion_damage_value(&explosion, 0.0), 30.0);
    assert_eq!(explosion_damage_value(&explosion, 50.0), 20.0);
    assert_eq!(explosion_damage_value(&explosion, 125.0), 5.0);
}

#[test]
pub(crate) fn explosion_type_filter_bits_match_thing_switch() {
    assert!(explosion_type_filtered(
        EXPLOSION_FLAG_SKIP_PLAYERS,
        THING_TYPE_PLAYER
    ));
    assert!(explosion_type_filtered(
        EXPLOSION_FLAG_SKIP_ACTORS,
        THING_TYPE_ACTOR
    ));
    assert!(explosion_type_filtered(
        EXPLOSION_FLAG_SKIP_CONTAINERS,
        THING_TYPE_CONTAINER
    ));
    assert!(explosion_type_filtered(
        EXPLOSION_FLAG_SKIP_PROJECTILES,
        THING_TYPE_PROJECTILE
    ));
    assert!(explosion_type_filtered(
        EXPLOSION_FLAG_SKIP_PROPS,
        THING_TYPE_PROP
    ));
    assert!(!explosion_type_filtered(
        EXPLOSION_FLAG_SKIP_ACTORS,
        THING_TYPE_PLAYER
    ));
}

#[test]
pub(crate) fn explosion_allied_filter_skips_team_compatible_actor() {
    let mut world_state = re_game::RuntimeWorldState::default();
    for guid in [5, 20] {
        world_state.seed_actor_health_profile_bits(guid, 100.0f32.to_bits(), 100.0f32.to_bits());
        world_state.seed_thing_collision_profile(
            guid,
            THING_COLLIDE_CYL,
            16.0f32.to_bits(),
            96.0f32.to_bits(),
        );
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(5, THING_TYPE_ACTOR);
    runtime.thing_game_types.insert(20, THING_TYPE_ACTOR);
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 20), [50.0, 0.0, 0.0]);
    let mut source_profile = test_actor_ai_profile();
    source_profile.team = Some(12);
    runtime.actor_ai_profiles.insert(5, source_profile);
    let mut target_profile = test_actor_ai_profile();
    target_profile.team = Some(12);
    runtime.actor_ai_profiles.insert(20, target_profile);
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };
    let now = Instant::now();
    let explosion = WindowActiveExplosion {
        explosion_guid: 70,
        source_guid: 5,
        position: [0.0, 0.0, 0.0],
        flags: EXPLOSION_FLAG_SKIP_ALLIES,
        started_at: now,
        events: Vec::new(),
        next_event_index: 0,
        mark_material: None,
        min_damage: 10.0,
        max_damage: 30.0,
        damage_type: 0,
        damage_radius: 100.0,
        damage_pulse_ms: 0,
        next_damage_at: None,
    };

    shell.apply_active_explosion_damage(&explosion, now);

    assert_eq!(
        shell
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.actor(20))
            .map(|actor| f32::from_bits(actor.health_bits)),
        Some(100.0)
    );
}

#[test]
pub(crate) fn explosion_source_filter_preserves_source_projectile() {
    let attack = test_pending_player_attack(5, 7);
    let mut source = match &attack.source {
        WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
        WindowPendingCombatSource::Npc(_) => unreachable!(),
    };
    source.projectile_flags = PROJECTILE_FLAG_EXPLODE_ON_DAMAGE;
    source.projectile_explosion_template = Some("blast".to_owned());
    let now = Instant::now();
    let mut shell = WindowShell::default();
    shell
        .combat
        .active_projectiles
        .push(WindowActiveProjectile {
            fired_at: now,
            projectile_guid: 99,
            source: WindowProjectileSource::Player(source),
            position: [20.0, 0.0, 0.0],
            velocity: [0.0; 3],
            physics_resting: false,
            traveled_distance: 0.0,
            max_distance: None,
            expires_at: None,
        });
    let explosion = WindowActiveExplosion {
        explosion_guid: 70,
        source_guid: 99,
        position: [0.0; 3],
        flags: EXPLOSION_FLAG_SKIP_SOURCE,
        started_at: now,
        events: Vec::new(),
        next_event_index: 0,
        mark_material: None,
        min_damage: 10.0,
        max_damage: 30.0,
        damage_type: 0,
        damage_radius: 64.0,
        damage_pulse_ms: 0,
        next_damage_at: None,
    };

    shell.apply_active_explosion_damage(&explosion, now);

    assert_eq!(shell.combat.active_projectiles.len(), 1);
}

#[test]
pub(crate) fn explosion_damages_cylinder_actor_and_container_with_falloff() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_thing_collision_profile(
        20,
        THING_COLLIDE_CYL,
        16.0f32.to_bits(),
        96.0f32.to_bits(),
    );
    world_state.apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 80,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world_state.seed_thing_collision_profile(
        80,
        THING_COLLIDE_CYL,
        16.0f32.to_bits(),
        64.0f32.to_bits(),
    );
    world_state.seed_container_profile(80, 0x02, 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(20, THING_TYPE_ACTOR);
    runtime.thing_game_types.insert(80, THING_TYPE_CONTAINER);
    runtime.render_positions.insert((0, 20), [50.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 80), [50.0, 0.0, 0.0]);
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };
    let now = Instant::now();
    let explosion = WindowActiveExplosion {
        explosion_guid: 70,
        source_guid: 99,
        position: [0.0, 0.0, 0.0],
        flags: 0,
        started_at: now,
        events: Vec::new(),
        next_event_index: 0,
        mark_material: None,
        min_damage: 10.0,
        max_damage: 30.0,
        damage_type: 0,
        damage_radius: 100.0,
        damage_pulse_ms: 0,
        next_damage_at: None,
    };

    shell.apply_active_explosion_damage(&explosion, now);

    let runtime = shell.script_runtime.as_ref().expect("runtime");
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .map(|actor| f32::from_bits(actor.health_bits)),
        Some(80.0)
    );
    assert_eq!(
        runtime
            .world_state
            .thing(80)
            .map(|thing| f32::from_bits(thing.container_health_bits)),
        Some(80.0)
    );
}

#[test]
pub(crate) fn the_model_of_an_explosion_fades_in_from_faint_and_grows_from_its_own_size() {
    let started_at = Instant::now();
    let step = |time_ms, command: &str, arguments: &[&str]| re_formats::ExplosionEvent {
        time_ms,
        command: command.to_owned(),
        arguments: arguments.iter().map(|&word| word.to_owned()).collect(),
    };
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 5,
        spawned_guid: 70,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    let mut shell = WindowShell {
        script_runtime: Some(GameRuntime::from_world_state(world_state)),
        ..WindowShell::default()
    };
    for event in [
        step(1, "MODELALPHA", &["INSTANT", "0.1"]),
        step(1, "MODELALPHA", &["RAMP", "1.0", "100"]),
        step(1, "MODELSCALE", &["INSTANT", "0.1"]),
        step(1, "MODELSCALE", &["RAMP", "25.0", "600"]),
    ] {
        shell.change_explosion_model(70, &event, started_at);
    }
    let after = |shell: &mut WindowShell, ms| {
        let now = started_at + Duration::from_millis(ms);
        shell.sync_runtime_model_alpha(now);
        shell.sync_runtime_model_scale(now);
        (
            shell.model_alpha_ramps[&70].current_alpha,
            shell.model_scale_ramps[&70].current_scale[0],
        )
    };
    let (alpha, scale) = after(&mut shell, 0);
    assert!((alpha - 0.1).abs() < 0.001 && (scale - 1.0).abs() < 0.001);
    let (alpha, scale) = after(&mut shell, 50);
    assert!((alpha - 0.55).abs() < 0.001 && (scale - 3.0).abs() < 0.001);
    let (alpha, scale) = after(&mut shell, 700);
    assert!((alpha - 1.0).abs() < 0.001 && (scale - 25.0).abs() < 0.001);
}
