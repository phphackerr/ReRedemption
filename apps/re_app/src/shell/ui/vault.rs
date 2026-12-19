//! The vault screen: the stored items pane opened beside the inventory.

use super::*;

impl WindowShell {
    /// Opens the vault beside the inventory, closing the other panes. Nothing happens while it
    /// is already open or with no player to own it.
    pub(crate) fn open_vault(&mut self) {
        if self.vault_open {
            return;
        }
        let has_player = self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.current_player_guid() != 0);
        if !has_player {
            return;
        }
        self.character_open = false;
        self.quest_open = false;
        self.discipline_open = false;
        self.discipline_pane.pressed_control = None;
        self.discipline_pane.drag_discipline_name = None;
        self.map = None;
        self.map_button_pressed = false;
        self.inventory_drag_item_guid = None;
        self.inventory_drag_cell_offset = None;
        self.inventory_open = true;
        self.vault_open = true;
        self.vault_ok_pressed = false;
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// Closes the vault and the inventory opened with it.
    pub(crate) fn close_vault(&mut self) {
        if !self.vault_open {
            return;
        }
        self.vault_open = false;
        self.vault_ok_pressed = false;
        self.inventory_open = false;
        self.inventory_drag_item_guid = None;
        self.inventory_drag_cell_offset = None;
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// The inventory items on show: the vault's only while the vault is open.
    pub(crate) fn shown_inventory_items(&self) -> Vec<re_ui::InventoryOverlayItem> {
        self.script_runtime
            .as_ref()
            .map(inventory_overlay_items)
            .unwrap_or_default()
            .into_iter()
            .filter(|item| self.vault_open || item.slot_code != re_ui::VAULT_SLOT)
            .collect()
    }

    /// The vault pane's contents while it is open.
    pub(crate) fn vault_overlay(&mut self) -> Option<re_ui::VaultOverlayFrame> {
        if !self.vault_open {
            return None;
        }
        let player_guid = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::current_player_guid)?;
        Some(re_ui::VaultOverlayFrame {
            character_name: self.game_advancement_player_name(player_guid),
            ok_pressed: self.vault_ok_pressed,
        })
    }

    /// The vault layout read from its layout file, or the usual one.
    pub(crate) fn vault_layout(&self) -> &re_ui::VaultLayout {
        self.inventory_skin
            .as_ref()
            .and_then(|skin| skin.vault.as_ref())
            .map_or(re_ui::VaultLayout::fallback(), |vault| &vault.layout)
    }

    /// Whether `point` is on the vault's OK button.
    pub(crate) fn vault_ok_button_at(&self, point: [f32; 2]) -> bool {
        self.vault_open
            && self.surface_size().is_some_and(|(width, height)| {
                point_in_rect(point, self.vault_layout().ok_button_rect(width, height))
            })
    }
}

impl WindowShell {
    /// The inventory grid cell under `point`: the vault's grid too while the vault is open, and
    /// the belt while the status bar is shown.
    pub(crate) fn inventory_grid_cell_at(&self, point: [f32; 2]) -> Option<(u32, u32, u32)> {
        let (width, height) = self.surface_size()?;
        re_ui::inventory_overlay_grid_cell_at(width, height, point)
            .or_else(|| {
                self.vault_open
                    .then(|| re_ui::vault_grid_cell_at(width, height, point))
                    .flatten()
            })
            .or_else(|| self.belt_slot_at(point).map(|slot| (0x200, slot, 0)))
    }
}

impl WindowShell {
    /// Where a click at `point` puts the held item: in the worn slot under the pointer, or on
    /// a grid where its icon, drawn centred on the pointer, lies.
    pub(crate) fn held_item_drop_cell(&self, point: [f32; 2]) -> Option<(u32, u32, u32)> {
        let cell = self.inventory_grid_cell_at(point)?;
        if cell.0 & 0x1ff != 0 {
            return Some(cell);
        }
        let (_, height) = self.surface_size()?;
        let held = held_inventory_overlay_item(self.script_runtime.as_ref()?, [0, 0])?;
        let corner = held_item_corner_cell_point(
            point,
            [held.grid_width, held.grid_height],
            height.max(1) as f32 / 480.0,
        );
        Some(self.inventory_grid_cell_at(corner).unwrap_or(cell))
    }

