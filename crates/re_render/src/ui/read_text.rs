//! Drawing of the window books and letters are read in.

use super::*;

#[derive(Debug)]
pub(crate) struct ReadTextGpuSkin {
    layout: ReadTextLayout,
    /// The window's pieces, then the slider, then the pressed OK button.
    textures: Vec<RolloverGpuTexture>,
    /// The part of each image that shows.
    uvs: Vec<[f32; 4]>,
}

/// The reading window's pass: its art goes over every other part of the UI, its text over that.
#[derive(Debug, Default)]
pub(crate) struct ReadTextPass {
    pub(crate) skin: Option<ReadTextGpuSkin>,
    art: Option<wgpu::Buffer>,
    /// How many of the skin's images are drawn, none while the window is closed.
    pub(crate) art_pieces: u32,
    /// Where the window's text starts among the UI's glyph and shape vertices.
    pub(crate) text_start: Option<u32>,
}

/// Canvas rectangles of the window's images, in the order of the skin's textures. The pressed
/// button comes last and only while it is held.
fn read_text_art_rects(layout: &ReadTextLayout, frame: &ReadTextOverlayFrame) -> Vec<[f32; 4]> {
    let mut rects = layout.pane.iter().map(|quad| quad.rect).collect::<Vec<_>>();
    rects.push(frame.slider);
    if frame.ok_pressed {
        rects.push(layout.ok_button);
    }
    rects
}

/// Draws the window's title and text, over plain black when its art is missing.
pub(crate) fn push_read_text_vertices(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    frame: &ReadTextOverlayFrame,
    layout: &ReadTextLayout,
    font: &UiFont,
    art_drawn: bool,
) {
    if !art_drawn {
        for quad in &layout.pane {
            let [x, y, w, h] = ui_screen_rect(width, height, quad.rect);
            push_rect_px(vertices, width, height, x, y, w, h, [0.0, 0.0, 0.0, 1.0]);
        }
    }
    for (rect, lines) in [
        (layout.title_box, &frame.title_lines),
        (layout.text_box, &frame.lines),
    ] {
        push_status_bar_message_vertices(vertices, width, height, rect, lines, font, 1.0);
    }
}

impl UiOverlayPipeline {
    pub fn set_read_text_skin(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        assets: Option<&ReadTextSkinAssets>,
    ) {
        self.read_text.skin = assets.and_then(|assets| {
            let layout = &assets.layout;
            if assets.pane.len() != layout.pane.len() {
                return None;
            }
            let pieces = assets
                .pane
                .iter()
                .zip(layout.pane.iter().map(|quad| quad.rect))
                .chain([
                    (
                        &assets.slider,
                        [0.0, 0.0, layout.slider_size[0], layout.slider_size[1]],
                    ),
                    (&assets.ok_depressed, layout.ok_button),
                ]);
            let mut textures = Vec::new();
            let mut uvs = Vec::new();
            for (asset, rect) in pieces {
                textures.push(upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption reading window",
                    asset,
                )?);
                uvs.push(ui_layout_quad_uv(rect, [asset.width, asset.height]));
            }
            Some(ReadTextGpuSkin {
                layout: layout.clone(),
                textures,
                uvs,
            })
        });
    }

    /// Prepares the reading window's art and adds its text to the end of `vertices`.
    pub(crate) fn update_read_text(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        width: f32,
        height: f32,
        frame: Option<&ReadTextOverlayFrame>,
        vertices: &mut Vec<ConsoleOverlayVertex>,
    ) {
        self.read_text.art_pieces = 0;
        self.read_text.text_start = None;
        let Some(frame) = frame else {
            return;
        };
        let pass = &mut self.read_text;
        if let Some(skin) = pass.skin.as_ref() {
            let rects = read_text_art_rects(&skin.layout, frame);
            let mut art = Vec::with_capacity(skin.textures.len() * 6);
            for (rect, uv) in rects.iter().zip(&skin.uvs) {
                let rect = ui_screen_rect(width, height, *rect);
                push_textured_rect_px(&mut art, width, height, rect, *uv);
            }
            let buffer = pass.art.get_or_insert_with(|| {
                let room = skin.textures.len() * 6 * std::mem::size_of::<RolloverTextureVertex>();
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("ReRedemption reading window vertices"),
                    size: room as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            });
            queue.write_buffer(buffer, 0, bytemuck::cast_slice(&art));
            pass.art_pieces = rects.len() as u32;
        }
        pass.text_start = Some(vertices.len() as u32);
        if let Some(font) = self.status_bar_font.as_ref() {
            let layout = pass
                .skin
                .as_ref()
                .map_or(ReadTextLayout::fallback(), |skin| &skin.layout);
            let art_drawn = pass.art_pieces != 0;
            push_read_text_vertices(vertices, width, height, frame, layout, font, art_drawn);
        }
    }

    pub(crate) fn draw_read_text_art<'pass>(&'pass self, pass: &mut wgpu::RenderPass<'pass>) {
        let (Some(buffer), Some(skin)) = (&self.read_text.art, &self.read_text.skin) else {
            return;
        };
        pass.set_pipeline(&self.rollover_texture_pipeline);
        pass.set_vertex_buffer(0, buffer.slice(..));
        for (index, texture) in (0..self.read_text.art_pieces).zip(&skin.textures) {
            pass.set_bind_group(0, &texture.bind_group, &[]);
            pass.draw(index * 6..index * 6 + 6, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pressed_button_is_drawn_only_while_it_is_held() {
        let layout = ReadTextLayout::default();
        let mut frame = ReadTextOverlayFrame {
            slider: [475.0, 181.0, 8.0, 8.0],
            ..ReadTextOverlayFrame::default()
        };
        assert_eq!(read_text_art_rects(&layout, &frame).len(), 7);
        frame.ok_pressed = true;
        assert_eq!(
            read_text_art_rects(&layout, &frame).last(),
            Some(&layout.ok_button)
        );
    }
}
