//! Character advancement screen.

use crate::*;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AdvancementOverlayFrame {
    pub name: String,
    pub total_experience: i32,
    pub earned_experience: i32,
    pub health: i32,
    pub max_health: i32,
    pub resource: i32,
    pub max_resource: i32,
    pub frenzy_or_faith: i32,
    pub max_frenzy_or_faith: i32,
    pub humanity: i32,
    pub max_humanity: i32,
    pub uses_mana_and_faith: bool,
    pub generation: String,
    pub status: String,
    pub clan: String,
    pub clan_icon: Option<String>,
    pub base_soak: [i32; 3],
    pub soak: [i32; 3],
    /// The five elemental soak values are exposed in authored UI order: Fire,
    /// Sun, Holy, Ice, Electric.
    pub elemental_soak: [i32; 5],
    pub elemental_soak_slices: [usize; 5],
    pub weapon_damage: Option<i32>,
    pub weapon_damage_type: usize,
    pub stats: Vec<AdvancementOverlayStatRow>,
    pub discipline_group: String,
    pub discipline_group_index: usize,
    pub discipline_group_count: usize,
    pub discipline_tab_offset: usize,
    pub discipline_row_offset: usize,
    pub discipline_row_count: usize,
    pub discipline_group_icons: Vec<String>,
    pub disciplines: Vec<AdvancementOverlayDisciplineRow>,
    pub pressed: Option<AdvancementPressedControl>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdvancementPressedControl {
    Stat(usize),
    Discipline(usize),
    Tab(usize),
    TabScrollLeft,
    TabScrollRight,
    DisciplineScrollUp,
    DisciplineScrollDown,
    Reset,
    Ok,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AdvancementOverlayStatRow {
    pub label: String,
    pub base_value: f32,
    pub current_value: f32,
    pub cost: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdvancementOverlayDisciplineRow {
    pub label: String,
    pub icon: String,
    pub level: i32,
    pub cost: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdvancementSkinAssets {
    pub character_pane: Vec<RolloverTextureAsset>,
    pub discipline_pane: Vec<RolloverTextureAsset>,
    pub status_bar: Vec<RolloverTextureAsset>,
    pub add_stat: RolloverTextureAsset,
    pub add_stat_grey: RolloverTextureAsset,
    pub add_stat_depressed: RolloverTextureAsset,
    pub learn: RolloverTextureAsset,
    pub learn_grey: RolloverTextureAsset,
    pub learn_depressed: RolloverTextureAsset,
    pub tab_checked: RolloverTextureAsset,
    pub tab_unchecked: RolloverTextureAsset,
    pub tab_scroll_left_grey: RolloverTextureAsset,
    pub tab_scroll_right_grey: RolloverTextureAsset,
    pub discipline_scroll_up_grey: RolloverTextureAsset,
    pub discipline_scroll_down_grey: RolloverTextureAsset,
    pub tab_scroll_left_depressed: RolloverTextureAsset,
    pub tab_scroll_right_depressed: RolloverTextureAsset,
    pub discipline_scroll_up_depressed: RolloverTextureAsset,
    pub discipline_scroll_down_depressed: RolloverTextureAsset,
    pub reset_depressed: RolloverTextureAsset,
    pub ok_depressed: RolloverTextureAsset,
    pub discipline_levels: Vec<RolloverTextureAsset>,
    /// Five authored `soakslice` families in Fire/Sun/Holy/Ice/Electric
    /// order. Each family contains Pie*0 through Pie*6.
    pub elemental_soak_slices: Vec<Vec<RolloverTextureAsset>>,
    /// Damage icon table for types 0..7.
    pub damage_icons: Vec<RolloverTextureAsset>,
    /// Authored progressbar fill bitmaps in Blood/Mana/Health/Frenzy/Faith/Humanity order.
    pub progress_bars: Vec<RolloverTextureAsset>,
    /// Human-only replacement labels in Mana/Faith order.
    pub resource_labels: Vec<RolloverTextureAsset>,
    pub clan_icons: Vec<(String, RolloverTextureAsset)>,
    pub discipline_icons: Vec<(String, RolloverTextureAsset)>,
    pub discipline_rollover_icons: Vec<(String, RolloverTextureAsset)>,
    pub group_icons: Vec<(String, RolloverTextureAsset)>,
}

#[derive(Debug, Clone, Copy)]
pub struct AdvancementOverlayLayout {
    pub character_pane_rect: [f32; 4],
    pub discipline_pane_rect: [f32; 4],
    pub status_bar_rect: [f32; 4],
    pub discipline_group_rect: [f32; 4],
    pub group_prev_rect: [f32; 4],
    pub group_next_rect: [f32; 4],
    pub discipline_prev_rect: [f32; 4],
    pub discipline_next_rect: [f32; 4],
    pub reset_rect: [f32; 4],
    pub ok_rect: [f32; 4],
    pub ui_scale: f32,
    pub font_scale: f32,
}

pub fn advancement_overlay_ok_rect(width: u32, height: u32, ui_scale: Option<f32>) -> [f32; 4] {
    advancement_overlay_layout(width.max(1) as f32, height.max(1) as f32, ui_scale).ok_rect
}

pub fn advancement_overlay_reset_rect(width: u32, height: u32, ui_scale: Option<f32>) -> [f32; 4] {
    advancement_overlay_layout(width.max(1) as f32, height.max(1) as f32, ui_scale).reset_rect
}

pub fn advancement_overlay_group_prev_rect(
    width: u32,
    height: u32,
    ui_scale: Option<f32>,
) -> [f32; 4] {
    advancement_overlay_layout(width.max(1) as f32, height.max(1) as f32, ui_scale).group_prev_rect
}

pub fn advancement_overlay_group_next_rect(
    width: u32,
    height: u32,
    ui_scale: Option<f32>,
) -> [f32; 4] {
    advancement_overlay_layout(width.max(1) as f32, height.max(1) as f32, ui_scale).group_next_rect
}

pub fn advancement_overlay_discipline_prev_rect(
    width: u32,
    height: u32,
    ui_scale: Option<f32>,
) -> [f32; 4] {
    advancement_overlay_layout(width.max(1) as f32, height.max(1) as f32, ui_scale)
        .discipline_prev_rect
}

pub fn advancement_overlay_discipline_next_rect(
    width: u32,
    height: u32,
    ui_scale: Option<f32>,
) -> [f32; 4] {
    advancement_overlay_layout(width.max(1) as f32, height.max(1) as f32, ui_scale)
        .discipline_next_rect
}

pub fn advancement_overlay_group_tab_rect(
    width: u32,
    height: u32,
    _ui_scale: Option<f32>,
    slot: usize,
) -> Option<[f32; 4]> {
    const AUTHORED_TABS: [[f32; 4]; 5] = [
        [380.0, 398.0, 41.0, 37.0],
        [421.0, 398.0, 41.0, 37.0],
        [462.0, 398.0, 41.0, 37.0],
        [503.0, 398.0, 41.0, 37.0],
        [544.0, 398.0, 41.0, 37.0],
    ];
    AUTHORED_TABS
        .get(slot)
        .copied()
        .map(|rect| ui_screen_rect(width as f32, height as f32, rect))
}

pub fn advancement_overlay_stat_row_rect(
    width: u32,
    height: u32,
    _ui_scale: Option<f32>,
    row: usize,
) -> Option<[f32; 4]> {
    const AUTHORED_BUTTONS: [[f32; 4]; 10] = [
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
    AUTHORED_BUTTONS
        .get(row)
        .copied()
        .map(|rect| ui_screen_rect(width as f32, height as f32, rect))
}

pub fn advancement_overlay_discipline_row_rect(
    width: u32,
    height: u32,
    _ui_scale: Option<f32>,
    row: usize,
) -> Option<[f32; 4]> {
    const AUTHORED_BUTTONS: [[f32; 4]; 5] = [
        [512.0, 333.0, 27.0, 32.0],
        [512.0, 296.0, 27.0, 32.0],
        [512.0, 259.0, 27.0, 32.0],
        [512.0, 222.0, 27.0, 32.0],
        [512.0, 185.0, 27.0, 32.0],
    ];
    AUTHORED_BUTTONS
        .get(row)
        .copied()
        .map(|rect| ui_screen_rect(width as f32, height as f32, rect))
}

pub fn advancement_overlay_discipline_slot_rect(
    width: u32,
    height: u32,
    _ui_scale: Option<f32>,
    row: usize,
) -> Option<[f32; 4]> {
    const AUTHORED_SLOTS: [[f32; 4]; 5] = [
        [364.0, 333.0, 27.0, 32.0],
        [364.0, 296.0, 27.0, 32.0],
        [364.0, 259.0, 27.0, 32.0],
        [364.0, 222.0, 27.0, 32.0],
        [364.0, 185.0, 27.0, 32.0],
    ];
    AUTHORED_SLOTS
        .get(row)
        .copied()
        .map(|rect| ui_screen_rect(width as f32, height as f32, rect))
}

pub fn advancement_overlay_layout(
    width: f32,
    height: f32,
    _ui_scale: Option<f32>,
) -> AdvancementOverlayLayout {
    let scale = (height.max(1.0) / 480.0).max(f32::EPSILON);
    AdvancementOverlayLayout {
        character_pane_rect: ui_screen_rect(width, height, [0.0, 128.0, 320.0, 352.0]),
        discipline_pane_rect: ui_screen_rect(width, height, [320.0, 128.0, 320.0, 352.0]),
        status_bar_rect: ui_screen_rect(width, height, [0.0, 0.0, 640.0, 160.0]),
        discipline_group_rect: ui_screen_rect(width, height, [422.0, 447.0, 121.0, 14.0]),
        group_prev_rect: ui_screen_rect(width, height, [361.0, 402.0, 15.0, 24.0]),
        group_next_rect: ui_screen_rect(width, height, [589.0, 402.0, 15.0, 24.0]),
        discipline_prev_rect: ui_screen_rect(width, height, [365.0, 373.0, 24.0, 15.0]),
        discipline_next_rect: ui_screen_rect(width, height, [365.0, 163.0, 24.0, 15.0]),
        reset_rect: ui_screen_rect(width, height, [492.0, 98.0, 32.0, 26.0]),
        ok_rect: ui_screen_rect(width, height, [492.0, 50.0, 32.0, 26.0]),
        ui_scale: scale,
        font_scale: (CONSOLE_FONT_SCALE * scale).max(1.0),
    }
}
