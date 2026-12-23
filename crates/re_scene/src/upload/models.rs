//! Model drawables, CPU skinning inputs and attachments.

use super::*;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub struct ModelUploadVertex {
    pub position: [f32; 3],
    pub weight: f32,
    pub normal: [f32; 3],
    pub bone_index: u32,
    pub uv: [f32; 2],
    pub source_vertex_index: u32,
    pub local_vertex_index: u32,
    pub color_rgba: [f32; 4],
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelUploadBatch {
    pub batch_index: u32,
    pub group_index: u32,
    pub mesh_name: Option<String>,
    pub material_name: Option<String>,
    pub first_index: u32,
    pub index_count: u32,
    pub first_vertex: u32,
    pub vertex_count: u32,
    pub min_vertex_count: u32,
    pub lod_collapse_indices: Vec<u16>,
    pub material_index: Option<u32>,
    pub first_pass: u32,
    pub pass_count: u32,
    pub has_prelit_colors: bool,
    pub two_sided: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelUploadDrawable {
    pub thing_guid: u32,
    pub thing_index: usize,
    pub thing_type: Option<u32>,
    /// Child render-model slots reuse the parent actor's evaluated bone poses
    /// and combine them with the child model's own inverse-bind data.
    /// This is an upload-drawable index, not an authored scene thing index.
    pub parent_pose_drawable_index: Option<usize>,
    pub model_name: String,
    pub frame_position: Option<[f32; 3]>,
    pub frame_aux_vector: Option<[f32; 3]>,
    pub animation: Option<ModelAnimationUpload>,
    pub motion_set: Option<ModelMotionSetUpload>,
    pub vertices: Vec<ModelUploadVertex>,
    pub indices: Vec<u32>,
    pub batches: Vec<ModelUploadBatch>,
    pub materials: Vec<MaterialUploadDesc>,
    pub has_surface_values: bool,
    pub has_prelit_colors: bool,
    pub ambient_rgb: [f32; 3],
    pub global_light_rgb: [f32; 3],
    pub global_light_direction: [f32; 3],
    pub global_light_intensity: f32,
    pub global_light_style_id: u32,
    /// The sector the model stands in; it picks which level lights reach the model.
    pub sector_index: Option<u32>,
    pub casts_shadow: bool,
    pub casts_full_shadow: bool,
    pub light_style_vertices: Vec<ModelLightStyleVertexUpload>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelMotionSetUpload {
    pub name: String,
    pub motions: Vec<ModelMotionEntryUpload>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelMotionEntryUpload {
    pub index: u32,
    pub mode: String,
    pub animation_name: String,
    pub flags: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelAnimationUpload {
    pub name: String,
    pub duration_ms: f32,
    pub event_tags: Vec<ModelAnimationEventUpload>,
    pub motion_tags: Vec<ModelAnimationMotionTagUpload>,
    pub mouth_shapes: Vec<ModelAnimationMouthShapeUpload>,
    pub frame_position: Option<[f32; 3]>,
    pub frame_aux_vector: Option<[f32; 3]>,
    pub base_vertices: Vec<ModelAnimationVertexUpload>,
    pub bones: Vec<ModelAnimationBoneUpload>,
    pub tracks: Vec<ModelAnimationTrackUpload>,
    /// Shows the first frame and waits until a script plays a motion.
    pub hold_first_frame: bool,
    /// Runs once from when the thing comes into being and rests on its last frame.
    pub plays_once: bool,
    /// Starts at once instead of fading in over the pose shown before.
    pub no_fade_in: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ModelAnimationMouthShapeUpload {
    pub shape: char,
    pub bone_index: u32,
    pub rotation: [f32; 3],
    pub translation: [f32; 3],
    pub has_translation: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ModelAnimationEventUpload {
    pub frame: f32,
    pub tag_type: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelAnimationMotionTagUpload {
    pub name: String,
    pub tag_id: Option<u32>,
    pub bone_index: u32,
    pub offset: [f32; 3],
    pub has_offset: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ModelAnimationVertexUpload {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub weight: f32,
    pub bone_index: u32,
    pub can_blend_parent_bone: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ModelAnimationBoneUpload {
    pub rest_translate: [f32; 3],
    pub rest_matrix_inverse: [f32; 12],
    pub parent_id: i16,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelAnimationTrackUpload {
    pub bone_index: u32,
    pub track_type: u32,
    pub keys: Vec<ModelAnimationKeyUpload>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ModelAnimationKeyUpload {
    pub frame_ms: f32,
    pub frame_scale: f32,
    pub value: [f32; 3],
    pub c_factor: [f32; 3],
    pub b_factor: [f32; 3],
    pub a_factor: [f32; 3],
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SectorModelAmbientUpload {
    pub sector_index: u32,
    pub ambient_rgb: [f32; 3],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkyAnimationUpload {
    pub name: String,
    pub duration_ms: f32,
    pub bone_count: u32,
    pub bones: Vec<SkyAnimationBoneUpload>,
    pub tracks: Vec<SkyAnimationTrackUpload>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SkyAnimationBoneUpload {
    pub rest_translate: [f32; 3],
    pub rest_matrix_inverse: [f32; 12],
    pub parent_id: i16,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkyAnimationTrackUpload {
    pub bone_index: u32,
    pub track_type: u32,
    pub keys: Vec<SkyAnimationKeyUpload>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SkyAnimationKeyUpload {
    pub frame_ms: f32,
    pub frame_scale: f32,
    pub value: [f32; 3],
    pub c_factor: [f32; 3],
    pub b_factor: [f32; 3],
    pub a_factor: [f32; 3],
}

pub(crate) const MODEL_AMBIENT_SCALE: f32 = 0.0025510204;

pub(crate) fn build_model_ambient_uploads(
    level: Option<&crate::RenderLevelPlan>,
) -> ([f32; 3], Vec<SectorModelAmbientUpload>) {
    let Some(level) = level else {
        return ([1.0; 3], Vec::new());
    };
    let game_fallback = |sector_index: Option<usize>| {
        let mut rgb = level.ambient_color;
        if let Some(sector_index) = sector_index
            && let Some(sector) = level.sector_ambient_colors.get(sector_index)
        {
            for channel in 0..3 {
                rgb[channel] = rgb[channel].max(sector[channel]);
            }
        }
        std::array::from_fn(|channel| (rgb[channel] * MODEL_AMBIENT_SCALE / 255.0).clamp(0.0, 1.0))
    };
    let default_ambient = game_fallback(None);
    let sectors = (0..level.sector_count)
        .map(|sector_index| SectorModelAmbientUpload {
            sector_index: sector_index as u32,
            ambient_rgb: game_fallback(Some(sector_index)),
        })
        .collect();
    (default_ambient, sectors)
}

pub(crate) fn should_upload_drawable_for_render(drawable: &crate::RenderSceneDrawable) -> bool {
    !is_invisible_trigger_drawable(drawable) && !is_status_bar_head(drawable)
}

/// A player's head is only seen in the status bar, which draws it in a scene of its own.
fn is_status_bar_head(drawable: &crate::RenderSceneDrawable) -> bool {
    drawable
        .template_name
        .as_deref()
        .is_some_and(|name| name.ends_with(crate::render_scene::HEAD_TEMPLATE_SUFFIX))
}

pub(crate) fn is_invisible_trigger_drawable(drawable: &crate::RenderSceneDrawable) -> bool {
    if !drawable.model_name.starts_with("embedded_static:") {
        return false;
    }

    let template_is_trigger_region = drawable
        .template_name
        .as_deref()
        .is_some_and(|name| name.to_ascii_lowercase().starts_with("trigger_region"));
    let black_only_type_3 = drawable.thing_type == Some(3)
        && !drawable.geometry.batches.is_empty()
        && drawable
            .geometry
            .batches
            .iter()
            .filter_map(|batch| batch.material_name.as_deref())
            .all(is_black_material_name);

    template_is_trigger_region || black_only_type_3
}

pub(crate) fn build_sky_animation_upload(
    animation: &crate::RenderSkyAnimationPlan,
) -> SkyAnimationUpload {
    SkyAnimationUpload {
        name: animation.name.clone(),
        duration_ms: animation.duration_ms,
        bone_count: animation.bone_count,
        bones: animation
            .bones
            .iter()
            .map(|bone| SkyAnimationBoneUpload {
                rest_translate: bone.rest_translate,
                rest_matrix_inverse: bone.rest_matrix_inverse,
                parent_id: bone.parent_id,
            })
            .collect(),
        tracks: animation
            .tracks
            .iter()
            .map(|track| SkyAnimationTrackUpload {
                bone_index: track.bone_index,
                track_type: track.track_type,
                keys: track
                    .keys
                    .iter()
                    .map(|key| SkyAnimationKeyUpload {
                        frame_ms: key.frame_ms,
                        frame_scale: key.frame_scale,
                        value: key.value,
                        c_factor: key.c_factor,
                        b_factor: key.b_factor,
                        a_factor: key.a_factor,
                    })
                    .collect(),
            })
            .collect(),
    }
}

pub(crate) fn transformed_drawable_bounds(
    drawable: &crate::RenderSceneDrawable,
) -> Option<(glam::Vec3, glam::Vec3)> {
    let mut min = glam::Vec3::splat(f32::INFINITY);
    let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
    for vertex in &drawable.geometry.vertices {
        let position = glam::Vec3::from_array(transform_model_position(
            vertex.position,
            drawable.frame_position,
            drawable.frame_aux_vector,
        ));
        if !position.is_finite() {
            continue;
        }
        min = min.min(position);
        max = max.max(position);
    }
    min.is_finite()
        .then_some((min, max))
        .filter(|(min, max)| max.cmpge(*min).all())
}

pub(crate) fn model_drawable_bounds(
    drawable: &ModelUploadDrawable,
) -> Option<(glam::Vec3, glam::Vec3)> {
    let mut min = glam::Vec3::splat(f32::INFINITY);
    let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
    for vertex in &drawable.vertices {
        let position = glam::Vec3::from_array(vertex.position);
        if !position.is_finite() {
            continue;
        }
        min = min.min(position);
        max = max.max(position);
    }
    min.is_finite()
        .then_some((min, max))
        .filter(|(min, max)| max.cmpge(*min).all())
}

pub(crate) fn build_model_upload(drawable: &crate::RenderSceneDrawable) -> ModelUploadDrawable {
    let mut light_style_vertices = Vec::new();
    let vertices = drawable
        .geometry
        .vertices
        .iter()
        .enumerate()
        .map(|(vertex_index, vertex)| {
            let position = transform_model_position(
                vertex.position,
                drawable.frame_position,
                drawable.frame_aux_vector,
            );
            let normal = transform_model_normal(vertex.normal, drawable.frame_aux_vector);
            let lighting =
                model_upload_lighting(vertex, position, normal, &drawable.model_lighting);
            if !lighting.contributions.is_empty() {
                light_style_vertices.push(ModelLightStyleVertexUpload {
                    vertex_index: vertex_index as u32,
                    base_color_rgba: lighting.base_color_rgba,
                    contributions: lighting.contributions,
                });
            }
            ModelUploadVertex {
                position,
                weight: vertex.weight,
                normal,
                bone_index: u32::from(vertex.bone_index),
                uv: model_upload_uv(vertex.uv),
                source_vertex_index: vertex.source_vertex_index,
                local_vertex_index: vertex.local_vertex_index,
                color_rgba: lighting.color_rgba,
            }
        })
        .collect();
    let batches = drawable
        .geometry
        .batches
        .iter()
        .enumerate()
        .map(|(index, batch)| {
            let plan = drawable.render_plan.batches.get(index);
            ModelUploadBatch {
                batch_index: index as u32,
                group_index: batch.group_index,
                mesh_name: batch.mesh_name.clone(),
                material_name: batch.material_name.clone(),
                first_index: batch.first_index,
                index_count: batch.index_count,
                first_vertex: batch.first_vertex,
                vertex_count: batch.vertex_count,
                min_vertex_count: batch.min_vertex_count,
                lod_collapse_indices: batch.lod_collapse_indices.clone(),
                material_index: plan.and_then(|plan| plan.material_index),
                first_pass: plan.map_or(0, |plan| plan.first_pass),
                pass_count: plan.map_or(0, |plan| plan.pass_count),
                has_prelit_colors: batch.has_prelit_colors,
                two_sided: plan
                    .and_then(|plan| plan.material_index)
                    .and_then(|material_index| {
                        drawable.render_plan.materials.get(material_index as usize)
                    })
                    .is_some_and(|material| material.two_sided),
            }
        })
        .collect();
    let materials = drawable
        .render_plan
        .materials
        .iter()
        .map(model_material_upload_desc)
        .collect();

    ModelUploadDrawable {
        thing_guid: drawable.thing_guid,
        thing_index: drawable.thing_index,
        thing_type: drawable.thing_type,
        parent_pose_drawable_index: None,
        model_name: drawable.model_name.clone(),
        frame_position: drawable.frame_position,
        frame_aux_vector: drawable.frame_aux_vector,
        animation: drawable
            .animation
            .as_ref()
            .map(|animation| build_model_animation_upload(drawable, animation)),
        motion_set: drawable
            .motion_set
            .as_ref()
            .map(build_model_motion_set_upload),
        vertices,
        indices: drawable.geometry.indices.clone(),
        batches,
        materials,
        has_surface_values: drawable.has_surface_values,
        has_prelit_colors: drawable.has_prelit_colors,
        ambient_rgb: drawable.model_lighting.ambient_rgb,
        global_light_rgb: drawable.model_lighting.global_light_rgb,
        global_light_direction: drawable.model_lighting.global_light_direction,
        global_light_intensity: drawable.model_lighting.global_light_intensity,
        global_light_style_id: drawable.model_lighting.global_light_style_id,
        sector_index: drawable.model_lighting.sector_index,
        casts_shadow: should_cast_world_shadow(drawable),
        casts_full_shadow: should_cast_full_world_shadow(drawable),
        light_style_vertices,
    }
}

/// A placeholder for a drawable that is never rendered, such as an invisible trigger volume.
/// It keeps the drawable's identity but carries no geometry, materials or animation.
pub(crate) fn build_empty_model_upload(
    drawable: &crate::RenderSceneDrawable,
) -> ModelUploadDrawable {
    let mut upload = build_model_upload(drawable);
    upload.animation = None;
    upload.motion_set = None;
    upload.vertices.clear();
    upload.indices.clear();
    upload.batches.clear();
    upload.materials.clear();
    upload.light_style_vertices.clear();
    upload.casts_shadow = false;
    upload.casts_full_shadow = false;
    upload
}

/// Has the drawables with these numbers follow the pose of the actor they belong to.
pub(crate) fn assign_attachment_pose_sources(
    drawables: &mut [ModelUploadDrawable],
    numbers: impl IntoIterator<Item = usize>,
) {
    for child_index in numbers {
        if is_actor_or_player_thing_type(drawables[child_index].thing_type) {
            continue;
        }
        let thing_index = drawables[child_index].thing_index;
        let thing_guid = drawables[child_index].thing_guid;
        drawables[child_index].parent_pose_drawable_index =
            drawables
                .iter()
                .enumerate()
                .find_map(|(parent_index, candidate)| {
                    (parent_index != child_index
                        && candidate.thing_index == thing_index
                        && candidate.thing_guid == thing_guid
                        && is_actor_or_player_thing_type(candidate.thing_type))
                    .then_some(parent_index)
                });
    }
}

pub(crate) fn model_material_upload_desc(
    material: &crate::RenderModelMaterialPlan,
) -> MaterialUploadDesc {
    MaterialUploadDesc {
        name: material.name.clone(),
        texture_names: material.texture_names.clone(),
        passes: material_upload_passes(
            &material.pass_sources,
            &material.texture_names,
            material.pass_sources.is_empty(),
            material.default_slide_uv_bits,
        ),
        num_frames: material.num_frames,
        page_flip_ms: material.page_flip_ms,
        glow_ramp_style: material.glow_ramp_style,
        flicker_style: material.flicker_style,
        pass_count: material.pass_count as usize,
        implied_from_tga: material.implied_from_tga,
        uses_lightmap: false,
        uses_lightadd: false,
        fully_lit: material.fully_lit,
        add_blend: material.add_blend,
        sub_blend: material.sub_blend,
        alpha_test: material.alpha_test,
        masked: material.masked,
        one_sided: material.one_sided,
        see_through: false,
    }
}

pub(crate) fn build_model_motion_set_upload(
    motion_set: &crate::RenderModelMotionSetPlan,
) -> ModelMotionSetUpload {
    ModelMotionSetUpload {
        name: motion_set.motion_set_name.clone(),
        motions: motion_set
            .motions
            .iter()
            .map(|motion| ModelMotionEntryUpload {
                index: motion.index,
                mode: motion.mode.clone(),
                animation_name: motion.animation_name.clone(),
                flags: motion.flags,
            })
            .collect(),
    }
}

pub(crate) fn build_model_animation_upload(
    drawable: &crate::RenderSceneDrawable,
    animation: &crate::RenderModelAnimationPlan,
) -> ModelAnimationUpload {
    ModelAnimationUpload {
        name: format!(
            "{}:{}:{}",
            animation.motion_set_name, animation.mode, animation.animation_name
        ),
        duration_ms: animation.duration_ms,
        event_tags: animation
            .event_tags
            .iter()
            .map(|tag| ModelAnimationEventUpload {
                frame: tag.frame,
                tag_type: tag.tag_type,
            })
            .collect(),
        motion_tags: animation
            .tags
            .iter()
            .map(|tag| ModelAnimationMotionTagUpload {
                name: tag.name.clone(),
                tag_id: tag.tag_id,
                bone_index: tag.bone_index,
                offset: tag.offset,
                has_offset: tag.has_offset,
            })
            .collect(),
        mouth_shapes: animation
            .mouths
            .iter()
            .map(|mouth| ModelAnimationMouthShapeUpload {
                shape: mouth.shape,
                bone_index: mouth.bone_index,
                rotation: mouth.rotation,
                translation: mouth.translation,
                has_translation: mouth.has_translation,
            })
            .collect(),
        frame_position: drawable.frame_position,
        frame_aux_vector: drawable.frame_aux_vector,
        base_vertices: drawable
            .geometry
            .vertices
            .iter()
            .map(|vertex| ModelAnimationVertexUpload {
                position: vertex.position,
                normal: vertex.normal,
                weight: vertex.weight,
                bone_index: u32::from(vertex.bone_index),
                can_blend_parent_bone: vertex.can_blend_parent_bone,
            })
            .collect(),
        bones: animation
            .bones
            .iter()
            .map(|bone| ModelAnimationBoneUpload {
                rest_translate: bone.rest_translate,
                rest_matrix_inverse: bone.rest_matrix_inverse,
                parent_id: bone.parent_id,
            })
            .collect(),
        tracks: animation
            .tracks
            .iter()
            .map(|track| ModelAnimationTrackUpload {
                bone_index: track.bone_index,
                track_type: track.track_type,
                keys: track
                    .keys
                    .iter()
                    .map(|key| ModelAnimationKeyUpload {
                        frame_ms: key.frame_ms,
                        frame_scale: key.frame_scale,
                        value: key.value,
                        c_factor: key.c_factor,
                        b_factor: key.b_factor,
                        a_factor: key.a_factor,
                    })
                    .collect(),
            })
            .collect(),
        hold_first_frame: animation.hold_first_frame,
        plays_once: animation.plays_once,
        no_fade_in: false,
    }
}

pub(crate) fn model_upload_uv(uv: [f32; 2]) -> [f32; 2] {
    [uv[0], 1.0 - uv[1]]
}

pub(crate) fn transform_model_normal(
    normal: [f32; 3],
    rotation_degrees: Option<[f32; 3]>,
) -> [f32; 3] {
    rotate_model_vector(normal, rotation_degrees)
}
