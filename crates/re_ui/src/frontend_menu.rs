//! Main menu screens.

use crate::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrontendMenuPage {
    Main,
    SinglePlayer,
    Load,
    Save,
    Credits,
    Options,
    Gameplay,
    Controls,
    Display,
    Advanced,
    Sound,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MenuControl {
    Image([f32; 4], String),
    Text([f32; 4], String, bool),
    Credit {
        y: f32,
        text: String,
        title: bool,
        opacity: f32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrontendMenuOverlayFrame {
    pub controls: Vec<MenuControl>,
    pub page: FrontendMenuPage,
    pub hovered_button: Option<usize>,
    pub pressed_button: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrontendMenuSkinAssets<T = RolloverTextureAsset> {
    pub pages: std::collections::BTreeMap<FrontendMenuPage, UiLayout>,
    pub materials: std::collections::BTreeMap<String, T>,
}

impl<T> FrontendMenuSkinAssets<T> {
    pub fn layout(&self, page: FrontendMenuPage) -> &UiLayout {
        &self.pages[&page]
    }
}

impl FrontendMenuPage {
    pub fn button_enabled(self, button: &UiLayoutButton) -> bool {
        match self {
            Self::Main => !button.name.eq_ignore_ascii_case("mmMultiPlayerButton"),

            _ => true,
        }
    }
}

impl FrontendMenuOverlayFrame {
    pub fn button_material<'a>(&self, index: usize, button: &'a UiLayoutButton) -> Option<&'a str> {
        if !self.page.button_enabled(button) {
            return button.greyed.as_deref().or(button.bitmap.as_deref());
        }
        if self.pressed_button == Some(index) && button.depressed.is_some() {
            return button.depressed.as_deref();
        }
        if self.hovered_button == Some(index) && button.rollover.is_some() {
            return button.rollover.as_deref();
        }
        button.bitmap.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontend_menu_uses_authored_positions_and_materials() {
        let layout = UiLayout::from_nui(&re_formats::parse_nui(br"
            pos=10,20
            music=theme
            element button name=mmQuitButton pos=5,10 size=30,20 bitmap=exit
            element button name=mmSinglePlayerButton pos=100,30 size=40,20 bitmap=solo rollover=lit depressed=down
        "));
        assert_eq!(layout.music.as_deref(), Some("theme"));
        let mut frame = FrontendMenuOverlayFrame {
            controls: vec![],
            page: FrontendMenuPage::Main,
            hovered_button: layout.button_at(1280, 960, [240., 840.]),
            pressed_button: None,
        };
        assert_eq!(frame.hovered_button, Some(1));
        assert_eq!(layout.button_index("mmQuitButton"), Some(0));
        assert_eq!(frame.button_material(1, &layout.buttons[1]), Some("lit"));
        frame.pressed_button = Some(1);
        assert_eq!(frame.button_material(1, &layout.buttons[1]), Some("down"));
        frame.hovered_button = Some(0);
        assert_eq!(frame.button_material(0, &layout.buttons[0]), Some("exit"));
    }
}
