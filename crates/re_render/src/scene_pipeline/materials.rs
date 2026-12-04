//! Material parameters, bind groups and textures.

use super::*;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct ScreenEffectUniform {
    pub(crate) color: [f32; 4],
}

pub(crate) const RL_DIRECT_MATERIAL_SLIDE_SCALE: f32 = 0.50;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct SceneGlobalsUniform {
    pub(crate) view_proj: [[f32; 4]; 4],
    pub(crate) sky_view_proj: [[f32; 4]; 4],
    pub(crate) camera_position_gamma: [f32; 4],
    pub(crate) camera_forward: [f32; 4],
    pub(crate) fog_color_mode: [f32; 4],
    pub(crate) fog_params: [f32; 4],
    pub(crate) sky_bones: [[[f32; 4]; 4]; MAX_SKY_BONES],
    pub(crate) world_light_count_time: [f32; 4],
    pub(crate) world_lights: [SceneWorldDynamicLightUniform; MAX_WORLD_DYNALIGHTS],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct MaterialParamsUniform {
    pub(crate) base_uv_offset: [f32; 2],
    pub(crate) model_light_scale: f32,
    pub(crate) lightblob_light_index: f32,
    pub(crate) lightblob_center_radius: [f32; 4],
    pub(crate) lightblob_u_axis: [f32; 4],
    pub(crate) lightblob_v_axis: [f32; 4],
    pub(crate) lightblob_color_scale: [f32; 4],
    pub(crate) model_rollover: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct ShellParamsUniform {
    pub(crate) alpha: f32,
    pub(crate) fully_lit: f32,
    pub(crate) _pad: [f32; 2],
}

pub(crate) fn default_material_params_uniform() -> MaterialParamsUniform {
    MaterialParamsUniform {
        base_uv_offset: [0.0, 0.0],
        model_light_scale: 1.0,
        lightblob_light_index: 0.0,
        lightblob_center_radius: [0.0, 0.0, 0.0, 0.0],
        lightblob_u_axis: [1.0, 0.0, 0.0, 0.0],
        lightblob_v_axis: [0.0, 1.0, 0.0, 0.0],
        lightblob_color_scale: [1.0, 1.0, 1.0, 1.0],
        model_rollover: [0.0; 4],
    }
}

#[derive(Debug)]
pub(crate) struct DrawBindGroupSet {
    pub(crate) bind_groups: Vec<wgpu::BindGroup>,
    pub(crate) params_buffer: wgpu::Buffer,
    pub(crate) slide_uv_per_second: [f32; 2],
    pub(crate) model_light_scale: f32,
    pub(crate) page_flip_ms: u32,
    pub(crate) glow_ramp_style: u32,
    pub(crate) flicker_style: u32,
    /// The light style whose strength scales a lightmap layer; style 0 always shines fully.
    pub(crate) light_layer_style: Option<u32>,
    /// Whether this draws its material's first pass.
    pub(crate) first_pass: bool,
}

#[derive(Debug)]
pub(crate) struct ShellAlphaBindGroupSet {
    pub(crate) bind_group: wgpu::BindGroup,
    pub(crate) buffer: wgpu::Buffer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShellPipelineKind {
    Alpha,
    Additive,
    Subtractive,
    Modulate,
    ModPlusDest,
    SaturateDecal,
}

#[derive(Debug)]
pub(crate) struct ShellMaterialBindGroupSet {
    pub(crate) draw: DrawBindGroupSet,
    pub(crate) pipeline: ShellPipelineKind,
    pub(crate) fully_lit: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct ModelShellRenderState {
    pub(crate) material_key: String,
    pub(crate) intensity: f32,
    pub(crate) flags: u32,
}

pub(crate) fn create_fallback_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ReRedemption fallback texture"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &[0xff, 0xff, 0xff, 0xff],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

pub(crate) fn create_draw_bind_groups(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    fallback_view: &wgpu::TextureView,
    resources: &GpuSceneStaticResources,
    draw_plan: &SceneDrawPassPlan,
) -> (Vec<DrawBindGroupSet>, usize, usize, usize) {
    let mut fallback_bind_groups = 0usize;
    let mut fallback_base_textures = 0usize;
    let mut fallback_lightmap_textures = 0usize;
    let groups = draw_plan
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let lightmap_view = item.lightmap_texture_index.and_then(|texture_index| {
                texture_view_for_resource_index(resources, texture_index)
            });
            if lightmap_view.is_none() {
                fallback_lightmap_textures += 1;
            }
            let material_params = MaterialParamsUniform {
                base_uv_offset: [0.0, 0.0],
                model_light_scale: model_light_scale_for_draw_item(item),
                ..default_material_params_uniform()
            };
            let params_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("ReRedemption draw material params {index}")),
                contents: bytemuck::bytes_of(&material_params),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
            let frame_texture_indices = if pipeline_samples_lightmap(item.pipeline) {
                item.lightmap_texture_index.into_iter().collect::<Vec<_>>()
            } else if item.page_flip_texture_indices.is_empty() {
                item.bitmap_texture_index.into_iter().collect::<Vec<_>>()
            } else {
                item.page_flip_texture_indices.clone()
            };
            let frame_texture_indices = if frame_texture_indices.is_empty() {
                vec![usize::MAX]
            } else {
                frame_texture_indices
            };
            let bind_groups = frame_texture_indices
                .iter()
                .enumerate()
                .map(|(frame_index, texture_index)| {
                    let base_view = (*texture_index != usize::MAX)
                        .then(|| texture_view_for_resource_index(resources, *texture_index))
                        .flatten();
                    if base_view.is_none() {
                        fallback_base_textures += 1;
                    }
                    if base_view.is_none() || lightmap_view.is_none() {
                        fallback_bind_groups += 1;
                    }
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!(
                            "ReRedemption draw material {index} frame {frame_index}"
                        )),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(
                                    base_view.unwrap_or(fallback_view),
                                ),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(
                                    lightmap_view.unwrap_or(fallback_view),
                                ),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: params_buffer.as_entire_binding(),
                            },
                        ],
                    })
                })
                .collect();
            DrawBindGroupSet {
                bind_groups,
                params_buffer,
                slide_uv_per_second: slide_uv_per_second(item),
                model_light_scale: material_params.model_light_scale,
                page_flip_ms: item.page_flip_ms,
                glow_ramp_style: item.glow_ramp_style,
                flicker_style: item.flicker_style,
                light_layer_style: item
                    .lightmap_binding_slot
                    .filter(|_| {
                        matches!(
                            item.pipeline,
                            RenderPipelineKind::World | RenderPipelineKind::WorldLightLayer
                        )
                    })
                    .and(item.lightmap_value)
                    .map(u32::from)
                    .filter(|&style| style != 0),
                first_pass: item.material_pass_index == 0,
            }
        })
        .collect::<Vec<_>>();
    (
        groups,
        fallback_bind_groups,
        fallback_base_textures,
        fallback_lightmap_textures,
    )
}

