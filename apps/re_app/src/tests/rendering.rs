//! Tests: render synchronisation.

use super::*;

#[test]
pub(crate) fn script_camera_control_stays_owned_until_explicit_release() {
    let mut shell = WindowShell {
        script_camera_owned: true,
        ..WindowShell::default()
    };

    shell.apply_local_script_sequence_event_effects(&[ScriptSequenceEvent::CameraPathEnded {
        script_guid: 11,
        client_guid: 22,
        invocations: 1,
    }]);
    assert!(shell.script_camera_owned);

    shell.apply_local_script_sequence_event_effects(&[ScriptSequenceEvent::CameraReleased {
        client_guid: 22,
    }]);
    assert!(!shell.script_camera_owned);
}

#[test]
pub(crate) fn authored_lens_flare_fallback_renders_without_script_runtime() {
    let mut runtime = WindowSceneParticleRuntime::empty();
    runtime.lens_flare_sources.push(WindowLensFlareSource {
        position: [4.0, 5.0, 6.0],
    });

    assert!(runtime.authored_lens_flare_billboards(4_999, 9).is_empty());
    let billboards = runtime.authored_lens_flare_billboards(5_250, 9);
    assert_eq!(billboards.len(), 1);
    assert_eq!(billboards[0].center, [4.0, 5.0, 6.0]);
    assert_eq!(billboards[0].texture_indices, vec![9]);
    assert!((billboards[0].size - 28.0).abs() < 0.0001);
}

#[test]
pub(crate) fn model_alpha_ramp_uses_millisecond_duration_and_current_value_restart() {
    let halfway = model_alpha_ramp_value(1.0, 0.0, 2000.0, 1.0);
    assert!((halfway - 0.5).abs() < 0.0001);
    assert_eq!(model_alpha_ramp_value(1.0, 0.25, 0.0, 0.0), 0.25);

    let restarted_halfway = model_alpha_ramp_value(halfway, 1.0, 1000.0, 0.5);
    assert!((restarted_halfway - 0.75).abs() < 0.0001);
    assert_eq!(model_alpha_ramp_value(1.0, 0.0, 2000.0, 2.0), 0.0);
}

#[test]
pub(crate) fn model_scale_ramp_uses_seconds_clamps_targets_and_restarts_from_current() {
    let scalar = re_game::RuntimeScaleState {
        scale_bits: Some(100.0f32.to_bits()),
        scale_array: None,
        scale_vector_bits: None,
        ramp_time_bits: 2.0f32.to_bits(),
    };
    assert_eq!(model_scale_target(scalar), Some([50.0; 3]));

    let vector = re_game::RuntimeScaleState {
        scale_bits: None,
        scale_array: Some(77),
        scale_vector_bits: Some([0.0f32.to_bits(), 2.0f32.to_bits(), 100.0f32.to_bits()]),
        ramp_time_bits: 2.0f32.to_bits(),
    };
    assert_eq!(model_scale_target(vector), Some([0.01, 2.0, 50.0]));

    let halfway = model_scale_ramp_value([1.0; 3], [3.0, 5.0, 7.0], 2.0, 1.0);
    assert_eq!(halfway, [2.0, 3.0, 4.0]);
    let restarted = model_scale_ramp_value(halfway, [4.0, 5.0, 6.0], 1.0, 0.5);
    assert_eq!(restarted, [3.0, 4.0, 5.0]);
    assert_eq!(
        model_scale_ramp_value([1.0; 3], [2.0, 3.0, 4.0], 0.0, 0.0),
        [2.0, 3.0, 4.0]
    );
}

#[test]
pub(crate) fn model_shell_intensity_matches_progress_and_priority_rules() {
    let now = Instant::now();
    let mut shell = WindowShell::default();

    assert!(shell.set_runtime_model_shell(
        22,
        "redCloudShell".to_owned(),
        0x1000,
        0.0,
        1.0,
        1.0,
        now,
    ));
    assert!((shell.model_shells[&22].current_alpha - 0.0).abs() < 0.0001);
    let (halfway, completed) =
        shell_intensity_at(&shell.model_shells[&22], now + Duration::from_millis(500));
    assert!((halfway - 0.5).abs() < 0.0001);
    assert!(!completed);

    // A lower-priority shell cannot replace an existing priority-1 shell.
    assert!(!shell.set_runtime_model_shell(22, "white".to_owned(), 0, 0.0, 1.0, 1.0, now,));
    assert_eq!(shell.model_shells[&22].material_name, "redCloudShell");

    // Equal priority is allowed to replace the active shell.
    assert!(shell.set_runtime_model_shell(22, "white".to_owned(), 0x1000, 0.25, 0.75, 0.0, now,));
    assert!((shell.model_shells[&22].current_alpha - 0.75).abs() < 0.0001);
}

