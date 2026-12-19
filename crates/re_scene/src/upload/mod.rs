use crate::animation::{rotate_model_vector, transform_model_position};
use bytemuck::{Pod, Zeroable};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod lights;
mod models;
mod scene;
mod shadows;
mod textures;
mod world;

pub use lights::*;
pub use models::*;
pub use scene::*;
pub use shadows::*;
pub use textures::*;
pub use world::*;

impl Default for SceneVisualUpload {
    fn default() -> Self {
        Self {
            gamma: 1.4,
            trilinear_filtering: true,
            reflections: true,
            model_lod_index: 9,
            model_lod_scale: f32::from_bits(0x3a83_126f),
            model_lod_min_distance: 1000.0,
            model_lod_min: 1.0,
            model_lod_max: 1.0,
            shadow_detail_index: 9,
            shadow_mode: 3,
            max_thing_shadows: 4,
            max_thing_lights: 8,
            shadow_height: 4.0,
            shadow_max_distance: 6000.0,
            shadow_full_distance: 3000.0,
            fog_enabled: false,
            fog_mode: 0,
            fog_color_rgb: [0.0; 3],
            fog_start_or_density: 0.0,
            fog_end: 0.0,
            fog_far_clip: 0.0,
            fog_raw_flags: 0,
        }
    }
}

impl Default for TextureSemantic {
    fn default() -> Self {
        Self::Bitmap
    }
}

#[cfg(test)]
mod tests;
