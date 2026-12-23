use crate::gpu_timer::GpuTimer;
use std::fmt;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Instant;
use winit::dpi::PhysicalSize;
use winit::window::Window;

use crate::scene_pipeline::SCENE_DEPTH_FORMAT;
use crate::{
    ParticleRenderPipeline, RenderSurfaceConfig, SceneDebugCamera, SceneRenderPipeline,
    UiOverlayPipeline,
};

pub const LEGACY_SCENE_COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[derive(Debug)]
pub enum RenderBackendError {
    CreateSurface(wgpu::CreateSurfaceError),
    RequestAdapter(wgpu::RequestAdapterError),
    RequestDevice(wgpu::RequestDeviceError),
    UnsupportedSurface,
    SurfaceValidation,
    Poll(wgpu::PollError),
    BufferMap(wgpu::BufferAsyncError),
    BufferMapChannelClosed,
    MapRange(wgpu::MapRangeError),
}

impl fmt::Display for RenderBackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CreateSurface(error) => write!(f, "failed to create wgpu surface: {error}"),
            Self::RequestAdapter(error) => write!(f, "failed to request wgpu adapter: {error}"),
            Self::RequestDevice(error) => write!(f, "failed to request wgpu device: {error}"),
            Self::UnsupportedSurface => write!(f, "surface is unsupported by the selected adapter"),
            Self::SurfaceValidation => {
                write!(f, "surface texture acquisition hit validation error")
            }
            Self::Poll(error) => write!(f, "failed while waiting for GPU work: {error}"),
            Self::BufferMap(error) => write!(f, "failed to map GPU readback buffer: {error}"),
            Self::MapRange(error) => write!(f, "failed to read mapped GPU buffer: {error}"),
            Self::BufferMapChannelClosed => {
                write!(
                    f,
                    "GPU readback buffer mapping callback did not report a result"
                )
            }
        }
    }
}

impl std::error::Error for RenderBackendError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceFrameStatus {
    Presented,
    PresentedSuboptimal,
    SkippedTimeout,
    SkippedOccluded,
    Reconfigured,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SurfaceFrameTiming {
    pub total_ms: f32,
    pub acquire_ms: f32,
    pub encode_ms: f32,
    pub submit_present_ms: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffscreenRenderConfig {
    pub width: u32,
    pub height: u32,
    pub format: wgpu::TextureFormat,
}

impl Default for OffscreenRenderConfig {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 720,
            format: LEGACY_SCENE_COLOR_FORMAT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffscreenFrameStats {
    pub width: u32,
    pub height: u32,
    pub format: wgpu::TextureFormat,
    pub draw_items: usize,
    pub visible_draw_items: usize,
    pub culled_draw_items: usize,
    pub sky_items: usize,
    pub world_items: usize,
    pub model_items: usize,
    pub fallback_bind_groups: usize,
    pub fallback_base_textures: usize,
    pub fallback_lightmap_textures: usize,
    pub readback_bytes: usize,
    pub color_hash: u64,
    pub non_uniform_pixels: usize,
    /// All the red, green and blue of the picture added up.
    pub brightness: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffscreenParticleFrameStats {
    pub width: u32,
    pub height: u32,
    pub format: wgpu::TextureFormat,
    pub draw_items: usize,
    pub billboards: usize,
    pub batches: usize,
    pub gpu_textures: usize,
    pub fallback_texture_batches: usize,
    pub readback_bytes: usize,
    pub color_hash: u64,
    pub non_uniform_pixels: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffscreenSceneParticleFrameStats {
    pub width: u32,
    pub height: u32,
    pub format: wgpu::TextureFormat,
    pub draw_items: usize,
    pub visible_draw_items: usize,
    pub culled_draw_items: usize,
    pub sky_items: usize,
    pub world_items: usize,
    pub model_items: usize,
    pub particle_draw_items: usize,
    pub particle_billboards: usize,
    pub particle_batches: usize,
    pub particle_gpu_textures: usize,
    pub particle_fallback_texture_batches: usize,
    pub fallback_bind_groups: usize,
    pub fallback_base_textures: usize,
    pub fallback_lightmap_textures: usize,
    pub readback_bytes: usize,
    pub color_hash: u64,
    pub non_uniform_pixels: usize,
}

#[derive(Debug)]
pub struct HeadlessRenderer {
    _instance: wgpu::Instance,
    _adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: crate::FrameQueue,
    config: OffscreenRenderConfig,
}

impl HeadlessRenderer {
    pub async fn new(config: OffscreenRenderConfig) -> Result<Self, RenderBackendError> {
        let instance = new_instance(None);
        let adapter = request_preferred_adapter(&instance, None).await?;
        let (device, queue) = request_default_device(&adapter).await?;

        Ok(Self {
            _instance: instance,
            _adapter: adapter,
            device,
            queue,
            config: OffscreenRenderConfig {
                width: config.width.max(1),
                height: config.height.max(1),
                format: config.format,
            },
        })
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &crate::FrameQueue {
        &self.queue
    }

    pub fn surface_format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    pub fn scene_format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    pub fn render_scene_offscreen(
        &self,
        scene: &mut SceneRenderPipeline,
    ) -> Result<OffscreenFrameStats, RenderBackendError> {
        scene.update_view_for_surface(&self.queue, self.config.width, self.config.height);
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ReRedemption offscreen scene target"),
            size: wgpu::Extent3d {
                width: self.config.width,
                height: self.config.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let views = SceneColorViews {
            multisampled: create_multisampled_scene_view(
                &self.device,
                self.config.format,
                self.config.width,
                self.config.height,
            ),
            resolved: target.create_view(&wgpu::TextureViewDescriptor::default()),
        };
        let view = &views.multisampled;
        let depth_view =
            create_scene_depth_view(&self.device, self.config.width, self.config.height);
        let bytes_per_row = padded_rgba_bytes_per_row(self.config.width);
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ReRedemption offscreen scene readback"),
            size: u64::from(bytes_per_row) * u64::from(self.config.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ReRedemption offscreen scene frame"),
            });
        scene.encode_render_pass(
            &mut encoder,
            view,
            Some(&depth_view),
            scene.clear_color(),
            None,
        );
        scene.encode_screen_effect_pass(&mut encoder, view);
        views.encode_resolve_pass(&mut encoder);
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(self.config.height),
                },
            },
            wgpu::Extent3d {
                width: self.config.width,
                height: self.config.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));
        let readback_stats = read_offscreen_rgba(
            &self.device,
            &readback,
            self.config.width,
            self.config.height,
            bytes_per_row,
        )?;
        let stats = scene.stats();

        Ok(OffscreenFrameStats {
            width: self.config.width,
            height: self.config.height,
            format: self.config.format,
            draw_items: stats.draw_items,
            visible_draw_items: stats.visible_draw_items,
            culled_draw_items: stats.culled_draw_items,
            sky_items: stats.sky_items,
            world_items: stats.world_items,
            model_items: stats.model_items,
            fallback_bind_groups: stats.fallback_bind_groups,
            fallback_base_textures: stats.fallback_base_textures,
            fallback_lightmap_textures: stats.fallback_lightmap_textures,
            readback_bytes: readback_stats.byte_len,
            color_hash: readback_stats.color_hash,
            non_uniform_pixels: readback_stats.non_uniform_pixels,
            brightness: readback_stats.brightness,
        })
    }

    pub fn render_particles_offscreen(
        &self,
        particles: &mut ParticleRenderPipeline,
    ) -> Result<OffscreenParticleFrameStats, RenderBackendError> {
        particles.update_view_for_surface(&self.queue, self.config.width, self.config.height);
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ReRedemption offscreen particle target"),
            size: wgpu::Extent3d {
                width: self.config.width,
                height: self.config.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let views = SceneColorViews {
            multisampled: create_multisampled_scene_view(
                &self.device,
                self.config.format,
                self.config.width,
                self.config.height,
            ),
            resolved: target.create_view(&wgpu::TextureViewDescriptor::default()),
        };
        let view = &views.multisampled;
        let depth_view =
            create_scene_depth_view(&self.device, self.config.width, self.config.height);
        let bytes_per_row = padded_rgba_bytes_per_row(self.config.width);
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ReRedemption offscreen particle readback"),
            size: u64::from(bytes_per_row) * u64::from(self.config.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ReRedemption offscreen particle frame"),
            });
        particles.encode_render_pass(
            &mut encoder,
            view,
            Some(&depth_view),
            wgpu::Color {
                r: 0.015,
                g: 0.013,
                b: 0.017,
                a: 1.0,
            },
        );
        views.encode_resolve_pass(&mut encoder);
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(self.config.height),
                },
            },
            wgpu::Extent3d {
                width: self.config.width,
                height: self.config.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));
        let readback_stats = read_offscreen_rgba(
            &self.device,
            &readback,
            self.config.width,
            self.config.height,
            bytes_per_row,
        )?;
        let stats = particles.stats();

        Ok(OffscreenParticleFrameStats {
            width: self.config.width,
            height: self.config.height,
            format: self.config.format,
            draw_items: stats.draw_items,
            billboards: stats.billboards,
            batches: stats.batches,
            gpu_textures: stats.gpu_textures,
            fallback_texture_batches: stats.fallback_texture_batches,
            readback_bytes: readback_stats.byte_len,
            color_hash: readback_stats.color_hash,
            non_uniform_pixels: readback_stats.non_uniform_pixels,
        })
    }

