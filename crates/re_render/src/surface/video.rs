use super::{RenderBackendError, SurfaceFrameStatus, SurfaceRenderer};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum VideoFilter {
    Linear,
    Enhanced,
    Fsr,
    FsrDenoise,
    /// Lanczos over three pixels to each side.
    #[default]
    Lanczos,
}

pub struct VideoTexture {
    denoise: Option<(VideoPass, wgpu::TextureView)>,
    /// The output's size, for filters that prepare a picture made to it.
    fitted: Option<[u32; 2]>,
    filter: VideoFilter,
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
        let is_fsr = matches!(filter, VideoFilter::Fsr | VideoFilter::FsrDenoise);
        let fitted = (is_fsr || filter == VideoFilter::Lanczos).then_some(output);
        let passthrough = filter == VideoFilter::Linear;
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
            source: wgpu::ShaderSource::Wgsl(if is_fsr {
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
            let entry = match filter {
                _ if is_fsr => "easu",
                VideoFilter::Lanczos => "lanczos_across",
                _ => "restore",
            };
            let (size, format) = Self::prepared(filter, [width, height], output);
            (
                make_pass(entry, format, input, false),
                Self::intermediate(device, size, format),
            )
        });
        let present = match &intermediate {
            Some((_, view)) if fitted.is_some() => make_pass(
                match (is_fsr, target.is_srgb()) {
                    (true, true) => "rcas_srgb",
                    (true, false) => "rcas",
                    (false, true) => "lanczos_down_srgb",
                    (false, false) => "lanczos_down",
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
            fitted,
            filter,
            denoise,
            intermediate,
            present,
        }
    }

    /// The size and format of the picture prepared from a video of size `source`.
    fn prepared(
        filter: VideoFilter,
        source: [u32; 2],
        output: [u32; 2],
    ) -> ([u32; 2], wgpu::TextureFormat) {
        match filter {
            VideoFilter::Fsr | VideoFilter::FsrDenoise => {
                (output, wgpu::TextureFormat::Rgba16Float)
            }
            // As wide as the output, but still as high as the video.
            VideoFilter::Lanczos => ([output[0], source[1]], wgpu::TextureFormat::Rgba8Unorm),
            VideoFilter::Linear | VideoFilter::Enhanced => {
                (source, wgpu::TextureFormat::Rgba8Unorm)
            }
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

    // The last pass reads individual pixels, so the picture it reads must fit the output.
    fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        let source = self.source_size();
        if let Some(old) = &mut self.fitted
            && *old != size
            && let Some((_, view)) = &mut self.intermediate
        {
            let (fitted, format) = Self::prepared(self.filter, source, size);
            *view = Self::intermediate(device, fitted, format);
            self.present.bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Bink fitted input"),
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
                VideoFilter::Lanczos,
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

    /// One line of samples made longer, as the filter is defined.
    fn longer(line: &[u8], len: usize) -> Vec<u8> {
        let weight = |x: f64| {
            let sinc = |x: f64| {
                let x = x * std::f64::consts::PI;
                if x == 0. { 1. } else { x.sin() / x }
            };
            if x.abs() < 3. {
                sinc(x) * sinc(x / 3.)
            } else {
                0.
            }
        };
        (0..len)
            .map(|to| {
                let center = (to as f64 + 0.5) * line.len() as f64 / len as f64;
                let (mut sum, mut all) = (0., 0.);
                for (from, sample) in line.iter().enumerate() {
                    let weight = weight(from as f64 + 0.5 - center);
                    sum += f64::from(*sample) * weight;
                    all += weight;
                }
                (sum / all).round() as u8
            })
            .collect()
    }

    #[test]
    fn lanczos_is_the_filter_it_is_named_after() {
        let renderer =
            pollster::block_on(HeadlessRenderer::new(OffscreenRenderConfig::default())).unwrap();
        let [width, height] = [24_usize, 16];
        let gray: Vec<u8> = (0..width * height)
            .map(|i| (i * i * 37 % 251) as u8)
            .collect();
        let src: Vec<u8> = gray.iter().flat_map(|c| [*c, *c, *c, 255]).collect();
        for scale in [2_usize, 3] {
            let across: Vec<Vec<u8>> = gray
                .chunks_exact(width)
                .map(|row| longer(row, width * scale))
                .collect();
            let size = [width as u32, height as u32];
            let out = render(
                &renderer,
                &src,
                size,
                scale as u32,
                false,
                VideoFilter::Lanczos,
            );
            for x in 0..width * scale {
                let column: Vec<u8> = across.iter().map(|row| row[x]).collect();
                for (y, expected) in longer(&column, height * scale).into_iter().enumerate() {
                    let drawn = out[(y * width * scale + x) * 4];
                    // Each pass rounds.
                    assert!(drawn.abs_diff(expected) <= 2, "{x} {y}: {drawn} {expected}");
                }
            }
        }
    }
}
