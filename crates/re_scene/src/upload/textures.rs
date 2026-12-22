//! Texture and material requests for upload.

use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialUploadDesc {
    pub name: String,
    pub texture_names: Vec<String>,
    pub passes: Vec<MaterialPassUploadDesc>,
    pub num_frames: u32,
    pub page_flip_ms: u32,
    pub glow_ramp_style: u32,
    pub flicker_style: u32,
    pub pass_count: usize,
    pub implied_from_tga: bool,
    pub uses_lightmap: bool,
    pub uses_lightadd: bool,
    pub fully_lit: bool,
    pub add_blend: bool,
    pub sub_blend: bool,
    pub alpha_test: bool,
    pub masked: bool,
    pub one_sided: bool,
    pub see_through: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialPassUploadDesc {
    pub pass_index: u32,
    pub texture_name: String,
    pub texture_semantic: TextureSemantic,
    pub blend_mode: Option<String>,
    pub no_mip: bool,
    pub slide_uv_bits: [u32; 2],
    pub synthetic_default: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TextureSemantic {
    Bitmap,
    Lightmap,
    LightAdd,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextureUploadRequest {
    pub name: String,
    pub semantic: TextureSemantic,
    pub no_mip: bool,
    pub user_count: usize,
}

pub(crate) fn is_black_material_name(name: &str) -> bool {
    name.rsplit(['\\', '/'])
        .next()
        .is_some_and(|basename| basename.eq_ignore_ascii_case("black"))
}

pub(crate) fn world_batch_base_texture_name<'a>(
    batch: &WorldUploadBatch,
    materials: &'a [crate::RenderLevelMaterialPlan],
) -> Option<&'a str> {
    let material = materials.get(batch.material_index? as usize)?;
    material
        .pass_sources
        .iter()
        .find(|pass| pass.texture_kind == crate::RenderPassTextureKind::Bitmap)
        .map(|pass| pass.texture_name.as_str())
        .or_else(|| material.texture_names.first().map(String::as_str))
}

pub(crate) fn material_upload_passes(
    pass_sources: &[crate::RenderLevelMaterialPassSource],
    texture_names: &[String],
    synthesize_default: bool,
    default_slide_uv_bits: [u32; 2],
) -> Vec<MaterialPassUploadDesc> {
    let mut passes = pass_sources
        .iter()
        .map(|pass| MaterialPassUploadDesc {
            pass_index: pass.pass_index,
            texture_name: pass.texture_name.clone(),
            texture_semantic: texture_semantic_for_render_pass(pass.texture_kind),
            blend_mode: pass.blend_mode.clone(),
            no_mip: pass.no_mip,
            slide_uv_bits: pass.slide_uv_bits,
            synthetic_default: false,
        })
        .collect::<Vec<_>>();

    if synthesize_default {
        if let Some(texture_name) = texture_names.first() {
            passes.push(MaterialPassUploadDesc {
                pass_index: 0,
                texture_name: texture_name.clone(),
                texture_semantic: TextureSemantic::Bitmap,
                blend_mode: None,
                no_mip: false,
                slide_uv_bits: default_slide_uv_bits,
                synthetic_default: true,
            });
        }
    }

    passes
}

pub(crate) fn texture_semantic_for_render_pass(
    texture_kind: crate::RenderPassTextureKind,
) -> TextureSemantic {
    match texture_kind {
        crate::RenderPassTextureKind::Bitmap => TextureSemantic::Bitmap,
        crate::RenderPassTextureKind::Lightmap => TextureSemantic::Lightmap,
        crate::RenderPassTextureKind::LightAdd => TextureSemantic::LightAdd,
    }
}

pub(crate) fn collect_texture_requests(plan: &crate::RenderScenePlan) -> Vec<TextureUploadRequest> {
    let mut requests = BTreeMap::<(String, TextureSemantic), TextureUploadRequest>::new();
    let mut seen_materials = BTreeSet::<String>::new();

    if let Some(level) = &plan.level {
        for material in &level.render_materials {
            append_material_textures(&mut requests, &mut seen_materials, material);
            for pass in &material.pass_sources {
                append_pass_texture(
                    &mut requests,
                    pass.texture_kind,
                    &pass.texture_name,
                    pass.no_mip,
                );
            }
        }
    }

    for drawable in &plan.drawables {
        for material in &drawable.render_plan.materials {
            for texture in &material.texture_names {
                append_texture_request(&mut requests, texture, TextureSemantic::Bitmap, false);
            }
            for pass in &material.pass_sources {
                append_pass_texture(
                    &mut requests,
                    pass.texture_kind,
                    &pass.texture_name,
                    pass.no_mip,
                );
            }
        }
    }

    for material in &plan.shell_materials {
        for texture in &material.texture_names {
            append_texture_request(&mut requests, texture, TextureSemantic::Bitmap, false);
        }
        for pass in &material.pass_sources {
            append_pass_texture(
                &mut requests,
                pass.texture_kind,
                &pass.texture_name,
                pass.no_mip,
            );
        }
    }

    if let Some(sky) = &plan.sky {
        for material in &sky.render_plan.materials {
            for texture in &material.texture_names {
                append_texture_request(&mut requests, texture, TextureSemantic::Bitmap, false);
            }
            for pass in &material.pass_sources {
                append_pass_texture(
                    &mut requests,
                    pass.texture_kind,
                    &pass.texture_name,
                    pass.no_mip,
                );
            }
        }
    }

    if plan.level.is_some()
        && scene_world_dynamic_lights(plan)
            .iter()
            .any(|light| light.intensity > WORLD_DYNALIGHT_BLOB_THRESHOLD)
    {
        append_texture_request(
            &mut requests,
            WORLD_LIGHTBLOB_TEXTURE_NAME,
            TextureSemantic::Bitmap,
            false,
        );
    }

    if plan.level.is_some() && scene_has_shadow_casters(plan) {
        append_texture_request(
            &mut requests,
            WORLD_SHADOWBLOB_TEXTURE_NAME,
            TextureSemantic::Bitmap,
            false,
        );
    }

    let mut out = requests.into_values().collect::<Vec<_>>();
    out.sort_by(|left, right| {
        left.name
            .to_ascii_lowercase()
            .cmp(&right.name.to_ascii_lowercase())
            .then(left.semantic.cmp(&right.semantic))
    });
    out
}

pub(crate) fn append_material_textures(
    requests: &mut BTreeMap<(String, TextureSemantic), TextureUploadRequest>,
    seen_materials: &mut BTreeSet<String>,
    material: &crate::RenderLevelMaterialPlan,
) {
    if !seen_materials.insert(material.name.to_ascii_lowercase()) {
        return;
    }
    for texture in &material.texture_names {
        append_texture_request(requests, texture, TextureSemantic::Bitmap, false);
    }
}

pub(crate) fn append_pass_texture(
    requests: &mut BTreeMap<(String, TextureSemantic), TextureUploadRequest>,
    texture_kind: crate::RenderPassTextureKind,
    texture_name: &str,
    no_mip: bool,
) {
    let semantic = match texture_kind {
        crate::RenderPassTextureKind::Bitmap => TextureSemantic::Bitmap,
        crate::RenderPassTextureKind::Lightmap => TextureSemantic::Lightmap,
        crate::RenderPassTextureKind::LightAdd => TextureSemantic::LightAdd,
    };
    if semantic == TextureSemantic::Bitmap {
        append_texture_request(requests, texture_name, semantic, no_mip);
    }
}

pub(crate) fn append_texture_request(
    requests: &mut BTreeMap<(String, TextureSemantic), TextureUploadRequest>,
    texture_name: &str,
    semantic: TextureSemantic,
    no_mip: bool,
) {
    if texture_name.is_empty() {
        return;
    }
    let key = (texture_name.to_ascii_lowercase(), semantic);
    let request = requests.entry(key).or_insert_with(|| TextureUploadRequest {
        name: texture_name.to_owned(),
        semantic,
        no_mip,
        user_count: 0,
    });
    request.no_mip |= no_mip;
    request.user_count += 1;
}