    pub fn render_scene_with_particles_offscreen(
        &self,
        scene: &mut SceneRenderPipeline,
        particles: &mut ParticleRenderPipeline,
        camera: &SceneDebugCamera,
    ) -> Result<OffscreenSceneParticleFrameStats, RenderBackendError> {
        let view_proj = camera.view_projection_matrix(self.config.width, self.config.height);
        scene.update_camera_view(&self.queue, camera, self.config.width, self.config.height);
        let (camera_right, camera_up) = camera.billboard_axes();
        particles.update_view_matrix(
            &self.queue,
            view_proj,
            camera_right,
            camera_up,
            camera.eye_position(),
        );
        particles.update_mirror_view(
            &self.queue,
            scene.mirror_view(),
            camera_right,
            camera_up,
            camera.eye_position(),
        );

        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ReRedemption offscreen scene particle target"),
            size: wgpu::Extent3d {
                width: self.config.width,
                height: self.config.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let views = SceneColorViews {
            multisampled: create_multisampled_scene_view(
                &self.device,
                self.config.format,
                self.config.width,
                self.config.height,
            ),
            resolved: target.create_view(&wgpu::TextureViewDescriptor::default()),
        };
        let view = &views.multisampled;
        let depth_view =
            create_scene_depth_view(&self.device, self.config.width, self.config.height);
        let bytes_per_row = padded_rgba_bytes_per_row(self.config.width);
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ReRedemption offscreen scene particle readback"),
            size: u64::from(bytes_per_row) * u64::from(self.config.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ReRedemption offscreen scene particle frame"),
            });
        scene.encode_render_pass(
            &mut encoder,
            view,
            Some(&depth_view),
            scene.clear_color(),
            Some(particles),
        );
        particles.encode_overlay_pass(&mut encoder, view, Some(&depth_view));
        scene.encode_screen_effect_pass(&mut encoder, view);
        views.encode_resolve_pass(&mut encoder);
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(self.config.height),
                },
            },
            wgpu::Extent3d {
                width: self.config.width,
                height: self.config.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));
        let readback_stats = read_offscreen_rgba(
            &self.device,
            &readback,
            self.config.width,
            self.config.height,
            bytes_per_row,
        )?;
        let scene_stats = scene.stats();
        let particle_stats = particles.stats();

        Ok(OffscreenSceneParticleFrameStats {
            width: self.config.width,
            height: self.config.height,
            format: self.config.format,
            draw_items: scene_stats.draw_items,
            visible_draw_items: scene_stats.visible_draw_items,
            culled_draw_items: scene_stats.culled_draw_items,
            sky_items: scene_stats.sky_items,
            world_items: scene_stats.world_items,
            model_items: scene_stats.model_items,
            particle_draw_items: particle_stats.draw_items,
            particle_billboards: particle_stats.billboards,
            particle_batches: particle_stats.batches,
            particle_gpu_textures: particle_stats.gpu_textures,
            particle_fallback_texture_batches: particle_stats.fallback_texture_batches,
            fallback_bind_groups: scene_stats.fallback_bind_groups,
            fallback_base_textures: scene_stats.fallback_base_textures,
            fallback_lightmap_textures: scene_stats.fallback_lightmap_textures,
            readback_bytes: readback_stats.byte_len,
            color_hash: readback_stats.color_hash,
            non_uniform_pixels: readback_stats.non_uniform_pixels,
        })
    }
}

