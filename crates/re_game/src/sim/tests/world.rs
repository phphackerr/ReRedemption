//! Tests: things and actors in the world: movement, motion, picking and interaction.

use super::*;

#[test]
pub(crate) fn move_near_uses_owner_facing_and_falls_through_yaw_order() {
    let mut world = crate::RuntimeWorldState::default();
    for guid in [10, 20, 30] {
        world.seed_thing_kind(guid, crate::RuntimeThingKind::Prop);
        world.seed_thing_collision_profile(
            guid,
            THING_COLLIDE_CYL,
            2.0f32.to_bits(),
            8.0f32.to_bits(),
        );
    }
    let mut runtime = GameRuntime::from_world_state(world);
    runtime.render_positions.insert((0, 10), [0.0, 0.0, 0.0]);
    runtime.render_orientations.insert((0, 10), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 30), [0.0, 10.0, 0.0]);
    runtime
        .world_state
        .things
        .get_mut(&30)
        .unwrap()
        .position_bits = Some([0.0f32.to_bits(), 10.0f32.to_bits(), 0.0f32.to_bits()]);

    // Flat floor underneath every candidate. Thing 30 occupies the first
    // yaw=0 candidate at (0, 10), so the probe order must fall through to +45.
    let collision = crate::WorldCollisionMesh::from_indexed_vertices(
        &[
            [-100.0, -100.0, 0.0],
            [100.0, -100.0, 0.0],
            [-100.0, 100.0, 0.0],
            [100.0, 100.0, 0.0],
        ],
        &[0, 1, 2, 2, 1, 3],
    );
    let (candidate, facing) = runtime
        .move_near_candidate(20, 10, 10.0, 3, Some(&collision))
        .expect("move-near candidate");
    let expected = 10.0 / 2.0f32.sqrt();
    assert!((candidate[0] + expected).abs() < 0.001);
    assert!((candidate[1] - expected).abs() < 0.001);
    assert!(candidate[2].abs() < 0.001);
    assert_eq!(facing, [0.0, 0.0, 45.0]);
}

#[test]
pub(crate) fn move_near_falls_back_to_exact_target_transform_after_failed_probes() {
    let mut world = crate::RuntimeWorldState::default();
    for guid in [10, 20] {
        world.seed_thing_kind(guid, crate::RuntimeThingKind::Prop);
        world.seed_thing_collision_profile(
            guid,
            THING_COLLIDE_CYL,
            2.0f32.to_bits(),
            8.0f32.to_bits(),
        );
    }
    let mut runtime = GameRuntime::from_world_state(world);
    runtime.render_positions.insert((0, 10), [3.0, 4.0, 5.0]);

    // No floor geometry means every 60-unit downward probe misses. MoveNear
    // then copies the target's sector/matrix instead of failing.
    let collision = crate::WorldCollisionMesh::from_indexed_vertices(&[], &[]);
    assert_eq!(
        runtime.move_near_candidate(20, 10, 12.0, 3, Some(&collision)),
        Some(([3.0, 4.0, 5.0], [0.0; 3]))
    );

    runtime.world_state.things.get_mut(&10).unwrap().flags |= 0x8000;
    assert_eq!(
        runtime.move_near_candidate(20, 10, 12.0, 3, None),
        Some(([3.0, 4.0, 5.0], [0.0; 3]))
    );
}

#[test]
pub(crate) fn dynamic_thing_transform_resolves_from_runtime_world_without_authored_render_binding()
{
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(77, crate::RuntimeThingKind::Prop);
    let mut runtime = GameRuntime::from_world_state(world);

    runtime.seed_thing_position(77, [12.0, 34.0, 56.0]);
    assert!(runtime.region_trigger_dirty_things.contains(&77));
    runtime
        .world_state
        .things
        .get_mut(&77)
        .unwrap()
        .orientation_bits = Some([0.0f32.to_bits(), 0.0f32.to_bits(), 90.0f32.to_bits()]);

    assert_eq!(runtime.thing_position(77), Some([12.0, 34.0, 56.0]));
    let forward = runtime.thing_planar_forward(77).expect("runtime forward");
    assert!((forward.x + 1.0).abs() < 0.001);
    assert!(forward.y.abs() < 0.001);
}

#[test]
fn what_nothing_runs_into_lies_no_further_off_for_its_size() {
    let mut world = crate::RuntimeWorldState::default();
    for (guid, collide_type) in [(10, THING_COLLIDE_CYL), (20, THING_COLLIDE_NONE)] {
        world.seed_thing_kind(guid, crate::RuntimeThingKind::Prop);
        world.seed_thing_collision_profile(guid, collide_type, 20f32.to_bits(), 0);
    }
    let mut runtime = GameRuntime::from_world_state(world);
    runtime.render_positions.insert((0, 10), [0.0; 3]);
    let (place, _) = runtime
        .move_near_candidate(20, 10, 0.0, 11, None)
        .expect("a place");
    assert!((place[1] - 22.0).abs() < 0.001, "{place:?}");
}

#[test]
pub(crate) fn identified_flag_changes_refresh_rollover_generation() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    assert_eq!(runtime.item_rollover_refresh_generation(30), 0);

    runtime.sync_actor_state_from_world_commands(&[crate::RuntimeWorldCommand::ItemSetFlags {
        item_guid: 30,
        old_flags: 0,
        new_flags: 0x2,
        changed_flags: 0x2,
    }]);
    assert_eq!(runtime.item_rollover_refresh_generation(30), 1);

    runtime.sync_actor_state_from_world_commands(&[crate::RuntimeWorldCommand::ItemSetFlags {
        item_guid: 30,
        old_flags: 0x2,
        new_flags: 0x2,
        changed_flags: 0x2,
    }]);
    assert_eq!(runtime.item_rollover_refresh_generation(30), 2);

    runtime.sync_actor_state_from_world_commands(&[crate::RuntimeWorldCommand::ItemSetFlags {
        item_guid: 30,
        old_flags: 0x2,
        new_flags: 0x42,
        changed_flags: 0x40,
    }]);
    assert_eq!(runtime.item_rollover_refresh_generation(30), 2);
}

#[test]
pub(crate) fn lens_flare_billboard_uses_live_render_flags_and_scale() {
    let mut world = crate::RuntimeWorldState::default();
    world.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 42,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world.seed_thing_render_flags(42, 0x20);
    let mut runtime = GameRuntime::from_world_state(world);
    runtime.render_positions.insert((0, 42), [10.0, 20.0, 30.0]);

    let billboards = runtime.lens_flare_billboards(5_250, 7);
    assert_eq!(billboards.len(), 1);
    let flare = &billboards[0];
    assert_eq!(flare.center, [10.0, 20.0, 30.0]);
    assert!((flare.size - 28.0).abs() < 0.0001);
    assert_eq!(flare.texture_indices, vec![7]);
    assert_eq!(
        flare.material_blend,
        re_scene::ParticleMaterialBlend::Additive
    );
    for channel in flare.color_rgba {
        assert!((channel - 1.0).abs() < 0.0001);
    }

    runtime
        .world_state
        .seed_thing_render_flags(42, THING_RENDERFLAG_DONTRENDER | 0x20);
    assert!(runtime.lens_flare_billboards(5_250, 7).is_empty());
    runtime.world_state.seed_thing_render_flags(42, 0);
    assert!(runtime.lens_flare_billboards(5_250, 7).is_empty());
    runtime.world_state.seed_thing_render_flags(42, 0x20);
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ThingAttach {
            thing_guid: 7,
            attach_guid: 42,
            attach_bone: 0,
            offset_array: None,
            offset_bits: None,
            flags: 0,
        });
    assert!(runtime.lens_flare_billboards(5_250, 7).is_empty());
}

#[test]
pub(crate) fn screen_projection_maps_ndc_center_to_viewport_center() {
    let screen = project_world_position_to_screen(glam::Mat4::IDENTITY, 800, 600, [0.0, 0.0, 0.0])
        .expect("screen");

    assert_eq!(screen, [400.0, 300.0]);
}

#[test]
pub(crate) fn screen_pick_distance_uses_best_vertical_sample() {
    let view_projection = glam::Mat4::from_cols(
        glam::Vec4::new(1.0, 0.0, 0.0, 0.0),
        glam::Vec4::ZERO,
        glam::Vec4::new(0.0, 1.0, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, 0.0, 1.0),
    );
    let (distance, sample) = screen_pick_distance_for_z_offsets(
        view_projection,
        [400.0, 240.0],
        800,
        600,
        [0.0, 0.0, 0.0],
        &[0.0, 0.2],
    )
    .expect("distance");

    assert!(distance < 0.01);
    assert_eq!(sample, [0.0, 0.0, 0.2]);
}

