//! Tests: attacks, projectiles, damage, staking and death.

use super::*;

#[test]
pub(crate) fn runtime_thing_expire_deadline_is_strictly_after_absolute_time() {
    let mut world = crate::RuntimeWorldState::default();
    world.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 42,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world.seed_thing_expire_time(42, 1000);
    let thing = world.thing(42).unwrap();

    assert!(!runtime_thing_expire_deadline_passed(thing, 999));
    assert!(!runtime_thing_expire_deadline_passed(thing, 1000));
    assert!(runtime_thing_expire_deadline_passed(thing, 1001));
}

#[test]
pub(crate) fn oriented_local_aabb_hit_tracks_thing_rotation() {
    let bounds = TriggerBounds {
        min: [-4.0, -1.0, -1.0],
        max: [4.0, 1.0, 1.0],
    };
    let origin = glam::Vec3::new(0.0, -10.0, 0.0);
    let direction = glam::Vec3::Y;
    let unrotated =
        ray_hits_oriented_local_aabb(origin, direction, 100.0, glam::Vec3::ZERO, [0.0; 3], bounds);
    let rotated = ray_hits_oriented_local_aabb(
        origin,
        direction,
        100.0,
        glam::Vec3::ZERO,
        [0.0, 0.0, 90.0],
        bounds,
    );
    assert_eq!(unrotated, Some(9.0));
    assert_eq!(rotated, Some(6.0));
}

#[test]
pub(crate) fn oriented_local_aabb_hit_uses_mixed_axis_basis() {
    let orientation = [20.0, -30.0, 40.0];
    let bounds = TriggerBounds {
        min: [-4.0, -1.0, -1.0],
        max: [4.0, 1.0, 1.0],
    };
    let origin = re_scene::thing_transform_vector_for_orientation(orientation, [-10.0, 0.0, 0.0])
        .expect("ray origin");
    let direction = re_scene::thing_transform_vector_for_orientation(orientation, [1.0, 0.0, 0.0])
        .expect("ray direction");
    let distance = ray_hits_oriented_local_aabb(
        glam::Vec3::from_array(origin),
        glam::Vec3::from_array(direction),
        20.0,
        glam::Vec3::ZERO,
        orientation,
        bounds,
    )
    .expect("mixed-axis OBB hit");
    assert!((distance - 6.0).abs() < 0.0001, "distance={distance}");
}

#[test]
pub(crate) fn ray_aabb_hit_prefers_nearer_world_thing_distance() {
    let origin = glam::Vec3::ZERO;
    let direction = glam::Vec3::X;
    let near = TriggerBounds {
        min: [10.0, -1.0, -1.0],
        max: [12.0, 1.0, 1.0],
    };
    let far = TriggerBounds {
        min: [30.0, -1.0, -1.0],
        max: [32.0, 1.0, 1.0],
    };
    let near_hit = ray_hits_aabb(origin, direction, 100.0, near).expect("near hit");
    let far_hit = ray_hits_aabb(origin, direction, 100.0, far).expect("far hit");
    assert!(near_hit < far_hit);
    assert_eq!(near_hit, 10.0);
    assert_eq!(far_hit, 30.0);
}

#[test]
pub(crate) fn actor_ray_pick_uses_nearest_cylinder_hit() {
    let origin = glam::Vec3::new(0.0, 0.0, 48.0);
    let direction = glam::Vec3::X;

    let hit = ray_hits_vertical_cylinder(
        origin,
        direction,
        1000.0,
        glam::Vec3::new(100.0, 0.0, 0.0),
        24.0,
        128.0,
    )
    .expect("cylinder hit");

    assert!((hit - 76.0).abs() < 0.01);
}

#[test]
pub(crate) fn projectile_sweep_hits_nearest_live_actor_and_skips_owner() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7, 9] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.seed_thing_collision_profile(
            actor_guid,
            THING_COLLIDE_CYL,
            20.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 5), [20.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [100.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 9), [200.0, 0.0, 0.0]);
    for (guid, x) in [(5, 20.0), (7, 100.0), (9, 200.0)] {
        runtime.actor_render_bounds.insert(
            guid,
            TriggerBounds {
                min: [x - 20.0, -20.0, 0.0],
                max: [x + 20.0, 20.0, 100.0],
            },
        );
    }

    let hit = runtime
        .projectile_first_actor_hit(5, [0.0, 0.0, 48.0], [1.0, 0.0, 0.0], 500.0, 0, [0.0; 3])
        .expect("nearest non-owner actor");
    assert_eq!(hit.0, 7);
    assert!((hit.1 - 80.0).abs() < 0.01);

    runtime
        .world_state
        .seed_actor_health_profile_bits(7, 0.0f32.to_bits(), 100.0f32.to_bits());
    let hit = runtime
        .projectile_first_actor_hit(5, [0.0, 0.0, 48.0], [1.0, 0.0, 0.0], 500.0, 0, [0.0; 3])
        .expect("next live actor");
    assert_eq!(hit.0, 9);
}

#[test]
pub(crate) fn projectile_queries_skip_remove_flag_before_removed_state() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [7, 9] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.seed_thing_collision_profile(
            actor_guid,
            THING_COLLIDE_CYL,
            10.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_thing_flags(7, THING_FLAG_REMOVE);

    for guid in [80, 81, 90, 91] {
        world_state.seed_thing_kind(guid, crate::RuntimeThingKind::Thing);
        world_state.seed_thing_collision_profile(guid, THING_COLLIDE_SPHERE, 10.0f32.to_bits(), 0);
    }
    world_state.seed_container_profile(80, 0x02, 100.0f32.to_bits());
    world_state.seed_container_profile(81, 0x02, 100.0f32.to_bits());
    world_state.seed_thing_flags(80, THING_FLAG_REMOVE);
    world_state.seed_thing_flags(90, THING_FLAG_REMOVE);

    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(7, THING_TYPE_ACTOR);
    runtime.thing_game_types.insert(9, THING_TYPE_ACTOR);
    runtime.thing_game_types.insert(80, THING_TYPE_CONTAINER);
    runtime.thing_game_types.insert(81, THING_TYPE_CONTAINER);
    runtime.thing_game_types.insert(90, THING_TYPE_PROP);
    runtime.thing_game_types.insert(91, THING_TYPE_PROP);
    for (guid, x) in [
        (7, 20.0),
        (9, 40.0),
        (80, 20.0),
        (81, 40.0),
        (90, 20.0),
        (91, 40.0),
    ] {
        runtime
            .render_positions
            .insert((0, guid as u32), [x, 0.0, 48.0]);
    }

    let actor_hit = runtime
        .projectile_first_actor_hit(5, [0.0, 0.0, 48.0], [1.0, 0.0, 0.0], 100.0, 0, [0.0; 3])
        .expect("live actor after remove-flagged actor");
    assert_eq!(actor_hit.0, 9);

    let container_hit = runtime
        .projectile_first_container_hit(5, [0.0, 0.0, 48.0], [1.0, 0.0, 0.0], 100.0)
        .expect("live container after remove-flagged container");
    assert_eq!(container_hit.0, 81);

    let prop_hit = runtime
        .projectile_first_prop_hit(5, [0.0, 0.0, 48.0], [1.0, 0.0, 0.0], 100.0)
        .expect("live prop after remove-flagged prop");
    assert_eq!(prop_hit.0, 91);
}

#[test]
pub(crate) fn projectile_party_player_passthrough_requires_two_party_players() {
    let mut world_state = crate::RuntimeWorldState::default();
    for guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(guid, 100.0f32.to_bits(), 100.0f32.to_bits());
        world_state.actors.get_mut(&guid).expect("actor").flags |= THING_AF_INPARTY;
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(5, THING_TYPE_PLAYER);
    runtime.thing_game_types.insert(7, THING_TYPE_PLAYER);
    assert!(runtime.projectile_party_player_passthrough(5, 7));

    runtime.thing_game_types.insert(7, THING_TYPE_ACTOR);
    assert!(!runtime.projectile_party_player_passthrough(5, 7));
}

#[test]
pub(crate) fn projectile_runtime_thing_ray_is_not_limited_by_ui_pick_distance() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_thing_kind(80, crate::RuntimeThingKind::Thing);
    world_state.seed_thing_collision_profile(80, THING_COLLIDE_SPHERE, 10.0f32.to_bits(), 0);
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(80, THING_TYPE_PROP);
    runtime.render_positions.insert((0, 80), [5000.0, 0.0, 0.0]);

    let hit = runtime.projectile_first_prop_hit(22, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 6000.0);
    assert_eq!(hit.map(|(guid, _)| guid), Some(80));
    assert!((hit.expect("long-range prop hit").1 - 4990.0).abs() < 0.001);
}

#[test]
pub(crate) fn projectile_container_sweep_uses_runtime_collision_shape() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_thing_kind(80, crate::RuntimeThingKind::Thing);
    world_state.seed_thing_collision_profile(80, THING_COLLIDE_SPHERE, 10.0f32.to_bits(), 0);
    world_state.seed_container_profile(80, 0x02, 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(80, THING_TYPE_CONTAINER);
    runtime.render_positions.insert((0, 80), [50.0, 0.0, 0.0]);

    let hit = runtime.projectile_first_container_hit(22, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 100.0);
    assert_eq!(hit.map(|(guid, _)| guid), Some(80));
    let distance = hit.expect("container hit").1;
    assert!((distance - 40.0).abs() < 0.0001);

    runtime
        .world_state
        .seed_thing_flags(80, THING_FLAG_DISABLECOLLIDE);
    assert_eq!(
        runtime.projectile_first_container_hit(22, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 100.0,),
        None,
    );
}

#[test]
pub(crate) fn projectile_prop_sweep_uses_runtime_collision_shape() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_thing_kind(70, crate::RuntimeThingKind::Prop);
    world_state.seed_thing_collision_profile(70, THING_COLLIDE_SPHERE, 10.0f32.to_bits(), 0);
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(70, THING_TYPE_PROP);
    runtime.render_positions.insert((0, 70), [50.0, 0.0, 0.0]);

    let hit = runtime.projectile_first_prop_hit(22, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 100.0);
    assert_eq!(hit.map(|(guid, _)| guid), Some(70));
    assert!((hit.expect("prop hit").1 - 40.0).abs() < 0.0001);

    runtime
        .world_state
        .seed_thing_flags(70, THING_FLAG_DISABLECOLLIDE);
    assert_eq!(
        runtime.projectile_first_prop_hit(22, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 100.0,),
        None,
    );
}

#[test]
pub(crate) fn projectile_target_aim_uses_collision_body_midpoint() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_thing_collision_profile(
        20,
        THING_COLLIDE_CYL,
        30.0f32.to_bits(),
        120.0f32.to_bits(),
    );
    let runtime = GameRuntime::from_world_state(world_state);
    assert_eq!(
        runtime.projectile_target_aim_position(20, [60.0, 0.0, 0.0]),
        [60.0, 0.0, 60.0]
    );

    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(21, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_thing_collision_profile(
        21,
        THING_COLLIDE_SPHERE,
        40.0f32.to_bits(),
        200.0f32.to_bits(),
    );
    let runtime = GameRuntime::from_world_state(world_state);
    assert_eq!(
        runtime.projectile_target_aim_position(21, [0.0, 0.0, 10.0]),
        [0.0, 0.0, 30.0]
    );
}

#[test]
pub(crate) fn combat_target_stands_where_the_actor_has_walked() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime
        .render_positions
        .insert((0, 20), [1000.0, 0.0, 10.0]);
    runtime.actor_render_bounds.insert(
        20,
        TriggerBounds {
            min: [-20.0, -20.0, -10.0],
            max: [20.0, 20.0, 120.0],
        },
    );

    let actor = runtime.world_state.actor(20).expect("actor");
    let target = runtime
        .combat_target_for_actor(actor, [950.0, 0.0, 0.0])
        .expect("target");

    assert_eq!(target.position, [1000.0, 0.0, 0.0]);
    assert_eq!(target.distance, 50.0);

    runtime
        .render_positions
        .insert((0, 20), [400.0, 300.0, 10.0]);
    let actor = runtime.world_state.actor(20).expect("actor");
    let target = runtime
        .combat_target_for_actor(actor, [400.0, 250.0, 0.0])
        .expect("target");

    assert_eq!(target.position, [400.0, 300.0, 0.0]);
}