#[test]
pub(crate) fn model_shell_bounce_and_loop_flags_match_endpoint_semantics() {
    let now = Instant::now();
    let mut shell = WindowShell::default();
    assert!(shell.set_runtime_model_shell(
        22,
        "redCloudShell".to_owned(),
        0x4000,
        0.0,
        1.0,
        1.0,
        now,
    ));
    shell.sync_runtime_model_shells(now + Duration::from_secs(1));
    let one_shot = &shell.model_shells[&22];
    assert_eq!(one_shot.flags & 0x4000, 0);
    assert_eq!(one_shot.start_alpha, 1.0);
    assert_eq!(one_shot.end_alpha, 0.0);
    assert_eq!(one_shot.current_alpha, 1.0);
    shell.sync_runtime_model_shells(now + Duration::from_secs(2));
    assert!(!shell.model_shells.contains_key(&22));

    assert!(shell.set_runtime_model_shell(
        33,
        "redCloudShell".to_owned(),
        0x8000,
        0.0,
        1.0,
        1.0,
        now,
    ));
    shell.sync_runtime_model_shells(now + Duration::from_secs(1));
    let looped = &shell.model_shells[&33];
    assert_eq!(looped.flags & 0x8000, 0x8000);
    assert_eq!(looped.start_alpha, 1.0);
    assert_eq!(looped.end_alpha, 0.0);
}

pub(crate) fn test_twinkle_source(thing_guid: i32) -> WindowTwinkleSource {
    WindowTwinkleSource {
        thing_guid,
        position: [100.0, 0.0, 50.0],
        render_flags: 1,
        active: true,
        material_index: 2,
        material_blend: re_scene::ParticleMaterialBlend::Alpha,
        texture_indices: vec![7],
        size: 12.0,
        color_argb: 0x8040_2010,
        fade: 0.0,
    }
}

#[test]
pub(crate) fn twinkle_fades_at_five_hundred_units_per_second_and_respects_world_occlusion() {
    let mut runtime = WindowSceneParticleRuntime::empty();
    runtime.twinkle_sources.push(test_twinkle_source(42));
    let start = Instant::now();

    let initial = runtime.twinkle_billboards(start, Some([0.0, 0.0, 50.0]), None, None);
    assert_eq!(initial.len(), 1);
    assert_eq!(initial[0].color_rgba, [0.0; 4]);

    let half = runtime.twinkle_billboards(
        start + Duration::from_millis(255),
        Some([0.0, 0.0, 50.0]),
        None,
        None,
    );
    assert!((runtime.twinkle_sources[0].fade - 127.5).abs() < 0.001);
    assert!((half[0].color_rgba[0] - (64.0 / 255.0 * 0.5)).abs() < 0.001);
    assert!((half[0].color_rgba[3] - (128.0 / 255.0 * 0.5)).abs() < 0.001);

    let wall = re_game::WorldCollisionMesh::from_indexed_vertices(
        &[[50.0, -20.0, 0.0], [50.0, 20.0, 0.0], [50.0, 0.0, 100.0]],
        &[0, 1, 2],
    );
    let hidden = runtime.twinkle_billboards(
        start + Duration::from_millis(510),
        Some([0.0, 0.0, 50.0]),
        Some(&wall),
        None,
    );
    assert_eq!(hidden.len(), 1);
    assert_eq!(runtime.twinkle_sources[0].fade, 0.0);
    assert_eq!(hidden[0].color_rgba, [0.0; 4]);
}

