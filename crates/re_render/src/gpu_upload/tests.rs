use super::*;
use crate::{LightmapUploadDesc, ModelAnimationEventUpload, WorldUploadPlan};

#[test]
fn runtime_model_rotation_uses_mixed_axis_orientation_matrix() {
    let rotated = rotate_model_vector([1.0, 2.0, 3.0], Some([20.0, -30.0, 40.0]));
    let expected = [-1.0125977, 0.22047749, 3.5952797];
    for (actual, expected) in rotated.into_iter().zip(expected) {
        assert!((actual - expected).abs() < 0.0001, "{actual} != {expected}");
    }

    let decoded = inverse_rotate_model_vector(rotated, Some([20.0, -30.0, 40.0]));
    for (actual, expected) in decoded.into_iter().zip([1.0, 2.0, 3.0]) {
        assert!((actual - expected).abs() < 0.0001, "{actual} != {expected}");
    }
}

#[test]
fn model_lod_curve_clamps_and_truncates_like_game() {
    assert_eq!(model_lod_factor(50.0, 0.01, 100.0, 0.2, 1.0), 1.0);
    assert!((model_lod_factor(200.0, 0.01, 100.0, 0.2, 1.0) - 0.5).abs() < 0.0001);
    assert_eq!(model_lod_factor(10_000.0, 0.01, 100.0, 0.2, 1.0), 0.2);
    assert_eq!(model_lod_vertex_count(3, 10, 0.5), 6);
}

#[test]
fn model_lod_stops_surface_at_first_degenerate_face() {
    let collapsed =
        collapse_model_lod_surface_indices(&[0, 1, 2, 2, 3, 4, 0, 1, 2], 0, 3, &[0, 1, 2, 2, 2]);
    assert_eq!(collapsed, vec![0, 1, 2]);
}

#[test]
fn static_model_scale_uses_local_axes_and_unclamped_ratio_between_absolute_limits() {
    let mut vertices = vec![ModelUploadVertex {
        position: [10.0, 1.0, 0.0],
        normal: [0.0, 1.0, 0.0],
        ..ModelUploadVertex::default()
    }];
    scale_world_model_vertices_in_place(
        &mut vertices,
        [10.0, 0.0, 0.0],
        Some([0.0, 0.0, 90.0]),
        [0.0002, 2.0, 1.0],
    );

    // With a 90 degree Z rotation, world +Y is local +X, so the tiny X ratio
    // must survive unchanged rather than being clamped as though it were an absolute scale.
    assert!((vertices[0].position[0] - 10.0).abs() < 0.0001);
    assert!((vertices[0].position[1] - 0.0002).abs() < 0.0001);
    assert!((glam::Vec3::from_array(vertices[0].normal).length() - 1.0).abs() < 0.0001);
}

#[test]
fn shadow_distance_policy_matches_full_and_max_threshold_boundaries() {
    let camera = [0.0, 0.0, 0.0];
    assert!(shadow_distance_allows([3000.0, 0.0, 0.0], camera, 3000.0));
    assert!(!shadow_distance_allows([3000.01, 0.0, 0.0], camera, 3000.0));
    assert!(shadow_distance_allows([6000.0, 0.0, 0.0], camera, 6000.0));
    assert!(!shadow_distance_allows([6000.01, 0.0, 0.0], camera, 6000.0));
    assert!(!shadow_distance_allows([0.0, 0.0, 0.0], camera, -1.0));
}

fn event_test_animation(duration_frames: f32, tags: &[(f32, u32)]) -> ModelAnimationUpload {
    ModelAnimationUpload {
        duration_ms: duration_frames,
        event_tags: tags
            .iter()
            .map(|&(frame, tag_type)| ModelAnimationEventUpload { frame, tag_type })
            .collect(),
        ..ModelAnimationUpload::default()
    }
}

#[test]
fn model_animation_events_cross_in_frame_space() {
    let animation = event_test_animation(30.0, &[(5.0, 0), (20.0, 1)]);
    let crossed = model_animation_event_crossings(&animation, 1_000, 1.0, true, 1_000, 1_700);
    assert_eq!(
        crossed
            .iter()
            .map(|(_, tag_type, _)| *tag_type)
            .collect::<Vec<_>>(),
        vec![0, 1]
    );
    assert!((crossed[0].0 - 1_166.666_666).abs() < 0.001);
    assert!((crossed[1].0 - 1_666.666_666).abs() < 0.001);
}

#[test]
fn model_animation_events_cross_loop_wrap_without_replaying_old_tags() {
    let animation = event_test_animation(30.0, &[(5.0, 0), (20.0, 1)]);
    let crossed = model_animation_event_crossings(&animation, 0, 1.0, true, 900, 1_200);
    assert_eq!(
        crossed
            .iter()
            .map(|(_, tag_type, _)| *tag_type)
            .collect::<Vec<_>>(),
        vec![0]
    );
    assert!((crossed[0].0 - 1_166.666_666).abs() < 0.001);
}

#[test]
fn model_animation_events_respect_animation_speed() {
    let animation = event_test_animation(30.0, &[(6.0, 2), (18.0, 3)]);
    let crossed = model_animation_event_crossings(&animation, 200, 2.0, true, 200, 520);
    assert_eq!(
        crossed
            .iter()
            .map(|(_, tag_type, _)| *tag_type)
            .collect::<Vec<_>>(),
        vec![2, 3]
    );
    assert!((crossed[0].0 - 300.0).abs() < 0.001);
    assert!((crossed[1].0 - 500.0).abs() < 0.001);
}

