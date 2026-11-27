//! Character pane drawing.

use super::*;

pub(crate) fn build_character_pane_skin_vertices(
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
    let width = width as f32;
    let height = height as f32;
    let mut vertices = Vec::with_capacity(CHARACTER_QUADS.len() * 6);
    for authored in CHARACTER_QUADS {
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

pub(crate) fn build_character_control_vertices(
    width: u32,
    height: u32,
    frame: &AdvancementOverlayFrame,
) -> (Vec<RolloverTextureVertex>, Vec<AdvancementControlTexture>) {
    const ELEMENTAL_SOAK_RECTS: [[f32; 4]; 5] = [
        [209.0, 200.0, 30.0, 32.0],
        [241.0, 200.0, 28.0, 32.0],
        [240.0, 174.0, 31.0, 37.0],
        [221.0, 168.0, 37.0, 32.0],
        [207.0, 174.0, 32.0, 37.0],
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
    for (element, rect) in ELEMENTAL_SOAK_RECTS.into_iter().enumerate() {
        push_control(
            rect,
            AdvancementControlTexture::ElementalSoakSlice(
                element,
                frame.elemental_soak_slices[element].min(6),
            ),
        );
    }
    push_control(
        [163.0, 307.0, 16.0, 15.0],
        AdvancementControlTexture::DamageIcon(frame.weapon_damage_type.min(7)),
    );
    (vertices, textures)
}
