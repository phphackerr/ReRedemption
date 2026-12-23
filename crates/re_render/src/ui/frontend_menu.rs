//! Main menu drawing from the same NUI layouts used for input.

use super::*;

pub(crate) type FrontendMenuGpuSkin = FrontendMenuSkinAssets<RolloverGpuTexture>;

pub(crate) fn build_frontend_menu_vertices(
    width: u32,
    height: u32,
    frame: &FrontendMenuOverlayFrame,
    skin: &FrontendMenuGpuSkin,
    bindings: &mut Vec<wgpu::BindGroup>,
) -> Vec<RolloverTextureVertex> {
    let layout = skin.layout(frame.page);
    let mut vertices = Vec::with_capacity((layout.quads.len() + layout.buttons.len()) * 6);
    let (w, h) = (width as f32, height as f32);
    let mut draw = |rect, texture: &RolloverGpuTexture| {
        let size = [texture._texture.width(), texture._texture.height()];
        push_textured_rect_px(
            &mut vertices,
            w,
            h,
            ui_screen_rect(w, h, rect),
            ui_layout_quad_uv(rect, size),
        );
        bindings.push(texture.bind_group.clone());
    };
    for quad in &layout.quads {
        if let Some(texture) = skin.materials.get(&quad.material) {
            draw(quad.rect, texture);
        }
    }
    for (index, button) in layout.buttons.iter().enumerate() {
        let get = |name: &str| skin.materials.get(name);
        if let Some(texture) = frame
            .button_material(index, button)
            .and_then(get)
            .or_else(|| button.bitmap.as_deref().and_then(get))
        {
            draw(button.rect, texture);
        }
    }
    for control in &frame.controls {
        if let MenuControl::Image(rect, name) = control
            && let Some(texture) = skin.materials.get(name)
        {
            draw(*rect, texture);
        }
    }
    vertices
}

impl UiOverlayPipeline {
    pub fn set_frontend_menu_skin(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        assets: Option<&FrontendMenuSkinAssets>,
    ) {
        self.frontend_menu_skin = assets.map(|assets| FrontendMenuGpuSkin {
            pages: assets.pages.clone(),
            materials: assets
                .materials
                .iter()
                .filter_map(|(name, asset)| {
                    let texture = upload_rollover_texture(
                        device,
                        queue,
                        &self.rollover_texture_bind_group_layout,
                        &self.rollover_sampler,
                        name,
                        asset,
                    )?;
                    Some((name.clone(), texture))
                })
                .collect(),
        });
    }
}
