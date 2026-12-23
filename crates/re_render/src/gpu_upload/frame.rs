//! Per-frame orchestration.

use super::*;

#[derive(Debug)]
pub struct GpuSceneStaticResources {
    pub blueprint: SceneResourceBlueprint,
    pub buffers: GpuSceneBuffers,
    pub lightmaps: Vec<GpuLightmapTexture>,
    pub bitmaps: Vec<GpuBitmapTexture>,
    pub world_index_count: u32,
    pub default_model_ambient_rgb: [f32; 3],
    pub sector_model_ambient: Vec<SectorModelAmbientUpload>,
    pub world_vertices: Vec<WorldUploadVertex>,
    pub world_indices: Vec<u32>,
    pub model_vertices: Vec<ModelUploadVertex>,
    /// How many of them, from the first on, are the sky's.
    pub sky_vertex_count: usize,
    pub model_indices: Vec<u32>,
    pub silhouette_shadows: Vec<SilhouetteShadowUpload>,
    pub silhouette_shadow_masks: Vec<GpuSilhouetteShadowMask>,
    pub active_silhouette_shadow_indices: Vec<usize>,
    pub max_thing_shadows: usize,
    pub silhouette_shadow_receiver_ranges: Vec<Vec<(u32, u32)>>,
    /// The shadow receivers of each sector, by index.
    pub(crate) shadow_receivers_by_sector: Vec<Vec<u32>>,
    /// Whether the picture of each full shadow shows its model as it was before.
    pub(crate) silhouette_shadows_outdated: Vec<bool>,
    /// The parts of models, by drawable and batch, that are put away and cast no shadow.
    pub parts_without_shadow: BTreeSet<(usize, u32)>,
    pub(crate) silhouette_shadow_drawings: Vec<SilhouetteShadowDrawing>,
    /// Whether each full shadow has moved since it was seen what it falls on.
    pub(crate) silhouette_receivers_outdated: Vec<bool>,
    /// The things whose round shadows are not where they should be.
    pub(crate) outdated_shadowblob_things: BTreeSet<usize>,
    pub(crate) model_animation_scratch: AnimationScratch,
    /// One for each model posed at the same time.
    pub(crate) model_animation_scratches: Vec<AnimationScratch>,
    pub model_light_style_vertices: Vec<GpuModelLightStyleVertex>,
    /// The models lit by the light of things last time, by their place in `model_drawables`.
    pub(crate) thing_lit_drawables: BTreeSet<usize>,
    pub model_drawables: Vec<GpuModelDrawableInfo>,
    pub model_lod_surfaces: Vec<GpuModelLodSurface>,
    pub model_animation_drawables: Vec<GpuModelAnimationDrawable>,
    pub(crate) model_lipsync_samples: BTreeMap<u32, ModelLipsyncSample>,
    pub(crate) active_shadow_sectors: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GpuModelLodSurface {
    pub drawable_index: usize,
    pub batch_index: u32,
    pub first_index: u32,
    pub original_indices: Vec<u32>,
    pub first_vertex: u32,
    pub vertex_count: u32,
    pub min_vertex_count: u32,
    pub collapse_indices: Vec<u16>,
    pub current_vertex_count: u32,
    pub current_index_count: u32,
}

pub(crate) fn model_lod_factor(
    camera_depth: f32,
    scale: f32,
    min_distance: f32,
    min_factor: f32,
    max_factor: f32,
) -> f32 {
    let raw = (camera_depth - min_distance) * scale;
    let factor = if raw < 0.0 { 1.0 } else { 1.0 / (raw + 1.0) };
    if factor < min_factor {
        min_factor
    } else if max_factor < factor {
        max_factor
    } else {
        factor
    }
}

pub(crate) fn collapse_model_lod_surface_indices(
    source_indices: &[u32],
    first_vertex: u32,
    target_vertex_count: u32,
    collapse_indices: &[u16],
) -> Vec<u32> {
    let mut collapsed = Vec::with_capacity(source_indices.len());
    for triangle in source_indices.chunks_exact(3) {
        let mut remapped = [0u32; 3];
        for (slot, &index) in triangle.iter().enumerate() {
            let Some(mut local) = index.checked_sub(first_vertex) else {
                return collapsed;
            };
            let mut guard = 0usize;
            while local >= target_vertex_count {
                let Some(&next) = collapse_indices.get(local as usize) else {
                    return collapsed;
                };
                local = u32::from(next);
                guard += 1;
                if guard > collapse_indices.len() {
                    return collapsed;
                }
            }
            remapped[slot] = first_vertex.saturating_add(local);
        }
        if remapped[0] == remapped[1] || remapped[1] == remapped[2] || remapped[2] == remapped[0] {
            break;
        }
        collapsed.extend_from_slice(&remapped);
    }
    collapsed
}

pub(crate) fn model_center_and_radius(vertices: &[ModelUploadVertex]) -> (glam::Vec3, f32) {
    if vertices.is_empty() {
        return (glam::Vec3::ZERO, 0.0);
    }
    let center = vertices
        .iter()
        .map(|vertex| glam::Vec3::from_array(vertex.position))
        .sum::<glam::Vec3>()
        / vertices.len() as f32;
    let radius = vertices
        .iter()
        .map(|vertex| glam::Vec3::from_array(vertex.position).distance(center))
        .fold(0.0f32, f32::max);
    (center, radius)
}

pub(crate) fn cross_2d(left: glam::Vec2, right: glam::Vec2) -> f32 {
    left.x * right.y - left.y * right.x
}

pub(crate) fn scale_vec3(value: [f32; 3], scale: f32) -> [f32; 3] {
    [value[0] * scale, value[1] * scale, value[2] * scale]
}

pub(crate) fn normalize_vec3_or_zero(value: [f32; 3]) -> [f32; 3] {
    let length_sq = value[0] * value[0] + value[1] * value[1] + value[2] * value[2];
    if length_sq <= 0.0 || !length_sq.is_finite() {
        return [0.0; 3];
    }
    scale_vec3(value, 1.0 / length_sq.sqrt())
}

pub(crate) fn clamp_model_scale(scale: [f32; 3]) -> [f32; 3] {
    scale.map(|value| {
        if value.is_finite() {
            value.clamp(0.01, 50.0)
        } else {
            1.0
        }
    })
}

pub(crate) fn scaled_model_normal(normal: [f32; 3], scale: [f32; 3]) -> [f32; 3] {
    let scale = clamp_model_scale(scale);
    normalize_vec3_or_zero([
        normal[0] / scale[0],
        normal[1] / scale[1],
        normal[2] / scale[2],
    ])
}

pub(crate) fn scale_world_model_vertices_in_place(
    vertices: &mut [ModelUploadVertex],
    origin: [f32; 3],
    rotation_degrees: Option<[f32; 3]>,
    ratio: [f32; 3],
) {
    let origin = glam::Vec3::from_array(origin);
    let ratio = ratio.map(|value| {
        if value.is_finite() && value > 0.0 {
            value
        } else {
            1.0
        }
    });
    for vertex in vertices {
        let relative = glam::Vec3::from_array(vertex.position) - origin;
        let local_position = inverse_rotate_model_vector(relative.to_array(), rotation_degrees);
        let scaled_local = multiply_model_vec3(local_position, ratio);
        vertex.position = (origin
            + glam::Vec3::from_array(rotate_model_vector(scaled_local, rotation_degrees)))
        .to_array();

        let local_normal = inverse_rotate_model_vector(vertex.normal, rotation_degrees);
        vertex.normal =
            rotate_model_vector(scaled_model_normal(local_normal, ratio), rotation_degrees);
    }
}

pub(crate) fn rotate_point_around_pivot(
    point: [f32; 3],
    pivot: [f32; 3],
    rotation_degrees: [f32; 3],
) -> [f32; 3] {
    let relative = [
        point[0] - pivot[0],
        point[1] - pivot[1],
        point[2] - pivot[2],
    ];
    let rotated = rotate_model_vector(relative, Some(rotation_degrees));
    [
        rotated[0] + pivot[0],
        rotated[1] + pivot[1],
        rotated[2] + pivot[2],
    ]
}

pub(crate) fn inverse_rotate_model_vector(
    vector: [f32; 3],
    rotation_degrees: Option<[f32; 3]>,
) -> [f32; 3] {
    let Some(rotation_degrees) = rotation_degrees else {
        return vector;
    };
    if !rotation_degrees.iter().all(|value| value.is_finite()) {
        return vector;
    }
    re_scene::thing_inverse_transform_vector_for_orientation(rotation_degrees, vector)
        .unwrap_or(vector)
}

pub(crate) fn downsample_rgba_box(
    source: &[u8],
    source_width: u32,
    source_height: u32,
    dest_width: u32,
    dest_height: u32,
) -> Vec<u8> {
    let mut dest = vec![0u8; dest_width as usize * dest_height as usize * 4];
    for y in 0..dest_height {
        for x in 0..dest_width {
            let sx = (x * 2).min(source_width - 1);
            let sy = (y * 2).min(source_height - 1);
            let samples = [
                (sx, sy),
                ((sx + 1).min(source_width - 1), sy),
                (sx, (sy + 1).min(source_height - 1)),
                (
                    (sx + 1).min(source_width - 1),
                    (sy + 1).min(source_height - 1),
                ),
            ];
            let mut rgba = [0u32; 4];
            for (sample_x, sample_y) in samples {
                let offset = ((sample_y * source_width + sample_x) * 4) as usize;
                rgba[0] += u32::from(source[offset]);
                rgba[1] += u32::from(source[offset + 1]);
                rgba[2] += u32::from(source[offset + 2]);
                rgba[3] += u32::from(source[offset + 3]);
            }
            let offset = ((y * dest_width + x) * 4) as usize;
            dest[offset] = ((rgba[0] + 2) / 4) as u8;
            dest[offset + 1] = ((rgba[1] + 2) / 4) as u8;
            dest[offset + 2] = ((rgba[2] + 2) / 4) as u8;
            dest[offset + 3] = ((rgba[3] + 2) / 4) as u8;
        }
    }
    dest
}

impl GpuSceneStaticResources {
    /// Leaves a model `factor` of the vertices it can do without. Returns the batches that
    /// changed, each with the number of indices it draws now.
    pub(crate) fn set_drawable_detail(
        &mut self,
        queue: &crate::FrameQueue,
        drawable_index: usize,
        factor: f32,
    ) -> Vec<(usize, u32, u32)> {
        let Some(model_index_buffer) = self.buffers.model_index.as_ref() else {
            return Vec::new();
        };
        let mut changed = Vec::new();
        for surface_index in 0..self.model_lod_surfaces.len() {
            if self.model_lod_surfaces[surface_index].drawable_index != drawable_index {
                continue;
            }
            let target_vertex_count = model_lod_vertex_count(
                self.model_lod_surfaces[surface_index].min_vertex_count,
                self.model_lod_surfaces[surface_index].vertex_count,
                factor,
            );
            if target_vertex_count == self.model_lod_surfaces[surface_index].current_vertex_count {
                continue;
            }
            let collapsed = collapse_model_lod_surface_indices(
                &self.model_lod_surfaces[surface_index].original_indices,
                self.model_lod_surfaces[surface_index].first_vertex,
                target_vertex_count,
                &self.model_lod_surfaces[surface_index].collapse_indices,
            );
            let first_index = self.model_lod_surfaces[surface_index].first_index as usize;
            if first_index <= self.model_indices.len()
                && collapsed.len() <= self.model_indices.len().saturating_sub(first_index)
            {
                self.model_indices[first_index..first_index + collapsed.len()]
                    .copy_from_slice(&collapsed);
                if !collapsed.is_empty() {
                    queue.write_buffer(
                        model_index_buffer,
                        self.model_lod_surfaces[surface_index].first_index as u64 * 4,
                        bytemuck::cast_slice(&collapsed),
                    );
                }
            }
            self.model_lod_surfaces[surface_index].current_vertex_count = target_vertex_count;
            self.model_lod_surfaces[surface_index].current_index_count = collapsed.len() as u32;
            changed.push((
                drawable_index,
                self.model_lod_surfaces[surface_index].batch_index,
                collapsed.len() as u32,
            ));
        }
        if !changed.is_empty() {
            for (shadow, outdated) in self
                .silhouette_shadows
                .iter()
                .zip(&mut self.silhouette_shadows_outdated)
            {
                let mut sources = shadow.source_ranges.iter();
                *outdated |= sources.any(|source| source.drawable_index == drawable_index);
            }
        }
        changed
    }