pub(crate) fn create_shell_material_bind_groups(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    fallback_view: &wgpu::TextureView,
    resources: &GpuSceneStaticResources,
) -> BTreeMap<String, ShellMaterialBindGroupSet> {
    let mut groups = BTreeMap::new();
    for material in resources
        .blueprint
        .material_binds
        .iter()
        .filter(|material| {
            matches!(
                material.scope,
                crate::MaterialBindScope::Shell | crate::MaterialBindScope::Model { .. }
            )
        })
    {
        let material_key = material.name.to_ascii_lowercase();
        if groups.contains_key(&material_key) {
            continue;
        }
        let material_params = MaterialParamsUniform {
            model_light_scale: 1.0,
            ..default_material_params_uniform()
        };
        let params_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!(
                "ReRedemption shell material params {}",
                material.name
            )),
            contents: bytemuck::bytes_of(&material_params),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let texture_indices = if (material.page_flip_ms != 0 || material.flicker_style != 0)
            && material.num_frames >= 2
        {
            material
                .texture_indices
                .iter()
                .copied()
                .take(material.num_frames as usize)
                .collect::<Vec<_>>()
        } else {
            material
                .texture_indices
                .first()
                .copied()
                .into_iter()
                .collect()
        };
        let texture_indices = if texture_indices.is_empty() {
            vec![usize::MAX]
        } else {
            texture_indices
        };
        let bind_groups = texture_indices
            .iter()
            .enumerate()
            .map(|(frame, texture_index)| {
                let view = (*texture_index != usize::MAX)
                    .then(|| texture_view_for_resource_index(resources, *texture_index))
                    .flatten()
                    .unwrap_or(fallback_view);
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!(
                        "ReRedemption shell material {} frame {}",
                        material.name, frame
                    )),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(fallback_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: params_buffer.as_entire_binding(),
                        },
                    ],
                })
            })
            .collect();
        let draw = DrawBindGroupSet {
            bind_groups,
            params_buffer,
            slide_uv_per_second: material
                .passes
                .first()
                .map(|pass| {
                    [
                        f32::from_bits(pass.slide_uv_bits[0]) * RL_DIRECT_MATERIAL_SLIDE_SCALE,
                        f32::from_bits(pass.slide_uv_bits[1]) * RL_DIRECT_MATERIAL_SLIDE_SCALE,
                    ]
                })
                .unwrap_or([0.0; 2]),
            model_light_scale: 1.0,
            page_flip_ms: material.page_flip_ms,
            glow_ramp_style: material.glow_ramp_style,
            flicker_style: material.flicker_style,
            light_layer_style: None,
            first_pass: false,
        };
        let (pipeline, fully_lit) = shell_material_render_mode(material);
        groups.insert(
            material_key,
            ShellMaterialBindGroupSet {
                draw,
                pipeline,
                fully_lit,
            },
        );
    }
    groups
}

