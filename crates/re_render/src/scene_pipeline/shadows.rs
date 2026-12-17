//! Shadow passes.

use super::*;

pub(crate) const WORLD_DYNALIGHT_BLOB_THRESHOLD: f32 = 50.0;

#[derive(Debug)]
pub(crate) struct WorldLightblobBindGroupSet {
    pub(crate) bind_group: wgpu::BindGroup,
    pub(crate) params_buffer: wgpu::Buffer,
}

pub(crate) fn shadow_multiply_blend_state() -> wgpu::BlendState {
    wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    }
}

pub(crate) fn create_world_lightblob_bind_groups(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    fallback_view: &wgpu::TextureView,
    resources: &GpuSceneStaticResources,
) -> Vec<WorldLightblobBindGroupSet> {
    let lightblob_view = lightblob_texture_view(resources).unwrap_or(fallback_view);
    resources
        .blueprint
        .world_lightblobs
        .iter()
        .enumerate()
        .map(|(index, lightblob)| {
            let surface_view = lightblob
                .base_texture_name
                .as_deref()
                .and_then(|name| bitmap_texture_view_by_name(resources, name))
                .unwrap_or(fallback_view);
            let params = MaterialParamsUniform {
                lightblob_light_index: lightblob.light_index as f32,
                lightblob_center_radius: [
                    lightblob.center[0],
                    lightblob.center[1],
                    lightblob.center[2],
                    lightblob.plane_distance,
                ],
                lightblob_u_axis: [
                    lightblob.u_axis[0],
                    lightblob.u_axis[1],
                    lightblob.u_axis[2],
                    0.0,
                ],
                lightblob_v_axis: [
                    lightblob.v_axis[0],
                    lightblob.v_axis[1],
                    lightblob.v_axis[2],
                    0.0,
                ],
                ..default_material_params_uniform()
            };
            let params_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("ReRedemption world lightblob params {index}")),
                contents: bytemuck::bytes_of(&params),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("ReRedemption world lightblob bind group {index}")),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(lightblob_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(surface_view),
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
            });
            WorldLightblobBindGroupSet {
                bind_group,
                params_buffer,
            }
        })
        .collect()
}

pub(crate) fn create_world_shadowblob_bind_groups(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    fallback_view: &wgpu::TextureView,
    resources: &GpuSceneStaticResources,
) -> Vec<WorldLightblobBindGroupSet> {
    let shadowblob_view = shadowblob_texture_view(resources).unwrap_or(fallback_view);
    let slot_count = world_shadowblob_slot_count(&resources.blueprint);
    (0..slot_count)
        .map(|index| {
            let params = resources
                .blueprint
                .world_shadowblobs
                .get(index)
                .map(world_shadowblob_params_uniform)
                .unwrap_or_else(default_material_params_uniform);
            let params_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("ReRedemption world shadowblob params {index}")),
                contents: bytemuck::bytes_of(&params),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("ReRedemption world shadowblob bind group {index}")),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(shadowblob_view),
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
            });
            WorldLightblobBindGroupSet {
                bind_group,
                params_buffer,
            }
        })
        .collect()
}

pub(crate) fn world_shadowblob_slot_count(blueprint: &crate::SceneResourceBlueprint) -> usize {
    if blueprint.world_shadow_casters.is_empty() {
        0
    } else {
        re_scene::upload::MAX_WORLD_SHADOWBLOB_DRAWS
    }
}

pub(crate) fn world_shadowblob_params_uniform(
    shadowblob: &WorldShadowblobUpload,
) -> MaterialParamsUniform {
    MaterialParamsUniform {
        lightblob_center_radius: [
            shadowblob.center[0],
            shadowblob.center[1],
            shadowblob.center[2],
            shadowblob.radius,
        ],
        lightblob_u_axis: [
            shadowblob.u_axis[0],
            shadowblob.u_axis[1],
            shadowblob.u_axis[2],
            0.0,
        ],
        lightblob_v_axis: [
            shadowblob.v_axis[0],
            shadowblob.v_axis[1],
            shadowblob.v_axis[2],
            0.0,
        ],
        lightblob_color_scale: [1.0, 1.0, 1.0, shadowblob.alpha],
        ..default_material_params_uniform()
    }
}

