//! Dynamic lights, light selection, lens flares, twinkles and walk-target markers.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorldUploadLightmapBinding {
    pub batch_index: u32,
    pub sector_index: u32,
    pub group_index: u32,
    pub lightmap_index: u32,
    pub value: u16,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorldLightStyleVertexUpload {
    pub vertex_index: u32,
    pub base_color_rgba: [f32; 4],
    pub contributions: Vec<ModelLightStyleContributionUpload>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelLightStyleVertexUpload {
    pub vertex_index: u32,
    pub base_color_rgba: [f32; 4],
    pub contributions: Vec<ModelLightStyleContributionUpload>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ModelLightStyleContributionUpload {
    pub style_id: u32,
    pub color_rgb: [f32; 3],
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WorldDynamicLightUpload {
    pub thing_index: usize,
    pub thing_guid: u32,
    pub sector_index: Option<u32>,
    pub position: [f32; 3],
    pub direction: [f32; 3],
    pub color_rgb: [f32; 3],
    pub intensity: f32,
    pub radius: f32,
    pub attenuation: f32,
    pub light_type: u32,
    pub cone_dot: f32,
    pub style_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightmapUploadDesc {
    pub lightmap_index: u32,
    pub width: u16,
    pub height: u16,
    pub rgba_byte_len: usize,
    pub rgba_pixels: Arc<[u8]>,
}

pub(crate) fn scene_world_dynamic_lights(
    plan: &crate::RenderScenePlan,
) -> Vec<crate::RenderLocalLightPlan> {
    let mut lights = Vec::new();
    for light in &plan.local_lights {
        if light.thing_guid != 0 || light.thing_index != usize::MAX {
            append_unique_world_light(&mut lights, light);
        }
    }
    for drawable in &plan.drawables {
        for light in &drawable.model_lighting.local_lights {
            if light.thing_guid != 0 || light.thing_index != usize::MAX {
                append_unique_world_light(&mut lights, light);
            }
        }
    }
    lights
}

/// How far each world light can move from where it starts: a light carried on an animated
/// torch stays within its bearer's reach, every other light stays put.
pub(crate) fn world_dynamic_light_reach(
    plan: &crate::RenderScenePlan,
    lights: &[WorldDynamicLightUpload],
) -> Vec<f32> {
    lights
        .iter()
        .map(|light| {
            if light.thing_index == usize::MAX
                || !plan.drawables.iter().any(|drawable| {
                    drawable.thing_index == light.thing_index
                        && crate::render_scene::is_torch_weapon_drawable(drawable)
                })
            {
                return 0.0;
            }
            plan.drawables
                .iter()
                .filter(|drawable| drawable.thing_index == light.thing_index)
                .filter_map(|drawable| drawable.model_bounds)
                .map(|(min, max)| glam::Vec3::from_array(max).distance(glam::Vec3::from_array(min)))
                .filter(|reach| reach.is_finite())
                .fold(0.0, f32::max)
        })
        .collect()
}

pub(crate) fn build_world_dynamic_light_uploads(
    dynamic_lights: &[crate::RenderLocalLightPlan],
) -> Vec<WorldDynamicLightUpload> {
    dynamic_lights
        .iter()
        .filter_map(world_dynamic_light_upload)
        .collect()
}

/// The lights models choose from. A level light keeps one entry per sector that lists it,
/// since a model takes level lights only from its own sector's list.
pub(crate) fn build_model_light_uploads(
    lights: &[crate::RenderLocalLightPlan],
) -> Vec<WorldDynamicLightUpload> {
    let mut unique: Vec<crate::RenderLocalLightPlan> = Vec::new();
    for light in lights {
        if !unique
            .iter()
            .any(|kept| same_world_light(kept, light) && kept.sector_index == light.sector_index)
        {
            unique.push(light.clone());
        }
    }
    unique.iter().filter_map(model_light_upload).collect()
}

pub(crate) fn model_light_upload(
    light: &crate::RenderLocalLightPlan,
) -> Option<WorldDynamicLightUpload> {
    if !light.position.iter().all(|value| value.is_finite())
        || !light.color_rgb.iter().all(|value| value.is_finite())
        || !light.intensity.is_finite()
        || light.intensity <= 0.0
    {
        return None;
    }
    Some(WorldDynamicLightUpload {
        thing_index: light.thing_index,
        thing_guid: light.thing_guid,
        sector_index: light.sector_index,
        position: light.position,
        direction: light.direction,
        color_rgb: light.color_rgb,
        intensity: light.intensity,
        radius: light.radius,
        attenuation: light.attenuation,
        light_type: light.light_type,
        cone_dot: light.cone_dot,
        style_id: light.style_id,
    })
}

pub(crate) fn world_dynamic_light_upload(
    light: &crate::RenderLocalLightPlan,
) -> Option<WorldDynamicLightUpload> {
    if !light.position.iter().all(|value| value.is_finite())
        || !light.color_rgb.iter().all(|value| value.is_finite())
        || !light.intensity.is_finite()
        || light.intensity <= WORLD_DYNALIGHT_BLOB_THRESHOLD
    {
        return None;
    }

    Some(WorldDynamicLightUpload {
        thing_index: light.thing_index,
        thing_guid: light.thing_guid,
        sector_index: light.sector_index,
        position: light.position,
        direction: light.direction,
        color_rgb: light.color_rgb,
        intensity: light.intensity,
        radius: light.radius,
        attenuation: light.attenuation,
        light_type: light.light_type,
        cone_dot: light.cone_dot,
        style_id: light.style_id,
    })
}

pub(crate) fn append_unique_world_light(
    lights: &mut Vec<crate::RenderLocalLightPlan>,
    candidate: &crate::RenderLocalLightPlan,
) {
    if lights
        .iter()
        .any(|light| same_world_light(light, candidate))
    {
        return;
    }
    lights.push(candidate.clone());
}

pub(crate) fn same_world_light(
    left: &crate::RenderLocalLightPlan,
    right: &crate::RenderLocalLightPlan,
) -> bool {
    left.thing_index == right.thing_index
        && left.thing_guid == right.thing_guid
        && left.style_id == right.style_id
        && left.light_type == right.light_type
        && left
            .position
            .iter()
            .zip(right.position.iter())
            .all(|(left, right)| (left - right).abs() < 0.001)
}

pub(crate) struct WorldUploadLighting {
    pub(crate) color_rgba: [f32; 4],
    pub(crate) base_color_rgba: [f32; 4],
    pub(crate) contributions: Vec<ModelLightStyleContributionUpload>,
}

pub(crate) const MAX_THING_LIGHTS: usize = 8;

pub(crate) fn world_upload_lighting(
    position: [f32; 3],
    _normal: [f32; 3],
    dynamic_lights: &[crate::RenderLocalLightPlan],
) -> WorldUploadLighting {
    let vertex_position = glam::Vec3::from_array(position);
    let mut base = glam::Vec3::ZERO;
    let mut contributions = Vec::new();

    for light in dynamic_lights {
        let light_position = glam::Vec3::from_array(light.position);
        let to_light = light_position - vertex_position;
        let distance = to_light.length();
        if !distance.is_finite() {
            continue;
        }

        let projected_radius = light.intensity - WORLD_DYNALIGHT_BLOB_THRESHOLD;
        if projected_radius <= f32::EPSILON || distance > projected_radius {
            continue;
        }

        let t = (distance / projected_radius).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        let falloff = (1.0 - smooth).powi(2);
        let light_rgb = glam::Vec3::from_array(light.color_rgb)
            * glam::Vec3::from_array(WORLD_DYNALIGHT_BLOB_TINT)
            * falloff
            * WORLD_DYNALIGHT_BLOB_SCALE;
        if supports_runtime_light_style(light.style_id) {
            contributions.push(ModelLightStyleContributionUpload {
                style_id: light.style_id,
                color_rgb: light_rgb.to_array(),
            });
        } else {
            base += light_rgb;
        }
    }

    let mut lit = base;
    for contribution in &contributions {
        lit += glam::Vec3::from_array(contribution.color_rgb)
            * crate::LightStyleRuntime::default().value(contribution.style_id);
    }
    let lit = lit.clamp(glam::Vec3::ZERO, glam::Vec3::ONE);
    let base = base.clamp(glam::Vec3::ZERO, glam::Vec3::ONE);
    WorldUploadLighting {
        color_rgba: [lit.x, lit.y, lit.z, 1.0],
        base_color_rgba: [base.x, base.y, base.z, 1.0],
        contributions,
    }
}

pub(crate) struct ModelUploadLighting {
    pub(crate) color_rgba: [f32; 4],
    pub(crate) base_color_rgba: [f32; 4],
    pub(crate) contributions: Vec<ModelLightStyleContributionUpload>,
}

pub(crate) fn model_upload_lighting(
    vertex: &crate::RenderModelVertex,
    position: [f32; 3],
    normal: [f32; 3],
    lighting: &crate::RenderModelLighting,
) -> ModelUploadLighting {
    if vertex.has_prelit_color {
        let color_rgba = decode_argb_to_rgba(vertex.color_argb);
        return ModelUploadLighting {
            color_rgba,
            base_color_rgba: color_rgba,
            contributions: Vec::new(),
        };
    }

    let normal = glam::Vec3::from_array(normal)
        .try_normalize()
        .unwrap_or(glam::Vec3::Z);
    let light_direction = glam::Vec3::from_array(lighting.global_light_direction)
        .try_normalize()
        .unwrap_or(glam::Vec3::NEG_Z);
    let diffuse = normal.dot(-light_direction).max(0.0) * lighting.global_light_intensity;
    let ambient = glam::Vec3::from_array(lighting.ambient_rgb);
    let global = glam::Vec3::from_array(lighting.global_light_rgb) * diffuse;
    let mut base = ambient;
    let mut contributions = Vec::new();
    if lighting.global_light_intensity > 0.0
        && supports_runtime_light_style(lighting.global_light_style_id)
    {
        contributions.push(ModelLightStyleContributionUpload {
            style_id: lighting.global_light_style_id,
            color_rgb: global.to_array(),
        });
    } else {
        base += global;
    }

    base += local_model_static_light_contribution(position, normal, lighting, &mut contributions);
    let mut lit = base;
    for contribution in &contributions {
        let factor = crate::LightStyleRuntime::default().value(contribution.style_id);
        lit += glam::Vec3::from_array(contribution.color_rgb) * factor;
    }
    let lit = saturate_model_light(lit);
    // The unlit sum is kept whole: styled lights are added to it before it is saturated.
    let base = base.max(glam::Vec3::ZERO);
    ModelUploadLighting {
        color_rgba: [lit.x, lit.y, lit.z, 1.0],
        base_color_rgba: [base.x, base.y, base.z, 1.0],
        contributions,
    }
}

pub(crate) fn local_model_static_light_contribution(
    position: [f32; 3],
    normal: glam::Vec3,
    lighting: &crate::RenderModelLighting,
    contributions: &mut Vec<ModelLightStyleContributionUpload>,
) -> glam::Vec3 {
    let vertex_position = glam::Vec3::from_array(position);
    let mut contribution = glam::Vec3::ZERO;
    for light in &lighting.local_lights {
        let Some(game_strength) = model_light_vertex_strength(
            vertex_position,
            normal,
            light.position,
            light.direction,
            light.intensity,
            light.radius,
            light.attenuation,
            light.light_type,
            light.cone_dot,
        ) else {
            continue;
        };
        let light_rgb = glam::Vec3::from_array(light.color_rgb) * game_strength * MODEL_LIGHT_SCALE;
        if supports_runtime_light_style(light.style_id) {
            contributions.push(ModelLightStyleContributionUpload {
                style_id: light.style_id,
                color_rgb: light_rgb.to_array(),
            });
        } else {
            contribution += light_rgb;
        }
    }
    contribution
}

/// A light's strength at a model vertex, times this, is how much of the light's colour the
/// vertex takes.
pub const MODEL_LIGHT_SCALE: f32 = 0.0025510204;

/// A model vertex's summed light. When a channel goes past full, the whole colour is scaled back
/// until it fits, so an overlit vertex keeps the light's hue instead of washing out to white.
pub fn saturate_model_light(rgb: glam::Vec3) -> glam::Vec3 {
    let rgb = rgb.max(glam::Vec3::ZERO);
    let brightest = rgb.max_element();
    if brightest > 1.0 && brightest.is_finite() {
        rgb / brightest
    } else {
        rgb.min(glam::Vec3::ONE)
    }
}

pub fn model_light_vertex_strength(
    position: glam::Vec3,
    normal: glam::Vec3,
    light_position: [f32; 3],
    light_direction: [f32; 3],
    intensity: f32,
    radius: f32,
    attenuation: f32,
    light_type: u32,
    cone_dot: f32,
) -> Option<f32> {
    if !intensity.is_finite() || intensity <= 0.0 {
        return None;
    }
    let normal = normal.try_normalize().unwrap_or(glam::Vec3::Z);
    if light_type == 2 {
        let direction = glam::Vec3::from_array(light_direction)
            .try_normalize()
            .unwrap_or(glam::Vec3::NEG_Z);
        let diffuse = normal.dot(-direction).max(0.0);
        let strength = intensity * diffuse;
        return (strength > 0.0).then_some(strength);
    }

    let to_light = glam::Vec3::from_array(light_position) - position;
    let distance = to_light.length();
    if !distance.is_finite() {
        return None;
    }
    let diffuse = if distance > 0.000001 {
        normal.dot(to_light / distance).max(0.0)
    } else {
        1.0
    };
    if diffuse <= 0.0 {
        return None;
    }
    let strength = match light_type {
        1 => {
            if distance > radius {
                return None;
            }
            let from_light = if distance > 0.000001 {
                -to_light / distance
            } else {
                glam::Vec3::ZERO
            };
            let cone_factor = from_light.dot(glam::Vec3::from_array(light_direction));
            if cone_factor < cone_dot {
                return None;
            }
            (intensity - distance * attenuation) * cone_factor
        }
        3 => {
            if distance > radius {
                return None;
            }
            intensity / (distance * attenuation * distance)
        }
        _ => intensity - distance * attenuation,
    };
    let strength = strength * diffuse;
    (strength > 0.0).then_some(strength)
}

pub(crate) fn supports_runtime_light_style(style_id: u32) -> bool {
    matches!(style_id, 1..=9)
}