#[test]
pub(crate) fn twinkle_world_query_uses_full_distance_without_lens_flare_padding() {
    let mut runtime = WindowSceneParticleRuntime::empty();
    runtime.twinkle_sources.push(test_twinkle_source(42));
    let start = Instant::now();
    runtime.twinkle_billboards(start, Some([0.0, 0.0, 50.0]), None, None);

    let near_endpoint_wall = re_game::WorldCollisionMesh::from_indexed_vertices(
        &[[98.0, -20.0, 0.0], [98.0, 20.0, 0.0], [98.0, 0.0, 100.0]],
        &[0, 1, 2],
    );
    runtime.twinkle_billboards(
        start + Duration::from_millis(510),
        Some([0.0, 0.0, 50.0]),
        Some(&near_endpoint_wall),
        None,
    );

    assert_eq!(runtime.twinkle_sources[0].fade, 0.0);
}

#[test]
pub(crate) fn twinkle_query_includes_runtime_thing_shapes_and_disablecollide_gate() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.seed_thing_kind(77, re_game::RuntimeThingKind::Prop);
    world_state.seed_thing_collision_profile(77, THING_COLLIDE_SPHERE, 10.0f32.to_bits(), 0);
    let thing = world_state.things.get_mut(&77).unwrap();
    thing.in_world = true;
    thing.position_bits = Some([50.0f32.to_bits(), 0.0f32.to_bits(), 50.0f32.to_bits()]);
    let mut script_runtime = GameRuntime::from_world_state(world_state);
    script_runtime
        .render_positions
        .insert((0, 77), [50.0, 0.0, 50.0]);
    let mut runtime = WindowSceneParticleRuntime::empty();
    runtime.twinkle_sources.push(test_twinkle_source(42));
    let start = Instant::now();
    runtime.twinkle_billboards(start, Some([0.0, 0.0, 50.0]), None, Some(&script_runtime));
    runtime.twinkle_billboards(
        start + Duration::from_millis(510),
        Some([0.0, 0.0, 50.0]),
        None,
        Some(&script_runtime),
    );
    assert_eq!(runtime.twinkle_sources[0].fade, 0.0);

    script_runtime
        .world_state
        .seed_thing_flags(77, THING_FLAG_DISABLECOLLIDE);
    runtime.twinkle_billboards(
        start + Duration::from_millis(1020),
        Some([0.0, 0.0, 50.0]),
        None,
        Some(&script_runtime),
    );
    assert_eq!(runtime.twinkle_sources[0].fade, 255.0);
}

#[test]
pub(crate) fn twinkle_query_ignores_source_thing_collision_shape() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.seed_thing_kind(42, re_game::RuntimeThingKind::Prop);
    world_state.seed_thing_collision_profile(42, THING_COLLIDE_SPHERE, 10.0f32.to_bits(), 0);
    let thing = world_state.things.get_mut(&42).unwrap();
    thing.in_world = true;
    thing.position_bits = Some([100.0f32.to_bits(), 0.0f32.to_bits(), 50.0f32.to_bits()]);
    let mut script_runtime = GameRuntime::from_world_state(world_state);
    script_runtime
        .render_positions
        .insert((0, 42), [100.0, 0.0, 50.0]);

    let mut runtime = WindowSceneParticleRuntime::empty();
    runtime.twinkle_sources.push(test_twinkle_source(42));
    let start = Instant::now();
    runtime.twinkle_billboards(start, Some([0.0, 0.0, 50.0]), None, Some(&script_runtime));
    runtime.twinkle_billboards(
        start + Duration::from_millis(510),
        Some([0.0, 0.0, 50.0]),
        None,
        Some(&script_runtime),
    );

    assert_eq!(runtime.twinkle_sources[0].fade, 255.0);
}

#[test]
pub(crate) fn twinkle_queue_caps_at_thirty_two_even_for_zero_fade_sources() {
    let mut runtime = WindowSceneParticleRuntime::empty();
    runtime.twinkle_sources = (1..=40).map(test_twinkle_source).collect();

    let billboards = runtime.twinkle_billboards(Instant::now(), Some([0.0, 0.0, 50.0]), None, None);
    assert_eq!(billboards.len(), 32);
    assert!(
        billboards
            .iter()
            .all(|billboard| billboard.color_rgba == [0.0; 4])
    );
}

