//! Shadow passes.

use super::*;
use rayon::prelude::*;

#[derive(Debug, Clone)]
pub struct GpuSilhouetteShadowMask {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

pub(crate) const SILHOUETTE_SHADOW_MASK_SIZE: usize = 128;

pub(crate) const MAX_ACTIVE_SILHOUETTE_SHADOW_DRAWS: usize = 64;

// Shadow receivers are the surfaces touching a sphere around the caster's feet (plus four
// units) whose radius is shadowHeight times the collision extent: cylinder height, otherwise
// collision radius. At most 0x800 surfaces are taken. The shipped graphics presets use
// shadowHeight=4.0.
pub(crate) const FULL_SHADOW_MAX_RECEIVERS: usize = 0x800;

pub(crate) const SILHOUETTE_SHADOW_NEAR_BEHIND_CAMERA: f32 = 96.0;

pub(crate) const SILHOUETTE_SHADOW_FOV_TAN: f32 = 0.68;

pub(crate) fn shadow_distance_allows(
    center: [f32; 3],
    camera_position: [f32; 3],
    max_distance: f32,
) -> bool {
    let center = glam::Vec3::from_array(center);
    let camera = glam::Vec3::from_array(camera_position);
    center.is_finite()
        && camera.is_finite()
        && max_distance.is_finite()
        && max_distance >= 0.0
        && center.distance_squared(camera) <= max_distance * max_distance
}

/// The corners of the box a full shadow is cast from: the shadow's frame moved along the light
/// to the light (a directional light counts as 32 units from the caster) and four collide
/// radii (twice the frame's width) past it. `None` for a shadow without the collision-sized
/// frame.
pub(crate) fn full_shadow_frame_corners(
    shadow: &SilhouetteShadowUpload,
) -> Option<[glam::Vec3; 4]> {
    if shadow.receiver_extent <= 0.0 {
        return None;
    }
    let center = glam::Vec3::from_array(shadow.projection_center);
    let direction = glam::Vec3::from_array(shadow.projection_direction).try_normalize()?;
    let u_axis = glam::Vec3::from_array(shadow.projection_u_axis);
    let v_axis = glam::Vec3::from_array(shadow.projection_v_axis);
    let [half_width, half_height] = shadow.projection_half_extents;
    let to_light = if shadow.projection_is_point {
        (glam::Vec3::from_array(shadow.projection_source) - center).dot(direction)
    } else {
        -32.0
    };
    let back = center + direction * (to_light - half_width * 2.0);
    let corners = [
        back - u_axis * half_width - v_axis * half_height,
        back + u_axis * half_width - v_axis * half_height,
        back + u_axis * half_width + v_axis * half_height,
        back - u_axis * half_width + v_axis * half_height,
    ];
    corners
        .iter()
        .all(|corner| corner.is_finite())
        .then_some(corners)
}

/// Whether a full shadow is cast on a surface at all: the light must face the surface and the
/// whole box the shadow is cast from must lie in front of it (within 10000). A surface failing
/// either gets none of the shadow, rather than a part of it cut off.
pub(crate) fn full_shadow_falls_on_receiver(
    corners: &[glam::Vec3; 4],
    direction: glam::Vec3,
    plane: [f32; 4],
) -> bool {
    let normal = glam::Vec3::new(plane[0], plane[1], plane[2]);
    if direction.dot(normal) >= 0.0 {
        return false;
    }
    corners.iter().all(|corner| {
        let distance = corner.dot(normal) - plane[3];
        // Within the test's tolerance a corner on the plane counts as on it.
        distance.abs() <= 0.00001 || (0.0..=10000.0).contains(&distance)
    })
}

/// The sector a shadow caster was last seen in.
pub(crate) fn caster_sector(
    casters: &[crate::WorldShadowCasterUpload],
    thing_index: usize,
) -> Option<u32> {
    casters
        .iter()
        .find(|caster| caster.thing_index == thing_index)
        .and_then(|caster| caster.sector_index)
}

/// The search for the surfaces a full shadow falls on: from the caster's sector, through
/// every portal the caster is in front of and within reach of, taking each surface that faces
/// the light, has the caster in front of it within reach, lies within reach of the caster's
/// foot on its plane, and has the whole cast box in front of it.
struct FullShadowReceiverQuery {
    point: glam::Vec3,
    radius: f32,
    direction: glam::Vec3,
    corners: [glam::Vec3; 4],
}

impl FullShadowReceiverQuery {
    fn walk_sector<'a>(
        &self,
        sector: u32,
        receivers: &'a [WorldShadowReceiverUpload],
        by_sector: &[Vec<u32>],
        topology: &[re_scene::RenderLevelSectorTopologyPlan],
        visited: &mut [bool],
        found: &mut Vec<&'a WorldShadowReceiverUpload>,
    ) {
        let Some(seen) = visited.get_mut(sector as usize) else {
            return;
        };
        *seen = true;
        for receiver in by_sector
            .get(sector as usize)
            .into_iter()
            .flatten()
            .filter_map(|&index| receivers.get(index as usize))
        {
            if found.len() >= FULL_SHADOW_MAX_RECEIVERS {
                return;
            }
            if self.accepts(receiver) {
                found.push(receiver);
            }
        }
        let Some(plan) = topology.get(sector as usize) else {
            return;
        };
        for portal in &plan.portals {
            let Some(linked) = portal.linked_sector_index else {
                continue;
            };
            if visited.get(linked as usize).is_none_or(|seen| *seen) {
                continue;
            }
            let ahead = (self.point - glam::Vec3::from_array(portal.plane_point))
                .dot(glam::Vec3::from_array(portal.plane_normal));
            if (0.0..self.radius).contains(&ahead) {
                self.walk_sector(linked, receivers, by_sector, topology, visited, found);
            }
        }
    }

