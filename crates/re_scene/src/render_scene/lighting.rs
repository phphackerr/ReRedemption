//! Scene lighting: static/dynamic lights, light styles, sky, fog, shadows and projected effects.

use super::*;

pub(crate) const LEVEL_AMBIENT_SCALE: f32 = 0.0025510204;

pub(crate) const ACTOR_MIN_MODEL_LIGHT: f32 = 100.0;

pub(crate) const DEFAULT_RENDER_GAMMA: f32 = 1.4;

pub(crate) const DEFAULT_MAX_THING_SHADOWS: u32 = 4;

pub(crate) const MAX_THING_SHADOWS: u32 = 10;

pub(crate) const DEFAULT_MAX_THING_LIGHTS: u32 = 8;

pub(crate) const MAX_THING_LIGHTS: u32 = 8;

pub(crate) const DEFAULT_SHADOW_DETAIL_INDEX: u32 = 9;

pub(crate) const DEFAULT_SHADOW_MODE: u32 = 3;

pub(crate) const DEFAULT_SHADOW_HEIGHT: f32 = 4.0;

pub(crate) const DEFAULT_SHADOW_DETAIL: f32 = 1.0;

pub(crate) const DEFAULT_SHADOW_MAX_DISTANCE: f32 = 6000.0;

pub(crate) const DEFAULT_SHADOW_FULL_DISTANCE: f32 = 3000.0;

pub(crate) const THING_FLAG_DYNALIGHT: u32 = 0x80;

pub(crate) const TORCH_FLAME_TEMPLATE: &str = "torchFlame";

pub(crate) const TORCH_FLAME_NOSAVE_TEMPLATE: &str = "torchFlame_nosave";