#[test]
pub(crate) fn actor_ray_pick_rejects_off_axis_screen_overlap() {
    let origin = glam::Vec3::new(0.0, 0.0, 48.0);
    let direction = glam::Vec3::X;

    let hit = ray_hits_vertical_cylinder(
        origin,
        direction,
        1000.0,
        glam::Vec3::new(100.0, 80.0, 0.0),
        24.0,
        128.0,
    );

    assert_eq!(hit, None);
}

#[test]
pub(crate) fn remove_marks_runtime_thing_remove_flag() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
            owner_guid: 0,
            spawned_guid: 99,
            template_name: None,
            near_distance_bits: None,
            near_flags: None,
        });
    runtime.world_state.seed_thing_flags(99, 0x40);

    runtime.mark_thing_removed(99);

    let thing = runtime.world_state.thing(99).expect("removed thing state");
    assert!(thing.removed);
    assert_eq!(thing.flags, 0x40 | THING_FLAG_REMOVE);
    assert!(runtime.world_state.removed_thing_guids.contains(&99));
}

#[test]
pub(crate) fn actor_pick_shape_uses_render_body_bounds() {
    let shape = actor_pick_shape_from_render_bounds(
        [100.0, 100.0, 0.0],
        Some(TriggerBounds {
            min: [80.0, 70.0, 0.0],
            max: [120.0, 130.0, 140.0],
        }),
    );

    assert_eq!(shape.base, glam::Vec3::new(100.0, 100.0, 0.0));
    assert_eq!(shape.radius, 30.0);
    assert_eq!(shape.height, 140.0);
}

#[test]
pub(crate) fn screen_pick_visibility_rejects_world_occluder() {
    let camera = re_scene::SceneDebugCamera {
        target: [100.0, 0.0, 0.0],
        up_direction: None,
        yaw_radians: std::f32::consts::PI,
        pitch_radians: 0.0,
        distance: 100.0,
        min_distance: 1.0,
        max_distance: 1000.0,
        move_speed: 25.0,
        view_half: None,
        above_status_bar: false,
        horizontal_fov_degrees: re_scene::CAMERA_HORIZONTAL_FOV_DEGREES,
    };
    let wall = crate::WorldCollisionMesh::from_indexed_vertices(
        &[
            [50.0, -20.0, -20.0],
            [50.0, 20.0, -20.0],
            [50.0, -20.0, 20.0],
        ],
        &[0, 1, 2],
    );
    let empty = crate::WorldCollisionMesh::from_indexed_vertices(&[], &[]);

    assert!(!world_position_visible_from_camera(
        &camera,
        &wall,
        [100.0, 0.0, 0.0],
    ));
    assert!(world_position_visible_from_camera(
        &camera,
        &empty,
        [100.0, 0.0, 0.0],
    ));
}