#[derive(Debug)]
pub struct SurfaceRenderer {
    instance: wgpu::Instance,
    /// None while the window has nothing to draw on.
    surface: Option<wgpu::Surface<'static>>,
    _adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: crate::FrameQueue,
    config: wgpu::SurfaceConfiguration,
    scene_depth: Option<SurfaceDepthTarget>,
    scene_color: Option<SurfaceSceneColorTarget>,
    scene_present_pipeline: wgpu::RenderPipeline,
    scene_present_bind_group_layout: wgpu::BindGroupLayout,
    /// The display gamma ramp's exponent, applied when the scene is presented.
    scene_present_gamma: wgpu::Buffer,
    /// How the gamma setting maps the presented scene.
    display_gamma_ramp: crate::GammaRamp,
    last_frame_timing: SurfaceFrameTiming,
    /// There while the card's work is measured.
    gpu_timer: Option<GpuTimer>,
}

#[derive(Debug)]
struct SurfaceDepthTarget {
    width: u32,
    height: u32,
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
}

#[derive(Debug)]
struct SurfaceSceneColorTarget {
    width: u32,
    height: u32,
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    /// The multisampled scene the passes draw into, resolved into `view`.
    multisampled_view: wgpu::TextureView,
    present_bind_group: wgpu::BindGroup,
}

impl SurfaceRenderer {
    pub async fn new(
        window: Arc<Window>,
        config: RenderSurfaceConfig,
    ) -> Result<Self, RenderBackendError> {
        let (instance, surface, adapter) = match open_surface(&window, config.backend).await {
            Err(error) if config.backend.is_some() => {
                let backend = config.backend;
                tracing::error!(?backend, %error, "cannot draw through this backend, trying the others");
                open_surface(&window, None).await?
            }
            opened => opened?,
        };
        let (device, queue) = request_default_device(&adapter).await?;

        let surface_config = choose_surface_config(&surface, &adapter, config)?;
        surface.configure(&device, &surface_config);
        let scene_present_bind_group_layout = create_scene_present_bind_group_layout(&device);
        let scene_present_gamma = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ReRedemption scene present gamma"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let scene_present_pipeline = create_scene_present_pipeline(
            &device,
            &scene_present_bind_group_layout,
            surface_config.format,
        );

