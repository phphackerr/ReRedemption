//! Inventory pane and item grid.

use crate::*;

/// The inventory pane's area on the canvas, the right half above the status bar; to its right
/// only the widescreen fill.
pub const INVENTORY_PANE_RECT: [f32; 4] = [320.0, 128.0, 320.0, 352.0];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InventoryOverlayFrame {
    pub gold: i32,
    pub items: Vec<InventoryOverlayItem>,
    /// The vault pane, open beside the inventory.
    pub vault: Option<VaultOverlayFrame>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InventoryOverlayItem {
    pub item_guid: i32,
    pub icon: String,
    pub slot_code: u32,
    pub grid_x: u32,
    pub grid_y: u32,
    pub grid_width: u32,
    pub grid_height: u32,
    /// The pointer is over the item: it shows its outlined icon.
    pub hovered: bool,
}

/// The icon an item shows while the pointer is over it: its own with `_R` added to the name,
/// the same art outlined in red.
pub fn hovered_icon_name(icon: &str) -> String {
    match icon.len().checked_sub(4) {
        Some(stem) if icon.is_char_boundary(stem) && icon[stem..].eq_ignore_ascii_case(".tga") => {
            format!("{}_R{}", &icon[..stem], &icon[stem..])
        }
        _ => format!("{icon}_R"),
    }
}

/// The icon to draw for `item`: the outlined one while it is pointed at, when that art is
/// there (`has_icon` tells which icons are loaded).
pub fn inventory_item_icon_name(
    item: &InventoryOverlayItem,
    has_icon: impl Fn(&str) -> bool,
) -> String {
    let icon = item.icon.to_ascii_lowercase();
    if item.hovered {
        let outlined = hovered_icon_name(&icon).to_ascii_lowercase();
        if has_icon(&outlined) {
            return outlined;
        }
    }
    icon
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InventoryHeldOverlayItem {
    pub item_guid: i32,
    pub icon: String,
    pub grid_width: u32,
    pub grid_height: u32,
    pub cursor: [i32; 2],
}

pub fn inventory_overlay_item_rect(
    width: u32,
    height: u32,
    item: &InventoryOverlayItem,
) -> Option<[f32; 4]> {
    let slot = inventory_slot_authored_rect(item.slot_code)?;
    Some(ui_screen_rect(
        width as f32,
        height as f32,
        [
            slot[0] + item.grid_x as f32 * 27.0,
            slot[1] + item.grid_y as f32 * 32.0,
            item.grid_width.max(1) as f32 * 27.0,
            item.grid_height.max(1) as f32 * 32.0,
        ],
    ))
}

pub fn inventory_overlay_grid_cell_at(
    width: u32,
    height: u32,
    point: [f32; 2],
) -> Option<(u32, u32, u32)> {
    [0x400, 1, 2, 4, 8, 0x10, 0x20, 0x40, 0x80, 0x100]
        .into_iter()
        .find_map(|slot_code| inventory_grid_cell_at(slot_code, width, height, point))
}

/// The cell of the grid `slot_code` under `point`, as `(slot code, column, row)` with rows
/// counted up from the bottom.
pub(crate) fn inventory_grid_cell_at(
    slot_code: u32,
    width: u32,
    height: u32,
    point: [f32; 2],
) -> Option<(u32, u32, u32)> {
    let authored = inventory_slot_authored_rect(slot_code)?;
    let rect = ui_screen_rect(width as f32, height as f32, authored);
    if point[0] < rect[0]
        || point[1] < rect[1]
        || point[0] >= rect[0] + rect[2]
        || point[1] >= rect[1] + rect[3]
    {
        return None;
    }
    let scale_x = rect[2] / authored[2];
    let scale_y = rect[3] / authored[3];
    let grid_x = ((point[0] - rect[0]) / (27.0 * scale_x)).floor().max(0.0) as u32;
    let grid_y = ((rect[1] + rect[3] - point[1]) / (32.0 * scale_y))
        .floor()
        .max(0.0) as u32;
    Some((slot_code, grid_x, grid_y))
}

pub fn inventory_overlay_item_cell_offset_at(
    width: u32,
    height: u32,
    item: &InventoryOverlayItem,
    point: [f32; 2],
) -> Option<(u32, u32)> {
    let rect = inventory_overlay_item_rect(width, height, item)?;
    if point[0] < rect[0]
        || point[1] < rect[1]
        || point[0] >= rect[0] + rect[2]
        || point[1] >= rect[1] + rect[3]
    {
        return None;
    }
    let columns = item.grid_width.max(1);
    let rows = item.grid_height.max(1);
    let cell_width = rect[2] / columns as f32;
    let cell_height = rect[3] / rows as f32;
    let x = ((point[0] - rect[0]) / cell_width).floor().max(0.0) as u32;
    let y = ((rect[1] + rect[3] - point[1]) / cell_height)
        .floor()
        .max(0.0) as u32;
    Some((x.min(columns - 1), y.min(rows - 1)))
}

#[derive(Debug, Clone, PartialEq)]
pub struct InventorySkinAssets {
    pub pane: Vec<RolloverTextureAsset>,
    pub icons: Vec<(String, RolloverTextureAsset)>,
    /// The vault pane drawn beside the inventory, when its art could be read.
    pub vault: Option<VaultSkinAssets>,
}

pub fn inventory_slot_authored_rect(slot_code: u32) -> Option<[f32; 4]> {
    match slot_code {
        0x0400 => Some([346.0, 145.0, 270.0, 128.0]),
        0x0001 => Some([454.0, 410.0, 54.0, 64.0]),
        0x0002 => Some([411.0, 439.0, 27.0, 32.0]),
        0x0004 => Some([454.0, 308.0, 54.0, 96.0]),
        0x0008 => Some([353.0, 300.0, 54.0, 96.0]),
        0x0010 => Some([555.0, 300.0, 54.0, 96.0]),
        0x0020 => Some([421.0, 320.0, 27.0, 64.0]),
        0x0040 => Some([514.0, 320.0, 27.0, 64.0]),
        0x0080 => Some([421.0, 283.0, 27.0, 32.0]),
        0x0100 => Some([514.0, 283.0, 27.0, 32.0]),
        VAULT_SLOT => Some([26.0, 172.0, 270.0, 288.0]),
        _ => None,
    }
}
