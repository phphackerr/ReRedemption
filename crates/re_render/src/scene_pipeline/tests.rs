use super::*;
use crate::{
    SceneCameraStartUpload, SkyAnimationBoneUpload, SkyAnimationKeyUpload, SkyAnimationTrackUpload,
    TextureResourceDesc, TextureResourceKind,
};

#[test]
fn shell_full_add_material_uses_additive_fullbright_mode_and_slides() {
    let material = crate::MaterialBindContract {
        scope: crate::MaterialBindScope::Shell,
        material_index: 0,
        name: "redCloudShell".to_owned(),
        texture_indices: vec![0],
        passes: vec![crate::MaterialPassBindContract {
            pass_index: 0,
            texture_name: "redCloudShell.tga".to_owned(),
            texture_semantic: crate::TextureSemantic::Bitmap,
            texture_index: Some(0),
            blend_mode: Some("full_add".to_owned()),
            no_mip: false,
            slide_uv_bits: [0.1f32.to_bits(), 0.1f32.to_bits()],
            synthetic_default: false,
        }],
        num_frames: 1,
        page_flip_ms: 0,
        glow_ramp_style: 0,
        flicker_style: 0,
        pass_count: 1,
        uses_lightmap: false,
        uses_lightadd: false,
        fully_lit: false,
        add_blend: false,
        sub_blend: false,
        alpha_test: false,
        masked: false,
        one_sided: false,
    };

    assert_eq!(
        shell_material_render_mode(&material),
        (ShellPipelineKind::Additive, true)
    );
    assert_eq!(
        slide_uv_per_second(material.passes[0].slide_uv_bits),
        [0.1, -0.1]
    );
}

#[test]
fn shell_plain_material_falls_back_to_alpha_lit_mode() {
    let material = crate::MaterialBindContract {
        scope: crate::MaterialBindScope::Shell,
        material_index: 0,
        name: "red".to_owned(),
        texture_indices: vec![],
        passes: vec![],
        num_frames: 1,
        page_flip_ms: 0,
        glow_ramp_style: 0,
        flicker_style: 0,
        pass_count: 0,
        uses_lightmap: false,
        uses_lightadd: false,
        fully_lit: false,
        add_blend: false,
        sub_blend: false,
        alpha_test: false,
        masked: false,
        one_sided: false,
    };
    assert_eq!(
        shell_material_render_mode(&material),
        (ShellPipelineKind::Alpha, false)
    );
}

#[test]
fn texture_resource_ordinal_counts_previous_resources_of_same_kind() {
    let textures = vec![
        texture(TextureResourceKind::Lightmap),
        texture(TextureResourceKind::Lightmap),
        texture(TextureResourceKind::Bitmap),
        texture(TextureResourceKind::Bitmap),
    ];

    assert_eq!(texture_resource_ordinal(&textures, 0), Some(0));
    assert_eq!(texture_resource_ordinal(&textures, 1), Some(1));
    assert_eq!(texture_resource_ordinal(&textures, 2), Some(0));
    assert_eq!(texture_resource_ordinal(&textures, 3), Some(1));
}

#[test]
fn fit_bounds_matrix_keeps_center_visible() {
    let matrix = fit_bounds_matrix(
        SceneBounds {
            min: [10.0, 20.0, -1.0],
            max: [30.0, 60.0, 1.0],
        },
        1280,
        720,
    );
    let ndc = project_point(matrix, [20.0, 40.0, 0.0]);

    assert!(ndc[0].abs() < 0.25);
    assert!(ndc[1].abs() < 0.25);
    assert!((0.0..=1.0).contains(&ndc[2]));
}

#[test]
fn fit_bounds_matrix_uses_perspective_depth() {
    let bounds = SceneBounds {
        min: [0.0, 0.0, -100.0],
        max: [10.0, 10.0, 300.0],
    };
    let matrix = fit_bounds_matrix(bounds, 1280, 720);
    let nearish = project_point(matrix, [5.0, 5.0, 300.0]);
    let farish = project_point(matrix, [5.0, 5.0, -100.0]);

    assert!((0.0..=1.0).contains(&nearish[2]));
    assert!((0.0..=1.0).contains(&farish[2]));
    assert!(nearish[2] < farish[2]);
}

