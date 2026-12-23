use crate::draw_plan::{draw_order, draw_pass_plan_of};
use crate::{
    CameraScreenEffectCommand, CameraScreenEffectRuntime, DrawBounds, GpuSceneStaticResources,
    RenderPipelineKind, SceneDrawItem, SceneDrawPassPlan, SilhouetteShadowUpload,
    SkyAnimationTrackUpload, SkyAnimationUpload, TextureResourceDesc, TextureResourceKind,
    WorldDynamicLightUpload, WorldShadowblobUpload, build_scene_draw_pass_plan,
};
use bytemuck::{Pod, Zeroable};
use re_scene::animation::*;
use re_scene::{SceneBounds, SceneDebugCamera};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Instant;
use wgpu::util::DeviceExt;

mod animation;
mod buffers;
mod culling;
mod frame;
mod joined;
mod layers;
mod lights;
mod marks;
mod materials;
mod mirror;
mod pipelines;
mod shaders;
mod shadows;
mod sky;
mod uniforms;

pub use animation::*;
pub(crate) use buffers::*;
pub(crate) use culling::*;
pub(crate) use frame::*;
pub(crate) use joined::*;
pub use layers::*;
pub(crate) use lights::*;
pub use marks::{MarkCorner, MarkThrow, SurfaceMark};
pub(crate) use marks::{SceneMarks, sectors_in_reach, surface_in_reach};
pub(crate) use materials::*;
pub(crate) use mirror::*;
pub use mirror::{MirrorView, SceneTarget};
pub use pipelines::*;
pub(crate) use shaders::*;
pub(crate) use shadows::*;
pub use sky::GammaRamp;
#[cfg(test)]
pub(crate) use sky::*;
pub(crate) use uniforms::*;

impl PortalScreenRect {
    pub(crate) const FULL: Self = Self {
        min: glam::Vec2::new(-1.0, -1.0),
        max: glam::Vec2::new(1.0, 1.0),
    };

    pub(crate) fn intersect(self, other: Self) -> Option<Self> {
        let min = self.min.max(other.min);
        let max = self.max.min(other.max);
        (min.x <= max.x && min.y <= max.y).then_some(Self { min, max })
    }
}

impl SceneFrustum {
    pub(crate) fn from_view_projection(view_projection: [[f32; 4]; 4]) -> Option<Self> {
        let matrix = glam::Mat4::from_cols_array_2d(&view_projection);
        let row_x = glam::Vec4::new(
            matrix.x_axis.x,
            matrix.y_axis.x,
            matrix.z_axis.x,
            matrix.w_axis.x,
        );
        let row_y = glam::Vec4::new(
            matrix.x_axis.y,
            matrix.y_axis.y,
            matrix.z_axis.y,
            matrix.w_axis.y,
        );
        let row_z = glam::Vec4::new(
            matrix.x_axis.z,
            matrix.y_axis.z,
            matrix.z_axis.z,
            matrix.w_axis.z,
        );
        let row_w = glam::Vec4::new(
            matrix.x_axis.w,
            matrix.y_axis.w,
            matrix.z_axis.w,
            matrix.w_axis.w,
        );
        Some(Self {
            planes: [
                FrustumPlane::from_vec4(row_w + row_x)?,
                FrustumPlane::from_vec4(row_w - row_x)?,
                FrustumPlane::from_vec4(row_w + row_y)?,
                FrustumPlane::from_vec4(row_w - row_y)?,
                FrustumPlane::from_vec4(row_w + row_z)?,
                FrustumPlane::from_vec4(row_w - row_z)?,
            ],
        })
    }

    /// How far in front of the near plane the nearest corner of a box lies.
    pub(crate) fn nearest_depth(&self, bounds: DrawBounds) -> f32 {
        let near = &self.planes[4];
        let pick = |axis: usize| {
            let normal = near.normal.to_array()[axis];
            let corner = if normal >= 0.0 {
                bounds.min
            } else {
                bounds.max
            };
            normal * corner[axis]
        };
        pick(0) + pick(1) + pick(2) + near.distance
    }

    pub(crate) fn bounds_visible(&self, bounds: DrawBounds) -> bool {
        let min = glam::Vec3::from_array(bounds.min);
        let max = glam::Vec3::from_array(bounds.max);
        if !min.is_finite() || !max.is_finite() || !max.cmpge(min).all() {
            return true;
        }
        self.planes.iter().all(|plane| {
            let positive = glam::Vec3::new(
                if plane.normal.x >= 0.0 { max.x } else { min.x },
                if plane.normal.y >= 0.0 { max.y } else { min.y },
                if plane.normal.z >= 0.0 { max.z } else { min.z },
            );
            plane.distance_to_point(positive) >= 0.0
        })
    }

    pub(crate) fn sphere_visible(&self, center: [f32; 3], radius: f32) -> bool {
        let center = glam::Vec3::from_array(center);
        if !center.is_finite() || !radius.is_finite() || radius < 0.0 {
            return true;
        }
        self.planes
            .iter()
            .all(|plane| plane.distance_to_point(center) >= -radius)
    }
}

impl FrustumPlane {
    pub(crate) fn from_vec4(value: glam::Vec4) -> Option<Self> {
        let normal = value.truncate();
        let length = normal.length();
        if !length.is_finite() || length <= 0.000001 || !value.w.is_finite() {
            return None;
        }
        Some(Self {
            normal: normal / length,
            distance: value.w / length,
        })
    }

    pub(crate) fn distance_to_point(&self, point: glam::Vec3) -> f32 {
        self.normal.dot(point) + self.distance
    }
}

impl ClipPlane {
    pub(crate) fn distance(self, value: glam::Vec4) -> f32 {
        match self {
            Self::WPositive => value.w - 1.0e-6,
            Self::Near => value.z,
            Self::Far => value.w - value.z,
            Self::Left(bound) => value.x - bound * value.w,
            Self::Right(bound) => bound * value.w - value.x,
            Self::Bottom(bound) => value.y - bound * value.w,
            Self::Top(bound) => bound * value.w - value.y,
        }
    }
}

impl DrawBindGroupSet {
    pub(crate) fn selected_bind_group(
        &self,
        animation_time_ms: u64,
        light_styles: &re_scene::LightStyleRuntime,
    ) -> Option<&wgpu::BindGroup> {
        if self.bind_groups.is_empty() {
            return None;
        }
        if self.bind_groups.len() == 1 {
            return self.bind_groups.first();
        }
        if self.flicker_style != 0 {
            let frame = usize::from(light_styles.byte_value(self.flicker_style) != 0)
                .min(self.bind_groups.len() - 1);
            return self.bind_groups.get(frame);
        }
        if self.page_flip_ms == 0 {
            return self.bind_groups.first();
        }
        let frame =
            page_flip_frame_index(self.bind_groups.len(), self.page_flip_ms, animation_time_ms);
        self.bind_groups.get(frame)
    }

    pub(crate) fn has_animation(&self) -> bool {
        self.page_flip_ms != 0 && self.bind_groups.len() > 1
            || self.light_layer_style.is_some()
            || self.slide_uv_per_second != [0.0, 0.0]
            || self.glow_ramp_style != 0
            || self.flicker_style != 0
    }
}

#[cfg(test)]
mod tests;
