//! Main menu screens.

use crate::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrontendMenuPage {
    Main,
    SinglePlayer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrontendMenuOverlayFrame {
    pub page: FrontendMenuPage,
    pub hovered_button: Option<usize>,
    pub pressed_button: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontendMenuSkinAssets {
    pub main_background: Vec<RolloverTextureAsset>,
    pub single_player_background: Vec<RolloverTextureAsset>,
    /// Main-menu button families in Single Player, Multiplayer, Options,
    /// Credits, Quit order. Each family is normal/rollover/depressed.
    pub main_buttons: Vec<[RolloverTextureAsset; 3]>,
    /// Single-player button families in New, Load, Main Menu order.
    pub single_player_buttons: Vec<[RolloverTextureAsset; 3]>,
}

pub fn frontend_menu_button_rect(
    width: u32,
    height: u32,
    page: FrontendMenuPage,
    button: usize,
) -> Option<[f32; 4]> {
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
    let rect = match page {
        FrontendMenuPage::Main => MAIN_BUTTONS.get(button),
        FrontendMenuPage::SinglePlayer => SINGLE_PLAYER_BUTTONS.get(button),
    }?;
    Some(ui_screen_rect(width as f32, height as f32, *rect))
}
