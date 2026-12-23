//! Drawing of the shop's pane.

use super::*;

#[derive(Debug)]
pub(crate) struct BuySellGpuSkin {
    layout: BuySellLayout,
    /// The pane's pieces, then one image for each [`Art`] after them.
    textures: Vec<RolloverGpuTexture>,
    /// The part of each image that shows.
    uvs: Vec<[f32; 4]>,
}

/// The images after the pane's pieces, in the order the skin holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Art {
    Slider,
    BuyDepressed,
    BuyGreyed,
    SellDepressed,
    SellGreyed,
    DoneDepressed,
}

/// The shop's pass: its art lies under the text and the inventory beside it.
#[derive(Debug, Default)]
pub(crate) struct BuySellPass {
    skin: Option<BuySellGpuSkin>,
    art: Option<wgpu::Buffer>,
    /// The skin's images drawn this frame, none while the shop is closed.
    textures: Vec<usize>,
    /// The icon of the thing in the box, drawn after them.
    icon: Option<String>,
}

impl BuySellPass {
    pub(crate) fn drawn(&self) -> bool {
        !self.textures.is_empty()
    }
}

/// The images laid over the pane's pieces and where.
fn buy_sell_art(layout: &BuySellLayout, frame: &BuySellOverlayFrame) -> Vec<(Art, [f32; 4])> {
    let button = |look, rect, depressed, greyed| match look {
        BuySellButtonLook::Greyed => Some((greyed, rect)),
        BuySellButtonLook::Pressed => Some((depressed, rect)),
        BuySellButtonLook::Ready => None,
    };
    [
        Some((Art::Slider, frame.slider)),
        button(
            frame.buy_button,
            layout.buy_button.rect,
            Art::BuyDepressed,
            Art::BuyGreyed,
        ),
        button(
            frame.sell_button,
            layout.sell_button.rect,
            Art::SellDepressed,
            Art::SellGreyed,
        ),
        frame
            .done_pressed
            .then_some((Art::DoneDepressed, layout.done_button.rect)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

impl UiOverlayPipeline {
    pub fn set_buy_sell_skin(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        assets: Option<&BuySellSkinAssets>,
    ) {
        self.buy_sell.skin = assets.and_then(|assets| {
            let layout = &assets.layout;
            if assets.pane.len() != layout.pane.len() {
                return None;
            }
            let [slider_width, slider_height] = layout.slider_size;
            let pieces = assets
                .pane
                .iter()
                .zip(layout.pane.iter().map(|quad| quad.rect))
                .chain([
                    (&assets.slider, [0.0, 0.0, slider_width, slider_height]),
                    (&assets.buy_depressed, layout.buy_button.rect),
                    (&assets.buy_greyed, layout.buy_button.rect),
                    (&assets.sell_depressed, layout.sell_button.rect),
                    (&assets.sell_greyed, layout.sell_button.rect),
                    (&assets.done_depressed, layout.done_button.rect),
                ]);
            let mut textures = Vec::new();
            let mut uvs = Vec::new();
            for (asset, rect) in pieces {
                textures.push(upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption shop",
                    asset,
                )?);
                uvs.push(ui_layout_quad_uv(rect, [asset.width, asset.height]));
            }
            Some(BuySellGpuSkin {
                layout: layout.clone(),
                textures,
                uvs,
            })
        });
    }

    /// Prepares the shop's art and adds its text to the end of `vertices`.
    pub(crate) fn update_buy_sell(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        width: f32,
        screen_height: f32,
        height: f32,
        frame: Option<&BuySellOverlayFrame>,
        vertices: &mut Vec<ConsoleOverlayVertex>,
    ) {
        let pass = &mut self.buy_sell;
        pass.textures.clear();
        pass.icon = None;
        let Some(frame) = frame else {
            return;
        };
        if let Some(skin) = pass.skin.as_ref() {
            let pieces = skin.layout.pane.len();
            let drawn = (0..pieces)
                .zip(skin.layout.pane.iter().map(|quad| quad.rect))
                .chain(
                    buy_sell_art(&skin.layout, frame)
                        .into_iter()
                        .map(|(art, rect)| (pieces + art as usize, rect)),
                );
            let mut art = Vec::with_capacity((skin.textures.len() + 1) * 6);
            for (texture, rect) in drawn {
                let rect = ui_screen_rect(width, height, rect);
                push_textured_rect_px(&mut art, width, height, rect, skin.uvs[texture]);
                pass.textures.push(texture);
            }
            let icon = frame.shown_icon.as_ref().and_then(|(name, cells)| {
                let name = name.to_ascii_lowercase();
                let size = self.inventory_skin.as_ref()?.icon_sizes.get(&name)?;
                Some((name, *cells, *size))
            });
            if let Some((name, cells, size)) = icon {
                let cells = [cells[0] as f32 * 27.0, cells[1] as f32 * 32.0];
                let ([icon_width, icon_height], uv) = inventory_icon_extent(cells, Some(size));
                let [x, y, w, h] = skin.layout.display_box;
                // The icon lies in the middle of the box.
                let rect = [
                    x + ((w - cells[0]) / 2.0).trunc(),
                    y + ((h - cells[1]) / 2.0).trunc(),
                    icon_width,
                    icon_height,
                ];
                let rect = ui_screen_rect(width, height, rect);
                push_textured_rect_px(&mut art, width, height, rect, uv);
                pass.icon = Some(name);
            }
            for vertex in &mut art {
                vertex.position = from_pane_height(vertex.position, height, screen_height);
            }
            let buffer = pass.art.get_or_insert_with(|| {
                let quads = skin.textures.len() + 1;
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("ReRedemption shop vertices"),
                    size: (quads * 6 * std::mem::size_of::<RolloverTextureVertex>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            });
            queue.write_buffer(buffer, 0, bytemuck::cast_slice(&art));
        }
        let layout = pass
            .skin
            .as_ref()
            .map_or(BuySellLayout::fallback(), |skin| &skin.layout);
        let texts = vertices.len();
        if let Some(font) = self.status_bar_font.as_ref() {
            for (rect, lines) in [
                (layout.name_box, &frame.name_lines),
                (layout.price_box, &frame.price_lines),
                (layout.list, &frame.lines),
            ] {
                push_status_bar_message_vertices(vertices, width, height, rect, lines, font, 1.0);
            }
        }
        for vertex in &mut vertices[texts..] {
            vertex.position = from_pane_height(vertex.position, height, screen_height);
        }
    }

    pub(crate) fn draw_buy_sell_art<'pass>(&'pass self, pass: &mut wgpu::RenderPass<'pass>) {
        let shop = &self.buy_sell;
        let (Some(buffer), Some(skin)) = (&shop.art, &shop.skin) else {
            return;
        };
        if !shop.drawn() {
            return;
        }
        pass.set_pipeline(&self.rollover_texture_pipeline);
        pass.set_vertex_buffer(0, buffer.slice(..));
        let icon = shop.icon.as_ref().and_then(|name| {
            let icons = &self.inventory_skin.as_ref()?.icons;
            icons.iter().find(|(icon, _)| icon == name)
        });
        let textures = shop
            .textures
            .iter()
            .map(|index| &skin.textures[*index])
            .chain(icon.map(|(_, texture)| texture));
        for (index, texture) in (0u32..).zip(textures) {
            pass.set_bind_group(0, &texture.bind_group, &[]);
            pass.draw(index * 6..index * 6 + 6, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_wear_the_art_of_their_look() {
        let layout = BuySellLayout::default();
        let mut frame = BuySellOverlayFrame::default();
        let art = |frame: &BuySellOverlayFrame| {
            buy_sell_art(&layout, frame)
                .into_iter()
                .map(|(art, _)| art)
                .collect::<Vec<_>>()
        };
        assert_eq!(art(&frame), [Art::Slider, Art::BuyGreyed, Art::SellGreyed]);
        frame.buy_button = BuySellButtonLook::Ready;
        frame.sell_button = BuySellButtonLook::Pressed;
        frame.done_pressed = true;
        assert_eq!(
            art(&frame),
            [Art::Slider, Art::SellDepressed, Art::DoneDepressed]
        );
    }
}
