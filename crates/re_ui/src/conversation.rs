//! Conversation choice dialog.

use crate::*;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConversationOverlayFrame {
    pub subtitle: Option<String>,
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct ConversationOverlayLayout {
    pub panel_rect: [f32; 4],
    pub margin: f32,
    pub font_scale: f32,
    pub line_height: f32,
    pub max_chars: usize,
    pub choices_top: f32,
    pub choice_height: f32,
}

pub fn conversation_overlay_choice_rect(
    width: u32,
    height: u32,
    ui_scale: Option<f32>,
    choice_count: usize,
    choice_index: usize,
) -> Option<[f32; 4]> {
    let choice_count = choice_count.min(9);
    let layout = conversation_overlay_layout(
        width.max(1) as f32,
        height.max(1) as f32,
        ui_scale,
        choice_count,
    );
    (choice_index < choice_count).then_some([
        layout.panel_rect[0] + layout.margin,
        layout.choices_top + choice_index as f32 * layout.choice_height,
        layout.panel_rect[2] - layout.margin * 2.0,
        layout.choice_height - 3.0 * ui_scale.unwrap_or(1.0).clamp(1.0, 3.0),
    ])
}

pub fn conversation_overlay_layout(
    width: f32,
    height: f32,
    ui_scale: Option<f32>,
    choice_count: usize,
) -> ConversationOverlayLayout {
    let scale = ui_scale.unwrap_or(1.0).clamp(1.0, 3.0);
    let panel_w = (width * 0.76)
        .clamp(380.0 * scale, 940.0 * scale)
        .min(width - 24.0 * scale);
    let margin = 16.0 * scale;
    let font_scale = CONSOLE_FONT_SCALE * scale;
    let line_height = CONSOLE_LINE_HEIGHT * scale;
    let choice_height = 30.0 * scale;
    let subtitle_lines = 3.0;
    let choices_height = choice_count.min(9) as f32 * choice_height;
    let panel_h = margin * 2.0 + subtitle_lines * line_height + choices_height;
    let panel_x = (width - panel_w) * 0.5;
    let panel_y = (height - panel_h - 26.0 * scale).max(12.0 * scale);
    let body_w = (panel_w - margin * 2.0).max(GLYPH_ADVANCE * font_scale * 8.0);
    let max_chars = (body_w / (GLYPH_ADVANCE * font_scale)).floor().max(8.0) as usize;
    let choices_top = panel_y + margin + subtitle_lines * line_height;
    ConversationOverlayLayout {
        panel_rect: [panel_x, panel_y, panel_w, panel_h],
        margin,
        font_scale,
        line_height,
        max_chars,
        choices_top,
        choice_height,
    }
}
