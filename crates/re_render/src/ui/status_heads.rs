//! The party's heads in the status bar. A scene of their own draws them into a texture the
//! size of the bar's heads strip, which the bar then shows over its art.

#[derive(Debug)]
pub(crate) struct StatusBarHeadsTarget {
    pub(crate) size: [u32; 2],
    views: crate::SceneTarget,
    pub(crate) bind_group: wgpu::BindGroup,
}

#[derive(Debug)]
pub(crate) struct StatusBarHeads {
    pub(crate) scene: crate::SceneRenderPipeline,
    pub(crate) color_format: wgpu::TextureFormat,
    pub(crate) target: Option<StatusBarHeadsTarget>,
    /// The bar shows the heads this frame.
    pub(crate) visible: bool,
    /// Where in the texture each head keeps to; with none given they share all of it.
    pub(crate) cells: Vec<[u32; 4]>,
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
            cells: Vec::new(),
        }
    }

    /// Makes the texture `size` pixels big and points the camera.
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        size: [u32; 2],
    ) {
        let size = size.map(|side| side.max(1));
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
        if !self.cells.is_empty() {
            self.scene
                .encode_models_in_cells(encoder, &target.views, &self.cells);
            return;
        }
        self.scene
            .encode_frame(encoder, &target.views, wgpu::Color::TRANSPARENT, None);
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
    let sample_count = crate::scene_sample_count();
    let multisampled = (sample_count > 1).then(|| {
        texture(
            "ReRedemption status bar heads color",
            sample_count,
            format,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        )
    });
    let depth = texture(
        "ReRedemption status bar heads depth",
        sample_count,
        crate::SCENE_DEPTH_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let resolved_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ReRedemption status bar heads"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let resolved = resolved_texture.create_view(&wgpu::TextureViewDescriptor::default());
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ReRedemption status bar heads bind group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&resolved),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    StatusBarHeadsTarget {
        size,
        views: crate::SceneTarget {
            multisampled,
            resolved,
            depth,
        },
        bind_group,
    }
}
