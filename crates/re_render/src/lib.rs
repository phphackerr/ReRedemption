pub mod draw_plan;
mod frame_queue;
mod gpu_timer;
pub mod gpu_upload;
pub mod particle;
pub mod resources;
pub mod scene_pipeline;
pub mod surface;
pub mod ui;

use re_scene::*;

pub use draw_plan::{
    RenderPipelineKind, SceneDrawItem, SceneDrawPassPlan, build_scene_draw_pass_plan,
};
pub use frame_queue::FrameQueue;
pub use gpu_upload::{
    BitmapMipLevelUpload, BitmapMipOptions, BitmapTextureUpload, GpuBitmapTexture,
    GpuLightmapTexture, GpuSceneBuffers, GpuSceneStaticResources, GpuUploadError,
    PreparedBitmapTexture, generate_bitmap_mip_levels, prepare_bitmap_texture_mips,
    upload_changed_scene_static_resources, upload_scene_static_resources,
    upload_scene_static_resources_with_bitmaps, validate_bitmap_payloads,
    validate_lightmap_payloads,
};
pub use particle::{
    GpuParticleTexture, ParticleDrawItem, ParticleDrawPlan, ParticlePipelineKind,
    ParticleRenderPipeline, ParticleRenderPipelineStats, ParticleTextureUpload,
    ParticleUploadBatch, ParticleUploadPlan, ParticleUploadVertex, ParticleWorldQuad,
    build_particle_billboard_upload, build_particle_draw_plan, build_particle_world_quad_upload,
    particle_vertex_layout_desc,
};
pub use resources::{
    BindGroupEntryContract, BindGroupLayoutContract, BindResourceKind, BufferResourceDesc,
    BufferResourceKind, DrawBounds, DrawResourceDesc, DrawResourceKind, MaterialBindContract,
    MaterialBindScope, MaterialPassBindContract, ModelMotionSetResourceDesc,
    SceneResourceBlueprint, TextureResourceDesc, TextureResourceKind, VertexAttributeDesc,
    VertexLayoutDesc, build_scene_resource_blueprint, material_bind_group_layout_contract,
    model_vertex_layout_desc, world_vertex_layout_desc,
};
pub use scene_pipeline::{
    GammaRamp, MarkCorner, MarkThrow, SCENE_DEPTH_FORMAT, SceneAnimationUpdateTiming, SceneLayer,
    SceneModelAnimationSnapshot, SceneRenderPipeline, SceneRenderPipelineStats, SceneTarget,
    SurfaceMark, scene_sample_count, set_smooth_edges,
};
pub use surface::{
    HeadlessRenderer, LEGACY_SCENE_COLOR_FORMAT, OffscreenFrameStats, OffscreenParticleFrameStats,
    OffscreenRenderConfig, RenderBackendError, SurfaceFrameStatus, SurfaceFrameTiming,
    SurfaceRenderer, VideoFilter, VideoTexture,
};
pub use ui::UiOverlayPipeline;

use winit::dpi::PhysicalSize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderSurfaceConfig {
    pub width: u32,
    pub height: u32,
    pub present_mode: wgpu::PresentMode,
    pub format: Option<wgpu::TextureFormat>,
    /// What to draw through; `None` for the best there is.
    pub backend: Option<wgpu::Backend>,
}

impl RenderSurfaceConfig {
    pub fn from_window_size(size: PhysicalSize<u32>) -> Self {
        Self {
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            format: None,
            backend: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderBackendState {
    NotCreated,
    AdapterReady,
    DeviceReady,
    SurfaceReady,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_zero_window_size() {
        let config = RenderSurfaceConfig::from_window_size(PhysicalSize::new(0, 0));
        assert_eq!(config.width, 1);
        assert_eq!(config.height, 1);
    }
}
