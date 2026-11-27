//! Chronicle map pane.

use crate::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapOverlayFrame {
    pub plan: re_scene::ChronicleMapPlan,
    pub hovered: Option<re_scene::ChronicleMapHit>,
    pub close_pressed: bool,
    pub hover_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapSkinAssets {
    pub textures: Vec<(String, RolloverTextureAsset)>,
}

pub fn map_overlay_hit_at(
    width: u32,
    height: u32,
    plan: &re_scene::ChronicleMapPlan,
    point: [f32; 2],
) -> Option<re_scene::ChronicleMapHit> {
    let width = width.max(1) as f32;
    let height = height.max(1) as f32;
    let scale = (height / 480.0).max(f32::EPSILON);
    let origin_x = (width - 640.0 * scale) * 0.5;
    let authored = [
        ((point[0] - origin_x) / scale).floor() as i32,
        ((height - point[1]) / scale).floor() as i32,
    ];
    re_scene::chronicle_map_hit_test(plan, authored)
}

pub fn map_overlay_text_rect(
    width: u32,
    height: u32,
    plan: &re_scene::ChronicleMapPlan,
) -> Option<[f32; 4]> {
    let rect = plan.locations_text_rect?;
    Some(ui_screen_rect(
        width.max(1) as f32,
        height.max(1) as f32,
        [
            rect[0] as f32,
            rect[1] as f32,
            rect[2] as f32,
            rect[3] as f32,
        ],
    ))
}

pub fn map_texture_key(name: &str) -> String {
    name.replace('/', "\\")
        .rsplit('\\')
        .next()
        .unwrap_or(name)
        .to_ascii_lowercase()
}
