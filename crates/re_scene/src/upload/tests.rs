use super::*;

#[test]
fn shadowblob_radius_uses_authored_collision_radius_without_render_bounds_clamp() {
    assert_eq!(world_shadowblob_radius(20.0f32.to_bits()), Some(25.0));
    assert_eq!(world_shadowblob_radius(100.0f32.to_bits()), Some(125.0));
    assert_eq!(world_shadowblob_radius(0.0f32.to_bits()), None);
    assert_eq!(world_shadowblob_radius(f32::NAN.to_bits()), None);
}

#[test]
fn synthetic_rough_shadow_uses_point_light_alpha() {
    let caster = WorldShadowCaster {
        thing_guid: 1,
        thing_index: 0,
        sector_index: None,
        position: glam::Vec3::new(0.0, 0.0, 4.0),
        radius: 25.0,
        collide_type: 1,
        collide_radius: 20.0,
        collide_height: 40.0,
        model_radius: 30.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
        source: RoughShadowSource::Point {
            position: glam::Vec3::ZERO,
            anchor: glam::Vec3::ZERO,
            relative: false,
            radius: 100.0,
            alpha: 0.0,
        },
    };
    let source = synthetic_rough_shadow_source(caster);
    let expected_distance = (50.0f32 * 50.0 + 50.0 * 50.0 + 100.0 * 100.0).sqrt();
    let expected = 1.0 - ((expected_distance - 20.0) / 350.0).clamp(0.0, 1.0);
    assert!((rough_shadow_source_alpha(source) - expected).abs() < 0.0001);
}

#[test]
fn rough_shadow_projected_quad_maps_corner_uvs() {
    let caster = WorldShadowCaster {
        thing_guid: 1,
        thing_index: 0,
        sector_index: None,
        position: glam::Vec3::new(0.0, 0.0, 14.0),
        radius: 25.0,
        collide_type: 1,
        collide_radius: 20.0,
        collide_height: 40.0,
        model_radius: 30.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
        source: RoughShadowSource::Point {
            position: glam::Vec3::new(-10.0, 0.0, 20.0),
            anchor: glam::Vec3::new(-10.0, 0.0, 20.0),
            relative: false,
            radius: 100.0,
            alpha: 0.2,
        },
    };
    let quad =
        rough_shadow_projected_quad(caster, glam::Vec3::ZERO, glam::Vec3::Z).expect("projection");
    assert!(quad.iter().all(|point| point.z.abs() < 0.0001));
    let (center, dual_u, dual_v, _) = projected_shadow_dual_basis(quad).expect("basis");
    let expected = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    for (point, expected_uv) in quad.iter().zip(expected) {
        let delta = *point - center;
        let uv = [0.5 + delta.dot(dual_u) * 0.5, 0.5 + delta.dot(dual_v) * 0.5];
        assert!((uv[0] - expected_uv[0]).abs() < 0.0001);
        assert!((uv[1] - expected_uv[1]).abs() < 0.0001);
    }
}

#[test]
fn shadow_extent_uses_collision_shape_without_model_radius_fallback() {
    let base = WorldShadowCaster {
        thing_guid: 1,
        thing_index: 0,
        sector_index: None,
        position: glam::Vec3::new(0.0, 0.0, 24.0),
        radius: 125.0,
        collide_type: 0,
        collide_radius: 0.0,
        collide_height: 0.0,
        model_radius: 500.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
        source: RoughShadowSource::Directional {
            direction: glam::Vec3::NEG_Z,
            alpha: ROUGH_DIRECTIONAL_ALPHA,
        },
    };
    assert_eq!(shadow_half_width(&base), None);
    assert_eq!(shadow_receiver_extent(&base), None);
    assert!(rough_shadow_projected_quad(base, glam::Vec3::ZERO, glam::Vec3::Z).is_none());

    let sphere = WorldShadowCaster {
        collide_type: 1,
        collide_radius: 20.0,
        collide_height: 80.0,
        ..base
    };
    assert_eq!(shadow_half_width(&sphere), Some(25.0));
    assert_eq!(shadow_receiver_extent(&sphere), Some(20.0));

    let cylinder = WorldShadowCaster {
        collide_type: 2,
        ..sphere
    };
    assert_eq!(shadow_half_width(&cylinder), Some(25.0));
    assert_eq!(shadow_receiver_extent(&cylinder), Some(80.0));
}

fn test_shadowblob_for_caster(
    caster: WorldShadowCaster,
    receiver_vertices: &[glam::Vec3],
) -> WorldShadowblobUpload {
    let (center, radius, alpha, u_axis, v_axis) =
        world_shadowblob_projection(&caster, receiver_vertices, 4.0).expect("projection");
    WorldShadowblobUpload {
        thing_guid: caster.thing_guid,
        thing_index: caster.thing_index,
        first_index: 0,
        index_count: receiver_vertices.len() as u32,
        center,
        radius,
        alpha,
        u_axis,
        v_axis,
        runtime: world_shadowblob_runtime_from_caster(caster),
    }
}

#[test]
fn moving_rough_shadow_keeps_synthetic_source_relative_to_thing() {
    let receiver = [
        glam::Vec3::new(-500.0, -500.0, 0.0),
        glam::Vec3::new(500.0, -500.0, 0.0),
        glam::Vec3::new(500.0, 500.0, 0.0),
        glam::Vec3::new(-500.0, 500.0, 0.0),
    ];
    let mut base = WorldShadowCaster {
        thing_guid: 7,
        thing_index: 3,
        sector_index: None,
        position: glam::Vec3::new(0.0, 0.0, 24.0),
        radius: 25.0,
        collide_type: 1,
        collide_radius: 20.0,
        collide_height: 40.0,
        model_radius: 30.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
        source: RoughShadowSource::Directional {
            direction: glam::Vec3::NEG_Z,
            alpha: 0.2,
        },
    };
    base.source = synthetic_rough_shadow_source(base);
    let mut blob = test_shadowblob_for_caster(base, &receiver);
    let old_center = glam::Vec3::from_array(blob.center);
    let old_u = blob.u_axis;
    let old_v = blob.v_axis;
    let delta = glam::Vec3::new(30.0, -12.0, 0.0);

    assert!(translate_world_shadowblob_for_receiver(
        &mut blob, delta, &receiver, 4.0,
    ));

    let shift = glam::Vec3::from_array(blob.center) - old_center;
    assert!((shift - delta).length() < 0.001);
    assert!(
        (glam::Vec3::from_array(blob.u_axis) - glam::Vec3::from_array(old_u)).length() < 0.0001
    );
    assert!(
        (glam::Vec3::from_array(blob.v_axis) - glam::Vec3::from_array(old_v)).length() < 0.0001
    );
}

#[test]
fn moving_rough_shadow_reaims_toward_authored_point_light() {
    let receiver = [
        glam::Vec3::new(-500.0, -500.0, 0.0),
        glam::Vec3::new(500.0, -500.0, 0.0),
        glam::Vec3::new(500.0, 500.0, 0.0),
        glam::Vec3::new(-500.0, 500.0, 0.0),
    ];
    let anchor = glam::Vec3::new(-80.0, 15.0, 120.0);
    let mut caster = WorldShadowCaster {
        thing_guid: 8,
        thing_index: 4,
        sector_index: None,
        position: glam::Vec3::new(0.0, 0.0, 24.0),
        radius: 25.0,
        collide_type: 1,
        collide_radius: 20.0,
        collide_height: 40.0,
        model_radius: 30.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
        source: RoughShadowSource::Directional {
            direction: glam::Vec3::NEG_Z,
            alpha: 0.2,
        },
    };
    let position = adjusted_point_shadow_position(caster, anchor).unwrap();
    caster.source = RoughShadowSource::Point {
        position,
        anchor,
        relative: false,
        radius: 300.0,
        alpha: point_rough_shadow_alpha(caster, position, 300.0).unwrap(),
    };
    let mut blob = test_shadowblob_for_caster(caster, &receiver);
    let old_center = glam::Vec3::from_array(blob.center);
    let old_u = blob.u_axis;
    let delta = glam::Vec3::new(35.0, 20.0, 0.0);

    assert!(translate_world_shadowblob_for_receiver(
        &mut blob, delta, &receiver, 4.0,
    ));

    let shift = glam::Vec3::from_array(blob.center) - old_center;
    assert!((shift - delta).length() > 0.01);
    assert_ne!(blob.u_axis, old_u);
    assert_eq!(blob.runtime.source_anchor, anchor.to_array());
}

