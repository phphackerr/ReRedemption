//! Marks left on the surfaces of the world: scorches, bullet holes and splashes of blood.

use super::*;
use crate::gpu_upload::outline_within_reach;
use crate::{WorldShadowReceiverUpload, WorldUploadVertex};

/// How far a mark stands off the surface it lies on.
const MARK_LIFT: f32 = 0.2;
/// The most surfaces one mark spreads over.
const MAX_MARKED_SURFACES: usize = 256;
/// The most corners a piece of a mark can have.
const MAX_MARK_CORNERS: usize = 64;
/// How far behind a surface a point still counts as before it.
const BEHIND_TOLERANCE: f32 = 0.1;

/// What leaves a mark: a square picture thrown at the surfaces around a point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkThrow<'a> {
    pub position: [f32; 3],
    /// The way the picture faces. Surfaces facing elsewhere show it turned with them.
    pub facing: [f32; 3],
    pub yaw_degrees: f32,
    pub size: f32,
    pub material_name: &'a str,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MarkCorner {
    pub position: [f32; 3],
    pub uv: [f32; 2],
}

/// The part of a mark that lies on one surface.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceMark {
    pub corners: Vec<MarkCorner>,
    /// The plane of the surface.
    pub plane: [f32; 4],
    pub material_name: String,
    /// How much of it is left, from 1 down to 0 as it goes away.
    pub strength: f32,
}

/// The marks of a scene as they are drawn.
#[derive(Debug, Default)]
pub(crate) struct SceneMarks {
    marks: Vec<SurfaceMark>,
    vertices: Option<wgpu::Buffer>,
    /// The vertices of each material's marks.
    draws: Vec<(String, std::ops::Range<u32>)>,
}

/// The sectors a point reaches into: its own and those behind the portals it stands before.
pub(crate) fn sectors_in_reach(
    topology: &[re_scene::RenderLevelSectorTopologyPlan],
    start: u32,
    point: glam::Vec3,
    reach: f32,
) -> Vec<u32> {
    let mut sectors = vec![start];
    let mut next = 0;
    while let Some(&sector) = sectors.get(next) {
        next += 1;
        let portals = topology.get(sector as usize).map(|plan| &plan.portals);
        for portal in portals.into_iter().flatten() {
            let ahead = (point - glam::Vec3::from_array(portal.plane_point))
                .dot(glam::Vec3::from_array(portal.plane_normal));
            if let Some(linked) = portal.linked_sector_index
                && (0.0..reach).contains(&ahead)
                && !sectors.contains(&linked)
            {
                sectors.push(linked);
            }
        }
    }
    sectors
}

/// Whether a surface is before a point and the sphere of `reach` around the point touches it.
pub(crate) fn surface_in_reach(
    outline: &[[f32; 3]],
    plane: [f32; 4],
    point: glam::Vec3,
    reach: f32,
) -> bool {
    let normal = glam::Vec3::new(plane[0], plane[1], plane[2]);
    let height = point.dot(normal) - plane[3];
    if !(-BEHIND_TOLERANCE..reach).contains(&height) {
        return false;
    }
    let spread = (reach * reach - height * height).sqrt();
    outline_within_reach(outline, normal, point - normal * height, spread)
}

/// Three axes at right angles, the second of them `up`.
fn axes_about(up: glam::Vec3) -> glam::Mat3 {
    match glam::Vec3::new(up.y, -up.x, 0.0).try_normalize() {
        Some(right) => glam::Mat3::from_cols(right, up, right.cross(up)),
        None => {
            let ahead = glam::Vec3::new(0.0, -up.z, up.y).normalize_or_zero();
            glam::Mat3::from_cols(up.cross(ahead), up, ahead)
        }
    }
}

/// A corner of a picture on a surface: where along the surface it is and what of the picture is
/// there.
#[derive(Debug, Clone, Copy)]
struct FlatCorner {
    at: glam::Vec2,
    uv: glam::Vec2,
}

impl FlatCorner {
    fn toward(self, other: Self, part: f32) -> Self {
        Self {
            at: self.at.lerp(other.at, part),
            uv: self.uv.lerp(other.uv, part),
        }
    }
}

/// Cuts off what of a picture is past the edges of a convex outline.
fn cut_to_outline(mut picture: Vec<FlatCorner>, outline: &[glam::Vec2]) -> Vec<FlatCorner> {
    let edges = || outline.iter().zip(outline.iter().cycle().skip(1));
    let turn: f32 = edges().map(|(from, to)| from.perp_dot(*to)).sum();
    for (from, to) in edges() {
        let inside = |corner: &FlatCorner| (*to - *from).perp_dot(corner.at - *from) * turn;
        let mut cut = Vec::with_capacity(picture.len() + 1);
        for (index, corner) in picture.iter().enumerate() {
            let next = &picture[(index + 1) % picture.len()];
            let (here, there) = (inside(corner), inside(next));
            if here >= 0.0 {
                cut.push(*corner);
            }
            if (here >= 0.0) != (there >= 0.0) {
                cut.push(corner.toward(*next, here / (here - there)));
            }
        }
        picture = cut;
        if picture.len() < 3 {
            return Vec::new();
        }
    }
    picture
}