#[test]
fn model_animation_frame_zero_event_only_repeats_after_loop_wrap() {
    let animation = event_test_animation(30.0, &[(0.0, 0)]);
    assert!(model_animation_event_crossings(&animation, 0, 1.0, true, 0, 500).is_empty());
    let crossed = model_animation_event_crossings(&animation, 0, 1.0, true, 900, 1_050);
    assert_eq!(crossed.len(), 1);
    assert_eq!(crossed[0].1, 0);
    assert!((crossed[0].0 - 1_000.0).abs() < 0.001);
}

#[test]
fn non_looping_model_animation_events_do_not_repeat_after_first_cycle() {
    let animation = event_test_animation(30.0, &[(5.0, 7), (20.0, 8)]);
    let first = model_animation_event_crossings(&animation, 0, 1.0, false, 0, 900);
    assert_eq!(
        first
            .iter()
            .map(|(_, tag_type, _)| *tag_type)
            .collect::<Vec<_>>(),
        vec![7, 8]
    );
    assert!(model_animation_event_crossings(&animation, 0, 1.0, false, 900, 2_000).is_empty());
}

#[test]
fn model_light_selection_subtracts_model_radius() {
    let light = WorldDynamicLightUpload {
        position: [100.0, 0.0, 0.0],
        intensity: 200.0,
        attenuation: 1.0,
        light_type: 0,
        ..WorldDynamicLightUpload::default()
    };
    let styles = re_scene::LightStyleRuntime::default();

    let point_strength =
        model_light_selection_strength(&light, glam::Vec3::ZERO, 0.0, &styles).unwrap();
    let model_strength =
        model_light_selection_strength(&light, glam::Vec3::ZERO, 25.0, &styles).unwrap();

    assert!((point_strength - 100.0).abs() < 0.0001);
    assert!((model_strength - 125.0).abs() < 0.0001);
}

#[test]
fn relight_model_vertices_uses_current_scaled_positions() {
    let info = GpuModelDrawableInfo {
        drawable_index: 0,
        thing_index: 0,
        thing_guid: 1,
        thing_type: Some(0),
        parent_pose_drawable_index: None,
        frame_position: Some([0.0; 3]),
        frame_aux_vector: None,
        current_scale: [1.0; 3],
        has_prelit_colors: false,
        ambient_rgb: [0.0; 3],
        global_light_rgb: [0.0; 3],
        global_light_direction: [0.0, 0.0, -1.0],
        global_light_intensity: 0.0,
        global_light_style_id: 0,
        vertex_base: 0,
        vertex_count: 1,
        index_base: 0,
        vertex_room: 1,
        index_room: 0,
        lod_last_camera_depth: None,
        sector_index: None,
    };
    let light = WorldDynamicLightUpload {
        position: [10.0, 0.0, 0.0],
        color_rgb: [1.0, 0.0, 0.0],
        intensity: 255.0,
        attenuation: 10.0,
        light_type: 0,
        ..WorldDynamicLightUpload::default()
    };
    let styles = re_scene::LightStyleRuntime::default();
    let mut vertices = vec![ModelUploadVertex {
        position: [0.0, 0.0, 0.0],
        normal: [1.0, 0.0, 0.0],
        color_rgba: [0.0, 0.0, 0.0, 1.0],
        ..ModelUploadVertex::default()
    }];

    relight_model_vertices(&mut vertices, &info, [0.0; 3], &[light], &styles);
    let unscaled_red = vertices[0].color_rgba[0];
    vertices[0].position = [8.0, 0.0, 0.0];
    relight_model_vertices(&mut vertices, &info, [0.0; 3], &[light], &styles);

    assert!(vertices[0].color_rgba[0] > unscaled_red);
    assert_eq!(vertices[0].color_rgba[1], 0.0);
    assert_eq!(vertices[0].color_rgba[2], 0.0);
}

#[test]
fn relight_model_vertices_preserves_prelit_surface_colors() {
    let info = GpuModelDrawableInfo {
        drawable_index: 0,
        thing_index: 0,
        thing_guid: 1,
        thing_type: Some(0),
        parent_pose_drawable_index: None,
        frame_position: Some([0.0; 3]),
        frame_aux_vector: None,
        current_scale: [2.0; 3],
        has_prelit_colors: true,
        ambient_rgb: [0.0; 3],
        global_light_rgb: [1.0; 3],
        global_light_direction: [0.0, 0.0, -1.0],
        global_light_intensity: 255.0,
        global_light_style_id: 0,
        vertex_base: 0,
        vertex_count: 1,
        index_base: 0,
        vertex_room: 1,
        index_room: 0,
        lod_last_camera_depth: None,
        sector_index: None,
    };
    let mut vertices = vec![ModelUploadVertex {
        position: [4.0, 0.0, 0.0],
        normal: [1.0, 0.0, 0.0],
        color_rgba: [0.25, 0.5, 0.75, 1.0],
        ..ModelUploadVertex::default()
    }];

    relight_model_vertices(
        &mut vertices,
        &info,
        [1.0; 3],
        &[],
        &re_scene::LightStyleRuntime::default(),
    );

    assert_eq!(vertices[0].color_rgba, [0.25, 0.5, 0.75, 1.0]);
}

#[test]
fn model_light_type_three_uses_radius_cutoff_and_inverse_square() {
    let light = WorldDynamicLightUpload {
        position: [40.0, 0.0, 0.0],
        intensity: 800.0,
        radius: 35.0,
        attenuation: 0.5,
        light_type: 3,
        ..WorldDynamicLightUpload::default()
    };
    let styles = re_scene::LightStyleRuntime::default();
    let strength = model_light_selection_strength(&light, glam::Vec3::ZERO, 10.0, &styles).unwrap();

    assert!((strength - (800.0 / (30.0 * 0.5 * 30.0))).abs() < 0.0001);
    assert!(
        model_light_selection_strength(&light, glam::Vec3::new(-20.0, 0.0, 0.0), 10.0, &styles,)
            .is_none()
    );
}