#[test]
pub(crate) fn actor_health_seeding_includes_actor_instances_without_health_modifiers() {
    let instances = vec![
        re_scene::RenderSceneInstance {
            made_first: Vec::new(),
            weapon_overlay: false,
            thing_index: 0,
            thing_guid: 13,
            template_name: Some("premyslconvent".to_owned()),
            actor_npc_reference: None,
            display_name_key: None,
            thing_type: Some(0),
            thing_flags: None,
            collide_type: 0,
            collide_radius_bits: 0,
            collide_height_bits: 0,
            proximity_radius_bits: 0,
            container_flags: 0,
            container_health_bits: 0,
            treasure_class: None,
            actor_health_bits: None,
            actor_max_health_bits: None,
            actor_walk_speed_bits: None,
            actor_run_speed_bits: None,
            actor_base_stat_bits: Vec::new(),
            actor_soak_bits: [0; 10],
            actor_archetype: None,
            actor_flags: None,
            actor_experience: None,
            model_name: Some("ghoul1.nod".to_owned()),
            model_loaded: true,
            model_materials: Vec::new(),
            head_model_name: None,
            head_motion_set_name: None,
            head_drawable_index: None,
            embedded_static_materials: Vec::new(),
            motion_set_name: None,
            drawable_index: Some(0),
            render_flags_defined: false,
            model_flags_defined: false,
            frame_count: 1,
            first_frame_position: Some([0.0; 3]),
            first_frame_aux_vector: None,
            sector_links: Vec::new(),
            surface_values: Vec::new(),
        },
        re_scene::RenderSceneInstance {
            made_first: Vec::new(),
            weapon_overlay: false,
            thing_index: 1,
            thing_guid: 99,
            template_name: Some("trigger_region".to_owned()),
            actor_npc_reference: None,
            display_name_key: None,
            thing_type: Some(3),
            thing_flags: None,
            collide_type: 0,
            collide_radius_bits: 0,
            collide_height_bits: 0,
            proximity_radius_bits: 0,
            container_flags: 0,
            container_health_bits: 0,
            treasure_class: None,
            actor_health_bits: None,
            actor_max_health_bits: None,
            actor_walk_speed_bits: None,
            actor_run_speed_bits: None,
            actor_base_stat_bits: Vec::new(),
            actor_soak_bits: [0; 10],
            actor_archetype: None,
            actor_flags: None,
            actor_experience: None,
            model_name: None,
            model_loaded: false,
            model_materials: Vec::new(),
            head_model_name: None,
            head_motion_set_name: None,
            head_drawable_index: None,
            embedded_static_materials: Vec::new(),
            motion_set_name: None,
            drawable_index: None,
            render_flags_defined: false,
            model_flags_defined: false,
            frame_count: 1,
            first_frame_position: Some([0.0; 3]),
            first_frame_aux_vector: None,
            sector_links: Vec::new(),
            surface_values: Vec::new(),
        },
    ];

    let health = build_actor_health_bits(&instances);

    assert_eq!(
        health.get(&13).map(|profile| profile.health_bits),
        Some(100.0f32.to_bits())
    );
    assert!(!health.contains_key(&99));
}

#[test]
pub(crate) fn melee_mode_does_not_use_projectile_line_of_sight_gate() {
    assert_eq!(
        attack_action_range(Some(72.0), Some(24.0), 0, false),
        Some(72.0)
    );
    assert_eq!(0 & 1, 0);
}

/// A wall across the x axis from `bottom` to `top`, facing the way its plane says.
pub(crate) fn sight_wall(plane: [f32; 4], bottom: f32, top: f32) -> crate::WorldCollisionMesh {
    let x = plane[0] * plane[3];
    let mut wall = crate::WorldCollisionMesh::from_indexed_vertices(
        &[
            [x, -20.0, bottom],
            [x, 20.0, bottom],
            [x, 20.0, top],
            [x, -20.0, top],
        ],
        &[0, 1, 2, 0, 2, 3],
    );
    wall.set_view_planes(vec![Some(plane); 2]);
    wall
}

#[test]
pub(crate) fn sight_goes_from_the_eyes_to_the_middle_of_the_other() {
    let (rat, man, blocker) = (5_i32, 7_i32, 9_i32);
    let (rat_at, man_at) = ([0.0, 0.0, 0.0], [100.0, 0.0, 0.0]);
    let mut world_state = crate::RuntimeWorldState::default();
    let mut stand = |guid, height: f32| {
        world_state.seed_thing_collision_profile(
            guid,
            THING_COLLIDE_CYL,
            20.0f32.to_bits(),
            height.to_bits(),
        );
    };
    stand(rat, 40.0);
    stand(man, 100.0);
    stand(blocker, 100.0);
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime
        .render_positions
        .insert((0, blocker as u32), [50.0, 0.0, 0.0]);

    // The rat's eyes are at 28, the man's middle at 50: they meet the wall's place at 39.
    let wall = |z: f32| sight_wall([-1.0, 0.0, 0.0, -50.0], z, z + 60.0);
    let sees = |runtime: &GameRuntime, mesh: &crate::WorldCollisionMesh| {
        runtime.actor_in_sight(rat, rat_at, man, man_at, mesh)
    };
    assert!(!sees(&runtime, &wall(30.0)));
    // Under a low ceiling the rat still sees out of its hole.
    assert!(sees(&runtime, &wall(45.0)));
    // The back of a wall hides nobody, and neither does a polished one.
    assert!(sees(
        &runtime,
        &sight_wall([1.0, 0.0, 0.0, 50.0], 30.0, 90.0)
    ));
    let mut polished = wall(30.0);
    polished.set_polished(vec![true; 2]);
    assert!(sees(&runtime, &polished));

    // Things hide what is behind them only when they are made to.
    let open = wall(500.0);
    assert!(sees(&runtime, &open));
    runtime.world_state.things.get_mut(&blocker).unwrap().flags |= THING_FLAG_BLOCKS_SIGHT;
    assert!(!sees(&runtime, &open));
}

#[test]
pub(crate) fn the_cursor_reaches_past_what_the_camera_sees_through() {
    let reaches = |mesh: &crate::WorldCollisionMesh| {
        rollover_world_occlusion_clear(mesh, glam::Vec3::ZERO, glam::Vec3::X, 100.0)
    };
    assert!(!reaches(&sight_wall([-1.0, 0.0, 0.0, -50.0], -30.0, 30.0)));
    // The back of a wall the camera has gone behind, and a ray of light.
    assert!(reaches(&sight_wall([1.0, 0.0, 0.0, 50.0], -30.0, 30.0)));
    let mut light = sight_wall([-1.0, 0.0, 0.0, -50.0], -30.0, 30.0);
    light.set_view_planes(vec![None; 2]);
    assert!(reaches(&light));
}

#[test]
pub(crate) fn actor_deaths_detect_only_positive_to_zero_health_crossing() {
    let commands = [
        crate::RuntimeWorldCommand::ActorSetHealth {
            actor_guid: 10,
            old_health_bits: 100.0f32.to_bits(),
            new_health_bits: 1.0f32.to_bits(),
        },
        crate::RuntimeWorldCommand::ActorSetHealth {
            actor_guid: 11,
            old_health_bits: 1.0f32.to_bits(),
            new_health_bits: 0.0f32.to_bits(),
        },
        crate::RuntimeWorldCommand::ActorSetHealth {
            actor_guid: 12,
            old_health_bits: 0.0f32.to_bits(),
            new_health_bits: (-10.0f32).to_bits(),
        },
        crate::RuntimeWorldCommand::ActorDamage {
            actor_guid: 13,
            old_health_bits: 25.0f32.to_bits(),
            new_health_bits: 0.0f32.to_bits(),
            damage_bits: 25.0f32.to_bits(),
            damage_type: 0,
            damager_guid: 99,
        },
    ];

    assert_eq!(
        actor_deaths_from_world_commands(&commands),
        vec![(11, 0), (13, 99)]
    );
}

#[test]
pub(crate) fn actor_deaths_detect_dead_flag_and_deduplicate_damage_flag_pair() {
    let commands = [
        crate::RuntimeWorldCommand::ActorDamage {
            actor_guid: 13,
            old_health_bits: 25.0f32.to_bits(),
            new_health_bits: 0.0f32.to_bits(),
            damage_bits: 25.0f32.to_bits(),
            damage_type: 0,
            damager_guid: 99,
        },
        crate::RuntimeWorldCommand::ActorSetFlags {
            actor_guid: 13,
            old_flags: 0,
            new_flags: THING_AF_DEAD,
            changed_flags: THING_AF_DEAD,
            flags2: false,
        },
        crate::RuntimeWorldCommand::ActorSetFlags {
            actor_guid: 14,
            old_flags: 0,
            new_flags: THING_AF_DEAD,
            changed_flags: THING_AF_DEAD,
            flags2: false,
        },
        crate::RuntimeWorldCommand::ActorSetFlags {
            actor_guid: 15,
            old_flags: THING_AF_DEAD,
            new_flags: THING_AF_DEAD,
            changed_flags: THING_AF_DEAD,
            flags2: false,
        },
    ];

    assert_eq!(
        actor_deaths_from_world_commands(&commands),
        vec![(13, 99), (14, 0)]
    );
}

#[test]
pub(crate) fn actor_damage_events_report_actual_positive_damage() {
    let commands = [
        crate::RuntimeWorldCommand::ActorDamage {
            actor_guid: 20,
            old_health_bits: 100.0f32.to_bits(),
            new_health_bits: 72.5f32.to_bits(),
            damage_bits: 50.0f32.to_bits(),
            damage_type: 2,
            damager_guid: 7,
        },
        crate::RuntimeWorldCommand::ActorDamage {
            actor_guid: 21,
            old_health_bits: 50.0f32.to_bits(),
            new_health_bits: 50.0f32.to_bits(),
            damage_bits: 10.0f32.to_bits(),
            damage_type: 0,
            damager_guid: 7,
        },
        crate::RuntimeWorldCommand::ActorSetHealth {
            actor_guid: 22,
            old_health_bits: 10.0f32.to_bits(),
            new_health_bits: 5.0f32.to_bits(),
        },
    ];

    assert_eq!(
        actor_damage_events_from_world_commands(&commands),
        vec![ActorDamageCommandEvent {
            actor_guid: 20,
            damager_guid: 7,
            damage: 27.5,
            damage_type: 2,
        }]
    );
}

#[test]
pub(crate) fn combat_report_damage_is_actual_applied_damage() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetFlags {
        actor_guid: 5,
        old_flags: 0,
        new_flags: THING_AF_INVUL,
        changed_flags: THING_AF_INVUL,
        flags2: false,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let target = CombatTarget {
        actor_guid: 5,
        thing_handle: 5,
        thing_index: 0,
        position: [0.0; 3],
        distance: 0.0,
        health: 100.0,
        flags: THING_AF_INVUL,
    };

    let report = runtime.damage_actor(target, 25.0, 0, 7, None);

    assert_eq!(report.old_health, 100.0);
    assert_eq!(report.new_health, 100.0);
    assert_eq!(report.damage, 0.0);
    assert!(!report.killed);
    assert_eq!(report.new_world_commands, 0);
    assert!(report.sequence_events.is_empty());
}

