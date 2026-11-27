//! Scene thing spawns and script bindings.

use super::*;

#[derive(Debug, Default)]
pub(crate) struct NsdSceneScan {
    pub(crate) nsd_files: usize,
    pub(crate) nsd_dependencies: usize,
    pub(crate) nsd_things: usize,
    pub(crate) nsd_template_records: usize,
    pub(crate) nsd_frame_records: usize,
    pub(crate) nsd_player_starts: usize,
    pub(crate) nsd_conversation_starts: usize,
    pub(crate) nsd_alternate_starts: usize,
    pub(crate) nsd_codex_params: usize,
    pub(crate) nsd_static_models: usize,
    pub(crate) nsd_sector_sounds: usize,
    pub(crate) nsd_point_sounds: usize,
    pub(crate) nsd_sector_sound_links: usize,
    pub(crate) nsd_point_sound_links: usize,
    pub(crate) nsd_surface_values: usize,
}

pub(crate) fn scan_nsd_scenes(provider: &AssetProvider) -> Result<NsdSceneScan, DataError> {
    let mut entries = Vec::new();
    enumerate_recursive(provider, "Scenes", &mut entries);

    let mut scan = NsdSceneScan::default();
    for entry in entries {
        if entry.directory {
            continue;
        }
        let lower = entry.relative_path.to_ascii_lowercase();
        if !lower.ends_with(".nsd") {
            continue;
        }

        let blob = provider.open(&entry.relative_path, AssetClass::Scene)?;
        let scene = parse_nsd(&entry.relative_path, &blob.bytes)?;
        scan.nsd_files += 1;
        scan.nsd_dependencies += scene.dependencies.len();
        scan.nsd_things += scene.things.len();
        scan.nsd_player_starts += scene.player_starts.len();
        scan.nsd_conversation_starts += scene.conversation_starts.len();
        scan.nsd_alternate_starts += scene.alternate_starts.len();
        scan.nsd_sector_sounds += scene.sector_sounds.len();
        scan.nsd_point_sounds += scene.point_sounds.len();
        scan.nsd_sector_sound_links += scene
            .sector_sounds
            .iter()
            .map(|sound| sound.sector_links.len())
            .sum::<usize>();
        scan.nsd_point_sound_links += scene
            .point_sounds
            .iter()
            .map(|sound| sound.sector_links.len())
            .sum::<usize>();

        for thing in &scene.things {
            scan.nsd_template_records += thing.template_records.len();
            scan.nsd_frame_records += thing.frames.len();
            scan.nsd_codex_params += thing.codex_params.len();
            scan.nsd_surface_values += thing.surface_values.len();
            if thing.has_static_model {
                scan.nsd_static_models += 1;
            }
        }
    }
    Ok(scan)
}

