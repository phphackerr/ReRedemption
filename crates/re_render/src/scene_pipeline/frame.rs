//! Per-frame orchestration.

use super::*;

#[derive(Debug, Clone, Copy)]
pub(crate) enum ClipPlane {
    WPositive,
    Near,
    Far,
    Left(f32),
    Right(f32),
    Bottom(f32),
    Top(f32),
}

pub(crate) fn clip_homogeneous_polygon(
    vertices: &[glam::Vec4],
    plane: ClipPlane,
) -> Vec<glam::Vec4> {
    let Some(mut previous) = vertices.last().copied() else {
        return Vec::new();
    };
    let mut previous_distance = plane.distance(previous);
    let mut output = Vec::with_capacity(vertices.len() + 2);
    for &current in vertices {
        let current_distance = plane.distance(current);
        let previous_inside = previous_distance >= 0.0;
        let current_inside = current_distance >= 0.0;
        if previous_inside != current_inside {
            let denominator = previous_distance - current_distance;
            if denominator.abs() > f32::EPSILON {
                let t = previous_distance / denominator;
                output.push(previous.lerp(current, t));
            }
        }
        if current_inside {
            output.push(current);
        }
        previous = current;
        previous_distance = current_distance;
    }
    output
}

pub(crate) fn trim_tga_extension(name: &str) -> &str {
    name.rsplit_once('.')
        .filter(|(_, extension)| extension.eq_ignore_ascii_case("tga"))
        .map(|(stem, _)| stem)
        .unwrap_or(name)
}

pub(crate) fn uv_scroll_fraction(value: f32) -> f32 {
    if value.is_finite() {
        value.rem_euclid(1.0)
    } else {
        0.0
    }
}

