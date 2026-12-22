//! The idles actors play now and then while they stand about.
//!
//! Every few seconds an actor standing about has a fair chance of an idle (stretching,
//! shifting its weight, looking round), with the weapon it carries; once one plays, the next
//! is a good while off. An idle plays on the motion channel: under an action a script plays
//! it waits, and starts as soon as the action is over. Walking, another motion, a hurt
//! reaction or an attack cut it short.

use super::*;

const IDLE_RETRY: Duration = Duration::from_secs(4);
const IDLE_AFTER_PLAYING: Duration = Duration::from_secs(30);
const IDLE_CHANCE: f32 = 0.2;

impl WindowShell {
    /// Weighs an idle for each actor whose time has come, and ends the idles that ran out.
    pub(crate) fn advance_actor_idles(&mut self) {
        let Some(runtime) = &self.script_runtime else {
            return;
        };
        let now = re_core::clock::now();
        let actors = runtime
            .world_state
            .actors
            .values()
            .filter(|actor| {
                actor.flags & THING_AF_DEAD == 0
                    && actor.flags2 & AI_ACTOR_DISPATCH_BLOCKED_FLAG2 == 0
            })
            .map(|actor| actor.guid)
            .collect::<Vec<_>>();
        for actor_guid in actors {
            self.finish_ended_actor_idle(actor_guid, now);
            self.weigh_actor_idle(actor_guid, now);
        }
    }

    /// Whether an idle plays on the actor now, or waits under an action to.
    pub(crate) fn actor_idle_shows(&self, actor_guid: i32) -> bool {
        self.combat
            .actor_idles
            .get(&actor_guid)
            .is_some_and(|idle| idle.playing.is_some())
    }

    /// Something else now plays on the actor's motion channel, in place of its idle.
    pub(crate) fn cancel_actor_idle(&mut self, actor_guid: i32, reason: &str) {
        let Some(playing) = self
            .combat
            .actor_idles
            .get_mut(&actor_guid)
            .and_then(|idle| idle.playing.take())
        else {
            return;
        };
        if reason != "ended" {
            self.console.runtime.print(format!(
                "actor_idle_cancel actor={} motion_mode={} waited={} reason={}",
                actor_guid,
                playing.motion_mode,
                playing.ends_at.is_none(),
                reason
            ));
        }
    }

    /// An action ended and the motion that waited under it started: if that was an idle,
    /// it now runs for its clip's length.
    pub(crate) fn start_waiting_idle(
        &mut self,
        render_guid: u32,
        motion_mode: i32,
        duration_ms: Option<f32>,
    ) {
        let now = re_core::clock::now();
        let t_ms = self.current_scene_animation_time_ms();
        let mut lines = Vec::new();
        for (&actor_guid, idle) in &mut self.combat.actor_idles {
            let Some(playing) = &mut idle.playing else {
                continue;
            };
            if playing.render_guid != render_guid || playing.ends_at.is_some() {
                continue;
            }
            match duration_ms.filter(|_| playing.motion_mode == motion_mode) {
                Some(duration_ms) => {
                    playing.ends_at = Some(now + idle_clip_duration(duration_ms));
                    lines.push(format!(
                        "actor_idle_start t_ms={t_ms} actor={actor_guid} motion_mode={motion_mode} duration_ms={duration_ms:.0}"
                    ));
                }
                None => {
                    lines.push(format!(
                        "actor_idle_cancel actor={actor_guid} motion_mode={} waited=true reason=replaced_under_action by_mode={motion_mode} started={}",
                        playing.motion_mode,
                        duration_ms.is_some()
                    ));
                    idle.playing = None;
                }
            }
        }
        for line in lines {
            self.console.runtime.print(line);
        }
    }

    /// An action over a playing idle ended after `paused` and the idle plays on from where
    /// it was: it runs through that much later.
    pub(crate) fn resume_paused_idle(&mut self, render_guid: u32, paused: Duration) {
        for idle in self.combat.actor_idles.values_mut() {
            if let Some(playing) = &mut idle.playing
                && playing.render_guid == render_guid
                && let Some(ends_at) = &mut playing.ends_at
            {
                *ends_at += paused;
            }
        }
    }

    fn weigh_actor_idle(&mut self, actor_guid: i32, now: Instant) {
        let idle = self.combat.actor_idles.entry(actor_guid).or_default();
        if idle
            .next_check_at
            .is_some_and(|next_check_at| now < next_check_at)
        {
            return;
        }
        if !self.actor_free_to_idle(actor_guid, now) {
            self.schedule_actor_idle_check(actor_guid, now + IDLE_RETRY);
            return;
        }
        let roll = self
            .script_runtime
            .as_mut()
            .map_or(1.0, |runtime| runtime.next_game_random_unit());
        if roll >= IDLE_CHANCE {
            self.schedule_actor_idle_check(actor_guid, now + IDLE_RETRY);
            return;
        }
        self.schedule_actor_idle_check(actor_guid, now + IDLE_AFTER_PLAYING);
        self.play_actor_idle(actor_guid, now);
    }

    fn schedule_actor_idle_check(&mut self, actor_guid: i32, at: Instant) {
        self.combat
            .actor_idles
            .entry(actor_guid)
            .or_default()
            .next_check_at = Some(at);
    }