    fn accepts(&self, receiver: &WorldShadowReceiverUpload) -> bool {
        let normal = glam::Vec3::new(receiver.plane[0], receiver.plane[1], receiver.plane[2]);
        if self.direction.dot(normal) > 0.0 {
            return false;
        }
        let in_front = self.point.dot(normal) - receiver.plane[3];
        if !(0.0..=self.radius).contains(&in_front) {
            return false;
        }
        let foot = self.point - normal * in_front;
        outline_within_reach(&receiver.outline, normal, foot, self.radius)
            && full_shadow_falls_on_receiver(&self.corners, self.direction, receiver.plane)
    }
}

/// Whether `point`, on the plane of a convex outline, is no farther than `reach` outside any of
/// its edges, measured in the outline's projection onto the two axes its normal leans on least.
pub(crate) fn outline_within_reach(
    outline: &[[f32; 3]],
    normal: glam::Vec3,
    point: glam::Vec3,
    reach: f32,
) -> bool {
    if outline.len() < 3 {
        return true;
    }
    let lean = normal.abs();
    let (a, b) = if lean.x > lean.y && lean.x > lean.z {
        (1, 2)
    } else if lean.y > lean.z {
        (0, 2)
    } else {
        (0, 1)
    };
    let flat = |p: [f32; 3]| glam::Vec2::new(p[a], p[b]);
    let doubled_area = outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .map(|(from, to)| flat(*from).perp_dot(flat(*to)))
        .sum::<f32>();
    let inside = if doubled_area < 0.0 { -1.0 } else { 1.0 };
    let point = glam::Vec2::new(point[a], point[b]);
    outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .all(|(from, to)| {
            let (from, to) = (flat(*from), flat(*to));
            let edge = to - from;
            let side = edge.perp_dot(point - from) * inside;
            if side >= 0.0 {
                return true;
            }
            let length = edge.length();
            length <= 0.00001 || side / length >= -reach
        })
}

/// The indices of the shadow receivers each sector holds, in order.
pub(crate) fn shadow_receivers_by_sector(receivers: &[WorldShadowReceiverUpload]) -> Vec<Vec<u32>> {
    let mut by_sector = Vec::new();
    for (index, receiver) in receivers.iter().enumerate() {
        // A surface of no sector is numbered past any the level has.
        let sector = receiver.sector_index as usize;
        if sector > u16::MAX as usize {
            continue;
        }
        if by_sector.len() <= sector {
            by_sector.resize_with(sector + 1, Vec::new);
        }
        by_sector[sector].push(index as u32);
    }
    by_sector
}

pub(crate) fn silhouette_shadow_receiver_ranges(
    shadow: &SilhouetteShadowUpload,
    receivers: &[WorldShadowReceiverUpload],
    by_sector: &[Vec<u32>],
    shadow_height: f32,
    topology: &[re_scene::RenderLevelSectorTopologyPlan],
    caster_sector: Option<u32>,
) -> Vec<(u32, u32)> {
    let (center, extent) = if shadow.receiver_extent > 0.0 {
        (
            glam::Vec3::from_array(shadow.receiver_center),
            shadow.receiver_extent,
        )
    } else {
        (glam::Vec3::from_array(shadow.center), shadow.radius)
    };
    let query_radius = (extent * shadow_height.max(0.0)).max(1.0);
    if !center.is_finite() || !query_radius.is_finite() {
        return Vec::new();
    }
    let mut selected = if let Some(corners) = full_shadow_frame_corners(shadow) {
        let query = FullShadowReceiverQuery {
            // The caster is looked for from 4 above its origin.
            point: center + glam::Vec3::Z * 4.0,
            radius: query_radius,
            direction: glam::Vec3::from_array(shadow.projection_direction),
            corners,
        };
        let start = caster_sector
            .filter(|&sector| (sector as usize) < topology.len())
            .or_else(|| re_scene::containing_sector_index(topology, query.point.to_array(), None));
        let mut found = Vec::new();
        if let Some(start) = start {
            let mut visited = vec![false; topology.len()];
            query.walk_sector(
                start,
                receivers,
                by_sector,
                topology,
                &mut visited,
                &mut found,
            );
        } else {
            // No sectors to walk: every surface is tried.
            found.extend(
                receivers
                    .iter()
                    .filter(|receiver| query.accepts(receiver))
                    .take(FULL_SHADOW_MAX_RECEIVERS),
            );
        }
        found
            .into_iter()
            .map(|receiver| (receiver.first_index, receiver.index_count))
            .collect::<Vec<_>>()
    } else {
        let radius_sq = query_radius * query_radius;
        receivers
            .iter()
            .filter(|receiver| {
                let min = glam::Vec3::from_array(receiver.bounds_min);
                let max = glam::Vec3::from_array(receiver.bounds_max);
                if !min.is_finite() || !max.is_finite() {
                    return false;
                }
                let nearest = center.clamp(min, max);
                nearest.distance_squared(center) <= radius_sq
            })
            .take(FULL_SHADOW_MAX_RECEIVERS)
            .map(|receiver| (receiver.first_index, receiver.index_count))
            .collect::<Vec<_>>()
    };
    selected.sort_unstable_by_key(|range| range.0);
    let mut merged = Vec::<(u32, u32)>::with_capacity(selected.len());
    for (first, count) in selected {
        if count == 0 {
            continue;
        }
        let end = first.saturating_add(count);
        if let Some((last_first, last_count)) = merged.last_mut() {
            let last_end = last_first.saturating_add(*last_count);
            if first <= last_end {
                *last_count = end.max(last_end).saturating_sub(*last_first);
                continue;
            }
        }
        merged.push((first, count));
    }
    merged
}

