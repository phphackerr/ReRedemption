//! Drinking blood as it is seen and heard: walking up to the victim, the bite, the sips and
//! the parting.

use super::*;

const MOTION_FEED: i32 = 119;
const MOTION_EMBRACED: i32 = 120;
const MOTION_FEEDING: i32 = 128;
const MOTION_DRAINING: i32 = 129;
const MOTION_FEED_RELEASE: i32 = 130;
const MOTION_FEEDER_DRAINED: i32 = 131;
pub(crate) const MOTION_DEATH_DRAINED: i32 = 132;
const MOTION_FEED_RELEASED: i32 = 133;
const MOTION_FEED_WRIST: i32 = 134;
const MOTION_EMBRACED_WRIST: i32 = 135;
const MOTION_FEEDING_WRIST: i32 = 136;
const MOTION_DRAINING_WRIST: i32 = 137;
const MOTION_FEED_RELEASE_WRIST: i32 = 138;
const MOTION_FEED_RELEASED_WRIST: i32 = 139;
const MOTION_FEED_FAILED: i32 = 236;

/// What a drinking player's face does, as the teeth go in and after.
const HEAD_BITES: i32 = 8;
const HEAD_DRINKS: i32 = 4;

/// How often one walking up to a victim looks whether it is there.
const CHASE_CHECK: Duration = Duration::from_millis(250);
/// From how far off an actor runs to its victim.
const CHASE_RUN_DISTANCE: f32 = 300.0;
/// How long the bite keeps the drinker from being told to stop, and puts off the first sip.
const BITE_HOLD: Duration = Duration::from_millis(1000);
/// How far in front of the drinker its victim is held by the neck, and by the wrist.
const NECK_DISTANCE: f32 = 60.0;
const WRIST_DISTANCE: f32 = 75.0;

/// The sound the feed bar makes while it shows.
const FEED_BAR_SOUND_GUID: i32 = -900_001;

/// An actor on its way to drink from another.
#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowFeedChase {
    pub(crate) victim_guid: i32,
    run: bool,
    next_check_at: Instant,
}

/// How a feeding under way goes on.
#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowFeeding {
    next_sip_at: Instant,
    /// When the bite's clip runs out and the drinking one takes over; none once it has.
    feeder_drinks_at: Option<Instant>,
    victim_drained_at: Option<Instant>,
    /// When a drinker that no one steers has had enough.
    sated_at: Instant,
}

/// The sound of the blood going, by how much of it is left.
pub(crate) fn feed_bar_sound(left: f32) -> &'static str {
    if left < 0.25 {
        "blood_drain_slow_lp.wav"
    } else if left < 0.5 {
        "blood_drain_medium_lp.wav"
    } else {
        "blood_drain_fast_lp.wav"
    }
}

impl WindowShell {
    fn current_player(&self) -> i32 {
        self.script_runtime
            .as_ref()
            .map_or(0, GameRuntime::current_player_guid)
    }