pub(crate) fn finite_or_zero(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

pub(crate) fn elapsed_ms(start: Instant) -> f32 {
    start.elapsed().as_secs_f32() * 1000.0
}

pub(crate) fn model_effective_alpha(script_alpha: f32, viewer_visibility: f32) -> f32 {
    script_alpha.clamp(0.0, 1.0) * viewer_visibility.clamp(0.0, 1.0)
}

pub(crate) fn identity_matrix() -> [[f32; 4]; 4] {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

pub(crate) fn globals_for_camera(
    camera: &SceneDebugCamera,
    width: u32,
    height: u32,
    visual: SceneVisualUniformParams,
    world_lights: [SceneWorldDynamicLightUniform; MAX_WORLD_DYNALIGHTS],
    world_light_count: usize,
    animation_time_ms: u64,
) -> SceneGlobalsUniform {
    let camera_position = camera.eye_position();
    let camera_forward = camera.forward_direction();
    SceneGlobalsUniform {
        view_proj: camera.view_projection_matrix_with_far(
            width,
            height,
            (visual.fog_far_clip > 0.0).then_some(visual.fog_far_clip),
        ),
        sky_view_proj: camera.sky_view_projection_matrix(width, height),
        camera_position_gamma: [
            camera_position[0],
            camera_position[1],
            camera_position[2],
            visual.gamma,
        ],
        camera_forward: [camera_forward[0], camera_forward[1], camera_forward[2], 0.0],
        fog_color_mode: [
            visual.fog_color_rgb[0],
            visual.fog_color_rgb[1],
            visual.fog_color_rgb[2],
            visual.fog_mode as f32,
        ],
        fog_params: [
            visual.fog_start_or_density,
            visual.fog_end,
            if visual.fog_enabled { 1.0 } else { 0.0 },
            visual.fog_far_clip,
        ],
        world_light_count_time: [
            world_light_count as f32,
            animation_time_ms as f32 / 1000.0,
            0.0,
            0.0,
        ],
        world_lights,
    }
}

pub(crate) fn mat34_to_mat4_cols(matrix: [f32; 12]) -> [[f32; 4]; 4] {
    [
        [matrix[0], matrix[1], matrix[2], 0.0],
        [matrix[3], matrix[4], matrix[5], 0.0],
        [matrix[6], matrix[7], matrix[8], 0.0],
        [matrix[9], matrix[10], matrix[11], 1.0],
    ]
}

#[cfg(test)]
pub(crate) fn fit_bounds_matrix(bounds: SceneBounds, width: u32, height: u32) -> [[f32; 4]; 4] {
    SceneDebugCamera::from_bounds(Some(bounds)).view_projection_matrix(width, height)
}

/// The shaders, layouts and pipelines the scene is drawn with. They do not depend on the scene,
/// so all scenes share them: compiling them takes a while, and holds up drawing meanwhile even
/// when another thread does it.
#[derive(Clone, Debug)]
pub(crate) struct ScenePipelineSet {
    pub(crate) globals_bind_group_layout: wgpu::BindGroupLayout,
    pub(crate) material_bind_group_layout: wgpu::BindGroupLayout,
    pub(crate) pipeline_layout: wgpu::PipelineLayout,
    pub(crate) shell_alpha_bind_group_layout: wgpu::BindGroupLayout,
    pub(crate) world_pipeline: wgpu::RenderPipeline,
    pub(crate) world_fully_lit_pipeline: wgpu::RenderPipeline,
    pub(crate) world_additive_pipeline: wgpu::RenderPipeline,
    pub(crate) world_fully_lit_additive_pipeline: wgpu::RenderPipeline,
    pub(crate) world_subtractive_pipeline: wgpu::RenderPipeline,
    pub(crate) world_fully_lit_subtractive_pipeline: wgpu::RenderPipeline,
    pub(crate) world_modulate_pipeline: wgpu::RenderPipeline,
    pub(crate) world_fully_lit_modulate_pipeline: wgpu::RenderPipeline,
    pub(crate) world_mod_plus_dest_pipeline: wgpu::RenderPipeline,
    pub(crate) world_fully_lit_mod_plus_dest_pipeline: wgpu::RenderPipeline,
    pub(crate) world_saturate_decal_pipeline: wgpu::RenderPipeline,
    pub(crate) world_fully_lit_saturate_decal_pipeline: wgpu::RenderPipeline,
    pub(crate) world_lightmap_modulate_pipeline: wgpu::RenderPipeline,
    pub(crate) world_lightmap_additive_pipeline: wgpu::RenderPipeline,
    pub(crate) world_light_layer_pipeline: wgpu::RenderPipeline,
    pub(crate) world_reflective_pipeline: wgpu::RenderPipeline,
    pub(crate) world_mirror_pipeline: wgpu::RenderPipeline,
    pub(crate) world_shadowblob_pipeline: wgpu::RenderPipeline,
    pub(crate) silhouette_shadow_receiver_pipeline: wgpu::RenderPipeline,
    pub(crate) world_lightblob_pipeline: wgpu::RenderPipeline,
    pub(crate) darkening_mark_pipeline: wgpu::RenderPipeline,
    pub(crate) tinting_mark_pipeline: wgpu::RenderPipeline,
    pub(crate) sky_pipeline: wgpu::RenderPipeline,
    pub(crate) model_pipeline: wgpu::RenderPipeline,
    pub(crate) model_shell_pipeline: wgpu::RenderPipeline,
    pub(crate) model_shell_additive_pipeline: wgpu::RenderPipeline,
    pub(crate) model_shell_subtractive_pipeline: wgpu::RenderPipeline,
    pub(crate) model_shell_modulate_pipeline: wgpu::RenderPipeline,
    pub(crate) model_shell_mod_plus_dest_pipeline: wgpu::RenderPipeline,
    pub(crate) model_shell_saturate_decal_pipeline: wgpu::RenderPipeline,
    pub(crate) model_additive_pipeline: wgpu::RenderPipeline,
    pub(crate) model_subtractive_pipeline: wgpu::RenderPipeline,
    pub(crate) model_modulate_pipeline: wgpu::RenderPipeline,
    pub(crate) model_mod_plus_dest_pipeline: wgpu::RenderPipeline,
    pub(crate) model_saturate_decal_pipeline: wgpu::RenderPipeline,
    pub(crate) screen_effect_bind_group_layout: wgpu::BindGroupLayout,
    pub(crate) screen_flash_pipeline: wgpu::RenderPipeline,
    pub(crate) screen_fade_pipeline: wgpu::RenderPipeline,
}

impl ScenePipelineSet {
    /// The pipelines for drawing on `device` in `surface_format`, compiled when first asked for.
    pub(crate) fn shared(device: &wgpu::Device, surface_format: wgpu::TextureFormat) -> Self {
        type Compiled = Vec<(wgpu::Device, wgpu::TextureFormat, ScenePipelineSet)>;
        static COMPILED: std::sync::Mutex<Compiled> = std::sync::Mutex::new(Vec::new());
        let mut compiled = COMPILED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // A new device, as after the window was lost, leaves nothing of the old one in use.
        compiled.retain(|(of, _, _)| of == device);
        if let Some((_, _, set)) = compiled
            .iter()
            .find(|(_, format, _)| *format == surface_format)
        {
            return set.clone();
        }
        let set = Self::create(device, surface_format);
        compiled.push((device.clone(), surface_format, set.clone()));
        set
    }

    pub(crate) fn create(device: &wgpu::Device, surface_format: wgpu::TextureFormat) -> Self {
        let globals_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ReRedemption scene globals layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    // All materials are sampled alike. A sampler costs each group it is bound
                    // in some memory, so it is not bound with the materials.
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let material_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ReRedemption material layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ReRedemption scene pipeline layout"),
            bind_group_layouts: &[
                Some(&globals_bind_group_layout),
                Some(&material_bind_group_layout),
            ],
            immediate_size: 0,
        });
        let shell_alpha_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ReRedemption model shell alpha layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
        let shell_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ReRedemption model shell pipeline layout"),
                bind_group_layouts: &[
                    Some(&globals_bind_group_layout),
                    Some(&material_bind_group_layout),
                    Some(&shell_alpha_bind_group_layout),
                ],
                immediate_size: 0,
            });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ReRedemption scene shader"),
            source: wgpu::ShaderSource::Wgsl(SCENE_SHADER.into()),
        });
        let world_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world pipeline",
            "vs_world",
            "fs_world",
            world_vertex_buffer_layout(),
            Some(wgpu::BlendState::ALPHA_BLENDING),
            true,
        );
        let world_fully_lit_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world fully-lit pipeline",
            "vs_world",
            "fs_world_fully_lit",
            world_vertex_buffer_layout(),
            Some(wgpu::BlendState::ALPHA_BLENDING),
            true,
        );
        let world_additive_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world additive pipeline",
            "vs_world",
            "fs_world_layer",
            world_vertex_buffer_layout(),
            Some(additive_blend_state()),
            false,
        );
        let world_fully_lit_additive_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world fully-lit additive pipeline",
            "vs_world",
            "fs_world_fully_lit_layer",
            world_vertex_buffer_layout(),
            Some(additive_blend_state()),
            false,
        );
        let world_subtractive_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world subtractive pipeline",
            "vs_world",
            "fs_world_layer",
            world_vertex_buffer_layout(),
            Some(subtractive_blend_state()),
            false,
        );
        let world_fully_lit_subtractive_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world fully-lit subtractive pipeline",
            "vs_world",
            "fs_world_fully_lit_layer",
            world_vertex_buffer_layout(),
            Some(subtractive_blend_state()),
            false,
        );
        let world_modulate_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world modulate pipeline",
            "vs_world",
            "fs_world_layer",
            world_vertex_buffer_layout(),
            Some(modulate_blend_state()),
            false,
        );
        let world_fully_lit_modulate_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world fully-lit modulate pipeline",
            "vs_world",
            "fs_world_fully_lit_layer",
            world_vertex_buffer_layout(),
            Some(modulate_blend_state()),
            false,
        );
        let world_mod_plus_dest_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world mod-plus-dest pipeline",
            "vs_world",
            "fs_world_layer",
            world_vertex_buffer_layout(),
            Some(mod_plus_dest_blend_state()),
            false,
        );
        let world_fully_lit_mod_plus_dest_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world fully-lit mod-plus-dest pipeline",
            "vs_world",
            "fs_world_fully_lit_layer",
            world_vertex_buffer_layout(),
            Some(mod_plus_dest_blend_state()),
            false,
        );
        let world_saturate_decal_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world saturate decal pipeline",
            "vs_world",
            "fs_world_layer",
            world_vertex_buffer_layout(),
            Some(saturate_decal_blend_state()),
            false,
        );
        let world_fully_lit_saturate_decal_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world fully-lit saturate decal pipeline",
            "vs_world",
            "fs_world_fully_lit_layer",
            world_vertex_buffer_layout(),
            Some(saturate_decal_blend_state()),
            false,
        );
        let world_lightmap_modulate_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world lightmap modulate pipeline",
            "vs_world",
            "fs_world_lightmap",
            world_vertex_buffer_layout(),
            Some(modulate_blend_state()),
            false,
        );
        let world_lightmap_additive_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world lightmap additive pipeline",
            "vs_world",
            "fs_world_lightmap",
            world_vertex_buffer_layout(),
            Some(additive_blend_state()),
            false,
        );
        let world_light_layer_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world light layer pipeline",
            "vs_world",
            "fs_world_light_layer",
            world_vertex_buffer_layout(),
            Some(additive_blend_state()),
            false,
        );
        let world_reflective_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption polished surface pipeline",
            "vs_world",
            "fs_world_reflective",
            world_vertex_buffer_layout(),
            Some(wgpu::BlendState::ALPHA_BLENDING),
            true,
        );
        // A bare mirror only takes its place in the depth buffer, before what is behind it.
        let nothing = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let world_mirror_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption mirror surface pipeline",
            "vs_world",
            "fs_world_mirror",
            world_vertex_buffer_layout(),
            Some(wgpu::BlendState {
                color: nothing,
                alpha: nothing,
            }),
            true,
        );
        let world_shadowblob_pipeline = create_scene_pipeline_with_depth_compare(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world shadowblob pipeline",
            "vs_world",
            "fs_world_shadowblob",
            world_vertex_buffer_layout(),
            Some(shadow_multiply_blend_state()),
            false,
            wgpu::CompareFunction::LessEqual,
        );
        let silhouette_shadow_receiver_pipeline = create_scene_pipeline_with_depth_compare(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption full shadow mask receiver pipeline",
            "vs_world",
            "fs_world_full_shadow",
            world_vertex_buffer_layout(),
            Some(shadow_multiply_blend_state()),
            false,
            wgpu::CompareFunction::LessEqual,
        );
        let darkening_mark_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption darkening mark pipeline",
            "vs_world",
            "fs_world_mark",
            world_vertex_buffer_layout(),
            Some(subtractive_blend_state()),
            false,
        );
        let tinting_mark_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption tinting mark pipeline",
            "vs_world",
            "fs_world_mark",
            world_vertex_buffer_layout(),
            Some(saturate_decal_blend_state()),
            false,
        );
        let world_lightblob_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption world lightblob pipeline",
            "vs_world",
            "fs_world_lightblob",
            world_vertex_buffer_layout(),
            Some(one_one_additive_blend_state()),
            false,
        );
        let sky_pipeline = create_scene_pipeline_with_depth_compare(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption sky pipeline",
            "vs_sky",
            "fs_model",
            model_vertex_buffer_layout(),
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
            wgpu::CompareFunction::LessEqual,
        );
        let model_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption model pipeline",
            "vs_model",
            "fs_model",
            model_vertex_buffer_layout(),
            Some(wgpu::BlendState::ALPHA_BLENDING),
            true,
        );
        let model_shell_pipeline = create_scene_pipeline(
            device,
            &shell_pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption model shell pipeline",
            "vs_model",
            "fs_model_shell",
            model_vertex_buffer_layout(),
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
        );
        let model_shell_additive_pipeline = create_scene_pipeline(
            device,
            &shell_pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption model shell additive pipeline",
            "vs_model",
            "fs_model_shell",
            model_vertex_buffer_layout(),
            Some(additive_blend_state()),
            false,
        );
        let model_shell_subtractive_pipeline = create_scene_pipeline(
            device,
            &shell_pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption model shell subtractive pipeline",
            "vs_model",
            "fs_model_shell",
            model_vertex_buffer_layout(),
            Some(subtractive_blend_state()),
            false,
        );
        let model_shell_modulate_pipeline = create_scene_pipeline(
            device,
            &shell_pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption model shell modulate pipeline",
            "vs_model",
            "fs_model_shell",
            model_vertex_buffer_layout(),
            Some(modulate_blend_state()),
            false,
        );
        let model_shell_mod_plus_dest_pipeline = create_scene_pipeline(
            device,
            &shell_pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption model shell mod-plus-dest pipeline",
            "vs_model",
            "fs_model_shell",
            model_vertex_buffer_layout(),
            Some(mod_plus_dest_blend_state()),
            false,
        );
        let model_shell_saturate_decal_pipeline = create_scene_pipeline(
            device,
            &shell_pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption model shell saturate decal pipeline",
            "vs_model",
            "fs_model_shell",
            model_vertex_buffer_layout(),
            Some(saturate_decal_blend_state()),
            false,
        );
        let model_additive_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption model additive pipeline",
            "vs_model",
            "fs_model",
            model_vertex_buffer_layout(),
            Some(additive_blend_state()),
            false,
        );
        let model_subtractive_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption model subtractive pipeline",
            "vs_model",
            "fs_model",
            model_vertex_buffer_layout(),
            Some(subtractive_blend_state()),
            false,
        );
        let model_modulate_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption model modulate pipeline",
            "vs_model",
            "fs_model",
            model_vertex_buffer_layout(),
            Some(modulate_blend_state()),
            false,
        );
        let model_mod_plus_dest_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption model mod-plus-dest pipeline",
            "vs_model",
            "fs_model",
            model_vertex_buffer_layout(),
            Some(mod_plus_dest_blend_state()),
            false,
        );
        let model_saturate_decal_pipeline = create_scene_pipeline(
            device,
            &pipeline_layout,
            &shader,
            surface_format,
            "ReRedemption model saturate decal pipeline",
            "vs_model",
            "fs_model",
            model_vertex_buffer_layout(),
            Some(saturate_decal_blend_state()),
            false,
        );
        let screen_effect_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ReRedemption screen effect layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
        let screen_effect_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ReRedemption screen effect pipeline layout"),
                bind_group_layouts: &[Some(&screen_effect_bind_group_layout)],
                immediate_size: 0,
            });
        let screen_effect_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ReRedemption screen effect shader"),
            source: wgpu::ShaderSource::Wgsl(SCREEN_EFFECT_SHADER.into()),
        });
        let screen_flash_pipeline = create_screen_effect_pipeline(
            device,
            &screen_effect_pipeline_layout,
            &screen_effect_shader,
            surface_format,
            "ReRedemption screen flash pipeline",
            additive_blend_state(),
        );
        let screen_fade_pipeline = create_screen_effect_pipeline(
            device,
            &screen_effect_pipeline_layout,
            &screen_effect_shader,
            surface_format,
            "ReRedemption screen fade pipeline",
            subtractive_blend_state(),
        );
        Self {
            globals_bind_group_layout,
            material_bind_group_layout,
            pipeline_layout,
            shell_alpha_bind_group_layout,
            world_pipeline,
            world_fully_lit_pipeline,
            world_additive_pipeline,
            world_fully_lit_additive_pipeline,
            world_subtractive_pipeline,
            world_fully_lit_subtractive_pipeline,
            world_modulate_pipeline,
            world_fully_lit_modulate_pipeline,
            world_mod_plus_dest_pipeline,
            world_fully_lit_mod_plus_dest_pipeline,
            world_saturate_decal_pipeline,
            world_fully_lit_saturate_decal_pipeline,
            world_lightmap_modulate_pipeline,
            world_lightmap_additive_pipeline,
            world_light_layer_pipeline,
            world_reflective_pipeline,
            world_mirror_pipeline,
            world_shadowblob_pipeline,
            silhouette_shadow_receiver_pipeline,
            world_lightblob_pipeline,
            darkening_mark_pipeline,
            tinting_mark_pipeline,
            sky_pipeline,
            model_pipeline,
            model_shell_pipeline,
            model_shell_additive_pipeline,
            model_shell_subtractive_pipeline,
            model_shell_modulate_pipeline,
            model_shell_mod_plus_dest_pipeline,
            model_shell_saturate_decal_pipeline,
            model_additive_pipeline,
            model_subtractive_pipeline,
            model_modulate_pipeline,
            model_mod_plus_dest_pipeline,
            model_saturate_decal_pipeline,
            screen_effect_bind_group_layout,
            screen_flash_pipeline,
            screen_fade_pipeline,
        }
    }
}

