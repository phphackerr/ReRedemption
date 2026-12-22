//! Shadow passes.

use super::*;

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
    let mut rgba = vec![0u8; SILHOUETTE_SHADOW_MASK_SIZE * SILHOUETTE_SHADOW_MASK_SIZE * 4];
    let mut mask = vec![0u8; SILHOUETTE_SHADOW_MASK_SIZE * SILHOUETTE_SHADOW_MASK_SIZE];
    let mut projected = Vec::new();
    rasterize_silhouette_shadow_mask_from_model_into(
        shadow,
        model_vertices,
        model_indices,
        &mut rgba,
        &mut mask,
        &mut projected,
    );
    rgba
}

pub(crate) fn silhouette_shadow_source_intersects_ranges(
    shadow: &SilhouetteShadowUpload,
    ranges: &[(usize, usize)],
) -> bool {
    if !shadow.source_ranges.is_empty() {
        return shadow.source_ranges.iter().any(|source| {
            let source_start = source.vertex_base as usize;
            let source_end = source_start.saturating_add(source.vertex_count as usize);
            ranges.iter().any(|&(range_start, range_end)| {
                source_start < range_end && range_start < source_end
            })
        });
    }
    let source_start = shadow.source_vertex_base as usize;
    let source_end = source_start.saturating_add(shadow.source_vertex_count as usize);
    ranges
        .iter()
        .any(|&(range_start, range_end)| source_start < range_end && range_start < source_end)
}