#[test]
fn identity_frustum_culls_bounds_outside_clip_space() {
    let frustum = SceneFrustum::from_view_projection(identity_matrix()).expect("frustum");

    assert!(frustum.bounds_visible(DrawBounds {
        min: [-0.5, -0.5, -0.5],
        max: [0.5, 0.5, 0.5],
    }));
    assert!(!frustum.bounds_visible(DrawBounds {
        min: [2.0, -0.5, -0.5],
        max: [3.0, 0.5, 0.5],
    }));
    assert!(frustum.sphere_visible([0.0, 0.0, 0.0], 0.5));
    assert!(!frustum.sphere_visible([3.0, 0.0, 0.0], 0.5));
}

#[test]
fn portal_visibility_recurses_into_visible_linked_sector() {
    let topology = vec![
        re_scene::RenderLevelSectorTopologyPlan {
            flags: 0,
            containment_planes: Vec::new(),
            portals: vec![re_scene::RenderLevelPortalPlan {
                linked_sector_index: Some(1),
                vertices: [
                    [-0.5, -0.5, 0.5],
                    [0.5, -0.5, 0.5],
                    [0.5, 0.5, 0.5],
                    [-0.5, 0.5, 0.5],
                ],
                plane_point: [-0.5, -0.5, 0.5],
                plane_normal: [0.0, 0.0, -1.0],
            }],
        },
        re_scene::RenderLevelSectorTopologyPlan {
            flags: 0,
            containment_planes: Vec::new(),
            portals: Vec::new(),
        },
    ];

    let visible = portal_visible_sector_set(&topology, [0.0, 0.0, 0.0], identity_matrix());

    assert_eq!(visible, BTreeSet::from([0, 1]));
}

#[test]
fn an_eye_sees_through_a_doorway_too_near_to_be_drawn() {
    let room_behind_a_doorway_at = |z: f32| {
        let corners = [[-9.0, -9.0], [9.0, -9.0], [9.0, 9.0], [-9.0, 9.0]];
        let doorway = re_scene::RenderLevelPortalPlan {
            linked_sector_index: Some(1),
            vertices: corners.map(|[x, y]| [x, y, z]),
            plane_point: [0.0, 0.0, z],
            plane_normal: [0.0, 0.0, 1.0],
        };
        [vec![doorway], Vec::new()].map(|portals| re_scene::RenderLevelSectorTopologyPlan {
            flags: 0,
            containment_planes: Vec::new(),
            portals,
        })
    };
    // Looking along -z, with nothing nearer than 10 drawn.
    let mut projection = glam::Mat4::from_diagonal(glam::Vec4::new(1.0, 1.0, -1.0, 0.0));
    projection.z_axis.w = -1.0;
    projection.w_axis.z = -10.0;
    let sees_into = |z: f32| {
        let level = room_behind_a_doorway_at(z);
        portal_visible_sector_set(&level, [0.0; 3], projection.to_cols_array_2d()).contains(&1)
    };
    assert!(sees_into(-50.0));
    assert!(sees_into(-5.0));
    assert!(sees_into(-0.5));
    assert!(!sees_into(50.0));
}

#[test]
fn what_is_seen_between_two_doorways_is_not_forgotten() {
    // A hall is seen through its left and its right door, and at last through one between them;
    // only that one looks upon the door to the room behind.
    let door = |to: u32, from_x: f32, to_x: f32, z: f32| re_scene::RenderLevelPortalPlan {
        linked_sector_index: Some(to),
        vertices: [[from_x, -0.5], [to_x, -0.5], [to_x, 0.5], [from_x, 0.5]]
            .map(|[x, y]| [x, y, z]),
        plane_point: [from_x, -0.5, z],
        plane_normal: [0.0, 0.0, -1.0],
    };
    let sector = |portals| re_scene::RenderLevelSectorTopologyPlan {
        flags: 0,
        containment_planes: Vec::new(),
        portals,
    };
    let level = [
        sector(vec![
            door(1, -0.9, -0.6, 0.2),
            door(1, 0.6, 0.9, 0.2),
            door(1, -0.2, 0.2, 0.2),
        ]),
        sector(vec![door(2, -0.1, 0.1, 0.4)]),
        sector(Vec::new()),
    ];
    let visible = portal_visible_sector_set(&level, [0.0; 3], identity_matrix());
    assert_eq!(visible, BTreeSet::from([0, 1, 2]));
}

