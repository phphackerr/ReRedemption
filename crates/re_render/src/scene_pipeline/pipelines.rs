//! Render pipeline and state creation.

use super::*;

pub const SCENE_DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

static SMOOTH_EDGES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Whether the edges of what is in the scene are smoothed. Everything that draws a scene has to
/// be made for the same choice, so it is set before any of it is.
pub fn set_smooth_edges(smooth: bool) {
    SMOOTH_EDGES.store(smooth, std::sync::atomic::Ordering::Relaxed);
}

/// Samples taken per pixel of the 3D scene: its edges are smoothed by multisampling, and the
/// samples are averaged into the scene colour before it is presented.
pub fn scene_sample_count() -> u32 {
    if SMOOTH_EDGES.load(std::sync::atomic::Ordering::Relaxed) {
        4
    } else {
        1
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SceneRenderPipelineStats {
    pub draw_items: usize,
    pub visible_draw_items: usize,
    pub culled_draw_items: usize,
    pub sky_items: usize,
    pub world_items: usize,
    pub model_items: usize,
    pub world_dynamic_lights: usize,
    pub world_shadowblobs: usize,
    pub silhouette_shadows: usize,
    pub model_light_style_vertices: usize,
    pub model_animation_drawables: usize,
    pub visible_model_drawables: usize,
    pub draw_bind_groups: usize,
    pub fallback_bind_groups: usize,
    pub fallback_base_textures: usize,
    pub fallback_lightmap_textures: usize,
}

#[derive(Debug)]
pub struct SceneRenderPipeline {
    pub(crate) pipeline_set: super::frame::ScenePipelineSet,
    pub(crate) resources: GpuSceneStaticResources,
    pub(crate) draw_plan: SceneDrawPassPlan,
    pub(crate) bounds: Option<SceneBounds>,
    pub(crate) globals_buffer: wgpu::Buffer,
    pub(crate) globals_bind_group: wgpu::BindGroup,
    pub(crate) mirror: super::mirror::SceneMirror,
    pub(crate) _globals_bind_group_layout: wgpu::BindGroupLayout,
    pub(crate) material_bind_group_layout: wgpu::BindGroupLayout,
    pub(crate) _pipeline_layout: wgpu::PipelineLayout,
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
    pub(crate) sky_pipeline: wgpu::RenderPipeline,
    pub(crate) model_pipeline: wgpu::RenderPipeline,
    pub(crate) model_additive_pipeline: wgpu::RenderPipeline,
    pub(crate) model_subtractive_pipeline: wgpu::RenderPipeline,
    pub(crate) model_modulate_pipeline: wgpu::RenderPipeline,
    pub(crate) model_mod_plus_dest_pipeline: wgpu::RenderPipeline,
    pub(crate) model_saturate_decal_pipeline: wgpu::RenderPipeline,
    pub(crate) model_shell_pipeline: wgpu::RenderPipeline,
    pub(crate) model_shell_additive_pipeline: wgpu::RenderPipeline,
    pub(crate) model_shell_subtractive_pipeline: wgpu::RenderPipeline,
    pub(crate) model_shell_modulate_pipeline: wgpu::RenderPipeline,
    pub(crate) model_shell_mod_plus_dest_pipeline: wgpu::RenderPipeline,
    pub(crate) model_shell_saturate_decal_pipeline: wgpu::RenderPipeline,
    pub(crate) screen_flash_pipeline: wgpu::RenderPipeline,
    pub(crate) screen_fade_pipeline: wgpu::RenderPipeline,
    pub(crate) screen_flash_buffer: wgpu::Buffer,
    pub(crate) screen_fade_buffer: wgpu::Buffer,
    pub(crate) screen_flash_bind_group: wgpu::BindGroup,
    pub(crate) screen_fade_bind_group: wgpu::BindGroup,
    pub(crate) _outside_view_buffer: wgpu::Buffer,
    pub(crate) outside_view_bind_group: wgpu::BindGroup,
    pub(crate) screen_effects: CameraScreenEffectRuntime,
    pub(crate) _fallback_texture: wgpu::Texture,
    pub(crate) fallback_view: wgpu::TextureView,
    pub(crate) _sampler: wgpu::Sampler,
    pub(crate) draw_bind_groups: Vec<DrawBindGroupSet>,
    pub(crate) shell_material_bind_groups: BTreeMap<String, ShellMaterialBindGroupSet>,
    pub(crate) shell_alpha_bind_groups: BTreeMap<u32, ShellAlphaBindGroupSet>,
    pub(crate) model_shells_by_thing_guid: BTreeMap<u32, ModelShellRenderState>,
    pub(crate) animated_material_bind_group_indices: Vec<usize>,
    pub(crate) world_shadowblob_bind_groups: Vec<WorldLightblobBindGroupSet>,
    pub(crate) world_shadowblob_uniform_cache: Vec<Option<MaterialParamsUniform>>,
    pub(crate) silhouette_shadow_receiver_bind_groups: Vec<WorldLightblobBindGroupSet>,
    pub(crate) full_shadow_triangles: FullShadowTriangles,
    /// The surfaces lit by the light of things: the receiver and the light's place in the list.
    pub(crate) world_lightblobs: Vec<(usize, u32)>,
    /// The marks left on surfaces.
    pub(crate) marks: SceneMarks,
    /// What draws a light blob on each surface lit so far.
    pub(crate) world_lightblob_bind_groups: BTreeMap<usize, WorldLightblobBindGroupSet>,
    pub(crate) animation_time_ms: u64,
    /// Scene layers hidden from the image, one bit per [`SceneLayer`].
    pub(crate) hidden_layers: u32,
    pub(crate) animation_last_time_ms: Option<u64>,
    /// The models posed for the current animation time, or `None` when all of them are.
    pub(crate) posed_model_drawables: Option<BTreeSet<usize>>,
    /// The models that have not been posed since the scene was made or changed.
    pub(crate) unposed_model_drawables: BTreeSet<usize>,
    /// The things whose models held still at the current animation time.
    pub(crate) frozen_model_thing_guids: Option<BTreeSet<u32>>,
    /// The lights of things changed since shadows last picked their lights.
    pub(crate) thing_lights_changed: bool,
    pub(crate) last_animation_update_timing: SceneAnimationUpdateTiming,
    pub(crate) disable_dynamic_lights: bool,
    pub(crate) light_styles: re_scene::LightStyleRuntime,
    pub(crate) current_frustum: Option<SceneFrustum>,
    /// The sectors the camera sees into, or none when that is not known.
    pub(crate) sectors_in_sight: BTreeSet<u32>,
    /// How the world comes to the screen, and the size of the screen.
    pub(crate) current_projection: Option<(glam::Mat4, [u32; 2])>,
    pub(crate) current_camera_position: Option<[f32; 3]>,
    /// The pixel rectangle the world is drawn in, with the screen size, when that is not the
    /// whole screen.
    pub(crate) view_rect: Option<([u32; 4], u32, u32)>,
    pub(crate) current_active_sectors: BTreeSet<u32>,
    pub(crate) hidden_model_thing_indices: BTreeSet<usize>,
    pub(crate) hidden_model_drawable_indices: BTreeSet<usize>,
    pub(crate) viewer_hidden_model_thing_guids: BTreeSet<u32>,
    pub(crate) hidden_model_surface_tags: BTreeMap<(u32, bool), BTreeSet<String>>,
    pub(crate) model_alpha_by_thing_guid: BTreeMap<u32, f32>,
    pub(crate) model_viewer_visibility_by_thing_guid: BTreeMap<u32, f32>,
    /// Highlight intensity and colour of things under or leaving the cursor.
    pub(crate) model_rollover_by_thing_guid: BTreeMap<u32, (f32, [u8; 3])>,
    pub(crate) fallback_bind_groups: usize,
    pub(crate) fallback_base_textures: usize,
    pub(crate) fallback_lightmap_textures: usize,
}

pub(crate) fn create_scene_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    label: &'static str,
    vertex_entry: &'static str,
    fragment_entry: &'static str,
    vertex_layout: wgpu::VertexBufferLayout<'_>,
    blend: Option<wgpu::BlendState>,
    depth_write_enabled: bool,
) -> wgpu::RenderPipeline {
    create_scene_pipeline_with_depth_compare(
        device,
        layout,
        shader,
        surface_format,
        label,
        vertex_entry,
        fragment_entry,
        vertex_layout,
        blend,
        depth_write_enabled,
        wgpu::CompareFunction::LessEqual,
    )
}

pub(crate) fn create_screen_effect_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    label: &'static str,
    blend: wgpu::BlendState,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_fullscreen"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: SCENE_DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: crate::scene_sample_count(),
            ..wgpu::MultisampleState::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_fullscreen"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: Some(blend),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub(crate) fn create_scene_pipeline_with_depth_compare(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    label: &'static str,
    vertex_entry: &'static str,
    fragment_entry: &'static str,
    vertex_layout: wgpu::VertexBufferLayout<'_>,
    blend: Option<wgpu::BlendState>,
    depth_write_enabled: bool,
    depth_compare: wgpu::CompareFunction,
) -> wgpu::RenderPipeline {
    create_scene_pipeline_with_depth_compare_and_bias(
        device,
        layout,
        shader,
        surface_format,
        label,
        vertex_entry,
        fragment_entry,
        vertex_layout,
        blend,
        depth_write_enabled,
        depth_compare,
        wgpu::DepthBiasState::default(),
    )
}