#[test]
fn model_light_type_one_applies_cone_test() {
    let light = WorldDynamicLightUpload {
        position: [0.0, 0.0, 0.0],
        direction: [1.0, 0.0, 0.0],
        intensity: 200.0,
        radius: 100.0,
        attenuation: 1.0,
        light_type: 1,
        cone_dot: 0.8,
        ..WorldDynamicLightUpload::default()
    };
    let styles = re_scene::LightStyleRuntime::default();

    let inside =
        model_light_selection_strength(&light, glam::Vec3::new(50.0, 0.0, 0.0), 10.0, &styles)
            .unwrap();
    assert!((inside - 160.0).abs() < 0.0001);

    assert!(
        model_light_selection_strength(&light, glam::Vec3::new(0.0, 50.0, 0.0), 10.0, &styles,)
            .is_none()
    );
    assert!(
        model_light_selection_strength(&light, glam::Vec3::new(150.0, 0.0, 0.0), 10.0, &styles,)
            .is_none()
    );

    let zero_direction = WorldDynamicLightUpload {
        direction: [0.0; 3],
        cone_dot: 0.0,
        ..light
    };
    assert!(
        model_light_selection_strength(
            &zero_direction,
            glam::Vec3::new(50.0, 0.0, 0.0),
            10.0,
            &styles,
        )
        .is_none()
    );
}

#[test]
fn model_light_selection_radius_tracks_current_vertex_extent() {
    let vertices = [
        ModelUploadVertex {
            position: [-2.0, 0.0, 0.0],
            ..ModelUploadVertex::default()
        },
        ModelUploadVertex {
            position: [2.0, 0.0, 0.0],
            ..ModelUploadVertex::default()
        },
    ];

    let (center, radius) = model_center_and_radius(&vertices);

    assert_eq!(center, glam::Vec3::ZERO);
    assert!((radius - 2.0).abs() < 0.0001);
}

#[test]
fn model_takes_level_lights_only_from_its_own_sector() {
    // One level light listed by sectors 4 and 5, another listed only by sector 6, and a light
    // carried by a thing.
    let listed_in_4 = WorldDynamicLightUpload {
        thing_index: usize::MAX,
        sector_index: Some(4),
        position: [0.0, 0.0, 10.0],
        intensity: 200.0,
        attenuation: 1.0,
        ..WorldDynamicLightUpload::default()
    };
    let listed_in_5 = WorldDynamicLightUpload {
        sector_index: Some(5),
        ..listed_in_4
    };
    let other_sector = WorldDynamicLightUpload {
        sector_index: Some(6),
        position: [5.0, 0.0, 10.0],
        ..listed_in_4
    };
    let carried = WorldDynamicLightUpload {
        thing_index: 3,
        thing_guid: 9,
        sector_index: Some(6),
        position: [0.0, 5.0, 10.0],
        ..listed_in_4
    };
    let lights = [listed_in_4, listed_in_5, other_sector, carried];
    let styles = re_scene::LightStyleRuntime::default();

    let (indices, count) =
        strongest_model_light_indices(&lights, glam::Vec3::ZERO, 1.0, Some(4), &styles);
    let mut picked = indices[..count].to_vec();
    picked.sort_unstable();
    assert_eq!(picked, vec![0, 3]);

    let (indices, count) =
        strongest_model_light_indices(&lights, glam::Vec3::ZERO, 1.0, None, &styles);
    assert_eq!(&indices[..count], &[3]);
}

#[test]
fn rough_shadow_active_sector_filter_keeps_static_and_visible_dynamic_lights() {
    let static_nil = WorldDynamicLightUpload {
        thing_index: usize::MAX,
        sector_index: Some(4),
        intensity: 100.0,
        ..WorldDynamicLightUpload::default()
    };
    let visible_dynamic = WorldDynamicLightUpload {
        thing_index: 10,
        thing_guid: 20,
        sector_index: Some(7),
        intensity: 100.0,
        ..WorldDynamicLightUpload::default()
    };
    let hidden_dynamic = WorldDynamicLightUpload {
        thing_index: 11,
        thing_guid: 21,
        sector_index: Some(8),
        intensity: 100.0,
        ..WorldDynamicLightUpload::default()
    };
    let filtered = shadow_lights_for_active_sectors(
        &[static_nil, visible_dynamic, hidden_dynamic],
        &BTreeSet::from([7]),
    );

    assert_eq!(filtered, vec![static_nil, visible_dynamic]);
}

#[test]
fn thing_without_a_found_floor_keeps_its_shadow_sector() {
    let mut casters = vec![crate::WorldShadowCasterUpload {
        thing_index: 10,
        sector_index: Some(7),
        ..crate::WorldShadowCasterUpload::default()
    }];
    let sectors = BTreeMap::from([(10usize, None)]);

    assert_eq!(update_shadow_caster_sectors(&mut casters, &sectors, &[]), 0);
    assert_eq!(casters[0].sector_index, Some(7));
}

