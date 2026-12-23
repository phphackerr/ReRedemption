//! Inventory pane drawing.

use super::*;

#[derive(Debug, Default)]
pub(crate) struct InventoryGpuSkin {
    pub(crate) pane: Vec<RolloverGpuTexture>,
    pub(crate) icons: Vec<(String, RolloverGpuTexture)>,
    /// Each icon's image size in texels, by lowercase name.
    pub(crate) icon_sizes: std::collections::BTreeMap<String, [f32; 2]>,
    pub(crate) vault: Option<VaultGpuSkin>,
}

/// An icon over `cells` (in authored units) is drawn one texel per unit from its image's
/// corner, cut to the cells: the image is padded out to a power of two around the art.
pub(crate) fn inventory_icon_extent(
    cells: [f32; 2],
    image_size: Option<[f32; 2]>,
) -> ([f32; 2], [f32; 4]) {
    match image_size {
        Some([image_width, image_height]) if image_width > 0.0 && image_height > 0.0 => {
            let width = cells[0].min(image_width);
            let height = cells[1].min(image_height);
            // Like the panes' art, an icon lies from its image's bottom-left corner: icons
            // padded up to a power of two keep their padding at the top and right.
            (
                [width, height],
                [0.0, 1.0 - height / image_height, width / image_width, 1.0],
            )
        }
        _ => (cells, [0.0, 0.0, 1.0, 1.0]),
    }
}

#[derive(Debug)]
pub(crate) struct VaultGpuSkin {
    pub(crate) layout: VaultLayout,
    pub(crate) pane: Vec<RolloverGpuTexture>,
    pub(crate) ok_depressed: RolloverGpuTexture,
}

pub(crate) fn build_inventory_skin_vertices(
    width: u32,
    height: u32,
    frame: Option<&InventoryOverlayFrame>,
    held_item: Option<&InventoryHeldOverlayItem>,
    vault_layout: Option<&VaultLayout>,
    icon_size: &dyn Fn(&str) -> Option<[f32; 2]>,
) -> (Vec<RolloverTextureVertex>, Vec<String>) {
    const INVENTORY_QUADS: [[f32; 4]; 7] = [
        [384.0, 224.0, 256.0, 256.0],
        [320.0, 224.0, 64.0, 256.0],
        [384.0, 160.0, 256.0, 64.0],
        [320.0, 160.0, 64.0, 64.0],
        [384.0, 128.0, 256.0, 32.0],
        [320.0, 128.0, 64.0, 32.0],
        [493.0, 120.0, 16.0, 8.0],
    ];
    let width = width as f32;
    let height = height as f32;
    let item_count = frame.map_or(0, |frame| frame.items.len());
    let mut vertices = Vec::with_capacity(
        (if frame.is_some() {
            INVENTORY_QUADS.len()
        } else {
            0
        } + item_count
            + usize::from(held_item.is_some()))
            * 6,
    );
    let mut icon_names = Vec::with_capacity(item_count + usize::from(held_item.is_some()));
    if let Some(frame) = frame {
        // The vault pane goes first so the items in its grid are drawn over it.
        if let (Some(vault), Some(layout)) = (frame.vault.as_ref(), vault_layout) {
            for quad in &layout.pane {
                push_textured_rect_px(
                    &mut vertices,
                    width,
                    height,
                    ui_screen_rect(width, height, quad.rect),
                    [0.0, 0.0, 1.0, 1.0],
                );
            }
            if vault.ok_pressed {
                push_textured_rect_px(
                    &mut vertices,
                    width,
                    height,
                    ui_screen_rect(width, height, layout.ok_button),
                    [0.0, 0.0, 1.0, 1.0],
                );
            }
        }
        for authored in INVENTORY_QUADS {
            push_textured_rect_px(
                &mut vertices,
                width,
                height,
                ui_screen_rect(width, height, authored),
                [0.0, 0.0, 1.0, 1.0],
            );
        }
        for item in &frame.items {
            let Some(slot) = inventory_slot_authored_rect(item.slot_code) else {
                continue;
            };
            let icon = inventory_item_icon_name(item, |name| icon_size(name).is_some());
            let cells = [
                item.grid_width.max(1) as f32 * 27.0,
                item.grid_height.max(1) as f32 * 32.0,
            ];
            let ([icon_width, icon_height], uv) = inventory_icon_extent(cells, icon_size(&icon));
            let authored = [
                slot[0] + item.grid_x as f32 * 27.0,
                slot[1] + item.grid_y as f32 * 32.0,
                icon_width,
                icon_height,
            ];
            push_textured_rect_px(
                &mut vertices,
                width,
                height,
                ui_screen_rect(width, height, authored),
                uv,
            );
            icon_names.push(icon);
        }
    }
    if let Some(item) = held_item {
        let scale = (height.max(1.0) / 480.0).max(f32::EPSILON);
        let icon = item.icon.to_ascii_lowercase();
        let cells = [
            item.grid_width.max(1) as f32 * 27.0,
            item.grid_height.max(1) as f32 * 32.0,
        ];
        let ([icon_width, icon_height], uv) = inventory_icon_extent(cells, icon_size(&icon));
        let rect = [
            item.cursor[0] as f32 - cells[0] * scale * 0.5,
            item.cursor[1] as f32 - cells[1] * scale * 0.5,
            icon_width * scale,
            icon_height * scale,
        ];
        push_textured_rect_px(&mut vertices, width, height, rect, uv);
        icon_names.push(icon);
    }
    (vertices, icon_names)
}

