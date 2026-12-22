//! Remaining combat-time actions.

use super::*;

pub(crate) fn shift_instant_ms(value: Instant, milliseconds: i32) -> Option<Instant> {
    if milliseconds >= 0 {
        value.checked_add(Duration::from_millis(milliseconds as u64))
    } else {
        value.checked_sub(Duration::from_millis(milliseconds.unsigned_abs() as u64))
    }
}

impl WindowShell {
    pub(crate) fn advance_majesty_state(&mut self) {
        let swinging_actors = self
            .combat
            .pending_attacks
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        let discipline_casting_actors = self
            .active_discipline_casts
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        let effects = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            script_runtime.advance_majesty_state(
                re_core::clock::now(),
                self.player.as_ref().map(|player| &player.collision),
                &swinging_actors,
                &discipline_casting_actors,
            )
        };
        self.apply_window_script_effects("ai_majesty", effects);
    }

    pub(crate) fn locomotion_motion_mode(motion_mode: i32) -> bool {
        matches!(motion_mode, MOTION_WALK | MOTION_RUN | MOTION_LIMP)
    }

    pub(crate) fn advance_pending_motion_restores(&mut self) {
        let now = re_core::clock::now();
        let mut ready = Vec::new();
        let mut pending = Vec::new();
        for restore in self.combat.pending_motion_restores.drain(..) {
            if now >= restore.restore_at {
                ready.push(restore);
            } else {
                pending.push(restore);
            }
        }
        self.combat.pending_motion_restores = pending;
        for restore in ready {
            match restore.pending_motion {
                Some((motion_mode, speed)) => {
                    let resolution =
                        self.resolve_actor_motion_mode(restore.actor_guid, motion_mode);
                    self.apply_actor_motion_animation(restore.actor_guid, &resolution, speed);
                }
                None => {
                    self.restore_actor_default_animation(restore.actor_guid, COMBAT_MOTION_SPEED);
                }
            }
        }
    }

    pub(crate) fn resolve_actor_motion_mode(
        &self,
        actor_guid: i32,
        motion_set_mode: i32,
    ) -> WindowMotionModeResolution {
        let Some(render_thing_guid) = self.render_motion_thing_guid_for_actor(actor_guid) else {
            return WindowMotionModeResolution::new(motion_set_mode);
        };
        let motion_class = self.actor_locomotion_motion_class(actor_guid);
        self.resolve_render_thing_locomotion_mode(render_thing_guid, motion_set_mode, motion_class)
    }

    /// Finds the clip of an attack motion on an actor; a motion set without it swings the
    /// sword instead.
    pub(crate) fn resolve_actor_attack_motion_mode(
        &self,
        actor_guid: i32,
        motion_mode: i32,
    ) -> WindowMotionModeResolution {
        let resolution = self.resolve_actor_motion_mode(actor_guid, motion_mode);
        if resolution.animation_name != "none" || motion_mode == MOTION_SWORDSLASH {
            return resolution;
        }
        self.resolve_actor_motion_mode(actor_guid, MOTION_SWORDSLASH)
    }

    /// The weapon's motion group for an actor's walking, running and standing. Only the
    /// player's is followed for now: other actors carry it only while they have no order or
    /// are fighting, which is not told apart here.
    pub(crate) fn actor_locomotion_motion_class(&self, actor_guid: i32) -> i32 {
        self.script_runtime
            .as_ref()
            .filter(|runtime| runtime.current_player_guid() == actor_guid)
            .map_or(0, |runtime| runtime.actor_weapon_motion_class(actor_guid))
    }

    /// Walking, running, standing and limping follow the weapon carried (`motion_class` added
    /// to the mode). A motion set without that motion falls back to the plain mode, then to
    /// walking with the weapon, then to walking.
    pub(crate) fn resolve_render_thing_locomotion_mode(
        &self,
        render_thing_guid: u32,
        motion_set_mode: i32,
        motion_class: i32,
    ) -> WindowMotionModeResolution {
        if motion_class <= 0
            || !matches!(
                motion_set_mode,
                MOTION_WALK | MOTION_RUN | MOTION_STAND | MOTION_LIMP
            )
        {
            return self.resolve_render_thing_motion_mode(render_thing_guid, motion_set_mode);
        }
        let candidates = [
            motion_set_mode + motion_class,
            motion_set_mode,
            MOTION_WALK + motion_class,
            MOTION_WALK,
        ];
        candidates
            .into_iter()
            .map(|mode| self.resolve_render_thing_motion_mode(render_thing_guid, mode))
            .find(|resolution| resolution.animation_name != "none")
            .unwrap_or_else(|| {
                self.resolve_render_thing_motion_mode(render_thing_guid, motion_set_mode)
            })
    }

    pub(crate) fn resolve_render_thing_motion_mode(
        &self,
        render_thing_guid: u32,
        motion_set_mode: i32,
    ) -> WindowMotionModeResolution {
        let Some(drawable_index) = self.scene_upload.as_ref().and_then(|upload| {
            upload
                .drawables
                .iter()
                .position(|drawable| drawable.thing_guid == render_thing_guid)
        }) else {
            return WindowMotionModeResolution::new(motion_set_mode);
        };
        self.resolve_render_drawable_motion_mode(drawable_index, motion_set_mode)
    }

    pub(crate) fn resolve_render_drawable_motion_mode(
        &self,
        drawable_index: usize,
        motion_set_mode: i32,
    ) -> WindowMotionModeResolution {
        let mut resolution = WindowMotionModeResolution::new(motion_set_mode);
        let Some(motion_set) = self
            .scene_upload
            .as_ref()
            .and_then(|upload| upload.drawables.get(drawable_index))
            .and_then(|drawable| drawable.motion_set.as_ref())
        else {
            return resolution;
        };
        resolution.motion_set_name = motion_set.name.clone();
        if resolution.mode_name == "unknown" {
            return resolution;
        }
        if let Some(motion) = motion_set
            .motions
            .iter()
            .find(|motion| re_scene::motion_mode_matches(&motion.mode, &resolution.mode_name))
        {
            resolution.entry_mode = motion.mode.clone();
            resolution.animation_name = motion.animation_name.clone();
            resolution.flags = motion.flags;
        } else if motion_set_mode == MOTION_LIMP
            && let Some(motion) = motion_set
                .motions
                .iter()
                .find(|motion| re_scene::motion_mode_matches(&motion.mode, "walk"))
        {
            // The actor limp lookup falls back through the normal walk mode
            // when the current motion set has no dedicated limp entry.
            resolution.entry_mode = motion.mode.clone();
            resolution.animation_name = motion.animation_name.clone();
            resolution.flags = motion.flags;
        }
        resolution
    }

    pub(crate) fn render_motion_thing_guid_for_actor(&self, actor_guid: i32) -> Option<u32> {
        let upload = self.scene_upload.as_ref()?;
        if self
            .script_runtime
            .as_ref()
            .is_some_and(|script_runtime| script_runtime.current_player_guid() == actor_guid)
        {
            let visual_thing_guid = self
                .player
                .as_ref()
                .and_then(|player| player.visual.as_ref())
                .map(|visual| visual.thing_guid);
            if let Some(visual_thing_guid) = visual_thing_guid
                && upload
                    .drawables
                    .iter()
                    .any(|drawable| drawable.thing_guid == visual_thing_guid)
            {
                return Some(visual_thing_guid);
            }
        }
        if let Ok(actor_thing_guid) = u32::try_from(actor_guid)
            && upload
                .drawables
                .iter()
                .any(|drawable| drawable.thing_guid == actor_thing_guid)
        {
            return Some(actor_thing_guid);
        }
        None
    }

    pub(crate) fn apply_actor_motion_animation(
        &mut self,
        actor_guid: i32,
        motion_resolution: &WindowMotionModeResolution,
        speed: f32,
    ) -> bool {
        self.forget_player_walk(actor_guid);
        let Some(animation) = self.load_actor_motion_animation(actor_guid, motion_resolution)
        else {
            return false;
        };
        let Some(thing_guid) = self.render_motion_thing_guid_for_actor(actor_guid) else {
            return false;
        };
        self.replace_shown_action(actor_guid);
        let speed = self.motion_entry_speed(motion_resolution, speed);
        // A death plays once and stays down, a blow plays once: each clip loops only when
        // its motion set entry lets it.
        self.apply_render_thing_motion_animation(
            thing_guid,
            animation,
            speed,
            motion_resolution.loops(),
        )
    }

    /// Something other than the player's own walking now shows on the actor: should that be
    /// the player, the next walk or stand starts its clip anew.
    pub(crate) fn forget_player_walk(&mut self, actor_guid: i32) {
        let is_player = self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.current_player_guid() == actor_guid);
        if is_player
            && let Some(visual) = self
                .player
                .as_mut()
                .and_then(|player| player.visual.as_mut())
        {
            visual.motion_mode = 0;
        }
    }

    /// The speed a clip plays at. One whose motion set entry is variable plays a little
    /// faster or slower each time it starts, by up to a quarter either way.
    pub(crate) fn motion_entry_speed(
        &mut self,
        motion_resolution: &WindowMotionModeResolution,
        speed: f32,
    ) -> f32 {
        if motion_resolution.flags & re_formats::MOTION_VARIABLE == 0 {
            return speed;
        }
        let Some(unit) = self
            .script_runtime
            .as_mut()
            .map(|runtime| runtime.next_game_random_unit())
        else {
            return speed;
        };
        speed + (unit * 0.5 - 0.25) * speed
    }

    pub(crate) fn apply_render_thing_motion_animation(
        &mut self,
        thing_guid: u32,
        animation: re_scene::ModelAnimationUpload,
        speed: f32,
        looping: bool,
    ) -> bool {
        let animation_time_ms = self.current_scene_animation_time_ms();
        let (Some(renderer), Some(scene_renderer)) = (&self.renderer, &mut self.scene_renderer)
        else {
            return false;
        };
        scene_renderer.set_model_animation_for_thing_guid_with_looping(
            renderer.queue(),
            thing_guid,
            animation,
            animation_time_ms,
            speed,
            looping,
        )
    }

    pub(crate) fn apply_render_drawable_motion_animation(
        &mut self,
        drawable_index: usize,
        animation: re_scene::ModelAnimationUpload,
        speed: f32,
        looping: bool,
    ) -> bool {
        let animation_time_ms = self.current_scene_animation_time_ms();
        let (Some(renderer), Some(scene_renderer)) = (&self.renderer, &mut self.scene_renderer)
        else {
            return false;
        };
        scene_renderer.set_model_animation_for_drawable_index_with_looping(
            renderer.queue(),
            drawable_index,
            animation,
            animation_time_ms,
            speed,
            looping,
        )
    }

    /// Plays a motion set mode on a thing, its head and its weapon. Each clip loops or not as
    /// its own motion set entry says, whichever channel the mode was asked on.
    pub(crate) fn apply_render_thing_motion_mode(
        &mut self,
        thing_guid: u32,
        motion_resolution: &WindowMotionModeResolution,
        speed: f32,
    ) -> bool {
        self.play_render_thing_motion_mode(thing_guid, motion_resolution, speed)
            .is_some()
    }

    /// Plays a motion set mode on a thing like `apply_render_thing_motion_mode`; once
    /// something started, returns how long the body's clip takes to play through once, in ms.
    pub(crate) fn play_render_thing_motion_mode(
        &mut self,
        thing_guid: u32,
        motion_resolution: &WindowMotionModeResolution,
        speed: f32,
    ) -> Option<f32> {
        let animation = self.load_render_thing_motion_animation(thing_guid, motion_resolution)?;
        let speed = self.motion_entry_speed(motion_resolution, speed);
        let duration_ms = animation.duration_ms.max(0.0) * 1000.0
            / re_scene::NAD_ANIMATION_FRAMES_PER_SECOND
            / speed.max(f32::EPSILON);
        let body_started = self.apply_render_thing_motion_animation(
            thing_guid,
            animation,
            speed,
            motion_resolution.loops(),
        );
        let head_started = self.apply_player_head_motion_mode(
            thing_guid,
            motion_resolution.motion_set_mode,
            speed,
        );
        let weapon_started = self.apply_actor_weapon_motion_mode(
            thing_guid,
            motion_resolution.motion_set_mode,
            speed,
        );
        (body_started || head_started || weapon_started).then_some(duration_ms)
    }

    pub(crate) fn apply_player_head_motion_mode(
        &mut self,
        thing_guid: u32,
        motion_set_mode: i32,
        speed: f32,
    ) -> bool {
        let head_drawable_index = self.scene_plan.as_ref().and_then(|plan| {
            plan.instances
                .iter()
                .find(|instance| instance.thing_guid == thing_guid)
                .and_then(|instance| instance.head_drawable_index)
                .and_then(|index| usize::try_from(index).ok())
        });
        let Some(head_drawable_index) = head_drawable_index else {
            return false;
        };
        let resolution =
            self.resolve_render_drawable_motion_mode(head_drawable_index, motion_set_mode);
        let Some(animation) =
            self.load_render_drawable_motion_animation(head_drawable_index, &resolution)
        else {
            return false;
        };
        self.apply_render_drawable_motion_animation(
            head_drawable_index,
            animation,
            speed,
            resolution.loops(),
        )
    }

    /// Lays an actor down with a motion of dying. Returns the motion it took.
    pub(crate) fn play_actor_death_motion(&mut self, actor_guid: i32, motion_mode: i32) -> i32 {
        if self.death_ends_feeding(actor_guid) {
            return MOTION_DEATH_DRAINED;
        }
        let motion_mode = [motion_mode, MOTION_DEATHSLOW, MOTION_DEATHQUICK]
            .into_iter()
            .find(|&mode| self.actor_has_motion(actor_guid, mode))
            .unwrap_or(MOTION_DEATHSLOW);
        self.cancel_actor_idle(actor_guid, "reaction");
        self.combat
            .pending_motion_restores
            .retain(|restore| restore.actor_guid != actor_guid);
        self.combat.flinch_ends_at.remove(&actor_guid);
        self.play_actor_reaction_clip(actor_guid, motion_mode);
        motion_mode
    }

    /// Makes an actor flinch from a wound. The flinch breaks off the blow or the cast the
    /// actor was about, and until it is over the actor neither strikes nor walks.
    pub(crate) fn play_actor_flinch(&mut self, actor_guid: i32, now: Instant) {
        self.stop_feeding_of(actor_guid, true);
        let weapon_class = self
            .script_runtime
            .as_ref()
            .map_or(0, |runtime| runtime.actor_weapon_motion_class(actor_guid));
        // A flinch made for the weapon in hand, or else the plain one.
        let motion_mode = [MOTION_HURT + weapon_class, MOTION_HURT]
            .into_iter()
            .find(|&mode| {
                self.resolve_actor_motion_mode(actor_guid, mode)
                    .animation_name
                    != "none"
            });
        if let Some(runtime) = &mut self.script_runtime {
            runtime.halt_actor_walk(actor_guid);
        }
        let Some(motion_mode) = motion_mode else {
            return;
        };
        if self.play_actor_interruption(actor_guid, motion_mode, "flinch", now) {
            self.status_bar_head_impact(actor_guid);
        }
    }

    /// Breaks off the blow or the cast an actor is about with a motion, until the end of which
    /// it neither strikes nor walks. Returns whether the motion started.
    pub(crate) fn play_actor_interruption(
        &mut self,
        actor_guid: i32,
        motion_mode: i32,
        reason: &'static str,
        now: Instant,
    ) -> bool {
        let interrupts_clip = self.combat.pending_attacks.contains_key(&actor_guid)
            || self.active_discipline_casts.contains_key(&actor_guid)
            || self
                .combat
                .pending_motion_restores
                .iter()
                .any(|restore| restore.actor_guid == actor_guid);
        self.cancel_actor_discipline_cast(actor_guid, reason);
        if self.combat.clear_pending_attack(actor_guid) {
            self.end_actor_weapon_throw(actor_guid);
        }
        let is_player = self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.current_player_guid() == actor_guid);
        if is_player && self.game_control.pending_attack_target.is_none() {
            self.game_control.reset();
        }
        self.combat
            .pending_motion_restores
            .retain(|restore| restore.actor_guid != actor_guid);
        let (started, ends_at) = if interrupts_clip {
            self.cancel_actor_idle(actor_guid, "reaction");
            let (started, duration) = self.play_actor_reaction_clip(actor_guid, motion_mode);
            let ends_at = duration.filter(|_| started).map(|duration| now + duration);
            if ends_at.is_some() {
                self.finish_attack_clip(actor_guid, ends_at);
            }
            (started, ends_at)
        } else {
            self.play_actor_flinch_over_motion(actor_guid, motion_mode)
        };
        if let Some(ends_at) = ends_at {
            self.combat
                .action_recovery_until
                .insert(actor_guid, ends_at);
            self.combat.flinch_ends_at.insert(actor_guid, ends_at);
        }
        started
    }

    /// Plays a flinch as an action over what the actor shows, which carries on afterwards.
    /// It takes the place of an action a script gave the actor. Returns whether it started
    /// and when it ends.
    fn play_actor_flinch_over_motion(
        &mut self,
        actor_guid: i32,
        motion_mode: i32,
    ) -> (bool, Option<Instant>) {
        let Some(render_guid) = self.render_motion_thing_guid_for_actor(actor_guid) else {
            return (false, None);
        };
        let Ok(thing_guid) = i32::try_from(render_guid) else {
            return (false, None);
        };
        if let Some(runtime) = &mut self.script_runtime {
            runtime.end_thing_action(thing_guid);
        }
        let started =
            self.play_scripted_motion_set_mode(thing_guid, motion_mode, false, COMBAT_MOTION_SPEED);
        let ends_at = self
            .combat
            .shown_actions
            .get(&render_guid)
            .filter(|_| started)
            .and_then(|action| action.ends_at);
        (started, ends_at)
    }

    pub(crate) fn player_flinches(&self, now: Instant) -> bool {
        self.script_runtime.as_ref().is_some_and(|runtime| {
            self.combat
                .flinch_ends_at
                .get(&runtime.current_player_guid())
                .is_some_and(|&ends_at| now < ends_at)
        })
    }

    /// Plays a clip on an actor at once. Returns whether it started and how long it lasts.
    pub(crate) fn play_actor_reaction_clip(
        &mut self,
        actor_guid: i32,
        motion_mode: i32,
    ) -> (bool, Option<Duration>) {
        let motion_resolution = self.resolve_actor_motion_mode(actor_guid, motion_mode);
        let duration = self
            .load_actor_motion_animation(actor_guid, &motion_resolution)
            .and_then(|animation| clip_play_duration(&animation, COMBAT_MOTION_SPEED));
        let motion_clip_started =
            self.apply_actor_motion_animation(actor_guid, &motion_resolution, COMBAT_MOTION_SPEED);
        let motion_started = self.script_runtime.as_mut().is_some_and(|script_runtime| {
            script_runtime.play_actor_motion_set_mode(
                actor_guid,
                motion_mode,
                true,
                COMBAT_MOTION_SPEED,
            )
        });
        self.console.runtime.print(format!(
            "combat_reaction actor={} motion_mode={} motion_name={} motion_set={} motion_entry={} motion_anim={} duration_ms={} motion_clip_started={} motion_started={}",
            actor_guid,
            motion_mode,
            motion_resolution.mode_name,
            motion_resolution.motion_set_name,
            motion_resolution.entry_mode,
            motion_resolution.animation_name,
            duration.map_or(0, |duration| duration.as_millis()),
            motion_clip_started,
            motion_started
        ));
        (motion_clip_started || motion_started, duration)
    }

    pub(crate) fn schedule_actor_motion_restore(&mut self, actor_guid: i32, delay: Duration) {
        if actor_guid == 0 {
            return;
        }
        let restore_at = re_core::clock::now() + delay;
        self.combat
            .pending_motion_restores
            .retain(|restore| restore.actor_guid != actor_guid);
        self.combat
            .pending_motion_restores
            .push(WindowPendingMotionRestore {
                actor_guid,
                restore_at,
                attack_follow_through: false,
                pending_motion: None,
            });
    }

    /// An attack's last blow has landed: its clip plays on to its end, then the actor's
    /// motion shows again.
    pub(crate) fn finish_attack_clip(&mut self, actor_guid: i32, clip_ends_at: Option<Instant>) {
        let now = re_core::clock::now();
        let Some(restore_at) = clip_ends_at.filter(|ends_at| *ends_at > now) else {
            self.restore_actor_default_animation(actor_guid, COMBAT_MOTION_SPEED);
            return;
        };
        if actor_guid == 0 {
            return;
        }
        self.combat
            .pending_motion_restores
            .retain(|restore| restore.actor_guid != actor_guid);
        self.combat
            .pending_motion_restores
            .push(WindowPendingMotionRestore {
                actor_guid,
                restore_at,
                attack_follow_through: true,
                pending_motion: None,
            });
    }

    pub(crate) fn restore_actor_default_animation(&mut self, actor_guid: i32, speed: f32) -> bool {
        let is_player = self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.current_player_guid() == actor_guid);
        if is_player && self.set_player_visual_motion_mode(MOTION_STAND, speed) {
            return true;
        }
        let Some(thing_guid) = self.render_motion_thing_guid_for_actor(actor_guid) else {
            return false;
        };
        let Some(animation) = self
            .scene_upload
            .as_ref()
            .and_then(|upload| {
                upload
                    .drawables
                    .iter()
                    .find(|drawable| drawable.thing_guid == thing_guid)
            })
            .and_then(|drawable| drawable.animation.clone())
        else {
            return false;
        };
        let animation_time_ms = self.current_scene_animation_time_ms();
        let (Some(renderer), Some(scene_renderer)) = (&self.renderer, &mut self.scene_renderer)
        else {
            return false;
        };
        let clip_restored = scene_renderer.set_model_animation_for_thing_guid(
            renderer.queue(),
            thing_guid,
            animation,
            animation_time_ms,
            speed,
        );
        if clip_restored && let Some(script_runtime) = &mut self.script_runtime {
            script_runtime.play_actor_motion_set_mode(actor_guid, MOTION_STAND, true, speed);
        }
        clip_restored
    }

    pub(crate) fn load_actor_motion_animation(
        &mut self,
        actor_guid: i32,
        motion_resolution: &WindowMotionModeResolution,
    ) -> Option<re_scene::ModelAnimationUpload> {
        let thing_guid = self.render_motion_thing_guid_for_actor(actor_guid)?;
        self.load_render_thing_motion_animation(thing_guid, motion_resolution)
    }

    pub(crate) fn load_render_thing_motion_animation(
        &mut self,
        thing_guid: u32,
        motion_resolution: &WindowMotionModeResolution,
    ) -> Option<re_scene::ModelAnimationUpload> {
        let drawable_index = self
            .scene_upload
            .as_ref()?
            .drawables
            .iter()
            .position(|drawable| drawable.thing_guid == thing_guid)?;
        self.load_render_drawable_motion_animation(drawable_index, motion_resolution)
    }

    pub(crate) fn load_render_drawable_motion_animation(
        &mut self,
        drawable_index: usize,
        motion_resolution: &WindowMotionModeResolution,
    ) -> Option<re_scene::ModelAnimationUpload> {
        if motion_resolution.animation_name == "none" || motion_resolution.entry_mode == "none" {
            return None;
        }
        let (base_animation, motion_set_name, entry_mode, animation_name) = {
            let drawable = self.scene_upload.as_ref()?.drawables.get(drawable_index)?;
            (
                drawable.animation.as_ref()?.clone(),
                motion_resolution.motion_set_name.clone(),
                motion_resolution.entry_mode.clone(),
                motion_resolution.animation_name.clone(),
            )
        };
        let mut animation = self.cached_motion_animation(
            &base_animation,
            &motion_set_name,
            &entry_mode,
            &animation_name,
        )?;
        animation.no_fade_in = motion_resolution.flags & re_formats::MOTION_NO_FADE_IN != 0;
        Some(animation)
    }

    /// `animation_name`, the `entry_mode` motion of `motion_set_name`, fitted to the model
    /// `base` animates. Each file is read once; the fitting is the model's own, as another
    /// with as many bones and vertices may have them in other places.
    pub(crate) fn cached_motion_animation(
        &mut self,
        base_animation: &re_scene::ModelAnimationUpload,
        motion_set_name: &str,
        entry_mode: &str,
        animation_name: &str,
    ) -> Option<re_scene::ModelAnimationUpload> {
        let provider = &self.provider;
        let animation = self
            .motion_animation_cache
            .entry(animation_name.to_ascii_lowercase())
            .or_insert_with(|| {
                provider
                    .open(
                        with_asset_extension(animation_name, ".nad"),
                        re_assets::AssetClass::Anim,
                    )
                    .ok()
                    .and_then(|blob| re_formats::parse_nad(blob.resolved_path, &blob.bytes).ok())
            })
            .clone()?;
        Some(model_animation_upload_from_nad(
            base_animation,
            motion_set_name,
            entry_mode,
            animation_name,
            animation,
        ))
    }

    pub(crate) fn current_scene_animation_time_ms(&mut self) -> u64 {
        let now = re_core::clock::now();
        now.saturating_duration_since(*self.animation_start.get_or_insert(now))
            .as_millis() as u64
    }

    pub(crate) fn advance_npc_chase(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        if !self
            .player
            .as_ref()
            .is_some_and(WindowPlayerState::can_accept_control)
        {
            return;
        }
        let Some(player_position) = self.player_position_for_interaction() else {
            return;
        };
        let Some(script_runtime) = &self.script_runtime else {
            return;
        };
        if !script_runtime.enemy_combat_enabled() {
            return;
        }
        let player_guid = script_runtime.current_player_guid();
        let pending_attack_actors = self
            .combat
            .pending_attacks
            .keys()
            .copied()
            .chain(
                self.combat
                    .attack_follow_through_actors(re_core::clock::now()),
            )
            .chain(self.combat.flinching_actors(re_core::clock::now()))
            .collect::<BTreeSet<_>>();
        self.advance_fight_disciplines(&pending_attack_actors);
        let discipline_casting_actors = self
            .active_discipline_casts
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        let tick = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            script_runtime.advance_npc_chase(
                player_guid,
                player_position,
                dt,
                &pending_attack_actors,
                &discipline_casting_actors,
                self.player.as_ref().map(|player| &player.collision),
            )
        };
        self.apply_script_render_updates(&tick.render_updates);
        self.apply_actor_motion_updates(&tick.motion_updates);
    }

    pub(crate) fn advance_pet_locomotion(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let tick = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            script_runtime
                .advance_pet_locomotion(dt, self.player.as_ref().map(|player| &player.collision))
        };
        self.apply_script_render_updates(&tick.render_updates);
        self.apply_actor_motion_updates(&tick.motion_updates);
    }

    pub(crate) fn advance_party_follow_locomotion(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let current_player_guid = self
            .script_runtime
            .as_ref()
            .map(|runtime| runtime.current_player_guid())
            .unwrap_or(0);
        let tick = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            script_runtime.advance_party_follow_locomotion(
                current_player_guid,
                dt,
                self.player.as_ref().map(|player| &player.collision),
            )
        };
        self.apply_script_render_updates(&tick.render_updates);
        self.apply_actor_motion_updates(&tick.motion_updates);
    }

    pub(crate) fn advance_dazed_locomotion(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let tick = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            script_runtime
                .advance_dazed_locomotion(dt, self.player.as_ref().map(|player| &player.collision))
        };
        self.apply_script_render_updates(&tick.render_updates);
        self.apply_actor_motion_updates(&tick.motion_updates);
    }

    pub(crate) fn advance_mesmerized_locomotion(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let swinging_actors = self
            .combat
            .pending_attacks
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        let discipline_casting_actors = self
            .active_discipline_casts
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        let tick = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            script_runtime.advance_mesmerized_locomotion(
                dt,
                self.player.as_ref().map(|player| &player.collision),
                &swinging_actors,
                &discipline_casting_actors,
            )
        };
        self.apply_script_render_updates(&tick.render_updates);
        self.apply_actor_motion_updates(&tick.motion_updates);
    }

    pub(crate) fn advance_afraid_locomotion(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let swinging_actors = self
            .combat
            .pending_attacks
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        let discipline_casting_actors = self
            .active_discipline_casts
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        let tick = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            script_runtime.advance_afraid_locomotion(
                dt,
                self.player.as_ref().map(|player| &player.collision),
                &swinging_actors,
                &discipline_casting_actors,
            )
        };
        self.apply_script_render_updates(&tick.render_updates);
        self.apply_actor_motion_updates(&tick.motion_updates);
        for actor_guid in tick.cries {
            let _ = self.consume_thing_foley_rng(actor_guid, ACTOR_FEAR_VOX_FOLEY_MODE);
        }
    }

    pub(crate) fn advance_possessing_state(&mut self) {
        let motion_updates = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            script_runtime.advance_possessing_state(
                re_core::clock::now(),
                self.player.as_ref().map(|player| &player.collision),
            )
        };
        self.apply_actor_motion_updates(&motion_updates);
    }

    pub(crate) fn advance_pedwander_locomotion(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let tick = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            script_runtime.advance_pedwander_locomotion(
                dt,
                self.player.as_ref().map(|player| &player.collision),
            )
        };
        self.apply_script_render_updates(&tick.render_updates);
        self.apply_actor_motion_updates(&tick.motion_updates);
    }

    pub(crate) fn advance_pedfly_locomotion(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let tick = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            script_runtime
                .advance_pedfly_locomotion(dt, self.player.as_ref().map(|player| &player.collision))
        };
        self.apply_script_render_updates(&tick.render_updates);
        self.apply_actor_motion_updates(&tick.motion_updates);
    }

    pub(crate) fn advance_party_chase(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        if !self
            .player
            .as_ref()
            .is_some_and(WindowPlayerState::can_accept_control)
        {
            return;
        }
        let Some(player_position) = self.player_position_for_interaction() else {
            return;
        };
        let Some(script_runtime) = &self.script_runtime else {
            return;
        };
        if !script_runtime.party_combat_enabled() {
            return;
        }
        let player_guid = script_runtime.current_player_guid();
        let pending_attack_actors = self
            .combat
            .pending_attacks
            .keys()
            .copied()
            .chain(
                self.combat
                    .attack_follow_through_actors(re_core::clock::now()),
            )
            .chain(self.combat.flinching_actors(re_core::clock::now()))
            .collect::<BTreeSet<_>>();
        self.advance_companion_disciplines(&pending_attack_actors);
        // Whoever casts stays where it is.
        let casting = self.active_discipline_casts.keys().copied();
        let pending_attack_actors = pending_attack_actors
            .into_iter()
            .chain(casting)
            .collect::<BTreeSet<_>>();
        let tick = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            script_runtime.advance_party_chase(
                player_guid,
                player_position,
                dt,
                &pending_attack_actors,
                self.player.as_ref().map(|player| &player.collision),
            )
        };
        self.apply_script_render_updates(&tick.render_updates);
        self.apply_actor_motion_updates(&tick.motion_updates);
    }

    pub(crate) fn advance_actor_effects(&mut self) {
        let stake_effects = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            script_runtime.advance_stake_timeouts(re_core::clock::now())
        };
        self.apply_window_script_effects("combat_unstake_timeout", stake_effects);
        let report = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            script_runtime.advance_actor_effects(re_core::clock::now())
        };
        if report.ticks.is_empty()
            && report.script_effects.new_world_commands == 0
            && report.script_effects.render_updates.is_empty()
            && report.script_effects.sequence_events.is_empty()
        {
            return;
        }

        let mut had_world_commands = report.script_effects.new_world_commands != 0;
        let effect_moved_drawables =
            self.apply_script_render_updates(&report.script_effects.render_updates);
        if effect_moved_drawables != 0 || report.script_effects.new_world_commands != 0 {
            self.console.runtime.print(format!(
                "actor_effect_scripts new_commands={} render_updates={} moved_drawables={}",
                report.script_effects.new_world_commands,
                report.script_effects.render_updates.len(),
                effect_moved_drawables,
            ));
        }
        self.console_print_script_sequence_events(&report.script_effects.sequence_events);
        self.apply_script_sequence_events(&report.script_effects.sequence_events);

        for tick in report.ticks {
            let moved_drawables =
                self.apply_script_render_updates(&tick.combat_report.render_updates);
            self.console.runtime.print(format!(
                "actor_effect_tick actor={} effect_guid={} effect={} damage={:.1} health={:.1}->{:.1} killed={} new_commands={} render_updates={} moved_drawables={}",
                tick.actor_guid,
                tick.effect_guid,
                tick.effect_name,
                tick.damage,
                tick.combat_report.old_health,
                tick.combat_report.new_health,
                tick.combat_report.killed,
                tick.combat_report.new_world_commands,
                tick.combat_report.render_updates.len(),
                moved_drawables,
            ));
            had_world_commands |= tick.combat_report.new_world_commands != 0;
            self.console_print_script_sequence_events(&tick.combat_report.sequence_events);
            self.apply_script_sequence_events(&tick.combat_report.sequence_events);
        }
        if had_world_commands && let Some(script_runtime) = &self.script_runtime {
            self.sequence_exit_state
                .apply_script_runtime(script_runtime);
        }
        self.emit_pending_console_output();
    }

    /// Tells the world where the player has walked to: scripts ask about it as of any other
    /// thing, and whoever walks has to get round them there.
    pub(crate) fn tell_where_the_player_stands(&mut self) {
        let (Some(player), Some(runtime)) = (&self.player, &mut self.script_runtime) else {
            return;
        };
        let guid = runtime.current_player_guid();
        if guid != 0 && player.enabled {
            let yaw = player_controller_yaw_to_visual_yaw_degrees(player.controller.yaw_radians);
            runtime.stand_driven_player_at(guid, player.controller.position, yaw);
        }
    }

    pub(crate) fn advance_entered_triggers(&mut self) {
        let Some(player_position) = self.player_position_for_interaction() else {
            return;
        };
        let Some(player) = self.player.as_ref() else {
            return;
        };
        let player_sector_index = player.current_sector_index;
        let player_guid = self
            .script_runtime
            .as_ref()
            .map_or(0, GameRuntime::current_player_guid);
        let player_override = player_sector_index
            .filter(|_| player_guid != 0)
            .map(|sector_index| (player_guid, player_position, sector_index));
        let reports = match self.script_runtime.as_mut() {
            Some(script_runtime) => {
                script_runtime.advance_region_triggers(&player.collision, player_override)
            }
            None => return,
        };
        for (hit, report) in reports {
            self.apply_entered_trigger_report(hit, report);
        }
    }

    pub(crate) fn sync_player_health_from_script_runtime(&mut self) {
        let Some(script_runtime) = &self.script_runtime else {
            return;
        };
        let player_guid = script_runtime.current_player_guid();
        if player_guid == 0 {
            return;
        }
        let Some(actor) = script_runtime.world_state.actor(player_guid).cloned() else {
            return;
        };
        let Some(player) = &mut self.player else {
            return;
        };
        sync_window_player_health_from_actor(player, &actor);
        if !player.is_alive() {
            if let Some(script_runtime) = &mut self.script_runtime {
                script_runtime.clear_actor_combat_target(player_guid);
            }
            self.clear_actor_combat_state(player_guid);
        }
    }
}
