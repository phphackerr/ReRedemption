//! Discipline pane.

use crate::*;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DisciplineOverlayFrame {
    pub group: String,
    pub group_index: usize,
    pub group_count: usize,
    pub tab_offset: usize,
    pub row_offset: usize,
    pub row_count: usize,
    pub group_icons: Vec<String>,
    pub rows: Vec<DisciplineOverlayRow>,
    pub pressed: Option<DisciplinePaneControl>,
    pub drag_cursor: Option<DisciplineDragCursor>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DisciplineOverlayRow {
    pub name: String,
    pub label: String,
    pub icon: String,
    pub level: i32,
    pub current: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DisciplineDragCursor {
    pub icon: String,
    pub position: [i32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DisciplinePaneControl {
    Tab(usize),
    TabScrollLeft,
    TabScrollRight,
    DisciplineScrollUp,
    DisciplineScrollDown,
}

pub fn discipline_overlay_tab_rect(width: u32, height: u32, slot: usize) -> Option<[f32; 4]> {
    advancement_overlay_group_tab_rect(width, height, None, slot)
}

pub fn discipline_overlay_row_icon_rect(width: u32, height: u32, row: usize) -> Option<[f32; 4]> {
    advancement_overlay_discipline_slot_rect(width, height, None, row)
}

pub fn discipline_overlay_row_rect(width: u32, height: u32, row: usize) -> Option<[f32; 4]> {
    const AUTHORED_TEXT: [[f32; 4]; 5] = [
        [397.0, 333.0, 142.0, 32.0],
        [397.0, 296.0, 142.0, 32.0],
        [397.0, 259.0, 142.0, 32.0],
        [397.0, 222.0, 142.0, 32.0],
        [397.0, 185.0, 142.0, 32.0],
    ];
    AUTHORED_TEXT
        .get(row)
        .copied()
        .map(|rect| ui_screen_rect(width as f32, height as f32, rect))
}

pub fn discipline_overlay_tab_scroll_left_rect(width: u32, height: u32) -> [f32; 4] {
    ui_screen_rect(width as f32, height as f32, [361.0, 402.0, 15.0, 24.0])
}

pub fn discipline_overlay_tab_scroll_right_rect(width: u32, height: u32) -> [f32; 4] {
    ui_screen_rect(width as f32, height as f32, [589.0, 402.0, 15.0, 24.0])
}

pub fn discipline_overlay_scroll_up_rect(width: u32, height: u32) -> [f32; 4] {
    ui_screen_rect(width as f32, height as f32, [365.0, 373.0, 24.0, 15.0])
}

pub fn discipline_overlay_scroll_down_rect(width: u32, height: u32) -> [f32; 4] {
    ui_screen_rect(width as f32, height as f32, [365.0, 163.0, 24.0, 15.0])
}