    /// Whether nothing keeps the actor from an idle: it stands, and no attack, recovery or
    /// hold is on it.
    fn actor_free_to_idle(&self, actor_guid: i32, now: Instant) -> bool {
        if self.combat.pending_attacks.contains_key(&actor_guid)
            || self
                .combat
                .attack_follow_through_actors(now)
                .any(|guid| guid == actor_guid)
            || self
                .combat
                .action_recovery_until
                .get(&actor_guid)
                .is_some_and(|until| now < *until)
        {
            return false;
        }
        let Some(runtime) = &self.script_runtime else {
            return false;
        };
        if runtime.world_state.actor(actor_guid).is_none_or(|actor| {
            actor.flags & THING_AF_STAKED != 0
                || actor.flags2 & COMBAT_ACTOR_ACTION_LOCKED_FLAG2 != 0
        }) || runtime.actor_in_feeding(actor_guid)
        {
            return false;
        }
        // The player stands whenever they are not on the move: until they first move, no
        // stand has been played on them yet.
        if actor_guid == runtime.current_player_guid() {
            return self
                .player
                .as_ref()
                .and_then(|player| player.visual)
                .is_some_and(|visual| !Self::locomotion_motion_mode(visual.motion_mode));
        }
        runtime
            .world_state
            .thing(actor_guid)
            .and_then(|thing| thing.motion)
            .is_none_or(|motion| motion_mode_stands(motion.motion_set_mode))
    }

    /// Plays the idle for the weapon the actor carries, or the plain one when its set has
    /// none for it. Under an action it waits for the action to end.
    fn play_actor_idle(&mut self, actor_guid: i32, now: Instant) {
        let Some(render_guid) = self.render_motion_thing_guid_for_actor(actor_guid) else {
            return;
        };
        let motion_class = self.actor_locomotion_motion_class(actor_guid);
        let Some(resolution) = [MOTION_IDLE + motion_class, MOTION_IDLE]
            .into_iter()
            .map(|mode| self.resolve_render_thing_motion_mode(render_guid, mode))
            .find(|resolution| resolution.animation_name != "none")
        else {
            return;
        };
        let motion_mode = resolution.motion_set_mode;
        let ends_at = if self.render_thing_shows_action(render_guid) {
            self.defer_render_thing_motion(render_guid, motion_mode, 1.0);
            None
        } else {
            let Some(duration_ms) =
                self.play_render_thing_motion_mode(render_guid, &resolution, 1.0)
            else {
                return;
            };
            Some(now + idle_clip_duration(duration_ms))
        };
        let t_ms = self.current_scene_animation_time_ms();
        self.console.runtime.print(format!(
            "actor_idle t_ms={} actor={} motion_mode={} motion_anim={} waits_for_action={}",
            t_ms,
            actor_guid,
            motion_mode,
            resolution.animation_name,
            ends_at.is_none()
        ));
        self.combat
            .actor_idles
            .entry(actor_guid)
            .or_default()
            .playing = Some(WindowPlayingIdle {
            render_guid,
            motion_mode,
            ends_at,
        });
        // The player's stand starts again once the idle has run through.
        if let Some(visual) = self
            .player
            .as_mut()
            .and_then(|player| player.visual.as_mut())
            .filter(|visual| visual.thing_guid == render_guid)
        {
            visual.motion_mode = motion_mode;
        }
    }

    /// Once an idle has run through, the actor stands again (or takes up the motion a
    /// script gave it).
    fn finish_ended_actor_idle(&mut self, actor_guid: i32, now: Instant) {
        let Some(playing) = self
            .combat
            .actor_idles
            .get(&actor_guid)
            .and_then(|idle| idle.playing)
        else {
            return;
        };
        // Under an action the idle is paused where it was, and plays on once the action ends.
        if playing.ends_at.is_none_or(|ends_at| now < ends_at)
            || self.render_thing_shows_action(playing.render_guid)
        {
            return;
        }
        self.cancel_actor_idle(actor_guid, "ended");
        let t_ms = self.current_scene_animation_time_ms();
        self.console.runtime.print(format!(
            "actor_idle_end t_ms={} actor={actor_guid} motion_mode={}",
            t_ms, playing.motion_mode
        ));
        if self.combat.pending_attacks.contains_key(&actor_guid)
            || self
                .combat
                .pending_motion_restores
                .iter()
                .any(|restore| restore.actor_guid == actor_guid)
        {
            return;
        }
        let is_player = self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.current_player_guid() == actor_guid);
        if is_player {
            self.set_player_visual_motion_mode(MOTION_STAND, 1.0);
            return;
        }
        let motion = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.thing(actor_guid))
            .and_then(|thing| thing.motion);
        if self.render_thing_shows_action(playing.render_guid) {
            if let Some(motion) = motion {
                self.defer_render_thing_motion(
                    playing.render_guid,
                    motion.motion_set_mode,
                    script_motion_render_speed(f32::from_bits(motion.speed_bits)),
                );
            }
            return;
        }
        if motion.is_some() {
            self.play_render_thing_motion_channel(actor_guid, playing.render_guid);
        } else {
            let resolution =
                self.resolve_render_thing_motion_mode(playing.render_guid, MOTION_STAND);
            self.apply_render_thing_motion_mode(playing.render_guid, &resolution, 1.0);
        }
    }
}

/// Standing, with or without a weapon, or idling already.
fn motion_mode_stands(motion_mode: i32) -> bool {
    (MOTION_STAND..MOTION_IDLE + 16).contains(&motion_mode)
}

fn idle_clip_duration(duration_ms: f32) -> Duration {
    Duration::from_secs_f32((duration_ms / 1000.0).clamp(0.0, 60.0))
}