#[derive(Debug, Default)]
pub(crate) struct SceneBindingScan {
    pub(crate) not_files: usize,
    pub(crate) not_templates: usize,
    pub(crate) not_modifiers: usize,
    pub(crate) spawn_runtime_placements: usize,
    pub(crate) spawn_placements_with_frames: usize,
    pub(crate) spawn_codex_string_params: usize,
    pub(crate) spawn_sector_link_placements: usize,
    pub(crate) spawn_scenes_with_music: usize,
    pub(crate) spawn_scenes_with_ambient: usize,
    pub(crate) spawn_unique_template_candidates: usize,
    pub(crate) spawn_unique_codex_strings: usize,
    pub(crate) spawn_unique_static_materials: usize,
    pub(crate) binding_template_candidates: usize,
    pub(crate) binding_resolved_template_candidates: usize,
    pub(crate) binding_unresolved_template_candidates: usize,
    pub(crate) binding_flattened_templates: usize,
    pub(crate) binding_resolved_thing_types: usize,
    pub(crate) binding_item_like_templates: usize,
    pub(crate) binding_placements_with_resolved_template: usize,
    pub(crate) binding_placements_with_unresolved_templates: usize,
    pub(crate) binding_static_model_only_placements: usize,
    pub(crate) binding_codex_string_params: usize,
    pub(crate) binding_resolved_codex_template_params: usize,
    pub(crate) binding_unique_resolved_templates: usize,
    pub(crate) binding_unique_unresolved_templates: usize,
    pub(crate) binding_unique_codex_param_templates: usize,
    pub(crate) thing_requests: usize,
    pub(crate) thing_requests_with_template: usize,
    pub(crate) thing_requests_missing_template: usize,
    pub(crate) thing_ambiguous_requests: usize,
    pub(crate) thing_requests_with_thing_type: usize,
    pub(crate) thing_item_like_requests: usize,
    pub(crate) thing_static_model_requests: usize,
    pub(crate) thing_requests_with_frames: usize,
    pub(crate) thing_frame_records: usize,
    pub(crate) thing_requests_with_codex_params: usize,
    pub(crate) thing_codex_params: usize,
    pub(crate) thing_codex_text_params: usize,
    pub(crate) thing_codex_template_params: usize,
    pub(crate) thing_sector_links: usize,
    pub(crate) thing_surface_values: usize,
    pub(crate) thing_unique_templates: usize,
    pub(crate) thing_unique_unresolved_templates: usize,
    pub(crate) thing_unique_codex_template_params: usize,
    pub(crate) thing_unique_static_materials: usize,
    pub(crate) thing_type_count: usize,
    pub(crate) render_scenes: usize,
    pub(crate) render_instances: usize,
    pub(crate) render_template_bindings: usize,
    pub(crate) render_missing_templates: usize,
    pub(crate) render_model_refs: usize,
    pub(crate) render_model_loaded: usize,
    pub(crate) render_missing_models: usize,
    pub(crate) render_model_material_refs: usize,
    pub(crate) render_material_definitions: usize,
    pub(crate) render_implied_material_definitions: usize,
    pub(crate) render_material_texture_refs: usize,
    pub(crate) render_material_passes: usize,
    pub(crate) render_embedded_static_refs: usize,
    pub(crate) render_embedded_static_material_refs: usize,
    pub(crate) render_motion_set_refs: usize,
    pub(crate) render_flags_refs: usize,
    pub(crate) render_model_flags_refs: usize,
    pub(crate) render_surface_value_instances: usize,
    pub(crate) render_surface_value_instances_with_render_model: usize,
    pub(crate) render_surface_value_instances_without_render_model: usize,
    pub(crate) render_surface_value_instances_matching_group_vertices: usize,
    pub(crate) render_surface_value_instances_not_matching_group_vertices: usize,
    pub(crate) render_surface_group_color_spans: usize,
    pub(crate) render_surface_group_color_values: usize,
    pub(crate) render_surface_values: usize,
    pub(crate) render_surface_values_within_faces: usize,
    pub(crate) render_surface_values_within_vertices: usize,
    pub(crate) render_surface_values_within_materials: usize,
    pub(crate) render_surface_values_resolved_to_groups: usize,
    pub(crate) render_surface_values_unresolved: usize,
    pub(crate) render_surface_value_min: u32,
    pub(crate) render_surface_value_max: u32,
    pub(crate) render_surface_value_zeroes: usize,
    pub(crate) render_surface_value_alpha_ff: usize,
    pub(crate) render_surface_value_alpha_zero: usize,
    pub(crate) render_opaque_surface_colors: usize,
    pub(crate) render_black_surface_colors: usize,
    pub(crate) render_white_surface_colors: usize,
    pub(crate) render_unique_models: usize,
    pub(crate) render_unique_missing_models: usize,
    pub(crate) render_unique_motion_sets: usize,
    pub(crate) render_unique_materials: usize,
    pub(crate) render_unique_surface_value_materials: usize,
    pub(crate) render_unique_surface_colors: usize,
}