#[test]
fn moving_shadow_caster_updates_sector_and_global_light_gate() {
    let topology = (0..9)
        .map(|sector_index| re_scene::RenderLevelSectorTopologyPlan {
            flags: if sector_index == 8 { 0x0001_0000 } else { 0 },
            containment_planes: Vec::new(),
            portals: Vec::new(),
        })
        .collect::<Vec<_>>();
    let mut casters = vec![
        crate::WorldShadowCasterUpload {
            thing_index: 10,
            sector_index: Some(7),
            has_prelit_surface_state: false,
            uses_sector_global_light: false,
            ..crate::WorldShadowCasterUpload::default()
        },
        crate::WorldShadowCasterUpload {
            thing_index: 11,
            sector_index: Some(7),
            has_prelit_surface_state: true,
            uses_sector_global_light: false,
            ..crate::WorldShadowCasterUpload::default()
        },
    ];

    assert_eq!(
        update_shadow_caster_sectors(
            &mut casters,
            &BTreeMap::from([(10usize, Some(8u32)), (11usize, Some(8u32))]),
            &topology,
        ),
        2,
    );
    assert_eq!(casters[0].sector_index, Some(8));
    assert!(casters[0].uses_sector_global_light);
    assert_eq!(casters[1].sector_index, Some(8));
    assert!(!casters[1].uses_sector_global_light);

    assert_eq!(
        update_shadow_caster_sectors(
            &mut casters,
            &BTreeMap::from([(10usize, Some(7u32))]),
            &topology,
        ),
        1,
    );
    assert_eq!(casters[0].sector_index, Some(7));
    assert!(!casters[0].uses_sector_global_light);
}

#[test]
fn translating_full_shadow_distinguishes_relative_and_absolute_point_sources() {
    let mut relative = SilhouetteShadowUpload {
        center: [0.0, 0.0, 0.0],
        projection_center: [0.0, 0.0, 0.0],
        projection_direction: [0.0, 0.0, -1.0],
        projection_u_axis: [1.0, 0.0, 0.0],
        projection_v_axis: [0.0, 1.0, 0.0],
        projection_source: [0.0, 0.0, 100.0],
        projection_is_point: true,
        projection_source_relative: true,
        ..SilhouetteShadowUpload::default()
    };
    let mut absolute = relative.clone();
    absolute.projection_source_relative = false;

    let delta = glam::Vec3::new(10.0, 0.0, 0.0);
    assert!(!translate_silhouette_shadow_projection(
        &mut relative,
        delta
    ));
    assert_eq!(relative.projection_source, [10.0, 0.0, 100.0]);
    assert!(
        glam::Vec3::from_array(relative.projection_direction).distance(glam::Vec3::NEG_Z) < 0.0001
    );

    assert!(translate_silhouette_shadow_projection(&mut absolute, delta));
    assert_eq!(absolute.projection_source, [0.0, 0.0, 100.0]);
    assert!(
        glam::Vec3::from_array(absolute.projection_direction).distance(glam::Vec3::NEG_Z) > 0.01
    );
}

#[test]
fn silhouette_receiver_query_keeps_near_surfaces_and_merges_ranges() {
    let shadow = SilhouetteShadowUpload {
        center: [0.0, 0.0, 0.0],
        radius: 10.0,
        ..SilhouetteShadowUpload::default()
    };
    let receivers = vec![
        WorldShadowReceiverUpload {
            first_index: 0,
            index_count: 6,
            first_vertex: 0,
            vertex_count: 4,
            bounds_min: [-2.0, -2.0, -1.0],
            bounds_max: [2.0, 2.0, 1.0],
            plane: [0.0, 0.0, 1.0, 0.0],
            sector_index: 0,
            outline: Vec::new(),
            rough_shadow_allowed: true,
            takes_marks: true,
        },
        WorldShadowReceiverUpload {
            first_index: 6,
            index_count: 6,
            first_vertex: 4,
            vertex_count: 4,
            bounds_min: [5.0, -2.0, -1.0],
            bounds_max: [8.0, 2.0, 1.0],
            plane: [0.0, 0.0, 1.0, 0.0],
            sector_index: 0,
            outline: Vec::new(),
            rough_shadow_allowed: true,
            takes_marks: true,
        },
        WorldShadowReceiverUpload {
            first_index: 12,
            index_count: 6,
            first_vertex: 8,
            vertex_count: 4,
            bounds_min: [100.0, 100.0, 100.0],
            bounds_max: [110.0, 110.0, 110.0],
            plane: [0.0, 0.0, 1.0, 0.0],
            sector_index: 0,
            outline: Vec::new(),
            rough_shadow_allowed: true,
            takes_marks: true,
        },
    ];

    assert_eq!(
        silhouette_shadow_receiver_ranges(
            &shadow,
            &receivers,
            &shadow_receivers_by_sector(&receivers),
            4.0,
            &[],
            None
        ),
        vec![(0, 12)]
    );
}

#[test]
fn full_shadow_rasterizer_uses_ceil_and_half_open_spans() {
    let mut mask = vec![0u8; SILHOUETTE_SHADOW_MASK_SIZE * SILHOUETTE_SHADOW_MASK_SIZE];
    rasterize_silhouette_triangle(
        glam::Vec2::new(0.2, 0.2),
        glam::Vec2::new(3.2, 0.2),
        glam::Vec2::new(0.2, 3.2),
        glam::Vec2::ZERO,
        glam::Vec2::ONE,
        &mut mask,
    );

    let filled = mask
        .iter()
        .enumerate()
        .filter_map(|(index, &value)| {
            (value != 0).then_some((
                index % SILHOUETTE_SHADOW_MASK_SIZE,
                index / SILHOUETTE_SHADOW_MASK_SIZE,
            ))
        })
        .collect::<Vec<_>>();
    assert_eq!(filled, vec![(1, 1), (2, 1), (1, 2)]);
}