#[test]
pub(crate) fn rollover_default_action_matches_prop_and_actor_cases() {
    let mut world_state = crate::RuntimeWorldState::default();
    for guid in [5, 20] {
        world_state.seed_actor_health_profile_bits(guid, 100.0f32.to_bits(), 100.0f32.to_bits());
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(
        5,
        ActorAiProfile {
            team: Some(7),
            ..test_actor_ai_profile()
        },
    );
    runtime.actor_ai_profiles.insert(
        20,
        ActorAiProfile {
            team: Some(7),
            ..test_actor_ai_profile()
        },
    );

    assert!(runtime.rollover_default_action_allowed(5, 30, THING_TYPE_PROP));
    runtime
        .world_state
        .seed_container_profile(31, 2, 100.0f32.to_bits());
    assert!(runtime.rollover_default_action_allowed(5, 31, THING_TYPE_CONTAINER));
    runtime.world_state.mark_container_opened(31);
    assert!(!runtime.rollover_default_action_allowed(5, 31, THING_TYPE_CONTAINER));
    assert!(!runtime.rollover_default_action_allowed(5, 20, THING_TYPE_ACTOR));
    runtime
        .world_state
        .actors
        .get_mut(&20)
        .expect("actor")
        .flags |= THING_AF_TALKTO;
    assert!(runtime.rollover_default_action_allowed(5, 20, THING_TYPE_ACTOR));
    runtime
        .world_state
        .actors
        .get_mut(&20)
        .expect("actor")
        .flags = THING_AF_STAKED;
    assert!(runtime.rollover_default_action_allowed(5, 20, THING_TYPE_ACTOR));

    runtime
        .world_state
        .actors
        .get_mut(&20)
        .expect("actor")
        .flags = 0;
    runtime
        .world_state
        .actors
        .get_mut(&20)
        .expect("actor")
        .health_bits = 0.0f32.to_bits();
    runtime
        .actor_ai_profiles
        .get_mut(&20)
        .expect("profile")
        .team = Some(8);
    assert!(runtime.rollover_default_action_allowed(5, 20, THING_TYPE_ACTOR));
    runtime
        .world_state
        .actors
        .get_mut(&20)
        .expect("actor")
        .flags = THING_AF_DEAD;
    assert!(!runtime.rollover_default_action_allowed(5, 20, THING_TYPE_ACTOR));
}

#[test]
pub(crate) fn rollover_highlight_colour_follows_the_default_action() {
    let mut world_state = crate::RuntimeWorldState::default();
    for guid in [5, 20] {
        world_state.seed_actor_health_profile_bits(guid, 100.0f32.to_bits(), 100.0f32.to_bits());
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    for (guid, team) in [(5, 7), (20, 8)] {
        runtime.actor_ai_profiles.insert(
            guid,
            ActorAiProfile {
                team: Some(team),
                ..test_actor_ai_profile()
            },
        );
    }
    let action = |runtime: &GameRuntime, guid, game_type| {
        rollover_highlight_rgb(
            runtime.rollover_default_action(5, guid, game_type),
            game_type,
        )
    };

    assert_eq!(action(&runtime, 20, THING_TYPE_ACTOR), [0x60, 0x00, 0x00]);
    assert_eq!(action(&runtime, 30, THING_TYPE_ITEM), [0x00, 0x50, 0x50]);
    assert_eq!(action(&runtime, 30, THING_TYPE_PROP), [0x50, 0x50, 0x00]);
    runtime
        .world_state
        .seed_container_profile(31, 0, 100.0f32.to_bits());
    assert_eq!(
        action(&runtime, 31, THING_TYPE_CONTAINER),
        [0x50, 0x50, 0x00]
    );
    runtime
        .world_state
        .seed_container_profile(31, 2, 100.0f32.to_bits());
    assert_eq!(
        action(&runtime, 31, THING_TYPE_CONTAINER),
        [0x60, 0x00, 0x00]
    );
    runtime
        .world_state
        .actors
        .get_mut(&20)
        .expect("actor")
        .flags = THING_AF_TALKTO;
    assert_eq!(action(&runtime, 20, THING_TYPE_ACTOR), [0x00, 0x00, 0x50]);
    runtime
        .world_state
        .actors
        .get_mut(&20)
        .expect("actor")
        .flags = THING_AF_NEUTRAL;
    assert_eq!(action(&runtime, 20, THING_TYPE_ACTOR), [0x10, 0x40, 0x40]);
}

#[test]
pub(crate) fn click_reaches_a_thing_with_a_shape_only_through_that_shape() {
    let mut world_state = crate::RuntimeWorldState::default();
    for guid in [5, 20] {
        world_state.seed_actor_health_profile_bits(guid, 100.0f32.to_bits(), 100.0f32.to_bits());
    }
    world_state.seed_thing_collision_profile(
        20,
        THING_COLLIDE_CYL,
        20.0f32.to_bits(),
        60.0f32.to_bits(),
    );
    world_state
        .things
        .get_mut(&20)
        .expect("thing")
        .position_bits = Some([0.0f32, 0.0, 0.0].map(f32::to_bits));
    let mut runtime = GameRuntime::from_world_state(world_state);
    for (guid, team) in [(5, 7), (20, 8)] {
        runtime.actor_ai_profiles.insert(
            guid,
            ActorAiProfile {
                team: Some(team),
                ..test_actor_ai_profile()
            },
        );
    }
    let ray = |x: f32| ScreenRay {
        origin: glam::Vec3::new(x, -200.0, 30.0),
        direction: glam::Vec3::Y,
        max_distance: 1000.0,
    };

    assert!(!runtime.screen_ray_misses_thing(ray(0.0), 20));
    assert!(runtime.screen_ray_misses_thing(ray(40.0), 20));
    runtime
        .world_state
        .things
        .get_mut(&20)
        .expect("thing")
        .collide_type = THING_COLLIDE_NONE;
    assert!(runtime.screen_ray_misses_thing(ray(0.0), 20));

    assert!(matches!(
        runtime.click_target_for_thing(20, [0.0, -100.0, 0.0]),
        Some(ClickTarget::Attack(target)) if target.actor_guid == 20
    ));
}

#[test]
pub(crate) fn walker_is_stopped_by_a_box_shaped_thing_and_cannot_be_sent_into_it() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_thing_collision_profile(
        5,
        THING_COLLIDE_CYL,
        16.0f32.to_bits(),
        72.0f32.to_bits(),
    );
    // A bed: a box 136 wide and 184 long, turned half round.
    world_state.seed_thing_collision_profile(
        30,
        THING_COLLIDE_BBOX,
        82.0f32.to_bits(),
        56.0f32.to_bits(),
    );
    let bed = world_state.things.get_mut(&30).expect("bed");
    bed.position_bits = Some([0.0f32, 164.0, 0.0].map(f32::to_bits));
    bed.orientation_bits = Some([0.0f32, 0.0, 180.0].map(f32::to_bits));
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(30, THING_TYPE_PROP);
    runtime.thing_render_bounds.insert(
        30,
        TriggerBounds {
            min: [-68.0, -92.0, -3.0],
            max: [68.0, 92.0, 42.0],
        },
    );

    // Walking up to the bed's foot stops where the walker would touch it.
    assert_eq!(
        runtime.walker_step_blocker(5, [0.0, 40.0, 0.0], [0.0, 60.0, 0.0]),
        Some(30)
    );
    assert_eq!(
        runtime.walker_step_blocker(5, [0.0, 30.0, 0.0], [0.0, 50.0, 0.0]),
        None
    );
    // Stepping away from it is never stopped by it.
    assert_eq!(
        runtime.walker_step_blocker(5, [0.0, 60.0, 0.0], [0.0, 40.0, 0.0]),
        None
    );
    // The floor beside the bed, close enough to stand in it, is refused; farther off is not.
    assert!(runtime.walk_destination_taken(5, [80.0, 164.0, 0.0]));
    assert!(!runtime.walk_destination_taken(5, [100.0, 164.0, 0.0]));

    // An item in the way does not stop a walker, but nobody may be sent to stand in it.
    runtime.thing_game_types.insert(30, THING_TYPE_ITEM);
    assert_eq!(
        runtime.walker_step_blocker(5, [0.0, 40.0, 0.0], [0.0, 60.0, 0.0]),
        None
    );
    assert!(runtime.walk_destination_taken(5, [80.0, 164.0, 0.0]));

    // Nor does a thing set not to collide.
    runtime.thing_game_types.insert(30, THING_TYPE_PROP);
    runtime.world_state.things.get_mut(&30).expect("bed").flags |= THING_FLAG_DISABLECOLLIDE;
    assert_eq!(
        runtime.walker_step_blocker(5, [0.0, 40.0, 0.0], [0.0, 60.0, 0.0]),
        None
    );
    assert!(!runtime.walk_destination_taken(5, [80.0, 164.0, 0.0]));

    // Nor one whose shape was taken from it, as actors hidden until their scene are.
    let bed = runtime.world_state.things.get_mut(&30).expect("bed");
    bed.flags &= !THING_FLAG_DISABLECOLLIDE;
    bed.collide_type = THING_COLLIDE_NONE;
    assert_eq!(
        runtime.walker_step_blocker(5, [0.0, 40.0, 0.0], [0.0, 60.0, 0.0]),
        None
    );
    assert!(!runtime.walk_destination_taken(5, [80.0, 164.0, 0.0]));

    // A walker coming at the bed's corner glances off it; one coming straight at it does not.
    let bed = runtime.world_state.things.get_mut(&30).expect("bed");
    bed.collide_type = THING_COLLIDE_BBOX;
    assert_eq!(
        runtime.walker_step_blocker(5, [40.0, 50.0, 0.0], [40.0, 60.0, 0.0]),
        Some(30)
    );
    let glanced = runtime
        .walker_glance_off(5, [40.0, 50.0, 0.0], [0.0, 1.0, 0.0], 10.0, 30)
        .expect("glances off the corner");
    assert!(glanced[0] > 45.0 && glanced[1] > 50.0 && glanced[1] < 60.0);
    assert!(
        runtime
            .walker_glance_off(5, [0.0, 50.0, 0.0], [0.0, 1.0, 0.0], 10.0, 30)
            .is_none()
    );

    // Stuck straight in front of it, the walker finds a clear spot to one side.
    for _ in 0..8 {
        let aside = runtime
            .walker_step_aside(5, [0.0, 50.0, 0.0], [0.0, 1.0, 0.0], Some)
            .expect("a spot beside the way");
        let distance = (aside[0].powi(2) + (aside[1] - 50.0).powi(2)).sqrt();
        assert!(
            [50.0, 70.0, 100.0]
                .iter()
                .any(|d| (distance - d).abs() < 0.01)
        );
        assert!(aside[0].abs() > 40.0 && aside[1] < 50.0);
        assert!(!runtime.walk_destination_taken(5, aside));
    }
    // With nowhere to go on the level, there is none.
    assert!(
        runtime
            .walker_step_aside(5, [0.0, 50.0, 0.0], [0.0, 1.0, 0.0], |_| None)
            .is_none()
    );
}

#[test]
pub(crate) fn an_item_picked_up_is_no_longer_pointed_at() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_thing_kind(30, crate::RuntimeThingKind::Item);
    let mut runtime = GameRuntime::from_world_state(world_state);
    let none = BTreeSet::new();
    let pointed_at = |runtime: &GameRuntime| {
        runtime.rollover_candidate_allowed(5, 30, THING_TYPE_ITEM, 0, 0.0, &none, &none)
    };
    assert!(pointed_at(&runtime));
    runtime.world_state.things.get_mut(&30).unwrap().in_world = false;
    assert!(!pointed_at(&runtime));
}

#[test]
pub(crate) fn rollover_candidate_respects_highlight_secret_and_start_hidden_flags() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 30,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let empty = BTreeSet::new();

    assert!(runtime.rollover_candidate_allowed(
        5,
        30,
        THING_TYPE_PROP,
        DISCIPLINE_TARGET_AREA,
        0.0,
        &empty,
        &empty,
    ));
    runtime
        .world_state
        .seed_thing_render_flags(30, THING_RENDERFLAG_DONTRENDER);
    assert!(!runtime.rollover_candidate_allowed(
        5,
        30,
        THING_TYPE_PROP,
        DISCIPLINE_TARGET_AREA,
        0.0,
        &empty,
        &empty,
    ));
    runtime.world_state.seed_thing_render_flags(30, 0);
    runtime
        .world_state
        .seed_thing_flags(30, THING_FLAG_NOHIGHLIGHT);
    assert!(!runtime.rollover_candidate_allowed(
        5,
        30,
        THING_TYPE_PROP,
        DISCIPLINE_TARGET_AREA,
        0.0,
        &empty,
        &empty,
    ));
    runtime.world_state.seed_thing_flags(30, THING_FLAG_SECRET);
    assert!(!runtime.rollover_candidate_allowed(
        5,
        30,
        THING_TYPE_PROP,
        DISCIPLINE_TARGET_AREA,
        0.0,
        &empty,
        &empty,
    ));
    runtime.world_state.seed_thing_flags(30, 0);
    runtime
        .world_state
        .actors
        .get_mut(&20)
        .expect("actor")
        .flags |= THING_AF_TALKTO | THING_AF_STARTHIDDEN;
    assert!(!runtime.rollover_candidate_allowed(
        5,
        20,
        THING_TYPE_ACTOR,
        DISCIPLINE_TARGET_AREA,
        0.0,
        &empty,
        &empty,
    ));
}