pub(crate) fn shadow_lights_for_active_sectors(
    lights: &[WorldDynamicLightUpload],
    active_sectors: &BTreeSet<u32>,
) -> Vec<WorldDynamicLightUpload> {
    lights
        .iter()
        .copied()
        .filter(|light| {
            if light.thing_index == usize::MAX {
                return true;
            }
            light
                .sector_index
                .is_some_and(|sector_index| active_sectors.contains(&sector_index))
        })
        .collect()
}

pub(crate) fn update_shadow_caster_sectors(
    casters: &mut [crate::WorldShadowCasterUpload],
    sectors: &BTreeMap<usize, Option<u32>>,
    topology: &[re_scene::RenderLevelSectorTopologyPlan],
) -> usize {
    let mut changed = 0usize;
    for caster in casters {
        // A thing that steps where no floor is found stays in the sector it was in.
        let Some(Some(sector_index)) = sectors.get(&caster.thing_index).copied() else {
            continue;
        };
        let sector_index = Some(sector_index);
        let uses_sector_global_light = !caster.has_prelit_surface_state
            && re_scene::sector_uses_global_light(topology, sector_index);
        if caster.sector_index == sector_index
            && caster.uses_sector_global_light == uses_sector_global_light
        {
            continue;
        }
        caster.sector_index = sector_index;
        caster.uses_sector_global_light = uses_sector_global_light;
        changed = changed.saturating_add(1);
    }
    changed
}

pub(crate) fn rasterize_silhouette_shadow_mask_from_model(
    shadow: &SilhouetteShadowUpload,
    model_vertices: &[ModelUploadVertex],
    model_indices: &[u32],
) -> Vec<u8> {
    let mut drawing = SilhouetteShadowDrawing::default();
    drawing.draw(shadow, &BTreeSet::new(), model_vertices, model_indices);
    drawing.mask
}

pub(crate) fn silhouette_shadow_source_intersects_ranges(
    shadow: &SilhouetteShadowUpload,
    ranges: &[(usize, usize)],
) -> bool {
    shadow.source_ranges.iter().any(|source| {
        let source_start = source.vertex_base as usize;
        let source_end = source_start.saturating_add(source.vertex_count as usize);
        ranges
            .iter()
            .any(|&(range_start, range_end)| source_start < range_end && range_start < source_end)
    })
}

/// The picture of a full shadow and what it takes to draw it, kept for the next one.
#[derive(Debug, Default)]
pub(crate) struct SilhouetteShadowDrawing {
    /// How dark each texel is.
    pub(crate) mask: Vec<u8>,
    projected: Vec<glam::Vec2>,
}

impl SilhouetteShadowDrawing {
    /// Draws the picture of `shadow`, of all its model but the `hidden` parts, each the index of
    /// a drawable and of a batch of it.
    pub(crate) fn draw(
        &mut self,
        shadow: &SilhouetteShadowUpload,
        hidden: &BTreeSet<(usize, u32)>,
        model_vertices: &[ModelUploadVertex],
        model_indices: &[u32],
    ) {
        self.mask.clear();
        self.mask
            .resize(SILHOUETTE_SHADOW_MASK_SIZE * SILHOUETTE_SHADOW_MASK_SIZE, 0);
        rasterize_silhouette_shadow_mask(
            shadow,
            hidden,
            model_vertices,
            model_indices,
            &mut self.mask,
            &mut self.projected,
        );
    }
}