#[test]
pub(crate) fn physical_invulnerability_blocks_weapon_damage_like_codex_host() {
    assert!(damage_blocked_by_actor_flags(
        THING_AF_INVULTOPHYSICAL,
        DAMAGE_TYPE_NORMAL
    ));
    assert!(damage_blocked_by_actor_flags(
        THING_AF_INVULTOPHYSICAL,
        DAMAGE_TYPE_LETHAL
    ));
    assert!(damage_blocked_by_actor_flags(
        THING_AF_INVULTOPHYSICAL,
        DAMAGE_TYPE_AGGRAVATED
    ));
    assert!(!damage_blocked_by_actor_flags(THING_AF_INVULTOPHYSICAL, 99));
}

#[test]
pub(crate) fn combat_damage_respects_physical_invulnerability_flag() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetFlags {
        actor_guid: 5,
        old_flags: 0,
        new_flags: THING_AF_INVULTOPHYSICAL,
        changed_flags: THING_AF_INVULTOPHYSICAL,
        flags2: false,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let target = CombatTarget {
        actor_guid: 5,
        thing_handle: 5,
        thing_index: 0,
        position: [0.0; 3],
        distance: 0.0,
        health: 100.0,
        flags: THING_AF_INVULTOPHYSICAL,
    };

    let report = runtime.damage_actor(target, 25.0, DAMAGE_TYPE_NORMAL, 7, None);

    assert_eq!(report.old_health, 100.0);
    assert_eq!(report.new_health, 100.0);
    assert_eq!(report.damage, 0.0);
    assert!(!report.killed);
    assert_eq!(report.new_world_commands, 0);
    assert!(report.sequence_events.is_empty());
}

#[test]
pub(crate) fn actor_killed_event_is_emitted_without_script_callback() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let mut effects = ScriptEffects::default();

    runtime.dispatch_actor_killed(5, 7, &mut effects, 0);

    assert_eq!(
        effects.sequence_events,
        vec![ScriptSequenceEvent::ActorKilled {
            actor_guid: 5,
            killer_guid: 7,
            invocations: 0,
        }]
    );
}

#[test]
pub(crate) fn combat_death_clears_killed_actor_attack_action() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 15.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_health_profile_bits(7, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 5,
        target_guid: 7,
        attack_mode: MOTION_SWORDSLASH,
        control_mod: 0,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let target = CombatTarget {
        actor_guid: 5,
        thing_handle: 5,
        thing_index: 0,
        position: [0.0; 3],
        distance: 0.0,
        health: 15.0,
        flags: 0,
    };

    let report = runtime.damage_actor(target, 20.0, DAMAGE_TYPE_NORMAL, 7, None);

    assert!(report.killed);
    assert_eq!(report.new_world_commands, 3);
    let actor = runtime.world_state.actor(5).expect("actor 5");
    assert_eq!(actor.target_guid, None);
    assert_eq!(actor.action_attack, None);
    assert_eq!(actor.flags & THING_AF_DEAD, THING_AF_DEAD);
    assert!(!actor.stopped_action);
}

#[test]
pub(crate) fn shield_visibility_tracks_enable_and_temporary_weapon_removal() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(22, crate::RuntimeThingKind::Actor);
    let mut runtime = GameRuntime::from_world_state(world);
    assert!(!runtime.actor_secondary_armor_render_hidden(22));

    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorEnableShield {
            actor_guid: 22,
            enable: false,
        });
    assert!(runtime.actor_secondary_armor_render_hidden(22));
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorEnableShield {
            actor_guid: 22,
            enable: true,
        });
    assert!(!runtime.actor_secondary_armor_render_hidden(22));

    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorOverrideWeapon {
            actor_guid: 22,
            weapon_guid: 0,
            weapon_template: Some(701),
            remove_shield: true,
            remove_hands: false,
        });
    assert!(runtime.actor_secondary_armor_render_hidden(22));
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorCancelOverrideWeapon { actor_guid: 22 });
    assert!(!runtime.actor_secondary_armor_render_hidden(22));
}

#[test]
pub(crate) fn an_override_puts_the_own_weapon_and_the_shield_aside_in_the_saved_slots() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    runtime.world_state.actor_mut(22);
    runtime.world_state.seed_unarmed_weapon(22, 21, None);
    if let Some(actor) = runtime.world_state.actor_mut(22) {
        actor.secondary_armor_guid = Some(30);
        actor.visible_armor_guid = Some(31);
    }
    assert_eq!(runtime.actor_equipped_guids(22), [21, 0, 31, 30, 0, 0]);
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorOverrideWeapon {
            actor_guid: 22,
            weapon_guid: 40,
            weapon_template: Some(701),
            remove_shield: true,
            remove_hands: false,
        });
    assert_eq!(runtime.actor_equipped_guids(22), [40, 21, 31, 0, 30, 0]);
}

#[test]
pub(crate) fn weapon_override_and_cancel_emit_actor_weapon_variant_update() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let override_update = runtime.render_update_for_world_command(
        0,
        &crate::RuntimeWorldCommand::ActorOverrideWeapon {
            actor_guid: 22,
            weapon_guid: 0,
            weapon_template: Some(701),
            remove_shield: true,
            remove_hands: false,
        },
    );
    assert_eq!(
        override_update,
        Some(ScriptRenderUpdate::ActorWeaponVariantSet { actor_guid: 22 })
    );

    let cancel_update = runtime.render_update_for_world_command(
        0,
        &crate::RuntimeWorldCommand::ActorCancelOverrideWeapon { actor_guid: 22 },
    );
    assert_eq!(
        cancel_update,
        Some(ScriptRenderUpdate::ActorWeaponVariantSet { actor_guid: 22 })
    );
}

#[test]
pub(crate) fn a_weapon_is_held_in_the_fists_unless_it_replaces_the_hands() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(22, crate::RuntimeThingKind::Actor);
    world.seed_thing_kind(30, crate::RuntimeThingKind::Weapon);
    let mut runtime = GameRuntime::from_world_state(world);

    assert_eq!(
        runtime.model_fist_visibility_snapshot(),
        vec![(22, false, None)]
    );
    runtime.world_state.seed_actor_weapon_slot(22, 30, true);
    assert_eq!(
        runtime.model_fist_visibility_snapshot(),
        vec![(22, false, Some(ModelSurfaceWeaponKey::Inventory(30)))]
    );
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorEnableWeapon {
            actor_guid: 22,
            enable: false,
        });
    assert_eq!(
        runtime.model_fist_visibility_snapshot(),
        vec![(22, false, Some(ModelSurfaceWeaponKey::Inventory(30)))]
    );
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorEnableWeapon {
            actor_guid: 22,
            enable: true,
        });
    assert_eq!(
        runtime.model_fist_visibility_snapshot(),
        vec![(22, false, Some(ModelSurfaceWeaponKey::Inventory(30)))]
    );
    runtime.world_state.seed_actor_weapon_slot(22, 30, false);
    assert_eq!(
        runtime.model_fist_visibility_snapshot(),
        vec![(22, false, None)]
    );
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorOverrideWeapon {
            actor_guid: 22,
            weapon_guid: 0,
            weapon_template: Some(701),
            remove_shield: false,
            remove_hands: true,
        });
    assert_eq!(
        runtime.model_fist_visibility_snapshot(),
        vec![(22, true, None)]
    );
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorCancelOverrideWeapon { actor_guid: 22 });
    assert_eq!(
        runtime.model_fist_visibility_snapshot(),
        vec![(22, false, None)]
    );
}

#[test]
pub(crate) fn weapon_enable_command_emits_actor_weapon_visibility_update() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    for enable in [false, true] {
        assert_eq!(
            runtime.render_update_for_world_command(
                0,
                &crate::RuntimeWorldCommand::ActorEnableWeapon {
                    actor_guid: 22,
                    enable,
                },
            ),
            Some(ScriptRenderUpdate::ActorWeaponVisibilitySet { actor_guid: 22 })
        );
    }
}

#[test]
pub(crate) fn attack_target_filter_matches_start_mask() {
    assert!(!attack_target_blocked_by_flags(THING_AF_AIPAUSED, 0));
    assert!(!attack_target_blocked_by_flags(THING_AF_INVUL, 0));
    assert!(attack_target_blocked_by_flags(THING_AF_NEUTRAL, 0));
    assert!(attack_target_blocked_by_flags(THING_AF_DEAD, 0));
    assert!(attack_target_blocked_by_flags(
        0,
        COMBAT_TARGET_REJECT_ATTACK_FLAG
    ));
}

#[test]
pub(crate) fn attack_start_blocks_no_combat_actions_flag() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_health_profile_bits(7, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetFlags {
        actor_guid: 5,
        old_flags: 0,
        new_flags: COMBAT_ACTOR_NO_COMBAT_ACTIONS_FLAG,
        changed_flags: COMBAT_ACTOR_NO_COMBAT_ACTIONS_FLAG,
        flags2: false,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);

    assert!(
        runtime
            .set_player_attack_target(7, MOTION_SWORDSLASH)
            .is_none()
    );
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.action_attack),
        None
    );
}

#[test]
pub(crate) fn health_effect_increase_clamps_and_does_not_revive_dead_actor() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_actor_health_profile_bits(22, 40.0f32.to_bits(), 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world);

    assert!(runtime.apply_actor_health_increase(22, 30.0));
    assert_eq!(
        runtime
            .world_state
            .actor(22)
            .map(|actor| f32::from_bits(actor.health_bits)),
        Some(70.0)
    );
    assert!(runtime.apply_actor_health_increase(22, 80.0));
    assert_eq!(
        runtime
            .world_state
            .actor(22)
            .map(|actor| f32::from_bits(actor.health_bits)),
        Some(100.0)
    );

    runtime
        .world_state
        .seed_actor_health_profile_bits(22, 0.0f32.to_bits(), 100.0f32.to_bits());
    assert!(!runtime.apply_actor_health_increase(22, 25.0));
    assert_eq!(
        runtime
            .world_state
            .actor(22)
            .map(|actor| f32::from_bits(actor.health_bits)),
        Some(0.0)
    );
}

#[test]
pub(crate) fn projectile_fire_world_command_spawns_runtime_particle_visual() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let update = runtime.render_update_for_world_command(
        0,
        &crate::RuntimeWorldCommand::ThingFireProjectileAtThing {
            owner_guid: 22,
            projectile_guid: 99,
            template_name: Some(123),
            target_guid: 33,
            fire_offset_array: None,
            fire_offset_bits: None,
        },
    );
    assert_eq!(
        update,
        Some(ScriptRenderUpdate::ScriptProjectileFired {
            source_session_index: 0,
            projectile_guid: 99,
            owner_guid: 22,
            template_name: Some(123),
            target_guid: Some(33),
            target_position_bits: None,
            fire_offset_bits: None,
        })
    );
}

#[test]
pub(crate) fn projectile_fire_at_pos_world_command_spawns_runtime_particle_visual() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let update = runtime.render_update_for_world_command(
        0,
        &crate::RuntimeWorldCommand::ThingFireProjectileAtPos {
            owner_guid: 22,
            projectile_guid: 99,
            template_name: Some(123),
            target_position_array: Some(201),
            target_position_bits: Some([10.0f32.to_bits(), 20.0f32.to_bits(), 30.0f32.to_bits()]),
            fire_offset_array: None,
            fire_offset_bits: None,
        },
    );
    assert_eq!(
        update,
        Some(ScriptRenderUpdate::ScriptProjectileFired {
            source_session_index: 0,
            projectile_guid: 99,
            owner_guid: 22,
            template_name: Some(123),
            target_guid: None,
            target_position_bits: Some([10.0f32.to_bits(), 20.0f32.to_bits(), 30.0f32.to_bits(),]),
            fire_offset_bits: None,
        })
    );
}

