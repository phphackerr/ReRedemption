//! Which triangles of a level lie near a spot, seen from above, so that a question about one
//! spot does not go through the whole level.

/// How wide a cell is, unless the level is too large for that many.
const CELL: f32 = 128.0;
/// The most cells along a side.
const MAX_CELLS: usize = 256;
/// What the triangle tests let pass around the edges of a triangle.
const MARGIN: f32 = 1.0;

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct TriangleGrid {
    origin: [f32; 2],
    cell: [f32; 2],
    size: [usize; 2],
    /// Where each cell's triangles begin in `triangles`, and the end of the last cell's.
    starts: Vec<u32>,
    /// The triangles of each cell in turn, in mesh order.
    triangles: Vec<u32>,
}

impl TriangleGrid {
    /// A grid over triangles given by their lowest and highest corners.
    pub(crate) fn new(bounds: &[([f32; 3], [f32; 3])]) -> Self {
        if bounds.is_empty() {
            return Self::default();
        }
        let origin = [0, 1].map(|axis| {
            bounds
                .iter()
                .map(|(min, _)| min[axis])
                .fold(f32::INFINITY, f32::min)
                - MARGIN
        });
        let extent = [0, 1].map(|axis| {
            bounds
                .iter()
                .map(|(_, max)| max[axis])
                .fold(f32::NEG_INFINITY, f32::max)
                + MARGIN
                - origin[axis]
        });
        let size = extent.map(|extent| ((extent / CELL).ceil() as usize).clamp(1, MAX_CELLS));
        let cell = [0, 1].map(|axis| extent[axis] / size[axis] as f32);
        let mut grid = Self {
            origin,
            cell,
            size,
            starts: vec![0; size[0] * size[1] + 1],
            triangles: Vec::new(),
        };
        let covered = |grid: &Self, (min, max): &([f32; 3], [f32; 3])| {
            grid.cells([min[0], min[1]], [max[0], max[1]], MARGIN)
                .collect::<Vec<_>>()
        };
        for triangle in bounds {
            for cell in covered(&grid, triangle) {
                grid.starts[cell + 1] += 1;
            }
        }
        for cell in 1..grid.starts.len() {
            grid.starts[cell] += grid.starts[cell - 1];
        }
        let mut next = grid.starts.clone();
        grid.triangles = vec![0; *grid.starts.last().unwrap_or(&0) as usize];
        for (index, triangle) in bounds.iter().enumerate() {
            for cell in covered(&grid, triangle) {
                grid.triangles[next[cell] as usize] = index as u32;
                next[cell] += 1;
            }
        }
        grid
    }

    /// One cell that holds all of `count` triangles, wherever they lie.
    #[cfg(test)]
    pub(crate) fn undivided(count: usize) -> Self {
        Self {
            origin: [-1.0e9; 2],
            cell: [2.0e9; 2],
            size: [1; 2],
            starts: vec![0, count as u32],
            triangles: (0..count as u32).collect(),
        }
    }

    /// The cell `value` falls in along `axis`; the nearest one for a spot off the grid.
    fn cell_along(&self, axis: usize, value: f32) -> usize {
        let cell = (value - self.origin[axis]) / self.cell[axis];
        (cell.max(0.0) as usize).min(self.size[axis].saturating_sub(1))
    }

    /// The cells of the rectangle from `min` to `max`, with `reach` more on each side.
    fn cells(&self, min: [f32; 2], max: [f32; 2], reach: f32) -> impl Iterator<Item = usize> {
        let [columns, rows] = [0, 1].map(|axis| {
            let end = self.origin[axis] + self.cell[axis] * self.size[axis] as f32;
            if self.size[axis] > 0
                && max[axis] + reach >= self.origin[axis]
                && min[axis] - reach <= end
            {
                self.cell_along(axis, min[axis] - reach)
                    ..self.cell_along(axis, max[axis] + reach) + 1
            } else {
                0..0
            }
        });
        let width = self.size[0];
        rows.flat_map(move |row| columns.clone().map(move |column| row * width + column))
    }

    fn cell_triangles(&self, cell: usize) -> impl Iterator<Item = usize> {
        self.triangles[self.starts[cell] as usize..self.starts[cell + 1] as usize]
            .iter()
            .map(|&index| index as usize)
    }

    /// The triangles that may lie over or under a spot, each once, in mesh order.
    pub(crate) fn at(&self, x: f32, y: f32) -> impl Iterator<Item = usize> {
        self.cells([x, y], [x, y], 0.0)
            .take(1)
            .flat_map(|cell| self.cell_triangles(cell))
    }