#[test]
pub(crate) fn thing_set_alpha_becomes_ordered_model_alpha_render_update() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let update = runtime.render_update_for_world_command(
        0,
        &crate::RuntimeWorldCommand::ThingSetAlpha {
            thing_guid: 22,
            alpha_bits: 0.25f32.to_bits(),
            ramp_time_bits: 2000.0f32.to_bits(),
        },
    );

    assert_eq!(
        update,
        Some(ScriptRenderUpdate::ModelAlpha {
            thing_guid: 22,
            alpha_bits: 0.25f32.to_bits(),
            ramp_time_bits: 2000.0f32.to_bits(),
        })
    );
}

#[test]
pub(crate) fn thing_play_motion_set_mode_becomes_guid_model_motion_update() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    assert_eq!(
        runtime.render_update_for_world_command(
            0,
            &crate::RuntimeWorldCommand::ThingPlayMotionSetMode {
                thing_guid: 22,
                motion_set_mode: 17,
                motion: true,
                speed_bits: 1.25f32.to_bits(),
            },
        ),
        Some(ScriptRenderUpdate::ModelMotionSetMode {
            thing_guid: 22,
            motion_set_mode: 17,
            motion: true,
            speed_bits: 1.25f32.to_bits(),
        })
    );
}

#[test]
pub(crate) fn thing_set_model_becomes_ordered_model_replace_update() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    assert_eq!(
        runtime.render_update_for_world_command(
            3,
            &crate::RuntimeWorldCommand::ThingSetModel {
                thing_guid: 22,
                model_name: Some(77),
            },
        ),
        Some(ScriptRenderUpdate::ModelSet {
            source_session_index: 3,
            thing_guid: 22,
            model_name: Some(77),
            loaded: false,
        })
    );
}

#[test]
pub(crate) fn actor_shape_shift_becomes_stateful_render_overlay_updates() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    assert_eq!(
        runtime.render_update_for_world_command(
            6,
            &crate::RuntimeWorldCommand::ActorShapeShift {
                actor_guid: 22,
                template_name: Some(101),
                flags: 0x0b,
                original_template_name: Some(77),
            },
        ),
        Some(ScriptRenderUpdate::ActorShapeShiftSet {
            source_session_index: 6,
            actor_guid: 22,
            template_name: Some(101),
            flags: 0x0b,
        })
    );
    assert_eq!(
        runtime.render_update_for_world_command(
            6,
            &crate::RuntimeWorldCommand::ActorEndShapeShift {
                actor_guid: 22,
                old_template_name: Some(101),
                restored_template_name: Some(77),
            },
        ),
        Some(ScriptRenderUpdate::ActorShapeShiftClear { actor_guid: 22 })
    );
}

#[test]
pub(crate) fn thing_attach_routes_child_to_receiver_parent() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    assert_eq!(
        runtime.render_update_for_world_command(
            0,
            &crate::RuntimeWorldCommand::ThingAttach {
                thing_guid: 10,
                attach_guid: 20,
                attach_bone: 7,
                offset_array: None,
                offset_bits: Some([1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()]),
                flags: 1,
            },
        ),
        Some(ScriptRenderUpdate::ParticleAttached {
            child_guid: 20,
            parent_guid: 10,
            attach_bone: 7,
            offset_bits: Some([1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()]),
            flags: 1,
        })
    );
}

#[test]
pub(crate) fn dynamic_move_to_frame_emits_guid_model_transform_without_authored_index() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let key = (0, 22u32);
    runtime.render_positions.insert(key, [0.0, 0.0, 0.0]);
    runtime.render_orientations.insert(key, [0.0, 0.0, 0.0]);
    runtime.frame_animations.insert(
        key,
        ScriptFrameAnimation {
            thing_index: None,
            thing_handle: 22,
            frame_num: 1,
            from: [0.0, 0.0, 0.0],
            to: [10.0, 0.0, 0.0],
            from_orientation: [0.0, 0.0, 0.0],
            rotation_degrees: [0.0, 0.0, 90.0],
            duration_ms: 1000.0,
            started_at: Instant::now() - Duration::from_millis(500),
            last_progress: 0.0,
        },
    );

    let (updates, _) = runtime.advance_frame_animations(Instant::now());
    assert!(updates.iter().any(|update| matches!(
        update,
        ScriptRenderUpdate::DynamicModelSetPosition { thing_guid: 22, to }
            if to[0] > 4.0 && to[0] < 6.0
    )));
    assert!(updates.iter().any(|update| matches!(
        update,
        ScriptRenderUpdate::DynamicModelSetOrientation { thing_guid: 22, to }
            if to[2] > 40.0 && to[2] < 50.0
    )));
}

#[test]
pub(crate) fn dynamic_look_at_thing_emits_guid_orientation_without_authored_index() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(22, crate::RuntimeThingKind::Prop);
    world.seed_thing_kind(33, crate::RuntimeThingKind::Prop);
    world.apply_command(&crate::RuntimeWorldCommand::ThingSetPosition {
        thing_guid: 22,
        position_array: None,
        position_bits: Some([0.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()]),
    });
    world.apply_command(&crate::RuntimeWorldCommand::ThingSetPosition {
        thing_guid: 33,
        position_array: None,
        position_bits: Some([10.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()]),
    });
    let mut runtime = GameRuntime::from_world_state(world);

    let update = runtime.look_at_thing_render_update(22, 33);
    assert!(matches!(
        update,
        Some(ScriptRenderUpdate::DynamicModelSetOrientation { thing_guid: 22, to })
            if to.iter().all(|value| value.is_finite())
    ));
}

#[test]
pub(crate) fn thing_set_scale_becomes_ordered_model_scale_render_update_for_scalar_and_vector() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let scalar = runtime.render_update_for_world_command(
        0,
        &crate::RuntimeWorldCommand::ThingSetScale {
            thing_guid: 22,
            scale_bits: Some(2.5f32.to_bits()),
            scale_array: None,
            scale_vector_bits: None,
            ramp_time_bits: 1.5f32.to_bits(),
        },
    );
    assert_eq!(
        scalar,
        Some(ScriptRenderUpdate::ModelScale {
            thing_guid: 22,
            command: crate::RuntimeScaleState {
                scale_bits: Some(2.5f32.to_bits()),
                scale_array: None,
                scale_vector_bits: None,
                ramp_time_bits: 1.5f32.to_bits(),
            },
        })
    );

    let vector_bits = [0.5f32.to_bits(), 2.0f32.to_bits(), 4.0f32.to_bits()];
    let vector = runtime.render_update_for_world_command(
        0,
        &crate::RuntimeWorldCommand::ThingSetScale {
            thing_guid: 22,
            scale_bits: None,
            scale_array: Some(99),
            scale_vector_bits: Some(vector_bits),
            ramp_time_bits: 3.0f32.to_bits(),
        },
    );
    assert_eq!(
        vector,
        Some(ScriptRenderUpdate::ModelScale {
            thing_guid: 22,
            command: crate::RuntimeScaleState {
                scale_bits: None,
                scale_array: Some(99),
                scale_vector_bits: Some(vector_bits),
                ramp_time_bits: 3.0f32.to_bits(),
            },
        })
    );
}

#[test]
pub(crate) fn viewer_visibility_matches_sense_hide_fade_steps() {
    assert_eq!(viewer_visibility_scale(0, 0, false), Some(1.0));
    assert_eq!(viewer_visibility_scale(0, 4, false), None);
    assert_eq!(viewer_visibility_scale(4, 4, false), Some(0.3));
    assert_eq!(viewer_visibility_scale(5, 4, false), Some(0.5));
    assert_eq!(viewer_visibility_scale(6, 4, false), Some(1.0));
    assert_eq!(viewer_visibility_scale(0, 4, true), Some(0.5));
    assert_eq!(viewer_visibility_scale(0, 0, true), Some(1.0));
}

#[test]
pub(crate) fn proximity_scan_uses_guid_stagger_and_authored_radius() {
    assert!(proximity_scan_due(17, 15));
    assert!(!proximity_scan_due(17, 14));

    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(17, crate::RuntimeThingKind::Prop);
    world.seed_thing_collision_profile(
        17,
        THING_COLLIDE_SPHERE,
        1.0f32.to_bits(),
        0.0f32.to_bits(),
    );
    world.seed_thing_kind(23, crate::RuntimeThingKind::Actor);
    world.seed_thing_collision_profile(
        23,
        THING_COLLIDE_SPHERE,
        5.0f32.to_bits(),
        0.0f32.to_bits(),
    );
    let mut runtime = GameRuntime::from_world_state(world);
    runtime
        .thing_proximity_radius_bits
        .insert(17, 10.0f32.to_bits());

    assert!(runtime.proximity_query_overlaps_thing(17, [0.0, 0.0, 0.0], 23, [14.0, 0.0, 0.0],));
    runtime
        .world_state
        .seed_thing_flags(23, THING_FLAG_DISABLECOLLIDE);
    assert!(!runtime.proximity_query_overlaps_thing(17, [0.0, 0.0, 0.0], 23, [14.0, 0.0, 0.0],));
}

