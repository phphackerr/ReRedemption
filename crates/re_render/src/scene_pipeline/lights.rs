//! Dynamic lights, light styles, lens flares, twinkles and walk-target markers.

use super::*;

pub(crate) const MAX_WORLD_DYNALIGHTS: usize = 32;

pub(crate) const MAX_WORLD_LIGHTBLOB_DRAWS: usize = 1024;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct SceneWorldDynamicLightUniform {
    pub(crate) position_radius: [f32; 4],
    pub(crate) color_intensity: [f32; 4],
    pub(crate) params: [f32; 4],
}

pub(crate) fn model_light_scale_for_draw_item(item: &SceneDrawItem) -> f32 {
    if item.fully_lit && pipeline_uses_model_lighting(item.pipeline) {
        0.0
    } else {
        1.0
    }
}

pub(crate) fn pipeline_uses_model_lighting(pipeline: RenderPipelineKind) -> bool {
    matches!(
        pipeline,
        RenderPipelineKind::Model
            | RenderPipelineKind::ModelAdditive
            | RenderPipelineKind::ModelSubtractive
            | RenderPipelineKind::ModelModulate
            | RenderPipelineKind::ModelModPlusDest
            | RenderPipelineKind::ModelSaturateDecal
    )
}

pub(crate) fn pipeline_samples_lightmap(pipeline: RenderPipelineKind) -> bool {
    matches!(
        pipeline,
        RenderPipelineKind::WorldLightmapModulate | RenderPipelineKind::WorldLightmapAdditive
    )
}

/// The lights as the shader takes them, each in its own place. One too weak to show for the
/// moment is left dark there.
pub(crate) fn world_dynamic_light_uniforms(
    lights: &[WorldDynamicLightUpload],
    light_styles: &re_scene::LightStyleRuntime,
) -> ([SceneWorldDynamicLightUniform; MAX_WORLD_DYNALIGHTS], usize) {
    let mut uniforms = [SceneWorldDynamicLightUniform::default(); MAX_WORLD_DYNALIGHTS];
    for (uniform, light) in uniforms.iter_mut().zip(lights) {
        let style_value = world_lightblob_style_value(light.style_id, light_styles);
        let current_intensity = light.intensity * style_value;
        let projected_radius = current_intensity - WORLD_DYNALIGHT_BLOB_THRESHOLD;
        if !projected_radius.is_finite() || projected_radius <= 0.0 {
            continue;
        }
        *uniform = SceneWorldDynamicLightUniform {
            position_radius: [
                light.position[0],
                light.position[1],
                light.position[2],
                projected_radius,
            ],
            color_intensity: [
                light.color_rgb[0].clamp(0.0, 1.0),
                light.color_rgb[1].clamp(0.0, 1.0),
                light.color_rgb[2].clamp(0.0, 1.0),
                current_intensity,
            ],
            params: [light.style_id as f32, light.light_type as f32, 0.0, 0.0],
        };
    }
    (uniforms, lights.len().min(MAX_WORLD_DYNALIGHTS))
}

impl SceneRenderPipeline {
    /// Sets the lights that things at play give off, in place of the last ones.
    pub fn set_thing_lights(&mut self, device: &wgpu::Device, lights: &[WorldDynamicLightUpload]) {
        let topology = &self.resources.blueprint.sector_topology;
        let mut lights = lights.to_vec();
        for light in &mut lights {
            light.sector_index = re_scene::containing_sector_index(topology, light.position, None);
        }
        if !self.resources.set_thing_lights(&lights) {
            return;
        }
        self.thing_lights_changed = true;

        lights.retain(|light| light.intensity > WORLD_DYNALIGHT_BLOB_THRESHOLD);
        if lights.len() > MAX_WORLD_DYNALIGHTS {
            let eye = glam::Vec3::from_array(self.current_camera_position.unwrap_or_default());
            let distance = |light: &WorldDynamicLightUpload| {
                eye.distance_squared(glam::Vec3::from_array(light.position))
            };
            lights.sort_by(|left, right| distance(left).total_cmp(&distance(right)));
            lights.truncate(MAX_WORLD_DYNALIGHTS);
        }
        self.world_lightblobs.clear();
        let receivers = self.resources.blueprint.world_lightblob_receivers.clone();
        'lights: for (slot, light) in lights.iter().enumerate() {
            let position = glam::Vec3::from_array(light.position);
            let reach = light.intensity - WORLD_DYNALIGHT_BLOB_THRESHOLD;
            // Light goes through doorways, not through walls.
            let sectors = light.sector_index.map(|sector| {
                sectors_in_reach(
                    &self.resources.blueprint.sector_topology,
                    sector,
                    position,
                    reach,
                )
            });
            for (index, receiver) in receivers.iter().enumerate() {
                let hidden = sectors
                    .as_ref()
                    .is_some_and(|sectors| !sectors.contains(&receiver.sector_index));
                if hidden || !surface_in_reach(&receiver.outline, receiver.plane, position, reach) {
                    continue;
                }
                if self.world_lightblobs.len() >= MAX_WORLD_LIGHTBLOB_DRAWS {
                    break 'lights;
                }
                self.world_lightblobs.push((index, slot as u32));
            }
        }
        let first_lit = self
            .world_lightblobs
            .iter()
            .map(|&(receiver, _)| receiver)
            .filter(|receiver| !self.world_lightblob_bind_groups.contains_key(receiver))
            .collect::<BTreeSet<_>>();
        self.world_lightblob_bind_groups
            .extend(create_world_lightblob_bind_groups(
                device,
                &self.material_bind_group_layout,
                &self.fallback_view,
                &self.resources,
                &first_lit.into_iter().collect::<Vec<_>>(),
            ));
        self.resources.blueprint.world_dynamic_lights = lights;
    }

    /// How many surfaces the lights of things fall on.
    pub fn lit_surface_count(&self) -> usize {
        self.world_lightblobs.len()
    }

    pub fn relight_model_drawables_by_thing_sectors(
        &mut self,
        queue: &wgpu::Queue,
        updates: &[(usize, Option<u32>)],
    ) -> usize {
        let (relit, changed_rough_casters, changed_silhouette_slots) = self
            .resources
            .relight_model_drawables_by_thing_sectors(queue, updates, &self.light_styles);
        if changed_rough_casters != 0 {
            self.update_world_shadowblob_bind_groups(queue);
        }
        if !changed_silhouette_slots.is_empty() {
            self.update_silhouette_shadow_receiver_bind_groups_for_indices(
                queue,
                &changed_silhouette_slots,
            );
        }
        relit
    }

    pub fn dynamic_lights_enabled(&self) -> bool {
        !self.disable_dynamic_lights
    }
    pub fn set_dynamic_lights_enabled(&mut self, on: bool) {
        self.disable_dynamic_lights = !on;
    }
    pub(crate) fn world_dynamic_light_uniforms(
        &self,
    ) -> ([SceneWorldDynamicLightUniform; MAX_WORLD_DYNALIGHTS], usize) {
        world_dynamic_light_uniforms(
            if self.disable_dynamic_lights {
                &[]
            } else {
                &self.resources.blueprint.world_dynamic_lights
            },
            &self.light_styles,
        )
    }
}
