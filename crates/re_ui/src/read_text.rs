//! Readable text (books, notes) dialog.

use crate::*;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadTextOverlayFrame {
    pub title: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct ReadTextOverlayLayout {
    pub panel_rect: [f32; 4],
    pub ok_rect: [f32; 4],
    pub margin: f32,
    pub font_scale: f32,
    pub title_scale: f32,
    pub line_height: f32,
    pub max_chars: usize,
    pub max_lines: usize,
}

pub fn read_text_overlay_ok_rect(width: u32, height: u32, ui_scale: Option<f32>) -> [f32; 4] {
    read_text_overlay_layout(width.max(1) as f32, height.max(1) as f32, ui_scale).ok_rect
}

pub fn read_text_overlay_line_rect(
    width: u32,
    height: u32,
    ui_scale: Option<f32>,
    line_index: usize,
) -> [f32; 4] {
    let layout = read_text_overlay_layout(width.max(1) as f32, height.max(1) as f32, ui_scale);
    let [panel_x, panel_y, panel_w, _] = layout.panel_rect;
    let body_top =
        panel_y + layout.margin + FONT_ROWS as f32 * layout.title_scale + layout.line_height;
    [
        panel_x + layout.margin,
        body_top + line_index as f32 * layout.line_height,
        (panel_w - layout.margin * 2.0).max(0.0),
        layout.line_height,
    ]
}

pub fn read_text_overlay_layout(
    width: f32,
    height: f32,
    ui_scale: Option<f32>,
) -> ReadTextOverlayLayout {
    let scale = ui_scale.unwrap_or(1.0).clamp(1.0, 3.0);
    let panel_w = (width * 0.72)
        .clamp(360.0 * scale, 860.0 * scale)
        .min(width - 24.0 * scale);
    let panel_h = (height * 0.70)
        .clamp(260.0 * scale, 640.0 * scale)
        .min(height - 24.0 * scale);
    let panel_x = (width - panel_w) * 0.5;
    let panel_y = (height - panel_h) * 0.5;
    let margin = 22.0 * scale;
    let font_scale = CONSOLE_FONT_SCALE * scale;
    let title_scale = font_scale * 1.18;
    let line_height = CONSOLE_LINE_HEIGHT * scale;
    let button_w = 96.0 * scale;
    let button_h = 34.0 * scale;
    let ok_rect = [
        panel_x + (panel_w - button_w) * 0.5,
        panel_y + panel_h - margin - button_h,
        button_w,
        button_h,
    ];
    let body_w = (panel_w - margin * 2.0).max(GLYPH_ADVANCE * font_scale * 8.0);
    let max_chars = (body_w / (GLYPH_ADVANCE * font_scale)).floor().max(8.0) as usize;
    let body_top = panel_y + margin + FONT_ROWS as f32 * title_scale + line_height;
    let body_bottom = ok_rect[1] - margin;
    let max_lines = ((body_bottom - body_top) / line_height).floor().max(1.0) as usize;
    ReadTextOverlayLayout {
        panel_rect: [panel_x, panel_y, panel_w, panel_h],
        ok_rect,
        margin,
        font_scale,
        title_scale,
        line_height,
        max_chars,
        max_lines,
    }
}