#[test]
fn portal_visibility_rejects_portal_outside_parent_screen_rect() {
    let topology = vec![
        re_scene::RenderLevelSectorTopologyPlan {
            flags: 0,
            containment_planes: Vec::new(),
            portals: vec![re_scene::RenderLevelPortalPlan {
                linked_sector_index: Some(1),
                vertices: [
                    [2.0, -0.5, 0.5],
                    [3.0, -0.5, 0.5],
                    [3.0, 0.5, 0.5],
                    [2.0, 0.5, 0.5],
                ],
                plane_point: [2.0, -0.5, 0.5],
                plane_normal: [0.0, 0.0, -1.0],
            }],
        },
        re_scene::RenderLevelSectorTopologyPlan {
            flags: 0,
            containment_planes: Vec::new(),
            portals: Vec::new(),
        },
    ];

    let visible = portal_visible_sector_set(&topology, [0.0, 0.0, 0.0], identity_matrix());

    assert_eq!(visible, BTreeSet::from([0]));
}

#[test]
fn shader_preserves_repeating_texture_coordinates() {
    assert!(SCENE_SHADER.contains("out.base_uv = input.base_uv + material.base_uv_offset;"));
    assert!(SCENE_SHADER.contains("out.base_uv = input.uv + material.base_uv_offset;"));
    assert!(!SCENE_SHADER.contains("fract(input.base_uv)"));
    assert!(!SCENE_SHADER.contains("fract(input.uv)"));
}

#[test]
fn shader_modulates_bitmap_textures_in_color_space() {
    assert!(
        SCENE_SHADER.contains(
            "let base_rgb = linear_to_srgb(base.rgb) * material.lightblob_color_scale.rgb;"
        )
    );
    assert!(SCENE_SHADER.contains("return vec4<f32>(rgb, color.a);"));
}

#[test]
fn shader_renders_world_lightblob_as_separate_projected_decal() {
    assert!(SCENE_SHADER.contains("fn fs_world_lightblob"));
    assert!(SCENE_SHADER.contains("textureSample(base_texture, linear_sampler, uv)"));
    assert!(!SCENE_SHADER.contains("world_lightblob_rgb(input.world_position)"));
}

#[test]
fn shader_renders_world_shadowblob_as_multiplicative_decal() {
    assert!(SCENE_SHADER.contains("fn fs_world_shadowblob"));
    assert!(SCENE_SHADER.contains("let profile = max(blob.r, max(blob.g, blob.b));"));
    assert!(SCENE_SHADER.contains("let vertical_alpha = mix(1.0, 1.0 / 3.0, uv.y);"));
    assert!(SCENE_SHADER.contains("return vec4<f32>(0.0, 0.0, 0.0, clamp(alpha"));
}

#[test]
fn rough_shadow_gpu_slots_follow_retained_casters_not_initial_sources() {
    let mut blueprint = crate::SceneResourceBlueprint::default();
    assert_eq!(world_shadowblob_slot_count(&blueprint), 0);
    blueprint
        .world_shadow_casters
        .push(crate::WorldShadowCasterUpload::default());
    assert!(blueprint.world_shadow_sources.is_empty());
    assert_eq!(
        world_shadowblob_slot_count(&blueprint),
        re_scene::upload::MAX_WORLD_SHADOWBLOB_DRAWS,
    );
}