#[test]
fn a_part_put_away_is_missing_from_the_shadow() {
    let vertex = |x: f32, y: f32| ModelUploadVertex {
        position: [x, y, 0.0],
        ..Default::default()
    };
    // The body to the left and what it holds to the right.
    let vertices = [
        vertex(-9.0, -5.0),
        vertex(-1.0, -5.0),
        vertex(-1.0, 5.0),
        vertex(1.0, -5.0),
        vertex(9.0, -5.0),
        vertex(9.0, 5.0),
    ];
    let part = |drawable_index: usize| re_scene::upload::SilhouetteShadowSourceRangeUpload {
        drawable_index,
        vertex_base: drawable_index as u32 * 3,
        vertex_count: 3,
        first_index: drawable_index as u32 * 3,
        index_count: 3,
        two_sided: true,
        ..Default::default()
    };
    let shadow = SilhouetteShadowUpload {
        source_ranges: vec![part(0), part(1)],
        projection_direction: [0.0, 0.0, -1.0],
        projection_u_axis: [1.0, 0.0, 0.0],
        projection_v_axis: [0.0, 1.0, 0.0],
        projection_radius: 10.0,
        projection_half_extents: [10.0, 10.0],
        ..Default::default()
    };
    let size = SILHOUETTE_SHADOW_MASK_SIZE;
    let dark = |hidden: &BTreeSet<(usize, u32)>| {
        let mut rgba = vec![0; size * size * 4];
        rasterize_silhouette_shadow_mask_from_model_into(
            &shadow,
            hidden,
            &vertices,
            &[0, 1, 2, 0, 1, 2],
            &mut rgba,
            &mut vec![0; size * size],
            &mut Vec::new(),
        );
        let on_side = |right: bool| {
            let mut pixels = rgba.chunks_exact(4).enumerate();
            pixels.any(|(index, pixel)| pixel[3] != 0 && (index % size >= size / 2) == right)
        };
        [on_side(false), on_side(true)]
    };
    assert_eq!(dark(&BTreeSet::new()), [true, true]);
    assert_eq!(dark(&BTreeSet::from([(1, 0)])), [true, false]);
}

#[test]
fn silhouette_rasterizer_rejects_nonfinite_projected_vertex() {
    let mut mask = vec![0u8; SILHOUETTE_SHADOW_MASK_SIZE * SILHOUETTE_SHADOW_MASK_SIZE];
    rasterize_silhouette_triangle(
        glam::Vec2::splat(f32::NAN),
        glam::Vec2::new(20.0, 20.0),
        glam::Vec2::new(100.0, 100.0),
        glam::Vec2::ZERO,
        glam::Vec2::ONE,
        &mut mask,
    );
    assert!(mask.iter().all(|value| *value == 0));
}

#[test]
fn model_animation_drawable_uses_local_start_time_and_speed() {
    let drawable = GpuModelAnimationDrawable {
        vertex_base: 0,
        vertex_count: 0,
        drawable_index: Some(0),
        parent_pose_drawable_index: None,
        animation: ModelAnimationUpload::default(),
        animation_start_time_ms: 1_000,
        animation_speed: 2.0,
        looping: true,
        crossfade: None,
    };

    assert_eq!(drawable.local_animation_time_ms(900), 0);
    assert_eq!(drawable.local_animation_time_ms(1_000), 0);
    assert_eq!(drawable.local_animation_time_ms(1_125), 250);

    // Taken to its sixth frame it carries on from there.
    let mut drawable = drawable;
    drawable.move_to_frame(6.0, 1_500);
    assert_eq!(drawable.local_animation_time_ms(1_500), 200);
    assert_eq!(drawable.local_animation_time_ms(1_600), 400);
}

#[test]
fn non_looping_model_animation_saturates_before_first_wrap() {
    let drawable = GpuModelAnimationDrawable {
        vertex_base: 0,
        vertex_count: 0,
        drawable_index: Some(0),
        parent_pose_drawable_index: None,
        animation: ModelAnimationUpload {
            duration_ms: 30.0,
            ..ModelAnimationUpload::default()
        },
        animation_start_time_ms: 1_000,
        animation_speed: 1.0,
        looping: false,
        crossfade: None,
    };

    assert_eq!(drawable.local_animation_time_ms(1_500), 500);
    assert_eq!(drawable.local_animation_time_ms(2_000), 999);
    assert_eq!(drawable.local_animation_time_ms(9_000), 999);
}

#[test]
fn model_pose_world_matrix_applies_scale_rotation_and_translation() {
    let pose = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0];
    let matrix = model_pose_world_matrix(
        pose,
        [2.0, 3.0, 4.0],
        Some([10.0, 20.0, 30.0]),
        Some([0.0, 0.0, 90.0]),
    );
    let origin = mat34_transform_point(matrix, [0.0, 0.0, 0.0]);
    let x = mat34_transform_point(matrix, [1.0, 0.0, 0.0]);
    assert!((origin[0] - 1.0).abs() < 0.0001);
    assert!((origin[1] - 24.0).abs() < 0.0001);
    assert!((origin[2] - 46.0).abs() < 0.0001);
    assert!((x[0] - 1.0).abs() < 0.0001);
    assert!((x[1] - 26.0).abs() < 0.0001);
    assert!((x[2] - 46.0).abs() < 0.0001);
}

#[test]
fn lipsync_adds_both_mouth_vectors_to_mixer_rotation() {
    let animation = ModelAnimationUpload {
        mouth_shapes: vec![crate::ModelAnimationMouthShapeUpload {
            shape: 'a',
            bone_index: 0,
            rotation: [1.0, 2.0, 3.0],
            translation: [1.0, 2.0, 3.0],
            has_translation: true,
        }],
        ..ModelAnimationUpload::default()
    };
    let mut rotations = [[10.0, 0.0, 0.0]];

    apply_model_mouth_shape(&animation, 0, 0.25, &mut rotations);

    assert_eq!(rotations[0], [10.5, 1.0, 1.5]);
}

#[test]
fn replacing_model_animation_preserves_active_world_origin() {
    let active = ModelAnimationUpload {
        frame_position: Some([10.0, 20.0, 30.0]),
        frame_aux_vector: Some([0.0, 0.0, 45.0]),
        ..ModelAnimationUpload::default()
    };
    let mut next = ModelAnimationUpload {
        frame_position: Some([1.0, 2.0, 3.0]),
        frame_aux_vector: Some([0.0, 0.0, 0.0]),
        ..ModelAnimationUpload::default()
    };

    preserve_active_model_animation_origin(&mut next, &active);

    assert_eq!(next.frame_position, active.frame_position);
    assert_eq!(next.frame_aux_vector, active.frame_aux_vector);
}

