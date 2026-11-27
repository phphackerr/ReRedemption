//! Particle and explosion effect scan.

use super::*;

#[derive(Debug, Default)]
pub(crate) struct ParticleFxScan {
    pub(crate) particle_emitters: usize,
    pub(crate) particle_gas: usize,
    pub(crate) particle_fire: usize,
    pub(crate) particle_liquid: usize,
    pub(crate) particle_flame: usize,
    pub(crate) particle_trail: usize,
    pub(crate) particle_rain: usize,
    pub(crate) particle_sparks: usize,
    pub(crate) particle_shock: usize,
    pub(crate) particle_beam: usize,
    pub(crate) particle_magic: usize,
    pub(crate) particle_ring: usize,
    pub(crate) particle_pad: usize,
    pub(crate) particle_spurt: usize,
    pub(crate) particle_object: usize,
    pub(crate) particle_material_refs: usize,
    pub(crate) particle_material_loads: usize,
    pub(crate) particle_missing_materials: usize,
    pub(crate) particle_template_refs: usize,
    pub(crate) particle_emitters_with_max_particles: usize,
    pub(crate) particle_emitters_with_storage: usize,
    pub(crate) particle_max_particles: u32,
    pub(crate) particle_max_live_storage_bytes: u32,
    pub(crate) particle_total_live_storage_bytes: u64,
    pub(crate) particle_untyped_parameters: usize,
    pub(crate) particle_resource_materials: usize,
    pub(crate) particle_implied_materials: usize,
    pub(crate) particle_explicit_pass_materials: usize,
    pub(crate) particle_bitmap_textures: usize,
    pub(crate) particle_decoded_textures: usize,
    pub(crate) particle_missing_textures: usize,
    pub(crate) particle_decoded_pixels: u64,
    pub(crate) particle_decoded_rgba_bytes: u64,
    pub(crate) particle_template_bindings: usize,
    pub(crate) particle_resolved_templates: usize,
    pub(crate) particle_unresolved_templates: usize,
    pub(crate) particle_system_ready: bool,
    pub(crate) particle_system_live_storage: u32,
    pub(crate) nex_files: usize,
    pub(crate) nex_events: usize,
    pub(crate) nex_create_refs: usize,
    pub(crate) nex_found_templates: usize,
    pub(crate) nex_missing_templates: usize,
    pub(crate) nex_dyna_commands: usize,
    pub(crate) nex_damage_events: usize,
    pub(crate) nex_model_tweens: usize,
    pub(crate) nex_wallmarks: usize,
    pub(crate) nex_random_create_scalars: usize,
    pub(crate) nex_unknown_commands: usize,
    pub(crate) nex_max_time_ms: u32,
    pub(crate) fx_templates: usize,
    pub(crate) fx_particle_templates: usize,
    pub(crate) fx_particle_refs: usize,
    pub(crate) fx_particle_resolved: usize,
    pub(crate) fx_particle_missing: usize,
    pub(crate) fx_projectiles: usize,
    pub(crate) fx_projectile_explosion_refs: usize,
    pub(crate) fx_projectile_explosion_resolved: usize,
    pub(crate) fx_projectile_explosion_missing: usize,
    pub(crate) fx_explosion_templates: usize,
    pub(crate) fx_explosion_defs: usize,
    pub(crate) fx_explosion_defs_loaded: usize,
    pub(crate) fx_explosion_defs_missing: usize,
    pub(crate) fx_explosion_events: usize,
    pub(crate) fx_create_refs: usize,
    pub(crate) fx_create_particles: usize,
    pub(crate) fx_create_projectiles: usize,
    pub(crate) fx_create_explosions: usize,
    pub(crate) fx_create_other: usize,
    pub(crate) fx_create_missing: usize,
    pub(crate) fx_dyna_events: usize,
    pub(crate) fx_damage_events: usize,
    pub(crate) fx_runtime_ready: bool,
}