#[test]
pub(crate) fn twinkle_live_sync_updates_position_and_render_flag_gate() {
    let mut runtime = WindowSceneParticleRuntime::empty();
    runtime.twinkle_sources.push(test_twinkle_source(42));
    runtime.sync_runtime_positions(
        &BTreeMap::from([(42, [4.0, 5.0, 6.0])]),
        &BTreeMap::new(),
        &BTreeMap::from([(42, (0, true))]),
    );

    assert_eq!(runtime.twinkle_sources[0].position, [4.0, 5.0, 6.0]);
    assert!(
        runtime
            .twinkle_billboards(Instant::now(), Some([0.0, 0.0, 6.0]), None, None)
            .is_empty()
    );
}

#[test]
pub(crate) fn player_visual_sync_tracks_controller_position_and_yaw() {
    let mut player = test_player_state();
    player.visual = Some(WindowPlayerVisualState {
        thing_index: 42,
        thing_guid: 77,
        position: [1.0, 2.0, 3.0],
        yaw_degrees: 170.0,
        motion_mode: MOTION_STAND,
        motion_speed: 1.0,
    });
    player.controller.position = [5.0, 7.0, 11.0];
    player.controller.yaw_radians = (-170.0f32).to_radians();

    let update = sync_window_player_visual_state_to_controller(&mut player)
        .expect("visual update should be emitted");

    assert_eq!(update.thing_index, 42);
    assert_eq!(update.old_position, [1.0, 2.0, 3.0]);
    assert_eq!(update.new_position, [5.0, 7.0, 11.0]);
    assert_eq!(
        normalized_degrees_delta(update.old_yaw_degrees, update.new_yaw_degrees),
        110.0
    );
    assert_eq!(player.visual.unwrap().position, [5.0, 7.0, 11.0]);
}

#[test]
pub(crate) fn instant_container_hit_does_not_use_explode_on_thing() {
    let source = WindowScriptProjectileSource {
        owner_guid: 22,
        damage: 35.0,
        damage_type: 0,
        projectile_template_name: Some("instant_bolt".to_owned()),
        projectile_speed: None,
        projectile_velocity: None,
        projectile_flags: PROJECTILE_FLAG_INSTANT_FIRE | PROJECTILE_FLAG_EXPLODE_ON_THING,
        projectile_explosion_template: Some("blast".to_owned()),
        projectile_lifetime_ms: None,
        projectile_max_distance: Some(100.0),
        projectile_physics_flags: 0,
        projectile_restitution: 1.0,
        projectile_gravity: 200.0,
        projectile_world_effect: None,
    };
    let source = WindowProjectileSource::Script(source);
    assert!(!source.explodes_on_container_contact());
    assert!(source.explodes_on_actor_contact());
}