fn animated_sets(sets: &[DrawBindGroupSet]) -> Vec<usize> {
    let sets = sets.iter().enumerate();
    sets.filter_map(|(index, set)| set.has_animation().then_some(index))
        .collect()
}

impl SceneRenderPipeline {
    pub fn set_random_stream(&mut self, random: re_core::rng::SharedRandom) {
        self.light_styles.set_random_stream(random);
    }

    pub fn new(
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        surface_format: wgpu::TextureFormat,
        resources: GpuSceneStaticResources,
        bounds: Option<SceneBounds>,
    ) -> Self {
        let pipeline_set = ScenePipelineSet::shared(device, surface_format);
        Self::with_pipeline_set(device, queue, pipeline_set, resources, bounds, None)
    }

    /// What the scene is drawn with on the graphics card.
    pub fn resources(&self) -> &GpuSceneStaticResources {
        &self.resources
    }

    /// A renderer for a changed scene, drawn with the same shaders and pipelines. Its models
    /// carry on with their clips, apart from the `changed_drawables`.
    pub fn rebuilt_with_resources(
        &self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        resources: GpuSceneStaticResources,
        bounds: Option<SceneBounds>,
        changed_drawables: &[usize],
    ) -> Self {
        let mut rebuilt = Self::with_pipeline_set(
            device,
            queue,
            self.pipeline_set.clone(),
            resources,
            bounds,
            Some(self),
        );
        // A model changing in the dark does not light the screen up.
        rebuilt.set_screen_effects(queue, self.screen_effects.clone());
        // Nor do the lights of things go out for a moment.
        rebuilt.light_styles = self.light_styles.clone();
        // The arrow of a bow stays off the string.
        rebuilt.hidden_model_surface_tags = self.hidden_model_surface_tags.clone();
        let lights = &self.resources.blueprint.shadow_lights;
        let of_things = lights
            .iter()
            .filter(|light| light.thing_index != usize::MAX)
            .copied()
            .collect::<Vec<_>>();
        rebuilt.set_thing_lights(device, &of_things);
        rebuilt.set_marks(device, queue, self.marks().to_vec());
        rebuilt
            .resources
            .relight_models_near_thing_lights(queue, &rebuilt.light_styles, None);
        rebuilt.carry_animations_from(queue, self, changed_drawables);
        rebuilt
    }

    /// Brings the drawables `remade` up to `upload`: models that joined the scene and those of
    /// things that changed. `bitmaps` are the pictures they brought. Everything else stays as it
    /// is, and the models carry on with their clips, apart from the `changed` ones.
    pub fn update_models(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        upload: &crate::RenderSceneUpload,
        bitmaps: &[crate::BitmapTextureUpload],
        remade: &BTreeSet<usize>,
        changed: &[usize],
    ) -> Result<(), crate::GpuUploadError> {
        let known = self.resources.model_drawables.len();
        let now_ms = self.animation_time_ms;
        let numbers = self
            .resources
            .update_models(device, queue, upload, bitmaps, remade, changed, now_ms)?;
        let made = remade.iter().map(|&index| &upload.drawables[index]);
        self.bounds = SceneBounds::with_drawables(self.bounds, made.clone());

        self.update_draws_of_models(device, queue, remade, &numbers);

        let shells = create_shell_material_bind_groups(
            device,
            &self.material_bind_group_layout,
            &self.fallback_view,
            &self.resources,
            &self.shell_material_bind_groups,
        );
        self.shell_material_bind_groups.extend(shells);
        let without_shell = made
            .clone()
            .map(|drawable| drawable.thing_guid)
            .filter(|guid| !self.shell_alpha_bind_groups.contains_key(guid));
        let shells = create_shell_alpha_bind_groups(
            device,
            &self.pipeline_set.shell_alpha_bind_group_layout,
            without_shell,
        );
        self.shell_alpha_bind_groups.extend(shells);

        let shadows = create_silhouette_shadow_receiver_bind_groups(
            device,
            &self.material_bind_group_layout,
            &self.fallback_view,
            &self.resources,
            self.silhouette_shadow_receiver_bind_groups.len(),
        );
        self.silhouette_shadow_receiver_bind_groups.extend(shadows);
        let casting = made
            .filter(|drawable| drawable.casts_shadow)
            .map(|drawable| drawable.thing_index)
            .collect::<BTreeSet<_>>();
        if !casting.is_empty() {
            let shadows = self.resources.silhouette_shadows.iter().enumerate();
            let shadows = shadows
                .filter(|(_, shadow)| casting.contains(&shadow.thing_index))
                .map(|(index, _)| index)
                .collect::<Vec<_>>();
            self.update_silhouette_shadow_receiver_bind_groups_for_indices(queue, &shadows);
            // Those shadows have yet to pick their lights.
            self.thing_lights_changed = true;
        }

        self.posed_model_drawables
            .get_or_insert_with(|| (0..known).collect())
            .retain(|index| !remade.contains(index));
        let animated = self.resources.model_animation_drawables.iter();
        self.unposed_model_drawables.extend(
            animated
                .filter_map(|animation| animation.drawable_index)
                .filter(|index| remade.contains(index)),
        );
        self.resources
            .relight_models_near_thing_lights(queue, &self.light_styles, Some(remade));
        Ok(())
    }