impl MarkThrow<'_> {
    /// The part of the mark on a surface.
    fn piece_on(&self, outline: &[[f32; 3]], plane: [f32; 4]) -> Option<Vec<MarkCorner>> {
        let point = glam::Vec3::from_array(self.position);
        let normal = glam::Vec3::new(plane[0], plane[1], plane[2]);
        let foot = point - normal * (point.dot(normal) - plane[3]);
        let throw = axes_about(glam::Vec3::from_array(self.facing).try_normalize()?);
        // The axes of the surface as the picture's own axes see it, back among those of the world.
        let surface = throw * axes_about(throw.transpose() * normal);
        let (right, ahead) = (surface.x_axis, surface.z_axis);
        let flat = |place: glam::Vec3| glam::Vec2::new(place.dot(right), place.dot(ahead));

        let aside = throw.transpose() * (point - foot);
        let center = flat(foot) + glam::Vec2::new(aside.x, aside.z);
        let (sin, cos) = self.yaw_degrees.to_radians().sin_cos();
        let half = self.size * 0.5;
        let picture = [(1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
            .into_iter()
            .zip([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
            .map(|((x, z), uv)| {
                let (x, z) = (x * half, z * half);
                FlatCorner {
                    at: center + glam::Vec2::new(cos * x + sin * z, cos * z - sin * x),
                    uv: uv.into(),
                }
            })
            .collect();
        let outline = outline
            .iter()
            .map(|corner| flat(glam::Vec3::from_array(*corner)))
            .collect::<Vec<_>>();
        let cut = cut_to_outline(picture, &outline);
        if !(3..=MAX_MARK_CORNERS).contains(&cut.len()) {
            return None;
        }
        let lifted = normal * (plane[3] + MARK_LIFT);
        Some(
            cut.into_iter()
                .map(|corner| MarkCorner {
                    position: (right * corner.at.x + ahead * corner.at.y + lifted).to_array(),
                    uv: corner.uv.to_array(),
                })
                .collect(),
        )
    }

    pub(crate) fn pieces(
        &self,
        receivers: &[WorldShadowReceiverUpload],
        by_sector: &[Vec<u32>],
        topology: &[re_scene::RenderLevelSectorTopologyPlan],
    ) -> Vec<SurfaceMark> {
        let point = glam::Vec3::from_array(self.position);
        let facing = glam::Vec3::from_array(self.facing);
        if !(point.is_finite() && facing.is_finite() && self.size > 0.0 && self.size.is_finite()) {
            return Vec::new();
        }
        // What has just hit a wall may be on either side of it.
        let Some(sector) = re_scene::containing_sector_index(topology, self.position, None)
            .or_else(|| {
                let before = (point + facing).to_array();
                re_scene::containing_sector_index(topology, before, None)
            })
        else {
            return Vec::new();
        };
        let height = |receiver: &WorldShadowReceiverUpload| {
            let [x, y, z, distance] = receiver.plane;
            point.dot(glam::Vec3::new(x, y, z)) - distance
        };
        let mut near = sectors_in_reach(topology, sector, point, self.size)
            .into_iter()
            .filter_map(|sector| by_sector.get(sector as usize))
            .flatten()
            .filter_map(|&index| receivers.get(index as usize))
            .filter(|receiver| {
                receiver.takes_marks
                    && surface_in_reach(&receiver.outline, receiver.plane, point, self.size)
            })
            .collect::<Vec<_>>();
        near.sort_by(|left, right| height(left).total_cmp(&height(right)));
        near.truncate(MAX_MARKED_SURFACES);
        near.into_iter()
            .filter_map(|receiver| {
                Some(SurfaceMark {
                    corners: self.piece_on(&receiver.outline, receiver.plane)?,
                    plane: receiver.plane,
                    material_name: self.material_name.to_ascii_lowercase(),
                    strength: 1.0,
                })
            })
            .collect()
    }
}

impl SceneRenderPipeline {
    /// The surfaces something leaves a mark on.
    pub fn throw_mark(&self, throw: &MarkThrow) -> Vec<SurfaceMark> {
        if !self
            .shell_material_bind_groups
            .contains_key(&throw.material_name.to_ascii_lowercase())
        {
            return Vec::new();
        }
        throw.pieces(
            &self.resources.blueprint.world_shadow_receivers,
            &self.resources.shadow_receivers_by_sector,
            &self.resources.blueprint.sector_topology,
        )
    }

    /// Sets the marks to be seen, in place of the last ones.
    pub fn set_marks(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        mut marks: Vec<SurfaceMark>,
    ) {
        marks.sort_by(|left, right| left.material_name.cmp(&right.material_name));
        let mut vertices = Vec::new();
        let mut draws: Vec<(String, std::ops::Range<u32>)> = Vec::new();
        for mark in &marks {
            let first = vertices.len() as u32;
            let corner = |corner: &MarkCorner| WorldUploadVertex {
                position: corner.position,
                base_uv: corner.uv,
                facing_plane: mark.plane,
                color_rgba: [mark.strength, mark.strength, mark.strength, 1.0],
                ..WorldUploadVertex::default()
            };
            for pair in mark.corners.windows(2).skip(1) {
                vertices.extend([&mark.corners[0], &pair[0], &pair[1]].map(corner));
            }
            let end = vertices.len() as u32;
            match draws.last_mut() {
                Some((name, range)) if *name == mark.material_name => range.end = end,
                _ => draws.push((mark.material_name.clone(), first..end)),
            }
        }
        let bytes: &[u8] = bytemuck::cast_slice(&vertices);
        let buffer = self
            .marks
            .vertices
            .take()
            .filter(|buffer| buffer.size() >= bytes.len() as u64);
        self.marks.vertices = if bytes.is_empty() {
            None
        } else {
            let buffer = buffer.unwrap_or_else(|| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("ReRedemption surface marks"),
                    // Room for more, as marks seldom come alone.
                    size: (bytes.len() as u64).next_power_of_two(),
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            });
            queue.write_buffer(&buffer, 0, bytes);
            Some(buffer)
        };
        self.marks.draws = draws;
        self.marks.marks = marks;
    }

    pub fn marks(&self) -> &[SurfaceMark] {
        &self.marks.marks
    }

    /// Draws the marks over the solid surfaces of the world.
    pub(crate) fn encode_marks(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(vertices) = &self.marks.vertices else {
            return;
        };
        pass.set_vertex_buffer(0, vertices.slice(..));
        for (material, range) in &self.marks.draws {
            let Some(material) = self.shell_material_bind_groups.get(material) else {
                continue;
            };
            let Some(bind_group) = material
                .draw
                .selected_bind_group(self.animation_time_ms, &self.light_styles)
            else {
                continue;
            };
            pass.set_pipeline(if material.pipeline == ShellPipelineKind::SaturateDecal {
                &self.pipeline_set.tinting_mark_pipeline
            } else {
                &self.pipeline_set.darkening_mark_pipeline
            });
            pass.set_bind_group(1, bind_group, &[]);
            pass.draw(range.clone(), 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surface(corners: [[f32; 3]; 4], sector_index: u32) -> WorldShadowReceiverUpload {
        let [a, b, c, _] = corners.map(glam::Vec3::from_array);
        let normal = (b - a).cross(c - b).normalize();
        WorldShadowReceiverUpload {
            plane: normal.extend(a.dot(normal)).to_array(),
            outline: corners.to_vec(),
            sector_index,
            takes_marks: true,
            ..WorldShadowReceiverUpload::default()
        }
    }

    fn floor(from: f32, to: f32, sector: u32) -> WorldShadowReceiverUpload {
        let corners = [[from, -100.0], [to, -100.0], [to, 100.0], [from, 100.0]];
        surface(corners.map(|[x, y]| [x, y, 0.0]), sector)
    }

    fn sector(
        portals: Vec<re_scene::RenderLevelPortalPlan>,
    ) -> re_scene::RenderLevelSectorTopologyPlan {
        re_scene::RenderLevelSectorTopologyPlan {
            flags: 0,
            containment_planes: Vec::new(),
            portals,
        }
    }

    fn portal(linked: u32, x: f32, facing: f32) -> re_scene::RenderLevelPortalPlan {
        re_scene::RenderLevelPortalPlan {
            linked_sector_index: Some(linked),
            vertices: [[x, 0.0, 0.0]; 4],
            plane_point: [x, 0.0, 0.0],
            plane_normal: [facing, 0.0, 0.0],
        }
    }

    fn scorch(position: [f32; 3]) -> MarkThrow<'static> {
        MarkThrow {
            position,
            facing: [0.0, 0.0, 1.0],
            yaw_degrees: 0.0,
            size: 40.0,
            material_name: "BulletMark1",
        }
    }

    fn bounds(mark: &SurfaceMark) -> (glam::Vec3, glam::Vec3) {
        let corners = || {
            mark.corners
                .iter()
                .map(|it| glam::Vec3::from_array(it.position))
        };
        let low = corners().fold(glam::Vec3::MAX, glam::Vec3::min);
        (low, corners().fold(glam::Vec3::MIN, glam::Vec3::max))
    }

    fn close(left: glam::Vec3, right: [f32; 3]) -> bool {
        left.distance(right.into()) < 0.01
    }

    #[test]
    fn a_mark_lies_whole_on_a_wide_floor_and_is_cut_at_its_edge() {
        let receivers = [floor(-100.0, 100.0, 0)];
        let topology = [sector(Vec::new())];
        let leave = |at| scorch(at).pieces(&receivers, &[vec![0]], &topology);

        let marks = leave([10.0, 20.0, 5.0]);
        assert_eq!(marks.len(), 1);
        let (low, high) = bounds(&marks[0]);
        assert!(close(low, [-10.0, 0.0, 0.2]) && close(high, [30.0, 40.0, 0.2]));

        let marks = leave([90.0, 0.0, 5.0]);
        let (low, high) = bounds(&marks[0]);
        assert!(close(low, [70.0, -20.0, 0.2]) && close(high, [100.0, 20.0, 0.2]));
        // A quarter of the picture is past the edge.
        let across = |pick: fn(f32, f32) -> f32, first| {
            let along = |corner: &MarkCorner, axis: usize| corner.uv[axis];
            [0, 1].map(|axis| {
                marks[0]
                    .corners
                    .iter()
                    .map(|it| along(it, axis))
                    .fold(first, pick)
            })
        };
        let (low, high) = (across(f32::min, 1.0), across(f32::max, 0.0));
        let mut spans = [high[0] - low[0], high[1] - low[1]];
        spans.sort_by(f32::total_cmp);
        assert!((spans[0] - 0.75).abs() < 0.001 && (spans[1] - 1.0).abs() < 0.001);
    }

    #[test]
    fn a_mark_is_left_only_on_surfaces_near_and_before_it() {
        let ceiling = [
            [-100.0, -100.0],
            [-100.0, 100.0],
            [100.0, 100.0],
            [100.0, -100.0],
        ];
        let ceiling = surface(ceiling.map(|[x, y]| [x, y, 60.0]), 0);
        let mut glass = floor(-100.0, 100.0, 0);
        glass.takes_marks = false;
        let receivers = [floor(-100.0, 100.0, 0), ceiling, glass];
        let topology = [sector(Vec::new())];
        let count = |at| {
            let marks = scorch(at).pieces(&receivers, &[vec![0, 1, 2]], &topology);
            marks.len()
        };
        assert_eq!(count([0.0, 0.0, 5.0]), 1);
        assert_eq!(count([0.0, 0.0, 30.0]), 2);
        assert_eq!(count([0.0, 0.0, -5.0]), 0);
        // Beside the floor, farther than the mark can spread.
        assert_eq!(count([145.0, 0.0, 5.0]), 0);
    }

    #[test]
    fn a_mark_on_a_wall_keeps_the_way_up_of_what_left_it() {
        let wall = [
            [50.0, -100.0, 0.0],
            [50.0, -100.0, 100.0],
            [50.0, 100.0, 100.0],
            [50.0, 100.0, 0.0],
        ];
        let mut wall = surface(wall, 0);
        if wall.plane[0] > 0.0 {
            wall.plane = wall.plane.map(|it| -it);
        }
        let topology = [sector(Vec::new())];
        let throw = MarkThrow {
            facing: [-1.0, 0.0, 0.0],
            ..scorch([50.0, 0.0, 50.0])
        };
        let marks = throw.pieces(&[wall], &[vec![0]], &topology);
        let (low, high) = bounds(&marks[0]);
        assert!(close(low, [49.8, -20.0, 30.0]) && close(high, [49.8, 20.0, 70.0]));
    }

    #[test]
    fn a_mark_goes_through_the_portals_it_is_left_before() {
        let receivers = [
            floor(-100.0, 0.0, 0),
            floor(0.0, 100.0, 1),
            floor(0.0, 100.0, 2),
        ];
        let topology = [
            sector(vec![portal(1, 0.0, -1.0)]),
            sector(vec![portal(0, 0.0, 1.0)]),
            sector(Vec::new()),
        ];
        assert_eq!(
            sectors_in_reach(&topology, 0, [-10.0, 0.0, 5.0].into(), 40.0),
            [0, 1]
        );
        assert_eq!(
            sectors_in_reach(&topology, 0, [-50.0, 0.0, 5.0].into(), 40.0),
            [0]
        );
        let marks =
            scorch([-10.0, 0.0, 5.0]).pieces(&receivers, &[vec![0], vec![1], vec![2]], &topology);
        assert_eq!(marks.len(), 2);
    }
}
