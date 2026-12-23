//! The party's heads in the status bar: which heads the bar shows, the scene they are drawn
//! with, and the motion each head plays.

use crate::*;

/// A head's resting motion.
const HEAD_IDLE: &str = "head_idle";
/// A head's resting motion while its member is hurt badly enough to limp.
const HEAD_HURT: &str = "head_hurt";
/// While its member lies in torpor.
const HEAD_TORPOR: &str = "head_torpor";
/// While its member is staked.
const HEAD_STAKED: &str = "head_staked";
/// While its member is in frenzy.
const HEAD_FRENZY: &str = "head_frenzy";
/// When its member flinches from a hit.
const HEAD_IMPACT: &str = "head_impact";
/// As its member's teeth go in.
const HEAD_BITE: &str = "head_bite";
/// While its member drinks.
const HEAD_FEED: &str = "head_feed";
/// The move speed at or below which a member counts as hurt.
const HEAD_HURT_MOVE_SPEED: f32 = 0.8;

#[derive(Debug, Default)]
pub(crate) struct StatusBarHeadsState {
    party_count: usize,
    heads: Vec<re_scene::StatusBarHeadPlan>,
    upload: Option<re_scene::RenderSceneUpload>,
    /// Each drawn head's motions, by drawable.
    motions: Vec<StatusBarHeadMotions>,
    /// What happened to members since the last frame that their faces show.
    moments: Vec<(i32, HeadMoment)>,
    /// The head model and its motion set each player template names, once looked up.
    template_heads: BTreeMap<String, Option<(String, Option<String>)>>,
}

/// Something a member goes through that its face in the bar shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HeadMoment {
    /// It flinches from a hit.
    Impact,
    /// Its teeth go in.
    Bites,
    /// It drinks, until it lets go.
    Drinks,
    /// It lets its victim go.
    LetsGo,
    /// The beast takes it for good.
    LosesHumanity,
}

/// What a head plays: a resting loop, and over it a motion its member's state or a moment
/// calls for.
#[derive(Debug, Clone, Default)]
struct StatusBarHeadMotions {
    resting: Option<&'static str>,
    overlay: Option<StatusBarHeadOverlay>,
    showing: Option<&'static str>,
    /// Whether the member was in torpor, staked and in frenzy, once looked at.
    states: Option<[bool; 3]>,
}

#[derive(Debug, Clone, Copy)]
struct StatusBarHeadOverlay {
    mode: &'static str,
    /// When a motion that plays once and lets go is done.
    ends_at_ms: Option<u64>,
}

/// The overlays the member's states call for, in the order a head that appears picks them up.
const HEAD_STATE_MODES: [&str; 3] = [HEAD_TORPOR, HEAD_STAKED, HEAD_FRENZY];

#[cfg(test)]
impl StatusBarHeadsState {
    /// The motion each head shows.
    pub(crate) fn shown(&self) -> Vec<Option<&'static str>> {
        self.motions.iter().map(|head| head.showing).collect()
    }
}

impl WindowShell {
    pub(crate) fn status_bar_heads_visible(&self) -> bool {
        if self.console.hide_heads {
            return false;
        }
        self.status_bar_heads
            .upload
            .as_ref()
            .is_some_and(|upload| !upload.drawables.is_empty())
    }

    /// Whose heads are drawn, in the order they stand in.
    pub(crate) fn drawn_heads(&self) -> Vec<i32> {
        if self.console.hide_heads {
            return Vec::new();
        }
        let upload = self.status_bar_heads.upload.as_ref();
        upload.map_or_else(Vec::new, |upload| {
            let drawn = upload.drawables.iter();
            drawn.map(|head| head.thing_guid as i32).collect()
        })
    }