#[test]
fn shader_renders_full_shadow_mask_as_projected_receiver_decal() {
    assert!(SCENE_SHADER.contains("fn fs_world_full_shadow"));
    // The mask has one channel: how dark each texel is.
    assert!(
        SCENE_SHADER.contains("let profile = textureSample(base_texture, linear_sampler, uv).r;")
    );
    assert!(SCENE_SHADER.contains("(3.0 - 2.0 * clamp(uv.y, 0.0, 1.0))"));
    assert!(SCENE_SHADER.contains("material.lightblob_center_distance.xyz"));
    assert!(SCENE_SHADER.contains("material.lightblob_center_distance.w"));
}

#[test]
fn full_shadow_uniform_preserves_anisotropic_mask_extents() {
    let shadow = SilhouetteShadowUpload {
        projection_center: [10.0, 20.0, 30.0],
        projection_radius: 60.0,
        projection_half_extents: [40.0, 60.0],
        projection_u_axis: [1.0, 0.0, 0.0],
        projection_v_axis: [0.0, 1.0, 0.0],
        projection_direction: [0.0, 0.0, -1.0],
        projection_max_distance: 6000.0,
        alpha: 0.25,
        ..SilhouetteShadowUpload::default()
    };
    let uniform = silhouette_shadow_params_uniform(&shadow);
    assert!((uniform.lightblob_u_axis[0] - 1.0 / 40.0).abs() < 1.0e-6);
    assert!((uniform.lightblob_v_axis[1] - 1.0 / 60.0).abs() < 1.0e-6);
    assert_eq!(uniform.lightblob_center_radius[3], 60.0);
}

#[test]
fn a_fade_dims_dark_places_as_much_as_bright_ones() {
    let color = subtractive_blend_state().color;
    assert_eq!(color.src_factor, wgpu::BlendFactor::Zero);
    assert_eq!(color.dst_factor, wgpu::BlendFactor::OneMinusSrc);
    assert_eq!(color.operation, wgpu::BlendOperation::Add);
}

#[test]
fn shader_uses_lightblob_attenuation_before_additive_blend() {
    assert!(SCENE_SHADER.contains("WORLD_LIGHTBLOB_ATTENUATION_SCALE: f32 = 0.0025510204"));
    assert!(SCENE_SHADER.contains("let brightness = current_intensity - plane_distance;"));
    assert!(!SCENE_SHADER.contains("WORLD_LIGHTBLOB_SURFACE_GAIN"));
    assert!(!SCENE_SHADER.contains("surface_response"));
    assert!(SCENE_SHADER.contains("* (brightness * WORLD_LIGHTBLOB_ATTENUATION_SCALE)"));
    assert!(SCENE_SHADER.contains("vec4<f32>(rgb, 1.0)"));
    assert!(!SCENE_SHADER.contains("linear_to_srgb(blob.rgb)"));
    assert!(!SCENE_SHADER.contains("world_lightblob_color_balance"));
}

#[test]
fn model_viewer_visibility_multiplies_script_alpha_independently() {
    assert_eq!(model_effective_alpha(1.0, 0.3), 0.3);
    assert_eq!(model_effective_alpha(0.5, 0.5), 0.25);
    assert_eq!(model_effective_alpha(0.25, 1.0), 0.25);
    assert_eq!(model_effective_alpha(0.25, 0.0), 0.0);
}

#[test]
fn shader_lifts_and_tints_a_highlighted_model() {
    assert!(SCENE_SHADER.contains("if (material.model_rollover.x > 0.0)"));
    assert!(
        SCENE_SHADER.contains(
            "let lifted = lit_rgb + vec3<f32>(150.0 / 255.0 * material.model_rollover.x);"
        )
    );
    assert!(SCENE_SHADER.contains("lit_rgb = select(lifted, lifted / peak, peak > 1.0);"));
    assert!(SCENE_SHADER.contains("* material.model_rollover.yzw * material.model_rollover.x;"));
    assert!(!SCENE_SHADER.contains("material.model_rollover.x * material.lightblob_color_scale.w"));
}

