use crate::{
    DrawResourceDesc, DrawResourceKind, MaterialBindContract, SceneResourceBlueprint,
    TextureSemantic,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderPipelineKind {
    Sky,
    World,
    WorldFullyLit,
    WorldAdditive,
    WorldFullyLitAdditive,
    WorldSubtractive,
    WorldFullyLitSubtractive,
    WorldModulate,
    WorldFullyLitModulate,
    WorldModPlusDest,
    WorldFullyLitModPlusDest,
    WorldSaturateDecal,
    WorldFullyLitSaturateDecal,
    WorldLightmapModulate,
    WorldLightmapAdditive,
    /// A further lightmap layer of a lit world surface, added over the first: the base texture
    /// lit by that layer alone, scaled by the strength of the layer's light style.
    WorldLightLayer,
    /// A polished floor, over the mirrored scene.
    WorldReflective,
    /// A bare mirror.
    WorldMirror,
    Model,
    ModelAdditive,
    ModelSubtractive,
    ModelModulate,
    ModelModPlusDest,
    ModelSaturateDecal,
}

impl RenderPipelineKind {
    pub(crate) fn is_reflective(self) -> bool {
        matches!(self, Self::WorldReflective | Self::WorldMirror)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneDrawItem {
    pub pipeline: RenderPipelineKind,
    pub draw_index: usize,
    pub batch_index: u32,
    pub first_index: u32,
    pub index_count: u32,
    pub base_vertex: i32,
    pub material_bind_index: Option<usize>,
    pub material_pass_slot: Option<usize>,
    pub material_pass_index: u32,
    pub bitmap_texture_index: Option<usize>,
    pub page_flip_texture_indices: Vec<usize>,
    pub page_flip_ms: u32,
    pub glow_ramp_style: u32,
    pub flicker_style: u32,
    pub slide_uv_bits: [u32; 2],
    pub lightmap_texture_index: Option<usize>,
    pub lightmap_value: Option<u16>,
    pub lightmap_binding_slot: Option<usize>,
    pub fully_lit: bool,
    pub add_blend: bool,
    pub sub_blend: bool,
    pub modulate: bool,
    pub mod_plus_dest: bool,
    pub saturate_decal: bool,
    pub alpha_test: bool,
    pub masked: bool,
    /// Drawn after everything solid, the farthest first.
    pub see_through: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SceneDrawPassPlan {
    pub scene_name: String,
    pub items: Vec<SceneDrawItem>,
    pub sky_items: usize,
    pub world_items: usize,
    pub model_items: usize,
    pub missing_material_binds: usize,
    pub missing_bitmap_textures: usize,
    pub missing_lightmap_textures: usize,
    pub multi_lightmap_draws: usize,
}

pub fn build_scene_draw_pass_plan(blueprint: &SceneResourceBlueprint) -> SceneDrawPassPlan {
    let mut plan = SceneDrawPassPlan {
        scene_name: blueprint.scene_name.clone(),
        ..SceneDrawPassPlan::default()
    };
    let scene_has_sky = blueprint
        .draws
        .iter()
        .any(|draw| draw.kind == DrawResourceKind::Sky);

    for (draw_index, draw) in blueprint.draws.iter().enumerate() {
        let material = draw
            .material_bind_index
            .and_then(|index| blueprint.material_binds.get(index));
        if scene_has_sky
            && draw.kind == DrawResourceKind::World
            && material.is_some_and(|material| is_world_sky_mask_draw(material, draw))
        {
            continue;
        }
        if scene_has_sky
            && draw.kind == DrawResourceKind::Sky
            && material.is_some_and(is_sky_mask_material)
        {
            continue;
        }
        let fully_lit = material.is_some_and(|material| material.fully_lit);
        let add_blend = material.is_some_and(|material| material.add_blend);
        let sub_blend = material.is_some_and(|material| material.sub_blend);
        let alpha_test = material.is_some_and(|material| material.alpha_test);
        let masked = material.is_some_and(|material| material.masked);
        if draw.material_bind_index.is_some() && material.is_none() {
            plan.missing_material_binds += 1;
        }

        let material_passes = draw_passes_for_material(material);
        if material.is_some() {
            plan.missing_bitmap_textures += material_passes
                .iter()
                .filter(|pass| {
                    pass.texture_semantic == TextureSemantic::Bitmap && pass.texture_index.is_none()
                })
                .count();
        }

        let lightmap_texture_index = draw.lightmap_texture_indices.first().copied();
        let lightmap_value = draw.lightmap_values.first().copied();
        if draw.kind == DrawResourceKind::World
            && material.is_some_and(|material| material.uses_lightmap)
            && !fully_lit
            && draw.lightmap_texture_indices.is_empty()
            && material.is_some_and(|material| {
                !material
                    .passes
                    .iter()
                    .any(|pass| pass.texture_semantic == TextureSemantic::Lightmap)
            })
        {
            plan.missing_lightmap_textures += 1;
        }
        if draw.lightmap_texture_indices.len() > 1 {
            plan.multi_lightmap_draws += 1;
        }

        let see_through = blueprint.see_through_draws.contains(&draw_index);
        let first_item = plan.items.len();
        for material_pass in material_passes {
            if draw.kind == DrawResourceKind::World
                && material_pass.texture_semantic == TextureSemantic::Lightmap
                && draw.lightmap_texture_indices.is_empty()
            {
                continue;
            }
            let pass_add_blend = add_blend || material_pass.add_blend;
            let pass_sub_blend = sub_blend || material_pass.sub_blend;
            let pass_modulate = material_pass.modulate;
            let pass_mod_plus_dest = material_pass.mod_plus_dest;
            let pass_saturate_decal = material_pass.saturate_decal;
            let pass_fully_lit = fully_lit || material_pass.fully_lit;
            let pass_pipeline = if draw.kind == DrawResourceKind::World
                && material_pass.texture_semantic == TextureSemantic::Lightmap
            {
                pipeline_for_world_lightmap_pass(pass_add_blend, pass_sub_blend)
            } else {
                pipeline_for_draw(
                    draw.kind,
                    pass_fully_lit,
                    pass_add_blend,
                    pass_sub_blend,
                    pass_modulate,
                    pass_mod_plus_dest,
                    pass_saturate_decal,
                )
            };
            if draw.kind == DrawResourceKind::World
                && (material_pass.texture_semantic == TextureSemantic::Lightmap || !pass_fully_lit)
                && !draw.lightmap_texture_indices.is_empty()
            {
                // A surface lit by several lightmaps sums them: each holds the light of one
                // light style. The layer of the lowest style is drawn first and the others are
                // added over it.
                let mut slots = (0..draw.lightmap_texture_indices.len()).collect::<Vec<_>>();
                slots.sort_by_key(|slot| draw.lightmap_values.get(*slot).copied());
                for (layer, slot) in slots.into_iter().enumerate() {
                    let lightmap_texture_index = draw.lightmap_texture_indices[slot];
                    let pipeline = if layer > 0 && pass_pipeline == RenderPipelineKind::World {
                        RenderPipelineKind::WorldLightLayer
                    } else {
                        pass_pipeline
                    };
                    plan.world_items += 1;
                    plan.items.push(SceneDrawItem {
                        pipeline,
                        draw_index,
                        batch_index: draw.batch_index,
                        first_index: draw.first_index,
                        index_count: draw.index_count,
                        base_vertex: draw.base_vertex,
                        material_bind_index: draw.material_bind_index,
                        material_pass_slot: material_pass.pass_slot,
                        material_pass_index: material_pass.pass_index,
                        bitmap_texture_index: material_pass.texture_index,
                        page_flip_texture_indices: material_pass.page_flip_texture_indices.clone(),
                        page_flip_ms: material_pass.page_flip_ms,
                        glow_ramp_style: material_pass.glow_ramp_style,
                        flicker_style: material_pass.flicker_style,
                        slide_uv_bits: material_pass.slide_uv_bits,
                        lightmap_texture_index: Some(lightmap_texture_index),
                        lightmap_value: draw.lightmap_values.get(slot).copied(),
                        lightmap_binding_slot: Some(slot),
                        fully_lit: pass_fully_lit,
                        add_blend: pass_add_blend,
                        sub_blend: pass_sub_blend,
                        modulate: pass_modulate,
                        mod_plus_dest: pass_mod_plus_dest,
                        saturate_decal: pass_saturate_decal,
                        alpha_test,
                        masked,
                        see_through,
                    });
                }
            } else {
                match draw.kind {
                    DrawResourceKind::Sky => plan.sky_items += 1,
                    DrawResourceKind::World => plan.world_items += 1,
                    DrawResourceKind::Model => plan.model_items += 1,
                }
                plan.items.push(SceneDrawItem {
                    pipeline: pass_pipeline,
                    draw_index,
                    batch_index: draw.batch_index,
                    first_index: draw.first_index,
                    index_count: draw.index_count,
                    base_vertex: draw.base_vertex,
                    material_bind_index: draw.material_bind_index,
                    material_pass_slot: material_pass.pass_slot,
                    material_pass_index: material_pass.pass_index,
                    bitmap_texture_index: material_pass.texture_index,
                    page_flip_texture_indices: material_pass.page_flip_texture_indices,
                    page_flip_ms: material_pass.page_flip_ms,
                    glow_ramp_style: material_pass.glow_ramp_style,
                    flicker_style: material_pass.flicker_style,
                    slide_uv_bits: material_pass.slide_uv_bits,
                    lightmap_texture_index,
                    lightmap_value,
                    lightmap_binding_slot: None,
                    fully_lit: pass_fully_lit,
                    add_blend: pass_add_blend,
                    sub_blend: pass_sub_blend,
                    modulate: pass_modulate,
                    mod_plus_dest: pass_mod_plus_dest,
                    saturate_decal: pass_saturate_decal,
                    alpha_test,
                    masked,
                    see_through,
                });
            }
        }
        // With reflections off a polished floor is a floor like any other, and a mirror is dark.
        let bare = draw.material_bind_index.is_none();
        let reflective = (bare || blueprint.visual.reflections)
            && blueprint
                .reflective_surfaces
                .iter()
                .any(|surface| surface.draw_index == draw_index);
        if reflective && let Some(item) = plan.items.get_mut(first_item) {
            item.pipeline = if bare {
                RenderPipelineKind::WorldMirror
            } else {
                RenderPipelineKind::WorldReflective
            };
            plan.world_items -= plan.items.len() - first_item - 1;
            plan.items.truncate(first_item + 1);
        }
    }

    plan.items.sort_by_key(|item| {
        (
            blend_sort_rank(item),
            item.draw_index,
            item.material_pass_index,
        )
    });
    plan
}

fn blend_sort_rank(item: &SceneDrawItem) -> u8 {
    if item.pipeline.is_reflective() {
        0
    } else if item.pipeline == RenderPipelineKind::Sky {
        1
    } else if item.see_through {
        4
    } else if item.pipeline == RenderPipelineKind::WorldLightmapModulate {
        7
    } else if item.pipeline == RenderPipelineKind::WorldLightLayer {
        3
    } else if item.add_blend
        || item.mod_plus_dest
        || item.modulate
        || item.saturate_decal
        || item.pipeline == RenderPipelineKind::WorldLightmapAdditive
    {
        5
    } else if item.sub_blend {
        6
    } else {
        2
    }
}

fn is_world_sky_mask_draw(material: &MaterialBindContract, draw: &DrawResourceDesc) -> bool {
    if material.scope != crate::MaterialBindScope::World {
        return false;
    }
    let Some(name) = material.name.rsplit(['\\', '/']).next() else {
        return false;
    };
    if name.eq_ignore_ascii_case("black") {
        return true;
    }
    if !draw.lightmap_texture_indices.is_empty() {
        return false;
    }
    name.eq_ignore_ascii_case("SWfloor1_2_NY")
}

fn is_sky_mask_material(material: &MaterialBindContract) -> bool {
    if material.scope != crate::MaterialBindScope::Sky {
        return false;
    }
    material
        .name
        .rsplit(['\\', '/'])
        .next()
        .is_some_and(|name| name.eq_ignore_ascii_case("black"))
}

#[derive(Debug, Clone)]
struct DrawMaterialPass {
    pass_slot: Option<usize>,
    pass_index: u32,
    texture_semantic: TextureSemantic,
    texture_index: Option<usize>,
    page_flip_texture_indices: Vec<usize>,
    page_flip_ms: u32,
    glow_ramp_style: u32,
    flicker_style: u32,
    slide_uv_bits: [u32; 2],
    fully_lit: bool,
    add_blend: bool,
    sub_blend: bool,
    modulate: bool,
    mod_plus_dest: bool,
    saturate_decal: bool,
}

fn draw_passes_for_material(material: Option<&MaterialBindContract>) -> Vec<DrawMaterialPass> {
    let Some(material) = material else {
        return vec![DrawMaterialPass {
            pass_slot: None,
            pass_index: 0,
            texture_semantic: TextureSemantic::Bitmap,
            texture_index: None,
            page_flip_texture_indices: Vec::new(),
            page_flip_ms: 0,
            glow_ramp_style: 0,
            flicker_style: 0,
            slide_uv_bits: [0.0f32.to_bits(), 0.0f32.to_bits()],
            fully_lit: false,
            add_blend: false,
            sub_blend: false,
            modulate: false,
            mod_plus_dest: false,
            saturate_decal: false,
        }];
    };

    let has_post_lightmap = material.passes.iter().any(|pass| {
        pass.texture_semantic == TextureSemantic::Lightmap
            && blend_mode_is_post_lightmap(pass.blend_mode.as_deref())
    });
    let passes = material
        .passes
        .iter()
        .enumerate()
        .filter(|(_, pass)| {
            matches!(
                pass.texture_semantic,
                TextureSemantic::Bitmap | TextureSemantic::Lightmap
            )
        })
        .map(|(pass_slot, pass)| DrawMaterialPass {
            pass_slot: Some(pass_slot),
            pass_index: pass.pass_index,
            texture_semantic: pass.texture_semantic,
            texture_index: pass.texture_index,
            page_flip_texture_indices: (pass.texture_semantic == TextureSemantic::Bitmap)
                .then(|| page_flip_texture_indices_for_material(material))
                .unwrap_or_default(),
            page_flip_ms: (pass.texture_semantic == TextureSemantic::Bitmap)
                .then_some(material.page_flip_ms)
                .unwrap_or(0),
            glow_ramp_style: (pass.texture_semantic == TextureSemantic::Bitmap
                && blend_mode_is_glow(pass.blend_mode.as_deref()))
            .then_some(material.glow_ramp_style)
            .unwrap_or(0),
            flicker_style: (pass.texture_semantic == TextureSemantic::Bitmap
                && !blend_mode_is_glow(pass.blend_mode.as_deref()))
            .then_some(material.flicker_style)
            .unwrap_or(0),
            slide_uv_bits: pass.slide_uv_bits,
            fully_lit: blend_mode_is_fully_lit(pass.blend_mode.as_deref())
                || blend_mode_is_saturate_decal(pass.blend_mode.as_deref())
                || (has_post_lightmap && pass.texture_semantic == TextureSemantic::Bitmap),
            add_blend: blend_mode_is_additive(pass.blend_mode.as_deref()),
            sub_blend: blend_mode_is_subtractive(pass.blend_mode.as_deref()),
            modulate: blend_mode_is_modulate(pass.blend_mode.as_deref()),
            mod_plus_dest: blend_mode_is_mod_plus_dest(pass.blend_mode.as_deref()),
            saturate_decal: blend_mode_is_saturate_decal(pass.blend_mode.as_deref()),
        })
        .collect::<Vec<_>>();
    if !passes.is_empty() {
        return passes;
    }

    vec![DrawMaterialPass {
        pass_slot: None,
        pass_index: 0,
        texture_semantic: TextureSemantic::Bitmap,
        texture_index: material.texture_indices.first().copied(),
        page_flip_texture_indices: page_flip_texture_indices_for_material(material),
        page_flip_ms: material.page_flip_ms,
        glow_ramp_style: 0,
        flicker_style: material.flicker_style,
        slide_uv_bits: [0.0f32.to_bits(), 0.0f32.to_bits()],
        fully_lit: false,
        add_blend: false,
        sub_blend: false,
        modulate: false,
        mod_plus_dest: false,
        saturate_decal: false,
    }]
}

fn page_flip_texture_indices_for_material(material: &MaterialBindContract) -> Vec<usize> {
    if (material.page_flip_ms == 0 && material.flicker_style == 0) || material.num_frames < 2 {
        return Vec::new();
    }
    let frame_count = material.num_frames as usize;
    material
        .texture_indices
        .iter()
        .copied()
        .take(frame_count)
        .collect()
}

fn blend_mode_is_glow(blend_mode: Option<&str>) -> bool {
    blend_mode.is_some_and(|mode| mode.to_ascii_lowercase().contains("glow"))
}

fn blend_mode_is_additive(blend_mode: Option<&str>) -> bool {
    let Some(blend_mode) = blend_mode else {
        return false;
    };
    let lower = blend_mode.to_ascii_lowercase();
    (lower.contains("add") || lower.contains("glow") || lower.contains("lightvolume"))
        && !lower.contains("modplusdest")
}

fn blend_mode_is_subtractive(blend_mode: Option<&str>) -> bool {
    let Some(blend_mode) = blend_mode else {
        return false;
    };
    blend_mode.to_ascii_lowercase().contains("sub")
}

fn blend_mode_is_fully_lit(blend_mode: Option<&str>) -> bool {
    let Some(blend_mode) = blend_mode else {
        return false;
    };
    let lower = blend_mode.to_ascii_lowercase();
    lower.contains("full") || lower.contains("glow") || lower.contains("lightvolume")
}

fn blend_mode_is_mod_plus_dest(blend_mode: Option<&str>) -> bool {
    let Some(blend_mode) = blend_mode else {
        return false;
    };
    blend_mode.to_ascii_lowercase().contains("modplusdest")
}

fn blend_mode_is_modulate(blend_mode: Option<&str>) -> bool {
    let Some(blend_mode) = blend_mode else {
        return false;
    };
    let lower = blend_mode.to_ascii_lowercase();
    lower.contains("modulate") && !lower.contains("modplusdest") && !lower.contains("lightmap")
}

fn blend_mode_is_saturate_decal(blend_mode: Option<&str>) -> bool {
    let Some(blend_mode) = blend_mode else {
        return false;
    };
    blend_mode.to_ascii_lowercase().contains("saturate_decal")
}

fn blend_mode_is_post_lightmap(blend_mode: Option<&str>) -> bool {
    let Some(blend_mode) = blend_mode else {
        return false;
    };
    let lower = blend_mode.to_ascii_lowercase();
    lower.contains("modulatepost") || lower.contains("lightmap_mod")
}

fn pipeline_for_world_lightmap_pass(add_blend: bool, sub_blend: bool) -> RenderPipelineKind {
    if add_blend {
        RenderPipelineKind::WorldLightmapAdditive
    } else if sub_blend {
        RenderPipelineKind::WorldFullyLitSubtractive
    } else {
        RenderPipelineKind::WorldLightmapModulate
    }
}

fn pipeline_for_draw(
    draw_kind: DrawResourceKind,
    fully_lit: bool,
    add_blend: bool,
    sub_blend: bool,
    modulate: bool,
    mod_plus_dest: bool,
    saturate_decal: bool,
) -> RenderPipelineKind {
    match (
        draw_kind,
        fully_lit,
        add_blend,
        sub_blend,
        modulate,
        mod_plus_dest,
        saturate_decal,
    ) {
        (DrawResourceKind::Sky, _, _, _, _, _, _) => RenderPipelineKind::Sky,
        (DrawResourceKind::World, false, false, false, false, false, false) => {
            RenderPipelineKind::World
        }
        (DrawResourceKind::World, true, false, false, false, false, false) => {
            RenderPipelineKind::WorldFullyLit
        }
        (DrawResourceKind::World, false, true, _, _, _, _) => RenderPipelineKind::WorldAdditive,
        (DrawResourceKind::World, true, true, _, _, _, _) => {
            RenderPipelineKind::WorldFullyLitAdditive
        }
        (DrawResourceKind::World, false, false, true, _, _, _) => {
            RenderPipelineKind::WorldSubtractive
        }
        (DrawResourceKind::World, true, false, true, _, _, _) => {
            RenderPipelineKind::WorldFullyLitSubtractive
        }
        (DrawResourceKind::World, false, false, false, true, _, _) => {
            RenderPipelineKind::WorldModulate
        }
        (DrawResourceKind::World, true, false, false, true, _, _) => {
            RenderPipelineKind::WorldFullyLitModulate
        }
        (DrawResourceKind::World, false, false, false, false, true, _) => {
            RenderPipelineKind::WorldModPlusDest
        }
        (DrawResourceKind::World, true, false, false, false, true, _) => {
            RenderPipelineKind::WorldFullyLitModPlusDest
        }
        (DrawResourceKind::World, false, false, false, false, false, true) => {
            RenderPipelineKind::WorldSaturateDecal
        }
        (DrawResourceKind::World, true, false, false, false, false, true) => {
            RenderPipelineKind::WorldFullyLitSaturateDecal
        }
        (DrawResourceKind::Model, _, false, false, false, false, false) => {
            RenderPipelineKind::Model
        }
        (DrawResourceKind::Model, _, true, _, _, _, _) => RenderPipelineKind::ModelAdditive,
        (DrawResourceKind::Model, _, false, true, _, _, _) => RenderPipelineKind::ModelSubtractive,
        (DrawResourceKind::Model, _, false, false, true, _, _) => RenderPipelineKind::ModelModulate,
        (DrawResourceKind::Model, _, false, false, false, true, _) => {
            RenderPipelineKind::ModelModPlusDest
        }
        (DrawResourceKind::Model, _, false, false, false, false, true) => {
            RenderPipelineKind::ModelSaturateDecal
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        BindGroupLayoutContract, DrawResourceDesc, MaterialBindContract, MaterialBindScope,
        MaterialPassBindContract, TextureResourceDesc, TextureResourceKind,
    };

    #[test]
    fn glow_pass_keeps_light_style_and_additive_fullbright_mode() {
        let material = MaterialBindContract {
            scope: MaterialBindScope::World,
            material_index: 0,
            name: "CFrosette2_NY".to_owned(),
            texture_indices: vec![1, 2],
            passes: vec![
                MaterialPassBindContract {
                    pass_index: 0,
                    texture_name: "CFrosette2_NY.tga".to_owned(),
                    texture_semantic: TextureSemantic::Bitmap,
                    texture_index: Some(1),
                    blend_mode: None,
                    no_mip: false,
                    slide_uv_bits: [0; 2],
                    synthetic_default: false,
                },
                MaterialPassBindContract {
                    pass_index: 1,
                    texture_name: "CFrosette2_glow_NY.tga".to_owned(),
                    texture_semantic: TextureSemantic::Bitmap,
                    texture_index: Some(2),
                    blend_mode: Some("glow".to_owned()),
                    no_mip: false,
                    slide_uv_bits: [0; 2],
                    synthetic_default: false,
                },
            ],
            num_frames: 0,
            page_flip_ms: 0,
            glow_ramp_style: 4,
            flicker_style: 7,
            pass_count: 2,
            uses_lightmap: false,
            uses_lightadd: false,
            fully_lit: false,
            add_blend: false,
            sub_blend: false,
            alpha_test: false,
            masked: false,
        };

        let passes = draw_passes_for_material(Some(&material));
        assert_eq!(passes.len(), 2);
        assert_eq!(passes[0].glow_ramp_style, 0);
        assert_eq!(passes[0].flicker_style, 7);
        assert!(!passes[0].add_blend);
        assert!(!passes[0].fully_lit);
        assert_eq!(passes[1].glow_ramp_style, 4);
        assert_eq!(passes[1].flicker_style, 0);
        assert!(passes[1].add_blend);
        assert!(passes[1].fully_lit);
    }

    #[test]
    fn draw_pass_plan_resolves_material_and_lightmap_textures() {
        let blueprint = SceneResourceBlueprint {
            scene_name: "scene".to_owned(),
            textures: vec![
                TextureResourceDesc {
                    kind: TextureResourceKind::Lightmap,
                    label: "lightmap".to_owned(),
                    name: "level:lightmap:0".to_owned(),
                    width: Some(1),
                    height: Some(1),
                    rgba_byte_len: Some(4),
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    no_mip: true,
                    user_count: 1,
                },
                TextureResourceDesc {
                    kind: TextureResourceKind::Bitmap,
                    label: "base".to_owned(),
                    name: "base.tga".to_owned(),
                    width: None,
                    height: None,
                    rgba_byte_len: None,
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    no_mip: false,
                    user_count: 1,
                },
            ],
            material_binds: vec![MaterialBindContract {
                scope: MaterialBindScope::World,
                material_index: 0,
                name: "mat".to_owned(),
                texture_indices: vec![1],
                passes: Vec::new(),
                num_frames: 0,
                page_flip_ms: 0,
                glow_ramp_style: 0,
                flicker_style: 0,
                pass_count: 1,
                uses_lightmap: true,
                uses_lightadd: false,
                fully_lit: false,
                add_blend: false,
                sub_blend: false,
                alpha_test: false,
                masked: false,
            }],
            bind_group_layouts: vec![BindGroupLayoutContract {
                group_index: 0,
                label: "empty",
                entries: Vec::new(),
            }],
            draws: vec![DrawResourceDesc {
                kind: DrawResourceKind::World,
                drawable_index: None,
                batch_index: 7,
                first_index: 9,
                index_count: 3,
                base_vertex: 0,
                first_vertex: 0,
                vertex_count: 3,
                material_index: Some(0),
                material_bind_index: Some(0),
                lightmap_texture_indices: vec![0],
                lightmap_values: vec![42],
            }],
            ..SceneResourceBlueprint::default()
        };

        let plan = build_scene_draw_pass_plan(&blueprint);

        assert_eq!(plan.world_items, 1);
        assert_eq!(plan.model_items, 0);
        assert_eq!(plan.missing_bitmap_textures, 0);
        assert_eq!(plan.missing_lightmap_textures, 0);
        assert_eq!(plan.items[0].bitmap_texture_index, Some(1));
        assert_eq!(plan.items[0].lightmap_texture_index, Some(0));
        assert_eq!(plan.items[0].lightmap_value, Some(42));
        assert_eq!(plan.items[0].lightmap_binding_slot, Some(0));
    }

    #[test]
    fn see_through_surfaces_are_drawn_after_the_solid_ones() {
        let draw = |kind, batch_index| DrawResourceDesc {
            kind,
            drawable_index: None,
            batch_index,
            first_index: 0,
            index_count: 3,
            base_vertex: 0,
            first_vertex: 0,
            vertex_count: 3,
            material_index: None,
            material_bind_index: None,
            lightmap_texture_indices: Vec::new(),
            lightmap_values: Vec::new(),
        };
        let blueprint = SceneResourceBlueprint {
            draws: vec![
                draw(DrawResourceKind::World, 0),
                draw(DrawResourceKind::World, 1),
                draw(DrawResourceKind::Model, 2),
            ],
            see_through_draws: [0].into(),
            ..SceneResourceBlueprint::default()
        };

        let plan = build_scene_draw_pass_plan(&blueprint);

        let batches = plan.items.iter().map(|item| item.batch_index);
        assert_eq!(batches.collect::<Vec<_>>(), [1, 2, 0]);
        assert!(plan.items[2].see_through);
    }

    #[test]
    fn draw_pass_plan_skips_black_world_sky_masks_when_scene_has_sky() {
        let blueprint = SceneResourceBlueprint {
            scene_name: "scene".to_owned(),
            textures: vec![TextureResourceDesc {
                kind: TextureResourceKind::Bitmap,
                label: "sky".to_owned(),
                name: "sky.tga".to_owned(),
                width: None,
                height: None,
                rgba_byte_len: None,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                no_mip: false,
                user_count: 1,
            }],
            material_binds: vec![
                MaterialBindContract {
                    scope: MaterialBindScope::Sky,
                    material_index: 0,
                    name: "sky".to_owned(),
                    texture_indices: vec![0],
                    passes: Vec::new(),
                    num_frames: 0,
                    page_flip_ms: 0,
                    glow_ramp_style: 0,
                    flicker_style: 0,
                    pass_count: 1,
                    uses_lightmap: false,
                    uses_lightadd: false,
                    fully_lit: true,
                    add_blend: false,
                    sub_blend: false,
                    alpha_test: false,
                    masked: false,
                },
                MaterialBindContract {
                    scope: MaterialBindScope::World,
                    material_index: 1,
                    name: "Prague\\BLACK".to_owned(),
                    texture_indices: vec![0],
                    passes: Vec::new(),
                    num_frames: 0,
                    page_flip_ms: 0,
                    glow_ramp_style: 0,
                    flicker_style: 0,
                    pass_count: 1,
                    uses_lightmap: false,
                    uses_lightadd: false,
                    fully_lit: false,
                    add_blend: false,
                    sub_blend: false,
                    alpha_test: false,
                    masked: false,
                },
            ],
            draws: vec![
                DrawResourceDesc {
                    kind: DrawResourceKind::World,
                    drawable_index: None,
                    batch_index: 0,
                    first_index: 0,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 0,
                    vertex_count: 3,
                    material_index: Some(1),
                    material_bind_index: Some(1),
                    lightmap_texture_indices: Vec::new(),
                    lightmap_values: Vec::new(),
                },
                DrawResourceDesc {
                    kind: DrawResourceKind::Sky,
                    drawable_index: None,
                    batch_index: 0,
                    first_index: 0,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 0,
                    vertex_count: 3,
                    material_index: Some(0),
                    material_bind_index: Some(0),
                    lightmap_texture_indices: Vec::new(),
                    lightmap_values: Vec::new(),
                },
            ],
            ..SceneResourceBlueprint::default()
        };

        let plan = build_scene_draw_pass_plan(&blueprint);

        assert_eq!(plan.items.len(), 1);
        assert_eq!(plan.sky_items, 1);
        assert_eq!(plan.world_items, 0);
        assert_eq!(plan.items[0].pipeline, RenderPipelineKind::Sky);
    }

    #[test]
    fn draw_pass_plan_skips_unlit_new_york_boundary_sky_masks() {
        let blueprint = SceneResourceBlueprint {
            scene_name: "scene".to_owned(),
            material_binds: vec![
                MaterialBindContract {
                    scope: MaterialBindScope::Sky,
                    material_index: 0,
                    name: "sky".to_owned(),
                    texture_indices: vec![0],
                    passes: Vec::new(),
                    num_frames: 0,
                    page_flip_ms: 0,
                    glow_ramp_style: 0,
                    flicker_style: 0,
                    pass_count: 1,
                    uses_lightmap: false,
                    uses_lightadd: false,
                    fully_lit: true,
                    add_blend: false,
                    sub_blend: false,
                    alpha_test: false,
                    masked: false,
                },
                MaterialBindContract {
                    scope: MaterialBindScope::World,
                    material_index: 1,
                    name: "New_York\\SWfloor1_2_NY".to_owned(),
                    texture_indices: vec![0],
                    passes: Vec::new(),
                    num_frames: 0,
                    page_flip_ms: 0,
                    glow_ramp_style: 0,
                    flicker_style: 0,
                    pass_count: 1,
                    uses_lightmap: false,
                    uses_lightadd: false,
                    fully_lit: false,
                    add_blend: false,
                    sub_blend: false,
                    alpha_test: false,
                    masked: false,
                },
            ],
            draws: vec![
                DrawResourceDesc {
                    kind: DrawResourceKind::World,
                    drawable_index: None,
                    batch_index: 0,
                    first_index: 0,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 0,
                    vertex_count: 3,
                    material_index: Some(1),
                    material_bind_index: Some(1),
                    lightmap_texture_indices: Vec::new(),
                    lightmap_values: Vec::new(),
                },
                DrawResourceDesc {
                    kind: DrawResourceKind::World,
                    drawable_index: None,
                    batch_index: 1,
                    first_index: 3,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 3,
                    vertex_count: 3,
                    material_index: Some(1),
                    material_bind_index: Some(1),
                    lightmap_texture_indices: vec![2],
                    lightmap_values: vec![255],
                },
                DrawResourceDesc {
                    kind: DrawResourceKind::Sky,
                    drawable_index: None,
                    batch_index: 2,
                    first_index: 6,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 6,
                    vertex_count: 3,
                    material_index: Some(0),
                    material_bind_index: Some(0),
                    lightmap_texture_indices: Vec::new(),
                    lightmap_values: Vec::new(),
                },
            ],
            ..SceneResourceBlueprint::default()
        };

        let plan = build_scene_draw_pass_plan(&blueprint);

        assert_eq!(plan.items.len(), 2);
        assert_eq!(plan.world_items, 1);
        assert_eq!(plan.sky_items, 1);
        assert_eq!(plan.items[0].batch_index, 2);
        assert_eq!(plan.items[1].batch_index, 1);
    }

    #[test]
    fn draw_pass_plan_skips_black_sky_mask_materials() {
        let blueprint = SceneResourceBlueprint {
            scene_name: "scene".to_owned(),
            material_binds: vec![
                MaterialBindContract {
                    scope: MaterialBindScope::Sky,
                    material_index: 0,
                    name: "black".to_owned(),
                    texture_indices: vec![0],
                    passes: Vec::new(),
                    num_frames: 0,
                    page_flip_ms: 0,
                    glow_ramp_style: 0,
                    flicker_style: 0,
                    pass_count: 1,
                    uses_lightmap: false,
                    uses_lightadd: false,
                    fully_lit: false,
                    add_blend: false,
                    sub_blend: false,
                    alpha_test: false,
                    masked: false,
                },
                MaterialBindContract {
                    scope: MaterialBindScope::Sky,
                    material_index: 1,
                    name: "clouds".to_owned(),
                    texture_indices: vec![0],
                    passes: Vec::new(),
                    num_frames: 0,
                    page_flip_ms: 0,
                    glow_ramp_style: 0,
                    flicker_style: 0,
                    pass_count: 1,
                    uses_lightmap: false,
                    uses_lightadd: false,
                    fully_lit: false,
                    add_blend: false,
                    sub_blend: false,
                    alpha_test: false,
                    masked: false,
                },
            ],
            draws: vec![
                DrawResourceDesc {
                    kind: DrawResourceKind::Sky,
                    drawable_index: None,
                    batch_index: 0,
                    first_index: 0,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 0,
                    vertex_count: 3,
                    material_index: Some(0),
                    material_bind_index: Some(0),
                    lightmap_texture_indices: Vec::new(),
                    lightmap_values: Vec::new(),
                },
                DrawResourceDesc {
                    kind: DrawResourceKind::Sky,
                    drawable_index: None,
                    batch_index: 1,
                    first_index: 3,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 3,
                    vertex_count: 3,
                    material_index: Some(1),
                    material_bind_index: Some(1),
                    lightmap_texture_indices: Vec::new(),
                    lightmap_values: Vec::new(),
                },
            ],
            ..SceneResourceBlueprint::default()
        };

        let plan = build_scene_draw_pass_plan(&blueprint);

        assert_eq!(plan.items.len(), 1);
        assert_eq!(plan.sky_items, 1);
        assert_eq!(plan.items[0].batch_index, 1);
    }

    #[test]
    fn draw_pass_plan_expands_multi_lightmap_world_draws() {
        let blueprint = SceneResourceBlueprint {
            scene_name: "scene".to_owned(),
            material_binds: vec![MaterialBindContract {
                scope: MaterialBindScope::World,
                material_index: 0,
                name: "mat".to_owned(),
                texture_indices: vec![2],
                passes: Vec::new(),
                num_frames: 0,
                page_flip_ms: 0,
                glow_ramp_style: 0,
                flicker_style: 0,
                pass_count: 1,
                uses_lightmap: true,
                uses_lightadd: false,
                fully_lit: false,
                add_blend: false,
                sub_blend: false,
                alpha_test: false,
                masked: false,
            }],
            draws: vec![DrawResourceDesc {
                kind: DrawResourceKind::World,
                drawable_index: None,
                batch_index: 4,
                first_index: 10,
                index_count: 12,
                base_vertex: 0,
                first_vertex: 0,
                vertex_count: 6,
                material_index: Some(0),
                material_bind_index: Some(0),
                lightmap_texture_indices: vec![0, 1],
                lightmap_values: vec![20, 10],
            }],
            ..SceneResourceBlueprint::default()
        };

        let plan = build_scene_draw_pass_plan(&blueprint);

        // The layer of the lowest light style lights the surface; the other is added over it.
        assert_eq!(plan.multi_lightmap_draws, 1);
        assert_eq!(plan.world_items, 2);
        assert_eq!(plan.items.len(), 2);
        assert_eq!(plan.items[0].pipeline, RenderPipelineKind::World);
        assert_eq!(plan.items[0].lightmap_texture_index, Some(1));
        assert_eq!(plan.items[0].lightmap_value, Some(10));
        assert_eq!(plan.items[0].lightmap_binding_slot, Some(1));
        assert_eq!(plan.items[1].pipeline, RenderPipelineKind::WorldLightLayer);
        assert_eq!(plan.items[1].lightmap_texture_index, Some(0));
        assert_eq!(plan.items[1].lightmap_value, Some(20));
        assert_eq!(plan.items[1].lightmap_binding_slot, Some(0));
    }

    #[test]
    fn draw_pass_plan_skips_lightmap_pass_without_batch_binding() {
        let blueprint = SceneResourceBlueprint {
            scene_name: "scene".to_owned(),
            material_binds: vec![MaterialBindContract {
                scope: MaterialBindScope::World,
                material_index: 0,
                name: "water".to_owned(),
                texture_indices: vec![0, 1],
                passes: vec![
                    MaterialPassBindContract {
                        pass_index: 0,
                        texture_name: "water0.tga".to_owned(),
                        texture_semantic: TextureSemantic::Bitmap,
                        texture_index: Some(0),
                        blend_mode: Some("fullbright".to_owned()),
                        no_mip: false,
                        slide_uv_bits: [0; 2],
                        synthetic_default: false,
                    },
                    MaterialPassBindContract {
                        pass_index: 1,
                        texture_name: "$lightmap".to_owned(),
                        texture_semantic: TextureSemantic::Lightmap,
                        texture_index: None,
                        blend_mode: Some("lightmap_mod".to_owned()),
                        no_mip: false,
                        slide_uv_bits: [0; 2],
                        synthetic_default: false,
                    },
                ],
                num_frames: 0,
                page_flip_ms: 0,
                glow_ramp_style: 0,
                flicker_style: 0,
                pass_count: 2,
                uses_lightmap: true,
                uses_lightadd: false,
                fully_lit: false,
                add_blend: false,
                sub_blend: false,
                alpha_test: false,
                masked: false,
            }],
            draws: vec![DrawResourceDesc {
                kind: DrawResourceKind::World,
                drawable_index: None,
                batch_index: 22,
                first_index: 0,
                index_count: 6,
                base_vertex: 0,
                first_vertex: 0,
                vertex_count: 4,
                material_index: Some(0),
                material_bind_index: Some(0),
                lightmap_texture_indices: Vec::new(),
                lightmap_values: Vec::new(),
            }],
            ..SceneResourceBlueprint::default()
        };

        let plan = build_scene_draw_pass_plan(&blueprint);

        assert_eq!(plan.missing_lightmap_textures, 0);
        assert_eq!(plan.world_items, 1);
        assert_eq!(plan.items.len(), 1);
        assert_eq!(plan.items[0].material_pass_index, 0);
        assert_eq!(plan.items[0].bitmap_texture_index, Some(0));
        assert_eq!(plan.items[0].lightmap_texture_index, None);
    }

    #[test]
    fn draw_pass_plan_selects_material_pipeline_flags_and_sorts_additive_last() {
        let blueprint = SceneResourceBlueprint {
            scene_name: "scene".to_owned(),
            material_binds: vec![
                MaterialBindContract {
                    scope: MaterialBindScope::World,
                    material_index: 0,
                    name: "add".to_owned(),
                    texture_indices: vec![0],
                    passes: Vec::new(),
                    num_frames: 0,
                    page_flip_ms: 0,
                    glow_ramp_style: 0,
                    flicker_style: 0,
                    pass_count: 1,
                    uses_lightmap: false,
                    uses_lightadd: false,
                    fully_lit: true,
                    add_blend: true,
                    sub_blend: false,
                    alpha_test: true,
                    masked: true,
                },
                MaterialBindContract {
                    scope: MaterialBindScope::World,
                    material_index: 1,
                    name: "opaque".to_owned(),
                    texture_indices: vec![0],
                    passes: Vec::new(),
                    num_frames: 0,
                    page_flip_ms: 0,
                    glow_ramp_style: 0,
                    flicker_style: 0,
                    pass_count: 1,
                    uses_lightmap: false,
                    uses_lightadd: false,
                    fully_lit: false,
                    add_blend: false,
                    sub_blend: false,
                    alpha_test: false,
                    masked: false,
                },
            ],
            draws: vec![
                DrawResourceDesc {
                    kind: DrawResourceKind::World,
                    drawable_index: None,
                    batch_index: 10,
                    first_index: 0,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 0,
                    vertex_count: 3,
                    material_index: Some(0),
                    material_bind_index: Some(0),
                    lightmap_texture_indices: Vec::new(),
                    lightmap_values: Vec::new(),
                },
                DrawResourceDesc {
                    kind: DrawResourceKind::World,
                    drawable_index: None,
                    batch_index: 11,
                    first_index: 3,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 3,
                    vertex_count: 3,
                    material_index: Some(1),
                    material_bind_index: Some(1),
                    lightmap_texture_indices: Vec::new(),
                    lightmap_values: Vec::new(),
                },
            ],
            ..SceneResourceBlueprint::default()
        };

        let plan = build_scene_draw_pass_plan(&blueprint);

        assert_eq!(plan.items[0].batch_index, 11);
        assert_eq!(plan.items[0].pipeline, RenderPipelineKind::World);
        assert_eq!(plan.items[1].batch_index, 10);
        assert_eq!(
            plan.items[1].pipeline,
            RenderPipelineKind::WorldFullyLitAdditive
        );
        assert!(plan.items[1].fully_lit);
        assert!(plan.items[1].add_blend);
        assert!(plan.items[1].alpha_test);
        assert!(plan.items[1].masked);
    }

    #[test]
    fn draw_pass_plan_does_not_expand_fully_lit_world_lightmaps() {
        let blueprint = SceneResourceBlueprint {
            scene_name: "scene".to_owned(),
            material_binds: vec![MaterialBindContract {
                scope: MaterialBindScope::World,
                material_index: 0,
                name: "full".to_owned(),
                texture_indices: vec![2],
                passes: Vec::new(),
                num_frames: 0,
                page_flip_ms: 0,
                glow_ramp_style: 0,
                flicker_style: 0,
                pass_count: 1,
                uses_lightmap: true,
                uses_lightadd: false,
                fully_lit: true,
                add_blend: false,
                sub_blend: false,
                alpha_test: false,
                masked: false,
            }],
            draws: vec![DrawResourceDesc {
                kind: DrawResourceKind::World,
                drawable_index: None,
                batch_index: 4,
                first_index: 10,
                index_count: 12,
                base_vertex: 0,
                first_vertex: 0,
                vertex_count: 6,
                material_index: Some(0),
                material_bind_index: Some(0),
                lightmap_texture_indices: vec![0, 1],
                lightmap_values: vec![10, 20],
            }],
            ..SceneResourceBlueprint::default()
        };

        let plan = build_scene_draw_pass_plan(&blueprint);

        assert_eq!(plan.items.len(), 1);
        assert_eq!(plan.world_items, 1);
        assert_eq!(plan.multi_lightmap_draws, 1);
        assert_eq!(plan.items[0].pipeline, RenderPipelineKind::WorldFullyLit);
        assert_eq!(plan.items[0].lightmap_texture_index, Some(0));
    }

    #[test]
    fn draw_pass_plan_carries_slide_and_page_flip_frames() {
        let blueprint = SceneResourceBlueprint {
            scene_name: "scene".to_owned(),
            material_binds: vec![MaterialBindContract {
                scope: MaterialBindScope::World,
                material_index: 0,
                name: "animated".to_owned(),
                texture_indices: vec![3, 4, 5],
                passes: vec![MaterialPassBindContract {
                    pass_index: 0,
                    texture_name: "frame0.tga".to_owned(),
                    texture_semantic: TextureSemantic::Bitmap,
                    texture_index: Some(3),
                    blend_mode: None,
                    no_mip: false,
                    slide_uv_bits: [0.1f32.to_bits(), (-0.2f32).to_bits()],
                    synthetic_default: true,
                }],
                num_frames: 3,
                page_flip_ms: 50,
                glow_ramp_style: 0,
                flicker_style: 0,
                pass_count: 1,
                uses_lightmap: false,
                uses_lightadd: false,
                fully_lit: false,
                add_blend: false,
                sub_blend: false,
                alpha_test: false,
                masked: false,
            }],
            draws: vec![DrawResourceDesc {
                kind: DrawResourceKind::World,
                drawable_index: None,
                batch_index: 4,
                first_index: 10,
                index_count: 12,
                base_vertex: 0,
                first_vertex: 0,
                vertex_count: 6,
                material_index: Some(0),
                material_bind_index: Some(0),
                lightmap_texture_indices: Vec::new(),
                lightmap_values: Vec::new(),
            }],
            ..SceneResourceBlueprint::default()
        };

        let plan = build_scene_draw_pass_plan(&blueprint);

        assert_eq!(plan.items.len(), 1);
        assert_eq!(plan.items[0].bitmap_texture_index, Some(3));
        assert_eq!(plan.items[0].page_flip_texture_indices, vec![3, 4, 5]);
        assert_eq!(plan.items[0].page_flip_ms, 50);
        assert_eq!(
            plan.items[0].slide_uv_bits,
            [0.1f32.to_bits(), (-0.2f32).to_bits()]
        );
    }

    #[test]
    fn draw_pass_plan_classifies_full_add_full_sub_and_lightvolume_passes() {
        let blueprint = SceneResourceBlueprint {
            scene_name: "scene".to_owned(),
            material_binds: vec![
                MaterialBindContract {
                    scope: MaterialBindScope::World,
                    material_index: 0,
                    name: "full_add".to_owned(),
                    texture_indices: vec![0],
                    passes: vec![MaterialPassBindContract {
                        pass_index: 0,
                        texture_name: "add.tga".to_owned(),
                        texture_semantic: TextureSemantic::Bitmap,
                        texture_index: Some(0),
                        blend_mode: Some("full_add".to_owned()),
                        no_mip: false,
                        slide_uv_bits: [0.0f32.to_bits(), 0.0f32.to_bits()],
                        synthetic_default: false,
                    }],
                    num_frames: 0,
                    page_flip_ms: 0,
                    glow_ramp_style: 0,
                    flicker_style: 0,
                    pass_count: 1,
                    uses_lightmap: true,
                    uses_lightadd: false,
                    fully_lit: false,
                    add_blend: false,
                    sub_blend: false,
                    alpha_test: false,
                    masked: false,
                },
                MaterialBindContract {
                    scope: MaterialBindScope::Model { drawable_index: 0 },
                    material_index: 0,
                    name: "full_sub".to_owned(),
                    texture_indices: vec![1],
                    passes: vec![MaterialPassBindContract {
                        pass_index: 0,
                        texture_name: "sub.tga".to_owned(),
                        texture_semantic: TextureSemantic::Bitmap,
                        texture_index: Some(1),
                        blend_mode: Some("full_sub".to_owned()),
                        no_mip: false,
                        slide_uv_bits: [0.0f32.to_bits(), 0.0f32.to_bits()],
                        synthetic_default: false,
                    }],
                    num_frames: 0,
                    page_flip_ms: 0,
                    glow_ramp_style: 0,
                    flicker_style: 0,
                    pass_count: 1,
                    uses_lightmap: false,
                    uses_lightadd: false,
                    fully_lit: false,
                    add_blend: false,
                    sub_blend: false,
                    alpha_test: false,
                    masked: false,
                },
                MaterialBindContract {
                    scope: MaterialBindScope::World,
                    material_index: 1,
                    name: "lightvolume".to_owned(),
                    texture_indices: vec![2],
                    passes: vec![MaterialPassBindContract {
                        pass_index: 0,
                        texture_name: "lightvolume.tga".to_owned(),
                        texture_semantic: TextureSemantic::Bitmap,
                        texture_index: Some(2),
                        blend_mode: Some("lightvolume".to_owned()),
                        no_mip: false,
                        slide_uv_bits: [0.0f32.to_bits(), 0.0f32.to_bits()],
                        synthetic_default: false,
                    }],
                    num_frames: 0,
                    page_flip_ms: 0,
                    glow_ramp_style: 0,
                    flicker_style: 0,
                    pass_count: 1,
                    uses_lightmap: false,
                    uses_lightadd: false,
                    fully_lit: false,
                    add_blend: false,
                    sub_blend: false,
                    alpha_test: false,
                    masked: false,
                },
            ],
            draws: vec![
                DrawResourceDesc {
                    kind: DrawResourceKind::World,
                    drawable_index: None,
                    batch_index: 0,
                    first_index: 0,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 0,
                    vertex_count: 3,
                    material_index: Some(0),
                    material_bind_index: Some(0),
                    lightmap_texture_indices: vec![3, 4],
                    lightmap_values: vec![10, 20],
                },
                DrawResourceDesc {
                    kind: DrawResourceKind::Model,
                    drawable_index: Some(0),
                    batch_index: 1,
                    first_index: 3,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 0,
                    vertex_count: 3,
                    material_index: Some(0),
                    material_bind_index: Some(1),
                    lightmap_texture_indices: Vec::new(),
                    lightmap_values: Vec::new(),
                },
                DrawResourceDesc {
                    kind: DrawResourceKind::World,
                    drawable_index: None,
                    batch_index: 2,
                    first_index: 6,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 0,
                    vertex_count: 3,
                    material_index: Some(1),
                    material_bind_index: Some(2),
                    lightmap_texture_indices: Vec::new(),
                    lightmap_values: Vec::new(),
                },
            ],
            ..SceneResourceBlueprint::default()
        };

        let plan = build_scene_draw_pass_plan(&blueprint);

        assert_eq!(plan.items.len(), 3);
        assert_eq!(
            plan.items[0].pipeline,
            RenderPipelineKind::WorldFullyLitAdditive
        );
        assert_eq!(plan.items[0].lightmap_binding_slot, None);
        assert!(plan.items[0].fully_lit);
        assert!(plan.items[0].add_blend);
        assert_eq!(
            plan.items[1].pipeline,
            RenderPipelineKind::WorldFullyLitAdditive
        );
        assert!(plan.items[1].fully_lit);
        assert!(plan.items[1].add_blend);
        assert_eq!(plan.items[2].pipeline, RenderPipelineKind::ModelSubtractive);
        assert!(plan.items[2].fully_lit);
        assert!(plan.items[2].sub_blend);
    }

    #[test]
    fn draw_pass_plan_emits_lightmap_post_passes_after_bitmap_passes() {
        let blueprint = SceneResourceBlueprint {
            scene_name: "scene".to_owned(),
            material_binds: vec![MaterialBindContract {
                scope: MaterialBindScope::World,
                material_index: 0,
                name: "water".to_owned(),
                texture_indices: vec![0],
                passes: vec![
                    MaterialPassBindContract {
                        pass_index: 0,
                        texture_name: "water.tga".to_owned(),
                        texture_semantic: TextureSemantic::Bitmap,
                        texture_index: Some(0),
                        blend_mode: Some("modplusdest".to_owned()),
                        no_mip: false,
                        slide_uv_bits: [0.2f32.to_bits(), 0.1f32.to_bits()],
                        synthetic_default: false,
                    },
                    MaterialPassBindContract {
                        pass_index: 1,
                        texture_name: "$lightmap".to_owned(),
                        texture_semantic: TextureSemantic::Lightmap,
                        texture_index: None,
                        blend_mode: Some("modulatepost".to_owned()),
                        no_mip: false,
                        slide_uv_bits: [0.0f32.to_bits(), 0.0f32.to_bits()],
                        synthetic_default: false,
                    },
                ],
                num_frames: 0,
                page_flip_ms: 0,
                glow_ramp_style: 0,
                flicker_style: 0,
                pass_count: 2,
                uses_lightmap: true,
                uses_lightadd: false,
                fully_lit: false,
                add_blend: false,
                sub_blend: false,
                alpha_test: false,
                masked: false,
            }],
            draws: vec![DrawResourceDesc {
                kind: DrawResourceKind::World,
                drawable_index: None,
                batch_index: 0,
                first_index: 0,
                index_count: 3,
                base_vertex: 0,
                first_vertex: 0,
                vertex_count: 3,
                material_index: Some(0),
                material_bind_index: Some(0),
                lightmap_texture_indices: vec![2],
                lightmap_values: vec![42],
            }],
            ..SceneResourceBlueprint::default()
        };

        let plan = build_scene_draw_pass_plan(&blueprint);

        assert_eq!(plan.items.len(), 2);
        assert_eq!(plan.world_items, 2);
        assert_eq!(plan.missing_bitmap_textures, 0);
        assert_eq!(
            plan.items[0].pipeline,
            RenderPipelineKind::WorldFullyLitModPlusDest
        );
        assert!(plan.items[0].fully_lit);
        assert!(plan.items[0].mod_plus_dest);
        assert!(!plan.items[0].add_blend);
        assert_eq!(plan.items[0].lightmap_binding_slot, None);
        assert_eq!(
            plan.items[1].pipeline,
            RenderPipelineKind::WorldLightmapModulate
        );
        assert_eq!(plan.items[1].lightmap_texture_index, Some(2));
        assert_eq!(plan.items[1].lightmap_value, Some(42));
        assert_eq!(plan.items[1].lightmap_binding_slot, Some(0));
    }

    #[test]
    fn draw_pass_plan_classifies_modplusdest_and_saturate_decal() {
        let blueprint = SceneResourceBlueprint {
            scene_name: "scene".to_owned(),
            material_binds: vec![
                MaterialBindContract {
                    scope: MaterialBindScope::World,
                    material_index: 0,
                    name: "water".to_owned(),
                    texture_indices: vec![0],
                    passes: vec![MaterialPassBindContract {
                        pass_index: 0,
                        texture_name: "water.tga".to_owned(),
                        texture_semantic: TextureSemantic::Bitmap,
                        texture_index: Some(0),
                        blend_mode: Some("full_modplusdest".to_owned()),
                        no_mip: false,
                        slide_uv_bits: [0.0f32.to_bits(), 0.0f32.to_bits()],
                        synthetic_default: false,
                    }],
                    num_frames: 0,
                    page_flip_ms: 0,
                    glow_ramp_style: 0,
                    flicker_style: 0,
                    pass_count: 1,
                    uses_lightmap: false,
                    uses_lightadd: false,
                    fully_lit: false,
                    add_blend: false,
                    sub_blend: false,
                    alpha_test: false,
                    masked: false,
                },
                MaterialBindContract {
                    scope: MaterialBindScope::World,
                    material_index: 1,
                    name: "blood_decal".to_owned(),
                    texture_indices: vec![1],
                    passes: vec![MaterialPassBindContract {
                        pass_index: 0,
                        texture_name: "blood.tga".to_owned(),
                        texture_semantic: TextureSemantic::Bitmap,
                        texture_index: Some(1),
                        blend_mode: Some("saturate_decal".to_owned()),
                        no_mip: false,
                        slide_uv_bits: [0.0f32.to_bits(), 0.0f32.to_bits()],
                        synthetic_default: false,
                    }],
                    num_frames: 0,
                    page_flip_ms: 0,
                    glow_ramp_style: 0,
                    flicker_style: 0,
                    pass_count: 1,
                    uses_lightmap: false,
                    uses_lightadd: false,
                    fully_lit: false,
                    add_blend: false,
                    sub_blend: false,
                    alpha_test: false,
                    masked: false,
                },
            ],
            draws: vec![
                DrawResourceDesc {
                    kind: DrawResourceKind::World,
                    drawable_index: None,
                    batch_index: 0,
                    first_index: 0,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 0,
                    vertex_count: 3,
                    material_index: Some(0),
                    material_bind_index: Some(0),
                    lightmap_texture_indices: Vec::new(),
                    lightmap_values: Vec::new(),
                },
                DrawResourceDesc {
                    kind: DrawResourceKind::World,
                    drawable_index: None,
                    batch_index: 1,
                    first_index: 3,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 0,
                    vertex_count: 3,
                    material_index: Some(1),
                    material_bind_index: Some(1),
                    lightmap_texture_indices: Vec::new(),
                    lightmap_values: Vec::new(),
                },
            ],
            ..SceneResourceBlueprint::default()
        };

        let plan = build_scene_draw_pass_plan(&blueprint);

        assert_eq!(
            plan.items[0].pipeline,
            RenderPipelineKind::WorldFullyLitModPlusDest
        );
        assert!(plan.items[0].fully_lit);
        assert!(plan.items[0].mod_plus_dest);
        assert_eq!(
            plan.items[1].pipeline,
            RenderPipelineKind::WorldFullyLitSaturateDecal
        );
        assert!(plan.items[1].fully_lit);
        assert!(plan.items[1].saturate_decal);
    }

    #[test]
    fn draw_pass_plan_classifies_fullmodulate_as_modulate_layer() {
        let blueprint = SceneResourceBlueprint {
            scene_name: "scene".to_owned(),
            material_binds: vec![MaterialBindContract {
                scope: MaterialBindScope::World,
                material_index: 0,
                name: "judithWater".to_owned(),
                texture_indices: vec![0, 1],
                passes: vec![
                    MaterialPassBindContract {
                        pass_index: 0,
                        texture_name: "opaqueWater1_b.tga".to_owned(),
                        texture_semantic: TextureSemantic::Bitmap,
                        texture_index: Some(0),
                        blend_mode: Some("rgb".to_owned()),
                        no_mip: false,
                        slide_uv_bits: [0.2f32.to_bits(), 0.1f32.to_bits()],
                        synthetic_default: false,
                    },
                    MaterialPassBindContract {
                        pass_index: 1,
                        texture_name: "opaqueWater2_b.tga".to_owned(),
                        texture_semantic: TextureSemantic::Bitmap,
                        texture_index: Some(1),
                        blend_mode: Some("fullmodulate".to_owned()),
                        no_mip: false,
                        slide_uv_bits: [0.0f32.to_bits(), (-0.2f32).to_bits()],
                        synthetic_default: false,
                    },
                ],
                num_frames: 0,
                page_flip_ms: 0,
                glow_ramp_style: 0,
                flicker_style: 0,
                pass_count: 2,
                uses_lightmap: false,
                uses_lightadd: false,
                fully_lit: false,
                add_blend: false,
                sub_blend: false,
                alpha_test: false,
                masked: false,
            }],
            draws: vec![DrawResourceDesc {
                kind: DrawResourceKind::World,
                drawable_index: None,
                batch_index: 0,
                first_index: 0,
                index_count: 3,
                base_vertex: 0,
                first_vertex: 0,
                vertex_count: 3,
                material_index: Some(0),
                material_bind_index: Some(0),
                lightmap_texture_indices: Vec::new(),
                lightmap_values: Vec::new(),
            }],
            ..SceneResourceBlueprint::default()
        };

        let plan = build_scene_draw_pass_plan(&blueprint);

        assert_eq!(plan.items.len(), 2);
        assert_eq!(plan.items[0].pipeline, RenderPipelineKind::World);
        assert_eq!(
            plan.items[1].pipeline,
            RenderPipelineKind::WorldFullyLitModulate
        );
        assert!(plan.items[1].modulate);
        assert_eq!(
            plan.items[0].slide_uv_bits,
            [0.2f32.to_bits(), 0.1f32.to_bits()]
        );
        assert_eq!(
            plan.items[1].slide_uv_bits,
            [0.0f32.to_bits(), (-0.2f32).to_bits()]
        );
    }

    #[test]
    fn draw_pass_plan_reports_missing_bind_inputs() {
        let blueprint = SceneResourceBlueprint {
            scene_name: "scene".to_owned(),
            material_binds: vec![
                MaterialBindContract {
                    scope: MaterialBindScope::World,
                    material_index: 0,
                    name: "world".to_owned(),
                    texture_indices: vec![0],
                    passes: Vec::new(),
                    num_frames: 0,
                    page_flip_ms: 0,
                    glow_ramp_style: 0,
                    flicker_style: 0,
                    pass_count: 1,
                    uses_lightmap: true,
                    uses_lightadd: false,
                    fully_lit: false,
                    add_blend: false,
                    sub_blend: false,
                    alpha_test: false,
                    masked: false,
                },
                MaterialBindContract {
                    scope: MaterialBindScope::Model { drawable_index: 0 },
                    material_index: 0,
                    name: "model".to_owned(),
                    texture_indices: Vec::new(),
                    passes: Vec::new(),
                    num_frames: 0,
                    page_flip_ms: 0,
                    glow_ramp_style: 0,
                    flicker_style: 0,
                    pass_count: 1,
                    uses_lightmap: false,
                    uses_lightadd: false,
                    fully_lit: false,
                    add_blend: false,
                    sub_blend: false,
                    alpha_test: false,
                    masked: false,
                },
            ],
            draws: vec![
                DrawResourceDesc {
                    kind: DrawResourceKind::World,
                    drawable_index: None,
                    batch_index: 0,
                    first_index: 0,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 0,
                    vertex_count: 3,
                    material_index: Some(0),
                    material_bind_index: Some(9),
                    lightmap_texture_indices: Vec::new(),
                    lightmap_values: Vec::new(),
                },
                DrawResourceDesc {
                    kind: DrawResourceKind::World,
                    drawable_index: None,
                    batch_index: 1,
                    first_index: 0,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 0,
                    vertex_count: 3,
                    material_index: Some(0),
                    material_bind_index: Some(0),
                    lightmap_texture_indices: Vec::new(),
                    lightmap_values: Vec::new(),
                },
                DrawResourceDesc {
                    kind: DrawResourceKind::Model,
                    drawable_index: Some(0),
                    batch_index: 0,
                    first_index: 0,
                    index_count: 3,
                    base_vertex: 0,
                    first_vertex: 0,
                    vertex_count: 3,
                    material_index: Some(0),
                    material_bind_index: Some(1),
                    lightmap_texture_indices: Vec::new(),
                    lightmap_values: Vec::new(),
                },
            ],
            ..SceneResourceBlueprint::default()
        };

        let plan = build_scene_draw_pass_plan(&blueprint);

        assert_eq!(plan.missing_material_binds, 1);
        assert_eq!(plan.missing_lightmap_textures, 1);
        assert_eq!(plan.missing_bitmap_textures, 1);
        assert_eq!(plan.world_items, 2);
        assert_eq!(plan.model_items, 1);
    }
}
