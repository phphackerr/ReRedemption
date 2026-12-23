//! Walking where a stick points.
//!
//! A click names a spot, and the way there leads over the level's floors, so a walk to it never
//! asks about walls. A stick only names a direction. Here each of its steps is held on those
//! same floors: it goes from one onto another only where they are joined, never over a ledge,
//! and slides along a wall it is pushed against.

use re_formats::NilPathLink;

use crate::{WorldCollisionMesh, walk_graph::WalkGraph};

/// The longest step that is taken at once.
const LONGEST_STEP: f32 = 8.0;
/// How much nearer a wall one step may come by the rounding of its numbers alone.
const SLACK: f32 = 0.002;
/// How much room to either side a way through that is too narrow for the walker must leave.
const NARROW_ROOM: f32 = 0.5;
/// How often a way through is looked at on the stretch ahead.
const AHEAD_LOOKS: u32 = 8;
/// Turned aside by more than this, the walker would rather go through a narrow way.
const WELL_ASIDE: f32 = 30.0;
/// A step that does not go is turned aside by this much at a time...
const TURN_DEGREES: f32 = 15.0;
/// ...this many times at most: pushed nearly straight against a wall, the walker stands.
const TURNS: u32 = 5;
/// How often the turn at which a step just goes is looked for more closely.
const CLOSER_LOOKS: u32 = 5;

/// A step of a walk that follows a stick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SteeredStep {
    pub position: [f32; 3],
    pub sector_index: Option<u32>,
    /// Which way it went, which is not where the stick points along a wall.
    pub direction: [f32; 2],
    /// How much of the wanted distance was made.
    pub part: f32,
}

impl WorldCollisionMesh {
    /// Whether a walker stands on a floor the level knows the ways from.
    pub fn can_steer_from(&self, position: [f32; 3]) -> bool {
        self.has_walk_graph() && self.floor_among(&[], position).is_some()
    }

    /// Where a walker of `radius` at `from` comes to when it goes `distance` along the unit
    /// `heading`, or aside from it along what stands there. `is_free` tells whether no thing is
    /// in the way at a spot. `None` when it stays where it is.
    pub fn steer(
        &self,
        from: [f32; 3],
        heading: [f32; 2],
        distance: f32,
        radius: f32,
        is_free: impl Fn([f32; 3]) -> bool,
    ) -> Option<SteeredStep> {
        // A long step could leap over what is in its way.
        let steps = (distance / LONGEST_STEP).ceil().max(1.0);
        let mut last = None;
        let mut at = from;
        for _ in 0..steps as u32 {
            let Some(step) = self.steer_a_step(at, heading, distance / steps, radius, &is_free)
            else {
                break;
            };
            at = step.position;
            last = Some(step);
        }
        let gone = [at[0] - from[0], at[1] - from[1]];
        let length = gone[0].hypot(gone[1]);
        (length > 0.0).then_some(SteeredStep {
            direction: gone.map(|axis| axis / length),
            part: length / distance,
            ..last?
        })
    }

    fn steer_a_step(
        &self,
        from: [f32; 3],
        heading: [f32; 2],
        distance: f32,
        radius: f32,
        is_free: &impl Fn([f32; 3]) -> bool,
    ) -> Option<SteeredStep> {
        let node = self.floor_among(&[], from)?.0;
        let graph = self.walk_graph();
        let start = [from[0], from[1]];
        let floors = node.map_or_else(Vec::new, |node| {
            graph.floors_within(node, start, distance + 1.0)
        });
        let outline = self.floor_outline();
        let before = outline.distance(from, radius);
        let step = |degrees: f32, wanted: f32, room: f32| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            let direction = [
                heading[0] * cos - heading[1] * sin,
                heading[0] * sin + heading[1] * cos,
            ];
            let length = wanted * cos;
            let to = [
                from[0] + direction[0] * length,
                from[1] + direction[1] * length,
            ];
            let (_, z, sector_index) = self.floor_among(&floors, [to[0], to[1], from[2]])?;
            let position = [to[0], to[1], z];
            let keeps_off = outline.distance(position, room) >= before.min(room) - SLACK;
            (keeps_off && is_free(position)).then_some(SteeredStep {
                position,
                sector_index,
                direction,
                part: length / distance,
            })
        };
        if let Some(straight) = step(0.0, distance, radius) {
            return Some(straight);
        }
        let aside = |wanted: f32| {
            (1..=TURNS).find_map(|turn| {
                let sides = [1.0, -1.0].into_iter().filter_map(|side| {
                    let mut goes = turn as f32 * TURN_DEGREES;
                    let mut stands = goes - TURN_DEGREES;
                    let mut found = step(goes * side, wanted, radius)?;
                    for _ in 0..CLOSER_LOOKS {
                        let between = (goes + stands) * 0.5;
                        match step(between * side, wanted, radius) {
                            Some(nearer) => (goes, found) = (between, nearer),
                            None => stands = between,
                        }
                    }
                    Some((goes, found))
                });
                sides.min_by(|a, b| a.0.total_cmp(&b.0))
            })
        };
        let slides = aside(distance);
        if let Some((turn, found)) = slides
            && turn <= WELL_ASIDE
        {
            return Some(found);
        }
        // Into a way too narrow for its width the walker goes when it is headed right through.
        let mut z = from[2];
        let goes_through = (1..=AHEAD_LOOKS).all(|look| {
            let far = radius * 2.0 * look as f32 / AHEAD_LOOKS as f32;
            let to = [from[0] + heading[0] * far, from[1] + heading[1] * far, z];
            self.floor_among(&[], to).is_some_and(|floor| {
                z = floor.1;
                outline.distance([to[0], to[1], z], NARROW_ROOM) >= NARROW_ROOM
            })
        });
        if goes_through && let Some(found) = step(0.0, distance, NARROW_ROOM) {
            return Some(found);
        }
        // Short of a wall by less than a step, a smaller one still goes.
        slides
            .map(|(_, found)| found)
            .or_else(|| step(0.0, distance * 0.25, radius))
            .or_else(|| Some(aside(distance * 0.25)?.1))
    }
}