#[test]
fn moving_rough_shadow_rebuilds_receiver_membership_and_skips_blocked_surfaces() {
    let mut caster = WorldShadowCaster {
        thing_guid: 9,
        thing_index: 5,
        sector_index: None,
        position: glam::Vec3::new(0.0, 0.0, 24.0),
        radius: 25.0,
        collide_type: 1,
        collide_radius: 20.0,
        collide_height: 40.0,
        model_radius: 30.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
        source: RoughShadowSource::Directional {
            direction: glam::Vec3::NEG_Z,
            alpha: 0.2,
        },
    };
    caster.source = synthetic_rough_shadow_source(caster);
    let mut source = WorldShadowSourceUpload {
        thing_guid: caster.thing_guid,
        thing_index: caster.thing_index,
        runtime: world_shadowblob_runtime_from_caster(caster),
    };
    let quad = [
        [250.0, -50.0, 0.0],
        [350.0, -50.0, 0.0],
        [350.0, 50.0, 0.0],
        [250.0, 50.0, 0.0],
    ];
    let mut world_vertices = Vec::new();
    for _ in 0..2 {
        world_vertices.extend(quad.into_iter().map(|position| WorldUploadVertex {
            position,
            ..WorldUploadVertex::default()
        }));
    }
    let receivers = vec![
        WorldShadowReceiverUpload {
            first_index: 0,
            index_count: 6,
            first_vertex: 0,
            vertex_count: 4,
            bounds_min: [250.0, -50.0, 0.0],
            bounds_max: [350.0, 50.0, 0.0],
            plane: [0.0, 0.0, 1.0, 0.0],
            sector_index: 0,
            outline: Vec::new(),
            rough_shadow_allowed: true,
        },
        WorldShadowReceiverUpload {
            first_index: 6,
            index_count: 6,
            first_vertex: 4,
            vertex_count: 4,
            bounds_min: [250.0, -50.0, 0.0],
            bounds_max: [350.0, 50.0, 0.0],
            plane: [0.0, 0.0, 1.0, 0.0],
            sector_index: 0,
            outline: Vec::new(),
            rough_shadow_allowed: false,
        },
    ];

    assert!(
        world_shadowblobs_for_runtime_sources(&[source], &receivers, &world_vertices, 4.0,)
            .is_empty()
    );

    assert!(translate_world_shadow_source(
        &mut source,
        glam::Vec3::new(300.0, 0.0, 0.0),
    ));
    let moved = world_shadowblobs_for_runtime_sources(&[source], &receivers, &world_vertices, 4.0);
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].first_index, 0);
    assert_eq!(moved[0].thing_guid, 9);
}

#[test]
fn moving_rough_shadow_reselects_authored_light_and_synthetic_fallback() {
    let mut casters = vec![WorldShadowCasterUpload {
        thing_guid: 10,
        thing_index: 6,
        sector_index: None,
        position: [0.0, 0.0, 24.0],
        radius: 25.0,
        collide_type: 1,
        collide_radius: 20.0,
        collide_height: 40.0,
        model_radius: 30.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
    }];
    let light = WorldDynamicLightUpload {
        thing_index: usize::MAX,
        sector_index: None,
        thing_guid: 0,
        position: [300.0, 0.0, 120.0],
        direction: [0.0, 0.0, -1.0],
        color_rgb: [1.0, 1.0, 1.0],
        intensity: 200.0,
        radius: 350.0,
        attenuation: 1.0,
        light_type: 0,
        cone_dot: 0.0,
        style_id: 0,
    };
    let base = world_shadow_caster_from_upload(casters[0]).expect("caster");
    let synthetic = WorldShadowSourceUpload {
        thing_guid: base.thing_guid,
        thing_index: base.thing_index,
        runtime: world_shadowblob_runtime_from_caster(WorldShadowCaster {
            source: synthetic_rough_shadow_source(base),
            ..base
        }),
    };
    let mut sources = vec![synthetic];
    let light_styles = crate::LightStyleRuntime::default();
    assert_eq!(sources[0].runtime.source_kind, 1);

    assert!(translate_world_shadow_casters_and_reselect_sources(
        &mut casters,
        &mut sources,
        &[light],
        None,
        &light_styles,
        6,
        glam::Vec3::new(250.0, 0.0, 0.0),
        8,
        4,
    ));
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].runtime.source_kind, 0);
    assert_eq!(sources[0].runtime.source_anchor, light.position);

    assert!(translate_world_shadow_casters_and_reselect_sources(
        &mut casters,
        &mut sources,
        &[light],
        None,
        &light_styles,
        6,
        glam::Vec3::new(-500.0, 0.0, 0.0),
        8,
        4,
    ));
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].runtime.source_kind, 1);
}

#[test]
fn rough_shadow_runtime_ranking_applies_styles_except_directional() {
    let caster = WorldShadowCaster {
        thing_guid: 11,
        thing_index: 7,
        sector_index: None,
        position: glam::Vec3::new(0.0, 0.0, 24.0),
        radius: 25.0,
        collide_type: 1,
        collide_radius: 20.0,
        collide_height: 40.0,
        model_radius: 30.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
        source: RoughShadowSource::Directional {
            direction: glam::Vec3::NEG_Z,
            alpha: ROUGH_DIRECTIONAL_ALPHA,
        },
    };
    let point = WorldDynamicLightUpload {
        position: [40.0, 0.0, 100.0],
        direction: [0.0, 0.0, -1.0],
        intensity: 200.0,
        radius: 350.0,
        attenuation: 1.0,
        light_type: 0,
        style_id: 1,
        ..WorldDynamicLightUpload::default()
    };
    let directional = WorldDynamicLightUpload {
        direction: [0.0, 0.0, -1.0],
        intensity: 200.0,
        light_type: 2,
        style_id: 1,
        ..WorldDynamicLightUpload::default()
    };
    let mut styles = crate::LightStyleRuntime::default();
    styles.set_enabled(1, false);

    assert!(rough_shadow_selection_strength_upload(caster, &point, &styles).is_none());
    assert_eq!(
        rough_shadow_selection_strength_upload(caster, &directional, &styles),
        Some(200.0),
    );
}

#[test]
fn shadow_fast_length_matches_5f3759df_one_step_path() {
    let (length, normalized) =
        fast_length_and_normalized(glam::Vec3::new(100.0, 0.0, 0.0)).expect("fast length");

    assert!((length - 99.836_119_724_570_74).abs() < 1.0e-9);
    assert!((normalized.x - 0.998_361_2).abs() < 1.0e-6);
    assert_eq!(normalized.y, 0.0);
    assert_eq!(normalized.z, 0.0);
}

#[test]
fn shadow_selection_uses_collision_extent_not_model_radius() {
    let base = WorldShadowCaster {
        thing_guid: 12,
        thing_index: 8,
        sector_index: None,
        position: glam::Vec3::new(0.0, 0.0, 4.0),
        radius: 25.0,
        collide_type: 1,
        collide_radius: 10.0,
        collide_height: 40.0,
        model_radius: 1.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
        source: RoughShadowSource::Directional {
            direction: glam::Vec3::NEG_Z,
            alpha: ROUGH_DIRECTIONAL_ALPHA,
        },
    };
    let huge_model_radius = WorldShadowCaster {
        model_radius: 1_000.0,
        ..base
    };

    let first = rough_shadow_selection_strength_fields(
        base,
        [50.0, 0.0, 0.0],
        [0.0, 0.0, -1.0],
        100.0,
        100.0,
        1.0,
        3,
        0.0,
    )
    .expect("type-3 strength");
    let second = rough_shadow_selection_strength_fields(
        huge_model_radius,
        [50.0, 0.0, 0.0],
        [0.0, 0.0, -1.0],
        100.0,
        100.0,
        1.0,
        3,
        0.0,
    )
    .expect("type-3 strength");

    assert_eq!(first, second);
    assert!(first > 0.05);
}

#[test]
fn shadow_light_ranking_casts_strongest_first_directional_last() {
    let mut ranked = vec![
        (90.0, 0u32),
        (20.0, 0u32),
        (70.0, 2u32),
        (50.0, 1u32),
        (10.0, 3u32),
    ];

    retain_and_order_shadow_lights(&mut ranked, 4, |(_, light_type)| *light_type);

    // The four strongest candidates are retained first, dropping 10, then
    // non-directionals are sorted strongest-first and type-2 last.
    assert_eq!(ranked, vec![(90.0, 0), (50.0, 1), (20.0, 0), (70.0, 2)]);
}

#[test]
fn sector_global_light_does_not_displace_full_local_set() {
    let mut ranked = vec![(30.0, 0u32), (40.0, 1u32)];

    retain_and_order_shadow_lights_with_global(
        &mut ranked,
        Some((1_000.0, 2u32)),
        2,
        |(_, light_type)| *light_type,
    );

    assert_eq!(ranked, vec![(40.0, 1), (30.0, 0)]);
}

#[test]
fn sector_global_shadow_light_requires_sector_flag_10000() {
    let mut caster = WorldShadowCaster {
        thing_guid: 41,
        thing_index: 5,
        sector_index: None,
        position: glam::Vec3::new(0.0, 0.0, 24.0),
        radius: 25.0,
        collide_type: 1,
        collide_radius: 20.0,
        collide_height: 40.0,
        model_radius: 30.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
        source: RoughShadowSource::Directional {
            direction: glam::Vec3::NEG_Z,
            alpha: ROUGH_DIRECTIONAL_ALPHA,
        },
    };
    let global = WorldDynamicLightUpload {
        direction: [0.25, 0.0, -1.0],
        intensity: 180.0,
        light_type: 2,
        ..WorldDynamicLightUpload::default()
    };
    let styles = crate::LightStyleRuntime::default();

    let without_flag =
        rough_shadow_casters_for_uploaded_lights(caster, &[], Some(global), &styles, 8, 4);
    assert_eq!(without_flag.len(), 1);
    assert!(matches!(
        without_flag[0].source,
        RoughShadowSource::Point { relative: true, .. }
    ));

    caster.uses_sector_global_light = true;
    let with_flag =
        rough_shadow_casters_for_uploaded_lights(caster, &[], Some(global), &styles, 8, 4);
    assert_eq!(with_flag.len(), 1);
    assert!(matches!(
        with_flag[0].source,
        RoughShadowSource::Directional { .. }
    ));
}

