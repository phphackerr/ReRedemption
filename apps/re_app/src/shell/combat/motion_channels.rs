//! The two channels a model's motions play on.
//!
//! A thing's motion (walking, standing, talking) and its action play on separate channels.
//! While it has an action, the action is what shows and the motion waits, paused where it
//! was. It shows again, fading in over the action's pose, once the action is stopped,
//! replaced by an attack or reaction, or, for a clip that neither loops nor holds its last
//! frame, once the clip ends.

use super::*;

/// An action a script put on a model, shown over its motion.
#[derive(Debug, Clone)]
pub(crate) struct WindowShownAction {
    pub(crate) thing_guid: i32,
    /// When a clip that runs out ends the action; none while it loops or holds.
    pub(crate) ends_at: Option<Instant>,
    /// The scene animation time the action began at, which the motion was paused at.
    pub(crate) started_at_ms: u64,
    /// What the motion channel showed when the action began, to carry on from once it ends.
    pub(crate) motion_snapshots: Vec<re_render::SceneModelAnimationSnapshot>,
    /// A motion played while the action showed, to start once it ends instead.
    pub(crate) pending_motion: Option<(i32, f32)>,
}

impl WindowShell {
    /// Plays a script's motion set mode on the motion or the action channel of a thing.
    pub(crate) fn play_scripted_motion_set_mode(
        &mut self,
        thing_guid: i32,
        motion_set_mode: i32,
        motion: bool,
        speed: f32,
    ) -> bool {
        let Ok(render_guid) = u32::try_from(thing_guid) else {
            return false;
        };
        if motion {
            self.cancel_actor_idle(thing_guid, "scripted_motion");
            self.forget_player_walk(thing_guid);
            if let Some(action) = self.combat.shown_actions.get_mut(&render_guid) {
                action.pending_motion = Some((motion_set_mode, speed));
                return true;
            }
            let resolution = self.resolve_render_thing_motion_mode(render_guid, motion_set_mode);
            return self.apply_render_thing_motion_mode(render_guid, &resolution, speed);
        }
        // A new action leaves the motion channel be: a motion still waiting under the old
        // action waits under the new one.
        let (motion_snapshots, started_at_ms, pending_motion) =
            match self.combat.shown_actions.remove(&render_guid) {
                Some(action) => (
                    action.motion_snapshots,
                    action.started_at_ms,
                    action.pending_motion,
                ),
                None => (
                    self.render_thing_animation_snapshots(render_guid),
                    self.current_scene_animation_time_ms(),
                    None,
                ),
            };
        let resolution = self.resolve_render_thing_motion_mode(render_guid, motion_set_mode);
        let Some(duration_ms) = self.play_render_thing_motion_mode(render_guid, &resolution, speed)
        else {
            return false;
        };
        let runs_out = resolution.flags & re_formats::MOTION_NO_LOOP != 0
            && resolution.flags & re_formats::MOTION_END_PAUSE == 0;
        let ends_at = runs_out.then(|| {
            let seconds = (duration_ms / 1000.0).clamp(0.0, 3600.0);
            re_core::clock::now() + Duration::from_secs_f32(seconds)
        });
        let t_ms = self.current_scene_animation_time_ms();
        self.console.runtime.print(format!(
            "shown_action_start t_ms={} thing={} mode={} motion_set={} motion_anim={} flags={:#x} duration_ms={:.0} runs_out={}",
            t_ms,
            thing_guid,
            motion_set_mode,
            resolution.motion_set_name,
            resolution.animation_name,
            resolution.flags,
            duration_ms,
            runs_out
        ));
        self.combat.shown_actions.insert(
            render_guid,
            WindowShownAction {
                thing_guid,
                ends_at,
                started_at_ms,
                motion_snapshots,
                pending_motion,
            },
        );
        true
    }

    /// Whether an action shows over the motion of this rendered thing, so a motion played on
    /// it now has to wait.
    pub(crate) fn render_thing_shows_action(&self, render_guid: u32) -> bool {
        self.combat.shown_actions.contains_key(&render_guid)
    }

    /// Notes a motion played on a thing that shows an action, to start once the action ends.
    pub(crate) fn defer_render_thing_motion(&mut self, render_guid: u32, mode: i32, speed: f32) {
        if let Some(action) = self.combat.shown_actions.get_mut(&render_guid) {
            action.pending_motion = Some((mode, speed));
        }
    }

