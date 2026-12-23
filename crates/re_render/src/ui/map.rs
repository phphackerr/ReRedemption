//! Chronicle map drawing.

use super::*;

pub(crate) fn build_map_skin_vertices(
    width: u32,
    height: u32,
    frame: &MapOverlayFrame,
) -> (Vec<RolloverTextureVertex>, Vec<String>) {
    let width = width.max(1) as f32;
    let height = height.max(1) as f32;
    let mut vertices = Vec::with_capacity(
        (frame.plan.backgrounds.len()
            + frame.plan.markers.len()
            + usize::from(frame.plan.close_button_rect.is_some()))
            * 6,
    );
    let mut texture_names = Vec::new();

    let mut push = |rect: [i32; 4], texture: &str| {
        push_textured_rect_px(
            &mut vertices,
            width,
            height,
            ui_screen_rect(
                width,
                height,
                [
                    rect[0] as f32,
                    rect[1] as f32,
                    rect[2] as f32,
                    rect[3] as f32,
                ],
            ),
            [0.0, 0.0, 1.0, 1.0],
        );
        texture_names.push(map_texture_key(texture));
    };

    for background in &frame.plan.backgrounds {
        push(
            [
                background.position[0],
                background.position[1],
                background.size[0],
                background.size[1],
            ],
            &background.material,
        );
    }
    for (index, marker) in frame.plan.markers.iter().enumerate() {
        let bitmaps = re_scene::chronicle_map_indicator_bitmaps(marker.style);
        let texture = if frame.hovered == Some(re_scene::ChronicleMapHit::Marker(index)) {
            bitmaps.over
        } else {
            bitmaps.normal
        };
        push(
            [
                marker.position[0],
                marker.position[1],
                marker.size[0],
                marker.size[1],
            ],
            texture,
        );
    }
    if let Some(rect) = frame.plan.close_button_rect {
        let texture = if frame.close_pressed {
            frame
                .plan
                .close_button_depressed_bitmap
                .as_deref()
                .or(frame.plan.close_button_bitmap.as_deref())
        } else {
            frame.plan.close_button_bitmap.as_deref()
        };
        if let Some(texture) = texture {
            push(rect, texture);
        }
    }

    (vertices, texture_names)
}

impl UiOverlayPipeline {
    pub fn set_map_skin(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        assets: Option<&MapSkinAssets>,
    ) {
        self.map_skin = assets.and_then(|assets| {
            let textures = assets
                .textures
                .iter()
                .map(|(name, asset)| {
                    Some((
                        map_texture_key(name),
                        upload_rollover_texture(
                            device,
                            queue,
                            &self.rollover_texture_bind_group_layout,
                            &self.rollover_sampler,
                            &format!("ReRedemption map texture {name}"),
                            asset,
                        )?,
                    ))
                })
                .collect::<Option<Vec<_>>>()?;
            Some(MapGpuSkin { textures })
        });
    }
}
