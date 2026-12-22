//! Scene upload assembly.

use super::*;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderSceneUpload {
    pub scene_name: String,
    pub sky: Option<ModelUploadDrawable>,
    pub sky_animation: Option<SkyAnimationUpload>,
    pub visual: SceneVisualUpload,
    pub debug_camera_start: Option<SceneCameraStartUpload>,
    pub default_model_ambient_rgb: [f32; 3],
    pub sector_model_ambient: Vec<SectorModelAmbientUpload>,
    pub sector_topology: Vec<crate::RenderLevelSectorTopologyPlan>,
    pub model_lights: Vec<WorldDynamicLightUpload>,
    pub shadow_lights: Vec<WorldDynamicLightUpload>,
    pub shadow_global_light: Option<WorldDynamicLightUpload>,
    pub world: Option<WorldUploadPlan>,
    pub drawables: Vec<ModelUploadDrawable>,
    pub silhouette_shadows: Vec<SilhouetteShadowUpload>,
    pub shell_materials: Vec<MaterialUploadDesc>,
    pub textures: Vec<TextureUploadRequest>,
    pub total_vertex_bytes: usize,
    pub total_index_bytes: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SceneCameraStartUpload {
    pub position: [f32; 3],
    pub forward: [f32; 3],
    pub sector_index: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneVisualUpload {
    pub gamma: f32,
    pub trilinear_filtering: bool,
    pub reflections: bool,
    pub model_lod_index: u32,
    pub model_lod_scale: f32,
    pub model_lod_min_distance: f32,
    pub model_lod_min: f32,
    pub model_lod_max: f32,
    pub shadow_detail_index: u32,
    pub shadow_mode: u32,
    pub max_thing_shadows: u32,
    pub max_thing_lights: u32,
    pub shadow_height: f32,
    pub shadow_max_distance: f32,
    pub shadow_full_distance: f32,
    pub fog_enabled: bool,
    pub fog_mode: u32,
    pub fog_color_rgb: [f32; 3],
    pub fog_start_or_density: f32,
    pub fog_end: f32,
    pub fog_far_clip: f32,
    pub fog_raw_flags: u32,
}

pub fn build_scene_upload(plan: &crate::RenderScenePlan) -> RenderSceneUpload {
    build_scene_upload_after(plan, None)
}

fn build_drawable_uploads(drawables: &[&crate::RenderSceneDrawable]) -> Vec<ModelUploadDrawable> {
    const MOST_THREADS: usize = 4;
    let build = |drawable: &crate::RenderSceneDrawable| {
        if should_upload_drawable_for_render(drawable) {
            build_model_upload(drawable)
        } else {
            build_empty_model_upload(drawable)
        }
    };
    // Each thread takes the next model there is: some are many times larger than others.
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || {
        let mut built = Vec::new();
        while let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            && let Some(drawable) = drawables.get(index)
        {
            built.push((index, build(drawable)));
        }
        built
    };
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(MOST_THREADS)
        .min(drawables.len());
    let mut built = std::thread::scope(|scope| {
        let others = (1..threads).map(|_| scope.spawn(work)).collect::<Vec<_>>();
        let mut built = work();
        for other in others {
            built.extend(other.join().expect("a model upload is built"));
        }
        built
    });
    built.sort_unstable_by_key(|(index, _)| *index);
    built.into_iter().map(|(_, drawable)| drawable).collect()
}

/// Brings `upload`, which was built from `plan` before, up to date with the models that joined
/// the end of the plan and with those under the numbers `changed`, which were replaced in it.
/// Returns the numbers of the drawables built anew: all those of the things the models belong
/// to. If more of the scene changes than that, as with the first to cast a shadow, returns
/// `None`: the scene has to be built again.
pub fn update_models_in_upload(
    plan: &crate::RenderScenePlan,
    upload: &mut RenderSceneUpload,
    changed: &[usize],
) -> Option<BTreeSet<usize>> {
    let known = upload.drawables.len();
    let joined = plan.drawables.get(known..)?;
    let replaced = changed
        .iter()
        .filter_map(|&index| plan.drawables.get(index));
    let things = joined
        .iter()
        .chain(replaced)
        .map(|drawable| drawable.thing_index)
        .collect::<BTreeSet<_>>();
    let drawables = plan.drawables.iter().enumerate();
    let (remade, drawables): (BTreeSet<_>, Vec<_>) = drawables
        .filter(|(_, drawable)| things.contains(&drawable.thing_index))
        .unzip();

    let bases = scene_shadow_caster_bases(plan, Some(&things));
    let shown = upload.world.as_ref().map(|world| &world.shadow_casters);
    if !bases.is_empty() && shown.is_none_or(Vec::is_empty) {
        return None;
    }
    let casts = |thing| bases.iter().any(|base| base.thing_index == thing);
    let mut shown = shown.into_iter().flatten();
    if shown.any(|caster| things.contains(&caster.thing_index) && !casts(caster.thing_index)) {
        return None;
    }

    let textures = joining_texture_requests(&drawables, &upload.textures)?;
    upload.textures.extend(textures);
    for (&index, made) in remade.iter().zip(build_drawable_uploads(&drawables)) {
        upload.total_vertex_bytes += std::mem::size_of_val(made.vertices.as_slice());
        upload.total_index_bytes += std::mem::size_of_val(made.indices.as_slice());
        if let Some(shown) = upload.drawables.get_mut(index) {
            upload.total_vertex_bytes -= std::mem::size_of_val(shown.vertices.as_slice());
            upload.total_index_bytes -= std::mem::size_of_val(shown.indices.as_slice());
            *shown = made;
        } else {
            upload.drawables.push(made);
        }
    }
    assign_attachment_pose_sources(&mut upload.drawables, remade.iter().copied());
    if let Some(world) = upload.world.as_mut().filter(|_| !bases.is_empty()) {
        let casters = scene_shadow_casters(plan, &bases);
        world.set_shadow_casters(&bases, &casters, plan.visual.shadow_height);
    }
    replace_silhouette_shadows(plan, upload, &things, &bases).then_some(remade)
}

/// Builds the full shadows of `things` anew. Returns false if there would be more or fewer of
/// them than before, unless a thing had none.
fn replace_silhouette_shadows(
    plan: &crate::RenderScenePlan,
    upload: &mut RenderSceneUpload,
    things: &BTreeSet<usize>,
    bases: &[WorldShadowCaster],
) -> bool {
    let mut made = build_silhouette_shadow_uploads(
        &upload.drawables,
        Some(things),
        plan,
        bases,
        &upload.shadow_lights,
        upload.shadow_global_light,
    );
    for &thing in things {
        let is_its = |shadow: &SilhouetteShadowUpload| shadow.thing_index == thing;
        let its = made
            .extract_if(.., |shadow| is_its(shadow))
            .collect::<Vec<_>>();
        let shown = upload.silhouette_shadows.iter();
        let shown = shown.filter(|shadow| is_its(shadow)).count();
        if shown != 0 && shown != its.len() {
            return false;
        }
        replace_where(&mut upload.silhouette_shadows, is_its, its);
    }
    true
}

/// Puts `replacement` in place of the items `is_replaced` tells, which stand together, or at
/// the end if there are none.
pub(crate) fn replace_where<T>(
    items: &mut Vec<T>,
    is_replaced: impl Fn(&T) -> bool,
    replacement: Vec<T>,
) {
    let first = items.iter().position(&is_replaced).unwrap_or(items.len());
    let count = items[first..]
        .iter()
        .take_while(|item| is_replaced(item))
        .count();
    items.splice(first..first + count, replacement);
}

/// Builds the upload again after things joined or left the scene. What never changes of the
/// level is taken from `previous`, the last upload of the same plan.
pub fn build_scene_upload_after(
    plan: &crate::RenderScenePlan,
    previous: Option<RenderSceneUpload>,
) -> RenderSceneUpload {
    let previous_world = previous.and_then(|previous| previous.world);
    let sky = plan.sky.as_ref().map(build_model_upload);
    let sky_animation = plan.sky_animation.as_ref().map(build_sky_animation_upload);
    let visual = build_scene_visual_upload(&plan.visual);
    let debug_camera_start = plan.debug_camera_start.map(|start| SceneCameraStartUpload {
        position: start.position,
        forward: start.forward,
        sector_index: start.sector_index,
    });
    let (default_model_ambient_rgb, sector_model_ambient) =
        build_model_ambient_uploads(plan.level.as_ref());
    let model_lights = build_model_light_uploads(&plan.local_lights);
    let shadow_caster_bases = scene_shadow_caster_bases(plan, None);
    let shadow_lights = build_shadow_light_uploads(plan);
    let shadow_global_light = shadow_global_light_upload(plan);
    let shadow_casters = scene_shadow_casters(plan, &shadow_caster_bases);
    let build_world = |level| {
        let fixed = previous_world
            .filter(|world| world.is_of(level))
            .map_or_else(|| FixedWorldUpload::new(level), FixedWorldUpload::from);
        build_world_upload(
            level,
            fixed,
            &shadow_caster_bases,
            &shadow_casters,
            plan.visual.shadow_height,
        )
    };
    // Every plan drawable keeps its slot so plan and renderer drawable indices stay equal;
    // drawables that are never seen are uploaded without geometry.
    let (world, mut drawables) = std::thread::scope(|scope| {
        let world = plan
            .level
            .as_ref()
            .map(|level| scope.spawn(|| build_world(level)));
        let drawables = build_drawable_uploads(&plan.drawables.iter().collect::<Vec<_>>());
        let world = world.map(|world| world.join().expect("the level's upload is built"));
        (world, drawables)
    });
    let numbers = 0..drawables.len();
    assign_attachment_pose_sources(&mut drawables, numbers);
    let shell_materials = plan
        .shell_materials
        .iter()
        .map(model_material_upload_desc)
        .collect::<Vec<_>>();
    let silhouette_shadows = build_silhouette_shadow_uploads(
        &drawables,
        None,
        plan,
        &shadow_caster_bases,
        &shadow_lights,
        shadow_global_light,
    );
    let textures = collect_texture_requests(plan);
    let total_vertex_bytes = world.as_ref().map_or(0, |world| {
        world.vertices.len() * std::mem::size_of::<WorldUploadVertex>()
    }) + sky.as_ref().map_or(0, |sky| {
        sky.vertices.len() * std::mem::size_of::<ModelUploadVertex>()
    }) + drawables
        .iter()
        .map(|drawable| drawable.vertices.len() * std::mem::size_of::<ModelUploadVertex>())
        .sum::<usize>();
    let total_index_bytes = world
        .as_ref()
        .map_or(0, |world| world.indices.len() * std::mem::size_of::<u32>())
        + sky
            .as_ref()
            .map_or(0, |sky| sky.indices.len() * std::mem::size_of::<u32>())
        + drawables
            .iter()
            .map(|drawable| drawable.indices.len() * std::mem::size_of::<u32>())
            .sum::<usize>();

    RenderSceneUpload {
        scene_name: plan.scene_name.clone(),
        sky,
        sky_animation,
        visual,
        debug_camera_start,
        default_model_ambient_rgb,
        sector_model_ambient,
        sector_topology: plan
            .level
            .as_ref()
            .map(|level| level.sector_topology.clone())
            .unwrap_or_default(),
        model_lights,
        shadow_lights,
        shadow_global_light,
        world,
        drawables,
        silhouette_shadows,
        shell_materials,
        textures,
        total_vertex_bytes,
        total_index_bytes,
    }
}

pub(crate) fn build_scene_visual_upload(
    visual: &crate::RenderSceneVisualPlan,
) -> SceneVisualUpload {
    SceneVisualUpload {
        gamma: visual.gamma,
        trilinear_filtering: visual.trilinear_filtering,
        reflections: visual.reflections,
        model_lod_index: visual.model_lod_index,
        model_lod_scale: visual.model_lod_scale,
        model_lod_min_distance: visual.model_lod_min_distance,
        model_lod_min: visual.model_lod_min,
        model_lod_max: visual.model_lod_max,
        shadow_detail_index: visual.shadow_detail_index,
        shadow_mode: visual.shadow_mode,
        max_thing_shadows: visual.max_thing_shadows,
        max_thing_lights: visual.max_thing_lights,
        shadow_height: visual.shadow_height,
        shadow_max_distance: visual.shadow_max_distance,
        shadow_full_distance: visual.shadow_full_distance,
        fog_enabled: visual.fog.enabled,
        fog_mode: visual.fog.mode,
        fog_color_rgb: visual.fog.color_rgb,
        fog_start_or_density: visual.fog.start_or_density,
        fog_end: visual.fog.end,
        fog_far_clip: visual.fog.far_clip,
        fog_raw_flags: visual.fog.raw_flags,
    }
}

pub(crate) const ROUGH_DIRECTIONAL_ALPHA: f32 = 150.0 / 255.0;

pub(crate) fn is_actor_or_player_thing_type(thing_type: Option<u32>) -> bool {
    matches!(thing_type, Some(0 | 7))
}

pub(crate) fn game_collision_extent(bits: u32) -> Option<f32> {
    let value = f32::from_bits(bits);
    (value.is_finite() && value > 0.0).then_some(value)
}

pub(crate) fn fast_length_and_normalized(delta: glam::Vec3) -> Option<(f64, glam::Vec3)> {
    if !delta.is_finite() {
        return None;
    }
    // Uses the classic 0x5F3759DF seed and one Newton step:
    // y = y * (1.5 - 0.5*x*y*y). Arithmetic stays in extended precision until
    // results are stored, while the normalized vector components are
    // explicitly written back as f32.
    let squared = delta.length_squared();
    if !squared.is_finite() || squared < 0.0 {
        return None;
    }
    let seed_bits = 0x5f37_59dfu32.wrapping_sub(squared.to_bits() >> 1);
    let seed = f64::from(f32::from_bits(seed_bits));
    let squared64 = f64::from(squared);
    let inverse_length = seed * (1.5 - 0.5 * squared64 * seed * seed);
    let length = squared64 * inverse_length;
    let normalized = glam::Vec3::new(
        (f64::from(delta.x) * inverse_length) as f32,
        (f64::from(delta.y) * inverse_length) as f32,
        (f64::from(delta.z) * inverse_length) as f32,
    );
    Some((length, normalized))
}

pub(crate) fn convex_hull_2d(mut points: Vec<glam::Vec2>) -> Vec<glam::Vec2> {
    points.retain(|point| point.is_finite());
    points.sort_by(|left, right| {
        left.x
            .total_cmp(&right.x)
            .then_with(|| left.y.total_cmp(&right.y))
    });
    points.dedup_by(|left, right| {
        (left.x - right.x).abs() < 0.001 && (left.y - right.y).abs() < 0.001
    });
    if points.len() <= 3 {
        return points;
    }

    let mut lower = Vec::new();
    for point in &points {
        while lower.len() >= 2
            && cross_2d(
                lower[lower.len() - 1] - lower[lower.len() - 2],
                *point - lower[lower.len() - 1],
            ) <= 0.0
        {
            lower.pop();
        }
        lower.push(*point);
    }

    let mut upper = Vec::new();
    for point in points.iter().rev() {
        while upper.len() >= 2
            && cross_2d(
                upper[upper.len() - 1] - upper[upper.len() - 2],
                *point - upper[upper.len() - 1],
            ) <= 0.0
        {
            upper.pop();
        }
        upper.push(*point);
    }

    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

pub(crate) fn cross_2d(left: glam::Vec2, right: glam::Vec2) -> f32 {
    left.x * right.y - left.y * right.x
}

pub(crate) fn convex_polygons_overlap_2d(left: &[glam::Vec2], right: &[glam::Vec2]) -> bool {
    if left.len() < 3 || right.len() < 3 {
        return false;
    }
    for polygon in [left, right] {
        for index in 0..polygon.len() {
            let edge = polygon[(index + 1) % polygon.len()] - polygon[index];
            if edge.length_squared() <= 1e-8 {
                continue;
            }
            let axis = glam::Vec2::new(-edge.y, edge.x);
            let (left_min, left_max) = projection_range_2d(left, axis);
            let (right_min, right_max) = projection_range_2d(right, axis);
            if left_max < right_min - 0.0001 || right_max < left_min - 0.0001 {
                return false;
            }
        }
    }
    true
}

pub(crate) fn projection_range_2d(points: &[glam::Vec2], axis: glam::Vec2) -> (f32, f32) {
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for point in points {
        let projection = point.dot(axis);
        min = min.min(projection);
        max = max.max(projection);
    }
    (min, max)
}

pub(crate) fn polygon_positions(
    geometry: &crate::RenderLevelGeometry,
    polygon: &crate::RenderLevelPolygon,
) -> Option<Vec<glam::Vec3>> {
    let first = polygon.first_vertex as usize;
    let count = polygon.vertex_count as usize;
    if first > geometry.vertices.len() || count > geometry.vertices.len().saturating_sub(first) {
        return None;
    }
    Some(
        geometry.vertices[first..first + count]
            .iter()
            .map(|vertex| glam::Vec3::from_array(vertex.position))
            .collect(),
    )
}

pub(crate) fn polygon_basis(vertices: &[glam::Vec3]) -> Option<(glam::Vec3, glam::Vec3)> {
    if vertices.len() < 3 {
        return None;
    }
    let origin = vertices[0];
    for edge_index in 1..vertices.len() {
        let u_axis = (vertices[edge_index] - origin).try_normalize()?;
        for normal_index in edge_index + 1..vertices.len() {
            let normal = u_axis
                .cross(vertices[normal_index] - origin)
                .try_normalize();
            if let Some(normal) = normal {
                return Some((normal, u_axis));
            }
        }
    }
    None
}

pub(crate) fn decode_argb_to_rgba(value: u32) -> [f32; 4] {
    let a = ((value >> 24) & 0xff) as f32 / 255.0;
    let r = ((value >> 16) & 0xff) as f32 / 255.0;
    let g = ((value >> 8) & 0xff) as f32 / 255.0;
    let b = (value & 0xff) as f32 / 255.0;
    [r, g, b, a]
}
