//! Dynamic lights, light styles, lens flares, twinkles and walk-target markers.

use super::*;

#[derive(Debug)]
pub struct GpuLightmapTexture {
    pub name: String,
    pub lightmap_index: u32,
    pub width: u32,
    pub height: u32,
    pub rgba_byte_len: usize,
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GpuWorldLightStyleVertex {
    pub vertex_index: u32,
    pub base_color_rgba: [f32; 4],
    pub contributions: Vec<ModelLightStyleContributionUpload>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GpuModelLightStyleVertex {
    pub vertex_index: u32,
    pub drawable_index: Option<usize>,
    pub base_color_rgba: [f32; 4],
    pub contributions: Vec<ModelLightStyleContributionUpload>,
}

pub(crate) const MAX_THING_LIGHTS: usize = 8;

pub(crate) fn strongest_model_light_indices(
    lights: &[WorldDynamicLightUpload],
    position: glam::Vec3,
    model_radius: f32,
    sector_index: Option<u32>,
    light_styles: &re_scene::LightStyleRuntime,
) -> ([usize; MAX_THING_LIGHTS], usize) {
    let mut indices = [usize::MAX; MAX_THING_LIGHTS];
    let mut strengths = [f32::NEG_INFINITY; MAX_THING_LIGHTS];
    let mut count = 0usize;
    for (light_index, light) in lights.iter().enumerate() {
        if !re_scene::level_light_reaches_sector(
            light.thing_index,
            light.sector_index,
            sector_index,
        ) {
            continue;
        }
        let Some(strength) =
            model_light_selection_strength(light, position, model_radius, light_styles)
        else {
            continue;
        };
        let insert_at = (0..count)
            .find(|index| strength > strengths[*index])
            .unwrap_or(count);
        if insert_at >= MAX_THING_LIGHTS {
            continue;
        }
        let new_count = (count + 1).min(MAX_THING_LIGHTS);
        for index in (insert_at + 1..new_count).rev() {
            strengths[index] = strengths[index - 1];
            indices[index] = indices[index - 1];
        }
        strengths[insert_at] = strength;
        indices[insert_at] = light_index;
        count = new_count;
    }
    (indices, count)
}

pub(crate) fn model_light_selection_strength(
    light: &WorldDynamicLightUpload,
    position: glam::Vec3,
    model_radius: f32,
    light_styles: &re_scene::LightStyleRuntime,
) -> Option<f32> {
    let style = if matches!(light.style_id, 1..=9) {
        light_styles.value(light.style_id)
    } else {
        1.0
    };
    let intensity = light.intensity * style;
    if !intensity.is_finite() || intensity <= 0.0 {
        return None;
    }
    if light.light_type == 2 {
        return Some(intensity);
    }
    let distance = (glam::Vec3::from_array(light.position) - position).length();
    if !distance.is_finite() {
        return None;
    }
    let effective_distance = distance - model_radius.max(0.0);
    let strength = match light.light_type {
        1 => {
            if effective_distance > light.radius {
                return None;
            }
            let to_model = if distance > 0.000001 {
                (position - glam::Vec3::from_array(light.position)) / distance
            } else {
                glam::Vec3::ZERO
            };
            let cone_factor = to_model.dot(glam::Vec3::from_array(light.direction));
            if cone_factor < light.cone_dot {
                return None;
            }
            (intensity - effective_distance * light.attenuation) * cone_factor
        }
        3 => {
            if effective_distance > light.radius {
                return None;
            }
            let attenuation = light.attenuation.max(0.000001);
            let distance_sq = effective_distance * effective_distance;
            if distance_sq <= 0.000001 {
                intensity / attenuation.max(0.000001)
            } else {
                intensity / (distance_sq * attenuation)
            }
        }
        _ => intensity - effective_distance * light.attenuation,
    };
    (strength > 0.0).then_some(strength)
}

pub(crate) fn relight_model_vertices(
    vertices: &mut [ModelUploadVertex],
    info: &GpuModelDrawableInfo,
    ambient: [f32; 3],
    lights: &[WorldDynamicLightUpload],
    light_styles: &re_scene::LightStyleRuntime,
) {
    if vertices.is_empty() || info.has_prelit_colors {
        return;
    }
    let global_direction = glam::Vec3::from_array(info.global_light_direction)
        .try_normalize()
        .unwrap_or(glam::Vec3::NEG_Z);
    let global_rgb = glam::Vec3::from_array(info.global_light_rgb);
    let (model_center, model_radius) = model_center_and_radius(vertices);
    // At most eight strongest thing lights are kept. Re-evaluate the
    // selection from the current transformed geometry so scale, movement, and
    // animation all use the same frame-local lighting contract.
    let (selected_light_indices, selected_light_count) = strongest_model_light_indices(
        lights,
        model_center,
        model_radius,
        info.sector_index,
        light_styles,
    );
    for vertex in vertices.iter_mut() {
        let normal = glam::Vec3::from_array(vertex.normal)
            .try_normalize()
            .unwrap_or(glam::Vec3::Z);
        let position = glam::Vec3::from_array(vertex.position);
        let global_diffuse = normal.dot(-global_direction).max(0.0) * info.global_light_intensity;
        let global_style = if matches!(info.global_light_style_id, 1..=9) {
            light_styles.value(info.global_light_style_id)
        } else {
            1.0
        };
        let mut rgb = glam::Vec3::from_array(ambient) + global_rgb * global_diffuse * global_style;
        for &light_index in &selected_light_indices[..selected_light_count] {
            let light = &lights[light_index];
            let style = if matches!(light.style_id, 1..=9) {
                light_styles.value(light.style_id)
            } else {
                1.0
            };
            let Some(game_strength) = re_scene::upload::model_light_vertex_strength(
                position,
                normal,
                light.position,
                light.direction,
                light.intensity * style,
                light.radius,
                light.attenuation,
                light.light_type,
                light.cone_dot,
            ) else {
                continue;
            };
            rgb += glam::Vec3::from_array(light.color_rgb)
                * game_strength
                * re_scene::upload::MODEL_LIGHT_SCALE;
        }
        let rgb = re_scene::upload::saturate_model_light(rgb);
        vertex.color_rgba[0] = rgb.x;
        vertex.color_rgba[1] = rgb.y;
        vertex.color_rgba[2] = rgb.z;
    }
}

pub(crate) fn translate_owned_dynamic_lights(
    lights: &mut [WorldDynamicLightUpload],
    deltas: &BTreeMap<usize, glam::Vec3>,
) -> usize {
    let mut moved = 0usize;
    for light in lights {
        if light.thing_index == usize::MAX {
            continue;
        }
        let Some(delta) = deltas.get(&light.thing_index).copied() else {
            continue;
        };
        let position = glam::Vec3::from_array(light.position) + delta;
        if !position.is_finite() {
            continue;
        }
        light.position = position.to_array();
        moved = moved.saturating_add(1);
    }
    moved
}

/// Moves lights carried by things: each move names the carrying thing, where its light was and
/// where it is now. Returns how many lights moved.
pub(crate) fn move_carried_dynamic_lights(
    lights: &mut [WorldDynamicLightUpload],
    moves: &[(usize, [f32; 3], [f32; 3])],
) -> usize {
    let mut moved = 0usize;
    for light in lights {
        if light.thing_index == usize::MAX {
            continue;
        }
        let Some((_, _, to)) = moves.iter().find(|(thing_index, from, _)| {
            *thing_index == light.thing_index
                && glam::Vec3::from_array(*from).distance(glam::Vec3::from_array(light.position))
                    < 0.01
        }) else {
            continue;
        };
        if !glam::Vec3::from_array(*to).is_finite() {
            continue;
        }
        light.position = *to;
        moved = moved.saturating_add(1);
    }
    moved
}

pub(crate) fn rotate_owned_dynamic_lights(
    lights: &mut [WorldDynamicLightUpload],
    updates: &[(usize, [f32; 3], [f32; 3])],
) -> usize {
    let mut moved = 0usize;
    for light in lights {
        if light.thing_index == usize::MAX {
            continue;
        }
        for (thing_index, pivot, rotation_degrees) in updates.iter().copied() {
            if light.thing_index != thing_index {
                continue;
            }
            let position = rotate_point_around_pivot(light.position, pivot, rotation_degrees);
            let direction = rotate_model_vector(light.direction, Some(rotation_degrees));
            if !glam::Vec3::from_array(position).is_finite()
                || !glam::Vec3::from_array(direction).is_finite()
            {
                continue;
            }
            light.position = position;
            light.direction = direction;
            moved = moved.saturating_add(1);
        }
    }
    moved
}

pub fn validate_lightmap_payloads(upload: &RenderSceneUpload) -> Result<(), GpuUploadError> {
    let Some(world) = &upload.world else {
        return Ok(());
    };
    for lightmap in &world.lightmaps {
        let expected_bytes = usize::from(lightmap.width) * usize::from(lightmap.height) * 4;
        if lightmap.rgba_pixels.len() != expected_bytes || lightmap.rgba_byte_len != expected_bytes
        {
            return Err(GpuUploadError::LightmapPayloadSizeMismatch {
                name: format!("{}:lightmap:{}", world.level_name, lightmap.lightmap_index),
                width: lightmap.width,
                height: lightmap.height,
                actual_bytes: lightmap.rgba_pixels.len(),
                expected_bytes,
            });
        }
    }
    Ok(())
}

impl GpuSceneStaticResources {
    pub fn relight_model_drawables_by_thing_sectors(
        &mut self,
        queue: &wgpu::Queue,
        updates: &[(usize, Option<u32>)],
        light_styles: &re_scene::LightStyleRuntime,
    ) -> (usize, usize, Vec<usize>) {
        if updates.is_empty() {
            return (0, 0, Vec::new());
        }
        let sectors = updates.iter().copied().collect::<BTreeMap<_, _>>();
        let migrated_lights =
            update_owned_shadow_light_sectors(&mut self.blueprint.shadow_lights, &sectors);
        let migrated_casters = update_shadow_caster_sectors(
            &mut self.blueprint.world_shadow_casters,
            &sectors,
            &self.blueprint.sector_topology,
        );
        let (changed_rough_casters, changed_silhouette_slots) =
            if migrated_lights != 0 || migrated_casters != 0 {
                self.reselect_rough_shadow_sources_for_current_active_sectors(queue, light_styles)
            } else {
                (0, Vec::new())
            };
        let Some(model_vertex_buffer) = self.buffers.model_vertex.as_ref() else {
            return (0, changed_rough_casters, changed_silhouette_slots);
        };
        let lights = &self.blueprint.model_lights;
        let mut ranges = Vec::new();
        let mut changed = 0usize;
        for drawable_index in 0..self.model_drawables.len() {
            let Some(sector_index) = sectors
                .get(&self.model_drawables[drawable_index].thing_index)
                .copied()
            else {
                continue;
            };
            if self.model_drawables[drawable_index].has_prelit_colors {
                continue;
            }
            self.model_drawables[drawable_index].sector_index = sector_index;
            let info = self.model_drawables[drawable_index].clone();
            let mut ambient = sector_index
                .and_then(|sector_index| {
                    self.sector_model_ambient
                        .iter()
                        .find(|sector| sector.sector_index == sector_index)
                        .map(|sector| sector.ambient_rgb)
                })
                .unwrap_or(self.default_model_ambient_rgb);
            if matches!(info.thing_type, Some(1 | 5 | 6)) {
                let minimum = 100.0 / 255.0;
                for component in &mut ambient {
                    *component = (*component).max(minimum);
                }
            }
            let start = info.vertex_base as usize;
            let end = info.vertex_base.saturating_add(info.vertex_count) as usize;
            let Some(vertices) = self.model_vertices.get_mut(start..end) else {
                continue;
            };
            relight_model_vertices(vertices, &info, ambient, lights, light_styles);
            self.model_drawables[drawable_index].ambient_rgb = ambient;
            ranges.push((start, end));
            changed = changed.saturating_add(1);
        }
        if !ranges.is_empty() {
            write_model_vertex_ranges(
                queue,
                model_vertex_buffer,
                &self.model_vertices,
                &mut ranges,
            );
        }
        (changed, changed_rough_casters, changed_silhouette_slots)
    }

    pub fn update_model_light_styles(
        &mut self,
        queue: &wgpu::Queue,
        light_styles: &re_scene::LightStyleRuntime,
        active_model_drawables: Option<&BTreeSet<usize>>,
    ) -> bool {
        if self.world_light_style_vertices.is_empty() && self.model_light_style_vertices.is_empty()
        {
            return false;
        }
        let mut updated = false;

        if let Some(world_vertex_buffer) = self.buffers.world_vertex.as_ref() {
            for animated in &self.world_light_style_vertices {
                let Some(vertex) = self.world_vertices.get_mut(animated.vertex_index as usize)
                else {
                    continue;
                };
                let mut rgb = glam::Vec3::from_array([
                    animated.base_color_rgba[0],
                    animated.base_color_rgba[1],
                    animated.base_color_rgba[2],
                ]);
                for contribution in &animated.contributions {
                    rgb += glam::Vec3::from_array(contribution.color_rgb)
                        * light_styles.value(contribution.style_id);
                }
                rgb = rgb.clamp(glam::Vec3::ZERO, glam::Vec3::ONE);
                vertex.color_rgba = [
                    rgb.x,
                    rgb.y,
                    rgb.z,
                    animated.base_color_rgba[3].clamp(0.0, 1.0),
                ];
            }
            let mut ranges = self
                .world_light_style_vertices
                .iter()
                .map(|animated| animated.vertex_index as usize)
                .map(|index| (index, index.saturating_add(1)))
                .collect::<Vec<_>>();
            write_world_vertex_ranges(
                queue,
                world_vertex_buffer,
                &self.world_vertices,
                &mut ranges,
            );
            updated = true;
        }

        if let Some(model_vertex_buffer) = self.buffers.model_vertex.as_ref() {
            let mut ranges = Vec::new();
            for animated in &self.model_light_style_vertices {
                if let (Some(active), Some(drawable_index)) =
                    (active_model_drawables, animated.drawable_index)
                    && !active.contains(&drawable_index)
                {
                    continue;
                }
                let Some(vertex) = self.model_vertices.get_mut(animated.vertex_index as usize)
                else {
                    continue;
                };
                let mut rgb = glam::Vec3::from_array([
                    animated.base_color_rgba[0],
                    animated.base_color_rgba[1],
                    animated.base_color_rgba[2],
                ]);
                for contribution in &animated.contributions {
                    rgb += glam::Vec3::from_array(contribution.color_rgb)
                        * light_styles.value(contribution.style_id);
                }
                let rgb = re_scene::upload::saturate_model_light(rgb);
                vertex.color_rgba = [
                    rgb.x,
                    rgb.y,
                    rgb.z,
                    animated.base_color_rgba[3].clamp(0.0, 1.0),
                ];
                let index = animated.vertex_index as usize;
                ranges.push((index, index.saturating_add(1)));
            }
            if !ranges.is_empty() {
                write_model_vertex_ranges(
                    queue,
                    model_vertex_buffer,
                    &self.model_vertices,
                    &mut ranges,
                );
                updated = true;
            }
        }

        updated
    }
}