    /// Plays a thing's channels again on a model just rebuilt under it: its motion, and over
    /// that the action it shows, if any, which then resumes onto the motion as it is now.
    pub(crate) fn replay_render_thing_channels(&mut self, thing_guid: i32, render_guid: u32) {
        let Some(action) = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.thing(thing_guid))
            .map(|thing| thing.action)
        else {
            return;
        };
        self.play_render_thing_motion_channel(thing_guid, render_guid);
        // An action the window does not show yet is still on its way, and takes its own
        // snapshot of the motion once it arrives.
        let Some(action) = action.filter(|_| self.render_thing_shows_action(render_guid)) else {
            return;
        };
        let motion_snapshots = self.render_thing_animation_snapshots(render_guid);
        let started_at_ms = self.current_scene_animation_time_ms();
        if let Some(shown) = self.combat.shown_actions.get_mut(&render_guid) {
            shown.motion_snapshots = motion_snapshots;
            shown.started_at_ms = started_at_ms;
        }
        let resolution = self.resolve_render_thing_motion_mode(render_guid, action.motion_set_mode);
        let _ = self.play_render_thing_motion_mode(
            render_guid,
            &resolution,
            script_motion_render_speed(f32::from_bits(action.speed_bits)),
        );
    }

    /// The weapon changed under an action: the action plays on, and the motion, now from the
    /// new weapon's set, starts in place of the paused one once the action ends.
    pub(crate) fn defer_motion_after_weapon_change(&mut self, actor_guid: i32, render_guid: u32) {
        let Some(motion) = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.thing(actor_guid))
            .and_then(|thing| thing.motion)
        else {
            return;
        };
        let weapon_drawable_index = self
            .scene_plan
            .as_ref()
            .and_then(|plan| re_scene::actor_weapon_drawable_index(plan, render_guid));
        let Some(action) = self.combat.shown_actions.get_mut(&render_guid) else {
            return;
        };
        if action.pending_motion.is_some() {
            return;
        }
        // The paused motion's own pace, as the body played it.
        let speed = action
            .motion_snapshots
            .iter()
            .find(|snapshot| Some(snapshot.drawable_index) != weapon_drawable_index)
            .map(|snapshot| snapshot.animation_speed)
            .unwrap_or_else(|| script_motion_render_speed(f32::from_bits(motion.speed_bits)));
        action.pending_motion = Some((motion.motion_set_mode, speed));
    }

    /// Takes a thing's action away and shows its motion again: the one played meanwhile if
    /// any, from its start, else the one that showed before, from where it was paused.
    pub(crate) fn end_shown_action(&mut self, thing_guid: i32, reason: &str) -> bool {
        let Ok(render_guid) = u32::try_from(thing_guid) else {
            return false;
        };
        let Some(action) = self.combat.shown_actions.remove(&render_guid) else {
            return false;
        };
        if let Some(runtime) = &mut self.script_runtime {
            runtime.end_thing_action(action.thing_guid);
        }
        let t_ms = self.current_scene_animation_time_ms();
        self.console.runtime.print(format!(
            "shown_action_end t_ms={} thing={} reason={} waiting_motion={}",
            t_ms,
            action.thing_guid,
            reason,
            action
                .pending_motion
                .map_or_else(|| "none".to_owned(), |(mode, _)| mode.to_string())
        ));
        if let Some((mode, speed)) = action.pending_motion {
            let motion_class = self.actor_locomotion_motion_class(action.thing_guid);
            let resolution =
                self.resolve_render_thing_locomotion_mode(render_guid, mode, motion_class);
            let duration_ms = self.play_render_thing_motion_mode(render_guid, &resolution, speed);
            self.start_waiting_idle(render_guid, mode, duration_ms);
            return duration_ms.is_some();
        }
        let motion_stopped = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.thing(action.thing_guid))
            .is_some_and(|thing| thing.stopped_motion && thing.motion.is_none());
        if motion_stopped {
            return self.show_rest_pose(render_guid, true);
        }
        let animation_time_ms = self.current_scene_animation_time_ms();
        let paused_ms = animation_time_ms.saturating_sub(action.started_at_ms);
        self.resume_paused_idle(render_guid, Duration::from_millis(paused_ms));
        let (Some(renderer), Some(scene_renderer)) = (&self.renderer, &mut self.scene_renderer)
        else {
            return false;
        };
        let mut restored = false;
        for snapshot in &action.motion_snapshots {
            restored |= scene_renderer.resume_model_animation_snapshot(
                renderer.queue(),
                snapshot,
                animation_time_ms,
                paused_ms,
            );
        }
        // Nothing showed under the action when it began: start the motion afresh.
        restored || self.play_render_thing_motion_channel(action.thing_guid, render_guid)
    }

    /// Starts what a thing's motion channel holds on its model; for the player with none,
    /// the walk or stand it shows.
    pub(crate) fn play_render_thing_motion_channel(
        &mut self,
        thing_guid: i32,
        render_guid: u32,
    ) -> bool {
        let motion = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.thing(thing_guid))
            .and_then(|thing| thing.motion);
        if let Some(motion) = motion {
            let resolution =
                self.resolve_render_thing_motion_mode(render_guid, motion.motion_set_mode);
            return self.apply_render_thing_motion_mode(
                render_guid,
                &resolution,
                script_motion_render_speed(f32::from_bits(motion.speed_bits)),
            );
        }
        let Some((mode, speed)) = self
            .player
            .as_ref()
            .and_then(|player| player.visual.as_ref())
            .filter(|visual| visual.thing_guid == render_guid)
            .map(|visual| (visual.motion_mode, visual.motion_speed))
        else {
            return false;
        };
        let motion_class = self.actor_locomotion_motion_class(thing_guid);
        let resolution = self.resolve_render_thing_locomotion_mode(render_guid, mode, motion_class);
        self.apply_render_thing_motion_mode(render_guid, &resolution, speed)
    }

    /// Something other than a script's action now plays on the actor (an attack, a hurt
    /// reaction, a cast), which takes the action's place.
    pub(crate) fn replace_shown_action(&mut self, actor_guid: i32) {
        let Some(render_guid) = self.render_motion_thing_guid_for_actor(actor_guid) else {
            return;
        };
        if let Some(action) = self.combat.shown_actions.remove(&render_guid)
            && let Some(runtime) = &mut self.script_runtime
        {
            runtime.end_thing_action(action.thing_guid);
        }
    }

    /// Ends the actions whose clips have run out.
    pub(crate) fn advance_shown_actions(&mut self) {
        let now = re_core::clock::now();
        let ended = self
            .combat
            .shown_actions
            .values()
            .filter(|action| action.ends_at.is_some_and(|ends_at| now >= ends_at))
            .map(|action| action.thing_guid)
            .collect::<Vec<_>>();
        for thing_guid in ended {
            self.end_shown_action(thing_guid, "clip_ran_out");
        }
    }

    fn render_thing_animation_snapshots(
        &self,
        render_guid: u32,
    ) -> Vec<re_render::SceneModelAnimationSnapshot> {
        self.scene_renderer
            .as_ref()
            .map(|scene_renderer| {
                scene_renderer
                    .model_animation_snapshots()
                    .into_iter()
                    .filter(|snapshot| snapshot.thing_guid == render_guid)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// With its motion stopped and no action, a model has nothing to play and drops at once
    /// to its rest pose.
    pub(crate) fn show_rest_pose_unless_acting(&mut self, thing_guid: i32) -> bool {
        let Ok(render_guid) = u32::try_from(thing_guid) else {
            return false;
        };
        if self.render_thing_shows_action(render_guid) {
            return false;
        }
        self.show_rest_pose(render_guid, false)
    }

    /// Shows a model in its rest pose: every bone at its resting place, unturned.
    fn show_rest_pose(&mut self, render_guid: u32, fade_in: bool) -> bool {
        let snapshots = self.render_thing_animation_snapshots(render_guid);
        let animation_time_ms = self.current_scene_animation_time_ms();
        let (Some(renderer), Some(scene_renderer)) = (&self.renderer, &mut self.scene_renderer)
        else {
            return false;
        };
        let mut shown = false;
        for snapshot in snapshots {
            let animation = rest_pose_animation(&snapshot.animation, fade_in);
            shown |= scene_renderer.set_model_animation_for_drawable_index_with_looping(
                renderer.queue(),
                snapshot.drawable_index,
                animation,
                animation_time_ms,
                1.0,
                false,
            );
        }
        shown
    }
}

/// A clip that holds a model in its rest pose, made from one it plays.
pub(crate) fn rest_pose_animation(
    animation: &re_scene::ModelAnimationUpload,
    fade_in: bool,
) -> re_scene::ModelAnimationUpload {
    re_scene::ModelAnimationUpload {
        name: "rest".to_owned(),
        duration_ms: 0.0,
        event_tags: Vec::new(),
        tracks: Vec::new(),
        hold_first_frame: false,
        plays_once: false,
        no_fade_in: !fade_in,
        ..animation.clone()
    }
}