#[test]
fn prelit_shadow_selection_skips_static_nil_lights_but_keeps_dynamic_lights() {
    let caster = WorldShadowCaster {
        thing_guid: 52,
        thing_index: 6,
        sector_index: None,
        position: glam::Vec3::new(0.0, 0.0, 24.0),
        radius: 25.0,
        collide_type: 1,
        collide_radius: 20.0,
        collide_height: 40.0,
        model_radius: 30.0,
        has_prelit_surface_state: true,
        uses_sector_global_light: false,
        source: RoughShadowSource::Directional {
            direction: glam::Vec3::NEG_Z,
            alpha: ROUGH_DIRECTIONAL_ALPHA,
        },
    };
    let static_nil_light = WorldDynamicLightUpload {
        thing_index: usize::MAX,
        sector_index: None,
        intensity: 220.0,
        radius: 400.0,
        attenuation: 1.0,
        ..WorldDynamicLightUpload::default()
    };
    let dynamic_thing_light = WorldDynamicLightUpload {
        thing_index: 99,
        sector_index: None,
        thing_guid: 100,
        intensity: 180.0,
        radius: 400.0,
        attenuation: 1.0,
        ..WorldDynamicLightUpload::default()
    };

    assert!(!shadow_light_allowed_for_caster(caster, &static_nil_light));
    assert!(shadow_light_allowed_for_caster(
        caster,
        &dynamic_thing_light
    ));
}

#[test]
fn native_static_shadow_lights_require_current_sector_membership() {
    let caster = WorldShadowCaster {
        thing_guid: 53,
        thing_index: 7,
        sector_index: Some(12),
        position: glam::Vec3::new(0.0, 0.0, 24.0),
        radius: 25.0,
        collide_type: 1,
        collide_radius: 20.0,
        collide_height: 40.0,
        model_radius: 30.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
        source: RoughShadowSource::Directional {
            direction: glam::Vec3::NEG_Z,
            alpha: ROUGH_DIRECTIONAL_ALPHA,
        },
    };
    let same_sector = WorldDynamicLightUpload {
        thing_index: usize::MAX,
        sector_index: Some(12),
        intensity: 200.0,
        ..WorldDynamicLightUpload::default()
    };
    let other_sector = WorldDynamicLightUpload {
        sector_index: Some(13),
        ..same_sector
    };
    let dynamic = WorldDynamicLightUpload {
        thing_index: 99,
        sector_index: None,
        ..same_sector
    };

    assert!(shadow_light_allowed_for_caster(caster, &same_sector));
    assert!(!shadow_light_allowed_for_caster(caster, &other_sector));
    assert!(shadow_light_allowed_for_caster(caster, &dynamic));
}

#[test]
fn model_and_shadow_light_pools_keep_a_level_light_once_per_sector() {
    let base = crate::RenderLocalLightPlan {
        thing_index: usize::MAX,
        thing_guid: 0,
        sector_index: Some(4),
        position: [10.0, 20.0, 30.0],
        direction: [0.0, 0.0, -1.0],
        color_rgb: [1.0; 3],
        intensity: 200.0,
        radius: 300.0,
        attenuation: 1.0,
        light_type: 0,
        cone_dot: 0.0,
        style_id: 0,
    };
    let duplicate_other_sector = crate::RenderLocalLightPlan {
        sector_index: Some(5),
        ..base.clone()
    };
    let lights = vec![base.clone(), duplicate_other_sector];

    let mut repeated = lights.clone();
    repeated.push(base);
    let model = build_model_light_uploads(&repeated);
    let plan = crate::RenderScenePlan {
        local_lights: lights,
        ..crate::RenderScenePlan::default()
    };
    let shadow = build_shadow_light_uploads(&plan, &[]);

    assert_eq!(model.len(), 2);
    assert_eq!(model[0].sector_index, Some(4));
    assert_eq!(model[1].sector_index, Some(5));
    assert_eq!(shadow.len(), 2);
    assert_eq!(shadow[0].sector_index, Some(4));
    assert_eq!(shadow[1].sector_index, Some(5));
}

#[test]
fn dynamic_shadow_light_inherits_owner_sector_membership() {
    let light = crate::RenderLocalLightPlan {
        thing_index: 0,
        thing_guid: 17,
        sector_index: None,
        position: [10.0, 20.0, 30.0],
        direction: [0.0, 0.0, -1.0],
        color_rgb: [1.0; 3],
        intensity: 200.0,
        radius: 300.0,
        attenuation: 1.0,
        light_type: 0,
        cone_dot: 0.0,
        style_id: 0,
    };
    let plan = crate::RenderScenePlan {
        local_lights: vec![light],
        instances: vec![crate::RenderSceneInstance {
            made_first: Vec::new(),
            weapon_overlay: false,
            thing_index: 0,
            thing_guid: 17,
            template_name: None,
            actor_npc_reference: None,
            display_name_key: None,
            thing_type: None,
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
            frame_count: 0,
            first_frame_position: None,
            first_frame_aux_vector: None,
            sector_links: vec![9],
            surface_values: Vec::new(),
        }],
        ..crate::RenderScenePlan::default()
    };

    let shadow = build_shadow_light_uploads(&plan, &[]);

    assert_eq!(shadow.len(), 1);
    assert_eq!(shadow[0].sector_index, Some(9));
}

#[test]
fn rough_shadow_style_reselection_marks_only_changed_casters() {
    let casters = vec![
        WorldShadowCasterUpload {
            thing_guid: 31,
            thing_index: 1,
            sector_index: None,
            position: [0.0, 0.0, 24.0],
            radius: 25.0,
            collide_type: 1,
            collide_radius: 20.0,
            collide_height: 40.0,
            model_radius: 30.0,
            has_prelit_surface_state: false,
            uses_sector_global_light: false,
        },
        WorldShadowCasterUpload {
            thing_guid: 32,
            thing_index: 2,
            sector_index: None,
            position: [1000.0, 0.0, 24.0],
            radius: 25.0,
            collide_type: 1,
            collide_radius: 20.0,
            collide_height: 40.0,
            model_radius: 30.0,
            has_prelit_surface_state: false,
            uses_sector_global_light: false,
        },
    ];
    let light = WorldDynamicLightUpload {
        position: [0.0, 0.0, 100.0],
        intensity: 250.0,
        radius: 300.0,
        attenuation: 1.0,
        light_type: 0,
        style_id: 1,
        ..WorldDynamicLightUpload::default()
    };
    let mut sources = Vec::new();
    let styles = crate::LightStyleRuntime::default();
    let initial = reselect_world_shadow_sources_for_light_styles(
        &casters,
        &mut sources,
        &[light],
        None,
        &styles,
        8,
        4,
    );
    assert_eq!(initial, BTreeSet::from([1, 2]));
    assert_eq!(
        sources
            .iter()
            .find(|source| source.thing_index == 1)
            .expect("near caster source")
            .runtime
            .source_kind,
        0
    );

    let mut disabled = styles.clone();
    disabled.set_enabled(1, false);
    let changed = reselect_world_shadow_sources_for_light_styles(
        &casters,
        &mut sources,
        &[light],
        None,
        &disabled,
        8,
        4,
    );
    assert_eq!(changed, BTreeSet::from([1]));
    assert_eq!(
        sources
            .iter()
            .find(|source| source.thing_index == 1)
            .expect("near caster fallback")
            .runtime
            .source_kind,
        1
    );
}

#[test]
fn rough_shadow_batch_movement_updates_all_casters_before_reselection() {
    let mut casters = vec![
        WorldShadowCasterUpload {
            thing_guid: 21,
            thing_index: 1,
            sector_index: None,
            position: [0.0, 0.0, 24.0],
            radius: 25.0,
            collide_type: 1,
            collide_radius: 20.0,
            collide_height: 40.0,
            model_radius: 30.0,
            has_prelit_surface_state: false,
            uses_sector_global_light: false,
        },
        WorldShadowCasterUpload {
            thing_guid: 22,
            thing_index: 2,
            sector_index: None,
            position: [100.0, 0.0, 24.0],
            radius: 25.0,
            collide_type: 1,
            collide_radius: 20.0,
            collide_height: 40.0,
            model_radius: 30.0,
            has_prelit_surface_state: false,
            uses_sector_global_light: false,
        },
    ];
    let mut sources = Vec::new();
    let styles = crate::LightStyleRuntime::default();

    assert!(translate_world_shadow_casters_and_reselect_sources_batch(
        &[],
        &mut casters,
        &mut sources,
        &[],
        None,
        &styles,
        &[
            (1, glam::Vec3::new(10.0, 0.0, 0.0)),
            (2, glam::Vec3::new(0.0, 20.0, 0.0)),
        ],
        false,
        8,
        4,
    ));
    assert_eq!(casters[0].position, [10.0, 0.0, 24.0]);
    assert_eq!(casters[1].position, [100.0, 20.0, 24.0]);
    assert_eq!(sources.len(), 2);
    assert!(sources.iter().all(|source| source.runtime.source_kind == 1));
    assert_eq!(sources[0].runtime.caster_position, casters[0].position);
    assert_eq!(sources[1].runtime.caster_position, casters[1].position);
}