pub(crate) fn shell_material_render_mode(
    material: &crate::MaterialBindContract,
) -> (ShellPipelineKind, bool) {
    let blend_mode = material
        .passes
        .first()
        .and_then(|pass| pass.blend_mode.as_deref())
        .unwrap_or("")
        .to_ascii_lowercase();
    let fully_lit = material.fully_lit
        || blend_mode.contains("full_")
        || blend_mode.contains("fully_lit")
        || blend_mode.contains("fulllit");
    let pipeline = if material.add_blend || blend_mode.contains("add") {
        ShellPipelineKind::Additive
    } else if material.sub_blend || blend_mode.contains("sub") {
        ShellPipelineKind::Subtractive
    } else if blend_mode.contains("modplusdest") {
        ShellPipelineKind::ModPlusDest
    } else if blend_mode.contains("saturate_decal") {
        ShellPipelineKind::SaturateDecal
    } else if blend_mode.contains("modulate") {
        ShellPipelineKind::Modulate
    } else {
        ShellPipelineKind::Alpha
    };
    (pipeline, fully_lit)
}

pub(crate) fn create_shell_alpha_bind_groups(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    resources: &GpuSceneStaticResources,
) -> BTreeMap<u32, ShellAlphaBindGroupSet> {
    let mut groups = BTreeMap::new();
    for thing_guid in resources
        .model_drawables
        .iter()
        .map(|drawable| drawable.thing_guid)
        .filter(|guid| *guid != 0)
        .collect::<BTreeSet<_>>()
    {
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("ReRedemption shell alpha {}", thing_guid)),
            contents: bytemuck::bytes_of(&ShellParamsUniform::default()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(&format!(
                "ReRedemption shell alpha bind group {}",
                thing_guid
            )),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        groups.insert(thing_guid, ShellAlphaBindGroupSet { bind_group, buffer });
    }
    groups
}

pub(crate) fn slide_uv_per_second(item: &SceneDrawItem) -> [f32; 2] {
    let du = f32::from_bits(item.slide_uv_bits[0]) * RL_DIRECT_MATERIAL_SLIDE_SCALE;
    let dv = f32::from_bits(item.slide_uv_bits[1]) * RL_DIRECT_MATERIAL_SLIDE_SCALE;
    if pipeline_uses_world_uv_basis(item.pipeline) {
        [dv, -du]
    } else {
        [du, dv]
    }
}

