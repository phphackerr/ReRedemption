//! Shadow passes.

use super::*;

pub(crate) const WORLD_DYNALIGHT_BLOB_THRESHOLD: f32 = 50.0;

#[derive(Debug, Clone)]
pub(crate) struct WorldLightblobBindGroupSet {
    pub(crate) bind_group: wgpu::BindGroup,
    pub(crate) params: UniformSlot,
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

/// Prepares each of the `receivers` to have light blobs drawn on it.
pub(crate) fn create_world_lightblob_bind_groups(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    fallback_view: &wgpu::TextureView,
    resources: &GpuSceneStaticResources,
    receivers: &[usize],
) -> Vec<(usize, WorldLightblobBindGroupSet)> {
    let lightblob_view = lightblob_texture_view(resources).unwrap_or(fallback_view);
    let receivers = receivers
        .iter()
        .filter_map(|&index| {
            let receiver = resources.blueprint.world_lightblob_receivers.get(index)?;
            Some((index, receiver))
        })
        .collect::<Vec<_>>();
    let params = receivers
        .iter()
        .map(|(_, receiver)| MaterialParamsUniform {
            lightblob_center_radius: glam::Vec3::from_array(receiver.outline[0])
                .extend(0.0)
                .to_array(),
            lightblob_u_axis: receiver.u_axis.extend(0.0).to_array(),
            lightblob_v_axis: receiver.v_axis.extend(0.0).to_array(),
            ..default_material_params_uniform()
        })
        .collect::<Vec<_>>();
    let params = UniformSlot::many(device, "ReRedemption world lightblob params", &params);
    receivers
        .into_iter()
        .zip(params)
        .map(|((index, receiver), params)| {
            let surface_view = receiver
                .base_texture_name
                .as_deref()
                .and_then(|name| bitmap_texture_view_by_name(resources, name))
                .unwrap_or(fallback_view);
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
                        binding: 3,
                        resource: params.binding(),
                    },
                ],
            });
            (index, WorldLightblobBindGroupSet { bind_group, params })
        })
        .collect()
}

pub(crate) fn create_world_shadowblob_bind_groups(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    fallback_view: &wgpu::TextureView,
    resources: &GpuSceneStaticResources,
    previous: Option<&SceneRenderPipeline>,
) -> Vec<WorldLightblobBindGroupSet> {
    let shadowblob_view = shadowblob_texture_view(resources).unwrap_or(fallback_view);
    let slot_count = world_shadowblob_slot_count(&resources.blueprint);
    if let Some(previous) = previous
        && previous.world_shadowblob_bind_groups.len() == slot_count
        && shadowblob_texture_view(&previous.resources).unwrap_or(&previous.fallback_view)
            == shadowblob_view
    {
        return previous.world_shadowblob_bind_groups.clone();
    }
    let params = (0..slot_count)
        .map(|index| {
            resources
                .blueprint
                .world_shadowblobs
                .get(index)
                .map(world_shadowblob_params_uniform)
                .unwrap_or_else(default_material_params_uniform)
        })
        .collect::<Vec<_>>();
    UniformSlot::many(device, "ReRedemption world shadowblob params", &params)
        .into_iter()
        .enumerate()
        .map(|(index, params)| {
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
                        binding: 3,
                        resource: params.binding(),
                    },
                ],
            });
            WorldLightblobBindGroupSet { bind_group, params }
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

/// The triangles the full shadows of a frame fall on, one shadow after another. A shadow falls
/// on up to a hundred surfaces, and a draw for each of them kept a phone's graphics card busy for
/// half the frame.
#[derive(Debug, Default)]
pub(crate) struct FullShadowTriangles {
    /// The shadows that are drawn, and which of the indices are theirs.
    draws: Vec<(usize, std::ops::Range<u32>)>,
    indices: Vec<u32>,
    /// What the buffer holds.
    written: Vec<u32>,
    buffer: Option<wgpu::Buffer>,
}

