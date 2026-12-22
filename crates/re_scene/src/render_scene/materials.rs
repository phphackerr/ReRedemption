//! Materials, render passes and texture requests.

use super::*;

// Modifier 0x13 is the inventory icon bitmap. It resolves into the icon
// bitmap while preserving the 0x11-authored grid dimensions.
pub(crate) const MOD_ITEM_ICON_BITMAP: u32 = 0x13;

// Modifier 0x51 is the actor runtime name. The cast list lowercases this
// name and uses it as the conversation speaker lookup key.
pub(crate) const MOD_ACTOR_CAST_NAME: u32 = 0x51;

// Modifier 0x52 is the 32-byte localization key. Rollovers resolve it
// through the string table and fall back to the template name when the
// key is empty.
pub(crate) const MOD_THING_DISPLAY_NAME: u32 = 0x52;

// Modifiers resolved through the string table:
// 0x21 -> custom display name; 0x22 -> description.
pub(crate) const MOD_ITEM_CUSTOM_NAME: u32 = 0x21;

pub(crate) const MOD_PARTICLE_EMITTER_NAME: u32 = 0x77;

pub(crate) const MOD_WEAPON_MESH_NAME: u32 = 0x33;

pub(crate) const MOD_ARMOR_MESH_NAME: u32 = 0x4f;

pub(crate) const WEAPON_ATTACK_FLAG_USE_ACTOR_MESH_NAME: u32 = 0x4000;