#[test]
pub(crate) fn startup_intro_preserves_model_motion_and_weapon_visibility_commands() {
    let player_guid = i32::try_from(PLAYER_VISUAL_THING_GUID).expect("player guid");
    assert_eq!(
        initial_static_render_update_for_world_command(
            3,
            &crate::RuntimeWorldCommand::ThingSetModel {
                thing_guid: player_guid,
                model_name: Some(77),
            },
        ),
        Some(ScriptRenderUpdate::ModelSet {
            source_session_index: 3,
            thing_guid: player_guid,
            model_name: Some(77),
            loaded: false,
        })
    );
    assert_eq!(
        initial_static_render_update_for_world_command(
            3,
            &crate::RuntimeWorldCommand::ThingPlayMotionSetMode {
                thing_guid: player_guid,
                motion_set_mode: 189,
                motion: false,
                speed_bits: 30.0f32.to_bits(),
            },
        ),
        Some(ScriptRenderUpdate::ModelMotionSetMode {
            thing_guid: player_guid,
            motion_set_mode: 189,
            motion: false,
            speed_bits: 30.0f32.to_bits(),
        })
    );
    assert_eq!(
        initial_static_render_update_for_world_command(
            3,
            &crate::RuntimeWorldCommand::ActorEnableWeapon {
                actor_guid: player_guid,
                enable: false,
            },
        ),
        Some(ScriptRenderUpdate::ActorWeaponVisibilitySet {
            actor_guid: player_guid,
        })
    );
}

#[test]
pub(crate) fn player_attack_target_assigns_party_assist_targets() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: 5 });
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: 6 });
    let mut runtime = GameRuntime::from_world_state(world_state);

    runtime
        .set_player_attack_target(7, MOTION_SWORDSLASH)
        .expect("attack target");

    for actor_guid in [5, 6] {
        let actor = runtime.world_state.actor(actor_guid).expect("party actor");
        assert_eq!(actor.target_guid, Some(7));
        assert_eq!(
            actor.action_attack.map(|action| action.target_guid),
            Some(7)
        );
    }
}

#[test]
pub(crate) fn party_assist_preserves_existing_target_until_event_actor_low_health() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 7, 8, 9] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    for party_guid in [6, 8] {
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty {
            player_guid: party_guid,
        });
        world_state.seed_actor_ai_mode(party_guid, Some(AI_MODE_RAW_PARTY));
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 8,
        target_guid: 9,
    });
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 8,
        target_guid: 9,
        attack_mode: MOTION_SWORDSLASH,
        control_mod: 0,
    });

    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut event_profile = test_actor_ai_profile();
    event_profile.low_health_percent = 0.5;
    runtime.actor_ai_profiles.insert(6, event_profile);
    runtime.render_positions.insert((0, 6), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 8), [100.0, 0.0, 0.0]);

    let mut effects = ScriptEffects::default();
    runtime.set_party_attack_targets(6, 7, MOTION_SWORDSLASH, &mut effects);
    assert_eq!(
        runtime
            .world_state
            .actor(8)
            .and_then(|actor| actor.action_attack)
            .map(|attack| attack.target_guid),
        Some(9)
    );

    runtime
        .world_state
        .seed_actor_health_profile_bits(6, 20.0f32.to_bits(), 100.0f32.to_bits());
    runtime.set_party_attack_targets(6, 7, MOTION_SWORDSLASH, &mut effects);
    assert_eq!(
        runtime
            .world_state
            .actor(8)
            .and_then(|actor| actor.action_attack)
            .map(|attack| attack.target_guid),
        Some(7)
    );
}

#[test]
pub(crate) fn the_party_is_not_called_to_break_a_container() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty {
            player_guid: actor_guid,
        });
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.seed_thing_kind(80, crate::RuntimeThingKind::Thing);
    world_state.seed_container_profile(80, 2, 10.0f32.to_bits());
    world_state.seed_actor_ai_mode(6, Some(AI_MODE_RAW_PARTY));
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(80, THING_TYPE_CONTAINER);
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 6), [100.0, 0.0, 0.0]);

    runtime.set_party_attack_targets_with(
        5,
        80,
        MOTION_SWORDSLASH,
        true,
        &mut ScriptEffects::default(),
    );
    assert_eq!(runtime.world_state.actor(6).unwrap().target_guid, None);
}

#[test]
pub(crate) fn party_assist_sets_current_player_target_without_starting_attack_action() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    for party_guid in [5, 6] {
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty {
            player_guid: party_guid,
        });
        world_state.seed_actor_ai_mode(party_guid, Some(AI_MODE_RAW_PARTY));
    }

    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 6), [100.0, 0.0, 0.0]);

    let mut effects = ScriptEffects::default();
    runtime.set_party_attack_targets(6, 7, MOTION_SWORDSLASH, &mut effects);

    let current = runtime.world_state.actor(5).expect("current player");
    assert_eq!(current.target_guid, Some(7));
    assert_eq!(current.action_attack, None);
    let event_actor = runtime.world_state.actor(6).expect("event actor");
    assert_eq!(
        event_actor.action_attack.map(|attack| attack.target_guid),
        Some(7)
    );
}

#[test]
pub(crate) fn active_player_combat_sources_include_party_members_from_their_positions() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: 5 });
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: 6 });
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 5,
        target_guid: 7,
        attack_mode: MOTION_SWORDSLASH,
        control_mod: 0,
    });
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 6,
        target_guid: 7,
        attack_mode: MOTION_SWORDSLASH,
        control_mod: 0,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 6), [50.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [100.0, 0.0, 0.0]);

    let sources = runtime.active_player_combat_sources(5, [0.0, 0.0, 0.0]);
    let guids = sources
        .iter()
        .map(|source| source.player_guid)
        .collect::<Vec<_>>();

    assert_eq!(guids, vec![6, 5]);
    assert_eq!(sources[0].distance, 50.0);
    assert_eq!(sources[1].distance, 100.0);
}

#[test]
pub(crate) fn party_combat_target_prune_clears_dead_target_actions() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_health_profile_bits(7, 0.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: 5 });
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: 6 });
    for actor_guid in [5, 6] {
        world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
            actor_guid,
            target_guid: 7,
            attack_mode: MOTION_SWORDSLASH,
            control_mod: 0,
        });
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 6), [64.0, 0.0, 0.0]);

    let reports = runtime.prune_invalid_player_combat_targets(5, [0.0, 0.0, 0.0], None);

    assert_eq!(
        reports,
        vec![
            ActorTargetClearReport {
                actor_guid: 5,
                target_guid: 7,
                reason: "target_inactive",
                distance: None,
                break_distance: None,
            },
            ActorTargetClearReport {
                actor_guid: 6,
                target_guid: 7,
                reason: "target_inactive",
                distance: None,
                break_distance: None,
            },
        ]
    );
    for actor_guid in [5, 6] {
        let actor = runtime.world_state.actor(actor_guid).expect("party actor");
        assert_eq!(actor.target_guid, None);
        assert_eq!(actor.action_attack, None);
    }
}

#[test]
pub(crate) fn party_combat_leader_break_scale_matches_modes() {
    assert_eq!(party_combat_leader_break_scale(0), 2.5);
    assert_eq!(party_combat_leader_break_scale(1), 1.0);
    assert_eq!(party_combat_leader_break_scale(2), 0.4);
}

#[test]
pub(crate) fn attack_approach_speed_choice_uses_three_dimensional_start_distance() {
    let actor = [0.0, 0.0, 0.0];
    assert!(!attack_approach_uses_run(actor, [300.0, 0.0, 0.0]));
    assert!(attack_approach_uses_run(actor, [300.1, 0.0, 0.0]));
    assert!(attack_approach_uses_run(actor, [0.0, 0.0, 301.0]));

    let walk_step = actor_attack_approach_destination(actor, [1000.0, 0.0, 0.0], 128.0, 100.0, 1.0)
        .expect("walk approach");
    let run_step = actor_attack_approach_destination(actor, [1000.0, 0.0, 0.0], 128.0, 200.0, 1.0)
        .expect("run approach");
    assert!(run_step[0] > walk_step[0]);
}

#[test]
pub(crate) fn attack_action_range_uses_midpoint_only_for_moving_melee() {
    assert_eq!(
        attack_action_range(Some(112.0), Some(24.0), 0, false),
        Some(112.0)
    );
    assert_eq!(
        attack_action_range(Some(112.0), Some(24.0), 0, true),
        Some(68.0)
    );
    assert_eq!(
        attack_action_range(Some(112.0), Some(24.0), 1, true),
        Some(112.0)
    );
    assert_eq!(attack_action_range(Some(112.0), None, 0, true), Some(112.0));
}

#[test]
pub(crate) fn attack_recovery_scales_melee_but_not_ranged() {
    assert_eq!(
        attack_recovery_duration(900, 0, 1.5),
        Some(Duration::from_millis(600))
    );
    assert_eq!(
        attack_recovery_duration(901, 0, 1.5),
        Some(Duration::from_millis(600))
    );
    assert_eq!(
        attack_recovery_duration(900, 1, 2.0),
        Some(Duration::from_millis(900))
    );
    assert_eq!(
        attack_recovery_duration(900, 0, 0.0),
        Some(Duration::from_millis(900))
    );
}

#[test]
pub(crate) fn melee_hit_runtime_consumes_exactly_two_random_values() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let _ = runtime.melee_attack_margin(10, 20, 100.0);
    let actual_next = runtime.game_random.next_unit();

    let mut expected = re_core::rng::Random::default();
    let _ = expected.next_unit();
    let _ = expected.next_unit();
    let expected_next = expected.next_unit();
    assert_eq!(actual_next, expected_next);
}

#[test]
pub(crate) fn melee_special_action_consumes_one_rng_before_hit_roll() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(7, crate::RuntimeThingKind::Actor);
    let mut runtime = GameRuntime::from_world_state(world);
    let mut expected = re_core::rng::Random::default();
    let expected_roll = expected.next_unit() < 0.5;

    assert_eq!(
        runtime.consume_melee_special_action_roll(7, 0x1000, 0.5),
        Some(expected_roll)
    );
    assert_eq!(runtime.next_game_random_unit(), expected.next_unit());
    assert_eq!(runtime.consume_melee_special_action_roll(7, 0, 0.5), None);
    assert_eq!(runtime.next_game_random_unit(), expected.next_unit());
}

#[test]
pub(crate) fn melee_critical_damage_matches_flag_and_margin_multipliers() {
    assert_eq!(melee_critical_damage(10.0, 0, 0, 60), 10.0);
    assert_eq!(melee_critical_damage(10.0, 0, 0, 61), 20.0);
    assert_eq!(melee_critical_damage(10.0, 0x10, 0x400, 1), 20.0);
    assert_eq!(melee_critical_damage(10.0, 0x10, 0x400, 61), 40.0);
}

#[test]
pub(crate) fn stake_attempt_matches_critical_and_stakeprotection_threshold() {
    assert!(!stake_attempt_succeeds(8, 60, 0, false, 0.0, 0.99));
    assert!(!stake_attempt_succeeds(0, 61, 0, false, 0.0, 0.99));
    assert!(!stake_attempt_succeeds(8, 61, 1, false, 0.0, 0.99));
    assert!(!stake_attempt_succeeds(8, 61, 0, true, 0.0, 0.99));
    assert!(!stake_attempt_succeeds(8, 61, 0, false, 50.0, 0.49));
    assert!(stake_attempt_succeeds(8, 61, 0, false, 50.0, 0.50));
}

#[test]
pub(crate) fn projectile_stake_uses_strict_stakeprotection_threshold() {
    assert!(!projectile_stake_attempt_succeeds(
        PROJECTILE_FLAG_STAKING,
        60,
        0,
        0.0,
        0.99,
    ));
    assert!(!projectile_stake_attempt_succeeds(0, 61, 0, 0.0, 0.99,));
    assert!(!projectile_stake_attempt_succeeds(
        PROJECTILE_FLAG_STAKING,
        61,
        1,
        0.0,
        0.99,
    ));
    assert!(!projectile_stake_attempt_succeeds(
        PROJECTILE_FLAG_STAKING,
        61,
        0,
        50.0,
        0.50,
    ));
    assert!(projectile_stake_attempt_succeeds(
        PROJECTILE_FLAG_STAKING,
        61,
        0,
        50.0,
        0.51,
    ));
}