pub(crate) fn silhouette_shadow_params_uniform(
    shadow: &SilhouetteShadowUpload,
) -> MaterialParamsUniform {
    let radius = shadow.projection_radius.max(0.001);
    let half_extents =
        glam::Vec2::from_array(shadow.projection_half_extents).max(glam::Vec2::splat(0.001));
    let projector = if shadow.projection_is_point {
        shadow.projection_source
    } else {
        shadow.projection_direction
    };
    MaterialParamsUniform {
        lightblob_center_radius: [
            shadow.projection_center[0],
            shadow.projection_center[1],
            shadow.projection_center[2],
            radius,
        ],
        lightblob_u_axis: [
            shadow.projection_u_axis[0] / half_extents.x,
            shadow.projection_u_axis[1] / half_extents.x,
            shadow.projection_u_axis[2] / half_extents.x,
            if shadow.projection_is_point { 1.0 } else { 0.0 },
        ],
        lightblob_v_axis: [
            shadow.projection_v_axis[0] / half_extents.y,
            shadow.projection_v_axis[1] / half_extents.y,
            shadow.projection_v_axis[2] / half_extents.y,
            shadow.projection_max_distance.max(0.001),
        ],
        lightblob_color_scale: [projector[0], projector[1], projector[2], shadow.alpha],
        ..default_material_params_uniform()
    }
}

pub(crate) fn create_silhouette_shadow_receiver_bind_groups(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    fallback_view: &wgpu::TextureView,
    resources: &GpuSceneStaticResources,
) -> Vec<WorldLightblobBindGroupSet> {
    resources
        .silhouette_shadows
        .iter()
        .enumerate()
        .map(|(index, shadow)| {
            let shadow_view = resources
                .silhouette_shadow_masks
                .get(index)
                .map(|mask| &mask.view)
                .unwrap_or(fallback_view);
            let params = silhouette_shadow_params_uniform(shadow);
            let params_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("ReRedemption full shadow mask params {index}")),
                contents: bytemuck::bytes_of(&params),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("ReRedemption full shadow mask bind group {index}")),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(shadow_view),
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
            });
            WorldLightblobBindGroupSet {
                bind_group,
                params_buffer,
            }
        })
        .collect()
}

pub(crate) fn lightblob_texture_view(
    resources: &GpuSceneStaticResources,
) -> Option<&wgpu::TextureView> {
    bitmap_texture_view_by_name(resources, "lightblob")
}

pub(crate) fn shadowblob_texture_view(
    resources: &GpuSceneStaticResources,
) -> Option<&wgpu::TextureView> {
    bitmap_texture_view_by_name(resources, "shadowblob")
}

pub(crate) fn world_lightblob_style_value(
    style_id: u32,
    light_styles: &re_scene::LightStyleRuntime,
) -> f32 {
    light_styles.value(style_id)
}

impl SceneRenderPipeline {
    pub(crate) fn update_world_shadowblob_bind_groups(&mut self, queue: &wgpu::Queue) {
        for (index, (shadowblob, set)) in self
            .resources
            .blueprint
            .world_shadowblobs
            .iter()
            .zip(self.world_shadowblob_bind_groups.iter())
            .enumerate()
        {
            let uniform = world_shadowblob_params_uniform(shadowblob);
            if self
                .world_shadowblob_uniform_cache
                .get(index)
                .and_then(|cached| *cached)
                == Some(uniform)
            {
                continue;
            }
            queue.write_buffer(&set.params_buffer, 0, bytemuck::bytes_of(&uniform));
            if let Some(cached) = self.world_shadowblob_uniform_cache.get_mut(index) {
                *cached = Some(uniform);
            }
        }
        for cached in self
            .world_shadowblob_uniform_cache
            .iter_mut()
            .skip(self.resources.blueprint.world_shadowblobs.len())
        {
            *cached = None;
        }
    }

