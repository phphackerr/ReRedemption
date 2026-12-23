//! The party's heads in the status bar.
//!
//! Every party member with a head model has it drawn in a strip along the bottom of the status
//! bar. The heads stand side by side at the origin of a scene of their own, facing a camera of
//! their own, lit by two fixed lamps and nothing else.

use super::*;

/// A party member's head as the status bar shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusBarHeadPlan {
    pub thing_guid: u32,
    pub model_name: String,
    pub motion_set_name: Option<String>,
}

/// How far apart the heads stand, across the strip.
pub const STATUS_BAR_HEAD_SPACING: f32 = 2.2;

/// Where the strip's camera stands: in front of the heads, level with their faces. It looks
/// straight back at them.
pub const STATUS_BAR_HEAD_CAMERA_POSITION: [f32; 3] = [0.0, 17.0, 1.35];

/// The strip's field of view, across its width.
pub const STATUS_BAR_HEAD_CAMERA_FOV_DEGREES: f32 = 30.0;

pub const STATUS_BAR_HEAD_CAMERA_NEAR: f32 = 5.0;
pub const STATUS_BAR_HEAD_CAMERA_FAR: f32 = 1000.0;

/// Where the next head stands, across the strip, after `drawn` heads of a party of
/// `party_count`. The row is centred on the whole party, and a member without a head leaves no
/// gap.
pub fn status_bar_head_offset(party_count: usize, drawn: usize) -> f32 {
    party_count.saturating_sub(1) as f32 * 0.5 * STATUS_BAR_HEAD_SPACING
        - drawn as f32 * STATUS_BAR_HEAD_SPACING
}

/// The strip's view and projection for a strip `aspect_ratio` wide per unit of height.
pub fn status_bar_heads_view_projection(aspect_ratio: f32) -> [[f32; 4]; 4] {
    let aspect_ratio = if aspect_ratio.is_finite() && aspect_ratio > 0.0 {
        aspect_ratio
    } else {
        1.0
    };
    let eye = glam::Vec3::from_array(STATUS_BAR_HEAD_CAMERA_POSITION);
    let view = glam::camera::rh::view::look_at_mat4(eye, eye + glam::Vec3::NEG_Y, glam::Vec3::Z);
    let half_width = (STATUS_BAR_HEAD_CAMERA_FOV_DEGREES * 0.5)
        .to_radians()
        .tan();
    let vertical_fov = 2.0 * (half_width / aspect_ratio).atan();
    let projection = crate::camera::perspective_rh_zero_to_one(
        vertical_fov,
        aspect_ratio,
        STATUS_BAR_HEAD_CAMERA_NEAR,
        STATUS_BAR_HEAD_CAMERA_FAR,
    );
    (projection * view).to_cols_array_2d()
}

/// The two lamps over the heads: a warm one high at the front left and a cool one low at the
/// back right. The heads get no other light.
pub fn status_bar_head_lighting() -> RenderModelLighting {
    let lamp = |position: [f32; 3], color: [f32; 3], intensity: f32| RenderLocalLightPlan {
        thing_index: usize::MAX,
        thing_guid: 0,
        sector_index: None,
        position,
        direction: [0.0; 3],
        color_rgb: color.map(|channel| channel / 255.0),
        intensity,
        radius: intensity,
        // The lamps set no falloff, which lights take as one unit per unit of distance.
        attenuation: 1.0,
        light_type: 0,
        cone_dot: 0.0,
        style_id: 0,
    };
    RenderModelLighting {
        ambient_rgb: [0.0; 3],
        global_light_rgb: [0.0; 3],
        global_light_direction: [0.0, 0.0, -1.0],
        global_light_intensity: 0.0,
        global_light_style_id: 0,
        local_lights: vec![
            lamp([-35.0, 26.0, 51.0], [255.0, 226.0, 173.0], 500.0),
            lamp([26.0, 28.0, -28.0], [191.0, 226.0, 255.0], 200.0),
        ],
        sector_index: None,
    }
}

/// What the template name of a head in a scene's plan ends with.
pub const HEAD_TEMPLATE_SUFFIX: &str = ":head";

/// A scene of the heads of a party of `party_count`, in party order. Heads whose model cannot
/// be loaded are left out.
pub fn build_status_bar_heads_plan(
    provider: &AssetProvider,
    cache: &mut RenderSceneBuildCache,
    party_count: usize,
    heads: &[StatusBarHeadPlan],
) -> RenderScenePlan {
    let mut plan = RenderScenePlan::default();
    for head in heads {
        let Some(model) = load_nod_model(provider, &head.model_name, &mut cache.nod_models) else {
            continue;
        };
        let offset = status_bar_head_offset(party_count, plan.drawables.len());
        let Ok(mut drawable) = build_scene_drawable(
            provider,
            cache,
            None,
            plan.drawables.len(),
            head.thing_guid,
            None,
            Some(7),
            None,
            &head.model_name,
            head.motion_set_name.as_deref(),
            &model,
            Some([offset, 0.0, 0.0]),
            None,
            &[],
            &[],
            None,
            None,
        ) else {
            continue;
        };
        drawable.model_lighting = status_bar_head_lighting();
        plan.drawables.push(drawable);
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heads_line_up_centred_on_the_whole_party() {
        assert_eq!(status_bar_head_offset(1, 0), 0.0);
        assert_eq!(status_bar_head_offset(2, 0), 1.1);
        assert_eq!(status_bar_head_offset(2, 1), -1.1);
        // A member without a head leaves no gap: the third head of four stands where the
        // second would.
        assert!((status_bar_head_offset(4, 1) - 1.1).abs() < 1.0e-6);
    }

    #[test]
    fn heads_camera_sees_the_head_in_the_middle_of_the_strip() {
        let view_projection =
            glam::Mat4::from_cols_array_2d(&status_bar_heads_view_projection(320.0 / 88.0));
        let clip = view_projection * glam::Vec4::new(0.0, 0.0, 1.35, 1.0);
        let ndc = clip.truncate() / clip.w;
        assert!(ndc.x.abs() < 1.0e-5 && ndc.y.abs() < 1.0e-5);
        assert!((0.0..1.0).contains(&ndc.z));
        // The strip spans 30 degrees across: a point 15 degrees off its axis sits on its edge.
        let edge = 17.0 * 15.0_f32.to_radians().tan();
        let clip = view_projection * glam::Vec4::new(-edge, 0.0, 1.35, 1.0);
        assert!((clip.x / clip.w - 1.0).abs() < 1.0e-4);
    }
}