    /// The heads of the party the bar shows, in its order.
    fn status_bar_head_plans(&mut self) -> (usize, Vec<re_scene::StatusBarHeadPlan>) {
        let guids = self.status_bar_party_guids();
        let Some(plan) = self.scene_plan.as_ref() else {
            return (guids.len(), Vec::new());
        };
        let mut heads = Vec::new();
        for &guid in &guids {
            let Ok(thing_guid) = u32::try_from(guid) else {
                continue;
            };
            let head = if let Some(instance) = plan
                .instances
                .iter()
                .find(|instance| instance.thing_guid == thing_guid)
            {
                // The head the member wears in the world, which follows their armour.
                instance
                    .head_drawable_index
                    .and_then(|index| plan.drawables.get(index as usize))
                    .filter(|drawable| drawable.thing_guid == thing_guid)
                    .map(|drawable| drawable.model_name.clone())
                    .or_else(|| instance.head_model_name.clone())
                    .map(|model_name| (model_name, instance.head_motion_set_name.clone()))
            } else {
                // A player brought into the scene by the Chronicle rather than placed in it
                // wears the head their template names, unless a script has given them another.
                let given = self
                    .script_runtime
                    .as_ref()
                    .and_then(|runtime| runtime.thing_look(guid).head_model_name);
                plan.drawables
                    .iter()
                    .find(|drawable| drawable.thing_guid == thing_guid)
                    .and_then(|drawable| drawable.template_name.clone())
                    .and_then(|template_name| {
                        self.status_bar_heads
                            .template_heads
                            .entry(template_name.to_ascii_lowercase())
                            .or_insert_with(|| {
                                self.render_build_cache
                                    .actor_template_overlay_render_profile(
                                        &self.provider,
                                        &template_name,
                                    )
                                    .ok()
                                    .flatten()
                                    .and_then(|profile| {
                                        Some((
                                            profile.head_model_name?,
                                            profile.head_motion_set_name,
                                        ))
                                    })
                            })
                            .clone()
                    })
                    .map(|(own, motion_set_name)| (given.unwrap_or(own), motion_set_name))
            };
            if let Some((model_name, motion_set_name)) = head {
                heads.push(re_scene::StatusBarHeadPlan {
                    thing_guid,
                    model_name,
                    motion_set_name,
                });
            }
        }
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
        let moments = std::mem::take(&mut self.status_bar_heads.moments);
        for index in 0..drawable_count {
            self.sync_status_bar_head(index, time_ms, &moments);
        }
        let detail = self.status_bar_head_detail();
        if let Some((renderer, scene)) = self.status_bar_heads_scene() {
            scene.set_model_detail(renderer.queue(), detail);
            scene.set_animation_time_ms(renderer.queue(), time_ms, None);
        }
    }

    /// How much of their finer shape the heads keep: as set for them, within what is set for
    /// every model.
    fn status_bar_head_detail(&self) -> f32 {
        let detail = self.options.head_detail();
        self.scene_plan.as_ref().map_or(detail, |plan| {
            if detail < plan.visual.model_lod_min {
                plan.visual.model_lod_min
            } else {
                detail.min(plan.visual.model_lod_max)
            }
        })
    }

    /// Notes what `actor_guid` goes through, for its face in the bar to show.
    pub(crate) fn status_bar_head_moment(&mut self, actor_guid: i32, moment: HeadMoment) {
        self.status_bar_heads.moments.push((actor_guid, moment));
    }

    /// Shapes the mouth of `speaker_guid`, in the world and in the bar; with no sample it goes
    /// back to how its motion holds it.
    pub(crate) fn shape_mouth(
        &mut self,
        speaker_guid: i32,
        sample: Option<re_scene::ModelLipsyncSample>,
    ) {
        let Some(speaker) = u32::try_from(speaker_guid).ok().filter(|&guid| guid != 0) else {
            return;
        };
        if let Some(scene) = self.scene_renderer.as_mut() {
            scene.set_model_lipsync_for_thing_guid(speaker, sample);
        }
        if let Some((_, scene)) = self.status_bar_heads_scene() {
            scene.set_model_lipsync_for_thing_guid(speaker, sample);
        }
    }

    fn status_bar_heads_scene(
        &mut self,
    ) -> Option<(
        &re_render::SurfaceRenderer,
        &mut re_render::SceneRenderPipeline,
    )> {
        let renderer = self.renderer.as_ref()?;
        let scene = self
            .console_overlay
            .as_mut()?
            .status_bar_heads_scene_mut()?;
        Some((renderer, scene))
    }

