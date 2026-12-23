use super::{RenderBackendError, SurfaceFrameStatus, SurfaceRenderer};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum VideoFilter {
    Linear,
    Enhanced,
    Fsr,
    FsrDenoise,
    /// Lanczos3 has already run on the decoder thread.
    #[default]
    CpuLanczos,
}

pub struct VideoTexture {
    denoise: Option<(VideoPass, wgpu::TextureView)>,
    fsr_size: Option<[u32; 2]>,
    image: wgpu::Texture,
    intermediate: Option<(VideoPass, wgpu::TextureView)>,
    present: VideoPass,
}

struct VideoPass {
    pipeline: wgpu::RenderPipeline,
    bindings: wgpu::BindGroup,
}

impl VideoTexture {
    pub fn new(
        device: &wgpu::Device,
        target: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        Self::with_filter(
            device,
            target,
            width,
            height,
            VideoFilter::Enhanced,
            [width, height],
        )
    }

    pub fn with_filter(
        device: &wgpu::Device,
        target: wgpu::TextureFormat,
        width: u32,
        height: u32,
        filter: VideoFilter,
        output: [u32; 2],
    ) -> Self {
        let fsr_size =
            matches!(filter, VideoFilter::Fsr | VideoFilter::FsrDenoise).then_some(output);
        let passthrough = matches!(filter, VideoFilter::Linear | VideoFilter::CpuLanczos);
        let image = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Bink RGBA"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if passthrough && target.is_srgb() {
                wgpu::TextureFormat::Rgba8UnormSrgb
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            },
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Bink presentation"),
            source: wgpu::ShaderSource::Wgsl(if fsr_size.is_some() {
                concat!(include_str!("video.wgsl"), "\n", include_str!("fsr1.wgsl")).into()
            } else {
                include_str!("video.wgsl").into()
            }),
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let make_pass = |entry: &str,
                         target: wgpu::TextureFormat,
                         input: &wgpu::TextureView,
                         filtered: bool| {
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Bink presentation"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(target.into())],
                }),
                multiview_mask: None,
                cache: None,
            });
            let entries = [
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(input),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ];
            let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Bink frame"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: if filtered { &entries } else { &entries[..1] },
            });
            VideoPass { pipeline, bindings }
        };
        let source = image.create_view(&Default::default());
        let denoise = (filter == VideoFilter::FsrDenoise).then(|| {
            let format = wgpu::TextureFormat::Rgba16Float;
            (
                make_pass("denoise", format, &source, false),
                Self::intermediate(device, [width, height], format),
            )
        });
        let input = denoise.as_ref().map_or(&source, |(_, view)| view);
        let intermediate = (!passthrough).then(|| {
            let (entry, size, format) = match fsr_size {
                Some(size) => ("easu", size, wgpu::TextureFormat::Rgba16Float),
                None => ("restore", [width, height], wgpu::TextureFormat::Rgba8Unorm),
            };
            (
                make_pass(entry, format, input, false),
                Self::intermediate(device, size, format),
            )
        });
        let present = match &intermediate {
            Some((_, view)) if fsr_size.is_some() => make_pass(
                if target.is_srgb() {
                    "rcas_srgb"
                } else {
                    "rcas"
                },
                target,
                view,
                false,
            ),
            Some((_, view)) => make_pass(
                if target.is_srgb() {
                    "enhanced_srgb"
                } else {
                    "enhanced"
                },
                target,
                view,
                true,
            ),
            None => make_pass("linear", target, &source, true),
        };
        Self {
            image,
            fsr_size,
            denoise,
            intermediate,
            present,
        }
    }

    fn intermediate(
        device: &wgpu::Device,
        [width, height]: [u32; 2],
        format: wgpu::TextureFormat,
    ) -> wgpu::TextureView {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("Bink intermediate"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
    }

    // RCAS reads individual output pixels. Rebind only the EASU target on resize.
    fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        if let Some(old) = &mut self.fsr_size
            && *old != size
            && let Some((_, view)) = &mut self.intermediate
        {
            *view = Self::intermediate(device, size, wgpu::TextureFormat::Rgba16Float);
            self.present.bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Bink RCAS input"),
                layout: &self.present.pipeline.get_bind_group_layout(0),
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                }],
            });
            *old = size;
        }
    }

    pub fn source_size(&self) -> [u32; 2] {
        [self.image.width(), self.image.height()]
    }

    pub fn upload(&self, queue: &crate::FrameQueue, rgba: &[u8]) {
        queue.write_texture(
            self.image.as_image_copy(),
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.image.width() * 4),
                rows_per_image: None,
            },
            self.image.size(),
        );
    }
    fn encode(&self, encoder: &mut wgpu::CommandEncoder, output: &wgpu::TextureView) {
        if let Some((pass, view)) = &self.denoise {
            pass.draw(encoder, view);
        }
        if let Some((pass, view)) = &self.intermediate {
            pass.draw(encoder, view);
        }
        self.present.draw(encoder, output);
    }
}