    pub fn update_model_lod_for_camera(
        &mut self,
        queue: &crate::FrameQueue,
        camera_eye: [f32; 3],
        camera_forward: [f32; 3],
        visual: &SceneVisualUpload,
    ) -> Vec<(usize, u32, u32)> {
        let mut changed = Vec::new();
        for drawable_index in 0..self.model_drawables.len() {
            let Some(origin) = self.model_drawables[drawable_index].frame_position else {
                continue;
            };
            let depth = (origin[0] - camera_eye[0]) * camera_forward[0]
                + (origin[1] - camera_eye[1]) * camera_forward[1]
                + (origin[2] - camera_eye[2]) * camera_forward[2];
            if !depth.is_finite() {
                continue;
            }
            if self.model_drawables[drawable_index]
                .lod_last_camera_depth
                .is_some_and(|previous| (depth - previous).abs() <= 10.0)
            {
                continue;
            }
            self.model_drawables[drawable_index].lod_last_camera_depth = Some(depth);
            let factor = model_lod_factor(
                depth,
                visual.model_lod_scale,
                visual.model_lod_min_distance,
                visual.model_lod_min,
                visual.model_lod_max,
            );
            changed.extend(self.set_drawable_detail(queue, drawable_index, factor));
        }
        changed
    }

    pub fn set_model_scale_for_thing_guid(
        &mut self,
        queue: &crate::FrameQueue,
        thing_guid: u32,
        scale: [f32; 3],
        animation_time_ms: u64,
        light_styles: &re_scene::LightStyleRuntime,
    ) -> usize {
        if self.buffers.model_vertex.is_none() {
            return 0;
        }
        let scale = clamp_model_scale(scale);
        let drawable_indices = self
            .model_drawables
            .iter()
            .enumerate()
            .filter_map(|(index, drawable)| (drawable.thing_guid == thing_guid).then_some(index))
            .collect::<Vec<_>>();
        if drawable_indices.is_empty() {
            return 0;
        }

        let mut ranges = Vec::new();
        let mut changed = 0usize;
        let mut changed_thing_indices = BTreeSet::new();
        for drawable_info_index in drawable_indices {
            let drawable = self.model_drawables[drawable_info_index].clone();
            let old_scale = clamp_model_scale(drawable.current_scale);
            if scale
                .iter()
                .zip(old_scale)
                .all(|(next, previous)| (*next - previous).abs() <= f32::EPSILON)
            {
                continue;
            }
            self.model_drawables[drawable_info_index].current_scale = scale;
            let start = drawable.vertex_base as usize;
            let end = drawable.vertex_base.saturating_add(drawable.vertex_count) as usize;
            let animation = self
                .model_animation_drawables
                .iter()
                .find(|animation| animation.drawable_index == Some(drawable.drawable_index))
                .cloned();
            let updated = if let Some(animation) = animation {
                apply_model_animation(
                    &mut self.model_vertices,
                    animation.vertex_base,
                    animation.vertex_count,
                    &animation.animation,
                    animation.local_animation_time_ms(animation_time_ms),
                    scale,
                    None,
                    animation.crossfade_at(animation_time_ms),
                    &mut self.model_animation_scratch,
                )
            } else if let Some(vertices) = self.model_vertices.get_mut(start..end) {
                let ratio = [
                    scale[0] / old_scale[0],
                    scale[1] / old_scale[1],
                    scale[2] / old_scale[2],
                ];
                scale_world_model_vertices_in_place(
                    vertices,
                    drawable.frame_position.unwrap_or([0.0; 3]),
                    drawable.frame_aux_vector,
                    ratio,
                );
                true
            } else {
                false
            };
            if !updated {
                continue;
            }
            ranges.push((start, end));
            self.recompute_model_draw_bounds(drawable.drawable_index);
            if !drawable.has_prelit_colors {
                let info = self.model_drawables[drawable_info_index].clone();
                if let Some(vertices) = self.model_vertices.get_mut(start..end) {
                    relight_model_vertices(
                        vertices,
                        &info,
                        info.ambient_rgb,
                        &self.blueprint.model_lights,
                        light_styles,
                    );
                }
            }
            changed_thing_indices.insert(drawable.thing_index);
            changed = changed.saturating_add(1);
        }
        if ranges.is_empty() {
            return 0;
        }
        let Some(model_vertex_buffer) = self.buffers.model_vertex.as_ref() else {
            return 0;
        };
        write_model_vertex_ranges(
            queue,
            model_vertex_buffer,
            &self.model_vertices,
            &mut ranges,
        );
        let shadow_indices = self
            .silhouette_shadows
            .iter()
            .enumerate()
            .filter_map(|(index, shadow)| {
                changed_thing_indices
                    .contains(&shadow.thing_index)
                    .then_some(index)
            })
            .collect::<Vec<_>>();
        self.outdate_silhouette_shadows(&shadow_indices);
        changed
    }