pub(crate) fn rasterize_silhouette_shadow_mask_from_model_into(
    shadow: &SilhouetteShadowUpload,
    model_vertices: &[ModelUploadVertex],
    model_indices: &[u32],
    rgba: &mut [u8],
    mask: &mut [u8],
    projected: &mut Vec<glam::Vec2>,
) {
    rgba.fill(0);
    mask.fill(0);
    projected.clear();
    if rgba.len() != SILHOUETTE_SHADOW_MASK_SIZE * SILHOUETTE_SHADOW_MASK_SIZE * 4
        || mask.len() != SILHOUETTE_SHADOW_MASK_SIZE * SILHOUETTE_SHADOW_MASK_SIZE
    {
        return;
    }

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
    let fallback_range = re_scene::upload::SilhouetteShadowSourceRangeUpload {
        vertex_base: shadow.source_vertex_base,
        vertex_count: shadow.source_vertex_count,
        first_index: shadow.source_first_index,
        index_count: shadow.source_index_count,
        two_sided: true,
        shadow_indices: None,
    };
    let source_ranges: &[re_scene::upload::SilhouetteShadowSourceRangeUpload] =
        if shadow.source_ranges.is_empty() {
            std::slice::from_ref(&fallback_range)
        } else {
            &shadow.source_ranges
        };
    for source in source_ranges {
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

    for y in 0..SILHOUETTE_SHADOW_MASK_SIZE {
        for x in 0..SILHOUETTE_SHADOW_MASK_SIZE {
            let alpha = mask[y * SILHOUETTE_SHADOW_MASK_SIZE + x];
            if alpha == 0 {
                continue;
            }
            let offset = (y * SILHOUETTE_SHADOW_MASK_SIZE + x) * 4;
            rgba[offset] = 255;
            rgba[offset + 1] = 255;
            rgba[offset + 2] = 255;
            rgba[offset + 3] = alpha;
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
    let start = shadow.source_vertex_base as usize;
    let end = start.saturating_add(shadow.source_vertex_count as usize);
    let Some(vertices) = model_vertices.get(start..end) else {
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
    queue: &wgpu::Queue,
    scene_name: &str,
    index: usize,
    rgba: &[u8],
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
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some((SILHOUETTE_SHADOW_MASK_SIZE * 4) as u32),
            rows_per_image: Some(SILHOUETTE_SHADOW_MASK_SIZE as u32),
        },
        wgpu::Extent3d {
            width: SILHOUETTE_SHADOW_MASK_SIZE as u32,
            height: SILHOUETTE_SHADOW_MASK_SIZE as u32,
            depth_or_array_layers: 1,
        },
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    GpuSilhouetteShadowMask { texture, view }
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
                self.rebuild_world_shadowblob_membership_for_thing_indices(&changed_things);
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
            self.rebuild_world_shadowblob_membership_for_things(updates);
        }
    }

    pub(crate) fn rebuild_world_shadowblob_membership_for_things(
        &mut self,
        updates: &[(usize, glam::Vec3)],
    ) {
        let changed_things = updates
            .iter()
            .map(|(thing_index, _)| *thing_index)
            .collect::<BTreeSet<_>>();
        self.rebuild_world_shadowblob_membership_for_thing_indices(&changed_things);
    }

    pub(crate) fn rebuild_world_shadowblob_membership_for_thing_indices(
        &mut self,
        changed_things: &BTreeSet<usize>,
    ) {
        if changed_things.is_empty() {
            return;
        }
        self.blueprint
            .world_shadowblobs
            .retain(|shadow| !changed_things.contains(&shadow.thing_index));
        let moved_sources = self
            .blueprint
            .world_shadow_sources
            .iter()
            .copied()
            .filter(|source| changed_things.contains(&source.thing_index))
            .collect::<Vec<_>>();
        if moved_sources.is_empty() {
            return;
        }
        let remaining_capacity = re_scene::upload::MAX_WORLD_SHADOWBLOB_DRAWS
            .saturating_sub(self.blueprint.world_shadowblobs.len());
        if remaining_capacity == 0 {
            return;
        }
        let mut moved_shadowblobs = re_scene::upload::world_shadowblobs_for_runtime_sources(
            &moved_sources,
            &self.blueprint.world_shadow_receivers,
            &self.world_vertices,
            self.blueprint.visual.shadow_height,
        );
        moved_shadowblobs.truncate(remaining_capacity);
        self.blueprint.world_shadowblobs.extend(moved_shadowblobs);
    }

    pub fn update_rough_shadow_light_styles(
        &mut self,
        queue: &wgpu::Queue,
        light_styles: &re_scene::LightStyleRuntime,
    ) -> (usize, Vec<usize>) {
        self.reselect_rough_shadow_sources_for_current_active_sectors(queue, light_styles)
    }

    pub fn update_rough_shadow_active_sectors(
        &mut self,
        queue: &wgpu::Queue,
        active_sectors: &BTreeSet<u32>,
        light_styles: &re_scene::LightStyleRuntime,
    ) -> (usize, Vec<usize>) {
        if active_sectors.is_empty() {
            return (0, Vec::new());
        }
        self.active_shadow_sectors = active_sectors.clone();
        self.reselect_rough_shadow_sources_for_current_active_sectors(queue, light_styles)
    }

    pub(crate) fn current_active_shadow_lights(&self) -> Vec<WorldDynamicLightUpload> {
        if self.active_shadow_sectors.is_empty() {
            return self.blueprint.shadow_lights.clone();
        }
        shadow_lights_for_active_sectors(&self.blueprint.shadow_lights, &self.active_shadow_sectors)
    }

    pub(crate) fn reselect_rough_shadow_sources_for_current_active_sectors(
        &mut self,
        queue: &wgpu::Queue,
        light_styles: &re_scene::LightStyleRuntime,
    ) -> (usize, Vec<usize>) {
        if self.blueprint.visual.shadow_mode <= 1 {
            return (0, Vec::new());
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
        let changed_count = changed.len();
        if changed_count != 0 {
            self.rebuild_world_shadowblob_membership_for_thing_indices(&changed);
        }
        let (changed_silhouette_slots, mask_changed_slots) =
            self.sync_silhouette_shadow_sources_from_rough_for_things(&changed);
        self.rerasterize_silhouette_shadow_masks_for_indices(queue, &mask_changed_slots);
        (changed_count, changed_silhouette_slots)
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
        for thing_index in changed_things {
            self.recompute_silhouette_shadow_receivers_for_thing(thing_index);
        }
        changed_shadow_indices.sort_unstable();
        changed_shadow_indices.dedup();
        mask_changed_shadow_indices.sort_unstable();
        mask_changed_shadow_indices.dedup();
        (changed_shadow_indices, mask_changed_shadow_indices)
    }

    pub(crate) fn rerasterize_silhouette_shadow_masks_for_indices(
        &mut self,
        queue: &wgpu::Queue,
        shadow_indices: &[usize],
    ) -> bool {
        if shadow_indices.is_empty() {
            return false;
        }
        let model_vertices = &self.model_vertices;
        let model_indices = &self.model_indices;
        let mut updated = false;
        for &shadow_index in shadow_indices {
            let Some(shadow) = self.silhouette_shadows.get(shadow_index) else {
                continue;
            };
            if shadow.alpha <= 0.0 {
                continue;
            }
            let Some(mask) = self.silhouette_shadow_masks.get(shadow_index) else {
                continue;
            };
            rasterize_silhouette_shadow_mask_from_model_into(
                shadow,
                model_vertices,
                model_indices,
                &mut self.silhouette_shadow_rgba_scratch,
                &mut self.silhouette_shadow_mask_scratch,
                &mut self.silhouette_shadow_projected_scratch,
            );
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &mask.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &self.silhouette_shadow_rgba_scratch,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some((SILHOUETTE_SHADOW_MASK_SIZE * 4) as u32),
                    rows_per_image: Some(SILHOUETTE_SHADOW_MASK_SIZE as u32),
                },
                wgpu::Extent3d {
                    width: SILHOUETTE_SHADOW_MASK_SIZE as u32,
                    height: SILHOUETTE_SHADOW_MASK_SIZE as u32,
                    depth_or_array_layers: 1,
                },
            );
            updated = true;
        }
        updated
    }

    pub(crate) fn recompute_silhouette_shadow_receivers_for_thing(&mut self, thing_index: usize) {
        let receivers = &self.blueprint.world_shadow_receivers;
        for (index, shadow) in self.silhouette_shadows.iter().enumerate() {
            if shadow.thing_index != thing_index {
                continue;
            }
            if let Some(ranges) = self.silhouette_shadow_receiver_ranges.get_mut(index) {
                *ranges = silhouette_shadow_receiver_ranges(
                    shadow,
                    receivers,
                    &self.shadow_receivers_by_sector,
                    self.blueprint.visual.shadow_height,
                    &self.blueprint.sector_topology,
                    caster_sector(&self.blueprint.world_shadow_casters, thing_index),
                );
            }
        }
    }

    pub fn update_silhouette_shadows_for_camera(
        &mut self,
        queue: &wgpu::Queue,
        camera_position: [f32; 3],
        camera_focus: [f32; 3],
        camera_forward: [f32; 3],
        animation_time_ms: u64,
    ) -> bool {
        if self.silhouette_shadows.is_empty() {
            return false;
        }
        let active =
            self.select_active_silhouette_shadows(camera_position, camera_focus, camera_forward);
        self.active_silhouette_shadow_indices = active;
        self.update_active_silhouette_shadows(queue, animation_time_ms, false, None)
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

    pub(crate) fn update_active_silhouette_shadows(
        &mut self,
        queue: &wgpu::Queue,
        animation_time_ms: u64,
        force: bool,
        changed_model_vertex_ranges: Option<&[(usize, usize)]>,
    ) -> bool {
        if self.active_silhouette_shadow_indices.is_empty() {
            return false;
        }

        let model_vertices = &self.model_vertices;
        let model_indices = &self.model_indices;
        let mut updated = false;
        for shadow_index in &self.active_silhouette_shadow_indices {
            let last_update_ms = self
                .silhouette_shadow_last_update_ms
                .get(*shadow_index)
                .copied()
                .flatten();
            if !force && last_update_ms == Some(animation_time_ms) {
                continue;
            }
            if let Some(shadow) = self.silhouette_shadows.get(*shadow_index) {
                // A mask never drawn yet may hold another shadow's picture.
                if !force
                    && last_update_ms.is_some()
                    && let Some(ranges) = changed_model_vertex_ranges
                    && !silhouette_shadow_source_intersects_ranges(shadow, ranges)
                {
                    if let Some(last) = self.silhouette_shadow_last_update_ms.get_mut(*shadow_index)
                    {
                        *last = Some(animation_time_ms);
                    }
                    continue;
                }
                if let Some(mask) = self.silhouette_shadow_masks.get(*shadow_index) {
                    rasterize_silhouette_shadow_mask_from_model_into(
                        shadow,
                        model_vertices,
                        model_indices,
                        &mut self.silhouette_shadow_rgba_scratch,
                        &mut self.silhouette_shadow_mask_scratch,
                        &mut self.silhouette_shadow_projected_scratch,
                    );
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &mask.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        &self.silhouette_shadow_rgba_scratch,
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some((SILHOUETTE_SHADOW_MASK_SIZE * 4) as u32),
                            rows_per_image: Some(SILHOUETTE_SHADOW_MASK_SIZE as u32),
                        },
                        wgpu::Extent3d {
                            width: SILHOUETTE_SHADOW_MASK_SIZE as u32,
                            height: SILHOUETTE_SHADOW_MASK_SIZE as u32,
                            depth_or_array_layers: 1,
                        },
                    );
                }
                updated = true;
                if let Some(last) = self.silhouette_shadow_last_update_ms.get_mut(*shadow_index) {
                    *last = Some(animation_time_ms);
                }
            }
        }
        if !updated {
            return false;
        }
        true
    }
}