#[test]
fn moving_owned_light_forces_reselection_for_stationary_caster() {
    let mut casters = vec![WorldShadowCasterUpload {
        thing_guid: 30,
        thing_index: 3,
        sector_index: None,
        position: [100.0, 0.0, 24.0],
        radius: 25.0,
        collide_type: 1,
        collide_radius: 20.0,
        collide_height: 40.0,
        model_radius: 30.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
    }];
    let light = WorldDynamicLightUpload {
        thing_index: 9,
        sector_index: None,
        thing_guid: 90,
        position: [50.0, 0.0, 120.0],
        direction: [0.0, 0.0, -1.0],
        intensity: 255.0,
        radius: 350.0,
        attenuation: 1.0,
        light_type: 0,
        style_id: 0,
        ..WorldDynamicLightUpload::default()
    };
    let styles = crate::LightStyleRuntime::default();
    let mut sources = Vec::new();

    assert!(translate_world_shadow_casters_and_reselect_sources_batch(
        &[],
        &mut casters,
        &mut sources,
        &[light],
        None,
        &styles,
        &[(9, glam::Vec3::new(25.0, 0.0, 0.0))],
        true,
        8,
        4,
    ));
    assert_eq!(casters[0].position, [100.0, 0.0, 24.0]);
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].runtime.source_kind, 0);
    assert_eq!(sources[0].runtime.source_anchor, light.position);
}

#[test]
fn silhouette_shadow_sources_follow_runtime_max_thing_shadows() {
    let light = |index: usize| crate::RenderLocalLightPlan {
        thing_index: index,
        sector_index: None,
        thing_guid: index as u32 + 1,
        position: [20.0 + index as f32, 0.0, 0.0],
        direction: [0.0; 3],
        color_rgb: [255.0; 3],
        intensity: 255.0,
        radius: 128.0,
        attenuation: 1.0,
        light_type: 0,
        cone_dot: 0.0,
        style_id: 0,
    };
    let mut plan = crate::RenderScenePlan::default();
    plan.local_lights = (0..6).map(light).collect();
    let model_lights = build_model_light_uploads(&plan.local_lights);
    let caster = WorldShadowCaster {
        thing_guid: 1,
        thing_index: 0,
        sector_index: None,
        position: glam::Vec3::ZERO,
        radius: 2.0,
        collide_type: 1,
        collide_radius: 2.0,
        collide_height: 2.0,
        model_radius: 2.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
        source: RoughShadowSource::Directional {
            direction: glam::Vec3::NEG_Z,
            alpha: ROUGH_DIRECTIONAL_ALPHA,
        },
    };

    plan.visual.max_thing_shadows = 0;
    assert!(
        silhouette_shadow_sources_for_drawable(&plan, Some(caster), &model_lights, None).is_empty()
    );

    plan.visual.max_thing_shadows = 1;
    assert_eq!(
        silhouette_shadow_sources_for_drawable(&plan, Some(caster), &model_lights, None).len(),
        1
    );

    plan.visual.max_thing_shadows = 4;
    assert_eq!(
        silhouette_shadow_sources_for_drawable(&plan, Some(caster), &model_lights, None).len(),
        4
    );

    plan.visual.max_thing_shadows = 10;
    assert_eq!(
        silhouette_shadow_sources_for_drawable(&plan, Some(caster), &model_lights, None).len(),
        6
    );
}

#[test]
fn silhouette_shadow_sources_use_synthetic_fallback_without_lights() {
    let mut plan = crate::RenderScenePlan::default();
    plan.visual.max_thing_shadows = 4;
    plan.visual.shadow_max_distance = 6000.0;
    let caster = WorldShadowCaster {
        thing_guid: 7,
        thing_index: 3,
        sector_index: None,
        position: glam::Vec3::new(100.0, 200.0, 24.0),
        radius: 25.0,
        collide_type: 1,
        collide_radius: 20.0,
        collide_height: 40.0,
        model_radius: 30.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
        source: RoughShadowSource::Directional {
            direction: glam::Vec3::NEG_Z,
            alpha: ROUGH_DIRECTIONAL_ALPHA,
        },
    };

    let sources = silhouette_shadow_sources_for_drawable(&plan, Some(caster), &[], None);
    assert_eq!(sources.len(), 1);
    let source = sources[0];
    assert!(source.position.is_some());
    assert!(source.position_relative);
    assert_eq!(source.max_distance, plan.visual.shadow_max_distance);
    assert!(source.alpha > 0.0);
}

#[test]
fn full_shadow_mask_frame_uses_collision_box_scale() {
    let caster = WorldShadowCaster {
        thing_guid: 9,
        thing_index: 4,
        sector_index: None,
        position: glam::Vec3::new(10.0, 20.0, 34.0),
        radius: 25.0,
        collide_type: 2,
        collide_radius: 20.0,
        collide_height: 80.0,
        model_radius: 45.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
        source: RoughShadowSource::Directional {
            direction: glam::Vec3::NEG_Z,
            alpha: ROUGH_DIRECTIONAL_ALPHA,
        },
    };

    let frame = silhouette_shadow_mask_frame(caster).expect("mask frame");
    assert_eq!(frame.origin, glam::Vec3::new(10.0, 20.0, 30.0));
    assert_eq!(frame.half_extents, glam::Vec2::new(40.0, 60.0));
    assert_eq!(frame.center_v_offset, 40.0);
}

