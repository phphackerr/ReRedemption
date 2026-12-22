//! Level (NIL) geometry, sectors, lightmaps, collision and regions.

use super::*;

pub(crate) const MOD_THING_WORLD_EFFECT: u32 = 0xF4;

#[derive(Debug, Clone, PartialEq)]
pub struct RenderSceneSectorSoundPlan {
    pub sound_name: String,
    pub volume_scalar: f32,
    pub pitch_scalar: f32,
    pub field_28: u32,
    pub sector_links: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderSceneInterestPointPlan {
    pub sector_index: u32,
    pub position: [f32; 3],
    pub interest_num: i32,
    pub field_04: u32,
    pub field_3c: u32,
    pub field_40: u32,
    pub field_44: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderLevelPlan {
    pub level_name: String,
    pub ambient_color: [f32; 3],
    pub global_light: RenderGlobalLightPlan,
    pub sector_ambient_colors: Vec<[f32; 3]>,
    pub local_lights: Vec<RenderLocalLightPlan>,
    pub material_names: Vec<String>,
    pub sector_count: usize,
    pub sector_topology: Vec<RenderLevelSectorTopologyPlan>,
    /// The floors of the path graph and the ways between them. Floor polygons name theirs by
    /// index.
    pub path_nodes: Vec<re_formats::NilPathNode>,
    pub lightmap_count: usize,
    pub lightmap_rgba_bytes: u64,
    pub lightmap_textures: Vec<RenderLevelLightmapTexture>,
    pub geometry: RenderLevelGeometry,
    pub render_materials: Vec<RenderLevelMaterialPlan>,
    pub batch_plans: Vec<RenderLevelBatchPlan>,
    pub pass_plans: Vec<RenderLevelPassPlan>,
    pub lightmap_bindings: Vec<RenderLevelLightmapBinding>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderLevelSectorTopologyPlan {
    pub flags: u32,
    pub containment_planes: Vec<RenderLevelPlanePlan>,
    pub portals: Vec<RenderLevelPortalPlan>,
}

/// Sector flag: things inside are also lit by the level-wide light.
pub const SECTOR_FLAG_GLOBAL_LIGHT: u32 = 0x0001_0000;

impl RenderLevelSectorTopologyPlan {
    /// Whether `point` is on the inner side of every containment plane.
    pub fn contains(&self, point: [f32; 3]) -> bool {
        self.containment_planes.iter().all(|plane| {
            plane.normal[0] * point[0] + plane.normal[1] * point[1] + plane.normal[2] * point[2]
                - plane.distance
                >= 0.0
        })
    }
}

/// Index of the sector containing `point`. `hint` is tested first and returned unchanged when
/// no sector contains the point, so a thing keeps its last known sector at a seam.
pub fn containing_sector_index(
    topology: &[RenderLevelSectorTopologyPlan],
    point: [f32; 3],
    hint: Option<u32>,
) -> Option<u32> {
    if let Some(index) = hint
        && topology
            .get(index as usize)
            .is_some_and(|sector| sector.contains(point))
    {
        return Some(index);
    }
    topology
        .iter()
        .position(|sector| sector.contains(point))
        .map(|index| index as u32)
        .or(hint)
}

/// The sector a thing stands in: its first sector link, or else the sector holding a point just
/// above its position. Scene files rarely link actors to a sector, and the game places those by
/// position when it inserts them into the world.
pub fn thing_sector_index(
    topology: &[RenderLevelSectorTopologyPlan],
    sector_links: &[u32],
    position: Option<[f32; 3]>,
) -> Option<u32> {
    sector_links.first().copied().or_else(|| {
        let [x, y, z] = position?;
        containing_sector_index(topology, [x, y, z + 4.0], None)
    })
}

/// Whether a thing in `sector_index` receives the level-wide light.
pub fn sector_uses_global_light(
    topology: &[RenderLevelSectorTopologyPlan],
    sector_index: Option<u32>,
) -> bool {
    sector_index
        .and_then(|index| topology.get(index as usize))
        .is_some_and(|sector| sector.flags & SECTOR_FLAG_GLOBAL_LIGHT != 0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderLevelPlanePlan {
    pub normal: [f32; 3],
    pub distance: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderLevelPortalPlan {
    pub linked_sector_index: Option<u32>,
    pub vertices: [[f32; 3]; 4],
    pub plane_point: [f32; 3],
    pub plane_normal: [f32; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderLevelLightmapTexture {
    pub lightmap_index: u32,
    pub width: u16,
    pub height: u16,
    pub rgba_byte_len: usize,
    pub rgba_pixels: Arc<[u8]>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderLevelGeometry {
    pub batches: Vec<RenderLevelBatch>,
    pub polygons: Vec<RenderLevelPolygon>,
    pub vertices: Vec<RenderLevelVertex>,
    pub indices: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderLevelVertex {
    pub position: [f32; 3],
    pub base_uv: [f32; 2],
    pub lightmap_uv: [f32; 2],
    pub source_vertex_index: u16,
    pub source_sector_vertex_index: u16,
    pub field_02: u16,
    pub flags: u32,
    pub payload_words: [u32; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderLevelPolygon {
    pub sector_index: u32,
    pub surface_index: u32,
    pub plane_index: u16,
    /// The surface's plane `[nx, ny, nz, d]`: in front where `n . p - d > 0`.
    pub plane: [f32; 4],
    pub path_node_index_raw: u32,
    pub first_vertex: u32,
    pub vertex_count: u32,
    pub first_index: u32,
    pub index_count: u32,
}

/// Marks a level batch whose surfaces (water, curtains, trim) a view passes through.
pub const LEVEL_BATCH_SEEN_PAST: u32 = 4;
/// Marks a level batch whose surfaces can be walked on.
pub const LEVEL_BATCH_WALKED_ON: u32 = 0x1000;
/// Marks a level batch of polished surfaces. They stop a view, but nobody hides behind them.
pub const LEVEL_BATCH_POLISHED: u32 = 0x6000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderLevelBatch {
    pub sector_index: u32,
    pub group_index: u32,
    pub material_index_raw: u32,
    pub material_name: Option<String>,
    pub flags: u32,
    pub first_polygon: u32,
    pub polygon_count: u32,
    pub first_vertex: u32,
    pub vertex_count: u32,
    pub first_index: u32,
    pub index_count: u32,
    pub lightmap_refs: Vec<RenderLevelLightmapRef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderLevelLightmapRef {
    pub lightmap_index: u32,
    pub value: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderLevelBatchPlan {
    pub batch_index: u32,
    pub material_index: Option<u32>,
    pub first_pass: u32,
    pub pass_count: u32,
    pub first_lightmap_binding: u32,
    pub lightmap_binding_count: u32,
    pub uses_lightmap: bool,
    pub uses_lightadd: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderLevelLightmapBinding {
    pub batch_index: u32,
    pub sector_index: u32,
    pub group_index: u32,
    pub lightmap_index: u32,
    pub value: u16,
}

pub fn build_render_level_plan(
    provider: &AssetProvider,
    level_path: &str,
) -> Result<RenderScenePlan, DataError> {
    let mut cache = RenderSceneBuildCache::new();
    build_render_level_plan_with_cache(provider, level_path, &mut cache)
}

pub fn build_render_level_plan_with_cache(
    provider: &AssetProvider,
    level_path: &str,
    cache: &mut RenderSceneBuildCache,
) -> Result<RenderScenePlan, DataError> {
    let Some(level) = load_level_plan(provider, level_path, cache)? else {
        return Err(DataError::RenderScene(format!(
            "level not found: {level_path}"
        )));
    };
    let scene_name = level.level_name.clone();
    Ok(RenderScenePlan {
        scene_path: re_core::path::with_extension(level_path, ".nil"),
        scene_name,
        primary_level_name: level.level_name.clone(),
        lighting_level_name: level.level_name.clone(),
        level: Some(level),
        appended_thing_collisions: BTreeMap::new(),
        visual: build_render_level_visual_plan(provider),
        ..RenderScenePlan::default()
    })
}

pub(crate) fn build_render_level_visual_plan(provider: &AssetProvider) -> RenderSceneVisualPlan {
    let settings = re_config::Settings::load_game(provider);
    let model_lod_index = settings
        .u32(re_config::RENDER, "modelLODIndex")
        .filter(|index| *index <= 9)
        .unwrap_or(9);
    let model_lod =
        model_lod_preset(model_lod_index).expect("default model LOD index must have a preset");
    let shadow_detail_index = settings
        .u32(re_config::RENDER, "shadowDetailIndex")
        .filter(|index| *index <= 9)
        .unwrap_or(DEFAULT_SHADOW_DETAIL_INDEX);
    let preset = shadow_detail_preset(shadow_detail_index)
        .expect("default shadow detail index must have a preset");
    RenderSceneVisualPlan {
        reflections: reflections_enabled(&settings),
        gamma: render_gamma(&settings).unwrap_or(DEFAULT_RENDER_GAMMA),
        trilinear_filtering: settings
            .u32(re_config::RENDER, "detailFlags")
            .map_or(DEFAULT_TRILINEAR_FILTERING, |flags| {
                flags & RENDER_DETAIL_TRILINEAR_FLAG != 0
            }),
        model_lod_index,
        model_lod_scale: render_nonnegative_float(&settings, "modelLODScale")
            .unwrap_or(model_lod.scale),
        model_lod_min_distance: render_nonnegative_float(&settings, "modelLODMinDist")
            .unwrap_or(model_lod.min_distance),
        model_lod_min: render_nonnegative_float(&settings, "modelLODMin").unwrap_or(model_lod.min),
        model_lod_max: render_nonnegative_float(&settings, "modelLODMax").unwrap_or(model_lod.max),
        shadow_detail_index,
        shadow_mode: settings
            .u32(re_config::RENDER, "shadowMode")
            .unwrap_or(preset.mode),
        max_thing_shadows: settings
            .u32(re_config::RENDER, "maxThingShadows")
            .map(clamp_max_thing_shadows)
            .unwrap_or(DEFAULT_MAX_THING_SHADOWS),
        max_thing_lights: settings
            .u32(re_config::RENDER, "maxThingLights")
            .map(clamp_max_thing_lights)
            .unwrap_or(DEFAULT_MAX_THING_LIGHTS),
        shadow_detail: render_nonnegative_float(&settings, "shadowDetail").unwrap_or(preset.detail),
        shadow_height: render_nonnegative_float(&settings, "shadowHeight").unwrap_or(preset.height),
        shadow_max_distance: render_nonnegative_float(&settings, "shadowMaxDist")
            .unwrap_or(preset.max_distance),
        shadow_full_distance: render_nonnegative_float(&settings, "shadowFullDist")
            .unwrap_or(preset.full_distance),
        fog: RenderSceneFogPlan::default(),
    }
}

pub(crate) fn camera_starts_from_world_starts(
    starts: &[re_formats::NsdWorldStart],
) -> Vec<RenderSceneCameraStartPlan> {
    starts
        .iter()
        .enumerate()
        .filter_map(|(index, start)| camera_start_from_world_start(index as u32, start))
        .collect()
}

pub(crate) fn camera_start_from_world_start(
    start_index: u32,
    start: &re_formats::NsdWorldStart,
) -> Option<RenderSceneCameraStartPlan> {
    let position = [
        start.transform.values[9],
        start.transform.values[10],
        start.transform.values[11],
    ];
    let forward = normalize_vec3_or(
        [
            start.transform.values[3],
            start.transform.values[4],
            start.transform.values[5],
        ],
        [0.0, 1.0, 0.0],
    );
    position
        .iter()
        .all(|value| value.is_finite())
        .then_some(RenderSceneCameraStartPlan {
            position,
            forward,
            sector_index: start.sector_index,
            start_index,
            entrance_num: start.field_34,
            order: start.field_38,
        })
}

pub(crate) fn load_level_plan_for_scene(
    provider: &AssetProvider,
    scene_name: &str,
    dependencies: &[String],
    primary_level_name: &str,
    lighting_level_name: &str,
    cache: &mut RenderSceneBuildCache,
) -> Result<Option<RenderLevelPlan>, DataError> {
    let scene_level_name = scene_level_name_candidate(scene_name);
    for candidate in dependencies
        .iter()
        .map(String::as_str)
        .chain([primary_level_name, lighting_level_name])
        .chain(scene_level_name.as_deref())
    {
        if let Some(level) = load_level_plan(provider, candidate, cache)? {
            return Ok(Some(level));
        }
    }
    for candidate in inferred_level_candidates(
        provider,
        scene_name,
        primary_level_name,
        lighting_level_name,
        cache,
    ) {
        if let Some(level) = load_level_plan(provider, &candidate, cache)? {
            return Ok(Some(level));
        }
    }
    Ok(None)
}

pub(crate) fn load_level_plan(
    provider: &AssetProvider,
    level_name: &str,
    cache: &mut RenderSceneBuildCache,
) -> Result<Option<RenderLevelPlan>, DataError> {
    if level_name.is_empty() {
        return Ok(None);
    }
    let key = re_core::path::with_extension(level_name, ".nil").to_ascii_lowercase();
    if let Some(level) = cache.level_plans.get(&key) {
        return Ok(level.clone());
    }

    let blob = match provider.open(
        re_core::path::with_extension(level_name, ".nil"),
        AssetClass::Level,
    ) {
        Ok(blob) => blob,
        Err(re_assets::AssetError::NotFound { .. }) => {
            cache.level_plans.insert(key, None);
            return Ok(None);
        }
        Err(error) => return Err(error.into()),
    };
    let world = parse_nil(&blob.resolved_path, &blob.bytes)?;
    let lightmap_images = re_formats::build_nil_lightmap_images(&world)?;
    let lightmap_rgba_bytes = lightmap_images
        .iter()
        .map(|lightmap| lightmap.rgba_pixels.len() as u64)
        .sum();
    let ambient_color = vec3_to_array(world.ambient_color);
    let global_light = decode_global_light_plan(&world.global_light_raw);
    let sector_ambient_colors = world
        .sectors
        .iter()
        .map(|sector| vec3_to_array(sector.ambient_color))
        .collect::<Vec<_>>();
    let local_lights = decode_level_local_lights(&world);
    let sector_count = world.sectors.len();
    let sector_topology = build_level_sector_topology(&world);
    let lightmap_count = world.lightmaps.len();
    let lightmap_textures = lightmap_images
        .iter()
        .enumerate()
        .map(|(index, lightmap)| {
            Ok(RenderLevelLightmapTexture {
                lightmap_index: checked_u32(index, "lightmap index")?,
                width: lightmap.width,
                height: lightmap.height,
                rgba_byte_len: lightmap.rgba_pixels.len(),
                rgba_pixels: Arc::<[u8]>::from(lightmap.rgba_pixels.clone()),
            })
        })
        .collect::<Result<Vec<_>, DataError>>()?;
    let geometry = build_level_geometry(&world)?;
    let level_render_plan = build_level_render_plan(provider, &world, &geometry, cache)?;
    let level = RenderLevelPlan {
        level_name: world.name,
        ambient_color,
        global_light,
        sector_ambient_colors,
        local_lights,
        material_names: world.materials,
        sector_count,
        sector_topology,
        path_nodes: world.path_graph.nodes,
        lightmap_count,
        lightmap_rgba_bytes,
        lightmap_textures,
        geometry,
        render_materials: level_render_plan.materials,
        batch_plans: level_render_plan.batches,
        pass_plans: level_render_plan.passes,
        lightmap_bindings: level_render_plan.lightmap_bindings,
    };
    cache.level_plans.insert(key, Some(level.clone()));
    Ok(Some(level))
}

pub(crate) fn build_level_sector_topology(world: &NilWorld) -> Vec<RenderLevelSectorTopologyPlan> {
    world
        .sectors
        .iter()
        .map(|sector| RenderLevelSectorTopologyPlan {
            flags: sector.flags,
            containment_planes: sector
                .sector_planes
                .iter()
                .map(|plane| RenderLevelPlanePlan {
                    normal: vec3_to_array(plane.normal),
                    distance: plane.distance,
                })
                .collect(),
            portals: sector
                .portals
                .iter()
                .map(|portal| RenderLevelPortalPlan {
                    linked_sector_index: (portal.linked_sector_index_raw >= 0)
                        .then_some(portal.linked_sector_index_raw as u32)
                        .filter(|index| (*index as usize) < world.sectors.len()),
                    vertices: portal.vertices.map(vec3_to_array),
                    plane_point: vec3_to_array(portal.plane_point),
                    plane_normal: vec3_to_array(portal.plane_normal),
                })
                .collect(),
        })
        .collect()
}

pub(crate) fn inferred_level_candidates(
    provider: &AssetProvider,
    scene_name: &str,
    primary_level_name: &str,
    lighting_level_name: &str,
    cache: &mut RenderSceneBuildCache,
) -> Vec<String> {
    let entries = cache.level_entries(provider);
    inferred_level_candidates_from_entries(
        &entries,
        scene_name,
        primary_level_name,
        lighting_level_name,
    )
}

pub(crate) fn collect_level_entries(provider: &AssetProvider) -> Vec<String> {
    provider
        .enumerate("Levels")
        .into_iter()
        .filter(|entry| {
            !entry.directory && entry.relative_path.to_ascii_lowercase().ends_with(".nil")
        })
        .map(|entry| entry.relative_path)
        .collect()
}

pub(crate) fn inferred_level_candidates_from_entries(
    entries: &[String],
    scene_name: &str,
    primary_level_name: &str,
    lighting_level_name: &str,
) -> Vec<String> {
    let mut tokens = Vec::new();
    append_level_tokens(&mut tokens, scene_name);
    if let Some(stem) = scene_level_name_candidate(scene_name) {
        append_level_tokens(&mut tokens, &stem);
    }
    append_level_tokens(&mut tokens, primary_level_name);
    append_level_tokens(&mut tokens, lighting_level_name);
    let mut candidates = Vec::new();
    for entry in entries {
        let stem =
            re_core::path::without_extension(entry.rsplit(['\\', '/']).next().unwrap_or(entry))
                .to_ascii_lowercase();
        if tokens
            .iter()
            .any(|token| stem == *token || stem.ends_with(&format!("_{token}")))
        {
            candidates.push(entry.clone());
        }
    }
    candidates
}

pub(crate) fn append_level_tokens(tokens: &mut Vec<String>, name: &str) {
    for token in name.split(|ch: char| !ch.is_ascii_alphanumeric()) {
        let token = token.trim_end_matches(['S', 'L', 's', 'l']);
        if token.len() < 4 || !token.bytes().any(|byte| byte.is_ascii_alphabetic()) {
            continue;
        }
        let token = token.to_ascii_lowercase();
        if !tokens.iter().any(|existing| existing == &token) {
            tokens.push(token);
        }
    }
}

pub(crate) fn build_embedded_static_geometry(
    model_name: &str,
    model: &NsdStaticModel,
    runtime: Option<&RenderModelInstanceRuntime>,
) -> Result<RenderModelGeometry, DataError> {
    if let Some(runtime) = runtime {
        if runtime.surfaces.len() != model.groups.len() {
            return Err(DataError::RenderScene(format!(
                "embedded static {model_name} runtime surface count mismatch"
            )));
        }
    }

    let mut geometry = RenderModelGeometry {
        model_name: model_name.to_owned(),
        batches: Vec::with_capacity(model.groups.len()),
        vertices: Vec::with_capacity(model.vertices.len()),
        indices: Vec::with_capacity(model.faces.len().saturating_mul(3)),
    };

    for (group_index, group) in model.groups.iter().enumerate() {
        validate_static_group_ranges(model, group)?;
        let surface = runtime.and_then(|runtime| runtime.surfaces.get(group_index));
        let has_surface_colors = runtime.zip(surface).is_some_and(|(runtime, surface)| {
            surface.has_saved_colors
                && surface.first_color <= runtime.saved_surface_colors.len() as u32
                && surface.color_count
                    <= runtime.saved_surface_colors.len() as u32 - surface.first_color
                && surface.color_count == u32::from(group.num_vertices)
        });

        let mut batch = RenderModelBatch {
            group_index: checked_u32(group_index, "embedded static group index")?,
            mesh_index: u32::from(group.mesh_num),
            mesh_name: None,
            material_id: group.material_id,
            material_name: static_material_name_for_group(model, group),
            group_flags: group.flags,
            first_vertex: checked_u32(geometry.vertices.len(), "embedded static first vertex")?,
            vertex_count: 0,
            min_vertex_count: u32::from(group.min_vertices),
            lod_collapse_indices: Vec::new(),
            first_index: checked_u32(geometry.indices.len(), "embedded static first index")?,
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
            geometry.vertices.push(RenderModelVertex {
                position: [source.position.x, source.position.y, source.position.z],
                normal: [source.normal.x, source.normal.y, source.normal.z],
                uv: [source.uv.x, source.uv.y],
                weight: source.weight,
                source_vertex_index,
                local_vertex_index: local_vertex,
                color_argb,
                has_prelit_color: has_surface_colors,
                bone_index: source.bone_num,
                can_blend_parent_bone: false,
            });
        }

        for local_face in 0..u32::from(group.num_faces) {
            let face = &model.faces[(group.first_face + local_face) as usize];
            for raw_vertex_index in face.vertex_indices {
                let local_vertex_index = static_face_vertex_to_group_local(group, raw_vertex_index)
                    .ok_or_else(|| {
                        DataError::RenderScene(format!(
                            "embedded static {model_name} group {group_index} face {local_face} references vertex {} outside {}..{}",
                            raw_vertex_index,
                            group.first_vertex,
                            group.first_vertex + u32::from(group.num_vertices)
                        ))
                    })?;
                geometry
                    .indices
                    .push(batch.first_vertex + local_vertex_index);
            }
        }

        batch.vertex_count = checked_u32(geometry.vertices.len(), "embedded static vertex count")?
            - batch.first_vertex;
        batch.index_count =
            checked_u32(geometry.indices.len(), "embedded static index count")? - batch.first_index;
        geometry.batches.push(batch);
    }

    Ok(geometry)
}

pub(crate) fn compute_static_group_vertex_count(model: &NsdStaticModel) -> Result<u32, DataError> {
    let mut count = 0u32;
    for group in &model.groups {
        count = count
            .checked_add(u32::from(group.num_vertices))
            .ok_or_else(|| {
                DataError::RenderScene("embedded static vertex count overflow".into())
            })?;
    }
    Ok(count)
}

pub(crate) fn static_face_vertex_to_group_local(
    group: &re_formats::NsdStaticGroup,
    vertex_index: u16,
) -> Option<u32> {
    let vertex_index = u32::from(vertex_index);
    let group_vertex_count = u32::from(group.num_vertices);
    if vertex_index < group_vertex_count {
        return Some(vertex_index);
    }
    if vertex_index >= group.first_vertex && vertex_index < group.first_vertex + group_vertex_count
    {
        return Some(vertex_index - group.first_vertex);
    }
    None
}

pub(crate) fn build_level_geometry(world: &NilWorld) -> Result<RenderLevelGeometry, DataError> {
    let mut geometry = RenderLevelGeometry::default();
    for (sector_index, sector) in world.sectors.iter().enumerate() {
        let sector_index = checked_u32(sector_index, "sector index")?;
        let mut surface_cursor = 0usize;
        let mut sector_vertex_cursor = 0usize;

        for (group_index, _) in sector.groups.iter().enumerate() {
            append_level_group(
                world,
                sector,
                sector_index,
                checked_u32(group_index, "group index")?,
                &mut surface_cursor,
                &mut sector_vertex_cursor,
                &mut geometry,
            )?;
        }

        if surface_cursor != sector.surfaces.len()
            || sector_vertex_cursor != sector.sector_vertices.len()
        {
            return Err(DataError::RenderScene(format!(
                "NIL sector {sector_index} cursor mismatch: surfaces {surface_cursor}/{} vertices {sector_vertex_cursor}/{}",
                sector.surfaces.len(),
                sector.sector_vertices.len()
            )));
        }
    }
    Ok(geometry)
}

pub(crate) fn append_level_group(
    world: &NilWorld,
    sector: &NilSector,
    sector_index: u32,
    group_index: u32,
    surface_cursor: &mut usize,
    sector_vertex_cursor: &mut usize,
    geometry: &mut RenderLevelGeometry,
) -> Result<(), DataError> {
    let group = sector.groups.get(group_index as usize).ok_or_else(|| {
        DataError::RenderScene(format!(
            "NIL sector {sector_index} missing group {group_index}"
        ))
    })?;
    let group_surface_count = usize::from(group.surface_count);
    if surface_cursor.saturating_add(group_surface_count) > sector.surfaces.len() {
        return Err(DataError::RenderScene(format!(
            "NIL sector {sector_index} group {group_index} overruns surface table"
        )));
    }

    let mut batch = RenderLevelBatch {
        sector_index,
        group_index,
        material_index_raw: group.material_index_raw,
        material_name: None,
        flags: group.flags,
        first_polygon: checked_u32(geometry.polygons.len(), "first polygon")?,
        polygon_count: 0,
        first_vertex: checked_u32(geometry.vertices.len(), "first vertex")?,
        vertex_count: 0,
        first_index: checked_u32(geometry.indices.len(), "first index")?,
        index_count: 0,
        lightmap_refs: group
            .items
            .iter()
            .map(|item| RenderLevelLightmapRef {
                lightmap_index: item.resource_index_raw,
                value: item.value,
            })
            .collect(),
    };

    if is_non_negative_index(group.material_index_raw)
        && (group.material_index_raw as usize) < world.materials.len()
    {
        batch.material_name = Some(world.materials[group.material_index_raw as usize].clone());
    }
    for lightmap in &batch.lightmap_refs {
        if lightmap.lightmap_index as usize >= world.lightmaps.len() {
            return Err(DataError::RenderScene(format!(
                "NIL sector {sector_index} group {group_index} references missing lightmap {}",
                lightmap.lightmap_index
            )));
        }
    }

    for local_surface in 0..group_surface_count {
        let surface_index = *surface_cursor + local_surface;
        append_level_surface(
            sector,
            sector_index,
            checked_u32(surface_index, "surface index")?,
            &sector.surfaces[surface_index],
            sector_vertex_cursor,
            geometry,
        )?;
    }

    *surface_cursor += group_surface_count;
    batch.polygon_count =
        checked_u32(geometry.polygons.len(), "polygon count")? - batch.first_polygon;
    batch.vertex_count = checked_u32(geometry.vertices.len(), "vertex count")? - batch.first_vertex;
    batch.index_count = checked_u32(geometry.indices.len(), "index count")? - batch.first_index;
    geometry.batches.push(batch);
    Ok(())
}

pub(crate) fn decode_nil_sector_vertex_uv(payload_words: [u32; 4]) -> ([f32; 2], [f32; 2]) {
    let base_u = f32::from_bits(payload_words[0]);
    let base_v = f32::from_bits(payload_words[1]);
    (
        [base_u, 1.0 - base_v],
        [
            f32::from_bits(payload_words[2]),
            f32::from_bits(payload_words[3]),
        ],
    )
}

#[derive(Debug, Clone, Default)]
pub(crate) struct LevelRenderPlanBundle {
    pub(crate) materials: Vec<RenderLevelMaterialPlan>,
    pub(crate) batches: Vec<RenderLevelBatchPlan>,
    pub(crate) passes: Vec<RenderLevelPassPlan>,
    pub(crate) lightmap_bindings: Vec<RenderLevelLightmapBinding>,
}

pub(crate) fn build_level_render_plan(
    provider: &AssetProvider,
    world: &NilWorld,
    geometry: &RenderLevelGeometry,
    cache: &mut RenderSceneBuildCache,
) -> Result<LevelRenderPlanBundle, DataError> {
    let mut plan = LevelRenderPlanBundle::default();
    let mut material_index_map = BTreeMap::<u32, u32>::new();

    for (batch_index, batch) in geometry.batches.iter().enumerate() {
        let batch_index = checked_u32(batch_index, "batch index")?;
        let first_lightmap_binding =
            checked_u32(plan.lightmap_bindings.len(), "first lightmap binding")?;
        for lightmap in &batch.lightmap_refs {
            if lightmap.lightmap_index as usize >= world.lightmaps.len() {
                return Err(DataError::RenderScene(format!(
                    "render batch {batch_index} references missing lightmap {}",
                    lightmap.lightmap_index
                )));
            }
            plan.lightmap_bindings.push(RenderLevelLightmapBinding {
                batch_index,
                sector_index: batch.sector_index,
                group_index: batch.group_index,
                lightmap_index: lightmap.lightmap_index,
                value: lightmap.value,
            });
        }
        let lightmap_binding_count =
            checked_u32(plan.lightmap_bindings.len(), "lightmap binding count")?
                - first_lightmap_binding;

        let mut batch_plan = RenderLevelBatchPlan {
            batch_index,
            material_index: None,
            first_pass: checked_u32(plan.passes.len(), "first pass")?,
            pass_count: 0,
            first_lightmap_binding,
            lightmap_binding_count,
            uses_lightmap: lightmap_binding_count != 0,
            uses_lightadd: false,
        };

        if is_non_negative_index(batch.material_index_raw)
            && (batch.material_index_raw as usize) < world.materials.len()
        {
            append_level_material(
                provider,
                world,
                batch.material_index_raw,
                &mut plan.materials,
                &mut material_index_map,
                cache,
            )?;
            let material_index = material_index_map[&batch.material_index_raw];
            let material = &plan.materials[material_index as usize];
            batch_plan.material_index = Some(material_index);
            batch_plan.uses_lightmap |= material.uses_lightmap;
            batch_plan.uses_lightadd = material.uses_lightadd;
            batch_plan.first_pass = checked_u32(plan.passes.len(), "first pass")?;
            append_level_passes_for_batch(material, material_index, batch_index, &mut plan.passes)?;
            batch_plan.pass_count =
                checked_u32(plan.passes.len(), "pass count")? - batch_plan.first_pass;
        }

        plan.batches.push(batch_plan);
    }
    Ok(plan)
}

impl RenderSceneBuildCache {
    pub fn cached_level_count(&self) -> usize {
        self.level_plans
            .values()
            .filter(|level| level.is_some())
            .count()
    }

    pub(crate) fn level_entries(&mut self, provider: &AssetProvider) -> Vec<String> {
        if self.level_entries.is_none() {
            self.level_entries = Some(collect_level_entries(provider));
        }
        self.level_entries
            .as_ref()
            .expect("level entries initialized")
            .clone()
    }
}
