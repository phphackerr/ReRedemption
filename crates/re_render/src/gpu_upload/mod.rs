use crate::{
    ModelAnimationUpload, ModelLightStyleContributionUpload, ModelUploadVertex, RenderSceneUpload,
    SceneResourceBlueprint, SceneVisualUpload, SilhouetteShadowUpload, WorldDynamicLightUpload,
    WorldShadowReceiverUpload, WorldUploadVertex, build_scene_resource_blueprint,
    resources::{DrawNumbers, texture_format_for_request, update_models_in_blueprint},
};
use re_scene::animation::*;
use re_scene::upload::SectorModelAmbientUpload;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use wgpu::util::DeviceExt;

mod animation;
mod buffers;
mod frame;
mod lights;
mod materials;
mod pipelines;
mod shadows;

pub use animation::*;
pub use buffers::*;
pub use frame::*;
pub use lights::*;
pub use materials::*;
pub(crate) use pipelines::*;
pub use shadows::*;

impl fmt::Display for GpuUploadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LightmapPayloadSizeMismatch {
                name,
                width,
                height,
                actual_bytes,
                expected_bytes,
            } => write!(
                f,
                "lightmap {name} has {actual_bytes} RGBA bytes for {width}x{height}, expected {expected_bytes}"
            ),
            Self::BitmapPayloadSizeMismatch {
                name,
                width,
                height,
                actual_bytes,
                expected_bytes,
            } => write!(
                f,
                "bitmap texture {name} has {actual_bytes} RGBA bytes for {width}x{height}, expected {expected_bytes}"
            ),
            Self::BitmapMipPayloadSizeMismatch {
                name,
                mip_level,
                width,
                height,
                actual_bytes,
                expected_bytes,
            } => write!(
                f,
                "bitmap texture {name} mip {mip_level} has {actual_bytes} RGBA bytes for {width}x{height}, expected {expected_bytes}"
            ),
        }
    }
}

impl std::error::Error for GpuUploadError {}

impl Default for BitmapMipOptions {
    fn default() -> Self {
        Self {
            max_mip_size: 512,
            max_mips: 6,
            skip_mips: 0,
        }
    }
}

impl BitmapTextureUpload {
    pub fn rgba_byte_len(&self) -> usize {
        self.rgba_pixels.len()
            + self
                .effective_mip_levels()
                .iter()
                .map(|level| level.rgba_pixels.len())
                .sum::<usize>()
    }

    pub fn mip_level_count(&self) -> u32 {
        1 + self.effective_mip_levels().len() as u32
    }

    pub fn effective_mip_levels(&self) -> &[BitmapMipLevelUpload] {
        if self.no_mip { &[] } else { &self.mip_levels }
    }
}

impl GpuModelAnimationDrawable {
    /// The pose being faded from and the weight of the current clip, while a fade is running.
    pub fn crossfade_at(&self, animation_time_ms: u64) -> Option<(&[[f32; 12]], f32)> {
        let crossfade = self.crossfade.as_ref()?;
        (!crossfade.finished(animation_time_ms)).then(|| {
            (
                crossfade.from_locals.as_slice(),
                crossfade.weight(animation_time_ms),
            )
        })
    }

    /// Has the clip stand at `frame` at `animation_time_ms`.
    pub(crate) fn move_to_frame(&mut self, frame: f32, animation_time_ms: u64) {
        let played_ms = frame.max(0.0) * 1000.0
            / (NAD_ANIMATION_FRAMES_PER_SECOND * self.animation_speed.max(f32::EPSILON));
        self.animation_start_time_ms = animation_time_ms.saturating_sub(played_ms as u64);
    }

    pub fn local_animation_time_ms(&self, animation_time_ms: u64) -> u64 {
        if self.animation.hold_first_frame {
            return 0;
        }
        let elapsed = animation_time_ms.saturating_sub(self.animation_start_time_ms);
        let speed = if self.animation_speed.is_finite() && self.animation_speed > 0.0 {
            self.animation_speed
        } else {
            1.0
        };
        let local_time_ms = (elapsed as f32 * speed).max(0.0) as u64;
        if self.looping {
            return local_time_ms;
        }
        let duration_frames = self.animation.duration_ms;
        if !duration_frames.is_finite() || duration_frames <= 0.0 {
            return 0;
        }
        let duration_time_ms =
            (duration_frames * 1000.0 / NAD_ANIMATION_FRAMES_PER_SECOND).ceil() as u64;
        local_time_ms.min(duration_time_ms.saturating_sub(1))
    }
}

#[cfg(test)]
mod tests;
