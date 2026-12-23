use std::{
    cmp::Ordering,
    collections::{BTreeMap, BinaryHeap},
};

use crate::{floor_outline::FloorOutline, triangle_grid::TriangleGrid, walk_graph::WalkGraph};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerController {
    pub position: [f32; 3],
    pub yaw_radians: f32,
    pub move_speed: f32,
    pub(crate) run_multiplier: f32,
    pub radius: f32,
    pub height: f32,
    pub(crate) eye_height: f32,
    pub(crate) step_height: f32,
    pub(crate) snap_down: f32,
    pub grounded: bool,
    pub(crate) collision_enabled: bool,
}

impl PlayerController {
    pub fn new(position: [f32; 3]) -> Self {
        Self {
            position,
            yaw_radians: 0.0,
            move_speed: 95.0,
            run_multiplier: 1.8,
            radius: 14.0,
            height: 72.0,
            eye_height: 58.0,
            step_height: 22.0,
            snap_down: 96.0,
            grounded: false,
            collision_enabled: true,
        }
    }

    /// Sets how fast the player walks and runs, in units per second.
    pub fn set_move_speeds(&mut self, walk: f32, run: f32) {
        if walk.is_finite() && walk > 0.0 {
            self.move_speed = walk;
            if run.is_finite() && run > 0.0 {
                self.run_multiplier = run / walk;
            }
        }
    }

    pub fn eye_position(&self) -> [f32; 3] {
        [
            self.position[0],
            self.position[1],
            self.position[2] + self.eye_height,
        ]
    }

    pub fn snap_to_world(&mut self, world: &WorldCollisionMesh) -> Option<WorldFloorHit> {
        let [x, y, z] = self.position;
        let drop = self.snap_down.max(512.0);
        let hit = world
            .walk_floor_near(x, y, z, self.height, drop)
            .or_else(|| world.floor_at_xy_near(x, y, z, self.height, drop))?;
        self.position[2] = hit.z;
        self.grounded = true;
        Some(hit)
    }

    /// Where the player would stand (and in which sector) after walking straight to `to` with
    /// nothing but the level in the way, or `None` when a wall or a missing floor stops that
    /// walk.
    pub fn straight_walk_to(
        &self,
        world: &WorldCollisionMesh,
        to: [f32; 3],
    ) -> Option<([f32; 3], Option<u32>)> {
        let delta = [to[0] - self.position[0], to[1] - self.position[1]];
        let walk = world.resolve_ground_move_once(
            self.position,
            delta,
            self.radius,
            self.height,
            self.step_height,
            self.snap_down,
        );
        (walk.moved && !walk.blocked).then_some((walk.position, walk.sector_index))
    }

    /// Walks (or runs) straight towards the next stop on a routed walk. Returns whether it was
    /// reached.
    pub fn step_towards(
        &mut self,
        world: &WorldCollisionMesh,
        stop: [f32; 3],
        run: bool,
        radius: f32,
        dt_seconds: f32,
    ) -> (PlayerMoveReport, bool) {
        let speed = self.move_speed * if run { self.run_multiplier } else { 1.0 };
        let distance = speed * dt_seconds.clamp(0.0, 0.05);
        let before = self.position;
        let (position, sector_index, arrived) = world.walk_towards(before, stop, distance, radius);
        self.position = position;
        self.grounded = true;
        let report = PlayerMoveReport {
            position,
            moved: position != before,
            blocked: false,
            grounded: true,
            sector_index,
        };
        (report, arrived)
    }

