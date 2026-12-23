//! Drinking blood: whom an actor may drink from, what each sip takes and gives, and how it
//! ends for the two of them.

use super::*;

/// The blood a victim loses with each sip.
const SIP_BLOOD: f32 = 3.0;

/// A companion gives its wrist only while this much blood is left to it.
const WRIST_BLOOD_KEPT: f32 = 10.0;

/// The level an actor that never learnt to feed is taken to have.
const UNTAUGHT_FEED_LEVEL: i32 = -2;

/// The humanity a vampire loses for killing one that did not deserve it.
const KILLING_HUMANITY_LOSS: f32 = 5.0;

/// How long an actor drinks whose mind does not say.
const DEFAULT_FEED_DURATION_MS: i32 = 5000;

/// How much of a feeding the scripts are told of.
pub const FEED_STARTED: i32 = 0;
pub const FEED_GOES_ON: i32 = 1;
pub const FEED_STOPPED: i32 = 2;
pub const FEED_KILLED: i32 = 3;

/// Why an actor will not drink from another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedRefusal {
    /// Someone drinks from the victim already, or it drinks itself.
    Taken,
    /// The drinker has no room for more blood, and the victim is no enemy.
    Sated,
    /// This one is not to be drunk from.
    Barred,
}

/// An actor drinking from another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeedBite {
    pub victim_guid: i32,
    /// The victim holds out its wrist, rather than being held by the neck.
    pub wrist: bool,
    /// The victim was held by something else before the bite.
    held_before: bool,
}

/// What a sip led to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedSip {
    GoesOn,
    /// The victim has gone, or has no more to give.
    Stops,
    /// A companion will not give more.
    Denied,
    /// The victim has been drunk to death.
    Drained,
}

/// What a victim does as the drinker reaches for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedResistance {
    /// It lets itself be held.
    None,
    /// It fights back, and is held all the same.
    Overcome,
    BreaksFree,
}

/// The chance, out of a hundred, that a victim who fights back is held all the same.
pub(crate) fn feed_hold_chance(
    level: i32,
    feeder_wits: f32,
    victim_wits: f32,
    protection: f32,
) -> f32 {
    (level as f32 * 20.0 + feeder_wits - victim_wits - protection).clamp(5.0, 95.0)
}

/// Whether letting go of a victim this low on blood kills it. The better the drinker feeds,
/// the less blood a victim needs left to be safe.
pub(crate) fn feed_release_kills(level: i32, victim_blood: f32, roll: f32) -> bool {
    let safe_blood = if level > 0 { 25.0 / level as f32 } else { 25.0 };
    victim_blood < safe_blood && victim_blood < roll * safe_blood
}

impl GameRuntime {
    /// Whether the actor drinks from someone, or someone drinks from it.
    pub fn actor_in_feeding(&self, actor_guid: i32) -> bool {
        self.feeder_of(actor_guid).is_some()
    }

    /// Who does the drinking in the feeding the actor takes part in.
    pub fn feeder_of(&self, actor_guid: i32) -> Option<i32> {
        if self.feed_bites.contains_key(&actor_guid) {
            return Some(actor_guid);
        }
        self.feed_bites
            .iter()
            .find(|(_, bite)| bite.victim_guid == actor_guid)
            .map(|(&feeder_guid, _)| feeder_guid)
    }

    pub fn feed_bite(&self, feeder_guid: i32) -> Option<FeedBite> {
        self.feed_bites.get(&feeder_guid).copied()
    }

    pub fn feeders(&self) -> Vec<i32> {
        self.feed_bites.keys().copied().collect()
    }

    /// Those who walk up to a victim by their own means, so that nothing else orders them about.
    pub fn set_feed_chasers(&mut self, chasers: BTreeSet<i32>) {
        self.feed_chasers = chasers;
    }