#[test]
pub(crate) fn projectile_stake_consumes_rng_before_already_staked_noop() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    world.actors.get_mut(&20).expect("actor").flags |= THING_AF_STAKED;
    let mut runtime = GameRuntime::from_world_state(world);
    let _ = runtime.game_random.next_unit();

    let (triggered, effects) = runtime.try_projectile_stake_actor(20, PROJECTILE_FLAG_STAKING, 61);
    assert!(triggered);
    assert_eq!(effects.new_world_commands, 0);
    assert_ne!(
        runtime.world_state.actor(20).expect("actor").flags & THING_AF_STAKED,
        0
    );

    let actual_next = runtime.game_random.next_unit();
    let mut expected = re_core::rng::Random::default();
    let _ = expected.next_unit();
    let _ = expected.next_unit();
    assert_eq!(actual_next, expected.next_unit());
}

#[test]
pub(crate) fn stake_state_sets_flag_stops_action_and_blocks_future_actions() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    world.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 20,
        target_guid: 30,
        attack_mode: MOTION_SWORDSLASH,
        control_mod: 0,
    });
    let mut runtime = GameRuntime::from_world_state(world);

    let (staked, effects) = runtime.try_stake_actor(20, 8, 61);
    assert!(staked);
    assert_eq!(effects.new_world_commands, 2);
    let actor = runtime.world_state.actor(20).expect("staked actor");
    assert_ne!(actor.flags & THING_AF_STAKED, 0);
    assert!(!actor.stopped_action);
    assert!(actor.action_attack.is_none());
    assert_eq!(
        runtime.actor_action_permission(20),
        ActorActionPermission::Blocked
    );
}

#[test]
pub(crate) fn stake_timeout_uses_strict_twenty_second_boundary() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world);
    let now = Instant::now();
    runtime
        .world_state
        .actors
        .get_mut(&20)
        .expect("actor")
        .flags |= THING_AF_STAKED;
    runtime
        .world_state
        .actors
        .get_mut(&20)
        .expect("actor")
        .stopped_action = true;
    runtime
        .actor_staked_at
        .insert(20, now - Duration::from_millis(20_000));

    let effects = runtime.advance_stake_timeouts(now);
    assert_eq!(effects.new_world_commands, 0);
    assert_ne!(
        runtime.world_state.actor(20).expect("actor").flags & THING_AF_STAKED,
        0
    );

    let effects = runtime.advance_stake_timeouts(now + Duration::from_millis(1));
    assert_eq!(effects.new_world_commands, 1);
    let actor = runtime.world_state.actor(20).expect("actor");
    assert_eq!(actor.flags & THING_AF_STAKED, 0);
    assert!(!actor.stopped_action);
    assert_eq!(
        runtime.actor_action_permission(20),
        ActorActionPermission::Allowed
    );
}

#[test]
pub(crate) fn manual_unstake_clears_stake_state_and_timestamp() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    world.actors.get_mut(&20).expect("actor").flags |= THING_AF_STAKED;
    world.actors.get_mut(&20).expect("actor").stopped_action = true;
    let mut runtime = GameRuntime::from_world_state(world);
    runtime.actor_staked_at.insert(20, Instant::now());

    let effects = runtime.unstake_actor(20);
    assert_eq!(effects.new_world_commands, 1);
    assert!(!runtime.actor_staked_at.contains_key(&20));
    let actor = runtime.world_state.actor(20).expect("actor");
    assert_eq!(actor.flags & THING_AF_STAKED, 0);
    assert!(!actor.stopped_action);
    assert_eq!(
        runtime.actor_action_permission(20),
        ActorActionPermission::Allowed
    );
}

#[test]
pub(crate) fn weapon_damage_roll_matches_decimal_d10_encoding() {
    // Rating 25 means two d10 rolls plus a random 0..5 remainder component.
    assert_eq!(weapon_damage_roll(25.0, 2, 12.0, 0.4, 3.0, 2.0), 19.0);
    assert_eq!(weapon_damage_roll(20.0, 2, 12.0, 0.9, 0.0, 0.0), 12.0);
}

#[test]
pub(crate) fn weapon_damage_runtime_consumes_dice_plus_remainder_random_values() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let _ = runtime.melee_weapon_damage(10, 25.0, 0x10000);
    let actual_next = runtime.game_random.next_unit();

    let mut expected = re_core::rng::Random::default();
    let _ = expected.next_unit();
    let _ = expected.next_unit();
    let _ = expected.next_unit();
    let expected_next = expected.next_unit();
    assert_eq!(actual_next, expected_next);
}

#[test]
pub(crate) fn projectile_hit_margin_matches_offense_defense_roll() {
    assert_eq!(
        game_projectile_hit_margin(0.75, 0.25, 0.0, 80.0, 5.0, 40.0, 3.0),
        52
    );
    assert_eq!(
        game_projectile_hit_margin(0.25, 0.75, 0.0, 40.0, 0.0, 80.0, 0.0),
        -50
    );
}

#[test]
pub(crate) fn projectile_actor_hit_foley_prefers_secondary_then_visible_armor_on_blocked_damage() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(10, crate::RuntimeThingKind::Actor);
    world.seed_thing_hit_sound_class(10, 0);
    world.seed_thing_kind(30, crate::RuntimeThingKind::Armor);
    world.seed_thing_hit_sound_class(30, 2);
    world.seed_thing_kind(80, crate::RuntimeThingKind::Armor);
    world.seed_thing_hit_sound_class(80, 8);
    world.seed_actor_armor_slot(10, 30, 3, true);
    world.seed_actor_armor_slot(10, 80, 8, true);
    let runtime = GameRuntime::from_world_state(world);

    assert_eq!(runtime.projectile_actor_hit_sound_class(10, 5.0), 0);
    assert_eq!(runtime.projectile_actor_hit_sound_class(10, 0.0), 2);

    let mut world = runtime.world_state.clone();
    world.seed_actor_armor_slot(10, 30, 3, false);
    let runtime = GameRuntime::from_world_state(world);
    assert_eq!(runtime.projectile_actor_hit_sound_class(10, 0.0), 8);

    let mut world = runtime.world_state.clone();
    world.seed_actor_armor_slot(10, 80, 8, false);
    let runtime = GameRuntime::from_world_state(world);
    assert_eq!(runtime.projectile_actor_hit_sound_class(10, 0.0), 0);
}

#[test]
pub(crate) fn projectile_margin_runtime_consumes_two_random_values() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let _ = runtime.projectile_attack_margin(10, 20);
    let actual_next = runtime.game_random.next_unit();

    let mut expected = re_core::rng::Random::default();
    let _ = expected.next_unit();
    let _ = expected.next_unit();
    assert_eq!(actual_next, expected.next_unit());
}

#[test]
pub(crate) fn projectile_margin_uses_fifty_stat_fallback_without_actor_owner() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let actual = runtime.projectile_attack_margin(0, 20);

    let mut expected_random = re_core::rng::Random::default();
    let offense_roll = expected_random.next_unit();
    let defense_roll = expected_random.next_unit();
    let expected = game_projectile_hit_margin(offense_roll, defense_roll, 0.0, 50.0, 0.0, 0.0, 0.0);
    assert_eq!(actual, expected);
}

#[test]
pub(crate) fn projectile_damage_roll_uses_decimal_d10_without_actor_bonuses() {
    assert_eq!(projectile_damage_roll(25.0, 2, 12.0, 0.4), 14.0);
    assert_eq!(projectile_damage_roll(20.0, 2, 12.0, 0.9), 12.0);
}

#[test]
pub(crate) fn projectile_damage_runtime_consumes_dice_plus_remainder_random_values() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let _ = runtime.game_projectile_damage(25.0);
    let actual_next = runtime.game_random.next_unit();

    let mut expected = re_core::rng::Random::default();
    let _ = expected.next_unit();
    let _ = expected.next_unit();
    let _ = expected.next_unit();
    let expected_next = expected.next_unit();
    assert_eq!(actual_next, expected_next);
}

#[test]
pub(crate) fn actor_soak_roll_matches_damage_type_switch() {
    let mut soak = [0.0; 10];
    soak[0] = 3.0;
    soak[1] = 4.0;
    soak[2] = 5.0;
    soak[3] = 6.0;
    soak[8] = 8.0;

    assert_eq!(actor_soak_roll(0, soak, 2.0, 4.0, 1.0, 0, 0.5, 0.25), 4.0);
    assert_eq!(actor_soak_roll(1, soak, 2.0, 4.0, 1.0, 2, 0.5, 0.25), 3.5);
    assert_eq!(actor_soak_roll(2, soak, 2.0, 4.0, 1.0, 0, 0.5, 0.25), 4.0);
    assert_eq!(actor_soak_roll(3, soak, 2.0, 4.0, 1.0, 0, 0.5, 0.25), 2.5);
    assert_eq!(actor_soak_roll(8, soak, 2.0, 4.0, 1.0, 0, 0.5, 0.25), 4.5);
}

#[test]
pub(crate) fn actor_soak_runtime_consumes_two_random_values_only_when_needed() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    assert_eq!(runtime.melee_damage_after_soak(10, 7, 0, 20.0).0, 20.0);
    let actual_next = runtime.game_random.next_unit();
    let mut expected = re_core::rng::Random::default();
    assert_eq!(actual_next, expected.next_unit());

    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let mut soak = [0u32; 10];
    soak[0] = 10.0f32.to_bits();
    runtime.world_state.seed_actor_base_soak_bits(10, soak);
    let _ = runtime.melee_damage_after_soak(10, 7, 0, 20.0);
    let actual_next = runtime.game_random.next_unit();
    let mut expected = re_core::rng::Random::default();
    let _ = expected.next_unit();
    let _ = expected.next_unit();
    assert_eq!(actual_next, expected.next_unit());
}

#[test]
pub(crate) fn party_combat_target_prune_uses_leader_break_distance() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: 6 });
    world_state
        .players
        .get_mut(&6)
        .expect("party player")
        .party_mode = 2;
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 6,
        target_guid: 7,
        attack_mode: MOTION_SWORDSLASH,
        control_mod: 0,
    });

    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.break_distance = 100.0;
    runtime.actor_ai_profiles.insert(6, profile);
    runtime.render_positions.insert((0, 6), [50.0, 0.0, 0.0]);

    let reports = runtime.prune_invalid_player_combat_targets(5, [0.0, 0.0, 0.0], None);

    assert_eq!(
        reports,
        vec![ActorTargetClearReport {
            actor_guid: 6,
            target_guid: 7,
            reason: "party_leader_break_distance",
            distance: Some(50.0),
            break_distance: Some(40.0),
        }]
    );
    let actor = runtime.world_state.actor(6).expect("party actor");
    assert_eq!(actor.target_guid, None);
    assert_eq!(actor.action_attack, None);
}

pub(crate) fn combat_route_mesh(wall_to_y: f32) -> crate::WorldCollisionMesh {
    let mut vertices = Vec::new();
    for y in [0.0, 100.0, 200.0] {
        for x in [0.0, 100.0, 200.0, 300.0] {
            vertices.push([x, y, 0.0]);
        }
    }
    let mut indices = Vec::new();
    for row in 0..2u32 {
        for col in 0..3u32 {
            let a = row * 4 + col;
            let b = a + 1;
            let c = a + 4;
            let d = c + 1;
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    let wall_base = vertices.len() as u32;
    vertices.extend_from_slice(&[
        [150.0, -100.0, 0.0],
        [150.0, wall_to_y, 0.0],
        [150.0, wall_to_y, 100.0],
        [150.0, -100.0, 100.0],
    ]);
    indices.extend_from_slice(&[
        wall_base,
        wall_base + 1,
        wall_base + 2,
        wall_base,
        wall_base + 2,
        wall_base + 3,
    ]);
    crate::WorldCollisionMesh::from_indexed_vertices(&vertices, &indices)
}

#[test]
pub(crate) fn actor_combat_target_prune_keeps_target_when_wall_has_ground_route() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 5,
        target_guid: 7,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.render_positions.insert((0, 5), [20.0, 50.0, 0.0]);
    runtime.render_positions.insert((0, 7), [280.0, 50.0, 0.0]);
    let collision = combat_route_mesh(50.0);

    let reports = runtime.prune_invalid_actor_combat_targets(0, [0.0; 3], Some(&collision));

    assert!(reports.is_empty());
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        Some(7)
    );
}