#[test]
pub(crate) fn a_walker_meets_a_ball_as_an_upright_drum() {
    let mut world = crate::RuntimeWorldState::default();
    for (guid, kind, height) in [
        (5, THING_COLLIDE_CYL, 50.0f32),
        (6, THING_COLLIDE_SPHERE, 0.0),
        (7, THING_COLLIDE_SPHERE, 0.0),
    ] {
        world.seed_thing_kind(guid, crate::RuntimeThingKind::Prop);
        world.seed_thing_collision_profile(guid, kind, 10.0f32.to_bits(), height.to_bits());
    }
    let runtime = GameRuntime::from_world_state(world);
    let touches = |walker, at| runtime.walker_touches_thing_at(walker, [0.0; 3], 7, at);
    // Beside the walker's very top the ball still counts at its full width.
    assert!(touches(5, [19.0, 0.0, 59.0]));
    assert!(!touches(5, [19.0, 0.0, 61.0]));
    assert!(touches(5, [19.0, 0.0, -9.0]));
    assert!(!touches(5, [21.0, 0.0, 20.0]));
    // Two balls meet as balls.
    assert!(touches(6, [0.0, 0.0, 19.0]));
    assert!(!touches(6, [15.0, 0.0, 15.0]));
}

#[test]
pub(crate) fn proximity_cylinder_query_uses_bbox_sat() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(32, crate::RuntimeThingKind::Prop);
    world.seed_thing_collision_profile(32, THING_COLLIDE_CYL, 2.0f32.to_bits(), 10.0f32.to_bits());
    world.seed_thing_kind(48, crate::RuntimeThingKind::Prop);
    world.seed_thing_collision_profile(48, THING_COLLIDE_BBOX, 0, 0);
    let mut runtime = GameRuntime::from_world_state(world);
    runtime
        .thing_proximity_radius_bits
        .insert(32, 2.0f32.to_bits());
    runtime.thing_render_bounds.insert(
        48,
        TriggerBounds {
            min: [-1.0, -4.0, -2.0],
            max: [1.0, 4.0, 2.0],
        },
    );

    assert!(runtime.proximity_query_overlaps_thing(32, [0.0, 0.0, 0.0], 48, [2.5, 0.0, 5.0],));
    assert!(!runtime.proximity_query_overlaps_thing(32, [0.0, 0.0, 0.0], 48, [5.5, 0.0, 5.0],));
}

#[test]
pub(crate) fn actor_action_permission_blocks_secondary_action_lock_flag() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    world.apply_command(&crate::RuntimeWorldCommand::ActorSetFlags {
        actor_guid: 20,
        old_flags: 0,
        new_flags: COMBAT_ACTOR_ACTION_LOCKED_FLAG2,
        changed_flags: COMBAT_ACTOR_ACTION_LOCKED_FLAG2,
        flags2: true,
    });
    let runtime = GameRuntime::from_world_state(world);

    assert_eq!(
        runtime.actor_action_permission(20),
        ActorActionPermission::Blocked
    );
}

#[test]
pub(crate) fn a_follow_up_blow_lands_through_the_recovery_its_attack_began() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    world.seed_actor_health_profile_bits(21, 100.0f32.to_bits(), 100.0f32.to_bits());
    world.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 20,
        target_guid: 21,
    });
    let mut runtime = GameRuntime::from_world_state(world);
    runtime.sync_actor_action_recovery_deadlines(BTreeMap::from([(
        20,
        Instant::now() + Duration::from_secs(1),
    )]));
    let actor = runtime.world_state.actor(20).expect("actor").clone();

    assert!(!runtime.actor_can_attack_from_script_target(&actor));
    assert!(runtime.actor_can_land_blow(&actor));
}

#[test]
pub(crate) fn actor_action_permission_blocks_active_action_recovery_snapshot() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world);

    runtime.sync_actor_action_recovery_deadlines(BTreeMap::from([(
        20,
        Instant::now() + Duration::from_secs(1),
    )]));
    assert_eq!(
        runtime.actor_action_permission(20),
        ActorActionPermission::Blocked
    );

    runtime.sync_actor_action_recovery_deadlines(BTreeMap::new());
    assert_eq!(
        runtime.actor_action_permission(20),
        ActorActionPermission::Allowed
    );
}

#[test]
pub(crate) fn active_movement_tracks_runtime_move_sources() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world_state);
    assert!(!runtime.actor_has_active_movement(5));

    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorSendToPos {
            actor_guid: 5,
            position_array: Some(10),
            position_bits: Some([10.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()]),
            speed_bits: 100.0f32.to_bits(),
        });
    assert!(runtime.actor_has_active_movement(5));
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorStopAction { actor_guid: 5 });
    assert!(!runtime.actor_has_active_movement(5));
    assert_eq!(
        runtime.actor_action_permission(5),
        ActorActionPermission::Allowed
    );

    runtime.npc_chase_locomotion.insert(5);
    assert!(runtime.actor_has_active_movement(5));
    runtime.npc_chase_locomotion.clear();

    for source in 0..6 {
        match source {
            0 => runtime.party_follow_locomotion.insert(5),
            1 => runtime.pet_locomotion.insert(5),
            2 => runtime.dazed_locomotion.insert(5),
            3 => runtime.pedwander_locomotion.insert(5),
            4 => runtime.pedfly_locomotion.insert(5),
            _ => runtime.afraid_locomotion.insert(5),
        };
        assert!(runtime.actor_has_active_movement(5));
        runtime.party_follow_locomotion.clear();
        runtime.pet_locomotion.clear();
        runtime.dazed_locomotion.clear();
        runtime.pedwander_locomotion.clear();
        runtime.pedfly_locomotion.clear();
        runtime.afraid_locomotion.clear();
    }

    assert!(runtime.play_actor_motion_set_mode(5, MOTION_WALK, true, 1.0));
    assert!(runtime.actor_has_active_movement(5));
    assert!(runtime.play_actor_motion_set_mode(5, MOTION_SWORDSLASH, true, 1.0));
    assert!(!runtime.actor_has_active_movement(5));
}

#[test]
pub(crate) fn move_speed_threshold_selects_limp_motion() {
    assert_eq!(walk_motion_mode(1.0), MOTION_WALK);
    assert_eq!(walk_motion_mode(0.800_001), MOTION_WALK);
    assert_eq!(walk_motion_mode(0.8), MOTION_LIMP);
    assert_eq!(walk_motion_mode(0.5), MOTION_LIMP);
    assert_eq!(walk_motion_mode(f32::NAN), MOTION_WALK);
}

#[test]
pub(crate) fn limp_motion_counts_as_active_locomotion_and_returns_to_stand() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world_state);
    assert!(runtime.play_actor_motion_set_mode(5, MOTION_LIMP, true, 1.0));
    assert!(runtime.actor_has_active_movement(5));

    let updates = runtime.sync_chase_locomotion(&BTreeSet::from([5]), &BTreeSet::new());
    assert_eq!(
        updates,
        vec![ActorMotionUpdate {
            actor_guid: 5,
            motion_mode: MOTION_STAND,
            speed: 1.0,
        }]
    );
}

#[test]
pub(crate) fn variable_locomotion_sync_distinguishes_walk_and_run_orders() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    let moving = BTreeSet::from([5, 7]);
    let running = BTreeSet::from([7]);

    let updates = runtime.sync_npc_chase_locomotion(&BTreeSet::new(), &moving, &running);

    assert!(updates.contains(&ActorMotionUpdate {
        actor_guid: 5,
        motion_mode: MOTION_WALK,
        speed: 1.0,
    }));
    assert!(updates.contains(&ActorMotionUpdate {
        actor_guid: 7,
        motion_mode: MOTION_RUN,
        speed: 1.0,
    }));
}