#[test]
fn shader_projects_lightblob_using_per_surface_axes() {
    assert!(SCENE_SHADER.contains("material.lightblob_center_distance.xyz"));
    assert!(SCENE_SHADER.contains("material.lightblob_center_distance.w"));
    assert!(SCENE_SHADER.contains("dot(delta, material.lightblob_u_axis.xyz)"));
    assert!(SCENE_SHADER.contains("dot(delta, material.lightblob_v_axis.xyz)"));
    assert!(SCENE_SHADER.contains("globals.world_lights[light_index]"));
}

#[test]
fn world_dynamic_light_uniforms_apply_lightblob_threshold() {
    let lights = [WorldDynamicLightUpload {
        thing_index: usize::MAX,
        sector_index: None,
        thing_guid: 0,
        position: [1.0, 2.0, 3.0],
        direction: [0.0, 0.0, -1.0],
        color_rgb: [1.0, 0.45, 0.15],
        intensity: 255.0,
        radius: 255.0,
        attenuation: 1.0,
        light_type: 0,
        cone_dot: -1.0,
        style_id: 1,
    }];

    let (uniforms, count) =
        world_dynamic_light_uniforms(&lights, &re_scene::LightStyleRuntime::default());

    assert_eq!(count, 1);
    assert_eq!(uniforms[0].position_radius, [1.0, 2.0, 3.0, 205.0]);
    assert_eq!(uniforms[0].color_intensity[0], 1.0);
    assert_eq!(uniforms[0].color_intensity[3], 255.0);
    assert_eq!(uniforms[0].params[0], 1.0);
}

#[test]
fn torch_lightblob_style_uses_runtime_value() {
    let mut runtime = re_scene::LightStyleRuntime::default();
    runtime.update_ms(16.0);
    let raw = runtime.value(1);
    let value = world_lightblob_style_value(1, &runtime);

    assert!((0.95..=1.0).contains(&raw));
    assert_eq!(value, raw);
}

#[test]
fn uv_scroll_fraction_wraps_without_clamping_repeating_uv() {
    assert!((uv_scroll_fraction(1.25) - 0.25).abs() < 0.0001);
    assert!((uv_scroll_fraction(-0.25) - 0.75).abs() < 0.0001);
    assert_eq!(uv_scroll_fraction(f32::NAN), 0.0);
}

#[test]
fn page_flip_frame_index_wraps_by_milliseconds() {
    assert_eq!(page_flip_frame_index(3, 50, 0), 0);
    assert_eq!(page_flip_frame_index(3, 50, 49), 0);
    assert_eq!(page_flip_frame_index(3, 50, 50), 1);
    assert_eq!(page_flip_frame_index(3, 50, 100), 2);
    assert_eq!(page_flip_frame_index(3, 50, 150), 0);
    assert_eq!(page_flip_frame_index(0, 50, 150), 0);
    assert_eq!(page_flip_frame_index(3, 0, 150), 0);
}

#[test]
fn a_slide_moves_the_texture_along_its_own_axes_at_full_speed() {
    // A shaft of light slides across its width alone, which hardly shows; moved along its
    // length it would flow.
    let shaft = slide_uv_per_second([0.2f32.to_bits(), 0.0f32.to_bits()]);
    assert_eq!(shaft, [0.2, 0.0]);
    // Uploaded vertices count v from the other end of the picture.
    let water = slide_uv_per_second([0.02f32.to_bits(), (-0.3f32).to_bits()]);
    assert_eq!(water, [0.02, 0.3]);
}

#[test]
fn debug_camera_uses_conservative_move_speed() {
    let camera = SceneDebugCamera::from_bounds(Some(SceneBounds {
        min: [0.0, 0.0, 0.0],
        max: [100.0, 100.0, 20.0],
    }));

    assert!(camera.move_speed < camera.distance * 0.2);
}

#[test]
fn debug_camera_look_preserves_eye_position() {
    let mut camera = SceneDebugCamera::from_bounds(Some(SceneBounds {
        min: [0.0, 0.0, 0.0],
        max: [100.0, 100.0, 20.0],
    }));
    let eye_before = glam::Vec3::from_array(camera.target) + camera.eye_offset();

    camera.look_pixels(64.0, -32.0);

    let eye_after = glam::Vec3::from_array(camera.target) + camera.eye_offset();
    assert!((eye_before - eye_after).length() < 0.001);
}