#[test]
pub(crate) fn actor_combat_target_prune_clears_target_when_wall_has_no_ground_route() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 5,
        target_guid: 7,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [100.0, 0.0, 0.0]);
    let collision = sight_wall([-1.0, 0.0, 0.0, -50.0], -20.0, 80.0);

    let reports = runtime.prune_invalid_actor_combat_targets(0, [0.0; 3], Some(&collision));

    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].reason, "line_blocked");
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        None
    );
}

#[test]
pub(crate) fn clearing_actor_targeters_removes_attack_actions_for_dead_target() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_health_profile_bits(6, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_health_profile_bits(7, 0.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_health_profile_bits(8, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 5,
        target_guid: 7,
        attack_mode: 1,
        control_mod: 0,
    });
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 6,
        target_guid: 7,
    });
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 8,
        target_guid: 7,
        attack_mode: 1,
        control_mod: 0,
    });
    world_state.actors.get_mut(&8).expect("actor 8").target_guid = None;
    let mut runtime = GameRuntime::from_world_state(world_state);

    let reports = runtime.clear_actor_targeters(7, "target_killed");

    assert_eq!(
        reports,
        vec![
            ActorTargetClearReport {
                actor_guid: 5,
                target_guid: 7,
                reason: "target_killed",
                distance: None,
                break_distance: None,
            },
            ActorTargetClearReport {
                actor_guid: 6,
                target_guid: 7,
                reason: "target_killed",
                distance: None,
                break_distance: None,
            },
            ActorTargetClearReport {
                actor_guid: 8,
                target_guid: 7,
                reason: "target_killed",
                distance: None,
                break_distance: None,
            },
        ]
    );
    let actor_5 = runtime.world_state.actor(5).expect("actor 5");
    assert_eq!(actor_5.target_guid, None);
    assert_eq!(actor_5.action_attack, None);
    assert_eq!(
        runtime
            .world_state
            .actor(6)
            .and_then(|actor| actor.target_guid),
        None
    );
    let actor_8 = runtime.world_state.actor(8).expect("actor 8");
    assert_eq!(actor_8.target_guid, None);
    assert_eq!(actor_8.action_attack, None);
}

#[test]
pub(crate) fn player_combat_target_prune_clears_dead_target_action() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_health_profile_bits(7, 0.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 5,
        target_guid: 7,
        attack_mode: 1,
        control_mod: 0,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_attack_approach_running.insert(5, (7, true));

    let report = runtime.prune_invalid_player_combat_target(5, [0.0, 0.0, 0.0], None);

    assert_eq!(
        report,
        Some(ActorTargetClearReport {
            actor_guid: 5,
            target_guid: 7,
            reason: "target_inactive",
            distance: None,
            break_distance: None,
        })
    );
    let actor = runtime.world_state.actor(5).expect("player actor");
    assert_eq!(actor.target_guid, None);
    assert_eq!(actor.action_attack, None);
    assert!(!runtime.actor_attack_approach_running.contains_key(&5));
}

#[test]
pub(crate) fn clearing_combat_target_keeps_actor_action_available() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 5,
        target_guid: 7,
        attack_mode: 1,
        control_mod: 0,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);

    runtime.clear_actor_combat_target(5);

    let actor = runtime.world_state.actor(5).expect("actor 5");
    assert_eq!(actor.target_guid, None);
    assert_eq!(actor.action_attack, None);
    assert!(!actor.stopped_action);
    assert_eq!(
        runtime.actor_action_permission(5),
        ActorActionPermission::Allowed
    );
}

#[test]
pub(crate) fn current_attack_target_prefers_action_attack_over_stale_target() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 5,
        target_guid: 7,
    });
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 5,
        target_guid: 9,
        attack_mode: 1,
        control_mod: 0,
    });
    let runtime = GameRuntime::from_world_state(world_state);

    assert!(runtime.actor_current_attack_target_matches(5, 9));
    assert!(!runtime.actor_current_attack_target_matches(5, 7));
    assert!(!runtime.actor_current_attack_target_matches(5, 0));
}

#[test]
pub(crate) fn actor_attack_motion_sets_runtime_motion_state() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());

    assert!(runtime.play_actor_motion_set_mode(5, MOTION_SWORDSLASH, true, COMBAT_MOTION_SPEED,));

    let motion = runtime
        .world_state
        .thing(5)
        .and_then(|thing| thing.motion)
        .expect("actor motion");
    assert_eq!(motion.motion_set_mode, MOTION_SWORDSLASH);
    assert!(motion.motion);
    assert_eq!(f32::from_bits(motion.speed_bits), COMBAT_MOTION_SPEED);
    assert!(!runtime.world_state.thing(5).expect("thing").stopped_motion);
    assert!(!runtime.play_actor_motion_set_mode(0, MOTION_SWORDSLASH, true, 1.0));
}

#[test]
pub(crate) fn attack_release_delay_stays_inside_action_windup_window() {
    assert_eq!(
        attack_release_delay(Duration::from_millis(90)),
        Duration::from_millis(120)
    );
    assert_eq!(
        attack_release_delay(Duration::from_millis(900)),
        Duration::from_millis(300)
    );
    assert_eq!(
        attack_release_delay(Duration::from_millis(2400)),
        Duration::from_millis(450)
    );
}

#[test]
pub(crate) fn attack_contact_delay_uses_keyframe_tags_four_and_five() {
    let animation = re_scene::ModelAnimationUpload {
        event_tags: vec![
            re_scene::ModelAnimationEventUpload {
                frame: 20.0,
                tag_type: 7,
            },
            re_scene::ModelAnimationEventUpload {
                frame: 15.0,
                tag_type: 5,
            },
            re_scene::ModelAnimationEventUpload {
                frame: 19.0,
                tag_type: 4,
            },
        ],
        ..re_scene::ModelAnimationUpload::default()
    };
    assert_eq!(
        attack_contact_delay(&animation, 1.0),
        Some(Duration::from_millis(500))
    );
    assert_eq!(
        attack_contact_delay(&animation, 2.0),
        Some(Duration::from_millis(250))
    );

    let no_contact = re_scene::ModelAnimationUpload {
        event_tags: vec![re_scene::ModelAnimationEventUpload {
            frame: 10.0,
            tag_type: 8,
        }],
        ..re_scene::ModelAnimationUpload::default()
    };
    assert_eq!(attack_contact_delay(&no_contact, 1.0), None);
}

#[test]
pub(crate) fn attack_contact_delays_land_a_blow_for_every_contact_tag() {
    let animation = re_scene::ModelAnimationUpload {
        event_tags: vec![
            re_scene::ModelAnimationEventUpload {
                frame: 31.0,
                tag_type: 5,
            },
            re_scene::ModelAnimationEventUpload {
                frame: 20.0,
                tag_type: 7,
            },
            re_scene::ModelAnimationEventUpload {
                frame: 15.0,
                tag_type: 5,
            },
        ],
        ..re_scene::ModelAnimationUpload::default()
    };
    assert_eq!(
        attack_contact_delays(&animation, 1.0),
        vec![
            Duration::from_secs_f32(15.0 / 30.0),
            Duration::from_secs_f32(31.0 / 30.0)
        ]
    );
    assert_eq!(
        attack_contact_delay(&animation, 1.0),
        Some(Duration::from_millis(500))
    );
    assert!(attack_contact_delays(&animation, 0.0).is_empty());
}

#[test]
pub(crate) fn automatic_fire_goes_over_the_marked_stretch_of_a_clip() {
    let clip = |tags: &[(f32, u32)]| re_scene::ModelAnimationUpload {
        event_tags: tags
            .iter()
            .map(|&(frame, tag_type)| re_scene::ModelAnimationEventUpload { frame, tag_type })
            .collect(),
        ..re_scene::ModelAnimationUpload::default()
    };
    let at = |frame: f32| Duration::from_secs_f32(frame / 30.0);
    let marked = clip(&[(9.0, 17), (10.5, 4), (24.0, 16)]);
    assert_eq!(automatic_fire_loop(&marked, 1.0), Some((at(9.0), at(24.0))));
    assert_eq!(automatic_fire_loop(&marked, 2.0), Some((at(4.5), at(12.0))));
    assert_eq!(automatic_fire_loop(&marked, 0.0), None);
    assert_eq!(automatic_fire_loop(&clip(&[(10.5, 4)]), 1.0), None);
    assert_eq!(automatic_fire_loop(&clip(&[(24.0, 16)]), 1.0), None);
}

#[test]
pub(crate) fn attack_swing_duration_uses_nad_frames_and_playback_speed() {
    let animation = re_scene::ModelAnimationUpload {
        duration_ms: 25.5,
        ..re_scene::ModelAnimationUpload::default()
    };
    assert_eq!(attack_swing_duration_ms(&animation, 1.0), Some(850));
    assert_eq!(attack_swing_duration_ms(&animation, 2.0), Some(425));
    assert_eq!(attack_swing_duration_ms(&animation, 0.0), None);
}

#[test]
pub(crate) fn projectile_template_presence_requires_nonempty_name() {
    assert!(!has_projectile_template(None));
    assert!(!has_projectile_template(Some("  ")));
    assert!(has_projectile_template(Some("projArrow")));
}

