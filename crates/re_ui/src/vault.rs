//! The vault: a left-hand pane holding the player's stored items, shown beside the inventory.

use crate::*;

/// Inventory grid code of the vault's item grid.
pub const VAULT_SLOT: u32 = 0x4000;

/// The vault pane's area on the canvas; to its left only the widescreen fill.
pub const VAULT_PANE_RECT: [f32; 4] = [0.0, 128.0, 320.0, 352.0];

/// What the vault pane shows: whose vault it is and whether its OK button is held down.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VaultOverlayFrame {
    pub character_name: String,
    pub ok_pressed: bool,
}

/// Where the vault pane's art and controls sit on the 640x480 UI canvas, read from its layout
/// file. The item grid is the inventory's vault grid.
#[derive(Debug, Clone, PartialEq)]
pub struct VaultLayout {
    /// Art pieces of the pane in drawing order.
    pub pane: Vec<UiLayoutQuad>,
    pub ok_button: [f32; 4],
    /// The box naming the vault's owner.
    pub owner_name: [f32; 4],
}

impl Default for VaultLayout {
    fn default() -> Self {
        Self {
            pane: Vec::new(),
            ok_button: [269.0, 154.0, 26.0, 15.0],
            owner_name: [175.0, 153.0, 90.0, 17.0],
        }
    }
}

impl VaultLayout {
    /// The layout used before the layout file is read, or when it cannot be.
    pub fn fallback() -> &'static Self {
        static FALLBACK: std::sync::LazyLock<VaultLayout> =
            std::sync::LazyLock::new(VaultLayout::default);
        &FALLBACK
    }

    /// Reads the pane from its layout file; controls the file lacks keep their usual place.
    pub fn from_layout(layout: &UiLayout) -> Self {
        let mut pane = Self {
            pane: layout.quads.clone(),
            ..Self::default()
        };
        if let Some(rect) = layout.element_rect("vaultOKButton") {
            pane.ok_button = rect;
        }
        if let Some(rect) = layout.element_rect("vaultCurrentChar") {
            pane.owner_name = rect;
        }
        pane
    }

    pub fn ok_button_rect(&self, width: u32, height: u32) -> [f32; 4] {
        ui_screen_rect(width as f32, height as f32, self.ok_button)
    }
}

/// The vault pane's layout and art; `pane` holds an image for every art piece of the layout.
#[derive(Debug, Clone, PartialEq)]
pub struct VaultSkinAssets {
    pub layout: VaultLayout,
    pub pane: Vec<RolloverTextureAsset>,
    pub ok_depressed: RolloverTextureAsset,
}

/// The vault grid's cell under `point`, as `(slot code, column, row)` with rows counted up
/// from the bottom.
pub fn vault_grid_cell_at(width: u32, height: u32, point: [f32; 2]) -> Option<(u32, u32, u32)> {
    inventory_grid_cell_at(VAULT_SLOT, width, height, point)
}