#[test]
pub(crate) fn thing_collision_bounds_follow_primary_render_model_only() {
    let primary_bounds = TriggerBounds {
        min: [-2.0, -3.0, -4.0],
        max: [2.0, 3.0, 4.0],
    };
    let attachment_bounds = TriggerBounds {
        min: [-200.0; 3],
        max: [200.0; 3],
    };
    let drawable = |thing_index: usize, bounds: TriggerBounds| re_scene::RenderSceneDrawable {
        thing_index,
        thing_guid: 22,
        template_name: Some("actor".to_owned()),
        thing_type: Some(0),
        thing_flags: None,
        model_name: format!("model_{thing_index}.nod"),
        frame_position: Some([0.0; 3]),
        frame_aux_vector: None,
        model_bounds: Some((bounds.min, bounds.max)),
        model_collision_planes: Vec::new(),
        has_surface_values: false,
        has_prelit_colors: false,
        render_flags: None,
        model_lighting: re_scene::RenderModelLighting::default(),
        animation: None,
        motion_set: None,
        runtime: re_scene::RenderModelInstanceRuntime {
            model_name: format!("model_{thing_index}.nod"),
            model_flags: 0,
            allocation_size: 0,
            duplicates_lod_face_indices: false,
            has_saved_surface_table: false,
            surface_color_count_matches_group_vertices: false,
            expected_surface_color_count: 0,
            saved_surface_color_count: 0,
            surface_color_span_range_errors: 0,
            saved_surface_colors: Vec::new(),
            surfaces: Vec::new(),
        },
        geometry: re_scene::RenderModelGeometry::default(),
        render_plan: re_scene::RenderModelRenderPlan::default(),
    };
    let instance = re_scene::RenderSceneInstance {
        made_first: Vec::new(),
        weapon_overlay: false,
        thing_index: 0,
        thing_guid: 22,
        template_name: Some("actor".to_owned()),
        actor_npc_reference: None,
        display_name_key: None,
        thing_type: Some(0),
        thing_flags: None,
        collide_type: THING_COLLIDE_BBOX,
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
        model_name: Some("model_0.nod".to_owned()),
        model_loaded: true,
        model_materials: Vec::new(),
        head_model_name: Some("model_1.nod".to_owned()),
        head_motion_set_name: None,
        head_drawable_index: Some(1),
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
    };
    let mut plan = re_scene::RenderScenePlan::default();
    plan.instances.push(instance);
    plan.drawables.push(drawable(0, primary_bounds));
    plan.drawables.push(drawable(1, attachment_bounds));

    assert_eq!(
        window_primary_model_bounds_for_thing(&plan, 22),
        Some(primary_bounds)
    );
    assert_eq!(
        build_window_thing_render_bounds_from_render_plan(&plan).get(&22),
        Some(&primary_bounds)
    );

    let mut runtime = GameRuntime::from_world_state(re_game::RuntimeWorldState::default());
    runtime.thing_render_bounds.insert(22, attachment_bounds);
    let mut shell = WindowShell {
        scene_plan: Some(plan),
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };
    assert!(shell.sync_runtime_thing_collision_bounds_from_scene_plan(22));
    assert_eq!(
        shell
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.thing_render_bounds.get(&22)),
        Some(&primary_bounds)
    );
}

#[test]
pub(crate) fn dropped_item_is_picked_by_its_template_shape() {
    let instance = re_scene::RenderSceneInstance {
        made_first: Vec::new(),
        weapon_overlay: false,
        thing_index: 0,
        thing_guid: 30,
        template_name: Some("broadsword".to_owned()),
        actor_npc_reference: None,
        display_name_key: None,
        thing_type: Some(5),
        thing_flags: None,
        collide_type: THING_COLLIDE_BBOX,
        collide_radius_bits: 14.0f32.to_bits(),
        collide_height_bits: 6.0f32.to_bits(),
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
        model_name: Some("broadsword.nod".to_owned()),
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
    };
    let mut plan = re_scene::RenderScenePlan::default();
    plan.instances.push(instance);
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 30,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    let mut shell = WindowShell {
        scene_plan: Some(plan),
        script_runtime: Some(GameRuntime::from_world_state(world_state)),
        ..WindowShell::default()
    };

    shell.sync_runtime_thing_collision_profile_from_scene_plan(30);

    let thing = shell
        .script_runtime
        .as_ref()
        .and_then(|runtime| runtime.world_state.thing(30))
        .expect("item");
    assert_eq!(thing.collide_type, THING_COLLIDE_BBOX);
    assert_eq!(f32::from_bits(thing.collide_radius_bits), 14.0);
    assert_eq!(f32::from_bits(thing.collide_height_bits), 6.0);
}

#[test]
pub(crate) fn attachment_flags_zero_keep_offset_and_child_rotation_relative_to_parent() {
    let parent = window_mat34_from_transform([10.0, 20.0, 30.0], [0.0, 0.0, 90.0]);
    let child = window_mat34_from_transform([1.0, 2.0, 3.0], [0.0, 0.0, 15.0]);
    let relative = attachment_relative_matrix(parent, child, [0.0, 0.0, 15.0], [2.0, 3.0, 4.0], 0);
    let translation = window_mat34_translation(relative);
    assert!((translation[0] - 2.0).abs() < 0.0001);
    assert!((translation[1] - 3.0).abs() < 0.0001);
    assert!((translation[2] - 4.0).abs() < 0.0001);
    let orientation = window_mat34_orientation_degrees(relative);
    assert!(normalized_degrees_delta(orientation[2], 15.0).abs() < 0.001);
}

