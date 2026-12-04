//! The party's heads in the status bar: which heads the bar shows, the scene they are drawn
//! with, and the motion each head plays.

use crate::*;

/// A head's resting motion.
const HEAD_IDLE: &str = "head_idle";
/// A head's resting motion while its member is hurt badly enough to limp.
const HEAD_HURT: &str = "head_hurt";
/// The move speed at or below which a member counts as hurt.
const HEAD_HURT_MOVE_SPEED: f32 = 0.8;

#[derive(Debug, Default)]
pub(crate) struct StatusBarHeadsState {
    party_count: usize,
    heads: Vec<re_scene::StatusBarHeadPlan>,
    upload: Option<re_scene::RenderSceneUpload>,
    /// The motion each drawn head is playing, by drawable.
    modes: Vec<Option<&'static str>>,
}

impl WindowShell {
    pub(crate) fn status_bar_heads_visible(&self) -> bool {
        self.status_bar_heads
            .upload
            .as_ref()
            .is_some_and(|upload| !upload.drawables.is_empty())
    }

    /// The heads of the party the bar shows, in its order.
    fn status_bar_head_plans(&self) -> (usize, Vec<re_scene::StatusBarHeadPlan>) {
        let guids = self.status_bar_party_guids();
        let Some(plan) = self.scene_plan.as_ref() else {
            return (guids.len(), Vec::new());
        };
        let heads = guids
            .iter()
            .filter_map(|&guid| {
                let thing_guid = u32::try_from(guid).ok()?;
                let instance = plan
                    .instances
                    .iter()
                    .find(|instance| instance.thing_guid == thing_guid)?;
                // The head the member wears in the world, which follows their armour.
                let model_name = instance
                    .head_drawable_index
                    .and_then(|index| plan.drawables.get(index as usize))
                    .filter(|drawable| drawable.thing_guid == thing_guid)
                    .map(|drawable| drawable.model_name.clone())
                    .or_else(|| instance.head_model_name.clone())?;
                Some(re_scene::StatusBarHeadPlan {
                    thing_guid,
                    model_name,
                    motion_set_name: instance.head_motion_set_name.clone(),
                })
            })
            .collect();
        (guids.len(), heads)
    }

    /// Keeps the bar's heads in step with the party and their motions with the members' state.
    pub(crate) fn sync_status_bar_heads(&mut self) {
        if self.renderer.is_none() || self.console_overlay.is_none() {
            return;
        }
        let (party_count, heads) = self.status_bar_head_plans();
        if party_count != self.status_bar_heads.party_count || heads != self.status_bar_heads.heads
        {
            self.rebuild_status_bar_heads(party_count, heads);
        }
        let Some(drawable_count) = self
            .status_bar_heads
            .upload
            .as_ref()
            .map(|upload| upload.drawables.len())
        else {
            return;
        };
        let time_ms = self.current_scene_animation_time_ms();
        for index in 0..drawable_count {
            let guid =
                self.status_bar_heads
                    .upload
                    .as_ref()
                    .map_or(0, |upload| upload.drawables[index].thing_guid) as i32;
            let hurt = self.script_runtime.as_ref().is_some_and(|runtime| {
                runtime.actor_move_speed_multiplier(guid) <= HEAD_HURT_MOVE_SPEED
            });
            let mode = if hurt { HEAD_HURT } else { HEAD_IDLE };
            if self.status_bar_heads.modes.get(index).copied().flatten() == Some(mode) {
                continue;
            }
            // A head without a hurt motion keeps the one it has.
            if let Some(animation) = self.status_bar_head_animation(index, mode)
                && let (Some(renderer), Some(scene)) = (
                    self.renderer.as_ref(),
                    self.console_overlay
                        .as_mut()
                        .and_then(re_render::UiOverlayPipeline::status_bar_heads_scene_mut),
                )
            {
                scene.set_model_animation_for_drawable_index_with_looping(
                    renderer.queue(),
                    index,
                    animation,
                    time_ms,
                    1.0,
                    true,
                );
            }
            if let Some(slot) = self.status_bar_heads.modes.get_mut(index) {
                *slot = Some(mode);
            }
        }
        if let (Some(renderer), Some(scene)) = (
            self.renderer.as_ref(),
            self.console_overlay
                .as_mut()
                .and_then(re_render::UiOverlayPipeline::status_bar_heads_scene_mut),
        ) {
            scene.set_animation_time_ms(renderer.queue(), time_ms, None);
        }
    }

    fn rebuild_status_bar_heads(
        &mut self,
        party_count: usize,
        heads: Vec<re_scene::StatusBarHeadPlan>,
    ) {
        let plan = re_scene::build_status_bar_heads_plan(
            &self.provider,
            &mut self.render_build_cache,
            party_count,
            &heads,
        );
        self.status_bar_heads = StatusBarHeadsState {
            party_count,
            heads,
            upload: None,
            modes: Vec::new(),
        };
        let (Some(renderer), Some(console_overlay)) =
            (self.renderer.as_ref(), self.console_overlay.as_mut())
        else {
            return;
        };
        if plan.drawables.is_empty() {
            console_overlay.set_status_bar_heads(None, renderer.scene_format());
            return;
        }
        let upload = re_scene::build_scene_upload(&plan);
        let bounds = re_scene::SceneBounds::from_upload(&upload);
        let bitmap_report =
            load_bitmap_textures_for_upload(&self.provider, &upload, &mut self.bitmap_cache);
        let Ok(resources) = re_render::upload_scene_static_resources_with_bitmaps(
            renderer.device(),
            renderer.queue(),
            &upload,
            &bitmap_report.textures,
        ) else {
            console_overlay.set_status_bar_heads(None, renderer.scene_format());
            self.console
                .runtime
                .print_error("status bar heads GPU upload failed");
            return;
        };
        let scene = re_render::SceneRenderPipeline::new(
            renderer.device(),
            renderer.queue(),
            renderer.scene_format(),
            resources,
            bounds,
        );
        console_overlay.set_status_bar_heads(Some(scene), renderer.scene_format());
        self.status_bar_heads.modes = vec![None; upload.drawables.len()];
        self.status_bar_heads.upload = Some(upload);
    }

    /// The head's `mode` motion from its motion set.
    fn status_bar_head_animation(
        &mut self,
        index: usize,
        mode: &str,
    ) -> Option<re_scene::ModelAnimationUpload> {
        let (base, motion_set_name, entry_mode, animation_name) = {
            let drawable = self
                .status_bar_heads
                .upload
                .as_ref()?
                .drawables
                .get(index)?;
            let motion_set = drawable.motion_set.as_ref()?;
            let entry = motion_set
                .motions
                .iter()
                .find(|entry| re_scene::motion_mode_matches(&entry.mode, mode))?;
            (
                drawable.animation.as_ref()?.clone(),
                motion_set.name.clone(),
                entry.mode.clone(),
                entry.animation_name.clone(),
            )
        };
        if animation_name.eq_ignore_ascii_case("none") {
            return None;
        }
        self.cached_motion_animation(&base, &motion_set_name, &entry_mode, &animation_name)
    }
}
