//! Panels of pictures and texts laid over everything else in the UI.

use super::*;

#[derive(Debug, Default)]
pub(crate) struct PanelsPass {
    textures: std::collections::BTreeMap<String, (RolloverGpuTexture, [u32; 2])>,
    buffer: Option<(wgpu::Buffer, usize)>,
    /// For each panel the pictures it draws, and where its texts start and end among the UI's
    /// glyph vertices.
    panels: Vec<(Vec<String>, std::ops::Range<u32>)>,
}

impl PanelsPass {
    /// Where the panels' texts start among the UI's glyph vertices.
    pub(crate) fn text_start(&self) -> Option<u32> {
        self.panels.first().map(|(_, texts)| texts.start)
    }

    pub(crate) fn drawn(&self) -> bool {
        !self.panels.is_empty()
    }
}

impl UiOverlayPipeline {
    /// Gives the panels their pictures by material name.
    pub fn set_panel_textures(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        assets: &std::collections::BTreeMap<String, RolloverTextureAsset>,
    ) {
        self.panels.textures = assets
            .iter()
            .filter_map(|(name, asset)| {
                let texture = upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    &format!("ReRedemption panel {name}"),
                    asset,
                )?;
                Some((
                    name.to_ascii_lowercase(),
                    (texture, [asset.width, asset.height]),
                ))
            })
            .collect();
    }

    /// Prepares the panels' art and adds their texts to the end of `vertices`.
    pub(crate) fn update_panels(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        width: f32,
        height: f32,
        frames: &[UiPanelFrame],
        vertices: &mut Vec<ConsoleOverlayVertex>,
    ) {
        let pass = &mut self.panels;
        pass.panels.clear();
        let mut art = Vec::new();
        for frame in frames {
            let start = vertices.len() as u32;
            let mut names = Vec::new();
            for (material, rect) in &frame.art {
                let name = material.to_ascii_lowercase();
                let screen = ui_screen_rect(width, height, *rect);
                if let Some((_, size)) = pass.textures.get(&name) {
                    let uv = ui_layout_quad_uv(*rect, *size);
                    push_textured_rect_px(&mut art, width, height, screen, uv);
                    names.push(name);
                }
            }
            for (rect, lines) in &frame.texts {
                if let Some(font) = self.status_bar_font.as_ref() {
                    push_status_bar_message_vertices(
                        vertices, width, height, *rect, lines, font, 1.0,
                    );
                }
            }
            pass.panels.push((names, start..vertices.len() as u32));
        }
        if art.is_empty() {
            return;
        }
        if pass
            .buffer
            .as_ref()
            .is_none_or(|(_, room)| *room < art.len())
        {
            let room = art.len().next_power_of_two();
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ReRedemption panel vertices"),
                size: (room * std::mem::size_of::<RolloverTextureVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            pass.buffer = Some((buffer, room));
        }
        if let Some((buffer, _)) = &pass.buffer {
            queue.write_buffer(buffer, 0, bytemuck::cast_slice(&art));
        }
    }

    pub(crate) fn draw_panels<'pass>(&'pass self, pass: &mut wgpu::RenderPass<'pass>) {
        let mut piece = 0;
        for (names, texts) in &self.panels.panels {
            if let Some((buffer, _)) = &self.panels.buffer
                && !names.is_empty()
            {
                pass.set_pipeline(&self.rollover_texture_pipeline);
                pass.set_vertex_buffer(0, buffer.slice(..));
                for name in names {
                    if let Some((texture, _)) = self.panels.textures.get(name) {
                        pass.set_bind_group(0, &texture.bind_group, &[]);
                        pass.draw(piece * 6..piece * 6 + 6, 0..1);
                    }
                    piece += 1;
                }
            }
            self.draw_glyph_vertices(pass, texts.clone());
        }
    }
}