pub(crate) fn scan_particle_fx_runtime(
    provider: &AssetProvider,
    template_files: &[re_formats::NotTemplateFile],
) -> Result<ParticleFxScan, DataError> {
    let blob = provider.open("game.npd", AssetClass::Misc)?;
    let table = parse_npd(&blob.resolved_path, &blob.bytes)?;
    let emitters = table
        .emitters
        .iter()
        .map(build_particle_emitter_runtime)
        .collect::<Vec<_>>();

    let mut scan = ParticleFxScan::default();
    scan_particle_emitters(provider, &emitters, &mut scan)?;
    scan_particle_resources(provider, template_files, &emitters, &mut scan)?;

    let fx_templates = build_fx_template_catalog(template_files)?;
    let projectiles = build_projectile_templates(template_files)?;
    scan_fx_runtime(
        provider,
        template_files,
        &fx_templates,
        &projectiles,
        &emitters,
        &mut scan,
    )?;
    scan_nex_explosions(provider, template_files, &mut scan)?;
    Ok(scan)
}

pub(crate) fn scan_particle_emitters(
    provider: &AssetProvider,
    emitters: &[ParticleEmitterRuntime],
    scan: &mut ParticleFxScan,
) -> Result<(), DataError> {
    scan.particle_emitters = emitters.len();
    for emitter in emitters {
        match emitter.emitter_type {
            ParticleEmitterType::Gas => scan.particle_gas += 1,
            ParticleEmitterType::Fire => scan.particle_fire += 1,
            ParticleEmitterType::Liquid => scan.particle_liquid += 1,
            ParticleEmitterType::Flame => scan.particle_flame += 1,
            ParticleEmitterType::Trail => scan.particle_trail += 1,
            ParticleEmitterType::Rain => scan.particle_rain += 1,
            ParticleEmitterType::Sparks => scan.particle_sparks += 1,
            ParticleEmitterType::Shock => scan.particle_shock += 1,
            ParticleEmitterType::Beam => scan.particle_beam += 1,
            ParticleEmitterType::Magic => scan.particle_magic += 1,
            ParticleEmitterType::Ring => scan.particle_ring += 1,
            ParticleEmitterType::Pad => scan.particle_pad += 1,
            ParticleEmitterType::Spurt => scan.particle_spurt += 1,
            ParticleEmitterType::Object => scan.particle_object += 1,
            ParticleEmitterType::None => {}
        }
        if emitter.has_material {
            scan.particle_material_refs += 1;
            match load_render_material_definition_stats(provider, &emitter.material_name) {
                Ok(_) => scan.particle_material_loads += 1,
                Err(DataError::Assets(AssetError::NotFound { .. })) => {
                    scan.particle_missing_materials += 1
                }
                Err(error) => return Err(error),
            }
        }
        if emitter.has_template {
            scan.particle_template_refs += 1;
        }
        if emitter.has_max_particles {
            scan.particle_emitters_with_max_particles += 1;
            scan.particle_max_particles = scan.particle_max_particles.max(emitter.max_particles);
        }
        if emitter.estimated_live_storage_bytes != 0 {
            scan.particle_emitters_with_storage += 1;
            scan.particle_max_live_storage_bytes = scan
                .particle_max_live_storage_bytes
                .max(emitter.estimated_live_storage_bytes);
            scan.particle_total_live_storage_bytes +=
                u64::from(emitter.estimated_live_storage_bytes);
        }
        scan.particle_untyped_parameters += emitter.untyped_parameters.len();
    }
    Ok(())
}

pub(crate) fn scan_particle_resources(
    provider: &AssetProvider,
    template_files: &[re_formats::NotTemplateFile],
    emitters: &[ParticleEmitterRuntime],
    scan: &mut ParticleFxScan,
) -> Result<(), DataError> {
    let mut material_index_map = BTreeMap::new();
    let mut bitmap_index_map = BTreeMap::new();
    let mut material_ref_count = 0usize;
    let mut material_resolved_count = 0usize;
    let mut spawn_template_ref_count = 0usize;
    let mut spawn_template_resolved_count = 0usize;

    for emitter in emitters {
        if emitter.has_material {
            material_ref_count += 1;
            let key = normalize_asset_path(&emitter.material_name);
            if !material_index_map.contains_key(&key) {
                let material =
                    load_render_material_definition_stats(provider, &emitter.material_name)?;
                let mut texture_indices = Vec::new();
                for texture in &material.texture_names {
                    append_particle_bitmap_texture(
                        provider,
                        texture,
                        &mut bitmap_index_map,
                        scan,
                        &mut texture_indices,
                    );
                }
                for texture in &material.pass_texture_names {
                    append_particle_bitmap_texture_unique(
                        provider,
                        texture,
                        &mut bitmap_index_map,
                        scan,
                        &mut texture_indices,
                    );
                }
                if material.implied_from_tga {
                    scan.particle_implied_materials += 1;
                }
                if material.pass_count != 0 {
                    scan.particle_explicit_pass_materials += 1;
                }
                let material_index = material_index_map.len();
                material_index_map.insert(key, material_index);
            }
            material_resolved_count += 1;
        }
        if emitter.has_template {
            spawn_template_ref_count += 1;
            scan.particle_template_bindings += 1;
            if find_not_template(template_files, &emitter.template_name).is_some() {
                spawn_template_resolved_count += 1;
                scan.particle_resolved_templates += 1;
            } else {
                scan.particle_unresolved_templates += 1;
            }
        }
    }

    scan.particle_resource_materials = material_index_map.len();
    scan.particle_bitmap_textures = bitmap_index_map.len();
    scan.particle_system_live_storage = scan.particle_total_live_storage_bytes as u32;
    scan.particle_system_ready = emitters.len() <= 0x100
        && !emitters.is_empty()
        && material_ref_count == material_resolved_count
        && spawn_template_ref_count == spawn_template_resolved_count;
    Ok(())
}