pub(crate) const RUNTIME_SHELL_MATERIAL_NAMES: &[&str] = &[
    "redCloudShell",
    "redCloudShell_b",
    "redCloudShell_g",
    "redCloudShell_y",
    "snakeSkinShell",
    "shellSprite_white",
    "shellSprite_blue",
    "white",
    "red",
    "BlueLightning",
    "iceShell",
    "LensFlare1_green",
    // The marks things leave on the walls.
    "BulletMark1",
    "ExplosionMark1",
    "DCLBloodSpatter2",
    "DCLBloodSpatter3",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderLevelMaterialPlan {
    pub world_material_index: u32,
    pub name: String,
    pub implied_from_tga: bool,
    pub texture_names: Vec<String>,
    pub pass_sources: Vec<RenderLevelMaterialPassSource>,
    pub default_slide_uv_bits: [u32; 2],
    pub num_frames: u32,
    pub page_flip_ms: u32,
    pub glow_ramp_style: u32,
    pub flicker_style: u32,
    pub uses_lightmap: bool,
    pub uses_lightadd: bool,
    pub fully_lit: bool,
    pub add_blend: bool,
    pub sub_blend: bool,
    pub alpha_test: bool,
    pub masked: bool,
    /// Its picture says how solid each of its spots is.
    pub see_through: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderLevelMaterialPassSource {
    pub pass_index: u32,
    pub texture_kind: RenderPassTextureKind,
    pub texture_name: String,
    pub blend_mode: Option<String>,
    pub no_mip: bool,
    pub slide_uv_bits: [u32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderPassTextureKind {
    Bitmap,
    Lightmap,
    LightAdd,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderLevelPassPlan {
    pub batch_index: u32,
    pub material_index: u32,
    pub pass_index: u32,
    pub texture_kind: RenderPassTextureKind,
    pub texture_name: String,
    pub blend_mode: Option<String>,
    pub no_mip: bool,
    pub slide_uv_bits: [u32; 2],
    pub synthetic_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderModelMaterialPlan {
    pub material_slot: Option<u32>,
    pub name: String,
    pub definition_loaded: bool,
    pub implied_from_tga: bool,
    pub texture_names: Vec<String>,
    pub pass_sources: Vec<RenderLevelMaterialPassSource>,
    pub default_slide_uv_bits: [u32; 2],
    pub texture_count: u32,
    pub pass_count: u32,
    pub num_frames: u32,
    pub page_flip_ms: u32,
    pub glow_ramp_style: u32,
    pub flicker_style: u32,
    pub fully_lit: bool,
    pub add_blend: bool,
    pub sub_blend: bool,
    pub alpha_test: bool,
    pub masked: bool,
    pub two_sided: bool,
    /// Whether only the front of a face is seen where no pass says otherwise.
    pub one_sided: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderModelPassPlan {
    pub batch_index: u32,
    pub material_index: u32,
    pub pass_index: u32,
    pub texture_kind: RenderPassTextureKind,
    pub texture_name: String,
    pub blend_mode: Option<String>,
    pub no_mip: bool,
    pub slide_uv_bits: [u32; 2],
    pub synthetic_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderMaterialPlan {
    pub material_name: String,
    pub implied_from_tga: bool,
    pub texture_names: Vec<String>,
    pub pass_texture_names: Vec<String>,
    pub pass_count: usize,
    pub from_model: bool,
    pub from_embedded_static: bool,
    pub from_level: bool,
}

pub(crate) fn item_modifier_name(modifiers: &[NotModifier], modifier_type: u32) -> [u8; 32] {
    let mut name = [0u8; 32];
    let Some(modifier) = modifiers
        .iter()
        .rev()
        .find(|modifier| modifier.modifier_type == modifier_type)
    else {
        return name;
    };
    for (dst, src) in name
        .iter_mut()
        .take(31)
        .zip(modifier.payload_string.as_bytes().iter().copied())
    {
        *dst = src;
    }
    name
}

pub(crate) fn scene_level_name_candidate(scene_name: &str) -> Option<String> {
    let stem = re_core::path::without_extension(
        scene_name.rsplit(['\\', '/']).next().unwrap_or(scene_name),
    );
    (!stem.is_empty()).then_some(stem)
}

pub(crate) fn is_item_effect_name_modifier(modifier_type: u32) -> bool {
    (0xa6..=0xca).contains(&modifier_type) && (modifier_type - 0xa6) % 4 == 0
}

pub(crate) fn actor_body_model_name(
    provider: &AssetProvider,
    render_refs: &crate::templates::RenderTemplateRefs,
    thing_type: Option<u32>,
    armor_suffix: Option<&str>,
) -> String {
    let base_model = render_refs.model_name.clone();
    if !render_refs.has_model_ref || !is_actor_render_thing_type(thing_type) {
        return base_model;
    }
    let Some(armor_suffix) = armor_suffix else {
        return base_model;
    };
    if armor_suffix.trim().is_empty() {
        return base_model;
    }

    let candidate = format!(
        "{}_{}",
        normalized_model_stem(&base_model),
        armor_suffix.trim()
    );
    if provider.exists(
        re_core::path::with_extension(&candidate, ".nod"),
        AssetClass::Model,
    ) {
        candidate
    } else {
        base_model
    }
}

pub(crate) fn actor_weapon_model_name(
    actor_model_name: &str,
    weapon_mesh_stem: &str,
    attack_flags: u32,
    appearance_index: u32,
) -> String {
    if (attack_flags & WEAPON_ATTACK_FLAG_USE_ACTOR_MESH_NAME) != 0 {
        format!(
            "{}_{}",
            normalized_model_stem(actor_model_name),
            weapon_mesh_stem
        )
    } else {
        format!("{weapon_mesh_stem}_{appearance_index}")
    }
}

pub(crate) fn append_model_material(
    provider: &AssetProvider,
    batch: &RenderModelBatch,
    materials: &mut Vec<RenderModelMaterialPlan>,
    material_index_map: &mut BTreeMap<String, u32>,
    cache: &mut RenderSceneBuildCache,
) -> Result<(), DataError> {
    let Some(material_name) = &batch.material_name else {
        return Ok(());
    };
    let key = material_name.to_ascii_lowercase();
    if material_index_map.contains_key(&key) {
        return Ok(());
    }

    let material = load_model_material_plan(provider, batch.material_id, material_name, cache)?;
    let material_index = checked_u32(materials.len(), "model material index")?;
    materials.push(material);
    material_index_map.insert(key, material_index);
    Ok(())
}

pub(crate) fn load_model_material_plan(
    provider: &AssetProvider,
    material_id: i32,
    material_name: &str,
    cache: &mut RenderSceneBuildCache,
) -> Result<RenderModelMaterialPlan, DataError> {
    let key = format!("{}:{}", material_id, material_name.to_ascii_lowercase());
    if let Some(material) = cache.model_material_plans.get(&key) {
        return Ok(material.clone());
    }

    let path = re_core::path::with_extension(material_name, ".nam");
    let mut material = match provider.open(&path, AssetClass::Material) {
        Ok(blob) => {
            let text = String::from_utf8_lossy(&blob.bytes);
            let material_definition = parse_nam(&text)?;
            let texture_names = material_texture_names(&material_definition, material_name);
            let pass_sources = material_pass_sources(&material_definition);
            RenderModelMaterialPlan {
                material_slot: (material_id >= 0).then_some(material_id as u32),
                name: material_name.to_owned(),
                definition_loaded: true,
                implied_from_tga: false,
                texture_count: checked_u32(texture_names.len(), "model material texture count")?,
                pass_count: checked_u32(pass_sources.len(), "model material pass count")?,
                num_frames: material_definition.num_frames,
                page_flip_ms: material_definition.page_flip_ms,
                glow_ramp_style: material_definition.glow_ramp,
                flicker_style: material_definition.flicker,
                fully_lit: material_definition.fully_lit,
                add_blend: material_definition.add_blend,
                sub_blend: material_definition.sub_blend,
                alpha_test: material_definition.alpha_test,
                masked: material_definition.masked,
                two_sided: material_definition.two_sided,
                one_sided: false,
                texture_names,
                pass_sources,
                default_slide_uv_bits: slide_uv_bits_for_pass(&material_definition, 0),
            }
        }
        Err(re_assets::AssetError::NotFound { .. }) => RenderModelMaterialPlan {
            material_slot: (material_id >= 0).then_some(material_id as u32),
            name: material_name.to_owned(),
            definition_loaded: true,
            implied_from_tga: true,
            texture_names: vec![implied_model_material_texture_name(material_name)],
            pass_sources: Vec::new(),
            default_slide_uv_bits: [0.0f32.to_bits(), 0.0f32.to_bits()],
            texture_count: 1,
            pass_count: 0,
            num_frames: 0,
            page_flip_ms: 0,
            glow_ramp_style: 0,
            flicker_style: 0,
            fully_lit: false,
            add_blend: false,
            sub_blend: false,
            alpha_test: false,
            masked: false,
            two_sided: false,
            one_sided: false,
        },
        Err(error) => return Err(error.into()),
    };
    material.one_sided = shows_front_faces_only(&material, || {
        material
            .texture_names
            .first()
            .is_some_and(|texture| texture_has_alpha(provider, texture))
    });
    cache.model_material_plans.insert(key, material.clone());
    Ok(material)
}

pub(crate) fn implied_model_material_texture_name(material_name: &str) -> String {
    // Resource.nob contains one malformed high-detail material slot:
    // Stakegun_0.nod names its stake mesh "stake_stake", while every other
    // stakegun LOD and stake model names the same material "stake" and only
    // 3d/Materials/stake.tga exists. Preserve that shipped alias explicitly
    // rather than applying a global underscore heuristic.
    if material_name.eq_ignore_ascii_case("stake_stake") {
        return "stake.tga".to_owned();
    }
    re_core::path::with_extension(&re_core::path::without_extension(material_name), ".tga")
}

pub(crate) fn append_model_passes_for_batch(
    material: &RenderModelMaterialPlan,
    material_index: u32,
    batch_index: u32,
    passes: &mut Vec<RenderModelPassPlan>,
) -> Result<(), DataError> {
    if !material.pass_sources.is_empty() {
        for pass in &material.pass_sources {
            passes.push(RenderModelPassPlan {
                batch_index,
                material_index,
                pass_index: pass.pass_index,
                texture_kind: pass.texture_kind,
                texture_name: pass.texture_name.clone(),
                blend_mode: pass.blend_mode.clone(),
                no_mip: pass.no_mip,
                slide_uv_bits: pass.slide_uv_bits,
                synthetic_default: false,
            });
        }
        return Ok(());
    }

    if material.definition_loaded {
        if let Some(texture_name) = material.texture_names.first() {
            passes.push(RenderModelPassPlan {
                batch_index,
                material_index,
                pass_index: 0,
                texture_kind: RenderPassTextureKind::Bitmap,
                texture_name: texture_name.clone(),
                blend_mode: None,
                no_mip: false,
                slide_uv_bits: material.default_slide_uv_bits,
                synthetic_default: true,
            });
        }
    }
    Ok(())
}

pub(crate) fn material_name_for_group(model: &NodModel, group: &NodMeshGroup) -> Option<String> {
    if group.material_id >= 0 && (group.material_id as usize) < model.materials.len() {
        Some(model.materials[group.material_id as usize].clone())
    } else {
        None
    }
}

pub(crate) fn static_material_name_for_group(
    model: &NsdStaticModel,
    group: &re_formats::NsdStaticGroup,
) -> Option<String> {
    if group.material_id >= 0 && (group.material_id as usize) < model.materials.len() {
        Some(model.materials[group.material_id as usize].clone())
    } else {
        None
    }
}

pub(crate) fn append_level_material(
    provider: &AssetProvider,
    world: &NilWorld,
    world_material_index: u32,
    materials: &mut Vec<RenderLevelMaterialPlan>,
    material_index_map: &mut BTreeMap<u32, u32>,
    cache: &mut RenderSceneBuildCache,
) -> Result<(), DataError> {
    if material_index_map.contains_key(&world_material_index) {
        return Ok(());
    }

    let material_name = world
        .materials
        .get(world_material_index as usize)
        .ok_or_else(|| {
            DataError::RenderScene(format!(
                "NIL material index {world_material_index} is out of bounds"
            ))
        })?;
    let material = load_level_material_plan(provider, world_material_index, material_name, cache)?;
    let render_material_index = checked_u32(materials.len(), "render material index")?;
    materials.push(material);
    material_index_map.insert(world_material_index, render_material_index);
    Ok(())
}

pub(crate) fn load_level_material_plan(
    provider: &AssetProvider,
    world_material_index: u32,
    material_name: &str,
    cache: &mut RenderSceneBuildCache,
) -> Result<RenderLevelMaterialPlan, DataError> {
    let key = format!(
        "{}:{}",
        world_material_index,
        material_name.to_ascii_lowercase()
    );
    if let Some(material) = cache.level_material_plans.get(&key) {
        return Ok(material.clone());
    }

    let path = re_core::path::with_extension(material_name, ".nam");
    let mut material = match provider.open(&path, AssetClass::Material) {
        Ok(blob) => {
            let text = String::from_utf8_lossy(&blob.bytes);
            let material = parse_nam(&text)?;
            let texture_names = material_texture_names(&material, material_name);
            let pass_sources = material_pass_sources(&material);
            let (uses_lightmap, uses_lightadd) = detect_material_light_modes(&material);
            RenderLevelMaterialPlan {
                world_material_index,
                name: material_name.to_owned(),
                implied_from_tga: false,
                texture_names,
                pass_sources,
                default_slide_uv_bits: slide_uv_bits_for_pass(&material, 0),
                num_frames: material.num_frames,
                page_flip_ms: material.page_flip_ms,
                glow_ramp_style: material.glow_ramp,
                flicker_style: material.flicker,
                uses_lightmap,
                uses_lightadd,
                fully_lit: material.fully_lit,
                add_blend: material.add_blend,
                sub_blend: material.sub_blend,
                alpha_test: material.alpha_test,
                masked: material.masked,
                see_through: false,
            }
        }
        Err(re_assets::AssetError::NotFound { .. }) => RenderLevelMaterialPlan {
            world_material_index,
            name: material_name.to_owned(),
            implied_from_tga: true,
            texture_names: vec![re_core::path::with_extension(
                &re_core::path::without_extension(material_name),
                ".tga",
            )],
            pass_sources: Vec::new(),
            default_slide_uv_bits: [0.0f32.to_bits(), 0.0f32.to_bits()],
            num_frames: 0,
            page_flip_ms: 0,
            glow_ramp_style: 0,
            flicker_style: 0,
            uses_lightmap: false,
            uses_lightadd: false,
            fully_lit: false,
            add_blend: false,
            sub_blend: false,
            alpha_test: false,
            masked: false,
            see_through: false,
        },
        Err(error) => return Err(error.into()),
    };
    material.see_through = material
        .texture_names
        .first()
        .is_some_and(|texture| texture_has_alpha(provider, texture));
    cache.level_material_plans.insert(key, material.clone());
    Ok(material)
}

/// Whether a material hides the back of the faces it is on. Light added to the picture or taken
/// from it, and a texture with a see-through part, show both sides, and so does a plain
/// material said to be two-sided.
pub(crate) fn shows_front_faces_only(
    material: &RenderModelMaterialPlan,
    texture_has_alpha: impl FnOnce() -> bool,
) -> bool {
    if material.add_blend || material.sub_blend {
        false
    } else if material.masked {
        true
    } else {
        (material.fully_lit || !material.two_sided) && !texture_has_alpha()
    }
}

fn texture_has_alpha(provider: &AssetProvider, texture_name: &str) -> bool {
    let path = re_core::path::with_extension(texture_name, ".tga");
    provider
        .open(&path, AssetClass::Material)
        .is_ok_and(|blob| re_formats::tga_has_alpha(&blob.bytes))
}

pub(crate) fn append_level_passes_for_batch(
    material: &RenderLevelMaterialPlan,
    material_index: u32,
    batch_index: u32,
    passes: &mut Vec<RenderLevelPassPlan>,
) -> Result<(), DataError> {
    if !material.pass_sources.is_empty() {
        for pass in &material.pass_sources {
            passes.push(RenderLevelPassPlan {
                batch_index,
                material_index,
                pass_index: pass.pass_index,
                texture_kind: pass.texture_kind,
                texture_name: pass.texture_name.clone(),
                blend_mode: pass.blend_mode.clone(),
                no_mip: pass.no_mip,
                slide_uv_bits: pass.slide_uv_bits,
                synthetic_default: false,
            });
        }
        return Ok(());
    }

    passes.push(RenderLevelPassPlan {
        batch_index,
        material_index,
        pass_index: 0,
        texture_kind: RenderPassTextureKind::Bitmap,
        texture_name: material.texture_names.first().cloned().unwrap_or_default(),
        blend_mode: None,
        no_mip: false,
        slide_uv_bits: material.default_slide_uv_bits,
        synthetic_default: true,
    });
    Ok(())
}

pub(crate) fn slide_uv_bits_for_pass(material: &NamMaterial, pass_index: u32) -> [u32; 2] {
    material
        .slides
        .iter()
        .find(|slide| slide.pass_index == pass_index)
        .map(|slide| [slide.du.to_bits(), slide.dv.to_bits()])
        .unwrap_or([0.0f32.to_bits(), 0.0f32.to_bits()])
}

pub(crate) fn material_pass_sources(material: &NamMaterial) -> Vec<RenderLevelMaterialPassSource> {
    if !material.passes.is_empty() {
        return material
            .passes
            .iter()
            .map(|pass| RenderLevelMaterialPassSource {
                pass_index: pass.pass_index,
                texture_kind: pass.texture_kind.into(),
                texture_name: pass.texture_name.clone(),
                blend_mode: pass.blend_mode.clone(),
                no_mip: pass.no_mip,
                slide_uv_bits: slide_uv_bits_for_pass(material, pass.pass_index),
            })
            .collect();
    }

    let Some(glow_texture) = material.glow_maps.last() else {
        return Vec::new();
    };
    let mut passes = Vec::with_capacity(2);
    if let Some(base_texture) = material.textures.first() {
        passes.push(RenderLevelMaterialPassSource {
            pass_index: 0,
            texture_kind: RenderPassTextureKind::Bitmap,
            texture_name: base_texture.clone(),
            blend_mode: None,
            no_mip: false,
            slide_uv_bits: slide_uv_bits_for_pass(material, 0),
        });
    }
    passes.push(RenderLevelMaterialPassSource {
        pass_index: 1,
        texture_kind: RenderPassTextureKind::Bitmap,
        texture_name: glow_texture.clone(),
        blend_mode: Some("glow".to_owned()),
        no_mip: false,
        slide_uv_bits: [0.0f32.to_bits(), 0.0f32.to_bits()],
    });
    passes
}

#[derive(Debug, Clone, Default)]
pub(crate) struct MaterialDefinitionStats {
    pub(crate) implied_from_tga: bool,
    pub(crate) texture_names: Vec<String>,
    pub(crate) pass_texture_names: Vec<String>,
    pub(crate) pass_count: usize,
}

pub(crate) fn load_material_definition_stats(
    provider: &AssetProvider,
    material_name: &str,
    cache: &mut RenderSceneBuildCache,
) -> Result<MaterialDefinitionStats, DataError> {
    let key = material_name.to_ascii_lowercase();
    if let Some(definition) = cache.material_definition_stats.get(&key) {
        return Ok(definition.clone());
    }

    let path = re_core::path::with_extension(material_name, ".nam");
    let definition = match provider.open(&path, AssetClass::Material) {
        Ok(blob) => {
            let text = String::from_utf8_lossy(&blob.bytes);
            let material = parse_nam(&text)?;
            let texture_names = material_texture_names(&material, material_name);
            let pass_texture_names = material_pass_texture_names(&material);
            MaterialDefinitionStats {
                implied_from_tga: false,
                texture_names,
                pass_texture_names,
                pass_count: material.passes.len(),
            }
        }
        Err(re_assets::AssetError::NotFound { .. }) => MaterialDefinitionStats {
            implied_from_tga: true,
            texture_names: vec![re_core::path::with_extension(
                &re_core::path::without_extension(material_name),
                ".tga",
            )],
            pass_texture_names: Vec::new(),
            pass_count: 0,
        },
        Err(error) => return Err(error.into()),
    };

    cache
        .material_definition_stats
        .insert(key, definition.clone());
    Ok(definition)
}

pub(crate) fn material_texture_names(material: &NamMaterial, material_name: &str) -> Vec<String> {
    let mut texture_names = Vec::new();
    if let Some(pass_texture) = first_bitmap_pass_texture(material) {
        append_unique_texture_name(&mut texture_names, pass_texture);
    }
    for texture in material
        .textures
        .iter()
        .chain(material.glow_maps.iter())
        .chain(material.detail_maps.iter())
    {
        append_unique_texture_name(&mut texture_names, texture);
    }
    if texture_names.is_empty() {
        texture_names.push(re_core::path::with_extension(
            &re_core::path::without_extension(material_name),
            ".tga",
        ));
    }
    texture_names
}

pub(crate) fn append_unique_texture_name(texture_names: &mut Vec<String>, texture_name: &str) {
    if !texture_name.is_empty()
        && !texture_names
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(texture_name))
    {
        texture_names.push(texture_name.to_owned());
    }
}

pub(crate) fn material_pass_texture_names(material: &NamMaterial) -> Vec<String> {
    material
        .passes
        .iter()
        .filter(|pass| pass.texture_kind == NamPassTextureKind::Bitmap)
        .map(|pass| pass.texture_name.clone())
        .collect()
}

pub(crate) fn first_bitmap_pass_texture(material: &NamMaterial) -> Option<&String> {
    material
        .passes
        .iter()
        .find(|pass| {
            pass.texture_kind == NamPassTextureKind::Bitmap && !pass.texture_name.is_empty()
        })
        .map(|pass| &pass.texture_name)
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RenderMaterialBinding {
    pub(crate) material_name: String,
    pub(crate) from_model: bool,
    pub(crate) from_embedded_static: bool,
    pub(crate) from_level: bool,
}

pub(crate) fn append_material_binding(
    materials: &mut BTreeMap<String, RenderMaterialBinding>,
    material_name: &str,
    from_model: bool,
    from_embedded_static: bool,
    from_level: bool,
) {
    if material_name.is_empty() {
        return;
    }
    let key = material_name.to_ascii_lowercase();
    let binding = materials.entry(key).or_default();
    if binding.material_name.is_empty() {
        binding.material_name = material_name.to_owned();
    }
    binding.from_model |= from_model;
    binding.from_embedded_static |= from_embedded_static;
    binding.from_level |= from_level;
}

impl RenderSceneBuildCache {
    pub fn cached_material_count(&self) -> usize {
        self.level_material_plans.len()
            + self.model_material_plans.len()
            + self.material_definition_stats.len()
    }
}
