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
            if let Some(action) = self.combat.shown_actions.get_mut(&render_guid) {
                action.pending_motion = Some((motion_set_mode, speed));
                return true;
            }
            let resolution = self.resolve_render_thing_motion_mode(render_guid, motion_set_mode);
            return self.apply_render_thing_motion_mode(render_guid, &resolution, speed);
        }
        let (motion_snapshots, started_at_ms) = match self.combat.shown_actions.remove(&render_guid)
        {
            Some(action) => (action.motion_snapshots, action.started_at_ms),
            None => (
                self.render_thing_animation_snapshots(render_guid),
                self.current_scene_animation_time_ms(),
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
            let seconds = duration_ms.max(0.0) / 1000.0 / speed.max(f32::EPSILON);
            re_core::clock::now() + Duration::from_secs_f32(seconds.min(3600.0))
        });
        self.combat.shown_actions.insert(
            render_guid,
            WindowShownAction {
                thing_guid,
                ends_at,
                started_at_ms,
                motion_snapshots,
                pending_motion: None,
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

    /// Takes a thing's action away and shows its motion again: the one played meanwhile if
    /// any, from its start, else the one that showed before, from where it was paused.
    pub(crate) fn end_shown_action(&mut self, thing_guid: i32) -> bool {
        let Ok(render_guid) = u32::try_from(thing_guid) else {
            return false;
        };
        let Some(action) = self.combat.shown_actions.remove(&render_guid) else {
            return false;
        };
        if let Some(runtime) = &mut self.script_runtime {
            runtime.end_thing_action(action.thing_guid);
        }
        if let Some((mode, speed)) = action.pending_motion {
            let motion_class = self.actor_locomotion_motion_class(action.thing_guid);
            let resolution =
                self.resolve_render_thing_locomotion_mode(render_guid, mode, motion_class);
            return self.apply_render_thing_motion_mode(render_guid, &resolution, speed);
        }
        let animation_time_ms = self.current_scene_animation_time_ms();
        let paused_ms = animation_time_ms.saturating_sub(action.started_at_ms);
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
        restored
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
            self.end_shown_action(thing_guid);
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
}
