//! GPU buffers, vertex/index data and draw ranges.

use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GpuUploadError {
    LightmapPayloadSizeMismatch {
        name: String,
        width: u16,
        height: u16,
        actual_bytes: usize,
        expected_bytes: usize,
    },
    BitmapPayloadSizeMismatch {
        name: String,
        width: u16,
        height: u16,
        actual_bytes: usize,
        expected_bytes: usize,
    },
    BitmapMipPayloadSizeMismatch {
        name: String,
        mip_level: u32,
        width: u32,
        height: u32,
        actual_bytes: usize,
        expected_bytes: usize,
    },
}

#[derive(Debug)]
pub struct GpuSceneBuffers {
    pub world_vertex: Option<wgpu::Buffer>,
    pub world_index: Option<wgpu::Buffer>,
    pub model_vertex: Option<wgpu::Buffer>,
    pub model_index: Option<wgpu::Buffer>,
    pub silhouette_shadow_vertex: Option<wgpu::Buffer>,
    pub silhouette_shadow_index: Option<wgpu::Buffer>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GpuModelDrawableInfo {
    pub drawable_index: usize,
    pub thing_index: usize,
    pub thing_guid: u32,
    pub thing_type: Option<u32>,
    pub parent_pose_drawable_index: Option<usize>,
    pub frame_position: Option<[f32; 3]>,
    pub frame_aux_vector: Option<[f32; 3]>,
    pub current_scale: [f32; 3],
    pub has_prelit_colors: bool,
    pub ambient_rgb: [f32; 3],
    pub global_light_rgb: [f32; 3],
    pub global_light_direction: [f32; 3],
    pub global_light_intensity: f32,
    pub global_light_style_id: u32,
    /// The sector the model stands in; only that sector's level lights reach it.
    pub sector_index: Option<u32>,
    pub vertex_base: u32,
    pub vertex_count: u32,
    pub lod_last_camera_depth: Option<f32>,
}

pub(crate) fn model_lod_vertex_count(min_vertices: u32, max_vertices: u32, factor: f32) -> u32 {
    let delta = max_vertices.saturating_sub(min_vertices);
    min_vertices
        .saturating_add(((delta as f32) * factor).trunc().max(0.0) as u32)
        .min(max_vertices)
}

pub(crate) fn write_model_vertex_ranges(
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    vertices: &[ModelUploadVertex],
    ranges: &mut [(usize, usize)],
) {
    write_vertex_ranges(queue, buffer, vertices, ranges);
}

pub(crate) fn write_world_vertex_ranges(
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    vertices: &[WorldUploadVertex],
    ranges: &mut [(usize, usize)],
) {
    write_vertex_ranges(queue, buffer, vertices, ranges);
}

pub(crate) fn write_vertex_ranges<T: bytemuck::Pod>(
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    vertices: &[T],
    ranges: &mut [(usize, usize)],
) {
    if ranges.is_empty() {
        return;
    }
    ranges.sort_unstable_by_key(|range| range.0);
    let mut current_start = ranges[0].0.min(vertices.len());
    let mut current_end = ranges[0].1.min(vertices.len());
    for &(start, end) in ranges.iter().skip(1) {
        let start = start.min(vertices.len());
        let end = end.min(vertices.len());
        if start <= current_end {
            current_end = current_end.max(end);
            continue;
        }
        write_vertex_range(queue, buffer, vertices, current_start, current_end);
        current_start = start;
        current_end = end;
    }
    write_vertex_range(queue, buffer, vertices, current_start, current_end);
}

pub(crate) fn write_vertex_range<T: bytemuck::Pod>(
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    vertices: &[T],
    start: usize,
    end: usize,
) {
    if start >= end || start >= vertices.len() {
        return;
    }
    let end = end.min(vertices.len());
    let offset = (start * std::mem::size_of::<T>()) as u64;
    queue.write_buffer(buffer, offset, bytemuck::cast_slice(&vertices[start..end]));
}

pub(crate) fn model_vertex_slice_bounds(
    positions: impl IntoIterator<Item = [f32; 3]>,
    padding: f32,
) -> Option<([f32; 3], [f32; 3])> {
    let mut min = glam::Vec3::splat(f32::INFINITY);
    let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
    for position in positions {
        let position = glam::Vec3::from_array(position);
        if !position.is_finite() {
            continue;
        }
        min = min.min(position);
        max = max.max(position);
    }
    if !min.is_finite() || !max.is_finite() || !max.cmpge(min).all() {
        return None;
    }
    let padding = glam::Vec3::splat(padding.max(0.0));
    Some(((min - padding).to_array(), (max + padding).to_array()))
}

pub fn upload_scene_static_resources(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    upload: &RenderSceneUpload,
) -> Result<GpuSceneStaticResources, GpuUploadError> {
    upload_scene_static_resources_with_bitmaps(device, queue, upload, &[])
}

#[allow(dead_code)]
pub(crate) fn _assert_world_vertex_pod(_: &[WorldUploadVertex]) {}

impl GpuSceneStaticResources {
    /// Moves lights carried by things, such as a torch's light swinging with the arm that holds
    /// it. Each move names the carrying thing, where its light was and where it is now. Returns
    /// how many of the lights that cast shadows moved.
    pub fn move_carried_lights(&mut self, moves: &[(usize, [f32; 3], [f32; 3])]) -> usize {
        if moves.is_empty() {
            return 0;
        }
        move_carried_dynamic_lights(&mut self.blueprint.model_lights, moves);
        move_carried_dynamic_lights(&mut self.blueprint.world_dynamic_lights, moves);
        move_carried_dynamic_lights(&mut self.blueprint.shadow_lights, moves)
    }

