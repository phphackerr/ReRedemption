//! Quest, read-text, shop and conversation dialog drawing.

use super::*;

#[derive(Debug, Default)]
pub(crate) struct QuestGpuSkin {
    pub(crate) pane: Vec<RolloverGpuTexture>,
    pub(crate) icons: Vec<(String, RolloverGpuTexture)>,
}

pub(crate) fn build_quest_skin_vertices(
    width: u32,
    height: u32,
    frame: &QuestOverlayFrame,
) -> (Vec<RolloverTextureVertex>, Vec<String>) {
    const QUEST_QUADS: [[f32; 4]; 7] = [
        [0.0, 224.0, 256.0, 256.0],
        [256.0, 224.0, 64.0, 256.0],
        [0.0, 160.0, 256.0, 64.0],
        [256.0, 160.0, 64.0, 64.0],
        [0.0, 128.0, 256.0, 32.0],
        [256.0, 128.0, 64.0, 32.0],
        [131.0, 120.0, 16.0, 8.0],
    ];
    const ICON_RECTS: [[f32; 4]; 8] = [
        [38.0, 419.0, 27.0, 32.0],
        [38.0, 384.0, 27.0, 32.0],
        [38.0, 349.0, 27.0, 32.0],
        [38.0, 314.0, 27.0, 32.0],
        [38.0, 279.0, 27.0, 32.0],
        [38.0, 244.0, 27.0, 32.0],
        [38.0, 209.0, 27.0, 32.0],
        [38.0, 174.0, 27.0, 32.0],
    ];
    let width = width as f32;
    let height = height as f32;
    let mut vertices = Vec::with_capacity((QUEST_QUADS.len() + 8) * 6);
    let mut icon_names = Vec::new();
    for authored in QUEST_QUADS {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, authored),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    for (row, icon) in frame
        .rows
        .iter()
        .take(8)
        .enumerate()
        .filter_map(|(row, entry)| entry.icon.as_ref().map(|icon| (row, icon)))
    {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, ICON_RECTS[row]),
            [0.0, 0.0, 1.0, 1.0],
        );
        icon_names.push(icon.to_ascii_lowercase());
    }
    (vertices, icon_names)
}

pub(crate) fn push_quest_overlay_vertices(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    frame: &QuestOverlayFrame,
    ui_scale: Option<f32>,
    font: Option<&UiFont>,
) {
    const TEXT_RECTS: [[f32; 4]; 8] = [
        [68.0, 420.0, 209.0, 32.0],
        [68.0, 385.0, 209.0, 32.0],
        [68.0, 350.0, 209.0, 32.0],
        [68.0, 315.0, 209.0, 32.0],
        [68.0, 280.0, 209.0, 32.0],
        [68.0, 245.0, 209.0, 32.0],
        [68.0, 210.0, 209.0, 32.0],
        [68.0, 175.0, 209.0, 32.0],
    ];
    let fallback_scale = ui_scale.unwrap_or_else(|| height / 480.0).max(1.0);
    for (row, entry) in frame.rows.iter().take(8).enumerate() {
        push_advancement_textbox(
            vertices,
            width,
            height,
            TEXT_RECTS[row],
            &entry.text,
            [1.0, 1.0, 1.0, 1.0],
            font,
            fallback_scale,
        );
    }
}

/// Draws the conversation's text: the subtitle lines, cut off under the answer box while it is
/// up, and the answers in it. The answer box's art is drawn in the art pass; when it is
/// missing a plain black box stands in.
pub(crate) fn push_conversation_overlay_vertices(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    frame: &ConversationOverlayFrame,
    layout: &ConversationLayout,
    font: &UiFont,
    pane_art_drawn: bool,
) {
    let [box_x, box_y, box_w, box_h] = layout.subtitle_box;
    if !frame.choices_shown {
        push_status_bar_message_vertices(
            vertices,
            width,
            height,
            layout.subtitle_box,
            &frame.subtitle_lines,
            font,
            1.0,
        );
        return;
    }
    let cut = (layout.choice_pane_top() - box_y).clamp(0.0, box_h);
    let subtitle_lines = frame
        .subtitle_lines
        .iter()
        .map(|line| MessageLogLine {
            baseline: line.baseline - cut,
            ..line.clone()
        })
        .collect::<Vec<_>>();
    push_status_bar_message_vertices(
        vertices,
        width,
        height,
        [box_x, box_y + cut, box_w, box_h - cut],
        &subtitle_lines,
        font,
        1.0,
    );
    if !pane_art_drawn {
        for quad in &layout.choice_pane {
            let [x, y, w, h] = ui_screen_rect(width, height, quad.rect);
            push_rect_px(vertices, width, height, x, y, w, h, [0.0, 0.0, 0.0, 1.0]);
        }
    }
    push_status_bar_message_vertices(
        vertices,
        width,
        height,
        layout.choice_box,
        &frame.choice_lines,
        font,
        1.0,
    );
}

