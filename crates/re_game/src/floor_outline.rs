//! Where the floors of a level end, at a wall or over a ledge, as lines seen from above.

use crate::triangle_grid::TriangleGrid;

/// How far outside an edge of a floor another floor is looked for.
const OUTSIDE: f32 = 0.75;
/// How far short of each other two floors that touch may be cut.
const TOUCH: f32 = 0.25;
/// A shorter gap between floors is a flaw in how they were cut, not an end of the floor.
const FLAW: f32 = 2.0;
/// How far above or below a walker's feet an end of a floor still counts.
const HEIGHT: f32 = 40.0;

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct FloorOutline {
    lines: Vec<[[f32; 3]; 2]>,
    grid: TriangleGrid,
}

impl FloorOutline {
    /// The outline of floors given by their corners. A walker gets from one onto another that
    /// lies at most `step` higher or lower.
    pub(crate) fn new(floors: &[[[f32; 3]; 3]], step: f32) -> Self {
        let near = grid_over(floors);
        let mut lines = Vec::new();
        let mut goes_on = Vec::new();
        for (index, floor) in floors.iter().enumerate() {
            for side in 0..3 {
                let [from, to, inside] = [0, 1, 2].map(|corner| floor[(side + corner) % 3]);
                let along = [to[0] - from[0], to[1] - from[1]];
                let length = along[0].hypot(along[1]);
                if length < FLAW {
                    continue;
                }
                let mut outward = [along[1] / length, -along[0] / length];
                let across = [0, 1].map(|axis| inside[axis] - from[axis]);
                if outward[0] * across[0] + outward[1] * across[1] > 0.0 {
                    outward = outward.map(|axis| -axis);
                }
                let beside = |at: [f32; 3]| [0, 1].map(|axis| at[axis] + outward[axis] * OUTSIDE);
                let ends = [beside(from), beside(to)];
                goes_on.clear();
                for other in near.along(ends[0], ends[1], 0.0) {
                    if other == index {
                        continue;
                    }
                    let Some([enters, leaves]) = stretch_over(ends, &floors[other]) else {
                        continue;
                    };
                    let part = (enters + leaves) * 0.5;
                    let at = [0, 1].map(|axis| ends[0][axis] + along[axis] * part);
                    let own = from[2] + (to[2] - from[2]) * part;
                    if (height_at(&floors[other], at) - own).abs() <= step {
                        goes_on.push([enters, leaves]);
                    }
                }
                goes_on.sort_by(|a, b| a[0].total_cmp(&b[0]));
                let mut reached = 0.0;
                for &[enters, leaves] in goes_on.iter().chain([&[1.0, 1.0]]) {
                    if (enters - reached) * length >= FLAW {
                        lines.push([reached, enters].map(|part| {
                            [0, 1, 2].map(|axis| from[axis] + (to[axis] - from[axis]) * part)
                        }));
                    }
                    reached = leaves.max(reached);
                }
            }
        }
        let grid = grid_over(&lines);
        Self { lines, grid }
    }

    /// How far a walker at `position` is from the nearest end of the floor, up to `reach`.
    pub(crate) fn distance(&self, position: [f32; 3], reach: f32) -> f32 {
        let spot = [position[0], position[1]];
        self.grid
            .along(spot, spot, reach)
            .filter_map(|index| {
                let [from, to] = self.lines[index];
                let along = [0, 1].map(|axis| to[axis] - from[axis]);
                let across = [0, 1].map(|axis| spot[axis] - from[axis]);
                let length_sq = along[0] * along[0] + along[1] * along[1];
                let part = (across[0] * along[0] + across[1] * along[1]) / length_sq;
                let part = part.clamp(0.0, 1.0);
                let height = from[2] + (to[2] - from[2]) * part;
                ((height - position[2]).abs() <= HEIGHT)
                    .then(|| (across[0] - along[0] * part).hypot(across[1] - along[1] * part))
            })
            .fold(reach, f32::min)
    }
}