#[test]
pub(crate) fn attachment_euler_matrix_round_trips_project_convention() {
    for orientation in [[0.0, 0.0, 0.0], [10.0, 20.0, 30.0], [-25.0, 15.0, 90.0]] {
        let matrix = window_mat34_from_transform([0.0; 3], orientation);
        let restored = window_mat34_orientation_degrees(matrix);
        for axis in 0..3 {
            assert!(
                normalized_degrees_delta(restored[axis], orientation[axis]).abs() < 0.001,
                "axis={axis} expected={} got={}",
                orientation[axis],
                restored[axis]
            );
        }
    }
}

#[test]
pub(crate) fn instant_fire_consumes_surface_world_effect_on_velocity_facing_normal() {
    let source = WindowScriptProjectileSource {
        owner_guid: 22,
        damage: 35.0,
        damage_type: 0,
        projectile_template_name: Some("instant_bolt".to_owned()),
        projectile_speed: Some(100.0),
        projectile_velocity: Some([100.0, 0.0, 0.0]),
        projectile_flags: PROJECTILE_FLAG_INSTANT_FIRE,
        projectile_explosion_template: None,
        projectile_lifetime_ms: None,
        projectile_max_distance: Some(100.0),
        projectile_physics_flags: 0,
        projectile_restitution: 1.0,
        projectile_gravity: 200.0,
        projectile_world_effect: Some("impact_spark".to_owned()),
    };
    let mut player = test_player_state();
    player.collision = re_game::WorldCollisionMesh::from_indexed_vertices(
        &[
            [50.0, -20.0, -20.0],
            [50.0, 20.0, -20.0],
            [50.0, -20.0, 20.0],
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
            max_distance: Some(100.0),
            expires_at: None,
        },
        100.0,
        Some([1.0, 0.0, 0.0]),
        Instant::now(),
    );
    assert!(result.is_none());
    let runtime = shell.script_runtime.as_ref().expect("runtime");
    let thing = runtime.world_state.thing(99).expect("projectile thing");
    assert_eq!(
        thing.position_bits.map(|bits| bits.map(f32::from_bits)),
        Some([50.0, 0.0, 0.0])
    );
    let actual_next = runtime.game_random.next_unit();
    let mut expected = re_core::rng::Random::default();
    let _ = expected.next_unit();
    assert_eq!(actual_next, expected.next_unit());
}

#[test]
pub(crate) fn surface_contact_rolls_back_unused_tick_velocity_delta() {
    assert_eq!(
        projectile_surface_contact_velocity([10.0, 0.0, -10.0], [0.0, 0.0, -10.0], 5.0, 10.0,),
        [10.0, 0.0, -5.0],
    );
    assert_eq!(
        projectile_surface_contact_velocity([10.0, 0.0, -10.0], [0.0, 0.0, -10.0], 10.0, 10.0,),
        [10.0, 0.0, -10.0],
    );
}

#[test]
pub(crate) fn head_model_rebuild_preserves_body_animation_snapshot_with_same_guid() {
    let snapshots = vec![
        re_render::SceneModelAnimationSnapshot {
            drawable_index: 3,
            thing_guid: 5,
            animation: re_scene::ModelAnimationUpload::default(),
            animation_start_time_ms: 120,
            animation_speed: 1.0,
            looping: false,
        },
        re_render::SceneModelAnimationSnapshot {
            drawable_index: 9,
            thing_guid: 5,
            animation: re_scene::ModelAnimationUpload::default(),
            animation_start_time_ms: 120,
            animation_speed: 1.0,
            looping: true,
        },
    ];

    let retained = retained_model_animation_snapshots(snapshots, Some(9));
    assert_eq!(retained.len(), 1);
    assert_eq!(retained[0].drawable_index, 3);
    assert_eq!(retained[0].thing_guid, 5);
    assert!(!retained[0].looping);
}