pub(crate) fn create_scene_pipeline_with_depth_compare_and_bias(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    label: &'static str,
    vertex_entry: &'static str,
    fragment_entry: &'static str,
    vertex_layout: wgpu::VertexBufferLayout<'_>,
    blend: Option<wgpu::BlendState>,
    depth_write_enabled: bool,
    depth_compare: wgpu::CompareFunction,
    depth_bias: wgpu::DepthBiasState,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex_entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(vertex_layout)],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: SCENE_DEPTH_FORMAT,
            depth_write_enabled: Some(depth_write_enabled),
            depth_compare: Some(depth_compare),
            stencil: wgpu::StencilState::default(),
            bias: depth_bias,
        }),
        multisample: wgpu::MultisampleState {
            count: crate::scene_sample_count(),
            ..wgpu::MultisampleState::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment_entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub(crate) fn additive_blend_state() -> wgpu::BlendState {
    wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::SrcAlpha,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    }
}

pub(crate) fn one_one_additive_blend_state() -> wgpu::BlendState {
    wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    }
}

/// Darkens what is behind in proportion to the colour drawn over it: white leaves black, half
/// grey leaves half of what was there. Transparency plays no part.
pub(crate) fn subtractive_blend_state() -> wgpu::BlendState {
    wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::OneMinusSrc,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    }
}

