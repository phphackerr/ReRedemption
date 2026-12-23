use re_scene::upload::{
    ModelMotionEntryUpload, ModelUploadVertex, RenderSceneUpload, SceneCameraStartUpload,
    SceneVisualUpload, SilhouetteShadowUpload, SkyAnimationUpload, TextureSemantic,
    WorldDynamicLightUpload, WorldLightblobReceiverUpload, WorldShadowCasterUpload,
    WorldShadowReceiverUpload, WorldShadowSourceUpload, WorldShadowblobUpload, WorldUploadBatch,
    WorldUploadVertex,
};
use re_scene::{codex_motion_mode_name, motion_mode_matches};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferResourceKind {
    WorldVertex,
    WorldIndex,
    ModelVertex,
    ModelIndex,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferResourceDesc {
    pub kind: BufferResourceKind,
    pub label: String,
    pub byte_len: u64,
    pub usage: wgpu::BufferUsages,
    pub item_count: usize,
    pub item_stride: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureResourceKind {
    Bitmap,
    Lightmap,
    LightAdd,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureResourceDesc {
    pub kind: TextureResourceKind,
    pub label: String,
    pub name: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub rgba_byte_len: Option<usize>,
    pub format: wgpu::TextureFormat,
    pub usage: wgpu::TextureUsages,
    pub no_mip: bool,
    pub user_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawResourceKind {
    Sky,
    World,
    Model,
}

/// A world surface that reflects the scene: a mirror or a polished floor.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReflectiveSurface {
    pub draw_index: usize,
    pub sector_index: u32,
    /// The side it reflects, and how far along that the surface lies.
    pub normal: [f32; 3],
    pub distance: f32,
    pub triangles: Vec<[[f32; 3]; 3]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawResourceDesc {
    pub kind: DrawResourceKind,
    pub drawable_index: Option<usize>,
    pub batch_index: u32,
    pub first_index: u32,
    pub index_count: u32,
    pub base_vertex: i32,
    pub first_vertex: u32,
    pub vertex_count: u32,
    pub material_index: Option<u32>,
    pub material_bind_index: Option<usize>,
    pub lightmap_texture_indices: Vec<usize>,
    pub lightmap_values: Vec<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawBounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VertexAttributeDesc {
    pub shader_location: u32,
    pub offset: u64,
    pub format: wgpu::VertexFormat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VertexLayoutDesc {
    pub label: &'static str,
    pub array_stride: u64,
    pub step_mode: wgpu::VertexStepMode,
    pub attributes: Vec<VertexAttributeDesc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialBindScope {
    Sky,
    World,
    Model { drawable_index: usize },
    Shell,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialBindContract {
    pub scope: MaterialBindScope,
    pub material_index: u32,
    pub name: String,
    pub texture_indices: Vec<usize>,
    pub passes: Vec<MaterialPassBindContract>,
    pub num_frames: u32,
    pub page_flip_ms: u32,
    pub glow_ramp_style: u32,
    pub flicker_style: u32,
    pub pass_count: usize,
    pub uses_lightmap: bool,
    pub uses_lightadd: bool,
    pub fully_lit: bool,
    pub add_blend: bool,
    pub sub_blend: bool,
    pub alpha_test: bool,
    pub masked: bool,
    /// Whether only the front of a face is seen where no pass says otherwise.
    pub one_sided: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialPassBindContract {
    pub pass_index: u32,
    pub texture_name: String,
    pub texture_semantic: TextureSemantic,
    pub texture_index: Option<usize>,
    pub blend_mode: Option<String>,
    pub no_mip: bool,
    pub slide_uv_bits: [u32; 2],
    pub synthetic_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelMotionSetResourceDesc {
    pub drawable_index: Option<usize>,
    pub thing_guid: u32,
    pub thing_index: usize,
    pub model_name: String,
    pub motion_set_name: String,
    pub motions: Vec<ModelMotionEntryUpload>,
}

impl ModelMotionSetResourceDesc {
    pub fn motion_for_codex_mode(&self, motion_set_mode: i32) -> Option<&ModelMotionEntryUpload> {
        let mode_name = codex_motion_mode_name(motion_set_mode)?;
        self.motion_for_mode_name(mode_name.as_ref())
    }

    pub fn motion_for_mode_name(&self, mode_name: &str) -> Option<&ModelMotionEntryUpload> {
        self.motions
            .iter()
            .find(|motion| motion_mode_matches(&motion.mode, mode_name))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindResourceKind {
    Texture2D,
    Sampler,
    UniformBuffer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindGroupEntryContract {
    pub binding: u32,
    pub name: &'static str,
    pub resource: BindResourceKind,
    pub visibility: wgpu::ShaderStages,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindGroupLayoutContract {
    pub group_index: u32,
    pub label: &'static str,
    pub entries: Vec<BindGroupEntryContract>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SceneResourceBlueprint {
    pub scene_name: String,
    pub sky_animation: Option<SkyAnimationUpload>,
    pub visual: SceneVisualUpload,
    pub debug_camera_start: Option<SceneCameraStartUpload>,
    pub sector_topology: Vec<re_scene::RenderLevelSectorTopologyPlan>,
    /// The lights of things that fall on the world's surfaces.
    pub world_dynamic_lights: Vec<WorldDynamicLightUpload>,
    pub model_lights: Vec<WorldDynamicLightUpload>,
    pub shadow_lights: Vec<WorldDynamicLightUpload>,
    pub shadow_global_light: Option<WorldDynamicLightUpload>,
    pub world_lightblob_receivers: Arc<[WorldLightblobReceiverUpload]>,
    pub world_shadowblobs: Vec<WorldShadowblobUpload>,
    pub full_shadow_casters: BTreeSet<(usize, u32)>,
    pub world_shadow_casters: Vec<WorldShadowCasterUpload>,
    pub world_shadow_sources: Vec<WorldShadowSourceUpload>,
    pub world_shadow_receivers: Vec<WorldShadowReceiverUpload>,
    pub silhouette_shadows: Vec<SilhouetteShadowUpload>,
    pub buffers: Vec<BufferResourceDesc>,
    pub textures: Vec<TextureResourceDesc>,
    pub draws: Vec<DrawResourceDesc>,
    pub draw_bounds: Vec<Option<DrawBounds>>,
    /// The sector of each batch of the world, by the batch's number.
    pub world_batch_sectors: Vec<u32>,
    pub reflective_surfaces: Vec<ReflectiveSurface>,
    /// The world draws that show what is behind them and so wait for it to be drawn.
    pub see_through_draws: BTreeSet<usize>,
    pub model_mesh_names: BTreeMap<(usize, u32), String>,
    pub vertex_layouts: Vec<VertexLayoutDesc>,
    pub bind_group_layouts: Vec<BindGroupLayoutContract>,
    pub material_binds: Vec<MaterialBindContract>,
    pub model_motion_sets: Vec<ModelMotionSetResourceDesc>,
    pub model_motion_set_by_thing_guid: BTreeMap<u32, usize>,
    pub total_buffer_bytes: u64,
}

impl SceneResourceBlueprint {
    pub fn model_motion_set_for_thing_guid(
        &self,
        thing_guid: u32,
    ) -> Option<&ModelMotionSetResourceDesc> {
        self.model_motion_set_by_thing_guid
            .get(&thing_guid)
            .and_then(|index| self.model_motion_sets.get(*index))
    }
}

pub fn world_vertex_layout_desc() -> VertexLayoutDesc {
    VertexLayoutDesc {
        label: "world_vertex",
        array_stride: std::mem::size_of::<WorldUploadVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: vec![
            VertexAttributeDesc {
                shader_location: 0,
                offset: std::mem::offset_of!(WorldUploadVertex, position) as u64,
                format: wgpu::VertexFormat::Float32x3,
            },
            VertexAttributeDesc {
                shader_location: 1,
                offset: std::mem::offset_of!(WorldUploadVertex, base_uv) as u64,
                format: wgpu::VertexFormat::Float32x2,
            },
            VertexAttributeDesc {
                shader_location: 2,
                offset: std::mem::offset_of!(WorldUploadVertex, lightmap_uv) as u64,
                format: wgpu::VertexFormat::Float32x2,
            },
            VertexAttributeDesc {
                shader_location: 3,
                offset: std::mem::offset_of!(WorldUploadVertex, source_vertex_index) as u64,
                format: wgpu::VertexFormat::Uint32x4,
            },
            VertexAttributeDesc {
                shader_location: 4,
                offset: std::mem::offset_of!(WorldUploadVertex, facing_plane) as u64,
                format: wgpu::VertexFormat::Float32x4,
            },
            VertexAttributeDesc {
                shader_location: 5,
                offset: std::mem::offset_of!(WorldUploadVertex, color_rgba) as u64,
                format: wgpu::VertexFormat::Float32x4,
            },
        ],
    }
}

pub fn model_vertex_layout_desc() -> VertexLayoutDesc {
    VertexLayoutDesc {
        label: "model_vertex",
        array_stride: std::mem::size_of::<ModelUploadVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: vec![
            VertexAttributeDesc {
                shader_location: 0,
                offset: std::mem::offset_of!(ModelUploadVertex, position) as u64,
                format: wgpu::VertexFormat::Float32x3,
            },
            VertexAttributeDesc {
                shader_location: 1,
                offset: std::mem::offset_of!(ModelUploadVertex, weight) as u64,
                format: wgpu::VertexFormat::Float32,
            },
            VertexAttributeDesc {
                shader_location: 2,
                offset: std::mem::offset_of!(ModelUploadVertex, normal) as u64,
                format: wgpu::VertexFormat::Float32x3,
            },
            VertexAttributeDesc {
                shader_location: 3,
                offset: std::mem::offset_of!(ModelUploadVertex, bone_index) as u64,
                format: wgpu::VertexFormat::Uint32,
            },
            VertexAttributeDesc {
                shader_location: 4,
                offset: std::mem::offset_of!(ModelUploadVertex, uv) as u64,
                format: wgpu::VertexFormat::Float32x2,
            },
            VertexAttributeDesc {
                shader_location: 5,
                offset: std::mem::offset_of!(ModelUploadVertex, source_vertex_index) as u64,
                format: wgpu::VertexFormat::Uint32x2,
            },
            VertexAttributeDesc {
                shader_location: 6,
                offset: std::mem::offset_of!(ModelUploadVertex, color_rgba) as u64,
                format: wgpu::VertexFormat::Float32x4,
            },
        ],
    }
}

pub fn material_bind_group_layout_contract() -> BindGroupLayoutContract {
    BindGroupLayoutContract {
        group_index: 1,
        label: "material_bind_group",
        entries: vec![
            BindGroupEntryContract {
                binding: 0,
                name: "base_texture",
                resource: BindResourceKind::Texture2D,
                visibility: wgpu::ShaderStages::FRAGMENT,
            },
            BindGroupEntryContract {
                binding: 1,
                name: "lightmap_texture",
                resource: BindResourceKind::Texture2D,
                visibility: wgpu::ShaderStages::FRAGMENT,
            },
            BindGroupEntryContract {
                binding: 3,
                name: "material_params",
                resource: BindResourceKind::UniformBuffer,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            },
        ],
    }
}

pub fn build_scene_resource_blueprint(upload: &RenderSceneUpload) -> SceneResourceBlueprint {
    let mut blueprint = SceneResourceBlueprint {
        scene_name: upload.scene_name.clone(),
        sky_animation: upload.sky_animation.clone(),
        visual: upload.visual,
        debug_camera_start: upload.debug_camera_start,
        sector_topology: upload.sector_topology.clone(),
        model_lights: upload.model_lights.clone(),
        shadow_lights: upload.shadow_lights.clone(),
        shadow_global_light: upload.shadow_global_light,
        world_lightblob_receivers: upload
            .world
            .as_ref()
            .map(|world| world.lightblob_receivers.clone())
            .unwrap_or_default(),
        world_shadowblobs: upload
            .world
            .as_ref()
            .map(|world| world.shadowblobs.clone())
            .unwrap_or_default(),
        full_shadow_casters: upload
            .drawables
            .iter()
            .filter(|d| d.casts_full_shadow)
            .map(|d| (d.thing_index, d.thing_guid))
            .collect(),
        world_shadow_casters: upload
            .world
            .as_ref()
            .map(|world| world.shadow_casters.clone())
            .unwrap_or_default(),
        world_shadow_sources: upload
            .world
            .as_ref()
            .map(|world| world.shadow_sources.clone())
            .unwrap_or_default(),
        world_shadow_receivers: upload
            .world
            .as_ref()
            .map(|world| world.shadow_receivers.clone())
            .unwrap_or_default(),
        silhouette_shadows: upload.silhouette_shadows.clone(),
        vertex_layouts: vec![world_vertex_layout_desc(), model_vertex_layout_desc()],
        bind_group_layouts: vec![material_bind_group_layout_contract()],
        ..SceneResourceBlueprint::default()
    };
    let mut lightmap_texture_indices = BTreeMap::<u32, usize>::new();

    if let Some(world) = &upload.world {
        push_buffer_desc(
            &mut blueprint,
            BufferResourceKind::WorldVertex,
            format!("{} world vertices", upload.scene_name),
            world.vertices.len(),
            std::mem::size_of::<WorldUploadVertex>(),
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        );
        push_buffer_desc(
            &mut blueprint,
            BufferResourceKind::WorldIndex,
            format!("{} world indices", upload.scene_name),
            world.indices.len(),
            std::mem::size_of::<u32>(),
            wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        );

        for lightmap in &world.lightmaps {
            let texture_index = blueprint.textures.len();
            lightmap_texture_indices.insert(lightmap.lightmap_index, texture_index);
            blueprint.textures.push(TextureResourceDesc {
                kind: TextureResourceKind::Lightmap,
                label: format!("{} lightmap {}", world.level_name, lightmap.lightmap_index),
                name: format!("{}:lightmap:{}", world.level_name, lightmap.lightmap_index),
                width: Some(u32::from(lightmap.width)),
                height: Some(u32::from(lightmap.height)),
                rgba_byte_len: Some(lightmap.rgba_pixels.len()),
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                no_mip: true,
                user_count: 1,
            });
        }
    }

    let model_vertex_count = upload.sky.as_ref().map_or(0, |sky| sky.vertices.len())
        + upload
            .drawables
            .iter()
            .map(|drawable| drawable.vertices.len())
            .sum::<usize>();
    let model_index_count = upload.sky.as_ref().map_or(0, |sky| sky.indices.len())
        + upload
            .drawables
            .iter()
            .map(|drawable| drawable.indices.len())
            .sum::<usize>();
    push_buffer_desc(
        &mut blueprint,
        BufferResourceKind::ModelVertex,
        format!("{} model vertices", upload.scene_name),
        model_vertex_count,
        std::mem::size_of::<ModelUploadVertex>(),
        wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
    );
    push_buffer_desc(
        &mut blueprint,
        BufferResourceKind::ModelIndex,
        format!("{} model indices", upload.scene_name),
        model_index_count,
        std::mem::size_of::<u32>(),
        wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
    );
    append_texture_descs(&mut blueprint, &upload.textures);
    let bitmap_texture_indices = bitmap_texture_indices(&blueprint);

    append_material_binds(
        &mut blueprint,
        MaterialBindScope::Shell,
        &upload.shell_materials,
        &bitmap_texture_indices,
    );
    if let Some(sky) = &upload.sky
        && let Some(motion_set) = &sky.motion_set
    {
        blueprint
            .model_motion_sets
            .push(ModelMotionSetResourceDesc {
                drawable_index: None,
                thing_guid: sky.thing_guid,
                thing_index: sky.thing_index,
                model_name: sky.model_name.clone(),
                motion_set_name: motion_set.name.clone(),
                motions: motion_set.motions.clone(),
            });
    }
    for (index, drawable) in upload.drawables.iter().enumerate() {
        append_model_motion_set(&mut blueprint, index, drawable);
    }
    blueprint.model_motion_set_by_thing_guid = motion_sets_by_thing_guid(&blueprint);

    if let Some(world) = &upload.world {
        let world_material_binds = append_material_binds(
            &mut blueprint,
            MaterialBindScope::World,
            &world.materials,
            &bitmap_texture_indices,
        );
        for batch in &world.batches {
            if should_skip_world_batch(batch) {
                continue;
            }
            let material_bind_index = batch
                .material_index
                .and_then(|index| world_material_binds.get(index as usize).copied().flatten());
            let lightmap_bindings = world
                .lightmap_bindings
                .iter()
                .skip(batch.first_lightmap_binding as usize)
                .take(batch.lightmap_binding_count as usize)
                .collect::<Vec<_>>();
            let lightmap_texture_indices = lightmap_bindings
                .iter()
                .filter_map(|binding| {
                    lightmap_texture_indices
                        .get(&binding.lightmap_index)
                        .copied()
                })
                .collect::<Vec<_>>();
            let lightmap_values = lightmap_bindings
                .iter()
                .map(|binding| binding.value)
                .collect::<Vec<_>>();
            let bounds = bounds_from_world_vertices(
                &world.vertices,
                batch.first_vertex,
                batch.vertex_count,
                0.0,
            );
            if batch.flags & WORLD_BATCH_FLAG_REFLECTIVE != 0 {
                let draw_index = blueprint.draws.len();
                let surface = reflective_surface(world, batch, draw_index);
                blueprint.reflective_surfaces.extend(surface);
            }
            let see_through = batch
                .material_index
                .and_then(|index| world.materials.get(index as usize))
                .is_some_and(|material| material.see_through);
            if see_through && batch.flags & WORLD_BATCH_FLAG_DECAL == 0 {
                let draw_index = blueprint.draws.len();
                blueprint.see_through_draws.insert(draw_index);
            }
            let sectors = &mut blueprint.world_batch_sectors;
            let batch_index = batch.batch_index as usize;
            if sectors.len() <= batch_index {
                sectors.resize(batch_index + 1, u32::MAX);
            }
            sectors[batch_index] = batch.sector_index;
            push_draw_desc(
                &mut blueprint,
                DrawResourceDesc {
                    kind: DrawResourceKind::World,
                    drawable_index: None,
                    batch_index: batch.batch_index,
                    first_index: batch.first_index,
                    index_count: batch.index_count,
                    base_vertex: 0,
                    first_vertex: batch.first_vertex,
                    vertex_count: batch.vertex_count,
                    material_index: batch.material_index,
                    material_bind_index,
                    lightmap_texture_indices,
                    lightmap_values,
                },
                bounds,
            );
        }
    }

    let mut vertex_base = 0u32;
    let mut index_base = 0u32;
    if let Some(sky) = &upload.sky {
        let material_binds = append_material_binds(
            &mut blueprint,
            MaterialBindScope::Sky,
            &sky.materials,
            &bitmap_texture_indices,
        );
        for batch in &sky.batches {
            let material_bind_index = batch
                .material_index
                .and_then(|index| material_binds.get(index as usize).copied().flatten());
            push_draw_desc(
                &mut blueprint,
                DrawResourceDesc {
                    kind: DrawResourceKind::Sky,
                    drawable_index: None,
                    batch_index: batch.batch_index,
                    first_index: index_base.saturating_add(batch.first_index),
                    index_count: batch.index_count,
                    base_vertex: vertex_base as i32,
                    first_vertex: batch.first_vertex,
                    vertex_count: batch.vertex_count,
                    material_index: batch.material_index,
                    material_bind_index,
                    lightmap_texture_indices: Vec::new(),
                    lightmap_values: Vec::new(),
                },
                None,
            );
        }
        vertex_base = vertex_base.saturating_add(sky.vertices.len() as u32);
        index_base = index_base.saturating_add(sky.indices.len() as u32);
    }

    for (drawable_index, drawable) in upload.drawables.iter().enumerate() {
        append_model_draws(
            &mut blueprint,
            drawable_index,
            drawable,
            vertex_base,
            index_base,
            &bitmap_texture_indices,
        );
        vertex_base = vertex_base.saturating_add(drawable.vertices.len() as u32);
        index_base = index_base.saturating_add(drawable.indices.len() as u32);
    }

    blueprint
}

/// Where the draws of a scene went as its models changed, and the materials they are drawn with.
/// What has no number any more is gone.
pub(crate) struct DrawNumbers {
    pub(crate) draws: Vec<Option<usize>>,
    pub(crate) material_binds: Vec<Option<usize>>,
}

/// Puts the drawables `remade`, kept at `places`, in place of those drawn under their numbers so
/// far, along with the textures `upload` has on top of those there are. The draws stand in the
/// order of the drawables after it, as if they had been drawn from the beginning.
pub(crate) fn update_models_in_blueprint(
    blueprint: &mut SceneResourceBlueprint,
    upload: &RenderSceneUpload,
    remade: &BTreeSet<usize>,
    places: &[crate::gpu_upload::GpuModelDrawableInfo],
) -> DrawNumbers {
    let lightmaps = upload
        .world
        .as_ref()
        .map_or(0, |world| world.lightmaps.len());
    let shown = blueprint.textures.len() - lightmaps;
    append_texture_descs(blueprint, &upload.textures[shown..]);

    let is_remade = |index: Option<usize>| index.is_some_and(|index| remade.contains(&index));
    blueprint
        .model_motion_sets
        .retain(|motion_set| !is_remade(motion_set.drawable_index));
    for &index in remade {
        append_model_motion_set(blueprint, index, &upload.drawables[index]);
    }
    blueprint
        .model_motion_sets
        .sort_by_key(|motion_set| motion_set.drawable_index);
    blueprint.model_motion_set_by_thing_guid = motion_sets_by_thing_guid(blueprint);
    blueprint
        .model_mesh_names
        .retain(|(index, _), _| !remade.contains(index));

    let mut material_binds = Vec::with_capacity(blueprint.material_binds.len());
    let mut kept = 0;
    blueprint.material_binds.retain(|bind| {
        let stays = !matches!(
            &bind.scope,
            MaterialBindScope::Model { drawable_index } if remade.contains(drawable_index)
        );
        material_binds.push(stays.then_some(kept));
        kept += usize::from(stays);
        stays
    });
    let mut draws = std::mem::take(&mut blueprint.draws)
        .into_iter()
        .zip(std::mem::take(&mut blueprint.draw_bounds))
        .enumerate()
        .map(|(number, draw)| (Some(number), draw))
        .collect::<Vec<_>>();
    let mut numbers = vec![None; draws.len()];
    draws.retain_mut(|(_, (draw, _))| {
        let bind = draw.material_bind_index;
        draw.material_bind_index = bind.and_then(|index| *material_binds.get(index)?);
        !is_remade(draw.drawable_index)
    });

    let bitmap_texture_indices = bitmap_texture_indices(blueprint);
    for place in places {
        append_model_draws(
            blueprint,
            place.drawable_index,
            &upload.drawables[place.drawable_index],
            place.vertex_base,
            place.index_base,
            &bitmap_texture_indices,
        );
    }
    let made = std::mem::take(&mut blueprint.draws)
        .into_iter()
        .zip(std::mem::take(&mut blueprint.draw_bounds));
    draws.extend(made.map(|draw| (None, draw)));
    // The level and the sky have no drawable and stay in front.
    draws.sort_by_key(|(_, (draw, _))| draw.drawable_index);
    for (number, (last, (draw, bounds))) in draws.into_iter().enumerate() {
        if let Some(last) = last {
            numbers[last] = Some(number);
        }
        push_draw_desc(blueprint, draw, bounds);
    }
    DrawNumbers {
        draws: numbers,
        material_binds,
    }
}

fn append_texture_descs(
    blueprint: &mut SceneResourceBlueprint,
    textures: &[re_scene::TextureUploadRequest],
) {
    let scene_name = &blueprint.scene_name;
    let descs = textures.iter().map(|texture| TextureResourceDesc {
        kind: match texture.semantic {
            TextureSemantic::Bitmap => TextureResourceKind::Bitmap,
            TextureSemantic::Lightmap => TextureResourceKind::Lightmap,
            TextureSemantic::LightAdd => TextureResourceKind::LightAdd,
        },
        label: format!("{scene_name} texture {}", texture.name),
        name: texture.name.clone(),
        width: None,
        height: None,
        rgba_byte_len: None,
        format: texture_format_for_request(texture.semantic, &texture.name),
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        no_mip: texture.no_mip,
        user_count: texture.user_count,
    });
    blueprint.textures.extend(descs);
}

fn bitmap_texture_indices(blueprint: &SceneResourceBlueprint) -> BTreeMap<String, usize> {
    blueprint
        .textures
        .iter()
        .enumerate()
        .filter(|(_, texture)| texture.kind == TextureResourceKind::Bitmap)
        .map(|(index, texture)| (texture.name.to_ascii_lowercase(), index))
        .collect()
}

fn append_model_motion_set(
    blueprint: &mut SceneResourceBlueprint,
    drawable_index: usize,
    drawable: &re_scene::ModelUploadDrawable,
) {
    if let Some(motion_set) = &drawable.motion_set {
        blueprint
            .model_motion_sets
            .push(ModelMotionSetResourceDesc {
                drawable_index: Some(drawable_index),
                thing_guid: drawable.thing_guid,
                thing_index: drawable.thing_index,
                model_name: drawable.model_name.clone(),
                motion_set_name: motion_set.name.clone(),
                motions: motion_set.motions.clone(),
            });
    }
}

fn motion_sets_by_thing_guid(blueprint: &SceneResourceBlueprint) -> BTreeMap<u32, usize> {
    blueprint
        .model_motion_sets
        .iter()
        .enumerate()
        .filter(|(_, motion_set)| motion_set.thing_guid != 0)
        .map(|(index, motion_set)| (motion_set.thing_guid, index))
        .collect()
}

fn append_model_draws(
    blueprint: &mut SceneResourceBlueprint,
    drawable_index: usize,
    drawable: &re_scene::ModelUploadDrawable,
    vertex_base: u32,
    index_base: u32,
    bitmap_texture_indices: &BTreeMap<String, usize>,
) {
    let material_binds = append_material_binds(
        blueprint,
        MaterialBindScope::Model { drawable_index },
        &drawable.materials,
        bitmap_texture_indices,
    );
    for batch in &drawable.batches {
        if let Some(mesh_name) = &batch.mesh_name {
            blueprint.model_mesh_names.insert(
                (drawable_index, batch.batch_index),
                mesh_name.to_ascii_lowercase(),
            );
        }
        let material_bind_index = batch
            .material_index
            .and_then(|index| material_binds.get(index as usize).copied().flatten());
        let bounds = bounds_from_model_vertices(
            &drawable.vertices,
            batch.first_vertex,
            batch.vertex_count,
            24.0,
        );
        push_draw_desc(
            blueprint,
            DrawResourceDesc {
                kind: DrawResourceKind::Model,
                drawable_index: Some(drawable_index),
                batch_index: batch.batch_index,
                first_index: index_base.saturating_add(batch.first_index),
                index_count: batch.index_count,
                base_vertex: vertex_base as i32,
                first_vertex: batch.first_vertex,
                vertex_count: batch.vertex_count,
                material_index: batch.material_index,
                material_bind_index,
                lightmap_texture_indices: Vec::new(),
                lightmap_values: Vec::new(),
            },
            bounds,
        );
    }
}

const WORLD_BATCH_FLAG_HIDDEN_DEBUG_ONLY: u32 = 0x8;
const WORLD_BATCH_FLAG_EFFECT_BOUNDS_ONLY: u32 = 0x200;
const WORLD_BATCH_FLAG_REFLECTIVE: u32 = 0x8000;
/// Painted onto the surface right behind it, along with which it is drawn.
const WORLD_BATCH_FLAG_DECAL: u32 = 0x0400_0000;
const WORLD_BATCH_FLAGS_SKIP_NORMAL_RENDER: u32 =
    WORLD_BATCH_FLAG_HIDDEN_DEBUG_ONLY | WORLD_BATCH_FLAG_EFFECT_BOUNDS_ONLY;

fn should_skip_world_batch(batch: &WorldUploadBatch) -> bool {
    // A bare mirror is marked hidden too: it has nothing of its own to show.
    batch.flags & WORLD_BATCH_FLAG_REFLECTIVE == 0
        && batch.flags & WORLD_BATCH_FLAGS_SKIP_NORMAL_RENDER != 0
}

fn reflective_surface(
    world: &re_scene::WorldUploadPlan,
    batch: &WorldUploadBatch,
    draw_index: usize,
) -> Option<ReflectiveSurface> {
    let first = batch.first_index as usize;
    let indices = world
        .indices
        .get(first..first + batch.index_count as usize)?;
    let triangles = indices
        .chunks_exact(3)
        .filter_map(|corners| {
            let at = |corner: u32| Some(world.vertices.get(corner as usize)?.position);
            Some([at(corners[0])?, at(corners[1])?, at(corners[2])?])
        })
        .collect::<Vec<_>>();
    let (normal, distance) = triangles.iter().find_map(|triangle| {
        let [a, b, c] = triangle.map(glam::Vec3::from_array);
        let normal = (b - a).cross(c - a).try_normalize()?;
        Some((normal, normal.dot(a)))
    })?;
    Some(ReflectiveSurface {
        draw_index,
        sector_index: batch.sector_index,
        normal: normal.to_array(),
        distance,
        triangles,
    })
}

fn push_draw_desc(
    blueprint: &mut SceneResourceBlueprint,
    draw: DrawResourceDesc,
    bounds: Option<DrawBounds>,
) {
    blueprint.draws.push(draw);
    blueprint.draw_bounds.push(bounds);
}

fn push_buffer_desc(
    blueprint: &mut SceneResourceBlueprint,
    kind: BufferResourceKind,
    label: String,
    item_count: usize,
    item_stride: usize,
    usage: wgpu::BufferUsages,
) {
    if item_count == 0 {
        return;
    }
    let byte_len = (item_count * item_stride) as u64;
    blueprint.total_buffer_bytes += byte_len;
    blueprint.buffers.push(BufferResourceDesc {
        kind,
        label,
        byte_len,
        usage,
        item_count,
        item_stride: item_stride as u64,
    });
}

fn bounds_from_world_vertices(
    vertices: &[WorldUploadVertex],
    first_vertex: u32,
    vertex_count: u32,
    padding: f32,
) -> Option<DrawBounds> {
    bounds_from_positions(
        vertices
            .get(first_vertex as usize..first_vertex.saturating_add(vertex_count) as usize)?
            .iter()
            .map(|vertex| vertex.position),
        padding,
    )
}

fn bounds_from_model_vertices(
    vertices: &[ModelUploadVertex],
    first_vertex: u32,
    vertex_count: u32,
    padding: f32,
) -> Option<DrawBounds> {
    bounds_from_positions(
        vertices
            .get(first_vertex as usize..first_vertex.saturating_add(vertex_count) as usize)?
            .iter()
            .map(|vertex| vertex.position),
        padding,
    )
}

fn bounds_from_positions(
    positions: impl IntoIterator<Item = [f32; 3]>,
    padding: f32,
) -> Option<DrawBounds> {
    let mut min = glam::Vec3::splat(f32::INFINITY);
    let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
    for position in positions {
        let position = glam::Vec3::from_array(position);
        if !position.is_finite() {
            continue;
        }
        min = min.min(position);
        max = max.max(position);
    }
    if !min.is_finite() || !max.is_finite() || !max.cmpge(min).all() {
        return None;
    }
    let padding = padding.max(0.0);
    Some(DrawBounds {
        min: (min - glam::Vec3::splat(padding)).to_array(),
        max: (max + glam::Vec3::splat(padding)).to_array(),
    })
}

fn append_material_binds(
    blueprint: &mut SceneResourceBlueprint,
    scope: MaterialBindScope,
    materials: &[crate::MaterialUploadDesc],
    bitmap_texture_indices: &BTreeMap<String, usize>,
) -> Vec<Option<usize>> {
    let mut ranges = Vec::with_capacity(materials.len());
    for (material_index, material) in materials.iter().enumerate() {
        let texture_indices = material
            .texture_names
            .iter()
            .filter_map(|texture_name| {
                bitmap_texture_indices
                    .get(&texture_name.to_ascii_lowercase())
                    .copied()
            })
            .collect::<Vec<_>>();
        let bind_index = blueprint.material_binds.len();
        let passes = material
            .passes
            .iter()
            .map(|pass| MaterialPassBindContract {
                pass_index: pass.pass_index,
                texture_name: pass.texture_name.clone(),
                texture_semantic: pass.texture_semantic,
                texture_index: (pass.texture_semantic == TextureSemantic::Bitmap)
                    .then(|| {
                        bitmap_texture_indices
                            .get(&pass.texture_name.to_ascii_lowercase())
                            .copied()
                    })
                    .flatten(),
                blend_mode: pass.blend_mode.clone(),
                no_mip: pass.no_mip,
                slide_uv_bits: pass.slide_uv_bits,
                synthetic_default: pass.synthetic_default,
            })
            .collect::<Vec<_>>();
        blueprint.material_binds.push(MaterialBindContract {
            scope,
            material_index: material_index as u32,
            name: material.name.clone(),
            texture_indices,
            passes,
            num_frames: material.num_frames,
            page_flip_ms: material.page_flip_ms,
            glow_ramp_style: material.glow_ramp_style,
            flicker_style: material.flicker_style,
            pass_count: material.pass_count,
            uses_lightmap: material.uses_lightmap,
            uses_lightadd: material.uses_lightadd,
            fully_lit: material.fully_lit,
            add_blend: material.add_blend,
            sub_blend: material.sub_blend,
            alpha_test: material.alpha_test,
            masked: material.masked,
            one_sided: material.one_sided,
        });
        ranges.push(Some(bind_index));
    }
    ranges
}

pub(crate) fn is_linear_bitmap_name(name: &str) -> bool {
    let file_name = name.rsplit(['\\', '/']).next().unwrap_or(name);
    let stem = file_name
        .rsplit_once('.')
        .filter(|(_, extension)| extension.eq_ignore_ascii_case("tga"))
        .map(|(stem, _)| stem)
        .unwrap_or(file_name);
    matches!(
        stem.to_ascii_lowercase().as_str(),
        "lightblob" | "shadowblob" | "silshadow"
    )
}

pub(crate) fn texture_format_for_request(
    semantic: TextureSemantic,
    name: &str,
) -> wgpu::TextureFormat {
    match semantic {
        TextureSemantic::Bitmap if is_linear_bitmap_name(name) => wgpu::TextureFormat::Rgba8Unorm,
        TextureSemantic::Bitmap => wgpu::TextureFormat::Rgba8UnormSrgb,
        TextureSemantic::Lightmap | TextureSemantic::LightAdd => wgpu::TextureFormat::Rgba8Unorm,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        LightmapUploadDesc, MaterialUploadDesc, ModelMotionEntryUpload, ModelMotionSetUpload,
        ModelUploadBatch, ModelUploadDrawable, TextureUploadRequest, WorldUploadBatch,
        WorldUploadPlan,
    };

    #[test]
    fn vertex_layout_strides_match_upload_vertex_sizes() {
        let world = world_vertex_layout_desc();
        let model = model_vertex_layout_desc();

        assert_eq!(
            world.array_stride,
            std::mem::size_of::<WorldUploadVertex>() as u64
        );
        assert_eq!(
            model.array_stride,
            std::mem::size_of::<ModelUploadVertex>() as u64
        );
        assert_eq!(world.attributes[0].format, wgpu::VertexFormat::Float32x3);
        assert_eq!(world.attributes[1].format, wgpu::VertexFormat::Float32x2);
        assert_eq!(world.attributes[2].format, wgpu::VertexFormat::Float32x2);
        assert_eq!(world.attributes[3].format, wgpu::VertexFormat::Uint32x4);
        assert_eq!(world.attributes[4].format, wgpu::VertexFormat::Float32x4);
        assert_eq!(model.attributes[6].format, wgpu::VertexFormat::Float32x4);
    }

    #[test]
    fn blueprint_packs_model_draws_with_base_vertex() {
        let upload = RenderSceneUpload {
            scene_name: "scene".to_owned(),
            drawables: vec![
                ModelUploadDrawable {
                    thing_guid: 1,
                    thing_index: 0,
                    model_name: "first".to_owned(),
                    vertices: vec![ModelUploadVertex::default(); 2],
                    indices: vec![0, 1, 0],
                    batches: vec![ModelUploadBatch {
                        batch_index: 0,
                        mesh_name: Some("FIST_LShape".to_owned()),
                        first_index: 0,
                        index_count: 3,
                        first_vertex: 0,
                        vertex_count: 2,
                        ..ModelUploadBatch::default()
                    }],
                    ..ModelUploadDrawable::default()
                },
                ModelUploadDrawable {
                    thing_guid: 2,
                    thing_index: 1,
                    model_name: "second".to_owned(),
                    vertices: vec![ModelUploadVertex::default(); 4],
                    indices: vec![0, 1, 2, 1, 2, 3],
                    batches: vec![ModelUploadBatch {
                        batch_index: 0,
                        mesh_name: Some("bodyShape".to_owned()),
                        first_index: 3,
                        index_count: 3,
                        first_vertex: 1,
                        vertex_count: 3,
                        ..ModelUploadBatch::default()
                    }],
                    ..ModelUploadDrawable::default()
                },
            ],
            ..RenderSceneUpload::default()
        };

        let blueprint = build_scene_resource_blueprint(&upload);

        assert_eq!(blueprint.buffers.len(), 2);
        assert_eq!(blueprint.draws.len(), 2);
        assert_eq!(blueprint.draws[0].first_index, 0);
        assert_eq!(blueprint.draws[0].base_vertex, 0);
        assert_eq!(blueprint.draws[1].first_index, 6);
        assert_eq!(blueprint.draws[1].base_vertex, 2);
        assert_eq!(
            blueprint.model_mesh_names.get(&(0, 0)).map(String::as_str),
            Some("fist_lshape")
        );
        assert_eq!(
            blueprint.model_mesh_names.get(&(1, 0)).map(String::as_str),
            Some("bodyshape")
        );
        assert_eq!(
            blueprint.total_buffer_bytes,
            (6 * std::mem::size_of::<ModelUploadVertex>() + 9 * std::mem::size_of::<u32>()) as u64
        );
    }

    #[test]
    fn blueprint_keeps_model_motion_set_descriptors() {
        let upload = RenderSceneUpload {
            scene_name: "scene".to_owned(),
            drawables: vec![ModelUploadDrawable {
                thing_guid: 77,
                thing_index: 3,
                model_name: "actor".to_owned(),
                motion_set: Some(ModelMotionSetUpload {
                    name: "actor.nms".to_owned(),
                    motions: vec![ModelMotionEntryUpload {
                        index: 4,
                        mode: "attack".to_owned(),
                        animation_name: "slash".to_owned(),
                        flags: 0x44,
                    }],
                }),
                ..ModelUploadDrawable::default()
            }],
            ..RenderSceneUpload::default()
        };

        let blueprint = build_scene_resource_blueprint(&upload);

        assert_eq!(blueprint.model_motion_sets.len(), 1);
        let motion_set = &blueprint.model_motion_sets[0];
        assert_eq!(motion_set.drawable_index, Some(0));
        assert_eq!(motion_set.thing_guid, 77);
        assert_eq!(motion_set.thing_index, 3);
        assert_eq!(motion_set.model_name, "actor");
        assert_eq!(motion_set.motion_set_name, "actor.nms");
        assert_eq!(motion_set.motions.len(), 1);
        assert_eq!(motion_set.motions[0].mode, "attack");
        assert_eq!(motion_set.motions[0].animation_name, "slash");
        assert_eq!(motion_set.motions[0].flags, 0x44);
        assert_eq!(
            blueprint
                .model_motion_set_for_thing_guid(77)
                .map(|motion_set| motion_set.motion_set_name.as_str()),
            Some("actor.nms")
        );
        assert!(blueprint.model_motion_set_for_thing_guid(999).is_none());
    }

    #[test]
    fn motion_set_resolves_codex_modes_by_normalized_name() {
        let motion_set = ModelMotionSetResourceDesc {
            drawable_index: Some(0),
            thing_guid: 7,
            thing_index: 1,
            model_name: "actor".to_owned(),
            motion_set_name: "actor.nms".to_owned(),
            motions: vec![
                ModelMotionEntryUpload {
                    index: 2,
                    mode: "sword_slash".to_owned(),
                    animation_name: "slash.nad".to_owned(),
                    flags: 0,
                },
                ModelMotionEntryUpload {
                    index: 3,
                    mode: "DEATH-QUICK".to_owned(),
                    animation_name: "death.nad".to_owned(),
                    flags: 1,
                },
            ],
        };

        assert_eq!(
            motion_set
                .motion_for_codex_mode(66)
                .map(|motion| motion.animation_name.as_str()),
            Some("slash.nad")
        );
        assert_eq!(
            motion_set
                .motion_for_codex_mode(121)
                .map(|motion| motion.animation_name.as_str()),
            Some("death.nad")
        );
        assert_eq!(
            motion_set
                .motion_for_mode_name("deathquick")
                .map(|motion| motion.index),
            Some(3)
        );
        assert!(motion_set.motion_for_codex_mode(72).is_none());
    }

    #[test]
    fn blueprint_emits_lightmap_texture_desc() {
        let upload = RenderSceneUpload {
            scene_name: "scene".to_owned(),
            world: Some(WorldUploadPlan {
                level_name: "level".to_owned(),
                vertices: vec![WorldUploadVertex::default(); 3],
                indices: vec![0, 1, 2],
                batches: vec![WorldUploadBatch {
                    batch_index: 0,
                    material_index: Some(0),
                    first_index: 0,
                    index_count: 3,
                    first_vertex: 0,
                    vertex_count: 3,
                    first_lightmap_binding: 0,
                    lightmap_binding_count: 1,
                    ..WorldUploadBatch::default()
                }],
                lightblob_receivers: Default::default(),
                shadowblobs: Vec::new(),
                shadow_casters: Vec::new(),
                shadow_sources: Vec::new(),
                shadow_receivers: Vec::new(),
                lightmaps: vec![LightmapUploadDesc {
                    lightmap_index: 7,
                    width: 128,
                    height: 64,
                    rgba_byte_len: 32768,
                    rgba_pixels: vec![0x80; 32768].into(),
                }],
                lightmap_bindings: vec![crate::WorldUploadLightmapBinding {
                    batch_index: 0,
                    sector_index: 0,
                    group_index: 0,
                    lightmap_index: 7,
                    value: 42,
                }],
                materials: vec![MaterialUploadDesc {
                    name: "mat".to_owned(),
                    texture_names: vec!["brick".to_owned()],
                    passes: Vec::new(),
                    num_frames: 0,
                    page_flip_ms: 0,
                    glow_ramp_style: 0,
                    flicker_style: 0,
                    pass_count: 1,
                    implied_from_tga: false,
                    uses_lightmap: true,
                    uses_lightadd: false,
                    fully_lit: true,
                    add_blend: true,
                    sub_blend: false,
                    alpha_test: true,
                    masked: true,
                    one_sided: false,
                    see_through: false,
                }],
            }),
            textures: vec![TextureUploadRequest {
                name: "brick".to_owned(),
                semantic: TextureSemantic::Bitmap,
                no_mip: false,
                user_count: 2,
            }],
            ..RenderSceneUpload::default()
        };

        let blueprint = build_scene_resource_blueprint(&upload);
        let lightmap = blueprint
            .textures
            .iter()
            .find(|texture| texture.kind == TextureResourceKind::Lightmap)
            .expect("lightmap desc");

        assert_eq!(lightmap.name, "level:lightmap:7");
        assert_eq!(lightmap.width, Some(128));
        assert_eq!(lightmap.height, Some(64));
        assert_eq!(lightmap.rgba_byte_len, Some(32768));
        assert_eq!(lightmap.format, wgpu::TextureFormat::Rgba8Unorm);
        assert_eq!(blueprint.textures.len(), 2);
        assert_eq!(blueprint.draws[0].material_bind_index, Some(0));
        assert_eq!(blueprint.draws[0].lightmap_texture_indices, [0]);
        assert_eq!(blueprint.draws[0].lightmap_values, [42]);
        assert_eq!(blueprint.material_binds[0].texture_indices.len(), 1);
        assert_eq!(blueprint.material_binds[0].uses_lightmap, true);
        assert!(blueprint.material_binds[0].fully_lit);
        assert!(blueprint.material_binds[0].add_blend);
        assert!(blueprint.material_binds[0].alpha_test);
        assert!(blueprint.material_binds[0].masked);
    }

    #[test]
    fn blueprint_skips_nonrendered_world_batches() {
        let mut vertices = vec![WorldUploadVertex::default(); 12];
        for (vertex, (x, y)) in vertices[6..9]
            .iter_mut()
            .zip([(0., 0.), (9., 0.), (0., 9.)])
        {
            vertex.position = [x, y, 4.0];
        }
        let upload = RenderSceneUpload {
            scene_name: "scene".to_owned(),
            sky: Some(ModelUploadDrawable::default()),
            world: Some(WorldUploadPlan {
                level_name: "level".to_owned(),
                vertices,
                indices: vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
                batches: vec![
                    WorldUploadBatch {
                        batch_index: 0,
                        flags: 0x8,
                        material_name: Some(r"Prague\grey_mask".to_owned()),
                        first_index: 0,
                        index_count: 3,
                        first_vertex: 0,
                        vertex_count: 3,
                        ..WorldUploadBatch::default()
                    },
                    WorldUploadBatch {
                        batch_index: 1,
                        flags: 0x200,
                        material_name: Some("effect_bounds".to_owned()),
                        first_index: 3,
                        index_count: 3,
                        first_vertex: 3,
                        vertex_count: 3,
                        ..WorldUploadBatch::default()
                    },
                    WorldUploadBatch {
                        batch_index: 2,
                        flags: 0x8000,
                        material_name: Some("polished".to_owned()),
                        first_index: 6,
                        index_count: 3,
                        first_vertex: 6,
                        vertex_count: 3,
                        ..WorldUploadBatch::default()
                    },
                    WorldUploadBatch {
                        batch_index: 3,
                        material_name: Some("stone".to_owned()),
                        first_index: 9,
                        index_count: 3,
                        first_vertex: 9,
                        vertex_count: 3,
                        ..WorldUploadBatch::default()
                    },
                ],
                ..WorldUploadPlan::default()
            }),
            ..RenderSceneUpload::default()
        };

        let blueprint = build_scene_resource_blueprint(&upload);

        let drawn = |draw: &DrawResourceDesc| draw.batch_index;
        assert_eq!(
            blueprint.draws.iter().map(drawn).collect::<Vec<_>>(),
            [2, 3]
        );
        // The polished floor reflects what is on the side it faces.
        let [floor] = blueprint.reflective_surfaces.as_slice() else {
            panic!("one polished floor");
        };
        assert_eq!(floor.draw_index, 0);
        assert_eq!((floor.normal, floor.distance), ([0.0, 0.0, 1.0], 4.0));
        // It is drawn before everything else, or like any floor when reflections are off.
        let first = |blueprint: &SceneResourceBlueprint| {
            let item = &crate::build_scene_draw_pass_plan(blueprint).items[0];
            (item.draw_index, item.pipeline.is_reflective())
        };
        assert_eq!(first(&blueprint), (0, true));
        let mut plain = blueprint;
        plain.visual.reflections = false;
        plain.draws[0].material_bind_index = Some(0);
        assert_eq!(first(&plain).1, false);
    }

    #[test]
    fn projected_blob_bitmaps_use_linear_texture_format() {
        let upload = RenderSceneUpload {
            scene_name: "scene".to_owned(),
            textures: vec![
                TextureUploadRequest {
                    name: "brick".to_owned(),
                    semantic: TextureSemantic::Bitmap,
                    no_mip: false,
                    user_count: 1,
                },
                TextureUploadRequest {
                    name: r"materials\General\lightblob.tga".to_owned(),
                    semantic: TextureSemantic::Bitmap,
                    no_mip: false,
                    user_count: 1,
                },
                TextureUploadRequest {
                    name: r"materials\General\shadowblob.tga".to_owned(),
                    semantic: TextureSemantic::Bitmap,
                    no_mip: false,
                    user_count: 1,
                },
                TextureUploadRequest {
                    name: r"materials\General\silShadow.tga".to_owned(),
                    semantic: TextureSemantic::Bitmap,
                    no_mip: false,
                    user_count: 1,
                },
            ],
            ..RenderSceneUpload::default()
        };

        let blueprint = build_scene_resource_blueprint(&upload);
        let brick = blueprint
            .textures
            .iter()
            .find(|texture| texture.name == "brick")
            .expect("brick texture desc");
        let lightblob = blueprint
            .textures
            .iter()
            .find(|texture| texture.name.ends_with("lightblob.tga"))
            .expect("lightblob texture desc");
        let shadowblob = blueprint
            .textures
            .iter()
            .find(|texture| texture.name.ends_with("shadowblob.tga"))
            .expect("shadowblob texture desc");
        let silshadow = blueprint
            .textures
            .iter()
            .find(|texture| texture.name.ends_with("silShadow.tga"))
            .expect("silShadow texture desc");

        assert_eq!(brick.format, wgpu::TextureFormat::Rgba8UnormSrgb);
        assert_eq!(lightblob.format, wgpu::TextureFormat::Rgba8Unorm);
        assert_eq!(shadowblob.format, wgpu::TextureFormat::Rgba8Unorm);
        assert_eq!(silshadow.format, wgpu::TextureFormat::Rgba8Unorm);
    }
}
