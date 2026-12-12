//! Tests: pedestrian wandering and interest points.

use super::*;

#[test]
pub(crate) fn lens_flare_queue_is_capped_at_thirty_two_things() {
    let mut world = crate::RuntimeWorldState::default();
    let mut runtime_positions = BTreeMap::new();
    for guid in 1..=40 {
        world.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
            owner_guid: 0,
            spawned_guid: guid,
            template_name: None,
            near_distance_bits: None,
            near_flags: None,
        });
        world.seed_thing_render_flags(guid, 0x20);
        runtime_positions.insert((0, guid as u32), [guid as f32, 0.0, 0.0]);
    }
    let mut runtime = GameRuntime::from_world_state(world);
    runtime.render_positions = runtime_positions;

    let billboards = runtime.lens_flare_billboards(5_250, 3);
    assert_eq!(billboards.len(), 32);
    assert_eq!(billboards.first().unwrap().center[0], 1.0);
    assert_eq!(billboards.last().unwrap().center[0], 32.0);
}

#[test]
pub(crate) fn disabled_thing_collision_is_skipped_by_target_ray() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_thing_kind(30, crate::RuntimeThingKind::Prop);
    world_state.seed_thing_collision_profile(30, THING_COLLIDE_SPHERE, 4.0f32.to_bits(), 0);
    let mut runtime = GameRuntime::from_world_state(world_state);
    let ray = ScreenRay {
        origin: glam::Vec3::new(0.0, -10.0, 0.0),
        direction: glam::Vec3::Y,
        max_distance: 100.0,
    };
    assert_eq!(
        runtime.ray_distance_to_runtime_thing(ray, 30, [0.0; 3]),
        Some(6.0)
    );
    runtime
        .world_state
        .seed_thing_flags(30, THING_FLAG_DISABLECOLLIDE);
    assert_eq!(
        runtime.ray_distance_to_runtime_thing(ray, 30, [0.0; 3]),
        None
    );
}

#[test]
pub(crate) fn type_seven_effect_maps_resolved_value_to_typed_instant_damage() {
    assert_eq!(
        GameRuntime::instant_damage_effect(7, 3, 45.0),
        Some((3, 45.0))
    );
    assert_eq!(
        GameRuntime::instant_damage_effect(7, 4, 15.0),
        Some((4, 15.0))
    );
    assert_eq!(GameRuntime::instant_damage_effect(8, 3, 45.0), None);
    assert_eq!(GameRuntime::instant_damage_effect(7, 3, 0.0), None);
}

#[test]
pub(crate) fn rollover_screen_ray_is_capped_at_two_thousand_units() {
    let ray = ScreenRay {
        origin: glam::Vec3::ZERO,
        direction: glam::Vec3::X,
        max_distance: 200_000.0,
    };
    assert_eq!(
        rollover_limited_screen_ray(ray).max_distance,
        ROLLOVER_RAY_LIMIT
    );

    let short_ray = ScreenRay {
        max_distance: 1500.0,
        ..ray
    };
    assert_eq!(rollover_limited_screen_ray(short_ray).max_distance, 1500.0);
}