    pub fn translate_model_drawables_by_thing_indices(
        &mut self,
        queue: &wgpu::Queue,
        updates: &[(usize, [f32; 3])],
        light_styles: &re_scene::LightStyleRuntime,
    ) -> (usize, Vec<usize>) {
        if self.buffers.model_vertex.is_none() {
            return (0, Vec::new());
        }
        if updates.is_empty() || self.model_drawables.is_empty() {
            return (0, Vec::new());
        }

        let mut deltas = BTreeMap::<usize, glam::Vec3>::new();
        for (thing_index, delta) in updates {
            let delta = glam::Vec3::from_array(*delta);
            if !delta.is_finite() || delta.length_squared() <= f32::EPSILON {
                continue;
            }
            *deltas.entry(*thing_index).or_insert(glam::Vec3::ZERO) += delta;
        }
        if deltas.is_empty() {
            return (0, Vec::new());
        }

        let mut ranges = Vec::new();
        let mut moved = 0usize;
        for drawable in self.model_drawables.clone() {
            let Some(delta) = deltas.get(&drawable.thing_index).copied() else {
                continue;
            };
            let start = drawable.vertex_base as usize;
            let end = drawable.vertex_base.saturating_add(drawable.vertex_count) as usize;
            let Some(vertices) = self.model_vertices.get_mut(start..end) else {
                continue;
            };
            for vertex in vertices {
                vertex.position = (glam::Vec3::from_array(vertex.position) + delta).to_array();
            }
            ranges.push((start, end));
            self.translate_model_draw_bounds(drawable.drawable_index, delta);
            self.translate_model_drawable_origin(drawable.drawable_index, delta);
            self.translate_model_animation_origin(drawable.drawable_index, delta);
            moved = moved.saturating_add(1);
        }

        if ranges.is_empty() {
            return (0, Vec::new());
        }
        translate_owned_dynamic_lights(&mut self.blueprint.model_lights, &deltas);
        let moved_shadow_lights =
            translate_owned_dynamic_lights(&mut self.blueprint.shadow_lights, &deltas);
        translate_owned_dynamic_lights(&mut self.blueprint.world_dynamic_lights, &deltas);
        let shadow_updates = deltas
            .iter()
            .map(|(thing_index, delta)| (*thing_index, *delta))
            .collect::<Vec<_>>();
        self.reproject_world_shadowblobs_for_things(
            &shadow_updates,
            light_styles,
            moved_shadow_lights != 0,
        );
        let silhouette_sync_things = if moved_shadow_lights != 0 {
            self.silhouette_shadows
                .iter()
                .map(|shadow| shadow.thing_index)
                .collect::<BTreeSet<_>>()
        } else {
            shadow_updates
                .iter()
                .map(|(thing_index, _)| *thing_index)
                .collect::<BTreeSet<_>>()
        };
        let (changed_silhouette_slots, silhouette_masks_to_rerasterize) =
            self.sync_silhouette_shadow_sources_from_rough_for_things(&silhouette_sync_things);
        self.rerasterize_silhouette_shadow_masks_for_indices(
            queue,
            &silhouette_masks_to_rerasterize,
        );
        let Some(model_vertex_buffer) = self.buffers.model_vertex.as_ref() else {
            return (0, Vec::new());
        };
        write_model_vertex_ranges(
            queue,
            model_vertex_buffer,
            &self.model_vertices,
            &mut ranges,
        );
        (moved, changed_silhouette_slots)
    }