#[test]
fn attachment_skinning_uses_parent_pose_and_child_inverse_bind() {
    let parent = ModelAnimationUpload {
        bones: vec![crate::ModelAnimationBoneUpload {
            rest_translate: [10.0, 0.0, 0.0],
            rest_matrix_inverse: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, -10.0, 0.0, 0.0],
            parent_id: -1,
        }],
        ..ModelAnimationUpload::default()
    };
    let child = ModelAnimationUpload {
        base_vertices: vec![crate::ModelAnimationVertexUpload {
            position: [0.0, 0.0, 0.0],
            normal: [0.0, 0.0, 1.0],
            weight: 1.0,
            bone_index: 0,
            can_blend_parent_bone: false,
        }],
        // Deliberately unrelated child rest translation. Child slots ignore this
        // for pose evaluation and use the parent's already evaluated pose, while
        // retaining this model's bind data.
        bones: vec![crate::ModelAnimationBoneUpload {
            rest_translate: [100.0, 0.0, 0.0],
            rest_matrix_inverse: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, -2.0, 0.0, 0.0],
            parent_id: -1,
        }],
        ..ModelAnimationUpload::default()
    };
    let mut vertices = vec![ModelUploadVertex::default()];
    let mut scratch = AnimationScratch::default();

    assert!(apply_model_animation_from_parent_pose(
        &mut vertices,
        0,
        1,
        &child,
        &parent,
        0,
        [1.0; 3],
        None,
        None,
        &mut scratch,
    ));

    assert!((vertices[0].position[0] - 8.0).abs() < 0.0001);
    assert!(vertices[0].position[1].abs() < 0.0001);
    assert!(vertices[0].position[2].abs() < 0.0001);
}

#[test]
fn validates_lightmap_payload_sizes() {
    let upload = RenderSceneUpload {
        scene_name: "scene".to_owned(),
        world: Some(WorldUploadPlan {
            level_name: "level".to_owned(),
            lightmaps: vec![LightmapUploadDesc {
                lightmap_index: 3,
                width: 2,
                height: 2,
                rgba_byte_len: 16,
                rgba_pixels: vec![0xff; 16].into(),
            }],
            ..WorldUploadPlan::default()
        }),
        ..RenderSceneUpload::default()
    };

    assert!(validate_lightmap_payloads(&upload).is_ok());
}

#[test]
fn rejects_lightmap_payload_size_mismatch() {
    let upload = RenderSceneUpload {
        scene_name: "scene".to_owned(),
        world: Some(WorldUploadPlan {
            level_name: "level".to_owned(),
            lightmaps: vec![LightmapUploadDesc {
                lightmap_index: 3,
                width: 2,
                height: 2,
                rgba_byte_len: 12,
                rgba_pixels: vec![0xff; 12].into(),
            }],
            ..WorldUploadPlan::default()
        }),
        ..RenderSceneUpload::default()
    };

    assert_eq!(
        validate_lightmap_payloads(&upload),
        Err(GpuUploadError::LightmapPayloadSizeMismatch {
            name: "level:lightmap:3".to_owned(),
            width: 2,
            height: 2,
            actual_bytes: 12,
            expected_bytes: 16,
        })
    );
}

#[test]
fn validates_bitmap_payload_sizes() {
    let textures = vec![BitmapTextureUpload {
        name: "brick".to_owned(),
        resolved_path: r"materials\brick.tga".to_owned(),
        width: 2,
        height: 2,
        rgba_pixels: vec![0xff; 16].into(),
        mip_levels: [].into(),
        no_mip: false,
        user_count: 1,
    }];

    assert!(validate_bitmap_payloads(&textures).is_ok());
}

#[test]
fn rejects_bitmap_payload_size_mismatch() {
    let textures = vec![BitmapTextureUpload {
        name: "brick".to_owned(),
        resolved_path: r"materials\brick.tga".to_owned(),
        width: 2,
        height: 2,
        rgba_pixels: vec![0xff; 12].into(),
        mip_levels: [].into(),
        no_mip: false,
        user_count: 1,
    }];

    assert_eq!(
        validate_bitmap_payloads(&textures),
        Err(GpuUploadError::BitmapPayloadSizeMismatch {
            name: "brick".to_owned(),
            width: 2,
            height: 2,
            actual_bytes: 12,
            expected_bytes: 16,
        })
    );
}

#[test]
fn generates_capped_bitmap_mip_levels() {
    let rgba = vec![
        255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
    ];
    let levels = generate_bitmap_mip_levels(
        2,
        2,
        &rgba,
        BitmapMipOptions {
            max_mips: 2,
            ..BitmapMipOptions::default()
        },
    );

    assert_eq!(levels.len(), 1);
    assert_eq!(levels[0].width, 1);
    assert_eq!(levels[0].height, 1);
    assert_eq!(levels[0].rgba_pixels, vec![128, 128, 128, 255]);
}

#[test]
fn prepares_bitmap_base_from_max_mip_size() {
    let rgba = vec![0xff; 4 * 4 * 4];
    let prepared = prepare_bitmap_texture_mips(
        4,
        4,
        &rgba,
        BitmapMipOptions {
            max_mip_size: 2,
            max_mips: 2,
            skip_mips: 0,
        },
    );

    assert_eq!(prepared.width, 2);
    assert_eq!(prepared.height, 2);
    assert_eq!(prepared.rgba_pixels.len(), 2 * 2 * 4);
    assert_eq!(prepared.mip_levels.len(), 1);
    assert_eq!(prepared.mip_levels[0].width, 1);
    assert_eq!(prepared.mip_levels[0].height, 1);
}