#[test]
pub(crate) fn pedwander_decision_uses_contiguous_interest_group_and_cadence() {
    let points = vec![
        re_scene::RenderSceneInterestPointPlan {
            sector_index: 0,
            position: [50.0, 0.0, 0.0],
            interest_num: 3,
            field_04: 0,
            field_3c: 0,
            field_40: 0,
            field_44: 0,
        },
        re_scene::RenderSceneInterestPointPlan {
            sector_index: 0,
            position: [100.0, 0.0, 0.0],
            interest_num: 7,
            field_04: 0,
            field_3c: 0,
            field_40: 0,
            field_44: 0,
        },
        re_scene::RenderSceneInterestPointPlan {
            sector_index: 0,
            position: [200.0, 0.0, 0.0],
            interest_num: 7,
            field_04: 0,
            field_3c: 0,
            field_40: 0,
            field_44: 0,
        },
        // Only the first contiguous run is counted.
        re_scene::RenderSceneInterestPointPlan {
            sector_index: 0,
            position: [300.0, 0.0, 0.0],
            interest_num: 9,
            field_04: 0,
            field_3c: 0,
            field_40: 0,
            field_44: 0,
        },
        re_scene::RenderSceneInterestPointPlan {
            sector_index: 0,
            position: [400.0, 0.0, 0.0],
            interest_num: 7,
            field_04: 0,
            field_3c: 0,
            field_40: 0,
            field_44: 0,
        },
    ];
    let mut random = re_core::rng::Random::default();

    let (destination, delay) = pedwander_decision(&points, 7, [0.0, 0.0, 0.0], 0.0, 0, &mut random);

    assert!(matches!(
        destination,
        Some([100.0, 0.0, 0.0] | [200.0, 0.0, 0.0])
    ));
    assert!((Duration::from_millis(1000)..=Duration::from_millis(6000)).contains(&delay));
}

#[test]
pub(crate) fn pedwander_decision_retries_in_500ms_when_random_point_exceeds_radius() {
    let points = vec![re_scene::RenderSceneInterestPointPlan {
        sector_index: 0,
        position: [30.0, 40.0, 120.0],
        interest_num: 2,
        field_04: 0,
        field_3c: 0,
        field_40: 0,
        field_44: 0,
    }];
    let mut random = re_core::rng::Random::default();

    let (destination, delay) =
        pedwander_decision(&points, 2, [0.0, 0.0, 0.0], 100.0, 0, &mut random);

    assert_eq!(destination, None);
    assert_eq!(delay, Duration::from_millis(500));
    // Only the point-selection rand() is consumed on the early-return path.
    assert_eq!(random.next_i15(), 18467);
}

#[test]
pub(crate) fn pedwander_main_flag_stops_wander_action_and_schedules_retry() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_PEDWANDER));
    world_state.ai_main_flags = AIMAIN_FLAG_NOPEDWANDER;
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime
        .actor_pedwander_destinations
        .insert(5, [100.0, 0.0, 0.0]);
    runtime.actor_nav_paths.insert(
        5,
        ActorNavPath {
            target: [100.0, 0.0, 0.0],
            waypoints: vec![[50.0, 0.0, 0.0]],
            next_waypoint: 0,
        },
    );
    assert!(runtime.play_actor_motion_set_mode(5, MOTION_WALK, true, 1.0));
    runtime.pedwander_locomotion.insert(5);

    let before = Instant::now();
    let tick = runtime.advance_pedwander_locomotion(1.0 / 60.0, None);

    assert!(runtime.actor_pedwander_destinations.is_empty());
    assert!(!runtime.actor_nav_paths.contains_key(&5));
    assert!(runtime.pedwander_locomotion.is_empty());
    assert!(
        runtime
            .actor_next_pedwander_at
            .get(&5)
            .is_some_and(|deadline| *deadline >= before + Duration::from_millis(1000))
    );
    assert!(tick.render_updates.is_empty());
    assert_eq!(tick.motion_updates.len(), 1);
    assert_eq!(tick.motion_updates[0].actor_guid, 5);
    assert_eq!(tick.motion_updates[0].motion_mode, MOTION_STAND);
}

pub(crate) fn pedfly_test_collision(blocked: bool) -> crate::WorldCollisionMesh {
    let mut collision = if blocked {
        crate::WorldCollisionMesh::from_indexed_vertices_with_triangle_sectors(
            &[[0.0, -100.0, 0.0], [0.0, 100.0, 0.0], [0.0, 0.0, 200.0]],
            &[0, 1, 2],
            &[Some(0)],
        )
    } else {
        crate::WorldCollisionMesh::from_indexed_vertices(&[], &[])
    };
    collision.set_sector_topology(&[re_scene::RenderLevelSectorTopologyPlan {
        flags: 0,
        containment_planes: Vec::new(),
        portals: Vec::new(),
    }]);
    collision
}