#[derive(Debug)]
pub(crate) struct ConversationGpuSkin {
    pub(crate) layout: ConversationLayout,
    pub(crate) pane: Vec<RolloverGpuTexture>,
}

/// The answer box's art, one quad for each piece of `layout`.
pub(crate) fn build_conversation_skin_vertices(
    width: u32,
    height: u32,
    layout: &ConversationLayout,
) -> Vec<RolloverTextureVertex> {
    let width = width as f32;
    let height = height as f32;
    let mut vertices = Vec::with_capacity(layout.choice_pane.len() * 6);
    for quad in &layout.choice_pane {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, quad.rect),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    vertices
}

impl UiOverlayPipeline {
    pub fn set_conversation_skin(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        assets: Option<&ConversationSkinAssets>,
    ) {
        self.conversation_skin = assets.and_then(|assets| {
            if assets.pane.len() != assets.layout.choice_pane.len() {
                return None;
            }
            Some(ConversationGpuSkin {
                layout: assets.layout.clone(),
                pane: assets
                    .pane
                    .iter()
                    .enumerate()
                    .map(|(index, asset)| {
                        upload_rollover_texture(
                            device,
                            queue,
                            &self.rollover_texture_bind_group_layout,
                            &self.rollover_sampler,
                            &format!("ReRedemption conversation pane {index}"),
                            asset,
                        )
                    })
                    .collect::<Option<Vec<_>>>()?,
            })
        });
    }
}

pub(crate) fn push_buy_sell_overlay_vertices(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    frame: &BuySellOverlayFrame,
    ui_scale: Option<f32>,
) {
    let layout = buy_sell_overlay_layout(width, height, ui_scale);
    push_rect_px(
        vertices,
        width,
        height,
        0.0,
        0.0,
        width,
        height,
        [0.0, 0.0, 0.0, 0.52],
    );
    let [x, y, w, h] = layout.panel_rect;
    push_rect_px(
        vertices,
        width,
        height,
        x,
        y,
        w,
        h,
        [0.035, 0.03, 0.025, 0.97],
    );
    push_rect_px(
        vertices,
        width,
        height,
        x + 2.0,
        y + 2.0,
        w - 4.0,
        2.0,
        [0.62, 0.48, 0.29, 0.94],
    );
    push_rect_px(
        vertices,
        width,
        height,
        x + 2.0,
        y + h - 4.0,
        w - 4.0,
        2.0,
        [0.62, 0.48, 0.29, 0.94],
    );
    push_text_px(
        vertices,
        width,
        height,
        x + layout.margin,
        y + layout.margin,
        &truncate_console_line(&frame.title, 48),
        [0.94, 0.82, 0.58, 1.0],
        layout.title_scale,
    );
    for (label, rect, active) in [
        ("BUY", layout.buy_rect, !frame.sell_mode),
        ("SELL", layout.sell_rect, frame.sell_mode),
    ] {
        let [mx, my, mw, mh] = rect;
        push_rect_px(
            vertices,
            width,
            height,
            mx,
            my,
            mw,
            mh,
            if active {
                [0.30, 0.22, 0.12, 0.98]
            } else {
                [0.10, 0.085, 0.065, 0.96]
            },
        );
        let text_width = label.chars().count() as f32 * GLYPH_ADVANCE * layout.font_scale;
        push_text_px(
            vertices,
            width,
            height,
            mx + (mw - text_width) * 0.5,
            my + (mh - FONT_ROWS as f32 * layout.font_scale) * 0.5,
            label,
            [1.0, 0.90, 0.65, 1.0],
            layout.font_scale,
        );
    }
    let gold_text = format!("Gold: {}", frame.gold);
    push_text_px(
        vertices,
        width,
        height,
        x + layout.margin,
        layout.rows_top - 22.0 * ui_scale.unwrap_or(1.0).clamp(1.0, 3.0),
        &gold_text,
        [0.90, 0.88, 0.82, 1.0],
        layout.font_scale,
    );
    for (row_index, row) in frame.rows.iter().take(layout.max_rows).enumerate() {
        let Some([rx, ry, rw, rh]) =
            buy_sell_overlay_row_rect(width as u32, height as u32, ui_scale, row_index)
        else {
            break;
        };
        push_rect_px(
            vertices,
            width,
            height,
            rx,
            ry,
            rw,
            rh,
            [0.10, 0.085, 0.065, 0.96],
        );
        let stock = if row.stock < 0 {
            "inf".to_owned()
        } else {
            row.stock.to_string()
        };
        let text = format!("{}  x{}  -  {} gold", row.label, stock, row.price);
        push_text_px(
            vertices,
            width,
            height,
            rx + 10.0 * ui_scale.unwrap_or(1.0).clamp(1.0, 3.0),
            ry + (rh - FONT_ROWS as f32 * layout.font_scale) * 0.5,
            &truncate_console_line(&text, 64),
            [0.92, 0.88, 0.78, 1.0],
            layout.font_scale,
        );
    }
    let [bx, by, bw, bh] = layout.done_rect;
    push_rect_px(
        vertices,
        width,
        height,
        bx,
        by,
        bw,
        bh,
        [0.16, 0.12, 0.08, 0.96],
    );
    let done_width = 4.0 * GLYPH_ADVANCE * layout.font_scale;
    push_text_px(
        vertices,
        width,
        height,
        bx + (bw - done_width) * 0.5,
        by + (bh - FONT_ROWS as f32 * layout.font_scale) * 0.5,
        "DONE",
        [1.0, 0.90, 0.65, 1.0],
        layout.font_scale,
    );
}

