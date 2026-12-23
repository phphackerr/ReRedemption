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
            ui_screen_rect(width, height, re_ui::QUEST_ICON_RECTS[row]),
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
    let fallback_scale = ui_scale.unwrap_or_else(|| height / 480.0).max(1.0);
    for (row, entry) in frame.rows.iter().take(8).enumerate() {
        push_advancement_textbox(
            vertices,
            width,
            height,
            re_ui::QUEST_TEXT_RECTS[row],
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
    let box_y = box_y + frame.subtitle_rise;
    if !frame.choices_shown {
        push_status_bar_message_vertices(
            vertices,
            width,
            height,
            [box_x, box_y, box_w, box_h],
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
        queue: &crate::FrameQueue,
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

impl UiOverlayPipeline {
    pub fn set_quest_skin(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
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