pub(crate) fn texture_view_for_resource_index(
    resources: &GpuSceneStaticResources,
    texture_index: usize,
) -> Option<&wgpu::TextureView> {
    let texture = resources.blueprint.textures.get(texture_index)?;
    let ordinal = texture_resource_ordinal(&resources.blueprint.textures, texture_index)?;
    match texture.kind {
        TextureResourceKind::Bitmap => resources.bitmaps.get(ordinal).map(|texture| &texture.view),
        TextureResourceKind::Lightmap => resources
            .lightmaps
            .get(ordinal)
            .map(|texture| &texture.view),
        TextureResourceKind::LightAdd => None,
    }
}

pub(crate) fn bitmap_texture_view_by_name<'a>(
    resources: &'a GpuSceneStaticResources,
    name: &str,
) -> Option<&'a wgpu::TextureView> {
    let requested_key = bitmap_texture_lookup_key(name);
    let requested_file_key = bitmap_texture_file_lookup_key(name);
    let texture_index = resources.blueprint.textures.iter().position(|texture| {
        if texture.kind != TextureResourceKind::Bitmap {
            return false;
        }
        let texture_key = bitmap_texture_lookup_key(&texture.name);
        texture_key == requested_key
            || bitmap_texture_file_lookup_key(&texture.name) == requested_file_key
    })?;
    texture_view_for_resource_index(resources, texture_index)
}

pub(crate) fn bitmap_texture_lookup_key(name: &str) -> String {
    trim_tga_extension(&name.replace('/', "\\")).to_ascii_lowercase()
}

pub(crate) fn bitmap_texture_file_lookup_key(name: &str) -> String {
    let file_name = name.rsplit(['\\', '/']).next().unwrap_or(name);
    trim_tga_extension(file_name).to_ascii_lowercase()
}