    /// Whether `point` is on an open side pane: the vault, shop, character or quest pane
    /// on the left, the inventory or discipline pane on the right. The world under them is not
    /// pointed at.
    pub(crate) fn point_over_side_pane(&self, point: [f32; 2]) -> bool {
        let Some((width, height)) = self.surface_size() else {
            return false;
        };
        let (width, height) = (width as f32, height as f32);
        let left_open = self.left_pane_open();
        let right_open = self.inventory_open || self.discipline_open;
        let [left_x, left_y, left_w, left_h] =
            re_ui::ui_screen_rect(width, height, re_ui::VAULT_PANE_RECT);
        let [right_x, right_y, _, right_h] =
            re_ui::ui_screen_rect(width, height, re_ui::INVENTORY_PANE_RECT);
        (left_open
            && point[0] < left_x + left_w
            && point[1] >= left_y
            && point[1] < left_y + left_h)
            || (right_open
                && point[0] >= right_x
                && point[1] >= right_y
                && point[1] < right_y + right_h)
    }

    /// Whether `point` is on the open inventory pane, the screen's right side above the status
    /// bar; clicks there stay with the pane.
    pub(crate) fn point_over_inventory_pane(&self, point: [f32; 2]) -> bool {
        self.inventory_open
            && self.surface_size().is_some_and(|(width, height)| {
                let [x, y, _, h] =
                    re_ui::ui_screen_rect(width as f32, height as f32, re_ui::INVENTORY_PANE_RECT);
                point[0] >= x && point[1] >= y && point[1] < y + h
            })
    }

    /// Whether a pane is open on the left: the vault, a shop, the character or the quests.
    pub(crate) fn left_pane_open(&self) -> bool {
        self.vault_open || self.buy_sell.is_some() || self.character_open || self.quest_open
    }

    /// Whether `point` is on the open vault or shop pane, the screen's left side above the
    /// status bar; nothing held is put down in the world there.
    pub(crate) fn point_over_vault_pane(&self, point: [f32; 2]) -> bool {
        (self.vault_open || self.buy_sell.is_some())
            && self.surface_size().is_some_and(|(width, height)| {
                let [x, y, w, h] =
                    re_ui::ui_screen_rect(width as f32, height as f32, re_ui::VAULT_PANE_RECT);
                point[0] < x + w && point[1] >= y && point[1] < y + h
            })
    }
}

/// The middle of the bottom-left cell of a held item `cells` big whose icon is centred on
/// `point`, on a screen `scale` pixels per canvas unit (rows run down the screen).
pub(crate) fn held_item_corner_cell_point(
    point: [f32; 2],
    cells: [u32; 2],
    scale: f32,
) -> [f32; 2] {
    [
        point[0] - (cells[0].max(1) as f32 - 1.0) * 27.0 * 0.5 * scale,
        point[1] + (cells[1].max(1) as f32 - 1.0) * 32.0 * 0.5 * scale,
    ]
}

#[cfg(test)]
#[test]
pub(crate) fn held_item_lands_where_its_icon_is_drawn() {
    // A 1x1 item lands in the cell under the pointer.
    assert_eq!(
        held_item_corner_cell_point([100.0, 100.0], [1, 1], 1.0),
        [100.0, 100.0]
    );
    // A 2x3 sword centred on the pointer: its bottom-left cell is half a cell left and a cell
    // down.
    assert_eq!(
        held_item_corner_cell_point([100.0, 100.0], [2, 3], 1.0),
        [86.5, 132.0]
    );
    assert_eq!(
        held_item_corner_cell_point([100.0, 100.0], [2, 3], 2.0),
        [73.0, 164.0]
    );
}
