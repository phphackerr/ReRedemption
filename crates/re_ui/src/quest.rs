//! Quest journal pane.

use crate::*;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestOverlayFrame {
    pub rows: Vec<QuestOverlayRow>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestOverlayRow {
    pub text: String,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestSkinAssets {
    pub pane: Vec<RolloverTextureAsset>,
    pub icons: Vec<(String, RolloverTextureAsset)>,
}