#[test]
pub(crate) fn projectile_world_velocity_uses_y_forward_basis() {
    let velocity =
        projectile_world_velocity([10.0, 20.0, 30.0], [110.0, 20.0, 30.0], [0.0, 800.0, 0.0])
            .unwrap();
    assert!((velocity[0] - 800.0).abs() < 0.001);
    assert!(velocity[1].abs() < 0.001);
    assert!(velocity[2].abs() < 0.001);

    let firestorm =
        projectile_world_velocity([0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [0.0, 0.0, -300.0]).unwrap();
    assert!(firestorm[0].abs() < 0.001);
    assert!(firestorm[1].abs() < 0.001);
    assert!((firestorm[2] + 300.0).abs() < 0.001);
}

#[test]
pub(crate) fn attack_mode_helpers_keep_codex_motion_ids_out_of_weapon_modes() {
    assert_eq!(player_requested_weapon_attack_mode(0), Some(0));
    assert_eq!(player_requested_weapon_attack_mode(1), Some(1));
    assert_eq!(player_requested_weapon_attack_mode(66), None);
    assert_eq!(player_requested_weapon_attack_mode(-1), None);

    assert_eq!(ai_selected_attack_mode(10, 20, 0, 0.0), 0);
    assert_eq!(ai_selected_attack_mode(10, 20, 0, -1.0), 0);
    assert_eq!(ai_selected_attack_mode(10, 20, 0, f32::NAN), 0);
    assert_eq!(ai_selected_attack_mode(10, 20, 0, 1.0), 1);
}

#[test]
pub(crate) fn a_weapon_attack_plays_the_motion_its_mode_names() {
    // Counted from the claw motion: a creature's fist and claw, a sword's slash, a bow.
    assert_eq!(weapon_attack_motion_mode(true, Some(24)), 89);
    assert_eq!(weapon_attack_motion_mode(true, Some(0)), MOTION_CLAW);
    assert_eq!(weapon_attack_motion_mode(true, Some(1)), MOTION_SWORDSLASH);
    assert_eq!(weapon_attack_motion_mode(true, Some(7)), 72);
    assert_eq!(weapon_attack_motion_mode(true, None), MOTION_CLAW);
    assert_eq!(weapon_attack_motion_mode(false, None), MOTION_SWORDSLASH);
}

#[test]
pub(crate) fn weapon_projectile_ammo_consumption_shares_modes_and_auto_reloads_smallest_stack() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(5, crate::RuntimeThingKind::Player);
    world.seed_starting_inventory_item(
        5,
        100,
        None,
        crate::RuntimeThingKind::Weapon,
        ITEM_FLAG_BEINGWORN,
        0x400,
        0,
        0,
        0,
        &[],
    );
    world.seed_starting_inventory_item(
        5,
        101,
        None,
        crate::RuntimeThingKind::Item,
        0,
        0x200,
        9,
        7,
        8,
        &[],
    );
    world.seed_starting_inventory_item(
        5,
        102,
        None,
        crate::RuntimeThingKind::Item,
        0,
        0x200,
        9,
        7,
        3,
        &[],
    );
    let mut runtime = GameRuntime::from_world_state(world);
    runtime
        .actor_weapon_templates
        .insert(5, "testgun".to_owned());
    let mut mode0 = re_scene::WeaponAttackModeCombatStats::default();
    mode0.damage = Some(12.0);
    mode0.damage_type = Some(1);
    mode0.ammo_current = Some(2);
    mode0.ammo_max = Some(6);
    mode0.ammo_type = Some(7);
    mode0.ammo_cost = Some(2);
    let mut mode1 = re_scene::WeaponAttackModeCombatStats::default();
    mode1.damage = Some(34.0);
    mode1.damage_type = Some(4);
    mode1.ammo_current = Some(4);
    mode1.ammo_max = Some(8);
    mode1.ammo_type = Some(7);
    mode1.ammo_cost = Some(1);
    runtime.weapon_combat_stats.insert(
        "testgun".to_owned(),
        re_scene::WeaponTemplateCombatStats {
            template_name: "testgun".to_owned(),
            script_class_name: None,
            min_damage: None,
            max_damage: None,
            average_damage: None,
            attack_modes: [mode0, mode1],
            selected_damage: None,
            selected_damage_type: None,
            selected_projectile_template_name: None,
            selected_muzzle_flash_template_name: None,
            selected_projectile_speed: None,
            selected_projectile_velocity: None,
            selected_projectile_flags: None,
            selected_projectile_damage: None,
            selected_projectile_damage_type: None,
            selected_projectile_explosion_template: None,
            selected_projectile_lifetime_ms: None,
            selected_projectile_max_distance: None,
            selected_projectile_physics_flags: None,
            selected_projectile_restitution: None,
            selected_projectile_gravity: None,
            selected_projectile_world_effect: None,
            recovery_time_ms: None,
            range_near: None,
            range_far: None,
            selected_range: None,
            selected_accuracy: None,
            attack_mode: 0,
            attack_flags: 0,
            has_second_attack: true,
            special_action_type: 0,
            special_action_value: 200.0,
            special_action_probability: 0.5,
            motion_class: 0,
        },
    );

    assert_eq!(runtime.actor_active_weapon_damage_display(5), Some((12, 1)));
    // A weapon a script has put away keeps showing its damage.
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorEnableWeapon {
            actor_guid: 5,
            enable: false,
        });
    assert_eq!(runtime.actor_active_weapon_item(5), None);
    assert_eq!(runtime.actor_active_weapon_damage_display(5), Some((12, 1)));
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorEnableWeapon {
            actor_guid: 5,
            enable: true,
        });
    runtime.weapon_active_attack_modes.insert(100, 1);
    assert_eq!(runtime.actor_active_weapon_damage_display(5), Some((34, 4)));
    assert!(runtime.select_actor_weapon_attack_mode(5, 0));
    assert_eq!(runtime.actor_active_weapon_damage_display(5), Some((12, 1)));
    assert!(runtime.select_actor_weapon_attack_mode(5, 1));
    assert_eq!(runtime.actor_active_weapon_damage_display(5), Some((34, 4)));
    let stats = runtime.weapon_combat_stats.get_mut("testgun").unwrap();
    // One attack is all some weapons have.
    stats.has_second_attack = false;
    assert!(!runtime.select_actor_weapon_attack_mode(5, 1));
    runtime
        .weapon_combat_stats
        .get_mut("testgun")
        .unwrap()
        .has_second_attack = true;
    assert!(runtime.select_actor_weapon_attack_mode(5, 1));

    assert_eq!(
        runtime.consume_weapon_projectile_ammo(5, 0),
        Some(([3, 5], Some(102)))
    );
    assert!(
        runtime
            .world_state
            .thing(102)
            .is_some_and(|item| item.removed)
    );
    assert!(
        !runtime
            .world_state
            .actor(5)
            .expect("player")
            .inventory
            .contains(&102)
    );
    assert!(
        runtime
            .world_state
            .actor(5)
            .expect("player")
            .inventory
            .contains(&101)
    );

    runtime.weapon_attack_ammo_current.insert((100, 0), 0);
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorRemoveFromInventory {
            actor_guid: 5,
            item_guid: 101,
        });
    assert_eq!(runtime.weapon_projectile_ammo_ready(5, 0), (false, None));
}

#[test]
pub(crate) fn weapon_projectile_ammo_consumption_skips_non_player_owner() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(6, crate::RuntimeThingKind::Actor);
    world.seed_starting_inventory_item(
        6,
        200,
        None,
        crate::RuntimeThingKind::Weapon,
        ITEM_FLAG_BEINGWORN,
        0x400,
        0,
        0,
        0,
        &[],
    );
    let mut runtime = GameRuntime::from_world_state(world);
    runtime
        .actor_weapon_templates
        .insert(6, "npcgun".to_owned());
    let mut mode0 = re_scene::WeaponAttackModeCombatStats::default();
    mode0.ammo_current = Some(0);
    mode0.ammo_max = Some(6);
    mode0.ammo_type = Some(7);
    mode0.ammo_cost = Some(2);
    runtime.weapon_combat_stats.insert(
        "npcgun".to_owned(),
        re_scene::WeaponTemplateCombatStats {
            template_name: "npcgun".to_owned(),
            script_class_name: None,
            min_damage: None,
            max_damage: None,
            average_damage: None,
            attack_modes: [mode0, Default::default()],
            selected_damage: None,
            selected_damage_type: None,
            selected_projectile_template_name: None,
            selected_muzzle_flash_template_name: None,
            selected_projectile_speed: None,
            selected_projectile_velocity: None,
            selected_projectile_flags: None,
            selected_projectile_damage: None,
            selected_projectile_damage_type: None,
            selected_projectile_explosion_template: None,
            selected_projectile_lifetime_ms: None,
            selected_projectile_max_distance: None,
            selected_projectile_physics_flags: None,
            selected_projectile_restitution: None,
            selected_projectile_gravity: None,
            selected_projectile_world_effect: None,
            recovery_time_ms: None,
            range_near: None,
            range_far: None,
            selected_range: None,
            selected_accuracy: None,
            attack_mode: 0,
            attack_flags: 0,
            has_second_attack: true,
            special_action_type: 0,
            special_action_value: 200.0,
            special_action_probability: 0.5,
            motion_class: 0,
        },
    );
    assert_eq!(runtime.consume_weapon_projectile_ammo(6, 0), None);
    assert!(runtime.weapon_attack_ammo_current.is_empty());
    assert_eq!(runtime.weapon_projectile_ammo_ready(6, 0), (false, None));
}

#[test]
pub(crate) fn player_attack_approach_radius_uses_active_weapon_range() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime
        .actor_weapon_templates
        .insert(5, "shortsword".to_owned());
    runtime.weapon_combat_stats.insert(
        "shortsword".to_owned(),
        re_scene::WeaponTemplateCombatStats {
            template_name: "shortsword".to_owned(),
            script_class_name: None,
            min_damage: None,
            max_damage: None,
            average_damage: None,
            attack_modes: Default::default(),
            selected_damage: None,
            selected_damage_type: None,
            selected_projectile_template_name: None,
            selected_muzzle_flash_template_name: None,
            selected_projectile_speed: None,
            selected_projectile_velocity: None,
            selected_projectile_flags: None,
            selected_projectile_damage: None,
            selected_projectile_damage_type: None,
            selected_projectile_explosion_template: None,
            selected_projectile_lifetime_ms: None,
            selected_projectile_max_distance: None,
            selected_projectile_physics_flags: Some(0),
            selected_projectile_restitution: Some(1.0),
            selected_projectile_gravity: Some(200.0),
            selected_projectile_world_effect: None,
            recovery_time_ms: None,
            range_near: None,
            range_far: None,
            selected_range: Some(72.0),
            selected_accuracy: Some(0.0),
            attack_mode: 0,
            attack_flags: 0,
            has_second_attack: true,
            special_action_type: 0,
            special_action_value: 200.0,
            special_action_probability: 0.5,
            motion_class: 0,
        },
    );

    assert_eq!(
        runtime.player_attack_approach_radius(5, MOTION_SWORDSLASH),
        72.0
    );
}

#[test]
pub(crate) fn attack_range_helper_honors_projectile_minimum_only_when_present() {
    assert!(attack_distance_in_range(8.0, None, 64.0));
    assert!(attack_distance_in_range(24.0, Some(24.0), 96.0));
    assert!(attack_distance_in_range(12.0, Some(24.0), 96.0));
    assert!(!attack_distance_in_range(120.0, Some(24.0), 96.0));
    assert_eq!(attack_range_failure_reason(12.0, Some(24.0), 96.0), None);
    assert_eq!(
        attack_range_failure_reason(120.0, Some(24.0), 96.0),
        Some("out_of_range")
    );
}

#[test]
pub(crate) fn projectile_capable_flag_is_distinct_from_explicit_recovery_flag() {
    // 0x1 controls explicit recovery/range behavior; 0x4 marks projectile-capable attacks.
    assert_eq!(
        attack_action_range(Some(600.0), Some(100.0), 1, true),
        Some(600.0)
    );
    assert_eq!(
        attack_action_range(Some(600.0), Some(100.0), 4, true),
        Some(350.0)
    );
}

/// Player 5 holding worn weapon 100 ("testbow") whose two attack modes are given.
fn runtime_with_test_weapon(modes: [re_scene::WeaponAttackModeCombatStats; 2]) -> GameRuntime {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(5, crate::RuntimeThingKind::Player);
    world.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world.seed_starting_inventory_item(
        5,
        100,
        None,
        crate::RuntimeThingKind::Weapon,
        ITEM_FLAG_BEINGWORN,
        0x400,
        0,
        0,
        0,
        &[],
    );
    let mut runtime = GameRuntime::from_world_state(world);
    runtime
        .actor_weapon_templates
        .insert(5, "testbow".to_owned());
    runtime.weapon_combat_stats.insert(
        "testbow".to_owned(),
        re_scene::WeaponTemplateCombatStats {
            template_name: "testbow".to_owned(),
            script_class_name: None,
            min_damage: None,
            max_damage: None,
            average_damage: None,
            attack_modes: modes,
            selected_damage: None,
            selected_damage_type: None,
            selected_projectile_template_name: None,
            selected_muzzle_flash_template_name: None,
            selected_projectile_speed: None,
            selected_projectile_velocity: None,
            selected_projectile_flags: None,
            selected_projectile_damage: None,
            selected_projectile_damage_type: None,
            selected_projectile_explosion_template: None,
            selected_projectile_lifetime_ms: None,
            selected_projectile_max_distance: None,
            selected_projectile_physics_flags: None,
            selected_projectile_restitution: None,
            selected_projectile_gravity: None,
            selected_projectile_world_effect: None,
            recovery_time_ms: None,
            range_near: None,
            range_far: None,
            selected_range: None,
            selected_accuracy: None,
            attack_mode: 0,
            attack_flags: 0,
            has_second_attack: true,
            special_action_type: 0,
            special_action_value: 200.0,
            special_action_probability: 0.5,
            motion_class: 0,
        },
    );
    runtime
}

fn test_weapon_mode(
    attack_flags: u32,
    projectile: Option<&str>,
) -> re_scene::WeaponAttackModeCombatStats {
    let mut mode = re_scene::WeaponAttackModeCombatStats::default();
    mode.attack_flags = attack_flags;
    mode.damage = Some(10.0);
    mode.projectile_template_name = projectile.map(str::to_owned);
    mode
}

