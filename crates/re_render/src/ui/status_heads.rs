//! The party's heads in the status bar. A scene of their own draws them into a texture the
//! size of the bar's heads strip, which the bar then shows over its art.

use super::*;

#[derive(Debug)]
pub(crate) struct StatusBarHeadsTarget {
    pub(crate) size: [u32; 2],
    multisampled: wgpu::TextureView,
    depth: wgpu::TextureView,
    resolved: wgpu::TextureView,
    pub(crate) bind_group: wgpu::BindGroup,
}

#[derive(Debug)]
pub(crate) struct StatusBarHeads {
    pub(crate) scene: crate::SceneRenderPipeline,
    pub(crate) color_format: wgpu::TextureFormat,
    pub(crate) target: Option<StatusBarHeadsTarget>,
    /// The bar shows the heads this frame.
    pub(crate) visible: bool,
}

impl StatusBarHeads {
    pub(crate) fn new(
        scene: crate::SceneRenderPipeline,
        color_format: wgpu::TextureFormat,
    ) -> Self {
        Self {
            scene,
            color_format,
            target: None,
            visible: false,
        }
    }

    /// Sizes the texture to the strip on a `width` x `height` screen and points the camera.
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        width: u32,
        height: u32,
    ) {
        let rect = status_bar_heads_screen_rect(width, height);
        let size = [rect[2].max(1.0) as u32, rect[3].max(1.0) as u32];
        if self.target.as_ref().map(|target| target.size) != Some(size) {
            self.target = Some(create_status_bar_heads_target(
                device,
                layout,
                sampler,
                self.color_format,
                size,
            ));
        }
        self.scene.update_view_matrix(
            queue,
            re_scene::status_bar_heads_view_projection(size[0] as f32 / size[1] as f32),
        );
    }

    /// Draws the heads into the texture.
    pub(crate) fn encode(&self, encoder: &mut wgpu::CommandEncoder) {
        let Some(target) = self.target.as_ref().filter(|_| self.visible) else {
            return;
        };
        self.scene.encode_render_pass(
            encoder,
            &target.multisampled,
            Some(&target.depth),
            wgpu::Color::TRANSPARENT,
            None,
        );
        let _resolve = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ReRedemption status bar heads resolve"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.multisampled,
                resolve_target: Some(&target.resolved),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Discard,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }

    /// The texture's bindings, once the heads have been drawn into it this frame.
    pub(crate) fn bind_group(&self) -> Option<&wgpu::BindGroup> {
        self.target
            .as_ref()
            .filter(|_| self.visible)
            .map(|target| &target.bind_group)
    }
}

fn create_status_bar_heads_target(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    format: wgpu::TextureFormat,
    size: [u32; 2],
) -> StatusBarHeadsTarget {
    let extent = wgpu::Extent3d {
        width: size[0],
        height: size[1],
        depth_or_array_layers: 1,
    };
    let texture = |label: &str, sample_count: u32, format: wgpu::TextureFormat, usage| {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent,
                mip_level_count: 1,
                sample_count,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default())
    };
    let multisampled = texture(
        "ReRedemption status bar heads color",
        crate::SCENE_SAMPLE_COUNT,
        format,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let depth = texture(
        "ReRedemption status bar heads depth",
        crate::SCENE_SAMPLE_COUNT,
        crate::SCENE_DEPTH_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    // The scene keeps its colours as they are shown, like the bar's art, so the bar reads them
    // the way it reads its art.
    let shown_format = format.add_srgb_suffix();
    let resolved_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ReRedemption status bar heads"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[shown_format],
    });
    let resolved = resolved_texture.create_view(&wgpu::TextureViewDescriptor::default());
    let shown = resolved_texture.create_view(&wgpu::TextureViewDescriptor {
        format: Some(shown_format),
        ..Default::default()
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ReRedemption status bar heads bind group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&shown),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    StatusBarHeadsTarget {
        size,
        multisampled,
        depth,
        resolved,
        bind_group,
    }
}
