//! Frustum and portal visibility.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SceneFrustum {
    pub(crate) planes: [FrustumPlane; 6],
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct FrustumPlane {
    pub(crate) normal: glam::Vec3,
    pub(crate) distance: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PortalScreenRect {
    pub(crate) min: glam::Vec2,
    pub(crate) max: glam::Vec2,
}

pub(crate) fn render_sector_at(
    topology: &[re_scene::RenderLevelSectorTopologyPlan],
    point: [f32; 3],
) -> Option<u32> {
    topology
        .iter()
        .position(|sector| {
            sector.containment_planes.iter().all(|plane| {
                glam::Vec3::from_array(plane.normal).dot(glam::Vec3::from_array(point))
                    - plane.distance
                    >= 0.0
            })
        })
        .map(|index| index as u32)
}

pub(crate) fn portal_visible_sector_set(
    topology: &[re_scene::RenderLevelSectorTopologyPlan],
    camera_position: [f32; 3],
    view_projection: [[f32; 4]; 4],
) -> BTreeSet<u32> {
    let Some(start_sector) = render_sector_at(topology, camera_position) else {
        return BTreeSet::new();
    };
    let matrix = glam::Mat4::from_cols_array_2d(&view_projection);
    let camera = glam::Vec3::from_array(camera_position);
    let mut visible = BTreeSet::new();
    let mut best_rects = vec![None; topology.len()];
    portal_visible_sector_recursive(
        topology,
        start_sector as usize,
        camera,
        matrix,
        PortalScreenRect::FULL,
        &mut best_rects,
        &mut visible,
    );
    visible
}

pub(crate) fn portal_visible_sector_recursive(
    topology: &[re_scene::RenderLevelSectorTopologyPlan],
    sector_index: usize,
    camera_position: glam::Vec3,
    view_projection: glam::Mat4,
    clip_rect: PortalScreenRect,
    best_rects: &mut [Option<PortalScreenRect>],
    visible: &mut BTreeSet<u32>,
) {
    let Some(sector) = topology.get(sector_index) else {
        return;
    };
    // Seen through several doorways, a sector is looked through again in all that they span
    // together: what lies between them counts as seen from here on.
    let clip_rect = match best_rects[sector_index] {
        Some(previous) => {
            let both = PortalScreenRect {
                min: previous.min.min(clip_rect.min),
                max: previous.max.max(clip_rect.max),
            };
            if both == previous {
                return;
            }
            both
        }
        None => clip_rect,
    };
    best_rects[sector_index] = Some(clip_rect);
    visible.insert(sector_index as u32);

    for portal in &sector.portals {
        let Some(linked_sector) = portal.linked_sector_index.map(|index| index as usize) else {
            continue;
        };
        if linked_sector >= topology.len() || linked_sector == sector_index {
            continue;
        }
        let normal = glam::Vec3::from_array(portal.plane_normal);
        let origin = glam::Vec3::from_array(portal.plane_point);
        let distance = (camera_position - origin).dot(normal);
        if distance < 0.0 {
            continue;
        }
        // An eye in the doorway sees through it all around.
        let portal_rect = if distance < 0.1 {
            Some(clip_rect)
        } else {
            // What is too near to be drawn is still looked through.
            let matrix = view_projection;
            clipped_screen_rect(portal.vertices, matrix, clip_rect, &[ClipPlane::WPositive])
        };
        let Some(portal_rect) = portal_rect else {
            continue;
        };
        portal_visible_sector_recursive(
            topology,
            linked_sector,
            camera_position,
            view_projection,
            portal_rect,
            best_rects,
            visible,
        );
    }
}

pub(crate) fn portal_screen_rect(
    vertices: [[f32; 3]; 4],
    view_projection: glam::Mat4,
    parent: PortalScreenRect,
) -> Option<PortalScreenRect> {
    let depth = [ClipPlane::WPositive, ClipPlane::Near, ClipPlane::Far];
    clipped_screen_rect(vertices, view_projection, parent, &depth)
}

fn clipped_screen_rect(
    vertices: [[f32; 3]; 4],
    view_projection: glam::Mat4,
    parent: PortalScreenRect,
    depth: &[ClipPlane],
) -> Option<PortalScreenRect> {
    let mut polygon = vertices
        .into_iter()
        .map(|position| view_projection * glam::Vec3::from_array(position).extend(1.0))
        .collect::<Vec<_>>();
    let sides = [
        ClipPlane::Left(parent.min.x),
        ClipPlane::Right(parent.max.x),
        ClipPlane::Bottom(parent.min.y),
        ClipPlane::Top(parent.max.y),
    ];
    for plane in depth.iter().copied().chain(sides) {
        polygon = clip_homogeneous_polygon(&polygon, plane);
        if polygon.is_empty() {
            return None;
        }
    }
    let mut min = glam::Vec2::splat(f32::INFINITY);
    let mut max = glam::Vec2::splat(f32::NEG_INFINITY);
    for vertex in polygon {
        if !vertex.is_finite() || vertex.w <= 1.0e-6 {
            continue;
        }
        let ndc = vertex.truncate().truncate() / vertex.w;
        min = min.min(ndc);
        max = max.max(ndc);
    }
    if !min.is_finite() || !max.is_finite() {
        return None;
    }
    PortalScreenRect { min, max }.intersect(parent)
}

impl SceneRenderPipeline {
    pub(crate) fn visible_draw_item_count(&self) -> usize {
        self.draw_plan
            .items
            .iter()
            .filter(|item| item.index_count != 0 && self.draw_item_is_visible(item))
            .count()
    }

    pub(crate) fn draw_item_is_visible(&self, item: &SceneDrawItem) -> bool {
        if item.pipeline.is_reflective() {
            return self.mirror.surfaces_in_sight.contains(&item.draw_index);
        }
        self.draw_item_is_in_frustum(item, self.current_frustum.as_ref())
    }

    pub(crate) fn draw_item_is_in_frustum(
        &self,
        item: &SceneDrawItem,
        frustum: Option<&SceneFrustum>,
    ) -> bool {
        if item.pipeline == RenderPipelineKind::Sky {
            return true;
        }
        if self.draw_item_is_hidden_model(item) {
            return false;
        }
        let Some(frustum) = frustum else {
            return true;
        };
        self.resources
            .blueprint
            .draw_bounds
            .get(item.draw_index)
            .and_then(|bounds| *bounds)
            .is_none_or(|bounds| frustum.bounds_visible(bounds))
    }

    /// The items of the draw plan in the order they are drawn in for a view: see-through ones
    /// come the farthest first, the others where the plan has them.
    pub(crate) fn draw_item_order(&self, frustum: Option<&SceneFrustum>) -> Vec<usize> {
        let items = &self.draw_plan.items;
        let mut order = (0..items.len()).collect::<Vec<_>>();
        let Some(frustum) = frustum else {
            return order;
        };
        let Some(first) = items.iter().position(|item| item.see_through) else {
            return order;
        };
        let count = items[first..]
            .iter()
            .take_while(|item| item.see_through)
            .count();
        let depth = |index: usize| {
            self.resources
                .blueprint
                .draw_bounds
                .get(items[index].draw_index)
                .copied()
                .flatten()
                .map_or(f32::INFINITY, |bounds| frustum.nearest_depth(bounds))
        };
        // The layers of one surface are as far as each other and so keep their order.
        order[first..first + count].sort_by(|a, b| depth(*b).total_cmp(&depth(*a)));
        order
    }

    pub(crate) fn sphere_is_visible(&self, center: [f32; 3], radius: f32) -> bool {
        self.current_frustum
            .as_ref()
            .is_none_or(|frustum| frustum.sphere_visible(center, radius))
    }

    pub(crate) fn visible_model_drawable_indices(&self) -> Option<BTreeSet<usize>> {
        self.current_frustum.as_ref()?;
        let in_mirror = |item| {
            let mirror = self.mirror.view.as_ref();
            mirror.is_some_and(|view| self.draw_item_is_in_frustum(item, view.frustum.as_ref()))
        };
        let mut indices = BTreeSet::new();
        for item in &self.draw_plan.items {
            let Some(drawable_index) = self.model_drawable_index_for_draw_item(item) else {
                continue;
            };
            if item.index_count != 0
                && !indices.contains(&drawable_index)
                && (self.draw_item_is_visible(item) || in_mirror(item))
            {
                indices.insert(drawable_index);
            }
        }
        Some(indices)
    }
}