impl WalkGraph {
    /// The floors joined to `node` by ways that all lie within `reach` of a walker at `from`,
    /// that floor first.
    fn floors_within(&self, node: u32, from: [f32; 2], reach: f32) -> Vec<u32> {
        let mut floors = vec![node];
        let mut next = 0;
        while let Some(&floor) = floors.get(next) {
            next += 1;
            for link in self.links(floor) {
                if let Some(beyond) = link.node
                    && !floors.contains(&beyond)
                    && distance_to(link, from) <= reach
                {
                    floors.push(beyond);
                }
            }
        }
        floors
    }
}

/// How far a spot is from a way between two floors, seen from above.
fn distance_to(link: &NilPathLink, spot: [f32; 2]) -> f32 {
    let along = [0, 1].map(|axis| link.direction[axis] * link.length);
    let across = [0, 1].map(|axis| spot[axis] - link.start[axis]);
    let length_sq = along[0] * along[0] + along[1] * along[1];
    let part = (across[0] * along[0] + across[1] * along[1]) / length_sq.max(0.0001);
    let part = part.clamp(0.0, 1.0);
    (across[0] - along[0] * part).hypot(across[1] - along[1] * part)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A room and one behind a doorway at x = 200, a step up into it, and a ledge at x = 400.
    fn rooms(doorway: [f32; 2]) -> WorldCollisionMesh {
        let floors = [
            ([0.0, 0.0], [200.0, 200.0], 0.0),
            ([200.0, doorway[0]], [220.0, doorway[1]], 16.0),
            ([220.0, 0.0], [400.0, 200.0], 16.0),
            ([400.0, 0.0], [600.0, 200.0], -100.0),
        ];
        let vertices = floors.map(|([west, south], [east, north], z)| {
            [
                [west, south, z],
                [east, south, z],
                [east, north, z],
                [west, north, z],
            ]
        });
        let indices = (0..4).flat_map(|floor| [0, 1, 2, 0, 2, 3].map(|at| floor * 4 + at));
        let mut mesh = WorldCollisionMesh::from_indexed_vertices(
            &vertices.concat(),
            &indices.collect::<Vec<_>>(),
        );
        mesh.set_path_nodes(
            (0..4).flat_map(|floor| [Some(floor); 2]).collect(),
            vec![re_formats::NilPathNode::default(); 4],
        );
        mesh
    }

    fn walk(mesh: &WorldCollisionMesh, mut at: [f32; 3], heading: [f32; 2]) -> [f32; 3] {
        for _ in 0..200 {
            match mesh.steer(at, heading, 4.0, 20.0, |_| true) {
                Some(step) => at = step.position,
                None => break,
            }
        }
        at
    }

    fn near(at: [f32; 3], to: [f32; 3]) -> bool {
        (0..3).all(|axis| (at[axis] - to[axis]).abs() < 1.5)
    }

    #[test]
    fn a_stick_leads_through_a_doorway_and_stops_at_a_ledge() {
        let mesh = rooms([70.0, 130.0]);
        assert!(mesh.can_steer_from([50.0, 100.0, 0.0]));
        let end = walk(&mesh, [48.0, 100.0, 0.0], [1.0, 0.0]);
        assert!(near(end, [380.0, 100.0, 16.0]), "{end:?}");
    }

    #[test]
    fn a_stick_held_against_a_wall_slides_along_it() {
        let mesh = rooms([70.0, 130.0]);
        let aslant = std::f32::consts::FRAC_1_SQRT_2;
        let corner = walk(&mesh, [50.0, 100.0, 0.0], [-aslant, aslant]);
        assert!(near(corner, [20.0, 180.0, 0.0]), "{corner:?}");
        // Straight against it the walker stands.
        let against = walk(&mesh, [48.0, 170.0, 0.0], [1.0, 0.0]);
        assert!(near(against, [180.0, 170.0, 0.0]), "{against:?}");
    }

    #[test]
    fn a_narrow_doorway_is_gone_through_when_headed_for() {
        let mesh = rooms([85.0, 115.0]);
        let end = walk(&mesh, [48.0, 100.0, 0.0], [1.0, 0.0]);
        assert!(near(end, [380.0, 100.0, 16.0]), "{end:?}");
    }

    #[test]
    fn a_long_step_does_not_leap_over_a_wall_or_a_thing() {
        let mesh = rooms([90.0, 91.0]);
        let step = mesh.steer([170.0, 50.0, 0.0], [1.0, 0.0], 100.0, 20.0, |_| true);
        assert!(
            step.is_none_or(|step| step.position[0] <= 180.5),
            "{step:?}"
        );
        let thing = |at: [f32; 3]| (at[0] - 100.0).abs() > 10.0;
        let step = mesh.steer([80.0, 100.0, 0.0], [1.0, 0.0], 60.0, 20.0, thing);
        assert!(step.is_none_or(|step| step.position[0] <= 90.0), "{step:?}");
    }
}
