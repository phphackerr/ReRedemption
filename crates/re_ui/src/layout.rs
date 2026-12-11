//! Shared screen-space layout helpers.

pub fn ui_screen_rect(width: f32, height: f32, authored: [f32; 4]) -> [f32; 4] {
    let scale = (height.max(1.0) / 480.0).max(f32::EPSILON);
    let origin_x = (width - 640.0 * scale) * 0.5;
    let [x, y, w, h] = authored;
    [
        origin_x + x * scale,
        height - (y + h) * scale,
        w * scale,
        h * scale,
    ]
}

/// The canvas point (counted up from the bottom) under window pixel `point`; the inverse of
/// [`ui_screen_rect`].
pub fn ui_canvas_point(width: f32, height: f32, point: [f32; 2]) -> [f32; 2] {
    let scale = (height.max(1.0) / 480.0).max(f32::EPSILON);
    let origin_x = (width - 640.0 * scale) * 0.5;
    [(point[0] - origin_x) / scale, (height - point[1]) / scale]
}