#[test]
pub(crate) fn synthetic_model_rebuild_finds_drawable_without_scene_instance() {
    let mut plan = re_scene::RenderScenePlan::default();
    plan.drawables.push(re_scene::RenderSceneDrawable {
        thing_index: WINDOW_PLAYER_VISUAL_THING_INDEX,
        thing_guid: PLAYER_VISUAL_THING_GUID,
        template_name: Some("player".to_owned()),
        thing_type: Some(THING_TYPE_PLAYER),
        thing_flags: None,
        model_name: "christof.nod".to_owned(),
        frame_position: Some([0.0; 3]),
        frame_aux_vector: None,
        model_bounds: None,
        model_collision_planes: Vec::new(),
        has_surface_values: false,
        has_prelit_colors: false,
        render_flags: None,
        model_lighting: re_scene::RenderModelLighting::default(),
        animation: None,
        motion_set: None,
        runtime: re_scene::RenderModelInstanceRuntime {
            model_name: "christof.nod".to_owned(),
            model_flags: 0,
            allocation_size: 0,
            duplicates_lod_face_indices: false,
            has_saved_surface_table: false,
            surface_color_count_matches_group_vertices: false,
            expected_surface_color_count: 0,
            saved_surface_color_count: 0,
            surface_color_span_range_errors: 0,
            saved_surface_colors: Vec::new(),
            surfaces: Vec::new(),
        },
        geometry: re_scene::RenderModelGeometry::default(),
        render_plan: re_scene::RenderModelRenderPlan::default(),
    });

    assert_eq!(
        model_drawable_index_for_guid(&plan, PLAYER_VISUAL_THING_GUID),
        Some(0)
    );
    assert_eq!(
        model_thing_index_for_guid(&plan, PLAYER_VISUAL_THING_GUID),
        Some(WINDOW_PLAYER_VISUAL_THING_INDEX)
    );
}

#[test]
pub(crate) fn armor_model_rebuild_drops_body_and_head_animation_snapshots() {
    let snapshots = vec![
        re_render::SceneModelAnimationSnapshot {
            drawable_index: 3,
            thing_guid: 5,
            animation: re_scene::ModelAnimationUpload::default(),
            animation_start_time_ms: 120,
            animation_speed: 1.0,
            looping: true,
        },
        re_render::SceneModelAnimationSnapshot {
            drawable_index: 9,
            thing_guid: 5,
            animation: re_scene::ModelAnimationUpload::default(),
            animation_start_time_ms: 120,
            animation_speed: 1.0,
            looping: true,
        },
        re_render::SceneModelAnimationSnapshot {
            drawable_index: 12,
            thing_guid: 8,
            animation: re_scene::ModelAnimationUpload::default(),
            animation_start_time_ms: 40,
            animation_speed: 1.0,
            looping: false,
        },
    ];

    let retained = retained_model_animation_snapshots_skipping(snapshots, &[3, 9]);
    assert_eq!(retained.len(), 1);
    assert_eq!(retained[0].drawable_index, 12);
    assert_eq!(retained[0].thing_guid, 8);
    assert!(!retained[0].looping);
}

#[test]
pub(crate) fn merged_scene_layers_keep_one_copy_of_level_lights() {
    let light = |thing_index: usize, thing_guid: u32, x: f32| re_scene::RenderLocalLightPlan {
        thing_index,
        thing_guid,
        sector_index: Some(2),
        position: [x, 0.0, 0.0],
        direction: [0.0, 0.0, -1.0],
        color_rgb: [1.0, 0.8, 0.6],
        intensity: 300.0,
        radius: 300.0,
        attenuation: 1.0,
        light_type: 0,
        cone_dot: 0.0,
        style_id: 0,
    };
    let level_light = light(usize::MAX, 0, 10.0);
    let base = re_scene::RenderScenePlan {
        local_lights: vec![level_light.clone()],
        ..re_scene::RenderScenePlan::default()
    };
    let overlay = re_scene::RenderScenePlan {
        local_lights: vec![level_light.clone(), light(0, 1, 20.0)],
        ..re_scene::RenderScenePlan::default()
    };

    let merged = merge_render_scene_layers(base, overlay);

    assert_eq!(merged.local_lights.len(), 2);
    assert_eq!(merged.local_lights[0], level_light);
    assert_eq!(merged.local_lights[1].position, [20.0, 0.0, 0.0]);
}