pub(crate) fn push_inventory_overlay_vertices(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    frame: &InventoryOverlayFrame,
    ui_scale: Option<f32>,
    font: Option<&UiFont>,
) {
    push_advancement_textbox(
        vertices,
        width,
        height,
        [539.0, 423.0, 69.0, 15.0],
        &frame.gold.to_string(),
        [1.0, 1.0, 1.0, 1.0],
        font,
        ui_scale.unwrap_or(height / 480.0),
    );
    if let Some(vault) = frame.vault.as_ref() {
        push_advancement_textbox(
            vertices,
            width,
            height,
            VaultLayout::fallback().owner_name,
            &vault.character_name,
            [1.0, 1.0, 1.0, 1.0],
            font,
            ui_scale.unwrap_or(height / 480.0),
        );
    }
}

impl UiOverlayPipeline {
    pub fn set_inventory_skin(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        assets: Option<&InventorySkinAssets>,
    ) {
        self.inventory_skin = assets.and_then(|assets| {
            if assets.pane.len() != 7 {
                return None;
            }
            Some(InventoryGpuSkin {
                pane: assets
                    .pane
                    .iter()
                    .enumerate()
                    .map(|(index, asset)| {
                        upload_rollover_texture(
                            device,
                            queue,
                            &self.rollover_texture_bind_group_layout,
                            &self.rollover_sampler,
                            &format!("ReRedemption inventory pane {index}"),
                            asset,
                        )
                    })
                    .collect::<Option<Vec<_>>>()?,
                icons: assets
                    .icons
                    .iter()
                    .map(|(name, asset)| {
                        Some((
                            name.to_ascii_lowercase(),
                            upload_rollover_texture(
                                device,
                                queue,
                                &self.rollover_texture_bind_group_layout,
                                &self.rollover_sampler,
                                &format!("ReRedemption inventory icon {name}"),
                                asset,
                            )?,
                        ))
                    })
                    .collect::<Option<Vec<_>>>()?,
                icon_sizes: assets
                    .icons
                    .iter()
                    .map(|(name, asset)| {
                        (
                            name.to_ascii_lowercase(),
                            [asset.width as f32, asset.height as f32],
                        )
                    })
                    .collect(),
                vault: assets.vault.as_ref().and_then(|vault| {
                    if vault.pane.len() != vault.layout.pane.len() {
                        return None;
                    }
                    Some(VaultGpuSkin {
                        layout: vault.layout.clone(),
                        pane: vault
                            .pane
                            .iter()
                            .enumerate()
                            .map(|(index, asset)| {
                                upload_rollover_texture(
                                    device,
                                    queue,
                                    &self.rollover_texture_bind_group_layout,
                                    &self.rollover_sampler,
                                    &format!("ReRedemption vault pane {index}"),
                                    asset,
                                )
                            })
                            .collect::<Option<Vec<_>>>()?,
                        ok_depressed: upload_rollover_texture(
                            device,
                            queue,
                            &self.rollover_texture_bind_group_layout,
                            &self.rollover_sampler,
                            "ReRedemption vault OK depressed",
                            &vault.ok_depressed,
                        )?,
                    })
                }),
            })
        });
    }
}