pub(crate) fn append_particle_bitmap_texture(
    provider: &AssetProvider,
    texture_name: &str,
    bitmap_index_map: &mut BTreeMap<String, usize>,
    scan: &mut ParticleFxScan,
    out_indices: &mut Vec<usize>,
) {
    let index =
        append_particle_bitmap_texture_inner(provider, texture_name, bitmap_index_map, scan);
    out_indices.push(index);
}

pub(crate) fn append_particle_bitmap_texture_unique(
    provider: &AssetProvider,
    texture_name: &str,
    bitmap_index_map: &mut BTreeMap<String, usize>,
    scan: &mut ParticleFxScan,
    out_indices: &mut Vec<usize>,
) {
    let index =
        append_particle_bitmap_texture_inner(provider, texture_name, bitmap_index_map, scan);
    if !out_indices.contains(&index) {
        out_indices.push(index);
    }
}

pub(crate) fn append_particle_bitmap_texture_inner(
    provider: &AssetProvider,
    texture_name: &str,
    bitmap_index_map: &mut BTreeMap<String, usize>,
    scan: &mut ParticleFxScan,
) -> usize {
    let normalized = normalize_asset_path(with_extension(texture_name, ".tga"));
    if let Some(index) = bitmap_index_map.get(&normalized) {
        return *index;
    }

    let index = bitmap_index_map.len();
    bitmap_index_map.insert(normalized, index);
    match provider.open(with_extension(texture_name, ".tga"), AssetClass::Material) {
        Ok(blob) => match decode_tga(&blob.bytes) {
            Ok(image) => {
                scan.particle_decoded_textures += 1;
                let pixels = u64::from(image.width) * u64::from(image.height);
                scan.particle_decoded_pixels += pixels;
                scan.particle_decoded_rgba_bytes += image.rgba.len() as u64;
            }
            Err(_) => scan.particle_missing_textures += 1,
        },
        Err(_) => scan.particle_missing_textures += 1,
    }
    index
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FxTemplateKind {
    Other,
    ParticleEmitter,
    Projectile,
    Explosion,
}

#[derive(Debug, Clone)]
pub(crate) struct FxTemplateInfo {
    pub(crate) template_name: String,
    pub(crate) kind: FxTemplateKind,
    pub(crate) particle_emitter_name: Option<String>,
    pub(crate) explosion_definition_name: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct ProjectileTemplateInfo {
    pub(crate) explosion_template: Option<String>,
}

pub(crate) fn build_fx_template_catalog(
    template_files: &[re_formats::NotTemplateFile],
) -> Result<Vec<FxTemplateInfo>, DataError> {
    let mut catalog = Vec::new();
    for file in template_files {
        for template in &file.templates {
            let flattened = match flatten_not_template_modifiers(template_files, template) {
                Ok(flattened) => flattened,
                Err(_) => continue,
            };
            let thing_type = find_template_thing_type(&flattened);
            let particle_emitter_name = find_modifier_string(&flattened, 0x77);
            let explosion_definition_name = find_modifier_string(&flattened, 0x81);
            let projectile_explosion_template = find_modifier_string(&flattened, 0x80);
            let kind = if explosion_definition_name.is_some() || thing_type == Some(10) {
                FxTemplateKind::Explosion
            } else if projectile_explosion_template.is_some() || thing_type == Some(4) {
                FxTemplateKind::Projectile
            } else if particle_emitter_name.is_some() {
                FxTemplateKind::ParticleEmitter
            } else {
                FxTemplateKind::Other
            };
            catalog.push(FxTemplateInfo {
                template_name: template.name.clone(),
                kind,
                particle_emitter_name,
                explosion_definition_name,
            });
        }
    }
    Ok(catalog)
}

pub(crate) fn build_projectile_templates(
    template_files: &[re_formats::NotTemplateFile],
) -> Result<Vec<ProjectileTemplateInfo>, DataError> {
    let mut projectiles = Vec::new();
    for file in template_files {
        for template in &file.templates {
            let flattened = match flatten_not_template_modifiers(template_files, template) {
                Ok(flattened) => flattened,
                Err(_) => continue,
            };
            if find_template_thing_type(&flattened) != Some(4) {
                continue;
            }
            let mut max_distance_clamped = false;
            for modifier in &flattened {
                if modifier.modifier_type == 0x88 && not_modifier_payload_f32(modifier) < 0.0 {
                    max_distance_clamped = true;
                }
            }
            let _ = max_distance_clamped;
            projectiles.push(ProjectileTemplateInfo {
                explosion_template: find_modifier_string(&flattened, 0x80),
            });
        }
    }
    Ok(projectiles)
}

pub(crate) fn scan_fx_runtime(
    provider: &AssetProvider,
    _template_files: &[re_formats::NotTemplateFile],
    fx_templates: &[FxTemplateInfo],
    projectiles: &[ProjectileTemplateInfo],
    emitters: &[ParticleEmitterRuntime],
    scan: &mut ParticleFxScan,
) -> Result<(), DataError> {
    let emitter_names = emitters
        .iter()
        .map(|emitter| emitter.name.to_ascii_lowercase())
        .collect::<BTreeSet<_>>();

    scan.fx_templates = fx_templates.len();
    scan.fx_particle_templates = fx_templates
        .iter()
        .filter(|template| template.kind == FxTemplateKind::ParticleEmitter)
        .count();
    scan.fx_projectiles = projectiles.len();
    scan.fx_explosion_templates = fx_templates
        .iter()
        .filter(|template| template.kind == FxTemplateKind::Explosion)
        .count();
    scan.fx_explosion_defs = fx_templates
        .iter()
        .filter(|template| {
            template.kind == FxTemplateKind::Explosion
                && template.explosion_definition_name.is_some()
        })
        .count();

    for template in fx_templates {
        if template.kind == FxTemplateKind::ParticleEmitter {
            if let Some(name) = &template.particle_emitter_name {
                scan.fx_particle_refs += 1;
                if emitter_names.contains(&name.to_ascii_lowercase()) {
                    scan.fx_particle_resolved += 1;
                } else {
                    scan.fx_particle_missing += 1;
                }
            }
        }
    }

    for projectile in projectiles {
        if let Some(explosion_template) = &projectile.explosion_template {
            scan.fx_projectile_explosion_refs += 1;
            if find_fx_template(fx_templates, explosion_template)
                .is_some_and(|item| item.kind == FxTemplateKind::Explosion)
            {
                scan.fx_projectile_explosion_resolved += 1;
            } else {
                scan.fx_projectile_explosion_missing += 1;
            }
        }
    }

    for template in fx_templates {
        if template.kind != FxTemplateKind::Explosion {
            continue;
        }
        let Some(definition_name) = &template.explosion_definition_name else {
            continue;
        };
        let path = with_extension(definition_name, ".nex");
        let blob = match provider.open(&path, AssetClass::Explosion) {
            Ok(blob) => blob,
            Err(AssetError::NotFound { .. }) => {
                scan.fx_explosion_defs_missing += 1;
                continue;
            }
            Err(error) => return Err(error.into()),
        };
        let definition = parse_nex(&blob.resolved_path, &blob.bytes)?;
        scan.fx_explosion_defs_loaded += 1;
        scan.fx_explosion_events += definition.events.len();
        for event in &definition.events {
            let runtime = build_explosion_runtime_event(event)?;
            count_fx_dynamic_or_damage_event(runtime.command_type, scan);
            if runtime.command_type == ExplosionCommandType::Create {
                scan.fx_create_refs += 1;
                match find_fx_template(fx_templates, &runtime.template_name)
                    .map(|item| item.kind)
                    .unwrap_or(FxTemplateKind::Other)
                {
                    FxTemplateKind::ParticleEmitter => scan.fx_create_particles += 1,
                    FxTemplateKind::Projectile => scan.fx_create_projectiles += 1,
                    FxTemplateKind::Explosion => scan.fx_create_explosions += 1,
                    FxTemplateKind::Other => {
                        if find_fx_template(fx_templates, &runtime.template_name).is_some() {
                            scan.fx_create_other += 1;
                        } else {
                            scan.fx_create_missing += 1;
                        }
                    }
                }
            }
        }
    }

    scan.fx_runtime_ready = scan.fx_projectile_explosion_missing == 0
        && scan.fx_explosion_defs_missing == 0
        && scan.fx_create_missing == 0;
    Ok(())
}

pub(crate) fn count_fx_dynamic_or_damage_event(
    command_type: ExplosionCommandType,
    scan: &mut ParticleFxScan,
) {
    match command_type {
        ExplosionCommandType::DynaOn
        | ExplosionCommandType::DynaOff
        | ExplosionCommandType::DynaIntensity
        | ExplosionCommandType::DynaRadius
        | ExplosionCommandType::DynaColor
        | ExplosionCommandType::DynaStyle
        | ExplosionCommandType::DynaMaterial => scan.fx_dyna_events += 1,
        ExplosionCommandType::SetDamage | ExplosionCommandType::ApplyDamage => {
            scan.fx_damage_events += 1
        }
        _ => {}
    }
}

pub(crate) fn scan_nex_explosions(
    provider: &AssetProvider,
    template_files: &[re_formats::NotTemplateFile],
    scan: &mut ParticleFxScan,
) -> Result<(), DataError> {
    for entry in provider.enumerate("Misc\\Explosions") {
        if entry.directory || !entry.relative_path.to_ascii_lowercase().ends_with(".nex") {
            continue;
        }
        let blob = provider.open(&entry.relative_path, AssetClass::Explosion)?;
        let definition = parse_nex(&entry.relative_path, &blob.bytes)?;
        scan.nex_files += 1;
        scan.nex_events += definition.events.len();
        for event in &definition.events {
            scan.nex_max_time_ms = scan.nex_max_time_ms.max(event.time_ms);
            let runtime = build_explosion_runtime_event(event)?;
            match runtime.command_type {
                ExplosionCommandType::Create => {
                    scan.nex_create_refs += 1;
                    if find_not_template(template_files, &runtime.template_name).is_some() {
                        scan.nex_found_templates += 1;
                    } else {
                        scan.nex_missing_templates += 1;
                    }
                    if runtime.distance.random {
                        scan.nex_random_create_scalars += 1;
                    }
                    scan.nex_random_create_scalars +=
                        runtime.offset.iter().filter(|token| token.random).count();
                }
                ExplosionCommandType::SetDamage | ExplosionCommandType::ApplyDamage => {
                    scan.nex_damage_events += 1
                }
                ExplosionCommandType::ModelAlpha | ExplosionCommandType::ModelScale => {
                    scan.nex_model_tweens += 1
                }
                ExplosionCommandType::DynaOn
                | ExplosionCommandType::DynaOff
                | ExplosionCommandType::DynaIntensity
                | ExplosionCommandType::DynaRadius
                | ExplosionCommandType::DynaColor
                | ExplosionCommandType::DynaStyle
                | ExplosionCommandType::DynaMaterial => scan.nex_dyna_commands += 1,
                ExplosionCommandType::Wallmark => scan.nex_wallmarks += 1,
                ExplosionCommandType::Unknown => scan.nex_unknown_commands += 1,
                _ => {}
            }
        }
    }
    Ok(())
}

pub(crate) fn find_fx_template<'a>(
    catalog: &'a [FxTemplateInfo],
    template_name: &str,
) -> Option<&'a FxTemplateInfo> {
    let lowered = template_name.to_ascii_lowercase();
    catalog
        .iter()
        .rev()
        .find(|item| item.template_name.to_ascii_lowercase() == lowered)
}