#[test]
pub(crate) fn actor_send_to_pos_animation_updates_position_and_arrives() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSendToPos {
        actor_guid: 5,
        position_array: Some(10),
        position_bits: Some([10.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()]),
        speed_bits: 100.0f32.to_bits(),
    });
    let key = (0, 5);
    let now = Instant::now();
    let mut runtime = GameRuntime {
        sessions: Vec::new(),
        world_state,
        read_text_catalog: BTreeMap::new(),
        conversation_catalog: BTreeMap::new(),
        conversation_voice_duration_ms: BTreeMap::new(),
        conversation_voice_subtitles: BTreeMap::new(),
        conversation_actor_cast_names: BTreeMap::new(),
        live_conversations: Vec::new(),
        conversation_weapon_redraws: Vec::new(),
        world_move_stop_pending: false,
        started_at: now,
        time_before_scene_ms: 0,
        console_switches: Default::default(),
        dynamic_things: Default::default(),
        unresolved_scripts: Default::default(),
        saved_spawns: Default::default(),
        initial_render_updates: Vec::new(),
        saved_poses: Vec::new(),
        held_poses: BTreeMap::new(),
        first_places: BTreeMap::new(),
        scene_places: BTreeMap::new(),
        homeward: BTreeSet::new(),
        errands: BTreeMap::new(),
        carried_looks: BTreeMap::new(),
        initial_events: Vec::new(),
        render_positions: BTreeMap::from([(key, [0.0, 0.0, 0.0])]),
        render_orientations: BTreeMap::new(),
        pending_move_near: BTreeMap::new(),
        scene_treasure_classes: BTreeMap::new(),
        actor_render_bounds: BTreeMap::new(),
        thing_render_bounds: BTreeMap::new(),
        thing_proximity_radius_bits: BTreeMap::new(),
        thing_game_types: BTreeMap::new(),
        player_clan_definitions: BTreeMap::new(),
        discipline_group_order: Vec::new(),
        discipline_group_definitions: BTreeMap::new(),
        item_rollover_refresh_generation: BTreeMap::new(),
        actor_weapon_templates: BTreeMap::new(),
        actor_shape_shift_weapon_templates: BTreeMap::new(),
        thrown_weapon_items: BTreeMap::new(),
        actor_ai_profiles: BTreeMap::new(),
        actor_staked_at: BTreeMap::new(),
        actor_action_recovery_deadlines: BTreeMap::new(),
        actor_effect_action_disabled: BTreeSet::new(),
        feed_bites: BTreeMap::new(),
        feed_chasers: BTreeSet::new(),
        feed_chase_locomotion: BTreeSet::new(),
        humanity_losses: Vec::new(),
        actor_moments: Vec::new(),
        unsettled_hurts: Vec::new(),
        actor_healings: Vec::new(),
        watched_stats: BTreeMap::new(),
        actor_awakened: BTreeSet::new(),
        arrivals_settled: false,
        interest_points: Vec::new(),
        weapon_combat_stats: BTreeMap::new(),
        weapon_attack_ammo_current: BTreeMap::new(),
        weapon_active_attack_modes: BTreeMap::new(),
        pivot_animations: BTreeMap::new(),
        frame_animations: BTreeMap::new(),
        paths: BTreeMap::new(),
        actor_nav_paths: BTreeMap::new(),
        actor_walk_hindrances: BTreeMap::new(),
        actor_walk_facings: BTreeMap::new(),
        actor_next_search_at: BTreeMap::new(),
        actor_next_frenzied_at: BTreeMap::new(),
        actor_next_mesmerized_at: BTreeMap::new(),
        actor_mesmerized_destinations: BTreeMap::new(),
        mesmerized_locomotion: BTreeSet::new(),
        actor_dazed_destinations: BTreeMap::new(),
        actor_next_dazed_at: BTreeMap::new(),
        actor_next_majesty_at: BTreeMap::new(),
        actor_majesty_effects: BTreeMap::new(),
        actor_possessing_effects: BTreeMap::new(),
        actor_pet_effects: BTreeMap::new(),
        actor_pet_master_guids: BTreeMap::new(),
        actor_pet_master_slots: BTreeMap::new(),
        actor_pet_linked_flags: BTreeSet::new(),
        actor_pet_destinations: BTreeMap::new(),
        actor_next_pet_at: BTreeMap::new(),
        actor_party_follow_destinations: BTreeMap::new(),
        actor_next_party_follow_at: BTreeMap::new(),
        actor_party_avoid_guid: BTreeMap::new(),
        actor_party_skip_follow_once: BTreeSet::new(),
        actor_next_ai_support_at: BTreeMap::new(),
        actor_next_item_blood_at: BTreeMap::new(),
        companion_orders: CompanionOrders::default(),
        companion_next_thought_at: BTreeMap::new(),
        companions_out_of_ammo: BTreeMap::new(),
        shot_side_steps: BTreeMap::new(),
        actor_next_discipline_at: BTreeMap::new(),
        heard_attackers: Vec::new(),
        actor_wanted_until: BTreeMap::new(),
        actor_enemy_move_destinations: BTreeMap::new(),
        actor_next_enemy_move_at: BTreeMap::new(),
        actor_guard_return_mode: BTreeMap::new(),
        actor_guard_until: BTreeMap::new(),
        actor_next_guard_update_at: BTreeMap::new(),
        actor_guard_move_destinations: BTreeMap::new(),
        actor_next_guard_move_at: BTreeMap::new(),
        actor_guard_move_running: BTreeSet::new(),
        actor_afraid_previous_mode: BTreeMap::new(),
        actor_afraid_destinations: BTreeMap::new(),
        actor_next_afraid_at: BTreeMap::new(),
        actor_next_afraid_alert_at: BTreeMap::new(),
        actor_next_afraid_foley_at: BTreeMap::new(),
        actor_next_possessing_at: BTreeMap::new(),
        actor_pedwander_destinations: BTreeMap::new(),
        actor_next_pedwander_at: BTreeMap::new(),
        actor_pedfly_destinations: BTreeMap::new(),
        actor_next_pedfly_at: BTreeMap::new(),
        body_fade_times: BTreeMap::new(),
        fading_things: Vec::new(),
        actor_attack_approach_running: BTreeMap::new(),
        npc_chase_locomotion: BTreeSet::new(),
        party_chase_locomotion: BTreeSet::new(),
        party_follow_locomotion: BTreeSet::new(),
        pet_locomotion: BTreeSet::new(),
        afraid_locomotion: BTreeSet::new(),
        dazed_locomotion: BTreeSet::new(),
        pedwander_locomotion: BTreeSet::new(),
        pedfly_locomotion: BTreeSet::new(),
        send_to_pos_locomotion: BTreeSet::new(),
        game_random: re_core::rng::SharedRandom::default(),
        actor_hurts: Vec::new(),
        actor_move_animations: BTreeMap::from([(
            key,
            ScriptActorWalk::new(
                2,
                5,
                5,
                [10.0, 0.0, 0.0],
                100.0,
                now - Duration::from_millis(100),
            ),
        )]),
        actor_effect_runtimes: BTreeMap::new(),
        actor_effect_script_instances: BTreeMap::new(),
        discipline_script_instances: BTreeMap::new(),
        region_triggers_inside: BTreeMap::new(),
        region_trigger_sectors: BTreeMap::new(),
        region_trigger_dirty_things: BTreeSet::new(),
        game_touch_frame_token: 0,
    };

    let walk_updates = runtime.sync_send_to_pos_locomotion();
    assert_eq!(
        walk_updates,
        vec![ActorMotionUpdate {
            actor_guid: 5,
            motion_mode: MOTION_WALK,
            speed: 1.0,
        }]
    );
    assert!(runtime.sync_send_to_pos_locomotion().is_empty());

    let (updates, arrivals) = runtime.advance_actor_move_animations(now, None);

    assert_eq!(
        runtime.sync_send_to_pos_locomotion(),
        vec![ActorMotionUpdate {
            actor_guid: 5,
            motion_mode: MOTION_STAND,
            speed: 1.0,
        }]
    );
    // The actor turns along its way first.
    assert!(matches!(
        updates[0],
        ScriptRenderUpdate::RotatePivot {
            pivot: [0.0, 0.0, 0.0],
            ..
        }
    ));
    assert_eq!(
        updates[1..],
        [ScriptRenderUpdate::Translate {
            thing_index: 2,
            thing_handle: 5,
            from: [0.0, 0.0, 0.0],
            to: [10.0, 0.0, 0.0],
        }]
    );
    assert_eq!(
        arrivals,
        vec![ScriptActorArrival {
            session_index: 0,
            thing_handle: 5,
        }]
    );
    assert_eq!(runtime.render_positions.get(&key), Some(&[10.0, 0.0, 0.0]));
    assert_eq!(
        runtime
            .world_state
            .things
            .get(&5)
            .and_then(|thing| thing.position_bits),
        Some([10.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()])
    );
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.send_to_pos),
        None
    );
}

