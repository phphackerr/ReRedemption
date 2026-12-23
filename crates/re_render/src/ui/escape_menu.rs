//! The menu Escape opens during play, drawn over the status bar.

use super::*;

#[derive(Debug, Default)]
pub(crate) struct EscapeMenuGpuSkin {
    pub(crate) layout: UiLayout,
    pub(crate) background: Vec<RolloverGpuTexture>,
    pub(crate) buttons: Vec<[RolloverGpuTexture; 2]>,
}

/// Vertices for the background pieces followed by one quad per highlighted button, and for
/// each of those buttons the index of its image (0 rollover, 1 depressed).
pub(crate) fn build_escape_menu_vertices(
    width: u32,
    height: u32,
    layout: &UiLayout,
    frame: EscapeMenuOverlayFrame,
) -> (Vec<RolloverTextureVertex>, Vec<(usize, usize)>) {
    let width_f = width as f32;
    let height_f = height as f32;
    let mut vertices = Vec::with_capacity((layout.quads.len() + 1) * 6);
    for rect in layout.quads.iter().map(|quad| quad.rect) {
        push_textured_rect_px(
            &mut vertices,
            width_f,
            height_f,
            ui_screen_rect(width_f, height_f, rect),
            [0.0, 0.0, 1.0, 1.0],
        );
    }
    let mut highlighted = Vec::new();
    for (button, rect) in layout.buttons.iter().map(|button| button.rect).enumerate() {
        let image = if frame.pressed_button == Some(button) {
            1
        } else if frame.hovered_button == Some(button) {
            0
        } else {
            continue;
        };
        push_textured_rect_px(
            &mut vertices,
            width_f,
            height_f,
            ui_screen_rect(width_f, height_f, rect),
            [0.0, 0.0, 1.0, 1.0],
        );
        highlighted.push((button, image));
    }
    (vertices, highlighted)
}

impl UiOverlayPipeline {
    pub fn set_escape_menu_skin(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        assets: Option<&EscapeMenuSkinAssets>,
    ) {
        self.escape_menu_skin = assets.and_then(|assets| {
            if assets.background.len() != assets.layout.quads.len()
                || assets.buttons.len() != assets.layout.buttons.len()
            {
                return None;
            }
            let upload = |label: String, asset: &RolloverTextureAsset| {
                upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    &label,
                    asset,
                )
            };
            Some(EscapeMenuGpuSkin {
                layout: assets.layout.clone(),
                background: assets
                    .background
                    .iter()
                    .enumerate()
                    .map(|(index, asset)| {
                        upload(format!("ReRedemption escape menu {index}"), asset)
                    })
                    .collect::<Option<Vec<_>>>()?,
                buttons: assets
                    .buttons
                    .iter()
                    .enumerate()
                    .map(|(button, images)| {
                        Some([
                            upload(
                                format!("ReRedemption escape menu button {button} rollover"),
                                &images[0],
                            )?,
                            upload(
                                format!("ReRedemption escape menu button {button} depressed"),
                                &images[1],
                            )?,
                        ])
                    })
                    .collect::<Option<Vec<_>>>()?,
            })
        });
    }

    pub(crate) fn upload_escape_menu(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        width: u32,
        height: u32,
        frame: Option<EscapeMenuOverlayFrame>,
    ) {
        let (vertices, highlighted) = match (frame, self.escape_menu_skin.as_ref()) {
            (Some(frame), Some(skin)) => {
                build_escape_menu_vertices(width.max(1), height.max(1), &skin.layout, frame)
            }
            _ => (Vec::new(), Vec::new()),
        };
        self.escape_menu_highlighted = highlighted;
        self.escape_menu_vertex_count = vertices.len() as u32;
        if vertices.is_empty() {
            return;
        }
        if vertices.len() > self.escape_menu_vertex_capacity {
            let capacity = vertices.len().next_power_of_two();
            self.escape_menu_vertex_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ReRedemption escape menu vertices"),
                size: (capacity * std::mem::size_of::<RolloverTextureVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.escape_menu_vertex_capacity = capacity;
        }
        if let Some(buffer) = &self.escape_menu_vertex_buffer {
            queue.write_buffer(buffer, 0, bytemuck::cast_slice(&vertices));
        }
    }

    pub(crate) fn draw_escape_menu<'pass>(&'pass self, pass: &mut wgpu::RenderPass<'pass>) {
        let (Some(buffer), Some(skin)) = (
            self.escape_menu_vertex_buffer.as_ref(),
            self.escape_menu_skin.as_ref(),
        ) else {
            return;
        };
        if self.escape_menu_vertex_count == 0 {
            return;
        }
        pass.set_pipeline(&self.rollover_texture_pipeline);
        pass.set_vertex_buffer(0, buffer.slice(..));
        let mut vertex_offset = 0u32;
        for texture in &skin.background {
            pass.set_bind_group(0, &texture.bind_group, &[]);
            pass.draw(vertex_offset..vertex_offset + 6, 0..1);
            vertex_offset += 6;
        }
        for &(button, image) in &self.escape_menu_highlighted {
            if let Some(texture) = skin
                .buttons
                .get(button)
                .and_then(|images| images.get(image))
            {
                pass.set_bind_group(0, &texture.bind_group, &[]);
                pass.draw(vertex_offset..vertex_offset + 6, 0..1);
            }
            vertex_offset += 6;
        }
    }
}
