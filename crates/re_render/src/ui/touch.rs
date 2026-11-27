//! Touch control drawing.

use super::*;

pub(crate) fn push_touch_overlay_vertices(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    surface_width: f32,
    surface_height: f32,
    frame: &TouchOverlayFrame,
) {
    for control in &frame.controls {
        let fill = if control.active {
            [0.12, 0.18, 0.20, 0.50]
        } else {
            [0.06, 0.08, 0.09, 0.34]
        };
        let rim = if control.active {
            [0.68, 0.88, 0.92, 0.62]
        } else {
            [0.70, 0.78, 0.78, 0.40]
        };
        push_circle_px(
            vertices,
            surface_width,
            surface_height,
            control.center[0],
            control.center[1],
            control.radius,
            40,
            fill,
        );
        push_circle_px(
            vertices,
            surface_width,
            surface_height,
            control.center[0],
            control.center[1],
            control.radius * 0.84,
            40,
            [0.0, 0.0, 0.0, 0.08],
        );
        push_circle_px(
            vertices,
            surface_width,
            surface_height,
            control.center[0],
            control.center[1],
            control.radius * 0.58,
            40,
            [rim[0], rim[1], rim[2], rim[3] * 0.18],
        );
        if let Some(knob) = control.knob_center {
            push_circle_px(
                vertices,
                surface_width,
                surface_height,
                knob[0],
                knob[1],
                control.radius * 0.34,
                32,
                if control.active {
                    [0.80, 0.96, 0.96, 0.68]
                } else {
                    [0.72, 0.78, 0.78, 0.40]
                },
            );
        }
        if !control.label.is_empty() {
            let label_scale = CONSOLE_FONT_SCALE * 1.24;
            let scale_width = GLYPH_ADVANCE * label_scale;
            let text_width = control.label.chars().count() as f32 * scale_width;
            push_text_px(
                vertices,
                surface_width,
                surface_height,
                control.center[0] - text_width * 0.5,
                control.center[1] - FONT_ROWS as f32 * label_scale * 0.5,
                &control.label,
                if control.active {
                    [0.92, 1.0, 0.95, 0.94]
                } else {
                    [0.84, 0.90, 0.88, 0.72]
                },
                label_scale,
            );
        }
    }
}