    pub(crate) fn update_silhouette_shadow_receiver_bind_groups_for_indices(
        &self,
        queue: &wgpu::Queue,
        indices: &[usize],
    ) {
        for &index in indices {
            let (Some(shadow), Some(set)) = (
                self.resources.silhouette_shadows.get(index),
                self.silhouette_shadow_receiver_bind_groups.get(index),
            ) else {
                continue;
            };
            let uniform = silhouette_shadow_params_uniform(shadow);
            queue.write_buffer(&set.params_buffer, 0, bytemuck::bytes_of(&uniform));
        }
    }

    pub(crate) fn update_silhouette_shadows_for_camera(
        &mut self,
        queue: &wgpu::Queue,
        camera_position: [f32; 3],
        camera_focus: [f32; 3],
        camera_forward: [f32; 3],
        animation_time_ms: u64,
    ) {
        self.resources.update_silhouette_shadows_for_camera(
            queue,
            camera_position,
            camera_focus,
            camera_forward,
            animation_time_ms,
        );
        if self.hidden_model_thing_indices.is_empty() {
            return;
        }
        let active = std::mem::take(&mut self.resources.active_silhouette_shadow_indices);
        let hidden = &self.hidden_model_thing_indices;
        self.resources.active_silhouette_shadow_indices = active
            .into_iter()
            .filter(|shadow_index| {
                self.resources
                    .silhouette_shadows
                    .get(*shadow_index)
                    .is_none_or(|shadow| !hidden.contains(&shadow.thing_index))
            })
            .collect();
    }

