//! Discipline pane drawing.

use super::*;

pub(crate) fn build_discipline_pane_skin_vertices(
    width: u32,
    height: u32,
) -> Vec<RolloverTextureVertex> {
    const DISCIPLINE_QUADS: [[f32; 4]; 7] = [
        [384.0, 224.0, 256.0, 256.0],
        [320.0, 224.0, 64.0, 256.0],
        [384.0, 160.0, 256.0, 64.0],
        [320.0, 160.0, 64.0, 64.0],
        [384.0, 128.0, 256.0, 32.0],
        [320.0, 128.0, 64.0, 32.0],
        [493.0, 120.0, 16.0, 8.0],
    ];
    let width = width as f32;
    let height = height as f32;
    let mut vertices = Vec::with_capacity(DISCIPLINE_QUADS.len() * 6);
    for authored in DISCIPLINE_QUADS {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, authored),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    vertices
}

pub(crate) fn build_discipline_control_vertices(
    width: u32,
    height: u32,
    frame: &DisciplineOverlayFrame,
) -> (Vec<RolloverTextureVertex>, Vec<AdvancementControlTexture>) {
    const TAB_RECTS: [[f32; 4]; 5] = [
        [380.0, 398.0, 41.0, 37.0],
        [421.0, 398.0, 41.0, 37.0],
        [462.0, 398.0, 41.0, 37.0],
        [503.0, 398.0, 41.0, 37.0],
        [544.0, 398.0, 41.0, 37.0],
    ];
    const TAB_ICON_RECTS: [[f32; 4]; 5] = [
        [385.0, 404.0, 31.0, 26.0],
        [426.0, 404.0, 31.0, 26.0],
        [467.0, 404.0, 31.0, 26.0],
        [508.0, 404.0, 31.0, 26.0],
        [549.0, 404.0, 31.0, 26.0],
    ];
    const ROW_ICON_RECTS: [[f32; 4]; 5] = [
        [364.0, 333.0, 27.0, 32.0],
        [364.0, 296.0, 27.0, 32.0],
        [364.0, 259.0, 27.0, 32.0],
        [364.0, 222.0, 27.0, 32.0],
        [364.0, 185.0, 27.0, 32.0],
    ];
    const DOT_RECTS: [[f32; 4]; 5] = [
        [545.0, 343.0, 56.0, 12.0],
        [545.0, 306.0, 56.0, 12.0],
        [545.0, 269.0, 56.0, 12.0],
        [545.0, 232.0, 56.0, 12.0],
        [545.0, 195.0, 56.0, 12.0],
    ];

    let width = width as f32;
    let height = height as f32;
    let mut vertices = Vec::new();
    let mut textures = Vec::new();
    let mut push_control = |rect: [f32; 4], texture: AdvancementControlTexture| {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, rect),
            [0.0, 0.0, 1.0, 1.0],
        );
        textures.push(texture);
    };

    let visible_tabs = frame.group_count.saturating_sub(frame.tab_offset).min(5);
    let tab_start = frame
        .tab_offset
        .min(frame.group_count.saturating_sub(visible_tabs));
    for (slot, rect) in TAB_RECTS.into_iter().take(visible_tabs).enumerate() {
        let group_index = tab_start + slot;
        push_control(
            rect,
            if group_index == frame.group_index {
                AdvancementControlTexture::TabChecked
            } else {
                AdvancementControlTexture::TabUnchecked
            },
        );
        if let Some(icon) = frame
            .group_icons
            .get(group_index)
            .filter(|icon| !icon.is_empty())
        {
            push_control(
                TAB_ICON_RECTS[slot],
                AdvancementControlTexture::GroupIcon(icon.clone()),
            );
        }
    }

    if frame.tab_offset == 0 {
        push_control(
            [361.0, 402.0, 15.0, 24.0],
            AdvancementControlTexture::TabScrollLeftGrey,
        );
    } else if frame.pressed == Some(DisciplinePaneControl::TabScrollLeft) {
        push_control(
            [361.0, 402.0, 15.0, 24.0],
            AdvancementControlTexture::TabScrollLeftDepressed,
        );
    }
    if frame.tab_offset.saturating_add(5) >= frame.group_count {
        push_control(
            [589.0, 402.0, 15.0, 24.0],
            AdvancementControlTexture::TabScrollRightGrey,
        );
    } else if frame.pressed == Some(DisciplinePaneControl::TabScrollRight) {
        push_control(
            [589.0, 402.0, 15.0, 24.0],
            AdvancementControlTexture::TabScrollRightDepressed,
        );
    }
    if frame.row_offset == 0 {
        push_control(
            [365.0, 373.0, 24.0, 15.0],
            AdvancementControlTexture::DisciplineScrollUpGrey,
        );
    } else if frame.pressed == Some(DisciplinePaneControl::DisciplineScrollUp) {
        push_control(
            [365.0, 373.0, 24.0, 15.0],
            AdvancementControlTexture::DisciplineScrollUpDepressed,
        );
    }
    if frame.row_offset.saturating_add(5) >= frame.row_count {
        push_control(
            [365.0, 163.0, 24.0, 15.0],
            AdvancementControlTexture::DisciplineScrollDownGrey,
        );
    } else if frame.pressed == Some(DisciplinePaneControl::DisciplineScrollDown) {
        push_control(
            [365.0, 163.0, 24.0, 15.0],
            AdvancementControlTexture::DisciplineScrollDownDepressed,
        );
    }

    for (row_index, row) in frame.rows.iter().take(5).enumerate() {
        push_control(
            DOT_RECTS[row_index],
            AdvancementControlTexture::DisciplineLevel((row.level + 1).clamp(0, 5) as usize),
        );
        if !row.icon.is_empty() {
            push_control(
                ROW_ICON_RECTS[row_index],
                if row.current {
                    AdvancementControlTexture::DisciplineRolloverIcon(row.icon.clone())
                } else {
                    AdvancementControlTexture::DisciplineIcon(row.icon.clone())
                },
            );
        }
    }

    if let Some(cursor) = frame
        .drag_cursor
        .as_ref()
        .filter(|cursor| !cursor.icon.is_empty())
    {
        let scale = height / 480.0;
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            [
                cursor.position[0] as f32,
                cursor.position[1] as f32,
                27.0 * scale,
                32.0 * scale,
            ],
            [0.0, 0.0, 1.0, 1.0],
        );
        textures.push(AdvancementControlTexture::DisciplineIcon(
            cursor.icon.clone(),
        ));
    }

    (vertices, textures)
}

pub(crate) fn push_discipline_overlay_vertices(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    frame: &DisciplineOverlayFrame,
    ui_scale: Option<f32>,
    font: Option<&RolloverBitmapFont>,
) {
    const ROW_TEXT_RECTS: [[f32; 4]; 5] = [
        [397.0, 333.0, 142.0, 32.0],
        [397.0, 296.0, 142.0, 32.0],
        [397.0, 259.0, 142.0, 32.0],
        [397.0, 222.0, 142.0, 32.0],
        [397.0, 185.0, 142.0, 32.0],
    ];
    let fallback_scale = ui_scale.unwrap_or_else(|| height / 480.0).max(1.0);
    push_advancement_textbox(
        vertices,
        width,
        height,
        [422.0, 447.0, 121.0, 14.0],
        &frame.group,
        [1.0, 1.0, 1.0, 1.0],
        font,
        fallback_scale,
    );
    for (row_index, row) in frame.rows.iter().take(5).enumerate() {
        push_advancement_textbox(
            vertices,
            width,
            height,
            ROW_TEXT_RECTS[row_index],
            &row.label,
            [1.0, 1.0, 1.0, 1.0],
            font,
            fallback_scale,
        );
    }
}