        Ok(Self {
            instance,
            surface: Some(surface),
            _adapter: adapter,
            device,
            queue,
            config: surface_config,
            scene_depth: None,
            scene_color: None,
            scene_present_pipeline,
            scene_present_bind_group_layout,
            scene_present_gamma,
            display_gamma_ramp: crate::GammaRamp::default(),
            last_frame_timing: SurfaceFrameTiming::default(),
            gpu_timer: None,
        })
    }

    pub fn config(&self) -> &wgpu::SurfaceConfiguration {
        &self.config
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &crate::FrameQueue {
        &self.queue
    }

    pub fn surface_format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    pub fn scene_format(&self) -> wgpu::TextureFormat {
        LEGACY_SCENE_COLOR_FORMAT
    }

    pub fn adapter_info(&self) -> wgpu::AdapterInfo {
        self._adapter.get_info()
    }

    pub fn backend_state(&self) -> crate::RenderBackendState {
        crate::RenderBackendState::SurfaceReady
    }

    pub fn last_frame_timing(&self) -> SurfaceFrameTiming {
        self.last_frame_timing
    }

    /// Begins or ends measuring how long the graphics card works on the frames.
    pub fn measure_gpu(&mut self, on: bool) {
        self.gpu_timer = on
            .then(|| GpuTimer::new(&self.device, &self.queue))
            .flatten();
    }

    /// The milliseconds the card has worked on a frame on average since this was last asked.
    /// `None` when it is not measured or the card cannot tell.
    pub fn take_average_gpu_ms(&mut self) -> Option<f32> {
        self.gpu_timer.as_mut()?.take_average_ms()
    }

    /// The memory taken from the graphics card, where the backend keeps count.
    pub fn reserved_video_memory(&self) -> Option<u64> {
        let report = self.device.generate_allocator_report()?;
        Some(report.total_reserved_bytes)
    }

    /// How the gamma setting maps the presented scene.
    pub fn display_gamma_ramp(&self) -> crate::GammaRamp {
        self.display_gamma_ramp
    }

    pub fn set_display_gamma_ramp(&mut self, ramp: crate::GammaRamp) {
        self.display_gamma_ramp = ramp;
    }

    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        let width = size.width.max(1);
        let height = size.height.max(1);
        if self.config.width == width && self.config.height == height {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        if let Some(surface) = &self.surface {
            surface.configure(&self.device, &self.config);
        }
        self.scene_depth = None;
        self.scene_color = None;
    }

    /// Lets go of the window: what it is drawn on is about to be taken away. Frames are skipped
    /// until [`Self::enter_window`].
    pub fn leave_window(&mut self) {
        self.surface = None;
    }

    /// Draws in the window again, on what it has been given now.
    pub fn enter_window(&mut self, window: Arc<Window>) -> Result<(), RenderBackendError> {
        let size = window.inner_size();
        let surface = self
            .instance
            .create_surface(window)
            .map_err(RenderBackendError::CreateSurface)?;
        surface.configure(&self.device, &self.config);
        self.surface = Some(surface);
        self.resize(size);
        Ok(())
    }

    pub fn render_clear(&mut self) -> Result<SurfaceFrameStatus, RenderBackendError> {
        self.render_clear_color(wgpu::Color {
            r: 0.129,
            g: 0.119,
            b: 0.138,
            a: 1.0,
        })
    }

    pub fn render_clear_color(
        &mut self,
        color: wgpu::Color,
    ) -> Result<SurfaceFrameStatus, RenderBackendError> {
        self.render_frame(|encoder, view| {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ReRedemption clear pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(color),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        })
    }

    pub fn render_clear_with_console(
        &mut self,
        console: &UiOverlayPipeline,
    ) -> Result<SurfaceFrameStatus, RenderBackendError> {
        self.render_clear_color_with_console(
            console,
            wgpu::Color {
                r: 0.129,
                g: 0.119,
                b: 0.138,
                a: 1.0,
            },
        )
    }

    pub fn render_clear_color_with_console(
        &mut self,
        console: &UiOverlayPipeline,
        color: wgpu::Color,
    ) -> Result<SurfaceFrameStatus, RenderBackendError> {
        self.render_frame(|encoder, view| {
            {
                let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("ReRedemption clear pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(color),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            }
            console.encode_overlay_pass(encoder, view);
        })
    }

    pub fn render_scene(
        &mut self,
        scene: &mut SceneRenderPipeline,
    ) -> Result<SurfaceFrameStatus, RenderBackendError> {
        scene.update_view_for_surface(&self.queue, self.config.width, self.config.height);
        let depth_view = self.scene_depth_view();
        let (scene_view, present_bind_group) =
            self.scene_color_view_and_present_bind_group(scene.gamma());
        let present_pipeline = self.scene_present_pipeline.clone();
        self.render_frame(|encoder, view| {
            scene.encode_render_pass(
                encoder,
                &scene_view.multisampled,
                Some(&depth_view),
                scene.clear_color(),
                None,
            );
            scene.encode_screen_effect_pass(encoder, &scene_view.multisampled);
            scene_view.encode_resolve_pass(encoder);
            encode_scene_present_pass(encoder, view, &present_pipeline, &present_bind_group);
        })
    }

    pub fn render_scene_with_camera(
        &mut self,
        scene: &mut SceneRenderPipeline,
        camera: &SceneDebugCamera,
    ) -> Result<SurfaceFrameStatus, RenderBackendError> {
        scene.update_camera_view(&self.queue, camera, self.config.width, self.config.height);
        let depth_view = self.scene_depth_view();
        let (scene_view, present_bind_group) =
            self.scene_color_view_and_present_bind_group(scene.gamma());
        let present_pipeline = self.scene_present_pipeline.clone();
        self.render_frame(|encoder, view| {
            scene.encode_render_pass(
                encoder,
                &scene_view.multisampled,
                Some(&depth_view),
                scene.clear_color(),
                None,
            );
            scene.encode_screen_effect_pass(encoder, &scene_view.multisampled);
            scene_view.encode_resolve_pass(encoder);
            encode_scene_present_pass(encoder, view, &present_pipeline, &present_bind_group);
        })
    }

    pub fn render_scene_with_console_with_camera(
        &mut self,
        scene: &mut SceneRenderPipeline,
        console: &UiOverlayPipeline,
        camera: &SceneDebugCamera,
    ) -> Result<SurfaceFrameStatus, RenderBackendError> {
        scene.update_camera_view(&self.queue, camera, self.config.width, self.config.height);
        let depth_view = self.scene_depth_view();
        let (scene_view, present_bind_group) =
            self.scene_color_view_and_present_bind_group(scene.gamma());
        let present_pipeline = self.scene_present_pipeline.clone();
        self.render_frame(|encoder, view| {
            scene.encode_render_pass(
                encoder,
                &scene_view.multisampled,
                Some(&depth_view),
                scene.clear_color(),
                None,
            );
            scene.encode_screen_effect_pass(encoder, &scene_view.multisampled);
            scene_view.encode_resolve_pass(encoder);
            encode_scene_present_pass(encoder, view, &present_pipeline, &present_bind_group);
            console.encode_overlay_pass(encoder, view);
        })
    }

    pub fn render_scene_with_particles_with_camera(
        &mut self,
        scene: &mut SceneRenderPipeline,
        particles: &mut ParticleRenderPipeline,
        camera: &SceneDebugCamera,
    ) -> Result<SurfaceFrameStatus, RenderBackendError> {
        let view_proj = camera.view_projection_matrix(self.config.width, self.config.height);
        scene.update_camera_view(&self.queue, camera, self.config.width, self.config.height);
        let (camera_right, camera_up) = camera.billboard_axes();
        particles.update_view_matrix(
            &self.queue,
            view_proj,
            camera_right,
            camera_up,
            camera.eye_position(),
        );
        particles.update_mirror_view(
            &self.queue,
            scene.mirror_view(),
            camera_right,
            camera_up,
            camera.eye_position(),
        );
        let depth_view = self.scene_depth_view();
        let (scene_view, present_bind_group) =
            self.scene_color_view_and_present_bind_group(scene.gamma());
        let present_pipeline = self.scene_present_pipeline.clone();
        self.render_frame(|encoder, view| {
            scene.encode_render_pass(
                encoder,
                &scene_view.multisampled,
                Some(&depth_view),
                scene.clear_color(),
                Some(particles),
            );
            particles.encode_overlay_pass(encoder, &scene_view.multisampled, Some(&depth_view));
            scene.encode_screen_effect_pass(encoder, &scene_view.multisampled);
            scene_view.encode_resolve_pass(encoder);
            encode_scene_present_pass(encoder, view, &present_pipeline, &present_bind_group);
        })
    }

    pub fn render_scene_with_particles_and_console_with_camera(
        &mut self,
        scene: &mut SceneRenderPipeline,
        particles: &mut ParticleRenderPipeline,
        console: &UiOverlayPipeline,
        camera: &SceneDebugCamera,
    ) -> Result<SurfaceFrameStatus, RenderBackendError> {
        let view_proj = camera.view_projection_matrix(self.config.width, self.config.height);
        scene.update_camera_view(&self.queue, camera, self.config.width, self.config.height);
        let (camera_right, camera_up) = camera.billboard_axes();
        particles.update_view_matrix(
            &self.queue,
            view_proj,
            camera_right,
            camera_up,
            camera.eye_position(),
        );
        particles.update_mirror_view(
            &self.queue,
            scene.mirror_view(),
            camera_right,
            camera_up,
            camera.eye_position(),
        );
        let depth_view = self.scene_depth_view();
        let (scene_view, present_bind_group) =
            self.scene_color_view_and_present_bind_group(scene.gamma());
        let present_pipeline = self.scene_present_pipeline.clone();
        self.render_frame(|encoder, view| {
            scene.encode_render_pass(
                encoder,
                &scene_view.multisampled,
                Some(&depth_view),
                scene.clear_color(),
                Some(particles),
            );
            particles.encode_overlay_pass(encoder, &scene_view.multisampled, Some(&depth_view));
            scene.encode_screen_effect_pass(encoder, &scene_view.multisampled);
            scene_view.encode_resolve_pass(encoder);
            encode_scene_present_pass(encoder, view, &present_pipeline, &present_bind_group);
            console.encode_overlay_pass(encoder, view);
        })
    }

    fn scene_depth_view(&mut self) -> wgpu::TextureView {
        let width = self.config.width.max(1);
        let height = self.config.height.max(1);
        let needs_recreate = self
            .scene_depth
            .as_ref()
            .is_none_or(|target| target.width != width || target.height != height);
        if needs_recreate {
            self.scene_depth = Some(create_scene_depth_target(&self.device, width, height));
        }
        self.scene_depth
            .as_ref()
            .expect("scene depth target was just created")
            .view
            .clone()
    }

    /// The scene colour targets for this frame: the multisampled view the passes draw into,
    /// the view it resolves into, and the present pass's bindings.
    fn scene_color_view_and_present_bind_group(
        &mut self,
        gamma: f32,
    ) -> (SceneColorViews, wgpu::BindGroup) {
        let exponent = self.display_gamma_ramp.exponent(gamma);
        self.queue.write_buffer(
            &self.scene_present_gamma,
            0,
            bytemuck::cast_slice(&[exponent, 0.0f32, 0.0, 0.0]),
        );
        let width = self.config.width.max(1);
        let height = self.config.height.max(1);
        let needs_recreate = self
            .scene_color
            .as_ref()
            .is_none_or(|target| target.width != width || target.height != height);
        if needs_recreate {
            self.scene_color = Some(create_scene_color_target(
                &self.device,
                &self.scene_present_bind_group_layout,
                &self.scene_present_gamma,
                width,
                height,
            ));
        }
        let target = self
            .scene_color
            .as_ref()
            .expect("scene color target was just created");
        (
            SceneColorViews {
                multisampled: target.multisampled_view.clone(),
                resolved: target.view.clone(),
            },
            target.present_bind_group.clone(),
        )
    }

    fn render_frame(
        &mut self,
        encode: impl FnOnce(&mut wgpu::CommandEncoder, &wgpu::TextureView),
    ) -> Result<SurfaceFrameStatus, RenderBackendError> {
        let frame_start = Instant::now();
        let acquire_start = Instant::now();
        let Some(surface) = &self.surface else {
            return Ok(SurfaceFrameStatus::SkippedOccluded);
        };
        let (frame, suboptimal) = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => (frame, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => (frame, true),
            wgpu::CurrentSurfaceTexture::Timeout => {
                self.last_frame_timing = SurfaceFrameTiming {
                    total_ms: elapsed_ms(frame_start),
                    acquire_ms: elapsed_ms(acquire_start),
                    encode_ms: 0.0,
                    submit_present_ms: 0.0,
                };
                return Ok(SurfaceFrameStatus::SkippedTimeout);
            }
            wgpu::CurrentSurfaceTexture::Occluded => {
                self.last_frame_timing = SurfaceFrameTiming {
                    total_ms: elapsed_ms(frame_start),
                    acquire_ms: elapsed_ms(acquire_start),
                    encode_ms: 0.0,
                    submit_present_ms: 0.0,
                };
                return Ok(SurfaceFrameStatus::SkippedOccluded);
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                surface.configure(&self.device, &self.config);
                self.last_frame_timing = SurfaceFrameTiming {
                    total_ms: elapsed_ms(frame_start),
                    acquire_ms: elapsed_ms(acquire_start),
                    encode_ms: 0.0,
                    submit_present_ms: 0.0,
                };
                return Ok(SurfaceFrameStatus::Reconfigured);
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(RenderBackendError::SurfaceValidation);
            }
        };
        let acquire_ms = elapsed_ms(acquire_start);

        let encode_start = Instant::now();
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ReRedemption clear frame"),
            });
        if let Some(timer) = &mut self.gpu_timer {
            timer.begin(&mut encoder);
        }
        encode(&mut encoder, &view);
        if let Some(timer) = &self.gpu_timer {
            timer.end(&mut encoder);
        }
        let command_buffer = encoder.finish();
        let encode_ms = elapsed_ms(encode_start);

        let submit_present_start = Instant::now();
        self.queue.submit(Some(command_buffer));
        if let Some(timer) = &mut self.gpu_timer {
            timer.submitted();
        }
        self.queue.present(frame);
        let submit_present_ms = elapsed_ms(submit_present_start);
        self.last_frame_timing = SurfaceFrameTiming {
            total_ms: elapsed_ms(frame_start),
            acquire_ms,
            encode_ms,
            submit_present_ms,
        };

        if suboptimal {
            Ok(SurfaceFrameStatus::PresentedSuboptimal)
        } else {
            Ok(SurfaceFrameStatus::Presented)
        }
    }
}