#[test]
fn prepares_bitmap_base_from_skip_mips() {
    let rgba = vec![0xff; 4 * 4 * 4];
    let prepared = prepare_bitmap_texture_mips(
        4,
        4,
        &rgba,
        BitmapMipOptions {
            max_mip_size: 512,
            max_mips: 1,
            skip_mips: 1,
        },
    );

    assert_eq!(prepared.width, 2);
    assert_eq!(prepared.height, 2);
    assert!(prepared.mip_levels.is_empty());
}

#[test]
fn held_model_animation_stays_on_its_first_frame_without_events() {
    let drawable = GpuModelAnimationDrawable {
        vertex_base: 0,
        vertex_count: 0,
        drawable_index: Some(0),
        parent_pose_drawable_index: None,
        animation: ModelAnimationUpload {
            duration_ms: 30.0,
            event_tags: vec![ModelAnimationEventUpload {
                frame: 5.0,
                tag_type: 1,
            }],
            hold_first_frame: true,
            ..ModelAnimationUpload::default()
        },
        animation_start_time_ms: 0,
        animation_speed: 1.0,
        looping: true,
        crossfade: None,
    };

    assert_eq!(drawable.local_animation_time_ms(0), 0);
    assert_eq!(drawable.local_animation_time_ms(5_000), 0);
    assert!(
        model_animation_event_crossings(&drawable.animation, 0, 1.0, true, 0, 5_000).is_empty()
    );
}

#[test]
fn a_full_shadow_falls_only_on_surfaces_the_light_faces_and_the_cast_box_lies_before() {
    // A point light 100 above a caster of radius 10 standing on the floor at z = 0.
    let shadow = SilhouetteShadowUpload {
        projection_center: [0.0, 0.0, 20.0],
        projection_direction: [0.0, 0.0, -1.0],
        projection_u_axis: [1.0, 0.0, 0.0],
        projection_v_axis: [0.0, 1.0, 0.0],
        projection_half_extents: [20.0, 15.0],
        projection_source: [0.0, 0.0, 100.0],
        projection_is_point: true,
        receiver_extent: 20.0,
        ..SilhouetteShadowUpload::default()
    };
    let corners = full_shadow_frame_corners(&shadow).expect("frame");
    // The box is at the light, pushed 40 further away from the caster.
    assert!(
        corners
            .iter()
            .all(|corner| (corner.z - 140.0).abs() < 0.001)
    );
    let direction = glam::Vec3::NEG_Z;
    // The floor below, facing up.
    assert!(full_shadow_falls_on_receiver(
        &corners,
        direction,
        [0.0, 0.0, 1.0, 0.0]
    ));
    // A wall right beside the caster that the light shines on: the box at the light is
    // well in front of it.
    let slanted = glam::Vec3::new(-1.0, 0.0, -1.0).normalize();
    assert!(full_shadow_falls_on_receiver(
        &corners,
        slanted,
        [1.0, 0.0, 0.0, -50.0]
    ));
    // A floor seen from below (facing down) is not lit by this light.
    assert!(!full_shadow_falls_on_receiver(
        &corners,
        direction,
        [0.0, 0.0, -1.0, 100.0]
    ));
    // A surface the box straddles gets none of it.
    assert!(!full_shadow_falls_on_receiver(
        &corners,
        slanted,
        [1.0, 0.0, 0.0, 10.0]
    ));
    // A ceiling above the box is behind it.
    assert!(!full_shadow_falls_on_receiver(
        &corners,
        direction,
        [0.0, 0.0, 1.0, 200.0]
    ));
    // Without the collision-sized frame nothing is tested.
    assert!(full_shadow_frame_corners(&SilhouetteShadowUpload::default()).is_none());
}

#[test]
fn a_full_shadow_skips_surfaces_its_caster_stands_behind() {
    // Light to the -x side, caster at the origin; two walls facing -x towards the light, one
    // beyond the caster (x = 30) and one between the light and the caster (x = -30).
    let shadow = SilhouetteShadowUpload {
        projection_center: [0.0, 0.0, 30.0],
        projection_direction: [1.0, 0.0, 0.0],
        projection_u_axis: [0.0, 1.0, 0.0],
        projection_v_axis: [0.0, 0.0, 1.0],
        projection_half_extents: [20.0, 30.0],
        projection_source: [-200.0, 0.0, 30.0],
        projection_is_point: true,
        receiver_center: [0.0, 0.0, 0.0],
        receiver_extent: 40.0,
        ..SilhouetteShadowUpload::default()
    };
    let wall = |first_index: u32, x: f32| WorldShadowReceiverUpload {
        first_index,
        index_count: 6,
        first_vertex: 0,
        vertex_count: 4,
        bounds_min: [x, -50.0, 0.0],
        bounds_max: [x, 50.0, 100.0],
        plane: [-1.0, 0.0, 0.0, -x],
        sector_index: 0,
        outline: Vec::new(),
        rough_shadow_allowed: true,
        takes_marks: true,
    };
    let receivers = vec![wall(0, 30.0), wall(6, -30.0)];

    assert_eq!(
        silhouette_shadow_receiver_ranges(
            &shadow,
            &receivers,
            &shadow_receivers_by_sector(&receivers),
            4.0,
            &[],
            None
        ),
        vec![(0, 6)]
    );
}