#[test]
fn full_shadow_one_sided_material_culls_negative_winding() {
    let a = glam::Vec2::new(0.0, 0.0);
    let b = glam::Vec2::new(1.0, 0.0);
    let c = glam::Vec2::new(0.0, 1.0);

    assert!(full_shadow_triangle_visible(false, a, b, c));
    assert!(!full_shadow_triangle_visible(false, a, c, b));
    assert!(full_shadow_triangle_visible(true, a, c, b));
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
fn shadow_lod_follows_collapse_chain() {
    let drawable = ModelUploadDrawable {
        indices: vec![0, 1, 4],
        batches: vec![ModelUploadBatch {
            first_vertex: 0,
            vertex_count: 5,
            min_vertex_count: 3,
            first_index: 0,
            index_count: 3,
            lod_collapse_indices: vec![0, 1, 2, 2, 3],
            ..ModelUploadBatch::default()
        }],
        ..ModelUploadDrawable::default()
    };

    assert_eq!(
        shadow_lod_indices(&drawable, &drawable.batches[0], 0.0),
        Some(vec![0, 1, 2])
    );
    assert_eq!(
        shadow_lod_indices(&drawable, &drawable.batches[0], 1.0),
        None
    );
}

#[test]
fn shadow_lod_stops_surface_at_first_degenerate_face() {
    let drawable = ModelUploadDrawable {
        indices: vec![0, 3, 4, 0, 1, 2],
        batches: vec![ModelUploadBatch {
            first_vertex: 0,
            vertex_count: 5,
            min_vertex_count: 3,
            first_index: 0,
            index_count: 6,
            lod_collapse_indices: vec![0, 1, 2, 2, 3],
            ..ModelUploadBatch::default()
        }],
        ..ModelUploadDrawable::default()
    };

    assert_eq!(
        shadow_lod_indices(&drawable, &drawable.batches[0], 0.0),
        Some(Vec::new())
    );
}

#[test]
fn full_shadow_directional_alpha_uses_frame_global_budget() {
    let directional = || SilhouetteShadowUpload {
        projection_is_point: false,
        source_alpha: ROUGH_DIRECTIONAL_ALPHA,
        alpha: ROUGH_DIRECTIONAL_ALPHA / 3.0,
        ..SilhouetteShadowUpload::default()
    };
    let mut shadows = vec![directional(), directional()];

    let changed = apply_full_shadow_alpha_budget(&mut shadows);

    assert_eq!(changed, vec![1]);
    assert!((shadows[0].alpha - (150.0 / 255.0) / 3.0).abs() < 1.0e-6);
    assert_eq!(shadows[1].alpha, 0.0);
}

#[test]
fn full_shadow_point_alpha_consumes_directional_budget() {
    let mut shadows = vec![
        SilhouetteShadowUpload {
            projection_is_point: true,
            source_alpha: 200.0 / 255.0,
            alpha: (200.0 / 255.0) / 3.0,
            ..SilhouetteShadowUpload::default()
        },
        SilhouetteShadowUpload {
            projection_is_point: false,
            source_alpha: ROUGH_DIRECTIONAL_ALPHA,
            alpha: ROUGH_DIRECTIONAL_ALPHA / 3.0,
            ..SilhouetteShadowUpload::default()
        },
    ];

    let changed = apply_full_shadow_alpha_budget(&mut shadows);

    assert_eq!(changed, vec![1]);
    assert!((shadows[0].alpha - (200.0 / 255.0) / 3.0).abs() < 1.0e-6);
    assert_eq!(shadows[1].alpha, 0.0);
}

#[test]
fn model_light_upload_keeps_static_level_light() {
    let light = crate::RenderLocalLightPlan {
        thing_index: usize::MAX,
        sector_index: None,
        thing_guid: 0,
        position: [1.0, 2.0, 3.0],
        direction: [0.0, 0.0, -1.0],
        color_rgb: [1.0, 0.75, 0.5],
        intensity: 180.0,
        radius: 256.0,
        attenuation: 1.0,
        light_type: 0,
        cone_dot: -1.0,
        style_id: 0,
    };
    let model_lights = build_model_light_uploads(std::slice::from_ref(&light));
    assert_eq!(model_lights.len(), 1);
    assert_eq!(model_lights[0].position, light.position);
    assert_eq!(model_lights[0].intensity, light.intensity);

    let dynamic = scene_world_dynamic_lights(&crate::RenderScenePlan {
        local_lights: vec![light],
        ..crate::RenderScenePlan::default()
    });
    assert!(dynamic.is_empty());
}

#[test]
fn model_vertex_light_type_two_uses_authored_direction() {
    let strength = model_light_vertex_strength(
        glam::Vec3::ZERO,
        glam::Vec3::Z,
        [100.0, 100.0, 100.0],
        [0.0, 0.0, -1.0],
        200.0,
        0.0,
        0.0,
        2,
        -1.0,
    )
    .unwrap();
    assert!((strength - 200.0).abs() < 0.0001);
    assert!(
        model_light_vertex_strength(
            glam::Vec3::ZERO,
            glam::Vec3::Z,
            [100.0, 100.0, 100.0],
            [0.0, 0.0, 1.0],
            200.0,
            0.0,
            0.0,
            2,
            -1.0,
        )
        .is_none()
    );
}

#[test]
fn model_vertex_light_type_three_uses_inverse_square() {
    let strength = model_light_vertex_strength(
        glam::Vec3::ZERO,
        glam::Vec3::X,
        [10.0, 0.0, 0.0],
        [0.0, 0.0, -1.0],
        100.0,
        20.0,
        2.0,
        3,
        -1.0,
    )
    .unwrap();
    assert!((strength - 0.5).abs() < 0.0001);
    assert!(
        model_light_vertex_strength(
            glam::Vec3::ZERO,
            glam::Vec3::X,
            [30.0, 0.0, 0.0],
            [0.0, 0.0, -1.0],
            100.0,
            20.0,
            2.0,
            3,
            -1.0,
        )
        .is_none()
    );
}

#[test]
fn silhouette_mask_preserves_disconnected_row_runs() {
    let mut row = [0u8; 12];
    row[1..4].fill(255);
    row[7..10].fill(255);
    let mut spans = Vec::new();
    let mut x = 0usize;
    while x < row.len() {
        while x < row.len() && row[x] == 0 {
            x += 1;
        }
        if x == row.len() {
            break;
        }
        let start = x;
        while x < row.len() && row[x] != 0 {
            x += 1;
        }
        spans.push((start, x));
    }
    assert_eq!(spans, vec![(1, 4), (7, 10)]);
}

#[test]
fn model_ambient_upload_matches_world_sector_max() {
    let mut level = test_level_floor();
    level.sector_count = 1;
    level.ambient_color = [10_000.0, 20_000.0, 30_000.0];
    level.sector_ambient_colors = vec![[40_000.0, 15_000.0, 50_000.0]];
    level.lightmap_textures = vec![crate::RenderLevelLightmapTexture {
        lightmap_index: 0,
        width: 1,
        height: 1,
        rgba_byte_len: 4,
        rgba_pixels: Arc::from([32u8, 64, 96, 255]),
    }];
    level.lightmap_bindings = vec![crate::RenderLevelLightmapBinding {
        batch_index: 0,
        sector_index: 0,
        group_index: 0,
        lightmap_index: 0,
        value: 0,
    }];
    let (default_ambient, sectors) = build_model_ambient_uploads(Some(&level));

    let expected = [
        40_000.0 * MODEL_AMBIENT_SCALE / 255.0,
        20_000.0 * MODEL_AMBIENT_SCALE / 255.0,
        50_000.0 * MODEL_AMBIENT_SCALE / 255.0,
    ];
    let expected_default = [
        10_000.0 * MODEL_AMBIENT_SCALE / 255.0,
        20_000.0 * MODEL_AMBIENT_SCALE / 255.0,
        30_000.0 * MODEL_AMBIENT_SCALE / 255.0,
    ];
    assert_eq!(sectors.len(), 1);
    for channel in 0..3 {
        assert!((default_ambient[channel] - expected_default[channel]).abs() < 0.0001);
        assert!((sectors[0].ambient_rgb[channel] - expected[channel]).abs() < 0.0001);
    }
}

#[test]
fn decodes_argb_color_to_rgba_float() {
    assert_eq!(
        decode_argb_to_rgba(0x8040_2000),
        [64.0 / 255.0, 32.0 / 255.0, 0.0, 128.0 / 255.0]
    );
}

#[test]
fn model_transform_applies_scene_yaw_before_translation() {
    let position = transform_model_position(
        [2.0, 0.0, 3.0],
        Some([10.0, 20.0, 30.0]),
        Some([0.0, 0.0, 90.0]),
    );
    assert!((position[0] - 10.0).abs() < 0.0001);
    assert!((position[1] - 22.0).abs() < 0.0001);
    assert!((position[2] - 33.0).abs() < 0.0001);
}

#[test]
fn model_transform_uses_mixed_axis_orientation_matrix() {
    let rotated = rotate_model_vector([1.0, 2.0, 3.0], Some([20.0, -30.0, 40.0]));
    let expected = [-1.0125977, 0.22047749, 3.5952797];
    for (actual, expected) in rotated.into_iter().zip(expected) {
        assert!((actual - expected).abs() < 0.0001);
    }
}

#[test]
fn model_upload_uv_flips_vertical_axis() {
    assert_eq!(model_upload_uv([0.25, 0.75]), [0.25, 0.25]);
}

#[test]
fn scene_upload_keeps_empty_slots_for_invisible_trigger_regions() {
    let visible = test_drawable(
        "embedded_static:1",
        Some("stoneheavy_on_stone_nhl"),
        Some(2),
        Some("Prague\\pl2_P"),
    );
    let trigger = test_drawable(
        "embedded_static:2",
        Some("trigger_region_exit"),
        Some(3),
        Some("Prague\\black"),
    );
    let plan = crate::RenderScenePlan {
        drawables: vec![trigger, visible],
        ..crate::RenderScenePlan::default()
    };

    let upload = build_scene_upload(&plan);

    // The trigger keeps an empty slot so later drawables keep their plan index.
    assert_eq!(upload.drawables.len(), 2);
    assert!(upload.drawables[0].vertices.is_empty());
    assert!(upload.drawables[0].batches.is_empty());
    assert!(upload.drawables[0].materials.is_empty());
    assert_eq!(upload.drawables[1].model_name, "embedded_static:1");
    assert!(!upload.drawables[1].vertices.is_empty());
}

#[test]
fn scene_upload_links_equipment_to_parent_pose_source() {
    let mut actor = test_drawable("actor", Some("actor"), Some(0), Some("actor_mat"));
    actor.thing_index = 3;
    actor.thing_guid = 77;
    let mut weapon = test_drawable(
        "weapon",
        Some("actor:weapon:broadsword"),
        Some(5),
        Some("weapon_mat"),
    );
    weapon.thing_index = actor.thing_index;
    weapon.thing_guid = actor.thing_guid;
    let plan = crate::RenderScenePlan {
        drawables: vec![actor, weapon],
        ..crate::RenderScenePlan::default()
    };

    let upload = build_scene_upload(&plan);

    assert_eq!(upload.drawables.len(), 2);
    assert_eq!(upload.drawables[0].parent_pose_drawable_index, None);
    assert_eq!(upload.drawables[1].parent_pose_drawable_index, Some(0));
}

#[test]
fn scene_upload_does_not_request_audit_only_material_textures() {
    let plan = crate::RenderScenePlan {
        materials: vec![crate::RenderMaterialPlan {
            material_name: "stake_stake".to_owned(),
            implied_from_tga: true,
            texture_names: vec!["stake_stake.tga".to_owned()],
            pass_texture_names: Vec::new(),
            pass_count: 0,
            from_model: true,
            from_embedded_static: false,
            from_level: false,
        }],
        ..crate::RenderScenePlan::default()
    };

    let upload = build_scene_upload(&plan);

    assert!(upload.textures.is_empty());
}

#[test]
fn model_upload_preserves_indices_and_prelit_color() {
    let mut drawable = test_drawable("model", None, None, Some("mat"));
    drawable.thing_index = 2;
    drawable.thing_guid = 77;
    drawable.frame_position = Some([10.0, 20.0, 30.0]);
    drawable.has_surface_values = true;
    drawable.has_prelit_colors = true;
    drawable.runtime.has_saved_surface_table = true;
    drawable.runtime.surface_color_count_matches_group_vertices = true;
    drawable.runtime.expected_surface_color_count = 1;
    drawable.runtime.saved_surface_color_count = 1;
    drawable.runtime.saved_surface_colors = vec![0xffff_0000];
    drawable.geometry.batches[0].has_prelit_colors = true;
    drawable.geometry.vertices[0].color_argb = 0xffff_0000;
    drawable.geometry.vertices[0].has_prelit_color = true;

    let upload = build_model_upload(&drawable);
    assert_eq!(upload.thing_guid, 77);
    assert_eq!(upload.indices, [0, 1, 2]);
    assert_eq!(upload.vertices[0].position, [11.0, 22.0, 33.0]);
    assert_eq!(upload.vertices[0].uv, [0.25, 0.25]);
    assert_eq!(upload.vertices[0].color_rgba, [1.0, 0.0, 0.0, 1.0]);
    assert!(upload.light_style_vertices.is_empty());
    assert!(upload.batches[0].has_prelit_colors);
}

#[test]
fn model_upload_preserves_motion_set_metadata() {
    let mut drawable = test_drawable("actor", Some("npc"), Some(0), Some("mat"));
    drawable.motion_set = Some(crate::RenderModelMotionSetPlan {
        motion_set_name: "actor.nms".to_owned(),
        motions: vec![crate::RenderModelMotionEntryPlan {
            index: 3,
            mode: "attack".to_owned(),
            animation_name: "slash".to_owned(),
            flags: 0x45,
        }],
    });

    let upload = build_model_upload(&drawable);
    let motion_set = upload.motion_set.expect("motion set upload");

    assert_eq!(motion_set.name, "actor.nms");
    assert_eq!(motion_set.motions.len(), 1);
    assert_eq!(motion_set.motions[0].index, 3);
    assert_eq!(motion_set.motions[0].mode, "attack");
    assert_eq!(motion_set.motions[0].animation_name, "slash");
    assert_eq!(motion_set.motions[0].flags, 0x45);
}

#[test]
fn model_lighting_records_runtime_light_style_contributions() {
    let vertex = crate::RenderModelVertex {
        position: [0.0, 0.0, 0.0],
        normal: [0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        weight: 1.0,
        source_vertex_index: 0,
        local_vertex_index: 0,
        color_argb: 0xffff_ffff,
        has_prelit_color: false,
        bone_index: 0,
        can_blend_parent_bone: false,
    };
    let lighting = crate::RenderModelLighting {
        ambient_rgb: [0.1, 0.1, 0.1],
        local_lights: vec![crate::RenderLocalLightPlan {
            thing_index: 0,
            sector_index: None,
            thing_guid: 0,
            position: [0.0, 0.0, 10.0],
            direction: [0.0, 0.0, -1.0],
            color_rgb: [1.0, 0.5, 0.25],
            intensity: 255.0,
            radius: 64.0,
            attenuation: 0.0,
            light_type: 0,
            cone_dot: -1.0,
            style_id: 1,
        }],
        ..crate::RenderModelLighting::default()
    };

    let lighting = model_upload_lighting(&vertex, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], &lighting);

    assert_eq!(lighting.base_color_rgba, [0.1, 0.1, 0.1, 1.0]);
    assert_eq!(lighting.contributions.len(), 1);
    assert_eq!(lighting.contributions[0].style_id, 1);
    assert!(lighting.color_rgba[0] > lighting.base_color_rgba[0]);
}

#[test]
fn a_surface_without_a_lightmap_is_lit_by_its_vertices() {
    let mut level = test_level_floor();
    level.geometry.vertices[1].flags = 0xff33_6600;
    let build = |level: &crate::RenderLevelPlan| {
        build_world_upload(level, FixedWorldUpload::new(level), &[], &[], &[], &[], 0.0)
    };
    let upload = build(&level);
    assert_eq!(upload.vertices[1].color_rgba, [0.2, 0.4, 0.0, 1.0]);
    assert_eq!(upload.vertices[0].color_rgba, [0.0; 4]);

    level.geometry.batches[0].lightmap_refs = vec![crate::RenderLevelLightmapRef {
        lightmap_index: 0,
        value: 0,
    }];
    let upload = build(&level);
    assert_eq!(upload.vertices[1].color_rgba, [1.0; 4]);
    assert_eq!(upload.vertices[0].color_rgba, [1.0, 1.0, 1.0, 0.0]);
}

#[test]
fn an_upload_after_another_is_as_good_as_a_new_one() {
    let mut plan = crate::RenderScenePlan {
        level: Some(test_level_floor()),
        ..Default::default()
    };
    let first = build_scene_upload(&plan);
    let mut drawable = test_drawable("model", None, None, Some("mat"));
    drawable.frame_position = Some([50.0, 50.0, 0.0]);
    plan.drawables.push(drawable);
    let fresh = build_scene_upload(&plan);
    assert_eq!(build_scene_upload_after(&plan, Some(first.clone())), fresh);

    plan.level.as_mut().unwrap().level_name = "elsewhere".into();
    plan.level.as_mut().unwrap().geometry.vertices[0].position[2] += 1.0;
    let fresh = build_scene_upload(&plan);
    assert_eq!(build_scene_upload_after(&plan, Some(first)), fresh);
}

#[test]
fn a_surface_is_seen_from_in_front_only_unless_it_has_two_sides() {
    let mut level = test_level_floor();
    let planes = |level: &crate::RenderLevelPlan| {
        build_world_upload(level, FixedWorldUpload::new(level), &[], &[], &[], &[], 0.0)
            .vertices
            .iter()
            .map(|vertex| vertex.facing_plane)
            .collect::<Vec<_>>()
    };
    assert_eq!(planes(&level), [[0.0, 0.0, 1.0, 0.0]; 4]);
    level.geometry.batches[0].flags = 0x0800_0000;
    assert_eq!(planes(&level), [[0.0; 4]; 4]);
}

#[test]
fn scene_upload_promotes_entity_dynamic_lights_for_shader_lightblobs() {
    let plan = crate::RenderScenePlan {
        local_lights: vec![crate::RenderLocalLightPlan {
            thing_index: 4,
            sector_index: None,
            thing_guid: 99,
            position: [1.0, 2.0, 3.0],
            direction: [0.0, 0.0, -1.0],
            color_rgb: [1.0, 0.45, 0.15],
            intensity: 255.0,
            radius: 64.0,
            attenuation: 0.0,
            light_type: 0,
            cone_dot: -1.0,
            style_id: 1,
        }],
        ..crate::RenderScenePlan::default()
    };

    let upload = build_scene_upload(&plan);

    assert_eq!(upload.world_dynamic_lights.len(), 1);
    assert_eq!(upload.world_dynamic_lights[0].position, [1.0, 2.0, 3.0]);
    assert_eq!(upload.world_dynamic_lights[0].style_id, 1);
}

#[test]
fn scene_upload_requests_lightblob_as_mipped_bitmap() {
    let plan = crate::RenderScenePlan {
        level: Some(crate::RenderLevelPlan {
            level_name: "test".to_owned(),
            ambient_color: [0.0; 3],
            global_light: crate::RenderGlobalLightPlan::default(),
            sector_ambient_colors: Vec::new(),
            local_lights: Vec::new(),
            material_names: Vec::new(),
            sector_count: 0,
            sector_topology: Vec::new(),
            path_nodes: Vec::new(),
            lightmap_count: 0,
            lightmap_rgba_bytes: 0,
            lightmap_textures: Vec::new(),
            geometry: crate::RenderLevelGeometry::default(),
            render_materials: Vec::new(),
            batch_plans: Vec::new(),
            pass_plans: Vec::new(),
            lightmap_bindings: Vec::new(),
        }),
        local_lights: vec![crate::RenderLocalLightPlan {
            thing_index: 4,
            sector_index: None,
            thing_guid: 99,
            position: [1.0, 2.0, 3.0],
            direction: [0.0, 0.0, -1.0],
            color_rgb: [1.0, 0.45, 0.15],
            intensity: 255.0,
            radius: 255.0,
            attenuation: 1.0,
            light_type: 0,
            cone_dot: -1.0,
            style_id: 1,
        }],
        ..crate::RenderScenePlan::default()
    };

    let upload = build_scene_upload(&plan);
    let lightblob = upload
        .textures
        .iter()
        .find(|texture| {
            texture
                .name
                .eq_ignore_ascii_case(WORLD_LIGHTBLOB_TEXTURE_NAME)
        })
        .expect("lightblob texture request");

    assert_eq!(lightblob.semantic, TextureSemantic::Bitmap);
    assert!(!lightblob.no_mip);
}

#[test]
fn scene_upload_projects_actor_shadowblob_onto_world_floor() {
    let mut actor = test_drawable("actor", Some("npc"), Some(0), Some("actor_mat"));
    actor.frame_position = Some([0.0, 0.0, 12.0]);
    actor.geometry.vertices = vec![
        test_model_vertex([-12.0, -8.0, 0.0]),
        test_model_vertex([12.0, -8.0, 0.0]),
        test_model_vertex([0.0, 8.0, 48.0]),
    ];
    actor.geometry.indices = vec![0, 1, 2];
    let plan = crate::RenderScenePlan {
        level: Some(test_level_floor()),
        drawables: vec![actor],
        instances: vec![crate::RenderSceneInstance {
            made_first: Vec::new(),
            weapon_overlay: false,
            thing_index: 0,
            thing_guid: 1,
            template_name: Some("npc".to_owned()),
            actor_npc_reference: None,
            display_name_key: None,
            thing_type: Some(0),
            thing_flags: None,
            collide_type: 1,
            collide_radius_bits: 20.0f32.to_bits(),
            collide_height_bits: 40.0f32.to_bits(),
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
            model_name: Some("actor".to_owned()),
            model_loaded: true,
            model_materials: vec!["actor_mat".to_owned()],
            head_model_name: None,
            head_motion_set_name: None,
            head_drawable_index: None,
            embedded_static_materials: Vec::new(),
            motion_set_name: None,
            drawable_index: Some(0),
            render_flags_defined: true,
            model_flags_defined: false,
            frame_count: 1,
            first_frame_position: Some([0.0, 0.0, 12.0]),
            first_frame_aux_vector: None,
            sector_links: Vec::new(),
            surface_values: Vec::new(),
        }],
        ..crate::RenderScenePlan::default()
    };

    let upload = build_scene_upload(&plan);
    let world = upload.world.as_ref().expect("world upload");

    assert_eq!(world.shadowblobs.len(), 1);
    assert!(world.shadowblobs[0].alpha > 0.0);
    assert!(world.shadowblobs[0].radius >= WORLD_SHADOWBLOB_MIN_RADIUS);
    assert_eq!(upload.silhouette_shadows.len(), 4);
    assert_eq!(
        upload
            .silhouette_shadows
            .iter()
            .filter(|shadow| shadow.alpha > 0.0)
            .count(),
        1
    );
    assert!(upload.silhouette_shadows[0].alpha > 0.0);
    assert!(upload.silhouette_shadows[0].index_count >= 3);
    assert!(!upload.silhouette_shadow_vertices.is_empty());
    assert!(upload.textures.iter().any(|texture| {
        texture
            .name
            .eq_ignore_ascii_case(WORLD_SHADOWBLOB_TEXTURE_NAME)
    }));
}

fn test_drawable(
    model_name: &str,
    template_name: Option<&str>,
    thing_type: Option<u32>,
    material_name: Option<&str>,
) -> crate::RenderSceneDrawable {
    crate::RenderSceneDrawable {
        thing_index: 0,
        thing_guid: 1,
        template_name: template_name.map(str::to_owned),
        thing_type,
        thing_flags: None,
        model_name: model_name.to_owned(),
        frame_position: None,
        frame_aux_vector: None,
        model_bounds: None,
        model_collision_planes: Vec::new(),
        has_surface_values: false,
        has_prelit_colors: false,
        render_flags: None,
        model_lighting: crate::RenderModelLighting::default(),
        animation: None,
        motion_set: None,
        runtime: crate::RenderModelInstanceRuntime {
            model_name: model_name.to_owned(),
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
        geometry: crate::RenderModelGeometry {
            model_name: model_name.to_owned(),
            batches: vec![crate::RenderModelBatch {
                group_index: 0,
                mesh_index: 0,
                mesh_name: Some("mesh".to_owned()),
                material_id: 0,
                material_name: material_name.map(str::to_owned),
                group_flags: 0,
                first_vertex: 0,
                vertex_count: 1,
                min_vertex_count: 1,
                lod_collapse_indices: Vec::new(),
                first_index: 0,
                index_count: 3,
                first_color: 0,
                color_count: 1,
                has_prelit_colors: false,
            }],
            vertices: vec![crate::RenderModelVertex {
                position: [1.0, 2.0, 3.0],
                normal: [0.0, 0.0, 1.0],
                uv: [0.25, 0.75],
                weight: 1.0,
                source_vertex_index: 0,
                local_vertex_index: 0,
                color_argb: 0xffff_ffff,
                has_prelit_color: false,
                bone_index: 0,
                can_blend_parent_bone: false,
            }],
            indices: vec![0, 1, 2],
        },
        render_plan: crate::RenderModelRenderPlan {
            materials: Vec::new(),
            batches: Vec::new(),
            passes: Vec::new(),
        },
    }
}

#[test]
fn point_full_shadow_is_not_clipped_to_light_radius() {
    let mut actor = test_drawable("actor", Some("actor"), Some(0), None);
    actor.frame_position = Some([0.0, 0.0, 24.0]);
    actor.render_flags = Some(0x08);
    actor.geometry.vertices = vec![
        test_model_vertex([-8.0, -8.0, 0.0]),
        test_model_vertex([8.0, -8.0, 0.0]),
        test_model_vertex([0.0, 8.0, 48.0]),
    ];
    actor.geometry.indices = vec![0, 1, 2];
    let plan = crate::RenderScenePlan {
        level: Some(test_level_floor()),
        drawables: vec![actor],
        local_lights: vec![crate::RenderLocalLightPlan {
            thing_index: 10,
            sector_index: None,
            thing_guid: 20,
            position: [-80.0, 0.0, 64.0],
            direction: [0.0, 0.0, -1.0],
            color_rgb: [1.0; 3],
            intensity: 255.0,
            radius: 128.0,
            attenuation: 1.0,
            light_type: 0,
            cone_dot: -1.0,
            style_id: 0,
        }],
        ..crate::RenderScenePlan::default()
    };
    let upload = build_scene_upload(&plan);
    let shadow = upload
        .silhouette_shadows
        .iter()
        .find(|shadow| shadow.projection_is_point)
        .expect("point full shadow");
    assert_eq!(
        shadow.projection_max_distance,
        plan.visual.shadow_max_distance
    );
    assert!(shadow.projection_max_distance > 128.0);
}

#[test]
fn full_shadow_groups_actor_and_weapon_into_attachment_slots() {
    let mut actor = test_drawable("actor", Some("actor"), Some(0), None);
    actor.thing_index = 3;
    actor.thing_guid = 77;
    actor.frame_position = Some([0.0, 0.0, 24.0]);
    actor.render_flags = Some(0x08);
    actor.geometry.vertices = vec![
        test_model_vertex([-8.0, -8.0, 0.0]),
        test_model_vertex([8.0, -8.0, 0.0]),
        test_model_vertex([0.0, 8.0, 48.0]),
    ];
    actor.geometry.indices = vec![0, 1, 2];

    let mut weapon = test_drawable("weapon", Some("actor:weapon:test"), Some(5), None);
    weapon.thing_index = actor.thing_index;
    weapon.thing_guid = actor.thing_guid;
    weapon.frame_position = actor.frame_position;
    weapon.render_flags = actor.render_flags;
    weapon.geometry.vertices = vec![
        test_model_vertex([10.0, -2.0, 20.0]),
        test_model_vertex([18.0, -2.0, 20.0]),
        test_model_vertex([14.0, 2.0, 28.0]),
    ];
    weapon.geometry.indices = vec![0, 1, 2];

    let uploads = vec![build_model_upload(&actor), build_model_upload(&weapon)];
    assert!(uploads[0].casts_full_shadow);
    assert!(!uploads[1].casts_full_shadow);
    let mut plan = crate::RenderScenePlan::default();
    plan.visual.max_thing_shadows = 4;
    plan.visual.shadow_max_distance = 6000.0;
    let caster = WorldShadowCaster {
        thing_guid: 77,
        thing_index: 3,
        sector_index: None,
        position: glam::Vec3::new(0.0, 0.0, 28.0),
        radius: 25.0,
        collide_type: 2,
        collide_radius: 20.0,
        collide_height: 80.0,
        model_radius: 45.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
        source: RoughShadowSource::Directional {
            direction: glam::Vec3::NEG_Z,
            alpha: ROUGH_DIRECTIONAL_ALPHA,
        },
    };

    let (_, _, shadows) =
        build_silhouette_shadow_uploads(&None, &uploads, &plan, &[caster], &[], None);
    assert_eq!(shadows.len(), 4);
    assert!(shadows.iter().all(|shadow| shadow.source_ranges.len() == 2));
}

#[test]
fn shadow_mode_two_disables_full_silhouette_but_mode_three_enables_it() {
    let mut actor = test_drawable("actor", Some("actor"), Some(0), None);
    actor.thing_index = 3;
    actor.thing_guid = 77;
    actor.frame_position = Some([0.0, 0.0, 24.0]);
    actor.render_flags = Some(0x08);
    actor.geometry.vertices = vec![
        test_model_vertex([-8.0, -8.0, 0.0]),
        test_model_vertex([8.0, -8.0, 0.0]),
        test_model_vertex([0.0, 8.0, 48.0]),
    ];
    actor.geometry.indices = vec![0, 1, 2];
    let uploads = vec![build_model_upload(&actor)];
    let caster = WorldShadowCaster {
        thing_guid: 77,
        thing_index: 3,
        sector_index: None,
        position: glam::Vec3::new(0.0, 0.0, 28.0),
        radius: 25.0,
        collide_type: 2,
        collide_radius: 20.0,
        collide_height: 80.0,
        model_radius: 45.0,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
        source: RoughShadowSource::Directional {
            direction: glam::Vec3::NEG_Z,
            alpha: ROUGH_DIRECTIONAL_ALPHA,
        },
    };
    let mut plan = crate::RenderScenePlan::default();
    plan.visual.max_thing_shadows = 4;
    plan.visual.shadow_mode = 2;
    assert!(
        build_silhouette_shadow_uploads(&None, &uploads, &plan, &[caster], &[], None,)
            .2
            .is_empty()
    );

    plan.visual.shadow_mode = 3;
    assert!(
        !build_silhouette_shadow_uploads(&None, &uploads, &plan, &[caster], &[], None,)
            .2
            .is_empty()
    );
}

#[test]
fn shadow_mode_one_uses_vertical_full_alpha_drop_source() {
    let mut drawable = test_drawable("actor", Some("actor"), Some(0), None);
    drawable.thing_index = 1;
    drawable.thing_guid = 2;
    drawable.frame_position = Some([0.0, 0.0, 32.0]);
    drawable.render_flags = Some(0x04);
    drawable.geometry.vertices = vec![
        test_model_vertex([-4.0, -4.0, 0.0]),
        test_model_vertex([4.0, -4.0, 0.0]),
        test_model_vertex([0.0, 4.0, 16.0]),
    ];
    drawable.geometry.indices = vec![0, 1, 2];
    let mut plan = crate::RenderScenePlan::default();
    plan.visual.shadow_mode = 1;
    plan.drawables.push(drawable);
    plan.instances.push(crate::RenderSceneInstance {
        made_first: Vec::new(),
        weapon_overlay: false,
        thing_index: 1,
        thing_guid: 2,
        template_name: None,
        actor_npc_reference: None,
        display_name_key: None,
        thing_type: Some(0),
        thing_flags: None,
        collide_type: 2,
        collide_radius_bits: 16.0f32.to_bits(),
        collide_height_bits: 32.0f32.to_bits(),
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
        model_loaded: true,
        model_materials: Vec::new(),
        head_model_name: None,
        head_motion_set_name: None,
        head_drawable_index: None,
        embedded_static_materials: Vec::new(),
        motion_set_name: None,
        drawable_index: Some(0),
        render_flags_defined: true,
        model_flags_defined: false,
        frame_count: 1,
        first_frame_position: Some([0.0, 0.0, 32.0]),
        first_frame_aux_vector: None,
        sector_links: Vec::new(),
        surface_values: Vec::new(),
    });

    let casters = scene_shadow_casters(&plan);
    assert_eq!(casters.len(), 1);
    assert!(matches!(
        casters[0].source,
        RoughShadowSource::Directional { direction, alpha }
            if direction == glam::Vec3::NEG_Z && alpha == 1.0
    ));

    plan.visual.shadow_mode = 0;
    assert!(scene_shadow_casters(&plan).is_empty());
}

#[test]
fn shadow_render_flags_match_capability_bits() {
    let mut drawable = test_drawable("actor", Some("actor"), Some(0), None);
    drawable.frame_position = Some([0.0, 0.0, 0.0]);

    drawable.render_flags = Some(0x00);
    assert!(!should_cast_world_shadow(&drawable));
    assert!(!should_cast_full_world_shadow(&drawable));

    drawable.render_flags = Some(0x04);
    assert!(should_cast_world_shadow(&drawable));
    assert!(!should_cast_full_world_shadow(&drawable));

    drawable.render_flags = Some(0x08);
    assert!(should_cast_world_shadow(&drawable));
    assert!(should_cast_full_world_shadow(&drawable));
}

#[test]
fn directional_shadow_projection_is_invariant_along_light_ray() {
    let direction = glam::Vec3::new(0.4, -0.2, -1.0).normalize();
    let (direction, u_axis, v_axis) = shadow_projection_basis(direction).unwrap();
    let center = glam::Vec3::new(10.0, 20.0, 30.0);
    let point = glam::Vec3::new(14.0, 17.0, 42.0);
    let projected =
        project_shadow_point_to_light_plane(point, center, direction, u_axis, v_axis, None)
            .unwrap();
    let projected_along_ray = project_shadow_point_to_light_plane(
        point + direction * 500.0,
        center,
        direction,
        u_axis,
        v_axis,
        None,
    )
    .unwrap();
    assert!((projected - projected_along_ray).length() < 0.001);
}

fn test_model_vertex(position: [f32; 3]) -> crate::RenderModelVertex {
    crate::RenderModelVertex {
        position,
        normal: [0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        weight: 1.0,
        source_vertex_index: 0,
        local_vertex_index: 0,
        color_argb: 0xffff_ffff,
        has_prelit_color: false,
        bone_index: 0,
        can_blend_parent_bone: false,
    }
}

fn test_level_floor() -> crate::RenderLevelPlan {
    crate::RenderLevelPlan {
        level_name: "floor".to_owned(),
        ambient_color: [0.0; 3],
        global_light: crate::RenderGlobalLightPlan::default(),
        sector_ambient_colors: Vec::new(),
        local_lights: Vec::new(),
        material_names: Vec::new(),
        sector_count: 1,
        sector_topology: Vec::new(),
        path_nodes: Vec::new(),
        lightmap_count: 0,
        lightmap_rgba_bytes: 0,
        lightmap_textures: Vec::new(),
        geometry: crate::RenderLevelGeometry {
            batches: vec![crate::RenderLevelBatch {
                sector_index: 0,
                group_index: 0,
                material_index_raw: 0,
                material_name: Some("stone".to_owned()),
                flags: 0,
                first_polygon: 0,
                polygon_count: 1,
                first_vertex: 0,
                vertex_count: 4,
                first_index: 0,
                index_count: 6,
                lightmap_refs: Vec::new(),
            }],
            polygons: vec![crate::RenderLevelPolygon {
                sector_index: 0,
                surface_index: 0,
                plane_index: 0,
                plane: [0.0, 0.0, 1.0, 0.0],
                path_node_index_raw: 0,
                first_vertex: 0,
                vertex_count: 4,
                first_index: 0,
                index_count: 6,
            }],
            vertices: vec![
                test_level_vertex([-64.0, -64.0, 0.0]),
                test_level_vertex([64.0, -64.0, 0.0]),
                test_level_vertex([64.0, 64.0, 0.0]),
                test_level_vertex([-64.0, 64.0, 0.0]),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
        },
        render_materials: Vec::new(),
        batch_plans: Vec::new(),
        pass_plans: Vec::new(),
        lightmap_bindings: Vec::new(),
    }
}

fn test_level_vertex(position: [f32; 3]) -> crate::RenderLevelVertex {
    crate::RenderLevelVertex {
        position,
        base_uv: [0.0, 0.0],
        lightmap_uv: [0.0, 0.0],
        source_vertex_index: 0,
        source_sector_vertex_index: 0,
        field_02: 0,
        flags: 0,
        payload_words: [0; 4],
    }
}

/// Axis-aligned box sector `[min, max]` described by six inward-facing planes.
fn box_sector(min: [f32; 3], max: [f32; 3], flags: u32) -> crate::RenderLevelSectorTopologyPlan {
    let mut containment_planes = Vec::new();
    for axis in 0..3 {
        let mut normal = [0.0; 3];
        normal[axis] = 1.0;
        containment_planes.push(crate::RenderLevelPlanePlan {
            normal,
            distance: min[axis],
        });
        normal[axis] = -1.0;
        containment_planes.push(crate::RenderLevelPlanePlan {
            normal,
            distance: -max[axis],
        });
    }
    crate::RenderLevelSectorTopologyPlan {
        flags,
        containment_planes,
        portals: Vec::new(),
    }
}

#[test]
fn containing_sector_prefers_hint_and_keeps_it_outside_every_sector() {
    let topology = vec![
        box_sector([0.0, 0.0, 0.0], [100.0, 100.0, 100.0], 0),
        box_sector([50.0, 0.0, 0.0], [200.0, 100.0, 100.0], 0),
    ];
    assert_eq!(
        crate::containing_sector_index(&topology, [10.0, 10.0, 10.0], None),
        Some(0)
    );
    assert_eq!(
        crate::containing_sector_index(&topology, [150.0, 10.0, 10.0], None),
        Some(1)
    );
    assert_eq!(
        crate::containing_sector_index(&topology, [75.0, 10.0, 10.0], Some(1)),
        Some(1)
    );
    assert_eq!(
        crate::containing_sector_index(&topology, [500.0, 10.0, 10.0], Some(1)),
        Some(1)
    );
    assert_eq!(
        crate::containing_sector_index(&topology, [500.0, 10.0, 10.0], None),
        None
    );
}

#[test]
fn shadow_caster_without_sector_links_is_placed_by_position() {
    let mut drawable = test_drawable("actor", Some("actor"), Some(7), None);
    drawable.thing_index = 3;
    drawable.thing_guid = 40;
    drawable.frame_position = Some([150.0, 50.0, 0.0]);
    drawable.geometry.vertices = vec![
        test_model_vertex([-4.0, -4.0, 0.0]),
        test_model_vertex([4.0, -4.0, 0.0]),
        test_model_vertex([0.0, 4.0, 60.0]),
    ];
    drawable.geometry.indices = vec![0, 1, 2];
    let mut plan = crate::RenderScenePlan::default();
    let mut level = test_level_floor();
    level.sector_topology = vec![
        box_sector([0.0, 0.0, -50.0], [100.0, 100.0, 200.0], 0),
        box_sector([100.0, 0.0, -50.0], [200.0, 100.0, 200.0], 0x0001_0000),
    ];
    plan.level = Some(level);
    plan.appended_thing_collisions.insert(
        40,
        crate::ThingCollisionShapePlan {
            collide_type: 2,
            collide_radius_bits: 14.0f32.to_bits(),
            collide_height_bits: 72.0f32.to_bits(),
        },
    );
    plan.drawables.push(drawable);

    let bases = scene_shadow_caster_bases(&plan);
    assert_eq!(bases.len(), 1);
    assert_eq!(bases[0].sector_index, Some(1));
    assert!(bases[0].uses_sector_global_light);
    assert_eq!(bases[0].collide_type, 2);
    assert_eq!(bases[0].collide_radius, 14.0);
    assert_eq!(bases[0].collide_height, 72.0);
}

#[test]
fn a_thing_without_sector_links_takes_the_ambient_of_the_sector_around_it() {
    let floor = |distance: f32| crate::RenderLevelSectorTopologyPlan {
        flags: 0,
        containment_planes: vec![crate::RenderLevelPlanePlan {
            normal: [1.0, 0.0, 0.0],
            distance,
        }],
        portals: Vec::new(),
    };
    let mut level = test_level_floor();
    level.ambient_color = [0.0; 3];
    level.sector_ambient_colors = vec![[0.0; 3], [25_500.0; 3]];
    level.sector_topology = vec![floor(1000.0), floor(0.0)];
    let lighting = crate::render_scene::model_lighting_for_thing(
        Some(&level),
        Some(0),
        &[],
        Some([10.0, 0.0, 0.0]),
    );
    assert_eq!(lighting.sector_index, Some(1));
    assert!((lighting.ambient_rgb[0] - 25_500.0 * MODEL_AMBIENT_SCALE / 255.0).abs() < 0.0001);
}
