use re_assets::DataError;
use re_assets::{AssetClass, AssetError, AssetProvider, mount_default_game_data};
use re_core::normalize_asset_path;
use re_formats::{
    NamMaterial, NamPassTextureKind, NotTemplateFile, ParticleDefinitionRuntimeTable,
    ParticleEmitterRuntime, build_particle_definition_runtime_table, decode_tga, find_not_template,
    parse_nam, parse_npd,
};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParticleFxRuntimePlan {
    pub table_name: String,
    pub emitters: Vec<ParticleEmitterPlan>,
    pub materials: Vec<ParticleMaterialPlan>,
    pub textures: Vec<ParticleTexturePlan>,
    pub total_live_storage_bytes: u64,
    pub resolved_materials: usize,
    pub missing_materials: usize,
    pub resolved_templates: usize,
    pub missing_templates: usize,
    pub ready: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleEmitterPlan {
    pub emitter: ParticleEmitterRuntime,
    pub material_index: Option<usize>,
    pub material_blend: ParticleMaterialBlend,
    pub template_resolved: bool,
    pub texture_indices: Vec<usize>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ParticleMaterialBlend {
    #[default]
    Alpha,
    Additive,
    Subtractive,
    /// Added over the whole picture, seen through whatever stands before it.
    Glow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParticleMaterialPlan {
    pub name: String,
    pub implied_from_tga: bool,
    pub blend: ParticleMaterialBlend,
    pub texture_names: Vec<String>,
    pub pass_texture_names: Vec<String>,
    pub texture_indices: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParticleTexturePlan {
    pub name: String,
    pub loaded: bool,
    pub width: Option<u16>,
    pub height: Option<u16>,
    pub rgba_byte_len: Option<usize>,
    pub user_count: usize,
}

pub fn ensure_particle_texture(plan: &mut ParticleFxRuntimePlan, name: &str) -> usize {
    if let Some(index) = plan
        .textures
        .iter()
        .position(|texture| texture.name.eq_ignore_ascii_case(name))
    {
        return index;
    }
    let index = plan.textures.len();
    plan.textures.push(ParticleTexturePlan {
        name: name.to_owned(),
        loaded: false,
        width: None,
        height: None,
        rgba_byte_len: None,
        user_count: 1,
    });
    index
}

pub fn ensure_particle_material(
    provider: &AssetProvider,
    plan: &mut ParticleFxRuntimePlan,
    name: &str,
) -> Result<usize, DataError> {
    if let Some(index) = plan
        .materials
        .iter()
        .position(|material| material.name.eq_ignore_ascii_case(name))
    {
        return Ok(index);
    }
    let mut material = load_particle_material_plan(provider, name)?;
    for texture_name in material
        .texture_names
        .iter()
        .chain(material.pass_texture_names.iter())
    {
        let texture_index = ensure_particle_texture(plan, texture_name);
        if !material.texture_indices.contains(&texture_index) {
            material.texture_indices.push(texture_index);
        }
    }
    let index = plan.materials.len();
    plan.materials.push(material);
    Ok(index)
}

pub fn build_particle_fx_runtime_plan_from_game_data(
    root: impl AsRef<Path>,
) -> Result<ParticleFxRuntimePlan, DataError> {
    let mut provider = AssetProvider::new();
    mount_default_game_data(&mut provider, root)?;
    let template_files = crate::templates::load_default_template_files(&provider)?;
    build_particle_fx_runtime_plan(&provider, &template_files)
}

pub fn build_particle_fx_runtime_plan(
    provider: &AssetProvider,
    template_files: &[NotTemplateFile],
) -> Result<ParticleFxRuntimePlan, DataError> {
    let blob = provider.open("game.npd", AssetClass::Misc)?;
    let table = parse_npd(&blob.resolved_path, &blob.bytes)?;
    build_particle_fx_runtime_plan_from_table(provider, template_files, &table)
}

pub fn build_particle_fx_runtime_plan_from_table(
    provider: &AssetProvider,
    template_files: &[NotTemplateFile],
    table: &re_formats::ParticleDefinitionTable,
) -> Result<ParticleFxRuntimePlan, DataError> {
    let runtime_table = build_particle_definition_runtime_table(table);
    build_particle_fx_runtime_plan_from_runtime_table(provider, template_files, &runtime_table)
}

fn build_particle_fx_runtime_plan_from_runtime_table(
    provider: &AssetProvider,
    template_files: &[NotTemplateFile],
    runtime_table: &ParticleDefinitionRuntimeTable,
) -> Result<ParticleFxRuntimePlan, DataError> {
    let mut plan = ParticleFxRuntimePlan {
        table_name: runtime_table.name.clone(),
        ..ParticleFxRuntimePlan::default()
    };
    let mut material_indices = BTreeMap::<String, usize>::new();
    let mut texture_indices = BTreeMap::<String, usize>::new();

    for emitter in &runtime_table.emitters {
        let material_index = if emitter.has_material {
            let key = normalize_asset_path(&emitter.material_name);
            if let Some(index) = material_indices.get(&key).copied() {
                plan.resolved_materials += 1;
                Some(index)
            } else {
                match load_particle_material_plan(provider, &emitter.material_name) {
                    Ok(mut material) => {
                        for texture_name in material
                            .texture_names
                            .iter()
                            .chain(material.pass_texture_names.iter())
                        {
                            let texture_index = append_particle_texture(
                                provider,
                                texture_name,
                                &mut plan.textures,
                                &mut texture_indices,
                            );
                            if !material.texture_indices.contains(&texture_index) {
                                material.texture_indices.push(texture_index);
                            }
                        }
                        let index = plan.materials.len();
                        material_indices.insert(key, index);
                        plan.materials.push(material);
                        plan.resolved_materials += 1;
                        Some(index)
                    }
                    Err(DataError::Assets(AssetError::NotFound { .. })) => {
                        plan.missing_materials += 1;
                        None
                    }
                    Err(error) => return Err(error),
                }
            }
        } else {
            None
        };

        let texture_indices_for_emitter = material_index
            .and_then(|index| plan.materials.get(index))
            .map(|material| material.texture_indices.clone())
            .unwrap_or_default();
        let template_resolved = if emitter.has_template {
            if find_not_template(template_files, &emitter.template_name).is_some() {
                plan.resolved_templates += 1;
                true
            } else {
                plan.missing_templates += 1;
                false
            }
        } else {
            false
        };
        plan.total_live_storage_bytes += u64::from(emitter.estimated_live_storage_bytes);
        let material_blend = material_index
            .and_then(|index| plan.materials.get(index))
            .map(|material| material.blend)
            .unwrap_or_default();

        plan.emitters.push(ParticleEmitterPlan {
            emitter: emitter.clone(),
            material_index,
            material_blend,
            template_resolved,
            texture_indices: texture_indices_for_emitter,
        });
    }

    plan.ready = !plan.emitters.is_empty()
        && plan.missing_materials == 0
        && plan.missing_templates == 0
        && plan.textures.iter().all(|texture| texture.loaded);
    Ok(plan)
}

fn load_particle_material_plan(
    provider: &AssetProvider,
    material_name: &str,
) -> Result<ParticleMaterialPlan, DataError> {
    let resolved_material_name = particle_material_alias(material_name);
    let path = re_core::path::with_extension(resolved_material_name, ".nam");
    let blob = match provider.open(&path, AssetClass::Material) {
        Ok(blob) => blob,
        Err(AssetError::NotFound { .. }) => {
            return Ok(ParticleMaterialPlan {
                name: material_name.to_owned(),
                implied_from_tga: true,
                blend: ParticleMaterialBlend::Alpha,
                texture_names: vec![re_core::path::with_extension(
                    &re_core::path::without_extension(resolved_material_name),
                    ".tga",
                )],
                pass_texture_names: Vec::new(),
                texture_indices: Vec::new(),
            });
        }
        Err(error) => return Err(error.into()),
    };

    let text = String::from_utf8_lossy(&blob.bytes);
    let material = parse_nam(&text)?;
    Ok(ParticleMaterialPlan {
        name: material_name.to_owned(),
        implied_from_tga: false,
        blend: particle_material_blend(&material),
        texture_names: material_texture_names(&material, resolved_material_name),
        pass_texture_names: material_pass_texture_names(&material),
        texture_indices: Vec::new(),
    })
}

fn particle_material_alias(material_name: &str) -> &str {
    if material_name.eq_ignore_ascii_case("dexterity2") {
        "dexterity"
    } else if material_name.eq_ignore_ascii_case("sawTooth_b_r") {
        "sawTooth"
    } else {
        material_name
    }
}

fn particle_material_blend(material: &NamMaterial) -> ParticleMaterialBlend {
    if material.sub_blend
        || material
            .passes
            .iter()
            .any(|pass| blend_mode_contains(pass.blend_mode.as_deref(), "sub"))
    {
        return ParticleMaterialBlend::Subtractive;
    }
    if material.add_blend
        || !material.glow_maps.is_empty()
        || material.passes.iter().any(|pass| {
            blend_mode_contains(pass.blend_mode.as_deref(), "add")
                || blend_mode_contains(pass.blend_mode.as_deref(), "glow")
        })
    {
        return ParticleMaterialBlend::Additive;
    }
    ParticleMaterialBlend::Alpha
}

fn blend_mode_contains(blend_mode: Option<&str>, needle: &str) -> bool {
    blend_mode.is_some_and(|blend_mode| blend_mode.to_ascii_lowercase().contains(needle))
}

fn material_texture_names(material: &NamMaterial, material_name: &str) -> Vec<String> {
    let mut texture_names = Vec::new();
    if let Some(texture) = material
        .passes
        .iter()
        .filter(|pass| pass.texture_kind == NamPassTextureKind::Bitmap)
        .map(|pass| &pass.texture_name)
        .next()
    {
        append_unique(&mut texture_names, texture);
    }
    for texture in &material.textures {
        append_unique(&mut texture_names, texture);
    }
    for texture in &material.glow_maps {
        append_unique(&mut texture_names, texture);
    }
    for texture in &material.detail_maps {
        append_unique(&mut texture_names, texture);
    }
    if texture_names.is_empty() {
        texture_names.push(re_core::path::with_extension(
            &re_core::path::without_extension(material_name),
            ".tga",
        ));
    }
    texture_names
}

fn material_pass_texture_names(material: &NamMaterial) -> Vec<String> {
    let mut texture_names = Vec::new();
    for pass in &material.passes {
        if pass.texture_kind == NamPassTextureKind::Bitmap {
            append_unique(&mut texture_names, &pass.texture_name);
        }
    }
    texture_names
}

fn append_particle_texture(
    provider: &AssetProvider,
    texture_name: &str,
    textures: &mut Vec<ParticleTexturePlan>,
    texture_indices: &mut BTreeMap<String, usize>,
) -> usize {
    let name = re_core::path::with_extension(texture_name, ".tga");
    let key = normalize_asset_path(&name);
    if let Some(index) = texture_indices.get(&key).copied() {
        if let Some(texture) = textures.get_mut(index) {
            texture.user_count += 1;
        }
        return index;
    }

    let mut texture = ParticleTexturePlan {
        name: name.clone(),
        loaded: false,
        width: None,
        height: None,
        rgba_byte_len: None,
        user_count: 1,
    };
    if let Ok(blob) = provider.open(&name, AssetClass::Material) {
        if let Ok(image) = decode_tga(&blob.bytes) {
            texture.loaded = true;
            texture.width = Some(image.width);
            texture.height = Some(image.height);
            texture.rgba_byte_len = Some(image.rgba.len());
        }
    }

    let index = textures.len();
    texture_indices.insert(key, index);
    textures.push(texture);
    index
}

fn append_unique(items: &mut Vec<String>, value: &str) {
    if !items.iter().any(|item| item.eq_ignore_ascii_case(value)) {
        items.push(value.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_plan_resolves_implied_particle_material_texture() {
        let mut provider = AssetProvider::new();
        provider.mount_loose_root("tests/fixtures/does-not-exist");
        let table = re_formats::parse_npd(
            "game.npd",
            b"
            gas smoke
              material smokeSprite
              maxparticles 4
            end
            ",
        )
        .unwrap();

        let plan = build_particle_fx_runtime_plan_from_table(&provider, &[], &table).unwrap();

        assert_eq!(plan.table_name, "game");
        assert_eq!(plan.emitters.len(), 1);
        assert_eq!(plan.materials.len(), 1);
        assert!(plan.materials[0].implied_from_tga);
        assert_eq!(plan.materials[0].blend, ParticleMaterialBlend::Alpha);
        assert_eq!(plan.materials[0].texture_names, ["smokeSprite.tga"]);
        assert_eq!(plan.textures.len(), 1);
        assert_eq!(plan.textures[0].name, "smokeSprite.tga");
        assert!(!plan.textures[0].loaded);
        assert_eq!(plan.total_live_storage_bytes, 4 * 0x28);
        assert!(!plan.ready);
    }

    #[test]
    fn particle_material_aliases_match_shipped_game_npd_variants() {
        assert_eq!(particle_material_alias("dexterity2"), "dexterity");
        assert_eq!(particle_material_alias("DEXTERITY2"), "dexterity");
        assert_eq!(particle_material_alias("sawTooth_b_r"), "sawTooth");
        assert_eq!(particle_material_alias("bloodOrb"), "bloodOrb");
    }

    #[test]
    fn particle_material_blend_follows_nam_flags_and_pass_modes() {
        let add_material = parse_nam("addblend\ntexture glow.tga\n").unwrap();
        assert_eq!(
            particle_material_blend(&add_material),
            ParticleMaterialBlend::Additive
        );

        let pass_add_material = parse_nam("pass 0 flare.tga full_add\n").unwrap();
        assert_eq!(
            particle_material_blend(&pass_add_material),
            ParticleMaterialBlend::Additive
        );

        let sub_material = parse_nam("pass 0 shadow.tga full_sub\n").unwrap();
        assert_eq!(
            particle_material_blend(&sub_material),
            ParticleMaterialBlend::Subtractive
        );
    }
}
