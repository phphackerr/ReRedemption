//! Main menu drawing.

use super::*;

#[derive(Debug, Default)]
pub(crate) struct FrontendMenuGpuSkin {
    pub(crate) main_background: Vec<RolloverGpuTexture>,
    pub(crate) single_player_background: Vec<RolloverGpuTexture>,
    pub(crate) main_buttons: Vec<[RolloverGpuTexture; 3]>,
    pub(crate) single_player_buttons: Vec<[RolloverGpuTexture; 3]>,
}

pub(crate) fn build_frontend_menu_vertices(
    width: u32,
    height: u32,
    frame: FrontendMenuOverlayFrame,
) -> (Vec<RolloverTextureVertex>, Vec<(bool, usize, usize)>) {
    const BACKGROUND_QUADS: [[f32; 4]; 12] = [
        [0.0, 224.0, 256.0, 256.0],
        [256.0, 224.0, 256.0, 256.0],
        [512.0, 224.0, 128.0, 256.0],
        [0.0, 96.0, 256.0, 128.0],
        [256.0, 96.0, 256.0, 128.0],
        [512.0, 96.0, 128.0, 128.0],
        [0.0, 32.0, 256.0, 64.0],
        [256.0, 32.0, 256.0, 64.0],
        [512.0, 32.0, 128.0, 64.0],
        [0.0, 0.0, 256.0, 32.0],
        [256.0, 0.0, 256.0, 32.0],
        [512.0, 0.0, 128.0, 32.0],
    ];
    const MAIN_BUTTONS: [[f32; 4]; 5] = [
        [228.0, 323.0, 182.0, 38.0],
        [228.0, 282.0, 182.0, 38.0],
        [262.0, 242.0, 119.0, 37.0],
        [262.0, 202.0, 119.0, 38.0],
        [287.0, 161.0, 64.0, 38.0],
    ];
    const SINGLE_PLAYER_BUTTONS: [[f32; 4]; 3] = [
        [228.0, 341.0, 182.0, 38.0],
        [228.0, 300.0, 182.0, 38.0],
        [228.0, 223.0, 182.0, 38.0],
    ];
    let width_f = width as f32;
    let height_f = height as f32;
    let mut vertices = Vec::with_capacity((BACKGROUND_QUADS.len() + 5) * 6);
    for rect in BACKGROUND_QUADS {
        push_textured_rect_px(
            &mut vertices,
            width_f,
            height_f,
            ui_screen_rect(width_f, height_f, rect),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    let (single_player, buttons): (bool, &[[f32; 4]]) = match frame.page {
        FrontendMenuPage::Main => (false, &MAIN_BUTTONS),
        FrontendMenuPage::SinglePlayer => (true, &SINGLE_PLAYER_BUTTONS),
    };
    let mut textures = Vec::with_capacity(buttons.len());
    for (index, rect) in buttons.iter().copied().enumerate() {
        push_textured_rect_px(
            &mut vertices,
            width_f,
            height_f,
            ui_screen_rect(width_f, height_f, rect),
            [0.0, 0.0, 1.0, 1.0],
        );
        let state = if frame.pressed_button == Some(index) {
            2
        } else if frame.hovered_button == Some(index) {
            1
        } else {
            0
        };
        textures.push((single_player, index, state));
    }
    (vertices, textures)
}

impl UiOverlayPipeline {
    pub fn set_frontend_menu_skin(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        assets: Option<&FrontendMenuSkinAssets>,
    ) {
        self.frontend_menu_skin = assets.and_then(|assets| {
            if assets.main_background.len() != 12
                || assets.single_player_background.len() != 12
                || assets.main_buttons.len() != 5
                || assets.single_player_buttons.len() != 3
            {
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
            let upload_group = |prefix: &str, source: &[RolloverTextureAsset]| {
                source
                    .iter()
                    .enumerate()
                    .map(|(index, asset)| upload(&format!("{prefix} {index}"), asset))
                    .collect::<Option<Vec<_>>>()
            };
            let upload_buttons = |prefix: &str, source: &[[RolloverTextureAsset; 3]]| {
                source
                    .iter()
                    .enumerate()
                    .map(|(button, family)| {
                        Some([
                            upload(&format!("{prefix} {button} normal"), &family[0])?,
                            upload(&format!("{prefix} {button} rollover"), &family[1])?,
                            upload(&format!("{prefix} {button} depressed"), &family[2])?,
                        ])
                    })
                    .collect::<Option<Vec<_>>>()
            };
            Some(FrontendMenuGpuSkin {
                main_background: upload_group("ReRedemption main menu", &assets.main_background)?,
                single_player_background: upload_group(
                    "ReRedemption single player menu",
                    &assets.single_player_background,
                )?,
                main_buttons: upload_buttons(
                    "ReRedemption main menu button",
                    &assets.main_buttons,
                )?,
                single_player_buttons: upload_buttons(
                    "ReRedemption single player button",
                    &assets.single_player_buttons,
                )?,
            })
        });
    }
}
