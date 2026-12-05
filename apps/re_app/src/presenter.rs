//! Turns game-side views into `re_ui` frame data.

use crate::*;

pub(crate) fn inventory_overlay_item(view: InventoryItemView) -> re_ui::InventoryOverlayItem {
    re_ui::InventoryOverlayItem {
        item_guid: view.item_guid,
        icon: view.icon,
        slot_code: view.slot_code,
        grid_x: view.grid_x,
        grid_y: view.grid_y,
        grid_width: view.grid_width,
        grid_height: view.grid_height,
        hovered: false,
    }
}

pub(crate) fn inventory_overlay_items(runtime: &GameRuntime) -> Vec<re_ui::InventoryOverlayItem> {
    runtime
        .current_player_inventory_items()
        .into_iter()
        .map(inventory_overlay_item)
        .collect()
}

pub(crate) fn held_inventory_overlay_item(
    runtime: &GameRuntime,
    cursor: [i32; 2],
) -> Option<re_ui::InventoryHeldOverlayItem> {
    let view = runtime.current_player_held_inventory_item(cursor)?;
    Some(re_ui::InventoryHeldOverlayItem {
        item_guid: view.item_guid,
        icon: view.icon,
        grid_width: view.grid_width,
        grid_height: view.grid_height,
        cursor: view.cursor,
    })
}

fn status_bar_discipline_slot(view: DisciplineSlotView) -> re_ui::StatusBarDisciplineOverlaySlot {
    re_ui::StatusBarDisciplineOverlaySlot {
        slot: view.slot,
        name: view.name,
        level: view.level,
        icon: view.icon,
    }
}

pub(crate) fn status_bar_discipline_slots(
    runtime: &GameRuntime,
) -> (
    Vec<re_ui::StatusBarDisciplineOverlaySlot>,
    Option<re_ui::StatusBarDisciplineOverlaySlot>,
) {
    let (slots, current) = runtime.current_player_status_disciplines();
    (
        slots.into_iter().map(status_bar_discipline_slot).collect(),
        current.map(status_bar_discipline_slot),
    )
}