#[test]
pub(crate) fn window_interactables_use_render_position_fallback() {
    let plan = CodexSceneScriptPlan {
        scene_name: "base_scene.nsd".to_owned(),
        thing_count: 1,
        script_bindings: vec![CodexSceneScriptBinding {
            scene_name: "base_scene.nsd".to_owned(),
            thing_index: 5,
            thing_handle: 6,
            class_name: "ClickExit".to_owned(),
            source: CodexSceneScriptSource::TemplateRecord,
            constructor_descriptor: None,
            constructor_args: Vec::new(),
            callbacks: vec![CodexSceneCallback {
                name: "clicked".to_owned(),
                descriptor: "(III)V".to_owned(),
                table_offset: 4,
            }],
        }],
        ..Default::default()
    };
    let mut fallback_positions = BTreeMap::new();
    fallback_positions.insert(105, [11.0, 22.0, 33.0]);

    let interactables = build_interactables_from_plan(
        0,
        "base_scene.nsd",
        100,
        &plan,
        &fallback_positions,
        &BTreeMap::new(),
        &BTreeMap::new(),
    );

    assert_eq!(interactables.len(), 1);
    assert_eq!(interactables[0].thing_index, 105);
    assert_eq!(interactables[0].position, [11.0, 22.0, 33.0]);
}

#[test]
pub(crate) fn actors_look_along_their_walk_like_the_player() {
    for direction in [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.6, -0.8]] {
        let to = [direction[0] * 50.0, direction[1] * 50.0, 0.0];
        let orientation = look_at_orientation_from_positions([0.0; 3], to).unwrap();
        let player_yaw = player_visual_yaw_degrees_from_forward([direction[0], direction[1], 0.0]);
        assert!((orientation[2] - player_yaw).abs() < 1e-4, "{direction:?}");
    }
}

fn use_test_interactable(thing_handle: u32, position: [f32; 3]) -> Interactable {
    Interactable {
        session_index: 0,
        scene_path: "test".to_owned(),
        thing_handle,
        thing_index: 0,
        class_names: Vec::new(),
        callbacks: BTreeSet::from(["clicked".to_owned()]),
        position,
        trigger_bounds: None,
        region_volume: None,
    }
}

fn use_test_runtime() -> GameRuntime {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_collision_profile(1, THING_COLLIDE_CYL, 20.0f32.to_bits(), 70.0f32.to_bits());
    world.seed_thing_collision_profile(2, THING_COLLIDE_CYL, 30.0f32.to_bits(), 50.0f32.to_bits());
    GameRuntime::from_world_state(world)
}

#[test]
pub(crate) fn use_reach_counts_from_the_shape_edges_across_the_floor() {
    let runtime = use_test_runtime();
    let chest = use_test_interactable(2, [200.0, 0.0, 0.0]);

    // 200 - 20 - 30 = 150 apart; reach is 75.
    assert!(!runtime.use_target_in_reach(1, [0.0, 0.0, 0.0], &chest));
    assert!(runtime.use_target_in_reach(1, [75.0, 0.0, 0.0], &chest));
    assert!(!runtime.use_target_in_reach(1, [74.0, 0.0, 0.0], &chest));
    // Height does not count, as long as the shapes share some.
    assert!(runtime.use_target_in_reach(1, [75.0, 0.0, 40.0], &chest));
    assert!(!runtime.use_target_in_reach(1, [75.0, 0.0, 60.0], &chest));
}

#[test]
pub(crate) fn use_approach_goes_to_the_floor_under_the_thing_or_before_it() {
    let runtime = use_test_runtime();
    let floor = crate::WorldCollisionMesh::from_indexed_vertices(
        &[
            [-100.0, -100.0, 0.0],
            [150.0, -100.0, 0.0],
            [-100.0, 100.0, 0.0],
            [150.0, 100.0, 0.0],
        ],
        &[0, 1, 2, 2, 1, 3],
    );

    let chest = use_test_interactable(2, [100.0, 0.0, 20.0]);
    assert_eq!(
        runtime.use_approach_point(1, [0.0, 0.0, 0.0], &chest, &floor),
        Some([100.0, 0.0, 0.0])
    );

    // A door in a wall at x = 170 with no floor under it: the player stands in front of
    // it, its radius back, then further.
    let door = use_test_interactable(2, [170.0, 0.0, 96.0]);
    assert_eq!(
        runtime.use_approach_point(1, [0.0, 0.0, 0.0], &door, &floor),
        Some([140.0, 0.0, 0.0])
    );
    let far_door = use_test_interactable(2, [200.0, 0.0, 96.0]);
    assert_eq!(
        runtime.use_approach_point(1, [0.0, 0.0, 0.0], &far_door, &floor),
        Some([105.0, 0.0, 0.0])
    );
    let lost_door = use_test_interactable(2, [400.0, 0.0, 96.0]);
    assert_eq!(
        runtime.use_approach_point(1, [0.0, 0.0, 0.0], &lost_door, &floor),
        None
    );
}

/// Two level floors side by side, 400 by 400 each, with no way from the one to the other.
fn two_floors() -> crate::WorldCollisionMesh {
    let floor = |x: f32| {
        [
            [x, 0.0, 0.0],
            [x + 400.0, 0.0, 0.0],
            [x + 400.0, 400.0, 0.0],
            [x, 400.0, 0.0],
        ]
    };
    let vertices = [floor(0.0), floor(400.0)].concat();
    let mut mesh = crate::WorldCollisionMesh::from_indexed_vertices(
        &vertices,
        &[0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7],
    );
    mesh.set_path_nodes(
        vec![Some(0), Some(0), Some(1), Some(1)],
        vec![re_formats::NilPathNode::default(); 2],
    );
    mesh
}

/// Actor 5 sent from (50, 200) to `to` at 100 units a second, with actor 6 at (200, 200).
fn sent_actor_runtime(to: [f32; 3], now: Instant) -> GameRuntime {
    let mut world = crate::RuntimeWorldState::default();
    for guid in [5, 6] {
        world.seed_thing_kind(guid, crate::RuntimeThingKind::Actor);
        world.seed_actor_health_profile_bits(guid, 100.0f32.to_bits(), 100.0f32.to_bits());
        world.seed_thing_collision_profile(
            guid,
            THING_COLLIDE_CYL,
            20.0f32.to_bits(),
            70.0f32.to_bits(),
        );
    }
    let mut runtime = GameRuntime::from_world_state(world);
    for guid in [5, 6] {
        runtime.thing_game_types.insert(guid, THING_TYPE_ACTOR);
    }
    runtime.seed_thing_position(5, [50.0, 200.0, 0.0]);
    runtime.seed_thing_position(6, [200.0, 200.0, 0.0]);
    runtime
        .actor_move_animations
        .insert((0, 5), ScriptActorWalk::new(2, 5, 5, to, 100.0, now));
    runtime
}

#[test]
fn an_actor_a_script_sends_stands_for_whoever_is_in_the_way_then_goes_round_them() {
    let start = Instant::now();
    let mesh = two_floors();
    let mut runtime = sent_actor_runtime([350.0, 200.0, 0.0], start);
    let mut stood = false;
    let arrived = (1..2000).any(|frame| {
        let now = start + Duration::from_millis(16 * frame);
        let (_, arrivals) = runtime.advance_actor_move_animations(now, Some(&mesh));
        stood |= runtime
            .sync_send_to_pos_locomotion()
            .iter()
            .any(|update| update.motion_mode == MOTION_STAND)
            && runtime.has_active_actor_move_animation(5);
        let at = runtime.thing_position(5).expect("the walker's place");
        let apart = (at[0] - 200.0).hypot(at[1] - 200.0);
        assert!(apart >= 39.0, "walked into the other at {at:?}");
        !arrivals.is_empty()
    });
    assert!(arrived && stood);
    assert_eq!(runtime.thing_position(5), Some([350.0, 200.0, 0.0]));
}