#[derive(Debug, Clone, PartialEq)]
pub struct RenderSceneTwinklePlan {
    pub thing_guid: u32,
    pub position: [f32; 3],
    pub material_name: String,
    pub size: f32,
    pub color_argb: u32,
    pub render_flags: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ShadowDetailPreset {
    pub(crate) mode: u32,
    pub(crate) detail: f32,
    pub(crate) height: f32,
    pub(crate) max_distance: f32,
    pub(crate) full_distance: f32,
}

pub(crate) fn shadow_detail_preset(index: u32) -> Option<ShadowDetailPreset> {
    Some(match index {
        0 => ShadowDetailPreset {
            mode: 0,
            detail: 0.0,
            height: 2.0,
            max_distance: 1000.0,
            full_distance: 500.0,
        },
        1 => ShadowDetailPreset {
            mode: 1,
            detail: 0.1,
            height: 2.0,
            max_distance: 1000.0,
            full_distance: 500.0,
        },
        2 => ShadowDetailPreset {
            mode: 1,
            detail: 0.1,
            height: 2.0,
            max_distance: 2000.0,
            full_distance: 1000.0,
        },
        3 => ShadowDetailPreset {
            mode: 2,
            detail: 0.15,
            height: 2.0,
            max_distance: 2000.0,
            full_distance: 1000.0,
        },
        4 => ShadowDetailPreset {
            mode: 2,
            detail: 0.15,
            height: 3.0,
            max_distance: 3000.0,
            full_distance: 1600.0,
        },
        5 => ShadowDetailPreset {
            mode: 3,
            detail: 0.15,
            height: 3.0,
            max_distance: 3000.0,
            full_distance: 1600.0,
        },
        6 => ShadowDetailPreset {
            mode: 3,
            detail: 0.25,
            height: 3.0,
            max_distance: 3000.0,
            full_distance: 1600.0,
        },
        7 => ShadowDetailPreset {
            mode: 3,
            detail: 0.5,
            height: 3.0,
            max_distance: 4000.0,
            full_distance: 2000.0,
        },
        8 => ShadowDetailPreset {
            mode: 3,
            detail: 0.8,
            height: 3.0,
            max_distance: 4000.0,
            full_distance: 2000.0,
        },
        9 => ShadowDetailPreset {
            mode: 3,
            detail: 1.0,
            height: 4.0,
            max_distance: 6000.0,
            full_distance: 3000.0,
        },
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RenderSceneFogPlan {
    pub enabled: bool,
    pub mode: u32,
    pub color_rgb: [f32; 3],
    pub start_or_density: f32,
    pub end: f32,
    pub far_clip: f32,
    pub raw_flags: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderGlobalLightPlan {
    pub light_type: u32,
    pub style_id: u32,
    pub color_rgb: [f32; 3],
    pub current_intensity: f32,
    pub intensity: f32,
    pub direction: [f32; 3],
    pub position: [f32; 3],
    pub cone_dot: f32,
    pub radius: f32,
    pub attenuation: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderLocalLightPlan {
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

#[derive(Debug, Clone, PartialEq)]
pub struct RenderModelLighting {
    pub ambient_rgb: [f32; 3],
    pub global_light_rgb: [f32; 3],
    pub global_light_direction: [f32; 3],
    pub global_light_intensity: f32,
    pub global_light_style_id: u32,
    pub local_lights: Vec<RenderLocalLightPlan>,
}

pub(crate) fn load_render_gamma(provider: &AssetProvider) -> Option<f32> {
    let blob = provider.open("masquerade.ini", AssetClass::Misc).ok()?;
    let text = String::from_utf8_lossy(&blob.bytes);
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if !key.trim().eq_ignore_ascii_case("gamma") {
            continue;
        }
        return parse_config_float(value.trim())
            .filter(|value| value.is_finite())
            .map(|value| value.clamp(0.5, 2.0));
    }
    None
}

pub(crate) fn load_max_thing_shadows(provider: &AssetProvider) -> Option<u32> {
    let blob = provider.open("masquerade.ini", AssetClass::Misc).ok()?;
    let text = String::from_utf8_lossy(&blob.bytes);
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if !key.trim().eq_ignore_ascii_case("maxThingShadows") {
            continue;
        }
        return value
            .trim()
            .parse::<u32>()
            .ok()
            .map(clamp_max_thing_shadows);
    }
    None
}

pub(crate) fn clamp_max_thing_shadows(value: u32) -> u32 {
    value.min(MAX_THING_SHADOWS)
}

pub(crate) fn load_max_thing_lights(provider: &AssetProvider) -> Option<u32> {
    let blob = provider.open("masquerade.ini", AssetClass::Misc).ok()?;
    let text = String::from_utf8_lossy(&blob.bytes);
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if !key.trim().eq_ignore_ascii_case("maxThingLights") {
            continue;
        }
        return value.trim().parse::<u32>().ok().map(clamp_max_thing_lights);
    }
    None
}

pub(crate) fn clamp_max_thing_lights(value: u32) -> u32 {
    value.min(MAX_THING_LIGHTS)
}

pub(crate) fn load_shadow_distance(provider: &AssetProvider, setting: &str) -> Option<f32> {
    load_render_nonnegative_float(provider, setting)
}

pub(crate) fn build_sky_drawable(
    provider: &AssetProvider,
    cache: &mut RenderSceneBuildCache,
    environment: &re_formats::NsdEnvironment,
) -> Result<(Option<RenderSceneDrawable>, Option<RenderSkyAnimationPlan>), DataError> {
    let Some(model_name) = non_empty_string(environment.material_name.clone()) else {
        return Ok((None, None));
    };
    let Some(model) = load_nod_model(provider, &model_name, &mut cache.nod_models) else {
        return Ok((None, None));
    };

    let runtime = build_model_instance_runtime(&model, None)?;
    let geometry = build_model_geometry(&model, Some(&runtime))?;
    let render_plan = build_model_render_plan(provider, &geometry, cache)?;
    let has_prelit_colors = geometry.batches.iter().any(|batch| batch.has_prelit_colors);
    let sky_animation_name = non_empty_string(environment.material_animation_name.clone());
    let sky_animation = sky_animation_name.as_deref().and_then(|animation_name| {
        load_sky_animation(
            provider,
            animation_name,
            &model.name,
            &model.bones,
            &mut cache.sky_animations,
        )
    });

    Ok((
        Some(RenderSceneDrawable {
            thing_index: usize::MAX,
            thing_guid: 0,
            template_name: Some("__sky".to_owned()),
            thing_type: None,
            thing_flags: None,
            model_name,
            frame_position: None,
            frame_aux_vector: None,
            model_bounds: Some((
                [model.bounds.min.x, model.bounds.min.y, model.bounds.min.z],
                [model.bounds.max.x, model.bounds.max.y, model.bounds.max.z],
            )),
            model_collision_planes: Vec::new(),
            has_surface_values: false,
            has_prelit_colors,
            render_flags: None,
            model_lighting: RenderModelLighting {
                ambient_rgb: [1.0; 3],
                global_light_rgb: [0.0; 3],
                global_light_direction: [0.0, 0.0, -1.0],
                global_light_intensity: 0.0,
                global_light_style_id: 0,
                local_lights: Vec::new(),
            },
            animation: None,
            motion_set: None,
            runtime,
            geometry,
            render_plan,
        }),
        sky_animation,
    ))
}

pub(crate) fn model_ambient_fallback(level: &RenderLevelPlan, sector_links: &[u32]) -> [f32; 3] {
    let mut game_ambient = level.ambient_color;
    for sector_index in sector_links {
        if let Some(sector_ambient) = level.sector_ambient_colors.get(*sector_index as usize) {
            for component in 0..3 {
                game_ambient[component] = game_ambient[component].max(sector_ambient[component]);
            }
        }
    }
    std::array::from_fn(|component| {
        (game_ambient[component] * LEVEL_AMBIENT_SCALE / 255.0).clamp(0.0, 1.0)
    })
}

pub(crate) fn model_lighting_for_thing(
    level: Option<&RenderLevelPlan>,
    thing_type: Option<u32>,
    sector_links: &[u32],
) -> RenderModelLighting {
    let Some(level) = level else {
        return RenderModelLighting::default();
    };

    // Render-model ambient is an intermediate 0..255-ish lighting quantity,
    // not a shader multiplier. Keep this build-plan path cheap; re_render
    // replaces moving-model ambient with precomputed sector lightmap lighting
    // at upload/runtime.
    let mut ambient_rgb = model_ambient_fallback(level, sector_links);
    if matches!(thing_type, Some(1 | 5 | 6)) {
        let minimum = ACTOR_MIN_MODEL_LIGHT / 255.0;
        for component in &mut ambient_rgb {
            *component = (*component).max(minimum);
        }
    }

    let global = level.global_light;
    RenderModelLighting {
        ambient_rgb,
        global_light_rgb: rgb_to_unit(global.color_rgb),
        global_light_direction: normalized_direction_or_default(global.direction),
        global_light_intensity: (global.intensity / 255.0).clamp(0.0, 4.0),
        global_light_style_id: global.style_id,
        local_lights: Vec::new(),
    }
}

pub(crate) fn local_light_from_render_refs(
    refs: &crate::templates::RenderTemplateRefs,
    thing_index: usize,
    thing_guid: u32,
    frame_position: Option<[f32; 3]>,
    _frame_aux_vector: Option<[f32; 3]>,
) -> Option<RenderLocalLightPlan> {
    local_light_from_render_refs_with_flag_requirement(
        refs,
        thing_index,
        thing_guid,
        frame_position,
        true,
    )
}

pub(crate) fn local_light_from_render_refs_with_flag_requirement(
    refs: &crate::templates::RenderTemplateRefs,
    thing_index: usize,
    thing_guid: u32,
    frame_position: Option<[f32; 3]>,
    require_dyna_flag: bool,
) -> Option<RenderLocalLightPlan> {
    let template = refs.dynamic_light.as_ref()?;
    let flags = refs.thing_flags.unwrap_or(THING_FLAG_DYNALIGHT);
    if require_dyna_flag && flags & THING_FLAG_DYNALIGHT == 0 {
        return None;
    }

    let intensity = template.intensity?;
    if !intensity.is_finite() || intensity <= 0.0 {
        return None;
    }

    let raw_radius = template.radius.unwrap_or(intensity);
    let radius = if raw_radius.is_finite() && raw_radius > 5.0 {
        raw_radius
    } else {
        intensity
    }
    .max(0.0);
    if radius <= f32::EPSILON {
        return None;
    }

    let attenuation = if raw_radius.is_finite() && raw_radius > 5.0 {
        intensity / radius
    } else {
        1.0
    };
    let origin = frame_position?;
    let offset = template.offset.unwrap_or([0.0; 3]);

    Some(RenderLocalLightPlan {
        thing_index,
        thing_guid,
        sector_index: None,
        position: [
            origin[0] + offset[0],
            origin[1] + offset[1],
            origin[2] + offset[2],
        ],
        direction: [0.0; 3],
        color_rgb: dynamic_light_rgb_to_unit(template.color_rgb.unwrap_or([255.0; 3])),
        intensity,
        radius,
        attenuation,
        light_type: template.light_type.unwrap_or(0),
        cone_dot: 0.0,
        style_id: template.style_id.unwrap_or(0),
    })
}

pub(crate) fn append_torch_weapon_local_lights(
    template_files: &[NotTemplateFile],
    drawables: &[RenderSceneDrawable],
    local_lights: &mut Vec<RenderLocalLightPlan>,
) -> Result<(), DataError> {
    let Some(refs) = torch_flame_render_refs(template_files)? else {
        return Ok(());
    };

    for drawable in drawables
        .iter()
        .filter(|drawable| is_torch_weapon_drawable(drawable))
    {
        let frame_position = torch_flame_light_position(drawable).or(drawable.frame_position);
        if let Some(light) = local_light_from_render_refs_with_flag_requirement(
            &refs,
            drawable.thing_index,
            drawable.thing_guid,
            frame_position,
            false,
        ) {
            local_lights.push(light);
        }
    }
    Ok(())
}

pub(crate) fn torch_flame_render_refs(
    template_files: &[NotTemplateFile],
) -> Result<Option<crate::templates::RenderTemplateRefs>, DataError> {
    for template_name in [TORCH_FLAME_TEMPLATE, TORCH_FLAME_NOSAVE_TEMPLATE] {
        let Some(template) = find_not_template(template_files, template_name) else {
            continue;
        };
        let modifiers = flatten_not_template_modifiers(template_files, template)?;
        let refs = crate::templates::render_refs_from_modifiers(&modifiers);
        if refs.dynamic_light.is_some() {
            return Ok(Some(refs));
        }
    }
    Ok(None)
}

pub(crate) fn is_torch_weapon_drawable(drawable: &RenderSceneDrawable) -> bool {
    if drawable.thing_type != Some(THING_TYPE_WEAPON) {
        return false;
    }

    let template_name = drawable.template_name.as_deref().unwrap_or_default();
    let template_leaf = template_name.rsplit(':').next().unwrap_or(template_name);
    template_leaf.eq_ignore_ascii_case("weapTorch")
        || drawable.model_name.eq_ignore_ascii_case("torch_0")
}

pub(crate) fn torch_flame_light_position(drawable: &RenderSceneDrawable) -> Option<[f32; 3]> {
    let animation = drawable.animation.as_ref()?;
    sample_render_model_motion_tag_position(
        animation,
        MOTIONTAG_USER0,
        0,
        [0.0; 3],
        drawable.frame_position,
        drawable.frame_aux_vector,
    )
    .or_else(|| {
        sample_render_model_motion_tag_position(
            animation,
            WEAPON_OVERLAY_MOTION_TAG,
            0,
            [0.0; 3],
            drawable.frame_position,
            drawable.frame_aux_vector,
        )
    })
}

pub(crate) fn apply_local_lights_to_drawables(
    drawables: &mut [RenderSceneDrawable],
    local_lights: &[RenderLocalLightPlan],
) {
    if local_lights.is_empty() {
        return;
    }

    for drawable in drawables {
        let Some(position) = drawable.frame_position else {
            continue;
        };
        let model_radius = drawable
            .model_bounds
            .map(|(min, max)| distance_between(min, max) * 0.5)
            .unwrap_or(0.0);
        let mut candidates = local_lights
            .iter()
            .filter_map(|light| score_local_light_for_position(light, position, model_radius))
            .collect::<Vec<_>>();
        candidates.sort_by(|left, right| {
            right
                .0
                .partial_cmp(&left.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        drawable.model_lighting.local_lights = candidates
            .into_iter()
            .take(8)
            .map(|(_, light)| light)
            .collect();
    }
}

pub(crate) fn score_local_light_for_position(
    light: &RenderLocalLightPlan,
    position: [f32; 3],
    model_radius: f32,
) -> Option<(f32, RenderLocalLightPlan)> {
    let distance = distance_between(light.position, position);
    if !distance.is_finite() {
        return None;
    }
    let effective_distance = distance - model_radius.max(0.0);
    let game_strength = match light.light_type {
        1 => {
            if effective_distance > light.radius {
                return None;
            }
            let to_model = if distance > 0.000001 {
                [
                    (position[0] - light.position[0]) / distance,
                    (position[1] - light.position[1]) / distance,
                    (position[2] - light.position[2]) / distance,
                ]
            } else {
                [0.0; 3]
            };
            let cone_factor = dot3(to_model, light.direction);
            if cone_factor < light.cone_dot {
                return None;
            }
            (light.intensity - effective_distance * light.attenuation) * cone_factor
        }
        2 => light.intensity,
        3 => {
            if effective_distance > light.radius {
                return None;
            }
            let attenuation = light.attenuation.max(0.000001);
            let distance_sq = effective_distance * effective_distance;
            if distance_sq <= 0.000001 {
                light.intensity / attenuation
            } else {
                light.intensity / (distance_sq * attenuation)
            }
        }
        _ => light.intensity - effective_distance * light.attenuation,
    };
    (game_strength > 0.0).then(|| (game_strength, light.clone()))
}

pub(crate) fn dynamic_light_rgb_to_unit(rgb: [f32; 3]) -> [f32; 3] {
    let max_component = rgb[0].max(rgb[1]).max(rgb[2]);
    if max_component <= 1.0 {
        [
            rgb[0].clamp(0.0, 4.0),
            rgb[1].clamp(0.0, 4.0),
            rgb[2].clamp(0.0, 4.0),
        ]
    } else {
        rgb_to_unit(rgb)
    }
}

pub(crate) fn decode_level_local_lights(world: &NilWorld) -> Vec<RenderLocalLightPlan> {
    let mut lights = Vec::new();
    for (sector_index, sector) in world.sectors.iter().enumerate() {
        for record in &sector.aux_records {
            if let Some(mut light) = decode_level_local_light(&record.raw) {
                light.sector_index = Some(sector_index as u32);
                lights.push(light);
            }
        }
    }
    lights
}

pub(crate) fn decode_level_local_light(raw: &[u8; 0x48]) -> Option<RenderLocalLightPlan> {
    let light_type = raw_u32(raw, 0x04);
    let intensity = raw_f32(raw, 0x1c);
    if !intensity.is_finite() || intensity <= 0.0 {
        return None;
    }
    let radius = raw_f32(raw, 0x40);
    let radius = if radius.is_finite() && radius > 0.0 {
        radius
    } else {
        intensity
    };
    if radius <= f32::EPSILON {
        return None;
    }
    let attenuation = raw_f32(raw, 0x44);
    let attenuation = if attenuation.is_finite() && attenuation > 0.0 {
        attenuation
    } else {
        1.0
    };

    Some(RenderLocalLightPlan {
        thing_index: usize::MAX,
        thing_guid: 0,
        sector_index: None,
        position: [raw_f32(raw, 0x2c), raw_f32(raw, 0x30), raw_f32(raw, 0x34)],
        direction: [raw_f32(raw, 0x20), raw_f32(raw, 0x24), raw_f32(raw, 0x28)],
        color_rgb: rgb_to_unit([raw_f32(raw, 0x0c), raw_f32(raw, 0x10), raw_f32(raw, 0x14)]),
        intensity,
        radius,
        attenuation,
        light_type,
        cone_dot: raw_f32(raw, 0x3c),
        style_id: raw_u32(raw, 0x08),
    })
}

pub(crate) fn decode_global_light_plan(raw: &[u8; 0x48]) -> RenderGlobalLightPlan {
    RenderGlobalLightPlan {
        light_type: raw_u32(raw, 0x04),
        style_id: raw_u32(raw, 0x08),
        color_rgb: [raw_f32(raw, 0x0c), raw_f32(raw, 0x10), raw_f32(raw, 0x14)],
        current_intensity: raw_f32(raw, 0x18),
        intensity: raw_f32(raw, 0x1c),
        direction: [raw_f32(raw, 0x20), raw_f32(raw, 0x24), raw_f32(raw, 0x28)],
        position: [raw_f32(raw, 0x2c), raw_f32(raw, 0x30), raw_f32(raw, 0x34)],
        cone_dot: raw_f32(raw, 0x3c),
        radius: raw_f32(raw, 0x40),
        attenuation: raw_f32(raw, 0x44),
    }
}

pub(crate) fn detect_material_light_modes(material: &NamMaterial) -> (bool, bool) {
    let mut uses_lightmap = false;
    let mut uses_lightadd = false;
    for command in &material.commands {
        uses_lightmap |= contains_token_case_insensitive(&command.keyword, "lightmap");
        uses_lightadd |= contains_token_case_insensitive(&command.keyword, "lightadd");
        for arg in &command.args {
            uses_lightmap |= contains_token_case_insensitive(arg, "lightmap");
            uses_lightadd |= contains_token_case_insensitive(arg, "lightadd");
        }
    }
    for pass in &material.passes {
        match pass.texture_kind {
            NamPassTextureKind::Bitmap => {}
            NamPassTextureKind::Lightmap => uses_lightmap = true,
            NamPassTextureKind::LightAdd => uses_lightadd = true,
        }
    }
    (uses_lightmap, uses_lightadd)
}