    /// The triangles that may lie within `reach`, seen from above, of the straight line
    /// between two spots. One may come more than once.
    pub(crate) fn along(
        &self,
        from: [f32; 2],
        to: [f32; 2],
        reach: f32,
    ) -> impl Iterator<Item = usize> {
        let reach = reach.max(0.0);
        let [low, high] = if from[1] <= to[1] {
            [from, to]
        } else {
            [to, from]
        };
        let rise = high[1] - low[1];
        let rows = self
            .cells([self.origin[0], low[1]], [self.origin[0], high[1]], reach)
            .map(|cell| cell / self.size[0].max(1));
        rows.flat_map(move |row| {
            // The stretch of the line that comes within reach of the row.
            let bottom = self.origin[1] + self.cell[1] * row as f32 - reach - MARGIN;
            let top = bottom + self.cell[1] + (reach + MARGIN) * 2.0;
            let x_at = |y: f32| {
                let part = if rise > 0.0001 {
                    ((y - low[1]) / rise).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                low[0] + (high[0] - low[0]) * part
            };
            let [a, b] = if rise > 0.0001 {
                [x_at(bottom), x_at(top)]
            } else {
                [low[0], high[0]]
            };
            let y = self.origin[1] + self.cell[1] * (row as f32 + 0.5);
            self.cells([a.min(b), y], [a.max(b), y], reach + MARGIN)
        })
        .flat_map(|cell| self.cell_triangles(cell))
    }

    /// Where a line of `length` from `from` along the unit `direction` ends, cut short once it
    /// has left the grid for good.
    pub(crate) fn line_end(&self, from: [f32; 3], direction: [f32; 3], length: f32) -> [f32; 2] {
        let leave = [0, 1]
            .map(|axis| {
                let near = self.origin[axis] - from[axis];
                let far = near + self.cell[axis] * self.size[axis] as f32;
                near.abs().max(far.abs())
            })
            .iter()
            .sum::<f32>();
        let across = direction[0].hypot(direction[1]);
        let length = if across * length > leave {
            leave / across
        } else {
            length
        };
        [
            from[0] + direction[0] * length,
            from[1] + direction[1] * length,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Small boxes strewn over a wide field, the same each time.
    fn boxes() -> Vec<([f32; 3], [f32; 3])> {
        let mut seed = 7u32;
        let mut next = |limit: f32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) as f32 / 65_536.0 * limit
        };
        (0..400)
            .map(|_| {
                let min = [next(3000.0) - 1500.0, next(2000.0), 0.0];
                let max = [min[0] + next(300.0), min[1] + next(300.0), 10.0];
                (min, max)
            })
            .collect()
    }

    #[test]
    fn a_spot_finds_every_triangle_over_it_in_order() {
        let boxes = boxes();
        let grid = TriangleGrid::new(&boxes);
        for step in 0..500 {
            let [x, y] = [
                step as f32 * 7.0 - 1700.0,
                (step * 37 % 2500) as f32 - 100.0,
            ];
            let found = grid.at(x, y).collect::<Vec<_>>();
            assert!(found.is_sorted());
            for (index, (min, max)) in boxes.iter().enumerate() {
                if (min[0]..=max[0]).contains(&x) && (min[1]..=max[1]).contains(&y) {
                    assert!(found.contains(&index));
                }
            }
        }
    }

    #[test]
    fn a_line_finds_every_triangle_it_comes_near() {
        let boxes = boxes();
        let grid = TriangleGrid::new(&boxes);
        for turn in 0..48 {
            let angle = turn as f32 * std::f32::consts::TAU / 48.0;
            let from = [turn as f32 * 40.0 - 900.0, 900.0, 0.0];
            let direction = [angle.cos(), angle.sin(), 0.0];
            let to = grid.line_end(from, direction, 1.0e9);
            let found = grid
                .along([from[0], from[1]], to, 20.0)
                .collect::<std::collections::BTreeSet<_>>();
            for step in 0..800 {
                let at = [0, 1].map(|axis| from[axis] + direction[axis] * step as f32 * 5.0);
                for (index, (min, max)) in boxes.iter().enumerate() {
                    let near = (0..2)
                        .all(|axis| (min[axis] - 14.0..=max[axis] + 14.0).contains(&at[axis]));
                    assert!(!near || found.contains(&index), "turn {turn} box {index}");
                }
            }
        }
    }

    #[test]
    fn a_level_without_triangles_has_none_anywhere() {
        let grid = TriangleGrid::new(&[]);
        assert_eq!(grid.at(0.0, 0.0).count(), 0);
        assert_eq!(grid.along([0.0, 0.0], [50.0, 50.0], 10.0).count(), 0);
    }
}