#[test]
fn debug_camera_authored_up_changes_view_and_manual_look_clears_it() {
    let mut camera = SceneDebugCamera::from_bounds(Some(SceneBounds {
        min: [0.0, 0.0, 0.0],
        max: [100.0, 100.0, 20.0],
    }));
    let world_up_view = camera.view_projection_matrix(640, 480);

    camera.up_direction = Some([0.0, 1.0, 1.0]);
    let authored_up_view = camera.view_projection_matrix(640, 480);
    assert_ne!(world_up_view, authored_up_view);

    camera.look_pixels(1.0, 0.0);
    assert_eq!(camera.up_direction, None);
}

#[test]
fn debug_camera_from_scene_start_keeps_eye_at_player_start() {
    let camera = SceneDebugCamera::from_scene_start(
        SceneCameraStartUpload {
            position: [10.0, 20.0, 30.0],
            forward: [0.0, 1.0, 0.0],
            sector_index: 3,
        },
        Some(SceneBounds {
            min: [0.0, 0.0, 0.0],
            max: [100.0, 100.0, 50.0],
        }),
    );
    let eye = camera.eye_position();

    assert!((eye[0] - 10.0).abs() < 0.001);
    assert!((eye[1] - 20.0).abs() < 0.001);
    assert!((eye[2] - 30.0).abs() < 0.001);
    assert!(camera.move_speed < 80.0);
}

#[test]
fn sky_bone_matrices_keep_bind_pose_identity() {
    let animation = sky_animation_with_bones(vec![SkyAnimationBoneUpload {
        rest_translate: [5.0, 0.0, 0.0],
        rest_matrix_inverse: mat34_translation([-5.0, 0.0, 0.0]),
        parent_id: -1,
    }]);

    let matrices = sky_bone_matrices_for_time(Some(&animation), 0);

    assert_matrix_near(matrices[0], identity_matrix());
}

#[test]
fn sky_bone_matrices_apply_translation_after_inverse_bind() {
    let mut animation = sky_animation_with_bones(vec![SkyAnimationBoneUpload {
        rest_translate: [5.0, 0.0, 0.0],
        rest_matrix_inverse: mat34_translation([-5.0, 0.0, 0.0]),
        parent_id: -1,
    }]);
    animation.tracks.push(SkyAnimationTrackUpload {
        bone_index: 0,
        track_type: 1,
        keys: vec![SkyAnimationKeyUpload {
            value: [2.0, 0.0, 0.0],
            ..SkyAnimationKeyUpload::default()
        }],
    });

    let matrices = sky_bone_matrices_for_time(Some(&animation), 0);

    assert!((matrices[0][3][0] - 2.0).abs() < 0.0001);
    assert!((matrices[0][3][1]).abs() < 0.0001);
    assert!((matrices[0][3][2]).abs() < 0.0001);
}

#[test]
fn the_sky_moves_with_its_bones() {
    let mut bones = identity_sky_bones();
    bones[1][3][0] = 2.0;
    let vertex = |bone_index| re_scene::ModelUploadVertex {
        position: [1.0, 5.0, 7.0],
        bone_index,
        ..Default::default()
    };
    let mut vertices = [vertex(0), vertex(1)];
    move_with_bones(&mut vertices, &bones);
    assert_eq!(vertices[0].position, [1.0, 5.0, 7.0]);
    assert_eq!(vertices[1].position, [3.0, 5.0, 7.0]);
}

#[test]
fn sky_bone_matrices_sample_nad_frames_at_thirty_fps() {
    let mut animation = sky_animation_with_bones(vec![SkyAnimationBoneUpload {
        rest_translate: [5.0, 0.0, 0.0],
        rest_matrix_inverse: mat34_translation([-5.0, 0.0, 0.0]),
        parent_id: -1,
    }]);
    animation.duration_ms = 60.0;
    animation.tracks.push(SkyAnimationTrackUpload {
        bone_index: 0,
        track_type: 1,
        keys: vec![
            SkyAnimationKeyUpload {
                frame_ms: 0.0,
                value: [0.0, 0.0, 0.0],
                ..SkyAnimationKeyUpload::default()
            },
            SkyAnimationKeyUpload {
                frame_ms: 30.0,
                value: [2.0, 0.0, 0.0],
                ..SkyAnimationKeyUpload::default()
            },
        ],
    });

    let matrices = sky_bone_matrices_for_time(Some(&animation), 1000);

    assert!((matrices[0][3][0] - 2.0).abs() < 0.0001);
}