impl FullShadowTriangles {
    fn write(&mut self, queue: &crate::FrameQueue) {
        if self.indices.is_empty() || self.indices == self.written {
            return;
        }
        let bytes: &[u8] = bytemuck::cast_slice(&self.indices);
        let size = bytes.len() as u64;
        if self
            .buffer
            .as_ref()
            .is_none_or(|buffer| buffer.size() < size)
        {
            self.buffer = Some(queue.device().create_buffer(&wgpu::BufferDescriptor {
                label: Some("ReRedemption full shadow index buffer"),
                size: size.next_power_of_two(),
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if let Some(buffer) = &self.buffer {
            queue.write_buffer(buffer, 0, bytes);
        }
        self.written.clone_from(&self.indices);
    }
}

/// Whether some of a full shadow may lie on the triangle, going by the very values the shader
/// throws its pixels away by.
fn full_shadow_touches(shadow: &MaterialParamsUniform, triangle: [glam::Vec3; 3]) -> bool {
    const MARGIN: f32 = 0.01;
    let vector = |[x, y, z, _]: [f32; 4]| glam::Vec3::new(x, y, z);
    let center = vector(shadow.lightblob_center_radius);
    let (u_axis, v_axis) = (
        vector(shadow.lightblob_u_axis),
        vector(shadow.lightblob_v_axis),
    );
    let direction = u_axis.normalize().cross(v_axis.normalize()).normalize();
    let max_distance = shadow.lightblob_v_axis[3];
    let corners = triangle.map(|corner| {
        let delta = corner - center;
        [delta.dot(u_axis), delta.dot(v_axis), delta.dot(direction)]
    });
    let all = |outside: &dyn Fn(&[f32; 3]) -> bool| corners.iter().all(outside);
    // A comparison with what is not a number keeps the triangle.
    !(all(&|corner| corner[0] < -1.0 - MARGIN)
        || all(&|corner| corner[0] > 1.0 + MARGIN)
        || all(&|corner| corner[1] < -1.0 - MARGIN)
        || all(&|corner| corner[1] > 1.0 + MARGIN)
        || all(&|corner| corner[2] > max_distance * (1.0 + MARGIN) + MARGIN))
}

/// What draws the scene's full shadows from the `first` on.
pub(crate) fn create_silhouette_shadow_receiver_bind_groups(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    fallback_view: &wgpu::TextureView,
    resources: &GpuSceneStaticResources,
    first: usize,
) -> Vec<WorldLightblobBindGroupSet> {
    let params = resources.silhouette_shadows[first..]
        .iter()
        .map(silhouette_shadow_params_uniform)
        .collect::<Vec<_>>();
    UniformSlot::many(device, "ReRedemption full shadow mask params", &params)
        .into_iter()
        .enumerate()
        .map(|(index, params)| {
            let index = first + index;
            let shadow_view = resources
                .silhouette_shadow_masks
                .get(index)
                .map(|mask| &mask.view)
                .unwrap_or(fallback_view);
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
                        binding: 3,
                        resource: params.binding(),
                    },
                ],
            });
            WorldLightblobBindGroupSet { bind_group, params }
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
    pub(crate) fn update_world_shadowblob_bind_groups(&mut self, queue: &crate::FrameQueue) {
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
            set.params.write(queue, &uniform);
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
        queue: &crate::FrameQueue,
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
            set.params.write(queue, &uniform);
        }
    }

    /// The parts of what casts a full shadow that are not drawn now, by drawable and batch.
    pub(crate) fn hidden_shadow_parts(&self) -> BTreeSet<(usize, u32)> {
        if self.hidden_model_drawable_indices.is_empty()
            && self.hidden_model_surface_tags.is_empty()
        {
            return BTreeSet::new();
        }
        let shadows = &self.resources.silhouette_shadows;
        shadows
            .iter()
            .flat_map(|shadow| {
                shadow
                    .source_ranges
                    .iter()
                    .map(move |source| (shadow, source))
            })
            .filter(|(shadow, source)| {
                let (drawable, batch) = (source.drawable_index, source.batch_index);
                self.hidden_model_drawable_indices.contains(&drawable)
                    || self.model_draw_surface_is_hidden(drawable, batch, shadow.thing_guid)
            })
            .map(|(_, source)| (source.drawable_index, source.batch_index))
            .collect()
    }

    pub(crate) fn update_silhouette_shadows_for_camera(
        &mut self,
        queue: &crate::FrameQueue,
        camera_position: [f32; 3],
        camera_focus: [f32; 3],
        camera_forward: [f32; 3],
    ) {
        let hidden = self.hidden_shadow_parts();
        if hidden != self.resources.parts_without_shadow {
            self.resources.parts_without_shadow = hidden;
            self.resources.silhouette_shadows_outdated.fill(true);
        }
        let mut active = self.resources.select_active_silhouette_shadows(
            camera_position,
            camera_focus,
            camera_forward,
        );
        active.retain(|&index| {
            let thing_index = self.resources.silhouette_shadows[index].thing_index;
            !self.hidden_model_thing_indices.contains(&thing_index)
        });
        self.resources.active_silhouette_shadow_indices = active;
        if self.resources.renew_shadows(queue) {
            self.update_world_shadowblob_bind_groups(queue);
        }
        self.gather_full_shadow_triangles(queue);
    }

    /// Finds the triangles in view that this frame's full shadows fall on.
    fn gather_full_shadow_triangles(&mut self, queue: &crate::FrameQueue) {
        let mut shadows = std::mem::take(&mut self.full_shadow_triangles);
        shadows.draws.clear();
        shadows.indices.clear();
        let resources = &self.resources;
        let frustum = self.current_frustum.as_ref();
        for &index in &resources.active_silhouette_shadow_indices {
            let (Some(shadow), Some(ranges)) = (
                resources.silhouette_shadows.get(index),
                resources.silhouette_shadow_receiver_ranges.get(index),
            ) else {
                continue;
            };
            let uniform = silhouette_shadow_params_uniform(shadow);
            let first = shadows.indices.len() as u32;
            for &(first_index, index_count) in ranges {
                let range = first_index as usize..(first_index + index_count) as usize;
                let surface = resources.world_indices.get(range).unwrap_or_default();
                for triangle in surface.as_chunks::<3>().0 {
                    let corners = triangle.map(|vertex| {
                        let vertex = resources.world_vertices.get(vertex as usize);
                        vertex.map_or(glam::Vec3::NAN, |vertex| vertex.position.into())
                    });
                    let bounds = crate::DrawBounds {
                        min: corners[0].min(corners[1]).min(corners[2]).to_array(),
                        max: corners[0].max(corners[1]).max(corners[2]).to_array(),
                    };
                    if full_shadow_touches(&uniform, corners)
                        && frustum.is_none_or(|frustum| frustum.bounds_visible(bounds))
                    {
                        shadows.indices.extend(triangle);
                    }
                }
            }
            let end = shadows.indices.len() as u32;
            if first != end {
                shadows.draws.push((index, first..end));
            }
        }
        shadows.write(queue);
        self.full_shadow_triangles = shadows;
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
        let shadows = &self.full_shadow_triangles;
        if shadows.draws.is_empty() || !self.layer_visible(SceneLayer::SilhouetteShadows) {
            return;
        }
        let (Some(vertex), Some(index)) = (
            self.resources.buffers.world_vertex.as_ref(),
            shadows.buffer.as_ref(),
        ) else {
            return;
        };
        pass.set_pipeline(&self.silhouette_shadow_receiver_pipeline);
        pass.set_vertex_buffer(0, vertex.slice(..));
        pass.set_index_buffer(index.slice(..), wgpu::IndexFormat::Uint32);
        for (shadow_index, indices) in &shadows.draws {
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
            pass.draw_indexed(indices.clone(), 0, 0..1);
        }
    }

    pub(crate) fn encode_world_lightblob_pass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        if self.disable_dynamic_lights
            || self.world_lightblobs.is_empty()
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
        let receivers = &self.resources.blueprint.world_lightblob_receivers;
        for &(receiver_index, light) in &self.world_lightblobs {
            let (Some(receiver), Some(set)) = (
                receivers.get(receiver_index),
                self.world_lightblob_bind_groups.get(&receiver_index),
            ) else {
                continue;
            };
            pass.set_bind_group(1, &set.bind_group, &[]);
            let indices =
                receiver.first_index..receiver.first_index.saturating_add(receiver.index_count);
            // The instance names the light.
            pass.draw_indexed(indices, 0, light..light + 1);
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

#[test]
fn a_full_shadow_lies_on_triangles_that_cross_its_frame_only() {
    // A frame 20 wide and 10 high looking down, which reaches 50 far.
    let shadow = MaterialParamsUniform {
        lightblob_center_radius: [100.0, 0.0, 40.0, 1.0],
        lightblob_u_axis: [0.1, 0.0, 0.0, 0.0],
        lightblob_v_axis: [0.0, -0.2, 0.0, 50.0],
        ..default_material_params_uniform()
    };
    let at = |x: f32, y: f32, z: f32, size: f32| {
        let corner = glam::Vec3::new(x, y, z);
        full_shadow_touches(
            &shadow,
            [
                corner,
                corner + glam::Vec3::X * size,
                corner + glam::Vec3::Y * size,
            ],
        )
    };
    assert!(at(100.0, 0.0, 0.0, 1.0));
    // Larger than the frame, with every corner outside it.
    assert!(at(50.0, -50.0, 0.0, 200.0));
    assert!(!at(111.0, 0.0, 0.0, 1.0));
    assert!(!at(100.0, 6.0, 0.0, 1.0));
    assert!(!at(100.0, 0.0, -11.0, 1.0));
    assert!(at(f32::NAN, 0.0, 0.0, 1.0));
}