    /// Whether the controlled player drinks from someone.
    pub(crate) fn player_feeds(&self) -> bool {
        self.script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.feed_bite(runtime.current_player_guid()).is_some())
    }

    /// The controlled player is told to do something while drinking: they only let go of the
    /// victim, and the order is lost. Returns whether they were drinking.
    pub(crate) fn order_ends_player_feeding(&mut self) -> bool {
        let feeds = self.player_feeds();
        if feeds {
            self.stop_feeding(self.current_player(), false);
        }
        feeds
    }

    pub(crate) fn actor_lives(&self, actor_guid: i32) -> bool {
        self.script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.actor(actor_guid))
            .is_some_and(|actor| actor.flags & THING_AF_DEAD == 0)
    }

    pub(crate) fn actor_remarks(&mut self, actor_guid: i32, voice: &str) {
        if self.actor_lives(actor_guid) && !self.conversation_ui_open {
            let _ = self.consume_thing_foley_rng(actor_guid, voice);
        }
    }

    /// Sends an actor to drink from another.
    pub(crate) fn order_feed(&mut self, feeder_guid: i32, victim_guid: i32) {
        let now = re_core::clock::now();
        if feeder_guid == victim_guid
            || !self.actor_lives(feeder_guid)
            || self.actor_attack_busy(feeder_guid, now)
            || self
                .combat
                .feed_chases
                .get(&feeder_guid)
                .is_some_and(|chase| chase.victim_guid == victim_guid)
        {
            return;
        }
        let current_player = self.current_player();
        let is_player = feeder_guid == current_player;
        let victim_is_player = self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.world_state.player(victim_guid).is_some());
        let biteable = self
            .render_motion_thing_guid_for_actor(victim_guid)
            .is_some()
            && (victim_is_player
                || self
                    .resolve_actor_motion_mode(victim_guid, MOTION_EMBRACED)
                    .animation_name
                    != "none");
        let Some(runtime) = self.script_runtime.as_ref() else {
            return;
        };
        let refusal = runtime.feed_refusal(feeder_guid, victim_guid, biteable);
        let places = runtime
            .actor_position(feeder_guid)
            .zip(runtime.actor_position(victim_guid));
        if let Some(refusal) = refusal {
            self.console.runtime.print(format!(
                "feed_refused actor={feeder_guid} target={victim_guid} reason={refusal:?}"
            ));
            let voice = match refusal {
                FeedRefusal::Taken => return,
                FeedRefusal::Sated => "vox_sated",
                FeedRefusal::Barred => "vox_cannotfeed",
            };
            if is_player {
                self.actor_remarks(feeder_guid, voice);
            }
            return;
        }
        if self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.actor_in_feeding(feeder_guid))
        {
            self.stop_feeding_of(feeder_guid, false);
            return;
        }
        let Some((feeder_at, victim_at)) = places else {
            return;
        };
        if is_player {
            self.stop_player_action();
            self.game_control.reset();
            self.game_control.pending_feed_target = Some(victim_guid);
        } else {
            self.combat.clear_pending_attack(feeder_guid);
            if let Some(runtime) = &mut self.script_runtime {
                runtime.halt_actor_walk(feeder_guid);
            }
        }
        let run = (glam::Vec3::from_array(victim_at) - glam::Vec3::from_array(feeder_at)).length()
            > CHASE_RUN_DISTANCE;
        let calls_out = run
            && self
                .script_runtime
                .as_mut()
                .is_some_and(|runtime| runtime.next_game_random_unit() < 0.2);
        if calls_out {
            self.actor_remarks(feeder_guid, "vox_feedchase");
        }
        self.combat.feed_chases.insert(
            feeder_guid,
            WindowFeedChase {
                victim_guid,
                run,
                next_check_at: now,
            },
        );
        self.console.runtime.print(format!(
            "feed_chase actor={feeder_guid} target={victim_guid} run={run}"
        ));
    }

    /// Steps everyone who drinks or is about to.
    pub(crate) fn advance_feeding(&mut self, dt: f32) {
        let now = re_core::clock::now();
        self.advance_feed_chases(dt, now);
        self.advance_feed_bites(now);
        self.sync_feed_bar_sound();
        self.tell_humanity_losses();
    }

    pub(crate) fn drop_feed_chase(&mut self, feeder_guid: i32) {
        if self.combat.feed_chases.remove(&feeder_guid).is_none() {
            return;
        }
        let tick = self.script_runtime.as_mut().map(|runtime| {
            // Standing where it is already, it only leaves off walking.
            runtime.step_feed_chase(feeder_guid, feeder_guid, false, 0.0, None)
        });
        if let Some(tick) = tick {
            self.apply_actor_motion_updates(&tick.motion_updates);
        }
        if feeder_guid == self.current_player() && self.game_control.pending_feed_target.is_some() {
            self.game_control.reset();
            self.stop_player_walk();
        }
    }

    fn advance_feed_chases(&mut self, dt: f32, now: Instant) {
        let current_player = self.current_player();
        if let Some(runtime) = &mut self.script_runtime {
            let chasers = self.combat.feed_chases.keys().copied();
            runtime.set_feed_chasers(chasers.filter(|&guid| guid != current_player).collect());
        }
        let chases = self
            .combat
            .feed_chases
            .iter()
            .map(|(&guid, &chase)| (guid, chase))
            .collect::<Vec<_>>();
        for (feeder_guid, chase) in chases {
            let victim_guid = chase.victim_guid;
            let is_player = feeder_guid == current_player;
            let superseded =
                is_player && self.game_control.pending_feed_target != Some(victim_guid);
            let busy = self.actor_attack_busy(feeder_guid, now);
            if superseded
                || busy
                || !self.actor_lives(feeder_guid)
                || !self.actor_lives(victim_guid)
            {
                self.drop_feed_chase(feeder_guid);
                continue;
            }
            let Some(runtime) = self.script_runtime.as_mut() else {
                return;
            };
            let feeder_at = if is_player {
                self.player
                    .as_ref()
                    .map(|player| player.controller.position)
            } else {
                runtime.actor_position(feeder_guid)
            };
            let (Some(feeder_at), Some(victim_at)) =
                (feeder_at, runtime.actor_position(victim_guid))
            else {
                self.drop_feed_chase(feeder_guid);
                continue;
            };
            if now >= chase.next_check_at {
                if runtime.feed_in_reach(feeder_guid, feeder_at, victim_guid) {
                    self.drop_feed_chase(feeder_guid);
                    self.bite(feeder_guid, victim_guid, feeder_at, victim_at, now);
                    continue;
                }
                if is_player {
                    self.game_control.aim_walk_at(victim_at);
                }
                if let Some(chase) = self.combat.feed_chases.get_mut(&feeder_guid) {
                    chase.next_check_at = now + CHASE_CHECK;
                }
            }
            if !is_player {
                let collision = self.player.as_ref().map(|player| &player.collision);
                let tick = self.script_runtime.as_mut().map(|runtime| {
                    runtime.step_feed_chase(feeder_guid, victim_guid, chase.run, dt, collision)
                });
                if let Some(tick) = tick {
                    self.apply_script_render_updates(&tick.render_updates);
                    self.apply_actor_motion_updates(&tick.motion_updates);
                }
            }
        }
    }

    /// The drinker has reached its victim and takes hold of it, unless it breaks free.
    fn bite(
        &mut self,
        feeder_guid: i32,
        victim_guid: i32,
        feeder_at: [f32; 3],
        victim_at: [f32; 3],
        now: Instant,
    ) {
        if self
            .script_runtime
            .as_ref()
            .is_none_or(|runtime| runtime.actor_in_feeding(victim_guid))
        {
            return;
        }
        self.face_actor_towards_position(feeder_guid, victim_at);
        let resistance = self
            .script_runtime
            .as_mut()
            .map(|runtime| runtime.feed_resistance(feeder_guid, victim_guid))
            .unwrap_or(FeedResistance::None);
        if resistance != FeedResistance::None {
            self.provoke_feed_victim(feeder_guid, victim_guid);
        }
        if resistance == FeedResistance::BreaksFree {
            self.fail_bite(feeder_guid, victim_guid, now);
            return;
        }
        let wrist = self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.feeds_from_wrist(feeder_guid, victim_guid));
        if wrist {
            let gives = self
                .script_runtime
                .as_ref()
                .is_some_and(|runtime| runtime.gives_wrist(victim_guid));
            if !gives {
                self.actor_remarks(victim_guid, "vox_partyfeedno");
                self.fail_bite(feeder_guid, victim_guid, now);
                return;
            }
            self.actor_remarks(victim_guid, "vox_partyfeedok");
        }
        let forward = glam::Vec2::new(victim_at[0] - feeder_at[0], victim_at[1] - feeder_at[1])
            .try_normalize()
            .unwrap_or(glam::Vec2::X);
        let (distance, victim_forward) = if wrist {
            (WRIST_DISTANCE, -forward)
        } else {
            (NECK_DISTANCE, forward)
        };
        let held_at = [
            feeder_at[0] + forward.x * distance,
            feeder_at[1] + forward.y * distance,
            feeder_at[2],
        ];
        self.combat.clear_pending_attack(feeder_guid);
        self.combat.clear_pending_attack(victim_guid);
        self.cancel_actor_discipline_cast(victim_guid, "bitten");
        self.combat.feed_chases.remove(&victim_guid);
        if victim_guid == self.current_player() {
            self.game_control.reset();
        }
        self.hold_actor_at(victim_guid, held_at, victim_forward);
        let Some(runtime) = self.script_runtime.as_mut() else {
            return;
        };
        let effects = runtime.begin_feeding(feeder_guid, victim_guid, wrist);
        let share = runtime.next_game_random_unit();
        let spare_ms = runtime.feed_duration_ms(feeder_guid) as f32 * share;
        let least_ms = if runtime.world_state.player(feeder_guid).is_some() {
            9000.0
        } else {
            4000.0
        };
        let (feeder_clip, victim_clip) = if wrist {
            (MOTION_FEED_WRIST, MOTION_EMBRACED_WRIST)
        } else {
            (MOTION_FEED, MOTION_EMBRACED)
        };
        let feeder_ends = self.play_feed_clip(feeder_guid, feeder_clip);
        let victim_ends = self.play_feed_clip(victim_guid, victim_clip);
        self.play_feeder_face(feeder_guid, HEAD_BITES);
        self.combat
            .action_recovery_until
            .insert(feeder_guid, now + BITE_HOLD);
        let _ = self.consume_thing_foley_rng(feeder_guid, "kiss");
        self.combat.feedings.insert(
            feeder_guid,
            WindowFeeding {
                next_sip_at: now + BITE_HOLD,
                feeder_drinks_at: Some(now + feeder_ends.unwrap_or_default()),
                victim_drained_at: Some(now + victim_ends.unwrap_or_default()),
                sated_at: now + Duration::from_millis((least_ms + spare_ms) as u64),
            },
        );
        self.console.runtime.print(format!(
            "feed_start actor={feeder_guid} target={victim_guid} wrist={wrist}"
        ));
        self.apply_window_script_effects("feed_start", effects);
    }

    pub(crate) fn hold_actor_at(&mut self, actor_guid: i32, place: [f32; 3], forward: glam::Vec2) {
        if actor_guid == self.current_player()
            && let Some(player) = &mut self.player
        {
            player.controller.position = place;
            let ahead = [place[0] + forward.x, place[1] + forward.y, place[2]];
            self.face_actor_towards_position(actor_guid, ahead);
            return;
        }
        let updates = self
            .script_runtime
            .as_mut()
            .map(|runtime| runtime.stand_actor_at(actor_guid, place, forward))
            .unwrap_or_default();
        self.apply_script_render_updates(&updates);
    }

    fn provoke_feed_victim(&mut self, feeder_guid: i32, victim_guid: i32) {
        let effects = self
            .script_runtime
            .as_mut()
            .map(|runtime| runtime.apply_ai_hostile_event(victim_guid, feeder_guid));
        if let Some(effects) = effects {
            self.apply_window_script_effects("feed_provoked", effects);
        }
    }

    /// The victim gets away from the drinker's hands.
    fn fail_bite(&mut self, feeder_guid: i32, victim_guid: i32, now: Instant) {
        self.provoke_feed_victim(feeder_guid, victim_guid);
        let ends = self.play_feed_clip(feeder_guid, MOTION_FEED_FAILED);
        self.hold_until_clip_ends(feeder_guid, ends, now);
        self.console.runtime.print(format!(
            "feed_failed actor={feeder_guid} target={victim_guid}"
        ));
    }

    /// Plays one of the clips of a feeding. Returns how long it lasts, if the actor has it.
    fn play_feed_clip(&mut self, actor_guid: i32, motion_mode: i32) -> Option<Duration> {
        self.cancel_actor_idle(actor_guid, "feeding");
        self.replace_shown_action(actor_guid);
        self.forget_player_walk(actor_guid);
        self.combat
            .pending_motion_restores
            .retain(|restore| restore.actor_guid != actor_guid);
        let (started, duration) = self.play_actor_reaction_clip(actor_guid, motion_mode);
        duration.filter(|_| started)
    }

    fn play_feeder_face(&mut self, feeder_guid: i32, head_mode: i32) {
        let is_player = self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.world_state.player(feeder_guid).is_some());
        if is_player && let Some(thing_guid) = self.render_motion_thing_guid_for_actor(feeder_guid)
        {
            self.apply_player_head_motion_mode(thing_guid, head_mode, COMBAT_MOTION_SPEED);
        }
    }

    /// The actor does nothing else until its clip has run out, then stands again.
    fn hold_until_clip_ends(&mut self, actor_guid: i32, clip: Option<Duration>, now: Instant) {
        let clip = clip.unwrap_or_default();
        self.combat
            .action_recovery_until
            .insert(actor_guid, now + clip);
        self.schedule_actor_motion_restore(actor_guid, clip);
    }

    fn advance_feed_bites(&mut self, now: Instant) {
        let forgotten = self
            .script_runtime
            .as_ref()
            .map_or_else(Vec::new, |runtime| {
                let mut feeders = runtime.feeders();
                feeders.retain(|feeder| !self.combat.feedings.contains_key(feeder));
                feeders
            });
        for feeder_guid in forgotten {
            self.stop_feeding(feeder_guid, true);
        }
        let feedings = self
            .combat
            .feedings
            .iter()
            .map(|(&guid, &feeding)| (guid, feeding))
            .collect::<Vec<_>>();
        for (feeder_guid, feeding) in feedings {
            let bite = self
                .script_runtime
                .as_ref()
                .filter(|runtime| runtime.feeding_holds(feeder_guid))
                .and_then(|runtime| runtime.feed_bite(feeder_guid));
            let Some(bite) = bite else {
                self.stop_feeding(feeder_guid, true);
                continue;
            };
            if !self.actor_lives(feeder_guid) || !self.actor_lives(bite.victim_guid) {
                self.stop_feeding(feeder_guid, true);
                continue;
            }
            let (drinks, drained) = if bite.wrist {
                (MOTION_FEEDING_WRIST, MOTION_DRAINING_WRIST)
            } else {
                (MOTION_FEEDING, MOTION_DRAINING)
            };
            if feeding.feeder_drinks_at.is_some_and(|at| now >= at) {
                self.play_feed_clip(feeder_guid, drinks);
                self.play_feeder_face(feeder_guid, HEAD_DRINKS);
                if let Some(feeding) = self.combat.feedings.get_mut(&feeder_guid) {
                    feeding.feeder_drinks_at = None;
                }
            }
            if feeding.victim_drained_at.is_some_and(|at| now >= at) {
                self.play_feed_clip(bite.victim_guid, drained);
                if let Some(feeding) = self.combat.feedings.get_mut(&feeder_guid) {
                    feeding.victim_drained_at = None;
                }
            }
            if now >= feeding.next_sip_at {
                self.sip(feeder_guid, bite, now);
            }
            let sated = now >= feeding.sated_at
                && self
                    .script_runtime
                    .as_ref()
                    .is_some_and(|runtime| runtime.feeds_by_itself(feeder_guid));
            if sated {
                self.stop_feeding(feeder_guid, false);
            }
        }
    }

    fn sip(&mut self, feeder_guid: i32, bite: FeedBite, now: Instant) {
        let Some(runtime) = self.script_runtime.as_mut() else {
            return;
        };
        let (sip, effects) = runtime.sip_blood(feeder_guid);
        let interval = runtime.sip_interval(feeder_guid);
        self.apply_window_script_effects("feed_sip", effects);
        match sip {
            FeedSip::GoesOn => {
                if let Some(feeding) = self.combat.feedings.get_mut(&feeder_guid) {
                    feeding.next_sip_at = now + interval;
                }
                for (guid, mode_name) in
                    [(feeder_guid, "suck"), (bite.victim_guid, "bloodpointdrain")]
                {
                    let heard = self
                        .script_runtime
                        .as_mut()
                        .is_some_and(|runtime| runtime.next_game_random_unit() < 0.1);
                    if heard {
                        let _ = self.consume_thing_foley_rng(guid, mode_name);
                    }
                }
            }
            FeedSip::Denied => {
                self.actor_remarks(bite.victim_guid, "vox_partyfeedstop");
                self.stop_feeding(feeder_guid, false);
            }
            FeedSip::Stops => self.stop_feeding(feeder_guid, false),
            FeedSip::Drained => self.drain_victim(feeder_guid, now),
        }
    }

    /// Ends the feeding an actor has a part in, whichever part that is.
    pub(crate) fn stop_feeding_of(&mut self, actor_guid: i32, at_once: bool) {
        let feeder_guid = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.feeder_of(actor_guid));
        if let Some(feeder_guid) = feeder_guid {
            self.stop_feeding(feeder_guid, at_once);
        } else if self.combat.feed_chases.contains_key(&actor_guid) {
            self.drop_feed_chase(actor_guid);
        }
    }

    /// The drinker lets its victim go. While it is still about the bite it does not, unless
    /// this is `at_once`.
    pub(crate) fn stop_feeding(&mut self, feeder_guid: i32, at_once: bool) {
        let now = re_core::clock::now();
        if !at_once && self.actor_attack_busy(feeder_guid, now) {
            return;
        }
        let Some(bite) = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.feed_bite(feeder_guid))
        else {
            self.combat.feedings.remove(&feeder_guid);
            return;
        };
        let victim_guid = bite.victim_guid;
        let both_live = self.actor_lives(feeder_guid) && self.actor_lives(victim_guid);
        if both_live
            && self
                .script_runtime
                .as_mut()
                .is_some_and(|runtime| runtime.letting_go_kills(feeder_guid))
        {
            self.drain_victim(feeder_guid, now);
            return;
        }
        self.combat.feedings.remove(&feeder_guid);
        let effects = self
            .script_runtime
            .as_mut()
            .map(|runtime| runtime.end_feeding(feeder_guid))
            .unwrap_or_default();
        let (release, released, voice) = if bite.wrist {
            (
                MOTION_FEED_RELEASE_WRIST,
                MOTION_FEED_RELEASED_WRIST,
                "vox_endfeed",
            )
        } else {
            (
                MOTION_FEED_RELEASE,
                MOTION_FEED_RELEASED,
                "vox_endfeedwrist",
            )
        };
        if self.actor_lives(feeder_guid) {
            let clip = self.play_feed_clip(feeder_guid, release);
            self.hold_until_clip_ends(feeder_guid, clip, now);
            let _ = self.consume_thing_foley_rng(feeder_guid, "detach");
            self.actor_remarks(feeder_guid, voice);
        }
        if self.actor_lives(victim_guid) {
            let clip = self.play_feed_clip(victim_guid, released);
            self.hold_until_clip_ends(victim_guid, clip, now);
        }
        self.console.runtime.print(format!(
            "feed_stop actor={feeder_guid} target={victim_guid}"
        ));
        self.apply_window_script_effects("feed_stop", effects);
    }

    /// The victim has no more blood to live on.
    fn drain_victim(&mut self, feeder_guid: i32, now: Instant) {
        self.combat.feedings.remove(&feeder_guid);
        let Some((runtime, bite)) = self
            .script_runtime
            .as_mut()
            .and_then(|runtime| runtime.feed_bite(feeder_guid).map(|bite| (runtime, bite)))
        else {
            return;
        };
        let victim_guid = bite.victim_guid;
        let voice = if runtime.killing_costs_humanity(victim_guid, feeder_guid) {
            "vox_endfeedkillinnocent"
        } else {
            "vox_endfeedkill"
        };
        let report = runtime.drain_feed_victim(feeder_guid);
        let clip = self.play_feed_clip(feeder_guid, MOTION_FEEDER_DRAINED);
        self.hold_until_clip_ends(feeder_guid, clip, now);
        let _ = self.consume_thing_foley_rng(feeder_guid, "detach");
        self.actor_remarks(feeder_guid, voice);
        let Some(report) = report else {
            return;
        };
        self.console.runtime.print(format!(
            "feed_drained actor={feeder_guid} target={victim_guid} killed={}",
            report.killed
        ));
        if report.killed {
            self.play_drained_death(victim_guid);
        }
        self.apply_window_script_effects(
            "feed_drained",
            ScriptEffects {
                new_world_commands: report.new_world_commands,
                render_updates: report.render_updates,
                sequence_events: report.sequence_events,
            },
        );
    }

    /// One drunk from dies in the drinker's arms. Returns whether there is a clip for it.
    fn play_drained_death(&mut self, victim_guid: i32) -> bool {
        self.play_feed_clip(victim_guid, MOTION_DEATH_DRAINED)
            .is_some()
            || self
                .play_feed_clip(victim_guid, MOTION_DEATHQUICK)
                .is_some()
    }

    /// An actor has died: if it drank or was drunk from, that ends. Returns whether it has
    /// been laid down as one drunk from is.
    pub(crate) fn death_ends_feeding(&mut self, actor_guid: i32) -> bool {
        let Some(feeder_guid) = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.feeder_of(actor_guid))
        else {
            return false;
        };
        self.stop_feeding(feeder_guid, true);
        feeder_guid != actor_guid && self.play_drained_death(actor_guid)
    }

    /// How much blood the controlled player's victim has left of what it can hold.
    fn feed_bar_fraction(&self) -> Option<f32> {
        let runtime = self.script_runtime.as_ref()?;
        let (blood, most) = runtime.feed_victim_blood(runtime.current_player_guid())?;
        (most > 0.0).then(|| (blood / most).clamp(0.0, 1.0))
    }

    /// The bar over the status bar that shows how much blood the victim has left.
    pub(crate) fn feed_bar_frame(&self) -> Option<re_ui::UiPanelFrame> {
        /// How high it stands above the status bar, and with no bar shown.
        const ABOVE_BAR: f32 = 131.0;
        const ALONE: f32 = 4.0;
        const SCREEN_WIDTH: f32 = 640.0;
        let left = self.feed_bar_fraction()?;
        let bar = &self.panel_skin.feed_bar;
        let width = bar
            .art
            .iter()
            .map(|(_, rect)| rect[0] + rect[2])
            .fold(0.0, f32::max);
        let origin = [
            ((SCREEN_WIDTH - width) * 0.5).floor(),
            if self.status_bar_shown() {
                ABOVE_BAR
            } else {
                ALONE
            },
        ];
        let placed = |(material, rect): &(String, [f32; 4])| {
            (
                material.clone(),
                [rect[0] + origin[0], rect[1] + origin[1], rect[2], rect[3]],
            )
        };
        let mut art = bar.art.iter().map(placed).collect::<Vec<_>>();
        if let Some((material, mut rect)) = bar.fill.as_ref().map(placed) {
            rect[2] = (rect[2] * left).floor();
            if rect[2] > 0.0 {
                art.push((material, rect));
            }
        }
        Some(re_ui::UiPanelFrame {
            art,
            ..re_ui::UiPanelFrame::default()
        })
    }

    /// Keeps the sound of the feed bar to how much blood is left.
    fn sync_feed_bar_sound(&mut self) {
        let wanted = self.feed_bar_fraction().map(feed_bar_sound);
        if self.combat.feed_bar_sound == wanted {
            return;
        }
        self.combat.feed_bar_sound = wanted;
        let Some(audio) = &mut self.audio else {
            return;
        };
        audio.stop_sound(FEED_BAR_SOUND_GUID);
        if let Some(sound) = wanted
            && let Err(error) = audio.play_managed_asset(
                &self.provider,
                FEED_BAR_SOUND_GUID,
                sound,
                re_assets::AssetClass::Sound,
                1.0,
                re_audio::AudioRuntime::SOUND_FLAG_LOOP,
                None,
            )
        {
            eprintln!("audio_feed_bar failed sound={sound}: {error:#}");
        }
    }

    /// A vampire that killed an innocent feels it: the controlled player is told in words.
    fn tell_humanity_losses(&mut self) {
        /// Under this much humanity a vampire fears for what is left.
        const LITTLE_HUMANITY: f32 = 20.0;
        let losses = self
            .script_runtime
            .as_mut()
            .map(GameRuntime::take_humanity_losses)
            .unwrap_or_default();
        for guid in losses {
            let Some(runtime) = self.script_runtime.as_ref() else {
                return;
            };
            let humanity = runtime.actor_current_stat_value(guid, ACTOR_STAT_HUMANITY);
            if guid == runtime.current_player_guid() {
                let name = runtime.player_name(guid).unwrap_or_default();
                let text = self
                    .localized_rollover_string("RPG_HUMANITYLOST")
                    .replace("%P", &name);
                self.push_status_message(&text, STATUS_MESSAGE_COLOR);
            }
            let voice = if humanity >= LITTLE_HUMANITY {
                "vox_losthumanity"
            } else {
                "vox_lowhumanity"
            };
            self.actor_remarks(guid, voice);
        }
    }
}