fn elapsed_ms(start: Instant) -> f32 {
    start.elapsed().as_secs_f32() * 1000.0
}

/// The scene's colour views for one frame: the multisampled target every scene pass draws
/// into, and the single-sample target its samples are averaged into.
struct SceneColorViews {
    multisampled: wgpu::TextureView,
    resolved: wgpu::TextureView,
}

impl SceneColorViews {
    /// Averages the multisampled scene into the resolved target.
    fn encode_resolve_pass(&self, encoder: &mut wgpu::CommandEncoder) {
        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ReRedemption scene resolve"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.multisampled,
                resolve_target: Some(&self.resolved),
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
}

fn create_multisampled_scene_view(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("ReRedemption multisampled scene color"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: crate::SCENE_SAMPLE_COUNT,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_scene_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    create_scene_depth_target(device, width, height).view
}

fn create_scene_depth_target(device: &wgpu::Device, width: u32, height: u32) -> SurfaceDepthTarget {
    let width = width.max(1);
    let height = height.max(1);
    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ReRedemption scene depth target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: crate::SCENE_SAMPLE_COUNT,
        dimension: wgpu::TextureDimension::D2,
        format: SCENE_DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = depth.create_view(&wgpu::TextureViewDescriptor::default());
    SurfaceDepthTarget {
        width,
        height,
        _texture: depth,
        view,
    }
}

/// Bindings of the present pass: the finished scene and the display's gamma ramp.
fn create_scene_present_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("ReRedemption scene present bind group layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    })
}

fn create_scene_color_target(
    device: &wgpu::Device,
    present_bind_group_layout: &wgpu::BindGroupLayout,
    present_gamma: &wgpu::Buffer,
    width: u32,
    height: u32,
) -> SurfaceSceneColorTarget {
    let width = width.max(1);
    let height = height.max(1);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ReRedemption legacy scene color target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: LEGACY_SCENE_COLOR_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let present_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ReRedemption legacy scene present bind group"),
        layout: present_bind_group_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: present_gamma.as_entire_binding(),
            },
        ],
    });
    SurfaceSceneColorTarget {
        width,
        height,
        _texture: texture,
        view,
        multisampled_view: create_multisampled_scene_view(
            device,
            LEGACY_SCENE_COLOR_FORMAT,
            width,
            height,
        ),
        present_bind_group,
    }
}