    pub(crate) fn encode_projected_shadow_pass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        // Full/rough/drop shadow is chosen per thing. A full shadow for one actor
        // must not suppress blob fallbacks for every other actor.
        self.encode_world_shadowblob_pass(pass);
        self.encode_full_silhouette_shadow_receiver_pass(pass);
    }

    pub(crate) fn encode_world_shadowblob_pass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        if self.world_shadowblob_bind_groups.is_empty()
            || !self.layer_visible(SceneLayer::BlobShadows)
        {
            return;
        }
        let (Some(vertex), Some(index)) = (
            self.resources.buffers.world_vertex.as_ref(),
            self.resources.buffers.world_index.as_ref(),
        ) else {
            return;
        };
        pass.set_pipeline(&self.world_shadowblob_pipeline);
        pass.set_vertex_buffer(0, vertex.slice(..));
        pass.set_index_buffer(index.slice(..), wgpu::IndexFormat::Uint32);
        for (shadowblob, bind_group) in self
            .resources
            .blueprint
            .world_shadowblobs
            .iter()
            .zip(self.world_shadowblob_bind_groups.iter())
        {
            if shadowblob.index_count == 0 {
                continue;
            }
            if self.model_thing_is_hidden(shadowblob.thing_index)
                || self
                    .viewer_hidden_model_thing_guids
                    .contains(&shadowblob.thing_guid)
            {
                continue;
            }
            if let Some(camera_position) = self.current_camera_position {
                let scene = &self.resources.blueprint;
                if !rough_shadow_visible(
                    scene.visual.shadow_mode,
                    scene
                        .full_shadow_casters
                        .contains(&(shadowblob.thing_index, shadowblob.thing_guid)),
                    shadowblob.center,
                    camera_position,
                    scene.visual.shadow_full_distance,
                    scene.visual.shadow_max_distance,
                ) {
                    continue;
                }
            }
            if !self.sphere_is_visible(shadowblob.center, shadowblob.radius) {
                continue;
            }
            if self.active_silhouette_shadow_contains_thing(
                shadowblob.thing_index,
                shadowblob.thing_guid,
            ) {
                continue;
            }
            pass.set_bind_group(1, &bind_group.bind_group, &[]);
            pass.draw_indexed(
                shadowblob.first_index
                    ..shadowblob
                        .first_index
                        .saturating_add(shadowblob.index_count),
                0,
                0..1,
            );
        }
    }

    pub(crate) fn active_silhouette_shadow_contains_thing(
        &self,
        thing_index: usize,
        thing_guid: u32,
    ) -> bool {
        if self.model_thing_is_hidden(thing_index)
            || self.viewer_hidden_model_thing_guids.contains(&thing_guid)
        {
            return false;
        }
        self.resources
            .active_silhouette_shadow_indices
            .iter()
            .filter_map(|shadow_index| self.resources.silhouette_shadows.get(*shadow_index))
            .any(|shadow| shadow.thing_index == thing_index && shadow.thing_guid == thing_guid)
    }

    pub(crate) fn encode_full_silhouette_shadow_receiver_pass<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
    ) {
        if self.resources.active_silhouette_shadow_indices.is_empty()
            || !self.layer_visible(SceneLayer::SilhouetteShadows)
        {
            return;
        }
        let (Some(vertex), Some(index)) = (
            self.resources.buffers.world_vertex.as_ref(),
            self.resources.buffers.world_index.as_ref(),
        ) else {
            return;
        };
        pass.set_pipeline(&self.silhouette_shadow_receiver_pipeline);
        pass.set_vertex_buffer(0, vertex.slice(..));
        pass.set_index_buffer(index.slice(..), wgpu::IndexFormat::Uint32);
        for shadow_index in &self.resources.active_silhouette_shadow_indices {
            let Some(shadow) = self.resources.silhouette_shadows.get(*shadow_index) else {
                continue;
            };
            if self.model_thing_is_hidden(shadow.thing_index)
                || self
                    .viewer_hidden_model_thing_guids
                    .contains(&shadow.thing_guid)
            {
                continue;
            }
            let Some(bind_group) = self
                .silhouette_shadow_receiver_bind_groups
                .get(*shadow_index)
            else {
                continue;
            };
            pass.set_bind_group(1, &bind_group.bind_group, &[]);
            let Some(receiver_ranges) = self
                .resources
                .silhouette_shadow_receiver_ranges
                .get(*shadow_index)
            else {
                continue;
            };
            for &(first_index, index_count) in receiver_ranges {
                if index_count == 0 {
                    continue;
                }
                pass.draw_indexed(
                    first_index..first_index.saturating_add(index_count),
                    0,
                    0..1,
                );
            }
        }
    }

    pub(crate) fn encode_world_lightblob_pass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        if self.world_lightblob_bind_groups.is_empty()
            || !self.layer_visible(SceneLayer::LightBlobs)
        {
            return;
        }
        let (Some(vertex), Some(index)) = (
            self.resources.buffers.world_vertex.as_ref(),
            self.resources.buffers.world_index.as_ref(),
        ) else {
            return;
        };
        pass.set_pipeline(&self.world_lightblob_pipeline);
        pass.set_vertex_buffer(0, vertex.slice(..));
        pass.set_index_buffer(index.slice(..), wgpu::IndexFormat::Uint32);
        for (lightblob, bind_group) in self
            .resources
            .blueprint
            .world_lightblobs
            .iter()
            .zip(self.world_lightblob_bind_groups.iter())
        {
            if lightblob.index_count == 0 {
                continue;
            }
            if !self.sphere_is_visible(lightblob.center, lightblob.max_radius) {
                continue;
            }
            pass.set_bind_group(1, &bind_group.bind_group, &[]);
            pass.draw_indexed(
                lightblob.first_index..lightblob.first_index.saturating_add(lightblob.index_count),
                0,
                0..1,
            );
        }
    }
}

// Full casters in modes 4 and 5 have no close-range pass. Beyond the
// full-detail distance they fall back to rough shadows like mode 3.
fn rough_shadow_visible(
    mode: u32,
    full: bool,
    center: [f32; 3],
    eye: [f32; 3],
    near: f32,
    far: f32,
) -> bool {
    use crate::gpu_upload::shadow_distance_allows;
    mode != 0
        && shadow_distance_allows(center, eye, far)
        && !(full && matches!(mode, 4 | 5) && shadow_distance_allows(center, eye, near))
}
#[test]
fn rough_shadow_distance_fallback() {
    let visible = |mode, full, x| rough_shadow_visible(mode, full, [x, 0., 0.], [0.; 3], 30., 60.);
    for mode in [4, 5] {
        assert!(!visible(mode, true, 20.));
        assert!(visible(mode, false, 20.));
        assert!(visible(mode, true, 40.));
        assert!(!visible(mode, true, 70.));
    }
    assert!(visible(2, true, 20.));
    assert!(!visible(0, false, 20.));
}