    /// Walks (or runs) where a stick points, along what stands in the way there, and turns the
    /// player to where they go. Returns that and the part of the full step that was made.
    pub fn step_with_stick(
        &mut self,
        world: &WorldCollisionMesh,
        heading: [f32; 2],
        run: bool,
        radius: f32,
        dt_seconds: f32,
        is_free: impl Fn([f32; 3]) -> bool,
    ) -> (PlayerMoveReport, f32) {
        let dt = dt_seconds.clamp(0.0, 0.05);
        let speed = self.move_speed * if run { self.run_multiplier } else { 1.0 };
        let step = world.steer(self.position, heading, speed * dt, radius, is_free);
        let direction = step.map_or(heading, |step| step.direction);
        let yaw = (-direction[1]).atan2(-direction[0]);
        let turn = (yaw - self.yaw_radians + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        self.yaw_radians += turn.clamp(-STICK_TURN_RATE * dt, STICK_TURN_RATE * dt);
        // Facing the other way, the player turns before they go.
        let step = step.filter(|_| turn.abs() < STICK_TURNS_STANDING);
        if let Some(step) = step {
            self.position = step.position;
            self.grounded = true;
        }
        let report = PlayerMoveReport {
            position: self.position,
            moved: step.is_some() || turn.abs() >= STICK_TURNS_STANDING,
            blocked: step.is_none(),
            grounded: self.grounded,
            sector_index: step.and_then(|step| step.sector_index),
        };
        (report, step.map_or(0.0, |step| step.part))
    }

    pub fn step(
        &mut self,
        input: PlayerMoveInput,
        dt_seconds: f32,
        world: Option<&WorldCollisionMesh>,
    ) -> PlayerMoveReport {
        let dt = dt_seconds.clamp(0.0, 0.05);
        if dt == 0.0 {
            return PlayerMoveReport {
                position: self.position,
                moved: false,
                blocked: false,
                grounded: self.grounded,
                sector_index: None,
            };
        }

        self.yaw_radians = input.yaw_radians;
        let speed = self.move_speed * if input.run { self.run_multiplier } else { 1.0 };
        let forward = ground_forward_from_yaw(input.yaw_radians);
        let right = [-forward[1], forward[0]];
        let mut x = right[0] * input.local_right + forward[0] * input.local_forward;
        let mut y = right[1] * input.local_right + forward[1] * input.local_forward;
        let length = (x * x + y * y).sqrt();
        if length > 1.0 {
            x /= length;
            y /= length;
        }

        let vertical = input.up.clamp(-1.0, 1.0) * speed * dt;
        let mut delta = [x * speed * dt, y * speed * dt, vertical];
        // A walk to a spot ends on the spot instead of stepping past it.
        if let Some(max_distance) = input.max_distance {
            let ground = (delta[0] * delta[0] + delta[1] * delta[1]).sqrt();
            if ground > max_distance.max(0.0) && ground > 0.0 {
                let scale = max_distance.max(0.0) / ground;
                delta[0] *= scale;
                delta[1] *= scale;
            }
        }
        if !self.collision_enabled || input.noclip || world.is_none() {
            self.position[0] += delta[0];
            self.position[1] += delta[1];
            self.position[2] += delta[2];
            self.grounded = false;
            return PlayerMoveReport {
                position: self.position,
                moved: delta.iter().any(|value| value.abs() > 0.0001),
                blocked: false,
                grounded: self.grounded,
                sector_index: None,
            };
        }

        let world = world.expect("checked above");
        self.try_ground_move(world, [delta[0], delta[1]])
    }

    fn try_ground_move(
        &mut self,
        world: &WorldCollisionMesh,
        delta_xy: [f32; 2],
    ) -> PlayerMoveReport {
        let resolved = world.resolve_ground_move(
            self.position,
            delta_xy,
            self.radius,
            self.height,
            self.step_height,
            self.snap_down,
        );
        self.position = resolved.position;
        self.grounded = resolved.grounded;
        PlayerMoveReport {
            position: self.position,
            moved: resolved.moved,
            blocked: resolved.blocked,
            grounded: resolved.grounded,
            sector_index: resolved.sector_index,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PlayerMoveInput {
    pub local_right: f32,
    pub local_forward: f32,
    pub up: f32,
    pub run: bool,
    pub noclip: bool,
    pub yaw_radians: f32,
    /// The farthest the player may move along the ground this step.
    pub max_distance: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerMoveReport {
    pub position: [f32; 3],
    pub moved: bool,
    pub blocked: bool,
    pub grounded: bool,
    pub sector_index: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorldCollisionMesh {
    triangles: Vec<CollisionTriangle>,
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    walkable_triangles: usize,
    wall_triangles: usize,
    walkable_neighbors: Vec<Vec<usize>>,
    game_sector_topology: Vec<crate::RenderLevelSectorTopologyPlan>,
    /// The path node each triangle's floor surface belongs to.
    triangle_path_nodes: Vec<Option<u32>>,
    /// The plane `[nx, ny, nz, d]` each source triangle stops a view from the front of; `None`
    /// for one that is seen past.
    triangle_view_planes: Vec<Option<[f32; 4]>>,
    triangle_polished: Vec<bool>,
    /// The floors a walk is routed over.
    walk_graph: WalkGraph,
    /// How large the floor of each path node is.
    path_node_areas: Vec<f32>,
    /// The triangles that can be walked on, in mesh order; `None` when the level does not say.
    walk_floors: Option<Vec<usize>>,
    /// Which triangles lie near a spot.
    grid: TriangleGrid,
    /// Where the floors end, found when it is first asked for.
    floor_outline: std::sync::OnceLock<FloorOutline>,
}

/// The way a walk takes to its goal.
#[derive(Debug, Clone, PartialEq)]
pub enum WalkRoute {
    /// The walker stands on no floor of the level (or the level has none to route over).
    Unknown,
    /// No floor joined to the walker's lies at the goal.
    Closed,
    /// The spots the walk goes through, the goal last.
    Through(Vec<[f32; 3]>),
}

/// How far above a walker's feet the floor under it is looked for.
const WALK_FLOOR_RISE: f32 = 50.0;
/// How far below its feet, on top of its radius.
const WALK_FLOOR_DROP: f32 = 90.0;
/// How far apart floors lying on one another may be.
const FLOORS_LIE_TOGETHER: f32 = 1.0;
/// How fast a player led by a stick turns, in radians a second.
const STICK_TURN_RATE: f32 = 14.0;
/// A turn wider than this is made standing.
const STICK_TURNS_STANDING: f32 = 1.9;
/// The highest single step up or down between floors the level joins.
const JOINED_STEP: f32 = 34.0;
/// The highest one between floors that merely lie beside each other.
const FREE_STEP: f32 = 18.0;
/// How much lower than a walker's step up a floor may lie to be stepped down onto.
const STEP_DOWN_ALLOWANCE: f32 = 10.0;

impl WorldCollisionMesh {
    pub fn from_indexed_vertices(vertices: &[[f32; 3]], indices: &[u32]) -> Self {
        Self::from_indexed_vertices_with_triangle_sectors(vertices, indices, &[])
    }

    pub fn from_indexed_vertices_with_triangle_sectors(
        vertices: &[[f32; 3]],
        indices: &[u32],
        triangle_sectors: &[Option<u32>],
    ) -> Self {
        let mut triangles = Vec::with_capacity(indices.len() / 3);
        let mut bounds_min = [f32::INFINITY; 3];
        let mut bounds_max = [f32::NEG_INFINITY; 3];
        let mut walkable_triangles = 0usize;
        let mut wall_triangles = 0usize;
        let mut triangle_nav_vertices = Vec::<[NavVertexKey; 3]>::with_capacity(indices.len() / 3);

        for (triangle_source_index, chunk) in indices.chunks_exact(3).enumerate() {
            let Some(&a) = vertices.get(chunk[0] as usize) else {
                continue;
            };
            let Some(&b) = vertices.get(chunk[1] as usize) else {
                continue;
            };
            let Some(&c) = vertices.get(chunk[2] as usize) else {
                continue;
            };
            let Some(mut triangle) = CollisionTriangle::new(a, b, c) else {
                continue;
            };
            triangle.source_index = triangle_source_index;
            triangle.sector_index = triangle_sectors
                .get(triangle_source_index)
                .copied()
                .flatten();
            for point in [a, b, c] {
                for axis in 0..3 {
                    bounds_min[axis] = bounds_min[axis].min(point[axis]);
                    bounds_max[axis] = bounds_max[axis].max(point[axis]);
                }
            }
            if triangle.is_walkable() {
                walkable_triangles += 1;
            } else if triangle.is_wall_like() {
                wall_triangles += 1;
            }
            triangle_nav_vertices.push([
                NavVertexKey::from_position(a),
                NavVertexKey::from_position(b),
                NavVertexKey::from_position(c),
            ]);
            triangles.push(triangle);
        }

        if triangles.is_empty() {
            bounds_min = [0.0; 3];
            bounds_max = [0.0; 3];
        }

        let walkable_neighbors = build_walkable_neighbors(&triangles, &triangle_nav_vertices);
        let grid = TriangleGrid::new(
            &triangles
                .iter()
                .map(|triangle| (triangle.min, triangle.max))
                .collect::<Vec<_>>(),
        );

        Self {
            triangles,
            bounds_min,
            bounds_max,
            walkable_triangles,
            wall_triangles,
            walkable_neighbors,
            game_sector_topology: Vec::new(),
            triangle_path_nodes: Vec::new(),
            triangle_view_planes: Vec::new(),
            triangle_polished: Vec::new(),
            walk_graph: WalkGraph::default(),
            path_node_areas: Vec::new(),
            floor_outline: Default::default(),
            walk_floors: None,
            grid,
        }
    }

    /// The triangles a line of `length` from `origin` along the unit `direction` may come
    /// within `reach` of, with their indices. One may come more than once.
    fn triangles_along(
        &self,
        origin: [f32; 3],
        direction: [f32; 3],
        length: f32,
        reach: f32,
    ) -> impl Iterator<Item = (usize, &CollisionTriangle)> {
        let end = self.grid.line_end(origin, direction, length);
        self.grid
            .along([origin[0], origin[1]], end, reach)
            .map(|index| (index, &self.triangles[index]))
    }

    pub fn set_sector_topology(&mut self, topology: &[crate::RenderLevelSectorTopologyPlan]) {
        self.game_sector_topology = topology.to_vec();
    }

    /// The plane each source triangle (in the order the mesh was built from) stops a view from
    /// the front of, `None` for surfaces a view passes through.
    pub fn set_view_planes(&mut self, triangle_view_planes: Vec<Option<[f32; 4]>>) {
        self.triangle_view_planes = triangle_view_planes;
    }

    /// Which source triangles (in the order the mesh was built from) belong to polished
    /// surfaces, which hide nobody.
    pub fn set_polished(&mut self, triangle_polished: Vec<bool>) {
        self.triangle_polished = triangle_polished;
    }

    /// Whether a surface facing `from` hides `to` from it.
    pub fn hides(&self, from: [f32; 3], to: [f32; 3]) -> bool {
        let way = [0, 1, 2].map(|axis| to[axis] - from[axis]);
        let length = dot3(way, way).sqrt();
        if !(length >= 0.1 && length.is_finite()) {
            return false;
        }
        let direction = way.map(|value| value / length);
        self.triangles_along(from, direction, length, 0.0)
            .any(|(_, triangle)| {
                let polished = self.triangle_polished.get(triangle.source_index);
                polished != Some(&true)
                    && self
                        .distance_seen(from, direction, triangle)
                        .is_some_and(|distance| distance <= length)
            })
    }

    /// How far along `direction` from `origin` a triangle is seen, if it faces the origin and
    /// a view does not pass through it.
    fn distance_seen(
        &self,
        origin: [f32; 3],
        direction: [f32; 3],
        triangle: &CollisionTriangle,
    ) -> Option<f32> {
        let [x, y, z, d] = (*self.triangle_view_planes.get(triangle.source_index)?)?;
        let normal = [x, y, z];
        if dot3(origin, normal) - d < -0.00001 || dot3(direction, normal) >= 0.0 {
            return None;
        }
        ray_triangle_distance(origin, direction, triangle)
    }

    /// How far along `direction` from `origin` the nearest surface facing it stands, up to
    /// `max_distance`. Surfaces seen from behind and those a view passes through are no
    /// hindrance.
    pub fn raycast_facing(
        &self,
        origin: [f32; 3],
        direction: [f32; 3],
        max_distance: f32,
    ) -> Option<f32> {
        self.raycast_seen(origin, direction, max_distance)
            .map(|hit| hit.distance)
    }

    /// The nearest surface seen from `origin` along `direction`, up to `max_distance`: one that
    /// faces it and that a view does not pass through.
    pub fn raycast_seen(
        &self,
        origin: [f32; 3],
        direction: [f32; 3],
        max_distance: f32,
    ) -> Option<WorldRayHit> {
        let length = dot3(direction, direction).sqrt();
        if !(length > 0.0001 && length.is_finite() && max_distance > 0.0) {
            return None;
        }
        let direction = direction.map(|value| value / length);
        self.triangles_along(origin, direction, max_distance, 0.0)
            .filter_map(|(triangle_index, triangle)| {
                let distance = self.distance_seen(origin, direction, triangle)?;
                let [x, y, z, _] = (*self.triangle_view_planes.get(triangle.source_index)?)?;
                let normal = [x, y, z];
                (distance <= max_distance).then_some(WorldRayHit {
                    position: [
                        origin[0] + direction[0] * distance,
                        origin[1] + direction[1] * distance,
                        origin[2] + direction[2] * distance,
                    ],
                    normal,
                    triangle_index,
                    distance,
                })
            })
            .min_by(WorldRayHit::nearer)
    }

    /// How far a sphere of `radius` goes from `origin` along `direction` before it touches a
    /// surface facing it, if it does so within `max_distance`. Surfaces seen from behind and
    /// those a view passes through are no hindrance; a sphere that starts out against a surface
    /// it does not move away from goes nowhere. Each room is taken by itself: a sphere that
    /// comes into one already against a wall of it stops where it comes in.
    pub fn sweep_sphere_facing(
        &self,
        origin: [f32; 3],
        direction: [f32; 3],
        max_distance: f32,
        radius: f32,
    ) -> Option<f32> {
        let length = dot3(direction, direction).sqrt();
        if !(length > 0.0001 && length.is_finite() && max_distance > 0.0) {
            return None;
        }
        let direction = direction.map(|value| value / length);
        let mut stretches = std::collections::HashMap::new();
        self.triangles_along(origin, direction, max_distance, radius * 2.0)
            .filter_map(|(_, triangle)| {
                let room = triangle.sector_index;
                let [enters, leaves] = (*stretches.entry(room).or_insert_with(|| {
                    match room.and_then(|room| self.game_sector_topology.get(room as usize)) {
                        Some(room) => stretch_inside_sector(origin, direction, max_distance, room),
                        None => Some([0.0, max_distance]),
                    }
                }))?;
                let [x, y, z, d] = (*self.triangle_view_planes.get(triangle.source_index)?)?;
                let normal = [x, y, z];
                let climb = dot3(direction, normal);
                let height = dot3(origin, normal) - d + climb * enters;
                if climb > 0.0 || height < -radius {
                    return None;
                }
                let distance = if height < radius {
                    enters
                } else if height > radius && height + climb * (leaves - enters) < radius {
                    enters + (height - radius) / -climb
                } else {
                    return None;
                };
                let center = [0, 1, 2].map(|axis| origin[axis] + direction[axis] * distance);
                let height = dot3(center, normal) - d;
                let foot = [0, 1, 2].map(|axis| center[axis] - normal[axis] * height);
                (triangle.distance_sq_in_plane(foot, normal) <= radius * radius).then_some(distance)
            })
            .min_by(f32::total_cmp)
    }

    /// The floor's path nodes: the node of each source triangle (in the order the mesh was
    /// built from), and the nodes with their wall edges and the ways between them.
    pub fn set_path_nodes(
        &mut self,
        triangle_path_nodes: Vec<Option<u32>>,
        path_nodes: Vec<re_formats::NilPathNode>,
    ) {
        self.path_node_areas = vec![0.0; path_nodes.len()];
        for triangle in &self.triangles {
            let node = triangle_path_nodes.get(triangle.source_index);
            if let Some(&Some(node)) = node
                && let Some(area) = self.path_node_areas.get_mut(node as usize)
            {
                let across = cross3(sub3(triangle.b, triangle.a), sub3(triangle.c, triangle.a));
                *area += dot3(across, across).sqrt() * 0.5;
            }
        }
        self.triangle_path_nodes = triangle_path_nodes;
        self.walk_graph = WalkGraph::new(path_nodes);
        self.floor_outline.take();
    }

    /// Which source triangles (in the order the mesh was built from) can be walked on.
    pub fn set_walk_floors(&mut self, walked_on: &[bool]) {
        self.walk_floors = Some(
            self.triangles
                .iter()
                .enumerate()
                .filter(|(_, triangle)| walked_on.get(triangle.source_index) == Some(&true))
                .map(|(index, _)| index)
                .collect(),
        );
        self.floor_outline.take();
    }

    /// Whether a click on `triangle_index` can send the player there.
    pub fn can_walk_on(&self, triangle_index: usize) -> bool {
        match &self.walk_floors {
            Some(floors) => floors.binary_search(&triangle_index).is_ok(),
            None => self
                .triangles
                .get(triangle_index)
                .is_some_and(CollisionTriangle::is_walkable),
        }
    }

    /// Whether `triangle` is water, a curtain, trim or the like, which nothing runs into.
    fn passed_through(&self, triangle: &CollisionTriangle) -> bool {
        matches!(
            self.triangle_view_planes.get(triangle.source_index),
            Some(None)
        )
    }

    /// The floor nearest in height to `z` at a spot that can be walked on, from `rise` above it
    /// to `drop` below.
    pub fn walk_floor_near(
        &self,
        x: f32,
        y: f32,
        z: f32,
        rise: f32,
        drop: f32,
    ) -> Option<WorldFloorHit> {
        self.walk_floor_in(x, y, z, rise, drop, |_| true)
    }

    /// The floor a thing put down at `spot` beside another at `from` comes to lie on: one of
    /// the room that one stands in, or of the room the spot is in. Inside a wall there is none.
    pub fn floor_beside(&self, from: [f32; 3], spot: [f32; 3]) -> Option<WorldFloorHit> {
        const SAME_ROOM_DROP: f32 = 128.0;
        const OTHER_ROOM_DROP: f32 = 188.0;
        let floor = |room: Option<u32>, drop: f32| {
            self.walk_floor_in(spot[0], spot[1], spot[2], 0.0, drop, |sector| {
                room.is_none() || sector.is_none() || sector == room
            })
        };
        let from_room =
            self.find_containing_sector_with_hint([from[0], from[1], from[2] + 1.0], None);
        floor(from_room, SAME_ROOM_DROP).or_else(|| {
            let room = self.find_containing_sector_with_hint(spot, from_room);
            floor(room, OTHER_ROOM_DROP)
        })
    }

    fn walk_floor_in(
        &self,
        x: f32,
        y: f32,
        z: f32,
        rise: f32,
        drop: f32,
        in_room: impl Fn(Option<u32>) -> bool,
    ) -> Option<WorldFloorHit> {
        let hit = |triangle_index: usize| {
            let triangle = &self.triangles[triangle_index];
            let floor_z = triangle.plane_z_at_xy(x, y)?;
            (floor_z >= z - drop.max(0.0) && floor_z <= z + rise.max(0.0)).then(|| WorldFloorHit {
                z: floor_z,
                normal: triangle.up_normal(),
                triangle_index,
                sector_index: triangle.sector_index,
            })
        };
        let nearer =
            |a: &WorldFloorHit, b: &WorldFloorHit| (a.z - z).abs().total_cmp(&(b.z - z).abs());
        self.grid
            .at(x, y)
            .filter(|&index| self.can_walk_on(index))
            .filter_map(hit)
            .filter(|floor| in_room(floor.sector_index))
            .min_by(nearer)
    }

    /// Which triangle of the indices the mesh was built from a hit one is. The two part ways
    /// after a triangle too thin to be kept.
    pub fn source_triangle(&self, triangle_index: usize) -> Option<usize> {
        let triangle = self.triangles.get(triangle_index)?;
        Some(triangle.source_index)
    }

    /// The floor under a walker of `radius` whose feet are at `position`.
    pub fn walker_floor(&self, position: [f32; 3], radius: f32) -> Option<WorldFloorHit> {
        self.walk_floor_near(
            position[0],
            position[1],
            position[2],
            WALK_FLOOR_RISE,
            WALK_FLOOR_DROP + radius.max(0.0),
        )
    }

    /// The path node of the floor under a walker, and the floor's height there. Where floors
    /// lie on one another, as the boards of a bridge do on the bridge, it is the widest one:
    /// a walker keeps to the floor it is on for as long as that goes on, and the ways lead
    /// from there.
    pub(crate) fn path_node_at(&self, position: [f32; 3], radius: f32) -> Option<(u32, f32)> {
        let floor = self.walker_floor(position, radius)?;
        let node = |triangle_index: usize| {
            let source = self.triangles[triangle_index].source_index;
            *self.triangle_path_nodes.get(source)?
        };
        let width = |node: u32| self.path_node_areas.get(node as usize).copied();
        let own = node(floor.triangle_index)?;
        let [x, y, _] = position;
        let widest = self
            .grid
            .at(x, y)
            .filter(|&index| self.can_walk_on(index))
            .filter(|&index| {
                self.triangles[index]
                    .plane_z_at_xy(x, y)
                    .is_some_and(|z| (z - floor.z).abs() <= FLOORS_LIE_TOGETHER)
            })
            .filter_map(node)
            .fold(own, |widest, node| {
                if width(node) > width(widest) {
                    node
                } else {
                    widest
                }
            });
        Some((widest, floor.z))
    }

    /// The floor a walker at height `z` steps onto at a spot, out of those of the path nodes
    /// `nodes` and those that belong to none: its path node, height and sector. It is the
    /// highest that a step reaches, and of floors lying on one another the widest.
    pub(crate) fn floor_among(
        &self,
        nodes: &[u32],
        [x, y, z]: [f32; 3],
    ) -> Option<(Option<u32>, f32, Option<u32>)> {
        let floors = || {
            self.grid
                .at(x, y)
                .filter(|&index| self.triangles[index].is_walkable())
                .filter_map(|index| {
                    let triangle = &self.triangles[index];
                    let node = *self.triangle_path_nodes.get(triangle.source_index)?;
                    if node.is_none() && !self.can_walk_on(index) {
                        return None;
                    }
                    let floor_z = triangle.plane_z_at_xy(x, y)?;
                    let joined = node.is_some_and(|node| nodes.contains(&node));
                    let highest = if joined { JOINED_STEP } else { FREE_STEP };
                    ((floor_z - z).abs() <= highest).then_some((
                        node,
                        floor_z,
                        triangle.sector_index,
                    ))
                })
        };
        let highest = floors().max_by(|a, b| a.1.total_cmp(&b.1))?;
        let area = |node: Option<u32>| {
            node.and_then(|node| self.path_node_areas.get(node as usize).copied())
        };
        floors()
            .filter(|floor| highest.1 - floor.1 <= FLOORS_LIE_TOGETHER)
            .max_by(|a, b| area(a.0).partial_cmp(&area(b.0)).unwrap_or(Ordering::Equal))
    }

    /// Where the floors a walker steps on end.
    pub(crate) fn floor_outline(&self) -> &FloorOutline {
        self.floor_outline.get_or_init(|| {
            let floors = self
                .triangles
                .iter()
                .enumerate()
                .filter(|&(index, triangle)| {
                    let node = self.triangle_path_nodes.get(triangle.source_index);
                    triangle.is_walkable()
                        && (matches!(node, Some(Some(_))) || self.can_walk_on(index))
                });
            let corners = floors.map(|(_, triangle)| [triangle.a, triangle.b, triangle.c]);
            FloorOutline::new(&corners.collect::<Vec<_>>(), JOINED_STEP)
        })
    }

    pub(crate) fn walk_graph(&self) -> &WalkGraph {
        &self.walk_graph
    }

    /// Whether the level tells how its floors hang together.
    pub(crate) fn has_walk_graph(&self) -> bool {
        !self.walk_graph.is_empty()
    }

    /// The way a walker of `radius` takes from `from` to `to` over the level's floors.
    pub fn walk_route(
        &self,
        from: [f32; 3],
        to: [f32; 3],
        radius: f32,
        is_player: bool,
    ) -> WalkRoute {
        if self.walk_graph.is_empty() || self.walker_floor(from, radius).is_none() {
            return WalkRoute::Unknown;
        }
        let (Some((from_node, _)), Some((to_node, to_z))) = (
            self.path_node_at(from, radius),
            self.path_node_at(to, radius),
        ) else {
            return WalkRoute::Closed;
        };
        let goal = [to[0], to[1], to_z];
        match self
            .walk_graph
            .route(from, from_node, goal, to_node, radius, is_player)
        {
            Some(mut stops) => {
                stops.push(goal);
                WalkRoute::Through(stops)
            }
            None => WalkRoute::Closed,
        }
    }

    /// Where a walker of `radius` at `from` stands after going `distance` straight towards
    /// `stop`, in which sector, and whether that took it there.
    pub fn walk_towards(
        &self,
        from: [f32; 3],
        stop: [f32; 3],
        distance: f32,
        radius: f32,
    ) -> ([f32; 3], Option<u32>, bool) {
        let way = sub3(stop, from);
        let length = dot3(way, way).sqrt();
        let across = way[0].hypot(way[1]);
        // The floor sets the height, so a stop is reached once the walker is over it: on the
        // edge of a step the floor may never bring the two to one height. Near such a stop the
        // way looks ever steeper, which is not let slow the walker past what a slope would.
        let distance = distance * (across / length.max(0.001)).max(std::f32::consts::FRAC_1_SQRT_2);
        let arrived = across <= distance.max(0.1);
        let part = if arrived { 1.0 } else { distance / across };
        let mut at = [
            from[0] + way[0] * part,
            from[1] + way[1] * part,
            from[2] + way[2] * part,
        ];
        let floor = self.walker_floor(at, radius);
        if let Some(floor) = floor {
            at[2] = floor.z;
        }
        (at, floor.and_then(|floor| floor.sector_index), arrived)
    }

    /// Where a walker of `radius` stands when sent to `point` on the floor triangle
    /// `triangle_index`: pushed off each wall of the floor's path node until it is `radius`
    /// away, at most three times, then put back on the floor's plane. `None` when the floor
    /// has no path node, no push was needed, or the pushes did not settle.
    pub fn keep_off_walls(
        &self,
        point: [f32; 3],
        triangle_index: usize,
        radius: f32,
    ) -> Option<[f32; 3]> {
        let triangle = self.triangles.get(triangle_index)?;
        let node = (*self.triangle_path_nodes.get(triangle.source_index)?)?;
        let edges = self.walk_graph.edges(node)?;
        let (mut x, mut y) = (point[0], point[1]);
        let mut moved = false;
        let mut pushes = 0;
        loop {
            let outside = edges.iter().find_map(|edge| {
                let reach = edge[0] * x + edge[1] * y - edge[2] - radius;
                (reach < -0.1).then_some((edge, reach))
            });
            let Some((edge, reach)) = outside else {
                break;
            };
            x -= reach * edge[0];
            y -= reach * edge[1];
            moved = true;
            pushes += 1;
            if pushes > 3 {
                return None;
            }
        }
        if !moved || triangle.normal[2].abs() <= 0.0001 {
            return None;
        }
        let z = triangle.a[2]
            - (triangle.normal[0] * (x - triangle.a[0]) + triangle.normal[1] * (y - triangle.a[1]))
                / triangle.normal[2];
        Some([x, y, z])
    }

    pub(crate) fn has_sector_topology(&self) -> bool {
        !self.game_sector_topology.is_empty()
    }

    pub(crate) fn find_containing_sector_with_hint(
        &self,
        point: [f32; 3],
        hint: Option<u32>,
    ) -> Option<u32> {
        if let Some(index) = hint
            && self
                .game_sector_topology
                .get(index as usize)
                .is_some_and(|sector| point_inside_sector(point, sector))
        {
            return Some(index);
        }
        self.game_sector_topology
            .iter()
            .position(|sector| point_inside_sector(point, sector))
            .map(|index| index as u32)
            .or(hint)
    }

    pub(crate) fn sector_flags_at(&self, point: [f32; 3]) -> Option<u32> {
        let sector_index = self.find_containing_sector_with_hint(point, None)?;
        self.game_sector_topology
            .get(sector_index as usize)
            .map(|sector| sector.flags)
    }

    pub(crate) fn can_ray_pass_through_sector(
        &self,
        origin: [f32; 3],
        start_sector: u32,
        ray_vector: [f32; 3],
        max_distance: f32,
    ) -> bool {
        if !origin
            .iter()
            .chain(ray_vector.iter())
            .all(|value| value.is_finite())
            || !max_distance.is_finite()
            || max_distance < 0.0
            || start_sector as usize >= self.game_sector_topology.len()
        {
            return false;
        }
        let mut visited = vec![false; self.game_sector_topology.len()];
        self.can_ray_pass_through_sector_recursive(
            origin,
            start_sector as usize,
            ray_vector,
            max_distance,
            &mut visited,
        )
    }

    fn can_ray_pass_through_sector_recursive(
        &self,
        origin: [f32; 3],
        sector_index: usize,
        ray_vector: [f32; 3],
        max_distance: f32,
        visited: &mut [bool],
    ) -> bool {
        if visited[sector_index] {
            return true;
        }
        visited[sector_index] = true;

        if self.triangles.iter().any(|triangle| {
            triangle.sector_index == Some(sector_index as u32)
                && ray_triangle_distance(origin, ray_vector, triangle)
                    .is_some_and(|distance| distance <= max_distance && distance > 0.00001)
        }) {
            return false;
        }

        let Some(sector) = self.game_sector_topology.get(sector_index) else {
            return false;
        };
        for portal in &sector.portals {
            let Some(linked_sector) = portal.linked_sector_index else {
                continue;
            };
            let linked_sector = linked_sector as usize;
            if linked_sector >= visited.len() || visited[linked_sector] {
                continue;
            }
            if sweep_line_plane(
                origin,
                ray_vector,
                max_distance,
                portal.plane_normal,
                portal.plane_point,
            ) && !self.can_ray_pass_through_sector_recursive(
                origin,
                linked_sector,
                ray_vector,
                max_distance,
                visited,
            ) {
                return false;
            }
        }
        true
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    pub fn walkable_triangle_count(&self) -> usize {
        self.walkable_triangles
    }

    pub fn wall_triangle_count(&self) -> usize {
        self.wall_triangles
    }

    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    pub(crate) fn resolve_ground_move(
        &self,
        from: [f32; 3],
        delta_xy: [f32; 2],
        radius: f32,
        height: f32,
        step_up: f32,
        snap_down: f32,
    ) -> WorldGroundMoveReport {
        let direct =
            self.resolve_ground_move_once(from, delta_xy, radius, height, step_up, snap_down);
        if !direct.blocked || delta_xy[0].abs() <= 0.0001 || delta_xy[1].abs() <= 0.0001 {
            return direct;
        }

        let x_move = self.resolve_ground_move_once(
            from,
            [delta_xy[0], 0.0],
            radius,
            height,
            step_up,
            snap_down,
        );
        let y_move = self.resolve_ground_move_once(
            x_move.position,
            [0.0, delta_xy[1]],
            radius,
            height,
            step_up,
            snap_down,
        );
        if !x_move.moved && !y_move.moved {
            return direct;
        }
        WorldGroundMoveReport {
            position: y_move.position,
            moved: x_move.moved || y_move.moved,
            blocked: x_move.blocked || y_move.blocked,
            grounded: y_move.grounded,
            sector_index: y_move.sector_index.or(x_move.sector_index),
        }
    }

    /// The floor a walker steps onto: one that can be walked on, where the level says which can.
    fn ground_floor_near(
        &self,
        x: f32,
        y: f32,
        z: f32,
        step_up: f32,
        snap_down: f32,
    ) -> Option<WorldFloorHit> {
        if self.walk_floors.is_some() {
            self.walk_floor_near(x, y, z, step_up, snap_down)
        } else {
            self.floor_at_xy_near(x, y, z, step_up, snap_down)
        }
    }

    fn resolve_ground_move_once(
        &self,
        from: [f32; 3],
        delta_xy: [f32; 2],
        radius: f32,
        height: f32,
        step_up: f32,
        snap_down: f32,
    ) -> WorldGroundMoveReport {
        if delta_xy[0].abs() <= 0.0001 && delta_xy[1].abs() <= 0.0001 {
            let floor = self.ground_floor_near(from[0], from[1], from[2], step_up, snap_down);
            return floor.map_or(
                WorldGroundMoveReport {
                    position: from,
                    moved: false,
                    blocked: false,
                    grounded: false,
                    sector_index: None,
                },
                |floor| WorldGroundMoveReport {
                    position: [from[0], from[1], floor.z],
                    moved: (floor.z - from[2]).abs() > 0.0001,
                    blocked: false,
                    grounded: true,
                    sector_index: floor.sector_index,
                },
            );
        }

        let target = [from[0] + delta_xy[0], from[1] + delta_xy[1], from[2]];
        if self.blocks_capsule_segment(from, target, radius, height, step_up) {
            let floor = self.ground_floor_near(from[0], from[1], from[2], step_up, snap_down);
            return WorldGroundMoveReport {
                position: from,
                moved: false,
                blocked: true,
                grounded: floor.is_some(),
                sector_index: floor.and_then(|floor| floor.sector_index),
            };
        }

        // A step never goes over the edge of the floor it starts on.
        let drop = match self.ground_floor_near(from[0], from[1], from[2], step_up, snap_down) {
            Some(floor) if self.walk_floors.is_some() => {
                (from[2] - floor.z + step_up + STEP_DOWN_ALLOWANCE).clamp(0.0, snap_down)
            }
            _ => snap_down,
        };
        let Some(floor) = self.ground_floor_near(target[0], target[1], from[2], step_up, drop)
        else {
            return WorldGroundMoveReport {
                position: from,
                moved: false,
                blocked: true,
                grounded: false,
                sector_index: None,
            };
        };
        WorldGroundMoveReport {
            position: [target[0], target[1], floor.z],
            moved: true,
            blocked: false,
            grounded: true,
            sector_index: floor.sector_index,
        }
    }

    #[cfg(test)]
    pub(crate) fn floor_at_xy(&self, x: f32, y: f32) -> Option<WorldFloorHit> {
        self.triangles
            .iter()
            .enumerate()
            .filter(|(_, triangle)| triangle.is_walkable())
            .filter_map(|(triangle_index, triangle)| {
                triangle.plane_z_at_xy(x, y).map(|z| WorldFloorHit {
                    z,
                    normal: triangle.up_normal(),
                    triangle_index,
                    sector_index: triangle.sector_index,
                })
            })
            .max_by(|a, b| a.z.total_cmp(&b.z))
    }

    pub fn floor_at_xy_near(
        &self,
        x: f32,
        y: f32,
        current_z: f32,
        step_up: f32,
        snap_down: f32,
    ) -> Option<WorldFloorHit> {
        let min_z = current_z - snap_down.max(0.0);
        let max_z = current_z + step_up.max(0.0);
        self.grid
            .at(x, y)
            .map(|index| (index, &self.triangles[index]))
            .filter(|(_, triangle)| triangle.is_walkable() && !self.passed_through(triangle))
            .filter_map(|(triangle_index, triangle)| {
                let z = triangle.plane_z_at_xy(x, y)?;
                (z >= min_z && z <= max_z).then_some(WorldFloorHit {
                    z,
                    normal: triangle.up_normal(),
                    triangle_index,
                    sector_index: triangle.sector_index,
                })
            })
            .max_by(|a, b| a.z.total_cmp(&b.z))
    }

    pub fn find_ground_path(
        &self,
        from: [f32; 3],
        to: [f32; 3],
        radius: f32,
        height: f32,
        step_up: f32,
        snap_down: f32,
    ) -> Option<Vec<[f32; 3]>> {
        match self.walk_route(from, to, radius, false) {
            WalkRoute::Through(stops) => return Some(stops),
            WalkRoute::Closed if self.path_node_at(to, radius).is_some() => return None,
            WalkRoute::Closed | WalkRoute::Unknown => {}
        }
        let start = self.floor_at_xy_near(
            from[0],
            from[1],
            from[2],
            step_up.max(32.0),
            snap_down.max(96.0),
        )?;
        let goal =
            self.floor_at_xy_near(to[0], to[1], to[2], step_up.max(96.0), snap_down.max(128.0))?;
        if start.triangle_index == goal.triangle_index {
            return Some(vec![[to[0], to[1], goal.z]]);
        }

        let node_count = self.triangles.len();
        let mut best_cost = vec![f32::INFINITY; node_count];
        let mut came_from = vec![usize::MAX; node_count];
        let mut open = BinaryHeap::new();
        best_cost[start.triangle_index] = 0.0;
        open.push(NavOpenNode {
            triangle_index: start.triangle_index,
            cost: 0.0,
            estimate: self.nav_heuristic(start.triangle_index, goal.triangle_index),
        });

        while let Some(node) = open.pop() {
            if node.triangle_index == goal.triangle_index {
                break;
            }
            if node.cost > best_cost[node.triangle_index] + 0.001 {
                continue;
            }
            let Some(neighbors) = self.walkable_neighbors.get(node.triangle_index) else {
                continue;
            };
            for &neighbor in neighbors {
                let from_center = self.triangles[node.triangle_index].center();
                let to_center = self.triangles[neighbor].center();
                if self.blocks_capsule_segment(from_center, to_center, radius, height, step_up) {
                    continue;
                }
                let step_cost = self.nav_heuristic(node.triangle_index, neighbor).max(0.001);
                let new_cost = node.cost + step_cost;
                if new_cost + 0.001 >= best_cost[neighbor] {
                    continue;
                }
                best_cost[neighbor] = new_cost;
                came_from[neighbor] = node.triangle_index;
                open.push(NavOpenNode {
                    triangle_index: neighbor,
                    cost: new_cost,
                    estimate: new_cost + self.nav_heuristic(neighbor, goal.triangle_index),
                });
            }
        }

        if came_from[goal.triangle_index] == usize::MAX {
            return None;
        }
        let mut triangle_path = Vec::new();
        let mut current = goal.triangle_index;
        triangle_path.push(current);
        while current != start.triangle_index {
            current = came_from[current];
            if current == usize::MAX {
                return None;
            }
            triangle_path.push(current);
            if triangle_path.len() > node_count {
                return None;
            }
        }
        triangle_path.reverse();

        let mut waypoints = triangle_path
            .into_iter()
            .skip(1)
            .filter_map(|triangle_index| self.triangles.get(triangle_index))
            .map(CollisionTriangle::center)
            .collect::<Vec<_>>();
        let target = [to[0], to[1], goal.z];
        if waypoints.last().is_none_or(|last| {
            let dx = target[0] - last[0];
            let dy = target[1] - last[1];
            dx * dx + dy * dy > 1.0
        }) {
            waypoints.push(target);
        }
        Some(waypoints)
    }

    fn nav_heuristic(&self, a: usize, b: usize) -> f32 {
        let Some(a) = self.triangles.get(a) else {
            return f32::INFINITY;
        };
        let Some(b) = self.triangles.get(b) else {
            return f32::INFINITY;
        };
        let a = a.center();
        let b = b.center();
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let dz = b[2] - a[2];
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    pub(crate) fn blocks_capsule_segment(
        &self,
        from: [f32; 3],
        to: [f32; 3],
        radius: f32,
        height: f32,
        step_up: f32,
    ) -> bool {
        let movement = [to[0] - from[0], to[1] - from[1]];
        let movement_len = (movement[0] * movement[0] + movement[1] * movement[1]).sqrt();
        if movement_len <= 0.0001 {
            return false;
        }
        let steps = ((movement_len / radius.max(1.0)) * 2.0)
            .ceil()
            .clamp(2.0, 10.0) as usize;
        // Anything that does not rise above the step height is a ledge to climb, not a wall:
        // stair risers and the low edges where slopes meet floors end below this band.
        let z_min = from[2] + step_up.max(2.0);
        let z_max = from[2] + height.max(1.0);
        let radius_sq = radius.max(0.0) * radius.max(0.0);

        for triangle in self
            .grid
            .along([from[0], from[1]], [to[0], to[1]], radius)
            .map(|index| &self.triangles[index])
            .filter(|triangle| triangle.is_wall_like() && !self.passed_through(triangle))
        {
            if triangle.max[2] < z_min || triangle.min[2] > z_max {
                continue;
            }
            for step in 1..=steps {
                let t = step as f32 / steps as f32;
                let point = [from[0] + movement[0] * t, from[1] + movement[1] * t];
                if triangle.min_distance_sq_xy(point) <= radius_sq {
                    return true;
                }
            }
        }
        false
    }

    pub(crate) fn blocks_capsule_at(&self, position: [f32; 3], radius: f32, height: f32) -> bool {
        if !position.iter().all(|value| value.is_finite())
            || !radius.is_finite()
            || !height.is_finite()
        {
            return true;
        }
        let z_min = position[2] + 2.0;
        let z_max = position[2] + height.max(1.0);
        let radius_sq = radius.max(0.0) * radius.max(0.0);
        let spot = [position[0], position[1]];
        self.grid
            .along(spot, spot, radius)
            .map(|index| &self.triangles[index])
            .filter(|triangle| triangle.is_wall_like() && !self.passed_through(triangle))
            .filter(|triangle| triangle.max[2] >= z_min && triangle.min[2] <= z_max)
            .any(|triangle| triangle.min_distance_sq_xy(spot) <= radius_sq)
    }

    pub fn raycast_walkable(
        &self,
        origin: [f32; 3],
        direction: [f32; 3],
        max_distance: f32,
    ) -> Option<WorldRayHit> {
        if !(origin.iter().all(|value| value.is_finite())
            && direction.iter().all(|value| value.is_finite())
            && max_distance.is_finite()
            && max_distance > 0.0)
        {
            return None;
        }
        let direction_len = dot3(direction, direction).sqrt();
        if direction_len <= 0.0001 {
            return None;
        }
        let direction = [
            direction[0] / direction_len,
            direction[1] / direction_len,
            direction[2] / direction_len,
        ];
        self.triangles_along(origin, direction, max_distance, 0.0)
            .filter(|(_, triangle)| triangle.is_walkable() && !self.passed_through(triangle))
            .filter_map(|(triangle_index, triangle)| {
                let distance = ray_triangle_distance(origin, direction, triangle)?;
                (distance <= max_distance).then_some(WorldRayHit {
                    position: [
                        origin[0] + direction[0] * distance,
                        origin[1] + direction[1] * distance,
                        origin[2] + direction[2] * distance,
                    ],
                    normal: triangle.up_normal(),
                    triangle_index,
                    distance,
                })
            })
            .min_by(WorldRayHit::nearer)
    }

    pub fn raycast_solid(
        &self,
        origin: [f32; 3],
        direction: [f32; 3],
        max_distance: f32,
    ) -> Option<WorldRayHit> {
        self.raycast_solid_excluding(origin, direction, max_distance, &[])
    }

    pub fn raycast_solid_excluding(
        &self,
        origin: [f32; 3],
        direction: [f32; 3],
        max_distance: f32,
        excluded_triangle_indices: &[usize],
    ) -> Option<WorldRayHit> {
        if !(origin.iter().all(|value| value.is_finite())
            && direction.iter().all(|value| value.is_finite())
            && max_distance.is_finite()
            && max_distance > 0.0)
        {
            return None;
        }
        let direction_len = dot3(direction, direction).sqrt();
        if direction_len <= 0.0001 {
            return None;
        }
        let direction = [
            direction[0] / direction_len,
            direction[1] / direction_len,
            direction[2] / direction_len,
        ];
        self.triangles_along(origin, direction, max_distance, 0.0)
            .filter(|(triangle_index, _)| !excluded_triangle_indices.contains(triangle_index))
            .filter_map(|(triangle_index, triangle)| {
                let distance = ray_triangle_distance(origin, direction, triangle)?;
                (distance <= max_distance).then_some(WorldRayHit {
                    position: [
                        origin[0] + direction[0] * distance,
                        origin[1] + direction[1] * distance,
                        origin[2] + direction[2] * distance,
                    ],
                    // Solid collision uses the authored surface-plane normal.
                    // Flipping it upward changes the one-sided SurfaceHit
                    // acceptance test (velocity dot normal <= 1) for ceilings.
                    normal: triangle.normal,
                    triangle_index,
                    distance,
                })
            })
            .min_by(WorldRayHit::nearer)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldFloorHit {
    pub z: f32,
    pub normal: [f32; 3],
    pub triangle_index: usize,
    pub sector_index: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WorldGroundMoveReport {
    pub position: [f32; 3],
    pub moved: bool,
    pub blocked: bool,
    pub grounded: bool,
    pub sector_index: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldRayHit {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub triangle_index: usize,
    pub distance: f32,
}

impl WorldRayHit {
    /// The nearer hit first; of two as near, the one earlier in the mesh.
    fn nearer(&self, other: &Self) -> Ordering {
        self.distance
            .total_cmp(&other.distance)
            .then(self.triangle_index.cmp(&other.triangle_index))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct CollisionTriangle {
    a: [f32; 3],
    b: [f32; 3],
    c: [f32; 3],
    normal: [f32; 3],
    min: [f32; 3],
    max: [f32; 3],
    sector_index: Option<u32>,
    /// The triangle's place in the indices the mesh was built from.
    source_index: usize,
}

impl CollisionTriangle {
    fn new(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> Option<Self> {
        if !a
            .iter()
            .chain(b.iter())
            .chain(c.iter())
            .all(|value| value.is_finite())
        {
            return None;
        }
        let ab = sub3(b, a);
        let ac = sub3(c, a);
        let normal = cross3(ab, ac);
        let len = dot3(normal, normal).sqrt();
        if len <= 0.0001 {
            return None;
        }
        let normal = [normal[0] / len, normal[1] / len, normal[2] / len];
        let mut min = [0.0; 3];
        let mut max = [0.0; 3];
        for axis in 0..3 {
            min[axis] = a[axis].min(b[axis]).min(c[axis]);
            max[axis] = a[axis].max(b[axis]).max(c[axis]);
        }
        Some(Self {
            a,
            b,
            c,
            normal,
            min,
            max,
            sector_index: None,
            source_index: 0,
        })
    }

    /// How far, squared, the triangle is from `point`, a point in its plane, whose normal is
    /// `normal`. The corners of some lie on one line: which way such a one faces only its
    /// surface can tell.
    fn distance_sq_in_plane(&self, point: [f32; 3], normal: [f32; 3]) -> f32 {
        let edges = [(self.a, self.b), (self.b, self.c), (self.c, self.a)];
        let sides = edges.map(|(from, to)| dot3(cross3(sub3(to, from), sub3(point, from)), normal));
        if sides.iter().all(|&side| side >= 0.0) || sides.iter().all(|&side| side <= 0.0) {
            return 0.0;
        }
        edges
            .iter()
            .map(|&(from, to)| {
                let edge = sub3(to, from);
                let along =
                    (dot3(sub3(point, from), edge) / dot3(edge, edge).max(1.0e-6)).clamp(0.0, 1.0);
                let away = [0, 1, 2].map(|axis| point[axis] - from[axis] - edge[axis] * along);
                dot3(away, away)
            })
            .fold(f32::INFINITY, f32::min)
    }

    fn is_walkable(&self) -> bool {
        self.normal[2].abs() >= 0.42
    }

    fn is_wall_like(&self) -> bool {
        self.normal[2].abs() < 0.42
    }

    fn up_normal(&self) -> [f32; 3] {
        if self.normal[2] >= 0.0 {
            self.normal
        } else {
            [-self.normal[0], -self.normal[1], -self.normal[2]]
        }
    }

    fn plane_z_at_xy(&self, x: f32, y: f32) -> Option<f32> {
        if x < self.min[0] - 0.01
            || x > self.max[0] + 0.01
            || y < self.min[1] - 0.01
            || y > self.max[1] + 0.01
            || self.normal[2].abs() <= 0.0001
            || !point_in_triangle_xy([x, y], self.a, self.b, self.c)
        {
            return None;
        }
        Some(
            self.a[2]
                - (self.normal[0] * (x - self.a[0]) + self.normal[1] * (y - self.a[1]))
                    / self.normal[2],
        )
    }

    fn center(&self) -> [f32; 3] {
        [
            (self.a[0] + self.b[0] + self.c[0]) / 3.0,
            (self.a[1] + self.b[1] + self.c[1]) / 3.0,
            (self.a[2] + self.b[2] + self.c[2]) / 3.0,
        ]
    }

    fn min_distance_sq_xy(&self, point: [f32; 2]) -> f32 {
        [
            distance_sq_point_segment_xy(point, self.a, self.b),
            distance_sq_point_segment_xy(point, self.b, self.c),
            distance_sq_point_segment_xy(point, self.c, self.a),
        ]
        .into_iter()
        .fold(f32::INFINITY, f32::min)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct NavVertexKey(i64, i64, i64);

impl NavVertexKey {
    fn from_position(position: [f32; 3]) -> Self {
        const SCALE: f32 = 100.0;
        Self(
            (position[0] * SCALE).round() as i64,
            (position[1] * SCALE).round() as i64,
            (position[2] * SCALE).round() as i64,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct NavOpenNode {
    triangle_index: usize,
    cost: f32,
    estimate: f32,
}

impl Eq for NavOpenNode {}

impl Ord for NavOpenNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .estimate
            .total_cmp(&self.estimate)
            .then_with(|| other.cost.total_cmp(&self.cost))
            .then_with(|| other.triangle_index.cmp(&self.triangle_index))
    }
}

impl PartialOrd for NavOpenNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn build_walkable_neighbors(
    triangles: &[CollisionTriangle],
    vertices: &[[NavVertexKey; 3]],
) -> Vec<Vec<usize>> {
    let mut neighbors = vec![Vec::new(); triangles.len()];
    let mut edge_owners = BTreeMap::<(NavVertexKey, NavVertexKey), usize>::new();
    for (triangle_index, triangle) in triangles.iter().enumerate() {
        if !triangle.is_walkable() {
            continue;
        }
        let Some(vertices) = vertices.get(triangle_index) else {
            continue;
        };
        for (a, b) in [
            (vertices[0], vertices[1]),
            (vertices[1], vertices[2]),
            (vertices[2], vertices[0]),
        ] {
            let edge = if a <= b { (a, b) } else { (b, a) };
            if let Some(other) = edge_owners.insert(edge, triangle_index) {
                if triangles
                    .get(other)
                    .is_some_and(CollisionTriangle::is_walkable)
                {
                    neighbors[triangle_index].push(other);
                    neighbors[other].push(triangle_index);
                }
            }
        }
    }
    neighbors
}

fn point_in_triangle_xy(point: [f32; 2], a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> bool {
    let v0 = [c[0] - a[0], c[1] - a[1]];
    let v1 = [b[0] - a[0], b[1] - a[1]];
    let v2 = [point[0] - a[0], point[1] - a[1]];
    let dot00 = dot2(v0, v0);
    let dot01 = dot2(v0, v1);
    let dot02 = dot2(v0, v2);
    let dot11 = dot2(v1, v1);
    let dot12 = dot2(v1, v2);
    let denom = dot00 * dot11 - dot01 * dot01;
    if denom.abs() <= 0.000001 {
        return false;
    }
    let inv_denom = 1.0 / denom;
    let u = (dot11 * dot02 - dot01 * dot12) * inv_denom;
    let v = (dot00 * dot12 - dot01 * dot02) * inv_denom;
    u >= -0.0001 && v >= -0.0001 && u + v <= 1.0001
}

fn ray_triangle_distance(
    origin: [f32; 3],
    direction: [f32; 3],
    triangle: &CollisionTriangle,
) -> Option<f32> {
    let edge1 = sub3(triangle.b, triangle.a);
    let edge2 = sub3(triangle.c, triangle.a);
    let h = cross3(direction, edge2);
    let a = dot3(edge1, h);
    if a.abs() <= 0.000001 {
        return None;
    }
    let f = 1.0 / a;
    let s = sub3(origin, triangle.a);
    let u = f * dot3(s, h);
    if !(-0.0001..=1.0001).contains(&u) {
        return None;
    }
    let q = cross3(s, edge1);
    let v = f * dot3(direction, q);
    if v < -0.0001 || u + v > 1.0001 {
        return None;
    }
    let t = f * dot3(edge2, q);
    (t >= 0.0).then_some(t)
}

/// From where to where the way of `length` from `origin` along the unit `direction` lies inside
/// a sector, if it comes through it.
fn stretch_inside_sector(
    origin: [f32; 3],
    direction: [f32; 3],
    length: f32,
    sector: &crate::RenderLevelSectorTopologyPlan,
) -> Option<[f32; 2]> {
    let (mut enters, mut leaves) = (0.0_f32, length);
    for plane in &sector.containment_planes {
        let height = dot3(origin, plane.normal) - plane.distance;
        let climb = dot3(direction, plane.normal);
        if climb < 0.0 {
            leaves = leaves.min(height / -climb);
        } else if climb > 0.0 {
            enters = enters.max(-height / climb);
        } else if height < 0.0 {
            return None;
        }
    }
    (enters <= leaves).then_some([enters, leaves])
}

fn point_inside_sector(point: [f32; 3], sector: &crate::RenderLevelSectorTopologyPlan) -> bool {
    sector.contains(point)
}

fn sweep_line_plane(
    origin: [f32; 3],
    ray_vector: [f32; 3],
    max_distance: f32,
    plane_normal: [f32; 3],
    plane_point: [f32; 3],
) -> bool {
    let mut offset = dot3(sub3(origin, plane_point), plane_normal);
    if offset.abs() <= 0.00001 {
        offset = 0.0;
    } else if offset < 0.0 {
        return false;
    }
    if max_distance < offset {
        return false;
    }
    let denominator = -dot3(ray_vector, plane_normal);
    if denominator <= 0.0 {
        return false;
    }
    if offset <= 0.0 {
        return true;
    }
    denominator * max_distance >= offset
}

fn distance_sq_point_segment_xy(point: [f32; 2], a: [f32; 3], b: [f32; 3]) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let ap = [point[0] - a[0], point[1] - a[1]];
    let denom = dot2(ab, ab);
    if denom <= 0.000001 {
        return dot2(ap, ap);
    }
    let t = (dot2(ap, ab) / denom).clamp(0.0, 1.0);
    let closest = [a[0] + ab[0] * t, a[1] + ab[1] * t];
    let delta = [point[0] - closest[0], point[1] - closest[1]];
    dot2(delta, delta)
}

fn ground_forward_from_yaw(yaw_radians: f32) -> [f32; 2] {
    [-yaw_radians.cos(), -yaw_radians.sin()]
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn dot2(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Adds an axis-aligned quad to a triangle soup.
    fn push_quad(vertices: &mut Vec<[f32; 3]>, indices: &mut Vec<u32>, corners: [[f32; 3]; 4]) {
        let base = vertices.len() as u32;
        vertices.extend(corners);
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Walks along +x from `start` and returns the final position.
    fn walk_forward(mesh: &WorldCollisionMesh, start: [f32; 3], distance: f32) -> [f32; 3] {
        let mut position = start;
        let mut walked = 0.0;
        while walked < distance {
            let report = mesh.resolve_ground_move(position, [4.0, 0.0], 14.0, 72.0, 22.0, 96.0);
            assert!(report.moved, "stuck at {position:?}");
            position = report.position;
            walked += 4.0;
        }
        position
    }

    #[test]
    fn a_walk_is_sent_no_nearer_the_floor_walls_than_the_walker_radius() {
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        // A degenerate triangle first, so kept triangles and source triangles differ.
        vertices.extend([[0.0; 3]; 3]);
        indices.extend([0, 1, 2]);
        push_quad(
            &mut vertices,
            &mut indices,
            [
                [0.0, 0.0, 10.0],
                [200.0, 0.0, 10.0],
                [200.0, 100.0, 10.0],
                [0.0, 100.0, 10.0],
            ],
        );
        let mut mesh = WorldCollisionMesh::from_indexed_vertices(&vertices, &indices);
        // Walls at x = 200 (inside towards -x) and y = 0 (inside towards +y).
        mesh.set_path_nodes(
            vec![None, Some(0), Some(0)],
            vec![re_formats::NilPathNode {
                links: Vec::new(),
                edges: vec![[-1.0, 0.0, -200.0], [0.0, 1.0, 0.0]],
            }],
        );
        let hit = mesh
            .raycast_walkable([195.0, 5.0, 100.0], [0.0, 0.0, -1.0], 500.0)
            .expect("floor");

        let kept = mesh
            .keep_off_walls(hit.position, hit.triangle_index, 20.0)
            .expect("pushed");
        assert!((kept[0] - 180.0).abs() < 0.01 && (kept[1] - 20.0).abs() < 0.01);
        assert!((kept[2] - 10.0).abs() < 0.01);
        // Far enough from both walls already: left where it is.
        assert_eq!(
            mesh.keep_off_walls([100.0, 50.0, 10.0], hit.triangle_index, 20.0),
            None
        );
    }

    /// A floor at height 80 ending in a drop at x = 100, a lower floor beyond it, and water
    /// lying over part of the lower floor.
    fn ledge_mesh() -> WorldCollisionMesh {
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        for (from, to, z) in [
            (0.0, 100.0, 80.0),
            (100.0, 300.0, 0.0),
            (200.0, 300.0, 20.0),
        ] {
            push_quad(
                &mut vertices,
                &mut indices,
                [
                    [from, 0.0, z],
                    [to, 0.0, z],
                    [to, 100.0, z],
                    [from, 100.0, z],
                ],
            );
        }
        let mut mesh = WorldCollisionMesh::from_indexed_vertices(&vertices, &indices);
        let facing_up = |z| Some([0.0, 0.0, 1.0, z]);
        mesh.set_view_planes(vec![
            facing_up(80.0),
            facing_up(80.0),
            facing_up(0.0),
            facing_up(0.0),
            None,
            None,
        ]);
        mesh.set_walk_floors(&[true, true, true, true, false, false]);
        mesh
    }

    #[test]
    fn a_step_never_goes_over_a_ledge() {
        let mesh = ledge_mesh();
        let over = mesh.resolve_ground_move([98.0, 50.0, 80.0], [4.0, 0.0], 14.0, 72.0, 22.0, 96.0);
        assert!(!over.moved && over.blocked);
        let along =
            mesh.resolve_ground_move([98.0, 50.0, 80.0], [0.0, 4.0], 14.0, 72.0, 22.0, 96.0);
        assert!(along.moved && along.position[2] == 80.0);
    }

    #[test]
    fn a_stop_on_the_edge_of_a_step_is_reached_from_above_it() {
        let mesh = ledge_mesh();
        // The way leads down the ledge by a stop on the lower floor, right under its edge.
        let stop = [100.0, 50.0, 60.0];
        let mut at = [80.0, 50.0, 80.0];
        let reached = (0..40).any(|_| {
            let (to, _, arrived) = mesh.walk_towards(at, stop, 1.0, 20.0);
            at = to;
            arrived
        });
        assert!(reached && at[0] == 100.0, "stuck at {at:?}");
    }

    #[test]
    fn a_click_goes_through_water_to_the_floor_under_it() {
        let hit = ledge_mesh()
            .raycast_seen([250.0, 50.0, 200.0], [0.0, 0.0, -1.0], 500.0)
            .expect("the floor under the water");
        assert_eq!(hit.position[2], 0.0);
        assert!(ledge_mesh().can_walk_on(hit.triangle_index));
        assert_eq!(
            ledge_mesh()
                .walker_floor([250.0, 50.0, 20.0], 20.0)
                .map(|floor| floor.z),
            Some(0.0)
        );
    }

    #[test]
    fn a_floor_not_meant_for_walking_is_not_walked_on() {
        let mut mesh = ledge_mesh();
        mesh.set_walk_floors(&[true, true, false, false, false, false]);
        let hit = mesh
            .raycast_seen([150.0, 50.0, 200.0], [0.0, 0.0, -1.0], 500.0)
            .expect("the lower floor");
        assert!(!mesh.can_walk_on(hit.triangle_index));
        assert!(mesh.walker_floor([150.0, 50.0, 0.0], 20.0).is_none());
    }

    #[test]
    fn a_walker_on_a_board_of_a_bridge_walks_the_bridge() {
        // The bridge, then a board lying on it, no way leading from the board.
        let rect = |from: f32, to: f32, z: f32| {
            [
                [from, 0.0, z],
                [to, 0.0, z],
                [to, 100.0, z],
                [from, 100.0, z],
            ]
        };
        for vertices in [
            [rect(0.0, 200.0, 0.0), rect(40.0, 60.0, 0.01)].concat(),
            [rect(40.0, 60.0, 0.01), rect(0.0, 200.0, 0.0)].concat(),
        ] {
            let mut mesh = WorldCollisionMesh::from_indexed_vertices(
                &vertices,
                &[0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7],
            );
            mesh.set_path_nodes(
                vec![Some(0), Some(0), Some(1), Some(1)],
                vec![re_formats::NilPathNode::default(); 2],
            );
            assert_eq!(
                mesh.walk_route([50.0, 50.0, 0.01], [150.0, 50.0, 0.0], 20.0, true),
                WalkRoute::Through(vec![[150.0, 50.0, 0.0]])
            );
        }
    }

    #[test]
    fn floors_with_no_way_between_them_are_closed_to_a_walk() {
        let mut mesh = ledge_mesh();
        mesh.set_path_nodes(
            vec![Some(0), Some(0), Some(1), Some(1), None, None],
            vec![re_formats::NilPathNode::default(); 2],
        );
        let from = [50.0, 50.0, 80.0];
        assert_eq!(
            mesh.walk_route(from, [150.0, 50.0, 0.0], 20.0, true),
            WalkRoute::Closed
        );
        assert_eq!(
            mesh.walk_route(from, [90.0, 50.0, 80.0], 20.0, true),
            WalkRoute::Through(vec![[90.0, 50.0, 80.0]])
        );
        // Nothing to stand on at the goal is no way either, while a walker that stands on no
        // floor has nothing to route over.
        let off_the_floors = [2000.0, 50.0, 0.0];
        assert_eq!(
            mesh.walk_route(from, off_the_floors, 20.0, true),
            WalkRoute::Closed
        );
        assert_eq!(
            mesh.walk_route(off_the_floors, from, 20.0, true),
            WalkRoute::Unknown
        );
    }

    #[test]
    fn ground_move_climbs_and_descends_stairs() {
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        let (tread, riser, width) = (24.0, 16.0, 64.0);
        push_quad(
            &mut vertices,
            &mut indices,
            [
                [-200.0, -width, 0.0],
                [0.0, -width, 0.0],
                [0.0, width, 0.0],
                [-200.0, width, 0.0],
            ],
        );
        for step in 0..6 {
            let x = step as f32 * tread;
            let (low, high) = (step as f32 * riser, (step + 1) as f32 * riser);
            push_quad(
                &mut vertices,
                &mut indices,
                [
                    [x, -width, low],
                    [x, width, low],
                    [x, width, high],
                    [x, -width, high],
                ],
            );
            let far = if step == 5 { x + 200.0 } else { x + tread };
            push_quad(
                &mut vertices,
                &mut indices,
                [
                    [x, -width, high],
                    [far, -width, high],
                    [far, width, high],
                    [x, width, high],
                ],
            );
        }
        let mesh = WorldCollisionMesh::from_indexed_vertices(&vertices, &indices);

        let top = walk_forward(&mesh, [-60.0, 0.0, 0.0], 260.0);
        assert_eq!(top[2], 96.0);

        let mut position = top;
        for _ in 0..80 {
            position = mesh
                .resolve_ground_move(position, [-4.0, 0.0], 14.0, 72.0, 22.0, 96.0)
                .position;
        }
        assert_eq!(position[2], 0.0);
    }

    #[test]
    fn ground_move_blocks_wall_taller_than_a_step() {
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        push_quad(
            &mut vertices,
            &mut indices,
            [
                [-200.0, -64.0, 0.0],
                [200.0, -64.0, 0.0],
                [200.0, 64.0, 0.0],
                [-200.0, 64.0, 0.0],
            ],
        );
        push_quad(
            &mut vertices,
            &mut indices,
            [
                [0.0, -64.0, 0.0],
                [0.0, 64.0, 0.0],
                [0.0, 64.0, 40.0],
                [0.0, -64.0, 40.0],
            ],
        );
        let mesh = WorldCollisionMesh::from_indexed_vertices(&vertices, &indices);
        let report =
            mesh.resolve_ground_move([-16.0, 0.0, 0.0], [4.0, 0.0], 14.0, 72.0, 22.0, 96.0);
        assert!(report.blocked);
    }

    #[test]
    fn ground_move_walks_up_a_ramp() {
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        push_quad(
            &mut vertices,
            &mut indices,
            [
                [-200.0, -64.0, 0.0],
                [0.0, -64.0, 0.0],
                [0.0, 64.0, 0.0],
                [-200.0, 64.0, 0.0],
            ],
        );
        // 30 degree ramp with a low kerb along each side.
        push_quad(
            &mut vertices,
            &mut indices,
            [
                [0.0, -64.0, 0.0],
                [160.0, -64.0, 92.4],
                [160.0, 64.0, 92.4],
                [0.0, 64.0, 0.0],
            ],
        );
        for y in [-64.0, 64.0] {
            push_quad(
                &mut vertices,
                &mut indices,
                [
                    [0.0, y, 0.0],
                    [160.0, y, 92.4],
                    [160.0, y, 100.4],
                    [0.0, y, 8.0],
                ],
            );
        }
        push_quad(
            &mut vertices,
            &mut indices,
            [
                [160.0, -64.0, 92.4],
                [360.0, -64.0, 92.4],
                [360.0, 64.0, 92.4],
                [160.0, 64.0, 92.4],
            ],
        );
        let mesh = WorldCollisionMesh::from_indexed_vertices(&vertices, &indices);

        let top = walk_forward(&mesh, [-40.0, 0.0, 0.0], 260.0);
        assert!((top[2] - 92.4).abs() < 0.01, "{top:?}");
    }

    #[test]
    fn floor_hit_preserves_source_sector_index() {
        let vertices = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]];
        let mesh = WorldCollisionMesh::from_indexed_vertices_with_triangle_sectors(
            &vertices,
            &[0, 1, 2],
            &[Some(7)],
        );
        let hit = mesh.floor_at_xy(2.0, 2.0).expect("floor");
        assert_eq!(hit.sector_index, Some(7));
    }

    #[test]
    fn floor_query_returns_highest_walkable_triangle_under_point() {
        let vertices = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [0.0, 0.0, 5.0],
            [10.0, 0.0, 5.0],
            [0.0, 10.0, 5.0],
        ];
        let mesh = WorldCollisionMesh::from_indexed_vertices(&vertices, &[0, 1, 2, 3, 4, 5]);
        let hit = mesh.floor_at_xy(2.0, 2.0).expect("floor");
        assert_eq!(hit.z, 5.0);
    }

    #[test]
    fn raycast_walkable_returns_nearest_floor_triangle() {
        let vertices = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [0.0, 0.0, 5.0],
            [10.0, 0.0, 5.0],
            [0.0, 10.0, 5.0],
        ];
        let mesh = WorldCollisionMesh::from_indexed_vertices(&vertices, &[0, 1, 2, 3, 4, 5]);
        let hit = mesh
            .raycast_walkable([2.0, 2.0, 20.0], [0.0, 0.0, -1.0], 100.0)
            .expect("ray hit");
        assert_eq!(hit.position, [2.0, 2.0, 5.0]);
        assert_eq!(hit.triangle_index, 1);
    }

    #[test]
    fn a_view_is_stopped_only_by_surfaces_facing_it() {
        // Two walls across the x axis at 10 and 20, the nearer one facing away.
        let wall = |x: f32| [[x, -50.0, -50.0], [x, 50.0, -50.0], [x, 0.0, 50.0]];
        let vertices = [wall(10.0), wall(20.0)].concat();
        let mut mesh = WorldCollisionMesh::from_indexed_vertices(&vertices, &[0, 1, 2, 3, 4, 5]);
        let view = |mesh: &WorldCollisionMesh| {
            mesh.raycast_facing([0.0, 0.0, 0.0], [2.0, 0.0, 0.0], 100.0)
        };
        mesh.set_view_planes(vec![
            Some([1.0, 0.0, 0.0, 10.0]),
            Some([-1.0, 0.0, 0.0, -20.0]),
        ]);
        assert_eq!(view(&mesh), Some(20.0));
        assert_eq!(
            mesh.raycast_facing([0.0; 3], [2.0, 0.0, 0.0], 15.0),
            None,
            "out of reach"
        );
        mesh.set_view_planes(vec![Some([-1.0, 0.0, 0.0, -10.0]), None]);
        assert_eq!(view(&mesh), Some(10.0));
        mesh.set_view_planes(vec![None, None]);
        assert_eq!(view(&mesh), None);
    }

    #[test]
    fn a_sphere_passes_far_above_a_wall_sliver_whose_corners_lie_on_one_line() {
        // Corners as a level has them: rounded, so that they are all but on one line.
        let mut mesh = WorldCollisionMesh::from_indexed_vertices(
            &[
                [24.0, 2368.0, -232.0],
                [120.0, 2286.7693, -232.0],
                [128.0, 2280.0, -232.0],
            ],
            &[0, 1, 2],
        );
        let length = 88.0f32.hypot(104.0);
        let normal = [-88.0 / length, -104.0 / length, 0.0];
        let d = normal[0] * 128.0 + normal[1] * 2280.0;
        mesh.set_view_planes(vec![Some([normal[0], normal[1], normal[2], d])]);

        let [x, y] = [76.0, 2324.0];
        let way = [-normal[0], -normal[1], 0.0];
        for height in [-150.0, 0.0, 120.0] {
            let sweep = mesh.sweep_sphere_facing([x, y, height], normal.map(|n| -n), 300.0, 10.0);
            assert_eq!(sweep, None, "{height} up");
        }
        let start = [x - way[0] * 50.0, y - way[1] * 50.0, -232.0];
        let sweep = mesh.sweep_sphere_facing(start, way, 300.0, 10.0);
        assert!(
            sweep.is_some_and(|sweep| (sweep - 40.0).abs() < 1.0),
            "{sweep:?}"
        );
    }

    #[test]
    fn a_sphere_stops_where_it_comes_into_a_room_against_its_wall() {
        // Beyond x = 100 lies a room with a wall along the way, 5 units off it.
        let wall = [
            [100.0, -5.0, -500.0],
            [100.0, -5.0, 500.0],
            [300.0, -5.0, 0.0],
        ];
        let mut mesh = WorldCollisionMesh::from_indexed_vertices(&wall, &[0, 1, 2]);
        mesh.set_view_planes(vec![Some([0.0, 1.0, 0.0, -5.0])]);
        mesh.triangles[0].sector_index = Some(0);
        let plane =
            |normal: [f32; 3], distance: f32| crate::RenderLevelPlanePlan { normal, distance };
        mesh.set_sector_topology(&[crate::RenderLevelSectorTopologyPlan {
            flags: 0,
            containment_planes: vec![plane([1.0, 0.0, 0.0], 100.0), plane([0.0, 1.0, 0.0], -5.0)],
            portals: Vec::new(),
        }]);
        let along_x = |y: f32, reach: f32| {
            mesh.sweep_sphere_facing([0.0, y, 0.0], [1.0, 0.0, 0.0], reach, 10.0)
        };
        assert_eq!(along_x(0.0, 300.0), Some(100.0));
        assert_eq!(
            along_x(3.0, 300.0),
            Some(100.0),
            "as long as it is against it"
        );
        assert_eq!(along_x(6.0, 300.0), None, "clear of the wall");
        assert_eq!(along_x(0.0, 90.0), None, "not in the room yet");
    }

    #[test]
    fn a_sphere_stops_where_it_touches_a_surface_facing_it() {
        let wall = [
            [100.0, -50.0, -50.0],
            [100.0, 50.0, -50.0],
            [100.0, 0.0, 50.0],
        ];
        let mut mesh = WorldCollisionMesh::from_indexed_vertices(&wall, &[0, 1, 2]);
        mesh.set_view_planes(vec![Some([-1.0, 0.0, 0.0, -100.0])]);
        let along_x = |y: f32, reach: f32| {
            mesh.sweep_sphere_facing([0.0, y, -40.0], [1.0, 0.0, 0.0], reach, 10.0)
        };
        assert_eq!(along_x(0.0, 300.0), Some(90.0), "straight at the wall");
        assert_eq!(
            along_x(0.0, 95.0),
            Some(90.0),
            "the wall is in the sphere's reach"
        );
        assert_eq!(along_x(0.0, 90.0), None, "not yet there");
        assert_eq!(along_x(54.0, 300.0), Some(90.0), "brushing the wall's end");
        assert_eq!(along_x(70.0, 300.0), None, "past the wall's end");

        let slanted = mesh
            .sweep_sphere_facing([0.0, 0.0, -40.0], [1.0, 0.1, 0.0], 300.0, 10.0)
            .expect("wall");
        assert!((slanted - 90.0 * 1.01f32.sqrt()).abs() < 0.001);

        let from = |x: f32, dx: f32| {
            mesh.sweep_sphere_facing([x, 0.0, -40.0], [dx, 0.0, 0.0], 300.0, 10.0)
        };
        assert_eq!(from(95.0, 1.0), Some(0.0), "already against it");
        assert_eq!(from(95.0, -1.0), None, "leaving it");
        assert_eq!(from(200.0, -1.0), None, "seen from behind");
        mesh.set_view_planes(vec![None]);
        assert_eq!(
            mesh.sweep_sphere_facing([0.0, 0.0, -40.0], [1.0, 0.0, 0.0], 300.0, 10.0),
            None,
            "a shaft of light or the like"
        );
    }

    #[test]
    fn raycast_solid_hits_wall_like_triangle() {
        let vertices = vec![[5.0, -5.0, -5.0], [5.0, 5.0, -5.0], [5.0, -5.0, 5.0]];
        let mesh = WorldCollisionMesh::from_indexed_vertices(&vertices, &[0, 1, 2]);
        assert_eq!(mesh.walkable_triangle_count(), 0);
        assert_eq!(mesh.wall_triangle_count(), 1);

        let hit = mesh
            .raycast_solid([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 100.0)
            .expect("ray hit");

        assert_eq!(hit.position, [5.0, 0.0, 0.0]);
        assert_eq!(hit.triangle_index, 0);
    }

    #[test]
    fn raycast_solid_excluding_continues_to_next_triangle() {
        let vertices = vec![
            [5.0, -5.0, -5.0],
            [5.0, 5.0, -5.0],
            [5.0, -5.0, 5.0],
            [10.0, -5.0, -5.0],
            [10.0, 5.0, -5.0],
            [10.0, -5.0, 5.0],
        ];
        let mesh = WorldCollisionMesh::from_indexed_vertices(&vertices, &[0, 1, 2, 3, 4, 5]);

        let first = mesh
            .raycast_solid([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 100.0)
            .expect("first hit");
        assert_eq!(first.triangle_index, 0);
        assert_eq!(first.position, [5.0, 0.0, 0.0]);

        let second = mesh
            .raycast_solid_excluding(
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                100.0,
                &[first.triangle_index],
            )
            .expect("second hit");
        assert_eq!(second.triangle_index, 1);
        assert_eq!(second.position, [10.0, 0.0, 0.0]);
    }

    #[test]
    fn raycast_solid_preserves_authored_downward_surface_normal() {
        let vertices = vec![[-5.0, -5.0, 5.0], [-5.0, 5.0, 5.0], [5.0, -5.0, 5.0]];
        let mesh = WorldCollisionMesh::from_indexed_vertices(&vertices, &[0, 1, 2]);
        let hit = mesh
            .raycast_solid([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 10.0)
            .expect("ceiling hit");

        assert_eq!(hit.position, [0.0, 0.0, 5.0]);
        assert_eq!(hit.normal, [0.0, 0.0, -1.0]);
    }

    fn test_sector(
        flags: u32,
        containment_planes: Vec<crate::RenderLevelPlanePlan>,
        portals: Vec<crate::RenderLevelPortalPlan>,
    ) -> crate::RenderLevelSectorTopologyPlan {
        crate::RenderLevelSectorTopologyPlan {
            flags,
            containment_planes,
            portals,
        }
    }

    fn test_plane(normal: [f32; 3], distance: f32) -> crate::RenderLevelPlanePlan {
        crate::RenderLevelPlanePlan { normal, distance }
    }

    #[test]
    fn what_is_put_down_stays_off_the_tops_of_walls() {
        let floor = |x: f32, z: f32| [[x, 0.0, z], [x + 20.0, 0.0, z], [x, 20.0, z]];
        let vertices = [floor(0.0, 0.0), floor(20.0, 40.0), floor(40.0, -100.0)].concat();
        let mut mesh = WorldCollisionMesh::from_indexed_vertices_with_triangle_sectors(
            &vertices,
            &[0, 1, 2, 3, 4, 5, 6, 7, 8],
            &[Some(0), Some(2), Some(1)],
        );
        let room = |from: f32, to: f32| {
            let sides = vec![
                test_plane([1.0, 0.0, 0.0], from),
                test_plane([-1.0, 0.0, 0.0], -to),
            ];
            test_sector(0, sides, Vec::new())
        };
        mesh.set_sector_topology(&[room(0.0, 20.0), room(40.0, 60.0), room(500.0, 501.0)]);
        let height = |x: f32| {
            mesh.floor_beside([1.0, 1.0, 0.0], [x, 1.0, 60.0])
                .map(|floor| floor.z)
        };
        assert_eq!(height(5.0), Some(0.0));
        assert_eq!(height(25.0), None);
        assert_eq!(height(45.0), Some(-100.0));
    }

    #[test]
    fn sector_lookup_uses_hint_then_world_fallback_and_preserves_missed_hint() {
        let mut mesh = WorldCollisionMesh::from_indexed_vertices(&[], &[]);
        mesh.set_sector_topology(&[
            test_sector(
                0,
                vec![
                    test_plane([1.0, 0.0, 0.0], 0.0),
                    test_plane([-1.0, 0.0, 0.0], -10.0),
                ],
                Vec::new(),
            ),
            test_sector(
                0,
                vec![
                    test_plane([1.0, 0.0, 0.0], 10.0),
                    test_plane([-1.0, 0.0, 0.0], -20.0),
                ],
                Vec::new(),
            ),
        ]);

        assert_eq!(
            mesh.find_containing_sector_with_hint([5.0, 0.0, 0.0], Some(0)),
            Some(0)
        );
        assert_eq!(
            mesh.find_containing_sector_with_hint([15.0, 0.0, 0.0], Some(0)),
            Some(1)
        );
        assert_eq!(
            mesh.find_containing_sector_with_hint([30.0, 0.0, 0.0], Some(0)),
            Some(0)
        );
    }

    #[test]
    fn sector_ray_recurses_through_portal_and_rejects_linked_sector_surface() {
        let topology = [
            test_sector(
                0,
                Vec::new(),
                vec![crate::RenderLevelPortalPlan {
                    linked_sector_index: Some(1),
                    vertices: [[10.0, 0.0, 0.0]; 4],
                    plane_point: [10.0, 0.0, 0.0],
                    plane_normal: [-1.0, 0.0, 0.0],
                }],
            ),
            test_sector(0, Vec::new(), Vec::new()),
        ];

        let mut clear = WorldCollisionMesh::from_indexed_vertices(&[], &[]);
        clear.set_sector_topology(&topology);
        assert!(clear.can_ray_pass_through_sector([5.0, 0.0, 0.0], 0, [15.0, 0.0, 0.0], 100.0,));

        let mut blocked = WorldCollisionMesh::from_indexed_vertices_with_triangle_sectors(
            &[[12.0, -5.0, -5.0], [12.0, 5.0, -5.0], [12.0, -5.0, 5.0]],
            &[0, 1, 2],
            &[Some(1)],
        );
        blocked.set_sector_topology(&topology);
        assert!(!blocked.can_ray_pass_through_sector([5.0, 0.0, 0.0], 0, [15.0, 0.0, 0.0], 100.0,));
    }

    #[test]
    fn sector_lookup_preserves_sector_flags() {
        let mut mesh = WorldCollisionMesh::from_indexed_vertices(&[], &[]);
        mesh.set_sector_topology(&[
            test_sector(
                0x02,
                vec![
                    test_plane([1.0, 0.0, 0.0], 0.0),
                    test_plane([-1.0, 0.0, 0.0], -10.0),
                ],
                Vec::new(),
            ),
            test_sector(
                0x40,
                vec![
                    test_plane([1.0, 0.0, 0.0], 10.0),
                    test_plane([-1.0, 0.0, 0.0], -20.0),
                ],
                Vec::new(),
            ),
        ]);

        assert_eq!(mesh.sector_flags_at([5.0, 0.0, 0.0]), Some(0x02));
        assert_eq!(mesh.sector_flags_at([15.0, 0.0, 0.0]), Some(0x40));
    }

    #[test]
    fn player_snaps_to_floor_and_blocks_void() {
        let vertices = vec![[0.0, 0.0, 0.0], [50.0, 0.0, 0.0], [0.0, 50.0, 0.0]];
        let mesh = WorldCollisionMesh::from_indexed_vertices(&vertices, &[0, 1, 2]);
        let mut player = PlayerController::new([48.0, 1.0, 8.0]);
        assert!(player.snap_to_world(&mesh).is_some());
        assert_eq!(player.position[2], 0.0);

        let report = player.step(
            PlayerMoveInput {
                local_forward: 1.0,
                yaw_radians: std::f32::consts::PI,
                ..PlayerMoveInput::default()
            },
            10.0,
            Some(&mesh),
        );
        assert!(report.blocked);
        assert_eq!(player.position[2], 0.0);
    }

    #[test]
    fn ground_path_routes_across_walkable_triangle_adjacency() {
        let vertices = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [10.0, 10.0, 0.0],
            [20.0, 0.0, 0.0],
            [20.0, 10.0, 0.0],
        ];
        let mesh = WorldCollisionMesh::from_indexed_vertices(
            &vertices,
            &[0, 1, 2, 1, 3, 2, 1, 4, 3, 4, 5, 3],
        );
        let path = mesh
            .find_ground_path([1.0, 1.0, 0.0], [19.0, 9.0, 0.0], 1.0, 72.0, 18.0, 64.0)
            .expect("path");
        assert!(!path.is_empty());
        assert_eq!(path.last().copied(), Some([19.0, 9.0, 0.0]));
        assert!(path.len() >= 2);
    }

    #[test]
    fn ground_path_routes_around_wall_when_gap_exists() {
        let mut vertices = Vec::new();
        for y in [0.0, 10.0, 20.0] {
            for x in [0.0, 10.0, 20.0, 30.0] {
                vertices.push([x, y, 0.0]);
            }
        }
        let mut indices = Vec::new();
        for row in 0..2u32 {
            for col in 0..3u32 {
                let a = row * 4 + col;
                let b = a + 1;
                let c = a + 4;
                let d = c + 1;
                indices.extend_from_slice(&[a, b, c, b, d, c]);
            }
        }
        let wall_base = vertices.len() as u32;
        vertices.extend_from_slice(&[
            [15.0, 0.0, 0.0],
            [15.0, 12.0, 0.0],
            [15.0, 12.0, 100.0],
            [15.0, 0.0, 100.0],
        ]);
        indices.extend_from_slice(&[
            wall_base,
            wall_base + 1,
            wall_base + 2,
            wall_base,
            wall_base + 2,
            wall_base + 3,
        ]);
        let mesh = WorldCollisionMesh::from_indexed_vertices(&vertices, &indices);
        let path = mesh
            .find_ground_path([2.0, 5.0, 0.0], [28.0, 5.0, 0.0], 1.0, 72.0, 18.0, 64.0)
            .expect("route around wall");
        assert_eq!(path.last().copied(), Some([28.0, 5.0, 0.0]));
        assert!(path.iter().any(|waypoint| waypoint[1] > 12.0));
    }

    #[test]
    fn shared_ground_move_blocks_wall_and_preserves_floor_sector() {
        let vertices = vec![
            [-50.0, -50.0, 0.0],
            [50.0, -50.0, 0.0],
            [-50.0, 50.0, 0.0],
            [50.0, -50.0, 0.0],
            [50.0, 50.0, 0.0],
            [-50.0, 50.0, 0.0],
            [5.0, -50.0, 0.0],
            [5.0, 50.0, 0.0],
            [5.0, -50.0, 100.0],
        ];
        let mesh = WorldCollisionMesh::from_indexed_vertices_with_triangle_sectors(
            &vertices,
            &[0, 1, 2, 3, 4, 5, 6, 7, 8],
            &[Some(12), Some(12), None],
        );
        let report = mesh.resolve_ground_move([0.0, 0.0, 0.0], [10.0, 0.0], 2.0, 72.0, 18.0, 64.0);
        assert!(report.blocked);
        assert!(!report.moved);
        assert_eq!(report.position, [0.0, 0.0, 0.0]);
        assert_eq!(report.sector_index, Some(12));

        let mut controller = PlayerController::new([0.0, 0.0, 0.0]);
        let report = controller.step(
            PlayerMoveInput {
                local_forward: 1.0,
                yaw_radians: 0.0,
                ..PlayerMoveInput::default()
            },
            0.016,
            Some(&mesh),
        );
        assert_eq!(report.sector_index, Some(12));
    }

    #[test]
    fn wall_like_triangle_blocks_capsule_motion() {
        let vertices = vec![
            [0.0, -50.0, 0.0],
            [0.0, 50.0, 0.0],
            [0.0, 50.0, 80.0],
            [-50.0, -50.0, 0.0],
            [50.0, -50.0, 0.0],
            [-50.0, 50.0, 0.0],
            [50.0, 50.0, 0.0],
        ];
        let mesh =
            WorldCollisionMesh::from_indexed_vertices(&vertices, &[0, 1, 2, 3, 4, 5, 4, 6, 5]);
        assert!(mesh.blocks_capsule_segment([-20.0, 0.0, 0.0], [20.0, 0.0, 0.0], 8.0, 72.0, 22.0));
        assert!(mesh.blocks_capsule_at([0.0, 0.0, 0.0], 8.0, 72.0));
        assert!(!mesh.blocks_capsule_at([80.0, 0.0, 0.0], 8.0, 72.0));
    }

    /// Asking only the triangles near a spot or a line gives what asking them all does.
    #[test]
    fn near_triangles_answer_as_the_whole_mesh_does() {
        let mut seed = 11u32;
        let mut next = |low: f32, high: f32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            low + (seed >> 16) as f32 / 65_536.0 * (high - low)
        };
        let mut vertices = Vec::new();
        for triangle in 0..1500 {
            let reach = if triangle % 50 == 0 { 1200.0 } else { 120.0 };
            let corner = [
                next(-1500.0, 1500.0),
                next(-800.0, 2500.0),
                next(0.0, 300.0),
            ];
            vertices.push(corner);
            for _ in 0..2 {
                vertices.push([
                    corner[0] + next(-reach, reach),
                    corner[1] + next(-reach, reach),
                    corner[2] + next(-80.0, 80.0),
                ]);
            }
        }
        let indices = (0..vertices.len() as u32).collect::<Vec<_>>();
        let mut near = WorldCollisionMesh::from_indexed_vertices(&vertices, &indices);
        near.set_view_planes(
            vertices
                .chunks_exact(3)
                .enumerate()
                .map(|(index, corners)| {
                    let triangle = CollisionTriangle::new(corners[0], corners[1], corners[2])?;
                    let [x, y, z] = triangle.normal;
                    (index % 7 != 0).then(|| [x, y, z, dot3(triangle.a, triangle.normal)])
                })
                .collect(),
        );
        let mut whole = near.clone();
        whole.grid = TriangleGrid::undivided(whole.triangles.len());
        let (mut hits, mut blocked) = (0, 0);
        for turn in 0..1500 {
            let from = [
                next(-1800.0, 1800.0),
                next(-1100.0, 2800.0),
                next(-20.0, 320.0),
            ];
            let mut way = [next(-1.0, 1.0), next(-1.0, 1.0), next(-1.0, 1.0)];
            if turn % 10 == 0 {
                way[turn / 10 % 2] = 0.0;
            }
            let length = if turn % 3 == 0 {
                1.0e6
            } else {
                next(5.0, 900.0)
            };
            let [x, y, z] = from;
            assert_eq!(
                near.walk_floor_near(x, y, z, 60.0, 120.0),
                whole.walk_floor_near(x, y, z, 60.0, 120.0)
            );
            assert_eq!(
                near.floor_at_xy_near(x, y, z, 60.0, 120.0),
                whole.floor_at_xy_near(x, y, z, 60.0, 120.0)
            );
            let hit = near.raycast_solid(from, way, length);
            hits += usize::from(hit.is_some());
            assert_eq!(hit, whole.raycast_solid(from, way, length));
            assert_eq!(
                near.raycast_walkable(from, way, length),
                whole.raycast_walkable(from, way, length)
            );
            assert_eq!(
                near.raycast_seen(from, way, length),
                whole.raycast_seen(from, way, length)
            );
            assert_eq!(
                near.sweep_sphere_facing(from, way, length, 30.0),
                whole.sweep_sphere_facing(from, way, length, 30.0)
            );
            let to = [x + way[0] * 90.0, y + way[1] * 90.0, z];
            let stopped = near.blocks_capsule_segment(from, to, 16.0, 72.0, 18.0);
            blocked += usize::from(stopped);
            assert_eq!(
                stopped,
                whole.blocks_capsule_segment(from, to, 16.0, 72.0, 18.0)
            );
            assert_eq!(
                near.blocks_capsule_at(from, 16.0, 72.0),
                whole.blocks_capsule_at(from, 16.0, 72.0)
            );
        }
        assert!(hits > 200 && blocked > 100 && blocked < 1400);
    }
}