fn create_scene_present_pipeline(
    device: &wgpu::Device,
    bind_group_layout: &wgpu::BindGroupLayout,
    surface_format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let fragment_rgb = if is_srgb_surface_format(surface_format) {
        "srgb_to_linear(ramp)"
    } else {
        "ramp"
    };
    let shader_source = format!(
        r#"
@group(0) @binding(0)
var scene_color: texture_2d<f32>;

// x: exponent of the display's gamma ramp.
@group(0) @binding(1)
var<uniform> present_gamma: vec4<f32>;

fn srgb_channel_to_linear(channel: f32) -> f32 {{
    let c = clamp(channel, 0.0, 1.0);
    if (c <= 0.04045) {{
        return c / 12.92;
    }}
    return pow((c + 0.055) / 1.055, 2.4);
}}

fn srgb_to_linear(color: vec3<f32>) -> vec3<f32> {{
    return vec3<f32>(
        srgb_channel_to_linear(color.r),
        srgb_channel_to_linear(color.g),
        srgb_channel_to_linear(color.b)
    );
}}

@vertex
fn vs_present(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {{
    let positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(3.0, 1.0)
    );
    return vec4<f32>(positions[vertex_index], 0.0, 1.0);
}}

@fragment
fn fs_present(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {{
    let code = textureLoad(scene_color, vec2<i32>(position.xy), 0);
    // The display's gamma ramp maps every channel of the finished frame.
    let ramp = pow(clamp(code.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(present_gamma.x));
    return vec4<f32>({fragment_rgb}, code.a);
}}
"#
    );
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("ReRedemption legacy scene present shader"),
        source: wgpu::ShaderSource::Wgsl(shader_source.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("ReRedemption legacy scene present pipeline layout"),
        bind_group_layouts: &[Some(bind_group_layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ReRedemption legacy scene present pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_present"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_present"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn encode_scene_present_pass(
    encoder: &mut wgpu::CommandEncoder,
    surface_view: &wgpu::TextureView,
    pipeline: &wgpu::RenderPipeline,
    bind_group: &wgpu::BindGroup,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("ReRedemption legacy scene present pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: surface_view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind_group, &[]);
    pass.draw(0..3, 0..1);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OffscreenReadbackStats {
    byte_len: usize,
    color_hash: u64,
    non_uniform_pixels: usize,
    brightness: u64,
}

fn padded_rgba_bytes_per_row(width: u32) -> u32 {
    let unpadded = width.saturating_mul(4);
    unpadded.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT
}

fn read_offscreen_rgba(
    device: &wgpu::Device,
    buffer: &wgpu::Buffer,
    width: u32,
    height: u32,
    bytes_per_row: u32,
) -> Result<OffscreenReadbackStats, RenderBackendError> {
    let slice = buffer.slice(..);
    let (sender, receiver) = mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = sender.send(result);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(RenderBackendError::Poll)?;
    receiver
        .recv()
        .map_err(|_| RenderBackendError::BufferMapChannelClosed)?
        .map_err(RenderBackendError::BufferMap)?;

    let mapped = slice
        .get_mapped_range()
        .map_err(RenderBackendError::MapRange)?;
    let stats = summarize_offscreen_rgba(&mapped, width, height, bytes_per_row);
    drop(mapped);
    buffer.unmap();
    Ok(stats)
}

fn summarize_offscreen_rgba(
    data: &[u8],
    width: u32,
    height: u32,
    bytes_per_row: u32,
) -> OffscreenReadbackStats {
    const FNV_OFFSET: u64 = 0xcbf29ce484222325;
    const FNV_PRIME: u64 = 0x100000001b3;

    let row_bytes = width as usize * 4;
    let stride = bytes_per_row as usize;
    let mut hash = FNV_OFFSET;
    let mut first_pixel = None;
    let mut non_uniform_pixels = 0usize;
    let mut byte_len = 0usize;
    let mut brightness = 0u64;

    for row_index in 0..height as usize {
        let start = row_index * stride;
        let end = start.saturating_add(row_bytes).min(data.len());
        let row = &data[start..end];
        byte_len += row.len();
        for byte in row {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for pixel in row.chunks_exact(4) {
            let rgba = [pixel[0], pixel[1], pixel[2], pixel[3]];
            brightness += pixel[..3].iter().copied().map(u64::from).sum::<u64>();
            match first_pixel {
                Some(first) if first != rgba => non_uniform_pixels += 1,
                Some(_) => {}
                None => first_pixel = Some(rgba),
            }
        }
    }

    OffscreenReadbackStats {
        byte_len,
        color_hash: hash,
        non_uniform_pixels,
        brightness,
    }
}

/// An instance with `backend`, or with every compiled one. The backends named in
/// `WGPU_BACKEND` (for example `dx12`, `vulkan` or `gl`) count for more than either.
fn new_instance(backend: Option<wgpu::Backend>) -> wgpu::Instance {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
    if let Some(backend) = backend
        && std::env::var_os("WGPU_BACKEND").is_none()
    {
        descriptor.backends = backend.into();
    }
    wgpu::Instance::new(descriptor)
}

async fn open_surface(
    window: &Arc<Window>,
    backend: Option<wgpu::Backend>,
) -> Result<(wgpu::Instance, wgpu::Surface<'static>, wgpu::Adapter), RenderBackendError> {
    let instance = new_instance(backend);
    let surface = instance
        .create_surface(window.clone())
        .map_err(RenderBackendError::CreateSurface)?;
    let adapter = request_preferred_adapter(&instance, Some(&surface)).await?;
    Ok((instance, surface, adapter))
}

/// Backends in the order they are tried. DirectX 12 also covers DirectX 11
/// class GPUs (feature level 11_0); OpenGL is the fallback for older hardware.
#[cfg(target_os = "windows")]
const BACKEND_PRIORITY: &[wgpu::Backend] = &[
    wgpu::Backend::Dx12,
    wgpu::Backend::Vulkan,
    wgpu::Backend::Gl,
];
#[cfg(not(target_os = "windows"))]
const BACKEND_PRIORITY: &[wgpu::Backend] = &[
    wgpu::Backend::Vulkan,
    wgpu::Backend::Metal,
    wgpu::Backend::Gl,
];

/// Picks the adapter from the first backend in [`BACKEND_PRIORITY`] that has a
/// usable GPU, preferring discrete over integrated GPUs within a backend.
/// With `WGPU_BACKEND` set, wgpu's own choice among the allowed backends is used.
async fn request_preferred_adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, RenderBackendError> {
    if std::env::var_os("WGPU_BACKEND").is_none() {
        let mut adapters = instance.enumerate_adapters(wgpu::Backends::all()).await;
        adapters
            .retain(|adapter| surface.is_none_or(|surface| adapter.is_surface_supported(surface)));
        let device_rank = |adapter: &wgpu::Adapter| match adapter.get_info().device_type {
            wgpu::DeviceType::DiscreteGpu => 0,
            wgpu::DeviceType::IntegratedGpu => 1,
            wgpu::DeviceType::VirtualGpu => 2,
            wgpu::DeviceType::Other => 3,
            wgpu::DeviceType::Cpu => 4,
        };
        for backend in BACKEND_PRIORITY {
            if let Some(index) = adapters
                .iter()
                .enumerate()
                .filter(|(_, adapter)| adapter.get_info().backend == *backend)
                .min_by_key(|(_, adapter)| device_rank(adapter))
                .map(|(index, _)| index)
            {
                return Ok(adapters.swap_remove(index));
            }
        }
    }
    instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
            compatible_surface: surface,
        })
        .await
        .map_err(RenderBackendError::RequestAdapter)
}

async fn request_default_device(
    adapter: &wgpu::Adapter,
) -> Result<(wgpu::Device, crate::FrameQueue), RenderBackendError> {
    let info = adapter.get_info();
    tracing::info!(
        backend = ?info.backend,
        adapter = %info.name,
        driver = %info.driver,
        "selected GPU adapter"
    );
    adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("ReRedemption device"),
            required_features: adapter.features() & GpuTimer::FEATURES,
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            // Memory is taken in small blocks: taking a large one stops every thread that draws
            // or loads for a tenth of a second and more.
            memory_hints: wgpu::MemoryHints::Manual {
                suballocated_device_memory_block_size: 8 << 20..16 << 20,
            },
            trace: wgpu::Trace::Off,
        })
        .await
        .map(|(device, queue)| (device.clone(), crate::FrameQueue::new(device, queue)))
        .map_err(RenderBackendError::RequestDevice)
}

fn choose_surface_config(
    surface: &wgpu::Surface<'_>,
    adapter: &wgpu::Adapter,
    config: RenderSurfaceConfig,
) -> Result<wgpu::SurfaceConfiguration, RenderBackendError> {
    let mut surface_config = surface
        .get_default_config(adapter, config.width.max(1), config.height.max(1))
        .ok_or(RenderBackendError::UnsupportedSurface)?;
    let capabilities = surface.get_capabilities(adapter);

    if let Some(format) = config
        .format
        .filter(|format| capabilities.formats.contains(format))
    {
        surface_config.format = format;
    } else if let Some(format) = preferred_surface_format(&capabilities.formats) {
        surface_config.format = format;
    }
    if capabilities.present_modes.contains(&config.present_mode) {
        surface_config.present_mode = config.present_mode;
    }

    Ok(surface_config)
}

/// Everything is drawn in colours as they are stored, and mixed as such, so a format that
/// takes them as they are goes first.
fn preferred_surface_format(formats: &[wgpu::TextureFormat]) -> Option<wgpu::TextureFormat> {
    use wgpu::TextureFormat::{Bgra8Unorm, Rgba8Unorm};
    let plain = |format: &&_| matches!(format, Bgra8Unorm | Rgba8Unorm);
    let decoding = |format: &&_| is_srgb_surface_format(**format);
    (formats.iter().find(plain))
        .or_else(|| formats.iter().find(decoding))
        .copied()
}

fn is_srgb_surface_format(format: wgpu::TextureFormat) -> bool {
    matches!(
        format,
        wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Rgba8UnormSrgb
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_tells_how_long_it_worked() {
        let renderer = pollster::block_on(HeadlessRenderer::new(OffscreenRenderConfig::default()))
            .expect("headless renderer");
        let (device, queue) = (&renderer.device, &renderer.queue);
        let Some(mut timer) = GpuTimer::new(device, queue) else {
            return;
        };
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: 1024,
                height: 1024,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        // More frames than there are slots: they have to come free again.
        for _ in 0..10 {
            let mut encoder = device.create_command_encoder(&Default::default());
            timer.begin(&mut encoder);
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations::default(),
                    depth_slice: None,
                })],
                ..Default::default()
            });
            timer.end(&mut encoder);
            queue.submit(Some(encoder.finish()));
            timer.submitted();
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("the card finishes");
            let ms = timer.take_average_ms().expect("the frame was measured");
            assert!((0. ..1000.).contains(&ms), "{ms}");
        }
        assert_eq!(timer.take_average_ms(), None);
    }

    #[test]
    fn surface_frame_status_is_copyable() {
        let status = SurfaceFrameStatus::Presented;
        assert_eq!(status, SurfaceFrameStatus::Presented);
    }

    #[test]
    fn padded_rgba_bytes_per_row_respects_wgpu_alignment() {
        let row = padded_rgba_bytes_per_row(17);
        assert_eq!(row % wgpu::COPY_BYTES_PER_ROW_ALIGNMENT, 0);
        assert!(row >= 17 * 4);
    }

    #[test]
    fn colours_go_to_the_screen_as_stored_when_they_can() {
        use wgpu::TextureFormat::*;
        let choose = preferred_surface_format;
        assert_eq!(
            choose(&[Rgba16Float, Bgra8UnormSrgb, Bgra8Unorm]),
            Some(Bgra8Unorm)
        );
        assert_eq!(choose(&[Rgba16Float, Rgba8UnormSrgb]), Some(Rgba8UnormSrgb));
        assert_eq!(choose(&[Rgba16Float]), None);
    }

    #[test]
    fn srgb_surface_format_detection_is_explicit() {
        assert!(is_srgb_surface_format(wgpu::TextureFormat::Bgra8UnormSrgb));
        assert!(is_srgb_surface_format(wgpu::TextureFormat::Rgba8UnormSrgb));
        assert!(!is_srgb_surface_format(wgpu::TextureFormat::Bgra8Unorm));
        assert!(!is_srgb_surface_format(wgpu::TextureFormat::Rgba8Unorm));
    }

    #[test]
    fn default_offscreen_target_uses_legacy_code_space_format() {
        assert_eq!(
            OffscreenRenderConfig::default().format,
            LEGACY_SCENE_COLOR_FORMAT
        );
        assert_eq!(LEGACY_SCENE_COLOR_FORMAT, wgpu::TextureFormat::Rgba8Unorm);
    }

    #[test]
    fn video_pipeline_validates() {
        let renderer = pollster::block_on(HeadlessRenderer::new(OffscreenRenderConfig::default()))
            .expect("headless renderer");
        for format in [
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureFormat::Bgra8Unorm,
        ] {
            let video = VideoTexture::new(renderer.device(), format, 4, 2);
            video.upload(renderer.queue(), &[128; 32]);
        }
    }

    #[test]
    fn scene_present_pipeline_validates_for_srgb_and_unorm_targets() {
        let renderer = pollster::block_on(HeadlessRenderer::new(OffscreenRenderConfig::default()))
            .expect("headless renderer");
        let device = renderer.device();
        let layout = create_scene_present_bind_group_layout(device);

        let _srgb =
            create_scene_present_pipeline(device, &layout, wgpu::TextureFormat::Rgba8UnormSrgb);
        let _unorm =
            create_scene_present_pipeline(device, &layout, wgpu::TextureFormat::Rgba8Unorm);
    }

    #[test]
    fn summarize_offscreen_rgba_hashes_visible_unpadded_rows() {
        let data = [
            1, 2, 3, 4, 5, 6, 7, 8, 0xaa, 0xbb, 0xcc, 0xdd, 1, 2, 3, 4, 9, 10, 11, 12, 0xee, 0xff,
            0x11, 0x22,
        ];
        let stats = summarize_offscreen_rgba(&data, 2, 2, 12);

        assert_eq!(stats.byte_len, 16);
        assert_eq!(stats.non_uniform_pixels, 2);
        assert_ne!(stats.color_hash, 0);
    }
}

mod video;
pub use video::{VideoFilter, VideoTexture};
