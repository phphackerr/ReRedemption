//! Advancement screen drawing.

use super::*;

#[derive(Debug, Default)]
pub(crate) struct AdvancementGpuSkin {
    pub(crate) character_pane: Vec<RolloverGpuTexture>,
    pub(crate) discipline_pane: Vec<RolloverGpuTexture>,
    pub(crate) status_bar: Vec<RolloverGpuTexture>,
    pub(crate) add_stat: Option<RolloverGpuTexture>,
    pub(crate) add_stat_grey: Option<RolloverGpuTexture>,
    pub(crate) add_stat_depressed: Option<RolloverGpuTexture>,
    pub(crate) learn: Option<RolloverGpuTexture>,
    pub(crate) learn_grey: Option<RolloverGpuTexture>,
    pub(crate) learn_depressed: Option<RolloverGpuTexture>,
    pub(crate) tab_checked: Option<RolloverGpuTexture>,
    pub(crate) tab_unchecked: Option<RolloverGpuTexture>,
    pub(crate) tab_scroll_left_grey: Option<RolloverGpuTexture>,
    pub(crate) tab_scroll_right_grey: Option<RolloverGpuTexture>,
    pub(crate) discipline_scroll_up_grey: Option<RolloverGpuTexture>,
    pub(crate) discipline_scroll_down_grey: Option<RolloverGpuTexture>,
    pub(crate) tab_scroll_left_depressed: Option<RolloverGpuTexture>,
    pub(crate) tab_scroll_right_depressed: Option<RolloverGpuTexture>,
    pub(crate) discipline_scroll_up_depressed: Option<RolloverGpuTexture>,
    pub(crate) discipline_scroll_down_depressed: Option<RolloverGpuTexture>,
    pub(crate) reset_depressed: Option<RolloverGpuTexture>,
    pub(crate) ok_depressed: Option<RolloverGpuTexture>,
    pub(crate) discipline_levels: Vec<RolloverGpuTexture>,
    pub(crate) elemental_soak_slices: Vec<Vec<RolloverGpuTexture>>,
    pub(crate) damage_icons: Vec<RolloverGpuTexture>,
    pub(crate) progress_bars: Vec<RolloverGpuTexture>,
    pub(crate) resource_labels: Vec<RolloverGpuTexture>,
    pub(crate) clan_icons: Vec<(String, RolloverGpuTexture)>,
    pub(crate) discipline_icons: Vec<(String, RolloverGpuTexture)>,
    pub(crate) discipline_rollover_icons: Vec<(String, RolloverGpuTexture)>,
    pub(crate) group_icons: Vec<(String, RolloverGpuTexture)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AdvancementControlTexture {
    AddStat,
    AddStatGrey,
    AddStatDepressed,
    Learn,
    LearnGrey,
    LearnDepressed,
    TabChecked,
    TabUnchecked,
    TabScrollLeftGrey,
    TabScrollRightGrey,
    DisciplineScrollUpGrey,
    DisciplineScrollDownGrey,
    TabScrollLeftDepressed,
    TabScrollRightDepressed,
    DisciplineScrollUpDepressed,
    DisciplineScrollDownDepressed,
    ResetDepressed,
    OkDepressed,
    DisciplineLevel(usize),
    ElementalSoakSlice(usize, usize),
    DamageIcon(usize),
    ProgressBar(usize),
    ResourceLabel(usize),
    ClanIcon(String),
    DisciplineIcon(String),
    DisciplineRolloverIcon(String),
    GroupIcon(String),
}

pub(crate) fn build_advancement_skin_vertices(
    width: u32,
    height: u32,
) -> Vec<RolloverTextureVertex> {
    const CHARACTER_QUADS: [[f32; 4]; 7] = [
        [0.0, 224.0, 256.0, 256.0],
        [256.0, 224.0, 64.0, 256.0],
        [0.0, 160.0, 256.0, 64.0],
        [256.0, 160.0, 64.0, 64.0],
        [0.0, 128.0, 256.0, 32.0],
        [256.0, 128.0, 64.0, 32.0],
        [131.0, 120.0, 16.0, 8.0],
    ];
    const DISCIPLINE_QUADS: [[f32; 4]; 7] = [
        [384.0, 224.0, 256.0, 256.0],
        [320.0, 224.0, 64.0, 256.0],
        [384.0, 160.0, 256.0, 64.0],
        [320.0, 160.0, 64.0, 64.0],
        [384.0, 128.0, 256.0, 32.0],
        [320.0, 128.0, 64.0, 32.0],
        [493.0, 120.0, 16.0, 8.0],
    ];
    const STATUS_QUADS: [[f32; 4]; 6] = [
        [0.0, 0.0, 256.0, 128.0],
        [256.0, 0.0, 256.0, 128.0],
        [512.0, 0.0, 128.0, 128.0],
        [0.0, 128.0, 256.0, 32.0],
        [256.0, 128.0, 256.0, 32.0],
        [512.0, 128.0, 128.0, 32.0],
    ];
    let width = width as f32;
    let height = height as f32;
    let mut vertices = Vec::with_capacity(
        (CHARACTER_QUADS.len() + DISCIPLINE_QUADS.len() + STATUS_QUADS.len()) * 6,
    );
    for authored in CHARACTER_QUADS
        .into_iter()
        .chain(DISCIPLINE_QUADS)
        .chain(STATUS_QUADS)
    {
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

pub(crate) fn build_advancement_control_vertices(
    width: u32,
    height: u32,
    frame: &AdvancementOverlayFrame,
) -> (Vec<RolloverTextureVertex>, Vec<AdvancementControlTexture>) {
    const STAT_BUTTONS: [[f32; 4]; 10] = [
        [94.0, 307.0, 13.0, 15.0],
        [94.0, 291.0, 13.0, 15.0],
        [94.0, 275.0, 13.0, 15.0],
        [94.0, 249.0, 13.0, 15.0],
        [94.0, 233.0, 13.0, 15.0],
        [94.0, 217.0, 13.0, 15.0],
        [121.0, 354.0, 13.0, 15.0],
        [94.0, 191.0, 13.0, 15.0],
        [94.0, 175.0, 13.0, 15.0],
        [94.0, 159.0, 13.0, 15.0],
    ];
    const DISCIPLINE_BUTTONS: [[f32; 4]; 5] = [
        [512.0, 333.0, 27.0, 32.0],
        [512.0, 296.0, 27.0, 32.0],
        [512.0, 259.0, 27.0, 32.0],
        [512.0, 222.0, 27.0, 32.0],
        [512.0, 185.0, 27.0, 32.0],
    ];
    const DISCIPLINE_ICON_RECTS: [[f32; 4]; 5] = [
        [364.0, 333.0, 27.0, 32.0],
        [364.0, 296.0, 27.0, 32.0],
        [364.0, 259.0, 27.0, 32.0],
        [364.0, 222.0, 27.0, 32.0],
        [364.0, 185.0, 27.0, 32.0],
    ];
    const TAB_RECTS: [[f32; 4]; 5] = [
        [380.0, 398.0, 41.0, 37.0],
        [421.0, 398.0, 41.0, 37.0],
        [462.0, 398.0, 41.0, 37.0],
        [503.0, 398.0, 41.0, 37.0],
        [544.0, 398.0, 41.0, 37.0],
    ];
    const DOT_RECTS: [[f32; 4]; 5] = [
        [545.0, 343.0, 56.0, 12.0],
        [545.0, 306.0, 56.0, 12.0],
        [545.0, 269.0, 56.0, 12.0],
        [545.0, 232.0, 56.0, 12.0],
        [545.0, 195.0, 56.0, 12.0],
    ];
    const ELEMENTAL_SOAK_RECTS: [[f32; 4]; 5] = [
        [209.0, 200.0, 30.0, 32.0], // Fire
        [241.0, 200.0, 28.0, 32.0], // Sun
        [240.0, 174.0, 31.0, 37.0], // Holy
        [221.0, 168.0, 37.0, 32.0], // Ice
        [207.0, 174.0, 32.0, 37.0], // Electric
    ];
    const TAB_ICON_RECTS: [[f32; 4]; 5] = [
        [385.0, 404.0, 31.0, 26.0],
        [426.0, 404.0, 31.0, 26.0],
        [467.0, 404.0, 31.0, 26.0],
        [508.0, 404.0, 31.0, 26.0],
        [549.0, 404.0, 31.0, 26.0],
    ];

    let width = width as f32;
    let height = height as f32;
    let mut vertices = Vec::new();
    let mut textures = Vec::new();
    let mut push_progress = |authored_y: f32, value: i32, max: i32, texture_index: usize| {
        let fill_px = progressbar_fill_pixels(value, 0, max, 81);
        if fill_px == 0 {
            return;
        }
        let fill = fill_px as f32;
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(width, height, [144.0, authored_y, fill, 8.0]),
            [0.0, 0.0, fill / 81.0, 1.0],
        );
        textures.push(AdvancementControlTexture::ProgressBar(texture_index));
    };

    push_progress(390.0, frame.health, frame.max_health, 2);
    push_progress(
        374.0,
        frame.resource,
        frame.max_resource,
        usize::from(frame.uses_mana_and_faith),
    );
    push_progress(
        358.0,
        frame.frenzy_or_faith,
        frame.max_frenzy_or_faith,
        if frame.uses_mana_and_faith { 4 } else { 3 },
    );
    push_progress(342.0, frame.humanity, frame.max_humanity, 5);
    drop(push_progress);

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
    if frame.uses_mana_and_faith {
        push_control(
            [35.0, 370.0, 99.0, 15.0],
            AdvancementControlTexture::ResourceLabel(0),
        );
        push_control(
            [35.0, 354.0, 86.0, 15.0],
            AdvancementControlTexture::ResourceLabel(1),
        );
    }
    if let Some(icon) = frame.clan_icon.as_ref() {
        push_control(
            [30.0, 425.0, 36.0, 47.0],
            AdvancementControlTexture::ClanIcon(icon.clone()),
        );
    }

    for (index, rect) in STAT_BUTTONS.into_iter().enumerate() {
        let enabled = frame.stats.get(index).is_some() && (index != 6 || frame.uses_mana_and_faith);
        push_control(
            rect,
            if enabled && frame.pressed == Some(AdvancementPressedControl::Stat(index)) {
                AdvancementControlTexture::AddStatDepressed
            } else if enabled {
                AdvancementControlTexture::AddStat
            } else {
                AdvancementControlTexture::AddStatGrey
            },
        );
    }
    // `advExperience` and `advGeneration` are present in `characterPane.nui`,
    // but stay disabled unless the special global 0x400 mode is active. Normal
    // Advancement therefore renders both through the disabled AddStat bitmap
    // and exposes no action.
    push_control(
        [217.0, 425.0, 13.0, 15.0],
        AdvancementControlTexture::AddStatGrey,
    );
    push_control(
        [217.0, 457.0, 13.0, 15.0],
        AdvancementControlTexture::AddStatGrey,
    );
    for (index, rect) in DISCIPLINE_BUTTONS.into_iter().enumerate() {
        let enabled = frame.disciplines.get(index).is_some();
        push_control(
            rect,
            if enabled && frame.pressed == Some(AdvancementPressedControl::Discipline(index)) {
                AdvancementControlTexture::LearnDepressed
            } else if enabled {
                AdvancementControlTexture::Learn
            } else {
                AdvancementControlTexture::LearnGrey
            },
        );
    }

    let visible_tabs = frame
        .discipline_group_count
        .saturating_sub(frame.discipline_tab_offset)
        .min(5);
    let tab_start = frame
        .discipline_tab_offset
        .min(frame.discipline_group_count.saturating_sub(visible_tabs));
    for (slot, rect) in TAB_RECTS.into_iter().take(visible_tabs).enumerate() {
        let group_index = tab_start + slot;
        push_control(
            rect,
            if group_index == frame.discipline_group_index {
                AdvancementControlTexture::TabChecked
            } else {
                AdvancementControlTexture::TabUnchecked
            },
        );
        if let Some(icon) = frame.discipline_group_icons.get(group_index) {
            push_control(
                TAB_ICON_RECTS[slot],
                AdvancementControlTexture::GroupIcon(icon.clone()),
            );
        }
    }

    if frame.discipline_tab_offset == 0 {
        push_control(
            [361.0, 402.0, 15.0, 24.0],
            AdvancementControlTexture::TabScrollLeftGrey,
        );
    } else if frame.pressed == Some(AdvancementPressedControl::TabScrollLeft) {
        push_control(
            [361.0, 402.0, 15.0, 24.0],
            AdvancementControlTexture::TabScrollLeftDepressed,
        );
    }
    if frame.discipline_tab_offset.saturating_add(5) >= frame.discipline_group_count {
        push_control(
            [589.0, 402.0, 15.0, 24.0],
            AdvancementControlTexture::TabScrollRightGrey,
        );
    } else if frame.pressed == Some(AdvancementPressedControl::TabScrollRight) {
        push_control(
            [589.0, 402.0, 15.0, 24.0],
            AdvancementControlTexture::TabScrollRightDepressed,
        );
    }
    if frame.discipline_row_offset == 0 {
        push_control(
            [365.0, 373.0, 24.0, 15.0],
            AdvancementControlTexture::DisciplineScrollUpGrey,
        );
    } else if frame.pressed == Some(AdvancementPressedControl::DisciplineScrollUp) {
        push_control(
            [365.0, 373.0, 24.0, 15.0],
            AdvancementControlTexture::DisciplineScrollUpDepressed,
        );
    }
    if frame.discipline_row_offset.saturating_add(5) >= frame.discipline_row_count {
        push_control(
            [365.0, 163.0, 24.0, 15.0],
            AdvancementControlTexture::DisciplineScrollDownGrey,
        );
    } else if frame.pressed == Some(AdvancementPressedControl::DisciplineScrollDown) {
        push_control(
            [365.0, 163.0, 24.0, 15.0],
            AdvancementControlTexture::DisciplineScrollDownDepressed,
        );
    }
    if frame.pressed == Some(AdvancementPressedControl::Reset) {
        push_control(
            [492.0, 98.0, 32.0, 26.0],
            AdvancementControlTexture::ResetDepressed,
        );
    }
    if frame.pressed == Some(AdvancementPressedControl::Ok) {
        push_control(
            [492.0, 50.0, 32.0, 26.0],
            AdvancementControlTexture::OkDepressed,
        );
    }

    for (index, rect) in DOT_RECTS.into_iter().enumerate() {
        let Some(row) = frame.disciplines.get(index) else {
            continue;
        };
        let image_index = (row.level + 1).clamp(0, 5) as usize;
        push_control(
            rect,
            AdvancementControlTexture::DisciplineLevel(image_index),
        );
        if !row.icon.is_empty() {
            push_control(
                DISCIPLINE_ICON_RECTS[index],
                AdvancementControlTexture::DisciplineIcon(row.icon.clone()),
            );
        }
    }

    for (element, rect) in ELEMENTAL_SOAK_RECTS.into_iter().enumerate() {
        push_control(
            rect,
            AdvancementControlTexture::ElementalSoakSlice(
                element,
                frame.elemental_soak_slices[element].min(6),
            ),
        );
    }

    // charDamageIcon is an imagearray updated from the active weapon's
    // damage type. The three physical soak icons are authored static images.
    push_control(
        [163.0, 307.0, 16.0, 15.0],
        AdvancementControlTexture::DamageIcon(frame.weapon_damage_type.min(7)),
    );
    for (damage_type, rect) in [
        [163.0, 277.0, 16.0, 15.0],
        [163.0, 261.0, 16.0, 15.0],
        [163.0, 242.0, 16.0, 15.0],
    ]
    .into_iter()
    .enumerate()
    {
        push_control(rect, AdvancementControlTexture::DamageIcon(damage_type));
    }

    (vertices, textures)
}

pub(crate) fn push_advancement_overlay_vertices(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    frame: &AdvancementOverlayFrame,
    ui_scale: Option<f32>,
    skinned: bool,
    font: Option<&RolloverBitmapFont>,
) {
    let layout = advancement_overlay_layout(width, height, ui_scale);
    let scale = layout.ui_scale;
    if !skinned {
        push_rect_px(
            vertices,
            width,
            height,
            0.0,
            0.0,
            width,
            height,
            [0.0, 0.0, 0.0, 0.58],
        );
        for (rect, color) in [
            (layout.character_pane_rect, [0.035, 0.03, 0.025, 0.97]),
            (layout.discipline_pane_rect, [0.035, 0.03, 0.025, 0.97]),
            (layout.status_bar_rect, [0.055, 0.045, 0.032, 0.99]),
        ] {
            let [x, y, w, h] = rect;
            push_rect_px(vertices, width, height, x, y, w, h, color);
        }
    }
    if skinned {
        push_advancement_textbox(
            vertices,
            width,
            height,
            [70.0, 457.0, 100.0, 15.0],
            &frame.name,
            [1.0, 1.0, 1.0, 1.0],
            font,
            layout.font_scale,
        );
        push_advancement_textbox(
            vertices,
            width,
            height,
            [231.0, 457.0, 60.0, 15.0],
            &frame.generation,
            [1.0, 1.0, 1.0, 1.0],
            font,
            layout.font_scale,
        );
        push_advancement_textbox(
            vertices,
            width,
            height,
            [70.0, 425.0, 100.0, 15.0],
            &frame.status,
            [1.0, 1.0, 1.0, 1.0],
            font,
            layout.font_scale,
        );
        push_advancement_textbox(
            vertices,
            width,
            height,
            [70.0, 441.0, 100.0, 15.0],
            &frame.clan,
            [1.0, 1.0, 1.0, 1.0],
            font,
            layout.font_scale,
        );
        push_advancement_textbox(
            vertices,
            width,
            height,
            [235.0, 386.0, 25.0, 15.0],
            &frame.max_health.to_string(),
            [1.0, 1.0, 1.0, 1.0],
            font,
            layout.font_scale,
        );
        push_advancement_textbox(
            vertices,
            width,
            height,
            [235.0, 370.0, 25.0, 15.0],
            &frame.max_resource.to_string(),
            [1.0, 1.0, 1.0, 1.0],
            font,
            layout.font_scale,
        );
        push_advancement_textbox(
            vertices,
            width,
            height,
            [261.0, 370.0, 25.0, 15.0],
            &frame.resource.to_string(),
            [1.0, 1.0, 1.0, 1.0],
            font,
            layout.font_scale,
        );
        push_advancement_textbox(
            vertices,
            width,
            height,
            [261.0, 386.0, 25.0, 15.0],
            &frame.health.to_string(),
            [1.0, 1.0, 1.0, 1.0],
            font,
            layout.font_scale,
        );
        push_advancement_textbox(
            vertices,
            width,
            height,
            [235.0, 354.0, 25.0, 15.0],
            &frame.max_frenzy_or_faith.to_string(),
            [1.0, 1.0, 1.0, 1.0],
            font,
            layout.font_scale,
        );
        push_advancement_textbox(
            vertices,
            width,
            height,
            [261.0, 354.0, 25.0, 15.0],
            &frame.frenzy_or_faith.to_string(),
            [1.0, 1.0, 1.0, 1.0],
            font,
            layout.font_scale,
        );
        push_advancement_textbox(
            vertices,
            width,
            height,
            [235.0, 338.0, 25.0, 15.0],
            &frame.max_humanity.to_string(),
            [1.0, 1.0, 1.0, 1.0],
            font,
            layout.font_scale,
        );
        push_advancement_textbox(
            vertices,
            width,
            height,
            [261.0, 338.0, 25.0, 15.0],
            &frame.humanity.to_string(),
            [1.0, 1.0, 1.0, 1.0],
            font,
            layout.font_scale,
        );
        push_advancement_textbox(
            vertices,
            width,
            height,
            [231.0, 441.0, 60.0, 15.0],
            &frame.total_experience.to_string(),
            [1.0, 1.0, 1.0, 1.0],
            font,
            layout.font_scale,
        );
        push_advancement_textbox(
            vertices,
            width,
            height,
            [231.0, 425.0, 60.0, 15.0],
            &frame.earned_experience.to_string(),
            [1.0, 222.0 / 255.0, 0.0, 1.0],
            font,
            layout.font_scale,
        );
        for (index, authored_y) in [277.0, 261.0, 242.0].into_iter().enumerate() {
            push_advancement_textbox(
                vertices,
                width,
                height,
                [263.0, authored_y, 25.0, 15.0],
                &frame.base_soak[index].to_string(),
                [1.0, 1.0, 1.0, 1.0],
                font,
                layout.font_scale,
            );
            push_advancement_textbox(
                vertices,
                width,
                height,
                [289.0, authored_y, 25.0, 15.0],
                &frame.soak[index].to_string(),
                [1.0, 1.0, 1.0, 1.0],
                font,
                layout.font_scale,
            );
        }
        for (index, [authored_x, authored_y]) in [
            [184.0, 221.0], // Fire, damage type 4
            [270.0, 221.0], // Sun, damage type 5
            [274.0, 171.0], // Holy, damage type 6
            [227.0, 146.0], // Ice, damage type 7
            [180.0, 171.0], // Electric, damage type 3
        ]
        .into_iter()
        .enumerate()
        {
            push_advancement_textbox(
                vertices,
                width,
                height,
                [authored_x, authored_y, 25.0, 15.0],
                &frame.elemental_soak[index].to_string(),
                [1.0, 1.0, 1.0, 1.0],
                font,
                layout.font_scale,
            );
        }
        if let Some(damage) = frame.weapon_damage {
            push_advancement_textbox(
                vertices,
                width,
                height,
                [263.0, 307.0, 25.0, 15.0],
                &damage.to_string(),
                [1.0, 1.0, 1.0, 1.0],
                font,
                layout.font_scale,
            );
        }
    } else {
        let [exp_x, exp_y, _, _] = ui_screen_rect(width, height, [231.0, 441.0, 60.0, 15.0]);
        push_text_px(
            vertices,
            width,
            height,
            exp_x,
            exp_y,
            &format!("XP {}/{}", frame.earned_experience, frame.total_experience),
            [0.90, 0.88, 0.82, 1.0],
            layout.font_scale,
        );
    }
    for (row_index, row) in frame.stats.iter().take(10).enumerate() {
        let Some([rx, ry, rw, rh]) =
            advancement_overlay_stat_row_rect(width as u32, height as u32, ui_scale, row_index)
        else {
            continue;
        };
        if !skinned {
            push_rect_px(
                vertices,
                width,
                height,
                rx,
                ry,
                rw,
                rh,
                [0.18, 0.14, 0.08, 0.98],
            );
            push_text_px(
                vertices,
                width,
                height,
                rx + 3.0 * scale,
                ry,
                "+",
                [1.0, 0.90, 0.65, 1.0],
                layout.font_scale,
            );
        }
        let authored_y = [
            307.0, 291.0, 275.0, 249.0, 233.0, 217.0, 354.0, 191.0, 175.0, 159.0,
        ][row_index];
        if skinned {
            if row_index != 6 {
                push_advancement_textbox(
                    vertices,
                    width,
                    height,
                    [108.0, authored_y, 25.0, 15.0],
                    &format!("{:.0}", row.base_value),
                    [1.0, 1.0, 1.0, 1.0],
                    font,
                    layout.font_scale,
                );
                push_advancement_textbox(
                    vertices,
                    width,
                    height,
                    [134.0, authored_y, 25.0, 15.0],
                    &format!("{:.0}", row.current_value),
                    [1.0, 222.0 / 255.0, 0.0, 1.0],
                    font,
                    layout.font_scale,
                );
            }
        } else {
            let [tx, ty, _, _] = ui_screen_rect(width, height, [34.0, authored_y, 58.0, 15.0]);
            let suffix = row
                .cost
                .map(|cost| {
                    format!(
                        "{} {:.0}/{:.0}  {cost}XP",
                        row.label, row.base_value, row.current_value
                    )
                })
                .unwrap_or_else(|| "MAX".to_owned());
            push_text_px(
                vertices,
                width,
                height,
                tx,
                ty,
                &truncate_console_line(&suffix, 24),
                [0.92, 0.88, 0.78, 1.0],
                layout.font_scale,
            );
        }
    }

    let [gx, gy, gw, gh] = layout.discipline_group_rect;
    if !skinned {
        push_rect_px(
            vertices,
            width,
            height,
            gx,
            gy,
            gw,
            gh,
            [0.10, 0.08, 0.055, 0.96],
        );
    }
    if frame.discipline_group_count > 1 {
        let [px, py, pw, ph] = layout.group_prev_rect;
        let [nx, ny, nw, nh] = layout.group_next_rect;
        if !skinned {
            push_rect_px(
                vertices,
                width,
                height,
                px,
                py,
                pw,
                ph,
                [0.17, 0.13, 0.08, 0.96],
            );
            push_rect_px(
                vertices,
                width,
                height,
                nx,
                ny,
                nw,
                nh,
                [0.17, 0.13, 0.08, 0.96],
            );
            push_text_px(
                vertices,
                width,
                height,
                px + 3.0 * scale,
                py + 4.0 * scale,
                "<",
                [1.0, 0.90, 0.65, 1.0],
                layout.font_scale,
            );
            push_text_px(
                vertices,
                width,
                height,
                nx + 3.0 * scale,
                ny + 4.0 * scale,
                ">",
                [1.0, 0.90, 0.65, 1.0],
                layout.font_scale,
            );
        }
    }
    if skinned {
        push_advancement_textbox(
            vertices,
            width,
            height,
            [422.0, 447.0, 121.0, 14.0],
            &frame.discipline_group,
            [1.0, 1.0, 1.0, 1.0],
            font,
            layout.font_scale,
        );
    } else {
        push_text_px(
            vertices,
            width,
            height,
            gx,
            gy,
            &truncate_console_line(&frame.discipline_group, 32),
            [0.94, 0.82, 0.58, 1.0],
            layout.font_scale,
        );
    }
    for (row_index, row) in frame.disciplines.iter().take(5).enumerate() {
        let Some([rx, ry, rw, rh]) = advancement_overlay_discipline_row_rect(
            width as u32,
            height as u32,
            ui_scale,
            row_index,
        ) else {
            continue;
        };
        if !skinned {
            push_rect_px(
                vertices,
                width,
                height,
                rx,
                ry,
                rw,
                rh,
                [0.18, 0.14, 0.08, 0.98],
            );
            push_text_px(
                vertices,
                width,
                height,
                rx + 8.0 * scale,
                ry + 8.0 * scale,
                "+",
                [1.0, 0.90, 0.65, 1.0],
                layout.font_scale,
            );
        }
        let suffix = row
            .cost
            .map(|cost| format!("{cost} XP"))
            .unwrap_or_else(|| {
                if row.level >= 4 {
                    "MAX".to_owned()
                } else {
                    "LOCKED".to_owned()
                }
            });
        let text = if skinned {
            row.label.clone()
        } else {
            format!("{} L{} {}", row.label, row.level + 1, suffix)
        };
        let authored_y = [333.0, 296.0, 259.0, 222.0, 185.0][row_index];
        if skinned {
            push_advancement_textbox(
                vertices,
                width,
                height,
                [397.0, authored_y, 142.0, 32.0],
                &text,
                [1.0, 1.0, 1.0, 1.0],
                font,
                layout.font_scale,
            );
        } else {
            let [tx, ty, _, _] = ui_screen_rect(width, height, [397.0, authored_y, 112.0, 32.0]);
            push_text_px(
                vertices,
                width,
                height,
                tx,
                ty + 8.0 * scale,
                &truncate_console_line(&text, 46),
                [0.92, 0.88, 0.78, 1.0],
                layout.font_scale,
            );
        }
    }

    if !skinned {
        for (rect, label) in [(layout.reset_rect, "RESET"), (layout.ok_rect, "OK")] {
            let [bx, by, bw, bh] = rect;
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
            let label_w = label.len() as f32 * GLYPH_ADVANCE * layout.font_scale;
            push_text_px(
                vertices,
                width,
                height,
                bx + (bw - label_w) * 0.5,
                by + (bh - FONT_ROWS as f32 * layout.font_scale) * 0.5,
                label,
                [1.0, 0.90, 0.65, 1.0],
                layout.font_scale,
            );
        }
    }
}

pub(crate) fn push_advancement_textbox(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    authored_rect: [f32; 4],
    text: &str,
    color: [f32; 4],
    font: Option<&RolloverBitmapFont>,
    fallback_scale: f32,
) {
    let [x, y, w, h] = ui_screen_rect(width, height, authored_rect);
    if let Some(font) = font {
        let scale = height / 480.0;
        push_rollover_text(
            vertices,
            width,
            height,
            x,
            y,
            w,
            h,
            &RolloverOverlayFrame {
                text: text.to_owned(),
                color,
            },
            font,
            scale,
            scale,
        );
    } else {
        push_text_px(
            vertices,
            width,
            height,
            x,
            y + (h - FONT_ROWS as f32 * fallback_scale) * 0.5,
            text,
            color,
            fallback_scale,
        );
    }
}

impl UiOverlayPipeline {
    pub fn set_advancement_skin(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        assets: Option<&AdvancementSkinAssets>,
    ) {
        self.advancement_skin = assets.and_then(|assets| {
            if assets.character_pane.len() != 7
                || assets.discipline_pane.len() != 7
                || assets.status_bar.len() != 6
                || assets.discipline_levels.len() != 6
                || assets.elemental_soak_slices.len() != 5
                || assets
                    .elemental_soak_slices
                    .iter()
                    .any(|family| family.len() != 7)
                || assets.damage_icons.len() != 8
                || assets.progress_bars.len() != 6
                || assets.resource_labels.len() != 2
            {
                return None;
            }
            let upload_group = |prefix: &str, source: &[RolloverTextureAsset]| {
                source
                    .iter()
                    .enumerate()
                    .map(|(index, asset)| {
                        upload_rollover_texture(
                            device,
                            queue,
                            &self.rollover_texture_bind_group_layout,
                            &self.rollover_sampler,
                            &format!("ReRedemption {prefix} {index}"),
                            asset,
                        )
                    })
                    .collect::<Option<Vec<_>>>()
            };
            Some(AdvancementGpuSkin {
                character_pane: upload_group("advancement character pane", &assets.character_pane)?,
                discipline_pane: upload_group(
                    "advancement discipline pane",
                    &assets.discipline_pane,
                )?,
                status_bar: upload_group("advancement status bar", &assets.status_bar)?,
                add_stat: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement add stat",
                    &assets.add_stat,
                ),
                add_stat_grey: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement add stat grey",
                    &assets.add_stat_grey,
                ),
                add_stat_depressed: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement add stat depressed",
                    &assets.add_stat_depressed,
                ),
                learn: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement learn",
                    &assets.learn,
                ),
                learn_grey: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement learn grey",
                    &assets.learn_grey,
                ),
                learn_depressed: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement learn depressed",
                    &assets.learn_depressed,
                ),
                tab_checked: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement tab checked",
                    &assets.tab_checked,
                ),
                tab_unchecked: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement tab unchecked",
                    &assets.tab_unchecked,
                ),
                tab_scroll_left_grey: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement tab scroll left grey",
                    &assets.tab_scroll_left_grey,
                ),
                tab_scroll_right_grey: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement tab scroll right grey",
                    &assets.tab_scroll_right_grey,
                ),
                discipline_scroll_up_grey: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement discipline scroll up grey",
                    &assets.discipline_scroll_up_grey,
                ),
                discipline_scroll_down_grey: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement discipline scroll down grey",
                    &assets.discipline_scroll_down_grey,
                ),
                tab_scroll_left_depressed: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement tab scroll left depressed",
                    &assets.tab_scroll_left_depressed,
                ),
                tab_scroll_right_depressed: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement tab scroll right depressed",
                    &assets.tab_scroll_right_depressed,
                ),
                discipline_scroll_up_depressed: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement discipline scroll up depressed",
                    &assets.discipline_scroll_up_depressed,
                ),
                discipline_scroll_down_depressed: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement discipline scroll down depressed",
                    &assets.discipline_scroll_down_depressed,
                ),
                reset_depressed: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement reset depressed",
                    &assets.reset_depressed,
                ),
                ok_depressed: upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption advancement ok depressed",
                    &assets.ok_depressed,
                ),
                discipline_levels: upload_group(
                    "advancement discipline level",
                    &assets.discipline_levels,
                )?,
                elemental_soak_slices: assets
                    .elemental_soak_slices
                    .iter()
                    .enumerate()
                    .map(|(index, family)| {
                        upload_group(&format!("advancement soak slice {index}"), family)
                    })
                    .collect::<Option<Vec<_>>>()?,
                damage_icons: upload_group("advancement damage icon", &assets.damage_icons)?,
                progress_bars: upload_group("advancement progress bar", &assets.progress_bars)?,
                resource_labels: upload_group(
                    "advancement resource label",
                    &assets.resource_labels,
                )?,
                clan_icons: assets
                    .clan_icons
                    .iter()
                    .map(|(name, asset)| {
                        Some((
                            name.to_ascii_lowercase(),
                            upload_rollover_texture(
                                device,
                                queue,
                                &self.rollover_texture_bind_group_layout,
                                &self.rollover_sampler,
                                &format!("ReRedemption advancement clan icon {name}"),
                                asset,
                            )?,
                        ))
                    })
                    .collect::<Option<Vec<_>>>()?,
                discipline_icons: assets
                    .discipline_icons
                    .iter()
                    .map(|(name, asset)| {
                        Some((
                            name.to_ascii_lowercase(),
                            upload_rollover_texture(
                                device,
                                queue,
                                &self.rollover_texture_bind_group_layout,
                                &self.rollover_sampler,
                                &format!("ReRedemption advancement discipline icon {name}"),
                                asset,
                            )?,
                        ))
                    })
                    .collect::<Option<Vec<_>>>()?,
                discipline_rollover_icons: assets
                    .discipline_rollover_icons
                    .iter()
                    .map(|(name, asset)| {
                        Some((
                            name.to_ascii_lowercase(),
                            upload_rollover_texture(
                                device,
                                queue,
                                &self.rollover_texture_bind_group_layout,
                                &self.rollover_sampler,
                                &format!("ReRedemption discipline rollover icon {name}"),
                                asset,
                            )?,
                        ))
                    })
                    .collect::<Option<Vec<_>>>()?,
                group_icons: assets
                    .group_icons
                    .iter()
                    .map(|(name, asset)| {
                        Some((
                            name.to_ascii_lowercase(),
                            upload_rollover_texture(
                                device,
                                queue,
                                &self.rollover_texture_bind_group_layout,
                                &self.rollover_sampler,
                                &format!("ReRedemption advancement group icon {name}"),
                                asset,
                            )?,
                        ))
                    })
                    .collect::<Option<Vec<_>>>()?,
            })
        });
    }
}