    fn sync_status_bar_head(&mut self, index: usize, time_ms: u64, moments: &[(i32, HeadMoment)]) {
        let Some(guid) = self
            .status_bar_heads
            .upload
            .as_ref()
            .and_then(|upload| upload.drawables.get(index))
            .map(|drawable| drawable.thing_guid as i32)
        else {
            return;
        };
        let Some(mut motions) = self.status_bar_heads.motions.get(index).cloned() else {
            return;
        };
        let (hurt, states) = self
            .script_runtime
            .as_ref()
            .map(|runtime| {
                let actor = runtime.world_state.actor(guid);
                let flags = actor.map_or(0, |actor| actor.flags);
                (
                    runtime.actor_move_speed_multiplier(guid) <= HEAD_HURT_MOVE_SPEED,
                    [
                        flags & THING_AF_DEAD != 0,
                        flags & THING_AF_STAKED != 0,
                        actor.is_some_and(re_game::RuntimeActorState::is_frenzied),
                    ],
                )
            })
            .unwrap_or_default();

        // A head without a hurt motion keeps resting as it was.
        let resting = if hurt { HEAD_HURT } else { HEAD_IDLE };
        if motions.resting != Some(resting)
            && self.status_bar_head_animation(index, resting).is_some()
        {
            motions.resting = Some(resting);
        }

        if motions
            .overlay
            .and_then(|overlay| overlay.ends_at_ms)
            .is_some_and(|ends_at_ms| time_ms >= ends_at_ms)
        {
            motions.overlay = None;
        }
        let mut start = None;
        let its_own = moments.iter().filter(|(member, _)| *member == guid);
        for (_, moment) in its_own {
            let mode = match moment {
                // A staked member or one in torpor does not flinch.
                HeadMoment::Impact if states[0] || states[1] => continue,
                HeadMoment::Impact => HEAD_IMPACT,
                HeadMoment::Bites => HEAD_BITE,
                HeadMoment::Drinks => HEAD_FEED,
                HeadMoment::LosesHumanity => HEAD_FRENZY,
                HeadMoment::LetsGo => {
                    start = None;
                    motions.overlay = None;
                    continue;
                }
            };
            start = Some(mode);
        }
        match motions.states {
            // A head that appears takes up the state its member is already in.
            None => {
                start = HEAD_STATE_MODES
                    .iter()
                    .zip(states)
                    .find_map(|(mode, state)| state.then_some(*mode))
                    .or(start);
            }
            Some(previous) => {
                for ((mode, was), is) in HEAD_STATE_MODES.iter().zip(previous).zip(states) {
                    if is && !was {
                        start = Some(*mode);
                    } else if was
                        && !is
                        && motions.overlay.is_some_and(|overlay| overlay.mode == *mode)
                    {
                        motions.overlay = None;
                    }
                }
            }
        }
        motions.states = Some(states);
        if let Some(mode) = start
            && let Some((animation, flags)) = self.status_bar_head_animation(index, mode)
        {
            let looping = flags & re_formats::MOTION_NO_LOOP == 0;
            let lets_go = !looping && flags & re_formats::MOTION_END_PAUSE == 0;
            let length_ms = (animation.duration_ms.max(0.0) * 1000.0
                / re_scene::NAD_ANIMATION_FRAMES_PER_SECOND) as u64;
            motions.overlay = Some(StatusBarHeadOverlay {
                mode,
                ends_at_ms: lets_go.then_some(time_ms + length_ms),
            });
            motions.showing = Some(mode);
            if let Some((renderer, scene)) = self.status_bar_heads_scene() {
                scene.set_model_animation_for_drawable_index_with_looping(
                    renderer.queue(),
                    index,
                    animation,
                    time_ms,
                    1.0,
                    looping,
                );
            }
        } else if motions.overlay.is_none()
            && motions.showing != motions.resting
            && let Some(mode) = motions.resting
        {
            motions.showing = Some(mode);
            if let Some((mut animation, _)) = self.status_bar_head_animation(index, mode)
                && let Some((renderer, scene)) = self.status_bar_heads_scene()
            {
                animation.no_fade_in = false;
                scene.set_model_animation_for_drawable_index_with_looping(
                    renderer.queue(),
                    index,
                    animation,
                    time_ms,
                    1.0,
                    true,
                );
            }
        }
        if let Some(slot) = self.status_bar_heads.motions.get_mut(index) {
            *slot = motions;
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
        let template_heads = std::mem::take(&mut self.status_bar_heads.template_heads);
        self.status_bar_heads = StatusBarHeadsState {
            party_count,
            heads,
            upload: None,
            motions: Vec::new(),
            moments: Vec::new(),
            template_heads,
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
        self.status_bar_heads.motions =
            vec![StatusBarHeadMotions::default(); upload.drawables.len()];
        self.status_bar_heads.upload = Some(upload);
    }

    /// The head's `mode` motion from its motion set, with the set's flags for it.
    fn status_bar_head_animation(
        &mut self,
        index: usize,
        mode: &str,
    ) -> Option<(re_scene::ModelAnimationUpload, u32)> {
        let (base, motion_set_name, entry_mode, animation_name, flags) = {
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
                entry.flags,
            )
        };
        if animation_name.eq_ignore_ascii_case("none") {
            return None;
        }
        self.cached_motion_animation(&base, &motion_set_name, &entry_mode, &animation_name)
            .map(|mut animation| {
                animation.no_fade_in = flags & re_formats::MOTION_NO_FADE_IN != 0;
                (animation, flags)
            })
    }
}
