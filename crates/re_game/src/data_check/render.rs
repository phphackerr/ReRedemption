//! Render material and surface statistics.

use super::*;

#[derive(Debug, Default)]
pub(crate) struct RenderMaterialRef {
    pub(crate) material_name: String,
}

pub(crate) fn append_render_material_ref(
    materials: &mut BTreeMap<String, RenderMaterialRef>,
    material_name: &str,
    _from_model: bool,
    _from_embedded_static: bool,
) {
    if material_name.is_empty() {
        return;
    }
    let key = material_name.to_ascii_lowercase();
    let binding = materials.entry(key).or_default();
    if binding.material_name.is_empty() {
        binding.material_name = material_name.to_owned();
    }
}

#[derive(Debug, Default)]
pub(crate) struct RenderMaterialDefinitionInfo {
    pub(crate) implied_from_tga: bool,
    pub(crate) texture_names: Vec<String>,
    pub(crate) pass_texture_names: Vec<String>,
    pub(crate) pass_count: usize,
}

pub(crate) fn load_render_material_definition_stats(
    provider: &AssetProvider,
    material_name: &str,
) -> Result<RenderMaterialDefinitionInfo, DataError> {
    let path = with_extension(material_name, ".nam");
    let blob = match provider.open(&path, AssetClass::Material) {
        Ok(blob) => blob,
        Err(AssetError::NotFound { .. }) => {
            return Ok(RenderMaterialDefinitionInfo {
                implied_from_tga: true,
                texture_names: vec![with_extension(&without_extension(material_name), ".tga")],
                pass_texture_names: Vec::new(),
                pass_count: 0,
            });
        }
        Err(error) => return Err(error.into()),
    };

    let text = String::from_utf8_lossy(&blob.bytes);
    let material = parse_nam(&text)?;
    let mut texture_names = material.textures;
    texture_names.extend(material.glow_maps);
    texture_names.extend(material.detail_maps);
    if texture_names.is_empty() {
        texture_names.push(with_extension(&without_extension(material_name), ".tga"));
    }
    let pass_texture_names = material
        .passes
        .iter()
        .filter(|pass| pass.texture_kind == re_formats::NamPassTextureKind::Bitmap)
        .map(|pass| pass.texture_name.clone())
        .collect();
    Ok(RenderMaterialDefinitionInfo {
        implied_from_tga: false,
        texture_names,
        pass_texture_names,
        pass_count: material.passes.len(),
    })
}

pub(crate) fn analyze_render_surface_values(
    scan: &mut SceneBindingScan,
    thing: &re_formats::NsdThing,
    model: Option<&RenderModelInfo>,
    surface_value_min: &mut Option<u32>,
    unique_surface_value_materials: &mut BTreeSet<String>,
    unique_surface_colors: &mut BTreeSet<u32>,
) {
    scan.render_surface_value_instances += 1;
    scan.render_surface_values += thing.surface_values.len();

    let mut resolved_to_group = 0usize;
    if let Some(model) = model {
        scan.render_surface_value_instances_with_render_model += 1;
        if thing.surface_values.len() == model.group_vertex_count {
            scan.render_surface_value_instances_matching_group_vertices += 1;
        } else {
            scan.render_surface_value_instances_not_matching_group_vertices += 1;
        }
        scan.render_surface_group_color_spans += model.group_count;
        scan.render_surface_group_color_values += model.group_vertex_count;
    } else {
        scan.render_surface_value_instances_without_render_model += 1;
        scan.render_surface_value_instances_not_matching_group_vertices += 1;
    }

    for &value in &thing.surface_values {
        *surface_value_min = Some(surface_value_min.map_or(value, |min| min.min(value)));
        scan.render_surface_value_max = scan.render_surface_value_max.max(value);
        unique_surface_colors.insert(value);

        if value == 0 {
            scan.render_surface_value_zeroes += 1;
        }
        match value >> 24 {
            0xff => {
                scan.render_surface_value_alpha_ff += 1;
                scan.render_opaque_surface_colors += 1;
            }
            0x00 => scan.render_surface_value_alpha_zero += 1,
            _ => {}
        }
        if value == 0xff000000 {
            scan.render_black_surface_colors += 1;
        }
        if value == 0xffffffff {
            scan.render_white_surface_colors += 1;
        }

        let Some(model) = model else {
            continue;
        };
        if value < model.face_count {
            scan.render_surface_values_within_faces += 1;
            if let Some(group) = find_render_model_group_for_face(model, value) {
                resolved_to_group += 1;
                if group.material_id >= 0 {
                    let material_index = group.material_id as usize;
                    if material_index < model.materials.len() {
                        unique_surface_value_materials
                            .insert(model.materials[material_index].to_ascii_lowercase());
                    }
                }
            }
        }
        if value < model.vertex_count {
            scan.render_surface_values_within_vertices += 1;
        }
        if (value as usize) < model.material_count {
            scan.render_surface_values_within_materials += 1;
        }
    }

    scan.render_surface_values_resolved_to_groups += resolved_to_group;
    scan.render_surface_values_unresolved += thing.surface_values.len() - resolved_to_group;
}

pub(crate) fn find_render_model_group_for_face(
    model: &RenderModelInfo,
    face_index: u32,
) -> Option<&RenderModelGroupInfo> {
    model.groups.iter().find(|group| {
        face_index >= group.first_face && face_index < group.first_face + u32::from(group.num_faces)
    })
}