pub(crate) fn scan_scene_spawn_and_bindings(
    provider: &AssetProvider,
    template_files: &[re_formats::NotTemplateFile],
) -> Result<SceneBindingScan, DataError> {
    let mut entries = Vec::new();
    enumerate_recursive(provider, "Scenes", &mut entries);

    let mut scan = SceneBindingScan {
        not_files: template_files.len(),
        not_templates: template_files
            .iter()
            .map(|file| file.templates.len())
            .sum::<usize>(),
        not_modifiers: template_files
            .iter()
            .flat_map(|file| &file.templates)
            .map(|template| template.modifiers.len())
            .sum::<usize>(),
        ..SceneBindingScan::default()
    };

    let mut spawn_unique_template_candidates = BTreeSet::new();
    let mut spawn_unique_codex_strings = BTreeSet::new();
    let mut spawn_unique_static_materials = BTreeSet::new();
    let mut binding_unique_resolved_templates = BTreeSet::new();
    let mut binding_unique_unresolved_templates = BTreeSet::new();
    let mut binding_unique_codex_param_templates = BTreeSet::new();
    let mut thing_unique_templates = BTreeSet::new();
    let mut thing_unique_unresolved_templates = BTreeSet::new();
    let mut thing_unique_codex_template_params = BTreeSet::new();
    let mut thing_unique_static_materials = BTreeSet::new();
    let mut thing_types = BTreeSet::new();
    let mut render_unique_models = BTreeSet::new();
    let mut render_unique_missing_models = BTreeSet::new();
    let mut render_unique_motion_sets = BTreeSet::new();
    let mut render_unique_materials = BTreeSet::new();
    let mut render_unique_surface_value_materials = BTreeSet::new();
    let mut render_unique_surface_colors = BTreeSet::new();
    let mut render_surface_value_min = None;
    let mut render_model_cache = BTreeMap::new();

    for entry in entries {
        if entry.directory {
            continue;
        }
        let lower = entry.relative_path.to_ascii_lowercase();
        if !lower.ends_with(".nsd") {
            continue;
        }

        let blob = provider.open(&entry.relative_path, AssetClass::Scene)?;
        let scene = parse_nsd(&entry.relative_path, &blob.bytes)?;
        scan.render_scenes += 1;
        let mut scene_material_refs = BTreeMap::new();
        if !scene.environment.music_name.is_empty() {
            scan.spawn_scenes_with_music += 1;
        }
        if !scene.environment.ambient_sound_name.is_empty() {
            scan.spawn_scenes_with_ambient += 1;
        }

        for thing in &scene.things {
            let template_candidates = template_candidates_for_thing(thing);
            let codex_strings = codex_strings_for_thing(thing);
            let has_static_model = thing.has_static_model;
            let should_create_runtime_thing = !template_candidates.is_empty() || has_static_model;

            if should_create_runtime_thing {
                scan.spawn_runtime_placements += 1;
            }
            if !thing.frames.is_empty() {
                scan.spawn_placements_with_frames += 1;
            }
            if !thing.sector_links.is_empty() {
                scan.spawn_sector_link_placements += 1;
            }
            scan.spawn_codex_string_params += codex_strings.len();

            for candidate in &template_candidates {
                spawn_unique_template_candidates.insert(candidate.clone());
            }
            for value in &codex_strings {
                spawn_unique_codex_strings.insert(value.clone());
            }
            if let Some(static_model) = &thing.static_model {
                for material in &static_model.materials {
                    if !material.is_empty() {
                        spawn_unique_static_materials.insert(material.clone());
                    }
                }
            }

            let mut placement_resolved_template = false;
            let mut placement_unresolved_template = false;
            let mut request_resolved_templates = Vec::new();
            let mut request_unresolved_templates = Vec::new();
            let mut selected_template_name = None;
            let mut selected_thing_type = None;
            let mut selected_item_like = false;
            let mut selected_flattened_modifiers = None;
            for candidate in &template_candidates {
                scan.binding_template_candidates += 1;
                let Some(template) = find_not_template(template_files, candidate) else {
                    placement_unresolved_template = true;
                    binding_unique_unresolved_templates.insert(candidate.to_ascii_lowercase());
                    append_unique_string(&mut request_unresolved_templates, candidate);
                    thing_unique_unresolved_templates.insert(candidate.to_ascii_lowercase());
                    continue;
                };

                scan.binding_resolved_template_candidates += 1;
                placement_resolved_template = true;
                binding_unique_resolved_templates.insert(template.name.to_ascii_lowercase());
                append_unique_string(&mut request_resolved_templates, &template.name);
                thing_unique_templates.insert(template.name.to_ascii_lowercase());

                let flattened = flatten_not_template_modifiers(template_files, template)?;
                scan.binding_flattened_templates += 1;
                let thing_type = find_template_thing_type(&flattened);
                if let Some(thing_type) = thing_type {
                    scan.binding_resolved_thing_types += 1;
                    if is_item_like_thing_type(thing_type) {
                        scan.binding_item_like_templates += 1;
                    }
                }
                if selected_template_name.is_none() {
                    selected_template_name = Some(template.name.clone());
                    selected_thing_type = thing_type;
                    selected_item_like = thing_type.is_some_and(is_item_like_thing_type);
                    selected_flattened_modifiers = Some(flattened.clone());
                }
            }

            if placement_resolved_template {
                scan.binding_placements_with_resolved_template += 1;
            }
            if placement_unresolved_template {
                scan.binding_placements_with_unresolved_templates += 1;
            }
            if has_static_model && !placement_resolved_template {
                scan.binding_static_model_only_placements += 1;
            }

            let mut request_codex_template_params = Vec::new();
            for text in codex_strings_for_resource_binding(thing) {
                scan.binding_codex_string_params += 1;
                if let Some(template) = find_not_template(template_files, &text) {
                    scan.binding_resolved_codex_template_params += 1;
                    binding_unique_codex_param_templates.insert(template.name.to_ascii_lowercase());
                    append_unique_string(&mut request_codex_template_params, &template.name);
                    thing_unique_codex_template_params.insert(template.name.to_ascii_lowercase());
                }
            }

            scan.thing_requests += 1;
            if selected_template_name.is_some() {
                scan.thing_requests_with_template += 1;
            } else {
                scan.thing_requests_missing_template += 1;
            }
            if request_resolved_templates.len() > 1 {
                scan.thing_ambiguous_requests += 1;
            }
            if let Some(thing_type) = selected_thing_type {
                scan.thing_requests_with_thing_type += 1;
                thing_types.insert(thing_type);
            }
            if selected_item_like {
                scan.thing_item_like_requests += 1;
            }
            if has_static_model {
                scan.thing_static_model_requests += 1;
            }
            if !thing.frames.is_empty() {
                scan.thing_requests_with_frames += 1;
            }
            scan.thing_frame_records += thing.frames.len();
            if !thing.codex_params.is_empty() {
                scan.thing_requests_with_codex_params += 1;
            }
            scan.thing_codex_params += thing.codex_params.len();
            scan.thing_codex_text_params += codex_strings.len();
            scan.thing_codex_template_params += request_codex_template_params.len();
            scan.thing_sector_links += thing.sector_links.len();
            scan.thing_surface_values += thing.surface_values.len();
            if let Some(static_model) = &thing.static_model {
                for material in &static_model.materials {
                    if !material.is_empty() {
                        thing_unique_static_materials.insert(material.to_ascii_lowercase());
                    }
                }
            }

            scan.render_instances += 1;
            if selected_template_name.is_some() {
                scan.render_template_bindings += 1;
            } else {
                scan.render_missing_templates += 1;
            }

            if let Some(static_model) = &thing.static_model {
                scan.render_embedded_static_refs += 1;
                scan.render_embedded_static_material_refs += static_model.materials.len();
                for material in &static_model.materials {
                    append_render_material_ref(&mut scene_material_refs, material, false, true);
                }
            }

            let render_refs = selected_flattened_modifiers
                .as_deref()
                .map(render_refs_from_modifiers)
                .unwrap_or_default();
            let mut render_model = None;
            if render_refs.has_model_ref {
                scan.render_model_refs += 1;
                let model_key = render_refs.model_name.to_ascii_lowercase();
                render_unique_models.insert(model_key);
                if let Some(model) = load_render_model_info(
                    provider,
                    &render_refs.model_name,
                    &mut render_model_cache,
                ) {
                    scan.render_model_loaded += 1;
                    scan.render_model_material_refs += model.materials.len();
                    for material in &model.materials {
                        append_render_material_ref(&mut scene_material_refs, material, true, false);
                    }
                    render_model = Some(model);
                } else {
                    scan.render_missing_models += 1;
                    render_unique_missing_models
                        .insert(render_refs.model_name.to_ascii_lowercase());
                }
            }
            if render_refs.has_motion_set_ref {
                scan.render_motion_set_refs += 1;
                render_unique_motion_sets.insert(render_refs.motion_set_name.to_ascii_lowercase());
            }
            if render_refs.has_render_flags {
                scan.render_flags_refs += 1;
            }
            if render_refs.has_model_flags {
                scan.render_model_flags_refs += 1;
            }

            if !thing.surface_values.is_empty() {
                analyze_render_surface_values(
                    &mut scan,
                    thing,
                    render_model.as_ref(),
                    &mut render_surface_value_min,
                    &mut render_unique_surface_value_materials,
                    &mut render_unique_surface_colors,
                );
            }
            let _ = request_unresolved_templates;
        }

        for (material_key, binding) in scene_material_refs {
            render_unique_materials.insert(material_key);
            let definition =
                load_render_material_definition_stats(provider, &binding.material_name)?;
            scan.render_material_definitions += 1;
            if definition.implied_from_tga {
                scan.render_implied_material_definitions += 1;
            }
            scan.render_material_texture_refs += definition.texture_names.len();
            scan.render_material_passes += definition.pass_count;
        }
    }

    scan.binding_unresolved_template_candidates =
        scan.binding_template_candidates - scan.binding_resolved_template_candidates;
    scan.spawn_unique_template_candidates = spawn_unique_template_candidates.len();
    scan.spawn_unique_codex_strings = spawn_unique_codex_strings.len();
    scan.spawn_unique_static_materials = spawn_unique_static_materials.len();
    scan.binding_unique_resolved_templates = binding_unique_resolved_templates.len();
    scan.binding_unique_unresolved_templates = binding_unique_unresolved_templates.len();
    scan.binding_unique_codex_param_templates = binding_unique_codex_param_templates.len();
    scan.thing_unique_templates = thing_unique_templates.len();
    scan.thing_unique_unresolved_templates = thing_unique_unresolved_templates.len();
    scan.thing_unique_codex_template_params = thing_unique_codex_template_params.len();
    scan.thing_unique_static_materials = thing_unique_static_materials.len();
    scan.thing_type_count = thing_types.len();
    scan.render_surface_value_min = render_surface_value_min.unwrap_or(0);
    scan.render_unique_models = render_unique_models.len();
    scan.render_unique_missing_models = render_unique_missing_models.len();
    scan.render_unique_motion_sets = render_unique_motion_sets.len();
    scan.render_unique_materials = render_unique_materials.len();
    scan.render_unique_surface_value_materials = render_unique_surface_value_materials.len();
    scan.render_unique_surface_colors = render_unique_surface_colors.len();
    Ok(scan)
}