    /// Whether the actor drinks until it has had enough, rather than until it is told to stop:
    /// all but the controlled player do, and so does that one in a frenzy.
    pub fn feeds_by_itself(&self, feeder_guid: i32) -> bool {
        feeder_guid != self.current_player_guid()
            || self
                .world_state
                .actor(feeder_guid)
                .is_some_and(|feeder| feeder.ai_mode_raw == Some(AI_MODE_RAW_FRENZIED))
    }

    fn feed_level(&self, actor_guid: i32) -> i32 {
        self.sessions
            .iter()
            .find_map(|session| {
                session
                    .session
                    .script_runtime
                    .host()
                    .actor_discipline_levels_named(actor_guid)
                    .into_iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case("Feed"))
            })
            .map_or(UNTAUGHT_FEED_LEVEL, |(_, level)| level)
    }

    fn actors_share_team(&self, first_guid: i32, second_guid: i32) -> bool {
        let team = |guid: i32| self.actor_team(guid);
        team(first_guid).is_some() && team(first_guid) == team(second_guid)
    }

    /// Why the actor cannot set out to drink from the other, if it cannot. `biteable` tells
    /// whether the victim's model can show being drunk from.
    pub fn feed_refusal(
        &self,
        feeder_guid: i32,
        victim_guid: i32,
        biteable: bool,
    ) -> Option<FeedRefusal> {
        let (Some(feeder), Some(victim)) = (
            self.world_state.actor(feeder_guid),
            self.world_state.actor(victim_guid),
        ) else {
            return Some(FeedRefusal::Barred);
        };
        let ghoul_drinks = self.actor_archetype_value(feeder_guid) == ACTOR_KIND_GHOUL;
        if (feeder.flags | victim.flags) & THING_AF_ETHEREAL != 0
            || (ghoul_drinks && self.actor_archetype_value(victim_guid) != ACTOR_KIND_VAMPIRE)
            || victim.flags & (THING_AF_NOFEED | THING_AF_DEAD) != 0
            || !biteable
        {
            return Some(FeedRefusal::Barred);
        }
        if self.actor_in_feeding(victim_guid) {
            return Some(FeedRefusal::Taken);
        }
        let full = self.actor_current_stat_value(feeder_guid, ACTOR_STAT_MAX_BLOOD)
            <= self.actor_current_stat_value(feeder_guid, ACTOR_STAT_BLOOD);
        (full && victim.flags & (THING_AF_NEUTRAL | THING_AF_TALKTO) != 0)
            .then_some(FeedRefusal::Sated)
    }

    /// Whether the drinker, standing here, is near enough to its victim to take hold of it.
    pub fn feed_in_reach(&self, feeder_guid: i32, feeder_at: [f32; 3], victim_guid: i32) -> bool {
        /// How far apart the two may stand, from the side of one to the side of the other.
        const REACH: f32 = 60.0;
        /// How much higher or lower the victim may stand.
        const STEP: f32 = 96.0;
        let Some(victim_at) = self.actor_position(victim_guid) else {
            return false;
        };
        let apart = glam::Vec2::new(victim_at[0] - feeder_at[0], victim_at[1] - feeder_at[1]);
        (victim_at[2] - feeder_at[2]).abs() <= STEP
            && apart.length()
                - self.actor_collision_radius(feeder_guid)
                - self.actor_collision_radius(victim_guid)
                <= REACH
    }

    /// Whether the victim fights back as the drinker reaches for it, and gets away. Companions,
    /// those who mean no harm, the unarmed and the mesmerized let themselves be held.
    pub fn feed_resistance(&mut self, feeder_guid: i32, victim_guid: i32) -> FeedResistance {
        /// The team that never fights back.
        const UNRESISTING_TEAM: i32 = 10;
        let Some(victim) = self.world_state.actor(victim_guid) else {
            return FeedResistance::BreaksFree;
        };
        if victim.ai_mode_raw == Some(AI_MODE_RAW_MESMERIZED)
            || victim.flags & (THING_AF_NEUTRAL | THING_AF_TALKTO) != 0
            || self.actor_team(victim_guid) == Some(UNRESISTING_TEAM)
            || self.actors_share_team(feeder_guid, victim_guid)
            || self.actor_active_weapon_item(victim_guid).is_none()
        {
            return FeedResistance::None;
        }
        let protection = self
            .actor_additive_effect_type_value(victim_guid, EFFECT_TYPE_FEEDPROT, 0)
            .filter(|value| value.is_finite())
            .unwrap_or(0.0);
        let chance = feed_hold_chance(
            self.feed_level(feeder_guid),
            self.actor_current_stat_value(feeder_guid, ACTOR_STAT_WITS),
            self.actor_current_stat_value(victim_guid, ACTOR_STAT_WITS),
            protection,
        );
        if chance < self.next_game_random_unit() * 100.0 {
            FeedResistance::BreaksFree
        } else {
            FeedResistance::Overcome
        }
    }

    /// How long at most an actor drinks from one victim beyond the shortest while.
    pub fn feed_duration_ms(&self, feeder_guid: i32) -> i32 {
        self.actor_ai_profiles
            .get(&feeder_guid)
            .map_or(DEFAULT_FEED_DURATION_MS, |profile| profile.feed_duration_ms)
    }

    /// Whether the drinker asks for the victim's wrist: a party member in its right mind does
    /// of one of its own.
    pub fn feeds_from_wrist(&self, feeder_guid: i32, victim_guid: i32) -> bool {
        self.world_state.players.contains_key(&feeder_guid)
            && self
                .world_state
                .actor(feeder_guid)
                .is_some_and(|feeder| feeder.ai_mode_raw != Some(AI_MODE_RAW_FRENZIED))
            && self.actors_share_team(feeder_guid, victim_guid)
    }

    /// Whether a companion has blood enough to offer its wrist.
    pub fn gives_wrist(&self, victim_guid: i32) -> bool {
        self.actor_current_stat_value(victim_guid, ACTOR_STAT_BLOOD) > WRIST_BLOOD_KEPT
    }

    /// The drinker takes hold of its victim, which is held fast from now on.
    pub fn begin_feeding(
        &mut self,
        feeder_guid: i32,
        victim_guid: i32,
        wrist: bool,
    ) -> ScriptEffects {
        self.feed_chasers.remove(&feeder_guid);
        for actor_guid in [feeder_guid, victim_guid] {
            self.halt_actor_walk(actor_guid);
            if let Some(actor) = self.world_state.actors.get_mut(&actor_guid) {
                actor.action_attack = None;
            }
        }
        let held_before = self
            .world_state
            .actors
            .get_mut(&victim_guid)
            .is_some_and(|victim| std::mem::replace(&mut victim.restrained, true));
        self.feed_bites.insert(
            feeder_guid,
            FeedBite {
                victim_guid,
                wrist,
                held_before,
            },
        );
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                actor_guid: victim_guid,
                target_guid: feeder_guid,
            });
        self.seed_actor_target(victim_guid, feeder_guid);
        self.dispatch_actor_feed(feeder_guid, victim_guid, FEED_STARTED)
    }

    /// Puts an actor somewhere at once, turned the way `forward` points.
    pub fn stand_actor_at(
        &mut self,
        actor_guid: i32,
        position: [f32; 3],
        forward: glam::Vec2,
    ) -> Vec<ScriptRenderUpdate> {
        let mut updates = Vec::new();
        if let Some((session_index, _, _, _)) = self.actor_render_position(actor_guid) {
            updates.extend(self.set_position_render_update(session_index, actor_guid, position));
        }
        self.seed_thing_position(actor_guid, position);
        updates.extend(self.face_actor_towards_position(
            actor_guid,
            [
                position[0] + forward.x * 100.0,
                position[1] + forward.y * 100.0,
                position[2],
            ],
        ));
        updates
    }

    /// Whether both of a feeding are still there for it.
    pub fn feeding_holds(&self, feeder_guid: i32) -> bool {
        let present = |guid: i32| {
            self.world_state.actor(guid).is_some()
                && self
                    .world_state
                    .thing(guid)
                    .is_none_or(|thing| thing.flags & THING_FLAG_REMOVE == 0)
        };
        self.feed_bites
            .get(&feeder_guid)
            .is_some_and(|bite| present(feeder_guid) && present(bite.victim_guid))
    }

    /// One sip: blood passes from the victim to the drinker, by the worth the drinker's kind
    /// makes of it.
    pub fn sip_blood(&mut self, feeder_guid: i32) -> (FeedSip, ScriptEffects) {
        let effects = ScriptEffects::default();
        let Some(bite) = self.feed_bite(feeder_guid) else {
            return (FeedSip::Stops, effects);
        };
        if !self.feeding_holds(feeder_guid) {
            return (FeedSip::Stops, effects);
        }
        let victim_guid = bite.victim_guid;
        let blood_left = self.actor_current_stat_value(victim_guid, ACTOR_STAT_BLOOD) - SIP_BLOOD;
        if bite.wrist && blood_left <= WRIST_BLOOD_KEPT {
            return (FeedSip::Denied, effects);
        }
        let gain = self.actor_current_stat_value(feeder_guid, ACTOR_STAT_BLOOD_RATING) * SIP_BLOOD;
        self.apply_actor_base_stat_delta(feeder_guid, ACTOR_STAT_BLOOD, gain);
        let dead = self
            .world_state
            .actor(victim_guid)
            .is_none_or(|victim| victim.flags & THING_AF_DEAD != 0);
        if dead || blood_left <= 0.0 {
            let end = if bite.wrist {
                FeedSip::Stops
            } else {
                FeedSip::Drained
            };
            return (end, effects);
        }
        self.apply_actor_base_stat_delta(victim_guid, ACTOR_STAT_BLOOD, -SIP_BLOOD);
        let mut effects = self.apply_ai_panic_alert_event(victim_guid, FEED_ALERT_RADIUS);
        let told = self.dispatch_actor_feed(feeder_guid, victim_guid, FEED_GOES_ON);
        Self::merge_script_effects(&mut effects, told);
        (FeedSip::GoesOn, effects)
    }

    /// How soon the next sip follows: some drink twice as fast.
    pub fn sip_interval(&self, feeder_guid: i32) -> Duration {
        let fast = self
            .world_state
            .actor(feeder_guid)
            .is_some_and(|feeder| feeder.flags & THING_AF_FASTDRINKER != 0);
        Duration::from_millis(if fast { 500 } else { 1000 })
    }

    /// Whether letting go of the victim's neck now kills it.
    pub fn letting_go_kills(&mut self, feeder_guid: i32) -> bool {
        let Some(bite) = self.feed_bite(feeder_guid).filter(|bite| !bite.wrist) else {
            return false;
        };
        let level = self.feed_level(feeder_guid);
        let blood = self.actor_current_stat_value(bite.victim_guid, ACTOR_STAT_BLOOD);
        // Only a victim low enough on blood makes a roll of it.
        feed_release_kills(level, blood, 1.0) && {
            let roll = self.next_game_random_unit();
            feed_release_kills(level, blood, roll)
        }
    }

    fn release_feed_victim(&mut self, feeder_guid: i32) -> Option<FeedBite> {
        let bite = self.feed_bites.remove(&feeder_guid)?;
        if let Some(victim) = self.world_state.actors.get_mut(&bite.victim_guid) {
            victim.restrained = bite.held_before;
        }
        Some(bite)
    }

    /// The drinker lets its victim go. Townsfolk run from it; anyone else is left to make up
    /// its mind anew.
    pub fn end_feeding(&mut self, feeder_guid: i32) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        let Some(bite) = self.release_feed_victim(feeder_guid) else {
            return effects;
        };
        let victim_guid = bite.victim_guid;
        let victim_lives = self
            .world_state
            .actor(victim_guid)
            .is_some_and(|victim| victim.flags & THING_AF_DEAD == 0);
        if victim_lives {
            let now = re_core::clock::now();
            let timid = self
                .actor_ai_profiles
                .get(&victim_guid)
                .is_some_and(|profile| {
                    profile.initial_mode_raw == AI_MODE_RAW_PEDWANDER || profile.search_style == 1
                });
            if !(timid
                && self.apply_afraid_transition(victim_guid, feeder_guid, now, false, &mut effects))
            {
                self.world_state
                    .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                        actor_guid: victim_guid,
                        target_guid: 0,
                    });
                self.seed_actor_target(victim_guid, 0);
                self.mark_ai_update_due(victim_guid, now);
            }
        }
        self.mark_ai_update_due(feeder_guid, re_core::clock::now());
        let told = self.dispatch_actor_feed(feeder_guid, victim_guid, FEED_STOPPED);
        Self::merge_script_effects(&mut effects, told);
        effects
    }

    /// The drinker has drunk its victim dry, or let it go too late. Nothing kills one that
    /// cannot be harmed.
    pub fn drain_feed_victim(&mut self, feeder_guid: i32) -> Option<CombatReport> {
        let victim_guid = self.feed_bite(feeder_guid)?.victim_guid;
        let target = self.actor_target_for_guid(victim_guid, [0.0; 3]);
        self.release_feed_victim(feeder_guid)?;
        let victim = self.world_state.actor(victim_guid)?;
        let (old_health_bits, old_flags) = (victim.health_bits, victim.flags);
        let old_health = f32::from_bits(old_health_bits);
        let mut effects = ScriptEffects::default();
        let mut new_world_commands = 0;
        let kills = old_flags & (THING_AF_INVUL | THING_AF_DEAD) == 0;
        if kills {
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorSetHealth {
                    actor_guid: victim_guid,
                    old_health_bits,
                    new_health_bits: 0.0f32.to_bits(),
                });
            self.seed_actor_health_bits(victim_guid, 0.0f32.to_bits());
            self.note_actor_hurt(
                victim_guid,
                old_health_bits,
                0.0f32.to_bits(),
                old_health,
                0,
                feeder_guid,
            );
            self.tell_what_hurt(victim_guid, HurtBy::Drinking);
            new_world_commands =
                1 + self.lay_actor_dead(victim_guid, old_flags, feeder_guid, &mut effects);
        }
        let told = self.dispatch_actor_feed(feeder_guid, victim_guid, FEED_KILLED);
        Self::merge_script_effects(&mut effects, told);
        Some(CombatReport {
            target: target?,
            old_health,
            new_health: if kills { 0.0 } else { old_health },
            damage: if kills { old_health } else { 0.0 },
            killed: kills,
            new_world_commands: new_world_commands + effects.new_world_commands,
            render_updates: effects.render_updates,
            sequence_events: effects.sequence_events,
        })
    }

    /// Tells the scripts watching the drinker how its feeding goes.
    pub fn dispatch_actor_feed(
        &mut self,
        feeder_guid: i32,
        victim_guid: i32,
        status: i32,
    ) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        let Ok(feeder_handle) = u32::try_from(feeder_guid) else {
            return effects;
        };
        for session_index in 0..self.sessions.len() {
            let invocations = self.sessions[session_index]
                .session
                .actorfeed(feeder_handle, victim_guid, status)
                .len();
            if invocations == 0 {
                continue;
            }
            let callback_effects = self.collect_post_callback_effects(session_index);
            Self::merge_script_effects(&mut effects, callback_effects);
        }
        effects
    }

    /// The blood the drinker's victim has left and the most it can hold.
    pub fn feed_victim_blood(&self, feeder_guid: i32) -> Option<(f32, f32)> {
        let bite = self.feed_bite(feeder_guid)?;
        let alive = self
            .world_state
            .actor(bite.victim_guid)
            .is_some_and(|victim| victim.flags & THING_AF_DEAD == 0);
        alive.then(|| {
            (
                self.actor_current_stat_value(bite.victim_guid, ACTOR_STAT_BLOOD),
                self.actor_current_stat_value(bite.victim_guid, ACTOR_STAT_MAX_BLOOD),
            )
        })
    }

    /// Whether killing this one costs the killer humanity.
    pub fn killing_costs_humanity(&self, victim_guid: i32, killer_guid: i32) -> bool {
        let has = |guid: i32, flag: i32| {
            self.world_state
                .actor(guid)
                .is_some_and(|actor| actor.flags & flag != 0)
        };
        has(victim_guid, THING_AF_HUMANITYLOSS) && has(killer_guid, THING_AF_HUMANITYTRACK)
    }

    /// A vampire that minds its humanity loses some for killing an innocent, by its own hand
    /// or by something it sent.
    pub(crate) fn take_humanity_for_killing(&mut self, victim_guid: i32, killer_guid: i32) {
        let killer_guid = if self.world_state.actor(killer_guid).is_some() {
            killer_guid
        } else {
            self.world_state
                .thing(killer_guid)
                .and_then(|thing| thing.owner_guid)
                .unwrap_or(0)
        };
        if self.killing_costs_humanity(victim_guid, killer_guid)
            && self.actor_archetype_value(killer_guid) == ACTOR_KIND_VAMPIRE
            && self.apply_actor_base_stat_delta(
                killer_guid,
                ACTOR_STAT_HUMANITY,
                -KILLING_HUMANITY_LOSS,
            )
        {
            self.humanity_losses.push(killer_guid);
        }
    }

    /// The vampires that lost some of their humanity since last asked.
    pub fn take_humanity_losses(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.humanity_losses)
    }

    /// Walks a drinker that no one steers up to its victim.
    pub fn step_feed_chase(
        &mut self,
        feeder_guid: i32,
        victim_guid: i32,
        run: bool,
        dt: f32,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> ChaseTick {
        let mut updates = Vec::new();
        let mut moving = BTreeSet::new();
        let mut running = BTreeSet::new();
        let place = self
            .actor_render_position(feeder_guid)
            .zip(self.actor_position(victim_guid));
        if let Some(((session_index, thing_handle, thing_index, from), victim_at)) = place
            && !self.feed_in_reach(feeder_guid, from, victim_guid)
        {
            let speed = self
                .actor_ai_profiles
                .get(&feeder_guid)
                .map(|profile| {
                    if run {
                        profile.run_speed
                    } else {
                        profile.walk_speed
                    }
                })
                .filter(|speed| speed.is_finite() && *speed > 0.0)
                .unwrap_or(NPC_CHASE_SPEED)
                * self.actor_move_speed_multiplier(feeder_guid);
            let way = glam::Vec2::new(victim_at[0] - from[0], victim_at[1] - from[1]);
            let step = (speed.max(0.0) * dt.clamp(0.0, 0.05)).min(way.length());
            if step.is_finite() && step > 0.0001 {
                let stride = way.normalize_or_zero() * step;
                let desired = [from[0] + stride.x, from[1] + stride.y, from[2]];
                let to = self.resolve_actor_ground_move(
                    feeder_guid,
                    from,
                    desired,
                    victim_at,
                    collision,
                );
                if interaction_distance(from, to) > 0.0001 {
                    if let Some(orientation) = self.walk_orientation(feeder_guid, from, to) {
                        updates.extend(self.turn_actor_render_update(
                            feeder_guid,
                            (session_index, thing_handle),
                            thing_index,
                            from,
                            orientation,
                        ));
                    }
                    updates.extend(self.set_position_render_update(session_index, feeder_guid, to));
                    self.seed_thing_position(feeder_guid, to);
                    moving.insert(feeder_guid);
                    if run {
                        running.insert(feeder_guid);
                    }
                }
            }
        }
        let mut previous = BTreeSet::new();
        if self.feed_chase_locomotion.remove(&feeder_guid) {
            previous.insert(feeder_guid);
        }
        let motion_updates = self.sync_npc_chase_locomotion(&previous, &moving, &running);
        self.feed_chase_locomotion.extend(moving);
        ChaseTick {
            render_updates: updates,
            motion_updates,
        }
    }
}
