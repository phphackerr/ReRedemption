//! Quest journal pane.

use crate::*;

/// Where the lines of the quest pane have their text.
pub const QUEST_TEXT_RECTS: [[f32; 4]; 8] = [
    [68.0, 420.0, 209.0, 32.0],
    [68.0, 385.0, 209.0, 32.0],
    [68.0, 350.0, 209.0, 32.0],
    [68.0, 315.0, 209.0, 32.0],
    [68.0, 280.0, 209.0, 32.0],
    [68.0, 245.0, 209.0, 32.0],
    [68.0, 210.0, 209.0, 32.0],
    [68.0, 175.0, 209.0, 32.0],
];

/// Where the lines of the quest pane have their icons.
pub const QUEST_ICON_RECTS: [[f32; 4]; 8] = [
    [38.0, 419.0, 27.0, 32.0],
    [38.0, 384.0, 27.0, 32.0],
    [38.0, 349.0, 27.0, 32.0],
    [38.0, 314.0, 27.0, 32.0],
    [38.0, 279.0, 27.0, 32.0],
    [38.0, 244.0, 27.0, 32.0],
    [38.0, 209.0, 27.0, 32.0],
    [38.0, 174.0, 27.0, 32.0],
];

/// The line of the quest pane at window pixel `point`.
pub fn quest_row_at(width: f32, height: f32, point: [f32; 2]) -> Option<usize> {
    let hit = |rect| {
        let [x, y, w, h] = ui_screen_rect(width, height, rect);
        (x..x + w).contains(&point[0]) && (y..y + h).contains(&point[1])
    };
    (0..QUEST_TEXT_RECTS.len())
        .find(|&row| hit(QUEST_TEXT_RECTS[row]) || hit(QUEST_ICON_RECTS[row]))
}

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