fn project_point(matrix: [[f32; 4]; 4], point: [f32; 3]) -> [f32; 3] {
    let clip_x =
        matrix[0][0] * point[0] + matrix[1][0] * point[1] + matrix[2][0] * point[2] + matrix[3][0];
    let clip_y =
        matrix[0][1] * point[0] + matrix[1][1] * point[1] + matrix[2][1] * point[2] + matrix[3][1];
    let clip_z =
        matrix[0][2] * point[0] + matrix[1][2] * point[1] + matrix[2][2] * point[2] + matrix[3][2];
    let clip_w =
        matrix[0][3] * point[0] + matrix[1][3] * point[1] + matrix[2][3] * point[2] + matrix[3][3];

    [clip_x / clip_w, clip_y / clip_w, clip_z / clip_w]
}

fn texture(kind: TextureResourceKind) -> TextureResourceDesc {
    TextureResourceDesc {
        kind,
        label: String::new(),
        name: String::new(),
        width: None,
        height: None,
        rgba_byte_len: None,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        no_mip: false,
        user_count: 0,
    }
}

fn sky_animation_with_bones(bones: Vec<SkyAnimationBoneUpload>) -> SkyAnimationUpload {
    SkyAnimationUpload {
        name: "sky".to_owned(),
        duration_ms: 1000.0,
        bone_count: bones.len() as u32,
        bones,
        tracks: Vec::new(),
    }
}

fn mat34_translation(translation: [f32; 3]) -> [f32; 12] {
    [
        1.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
        0.0,
        0.0,
        1.0,
        translation[0],
        translation[1],
        translation[2],
    ]
}

fn assert_matrix_near(actual: [[f32; 4]; 4], expected: [[f32; 4]; 4]) {
    for column in 0..4 {
        for row in 0..4 {
            assert!(
                (actual[column][row] - expected[column][row]).abs() < 0.0001,
                "matrix[{column}][{row}] was {}, expected {}",
                actual[column][row],
                expected[column][row]
            );
        }
    }
}

#[test]
fn a_farther_box_has_the_greater_nearest_depth() {
    let frustum = SceneFrustum::from_view_projection(identity_matrix()).expect("frustum");
    let at = |z: f32| DrawBounds {
        min: [-0.5, -0.5, z],
        max: [0.5, 0.5, z + 0.5],
    };
    assert_eq!(frustum.nearest_depth(at(0.25)), 1.25);
    assert!(frustum.nearest_depth(at(0.25)) < frustum.nearest_depth(at(0.5)));
}

/// A model's faces wind so that the camera sees their fronts as fronts.
#[test]
fn a_face_turned_to_the_camera_shows_its_front() {
    let mut camera = SceneDebugCamera::from_bounds(None);
    camera.target = [0.0; 3];
    camera.yaw_radians = 0.4;
    camera.pitch_radians = 0.3;
    camera.distance = 50.0;
    let view = glam::Mat4::from_cols_array_2d(&camera.view_projection_matrix(640, 480));
    let out = -glam::Vec3::from_array(camera.forward_direction());
    let across = out.any_orthonormal_vector();
    let along = out.cross(across);
    // Wound about its normal, which points at the camera.
    let [a, b, c] = [glam::Vec3::ZERO, across, along].map(|point| {
        let clip = view * point.extend(1.0);
        glam::vec2(clip.x, clip.y) / clip.w
    });
    assert!((b - a).perp_dot(c - a) > 0.0);
    assert!(SCENE_SHADER.contains("let behind = front == (globals.camera_forward.w > 0.5);"));
}