fn rasterize_silhouette_shadow_mask(
    shadow: &SilhouetteShadowUpload,
    hidden: &BTreeSet<(usize, u32)>,
    model_vertices: &[ModelUploadVertex],
    model_indices: &[u32],
    mask: &mut [u8],
    projected: &mut Vec<glam::Vec2>,
) {
    let projection_center = glam::Vec3::from_array(shadow.projection_center);
    let projection_radius = shadow.projection_radius;
    let projection_half_extents = glam::Vec2::from_array(shadow.projection_half_extents);
    let projection_direction = glam::Vec3::from_array(shadow.projection_direction)
        .try_normalize()
        .unwrap_or(glam::Vec3::NEG_Z);
    let projection_u_axis = glam::Vec3::from_array(shadow.projection_u_axis)
        .try_normalize()
        .unwrap_or(glam::Vec3::X);
    let projection_v_axis = glam::Vec3::from_array(shadow.projection_v_axis)
        .try_normalize()
        .unwrap_or(glam::Vec3::Y);
    if !projection_center.is_finite()
        || !projection_radius.is_finite()
        || projection_radius <= 0.001
        || !projection_half_extents.is_finite()
        || projection_half_extents.min_element() <= 0.001
    {
        return;
    }

    let projected_min = -projection_half_extents;
    let scale = glam::Vec2::new(
        SILHOUETTE_SHADOW_MASK_SIZE as f32 / (projection_half_extents.x * 2.0),
        SILHOUETTE_SHADOW_MASK_SIZE as f32 / (projection_half_extents.y * 2.0),
    );
    let seen = |source: &&re_scene::upload::SilhouetteShadowSourceRangeUpload| {
        !hidden.contains(&(source.drawable_index, source.batch_index))
    };
    for source in shadow.source_ranges.iter().filter(seen) {
        let source_base = source.vertex_base as usize;
        let source_count = source.vertex_count as usize;
        let source_index_start = source.first_index as usize;
        let source_index_count = source.index_count as usize;
        let uses_shadow_indices = source.shadow_indices.is_some();
        if source_count < 3
            || source_base > model_vertices.len()
            || source_count > model_vertices.len().saturating_sub(source_base)
            || (!uses_shadow_indices
                && (source_index_start > model_indices.len()
                    || source_index_count > model_indices.len().saturating_sub(source_index_start)))
        {
            continue;
        }
        let source_vertices = &model_vertices[source_base..source_base + source_count];
        let source_indices = if let Some(shadow_indices) = source.shadow_indices.as_deref() {
            shadow_indices
        } else {
            &model_indices[source_index_start..source_index_start + source_index_count]
        };
        projected.clear();
        projected.reserve(source_vertices.len());
        for vertex in source_vertices {
            let position = glam::Vec3::from_array(vertex.position);
            if !position.is_finite() {
                projected.push(glam::Vec2::splat(f32::NAN));
                continue;
            }
            // The model is flattened into the mask along the light direction for every light
            // type, matching how the mask is laid back onto receivers.
            let projected_position = position
                - projection_direction * (position - projection_center).dot(projection_direction);
            let delta = projected_position - projection_center;
            projected.push(glam::Vec2::new(
                delta.dot(projection_u_axis),
                delta.dot(projection_v_axis),
            ));
        }
        for triangle in source_indices.chunks_exact(3) {
            let Some(a) = projected.get(triangle[0] as usize).copied() else {
                continue;
            };
            let Some(b) = projected.get(triangle[1] as usize).copied() else {
                continue;
            };
            let Some(c) = projected.get(triangle[2] as usize).copied() else {
                continue;
            };
            if re_scene::upload::full_shadow_triangle_visible(source.two_sided, a, b, c) {
                rasterize_silhouette_triangle(a, b, c, projected_min, scale, mask);
            }
        }
    }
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

    // Every edge is rounded four times. The rounding of the standard library is a call to a
    // function where the processor need not have an instruction for it.
    fn ceil(value: f32) -> i32 {
        let whole = value as i32;
        whole.saturating_add(i32::from((whole as f32) < value))
    }

    fn floor(value: f32) -> i64 {
        let whole = value as i64;
        whole.saturating_sub(i64::from((whole as f32) > value))
    }

    fn game_edge(mut a: glam::Vec2, mut b: glam::Vec2) -> Option<Edge> {
        if b.y < a.y {
            std::mem::swap(&mut a, &mut b);
        }
        let first_y = ceil(a.y);
        let end_y = ceil(b.y);
        let rows = end_y.saturating_sub(first_y);
        if rows <= 0 {
            return None;
        }

        const FIXED_SCALE: f32 = 65_536.0;
        if rows < 2 {
            return Some(Edge {
                first_y,
                end_y,
                x_fixed: floor(a.x * FIXED_SCALE),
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
            x_fixed: floor(x_at_first_y * FIXED_SCALE),
            step_fixed: floor(slope * FIXED_SCALE),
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
        mask[row + start_x as usize..row + end_x as usize].fill(255);
    }
}

#[cfg(test)]
pub(crate) fn translate_silhouette_shadow_projection(
    shadow: &mut SilhouetteShadowUpload,
    delta: glam::Vec3,
) -> bool {
    let old_center = glam::Vec3::from_array(shadow.center);
    let old_projection_center = glam::Vec3::from_array(shadow.projection_center);
    let old_u = glam::Vec3::from_array(shadow.projection_u_axis);
    let old_v = glam::Vec3::from_array(shadow.projection_v_axis);
    let local_projection_offset = old_projection_center - old_center;
    let offset_u = local_projection_offset.dot(old_u);
    let offset_v = local_projection_offset.dot(old_v);
    let new_center = old_center + delta;

    shadow.center = new_center.to_array();
    shadow.bounds_min = (glam::Vec3::from_array(shadow.bounds_min) + delta).to_array();
    shadow.bounds_max = (glam::Vec3::from_array(shadow.bounds_max) + delta).to_array();

    if shadow.projection_is_point {
        let old_direction = glam::Vec3::from_array(shadow.projection_direction);
        let mut source = glam::Vec3::from_array(shadow.projection_source);
        if shadow.projection_source_relative {
            source += delta;
            shadow.projection_source = source.to_array();
        }
        if let Some(direction) = (new_center - source).try_normalize() {
            let reference = if direction.z.abs() < 0.95 {
                glam::Vec3::Z
            } else {
                glam::Vec3::X
            };
            if let Some(u_axis) = reference.cross(direction).try_normalize()
                && let Some(v_axis) = direction.cross(u_axis).try_normalize()
            {
                shadow.projection_direction = direction.to_array();
                shadow.projection_u_axis = u_axis.to_array();
                shadow.projection_v_axis = v_axis.to_array();
                shadow.direction_xy = [direction.x, direction.y];
                shadow.projection_center =
                    (new_center + u_axis * offset_u + v_axis * offset_v).to_array();
                return !shadow.projection_source_relative
                    && old_direction.dot(direction).clamp(-1.0, 1.0) < 0.999_999;
            }
        }
    }
    shadow.projection_center = (old_projection_center + delta).to_array();
    false
}

pub(crate) fn reframe_silhouette_shadow_from_runtime_source(
    shadow: &mut SilhouetteShadowUpload,
    source: re_scene::upload::WorldShadowSourceUpload,
    model_vertices: &[ModelUploadVertex],
) -> (bool, bool) {
    let Some(runtime_source) = re_scene::upload::runtime_silhouette_shadow_source(source) else {
        let changed = shadow.source_alpha != 0.0 || shadow.alpha != 0.0;
        shadow.source_alpha = 0.0;
        shadow.alpha = 0.0;
        return (changed, false);
    };
    let vertices = shadow.source_ranges.first().and_then(|own| {
        let start = own.vertex_base as usize;
        model_vertices.get(start..start.saturating_add(own.vertex_count as usize))
    });
    let Some(vertices) = vertices else {
        let changed = shadow.source_alpha != 0.0 || shadow.alpha != 0.0;
        shadow.source_alpha = 0.0;
        shadow.alpha = 0.0;
        return (changed, false);
    };
    let Some((bounds_min, bounds_max)) =
        model_vertex_slice_bounds(vertices.iter().map(|vertex| vertex.position), 0.0)
    else {
        let changed = shadow.source_alpha != 0.0 || shadow.alpha != 0.0;
        shadow.source_alpha = 0.0;
        shadow.alpha = 0.0;
        return (changed, false);
    };
    let min = glam::Vec3::from_array(bounds_min);
    let max = glam::Vec3::from_array(bounds_max);
    let model_center = (min + max) * 0.5;
    let direction = glam::Vec3::from_array(runtime_source.direction);
    let Some((direction, u_axis, v_axis)) = re_scene::upload::shadow_projection_basis(direction)
    else {
        let changed = shadow.source_alpha != 0.0 || shadow.alpha != 0.0;
        shadow.source_alpha = 0.0;
        shadow.alpha = 0.0;
        return (changed, false);
    };
    let runtime = source.runtime;
    let collision_extent = if runtime.collide_type == 2 {
        runtime.collide_height
    } else {
        runtime.collide_radius
    };
    if !runtime.collide_radius.is_finite()
        || runtime.collide_radius <= 0.0
        || !collision_extent.is_finite()
        || collision_extent <= 0.0
    {
        let changed = shadow.source_alpha != 0.0 || shadow.alpha != 0.0;
        shadow.source_alpha = 0.0;
        shadow.alpha = 0.0;
        return (changed, false);
    }
    let projection_half_extents =
        glam::Vec2::new(runtime.collide_radius * 2.0, collision_extent * 0.75);
    let thing_origin = glam::Vec3::from_array(runtime.caster_position) - glam::Vec3::Z * 4.0;
    let projection_center =
        thing_origin + v_axis * (collision_extent * 0.75 - runtime.collide_radius);
    let projection_radius = projection_half_extents.max_element().max(1.0);

    let old = shadow.clone();
    shadow.direction_xy = [direction.x, direction.y];
    shadow.projection_direction = direction.to_array();
    shadow.projection_u_axis = u_axis.to_array();
    shadow.projection_v_axis = v_axis.to_array();
    shadow.projection_source = runtime_source.position;
    shadow.projection_is_point = runtime_source.is_point;
    shadow.projection_source_relative = runtime_source.position_relative;
    shadow.bounds_min = bounds_min;
    shadow.bounds_max = bounds_max;
    shadow.center = model_center.to_array();
    shadow.radius = (max - min).length() * 0.5;
    shadow.projection_center = projection_center.to_array();
    shadow.projection_radius = projection_radius;
    shadow.projection_half_extents = projection_half_extents.to_array();
    shadow.receiver_center = runtime.caster_position;
    shadow.receiver_extent = collision_extent;
    shadow.source_alpha = (runtime_source.alpha * 3.0).clamp(0.0, 1.0);
    shadow.alpha = runtime_source.alpha;
    let metadata_changed = *shadow != old;
    let mask_changed = old.alpha <= 0.0
        || glam::Vec3::from_array(old.projection_direction).distance(direction) > 1.0e-5
        || glam::Vec3::from_array(old.projection_u_axis).distance(u_axis) > 1.0e-5
        || glam::Vec3::from_array(old.projection_v_axis).distance(v_axis) > 1.0e-5
        || glam::Vec2::from_array(old.projection_half_extents).distance(projection_half_extents)
            > 1.0e-4;
    (metadata_changed, mask_changed)
}

pub(crate) fn upload_silhouette_shadow_mask_texture(
    device: &wgpu::Device,
    queue: &crate::FrameQueue,
    scene_name: &str,
    index: usize,
    mask: &[u8],
) -> GpuSilhouetteShadowMask {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(&format!("{scene_name} full shadow mask {index}")),
        size: wgpu::Extent3d {
            width: SILHOUETTE_SHADOW_MASK_SIZE as u32,
            height: SILHOUETTE_SHADOW_MASK_SIZE as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    write_silhouette_shadow_mask(queue, &texture, mask);
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    GpuSilhouetteShadowMask { texture, view }
}

fn write_silhouette_shadow_mask(queue: &crate::FrameQueue, texture: &wgpu::Texture, mask: &[u8]) {
    queue.write_texture(
        texture.as_image_copy(),
        mask,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(SILHOUETTE_SHADOW_MASK_SIZE as u32),
            rows_per_image: Some(SILHOUETTE_SHADOW_MASK_SIZE as u32),
        },
        texture.size(),
    );
}

impl GpuSceneStaticResources {
    pub(crate) fn reproject_world_shadowblobs_for_things(
        &mut self,
        updates: &[(usize, glam::Vec3)],
        light_styles: &re_scene::LightStyleRuntime,
    ) {
        if self.blueprint.visual.shadow_mode == 1 {
            let mut changed_things = BTreeSet::new();
            for &(thing_index, delta) in updates {
                if !delta.is_finite() {
                    continue;
                }
                for caster in &mut self.blueprint.world_shadow_casters {
                    if caster.thing_index != thing_index {
                        continue;
                    }
                    let position = glam::Vec3::from_array(caster.position) + delta;
                    if position.is_finite() {
                        caster.position = position.to_array();
                        changed_things.insert(thing_index);
                    }
                }
                for source in &mut self.blueprint.world_shadow_sources {
                    if source.thing_index != thing_index {
                        continue;
                    }
                    let position = glam::Vec3::from_array(source.runtime.caster_position) + delta;
                    if position.is_finite() {
                        source.runtime.caster_position = position.to_array();
                    }
                }
            }
            if !changed_things.is_empty() {
                self.outdated_shadowblob_things.extend(&changed_things);
            }
            return;
        }
        let max_sources = self.blueprint.visual.max_thing_shadows as usize;
        let max_lights = self.blueprint.visual.max_thing_lights as usize;
        let filtered_lights = self.current_active_shadow_lights();
        let changed = re_scene::upload::translate_world_shadow_casters_and_reselect_sources_batch(
            &self.blueprint.sector_topology,
            &mut self.blueprint.world_shadow_casters,
            &mut self.blueprint.world_shadow_sources,
            &filtered_lights,
            self.blueprint.shadow_global_light,
            light_styles,
            updates,
            false,
            max_lights,
            max_sources,
        );
        if changed {
            self.outdated_shadowblob_things
                .extend(updates.iter().map(|(thing_index, _)| thing_index));
        }
    }

    /// The things that have moved since it was worked out where their round shadows fall, but for
    /// those that a full shadow takes the place of now. They are no longer out of date then.
    fn take_things_to_move_shadowblobs_of(&mut self) -> BTreeSet<usize> {
        let full = self
            .active_silhouette_shadow_indices
            .iter()
            .filter_map(|&index| self.silhouette_shadows.get(index))
            .map(|shadow| (shadow.thing_index, shadow.thing_guid))
            .collect::<BTreeSet<_>>();
        let sources = &self.blueprint.world_shadow_sources;
        let is_replaced = |&thing_index: &usize| {
            full.iter().any(|&(index, _)| index == thing_index)
                && sources
                    .iter()
                    .filter(|source| source.thing_index == thing_index)
                    .all(|source| full.contains(&(thing_index, source.thing_guid)))
        };
        let (replaced, due) = std::mem::take(&mut self.outdated_shadowblob_things)
            .into_iter()
            .partition(is_replaced);
        self.outdated_shadowblob_things = replaced;
        due
    }

    pub fn update_rough_shadow_light_styles(
        &mut self,
        light_styles: &re_scene::LightStyleRuntime,
    ) -> Vec<usize> {
        self.reselect_rough_shadow_sources_for_current_active_sectors(light_styles)
    }

    pub fn update_rough_shadow_active_sectors(
        &mut self,
        active_sectors: &BTreeSet<u32>,
        light_styles: &re_scene::LightStyleRuntime,
    ) -> Vec<usize> {
        if active_sectors.is_empty() {
            return Vec::new();
        }
        self.active_shadow_sectors = active_sectors.clone();
        self.reselect_rough_shadow_sources_for_current_active_sectors(light_styles)
    }

    pub(crate) fn current_active_shadow_lights(&self) -> Vec<WorldDynamicLightUpload> {
        if self.active_shadow_sectors.is_empty() {
            return self.blueprint.shadow_lights.clone();
        }
        shadow_lights_for_active_sectors(&self.blueprint.shadow_lights, &self.active_shadow_sectors)
    }

    pub(crate) fn reselect_rough_shadow_sources_for_current_active_sectors(
        &mut self,
        light_styles: &re_scene::LightStyleRuntime,
    ) -> Vec<usize> {
        if self.blueprint.visual.shadow_mode <= 1 {
            return Vec::new();
        }
        let filtered_lights = self.current_active_shadow_lights();
        let max_sources = self.blueprint.visual.max_thing_shadows as usize;
        let max_lights = self.blueprint.visual.max_thing_lights as usize;
        let changed = re_scene::upload::reselect_world_shadow_sources_for_light_styles(
            &self.blueprint.world_shadow_casters,
            &mut self.blueprint.world_shadow_sources,
            &filtered_lights,
            self.blueprint.shadow_global_light,
            light_styles,
            max_lights,
            max_sources,
        );
        self.outdated_shadowblob_things.extend(&changed);
        let (changed_silhouette_slots, mask_changed_slots) =
            self.sync_silhouette_shadow_sources_from_rough_for_things(&changed);
        self.outdate_silhouette_shadows(&mask_changed_slots);
        changed_silhouette_slots
    }

    pub(crate) fn sync_silhouette_shadow_sources_from_rough_for_things(
        &mut self,
        thing_indices: &BTreeSet<usize>,
    ) -> (Vec<usize>, Vec<usize>) {
        if thing_indices.is_empty() || self.silhouette_shadows.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let sources = self.blueprint.world_shadow_sources.clone();
        let mut changed_shadow_indices = Vec::new();
        let mut mask_changed_shadow_indices = Vec::new();
        let mut changed_things = BTreeSet::new();

        for &thing_index in thing_indices {
            let thing_sources = sources
                .iter()
                .copied()
                .filter(|source| source.thing_index == thing_index)
                .collect::<Vec<_>>();
            let slot_indices = self
                .silhouette_shadows
                .iter()
                .enumerate()
                .filter_map(|(index, shadow)| (shadow.thing_index == thing_index).then_some(index))
                .collect::<Vec<_>>();
            for (slot, &shadow_index) in slot_indices.iter().enumerate() {
                let (changed, mask_changed) = if let Some(source) = thing_sources.get(slot).copied()
                {
                    let shadow = &mut self.silhouette_shadows[shadow_index];
                    reframe_silhouette_shadow_from_runtime_source(
                        shadow,
                        source,
                        &self.model_vertices,
                    )
                } else {
                    let shadow = &mut self.silhouette_shadows[shadow_index];
                    let changed = shadow.source_alpha != 0.0 || shadow.alpha != 0.0;
                    shadow.source_alpha = 0.0;
                    shadow.alpha = 0.0;
                    (changed, false)
                };
                if changed {
                    changed_shadow_indices.push(shadow_index);
                    changed_things.insert(thing_index);
                }
                if mask_changed {
                    mask_changed_shadow_indices.push(shadow_index);
                }
            }
        }
        for shadow_index in
            re_scene::upload::apply_full_shadow_alpha_budget(&mut self.silhouette_shadows)
        {
            changed_shadow_indices.push(shadow_index);
            if let Some(shadow) = self.silhouette_shadows.get(shadow_index) {
                changed_things.insert(shadow.thing_index);
            }
        }
        for (shadow, outdated) in self
            .silhouette_shadows
            .iter()
            .zip(&mut self.silhouette_receivers_outdated)
        {
            *outdated |= changed_things.contains(&shadow.thing_index);
        }
        changed_shadow_indices.sort_unstable();
        changed_shadow_indices.dedup();
        mask_changed_shadow_indices.sort_unstable();
        mask_changed_shadow_indices.dedup();
        (changed_shadow_indices, mask_changed_shadow_indices)
    }

    /// The pictures of these shadows are out of date.
    pub(crate) fn outdate_silhouette_shadows(&mut self, shadow_indices: &[usize]) {
        for &index in shadow_indices {
            if let Some(outdated) = self.silhouette_shadows_outdated.get_mut(index) {
                *outdated = true;
            }
        }
    }

    /// The pictures of the shadows of what has these vertices are out of date.
    pub(crate) fn outdate_silhouette_shadows_of_vertices(&mut self, ranges: &[(usize, usize)]) {
        for (shadow, outdated) in self
            .silhouette_shadows
            .iter()
            .zip(&mut self.silhouette_shadows_outdated)
        {
            *outdated = *outdated || silhouette_shadow_source_intersects_ranges(shadow, ranges);
        }
    }

    /// Brings the shadows about to be seen up to date: draws their pictures and finds what they
    /// fall on. However often a model has moved since the last frame, this is done once. Returns
    /// whether any round shadows have changed.
    pub(crate) fn renew_shadows(&mut self, queue: &crate::FrameQueue) -> bool {
        let is_set = |flags: &[bool], index: usize| flags.get(index) == Some(&true);
        let due = self
            .active_silhouette_shadow_indices
            .iter()
            .copied()
            .filter(|&index| {
                is_set(&self.silhouette_shadows_outdated, index)
                    || is_set(&self.silhouette_receivers_outdated, index)
            })
            .collect::<Vec<_>>();
        let moved_things = self.take_things_to_move_shadowblobs_of();
        if due.is_empty() && moved_things.is_empty() {
            return false;
        }
        let mut drawings = std::mem::take(&mut self.silhouette_shadow_drawings);
        if drawings.len() < due.len() {
            drawings.resize_with(due.len(), Default::default);
        }
        let (receivers, shadowblobs) = rayon::join(
            || self.draw_silhouette_shadows(&due, &mut drawings),
            || self.world_shadowblobs_of_things(&moved_things),
        );

        for ((index, drawing), receivers) in due.into_iter().zip(&drawings).zip(receivers) {
            if std::mem::take(&mut self.silhouette_shadows_outdated[index])
                && let Some(mask) = self.silhouette_shadow_masks.get(index)
            {
                write_silhouette_shadow_mask(queue, &mask.texture, &drawing.mask);
            }
            if let Some(receivers) = receivers {
                self.silhouette_shadow_receiver_ranges[index] = receivers;
                self.silhouette_receivers_outdated[index] = false;
            }
        }
        self.silhouette_shadow_drawings = drawings;

        let shown = &mut self.blueprint.world_shadowblobs;
        shown.retain(|shadow| !moved_things.contains(&shadow.thing_index));
        shown.extend(shadowblobs);
        shown.truncate(re_scene::upload::MAX_WORLD_SHADOWBLOB_DRAWS);
        !moved_things.is_empty()
    }

    /// Draws those of these full shadows whose pictures are out of date, each into its own of
    /// `drawings`. Returns what those that have moved fall on.
    fn draw_silhouette_shadows(
        &self,
        indices: &[usize],
        drawings: &mut [SilhouetteShadowDrawing],
    ) -> Vec<Option<Vec<(u32, u32)>>> {
        indices
            .par_iter()
            .zip(drawings)
            .map(|(&index, drawing)| {
                let shadow = &self.silhouette_shadows[index];
                if self.silhouette_shadows_outdated[index] {
                    drawing.draw(
                        shadow,
                        &self.parts_without_shadow,
                        &self.model_vertices,
                        &self.model_indices,
                    );
                }
                self.silhouette_receivers_outdated[index].then(|| {
                    silhouette_shadow_receiver_ranges(
                        shadow,
                        &self.blueprint.world_shadow_receivers,
                        &self.shadow_receivers_by_sector,
                        self.blueprint.visual.shadow_height,
                        &self.blueprint.sector_topology,
                        caster_sector(&self.blueprint.world_shadow_casters, shadow.thing_index),
                    )
                })
            })
            .collect()
    }

    fn world_shadowblobs_of_things(
        &self,
        things: &BTreeSet<usize>,
    ) -> Vec<re_scene::WorldShadowblobUpload> {
        let sources = self
            .blueprint
            .world_shadow_sources
            .iter()
            .copied()
            .filter(|source| things.contains(&source.thing_index))
            .collect::<Vec<_>>();
        re_scene::upload::world_shadowblobs_for_runtime_sources(
            &sources,
            &self.blueprint.world_shadow_receivers,
            &self.world_vertices,
            self.blueprint.visual.shadow_height,
        )
    }

    pub(crate) fn select_active_silhouette_shadows(
        &self,
        camera_position: [f32; 3],
        camera_focus: [f32; 3],
        camera_forward: [f32; 3],
    ) -> Vec<usize> {
        let eye = glam::Vec3::from_array(camera_position);
        let focus = glam::Vec3::from_array(camera_focus);
        let forward = glam::Vec3::from_array(camera_forward)
            .try_normalize()
            .unwrap_or(glam::Vec3::Y);
        let mut visible = Vec::new();
        let mut fallback = Vec::new();

        for (index, shadow) in self.silhouette_shadows.iter().enumerate() {
            let center = glam::Vec3::from_array(shadow.center);
            if !center.is_finite() || !shadow.radius.is_finite() || shadow.alpha <= 0.0 {
                continue;
            }
            let to_center = center - eye;
            if !shadow_distance_allows(
                shadow.center,
                camera_position,
                self.blueprint.visual.shadow_full_distance,
            ) {
                continue;
            }
            let focus_distance_sq = if focus.is_finite() {
                center.distance_squared(focus)
            } else {
                to_center.length_squared()
            };
            let distance_sq = to_center.length_squared();
            if !distance_sq.is_finite() {
                continue;
            }
            let depth = to_center.dot(forward);
            let lateral_sq = (to_center - forward * depth).length_squared();
            let visible_in_camera = depth >= -SILHOUETTE_SHADOW_NEAR_BEHIND_CAMERA
                && lateral_sq
                    <= (depth.max(1.0) * SILHOUETTE_SHADOW_FOV_TAN + shadow.radius + 64.0).powi(2);
            if visible_in_camera {
                visible.push((focus_distance_sq, index));
            } else {
                fallback.push((focus_distance_sq, index));
            }
        }

        visible.sort_by(|left, right| left.0.total_cmp(&right.0));
        fallback.sort_by(|left, right| left.0.total_cmp(&right.0));

        let mut active = Vec::new();
        for (_, index) in visible.into_iter().chain(fallback) {
            if active.len() >= MAX_ACTIVE_SILHOUETTE_SHADOW_DRAWS {
                break;
            }
            if !self.should_accept_active_silhouette_shadow(&active, index) {
                continue;
            }
            active.push(index);
        }
        active
    }

    pub(crate) fn should_accept_active_silhouette_shadow(
        &self,
        active_indices: &[usize],
        candidate_index: usize,
    ) -> bool {
        let Some(candidate) = self.silhouette_shadows.get(candidate_index) else {
            return false;
        };
        let mut same_thing_count = 0usize;
        for active_index in active_indices {
            let Some(active) = self.silhouette_shadows.get(*active_index) else {
                continue;
            };
            if active.thing_index != candidate.thing_index
                || active.thing_guid != candidate.thing_guid
            {
                continue;
            }
            // Every light a thing keeps casts its own shadow, even when two of them
            // project to nearly the same place.
            same_thing_count += 1;
            if same_thing_count >= self.max_thing_shadows {
                return false;
            }
        }
        true
    }
}