    pub(crate) fn translate_model_draw_bounds(&mut self, drawable_index: usize, delta: glam::Vec3) {
        for (draw_index, draw) in self.blueprint.draws.iter().enumerate() {
            if draw.drawable_index != Some(drawable_index) {
                continue;
            }
            let Some(Some(bounds)) = self.blueprint.draw_bounds.get_mut(draw_index) else {
                continue;
            };
            bounds.min = (glam::Vec3::from_array(bounds.min) + delta).to_array();
            bounds.max = (glam::Vec3::from_array(bounds.max) + delta).to_array();
        }
    }

    pub(crate) fn recompute_model_draw_bounds(&mut self, drawable_index: usize) {
        for (draw_index, draw) in self.blueprint.draws.iter().enumerate() {
            if draw.drawable_index != Some(drawable_index) || draw.vertex_count == 0 {
                continue;
            }
            let Ok(base_vertex) = usize::try_from(draw.base_vertex.max(0)) else {
                continue;
            };
            let start = base_vertex.saturating_add(draw.first_vertex as usize);
            let end = start.saturating_add(draw.vertex_count as usize);
            let Some(vertices) = self.model_vertices.get(start..end) else {
                continue;
            };
            let Some((min, max)) =
                model_vertex_slice_bounds(vertices.iter().map(|vertex| vertex.position), 24.0)
            else {
                continue;
            };
            if let Some(bounds) = self.blueprint.draw_bounds.get_mut(draw_index) {
                *bounds = Some(crate::DrawBounds { min, max });
            }
        }
    }
}
