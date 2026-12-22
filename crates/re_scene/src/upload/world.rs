//! Level geometry, sectors, lightmaps and sky.

use super::*;

/// A group whose polygons are also seen from behind.
const WORLD_GROUP_FLAG_TWO_SIDED: u32 = 0x0800_0000;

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
    /// The plane `normal . p = distance` of the polygon, which is only seen from in front of it;
    /// all zero when it is seen from both sides.
    pub facing_plane: [f32; 4],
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
    pub lightblob_receivers: Arc<[WorldLightblobReceiverUpload]>,
    pub shadowblobs: Vec<WorldShadowblobUpload>,
    pub shadow_casters: Vec<WorldShadowCasterUpload>,
    pub shadow_sources: Vec<WorldShadowSourceUpload>,
    pub shadow_receivers: Vec<WorldShadowReceiverUpload>,
    pub lightmaps: Vec<LightmapUploadDesc>,
    pub lightmap_bindings: Vec<WorldUploadLightmapBinding>,
    pub materials: Vec<MaterialUploadDesc>,
}

impl WorldUploadPlan {
    pub(crate) fn is_of(&self, level: &crate::RenderLevelPlan) -> bool {
        self.level_name == level.level_name
            && self.vertices.len() == level.geometry.vertices.len()
            && self.indices.len() == level.geometry.indices.len()
    }
}

/// What of a level's upload stays the same whatever moves and shines in it.
pub(crate) struct FixedWorldUpload {
    vertices: Vec<WorldUploadVertex>,
    indices: Vec<u32>,
    pub(crate) batches: Vec<WorldUploadBatch>,
    lightblob_receivers: Arc<[WorldLightblobReceiverUpload]>,
    shadow_receivers: Vec<WorldShadowReceiverUpload>,
    lightmaps: Vec<LightmapUploadDesc>,
    lightmap_bindings: Vec<WorldUploadLightmapBinding>,
    materials: Vec<MaterialUploadDesc>,
}

impl From<WorldUploadPlan> for FixedWorldUpload {
    fn from(world: WorldUploadPlan) -> Self {
        Self {
            vertices: world.vertices,
            indices: world.indices,
            batches: world.batches,
            lightblob_receivers: world.lightblob_receivers,
            shadow_receivers: world.shadow_receivers,
            lightmaps: world.lightmaps,
            lightmap_bindings: world.lightmap_bindings,
            materials: world.materials,
        }
    }
}

impl FixedWorldUpload {
    pub(crate) fn new(level: &crate::RenderLevelPlan) -> Self {
        let mut vertices = level
            .geometry
            .vertices
            .iter()
            .map(|vertex| {
                // How solid the surface is there: polished floors let their reflection through.
                let opacity = (vertex.flags >> 24) as f32 / 255.0;
                WorldUploadVertex {
                    position: vertex.position,
                    _pad0: 0.0,
                    base_uv: vertex.base_uv,
                    lightmap_uv: vertex.lightmap_uv,
                    source_vertex_index: u32::from(vertex.source_vertex_index),
                    source_sector_vertex_index: u32::from(vertex.source_sector_vertex_index),
                    field_02: u32::from(vertex.field_02),
                    flags: vertex.flags,
                    facing_plane: [0.0; 4],
                    color_rgba: [1.0, 1.0, 1.0, opacity],
                }
            })
            .collect::<Vec<_>>();
        for batch in &level.geometry.batches {
            if batch.flags & WORLD_GROUP_FLAG_TWO_SIDED != 0 {
                continue;
            }
            let first = batch.first_polygon as usize;
            for polygon in level
                .geometry
                .polygons
                .iter()
                .skip(first)
                .take(batch.polygon_count as usize)
            {
                let first = polygon.first_vertex as usize;
                for vertex in vertices
                    .iter_mut()
                    .skip(first)
                    .take(polygon.vertex_count as usize)
                {
                    vertex.facing_plane = polygon.plane;
                }
            }
        }
        // A surface no lightmap falls on is lit by the light kept in its vertices.
        for batch in &level.geometry.batches {
            if !batch.lightmap_refs.is_empty() {
                continue;
            }
            let first = batch.first_vertex as usize;
            for vertex in vertices
                .iter_mut()
                .skip(first)
                .take(batch.vertex_count as usize)
            {
                let baked = decode_argb_to_rgba(vertex.flags);
                vertex.color_rgba[..3].copy_from_slice(&baked[..3]);
            }
        }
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
        let lightblob_receivers =
            build_world_lightblob_receivers(&level.geometry, &batches, &level.render_materials);
        let shadow_receivers = build_world_shadow_receiver_uploads(&level.geometry, &batches);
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
                one_sided: false,
                see_through: material.see_through,
            })
            .collect();

        Self {
            vertices,
            indices: level.geometry.indices.clone(),
            batches,
            lightblob_receivers: lightblob_receivers.into(),
            shadow_receivers,
            lightmaps,
            lightmap_bindings,
            materials,
        }
    }
}

fn shadow_sources(casters: &[WorldShadowCaster]) -> Vec<WorldShadowSourceUpload> {
    let source = |caster: &WorldShadowCaster| WorldShadowSourceUpload {
        thing_guid: caster.thing_guid,
        thing_index: caster.thing_index,
        runtime: world_shadowblob_runtime_from_caster(*caster),
    };
    casters.iter().map(source).collect()
}

impl WorldUploadPlan {
    /// Gives things that joined the scene or changed the shadows they cast now.
    pub(crate) fn set_shadow_casters(
        &mut self,
        bases: &[WorldShadowCaster],
        casters: &[WorldShadowCaster],
        shadow_height: f32,
    ) {
        for &base in bases {
            let thing = base.thing_index;
            let its = casters.iter().filter(|caster| caster.thing_index == thing);
            let sources = shadow_sources(&its.copied().collect::<Vec<_>>());
            let blobs = world_shadowblobs_for_runtime_sources(
                &sources,
                &self.shadow_receivers,
                &self.vertices,
                shadow_height,
            );
            replace_where(&mut self.shadowblobs, |it| it.thing_index == thing, blobs);
            replace_where(
                &mut self.shadow_sources,
                |it| it.thing_index == thing,
                sources,
            );
            let caster = vec![world_shadow_caster_upload(base)];
            replace_where(
                &mut self.shadow_casters,
                |it| it.thing_index == thing,
                caster,
            );
        }
        self.shadowblobs.truncate(MAX_WORLD_SHADOWBLOB_DRAWS);
    }
}

pub(crate) fn build_world_upload(
    level: &crate::RenderLevelPlan,
    fixed: FixedWorldUpload,
    shadow_caster_bases: &[WorldShadowCaster],
    shadow_casters: &[WorldShadowCaster],
    shadow_height: f32,
) -> WorldUploadPlan {
    let shadow_sources = shadow_sources(shadow_casters);
    let shadowblobs = world_shadowblobs_for_runtime_sources(
        &shadow_sources,
        &fixed.shadow_receivers,
        &fixed.vertices,
        shadow_height,
    );
    let shadow_casters = shadow_caster_bases
        .iter()
        .copied()
        .map(world_shadow_caster_upload)
        .collect();
    WorldUploadPlan {
        level_name: level.level_name.clone(),
        vertices: fixed.vertices,
        indices: fixed.indices,
        batches: fixed.batches,
        lightblob_receivers: fixed.lightblob_receivers,
        shadowblobs,
        shadow_casters,
        shadow_sources,
        shadow_receivers: fixed.shadow_receivers,
        lightmaps: fixed.lightmaps,
        lightmap_bindings: fixed.lightmap_bindings,
        materials: fixed.materials,
    }
}