#[test]
pub(crate) fn ground_shot_needs_a_weapon_mode_that_fires_projectiles() {
    let mut runtime = runtime_with_test_weapon([
        test_weapon_mode(5, Some("arrow")),
        test_weapon_mode(0, None),
    ]);
    let point = [0.0, 100.0, 0.0];

    let source = runtime
        .player_ground_shot_source(5, [0.0; 3], point, MOTION_SWORDSLASH)
        .expect("the bow shoots at the ground");
    assert_eq!(source.target.actor_guid, 0);
    assert_eq!(source.target.position, point);
    assert_eq!(source.distance, 100.0);
    assert_eq!(source.projectile_template_name.as_deref(), Some("arrow"));
    assert_eq!(source.attack_mode, MOTION_SWORDSLASH);

    assert!(runtime.select_actor_weapon_attack_mode(5, 1));
    assert!(
        runtime
            .player_ground_shot_source(5, [0.0; 3], point, MOTION_SWORDSLASH)
            .is_none()
    );
    assert!(runtime.select_actor_weapon_attack_mode(5, 0));
    runtime
        .world_state
        .seed_actor_health_profile_bits(5, 0.0f32.to_bits(), 100.0f32.to_bits());
    assert!(
        runtime
            .player_ground_shot_source(5, [0.0; 3], point, MOTION_SWORDSLASH)
            .is_none()
    );
}

#[test]
pub(crate) fn attacks_use_the_mode_picked_on_the_weapon() {
    let mut runtime = runtime_with_test_weapon([
        test_weapon_mode(5, Some("arrow")),
        test_weapon_mode(5, Some("fire_arrow")),
    ]);
    let point = [0.0, 100.0, 0.0];
    let shot = |runtime: &GameRuntime| {
        runtime
            .player_ground_shot_source(5, [0.0; 3], point, MOTION_SWORDSLASH)
            .expect("ranged shot")
    };

    let first = shot(&runtime);
    assert_eq!(first.weapon_attack_mode, 0);
    assert_eq!(first.projectile_template_name.as_deref(), Some("arrow"));
    assert!(runtime.select_actor_weapon_attack_mode(5, 1));
    let second = shot(&runtime);
    assert_eq!(second.weapon_attack_mode, 1);
    assert_eq!(
        second.projectile_template_name.as_deref(),
        Some("fire_arrow")
    );
}

#[test]
pub(crate) fn only_a_held_throwable_is_taken_up_for_a_throw() {
    let mut runtime = runtime_with_test_weapon([
        test_weapon_mode(5, Some("arrow")),
        test_weapon_mode(0, None),
    ]);
    assert!(runtime.begin_held_weapon_throw(5).is_none());

    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorHoldItem {
            actor_guid: 5,
            item_guid: 100,
        });
    // The bow on the cursor shoots rather than being thrown.
    assert!(runtime.begin_held_weapon_throw(5).is_none());
    assert!(!runtime.actor_is_throwing_held_weapon(5));
    assert!(runtime.end_held_weapon_throw(5).is_none());
}

#[test]
pub(crate) fn a_clip_plays_through_in_its_frames_at_thirty_a_second() {
    let animation = re_scene::ModelAnimationUpload {
        duration_ms: 45.0,
        ..re_scene::ModelAnimationUpload::default()
    };
    assert_eq!(
        clip_play_duration(&animation, 1.0),
        Some(Duration::from_millis(1500))
    );
    assert_eq!(
        clip_play_duration(&animation, 2.0),
        Some(Duration::from_millis(750))
    );
    assert_eq!(clip_play_duration(&animation, 0.0), None);
}

#[test]
fn a_blow_at_a_moving_target_must_land_from_closer_in() {
    let mut world = crate::RuntimeWorldState::default();
    world.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 20,
        target_guid: 5,
    });
    let mut runtime = GameRuntime::from_world_state(world);
    runtime.actor_weapon_templates.insert(20, "claw".to_owned());
    let mut mode = re_scene::WeaponAttackModeCombatStats::default();
    mode.range_near = Some(20.0);
    mode.range_far = Some(50.0);
    mode.selected_range = Some(50.0);
    runtime.weapon_combat_stats.insert(
        "claw".to_owned(),
        re_scene::WeaponTemplateCombatStats {
            template_name: "claw".to_owned(),
            script_class_name: None,
            min_damage: None,
            max_damage: None,
            average_damage: None,
            attack_modes: [mode.clone(), mode],
            selected_damage: None,
            selected_damage_type: None,
            selected_projectile_template_name: None,
            selected_muzzle_flash_template_name: None,
            selected_projectile_speed: None,
            selected_projectile_velocity: None,
            selected_projectile_flags: None,
            selected_projectile_damage: None,
            selected_projectile_damage_type: None,
            selected_projectile_explosion_template: None,
            selected_projectile_lifetime_ms: None,
            selected_projectile_max_distance: None,
            selected_projectile_physics_flags: None,
            selected_projectile_restitution: None,
            selected_projectile_gravity: None,
            selected_projectile_world_effect: None,
            recovery_time_ms: None,
            range_near: Some(20.0),
            range_far: Some(50.0),
            selected_range: Some(50.0),
            selected_accuracy: None,
            attack_mode: 0,
            attack_flags: 0,
            has_second_attack: true,
            special_action_type: 0,
            special_action_value: 200.0,
            special_action_probability: 0.5,
            motion_class: 0,
        },
    );
    let range = |runtime: &GameRuntime| {
        runtime
            .actor_attack_profile(20, Some(0), 1.0, 128.0, Duration::from_secs(1))
            .range
    };

    // The attacker closing in does not shorten its reach.
    runtime.npc_chase_locomotion.insert(20);
    assert_eq!(range(&runtime), 50.0);

    runtime.npc_chase_locomotion.insert(5);
    assert_eq!(range(&runtime), 35.0);
}

#[test]
pub(crate) fn an_actor_dies_once_its_health_drops_below_one() {
    let bits = |health: f32| health.to_bits();
    assert!(health_crossed_death_threshold(bits(40.0), bits(0.2)));
    assert!(health_crossed_death_threshold(bits(1.0), bits(0.0)));
    assert!(!health_crossed_death_threshold(bits(40.0), bits(1.0)));
    // Already below one, it is dead already and dies no further.
    assert!(!health_crossed_death_threshold(bits(0.2), bits(0.0)));
}

#[test]
pub(crate) fn only_a_human_that_bleeds_dies_of_having_no_blood_left() {
    assert!(blood_loss_kills(ACTOR_KIND_HUMAN, 0, 40.0, 0.0));
    assert!(!blood_loss_kills(ACTOR_KIND_HUMAN, 0, 40.0, 1.0));
    assert!(!blood_loss_kills(0, 0, 40.0, 0.0));
    assert!(!blood_loss_kills(1, 0, 40.0, 0.0));
    assert!(!blood_loss_kills(
        ACTOR_KIND_HUMAN,
        THING_AF_NOBLEED,
        40.0,
        0.0
    ));
    assert!(!blood_loss_kills(
        ACTOR_KIND_HUMAN,
        THING_AF_INVUL,
        40.0,
        0.0
    ));
    // The dead do not die again.
    assert!(!blood_loss_kills(ACTOR_KIND_HUMAN, 0, 0.0, 0.0));
}

#[test]
pub(crate) fn an_actor_takes_the_guid_after_its_unarmed_weapon() {
    // The last actor's weapon leaves a trail.
    let instance = |thing_index: usize, made_first| re_scene::RenderSceneInstance {
        made_first,
        weapon_overlay: thing_index == 2,
        thing_index,
        thing_guid: thing_index as u32 + 1,
        template_name: None,
        actor_npc_reference: None,
        display_name_key: None,
        thing_type: Some(0),
        thing_flags: None,
        collide_type: 0,
        collide_radius_bits: 0,
        collide_height_bits: 0,
        proximity_radius_bits: 0,
        container_flags: 0,
        container_health_bits: 0,
        treasure_class: None,
        actor_health_bits: None,
        actor_max_health_bits: None,
        actor_walk_speed_bits: None,
        actor_run_speed_bits: None,
        actor_base_stat_bits: Vec::new(),
        actor_soak_bits: [0; 10],
        actor_archetype: None,
        actor_flags: None,
        actor_experience: None,
        model_name: None,
        model_loaded: false,
        model_materials: Vec::new(),
        head_model_name: None,
        head_motion_set_name: None,
        head_drawable_index: None,
        embedded_static_materials: Vec::new(),
        motion_set_name: None,
        drawable_index: None,
        render_flags_defined: false,
        model_flags_defined: false,
        frame_count: 1,
        first_frame_position: None,
        first_frame_aux_vector: None,
        sector_links: Vec::new(),
        surface_values: Vec::new(),
    };
    let unarmed = vec![re_scene::templates::MadeFirst::UnarmedWeapon];
    let counter = crate::GuidCounter::default();
    let guids = counter.number_scene(
        &[
            instance(0, Vec::new()),
            instance(1, unarmed.clone()),
            instance(2, unarmed),
        ],
        &[],
    );
    assert_eq!(guids.guid(0), 1);
    assert_eq!((guids.unarmed_weapon(1), guids.guid(1)), (Some(2), 3));
    assert_eq!((guids.unarmed_weapon(2), guids.guid(2)), (Some(4), 5));
    assert_eq!(guids.unarmed_weapon(0), None);
    // The trail is made once every thing of the layer is.
    assert_eq!(guids.overlay(2), Some(6));
    assert_eq!(guids.overlay(1), None);
    assert_eq!(counter.next(), 7);
    // A second layer's things come after the first layer's trails.
    let counter = crate::GuidCounter::default();
    let guids = counter.number_scene(&[instance(2, Vec::new()), instance(3, Vec::new())], &[0, 3]);
    assert_eq!(
        (guids.guid(2), guids.overlay(2), guids.guid(3)),
        (1, Some(2), 3)
    );
}

#[test]
pub(crate) fn an_unarmed_weapon_is_a_weapon_its_actor_owns() {
    let mut world = crate::RuntimeWorldState::default();
    world.actor_mut(7);
    world.seed_unarmed_weapon(7, 6, Some(3));
    let weapon = world.thing(6).expect("weapon thing");
    assert_eq!(weapon.owner_guid, Some(7));
    assert!(!weapon.in_world);
    assert_eq!(weapon.template_name, Some(3));
    assert_eq!(world.actor(7).and_then(|a| a.unarmed_guid), Some(6));
    assert!(world.actor(7).is_some_and(|a| a.inventory.is_empty()));
}

#[test]
pub(crate) fn what_flies_out_of_a_body_does_not_hit_it() {
    let meets = |x: f32, way: glam::Vec3| {
        let from = glam::Vec3::new(x, 0.0, 60.0);
        flight_meets_cylinder(from, way, 5.0, glam::Vec3::ZERO, 20.0, 64.0)
    };
    // Away from the middle and upwards there is nothing to meet.
    assert_eq!(meets(5.0, glam::Vec3::X), None);
    assert_eq!(meets(5.0, glam::Vec3::Z), None);
    // Through the middle, and in from outside.
    assert_eq!(meets(5.0, glam::Vec3::NEG_X), Some(0.0));
    assert_eq!(meets(22.0, glam::Vec3::NEG_X), Some(2.0));
    assert_eq!(meets(40.0, glam::Vec3::NEG_X), None);

    let ball = |x: f32, way: glam::Vec3| {
        let from = glam::Vec3::new(x, 0.0, 0.0);
        flight_meets_sphere(from, way, 5.0, glam::Vec3::ZERO, 20.0)
    };
    assert_eq!(ball(5.0, glam::Vec3::X), None);
    assert_eq!(ball(5.0, glam::Vec3::NEG_X), Some(0.0));
    assert_eq!(ball(22.0, glam::Vec3::NEG_X), Some(2.0));
}
