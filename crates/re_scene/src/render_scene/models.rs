//! Model (NOD) drawables, surfaces, LOD and attachments.

use super::*;

pub(crate) const NOD_INSTANCE_FIXED_SIZE: u32 = 0x158;

pub(crate) const NOD_INSTANCE_SURFACE_RUNTIME_SIZE: u32 = 0x18;

pub(crate) const NOD_INSTANCE_FACE_INDEX_SIZE: u32 = 0x06;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ModelLodPreset {
    pub(crate) scale: f32,
    pub(crate) min_distance: f32,
    pub(crate) min: f32,
    pub(crate) max: f32,
}

pub(crate) fn model_lod_preset(index: u32) -> Option<ModelLodPreset> {
    Some(match index {
        0 => ModelLodPreset {
            scale: f32::from_bits(0x3d23_d70a),
            min_distance: 100.0,
            min: 0.0,
            max: 0.5,
        },
        1 => ModelLodPreset {
            scale: f32::from_bits(0x3cf5_c28f),
            min_distance: 100.0,
            min: 0.0,
            max: 0.6,
        },
        2 => ModelLodPreset {
            scale: f32::from_bits(0x3ccc_cccd),
            min_distance: 130.0,
            min: 0.0,
            max: 0.8,
        },
        3 => ModelLodPreset {
            scale: f32::from_bits(0x3ca3_d70a),
            min_distance: 150.0,
            min: 0.1,
            max: 0.9,
        },
        4 => ModelLodPreset {
            scale: f32::from_bits(0x3c75_c28f),
            min_distance: 180.0,
            min: 0.1,
            max: 1.0,
        },
        5 => ModelLodPreset {
            scale: f32::from_bits(0x3c75_c28f),
            min_distance: 200.0,
            min: 0.2,
            max: 1.0,
        },
        6 => ModelLodPreset {
            scale: f32::from_bits(0x3c23_d70a),
            min_distance: 200.0,
            min: 0.2,
            max: 1.0,
        },
        7 => ModelLodPreset {
            scale: f32::from_bits(0x3ba3_d70a),
            min_distance: 400.0,
            min: 0.4,
            max: 1.0,
        },
        8 => ModelLodPreset {
            scale: f32::from_bits(0x3b03_126f),
            min_distance: 800.0,
            min: 0.6,
            max: 1.0,
        },
        9 => ModelLodPreset {
            scale: f32::from_bits(0x3a83_126f),
            min_distance: 1000.0,
            min: 1.0,
            max: 1.0,
        },
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderSceneInstance {
    pub thing_index: usize,
    pub thing_guid: u32,
    /// The actor's template gives it a weapon of its own, which is made, and takes its guid,
    /// just before the actor.
    /// What the thing's template makes before it, in the order the things take guids.
    pub made_first: Vec<crate::templates::MadeFirst>,
    /// Whether the weapon the actor's template gives it makes an overlay thing, such as a
    /// trail, when the actor takes it up as the scene starts.
    pub weapon_overlay: bool,
    pub template_name: Option<String>,
    pub actor_npc_reference: Option<String>,
    /// String-table key for the thing's name. A scene may give one thing its own key (a
    /// haven bed is named "REST"), which wins over the key in its template.
    pub display_name_key: Option<String>,
    pub thing_type: Option<u32>,
    pub thing_flags: Option<u32>,
    pub collide_type: i32,
    pub collide_radius_bits: u32,
    pub collide_height_bits: u32,
    pub proximity_radius_bits: u32,
    pub container_flags: i32,
    pub container_health_bits: u32,
    /// The treasure class the scene gives the thing in place of its template's.
    pub treasure_class: Option<u32>,
    pub actor_health_bits: Option<u32>,
    pub actor_max_health_bits: Option<u32>,
    /// The actor's walking and running speeds, in units per second.
    pub actor_walk_speed_bits: Option<u32>,
    pub actor_run_speed_bits: Option<u32>,
    pub actor_base_stat_bits: Vec<(i32, u32)>,
    pub actor_soak_bits: [u32; 10],
    pub actor_archetype: Option<u8>,
    /// The flags the actor starts with, from its template.
    pub actor_flags: Option<i32>,
    /// The experience the party gets for killing the actor, when its template gives it.
    pub actor_experience: Option<i32>,
    pub model_name: Option<String>,
    pub model_loaded: bool,
    pub model_materials: Vec<String>,
    pub head_model_name: Option<String>,
    pub head_motion_set_name: Option<String>,
    pub head_drawable_index: Option<u32>,
    pub embedded_static_materials: Vec<String>,
    pub motion_set_name: Option<String>,
    pub drawable_index: Option<u32>,
    pub render_flags_defined: bool,
    pub model_flags_defined: bool,
    pub frame_count: usize,
    pub first_frame_position: Option<[f32; 3]>,
    pub first_frame_aux_vector: Option<[f32; 3]>,
    pub sector_links: Vec<u32>,
    pub surface_values: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderSceneDrawable {
    pub thing_index: usize,
    pub thing_guid: u32,
    pub template_name: Option<String>,
    pub thing_type: Option<u32>,
    pub thing_flags: Option<u32>,
    pub model_name: String,
    pub frame_position: Option<[f32; 3]>,
    pub frame_aux_vector: Option<[f32; 3]>,
    pub model_bounds: Option<([f32; 3], [f32; 3])>,
    /// Exact render-model resource half-space planes when the model came from
    /// an NSD embedded render instance. External NOD resources do not carry
    /// this block in their on-disk format.
    pub model_collision_planes: Vec<[f32; 4]>,
    pub has_surface_values: bool,
    pub has_prelit_colors: bool,
    pub render_flags: Option<u32>,
    pub model_lighting: RenderModelLighting,
    pub animation: Option<RenderModelAnimationPlan>,
    pub motion_set: Option<RenderModelMotionSetPlan>,
    pub runtime: RenderModelInstanceRuntime,
    pub geometry: RenderModelGeometry,
    pub render_plan: RenderModelRenderPlan,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderModelInstanceRuntime {
    pub model_name: String,
    pub model_flags: u32,
    pub allocation_size: u32,
    pub duplicates_lod_face_indices: bool,
    pub has_saved_surface_table: bool,
    pub surface_color_count_matches_group_vertices: bool,
    pub expected_surface_color_count: u32,
    pub saved_surface_color_count: u32,
    pub surface_color_span_range_errors: u32,
    pub saved_surface_colors: Vec<u32>,
    pub surfaces: Vec<RenderModelInstanceSurface>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderModelInstanceSurface {
    pub group_index: u32,
    pub material_id: i32,
    pub material_name: Option<String>,
    pub mesh_index: u32,
    pub mesh_name: Option<String>,
    pub first_vertex: u32,
    pub vertex_count: u32,
    pub min_vertex_count: u32,
    pub first_face: u32,
    pub face_count: u32,
    pub first_color: u32,
    pub color_count: u32,
    pub has_saved_colors: bool,
    pub group_flags: u16,
    pub state_flags: u16,
    pub bone_index: u8,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderModelGeometry {
    pub model_name: String,
    pub batches: Vec<RenderModelBatch>,
    pub vertices: Vec<RenderModelVertex>,
    pub indices: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderModelVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub weight: f32,
    pub source_vertex_index: u32,
    pub local_vertex_index: u32,
    pub color_argb: u32,
    pub has_prelit_color: bool,
    pub bone_index: u8,
    pub can_blend_parent_bone: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderModelBatch {
    pub group_index: u32,
    pub mesh_index: u32,
    pub mesh_name: Option<String>,
    pub material_id: i32,
    pub material_name: Option<String>,
    pub group_flags: u16,
    pub first_vertex: u32,
    pub vertex_count: u32,
    pub min_vertex_count: u32,
    pub lod_collapse_indices: Vec<u16>,
    pub first_index: u32,
    pub index_count: u32,
    pub first_color: u32,
    pub color_count: u32,
    pub has_prelit_colors: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RenderModelRenderPlan {
    pub materials: Vec<RenderModelMaterialPlan>,
    pub batches: Vec<RenderModelBatchPlan>,
    pub passes: Vec<RenderModelPassPlan>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderModelBatchPlan {
    pub batch_index: u32,
    pub material_index: Option<u32>,
    pub first_pass: u32,
    pub pass_count: u32,
    pub has_prelit_colors: bool,
}

pub(crate) fn load_nod_model(
    provider: &AssetProvider,
    model_name: &str,
    cache: &mut BTreeMap<String, Option<NodModel>>,
) -> Option<NodModel> {
    let key = model_name.to_ascii_lowercase();
    if !cache.contains_key(&key) {
        let loaded = provider
            .open(
                re_core::path::with_extension(model_name, ".nod"),
                AssetClass::Model,
            )
            .ok()
            .and_then(|blob| parse_nod(&blob.resolved_path, &blob.bytes).ok());
        cache.insert(key.clone(), loaded);
    }
    cache.get(&key).cloned().flatten()
}

pub(crate) fn build_scene_drawable(
    provider: &AssetProvider,
    cache: &mut RenderSceneBuildCache,
    level: Option<&RenderLevelPlan>,
    thing_index: usize,
    thing_guid: u32,
    template_name: Option<String>,
    thing_type: Option<u32>,
    thing_flags: Option<u32>,
    model_name: &str,
    motion_set_name: Option<&str>,
    model: &NodModel,
    frame_position: Option<[f32; 3]>,
    frame_aux_vector: Option<[f32; 3]>,
    sector_links: &[u32],
    surface_values: &[u32],
    render_flags: Option<u32>,
    animation_bone_source: Option<(&str, &[NodBone])>,
) -> Result<RenderSceneDrawable, DataError> {
    let runtime = build_model_instance_runtime(
        model,
        if surface_values.is_empty() {
            None
        } else {
            Some(surface_values)
        },
    )?;
    let geometry = build_model_geometry(model, Some(&runtime))?;
    let render_plan = build_model_render_plan(provider, &geometry, cache)?;
    let has_prelit_colors = geometry.batches.iter().any(|batch| batch.has_prelit_colors);
    let (animation_bone_key, animation_bones) =
        animation_bone_source.unwrap_or((model.name.as_str(), model.bones.as_slice()));
    let motion_set = motion_set_name
        .and_then(|motion_set_name| load_model_motion_set_plan(provider, motion_set_name, cache));
    let animation = motion_set_name.and_then(|motion_set_name| {
        load_model_animation(
            provider,
            motion_set_name,
            animation_bone_key,
            animation_bones,
            cache,
        )
    });

    Ok(RenderSceneDrawable {
        thing_index,
        thing_guid,
        template_name,
        thing_type,
        thing_flags,
        model_name: model_name.to_owned(),
        frame_position,
        frame_aux_vector,
        model_bounds: Some((
            [model.bounds.min.x, model.bounds.min.y, model.bounds.min.z],
            [model.bounds.max.x, model.bounds.max.y, model.bounds.max.z],
        )),
        model_collision_planes: Vec::new(),
        has_surface_values: !surface_values.is_empty(),
        has_prelit_colors,
        render_flags,
        model_lighting: model_lighting_for_thing(level, thing_type, sector_links, frame_position),
        animation,
        motion_set,
        runtime,
        geometry,
        render_plan,
    })
}

pub fn append_model_drawable_to_render_scene_plan_with_cache(
    provider: &AssetProvider,
    plan: &mut RenderScenePlan,
    cache: &mut RenderSceneBuildCache,
    thing_index: usize,
    thing_guid: u32,
    template_name: Option<String>,
    thing_type: Option<u32>,
    model_name: &str,
    motion_set_name: Option<&str>,
    frame_position: [f32; 3],
    frame_aux_vector: [f32; 3],
) -> Result<bool, DataError> {
    let Some(model) = load_nod_model(provider, model_name, &mut cache.nod_models) else {
        return Ok(false);
    };
    let drawable = build_scene_drawable(
        provider,
        cache,
        plan.level.as_ref(),
        thing_index,
        thing_guid,
        template_name,
        thing_type,
        None,
        model_name,
        motion_set_name,
        &model,
        Some(frame_position),
        Some(frame_aux_vector),
        &[],
        &[],
        None,
        None,
    )?;
    plan.drawables.push(drawable);
    Ok(true)
}

pub fn replace_model_drawable_in_render_scene_plan_with_cache(
    provider: &AssetProvider,
    plan: &mut RenderScenePlan,
    cache: &mut RenderSceneBuildCache,
    thing_guid: u32,
    model_name: &str,
) -> Result<bool, DataError> {
    let instance_index = plan
        .instances
        .iter()
        .position(|instance| instance.thing_guid == thing_guid);
    let drawable_index = instance_index
        .and_then(|index| plan.instances[index].drawable_index)
        .and_then(|index| usize::try_from(index).ok())
        .or_else(|| {
            plan.drawables
                .iter()
                .position(|drawable| drawable.thing_guid == thing_guid)
        });
    let Some(drawable_index) = drawable_index else {
        return Ok(false);
    };
    let Some(previous) = plan.drawables.get(drawable_index).cloned() else {
        return Ok(false);
    };
    let Some(model) = load_nod_model(provider, model_name, &mut cache.nod_models) else {
        return Ok(false);
    };
    let instance = instance_index.map(|index| plan.instances[index].clone());
    let motion_set_name = instance
        .as_ref()
        .and_then(|instance| instance.motion_set_name.as_deref())
        .or_else(|| {
            previous
                .motion_set
                .as_ref()
                .map(|motion_set| motion_set.motion_set_name.as_str())
        });
    let sector_links = instance
        .as_ref()
        .map(|instance| instance.sector_links.as_slice())
        .unwrap_or(&[]);
    let surface_values = instance
        .as_ref()
        .map(|instance| instance.surface_values.as_slice())
        .unwrap_or(&[]);
    let replacement = build_scene_drawable(
        provider,
        cache,
        plan.level.as_ref(),
        previous.thing_index,
        previous.thing_guid,
        previous.template_name.clone(),
        previous.thing_type,
        previous.thing_flags,
        model_name,
        motion_set_name,
        &model,
        previous.frame_position,
        previous.frame_aux_vector,
        sector_links,
        surface_values,
        previous.render_flags,
        None,
    )?;

    plan.drawables[drawable_index] = replacement;
    if let Some(instance_index) = instance_index {
        let model_materials =
            crate::templates::load_render_model_info(provider, model_name, &mut cache.model_infos)
                .map(|model| model.materials)
                .unwrap_or_default();
        let instance = &mut plan.instances[instance_index];
        instance.model_name = Some(model_name.to_owned());
        instance.model_loaded = true;
        instance.model_materials = model_materials;
    }
    Ok(true)
}

pub(crate) fn normalized_model_stem(model_name: &str) -> String {
    let mut value = model_name.trim().trim_end_matches('\0').replace('\\', "/");
    let lower = value.to_ascii_lowercase();
    for extension in [".nod", ".nam", ".tga"] {
        if lower.ends_with(extension) {
            value.truncate(value.len() - extension.len());
            break;
        }
    }
    value
}

pub(crate) fn build_embedded_static_drawable(
    provider: &AssetProvider,
    cache: &mut RenderSceneBuildCache,
    level: Option<&RenderLevelPlan>,
    thing_index: usize,
    thing_guid: u32,
    template_name: Option<String>,
    thing_type: Option<u32>,
    thing_flags: Option<u32>,
    static_model: &NsdStaticModel,
    frame_position: Option<[f32; 3]>,
    frame_aux_vector: Option<[f32; 3]>,
    sector_links: &[u32],
    surface_values: &[u32],
) -> Result<RenderSceneDrawable, DataError> {
    let model_name = format!("embedded_static:{thing_index}");
    let runtime = build_embedded_static_runtime(&model_name, static_model, surface_values)?;
    let geometry = build_embedded_static_geometry(&model_name, static_model, Some(&runtime))?;
    let render_plan = build_model_render_plan(provider, &geometry, cache)?;
    let has_prelit_colors = geometry.batches.iter().any(|batch| batch.has_prelit_colors);

    Ok(RenderSceneDrawable {
        thing_index,
        thing_guid,
        template_name,
        thing_type,
        thing_flags,
        model_name,
        frame_position,
        frame_aux_vector,
        model_bounds: Some((
            [
                static_model.bounds_min.x,
                static_model.bounds_min.y,
                static_model.bounds_min.z,
            ],
            [
                static_model.bounds_max.x,
                static_model.bounds_max.y,
                static_model.bounds_max.z,
            ],
        )),
        model_collision_planes: static_model.collision_planes.clone(),
        has_surface_values: !surface_values.is_empty(),
        has_prelit_colors,
        render_flags: None,
        model_lighting: model_lighting_for_thing(level, thing_type, sector_links, frame_position),
        animation: None,
        motion_set: None,
        runtime,
        geometry,
        render_plan,
    })
}

pub(crate) fn rotate_model_vector(
    vector: [f32; 3],
    rotation_degrees: Option<[f32; 3]>,
) -> [f32; 3] {
    let Some(rotation_degrees) = rotation_degrees else {
        return vector;
    };
    if !rotation_degrees.iter().all(|value| value.is_finite()) {
        return vector;
    }
    mat34_transform_vector(mat34_from_euler_degrees(rotation_degrees), vector)
}

pub(crate) fn build_model_instance_runtime(
    model: &NodModel,
    saved_surface_colors: Option<&[u32]>,
) -> Result<RenderModelInstanceRuntime, DataError> {
    let expected_surface_color_count = compute_model_group_vertex_count(model)?;
    let saved_surface_color_count = saved_surface_colors.map_or(0, |colors| colors.len() as u32);
    let mut runtime = RenderModelInstanceRuntime {
        model_name: model.name.clone(),
        model_flags: model.flags,
        allocation_size: compute_model_instance_allocation_size(model)?,
        duplicates_lod_face_indices: model.has_lod(),
        has_saved_surface_table: saved_surface_colors.is_some(),
        surface_color_count_matches_group_vertices: saved_surface_colors.is_none()
            || saved_surface_color_count == expected_surface_color_count,
        expected_surface_color_count,
        saved_surface_color_count,
        surface_color_span_range_errors: 0,
        saved_surface_colors: saved_surface_colors.unwrap_or_default().to_vec(),
        surfaces: Vec::with_capacity(model.groups.len()),
    };

    let mut first_color = 0u32;
    for (group_index, group) in model.groups.iter().enumerate() {
        validate_model_group_ranges(model, group)?;
        let vertex_count = u32::from(group.num_vertices);
        let has_saved_colors = if runtime.has_saved_surface_table {
            let has_span = first_color <= runtime.saved_surface_color_count
                && vertex_count <= runtime.saved_surface_color_count - first_color;
            if !has_span {
                runtime.surface_color_span_range_errors += 1;
            }
            has_span
        } else {
            false
        };
        runtime.surfaces.push(RenderModelInstanceSurface {
            group_index: checked_u32(group_index, "model group index")?,
            material_id: group.material_id,
            material_name: material_name_for_group(model, group),
            mesh_index: u32::from(group.mesh_num),
            mesh_name: model.mesh_names.get(group.mesh_num as usize).cloned(),
            first_vertex: group.first_vertex,
            vertex_count,
            min_vertex_count: u32::from(group.min_vertices),
            first_face: group.first_face,
            face_count: u32::from(group.num_faces),
            first_color,
            color_count: vertex_count,
            has_saved_colors,
            group_flags: group.flags,
            state_flags: 0,
            bone_index: group.bone_num,
        });
        first_color = first_color
            .checked_add(vertex_count)
            .ok_or_else(|| DataError::RenderScene("model surface color count overflow".into()))?;
    }
    Ok(runtime)
}

pub(crate) fn build_model_geometry(
    model: &NodModel,
    runtime: Option<&RenderModelInstanceRuntime>,
) -> Result<RenderModelGeometry, DataError> {
    if let Some(runtime) = runtime {
        if runtime.surfaces.len() != model.groups.len() {
            return Err(DataError::RenderScene(format!(
                "model {} runtime surface count mismatch",
                model.name
            )));
        }
    }

    let mut geometry = RenderModelGeometry {
        model_name: model.name.clone(),
        batches: Vec::with_capacity(model.groups.len()),
        vertices: Vec::with_capacity(model.vertices.len()),
        indices: Vec::with_capacity(model.faces.len().saturating_mul(3)),
    };

    for (group_index, group) in model.groups.iter().enumerate() {
        validate_model_group_ranges(model, group)?;
        let surface = runtime.and_then(|runtime| runtime.surfaces.get(group_index));
        let has_surface_colors = runtime.zip(surface).is_some_and(|(runtime, surface)| {
            surface.has_saved_colors
                && surface.first_color <= runtime.saved_surface_colors.len() as u32
                && surface.color_count
                    <= runtime.saved_surface_colors.len() as u32 - surface.first_color
                && surface.color_count == u32::from(group.num_vertices)
        });

        let mut batch = RenderModelBatch {
            group_index: checked_u32(group_index, "model group index")?,
            mesh_index: u32::from(group.mesh_num),
            mesh_name: model.mesh_names.get(group.mesh_num as usize).cloned(),
            material_id: group.material_id,
            material_name: material_name_for_group(model, group),
            group_flags: group.flags,
            first_vertex: checked_u32(geometry.vertices.len(), "model first vertex")?,
            vertex_count: 0,
            min_vertex_count: u32::from(group.min_vertices),
            lod_collapse_indices: if model.has_lod() && (group.flags & NOD_GROUP_HAS_LOD) != 0 {
                let start = group.first_vertex as usize;
                let end = start.saturating_add(group.num_vertices as usize);
                model
                    .lod_collapse_indices
                    .get(start..end)
                    .unwrap_or_default()
                    .to_vec()
            } else {
                Vec::new()
            },
            first_index: checked_u32(geometry.indices.len(), "model first index")?,
            index_count: 0,
            first_color: surface.map_or(0, |surface| surface.first_color),
            color_count: if has_surface_colors {
                surface.map_or(0, |surface| surface.color_count)
            } else {
                0
            },
            has_prelit_colors: has_surface_colors,
        };

        for local_vertex in 0..u32::from(group.num_vertices) {
            let source_vertex_index = group.first_vertex + local_vertex;
            let source = &model.vertices[source_vertex_index as usize];
            let mut color_argb = 0xffff_ffff;
            if has_surface_colors {
                let runtime = runtime.expect("surface colors require runtime");
                let surface = surface.expect("surface colors require surface");
                color_argb =
                    runtime.saved_surface_colors[(surface.first_color + local_vertex) as usize];
            }
            let bone_index = if (group.flags & NOD_GROUP_NO_SKINNING) != 0 {
                group.bone_num
            } else {
                source.bone_num
            };
            let can_blend_parent_bone =
                (group.flags & (NOD_GROUP_NO_SKINNING | NOD_GROUP_NO_WEIGHTS)) == 0;
            geometry.vertices.push(RenderModelVertex {
                position: [source.position.x, source.position.y, source.position.z],
                normal: [source.normal.x, source.normal.y, source.normal.z],
                uv: [source.uv.x, source.uv.y],
                weight: source.weight,
                source_vertex_index,
                local_vertex_index: local_vertex,
                color_argb,
                has_prelit_color: has_surface_colors,
                bone_index,
                can_blend_parent_bone,
            });
        }

        for local_face in 0..u32::from(group.num_faces) {
            let face = &model.faces[(group.first_face + local_face) as usize];
            for local_vertex_index in face.vertex_indices {
                if local_vertex_index >= group.num_vertices {
                    return Err(DataError::RenderScene(format!(
                        "model {} group {group_index} face {local_face} references vertex {} outside {}",
                        model.name, local_vertex_index, group.num_vertices
                    )));
                }
                geometry
                    .indices
                    .push(batch.first_vertex + u32::from(local_vertex_index));
            }
        }

        batch.vertex_count =
            checked_u32(geometry.vertices.len(), "model vertex count")? - batch.first_vertex;
        batch.index_count =
            checked_u32(geometry.indices.len(), "model index count")? - batch.first_index;
        geometry.batches.push(batch);
    }

    Ok(geometry)
}

pub(crate) fn build_model_render_plan(
    provider: &AssetProvider,
    geometry: &RenderModelGeometry,
    cache: &mut RenderSceneBuildCache,
) -> Result<RenderModelRenderPlan, DataError> {
    let mut plan = RenderModelRenderPlan::default();
    let mut material_index_map = BTreeMap::<String, u32>::new();

    for (batch_index, batch) in geometry.batches.iter().enumerate() {
        let batch_index = checked_u32(batch_index, "model batch index")?;
        let mut batch_plan = RenderModelBatchPlan {
            batch_index,
            material_index: None,
            first_pass: checked_u32(plan.passes.len(), "model first pass")?,
            pass_count: 0,
            has_prelit_colors: batch.has_prelit_colors,
        };

        if let Some(material_name) = &batch.material_name {
            append_model_material(
                provider,
                batch,
                &mut plan.materials,
                &mut material_index_map,
                cache,
            )?;
            let material_index = material_index_map[&material_name.to_ascii_lowercase()];
            batch_plan.material_index = Some(material_index);
            batch_plan.first_pass = checked_u32(plan.passes.len(), "model first pass")?;
            append_model_passes_for_batch(
                &plan.materials[material_index as usize],
                material_index,
                batch_index,
                &mut plan.passes,
            )?;
            batch_plan.pass_count =
                checked_u32(plan.passes.len(), "model pass count")? - batch_plan.first_pass;
        }

        plan.batches.push(batch_plan);
    }
    Ok(plan)
}

pub(crate) fn compute_model_group_vertex_count(model: &NodModel) -> Result<u32, DataError> {
    let mut count = 0u32;
    for group in &model.groups {
        count = count
            .checked_add(u32::from(group.num_vertices))
            .ok_or_else(|| DataError::RenderScene("model vertex count overflow".into()))?;
    }
    Ok(count)
}

pub(crate) fn compute_model_instance_allocation_size(model: &NodModel) -> Result<u32, DataError> {
    let mut size = NOD_INSTANCE_FIXED_SIZE;
    size = size
        .checked_add(
            checked_u32(model.bones.len(), "model bone count")?
                .checked_mul(NOD_INSTANCE_BONE_RUNTIME_SIZE)
                .ok_or_else(|| DataError::RenderScene("model bone allocation overflow".into()))?,
        )
        .ok_or_else(|| DataError::RenderScene("model allocation overflow".into()))?;
    size = size
        .checked_add(
            checked_u32(model.groups.len(), "model group count")?
                .checked_mul(NOD_INSTANCE_SURFACE_RUNTIME_SIZE)
                .ok_or_else(|| {
                    DataError::RenderScene("model surface allocation overflow".into())
                })?,
        )
        .ok_or_else(|| DataError::RenderScene("model allocation overflow".into()))?;
    if model.has_lod() {
        size = size
            .checked_add(
                checked_u32(model.faces.len(), "model face count")?
                    .checked_mul(NOD_INSTANCE_FACE_INDEX_SIZE)
                    .ok_or_else(|| {
                        DataError::RenderScene("model lod allocation overflow".into())
                    })?,
            )
            .ok_or_else(|| DataError::RenderScene("model allocation overflow".into()))?;
    }
    Ok(size)
}

pub(crate) fn validate_model_group_ranges(
    model: &NodModel,
    group: &NodMeshGroup,
) -> Result<(), DataError> {
    let first_vertex = group.first_vertex as usize;
    let vertex_count = usize::from(group.num_vertices);
    let first_face = group.first_face as usize;
    let face_count = usize::from(group.num_faces);
    if first_vertex > model.vertices.len()
        || vertex_count > model.vertices.len().saturating_sub(first_vertex)
        || first_face > model.faces.len()
        || face_count > model.faces.len().saturating_sub(first_face)
    {
        return Err(DataError::RenderScene(format!(
            "model {} has invalid group range",
            model.name
        )));
    }
    Ok(())
}

pub(crate) fn append_level_surface(
    sector: &NilSector,
    sector_index: u32,
    surface_index: u32,
    surface: &NilSurface,
    sector_vertex_cursor: &mut usize,
    geometry: &mut RenderLevelGeometry,
) -> Result<(), DataError> {
    if surface.plane_index as usize >= sector.surface_planes.len() {
        return Err(DataError::RenderScene(format!(
            "NIL sector {sector_index} surface {surface_index} references missing plane {}",
            surface.plane_index
        )));
    }

    let surface_vertex_count = usize::from(surface.vertex_count);
    if sector_vertex_cursor.saturating_add(surface_vertex_count) > sector.sector_vertices.len() {
        return Err(DataError::RenderScene(format!(
            "NIL sector {sector_index} surface {surface_index} overruns sector vertices"
        )));
    }

    let mut polygon = RenderLevelPolygon {
        sector_index,
        surface_index,
        plane_index: surface.plane_index,
        plane: {
            let plane = &sector.surface_planes[surface.plane_index as usize];
            [
                plane.normal.x,
                plane.normal.y,
                plane.normal.z,
                plane.distance,
            ]
        },
        path_node_index_raw: surface.path_node_index_raw,
        first_vertex: checked_u32(geometry.vertices.len(), "first vertex")?,
        vertex_count: u32::from(surface.vertex_count),
        first_index: checked_u32(geometry.indices.len(), "first index")?,
        index_count: 0,
    };

    for local_vertex in 0..surface_vertex_count {
        let sector_vertex_index = *sector_vertex_cursor + local_vertex;
        let source = &sector.sector_vertices[sector_vertex_index];
        let position = sector.vertices.get(source.vertex_index as usize).ok_or_else(|| {
            DataError::RenderScene(format!(
                "NIL sector {sector_index} surface {surface_index} references missing vertex {}",
                source.vertex_index
            ))
        })?;
        let (base_uv, lightmap_uv) = decode_nil_sector_vertex_uv(source.payload_words);
        geometry.vertices.push(RenderLevelVertex {
            position: [position.x, position.y, position.z],
            base_uv,
            lightmap_uv,
            source_vertex_index: source.vertex_index,
            source_sector_vertex_index: checked_u16(sector_vertex_index, "sector vertex index")?,
            field_02: source.field_02,
            flags: source.flags,
            payload_words: source.payload_words,
        });
    }

    if surface.vertex_count >= 3 {
        for local_vertex in 1..u32::from(surface.vertex_count) - 1 {
            geometry.indices.push(polygon.first_vertex);
            geometry.indices.push(polygon.first_vertex + local_vertex);
            geometry
                .indices
                .push(polygon.first_vertex + local_vertex + 1);
        }
    }
    polygon.index_count = checked_u32(geometry.indices.len(), "index count")? - polygon.first_index;
    geometry.polygons.push(polygon);
    *sector_vertex_cursor += surface_vertex_count;
    Ok(())
}

impl RenderSceneBuildCache {
    pub fn cached_nod_model_count(&self) -> usize {
        self.nod_models
            .values()
            .filter(|model| model.is_some())
            .count()
    }

    pub fn cached_model_info_count(&self) -> usize {
        self.model_infos
            .values()
            .filter(|model| model.is_some())
            .count()
    }
}