impl VideoPass {
    fn draw(&self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Bink"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bindings, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl SurfaceRenderer {
    pub fn render_video(
        &mut self,
        video: &mut VideoTexture,
    ) -> Result<SurfaceFrameStatus, RenderBackendError> {
        video.resize(
            self.device(),
            [self.config().width.max(1), self.config().height.max(1)],
        );
        self.render_frame(|encoder, view| video.encode(encoder, view))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{HeadlessRenderer, OffscreenRenderConfig};

    fn render(
        renderer: &HeadlessRenderer,
        src: &[u8],
        size: [u32; 2],
        scale: u32,
        srgb: bool,
        filter: VideoFilter,
    ) -> Vec<u8> {
        let device = renderer.device();
        let queue = renderer.queue();
        let [width, height] = size.map(|n| n * scale);
        let format = if srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        // Start at the video's own size and exercise the same resize path as the window.
        let mut video = VideoTexture::with_filter(device, format, size[0], size[1], filter, size);
        video.resize(device, [width, height]);
        video.upload(queue, src);
        let output = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Bink test output"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let stride = super::super::padded_rgba_bytes_per_row(width);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(stride) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        video.encode(&mut encoder, &output.create_view(&Default::default()));
        encoder.copy_texture_to_buffer(
            output.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(height),
                },
            },
            output.size(),
        );
        queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let data = slice.get_mapped_range().unwrap();
        data.chunks_exact(stride as usize)
            .flat_map(|row| row[..width as usize * 4].iter().copied())
            .collect()
    }

    #[test]
    fn bink_filter_softens_small_seams_preserves_edges_and_gray_levels() {
        let renderer =
            pollster::block_on(HeadlessRenderer::new(OffscreenRenderConfig::default())).unwrap();
        let src: Vec<u8> = (0..32 * 8)
            .flat_map(|i| {
                let c = [0, 64, 72, 255][(i % 32) / 8];
                [c, c, c, 255]
            })
            .collect();
        for srgb in [false, true] {
            let out = render(&renderer, &src, [32, 8], 1, srgb, VideoFilter::Enhanced);
            let sample = |x: usize| out[(4 * 32 + x) * 4];
            assert_eq!(sample(0), 0);
            assert_eq!(sample(31), 255);
            assert!(sample(12).abs_diff(64) <= 1);
            assert!(sample(16).abs_diff(sample(15)) < 8);
            assert!(sample(24).abs_diff(sample(23)) >= 181);
            let scaled = render(&renderer, &src, [32, 8], 2, srgb, VideoFilter::Enhanced);
            assert_eq!(scaled.len(), 64 * 16 * 4);
            for row in scaled.chunks_exact(64 * 4) {
                assert_eq!(row[0], 0);
                assert_eq!(row[63 * 4], 255);
                assert!(row[24 * 4].abs_diff(64) <= 1);
                assert!(row[47 * 4] < row[48 * 4]);
            }
            let plain = render(&renderer, &src, [32, 8], 1, srgb, VideoFilter::Linear);
            assert!(plain.iter().zip(&src).all(|(a, b)| a.abs_diff(*b) <= 1));
        }
    }

    #[test]
    fn video_output_preserves_gray_levels_after_resize() {
        let renderer =
            pollster::block_on(HeadlessRenderer::new(OffscreenRenderConfig::default())).unwrap();
        let src: Vec<u8> = (0..32 * 12)
            .flat_map(|i| {
                let v = [0, 32, 128, 255][(i % 32) / 8];
                [v, v, v, 255]
            })
            .collect();
        for srgb in [false, true] {
            for filter in [
                VideoFilter::Fsr,
                VideoFilter::FsrDenoise,
                VideoFilter::CpuLanczos,
            ] {
                let out = render(&renderer, &src, [32, 12], 3, srgb, filter);
                for row in out.chunks_exact(96 * 4) {
                    for (x, expected) in [(0, 0), (36, 32), (60, 128), (95, 255)] {
                        assert!(row[4 * x].abs_diff(expected) <= 1);
                    }
                }
            }
        }
    }
}
