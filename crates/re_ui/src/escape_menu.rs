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
    /// The button an element of the menu's layout file stands for, by its name.
    pub fn from_element_name(name: &str) -> Option<Self> {
        [
            ("emResumeButton", Self::Resume),
            ("emSaveButton", Self::Save),
            ("emLoadButton", Self::Load),
            ("emOptionsButton", Self::Options),
            ("emQuitButton", Self::Quit),
        ]
        .into_iter()
        .find(|(element, _)| element.eq_ignore_ascii_case(name))
        .map(|(_, button)| button)
    }
}

/// Indices are positions in the layout's button list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EscapeMenuOverlayFrame {
    pub hovered_button: Option<usize>,
    pub pressed_button: Option<usize>,
}

/// The menu's layout and art: an image for every background piece, and the rollover and
/// depressed images of every button (the buttons' plain look is part of the background), in
/// the layout's order.
#[derive(Debug, Clone, PartialEq)]
pub struct EscapeMenuSkinAssets {
    pub layout: UiLayout,
    pub background: Vec<RolloverTextureAsset>,
    pub buttons: Vec<[RolloverTextureAsset; 2]>,
}

impl EscapeMenuSkinAssets {
    /// The menu button at a position in the layout's button list.
    pub fn button(&self, index: usize) -> Option<EscapeMenuButton> {
        EscapeMenuButton::from_element_name(&self.layout.buttons.get(index)?.name)
    }
}
