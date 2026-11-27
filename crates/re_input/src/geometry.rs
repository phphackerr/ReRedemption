/// Whether `point` lies inside (or on) the circle at `center`.
pub fn point_in_circle(point: [f32; 2], center: [f32; 2], radius: f32) -> bool {
    let dx = point[0] - center[0];
    let dy = point[1] - center[1];
    dx * dx + dy * dy <= radius * radius
}

/// Whether `point` lies inside (or on) the `[x, y, width, height]` rectangle.
pub fn point_in_rect(point: [f32; 2], rect: [f32; 4]) -> bool {
    point[0] >= rect[0]
        && point[0] <= rect[0] + rect[2]
        && point[1] >= rect[1]
        && point[1] <= rect[1] + rect[3]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_and_circle_edges_are_inclusive() {
        assert!(point_in_rect([10.0, 20.0], [10.0, 20.0, 5.0, 5.0]));
        assert!(point_in_rect([15.0, 25.0], [10.0, 20.0, 5.0, 5.0]));
        assert!(!point_in_rect([15.1, 25.0], [10.0, 20.0, 5.0, 5.0]));
        assert!(point_in_circle([3.0, 4.0], [0.0, 0.0], 5.0));
        assert!(!point_in_circle([3.0, 4.1], [0.0, 0.0], 5.0));
    }
}
