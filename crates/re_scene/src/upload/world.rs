//! Level geometry, sectors, lightmaps and sky.

use super::*;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub struct WorldUploadVertex {
    pub position: [f32; 3],
    pub _pad0: f32,
    pub base_uv: [f32; 2],
    pub lightmap_uv: [f32; 2],
    pub source_vertex_index: u32,
    pub source_sector_vertex_index: u32,
    pub field_02: u32,
    pub flags: u32,
    pub payload_words: [u32; 4],
    pub color_rgba: [f32; 4],
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorldUploadBatch {
    pub batch_index: u32,
    pub sector_index: u32,
    pub group_index: u32,
    pub flags: u32,
    pub material_name: Option<String>,
    pub first_polygon: u32,
    pub polygon_count: u32,
    pub first_index: u32,
    pub index_count: u32,
    pub first_vertex: u32,
    pub vertex_count: u32,
    pub material_index: Option<u32>,
    pub first_pass: u32,
    pub pass_count: u32,
    pub first_lightmap_binding: u32,
    pub lightmap_binding_count: u32,
    pub uses_lightmap: bool,
    pub uses_lightadd: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorldUploadPlan {
    pub level_name: String,
    pub vertices: Vec<WorldUploadVertex>,
    pub indices: Vec<u32>,
    pub batches: Vec<WorldUploadBatch>,
    pub lightblobs: Vec<WorldLightblobUpload>,
    pub shadowblobs: Vec<WorldShadowblobUpload>,
    pub shadow_casters: Vec<WorldShadowCasterUpload>,
    pub shadow_sources: Vec<WorldShadowSourceUpload>,
    pub shadow_receivers: Vec<WorldShadowReceiverUpload>,
    pub lightmaps: Vec<LightmapUploadDesc>,
    pub lightmap_bindings: Vec<WorldUploadLightmapBinding>,
    pub materials: Vec<MaterialUploadDesc>,
    pub light_style_vertices: Vec<WorldLightStyleVertexUpload>,
}

pub(crate) fn build_world_upload(
    level: &crate::RenderLevelPlan,
    dynamic_lights: &[crate::RenderLocalLightPlan],
    world_dynamic_lights: &[WorldDynamicLightUpload],
    world_dynamic_light_reach: &[f32],
    shadow_caster_bases: &[WorldShadowCaster],
    shadow_casters: &[WorldShadowCaster],
    shadow_height: f32,
) -> WorldUploadPlan {
    let normals = world_vertex_normals(&level.geometry);
    let mut light_style_vertices = Vec::new();
    let vertices = level
        .geometry
        .vertices
        .iter()
        .enumerate()
        .map(|(vertex_index, vertex)| {
            let mut lighting = world_upload_lighting(
                vertex.position,
                normals
                    .get(vertex_index)
                    .copied()
                    .unwrap_or([0.0, 0.0, 1.0]),
                dynamic_lights,
            );
            // How solid the surface is there: polished floors let their reflection through.
            let opacity = (vertex.flags >> 24) as f32 / 255.0;
            lighting.color_rgba[3] = opacity;
            lighting.base_color_rgba[3] = opacity;
            if !lighting.contributions.is_empty() {
                light_style_vertices.push(WorldLightStyleVertexUpload {
                    vertex_index: vertex_index as u32,
                    base_color_rgba: lighting.base_color_rgba,
                    contributions: lighting.contributions,
                });
            }
            WorldUploadVertex {
                position: vertex.position,
                _pad0: 0.0,
                base_uv: vertex.base_uv,
                lightmap_uv: vertex.lightmap_uv,
                source_vertex_index: u32::from(vertex.source_vertex_index),
                source_sector_vertex_index: u32::from(vertex.source_sector_vertex_index),
                field_02: u32::from(vertex.field_02),
                flags: vertex.flags,
                payload_words: vertex.payload_words,
                color_rgba: lighting.color_rgba,
            }
        })
        .collect::<Vec<_>>();
    let batches = level
        .geometry
        .batches
        .iter()
        .enumerate()
        .map(|(index, batch)| {
            let plan = level.batch_plans.get(index);
            WorldUploadBatch {
                batch_index: index as u32,
                sector_index: batch.sector_index,
                group_index: batch.group_index,
                flags: batch.flags,
                material_name: batch.material_name.clone(),
                first_polygon: batch.first_polygon,
                polygon_count: batch.polygon_count,
                first_index: batch.first_index,
                index_count: batch.index_count,
                first_vertex: batch.first_vertex,
                vertex_count: batch.vertex_count,
                material_index: plan.and_then(|plan| plan.material_index),
                first_pass: plan.map_or(0, |plan| plan.first_pass),
                pass_count: plan.map_or(0, |plan| plan.pass_count),
                first_lightmap_binding: plan.map_or(0, |plan| plan.first_lightmap_binding),
                lightmap_binding_count: plan.map_or(0, |plan| plan.lightmap_binding_count),
                uses_lightmap: plan.is_some_and(|plan| plan.uses_lightmap),
                uses_lightadd: plan.is_some_and(|plan| plan.uses_lightadd),
            }
        })
        .collect::<Vec<_>>();
    let shadow_receivers = build_world_shadow_receiver_uploads(&level.geometry, &batches);
    let lightblobs = build_world_lightblob_uploads(
        &level.geometry,
        &batches,
        &level.render_materials,
        world_dynamic_lights,
        world_dynamic_light_reach,
    );
    let shadowblobs =
        build_world_shadowblob_uploads(&level.geometry, &batches, shadow_casters, shadow_height);
    let shadow_sources = shadow_casters
        .iter()
        .map(|caster| WorldShadowSourceUpload {
            thing_guid: caster.thing_guid,
            thing_index: caster.thing_index,
            runtime: world_shadowblob_runtime_from_caster(*caster),
        })
        .collect();
    let shadow_casters = shadow_caster_bases
        .iter()
        .copied()
        .map(world_shadow_caster_upload)
        .collect();
    let lightmaps = level
        .lightmap_textures
        .iter()
        .map(|lightmap| LightmapUploadDesc {
            lightmap_index: lightmap.lightmap_index,
            width: lightmap.width,
            height: lightmap.height,
            rgba_byte_len: lightmap.rgba_byte_len,
            rgba_pixels: lightmap.rgba_pixels.clone(),
        })
        .collect();
    let lightmap_bindings = level
        .lightmap_bindings
        .iter()
        .map(|binding| WorldUploadLightmapBinding {
            batch_index: binding.batch_index,
            sector_index: binding.sector_index,
            group_index: binding.group_index,
            lightmap_index: binding.lightmap_index,
            value: binding.value,
        })
        .collect();
    let materials = level
        .render_materials
        .iter()
        .map(|material| MaterialUploadDesc {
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
            pass_count: material.pass_sources.len(),
            implied_from_tga: material.implied_from_tga,
            uses_lightmap: material.uses_lightmap,
            uses_lightadd: material.uses_lightadd,
            fully_lit: material.fully_lit,
            add_blend: material.add_blend,
            sub_blend: material.sub_blend,
            alpha_test: material.alpha_test,
            masked: material.masked,
        })
        .collect();

    WorldUploadPlan {
        level_name: level.level_name.clone(),
        vertices,
        indices: level.geometry.indices.clone(),
        batches,
        lightblobs,
        shadowblobs,
        shadow_casters,
        shadow_sources,
        shadow_receivers,
        lightmaps,
        lightmap_bindings,
        materials,
        light_style_vertices,
    }
}

pub(crate) fn world_vertex_normals(geometry: &crate::RenderLevelGeometry) -> Vec<[f32; 3]> {
    let mut normals = vec![glam::Vec3::ZERO; geometry.vertices.len()];
    for triangle in geometry.indices.chunks_exact(3) {
        let [i0, i1, i2] = [
            triangle[0] as usize,
            triangle[1] as usize,
            triangle[2] as usize,
        ];
        let (Some(v0), Some(v1), Some(v2)) = (
            geometry.vertices.get(i0),
            geometry.vertices.get(i1),
            geometry.vertices.get(i2),
        ) else {
            continue;
        };
        let p0 = glam::Vec3::from_array(v0.position);
        let p1 = glam::Vec3::from_array(v1.position);
        let p2 = glam::Vec3::from_array(v2.position);
        let normal = (p1 - p0).cross(p2 - p0);
        if !normal.is_finite() || normal.length_squared() <= 0.000001 {
            continue;
        }
        normals[i0] += normal;
        normals[i1] += normal;
        normals[i2] += normal;
    }
    normals
        .into_iter()
        .map(|normal| normal.try_normalize().unwrap_or(glam::Vec3::Z).to_array())
        .collect()
}