#[test]
fn a_scene_can_open_on_a_cutscene_shot() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.sequence.current_player_guid = Some(1);
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.initial_camera_events = vec![
        ScriptSequenceEvent::CameraCutsceneSetup {
            client_guid: 1,
            target0_guid: 1,
            target1_guid: 0,
        },
        ScriptSequenceEvent::CameraShotSet {
            client_guid: 1,
            shot: re_scene::CUTSCENE_SHOT_POV_A,
            angle: 1,
            distance: 1,
            side: 0,
            lerp_ms: 0,
        },
    ];
    let mut shell = WindowShell {
        current_request: Some(WindowLoadRequest::Scene("test.nsd".to_owned())),
        player: Some(test_player_state()),
        camera: Some(re_scene::SceneDebugCamera::from_bounds(None)),
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };
    assert!(shell.status_bar_shown());

    shell.sync_initial_script_camera();

    // The bar is hidden and the camera is in place before the scene is first drawn.
    assert!(!shell.status_bar_shown());
    let shot_move = shell
        .cutscene_camera
        .and_then(|cutscene| cutscene.shot_move)
        .expect("shot");
    let eye = shell.camera.expect("camera").eye_position();
    assert!(
        glam::Vec3::from_array(eye).distance(glam::Vec3::from_array(shot_move.shot.eye)) < 0.01
    );

    // A scene whose scripts leave the camera alone starts behind the player.
    shell
        .script_runtime
        .as_mut()
        .expect("runtime")
        .initial_camera_events
        .clear();
    shell.sync_initial_script_camera();
    assert!(shell.status_bar_shown());
    assert!(shell.cutscene_camera.is_none());
}

#[test]
fn a_cutscene_shot_keeps_its_framing_until_an_actor_moves() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.sequence.current_player_guid = Some(1);
    world_state.seed_thing_kind(1, re_game::RuntimeThingKind::Actor);
    world_state.seed_thing_collision_profile(1, 2, 16.0f32.to_bits(), 72.0f32.to_bits());
    let mut shell = WindowShell {
        player: Some(test_player_state()),
        camera: Some(re_scene::SceneDebugCamera::from_bounds(None)),
        script_runtime: Some(GameRuntime::from_world_state(world_state)),
        ..WindowShell::default()
    };
    let full_shot = |shell: &mut WindowShell| {
        shell.set_cutscene_camera_shot(re_scene::CUTSCENE_SHOT_POV_A, 2, 3, false, 0);
        shell
            .cutscene_camera
            .and_then(|cutscene| cutscene.shot_move)
            .expect("shot")
            .shot
    };
    shell.setup_cutscene_camera(1, 0);
    let first = full_shot(&mut shell);

    // Turning or shifting a little leaves the shot as it was first framed.
    let controller = &mut shell.player.as_mut().expect("player").controller;
    controller.yaw_radians += 1.0;
    controller.position[0] += 0.5;
    assert_eq!(full_shot(&mut shell), first);

    // Walking off frames it again, and so does setting the cutscene up anew.
    shell.player.as_mut().expect("player").controller.position[0] += 10.0;
    assert_ne!(full_shot(&mut shell), first);
    shell
        .player
        .as_mut()
        .expect("player")
        .controller
        .yaw_radians += 1.0;
    let turned = full_shot(&mut shell);
    shell.setup_cutscene_camera(1, 0);
    assert_ne!(full_shot(&mut shell), turned);
}

#[test]
fn only_a_cut_changes_the_field_of_view() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.sequence.current_player_guid = Some(1);
    let mut shell = WindowShell {
        player: Some(test_player_state()),
        camera: Some(re_scene::SceneDebugCamera::from_bounds(None)),
        script_runtime: Some(GameRuntime::from_world_state(world_state)),
        ..WindowShell::default()
    };
    let fov = |shell: &WindowShell| shell.camera.expect("camera").horizontal_fov_degrees;
    let usual = fov(&shell);
    shell.setup_cutscene_camera(1, 0);
    shell.advance_cutscene_camera(0.2);
    assert_eq!(fov(&shell), usual);
    shell.set_cutscene_camera_shot(re_scene::CUTSCENE_SHOT_ANGULAR_B, 2, 1, false, 0);
    assert_eq!(fov(&shell), 45.0);
    shell.set_cutscene_camera_shot(re_scene::CUTSCENE_SHOT_POV_A, 2, 1, false, 1000);
    shell.advance_cutscene_camera(2.0);
    assert_eq!(fov(&shell), 45.0);
    shell.release_cutscene_camera();
    assert_eq!(fov(&shell), usual);
}