#[test]
pub(crate) fn pedfly_decision_uses_corridor_and_long_cadence() {
    let points = [re_scene::RenderSceneInterestPointPlan {
        sector_index: 0,
        position: [5.0, 0.0, 0.0],
        interest_num: 4,
        field_04: 0,
        field_3c: 0,
        field_40: 0,
        field_44: 0,
    }];
    let collision = pedfly_test_collision(false);
    let mut random = re_core::rng::Random::default();

    let (destination, delay) =
        pedfly_decision(&points, 4, [-5.0, 0.0, 0.0], Some(&collision), &mut random);

    assert_eq!(destination, Some([5.0, 0.0, 0.0]));
    assert!((Duration::from_millis(1000)..=Duration::from_millis(16000)).contains(&delay));
}

#[test]
pub(crate) fn pedfly_decision_retries_in_500ms_when_both_corridor_directions_are_blocked() {
    let points = [re_scene::RenderSceneInterestPointPlan {
        sector_index: 0,
        position: [5.0, 0.0, 0.0],
        interest_num: 4,
        field_04: 0,
        field_3c: 0,
        field_40: 0,
        field_44: 0,
    }];
    let collision = pedfly_test_collision(true);
    let mut random = re_core::rng::Random::default();

    let (destination, delay) =
        pedfly_decision(&points, 4, [-5.0, 0.0, 0.0], Some(&collision), &mut random);

    assert_eq!(destination, None);
    assert_eq!(delay, Duration::from_millis(500));
}

#[test]
pub(crate) fn pedfly_main_flag_stops_flight_action_and_schedules_retry() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_PEDFLY));
    world_state.ai_main_flags = AIMAIN_FLAG_NOPEDFLY;
    let mut runtime = GameRuntime::from_world_state(world_state);
    assert!(runtime.play_actor_motion_set_mode(5, MOTION_WALK, true, 1.0));
    runtime
        .actor_pedfly_destinations
        .insert(5, [100.0, 0.0, 50.0]);
    runtime.pedfly_locomotion.insert(5);

    let before = Instant::now();
    let tick = runtime.advance_pedfly_locomotion(1.0 / 60.0, None);

    assert!(runtime.actor_pedfly_destinations.is_empty());
    assert!(runtime.pedfly_locomotion.is_empty());
    assert!(
        runtime
            .actor_next_pedfly_at
            .get(&5)
            .is_some_and(|deadline| *deadline >= before + Duration::from_millis(1000))
    );
    assert!(tick.render_updates.is_empty());
    assert_eq!(tick.motion_updates.len(), 1);
    assert_eq!(tick.motion_updates[0].actor_guid, 5);
    assert_eq!(tick.motion_updates[0].motion_mode, MOTION_STAND);
}

#[test]
pub(crate) fn a_halted_pedestrian_stands_until_it_is_free_to_walk_again() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_PEDWANDER));
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime
        .actor_pedwander_destinations
        .insert(5, [100.0, 0.0, 0.0]);
    assert!(runtime.play_actor_motion_set_mode(5, MOTION_WALK, true, 1.0));
    runtime.pedwander_locomotion.insert(5);

    runtime.halt_actor_walk(5);
    let tick = runtime.advance_pedwander_locomotion(1.0 / 60.0, None);
    assert!(runtime.actor_pedwander_destinations.is_empty());
    assert!(tick.render_updates.is_empty());
    assert_eq!(tick.motion_updates.len(), 1);
    assert_eq!(tick.motion_updates[0].motion_mode, MOTION_STAND);

    let now = Instant::now();
    assert!(!runtime.actor_is_busy(5, now));
    let until = now + Duration::from_secs(1);
    runtime.sync_actor_action_recovery_deadlines(BTreeMap::from([(5, until)]));
    assert!(runtime.actor_is_busy(5, now));
    assert!(!runtime.actor_is_busy(5, until));
}
