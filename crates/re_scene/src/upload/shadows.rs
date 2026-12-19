//! Shadow casters, receivers and projected blob/silhouette shadows.

use super::*;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorldShadowReceiverUpload {
    pub first_index: u32,
    pub index_count: u32,
    pub first_vertex: u32,
    pub vertex_count: u32,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    /// The surface's plane `[nx, ny, nz, d]`: in front where `n . p - d > 0`.
    pub plane: [f32; 4],
    /// The sector the surface belongs to.
    pub sector_index: u32,
    /// The surface's outline, in order.
    pub outline: Vec<[f32; 3]>,
    pub rough_shadow_allowed: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WorldShadowCasterUpload {
    pub thing_guid: u32,
    pub thing_index: usize,
    pub sector_index: Option<u32>,
    pub position: [f32; 3],
    pub radius: f32,
    pub collide_type: i32,
    pub collide_radius: f32,
    pub collide_height: f32,
    pub model_radius: f32,
    pub has_prelit_surface_state: bool,
    pub uses_sector_global_light: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WorldShadowSourceUpload {
    pub thing_guid: u32,
    pub thing_index: usize,
    pub runtime: WorldShadowblobRuntimeUpload,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorldLightblobUpload {
    pub light_index: u32,
    pub first_index: u32,
    pub index_count: u32,
    pub base_texture_name: Option<String>,
    pub center: [f32; 3],
    pub max_radius: f32,
    pub plane_distance: f32,
    pub u_axis: [f32; 3],
    pub v_axis: [f32; 3],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorldShadowblobUpload {
    pub thing_guid: u32,
    pub thing_index: usize,
    pub first_index: u32,
    pub index_count: u32,
    pub center: [f32; 3],
    pub radius: f32,
    pub alpha: f32,
    pub u_axis: [f32; 3],
    pub v_axis: [f32; 3],
    pub runtime: WorldShadowblobRuntimeUpload,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WorldShadowblobRuntimeUpload {
    pub caster_position: [f32; 3],
    pub caster_radius: f32,
    pub collide_type: i32,
    pub collide_radius: f32,
    pub collide_height: f32,
    pub model_radius: f32,
    /// 0 = absolute point light, 1 = point light relative to the thing, 2 = directional.
    pub source_kind: u32,
    pub source_anchor: [f32; 3],
    pub source_radius: f32,
    pub source_alpha: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SilhouetteShadowUpload {
    pub thing_guid: u32,
    pub thing_index: usize,
    pub first_vertex: u32,
    pub vertex_count: u32,
    pub first_index: u32,
    pub index_count: u32,
    pub base_vertex: i32,
    pub source_vertex_base: u32,
    pub source_vertex_count: u32,
    pub source_first_index: u32,
    pub source_index_count: u32,
    pub source_ranges: Vec<SilhouetteShadowSourceRangeUpload>,
    pub direction_xy: [f32; 2],
    pub projection_direction: [f32; 3],
    pub projection_u_axis: [f32; 3],
    pub projection_v_axis: [f32; 3],
    pub projection_source: [f32; 3],
    pub projection_is_point: bool,
    pub projection_source_relative: bool,
    pub projection_max_distance: f32,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub center: [f32; 3],
    pub radius: f32,
    pub projection_center: [f32; 3],
    pub projection_radius: f32,
    pub projection_half_extents: [f32; 2],
    /// Centre of the sphere searched for surfaces the shadow falls on: the caster's feet plus
    /// four units, as for every thing shadow.
    pub receiver_center: [f32; 3],
    /// Collision extent the search radius is scaled from (cylinder height, otherwise radius);
    /// the radius is `shadowHeight * receiver_extent`. Zero when the caster has no collision.
    pub receiver_extent: f32,
    /// Full-shadow opacity before the shadow pass divides by three.
    /// Kept separately because directional shadows consume the frame-global 150-alpha budget.
    pub source_alpha: f32,
    pub alpha: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SilhouetteShadowSourceRangeUpload {
    pub vertex_base: u32,
    pub vertex_count: u32,
    pub first_index: u32,
    pub index_count: u32,
    pub two_sided: bool,
    pub shadow_indices: Option<Vec<u32>>,
}

pub(crate) fn build_shadow_light_uploads(
    plan: &crate::RenderScenePlan,
    shadow_caster_bases: &[WorldShadowCaster],
) -> Vec<WorldDynamicLightUpload> {
    plan.local_lights
        .iter()
        .filter_map(model_light_upload)
        .map(|mut light| {
            if light.sector_index.is_none() && light.thing_index != usize::MAX {
                // A thing's light sits in its owner's sector; owners placed by position
                // rather than by a sector link take the sector their shadow caster found.
                light.sector_index = plan
                    .instances
                    .get(light.thing_index)
                    .and_then(|instance| instance.sector_links.first().copied())
                    .or_else(|| {
                        shadow_caster_bases
                            .iter()
                            .find(|caster| caster.thing_index == light.thing_index)
                            .and_then(|caster| caster.sector_index)
                    });
            }
            light
        })
        .collect()
}

pub(crate) fn shadow_global_light_upload(
    plan: &crate::RenderScenePlan,
) -> Option<WorldDynamicLightUpload> {
    let light = &plan.level.as_ref()?.global_light;
    if !light.position.iter().all(|value| value.is_finite())
        || !light.direction.iter().all(|value| value.is_finite())
        || !light.color_rgb.iter().all(|value| value.is_finite())
        || !light.intensity.is_finite()
        || light.intensity <= 0.0
    {
        return None;
    }
    Some(WorldDynamicLightUpload {
        thing_index: usize::MAX,
        thing_guid: 0,
        sector_index: None,
        position: light.position,
        direction: light.direction,
        color_rgb: light.color_rgb,
        intensity: light.intensity,
        radius: light.radius,
        attenuation: light.attenuation,
        light_type: light.light_type,
        cone_dot: light.cone_dot,
        style_id: light.style_id,
    })
}

pub(crate) const WORLD_DYNALIGHT_BLOB_THRESHOLD: f32 = 50.0;

pub(crate) const MAX_WORLD_LIGHTBLOB_DRAWS: usize = 1024;

pub const MAX_WORLD_SHADOWBLOB_DRAWS: usize = 1024;

pub(crate) const WORLD_LIGHTBLOB_TEXTURE_NAME: &str = "lightblob";

pub(crate) const WORLD_SHADOWBLOB_TEXTURE_NAME: &str = "shadowblob";

pub(crate) const WORLD_SHADOWBLOB_MIN_RADIUS: f32 = 24.0;

pub(crate) const WORLD_SHADOWBLOB_MAX_RADIUS: f32 = 96.0;

pub(crate) const WORLD_SHADOWBLOB_RADIUS_SCALE: f32 = 1.25;

pub(crate) const WORLD_SHADOWBLOB_MIN_NORMAL_Z: f32 = 0.35;

pub(crate) const SILHOUETTE_SHADOW_MASK_SIZE: usize = 128;

pub(crate) const SILHOUETTE_SHADOW_MASK_PADDING: f32 = 3.0;

pub(crate) const MAX_SILHOUETTE_SHADOW_SPANS: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WorldShadowCaster {
    pub(crate) thing_guid: u32,
    pub(crate) thing_index: usize,
    pub(crate) sector_index: Option<u32>,
    pub(crate) position: glam::Vec3,
    pub(crate) radius: f32,
    pub(crate) collide_type: i32,
    pub(crate) collide_radius: f32,
    pub(crate) collide_height: f32,
    pub(crate) model_radius: f32,
    pub(crate) has_prelit_surface_state: bool,
    pub(crate) uses_sector_global_light: bool,
    pub(crate) source: RoughShadowSource,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum RoughShadowSource {
    Point {
        position: glam::Vec3,
        anchor: glam::Vec3,
        relative: bool,
        radius: f32,
        alpha: f32,
    },
    Directional {
        direction: glam::Vec3,
        alpha: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SilhouetteShadowSource {
    pub(crate) direction: glam::Vec3,
    pub(crate) position: Option<glam::Vec3>,
    pub(crate) position_relative: bool,
    pub(crate) max_distance: f32,
    pub(crate) alpha: f32,
    pub(crate) mask_frame: Option<SilhouetteShadowMaskFrame>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SilhouetteShadowMaskFrame {
    pub(crate) origin: glam::Vec3,
    pub(crate) half_extents: glam::Vec2,
    pub(crate) center_v_offset: f32,
    pub(crate) collision_extent: f32,
}

pub(crate) fn silhouette_shadow_mask_frame(
    caster: WorldShadowCaster,
) -> Option<SilhouetteShadowMaskFrame> {
    let radius = caster.collide_radius;
    let extent = if caster.collide_type == 2 {
        caster.collide_height
    } else {
        caster.collide_radius
    };
    if !radius.is_finite() || radius <= 0.0 || !extent.is_finite() || extent <= 0.0 {
        return None;
    }
    // Mode-3 full shadow renders into a fixed 128x128 target using a
    // 4*collideRadius wide by 1.5*collisionExtent high light-space box, then
    // translates the model by (2*radius, 0, radius) before rasterization.
    Some(SilhouetteShadowMaskFrame {
        origin: caster.position - glam::Vec3::Z * 4.0,
        half_extents: glam::Vec2::new(radius * 2.0, extent * 0.75),
        center_v_offset: extent * 0.75 - radius,
        collision_extent: extent,
    })
}

pub(crate) fn build_world_shadow_receiver_uploads(
    geometry: &crate::RenderLevelGeometry,
    batches: &[WorldUploadBatch],
) -> Vec<WorldShadowReceiverUpload> {
    geometry
        .polygons
        .iter()
        .enumerate()
        .filter_map(|(polygon_index, polygon)| {
            if polygon.index_count < 3 {
                return None;
            }
            let start = polygon.first_vertex as usize;
            let end = start.saturating_add(polygon.vertex_count as usize);
            let vertices = geometry.vertices.get(start..end)?;
            let mut min = glam::Vec3::splat(f32::INFINITY);
            let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
            for vertex in vertices {
                let position = glam::Vec3::from_array(vertex.position);
                if !position.is_finite() {
                    continue;
                }
                min = min.min(position);
                max = max.max(position);
            }
            let rough_shadow_allowed = batches
                .iter()
                .find(|batch| {
                    let first = batch.first_polygon as usize;
                    let end = first.saturating_add(batch.polygon_count as usize);
                    (first..end).contains(&polygon_index)
                })
                .is_some_and(|batch| {
                    !is_projected_blob_blocked_world_material(batch.material_name.as_deref())
                });
            (min.is_finite() && max.is_finite()).then_some(WorldShadowReceiverUpload {
                first_index: polygon.first_index,
                index_count: polygon.index_count,
                first_vertex: polygon.first_vertex,
                vertex_count: polygon.vertex_count,
                bounds_min: min.to_array(),
                bounds_max: max.to_array(),
                plane: polygon.plane,
                sector_index: polygon.sector_index,
                outline: vertices.iter().map(|vertex| vertex.position).collect(),
                rough_shadow_allowed,
            })
        })
        .collect()
}

/// Whether a surface without a lightmap still has light of its own that others can add to.
fn world_batch_is_vertex_lit(
    batch: &WorldUploadBatch,
    materials: &[crate::RenderLevelMaterialPlan],
) -> bool {
    const POLISHED: u32 = 0x6000;
    batch.flags & POLISHED == 0
        && batch
            .material_index
            .and_then(|index| materials.get(index as usize))
            .is_some_and(|material| {
                !material.fully_lit && !material.add_blend && !material.sub_blend
            })
}

pub(crate) fn build_world_lightblob_uploads(
    geometry: &crate::RenderLevelGeometry,
    batches: &[WorldUploadBatch],
    materials: &[crate::RenderLevelMaterialPlan],
    dynamic_lights: &[WorldDynamicLightUpload],
    light_reach: &[f32],
) -> Vec<WorldLightblobUpload> {
    if dynamic_lights.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    for batch in batches {
        // A light blob joins the light of a surface, be it a lightmap's or that of its vertices.
        // Full-bright, see-through and polished surfaces without a lightmap take none.
        if !(batch.uses_lightmap || world_batch_is_vertex_lit(batch, materials))
            || is_lightblob_blocked_world_material(batch.material_name.as_deref())
        {
            continue;
        }
        for polygon_offset in 0..batch.polygon_count {
            let Some(polygon) = geometry
                .polygons
                .get(batch.first_polygon.saturating_add(polygon_offset) as usize)
            else {
                continue;
            };
            if polygon.index_count == 0 || polygon.vertex_count < 3 {
                continue;
            }
            let base_texture_name = world_batch_base_texture_name(batch, materials);
            for (light_index, light) in dynamic_lights.iter().enumerate() {
                if let Some(lightblob) = world_lightblob_for_polygon(
                    light_index as u32,
                    light,
                    light_reach.get(light_index).copied().unwrap_or(0.0),
                    geometry,
                    polygon,
                    base_texture_name,
                ) {
                    out.push(lightblob);
                    if out.len() >= MAX_WORLD_LIGHTBLOB_DRAWS {
                        return out;
                    }
                }
            }
        }
    }
    out
}

/// The surface `polygon` as a receiver of `light`'s projected blob. A light that can move up to
/// `reach` units away from where it starts keeps every surface it may light from there; its blob
/// is placed from where it is when drawn.
pub(crate) fn world_lightblob_for_polygon(
    light_index: u32,
    light: &WorldDynamicLightUpload,
    reach: f32,
    geometry: &crate::RenderLevelGeometry,
    polygon: &crate::RenderLevelPolygon,
    base_texture_name: Option<&str>,
) -> Option<WorldLightblobUpload> {
    let blob_radius = light.intensity - WORLD_DYNALIGHT_BLOB_THRESHOLD;
    if !blob_radius.is_finite() || blob_radius <= 0.0 {
        return None;
    }
    let max_radius = blob_radius + reach.max(0.0);

    let vertices = polygon_positions(geometry, polygon)?;
    let (normal, u_axis) = polygon_basis(&vertices)?;
    let v_axis = normal.cross(u_axis).try_normalize()?;
    let light_position = glam::Vec3::from_array(light.position);
    let plane_anchor = vertices[0];
    let plane_offset = (light_position - plane_anchor).dot(normal);
    let plane_distance = plane_offset.abs();
    if plane_distance > max_radius {
        return None;
    }

    let center = light_position - normal * plane_offset;
    if point_polygon_plane_distance(center, &vertices, u_axis, v_axis) > max_radius {
        return None;
    }

    Some(WorldLightblobUpload {
        light_index,
        first_index: polygon.first_index,
        index_count: polygon.index_count,
        base_texture_name: base_texture_name.map(str::to_owned),
        center: center.to_array(),
        max_radius,
        plane_distance,
        u_axis: u_axis.to_array(),
        v_axis: v_axis.to_array(),
    })
}

pub(crate) fn scene_shadow_caster_bases(plan: &crate::RenderScenePlan) -> Vec<WorldShadowCaster> {
    if plan.visual.shadow_mode == 0 || plan.visual.max_thing_shadows == 0 {
        return Vec::new();
    }
    let mut seen = BTreeSet::<(usize, u32)>::new();
    let mut bases = Vec::new();
    for drawable in &plan.drawables {
        if !should_cast_world_shadow(drawable) {
            continue;
        }
        let key = (drawable.thing_index, drawable.thing_guid);
        if !seen.insert(key) {
            continue;
        }
        let instance = plan.instances.iter().find(|instance| {
            instance.thing_index == drawable.thing_index
                && instance.thing_guid == drawable.thing_guid
        });
        if let Some(base) = world_shadow_caster_base(plan, drawable, instance) {
            bases.push(base);
        }
    }
    bases
}

pub(crate) fn scene_shadow_casters(plan: &crate::RenderScenePlan) -> Vec<WorldShadowCaster> {
    let mut casters = Vec::new();
    for base in scene_shadow_caster_bases(plan) {
        if plan.visual.shadow_mode == 1 {
            casters.push(WorldShadowCaster {
                source: RoughShadowSource::Directional {
                    direction: glam::Vec3::NEG_Z,
                    alpha: 1.0,
                },
                ..base
            });
        } else {
            casters.extend(rough_shadow_casters_for_thing(
                plan,
                base,
                plan.visual.max_thing_shadows as usize,
            ));
        }
    }
    casters
}

pub(crate) fn world_shadow_caster_upload(caster: WorldShadowCaster) -> WorldShadowCasterUpload {
    WorldShadowCasterUpload {
        thing_guid: caster.thing_guid,
        thing_index: caster.thing_index,
        sector_index: caster.sector_index,
        position: caster.position.to_array(),
        radius: caster.radius,
        collide_type: caster.collide_type,
        collide_radius: caster.collide_radius,
        collide_height: caster.collide_height,
        model_radius: caster.model_radius,
        has_prelit_surface_state: caster.has_prelit_surface_state,
        uses_sector_global_light: caster.uses_sector_global_light,
    }
}

pub(crate) fn world_shadow_caster_from_upload(
    caster: WorldShadowCasterUpload,
) -> Option<WorldShadowCaster> {
    let position = glam::Vec3::from_array(caster.position);
    if !position.is_finite() || !caster.radius.is_finite() || caster.radius <= 0.0 {
        return None;
    }
    Some(WorldShadowCaster {
        thing_guid: caster.thing_guid,
        thing_index: caster.thing_index,
        sector_index: caster.sector_index,
        position,
        radius: caster.radius,
        collide_type: caster.collide_type,
        collide_radius: caster.collide_radius,
        collide_height: caster.collide_height,
        model_radius: caster.model_radius,
        has_prelit_surface_state: caster.has_prelit_surface_state,
        uses_sector_global_light: caster.uses_sector_global_light,
        source: RoughShadowSource::Directional {
            direction: glam::Vec3::NEG_Z,
            alpha: ROUGH_DIRECTIONAL_ALPHA,
        },
    })
}

pub(crate) fn scene_has_shadow_casters(plan: &crate::RenderScenePlan) -> bool {
    if plan.visual.shadow_mode == 0 || plan.visual.max_thing_shadows == 0 {
        return false;
    }
    plan.drawables.iter().any(|drawable| {
        let instance = plan.instances.iter().find(|instance| {
            instance.thing_index == drawable.thing_index
                && instance.thing_guid == drawable.thing_guid
        });
        should_cast_world_shadow(drawable)
            && world_shadow_caster_base(plan, drawable, instance).is_some()
    })
}

pub(crate) fn should_cast_world_shadow(drawable: &crate::RenderSceneDrawable) -> bool {
    if !should_upload_drawable_for_render(drawable) {
        return false;
    }
    if !is_actor_or_player_thing_type(drawable.thing_type) {
        return false;
    }
    if drawable
        .render_flags
        .is_some_and(|render_flags| render_flags & 0x0c == 0)
    {
        return false;
    }
    drawable.frame_position.is_some() && !drawable.geometry.vertices.is_empty()
}

pub(crate) fn should_cast_full_world_shadow(drawable: &crate::RenderSceneDrawable) -> bool {
    should_cast_world_shadow(drawable)
        && drawable
            .render_flags
            .is_none_or(|render_flags| render_flags & 0x08 != 0)
}

pub(crate) fn world_shadow_caster_base(
    plan: &crate::RenderScenePlan,
    drawable: &crate::RenderSceneDrawable,
    instance: Option<&crate::RenderSceneInstance>,
) -> Option<WorldShadowCaster> {
    let origin = glam::Vec3::from_array(drawable.frame_position?);
    let shape = instance
        .map(|instance| crate::ThingCollisionShapePlan {
            collide_type: instance.collide_type,
            collide_radius_bits: instance.collide_radius_bits,
            collide_height_bits: instance.collide_height_bits,
        })
        .or_else(|| {
            plan.appended_thing_collisions
                .get(&drawable.thing_guid)
                .copied()
        })
        .unwrap_or_default();
    let collide_type = shape.collide_type;
    let collide_radius = game_collision_extent(shape.collide_radius_bits).unwrap_or(0.0);
    let collide_height = game_collision_extent(shape.collide_height_bits).unwrap_or(0.0);
    let (min, max) = transformed_drawable_bounds(drawable)?;
    let model_radius = ((max - min) * 0.5).length();
    let authored_radius = (shape.collide_type != 0)
        .then(|| world_shadowblob_radius(shape.collide_radius_bits))
        .flatten();
    let radius_source = if let Some(radius) = authored_radius {
        radius
    } else {
        let xy_extent = (max.x - min.x).max(max.y - min.y) * 0.5;
        let height_extent = max.z - min.z;
        xy_extent.max(height_extent * 0.18)
    };
    if !radius_source.is_finite() || radius_source <= 0.0 {
        return None;
    }
    let radius = if authored_radius.is_some() {
        radius_source
    } else {
        (radius_source * 1.65).clamp(WORLD_SHADOWBLOB_MIN_RADIUS, WORLD_SHADOWBLOB_MAX_RADIUS)
    };
    // The sector global light is only considered when the owning sector has
    // flag 0x10000. With the default "Prelit models enabled" setting it
    // additionally excludes render instances whose saved surface state table
    // was loaded. drawable.has_prelit_colors is our direct representation of
    // that table.
    let topology = plan
        .level
        .as_ref()
        .map_or(&[][..], |level| level.sector_topology.as_slice());
    let sector_index = crate::thing_sector_index(
        topology,
        instance.map_or(&[][..], |instance| instance.sector_links.as_slice()),
        Some(origin.to_array()),
    );
    let uses_sector_global_light =
        !drawable.has_prelit_colors && crate::sector_uses_global_light(topology, sector_index);
    Some(WorldShadowCaster {
        thing_guid: drawable.thing_guid,
        thing_index: drawable.thing_index,
        sector_index,
        position: glam::Vec3::new(origin.x, origin.y, origin.z + 4.0),
        radius,
        collide_type,
        collide_radius,
        collide_height,
        model_radius,
        has_prelit_surface_state: drawable.has_prelit_colors,
        uses_sector_global_light,
        source: RoughShadowSource::Point {
            position: glam::Vec3::new(origin.x - 50.0, origin.y + 50.0, origin.z + 100.0),
            anchor: glam::Vec3::new(-50.0, 50.0, 100.0),
            relative: true,
            radius: 350.0,
            alpha: 0.0,
        },
    })
}

pub(crate) fn world_shadowblob_radius(collide_radius_bits: u32) -> Option<f32> {
    game_collision_extent(collide_radius_bits).map(|radius| radius * WORLD_SHADOWBLOB_RADIUS_SCALE)
}

pub(crate) fn shadow_receiver_extent(caster: &WorldShadowCaster) -> Option<f32> {
    match caster.collide_type {
        0 => None,
        2 => (caster.collide_height.is_finite() && caster.collide_height > 0.0)
            .then_some(caster.collide_height),
        _ => (caster.collide_radius.is_finite() && caster.collide_radius > 0.0)
            .then_some(caster.collide_radius),
    }
}

pub(crate) fn shadow_half_width(caster: &WorldShadowCaster) -> Option<f32> {
    (caster.collide_type != 0 && caster.collide_radius.is_finite() && caster.collide_radius > 0.0)
        .then_some(caster.collide_radius * WORLD_SHADOWBLOB_RADIUS_SCALE)
}

pub(crate) fn rough_shadow_casters_for_thing(
    plan: &crate::RenderScenePlan,
    base: WorldShadowCaster,
    max_sources: usize,
) -> Vec<WorldShadowCaster> {
    if max_sources == 0 {
        return Vec::new();
    }
    let mut ranked_lights = plan
        .local_lights
        .iter()
        .filter_map(model_light_upload)
        .filter(|light| shadow_light_allowed_for_caster(base, light))
        .filter_map(|light| {
            rough_shadow_selection_strength_fields(
                base,
                light.position,
                light.direction,
                light.intensity,
                light.radius,
                light.attenuation,
                light.light_type,
                light.cone_dot,
            )
            .map(|strength| (strength, light))
        })
        .collect::<Vec<_>>();
    let global_light = if base.uses_sector_global_light {
        if let Some(light) = shadow_global_light_upload(plan) {
            if let Some(strength) = rough_shadow_selection_strength_fields(
                base,
                light.position,
                light.direction,
                light.intensity,
                light.radius,
                light.attenuation,
                light.light_type,
                light.cone_dot,
            ) {
                Some((strength, light))
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };
    retain_and_order_shadow_lights_with_global(
        &mut ranked_lights,
        global_light,
        plan.visual.max_thing_lights as usize,
        |(_, light)| light.light_type,
    );
    if ranked_lights.is_empty() {
        return vec![WorldShadowCaster {
            source: synthetic_rough_shadow_source(base),
            ..base
        }];
    }
    ranked_lights
        .into_iter()
        .filter_map(|(_, light)| rough_shadow_source_for_upload_light(base, &light))
        .take(max_sources)
        .map(|source| WorldShadowCaster { source, ..base })
        .collect()
}

pub(crate) fn rough_shadow_selection_strength_upload(
    caster: WorldShadowCaster,
    light: &WorldDynamicLightUpload,
    light_styles: &crate::LightStyleRuntime,
) -> Option<f32> {
    let intensity = if light.light_type == 2 {
        light.intensity
    } else {
        light.intensity * light_styles.value(light.style_id)
    };
    rough_shadow_selection_strength_fields(
        caster,
        light.position,
        light.direction,
        intensity,
        light.radius,
        light.attenuation,
        light.light_type,
        light.cone_dot,
    )
}

pub(crate) fn rough_shadow_selection_strength_fields(
    caster: WorldShadowCaster,
    position: [f32; 3],
    direction: [f32; 3],
    intensity: f32,
    radius: f32,
    attenuation: f32,
    light_type: u32,
    cone_dot: f32,
) -> Option<f32> {
    if !intensity.is_finite() || intensity <= 0.0 {
        return None;
    }
    if light_type == 2 {
        return Some(intensity);
    }
    let light_position = glam::Vec3::from_array(position);
    if !light_position.is_finite() {
        return None;
    }
    let thing_origin = caster.position - glam::Vec3::Z * 4.0;
    let delta = thing_origin - light_position;
    let (distance, normalized_delta) = fast_length_and_normalized(delta)?;
    if !distance.is_finite() {
        return None;
    }
    // The collision extent is the collision height whenever the thing has a
    // collision shape, otherwise 0. All three non-directional light branches
    // subtract that same collision extent; model render bounds do not
    // participate in this collector.
    let collision_extent = if caster.collide_type == 0 {
        0.0
    } else {
        caster.collide_radius.max(0.0)
    };
    let effective_distance = distance - f64::from(collision_extent);
    let strength = match light_type {
        1 => {
            if effective_distance > f64::from(radius) {
                return None;
            }
            // The normalized vector is written back as f32 after one Quake-rsqrt
            // Newton iteration, so preserve that rounding before the cone dot product.
            let cone_factor = normalized_delta.dot(glam::Vec3::from_array(direction));
            if cone_factor < cone_dot {
                return None;
            }
            ((f64::from(intensity) - effective_distance * f64::from(attenuation))
                * f64::from(cone_factor)) as f32
        }
        3 => {
            if effective_distance > f64::from(radius) {
                return None;
            }
            let attenuation = f64::from(attenuation.max(0.000001));
            let distance_sq = effective_distance * effective_distance;
            if distance_sq <= 0.000001_f64 {
                (f64::from(intensity) / attenuation) as f32
            } else {
                (f64::from(intensity) / (distance_sq * attenuation)) as f32
            }
        }
        _ => (f64::from(intensity) - effective_distance * f64::from(attenuation)) as f32,
    };
    (strength > 0.0).then_some(strength)
}

pub(crate) fn rough_shadow_source_for_upload_light(
    caster: WorldShadowCaster,
    light: &WorldDynamicLightUpload,
) -> Option<RoughShadowSource> {
    rough_shadow_source_for_fields(
        caster,
        light.position,
        light.direction,
        light.radius,
        light.light_type,
    )
}

pub(crate) fn rough_shadow_source_for_fields(
    caster: WorldShadowCaster,
    position: [f32; 3],
    direction: [f32; 3],
    radius: f32,
    light_type: u32,
) -> Option<RoughShadowSource> {
    if light_type == 2 {
        let direction = glam::Vec3::from_array(direction).try_normalize()?;
        return Some(RoughShadowSource::Directional {
            direction,
            alpha: ROUGH_DIRECTIONAL_ALPHA,
        });
    }
    if !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    let anchor = glam::Vec3::from_array(position);
    let position = adjusted_point_shadow_position(caster, anchor)?;
    if !position.is_finite() {
        return None;
    }
    let alpha = point_rough_shadow_alpha(caster, position, radius)?;
    Some(RoughShadowSource::Point {
        position,
        anchor,
        relative: false,
        radius,
        alpha,
    })
}

pub(crate) fn rough_shadow_casters_for_uploaded_lights(
    base: WorldShadowCaster,
    lights: &[WorldDynamicLightUpload],
    shadow_global_light: Option<WorldDynamicLightUpload>,
    light_styles: &crate::LightStyleRuntime,
    max_lights: usize,
    max_sources: usize,
) -> Vec<WorldShadowCaster> {
    if max_sources == 0 {
        return Vec::new();
    }
    let mut ranked_lights = lights
        .iter()
        .filter(|light| shadow_light_allowed_for_caster(base, light))
        .filter_map(|light| {
            rough_shadow_selection_strength_upload(base, light, light_styles)
                .map(|strength| (strength, *light))
        })
        .collect::<Vec<_>>();
    let global_light = if base.uses_sector_global_light {
        if let Some(light) = shadow_global_light {
            if let Some(strength) =
                rough_shadow_selection_strength_upload(base, &light, light_styles)
            {
                Some((strength, light))
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };
    retain_and_order_shadow_lights_with_global(
        &mut ranked_lights,
        global_light,
        max_lights,
        |(_, light)| light.light_type,
    );
    if ranked_lights.is_empty() {
        return vec![WorldShadowCaster {
            source: synthetic_rough_shadow_source(base),
            ..base
        }];
    }
    ranked_lights
        .into_iter()
        .filter_map(|(_, light)| rough_shadow_source_for_upload_light(base, &light))
        .take(max_sources)
        .map(|source| WorldShadowCaster { source, ..base })
        .collect()
}

pub(crate) fn shadow_light_allowed_for_caster(
    caster: WorldShadowCaster,
    light: &WorldDynamicLightUpload,
) -> bool {
    // The first light source loop is the sector-owned light array. That whole
    // array is skipped for render instances with loaded prelit surface state
    // while "Prelit models" is enabled. NIL lights are represented by
    // thing_index == usize::MAX; dynamic thing/torch lights keep their owning
    // thing index and remain eligible.
    if light.thing_index != usize::MAX {
        return true;
    }
    if caster.has_prelit_surface_state {
        return false;
    }
    light.sector_index == caster.sector_index
}

#[cfg(test)]
pub(crate) fn retain_and_order_shadow_lights<T>(
    ranked_lights: &mut Vec<(f32, T)>,
    max_lights: usize,
    light_type: impl Fn(&(f32, T)) -> u32,
) {
    retain_and_order_shadow_lights_with_global(ranked_lights, None, max_lights, light_type);
}

pub(crate) fn retain_and_order_shadow_lights_with_global<T>(
    ranked_lights: &mut Vec<(f32, T)>,
    global_light: Option<(f32, T)>,
    max_lights: usize,
    light_type: impl Fn(&(f32, T)) -> u32,
) {
    let max_lights = max_lights.min(MAX_THING_LIGHTS);
    if max_lights == 0 {
        ranked_lights.clear();
        return;
    }

    // The light collector maintains a bounded set by replacing its weakest
    // member, so the retained set is the maxThingLights strongest candidates.
    ranked_lights.sort_by(|left, right| right.0.total_cmp(&left.0));
    ranked_lights.truncate(max_lights);

    // The sector-global candidate is evaluated after the bounded local-light
    // loops. It is appended only while count < maxThingLights. When the local
    // set is already full, the global candidate goes to the spare slot at
    // index=count but count is deliberately not incremented; the following
    // sort/submit therefore ignores it. Do not let a strong sector-global
    // light displace an already retained local light.
    if ranked_lights.len() < max_lights
        && let Some(global_light) = global_light
    {
        ranked_lights.push(global_light);
    }

    // Shadows are cast strongest-first, so the brightest lights fill the
    // maxThingShadows slots; directional (type 2) lights always come after
    // every other type, strongest-first among themselves.
    ranked_lights.sort_by(|left, right| {
        let left_directional = light_type(left) == 2;
        let right_directional = light_type(right) == 2;
        left_directional
            .cmp(&right_directional)
            .then_with(|| right.0.total_cmp(&left.0))
    });
}

pub fn translate_world_shadow_casters_and_reselect_sources_batch(
    topology: &[crate::RenderLevelSectorTopologyPlan],
    casters: &mut [WorldShadowCasterUpload],
    sources: &mut Vec<WorldShadowSourceUpload>,
    lights: &[WorldDynamicLightUpload],
    shadow_global_light: Option<WorldDynamicLightUpload>,
    light_styles: &crate::LightStyleRuntime,
    updates: &[(usize, glam::Vec3)],
    force_reselect: bool,
    max_lights: usize,
    max_sources: usize,
) -> bool {
    let mut changed_things = BTreeSet::new();
    for (thing_index, delta) in updates.iter().copied() {
        if !delta.is_finite() {
            continue;
        }
        for caster in casters.iter_mut() {
            if caster.thing_index != thing_index {
                continue;
            }
            let position = glam::Vec3::from_array(caster.position) + delta;
            if !position.is_finite() {
                continue;
            }
            caster.position = position.to_array();
            caster.sector_index =
                crate::containing_sector_index(topology, caster.position, caster.sector_index);
            caster.uses_sector_global_light = !caster.has_prelit_surface_state
                && crate::sector_uses_global_light(topology, caster.sector_index);
            changed_things.insert(thing_index);
        }
    }
    if changed_things.is_empty() && !force_reselect {
        return false;
    }

    if force_reselect {
        sources.clear();
        for caster_upload in casters.iter().copied() {
            append_uploaded_rough_shadow_sources(
                sources,
                caster_upload,
                lights,
                shadow_global_light,
                light_styles,
                max_lights,
                max_sources,
            );
        }
    } else {
        // Normal movement changes only the moved caster. Do not rerank lights for every actor
        // in the scene; that made a single walking player trigger a global shadow rebuild.
        for thing_index in changed_things {
            let replacement = casters
                .iter()
                .copied()
                .find(|caster| caster.thing_index == thing_index)
                .map(|caster| {
                    let mut replacement = Vec::new();
                    append_uploaded_rough_shadow_sources(
                        &mut replacement,
                        caster,
                        lights,
                        shadow_global_light,
                        light_styles,
                        max_lights,
                        max_sources,
                    );
                    replacement
                })
                .unwrap_or_default();
            replace_world_shadow_sources_for_thing(sources, thing_index, replacement);
        }
    }
    true
}

pub(crate) fn append_uploaded_rough_shadow_sources(
    out: &mut Vec<WorldShadowSourceUpload>,
    caster_upload: WorldShadowCasterUpload,
    lights: &[WorldDynamicLightUpload],
    shadow_global_light: Option<WorldDynamicLightUpload>,
    light_styles: &crate::LightStyleRuntime,
    max_lights: usize,
    max_sources: usize,
) {
    let Some(base) = world_shadow_caster_from_upload(caster_upload) else {
        return;
    };
    out.extend(
        rough_shadow_casters_for_uploaded_lights(
            base,
            lights,
            shadow_global_light,
            light_styles,
            max_lights,
            max_sources,
        )
        .into_iter()
        .map(|caster| WorldShadowSourceUpload {
            thing_guid: caster.thing_guid,
            thing_index: caster.thing_index,
            runtime: world_shadowblob_runtime_from_caster(caster),
        }),
    );
}

pub(crate) fn replace_world_shadow_sources_for_thing(
    sources: &mut Vec<WorldShadowSourceUpload>,
    thing_index: usize,
    replacement: Vec<WorldShadowSourceUpload>,
) {
    let first = sources
        .iter()
        .position(|source| source.thing_index == thing_index);
    let Some(first) = first else {
        sources.extend(replacement);
        return;
    };
    let mut end = first;
    while end < sources.len() && sources[end].thing_index == thing_index {
        end += 1;
    }
    sources.splice(first..end, replacement);
}

pub fn reselect_world_shadow_sources_for_light_styles(
    casters: &[WorldShadowCasterUpload],
    sources: &mut Vec<WorldShadowSourceUpload>,
    lights: &[WorldDynamicLightUpload],
    shadow_global_light: Option<WorldDynamicLightUpload>,
    light_styles: &crate::LightStyleRuntime,
    max_lights: usize,
    max_sources: usize,
) -> BTreeSet<usize> {
    let mut changed = BTreeSet::new();
    for caster in casters.iter().copied() {
        let thing_index = caster.thing_index;
        let mut replacement = Vec::new();
        append_uploaded_rough_shadow_sources(
            &mut replacement,
            caster,
            lights,
            shadow_global_light,
            light_styles,
            max_lights,
            max_sources,
        );
        let current = sources
            .iter()
            .copied()
            .filter(|source| source.thing_index == thing_index)
            .collect::<Vec<_>>();
        if current == replacement {
            continue;
        }
        replace_world_shadow_sources_for_thing(sources, thing_index, replacement);
        changed.insert(thing_index);
    }
    changed
}

#[cfg(test)]
pub(crate) fn translate_world_shadow_casters_and_reselect_sources(
    casters: &mut [WorldShadowCasterUpload],
    sources: &mut Vec<WorldShadowSourceUpload>,
    lights: &[WorldDynamicLightUpload],
    shadow_global_light: Option<WorldDynamicLightUpload>,
    light_styles: &crate::LightStyleRuntime,
    thing_index: usize,
    delta: glam::Vec3,
    max_lights: usize,
    max_sources: usize,
) -> bool {
    translate_world_shadow_casters_and_reselect_sources_batch(
        &[],
        casters,
        sources,
        lights,
        shadow_global_light,
        light_styles,
        &[(thing_index, delta)],
        false,
        max_lights,
        max_sources,
    )
}

pub(crate) fn synthetic_rough_shadow_source(caster: WorldShadowCaster) -> RoughShadowSource {
    let thing_origin = caster.position - glam::Vec3::Z * 4.0;
    let anchor = glam::Vec3::new(-50.0, 50.0, 100.0);
    let position = adjusted_point_shadow_position(caster, thing_origin + anchor)
        .unwrap_or(thing_origin + anchor);
    RoughShadowSource::Point {
        position,
        anchor,
        relative: true,
        radius: 350.0,
        alpha: point_rough_shadow_alpha(caster, position, 350.0).unwrap_or(0.0),
    }
}

pub(crate) fn adjusted_point_shadow_position(
    caster: WorldShadowCaster,
    mut light_position: glam::Vec3,
) -> Option<glam::Vec3> {
    if !light_position.is_finite() {
        return None;
    }
    let thing_origin = caster.position - glam::Vec3::Z * 4.0;
    let top_extent = if caster.collide_type == 2 {
        caster.collide_height
    } else {
        caster.collide_radius
    };
    light_position.z = light_position.z.max(thing_origin.z + top_extent.max(0.0));
    Some(light_position)
}

pub(crate) fn point_rough_shadow_alpha(
    caster: WorldShadowCaster,
    light_position: glam::Vec3,
    light_radius: f32,
) -> Option<f32> {
    if !light_radius.is_finite() || light_radius <= 0.0 {
        return None;
    }
    let thing_origin = caster.position - glam::Vec3::Z * 4.0;
    let distance = thing_origin.distance(light_position);
    if !distance.is_finite() {
        return None;
    }
    let subtract_radius = if caster.collide_type == 0 {
        0.0
    } else {
        caster.collide_radius.max(0.0)
    };
    let fade = 1.0 - ((distance - subtract_radius) / light_radius).clamp(0.0, 1.0);
    let raw_alpha = fade * 255.0;
    (raw_alpha >= 2.0).then_some(fade)
}

pub(crate) fn rough_shadow_source_alpha(source: RoughShadowSource) -> f32 {
    match source {
        RoughShadowSource::Point { alpha, .. } | RoughShadowSource::Directional { alpha, .. } => {
            alpha
        }
    }
}

pub(crate) fn rough_shadow_frame(
    caster: WorldShadowCaster,
) -> Option<(glam::Vec3, glam::Vec3, glam::Vec3, glam::Vec3)> {
    let thing_origin = caster.position - glam::Vec3::Z * 4.0;
    let origin = match caster.source {
        RoughShadowSource::Point { position, .. } => position,
        RoughShadowSource::Directional { direction, .. } => {
            thing_origin - direction.try_normalize()? * 32.0
        }
    };
    let forward = (thing_origin - origin).try_normalize()?;
    let mut right = glam::Vec3::new(forward.y, -forward.x, 0.0);
    right = right.try_normalize().unwrap_or(glam::Vec3::X);
    let up = right.cross(forward).try_normalize()?;
    Some((origin, forward, right, up))
}

pub(crate) fn project_point_along_shadow_forward(
    point: glam::Vec3,
    forward: glam::Vec3,
    plane_anchor: glam::Vec3,
    plane_normal: glam::Vec3,
) -> Option<glam::Vec3> {
    let plane_offset = (point - plane_anchor).dot(plane_normal);
    let plane_dot = forward.dot(plane_normal);
    if plane_dot.abs() <= 1e-5 {
        return None;
    }
    let projection_distance = -plane_offset / plane_dot;
    if !projection_distance.is_finite()
        || projection_distance < 0.0
        || projection_distance > 10_000.0
    {
        return None;
    }
    Some(point + forward * projection_distance)
}

pub(crate) fn rough_shadow_projected_quad(
    caster: WorldShadowCaster,
    plane_anchor: glam::Vec3,
    plane_normal: glam::Vec3,
) -> Option<[glam::Vec3; 4]> {
    let (origin, forward, right, up) = rough_shadow_frame(caster)?;
    let half_width = shadow_half_width(&caster)?;
    let extent = shadow_receiver_extent(&caster)?;
    let bottom = -8.0;
    let top = extent - 8.0;
    let local = [
        (-half_width, bottom),
        (half_width, bottom),
        (half_width, top),
        (-half_width, top),
    ];
    let mut projected = [glam::Vec3::ZERO; 4];
    for (index, (side, vertical)) in local.into_iter().enumerate() {
        let corner = origin + right * side + up * vertical;
        projected[index] =
            project_point_along_shadow_forward(corner, forward, plane_anchor, plane_normal)?;
    }
    Some(projected)
}

pub(crate) fn projected_shadow_dual_basis(
    quad: [glam::Vec3; 4],
) -> Option<(glam::Vec3, glam::Vec3, glam::Vec3, f32)> {
    let center = (quad[0] + quad[2]) * 0.5;
    let half_u = (quad[1] - quad[0]) * 0.5;
    let half_v = (quad[3] - quad[0]) * 0.5;
    let a = half_u.dot(half_u);
    let b = half_u.dot(half_v);
    let c = half_v.dot(half_v);
    let det = a * c - b * b;
    if !det.is_finite() || det.abs() <= 1e-6 {
        return None;
    }
    let dual_u = (half_u * c - half_v * b) / det;
    let dual_v = (half_v * a - half_u * b) / det;
    let radius = quad
        .iter()
        .map(|point| point.distance(center))
        .fold(0.0f32, f32::max);
    (radius.is_finite() && radius > 0.0).then_some((center, dual_u, dual_v, radius))
}

pub(crate) fn build_silhouette_shadow_uploads(
    sky: &Option<ModelUploadDrawable>,
    drawables: &[ModelUploadDrawable],
    plan: &crate::RenderScenePlan,
    shadow_caster_bases: &[WorldShadowCaster],
    model_lights: &[WorldDynamicLightUpload],
    shadow_global_light: Option<WorldDynamicLightUpload>,
) -> (
    Vec<ModelUploadVertex>,
    Vec<u32>,
    Vec<SilhouetteShadowUpload>,
) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut shadows = Vec::new();
    if plan.visual.shadow_mode != 3 {
        return (vertices, indices, shadows);
    }
    let mut source_vertex_base = sky
        .as_ref()
        .map_or(0u32, |drawable| drawable.vertices.len() as u32);
    let mut source_first_index = sky
        .as_ref()
        .map_or(0u32, |drawable| drawable.indices.len() as u32);

    let mut sources = Vec::with_capacity(drawables.len());
    for drawable in drawables {
        sources.push((
            drawable,
            SilhouetteShadowSourceRangeUpload {
                vertex_base: source_vertex_base,
                vertex_count: drawable.vertices.len() as u32,
                first_index: source_first_index,
                index_count: drawable.indices.len() as u32,
                two_sided: false,
                shadow_indices: None,
            },
        ));
        source_vertex_base = source_vertex_base.saturating_add(drawable.vertices.len() as u32);
        source_first_index = source_first_index.saturating_add(drawable.indices.len() as u32);
    }

    let mut processed = BTreeSet::new();
    for (source_index, (drawable, _)) in sources.iter().enumerate() {
        if !drawable.casts_shadow || !drawable.casts_full_shadow {
            continue;
        }
        let owner = (drawable.thing_index, drawable.thing_guid);
        if !processed.insert(owner) {
            continue;
        }
        let caster = shadow_caster_bases
            .iter()
            .copied()
            .find(|caster| caster.thing_index == drawable.thing_index);
        let mut parts = vec![sources[source_index].clone()];
        // Mode-3 renders the primary model plus up to four attached render-model
        // slots into the same 128x128 target. Equipment drawables already retain
        // the same thing identity as their actor, so preserve that ownership
        // instead of allocating a second full-shadow source slot for each
        // attachment.
        parts.extend(
            sources
                .iter()
                .enumerate()
                .filter(|(index, (candidate, _))| {
                    *index != source_index
                        && candidate.thing_index == drawable.thing_index
                        && candidate.thing_guid == drawable.thing_guid
                })
                .take(4)
                .map(|(_, part)| part.clone()),
        );

        let first_shadow = shadows.len();
        for source in
            silhouette_shadow_sources_for_drawable(plan, caster, model_lights, shadow_global_light)
        {
            if let Some(shadow) = append_silhouette_shadow_for_drawables(
                drawable,
                &parts,
                source,
                plan.visual.shadow_detail,
                &mut vertices,
                &mut indices,
            ) {
                shadows.push(shadow);
            }
        }
        let created = shadows.len().saturating_sub(first_shadow);
        if created != 0 {
            let template = shadows[first_shadow].clone();
            let max_slots = plan.visual.max_thing_shadows as usize;
            for _ in created..max_slots {
                let mut placeholder = template.clone();
                placeholder.source_alpha = 0.0;
                placeholder.alpha = 0.0;
                shadows.push(placeholder);
            }
        }
    }

    apply_full_shadow_alpha_budget(&mut shadows);
    (vertices, indices, shadows)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RuntimeSilhouetteShadowSource {
    pub direction: [f32; 3],
    pub position: [f32; 3],
    pub is_point: bool,
    pub position_relative: bool,
    pub alpha: f32,
}

pub fn runtime_silhouette_shadow_source(
    source: WorldShadowSourceUpload,
) -> Option<RuntimeSilhouetteShadowSource> {
    let runtime = source.runtime;
    match runtime.source_kind {
        0 | 1 => {
            let caster_position = glam::Vec3::from_array(runtime.caster_position);
            let thing_origin = caster_position - glam::Vec3::Z * 4.0;
            let anchor = glam::Vec3::from_array(runtime.source_anchor);
            let mut position = if runtime.source_kind == 1 {
                thing_origin + anchor
            } else {
                anchor
            };
            let top_extent = if runtime.collide_type == 2 {
                runtime.collide_height
            } else {
                runtime.collide_radius
            };
            position.z = position.z.max(thing_origin.z + top_extent.max(0.0));
            // The shadow is cast along the line from the light to the thing's feet.
            let direction = (thing_origin - position).try_normalize()?;
            Some(RuntimeSilhouetteShadowSource {
                direction: direction.to_array(),
                position: position.to_array(),
                is_point: true,
                position_relative: runtime.source_kind == 1,
                alpha: runtime.source_alpha / 3.0,
            })
        }
        2 => Some(RuntimeSilhouetteShadowSource {
            direction: glam::Vec3::from_array(runtime.source_anchor)
                .try_normalize()?
                .to_array(),
            position: [0.0; 3],
            is_point: false,
            position_relative: false,
            alpha: runtime.source_alpha / 3.0,
        }),
        _ => None,
    }
}

pub(crate) fn silhouette_shadow_sources_for_drawable(
    plan: &crate::RenderScenePlan,
    caster: Option<WorldShadowCaster>,
    model_lights: &[WorldDynamicLightUpload],
    shadow_global_light: Option<WorldDynamicLightUpload>,
) -> Vec<SilhouetteShadowSource> {
    let Some(base) = caster else {
        return Vec::new();
    };
    let max_sources = plan.visual.max_thing_shadows as usize;
    if max_sources == 0 {
        return Vec::new();
    }
    let styles = crate::LightStyleRuntime::default();
    let mask_frame = silhouette_shadow_mask_frame(base);
    rough_shadow_casters_for_uploaded_lights(
        base,
        model_lights,
        shadow_global_light,
        &styles,
        plan.visual.max_thing_lights as usize,
        max_sources,
    )
    .into_iter()
    .filter_map(|caster| match caster.source {
        RoughShadowSource::Point {
            position,
            relative,
            alpha,
            ..
        } => Some(SilhouetteShadowSource {
            direction: (caster.position - glam::Vec3::Z * 4.0 - position).try_normalize()?,
            position: Some(position),
            position_relative: relative,
            max_distance: plan.visual.shadow_max_distance,
            alpha: alpha / 3.0,
            mask_frame,
        }),
        RoughShadowSource::Directional { direction, alpha } => Some(SilhouetteShadowSource {
            direction: direction.try_normalize()?,
            position: None,
            position_relative: false,
            max_distance: plan.visual.shadow_max_distance,
            alpha: alpha / 3.0,
            mask_frame,
        }),
    })
    .collect()
}

pub fn shadow_projection_basis(
    direction: glam::Vec3,
) -> Option<(glam::Vec3, glam::Vec3, glam::Vec3)> {
    let direction = direction.try_normalize()?;
    let reference = if direction.z.abs() < 0.95 {
        glam::Vec3::Z
    } else {
        glam::Vec3::X
    };
    let u_axis = reference.cross(direction).try_normalize()?;
    let v_axis = direction.cross(u_axis).try_normalize()?;
    Some((direction, u_axis, v_axis))
}

pub(crate) fn project_shadow_point_to_light_plane(
    point: glam::Vec3,
    plane_center: glam::Vec3,
    direction: glam::Vec3,
    u_axis: glam::Vec3,
    v_axis: glam::Vec3,
    source: Option<glam::Vec3>,
) -> Option<glam::Vec2> {
    let projected = if let Some(source) = source {
        let ray = point - source;
        let denom = ray.dot(direction);
        if denom.abs() <= 0.00001 {
            return None;
        }
        let t = (plane_center - source).dot(direction) / denom;
        if !t.is_finite() || t <= 0.0 {
            return None;
        }
        source + ray * t
    } else {
        point - direction * (point - plane_center).dot(direction)
    };
    let delta = projected - plane_center;
    Some(glam::Vec2::new(delta.dot(u_axis), delta.dot(v_axis)))
}

pub(crate) fn append_silhouette_shadow_for_drawables(
    drawable: &ModelUploadDrawable,
    parts: &[(&ModelUploadDrawable, SilhouetteShadowSourceRangeUpload)],
    source: SilhouetteShadowSource,
    shadow_detail: f32,
    vertices: &mut Vec<ModelUploadVertex>,
    indices: &mut Vec<u32>,
) -> Option<SilhouetteShadowUpload> {
    let (min, max) = model_drawable_bounds(drawable)?;
    let model_center = (min + max) * 0.5;
    let (direction, u_axis, v_axis) = shadow_projection_basis(source.direction)?;
    let total_vertices = parts
        .iter()
        .map(|(part, _)| part.vertices.len())
        .sum::<usize>();
    let mut projected_parts = Vec::with_capacity(parts.len());
    let mut projected_all = Vec::with_capacity(total_vertices);
    let mut projected_min = glam::Vec2::splat(f32::INFINITY);
    let mut projected_max = glam::Vec2::splat(f32::NEG_INFINITY);
    let game_frame = source.mask_frame.map(|frame| {
        (
            frame.origin + v_axis * frame.center_v_offset,
            frame.half_extents,
        )
    });
    let projection_plane_center = game_frame.map_or(model_center, |(center, _)| center);
    for (part, _) in parts {
        let mut projected = Vec::with_capacity(part.vertices.len());
        for vertex in &part.vertices {
            let position = glam::Vec3::from_array(vertex.position);
            let point = project_shadow_point_to_light_plane(
                position,
                projection_plane_center,
                direction,
                u_axis,
                v_axis,
                source.position,
            )?;
            projected_min = projected_min.min(point);
            projected_max = projected_max.max(point);
            projected.push(point);
            projected_all.push(point);
        }
        projected_parts.push(projected);
    }
    if projected_all.len() < 3 || !projected_min.is_finite() || !projected_max.is_finite() {
        return None;
    }

    let (projection_center, projection_half_extents, local_center) =
        if let Some((center, half_extents)) = game_frame {
            (center, half_extents, glam::Vec2::ZERO)
        } else {
            let extent = projected_max - projected_min;
            let pad = (extent.x.max(extent.y) * 0.035).max(SILHOUETTE_SHADOW_MASK_PADDING);
            let half_extents = glam::Vec2::splat((extent.x.max(extent.y) * 0.5 + pad).max(1.0));
            let local_center = (projected_min + projected_max) * 0.5;
            (
                model_center + u_axis * local_center.x + v_axis * local_center.y,
                half_extents,
                local_center,
            )
        };
    let projection_radius = projection_half_extents.max_element().max(1.0);
    for projected in &mut projected_parts {
        for point in projected {
            *point -= local_center;
        }
    }
    for point in &mut projected_all {
        *point -= local_center;
    }

    let first_index = indices.len() as u32;
    let first_vertex = vertices.len() as u32;
    append_rasterized_silhouette_shadow_parts(
        parts,
        &projected_parts,
        projection_center,
        projection_half_extents,
        u_axis,
        v_axis,
        source.alpha,
        shadow_detail,
        vertices,
        indices,
    );
    if indices.len() as u32 == first_index {
        append_convex_silhouette_shadow(
            projected_all,
            projection_center,
            u_axis,
            v_axis,
            source.alpha,
            vertices,
            indices,
        );
    }
    if indices.len() as u32 == first_index {
        return None;
    }

    let source_ranges = parts
        .iter()
        .flat_map(|(part, range)| {
            if part.batches.is_empty() {
                return vec![range.clone()];
            }
            part.batches
                .iter()
                .map(|batch| SilhouetteShadowSourceRangeUpload {
                    vertex_base: range.vertex_base,
                    vertex_count: range.vertex_count,
                    first_index: range.first_index.saturating_add(batch.first_index),
                    index_count: batch.index_count,
                    two_sided: batch.two_sided,
                    shadow_indices: shadow_lod_indices(part, batch, shadow_detail),
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let primary_range = parts
        .first()
        .map_or_else(SilhouetteShadowSourceRangeUpload::default, |(_, range)| {
            range.clone()
        });
    Some(SilhouetteShadowUpload {
        thing_guid: drawable.thing_guid,
        thing_index: drawable.thing_index,
        first_vertex,
        vertex_count: vertices.len() as u32 - first_vertex,
        first_index,
        index_count: indices.len() as u32 - first_index,
        base_vertex: 0,
        source_vertex_base: primary_range.vertex_base,
        source_vertex_count: primary_range.vertex_count,
        source_first_index: primary_range.first_index,
        source_index_count: primary_range.index_count,
        source_ranges,
        direction_xy: [direction.x, direction.y],
        projection_direction: direction.to_array(),
        projection_u_axis: u_axis.to_array(),
        projection_v_axis: v_axis.to_array(),
        projection_source: source.position.unwrap_or(glam::Vec3::ZERO).to_array(),
        projection_is_point: source.position.is_some(),
        projection_source_relative: source.position_relative,
        projection_max_distance: source.max_distance,
        bounds_min: min.to_array(),
        bounds_max: max.to_array(),
        center: model_center.to_array(),
        radius: (max - min).length() * 0.5,
        projection_center: projection_center.to_array(),
        projection_radius,
        projection_half_extents: projection_half_extents.to_array(),
        receiver_center: source
            .mask_frame
            .map_or(model_center, |frame| frame.origin + glam::Vec3::Z * 4.0)
            .to_array(),
        receiver_extent: source
            .mask_frame
            .map_or(0.0, |frame| frame.collision_extent),
        source_alpha: (source.alpha * 3.0).clamp(0.0, 1.0),
        alpha: source.alpha,
    })
}

pub fn apply_full_shadow_alpha_budget(shadows: &mut [SilhouetteShadowUpload]) -> Vec<usize> {
    // One shadow alpha accumulator is cleared before the visible-thing shadow
    // loop. Every successfully selected mode-3 shadow contributes its raw
    // (pre-/3) alpha. Directional lights (light type 2) use 150 - accumulator
    // instead of their own distance fade; point lights keep their source fade
    // but still consume the budget.
    const DIRECTIONAL_BUDGET: f32 = 150.0 / 255.0;
    let mut accumulated = 0.0f32;
    let mut current_thing = None;
    let mut changed = Vec::new();

    for (index, shadow) in shadows.iter_mut().enumerate() {
        // The accumulator is reset before each thing's shadows, so one actor's lights never
        // eat into another actor's directional shadow.
        let thing = (shadow.thing_index, shadow.thing_guid);
        if current_thing != Some(thing) {
            current_thing = Some(thing);
            accumulated = 0.0;
        }
        let source_alpha = shadow.source_alpha.clamp(0.0, 1.0);
        let next_alpha = if source_alpha <= 0.0 {
            0.0
        } else if shadow.projection_is_point {
            accumulated += source_alpha;
            source_alpha / 3.0
        } else {
            let raw_alpha = (DIRECTIONAL_BUDGET - accumulated).clamp(0.0, 1.0);
            if raw_alpha > 0.0 {
                accumulated += raw_alpha;
            }
            raw_alpha / 3.0
        };
        if shadow.alpha != next_alpha {
            shadow.alpha = next_alpha;
            changed.push(index);
        }
    }

    changed
}

pub(crate) fn append_rasterized_silhouette_shadow_parts(
    parts: &[(&ModelUploadDrawable, SilhouetteShadowSourceRangeUpload)],
    projected_parts: &[Vec<glam::Vec2>],
    projection_center: glam::Vec3,
    projection_half_extents: glam::Vec2,
    u_axis: glam::Vec3,
    v_axis: glam::Vec3,
    alpha: f32,
    shadow_detail: f32,
    vertices: &mut Vec<ModelUploadVertex>,
    indices: &mut Vec<u32>,
) {
    if !projection_center.is_finite()
        || !projection_half_extents.is_finite()
        || projection_half_extents.min_element() <= 0.001
    {
        return;
    }
    let projected_min = -projection_half_extents;
    let extent = projection_half_extents * 2.0;

    let mut mask = vec![0u8; SILHOUETTE_SHADOW_MASK_SIZE * SILHOUETTE_SHADOW_MASK_SIZE];
    let scale = glam::Vec2::new(
        SILHOUETTE_SHADOW_MASK_SIZE as f32 / extent.x,
        SILHOUETTE_SHADOW_MASK_SIZE as f32 / extent.y,
    );
    for ((drawable, _), projected) in parts.iter().zip(projected_parts) {
        if drawable.batches.is_empty() {
            for triangle in drawable.indices.chunks_exact(3) {
                let Some(a) = projected.get(triangle[0] as usize).copied() else {
                    continue;
                };
                let Some(b) = projected.get(triangle[1] as usize).copied() else {
                    continue;
                };
                let Some(c) = projected.get(triangle[2] as usize).copied() else {
                    continue;
                };
                rasterize_silhouette_triangle(a, b, c, projected_min, scale, &mut mask);
            }
            continue;
        }
        for batch in &drawable.batches {
            let start = batch.first_index as usize;
            let end = start
                .saturating_add(batch.index_count as usize)
                .min(drawable.indices.len());
            let raw_indices = drawable.indices.get(start..end).unwrap_or_default();
            let shadow_indices = shadow_lod_indices(drawable, batch, shadow_detail);
            let batch_indices = shadow_indices.as_deref().unwrap_or(raw_indices);
            for triangle in batch_indices.chunks_exact(3) {
                let Some(a) = projected.get(triangle[0] as usize).copied() else {
                    continue;
                };
                let Some(b) = projected.get(triangle[1] as usize).copied() else {
                    continue;
                };
                let Some(c) = projected.get(triangle[2] as usize).copied() else {
                    continue;
                };
                if full_shadow_triangle_visible(batch.two_sided, a, b, c) {
                    rasterize_silhouette_triangle(a, b, c, projected_min, scale, &mut mask);
                }
            }
        }
    }

    let mut emitted_spans = 0usize;
    for y in 0..SILHOUETTE_SHADOW_MASK_SIZE {
        let row = &mask[y * SILHOUETTE_SHADOW_MASK_SIZE..(y + 1) * SILHOUETTE_SHADOW_MASK_SIZE];
        let mut x = 0usize;
        while x < row.len() {
            while x < row.len() && row[x] == 0 {
                x += 1;
            }
            if x == row.len() {
                break;
            }
            let start_x = x;
            while x < row.len() && row[x] != 0 {
                x += 1;
            }
            append_silhouette_shadow_span(
                start_x,
                x,
                y,
                projected_min,
                extent,
                projection_center,
                u_axis,
                v_axis,
                alpha,
                vertices,
                indices,
            );
            emitted_spans += 1;
            if emitted_spans >= MAX_SILHOUETTE_SHADOW_SPANS {
                return;
            }
        }
    }
}

pub(crate) fn shadow_lod_indices(
    drawable: &ModelUploadDrawable,
    batch: &ModelUploadBatch,
    shadow_detail: f32,
) -> Option<Vec<u32>> {
    let start = batch.first_index as usize;
    let end = start
        .saturating_add(batch.index_count as usize)
        .min(drawable.indices.len());
    let Some(source_indices) = drawable.indices.get(start..end) else {
        return Some(Vec::new());
    };
    if batch.lod_collapse_indices.len() < batch.vertex_count as usize
        || batch.min_vertex_count >= batch.vertex_count
        || !shadow_detail.is_finite()
        || shadow_detail >= 1.0
    {
        return None;
    }

    let delta = batch.vertex_count.saturating_sub(batch.min_vertex_count);
    let target_vertex_count = batch
        .min_vertex_count
        .saturating_add(((delta as f32) * shadow_detail.max(0.0)).trunc() as u32)
        .min(batch.vertex_count);
    if target_vertex_count >= batch.vertex_count {
        return None;
    }

    let mut collapsed = Vec::with_capacity(source_indices.len());
    for triangle in source_indices.chunks_exact(3) {
        let mut remapped = [0u32; 3];
        let mut valid = true;
        for (slot, &index) in triangle.iter().enumerate() {
            let Some(mut local) = index.checked_sub(batch.first_vertex) else {
                valid = false;
                break;
            };
            let mut guard = 0usize;
            while local >= target_vertex_count {
                let Some(&next) = batch.lod_collapse_indices.get(local as usize) else {
                    valid = false;
                    break;
                };
                local = u32::from(next);
                guard += 1;
                if guard > batch.lod_collapse_indices.len() {
                    valid = false;
                    break;
                }
            }
            if !valid {
                break;
            }
            remapped[slot] = batch.first_vertex.saturating_add(local);
        }
        if !valid {
            break;
        }
        if remapped[0] == remapped[1] || remapped[1] == remapped[2] || remapped[2] == remapped[0] {
            break;
        }
        collapsed.extend_from_slice(&remapped);
    }
    Some(collapsed)
}

pub fn full_shadow_triangle_visible(
    two_sided: bool,
    a: glam::Vec2,
    b: glam::Vec2,
    c: glam::Vec2,
) -> bool {
    if two_sided {
        return true;
    }
    let ab = b - a;
    let ac = c - a;
    let cross = ab.x * ac.y - ab.y * ac.x;
    cross.is_finite() && cross > 0.0
}

pub(crate) fn rasterize_silhouette_triangle(
    a: glam::Vec2,
    b: glam::Vec2,
    c: glam::Vec2,
    projected_min: glam::Vec2,
    scale: glam::Vec2,
    mask: &mut [u8],
) {
    #[derive(Clone, Copy)]
    struct Edge {
        first_y: i32,
        end_y: i32,
        x_fixed: i64,
        step_fixed: i64,
    }

    fn game_edge(mut a: glam::Vec2, mut b: glam::Vec2) -> Option<Edge> {
        if b.y < a.y {
            std::mem::swap(&mut a, &mut b);
        }
        let first_y = a.y.ceil() as i32;
        let end_y = b.y.ceil() as i32;
        let rows = end_y.saturating_sub(first_y);
        if rows <= 0 {
            return None;
        }

        const FIXED_SCALE: f32 = 65_536.0;
        if rows < 2 {
            return Some(Edge {
                first_y,
                end_y,
                x_fixed: (a.x * FIXED_SCALE).floor() as i64,
                step_fixed: 0,
            });
        }

        let slope = (b.x - a.x) / (b.y - a.y);
        if !slope.is_finite() {
            return None;
        }
        let x_at_first_y = a.x + (first_y as f32 - a.y) * slope;
        Some(Edge {
            first_y,
            end_y,
            x_fixed: (x_at_first_y * FIXED_SCALE).floor() as i64,
            step_fixed: (slope * FIXED_SCALE).floor() as i64,
        })
    }

    fn fixed_ceil(value: i64) -> i64 {
        let integer = value >> 16;
        if value & 0xffff != 0 {
            integer + 1
        } else {
            integer
        }
    }

    if !a.is_finite() || !b.is_finite() || !c.is_finite() {
        return;
    }
    let pa = (a - projected_min) * scale;
    let pb = (b - projected_min) * scale;
    let pc = (c - projected_min) * scale;
    let area = cross_2d(pb - pa, pc - pa);
    if area.abs() <= 0.0001 {
        return;
    }

    // Polygon mask rasterization starts each edge at ceil(y), floors X and
    // dX/dY to 16.16 fixed point, then fills [ceil(left_x), ceil(right_x)).
    let mut edges = [game_edge(pa, pb), game_edge(pb, pc), game_edge(pc, pa)];
    let min_y = edges
        .iter()
        .flatten()
        .map(|edge| edge.first_y)
        .min()
        .unwrap_or(0);
    let max_y = edges
        .iter()
        .flatten()
        .map(|edge| edge.end_y)
        .max()
        .unwrap_or(0);
    for y in min_y.max(0)..max_y.min(SILHOUETTE_SHADOW_MASK_SIZE as i32) {
        let mut intersections = [0i64; 3];
        let mut count = 0usize;
        for edge in edges.iter_mut().flatten() {
            if y < edge.first_y || y >= edge.end_y {
                continue;
            }
            let skipped_rows = y.saturating_sub(edge.first_y) as i64;
            intersections[count] = edge.x_fixed + edge.step_fixed * skipped_rows;
            count += 1;
        }
        if count < 2 {
            continue;
        }
        let mut left = intersections[0].min(intersections[1]);
        let mut right = intersections[0].max(intersections[1]);
        if count == 3 {
            left = left.min(intersections[2]);
            right = right.max(intersections[2]);
        }
        let start_x = fixed_ceil(left).max(0);
        let end_x = fixed_ceil(right).min(SILHOUETTE_SHADOW_MASK_SIZE as i64);
        if end_x <= start_x {
            continue;
        }
        let row = y as usize * SILHOUETTE_SHADOW_MASK_SIZE;
        for x in start_x..end_x {
            mask[row + x as usize] = 255;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn append_silhouette_shadow_span(
    start_x: usize,
    end_x: usize,
    y: usize,
    projected_min: glam::Vec2,
    extent: glam::Vec2,
    projection_center: glam::Vec3,
    u_axis: glam::Vec3,
    v_axis: glam::Vec3,
    alpha: f32,
    vertices: &mut Vec<ModelUploadVertex>,
    indices: &mut Vec<u32>,
) {
    let inv_size = 1.0 / SILHOUETTE_SHADOW_MASK_SIZE as f32;
    let x0 = projected_min.x + extent.x * start_x as f32 * inv_size;
    let x1 = projected_min.x + extent.x * end_x as f32 * inv_size;
    let y0 = projected_min.y + extent.y * y as f32 * inv_size;
    let y1 = projected_min.y + extent.y * (y + 1) as f32 * inv_size;
    append_silhouette_shadow_quad(
        [
            glam::Vec2::new(x0, y0),
            glam::Vec2::new(x1, y0),
            glam::Vec2::new(x1, y1),
            glam::Vec2::new(x0, y1),
        ],
        projection_center,
        u_axis,
        v_axis,
        alpha,
        vertices,
        indices,
    );
}

pub(crate) fn append_convex_silhouette_shadow(
    projected: Vec<glam::Vec2>,
    projection_center: glam::Vec3,
    u_axis: glam::Vec3,
    v_axis: glam::Vec3,
    alpha: f32,
    vertices: &mut Vec<ModelUploadVertex>,
    indices: &mut Vec<u32>,
) {
    let hull = convex_hull_2d(projected);
    if hull.len() < 3 {
        return;
    }

    let first_vertex = vertices.len() as u32;
    for (local_index, point) in hull.iter().enumerate() {
        let position = projection_center + u_axis * point.x + v_axis * point.y;
        let normal = u_axis
            .cross(v_axis)
            .try_normalize()
            .unwrap_or(glam::Vec3::Z);
        vertices.push(ModelUploadVertex {
            position: position.to_array(),
            normal: normal.to_array(),
            uv: [0.0, 0.0],
            local_vertex_index: local_index as u32,
            color_rgba: [0.0, 0.0, 0.0, alpha],
            ..ModelUploadVertex::default()
        });
    }
    for index in 1..hull.len() - 1 {
        indices.push(first_vertex);
        indices.push(first_vertex + index as u32);
        indices.push(first_vertex + index as u32 + 1);
    }
}

pub(crate) fn append_silhouette_shadow_quad(
    points: [glam::Vec2; 4],
    projection_center: glam::Vec3,
    u_axis: glam::Vec3,
    v_axis: glam::Vec3,
    alpha: f32,
    vertices: &mut Vec<ModelUploadVertex>,
    indices: &mut Vec<u32>,
) {
    let first_vertex = vertices.len() as u32;
    let normal = u_axis
        .cross(v_axis)
        .try_normalize()
        .unwrap_or(glam::Vec3::Z);
    for point in points {
        let position = projection_center + u_axis * point.x + v_axis * point.y;
        vertices.push(ModelUploadVertex {
            position: position.to_array(),
            normal: normal.to_array(),
            uv: [0.0, 0.0],
            local_vertex_index: vertices.len() as u32,
            color_rgba: [0.0, 0.0, 0.0, alpha],
            ..ModelUploadVertex::default()
        });
    }
    indices.extend_from_slice(&[
        first_vertex,
        first_vertex + 1,
        first_vertex + 2,
        first_vertex,
        first_vertex + 2,
        first_vertex + 3,
    ]);
}

pub(crate) fn build_world_shadowblob_uploads(
    geometry: &crate::RenderLevelGeometry,
    batches: &[WorldUploadBatch],
    casters: &[WorldShadowCaster],
    shadow_height: f32,
) -> Vec<WorldShadowblobUpload> {
    if casters.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    for caster in casters {
        for batch in batches {
            if is_projected_blob_blocked_world_material(batch.material_name.as_deref()) {
                continue;
            }
            for polygon_offset in 0..batch.polygon_count {
                let Some(polygon) = geometry
                    .polygons
                    .get(batch.first_polygon.saturating_add(polygon_offset) as usize)
                else {
                    continue;
                };
                if polygon.index_count == 0 || polygon.vertex_count < 3 {
                    continue;
                }
                if let Some(shadowblob) =
                    world_shadowblob_for_polygon(caster, geometry, polygon, shadow_height)
                {
                    out.push(shadowblob);
                    if out.len() >= MAX_WORLD_SHADOWBLOB_DRAWS {
                        return out;
                    }
                }
            }
        }
    }
    out
}

pub(crate) fn world_shadowblob_for_polygon(
    caster: &WorldShadowCaster,
    geometry: &crate::RenderLevelGeometry,
    polygon: &crate::RenderLevelPolygon,
    shadow_height: f32,
) -> Option<WorldShadowblobUpload> {
    let vertices = polygon_positions(geometry, polygon)?;
    let (center, radius, alpha, u_axis, v_axis) =
        world_shadowblob_projection(caster, &vertices, shadow_height)?;

    Some(WorldShadowblobUpload {
        thing_guid: caster.thing_guid,
        thing_index: caster.thing_index,
        first_index: polygon.first_index,
        index_count: polygon.index_count,
        center,
        radius,
        alpha,
        u_axis,
        v_axis,
        runtime: world_shadowblob_runtime_from_caster(*caster),
    })
}

pub(crate) fn world_shadowblob_projection(
    caster: &WorldShadowCaster,
    vertices: &[glam::Vec3],
    shadow_height: f32,
) -> Option<([f32; 3], f32, f32, [f32; 3], [f32; 3])> {
    let mut polygon_coords = Vec::new();
    let mut quad_coords = Vec::new();
    world_shadowblob_projection_with_scratch(
        caster,
        vertices,
        shadow_height,
        &mut polygon_coords,
        &mut quad_coords,
    )
}

/// Whether a rough shadow clearly falls nowhere near a surface, told from the surface's plane
/// and bounds alone. Most surfaces of a level are ruled out this way without a look at their
/// corners; the close calls are left to [`world_shadowblob_projection_with_scratch`].
fn rough_shadow_misses_receiver(
    caster: &WorldShadowCaster,
    receiver: &WorldShadowReceiverUpload,
    shadow_height: f32,
) -> bool {
    const MARGIN: f32 = 1.0;
    let [x, y, z, mut plane_distance] = receiver.plane;
    let mut normal = glam::Vec3::new(x, y, z);
    if !normal.is_normalized() || !plane_distance.is_finite() {
        return false;
    }
    if normal.z < 0.0 {
        normal = -normal;
        plane_distance = -plane_distance;
    }
    if normal.z < WORLD_SHADOWBLOB_MIN_NORMAL_Z - 0.01 {
        return true;
    }
    let Some(extent) = shadow_receiver_extent(caster) else {
        return true;
    };
    let height = caster.position.dot(normal) - plane_distance;
    if height < -8.0 - MARGIN || height > extent * shadow_height.max(0.0) + MARGIN {
        return true;
    }
    let Some(quad) = rough_shadow_projected_quad(*caster, normal * plane_distance, normal) else {
        return false;
    };
    let min = quad.into_iter().fold(quad[0], glam::Vec3::min);
    let max = quad.into_iter().fold(quad[0], glam::Vec3::max);
    let margin = MARGIN + (max - min).max_element() * 0.01;
    min.is_finite()
        && max.is_finite()
        && ((min - margin)
            .cmpgt(glam::Vec3::from_array(receiver.bounds_max))
            .any()
            || (max + margin)
                .cmplt(glam::Vec3::from_array(receiver.bounds_min))
                .any())
}

pub(crate) fn world_shadowblob_projection_with_scratch(
    caster: &WorldShadowCaster,
    vertices: &[glam::Vec3],
    shadow_height: f32,
    polygon_coords: &mut Vec<glam::Vec2>,
    quad_coords: &mut Vec<glam::Vec2>,
) -> Option<([f32; 3], f32, f32, [f32; 3], [f32; 3])> {
    let (mut normal, u_axis) = polygon_basis(&vertices)?;
    if normal.z < 0.0 {
        normal = -normal;
    }
    if normal.z.abs() < WORLD_SHADOWBLOB_MIN_NORMAL_Z {
        return None;
    }
    let v_axis = normal.cross(u_axis).try_normalize()?;
    let plane_anchor = vertices[0];
    let plane_offset = (caster.position - plane_anchor).dot(normal);
    if plane_offset < -8.0 {
        return None;
    }
    let plane_distance = plane_offset.abs();
    let receiver_extent = shadow_receiver_extent(caster)?;
    let max_height = receiver_extent * shadow_height.max(0.0);
    if !max_height.is_finite() || max_height <= 0.0 {
        return None;
    }
    if plane_distance > max_height {
        return None;
    }

    let quad = rough_shadow_projected_quad(*caster, plane_anchor, normal)?;
    polygon_coords.clear();
    polygon_coords.reserve(vertices.len().saturating_sub(polygon_coords.capacity()));
    polygon_coords.extend(vertices.iter().map(|vertex| {
        let delta = *vertex - plane_anchor;
        glam::Vec2::new(delta.dot(u_axis), delta.dot(v_axis))
    }));
    quad_coords.clear();
    quad_coords.reserve(4usize.saturating_sub(quad_coords.capacity()));
    quad_coords.extend(quad.iter().map(|vertex| {
        let delta = *vertex - plane_anchor;
        glam::Vec2::new(delta.dot(u_axis), delta.dot(v_axis))
    }));
    if !convex_polygons_overlap_2d(polygon_coords, quad_coords) {
        return None;
    }
    let (center, dual_u, dual_v, radius) = projected_shadow_dual_basis(quad)?;

    Some((
        center.to_array(),
        radius,
        rough_shadow_source_alpha(caster.source),
        // The shader divides dot(delta, axis) by 2*radius. Scaling the dual
        // basis by radius therefore maps parallelogram half-extents to +/-0.5.
        (dual_u * radius).to_array(),
        (dual_v * radius).to_array(),
    ))
}

pub(crate) fn world_shadowblob_runtime_from_caster(
    caster: WorldShadowCaster,
) -> WorldShadowblobRuntimeUpload {
    let (source_kind, source_anchor, source_radius, source_alpha) = match caster.source {
        RoughShadowSource::Point {
            anchor,
            relative,
            radius,
            alpha,
            ..
        } => (u32::from(relative), anchor.to_array(), radius, alpha),
        RoughShadowSource::Directional { direction, alpha } => {
            (2, direction.to_array(), 0.0, alpha)
        }
    };
    WorldShadowblobRuntimeUpload {
        caster_position: caster.position.to_array(),
        caster_radius: caster.radius,
        collide_type: caster.collide_type,
        collide_radius: caster.collide_radius,
        collide_height: caster.collide_height,
        model_radius: caster.model_radius,
        source_kind,
        source_anchor,
        source_radius,
        source_alpha,
    }
}

pub(crate) fn world_shadow_caster_from_runtime(
    thing_guid: u32,
    thing_index: usize,
    runtime: WorldShadowblobRuntimeUpload,
) -> Option<WorldShadowCaster> {
    let mut caster = WorldShadowCaster {
        thing_guid,
        thing_index,
        sector_index: None,
        position: glam::Vec3::from_array(runtime.caster_position),
        radius: runtime.caster_radius,
        collide_type: runtime.collide_type,
        collide_radius: runtime.collide_radius,
        collide_height: runtime.collide_height,
        model_radius: runtime.model_radius,
        has_prelit_surface_state: false,
        uses_sector_global_light: false,
        source: RoughShadowSource::Directional {
            direction: glam::Vec3::Z,
            alpha: 0.0,
        },
    };
    caster.source = match runtime.source_kind {
        0 | 1 => {
            let thing_origin = caster.position - glam::Vec3::Z * 4.0;
            let anchor = glam::Vec3::from_array(runtime.source_anchor);
            let raw_position = if runtime.source_kind == 1 {
                thing_origin + anchor
            } else {
                anchor
            };
            let position = adjusted_point_shadow_position(caster, raw_position)?;
            let alpha = point_rough_shadow_alpha(caster, position, runtime.source_radius)?;
            RoughShadowSource::Point {
                position,
                anchor,
                relative: runtime.source_kind == 1,
                radius: runtime.source_radius,
                alpha,
            }
        }
        2 => RoughShadowSource::Directional {
            direction: glam::Vec3::from_array(runtime.source_anchor).try_normalize()?,
            alpha: runtime.source_alpha,
        },
        _ => return None,
    };
    Some(caster)
}

#[cfg(test)]
pub(crate) fn translate_world_shadow_source(
    source: &mut WorldShadowSourceUpload,
    delta: glam::Vec3,
) -> bool {
    if !delta.is_finite() {
        return false;
    }
    let position = glam::Vec3::from_array(source.runtime.caster_position) + delta;
    if !position.is_finite() {
        return false;
    }
    source.runtime.caster_position = position.to_array();
    true
}

pub fn world_shadowblobs_for_runtime_sources(
    sources: &[WorldShadowSourceUpload],
    receivers: &[WorldShadowReceiverUpload],
    world_vertices: &[WorldUploadVertex],
    shadow_height: f32,
) -> Vec<WorldShadowblobUpload> {
    let mut shadowblobs = Vec::new();
    // Movement can rebuild this list every frame. Reuse the same scratch storage for every
    // source/receiver pair instead of allocating three temporary vectors per polygon.
    let mut receiver_vertices = Vec::<glam::Vec3>::new();
    let mut polygon_coords = Vec::<glam::Vec2>::new();
    let mut quad_coords = Vec::<glam::Vec2>::with_capacity(4);
    'sources: for source in sources.iter().copied() {
        let Some(caster) =
            world_shadow_caster_from_runtime(source.thing_guid, source.thing_index, source.runtime)
        else {
            continue;
        };
        for receiver in receivers {
            if !receiver.rough_shadow_allowed
                || receiver.index_count < 3
                || rough_shadow_misses_receiver(&caster, receiver, shadow_height)
            {
                continue;
            }
            let start = receiver.first_vertex as usize;
            let end = receiver.first_vertex.saturating_add(receiver.vertex_count) as usize;
            let Some(vertices) = world_vertices.get(start..end) else {
                continue;
            };
            receiver_vertices.clear();
            receiver_vertices.reserve(vertices.len().saturating_sub(receiver_vertices.capacity()));
            receiver_vertices.extend(
                vertices
                    .iter()
                    .map(|vertex| glam::Vec3::from_array(vertex.position)),
            );
            if receiver_vertices.len() < 3 {
                continue;
            }
            let Some((center, radius, alpha, u_axis, v_axis)) =
                world_shadowblob_projection_with_scratch(
                    &caster,
                    &receiver_vertices,
                    shadow_height,
                    &mut polygon_coords,
                    &mut quad_coords,
                )
            else {
                continue;
            };
            let shadowblob = WorldShadowblobUpload {
                thing_guid: source.thing_guid,
                thing_index: source.thing_index,
                first_index: receiver.first_index,
                index_count: receiver.index_count,
                center,
                radius,
                alpha,
                u_axis,
                v_axis,
                runtime: source.runtime,
            };
            shadowblobs.push(shadowblob);
            if shadowblobs.len() >= MAX_WORLD_SHADOWBLOB_DRAWS {
                break 'sources;
            }
        }
    }
    shadowblobs
}

#[cfg(test)]
pub(crate) fn translate_world_shadowblob_for_receiver(
    shadowblob: &mut WorldShadowblobUpload,
    delta: glam::Vec3,
    receiver_vertices: &[glam::Vec3],
    shadow_height: f32,
) -> bool {
    if !delta.is_finite() {
        return false;
    }
    shadowblob.runtime.caster_position =
        (glam::Vec3::from_array(shadowblob.runtime.caster_position) + delta).to_array();
    let Some(caster) = world_shadow_caster_from_runtime(
        shadowblob.thing_guid,
        shadowblob.thing_index,
        shadowblob.runtime,
    ) else {
        shadowblob.alpha = 0.0;
        return false;
    };
    let Some((center, radius, alpha, u_axis, v_axis)) =
        world_shadowblob_projection(&caster, receiver_vertices, shadow_height)
    else {
        shadowblob.alpha = 0.0;
        return false;
    };
    shadowblob.center = center;
    shadowblob.radius = radius;
    shadowblob.alpha = alpha;
    shadowblob.u_axis = u_axis;
    shadowblob.v_axis = v_axis;
    true
}

pub(crate) fn is_lightblob_blocked_world_material(material_name: Option<&str>) -> bool {
    is_projected_blob_blocked_world_material(material_name)
}

pub(crate) fn is_projected_blob_blocked_world_material(material_name: Option<&str>) -> bool {
    let Some(name) = material_name.and_then(|name| name.rsplit(['\\', '/']).next()) else {
        return false;
    };
    name.eq_ignore_ascii_case("black") || name.eq_ignore_ascii_case("SWfloor1_2_NY")
}
