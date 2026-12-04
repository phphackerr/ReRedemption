//! GPU-side pane skins and textures.

use super::*;

#[derive(Debug, Default)]
pub(crate) struct StatusBarGpuSkin {
    pub(crate) layout: StatusBarLayout,
    pub(crate) pane: Vec<RolloverGpuTexture>,
    pub(crate) inventory_checked: Option<RolloverGpuTexture>,
    pub(crate) character_checked: Option<RolloverGpuTexture>,
    pub(crate) discipline_checked: Option<RolloverGpuTexture>,
    pub(crate) quest_checked: Option<RolloverGpuTexture>,
    pub(crate) quest_flash: Option<RolloverGpuTexture>,
    pub(crate) map_depressed: Option<RolloverGpuTexture>,
    pub(crate) attack_checked: Option<RolloverGpuTexture>,
    pub(crate) neutral_checked: Option<RolloverGpuTexture>,
    pub(crate) defense_checked: Option<RolloverGpuTexture>,
    pub(crate) regroup_depressed: Option<RolloverGpuTexture>,
    /// Black, behind the party's heads.
    pub(crate) heads_backdrop: Option<RolloverGpuTexture>,
    pub(crate) party_textures: Vec<(String, RolloverGpuTexture)>,
    pub(crate) discipline_icons: Vec<(String, RolloverGpuTexture)>,
}

#[derive(Debug, Default)]
pub(crate) struct MapGpuSkin {
    pub(crate) textures: Vec<(String, RolloverGpuTexture)>,
}