fn grid_over<const CORNERS: usize>(shapes: &[[[f32; 3]; CORNERS]]) -> TriangleGrid {
    let bounds = shapes.iter().map(|corners| {
        let end = |least: f32, choose: fn(f32, f32) -> f32| {
            [0, 1, 2].map(|axis| corners.iter().map(|at| at[axis]).fold(least, choose))
        };
        (
            end(f32::INFINITY, f32::min),
            end(f32::NEG_INFINITY, f32::max),
        )
    });
    TriangleGrid::new(&bounds.collect::<Vec<_>>())
}

/// Which part of the line between two spots lies over a floor, seen from above.
fn stretch_over([from, to]: [[f32; 2]; 2], floor: &[[f32; 3]; 3]) -> Option<[f32; 2]> {
    let [a, b, c] = *floor;
    let turn = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let (mut enters, mut leaves) = (0.0f32, 1.0f32);
    for (a, b) in [(a, b), (b, c), (c, a)] {
        let along = [b[0] - a[0], b[1] - a[1]].map(|axis| axis * turn.signum());
        let length = along[0].hypot(along[1]).max(0.0001);
        let inside =
            |at: [f32; 2]| (along[0] * (at[1] - a[1]) - along[1] * (at[0] - a[0])) / length + TOUCH;
        let (start, end) = (inside(from), inside(to));
        if start < 0.0 && end < 0.0 {
            return None;
        }
        if start < 0.0 {
            enters = enters.max(start / (start - end));
        } else if end < 0.0 {
            leaves = leaves.min(start / (start - end));
        }
    }
    (enters < leaves).then_some([enters, leaves])
}

/// How high the plane of a floor lies at a spot.
fn height_at(&[a, b, c]: &[[f32; 3]; 3], spot: [f32; 2]) -> f32 {
    let [ab, ac] = [b, c].map(|corner| [0, 1, 2].map(|axis| corner[axis] - a[axis]));
    let turn = ab[0] * ac[1] - ab[1] * ac[0];
    let [x, y] = [spot[0] - a[0], spot[1] - a[1]];
    a[2] + (ab[2] * (x * ac[1] - y * ac[0]) + ac[2] * (ab[0] * y - ab[1] * x)) / turn
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f32, y: f32, z: f32) -> [[[f32; 3]; 3]; 2] {
        let [a, b, c, d] = [
            [x, y, z],
            [x + 100.0, y, z],
            [x + 100.0, y + 100.0, z],
            [x, y + 100.0, z],
        ];
        [[a, b, c], [a, c, d]]
    }

    #[test]
    fn floors_a_step_apart_go_on_and_a_ledge_ends_them() {
        let floors = [
            square(0.0, 0.0, 0.0),
            square(100.0, 0.0, 16.0),
            square(200.0, 0.0, 200.0),
        ];
        let outline = FloorOutline::new(&floors.concat(), 30.0);

        assert_eq!(outline.distance([50.0, 40.0, 0.0], 60.0), 40.0);
        assert_eq!(outline.distance([99.0, 50.0, 0.0], 30.0), 30.0);
        assert_eq!(outline.distance([190.0, 50.0, 16.0], 30.0), 10.0);
        // The ends of a floor far above are not in the way.
        assert_eq!(outline.distance([150.0, 50.0, 16.0], 60.0), 50.0);
    }

    #[test]
    fn a_floor_ends_only_where_no_other_lies_beside_it() {
        let mut floors = square(0.0, 0.0, 0.0).to_vec();
        floors.extend([[[100.0, 0.0, 0.0], [130.0, 0.0, 0.0], [100.0, 30.0, 0.0]]]);
        let outline = FloorOutline::new(&floors, 30.0);

        assert_eq!(outline.distance([90.0, 15.0, 0.0], 10.0), 10.0);
        assert!((outline.distance([95.0, 60.0, 0.0], 10.0) - 5.0).abs() < 0.01);
    }
}
