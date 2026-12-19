use re_assets::DataError;
use re_assets::{AssetClass, AssetProvider};
use re_formats::{
    AiClass, MotionSet, NOD_GROUP_HAS_LOD, NOD_GROUP_NO_SKINNING, NOD_GROUP_NO_WEIGHTS,
    NadAnimation, NadBoneTrack, NadKeyframe, NamMaterial, NamPassTextureKind, NilSector,
    NilSurface, NilWorld, NodBone, NodMeshGroup, NodModel, NotModifier, NotTemplateFile,
    NsdStaticModel, find_not_template, flatten_not_template_modifiers, not_modifier_payload_u32,
    parse_nad, parse_nai, parse_nam, parse_nil, parse_nms, parse_nod, parse_nsd,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod actors;
mod animation;
mod level;
mod lighting;
mod materials;
mod models;
mod scene;
mod status_heads;

pub use actors::*;
pub use animation::*;
pub use level::*;
pub use lighting::*;
pub use materials::*;
pub use models::*;
pub use scene::*;
pub use status_heads::*;

impl Default for RenderSceneVisualPlan {
    fn default() -> Self {
        Self {
            gamma: DEFAULT_RENDER_GAMMA,
            trilinear_filtering: DEFAULT_TRILINEAR_FILTERING,
            reflections: true,
            model_lod_index: 9,
            model_lod_scale: f32::from_bits(0x3a83_126f),
            model_lod_min_distance: 1000.0,
            model_lod_min: 1.0,
            model_lod_max: 1.0,
            shadow_detail_index: DEFAULT_SHADOW_DETAIL_INDEX,
            shadow_mode: DEFAULT_SHADOW_MODE,
            max_thing_shadows: DEFAULT_MAX_THING_SHADOWS,
            max_thing_lights: DEFAULT_MAX_THING_LIGHTS,
            shadow_detail: DEFAULT_SHADOW_DETAIL,
            shadow_height: DEFAULT_SHADOW_HEIGHT,
            shadow_max_distance: DEFAULT_SHADOW_MAX_DISTANCE,
            shadow_full_distance: DEFAULT_SHADOW_FULL_DISTANCE,
            fog: RenderSceneFogPlan::default(),
        }
    }
}

impl Default for RenderGlobalLightPlan {
    fn default() -> Self {
        Self {
            light_type: 0,
            style_id: 0,
            color_rgb: [0.0; 3],
            current_intensity: 0.0,
            intensity: 0.0,
            direction: [0.0, 0.0, -1.0],
            position: [0.0; 3],
            cone_dot: 0.0,
            radius: 0.0,
            attenuation: 0.0,
        }
    }
}

impl Default for RenderModelLighting {
    fn default() -> Self {
        Self {
            ambient_rgb: [1.0; 3],
            global_light_rgb: [0.0; 3],
            global_light_direction: [0.0, 0.0, -1.0],
            global_light_intensity: 0.0,
            global_light_style_id: 0,
            local_lights: Vec::new(),
            sector_index: None,
        }
    }
}

fn fixed_text(bytes: &[u8]) -> Option<&str> {
    let end = bytes.iter().position(|&byte| byte == 0);
    std::str::from_utf8(&bytes[..end.unwrap_or(bytes.len())])
        .ok()
        .filter(|text| !text.is_empty())
}

fn template_name(bytes: &[u8]) -> Option<&str> {
    let end = bytes.iter().position(|&byte| byte == 0)?;
    std::str::from_utf8(&bytes[..end])
        .ok()
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

impl ThingTemplateMetadata {
    pub fn script_class(&self) -> Option<&str> {
        let end = self
            .script_class_name
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(self.script_class_name.len());
        if end == 0 {
            return None;
        }
        std::str::from_utf8(&self.script_class_name[..end]).ok()
    }

    /// The template of what one of these always leaves when it dies or is opened.
    pub fn drop_template_name(&self) -> Option<&str> {
        template_name(&self.drop_template)
    }

    /// The template of what takes the place of one of these when it goes.
    pub fn remains_template_name(&self) -> Option<&str> {
        template_name(&self.remains_template)
    }

    /// String-table key of the template's display name.
    pub fn display_name_key(&self) -> Option<&str> {
        let end = self
            .display_name_key
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(self.display_name_key.len());
        std::str::from_utf8(&self.display_name_key[..end])
            .ok()
            .map(str::trim)
            .filter(|key| !key.is_empty())
    }

    pub fn actor_cast_name(&self) -> Option<&str> {
        let end = self
            .actor_cast_name
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(self.actor_cast_name.len());
        if end == 0 {
            return None;
        }
        std::str::from_utf8(&self.actor_cast_name[..end]).ok()
    }

    pub fn actor_clan(&self) -> Option<&str> {
        fixed_text(&self.actor_clan)
    }

    pub fn actor_head_model(&self) -> Option<&str> {
        fixed_text(&self.actor_head_model)
    }

    pub fn item_icon_name(&self) -> Option<&str> {
        let end = self
            .item_icon_name
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(self.item_icon_name.len());
        if end == 0 {
            return None;
        }
        std::str::from_utf8(&self.item_icon_name[..end]).ok()
    }
}

impl From<NamPassTextureKind> for RenderPassTextureKind {
    fn from(value: NamPassTextureKind) -> Self {
        match value {
            NamPassTextureKind::Bitmap => Self::Bitmap,
            NamPassTextureKind::Lightmap => Self::Lightmap,
            NamPassTextureKind::LightAdd => Self::LightAdd,
        }
    }
}

#[cfg(test)]
mod tests;