pub(crate) fn mod_plus_dest_blend_state() -> wgpu::BlendState {
    wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Dst,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    }
}

/// Tints what is behind: it keeps as much of its own colour as the picture is solid, and as much
/// more of each colour as the picture has of it.
pub(crate) fn saturate_decal_blend_state() -> wgpu::BlendState {
    wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Dst,
            dst_factor: wgpu::BlendFactor::SrcAlpha,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    }
}

pub(crate) fn modulate_blend_state() -> wgpu::BlendState {
    wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Dst,
            dst_factor: wgpu::BlendFactor::Zero,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    }
}

pub(crate) fn world_vertex_buffer_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRIBUTES: [wgpu::VertexAttribute; 6] = [
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: std::mem::offset_of!(crate::WorldUploadVertex, position) as u64,
            shader_location: 0,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset: std::mem::offset_of!(crate::WorldUploadVertex, base_uv) as u64,
            shader_location: 1,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset: std::mem::offset_of!(crate::WorldUploadVertex, lightmap_uv) as u64,
            shader_location: 2,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Uint32x4,
            offset: std::mem::offset_of!(crate::WorldUploadVertex, source_vertex_index) as u64,
            shader_location: 3,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: std::mem::offset_of!(crate::WorldUploadVertex, facing_plane) as u64,
            shader_location: 4,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: std::mem::offset_of!(crate::WorldUploadVertex, color_rgba) as u64,
            shader_location: 5,
        },
    ];
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<crate::WorldUploadVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTRIBUTES,
    }
}

pub(crate) fn model_vertex_buffer_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRIBUTES: [wgpu::VertexAttribute; 7] = [
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: std::mem::offset_of!(crate::ModelUploadVertex, position) as u64,
            shader_location: 0,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32,
            offset: std::mem::offset_of!(crate::ModelUploadVertex, weight) as u64,
            shader_location: 1,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: std::mem::offset_of!(crate::ModelUploadVertex, normal) as u64,
            shader_location: 2,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Uint32,
            offset: std::mem::offset_of!(crate::ModelUploadVertex, bone_index) as u64,
            shader_location: 3,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset: std::mem::offset_of!(crate::ModelUploadVertex, uv) as u64,
            shader_location: 4,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Uint32x2,
            offset: std::mem::offset_of!(crate::ModelUploadVertex, source_vertex_index) as u64,
            shader_location: 5,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: std::mem::offset_of!(crate::ModelUploadVertex, color_rgba) as u64,
            shader_location: 6,
        },
    ];
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<crate::ModelUploadVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTRIBUTES,
    }
}