pub(crate) fn texture_resource_ordinal(
    textures: &[TextureResourceDesc],
    texture_index: usize,
) -> Option<usize> {
    let kind = textures.get(texture_index)?.kind;
    Some(
        textures
            .iter()
            .take(texture_index)
            .filter(|texture| texture.kind == kind)
            .count(),
    )
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SceneVisualUniformParams {
    pub(crate) gamma: f32,
    pub(crate) trilinear_filtering: bool,
    pub(crate) fog_enabled: bool,
    pub(crate) fog_mode: u32,
    pub(crate) fog_color_rgb: [f32; 3],
    pub(crate) fog_start_or_density: f32,
    pub(crate) fog_end: f32,
    pub(crate) fog_far_clip: f32,
}

pub(crate) fn visual_uniform_params(visual: &crate::SceneVisualUpload) -> SceneVisualUniformParams {
    let gamma = if visual.gamma.is_finite() {
        visual.gamma.clamp(0.5, 2.0)
    } else {
        1.4
    };
    SceneVisualUniformParams {
        gamma,
        trilinear_filtering: visual.trilinear_filtering,
        fog_enabled: visual.fog_enabled && matches!(visual.fog_mode, 1..=3),
        fog_mode: visual.fog_mode,
        fog_color_rgb: visual.fog_color_rgb.map(|component| {
            if component.is_finite() {
                component.clamp(0.0, 1.0)
            } else {
                0.0
            }
        }),
        fog_start_or_density: finite_or_zero(visual.fog_start_or_density),
        fog_end: finite_or_zero(visual.fog_end),
        fog_far_clip: finite_or_zero(visual.fog_far_clip),
    }
}

impl SceneRenderPipeline {
    pub(crate) fn write_screen_effect_uniforms(&self, queue: &wgpu::Queue) {
        let output = self.screen_effects.output();
        let flash = output.flash_additive_rgb();
        let fade = output.fade_subtractive_rgb();
        queue.write_buffer(
            &self.screen_flash_buffer,
            0,
            bytemuck::bytes_of(&ScreenEffectUniform {
                color: [flash[0], flash[1], flash[2], 1.0],
            }),
        );
        queue.write_buffer(
            &self.screen_fade_buffer,
            0,
            bytemuck::bytes_of(&ScreenEffectUniform {
                color: [fade[0], fade[1], fade[2], 1.0],
            }),
        );
    }

    pub fn set_model_shell_for_thing_guid(
        &mut self,
        queue: &wgpu::Queue,
        thing_guid: u32,
        material_name: &str,
        intensity: f32,
        flags: u32,
    ) -> bool {
        let material_key = material_name.to_ascii_lowercase();
        if !self.shell_material_bind_groups.contains_key(&material_key) {
            return false;
        }
        if !self.shell_alpha_bind_groups.contains_key(&thing_guid) {
            return false;
        }
        let intensity = if intensity.is_finite() {
            intensity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.model_shells_by_thing_guid.insert(
            thing_guid,
            ModelShellRenderState {
                material_key,
                intensity,
                flags,
            },
        );
        self.update_shell_params_for_thing_guid(queue, thing_guid);
        true
    }

    pub fn clear_model_shell_for_thing_guid(&mut self, thing_guid: u32) -> bool {
        self.model_shells_by_thing_guid
            .remove(&thing_guid)
            .is_some()
    }

    pub(crate) fn update_shell_params_for_thing_guid(
        &self,
        queue: &wgpu::Queue,
        thing_guid: u32,
    ) -> bool {
        let Some(shell) = self.model_shells_by_thing_guid.get(&thing_guid) else {
            return false;
        };
        let Some(material) = self.shell_material_bind_groups.get(&shell.material_key) else {
            return false;
        };
        let Some(alpha) = self.shell_alpha_bind_groups.get(&thing_guid) else {
            return false;
        };
        let script_alpha = self
            .model_alpha_by_thing_guid
            .get(&thing_guid)
            .copied()
            .unwrap_or(1.0);
        let viewer_visibility = self
            .model_viewer_visibility_by_thing_guid
            .get(&thing_guid)
            .copied()
            .unwrap_or(1.0);
        queue.write_buffer(
            &alpha.buffer,
            0,
            bytemuck::bytes_of(&ShellParamsUniform {
                alpha: shell.intensity * model_effective_alpha(script_alpha, viewer_visibility),
                fully_lit: f32::from(material.fully_lit),
                _pad: [0.0; 2],
            }),
        );
        true
    }

    pub(crate) fn model_thing_guid_for_draw_bind_group(&self, index: usize) -> Option<u32> {
        let item = self.draw_plan.items.get(index)?;
        let draw = self.resources.blueprint.draws.get(item.draw_index)?;
        let drawable_index = draw.drawable_index?;
        self.resources
            .model_drawables
            .iter()
            .find(|drawable| drawable.drawable_index == drawable_index)
            .map(|drawable| drawable.thing_guid)
    }

    pub(crate) fn material_params_uniform_for_draw_bind_group(
        &self,
        index: usize,
    ) -> Option<MaterialParamsUniform> {
        let set = self.draw_bind_groups.get(index)?;
        let seconds = self.animation_time_ms as f32 / 1000.0;
        let glow_scale = if set.glow_ramp_style == 0 {
            1.0
        } else {
            f32::from(self.light_styles.byte_value(set.glow_ramp_style)) / 255.0
        };
        let glow_scale = match set.light_layer_style {
            Some(style) => glow_scale * f32::from(self.light_styles.byte_value(style)) / 255.0,
            None => glow_scale,
        };
        let model_alpha = self
            .model_thing_guid_for_draw_bind_group(index)
            .and_then(|guid| self.model_alpha_by_thing_guid.get(&guid).copied())
            .unwrap_or(1.0);
        let viewer_visibility = self
            .model_thing_guid_for_draw_bind_group(index)
            .and_then(|guid| {
                self.model_viewer_visibility_by_thing_guid
                    .get(&guid)
                    .copied()
            })
            .unwrap_or(1.0);
        let (rollover_intensity, rollover_color) = self
            .model_thing_guid_for_draw_bind_group(index)
            .and_then(|guid| self.model_rollover_by_thing_guid.get(&guid).copied())
            .unwrap_or((0.0, [0; 3]));
        // The colour is added over the material's first pass only.
        let rollover_color = if set.first_pass {
            rollover_color.map(|channel| f32::from(channel) / 255.0)
        } else {
            [0.0; 3]
        };
        Some(MaterialParamsUniform {
            base_uv_offset: [
                uv_scroll_fraction(set.slide_uv_per_second[0] * seconds),
                uv_scroll_fraction(set.slide_uv_per_second[1] * seconds),
            ],
            model_light_scale: set.model_light_scale,
            lightblob_color_scale: [
                glow_scale,
                glow_scale,
                glow_scale,
                model_effective_alpha(model_alpha, viewer_visibility),
            ],
            model_rollover: [
                rollover_intensity,
                rollover_color[0],
                rollover_color[1],
                rollover_color[2],
            ],
            ..default_material_params_uniform()
        })
    }

    pub(crate) fn encode_model_shell_pass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        if self.model_shells_by_thing_guid.is_empty()
            || !self.layer_visible(SceneLayer::ModelShells)
        {
            return;
        }
        let (Some(vertex), Some(index)) = (
            self.resources.buffers.model_vertex.as_ref(),
            self.resources.buffers.model_index.as_ref(),
        ) else {
            return;
        };
        pass.set_vertex_buffer(0, vertex.slice(..));
        pass.set_index_buffer(index.slice(..), wgpu::IndexFormat::Uint32);

        for (draw_index, draw) in self.resources.blueprint.draws.iter().enumerate() {
            if draw.kind != crate::DrawResourceKind::Model || draw.index_count == 0 {
                continue;
            }
            let Some(drawable_index) = draw.drawable_index else {
                continue;
            };
            let Some(drawable) = self
                .resources
                .model_drawables
                .iter()
                .find(|drawable| drawable.drawable_index == drawable_index)
            else {
                continue;
            };
            if self.model_thing_is_hidden(drawable.thing_index)
                || self.hidden_model_drawable_indices.contains(&drawable_index)
                || self
                    .viewer_hidden_model_thing_guids
                    .contains(&drawable.thing_guid)
                || self.model_draw_surface_is_hidden(
                    drawable_index,
                    draw.batch_index,
                    drawable.thing_guid,
                )
            {
                continue;
            }
            if let Some(frustum) = self.current_frustum
                && let Some(Some(bounds)) = self.resources.blueprint.draw_bounds.get(draw_index)
                && !frustum.bounds_visible(*bounds)
            {
                continue;
            }
            let Some(shell) = self.model_shells_by_thing_guid.get(&drawable.thing_guid) else {
                continue;
            };
            if shell.intensity <= 0.0 {
                continue;
            }
            let _game_flags = shell.flags;
            let Some(material) = self.shell_material_bind_groups.get(&shell.material_key) else {
                continue;
            };
            let pipeline = match material.pipeline {
                ShellPipelineKind::Alpha => &self.model_shell_pipeline,
                ShellPipelineKind::Additive => &self.model_shell_additive_pipeline,
                ShellPipelineKind::Subtractive => &self.model_shell_subtractive_pipeline,
                ShellPipelineKind::Modulate => &self.model_shell_modulate_pipeline,
                ShellPipelineKind::ModPlusDest => &self.model_shell_mod_plus_dest_pipeline,
                ShellPipelineKind::SaturateDecal => &self.model_shell_saturate_decal_pipeline,
            };
            let Some(material_bind_group) = material
                .draw
                .selected_bind_group(self.animation_time_ms, &self.light_styles)
            else {
                continue;
            };
            let Some(alpha_bind_group) = self.shell_alpha_bind_groups.get(&drawable.thing_guid)
            else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, material_bind_group, &[]);
            pass.set_bind_group(2, &alpha_bind_group.bind_group, &[]);
            pass.draw_indexed(
                draw.first_index..draw.first_index.saturating_add(draw.index_count),
                draw.base_vertex,
                0..1,
            );
        }
    }
}