pub(crate) fn push_read_text_overlay_vertices(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    frame: &ReadTextOverlayFrame,
    ui_scale: Option<f32>,
) {
    let layout = read_text_overlay_layout(width, height, ui_scale);
    push_rect_px(
        vertices,
        width,
        height,
        0.0,
        0.0,
        width,
        height,
        [0.0, 0.0, 0.0, 0.52],
    );
    let [x, y, w, h] = layout.panel_rect;
    push_rect_px(
        vertices,
        width,
        height,
        x,
        y,
        w,
        h,
        [0.035, 0.03, 0.025, 0.96],
    );
    push_rect_px(
        vertices,
        width,
        height,
        x + 2.0,
        y + 2.0,
        w - 4.0,
        2.0,
        [0.62, 0.48, 0.29, 0.94],
    );
    push_rect_px(
        vertices,
        width,
        height,
        x + 2.0,
        y + h - 4.0,
        w - 4.0,
        2.0,
        [0.62, 0.48, 0.29, 0.94],
    );
    push_text_px(
        vertices,
        width,
        height,
        x + layout.margin,
        y + layout.margin,
        &truncate_console_line(&frame.title, layout.max_chars),
        [0.94, 0.82, 0.58, 1.0],
        layout.title_scale,
    );

    let mut body_y = y + layout.margin + FONT_ROWS as f32 * layout.title_scale + layout.line_height;
    let mut emitted = 0usize;
    for source_line in &frame.lines {
        for line in wrap_overlay_line(source_line, layout.max_chars) {
            if emitted >= layout.max_lines {
                break;
            }
            push_text_px(
                vertices,
                width,
                height,
                x + layout.margin,
                body_y,
                &line,
                [0.90, 0.88, 0.82, 1.0],
                layout.font_scale,
            );
            body_y += layout.line_height;
            emitted += 1;
        }
        if emitted >= layout.max_lines {
            break;
        }
    }

    let [button_x, button_y, button_w, button_h] = layout.ok_rect;
    push_rect_px(
        vertices,
        width,
        height,
        button_x,
        button_y,
        button_w,
        button_h,
        [0.16, 0.12, 0.08, 0.96],
    );
    let ok_scale = layout.font_scale;
    let ok_width = 2.0 * GLYPH_ADVANCE * ok_scale;
    push_text_px(
        vertices,
        width,
        height,
        button_x + (button_w - ok_width) * 0.5,
        button_y + (button_h - FONT_ROWS as f32 * ok_scale) * 0.5,
        "OK",
        [1.0, 0.90, 0.65, 1.0],
        ok_scale,
    );
}

impl UiOverlayPipeline {
    pub fn set_quest_skin(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        assets: Option<&QuestSkinAssets>,
    ) {
        self.quest_skin = assets.and_then(|assets| {
            if assets.pane.len() != 7 {
                return None;
            }
            let upload = |label: &str, asset: &RolloverTextureAsset| {
                upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    label,
                    asset,
                )
            };
            Some(QuestGpuSkin {
                pane: assets
                    .pane
                    .iter()
                    .enumerate()
                    .map(|(index, asset)| {
                        upload(&format!("ReRedemption quest pane {index}"), asset)
                    })
                    .collect::<Option<Vec<_>>>()?,
                icons: assets
                    .icons
                    .iter()
                    .map(|(name, asset)| {
                        Some((
                            name.to_ascii_lowercase(),
                            upload(&format!("ReRedemption quest icon {name}"), asset)?,
                        ))
                    })
                    .collect::<Option<Vec<_>>>()?,
            })
        });
    }
}
