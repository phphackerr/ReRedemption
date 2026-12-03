//! The menu Escape opens during play (`ui\escapeMenu.nui`).

use crate::*;

/// Buttons of the menu, in the order their indices use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscapeMenuButton {
    Resume,
    Save,
    Load,
    Options,
    Quit,
}

impl EscapeMenuButton {
    pub const ALL: [Self; 5] = [
        Self::Resume,
        Self::Save,
        Self::Load,
        Self::Options,
        Self::Quit,
    ];

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EscapeMenuOverlayFrame {
    pub hovered_button: Option<usize>,
    pub pressed_button: Option<usize>,
}

/// The menu's art: three background pieces, and the rollover and depressed images of each
/// button (the buttons' plain look is part of the background).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EscapeMenuSkinAssets {
    pub background: Vec<RolloverTextureAsset>,
    pub buttons: Vec<[RolloverTextureAsset; 2]>,
}

/// Background pieces on the 640x480 UI canvas, counted up from the bottom.
pub const ESCAPE_MENU_BACKGROUND_QUADS: [[f32; 4]; 3] = [
    [151.0, 224.0, 256.0, 256.0],
    [407.0, 224.0, 128.0, 256.0],
    [194.0, 96.0, 256.0, 128.0],
];

/// Button rectangles in [`EscapeMenuButton::ALL`] order.
pub const ESCAPE_MENU_BUTTONS: [[f32; 4]; 5] = [
    [191.0, 332.0, 259.0, 26.0],
    [202.0, 253.0, 234.0, 26.0],
    [208.0, 293.0, 224.0, 26.0],
    [203.0, 216.0, 233.0, 28.0],
    [234.0, 180.0, 170.0, 25.0],
];

pub fn escape_menu_button_rect(width: u32, height: u32, button: usize) -> Option<[f32; 4]> {
    let rect = ESCAPE_MENU_BUTTONS.get(button)?;
    Some(ui_screen_rect(width as f32, height as f32, *rect))
}

/// The button under `point`, in window pixels.
pub fn escape_menu_button_at(width: u32, height: u32, point: [f32; 2]) -> Option<usize> {
    (0..ESCAPE_MENU_BUTTONS.len()).find(|&button| {
        escape_menu_button_rect(width, height, button).is_some_and(|rect| {
            point[0] >= rect[0]
                && point[0] <= rect[0] + rect[2]
                && point[1] >= rect[1]
                && point[1] <= rect[1] + rect[3]
        })
    })
}