    /// Draws the models under the numbers `remade` as they are now, and everything else as
    /// before, in the order a new scene would have.
    fn update_draws_of_models(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        remade: &BTreeSet<usize>,
        numbers: &crate::resources::DrawNumbers,
    ) {
        let is_remade = |index: Option<usize>| index.is_some_and(|index| remade.contains(&index));
        let plan = draw_pass_plan_of(&self.resources.blueprint, |draw| {
            is_remade(draw.drawable_index)
        });
        let (sets, bind_groups, base_textures, lightmap_textures) = create_draw_bind_groups(
            device,
            &self.material_bind_group_layout,
            &self.fallback_view,
            &self.resources,
            &plan,
            None,
        );
        self.fallback_bind_groups += bind_groups;
        self.fallback_base_textures += base_textures;
        self.fallback_lightmap_textures += lightmap_textures;
        self.draw_plan.missing_material_binds += plan.missing_material_binds;
        self.draw_plan.missing_bitmap_textures += plan.missing_bitmap_textures;
        let shown = std::mem::take(&mut self.draw_plan.items)
            .into_iter()
            .zip(std::mem::take(&mut self.draw_bind_groups))
            .filter_map(|(mut item, set)| {
                item.draw_index = numbers.draws[item.draw_index]?;
                let bind = item.material_bind_index;
                item.material_bind_index = bind.and_then(|bind| numbers.material_binds[bind]);
                Some((item, set))
            });
        let mut draws = shown
            .chain(plan.items.into_iter().zip(sets))
            .collect::<Vec<_>>();
        draws.sort_by_key(|(item, _)| draw_order(item));
        (self.draw_plan.items, self.draw_bind_groups) = draws.into_iter().unzip();
        self.animated_material_bind_group_indices = animated_sets(&self.draw_bind_groups);

        let draws = &self.resources.blueprint.draws;
        let drawn = self
            .draw_plan
            .items
            .iter()
            .map(|item| &draws[item.draw_index]);
        let models = drawn
            .clone()
            .filter(|it| it.kind == crate::DrawResourceKind::Model);
        self.draw_plan.model_items = models.count();
        // They keep how clearly they are seen and whether the pointer is over them.
        for (index, draw) in drawn.enumerate() {
            if is_remade(draw.drawable_index)
                && let Some(uniform) = self.material_params_uniform_for_draw_bind_group(index)
            {
                self.draw_bind_groups[index].params.write(queue, &uniform);
            }
        }
    }

