//! Layers of the scene image that can be hidden one by one, to see which of them draws a given
//! part of the picture.

use super::*;

/// A part of the scene image drawn by its own pass or pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneLayer {
    /// Opaque and blended world geometry drawn with its own colours.
    World,
    /// Light maps blended over the world.
    Lightmaps,
    /// World surfaces that darken or tint what lies under them (decals, modulated layers).
    WorldOverlays,
    /// Models: characters, props and items.
    Models,
    /// Effect shells drawn around models.
    ModelShells,
    /// Round shadows cast onto the world under things.
    BlobShadows,
    /// Shadows shaped like the thing casting them.
    SilhouetteShadows,
    /// Light spots cast onto the world by lights.
    LightBlobs,
    Sky,
}

impl SceneLayer {
    pub const ALL: [SceneLayer; 9] = [
        SceneLayer::World,
        SceneLayer::Lightmaps,
        SceneLayer::WorldOverlays,
        SceneLayer::Models,
        SceneLayer::ModelShells,
        SceneLayer::BlobShadows,
        SceneLayer::SilhouetteShadows,
        SceneLayer::LightBlobs,
        SceneLayer::Sky,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SceneLayer::Sky => "sky",
            SceneLayer::World => "world",
            SceneLayer::Lightmaps => "lightmaps",
            SceneLayer::WorldOverlays => "overlays",
            SceneLayer::Models => "models",
            SceneLayer::ModelShells => "shells",
            SceneLayer::BlobShadows => "blobshadows",
            SceneLayer::SilhouetteShadows => "silhouettes",
            SceneLayer::LightBlobs => "lightblobs",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|layer| layer.name().eq_ignore_ascii_case(name))
    }

    fn bit(self) -> u32 {
        1 << self as u32
    }

    /// The layer a draw item of `pipeline` belongs to.
    pub(crate) fn of_pipeline(pipeline: RenderPipelineKind) -> Option<Self> {
        match pipeline {
            RenderPipelineKind::Sky => Some(SceneLayer::Sky),
            RenderPipelineKind::World
            | RenderPipelineKind::WorldFullyLit
            | RenderPipelineKind::WorldAdditive
            | RenderPipelineKind::WorldFullyLitAdditive
            | RenderPipelineKind::WorldReflective
            | RenderPipelineKind::WorldMirror => Some(SceneLayer::World),
            RenderPipelineKind::WorldLightmapModulate
            | RenderPipelineKind::WorldLightmapAdditive
            | RenderPipelineKind::WorldLightLayer => Some(SceneLayer::Lightmaps),
            RenderPipelineKind::WorldSubtractive
            | RenderPipelineKind::WorldFullyLitSubtractive
            | RenderPipelineKind::WorldModulate
            | RenderPipelineKind::WorldFullyLitModulate
            | RenderPipelineKind::WorldModPlusDest
            | RenderPipelineKind::WorldFullyLitModPlusDest
            | RenderPipelineKind::WorldSaturateDecal
            | RenderPipelineKind::WorldFullyLitSaturateDecal => Some(SceneLayer::WorldOverlays),
            RenderPipelineKind::Model
            | RenderPipelineKind::ModelAdditive
            | RenderPipelineKind::ModelSubtractive
            | RenderPipelineKind::ModelModulate
            | RenderPipelineKind::ModelModPlusDest
            | RenderPipelineKind::ModelSaturateDecal => Some(SceneLayer::Models),
        }
    }
}

impl SceneRenderPipeline {
    pub fn layer_visible(&self, layer: SceneLayer) -> bool {
        self.hidden_layers & layer.bit() == 0
    }

    pub fn set_layer_visible(&mut self, layer: SceneLayer, visible: bool) {
        if visible {
            self.hidden_layers &= !layer.bit();
        } else {
            self.hidden_layers |= layer.bit();
        }
    }

    pub(crate) fn pipeline_layer_visible(&self, pipeline: RenderPipelineKind) -> bool {
        SceneLayer::of_pipeline(pipeline).is_none_or(|layer| self.layer_visible(layer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_names_round_trip() {
        for layer in SceneLayer::ALL {
            assert_eq!(SceneLayer::from_name(layer.name()), Some(layer));
        }
        assert_eq!(
            SceneLayer::from_name("BlobShadows"),
            Some(SceneLayer::BlobShadows)
        );
        assert_eq!(SceneLayer::from_name("nothing"), None);
    }
}
