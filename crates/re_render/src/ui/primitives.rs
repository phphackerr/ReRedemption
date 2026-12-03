//! Vertex formats and quad/circle primitives.

use super::*;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct ConsoleOverlayVertex {
    pub(crate) position: [f32; 2],
    pub(crate) color: [f32; 4],
    /// Where the vertex reads the glyph atlas, or [`SOLID_UV`] for a plain colour.
    pub(crate) uv: [f32; 2],
}

/// Texture coordinates of vertices drawn in a plain colour, without the glyph atlas.
pub(crate) const SOLID_UV: [f32; 2] = [-1.0, -1.0];

pub(crate) fn push_circle_px(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    surface_width: f32,
    surface_height: f32,
    cx: f32,
    cy: f32,
    radius: f32,
    segments: usize,
    color: [f32; 4],
) {
    let segments = segments.max(8);
    let center = [x_to_ndc(cx, surface_width), y_to_ndc(cy, surface_height)];
    for index in 0..segments {
        let a0 = index as f32 / segments as f32 * std::f32::consts::TAU;
        let a1 = (index + 1) as f32 / segments as f32 * std::f32::consts::TAU;
        let p0 = [
            x_to_ndc(cx + a0.cos() * radius, surface_width),
            y_to_ndc(cy + a0.sin() * radius, surface_height),
        ];
        let p1 = [
            x_to_ndc(cx + a1.cos() * radius, surface_width),
            y_to_ndc(cy + a1.sin() * radius, surface_height),
        ];
        vertices.extend_from_slice(&[
            ConsoleOverlayVertex {
                position: center,
                color,
                uv: SOLID_UV,
            },
            ConsoleOverlayVertex {
                position: p0,
                color,
                uv: SOLID_UV,
            },
            ConsoleOverlayVertex {
                position: p1,
                color,
                uv: SOLID_UV,
            },
        ]);
    }
}

pub(crate) fn push_rect_px(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    surface_width: f32,
    surface_height: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: [f32; 4],
) {
    let x0 = x_to_ndc(x, surface_width);
    let x1 = x_to_ndc(x + w, surface_width);
    let y0 = y_to_ndc(y, surface_height);
    let y1 = y_to_ndc(y + h, surface_height);
    vertices.extend_from_slice(&[
        ConsoleOverlayVertex {
            position: [x0, y0],
            color,
            uv: SOLID_UV,
        },
        ConsoleOverlayVertex {
            position: [x0, y1],
            color,
            uv: SOLID_UV,
        },
        ConsoleOverlayVertex {
            position: [x1, y1],
            color,
            uv: SOLID_UV,
        },
        ConsoleOverlayVertex {
            position: [x0, y0],
            color,
            uv: SOLID_UV,
        },
        ConsoleOverlayVertex {
            position: [x1, y1],
            color,
            uv: SOLID_UV,
        },
        ConsoleOverlayVertex {
            position: [x1, y0],
            color,
            uv: SOLID_UV,
        },
    ]);
}

/// A glyph quad: `uv` is `[left, top, right, bottom]` in the glyph atlas, whose coverage
/// scales the colour's opacity.
pub(crate) fn push_glyph_rect_px(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    surface_width: f32,
    surface_height: f32,
    [x, y, w, h]: [f32; 4],
    [u0, v0, u1, v1]: [f32; 4],
    color: [f32; 4],
) {
    let x0 = x_to_ndc(x, surface_width);
    let x1 = x_to_ndc(x + w, surface_width);
    let y0 = y_to_ndc(y, surface_height);
    let y1 = y_to_ndc(y + h, surface_height);
    let corner = |position, uv| ConsoleOverlayVertex {
        position,
        color,
        uv,
    };
    vertices.extend_from_slice(&[
        corner([x0, y0], [u0, v0]),
        corner([x0, y1], [u0, v1]),
        corner([x1, y1], [u1, v1]),
        corner([x0, y0], [u0, v0]),
        corner([x1, y1], [u1, v1]),
        corner([x1, y0], [u1, v0]),
    ]);
}

pub(crate) fn x_to_ndc(x: f32, width: f32) -> f32 {
    (x / width) * 2.0 - 1.0
}

pub(crate) fn y_to_ndc(y: f32, height: f32) -> f32 {
    1.0 - (y / height) * 2.0
}
