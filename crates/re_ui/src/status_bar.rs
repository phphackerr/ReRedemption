//! Bottom status bar: party, disciplines, quick-use belt and pane buttons.

use crate::*;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatusBarOverlayFrame {
    pub inventory_checked: bool,
    pub character_checked: bool,
    pub discipline_checked: bool,
    pub quest_checked: bool,
    pub quest_flash_visible: bool,
    pub map_pressed: bool,
    pub party_mode: Option<i32>,
    pub regroup_pressed: bool,
    pub party_rows: Vec<StatusBarPartyOverlayRow>,
    pub discipline_slots: Vec<StatusBarDisciplineOverlaySlot>,
    pub current_discipline: Option<StatusBarDisciplineOverlaySlot>,
    pub quick_use_items: Vec<InventoryOverlayItem>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatusBarDisciplineOverlaySlot {
    pub slot: i32,
    pub name: String,
    pub level: i32,
    pub icon: String,
}

pub fn status_bar_discipline_slot_rect(width: u32, height: u32, slot: i32) -> Option<[f32; 4]> {
    let authored = match slot {
        0 => [547.0, 42.0, 27.0, 32.0],
        1 => [577.0, 42.0, 27.0, 32.0],
        2 => [607.0, 42.0, 27.0, 32.0],
        3 => [547.0, 7.0, 27.0, 32.0],
        4 => [577.0, 7.0, 27.0, 32.0],
        5 => [607.0, 7.0, 27.0, 32.0],
        _ => return None,
    };
    Some(ui_screen_rect(width as f32, height as f32, authored))
}

pub fn status_bar_discipline_slot_at(width: u32, height: u32, point: [f32; 2]) -> Option<i32> {
    (0..6).find(|&slot| {
        status_bar_discipline_slot_rect(width, height, slot).is_some_and(|rect| {
            point[0] >= rect[0]
                && point[1] >= rect[1]
                && point[0] < rect[0] + rect[2]
                && point[1] < rect[1] + rect[3]
        })
    })
}

pub fn status_bar_current_discipline_rect(width: u32, height: u32) -> [f32; 4] {
    ui_screen_rect(width as f32, height as f32, [495.0, 19.0, 40.0, 48.0])
}

pub fn status_bar_party_mode_button_rect(width: u32, height: u32, mode: i32) -> Option<[f32; 4]> {
    let authored = match mode {
        0 => [65.0, 82.0, 26.0, 32.0],
        1 => [36.0, 81.0, 26.0, 32.0],
        2 => [7.0, 82.0, 26.0, 32.0],
        _ => return None,
    };
    Some(ui_screen_rect(width as f32, height as f32, authored))
}

pub fn status_bar_party_mode_button_at(width: u32, height: u32, point: [f32; 2]) -> Option<i32> {
    (0..=2).find(|&mode| {
        status_bar_party_mode_button_rect(width, height, mode).is_some_and(|rect| {
            point[0] >= rect[0]
                && point[1] >= rect[1]
                && point[0] < rect[0] + rect[2]
                && point[1] < rect[1] + rect[3]
        })
    })
}

pub fn status_bar_regroup_button_rect(width: u32, height: u32) -> [f32; 4] {
    ui_screen_rect(width as f32, height as f32, [29.0, 19.0, 40.0, 48.0])
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatusBarPartyOverlayRow {
    pub selected: bool,
    pub party_active: bool,
    pub uses_mana_and_faith: bool,
    pub health: i32,
    pub max_health: i32,
    pub resource: i32,
    pub max_resource: i32,
    pub secondary: i32,
    pub max_secondary: i32,
}

pub fn status_bar_party_checkbox_rect(
    width: u32,
    height: u32,
    party_count: usize,
    slot: usize,
) -> Option<[f32; 4]> {
    let party_count = party_count.min(4);
    if party_count == 0 || slot >= party_count {
        return None;
    }
    let first_x = 320.0 - 66.0 * 0.5 - (party_count.saturating_sub(1) as f32) * 40.0;
    let x = first_x + slot as f32 * 80.0;
    Some(ui_screen_rect(
        width as f32,
        height as f32,
        [x + 59.0, 4.0, 5.0, 7.0],
    ))
}

pub fn status_bar_party_checkbox_slot_at(
    width: u32,
    height: u32,
    party_count: usize,
    point: [f32; 2],
) -> Option<usize> {
    (0..party_count.min(4)).find(|&slot| {
        status_bar_party_checkbox_rect(width, height, party_count, slot).is_some_and(|rect| {
            point[0] >= rect[0]
                && point[1] >= rect[1]
                && point[0] < rect[0] + rect[2]
                && point[1] < rect[1] + rect[3]
        })
    })
}

pub fn status_bar_party_hotspot_rect(
    width: u32,
    height: u32,
    party_count: usize,
    slot: usize,
) -> Option<[f32; 4]> {
    let party_count = party_count.min(4);
    if party_count == 0 || slot >= party_count {
        return None;
    }
    let first_x = 320.0 - 66.0 * 0.5 - (party_count.saturating_sub(1) as f32) * 40.0;
    let x = first_x + slot as f32 * 80.0;
    Some(ui_screen_rect(
        width as f32,
        height as f32,
        [x, 4.0, 64.0, 70.0],
    ))
}

pub fn status_bar_party_hotspot_slot_at(
    width: u32,
    height: u32,
    party_count: usize,
    point: [f32; 2],
) -> Option<usize> {
    (0..party_count.min(4)).find(|&slot| {
        status_bar_party_hotspot_rect(width, height, party_count, slot).is_some_and(|rect| {
            point[0] >= rect[0]
                && point[1] >= rect[1]
                && point[0] < rect[0] + rect[2]
                && point[1] < rect[1] + rect[3]
        })
    })
}

pub fn status_bar_quick_use_slot_rect(width: u32, height: u32, slot: u32) -> Option<[f32; 4]> {
    if slot >= 5 {
        return None;
    }
    Some(ui_screen_rect(
        width as f32,
        height as f32,
        [496.0 + slot as f32 * 27.0, 84.0, 27.0, 32.0],
    ))
}

pub fn status_bar_quick_use_slot_at(width: u32, height: u32, point: [f32; 2]) -> Option<u32> {
    (0..5).find(|&slot| {
        status_bar_quick_use_slot_rect(width, height, slot).is_some_and(|rect| {
            point[0] >= rect[0]
                && point[1] >= rect[1]
                && point[0] < rect[0] + rect[2]
                && point[1] < rect[1] + rect[3]
        })
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusBarSkinAssets {
    pub pane: Vec<RolloverTextureAsset>,
    pub inventory_checked: RolloverTextureAsset,
    pub character_checked: RolloverTextureAsset,
    pub discipline_checked: RolloverTextureAsset,
    pub quest_checked: RolloverTextureAsset,
    pub quest_flash: RolloverTextureAsset,
    pub map_depressed: RolloverTextureAsset,
    pub attack_checked: RolloverTextureAsset,
    pub neutral_checked: RolloverTextureAsset,
    pub defense_checked: RolloverTextureAsset,
    pub regroup_depressed: RolloverTextureAsset,
    pub party_textures: Vec<(String, RolloverTextureAsset)>,
    pub discipline_icons: Vec<(String, RolloverTextureAsset)>,
}

pub fn status_bar_quest_button_rect(width: u32, height: u32) -> [f32; 4] {
    ui_screen_rect(width as f32, height as f32, [99.0, 47.0, 26.0, 32.0])
}

pub fn status_bar_inventory_button_rect(width: u32, height: u32) -> [f32; 4] {
    ui_screen_rect(width as f32, height as f32, [129.0, 84.0, 26.0, 32.0])
}

pub fn status_bar_character_button_rect(width: u32, height: u32) -> [f32; 4] {
    ui_screen_rect(width as f32, height as f32, [99.0, 84.0, 26.0, 32.0])
}

pub fn status_bar_discipline_button_rect(width: u32, height: u32) -> [f32; 4] {
    ui_screen_rect(width as f32, height as f32, [129.0, 47.0, 26.0, 32.0])
}

pub fn status_bar_map_button_rect(width: u32, height: u32) -> [f32; 4] {
    ui_screen_rect(width as f32, height as f32, [114.0, 10.0, 26.0, 32.0])
}
