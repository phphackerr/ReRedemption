//! Inventory pane drawing.

use super::*;

#[derive(Debug, Default)]
pub(crate) struct InventoryGpuSkin {
    pub(crate) pane: Vec<RolloverGpuTexture>,
    pub(crate) icons: Vec<(String, RolloverGpuTexture)>,
}

pub(crate) fn build_inventory_skin_vertices(
    width: u32,
    height: u32,
    frame: Option<&InventoryOverlayFrame>,
    held_item: Option<&InventoryHeldOverlayItem>,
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
            let grid_width = item.grid_width.max(1) as f32;
            let grid_height = item.grid_height.max(1) as f32;
            let authored = [
                slot[0] + item.grid_x as f32 * 27.0,
                slot[1] + item.grid_y as f32 * 32.0,
                grid_width * 27.0,
                grid_height * 32.0,
            ];
            push_textured_rect_px(
                &mut vertices,
                width,
                height,
                ui_screen_rect(width, height, authored),
                [0.0, 0.0, 1.0, 1.0],
            );
            icon_names.push(item.icon.to_ascii_lowercase());
        }
    }
    if let Some(item) = held_item {
        let scale = (height.max(1.0) / 480.0).max(f32::EPSILON);
        let cursor_width = item.grid_width.max(1) as f32 * 27.0 * scale;
        let cursor_height = item.grid_height.max(1) as f32 * 32.0 * scale;
        let rect = [
            item.cursor[0] as f32 - cursor_width * 0.5,
            item.cursor[1] as f32 - cursor_height * 0.5,
            cursor_width,
            cursor_height,
        ];
        push_textured_rect_px(&mut vertices, width, height, rect, [0.0, 0.0, 1.0, 1.0]);
        icon_names.push(item.icon.to_ascii_lowercase());
    }
    (vertices, icon_names)
}

pub(crate) fn push_inventory_overlay_vertices(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    frame: &InventoryOverlayFrame,
    ui_scale: Option<f32>,
    font: Option<&RolloverBitmapFont>,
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
}

impl UiOverlayPipeline {
    pub fn set_inventory_skin(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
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
            })
        });
    }
}
