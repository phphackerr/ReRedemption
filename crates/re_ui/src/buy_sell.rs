//! Shop dialog.

use crate::*;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuySellOverlayFrame {
    pub title: String,
    pub gold: i32,
    pub sell_mode: bool,
    pub rows: Vec<BuySellOverlayRow>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuySellOverlayRow {
    pub label: String,
    pub stock: i32,
    pub price: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct BuySellOverlayLayout {
    pub panel_rect: [f32; 4],
    pub buy_rect: [f32; 4],
    pub sell_rect: [f32; 4],
    pub done_rect: [f32; 4],
    pub rows_top: f32,
    pub row_height: f32,
    pub margin: f32,
    pub font_scale: f32,
    pub title_scale: f32,
    pub max_rows: usize,
}

pub fn buy_sell_overlay_done_rect(width: u32, height: u32, ui_scale: Option<f32>) -> [f32; 4] {
    buy_sell_overlay_layout(width.max(1) as f32, height.max(1) as f32, ui_scale).done_rect
}

pub fn buy_sell_overlay_buy_rect(width: u32, height: u32, ui_scale: Option<f32>) -> [f32; 4] {
    buy_sell_overlay_layout(width.max(1) as f32, height.max(1) as f32, ui_scale).buy_rect
}

pub fn buy_sell_overlay_sell_rect(width: u32, height: u32, ui_scale: Option<f32>) -> [f32; 4] {
    buy_sell_overlay_layout(width.max(1) as f32, height.max(1) as f32, ui_scale).sell_rect
}

pub fn buy_sell_overlay_row_rect(
    width: u32,
    height: u32,
    ui_scale: Option<f32>,
    row_index: usize,
) -> Option<[f32; 4]> {
    let layout = buy_sell_overlay_layout(width.max(1) as f32, height.max(1) as f32, ui_scale);
    (row_index < layout.max_rows).then_some([
        layout.panel_rect[0] + layout.margin,
        layout.rows_top + row_index as f32 * layout.row_height,
        layout.panel_rect[2] - layout.margin * 2.0,
        layout.row_height - 4.0 * ui_scale.unwrap_or(1.0).clamp(1.0, 3.0),
    ])
}

pub fn buy_sell_overlay_layout(
    width: f32,
    height: f32,
    ui_scale: Option<f32>,
) -> BuySellOverlayLayout {
    let scale = ui_scale.unwrap_or(1.0).clamp(1.0, 3.0);
    let panel_w = (width * 0.70)
        .clamp(420.0 * scale, 900.0 * scale)
        .min(width - 24.0 * scale);
    let panel_h = (height * 0.76)
        .clamp(300.0 * scale, 700.0 * scale)
        .min(height - 24.0 * scale);
    let panel_x = (width - panel_w) * 0.5;
    let panel_y = (height - panel_h) * 0.5;
    let margin = 20.0 * scale;
    let font_scale = CONSOLE_FONT_SCALE * scale;
    let title_scale = font_scale * 1.18;
    let row_height = 34.0 * scale;
    let button_w = 104.0 * scale;
    let button_h = 34.0 * scale;
    let mode_button_w = 84.0 * scale;
    let mode_gap = 8.0 * scale;
    let buy_rect = [
        panel_x + margin,
        panel_y + margin + 30.0 * scale,
        mode_button_w,
        button_h,
    ];
    let sell_rect = [
        buy_rect[0] + mode_button_w + mode_gap,
        buy_rect[1],
        mode_button_w,
        button_h,
    ];
    let done_rect = [
        panel_x + (panel_w - button_w) * 0.5,
        panel_y + panel_h - margin - button_h,
        button_w,
        button_h,
    ];
    let rows_top = buy_rect[1] + button_h + 28.0 * scale;
    let max_rows = ((done_rect[1] - margin - rows_top) / row_height)
        .floor()
        .max(1.0) as usize;
    BuySellOverlayLayout {
        panel_rect: [panel_x, panel_y, panel_w, panel_h],
        buy_rect,
        sell_rect,
        done_rect,
        rows_top,
        row_height,
        margin,
        font_scale,
        title_scale,
        max_rows,
    }
}