    fn with_pipeline_set(
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        pipeline_set: ScenePipelineSet,
        mut resources: GpuSceneStaticResources,
        bounds: Option<SceneBounds>,
        previous: Option<&Self>,
    ) -> Self {
        let draw_plan = build_scene_draw_pass_plan(&resources.blueprint);
        let visual = visual_uniform_params(&resources.blueprint.visual);
        let light_styles = re_scene::LightStyleRuntime::default();
        let (world_lights, world_light_count) = world_dynamic_light_uniforms(&[], &light_styles);
        let globals = SceneGlobalsUniform {
            view_proj: identity_matrix(),
            sky_view_proj: identity_matrix(),
            camera_position_gamma: [0.0, 0.0, 0.0, visual.gamma],
            camera_forward: [0.0, 1.0, 0.0, 0.0],
            fog_color_mode: [
                visual.fog_color_rgb[0],
                visual.fog_color_rgb[1],
                visual.fog_color_rgb[2],
                visual.fog_mode as f32,
            ],
            fog_params: [
                visual.fog_start_or_density,
                visual.fog_end,
                if visual.fog_enabled { 1.0 } else { 0.0 },
                visual.fog_far_clip,
            ],
            world_light_count_time: [world_light_count as f32, 0.0, 0.0, 0.0],
            world_lights,
        };
        let globals_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ReRedemption scene globals"),
            contents: bytemuck::bytes_of(&globals),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let ScenePipelineSet {
            globals_bind_group_layout,
            material_bind_group_layout,
            pipeline_layout,
            shell_alpha_bind_group_layout,
            world_pipeline,
            world_fully_lit_pipeline,
            world_additive_pipeline,
            world_fully_lit_additive_pipeline,
            world_subtractive_pipeline,
            world_fully_lit_subtractive_pipeline,
            world_modulate_pipeline,
            world_fully_lit_modulate_pipeline,
            world_mod_plus_dest_pipeline,
            world_fully_lit_mod_plus_dest_pipeline,
            world_saturate_decal_pipeline,
            world_fully_lit_saturate_decal_pipeline,
            world_lightmap_modulate_pipeline,
            world_lightmap_additive_pipeline,
            world_light_layer_pipeline,
            world_reflective_pipeline,
            world_mirror_pipeline,
            world_shadowblob_pipeline,
            silhouette_shadow_receiver_pipeline,
            world_lightblob_pipeline,
            sky_pipeline,
            model_pipeline,
            model_shell_pipeline,
            model_shell_additive_pipeline,
            model_shell_subtractive_pipeline,
            model_shell_modulate_pipeline,
            model_shell_mod_plus_dest_pipeline,
            model_shell_saturate_decal_pipeline,
            model_additive_pipeline,
            model_subtractive_pipeline,
            model_modulate_pipeline,
            model_mod_plus_dest_pipeline,
            model_saturate_decal_pipeline,
            screen_effect_bind_group_layout,
            screen_flash_pipeline,
            screen_fade_pipeline,
            ..
        } = pipeline_set.clone();
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ReRedemption linear sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: if visual.trilinear_filtering {
                wgpu::MipmapFilterMode::Linear
            } else {
                wgpu::MipmapFilterMode::Nearest
            },
            ..wgpu::SamplerDescriptor::default()
        });
        let globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ReRedemption scene globals bind group"),
            layout: &globals_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let mirror = SceneMirror::new(device, &globals_bind_group_layout, &sampler, &globals);
        let screen_flash_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ReRedemption screen flash uniform"),
            contents: bytemuck::bytes_of(&ScreenEffectUniform { color: [0.0; 4] }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let screen_fade_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ReRedemption screen fade uniform"),
            contents: bytemuck::bytes_of(&ScreenEffectUniform { color: [0.0; 4] }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let screen_flash_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ReRedemption screen flash bind group"),
            layout: &screen_effect_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: screen_flash_buffer.as_entire_binding(),
            }],
        });
        let screen_fade_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ReRedemption screen fade bind group"),
            layout: &screen_effect_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: screen_fade_buffer.as_entire_binding(),
            }],
        });
        // Taking white away from the screen leaves it black: the fade pass blacks out the
        // screen outside the world's view.
        let outside_view_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ReRedemption outside view uniform"),
            contents: bytemuck::bytes_of(&ScreenEffectUniform { color: [1.0; 4] }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let outside_view_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ReRedemption outside view bind group"),
            layout: &screen_effect_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: outside_view_buffer.as_entire_binding(),
            }],
        });
        let (fallback_texture, fallback_view) = previous.map_or_else(
            || create_fallback_texture(device, queue),
            |previous| {
                (
                    previous._fallback_texture.clone(),
                    previous.fallback_view.clone(),
                )
            },
        );
        let (
            mut draw_bind_groups,
            fallback_bind_groups,
            fallback_base_textures,
            fallback_lightmap_textures,
        ) = create_draw_bind_groups(
            device,
            &material_bind_group_layout,
            &fallback_view,
            &resources,
            &draw_plan,
            previous,
        );
        let shell_material_bind_groups = create_shell_material_bind_groups(
            device,
            &material_bind_group_layout,
            &fallback_view,
            &resources,
            &BTreeMap::new(),
        );
        let shell_alpha_bind_groups = create_shell_alpha_bind_groups(
            device,
            &shell_alpha_bind_group_layout,
            resources
                .model_drawables
                .iter()
                .map(|drawable| drawable.thing_guid),
        );
        let world_shadowblob_bind_groups = create_world_shadowblob_bind_groups(
            device,
            &material_bind_group_layout,
            &fallback_view,
            &resources,
            previous,
        );
        // What each slot holds is not known, so all in use are written below.
        let world_shadowblob_uniform_cache = vec![None; world_shadowblob_bind_groups.len()];
        let silhouette_shadow_receiver_bind_groups = create_silhouette_shadow_receiver_bind_groups(
            device,
            &material_bind_group_layout,
            &fallback_view,
            &resources,
            0,
        );
        let (places, joined) = join_world_draws(&draw_plan.items, &resources.world_indices);
        for (set, place) in draw_bind_groups.iter_mut().zip(places) {
            set.joined = place;
        }
        if !joined.is_empty() {
            let mut indices = resources.world_indices.clone();
            indices.extend(joined);
            let descriptor = wgpu::util::BufferInitDescriptor {
                label: Some("ReRedemption joined world index buffer"),
                contents: bytemuck::cast_slice(&indices),
                usage: wgpu::BufferUsages::INDEX,
            };
            resources.buffers.world_index = Some(device.create_buffer_init(&descriptor));
        }
        let animated_material_bind_group_indices = animated_sets(&draw_bind_groups);

        let unposed_model_drawables = resources
            .model_animation_drawables
            .iter()
            .filter_map(|animation| animation.drawable_index)
            .collect();
        let mut scene = Self {
            pipeline_set,
            resources,
            draw_plan,
            bounds,
            globals_buffer,
            globals_bind_group,
            mirror,
            _globals_bind_group_layout: globals_bind_group_layout,
            material_bind_group_layout,
            _pipeline_layout: pipeline_layout,
            world_pipeline,
            world_fully_lit_pipeline,
            world_additive_pipeline,
            world_fully_lit_additive_pipeline,
            world_subtractive_pipeline,
            world_fully_lit_subtractive_pipeline,
            world_modulate_pipeline,
            world_fully_lit_modulate_pipeline,
            world_mod_plus_dest_pipeline,
            world_fully_lit_mod_plus_dest_pipeline,
            world_saturate_decal_pipeline,
            world_fully_lit_saturate_decal_pipeline,
            world_lightmap_modulate_pipeline,
            world_lightmap_additive_pipeline,
            world_light_layer_pipeline,
            world_reflective_pipeline,
            world_mirror_pipeline,
            world_shadowblob_pipeline,
            silhouette_shadow_receiver_pipeline,
            world_lightblob_pipeline,
            sky_pipeline,
            model_pipeline,
            model_additive_pipeline,
            model_subtractive_pipeline,
            model_modulate_pipeline,
            model_mod_plus_dest_pipeline,
            model_saturate_decal_pipeline,
            model_shell_pipeline,
            model_shell_additive_pipeline,
            model_shell_subtractive_pipeline,
            model_shell_modulate_pipeline,
            model_shell_mod_plus_dest_pipeline,
            model_shell_saturate_decal_pipeline,
            screen_flash_pipeline,
            screen_fade_pipeline,
            screen_flash_buffer,
            screen_fade_buffer,
            screen_flash_bind_group,
            screen_fade_bind_group,
            _outside_view_buffer: outside_view_buffer,
            outside_view_bind_group,
            screen_effects: CameraScreenEffectRuntime::default(),
            _fallback_texture: fallback_texture,
            fallback_view,
            _sampler: sampler,
            draw_bind_groups,
            shell_material_bind_groups,
            shell_alpha_bind_groups,
            model_shells_by_thing_guid: BTreeMap::new(),
            animated_material_bind_group_indices,
            world_shadowblob_bind_groups,
            world_shadowblob_uniform_cache,
            silhouette_shadow_receiver_bind_groups,
            full_shadow_triangles: Default::default(),
            marks: SceneMarks::default(),
            world_lightblobs: Vec::new(),
            world_lightblob_bind_groups: BTreeMap::new(),
            animation_time_ms: 0,
            hidden_layers: 0,
            animation_last_time_ms: None,
            posed_model_drawables: Some(BTreeSet::new()),
            unposed_model_drawables,
            frozen_model_thing_guids: None,
            thing_lights_changed: false,
            last_animation_update_timing: SceneAnimationUpdateTiming::default(),
            disable_dynamic_lights: false,
            light_styles,
            current_frustum: None,
            current_projection: None,
            current_camera_position: None,
            view_rect: None,
            current_active_sectors: BTreeSet::new(),
            hidden_model_thing_indices: BTreeSet::new(),
            hidden_model_drawable_indices: BTreeSet::new(),
            viewer_hidden_model_thing_guids: BTreeSet::new(),
            hidden_model_surface_tags: BTreeMap::new(),
            model_alpha_by_thing_guid: BTreeMap::new(),
            model_viewer_visibility_by_thing_guid: BTreeMap::new(),
            model_rollover_by_thing_guid: BTreeMap::new(),
            fallback_bind_groups,
            fallback_base_textures,
            fallback_lightmap_textures,
        };
        scene.update_world_shadowblob_bind_groups(queue);
        scene
    }

    pub fn stats(&self) -> SceneRenderPipelineStats {
        let visible_draw_items = self.visible_draw_item_count();
        let visible_model_drawables = self
            .visible_model_drawable_indices()
            .map_or(0, |set| set.len());
        SceneRenderPipelineStats {
            draw_items: self.draw_plan.items.len(),
            visible_draw_items,
            culled_draw_items: self
                .draw_plan
                .items
                .len()
                .saturating_sub(visible_draw_items),
            sky_items: self.draw_plan.sky_items,
            world_items: self.draw_plan.world_items,
            model_items: self.draw_plan.model_items,
            world_dynamic_lights: self.resources.blueprint.world_dynamic_lights.len(),
            world_shadowblobs: self.resources.blueprint.world_shadowblobs.len(),
            silhouette_shadows: self.resources.active_silhouette_shadow_indices.len(),
            model_light_style_vertices: self.resources.model_light_style_vertices.len(),
            model_animation_drawables: self.resources.model_animation_drawables.len(),
            visible_model_drawables,
            draw_bind_groups: self
                .draw_bind_groups
                .iter()
                .map(|set| set.bind_groups.len())
                .sum(),
            fallback_bind_groups: self.fallback_bind_groups,
            fallback_base_textures: self.fallback_base_textures,
            fallback_lightmap_textures: self.fallback_lightmap_textures,
        }
    }

    pub fn apply_camera_screen_effect_command(
        &mut self,
        queue: &crate::FrameQueue,
        now_ms: u32,
        command: CameraScreenEffectCommand,
    ) -> bool {
        let accepted = self.screen_effects.apply_command(now_ms, command);
        self.write_screen_effect_uniforms(queue);
        accepted
    }

    pub fn set_screen_effect_time_ms(&mut self, queue: &crate::FrameQueue, now_ms: u32) {
        self.screen_effects.update(now_ms);
        self.write_screen_effect_uniforms(queue);
    }

    pub fn screen_effects(&self) -> &CameraScreenEffectRuntime {
        &self.screen_effects
    }

    pub fn set_screen_effects(
        &mut self,
        queue: &crate::FrameQueue,
        effects: CameraScreenEffectRuntime,
    ) {
        self.screen_effects = effects;
        self.write_screen_effect_uniforms(queue);
    }

    pub fn screen_effect_output(&self) -> crate::CameraScreenEffectOutput {
        self.screen_effects.output()
    }

    fn draw_screen_effects(&self, pass: &mut wgpu::RenderPass<'_>) {
        let output = self.screen_effects.output();
        // The camera screen-effect pass has a Filter branch before Flash/Fade,
        // but no filter material is ever initialized in the game and the only two
        // shipped Codex AddFilter call sites are commented out. Keep Filter
        // queue/evaluation semantics for API parity, but do not invent a render
        // state for this dormant path.
        let draw_flash = output.flash_intensity > 0.0;
        let draw_fade = output.fade_intensity < 255.0;
        if draw_flash {
            pass.set_pipeline(&self.screen_flash_pipeline);
            pass.set_bind_group(0, &self.screen_flash_bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        if draw_fade {
            pass.set_pipeline(&self.screen_fade_pipeline);
            pass.set_bind_group(0, &self.screen_fade_bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        // The screen outside the world's view is black: the half a side pane covers, past the
        // pane's own art on a wide screen too, and the rows under the status bar.
        if let Some(([x, y, columns, rows], width, height)) = self.view_rect {
            let covered = [
                [0, 0, x, height],
                [x + columns, 0, width.saturating_sub(x + columns), height],
                [0, y + rows, width, height.saturating_sub(y + rows)],
            ];
            pass.set_pipeline(&self.screen_fade_pipeline);
            pass.set_bind_group(0, &self.outside_view_bind_group, &[]);
            for [x, y, columns, rows] in covered {
                if columns != 0 && rows != 0 {
                    pass.set_scissor_rect(x, y, columns, rows);
                    pass.draw(0..3, 0..1);
                }
            }
        }
    }

    pub fn set_model_scale_for_thing_guid(
        &mut self,
        queue: &crate::FrameQueue,
        thing_guid: u32,
        scale: [f32; 3],
    ) -> usize {
        self.resources.set_model_scale_for_thing_guid(
            queue,
            thing_guid,
            scale,
            self.animation_time_ms,
            &self.light_styles,
        )
    }

    pub fn set_model_thing_hidden(&mut self, thing_index: usize, hidden: bool) -> bool {
        if hidden {
            self.hidden_model_thing_indices.insert(thing_index)
        } else {
            self.hidden_model_thing_indices.remove(&thing_index)
        }
    }

    pub fn set_model_alpha_for_thing_guid(
        &mut self,
        queue: &crate::FrameQueue,
        thing_guid: u32,
        alpha: f32,
    ) -> usize {
        let alpha = if alpha.is_finite() {
            alpha.clamp(0.0, 1.0)
        } else {
            1.0
        };
        if self
            .model_alpha_by_thing_guid
            .get(&thing_guid)
            .is_some_and(|current| (*current - alpha).abs() <= f32::EPSILON)
        {
            return 0;
        }
        self.model_alpha_by_thing_guid.insert(thing_guid, alpha);
        let mut changed = 0usize;
        for index in 0..self.draw_bind_groups.len() {
            if self.model_thing_guid_for_draw_bind_group(index) != Some(thing_guid) {
                continue;
            }
            if let Some(uniform) = self.material_params_uniform_for_draw_bind_group(index) {
                let set = &self.draw_bind_groups[index];
                set.params.write(queue, &uniform);
                changed = changed.saturating_add(1);
            }
        }
        if self.update_shell_params_for_thing_guid(queue, thing_guid) {
            changed = changed.saturating_add(1);
        }
        changed
    }

    pub fn set_model_viewer_visibility_for_thing_guid(
        &mut self,
        queue: &crate::FrameQueue,
        thing_guid: u32,
        hidden: bool,
        scale: f32,
    ) -> usize {
        let scale = if scale.is_finite() {
            scale.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let hidden_changed = if hidden {
            self.viewer_hidden_model_thing_guids.insert(thing_guid)
        } else {
            self.viewer_hidden_model_thing_guids.remove(&thing_guid)
        };
        let scale_changed = self
            .model_viewer_visibility_by_thing_guid
            .get(&thing_guid)
            .is_none_or(|current| (*current - scale).abs() > f32::EPSILON);
        if scale_changed {
            self.model_viewer_visibility_by_thing_guid
                .insert(thing_guid, scale);
        }
        if !scale_changed {
            return usize::from(hidden_changed);
        }
        let mut changed = usize::from(hidden_changed);
        for index in 0..self.draw_bind_groups.len() {
            if self.model_thing_guid_for_draw_bind_group(index) != Some(thing_guid) {
                continue;
            }
            if let Some(uniform) = self.material_params_uniform_for_draw_bind_group(index) {
                let set = &self.draw_bind_groups[index];
                set.params.write(queue, &uniform);
                changed = changed.saturating_add(1);
            }
        }
        if self.update_shell_params_for_thing_guid(queue, thing_guid) {
            changed = changed.saturating_add(1);
        }
        changed
    }

    /// Highlights a thing under the cursor: `intensity` (0..1) ramps the highlight in and out,
    /// `color_rgb` is added over the thing's texture.
    pub fn set_model_rollover_for_thing_guid(
        &mut self,
        queue: &crate::FrameQueue,
        thing_guid: u32,
        intensity: f32,
        color_rgb: [u8; 3],
    ) -> usize {
        let intensity = if intensity.is_finite() {
            intensity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let previous = self
            .model_rollover_by_thing_guid
            .get(&thing_guid)
            .copied()
            .unwrap_or((0.0, [0; 3]));
        if (previous.0 - intensity).abs() <= f32::EPSILON && previous.1 == color_rgb {
            return 0;
        }
        if intensity <= f32::EPSILON {
            self.model_rollover_by_thing_guid.remove(&thing_guid);
        } else {
            self.model_rollover_by_thing_guid
                .insert(thing_guid, (intensity, color_rgb));
        }
        let mut changed = 0usize;
        for index in 0..self.draw_bind_groups.len() {
            if self.model_thing_guid_for_draw_bind_group(index) != Some(thing_guid) {
                continue;
            }
            if let Some(uniform) = self.material_params_uniform_for_draw_bind_group(index) {
                let set = &self.draw_bind_groups[index];
                set.params.write(queue, &uniform);
                changed = changed.saturating_add(1);
            }
        }
        changed
    }

    /// Hides a named part of a thing's own body, or with `held` of what it holds and wears
    /// over the body.
    pub fn set_model_surface_hidden_for_thing_guid(
        &mut self,
        thing_guid: u32,
        held: bool,
        surface_tag: &str,
        hidden: bool,
    ) -> bool {
        let key = (thing_guid, held);
        if hidden {
            self.hidden_model_surface_tags
                .entry(key)
                .or_default()
                .insert(surface_tag.to_ascii_lowercase())
        } else {
            let Some(tags) = self.hidden_model_surface_tags.get_mut(&key) else {
                return false;
            };
            let changed = tags.remove(&surface_tag.to_ascii_lowercase());
            if tags.is_empty() {
                self.hidden_model_surface_tags.remove(&key);
            }
            changed
        }
    }

    pub fn clear_model_thing_hidden(&mut self) {
        self.hidden_model_thing_indices.clear();
        self.resources.active_silhouette_shadow_indices.clear();
    }

    /// Where a thing's model stands now, after every move and turn it was given.
    pub fn model_thing_origin(&self, thing_index: usize) -> Option<[f32; 3]> {
        self.model_thing_placement(thing_index)
            .map(|(position, _)| position)
    }

    /// Where the model of a thing is drawn, and how it is turned where that is known.
    pub fn model_thing_placement(
        &self,
        thing_index: usize,
    ) -> Option<([f32; 3], Option<[f32; 3]>)> {
        self.resources
            .model_drawables
            .iter()
            .filter(|drawable| {
                drawable.thing_index == thing_index && drawable.parent_pose_drawable_index.is_none()
            })
            .find_map(|drawable| Some((drawable.frame_position?, drawable.frame_aux_vector)))
    }

    pub fn hidden_model_thing_indices(&self) -> Vec<usize> {
        self.hidden_model_thing_indices.iter().copied().collect()
    }

    pub(crate) fn draw_item_is_hidden_model(&self, item: &SceneDrawItem) -> bool {
        let draw = self.resources.blueprint.draws.get(item.draw_index);
        if draw.is_none_or(|draw| draw.kind != crate::DrawResourceKind::Model) {
            return false;
        }
        self.model_drawable_index_for_draw_item(item)
            .is_some_and(|drawable_index| {
                self.hidden_model_drawable_indices.contains(&drawable_index)
            })
            || self
                .model_thing_index_for_draw_item(item)
                .is_some_and(|thing_index| self.model_thing_is_hidden(thing_index))
            || self
                .model_thing_guid_for_draw_item(item)
                .is_some_and(|thing_guid| {
                    self.viewer_hidden_model_thing_guids.contains(&thing_guid)
                })
            || self.model_draw_item_surface_is_hidden(item)
    }

    pub(crate) fn model_draw_item_surface_is_hidden(&self, item: &SceneDrawItem) -> bool {
        let Some(draw) = self.resources.blueprint.draws.get(item.draw_index) else {
            return false;
        };
        if draw.kind != crate::DrawResourceKind::Model {
            return false;
        }
        let Some(drawable_index) = draw.drawable_index else {
            return false;
        };
        let Some(thing_guid) = self.model_thing_guid_for_draw_item(item) else {
            return false;
        };
        self.model_draw_surface_is_hidden(drawable_index, draw.batch_index, thing_guid)
    }

    pub(crate) fn model_draw_surface_is_hidden(
        &self,
        drawable_index: usize,
        batch_index: u32,
        thing_guid: u32,
    ) -> bool {
        let Some(mesh_name) = self
            .resources
            .blueprint
            .model_mesh_names
            .get(&(drawable_index, batch_index))
        else {
            return false;
        };
        let held = self
            .resources
            .model_drawables
            .get(drawable_index)
            .is_some_and(|drawable| drawable.parent_pose_drawable_index.is_some());
        self.hidden_model_surface_tags
            .get(&(thing_guid, held))
            .is_some_and(|tags| tags.contains(mesh_name))
    }

    pub(crate) fn model_thing_guid_for_draw_item(&self, item: &SceneDrawItem) -> Option<u32> {
        let draw = self.resources.blueprint.draws.get(item.draw_index)?;
        if draw.kind != crate::DrawResourceKind::Model {
            return None;
        }
        let drawable_index = draw.drawable_index?;
        self.resources
            .model_drawables
            .get(drawable_index)
            .map(|drawable| drawable.thing_guid)
    }

    pub(crate) fn model_thing_is_hidden(&self, thing_index: usize) -> bool {
        self.hidden_model_thing_indices.contains(&thing_index)
    }

    pub fn update_view_for_surface(&mut self, queue: &crate::FrameQueue, width: u32, height: u32) {
        let camera = self.default_debug_camera();
        let visual = visual_uniform_params(&self.resources.blueprint.visual);
        let (world_lights, world_light_count) = self.world_dynamic_light_uniforms();
        let globals = globals_for_camera(
            &camera,
            width,
            height,
            visual,
            world_lights,
            world_light_count,
            self.animation_time_ms,
        );
        queue.write_buffer(&self.globals_buffer, 0, bytemuck::bytes_of(&globals));
        self.move_sky(queue);
        self.current_frustum = SceneFrustum::from_view_projection(globals.view_proj);
        self.current_projection = Some((
            glam::Mat4::from_cols_array_2d(&globals.view_proj),
            [width, height],
        ));
        self.current_camera_position = Some(camera.eye_position());
        self.view_rect = camera
            .view_rect(width, height)
            .map(|rect| (rect, width, height));
        self.update_mirror(queue, &globals, width, height);
        self.update_model_lod_for_camera(queue, &camera);
        self.pose_models_coming_into_view(queue);
        let active_sectors = portal_visible_sector_set(
            &self.resources.blueprint.sector_topology,
            camera.eye_position(),
            globals.view_proj,
        );
        if !active_sectors.is_empty() && active_sectors != self.current_active_sectors {
            let changed_silhouette_slots = self
                .resources
                .update_rough_shadow_active_sectors(&active_sectors, &self.light_styles);
            self.current_active_sectors = active_sectors;
            if !changed_silhouette_slots.is_empty() {
                self.update_silhouette_shadow_receiver_bind_groups_for_indices(
                    queue,
                    &changed_silhouette_slots,
                );
            }
        }
        self.update_silhouette_shadows_for_camera(
            queue,
            camera.eye_position(),
            camera.target,
            camera.forward_direction(),
        );
    }

    pub fn update_view_matrix(&mut self, queue: &crate::FrameQueue, view_proj: [[f32; 4]; 4]) {
        let visual = visual_uniform_params(&self.resources.blueprint.visual);
        let (world_lights, world_light_count) = self.world_dynamic_light_uniforms();
        let globals = SceneGlobalsUniform {
            view_proj,
            sky_view_proj: view_proj,
            camera_position_gamma: [0.0, 0.0, 0.0, visual.gamma],
            camera_forward: [0.0, 1.0, 0.0, 0.0],
            fog_color_mode: [
                visual.fog_color_rgb[0],
                visual.fog_color_rgb[1],
                visual.fog_color_rgb[2],
                visual.fog_mode as f32,
            ],
            fog_params: [
                visual.fog_start_or_density,
                visual.fog_end,
                if visual.fog_enabled { 1.0 } else { 0.0 },
                visual.fog_far_clip,
            ],
            world_light_count_time: [
                world_light_count as f32,
                self.animation_time_ms as f32 / 1000.0,
                0.0,
                0.0,
            ],
            world_lights,
        };
        queue.write_buffer(&self.globals_buffer, 0, bytemuck::bytes_of(&globals));
        self.move_sky(queue);
        self.current_frustum = SceneFrustum::from_view_projection(view_proj);
        self.current_projection = None;
        self.current_camera_position = None;
        self.view_rect = None;
        self.mirror.view = None;
        self.mirror.surfaces_in_sight.clear();
    }

    pub fn update_camera_view(
        &mut self,
        queue: &crate::FrameQueue,
        camera: &SceneDebugCamera,
        width: u32,
        height: u32,
    ) {
        let visual = visual_uniform_params(&self.resources.blueprint.visual);
        let (world_lights, world_light_count) = self.world_dynamic_light_uniforms();
        let globals = globals_for_camera(
            camera,
            width,
            height,
            visual,
            world_lights,
            world_light_count,
            self.animation_time_ms,
        );
        queue.write_buffer(&self.globals_buffer, 0, bytemuck::bytes_of(&globals));
        self.move_sky(queue);
        self.current_frustum = SceneFrustum::from_view_projection(globals.view_proj);
        self.current_projection = Some((
            glam::Mat4::from_cols_array_2d(&globals.view_proj),
            [width, height],
        ));
        self.current_camera_position = Some(camera.eye_position());
        self.view_rect = camera
            .view_rect(width, height)
            .map(|rect| (rect, width, height));
        self.update_mirror(queue, &globals, width, height);
        self.update_model_lod_for_camera(queue, camera);
        self.pose_models_coming_into_view(queue);
        self.update_silhouette_shadows_for_camera(
            queue,
            camera.eye_position(),
            camera.target,
            camera.forward_direction(),
        );
    }

    pub(crate) fn update_model_lod_for_camera(
        &mut self,
        queue: &crate::FrameQueue,
        camera: &SceneDebugCamera,
    ) {
        let visual = self.resources.blueprint.visual.clone();
        let changed = self.resources.update_model_lod_for_camera(
            queue,
            camera.eye_position(),
            camera.forward_direction(),
            &visual,
        );
        self.draw_model_detail(changed);
    }

    /// Leaves every model `factor` of the vertices it can do without.
    pub fn set_model_detail(&mut self, queue: &crate::FrameQueue, factor: f32) {
        for drawable_index in 0..self.resources.model_drawables.len() {
            let changed = self
                .resources
                .set_drawable_detail(queue, drawable_index, factor);
            self.draw_model_detail(changed);
        }
    }

    fn draw_model_detail(&mut self, changed: Vec<(usize, u32, u32)>) {
        for (drawable_index, batch_index, index_count) in changed {
            for item in &mut self.draw_plan.items {
                let Some(draw) = self.resources.blueprint.draws.get(item.draw_index) else {
                    continue;
                };
                if draw.kind == crate::DrawResourceKind::Model
                    && draw.drawable_index == Some(drawable_index)
                    && draw.batch_index == batch_index
                {
                    item.index_count = index_count;
                }
            }
        }
    }

    pub fn default_debug_camera(&self) -> SceneDebugCamera {
        self.resources
            .blueprint
            .debug_camera_start
            .map(|start| SceneDebugCamera::from_scene_start(start, self.bounds))
            .unwrap_or_else(|| SceneDebugCamera::from_bounds(self.bounds))
    }

    pub fn clear_color(&self) -> wgpu::Color {
        let visual = visual_uniform_params(&self.resources.blueprint.visual);
        let rgb = visual.fog_color_rgb;
        wgpu::Color {
            r: f64::from(rgb[0]),
            g: f64::from(rgb[1]),
            b: f64::from(rgb[2]),
            a: 1.0,
        }
    }

    /// Draws a frame of the scene: what its mirrors show first, then the scene itself, its
    /// `particles` and the effects over the whole screen.
    pub fn encode_frame(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &crate::SceneTarget,
        clear_color: wgpu::Color,
        particles: Option<&crate::ParticleRenderPipeline>,
    ) {
        let color_load = if self.encode_mirror_pass(encoder, target, clear_color, particles) {
            wgpu::LoadOp::Load
        } else {
            wgpu::LoadOp::Clear(clear_color)
        };
        let mut pass = target.begin_last_pass(encoder, "ReRedemption scene pass", color_load);
        // Beside a side pane and above the status bar only part of the screen shows the world.
        if let Some(([x, y, columns, rows], _, _)) = self.view_rect {
            pass.set_scissor_rect(x, y, columns.max(1), rows.max(1));
        }
        pass.set_bind_group(0, &self.globals_bind_group, &[]);

        self.encode_draw_items(&mut pass, self.current_frustum.as_ref(), |item| {
            self.draw_item_is_visible(item)
        });

        self.encode_model_shell_pass(&mut pass);

        self.encode_world_lightblob_pass(&mut pass);
        self.encode_projected_shadow_pass(&mut pass);
        if let Some(particles) = particles {
            particles.draw(&mut pass, false);
        }
        if let Some((_, width, height)) = self.view_rect {
            pass.set_scissor_rect(0, 0, width, height);
        }
        self.draw_screen_effects(&mut pass);
        target.end_last_pass(pass);
    }

    /// Draws each of the first models into a cell of its own: `cells` are their left, top, width
    /// and height in pixels. Nothing of a model shows outside of its cell.
    pub(crate) fn encode_models_in_cells(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &crate::SceneTarget,
        cells: &[[u32; 4]],
    ) {
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        let mut pass = target.begin_last_pass(encoder, "ReRedemption model cells pass", clear);
        pass.set_bind_group(0, &self.globals_bind_group, &[]);
        for (model, &[x, y, columns, rows]) in cells.iter().enumerate() {
            if columns == 0 || rows == 0 {
                continue;
            }
            pass.set_scissor_rect(x, y, columns, rows);
            self.encode_draw_items(&mut pass, self.current_frustum.as_ref(), |item| {
                self.model_drawable_index_for_draw_item(item) == Some(model)
                    && self.draw_item_is_visible(item)
            });
        }
        target.end_last_pass(pass);
    }

    /// Draws the items of the scene that `shown` lets through, seen through `frustum`.
    pub(crate) fn encode_draw_items(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        frustum: Option<&SceneFrustum>,
        shown: impl Fn(&SceneDrawItem) -> bool,
    ) {
        let mut current_pipeline = None;
        let order = self.draw_item_order(frustum);
        // The marks lie on what is solid and under all that is seen through.
        let marks_at = order
            .iter()
            .position(|&index| {
                crate::draw_plan::blend_sort_rank(&self.draw_plan.items[index])
                    > crate::draw_plan::LAST_SOLID_RANK
            })
            .unwrap_or(order.len());
        let is_shown = |item: &SceneDrawItem| {
            item.index_count != 0 && self.pipeline_layer_visible(item.pipeline) && shown(item)
        };
        let joined = |index: usize| self.draw_bind_groups.get(index)?.joined.as_ref();
        let mut joined_draws = JoinedDraws::default();
        for &index in &order {
            if let Some(place) = joined(index)
                && is_shown(&self.draw_plan.items[index])
            {
                joined_draws.show(place);
            }
        }
        for (place, item_index) in order.iter().copied().enumerate() {
            if place == marks_at {
                self.encode_marks(pass);
                current_pipeline = None;
            }
            let item = &self.draw_plan.items[item_index];
            let indices = match joined(item_index) {
                Some(place) => joined_draws.take(place),
                None => is_shown(item)
                    .then(|| item.first_index..item.first_index.saturating_add(item.index_count)),
            };
            let Some(indices) = indices else {
                continue;
            };
            if current_pipeline != Some(item.pipeline) {
                match item.pipeline {
                    RenderPipelineKind::World
                    | RenderPipelineKind::WorldFullyLit
                    | RenderPipelineKind::WorldAdditive
                    | RenderPipelineKind::WorldFullyLitAdditive
                    | RenderPipelineKind::WorldSubtractive
                    | RenderPipelineKind::WorldFullyLitSubtractive
                    | RenderPipelineKind::WorldModulate
                    | RenderPipelineKind::WorldFullyLitModulate
                    | RenderPipelineKind::WorldModPlusDest
                    | RenderPipelineKind::WorldFullyLitModPlusDest
                    | RenderPipelineKind::WorldSaturateDecal
                    | RenderPipelineKind::WorldFullyLitSaturateDecal
                    | RenderPipelineKind::WorldLightmapModulate
                    | RenderPipelineKind::WorldLightmapAdditive
                    | RenderPipelineKind::WorldLightLayer
                    | RenderPipelineKind::WorldReflective
                    | RenderPipelineKind::WorldMirror => {
                        let (Some(vertex), Some(index)) = (
                            self.resources.buffers.world_vertex.as_ref(),
                            self.resources.buffers.world_index.as_ref(),
                        ) else {
                            continue;
                        };
                        pass.set_pipeline(match item.pipeline {
                            RenderPipelineKind::Sky => unreachable!("sky pipeline branch"),
                            RenderPipelineKind::World => &self.world_pipeline,
                            RenderPipelineKind::WorldFullyLit => &self.world_fully_lit_pipeline,
                            RenderPipelineKind::WorldAdditive => &self.world_additive_pipeline,
                            RenderPipelineKind::WorldFullyLitAdditive => {
                                &self.world_fully_lit_additive_pipeline
                            }
                            RenderPipelineKind::WorldSubtractive => {
                                &self.world_subtractive_pipeline
                            }
                            RenderPipelineKind::WorldFullyLitSubtractive => {
                                &self.world_fully_lit_subtractive_pipeline
                            }
                            RenderPipelineKind::WorldModulate => &self.world_modulate_pipeline,
                            RenderPipelineKind::WorldFullyLitModulate => {
                                &self.world_fully_lit_modulate_pipeline
                            }
                            RenderPipelineKind::WorldModPlusDest => {
                                &self.world_mod_plus_dest_pipeline
                            }
                            RenderPipelineKind::WorldFullyLitModPlusDest => {
                                &self.world_fully_lit_mod_plus_dest_pipeline
                            }
                            RenderPipelineKind::WorldSaturateDecal => {
                                &self.world_saturate_decal_pipeline
                            }
                            RenderPipelineKind::WorldFullyLitSaturateDecal => {
                                &self.world_fully_lit_saturate_decal_pipeline
                            }
                            RenderPipelineKind::WorldLightmapModulate => {
                                &self.world_lightmap_modulate_pipeline
                            }
                            RenderPipelineKind::WorldLightmapAdditive => {
                                &self.world_lightmap_additive_pipeline
                            }
                            RenderPipelineKind::WorldLightLayer => &self.world_light_layer_pipeline,
                            RenderPipelineKind::WorldReflective => &self.world_reflective_pipeline,
                            RenderPipelineKind::WorldMirror => &self.world_mirror_pipeline,
                            RenderPipelineKind::Model
                            | RenderPipelineKind::ModelAdditive
                            | RenderPipelineKind::ModelSubtractive
                            | RenderPipelineKind::ModelModulate
                            | RenderPipelineKind::ModelModPlusDest
                            | RenderPipelineKind::ModelSaturateDecal => {
                                unreachable!("world pipeline branch")
                            }
                        });
                        pass.set_vertex_buffer(0, vertex.slice(..));
                        pass.set_index_buffer(index.slice(..), wgpu::IndexFormat::Uint32);
                    }
                    RenderPipelineKind::Sky
                    | RenderPipelineKind::Model
                    | RenderPipelineKind::ModelAdditive
                    | RenderPipelineKind::ModelSubtractive
                    | RenderPipelineKind::ModelModulate
                    | RenderPipelineKind::ModelModPlusDest
                    | RenderPipelineKind::ModelSaturateDecal => {
                        let (Some(vertex), Some(index)) = (
                            self.resources.buffers.model_vertex.as_ref(),
                            self.resources.buffers.model_index.as_ref(),
                        ) else {
                            continue;
                        };
                        pass.set_pipeline(match item.pipeline {
                            RenderPipelineKind::Sky => &self.sky_pipeline,
                            RenderPipelineKind::Model => &self.model_pipeline,
                            RenderPipelineKind::ModelAdditive => &self.model_additive_pipeline,
                            RenderPipelineKind::ModelSubtractive => {
                                &self.model_subtractive_pipeline
                            }
                            RenderPipelineKind::ModelModulate => &self.model_modulate_pipeline,
                            RenderPipelineKind::ModelModPlusDest => {
                                &self.model_mod_plus_dest_pipeline
                            }
                            RenderPipelineKind::ModelSaturateDecal => {
                                &self.model_saturate_decal_pipeline
                            }
                            RenderPipelineKind::World
                            | RenderPipelineKind::WorldFullyLit
                            | RenderPipelineKind::WorldAdditive
                            | RenderPipelineKind::WorldFullyLitAdditive
                            | RenderPipelineKind::WorldSubtractive
                            | RenderPipelineKind::WorldFullyLitSubtractive
                            | RenderPipelineKind::WorldModulate
                            | RenderPipelineKind::WorldFullyLitModulate
                            | RenderPipelineKind::WorldModPlusDest
                            | RenderPipelineKind::WorldFullyLitModPlusDest
                            | RenderPipelineKind::WorldSaturateDecal
                            | RenderPipelineKind::WorldFullyLitSaturateDecal
                            | RenderPipelineKind::WorldLightmapModulate
                            | RenderPipelineKind::WorldLightmapAdditive
                            | RenderPipelineKind::WorldLightLayer
                            | RenderPipelineKind::WorldReflective
                            | RenderPipelineKind::WorldMirror => {
                                unreachable!("model pipeline branch")
                            }
                        });
                        pass.set_vertex_buffer(0, vertex.slice(..));
                        pass.set_index_buffer(index.slice(..), wgpu::IndexFormat::Uint32);
                    }
                }
                current_pipeline = Some(item.pipeline);
            }
            if let Some(bind_group) = self
                .draw_bind_groups
                .get(item_index)
                .and_then(|set| set.selected_bind_group(self.animation_time_ms, &self.light_styles))
            {
                pass.set_bind_group(1, bind_group, &[]);
            }
            pass.draw_indexed(indices, item.base_vertex, 0..1);
        }
        if marks_at == order.len() {
            self.encode_marks(pass);
        }
    }
}