#[test]
fn full_shadow_receivers_are_found_through_portals_the_caster_is_near() {
    // Light high to the -x side; caster in sector 0 at the origin. Sector 1 lies beyond a
    // portal at x = 40 (facing back into sector 0), sector 2 beyond one at x = -500.
    let shadow = SilhouetteShadowUpload {
        projection_center: [0.0, 0.0, 30.0],
        projection_direction: glam::Vec3::new(1.0, 0.0, -1.0).normalize().to_array(),
        projection_u_axis: [0.0, 1.0, 0.0],
        projection_v_axis: glam::Vec3::new(1.0, 0.0, 1.0).normalize().to_array(),
        projection_half_extents: [20.0, 30.0],
        projection_source: [-300.0, 0.0, 330.0],
        projection_is_point: true,
        receiver_center: [0.0, 0.0, 0.0],
        receiver_extent: 40.0,
        ..SilhouetteShadowUpload::default()
    };
    let floor = |first_index: u32, sector_index: u32, x0: f32, x1: f32| WorldShadowReceiverUpload {
        first_index,
        index_count: 6,
        plane: [0.0, 0.0, 1.0, 0.0],
        sector_index,
        outline: vec![
            [x0, -50.0, 0.0],
            [x1, -50.0, 0.0],
            [x1, 50.0, 0.0],
            [x0, 50.0, 0.0],
        ],
        bounds_min: [x0, -50.0, 0.0],
        bounds_max: [x1, 50.0, 0.0],
        ..WorldShadowReceiverUpload::default()
    };
    let receivers = vec![
        floor(0, 0, -40.0, 40.0),
        floor(6, 1, 40.0, 120.0),
        // Far past the caster's reach on its own plane.
        floor(12, 1, 400.0, 500.0),
        floor(18, 2, -600.0, -500.0),
    ];
    let portal = |linked: u32, x: f32, facing: f32| re_scene::RenderLevelPortalPlan {
        linked_sector_index: Some(linked),
        vertices: [[x, 0.0, 0.0]; 4],
        plane_point: [x, 0.0, 0.0],
        plane_normal: [facing, 0.0, 0.0],
    };
    let sector = |portals| re_scene::RenderLevelSectorTopologyPlan {
        flags: 0,
        containment_planes: Vec::new(),
        portals,
    };
    let topology = vec![
        sector(vec![portal(1, 40.0, -1.0), portal(2, -500.0, 1.0)]),
        sector(Vec::new()),
        sector(Vec::new()),
    ];

    assert_eq!(
        silhouette_shadow_receiver_ranges(
            &shadow,
            &receivers,
            &shadow_receivers_by_sector(&receivers),
            4.0,
            &topology,
            Some(0)
        ),
        vec![(0, 12)]
    );
}

#[test]
fn a_point_is_within_reach_of_an_outline_up_to_the_reach_past_its_edges() {
    let square = [
        [0.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        [10.0, 10.0, 0.0],
        [0.0, 10.0, 0.0],
    ];
    let up = glam::Vec3::Z;
    assert!(outline_within_reach(
        &square,
        up,
        glam::Vec3::new(5.0, 5.0, 0.0),
        1.0
    ));
    assert!(outline_within_reach(
        &square,
        up,
        glam::Vec3::new(14.0, 5.0, 0.0),
        5.0
    ));
    assert!(!outline_within_reach(
        &square,
        up,
        glam::Vec3::new(16.0, 5.0, 0.0),
        5.0
    ));
    // The winding does not matter.
    let mut reversed = square;
    reversed.reverse();
    assert!(!outline_within_reach(
        &reversed,
        up,
        glam::Vec3::new(16.0, 5.0, 0.0),
        5.0
    ));
    assert!(outline_within_reach(
        &reversed,
        up,
        glam::Vec3::new(14.0, 5.0, 0.0),
        5.0
    ));
}

#[test]
fn models_carry_on_with_their_clips_in_a_changed_scene() {
    let clip = |drawable_index, name: &str, start| GpuModelAnimationDrawable {
        vertex_base: 100,
        vertex_count: 3,
        drawable_index: Some(drawable_index),
        parent_pose_drawable_index: None,
        animation: ModelAnimationUpload {
            name: name.into(),
            ..Default::default()
        },
        animation_start_time_ms: start,
        animation_speed: 1.5,
        looping: true,
        crossfade: None,
    };
    let drawable = |drawable_index, vertex_base| GpuModelDrawableInfo {
        drawable_index,
        thing_index: drawable_index,
        thing_guid: 1,
        thing_type: None,
        parent_pose_drawable_index: None,
        frame_position: None,
        frame_aux_vector: None,
        current_scale: [1.0; 3],
        has_prelit_colors: false,
        ambient_rgb: [0.0; 3],
        global_light_rgb: [0.0; 3],
        global_light_direction: [0.0; 3],
        global_light_intensity: 0.0,
        global_light_style_id: 0,
        vertex_base,
        vertex_count: 3,
        index_base: 0,
        vertex_room: 0,
        index_room: 0,
        lod_last_camera_depth: None,
        sector_index: None,
    };
    let drawables = [
        drawable(0, 0),
        drawable(1, 3),
        drawable(2, 6),
        drawable(3, 9),
    ];
    let shown = [
        clip(0, "stand", 5_130),
        clip(1, "walk", 40),
        clip(2, "nod", 7),
        clip(9, "gone", 1),
    ];
    let mut fresh = vec![clip(0, "stand", 0), clip(1, "stand", 0), clip(3, "fall", 0)];

    carry_model_animations(&mut fresh, &shown, &drawables, &[1]);

    let clips = fresh
        .iter()
        .map(|clip| {
            let name = clip.animation.name.as_str();
            (
                clip.drawable_index,
                name,
                clip.animation_start_time_ms,
                clip.vertex_base,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        clips,
        [
            (Some(0), "stand", 5_130, 0),
            (Some(1), "stand", 0, 100),
            (Some(3), "fall", 0, 100),
            (Some(2), "nod", 7, 6),
        ]
    );
}