#[test]
fn an_actor_on_its_own_walk_goes_round_whoever_is_in_the_way() {
    let start = Instant::now();
    let mesh = two_floors();
    // Dead ahead of the walker, and a little to the side.
    for other in [[200.0, 200.0, 0.0], [200.0, 215.0, 0.0]] {
        let goal = [350.0, 200.0, 0.0];
        let mut runtime = sent_actor_runtime(goal, start);
        runtime.actor_move_animations.clear();
        runtime.seed_thing_position(6, other);
        let mut at = [50.0, 200.0, 0.0];
        let mut looked = Vec::new();
        let arrived = (1..2000).any(|frame| {
            let now = start + Duration::from_millis(16 * frame);
            let way = glam::Vec3::from_array(goal) - glam::Vec3::from_array(at);
            let ahead = glam::Vec3::from_array(at) + way.clamp_length_max(1.6);
            at = runtime.own_walk_step(5, at, ahead.to_array(), goal, &mesh, now);
            runtime.seed_thing_position(5, at);
            if let Some(orientation) = runtime.walk_orientation(5, at, goal) {
                runtime.seed_thing_orientation(5, orientation);
                if looked.last() != Some(&orientation[2]) {
                    looked.push(orientation[2]);
                }
            }
            let apart = (at[0] - other[0]).hypot(at[1] - other[1]);
            assert!(apart >= 39.0, "walked into the other at {at:?}");
            (at[0] - goal[0]).hypot(at[1] - goal[1]) < 0.5
        });
        assert!(arrived, "ended at {at:?}");
        assert!(runtime.actor_walk_hindrances.is_empty());
        // It looks where it is going, and does not turn while it slips past the other.
        let turns = if other[1] > 200.0 { 1 } else { 6 };
        assert!(looked.len() <= turns, "{looked:?}");
    }
}

#[test]
fn a_pedestrian_goes_all_the_way_before_it_picks_another_place() {
    let mut runtime = sent_actor_runtime([350.0, 200.0, 0.0], Instant::now());
    runtime.actor_move_animations.clear();
    runtime.dynamic_things.insert(5);
    runtime
        .world_state
        .seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    runtime
        .world_state
        .seed_actor_ai_mode(5, Some(AI_MODE_RAW_PEDWANDER));
    let mut profile = test_actor_ai_profile();
    profile.interest_num = 2;
    profile.wander_radius = 0.0;
    runtime.actor_ai_profiles.insert(5, profile);
    runtime.interest_points = vec![re_scene::RenderSceneInterestPointPlan {
        sector_index: 0,
        position: [0.0, 500.0, 0.0],
        interest_num: 2,
        field_04: 0,
        field_3c: 0,
        field_40: 0,
        field_44: 0,
    }];
    let goal = |runtime: &GameRuntime| runtime.actor_pedwander_destinations.get(&5).copied();

    // It thinks again while it walks, and keeps going where it was.
    runtime.advance_pedwander_locomotion(1.0 / 60.0, None);
    assert_eq!(goal(&runtime), Some([0.0, 500.0, 0.0]));
    runtime.interest_points[0].position = [500.0, 0.0, 0.0];
    runtime.actor_next_pedwander_at.clear();
    runtime.advance_pedwander_locomotion(1.0 / 60.0, None);
    assert!(runtime.actor_next_pedwander_at.contains_key(&5));
    assert_eq!(goal(&runtime), Some([0.0, 500.0, 0.0]));

    // Standing, it goes to the other place.
    runtime.halt_actor_walk(5);
    runtime.actor_next_pedwander_at.clear();
    runtime.advance_pedwander_locomotion(1.0 / 60.0, None);
    assert_eq!(goal(&runtime), Some([500.0, 0.0, 0.0]));
}

#[test]
fn a_player_is_in_the_way_where_they_have_walked_to() {
    let mut runtime = sent_actor_runtime([350.0, 200.0, 0.0], Instant::now());
    // Where the player came into the scene.
    runtime.render_positions.insert((0, 6), [900.0, 900.0, 0.0]);
    runtime.render_orientations.insert((0, 6), [0.0; 3]);
    let ahead = |runtime: &GameRuntime| {
        runtime.walker_step_blocker(5, [150.0, 200.0, 0.0], [165.0, 200.0, 0.0])
    };
    assert_eq!(ahead(&runtime), None);
    runtime.stand_driven_player_at(6, [200.0, 200.0, 0.0], 90.0);
    assert_eq!(ahead(&runtime), Some(6));
    assert_eq!(runtime.thing_position(6), Some([200.0, 200.0, 0.0]));
    assert_eq!(runtime.thing_orientation(6), Some([0.0, 0.0, 90.0]));
}

#[test]
fn nobody_is_sent_off_the_floor_or_into_somebody() {
    let mesh = two_floors();
    let runtime = sent_actor_runtime([350.0, 200.0, 0.0], Instant::now());
    let order = |goal| runtime.walk_order_goal(5, goal, Some(&mesh));
    assert_eq!(order([100.0, 200.0, 30.0]), Some([100.0, 200.0, 0.0]));
    assert_eq!(order([210.0, 200.0, 0.0]), None);
    assert_eq!(order([100.0, 500.0, 0.0]), None);
}

#[test]
fn an_actor_sent_where_no_way_leads_stays_and_never_arrives() {
    let start = Instant::now();
    let mut runtime = sent_actor_runtime([600.0, 200.0, 0.0], start);
    let (updates, arrivals) = runtime
        .advance_actor_move_animations(start + Duration::from_millis(16), Some(&two_floors()));
    assert!(updates.is_empty() && arrivals.is_empty());
    assert!(!runtime.has_active_actor_move_animation(5));
    assert_eq!(runtime.thing_position(5), Some([50.0, 200.0, 0.0]));
}

#[test]
fn a_walk_moves_the_model_on_from_where_another_move_left_it() {
    let now = Instant::now();
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    runtime.actor_move_animations.insert(
        (0, 5),
        ScriptActorWalk::new(
            2,
            5,
            5,
            [10.0, 0.0, 0.0],
            100.0,
            now - Duration::from_millis(100),
        ),
    );
    // A chase stepped the model on while the walk was under way.
    runtime.render_positions.insert((0, 5), [3.0, 4.0, 0.0]);

    let (updates, _) = runtime.advance_actor_move_animations(now, None);

    // The actor turns along its way first.
    assert!(matches!(
        updates[0],
        ScriptRenderUpdate::RotatePivot {
            pivot: [3.0, 4.0, 0.0],
            ..
        }
    ));
    assert_eq!(
        updates[1..],
        [ScriptRenderUpdate::Translate {
            thing_index: 2,
            thing_handle: 5,
            from: [3.0, 4.0, 0.0],
            to: [10.0, 0.0, 0.0],
        }]
    );
    assert_eq!(
        runtime.render_positions.get(&(0, 5)),
        Some(&[10.0, 0.0, 0.0])
    );
}

#[test]
fn a_scene_actor_already_on_its_mark_is_not_moved_or_turned_as_a_model_of_its_own() {
    assert_eq!(
        crate::sim::combat::unmoved_position_render_update(true, 63, [10.0, 0.0, 0.0]),
        None
    );
    assert_eq!(
        crate::sim::combat::unmoved_position_render_update(false, 1000001, [10.0, 0.0, 0.0]),
        Some(ScriptRenderUpdate::DynamicModelSetPosition {
            thing_guid: 1000001,
            to: [10.0, 0.0, 0.0],
        })
    );
    assert_eq!(
        crate::sim::combat::unturned_orientation_render_update(true, 63, [0.0, 0.0, 90.0]),
        None
    );
    assert_eq!(
        crate::sim::combat::unturned_orientation_render_update(false, 1000001, [0.0, 0.0, 90.0]),
        Some(ScriptRenderUpdate::DynamicModelSetOrientation {
            thing_guid: 1000001,
            to: [0.0, 0.0, 90.0],
        })
    );
}

#[test]
fn a_thing_can_be_recorded_facing_a_spot_without_turning_its_model() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_collision_profile(7, THING_COLLIDE_CYL, 20.0f32.to_bits(), 70.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world);
    runtime.seed_thing_facing(7, [0.0, 0.0, 0.0], [0.0, 10.0, 0.0]);
    let facing = runtime.thing_orientation(7).expect("recorded facing");
    let toward_y = crate::sim::targeting::look_at_orientation_from_positions(
        [0.0, 0.0, 0.0],
        [0.0, 10.0, 0.0],
    );
    assert_eq!(Some(facing), toward_y);
}