    pub fn rotate_model_drawables_around_pivots_by_thing_indices(
        &mut self,
        queue: &wgpu::Queue,
        updates: &[(usize, [f32; 3], [f32; 3])],
        light_styles: &re_scene::LightStyleRuntime,
    ) -> (usize, Vec<usize>) {
        if self.buffers.model_vertex.is_none() {
            return (0, Vec::new());
        }
        if updates.is_empty() || self.model_drawables.is_empty() {
            return (0, Vec::new());
        }

        let updates = updates
            .iter()
            .copied()
            .filter(|(_, pivot, rotation_degrees)| {
                glam::Vec3::from_array(*pivot).is_finite()
                    && rotation_degrees.iter().all(|value| value.is_finite())
                    && rotation_degrees.iter().any(|value| value.abs() > 0.0001)
            })
            .collect::<Vec<_>>();
        if updates.is_empty() {
            return (0, Vec::new());
        }

        let mut ranges = Vec::new();
        let mut moved = 0usize;
        for drawable in self.model_drawables.clone() {
            let start = drawable.vertex_base as usize;
            let end = drawable.vertex_base.saturating_add(drawable.vertex_count) as usize;
            let applied_updates = updates
                .iter()
                .filter(|(thing_index, _, _)| *thing_index == drawable.thing_index)
                .copied()
                .collect::<Vec<_>>();
            if applied_updates.is_empty() {
                continue;
            }
            {
                let Some(vertices) = self.model_vertices.get_mut(start..end) else {
                    continue;
                };
                for (_, pivot, rotation_degrees) in &applied_updates {
                    for vertex in vertices.iter_mut() {
                        vertex.position =
                            rotate_point_around_pivot(vertex.position, *pivot, *rotation_degrees);
                        vertex.normal = rotate_model_vector(vertex.normal, Some(*rotation_degrees));
                    }
                }
            }
            for (_, pivot, rotation_degrees) in applied_updates {
                self.rotate_model_drawable_origin(drawable.drawable_index, pivot, rotation_degrees);
                self.rotate_model_animation_origin(
                    drawable.drawable_index,
                    pivot,
                    rotation_degrees,
                );
            }
            ranges.push((start, end));
            self.recompute_model_draw_bounds(drawable.drawable_index);
            moved = moved.saturating_add(1);
        }

        if ranges.is_empty() {
            return (0, Vec::new());
        }
        rotate_owned_dynamic_lights(&mut self.blueprint.model_lights, &updates);
        let moved_shadow_lights =
            rotate_owned_dynamic_lights(&mut self.blueprint.shadow_lights, &updates);
        rotate_owned_dynamic_lights(&mut self.blueprint.world_dynamic_lights, &updates);
        if moved_shadow_lights != 0 {
            self.reproject_world_shadowblobs_for_things(&[], light_styles, true);
        }
        let rotated_things = updates
            .iter()
            .map(|(thing_index, _, _)| *thing_index)
            .collect::<BTreeSet<_>>();
        let silhouette_sync_things = if moved_shadow_lights != 0 {
            self.silhouette_shadows
                .iter()
                .map(|shadow| shadow.thing_index)
                .collect::<BTreeSet<_>>()
        } else {
            rotated_things.clone()
        };
        let (changed_silhouette_slots, mut silhouette_masks_to_rerasterize) =
            self.sync_silhouette_shadow_sources_from_rough_for_things(&silhouette_sync_things);
        silhouette_masks_to_rerasterize.extend(
            self.silhouette_shadows
                .iter()
                .enumerate()
                .filter_map(|(index, shadow)| {
                    (shadow.alpha > 0.0 && rotated_things.contains(&shadow.thing_index))
                        .then_some(index)
                }),
        );
        silhouette_masks_to_rerasterize.sort_unstable();
        silhouette_masks_to_rerasterize.dedup();
        self.rerasterize_silhouette_shadow_masks_for_indices(
            queue,
            &silhouette_masks_to_rerasterize,
        );
        let Some(model_vertex_buffer) = self.buffers.model_vertex.as_ref() else {
            return (0, Vec::new());
        };
        write_model_vertex_ranges(
            queue,
            model_vertex_buffer,
            &self.model_vertices,
            &mut ranges,
        );
        (moved, changed_silhouette_slots)
    }

    pub(crate) fn translate_model_drawable_origin(
        &mut self,
        drawable_index: usize,
        delta: glam::Vec3,
    ) {
        let Some(drawable) = self
            .model_drawables
            .iter_mut()
            .find(|drawable| drawable.drawable_index == drawable_index)
        else {
            return;
        };
        if let Some(position) = drawable.frame_position {
            drawable.frame_position = Some((glam::Vec3::from_array(position) + delta).to_array());
        }
    }

    pub(crate) fn rotate_model_drawable_origin(
        &mut self,
        drawable_index: usize,
        pivot: [f32; 3],
        rotation_degrees: [f32; 3],
    ) {
        let Some(drawable) = self
            .model_drawables
            .iter_mut()
            .find(|drawable| drawable.drawable_index == drawable_index)
        else {
            return;
        };
        if let Some(position) = drawable.frame_position {
            drawable.frame_position =
                Some(rotate_point_around_pivot(position, pivot, rotation_degrees));
        }
        if let Some(aux) = drawable.frame_aux_vector {
            drawable.frame_aux_vector = Some(re_scene::thing_orientation_after_rotation(
                aux,
                rotation_degrees,
            ));
        }
    }
}
