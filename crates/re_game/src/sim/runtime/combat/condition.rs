//! What wounds do to a body and a mind: the weakness they bring, the frenzy they stir, and the
//! health and blood a new rank adds.

use super::*;

const FRENZY: i32 = 8;
const APPEARANCE: i32 = 13;
const FRENZY_RATING: i32 = 14;
const MANA: i32 = 0x11;
const MAX_MANA: i32 = 0x12;

const FRENZY_BREAKS_OUT: f32 = 100.0;
const FRENZY_NEAR: f32 = 80.0;
const FRENZY_ENDS: f32 = 25.0;
/// A player's frenzy goes no higher.
const PLAYER_FRENZY_MOST: f32 = 100.0;

/// The share of its blood under which a vampire says that it runs low.
const LOW_BLOOD_SHARE: f32 = 0.2;

/// The clan weakness of those whose looks suffer from their frenzies.
const WEAKNESS_FRENZY_MARKS: u32 = 0x1;
const FRENZY_MARKS_CHANCE: f32 = 0.1;

const EFFECT_TYPE_FRENZY: u32 = 24;

const WOUND_EFFECTS: [&str; 3] = ["ef_dmg_dexterity", "ef_dmg_strength", "ef_dmg_movespeed"];

/// What the first to the fourth rank add to the most blood, or mana for a human, and to the
/// most health, for vampires, ghouls and humans.
const RANK_GAINS: [[[f32; 2]; 4]; 3] = [
    [[20., 20.], [20., 30.], [30., 50.], [40., 100.]],
    [[10., 25.], [10., 40.], [15., 75.], [20., 150.]],
    [[20., 20.], [40., 40.], [60., 60.], [80., 80.]],
];

/// The effects that end as an actor comes to a place.
const FORMS_LEFT_BEHIND: [&str; 2] = ["ef_disc_earthmeld", "ef_disc_mistform"];

/// Coming by more money than this is worth a word now and then.
const GOLD_WORTH_A_WORD: i32 = 10;
const GOLD_WORD_CHANCE: f32 = 0.2;

/// Something that befell an actor and shows in how it acts and sounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorMoment {
    Frenzy,
    FrenzyOver,
    NearFrenzy,
    LowBlood,
    NewRank,
    Staked,
    Unstaked,
    /// The actor has its first enemy. It takes at least `delay_ms` to come to itself, and gets
    /// up from its rest if it `stirs`.
    WokeUp {
        stirs: bool,
        delay_ms: i32,
    },
    /// The actor caught sight of an enemy; a guard makes ready for `delay_ms` at least.
    Noticed {
        guard: bool,
        delay_ms: i32,
    },
    Taunt,
    /// The actor came back from death.
    Revived,
    PickedUpGold(i32),
    GotGold,
    CannotWear,
}

/// An actor was given some of its health back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ActorHealing {
    pub(crate) actor_guid: i32,
    pub(crate) amount: f32,
    pub(crate) old_health: f32,
}

/// How bad an actor's wounds are, from none to the worst it lives with.
pub(crate) fn wound_level(health: f32, max_health: f32) -> i32 {
    let share = health / max_health;
    if share > 0.69 {
        0
    } else if share > 0.39 {
        1
    } else if share > 0.19 {
        2
    } else {
        4
    }
}

/// How much a wound stirs the frenzy of one with a beast: more when it is short of blood and
/// quick to anger, more by fire, less when it keeps its wits.
pub(crate) fn frenzy_from_wound(
    damage: f32,
    damage_type: i32,
    blood: f32,
    frenzy_rating: f32,
    wits: f32,
) -> f32 {
    let mut stirred = (2.0 - blood * 0.015) * (0.5 + frenzy_rating * 0.015) * damage;
    if damage_type == 4 {
        stirred *= 1.25;
    }
    if wits > 20.0 {
        stirred *= 1.0 - wits * 0.008;
    }
    stirred
}

impl GameRuntime {
    /// What befell actors since last asked.
    pub fn take_actor_moments(&mut self) -> Vec<(i32, ActorMoment)> {
        std::mem::take(&mut self.actor_moments)
    }

    /// Lets the wounds, the healing and the experience of the last frame tell on actors, and
    /// begins and ends their frenzies.
    pub fn advance_conditions(&mut self) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        if !std::mem::replace(&mut self.arrivals_settled, true) {
            self.settle_arrivals(&mut effects);
        }
        for (player_guid, rank) in std::mem::take(&mut self.world_state.rank_gains) {
            self.give_rank(player_guid, rank);
        }
        for hurt in std::mem::take(&mut self.unsettled_hurts) {
            if !hurt.killed && self.actor_is_alive(hurt.actor_guid) {
                self.stir_frenzy_by_wound(&hurt);
                self.weaken_by_wounds(hurt.actor_guid, &mut effects);
            }
        }
        for healing in std::mem::take(&mut self.actor_healings) {
            if self.actor_is_alive(healing.actor_guid) {
                self.settle_healing(healing, &mut effects);
            }
        }
        self.watch_frenzy_and_blood(&mut effects);
        self.wake_the_targeting(&mut effects);
        for (actor_guid, amount, picked_up) in std::mem::take(&mut self.world_state.gold_gains) {
            if picked_up && actor_guid == self.current_player_guid() {
                self.actor_moments
                    .push((actor_guid, ActorMoment::PickedUpGold(amount)));
            }
            if amount > GOLD_WORTH_A_WORD && self.next_game_random_unit() < GOLD_WORD_CHANCE {
                self.actor_moments.push((actor_guid, ActorMoment::GotGold));
            }
        }
        effects
    }

    /// No one stays one with the earth of another place, or mist, on the way to this one or
    /// out of a saved game.
    fn settle_arrivals(&mut self, effects: &mut ScriptEffects) {
        for actor_guid in self.world_state.actors.keys().copied().collect::<Vec<_>>() {
            self.change_actor_effects(actor_guid, &FORMS_LEFT_BEHIND, &[], effects);
        }
    }

    /// Wakes everyone who has come by an enemy for the first time.
    fn wake_the_targeting(&mut self, effects: &mut ScriptEffects) {
        let player_guid = self.current_player_guid();
        let woken = self
            .world_state
            .actors
            .values()
            .filter(|actor| actor.guid != player_guid && actor.flags & THING_AF_DEAD == 0)
            .filter_map(|actor| Some((actor.guid, actor.target_guid?)))
            .filter(|&(guid, target_guid)| self.wakes_at(guid, target_guid))
            .collect::<Vec<_>>();
        for (actor_guid, target_guid) in woken {
            self.wake_actor(actor_guid, target_guid, effects, 0);
        }
    }

    pub(crate) fn wakes_at(&self, actor_guid: i32, target_guid: i32) -> bool {
        actor_awaken_target_transition(
            self.world_state
                .actor(actor_guid)
                .is_some_and(|actor| actor.ai_mode_raw.is_some()),
            target_guid,
            self.actor_awakened.contains(&actor_guid),
        )
    }

    pub(crate) fn wake_actor(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        self.actor_awakened.insert(actor_guid);
        let flags = self
            .world_state
            .actor(actor_guid)
            .map_or(0, |actor| actor.flags);
        let stirs = flags & THING_AF_STARTHIDDEN != 0;
        if stirs {
            let new_flags = flags & !THING_AF_STARTHIDDEN;
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorSetFlags {
                    actor_guid,
                    old_flags: flags,
                    new_flags,
                    changed_flags: THING_AF_STARTHIDDEN,
                    flags2: false,
                });
            self.seed_actor_flags(actor_guid, new_flags, false);
            effects.new_world_commands += 1;
        }
        let delay_ms = self.wakeup_delay_ms(actor_guid);
        self.actor_moments
            .push((actor_guid, ActorMoment::WokeUp { stirs, delay_ms }));
        self.dispatch_actor_awakened(actor_guid, target_guid, effects, depth);
    }

    fn wakeup_delay_ms(&self, actor_guid: i32) -> i32 {
        self.actor_ai_profiles
            .get(&actor_guid)
            .map_or(0, |profile| profile.wakeup_delay_ms.max(0))
    }

    /// An actor on the lookout caught sight of an enemy.
    pub(crate) fn note_enemy_noticed(&mut self, actor_guid: i32, guard: bool) {
        let delay_ms = self.wakeup_delay_ms(actor_guid);
        self.actor_moments
            .push((actor_guid, ActorMoment::Noticed { guard, delay_ms }));
    }

    fn actor_is_alive(&self, actor_guid: i32) -> bool {
        self.world_state.actor(actor_guid).is_some_and(|actor| {
            actor.flags & THING_AF_DEAD == 0
                && f32::from_bits(actor.health_bits) >= ACTOR_LEAST_LIVING_HEALTH
        })
    }

    fn actor_has_beast(&self, actor_guid: i32) -> bool {
        matches!(
            self.actor_archetype_value(actor_guid),
            ACTOR_KIND_VAMPIRE | ACTOR_KIND_GHOUL
        )
    }

    fn change_frenzy(&mut self, actor_guid: i32, change: f32) {
        if !self.actor_has_beast(actor_guid) {
            return;
        }
        let frenzy = self.actor_current_stat_value(actor_guid, FRENZY);
        let change = if self.world_state.player(actor_guid).is_some() {
            change.min((PLAYER_FRENZY_MOST - frenzy).max(0.0))
        } else {
            change
        };
        self.apply_actor_base_stat_delta(actor_guid, FRENZY, change);
    }

    fn stir_frenzy_by_wound(&mut self, hurt: &ActorHurt) {
        let stat = |stat| self.actor_current_stat_value(hurt.actor_guid, stat);
        let stirred = frenzy_from_wound(
            hurt.damage,
            hurt.damage_type,
            stat(ACTOR_STAT_BLOOD),
            stat(FRENZY_RATING),
            stat(ACTOR_STAT_WITS),
        );
        self.change_frenzy(hurt.actor_guid, stirred);
    }

    fn settle_healing(&mut self, healing: ActorHealing, effects: &mut ScriptEffects) {
        self.change_frenzy(healing.actor_guid, -healing.amount);
        let Some(actor) = self.world_state.actor(healing.actor_guid) else {
            return;
        };
        let health = f32::from_bits(actor.health_bits);
        let max_health = f32::from_bits(actor.max_health_bits);
        if wound_level(health, max_health) != wound_level(healing.old_health, max_health) {
            self.weaken_by_wounds(healing.actor_guid, effects);
        }
    }

    /// Gives an actor the weakness its wounds bring, in place of what it had. One in a frenzy
    /// feels none.
    fn weaken_by_wounds(&mut self, actor_guid: i32, effects: &mut ScriptEffects) {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return;
        };
        let level = if actor.is_frenzied() {
            0
        } else {
            wound_level(
                f32::from_bits(actor.health_bits),
                f32::from_bits(actor.max_health_bits),
            )
        };
        // The level of each effect, and how long the actor limps.
        let weakness: &[(&str, i32, i32)] = match level {
            1 => &[(WOUND_EFFECTS[0], 1, 0)],
            2 => &[
                (WOUND_EFFECTS[0], 2, 0),
                (WOUND_EFFECTS[1], 2, 0),
                (WOUND_EFFECTS[2], 2, 8_000),
            ],
            4 => &[
                (WOUND_EFFECTS[0], 3, 0),
                (WOUND_EFFECTS[1], 3, 0),
                (WOUND_EFFECTS[2], 4, 50_000),
            ],
            _ => &[],
        };
        self.change_actor_effects(actor_guid, &WOUND_EFFECTS, weakness, effects);
    }

    /// Ends the effects of an actor named in `ending`, then gives it others, each with its
    /// level and how long it lasts.
    pub(crate) fn change_actor_effects(
        &mut self,
        actor_guid: i32,
        ending: &[&str],
        given: &[(&str, i32, i32)],
        effects: &mut ScriptEffects,
    ) {
        let Some(session) = self.sessions.first_mut() else {
            return;
        };
        let host = session.session.script_runtime.host_mut();
        let mut changed = false;
        for name in ending {
            changed |= host.remove_actor_effect_if_present_by_name(actor_guid, name);
        }
        for &(name, level, duration_ms) in given {
            changed |= host
                .add_actor_effect_by_level(actor_guid, name, level, duration_ms)
                .is_some();
        }
        if changed {
            self.collect_new_world_command_effects(0, effects, 0);
        }
    }

    /// Looks at how the frenzy and the blood of each actor changed since the last look.
    fn watch_frenzy_and_blood(&mut self, effects: &mut ScriptEffects) {
        let actors = self.world_state.actors.keys().copied().collect::<Vec<_>>();
        self.watched_stats
            .retain(|guid, _| self.world_state.actors.contains_key(guid));
        for actor_guid in actors {
            if !self.actor_is_alive(actor_guid) || !self.actor_has_beast(actor_guid) {
                continue;
            }
            let frenzy = self.actor_current_stat_value(actor_guid, FRENZY);
            let blood = self.actor_current_stat_value(actor_guid, ACTOR_STAT_BLOOD);
            let Some([old_frenzy, old_blood]) =
                self.watched_stats.insert(actor_guid, [frenzy, blood])
            else {
                self.recall_frenzy(actor_guid);
                continue;
            };
            let frenzied = self
                .world_state
                .actor(actor_guid)
                .is_some_and(crate::RuntimeActorState::is_frenzied);
            if frenzied && frenzy <= FRENZY_ENDS {
                self.set_actor_frenzy(actor_guid, false, effects);
            } else if !frenzied && frenzy >= FRENZY_BREAKS_OUT {
                self.set_actor_frenzy(actor_guid, true, effects);
            } else if frenzy >= FRENZY_NEAR && old_frenzy < FRENZY_NEAR {
                self.actor_moments
                    .push((actor_guid, ActorMoment::NearFrenzy));
            }
            let low =
                self.actor_current_stat_value(actor_guid, ACTOR_STAT_MAX_BLOOD) * LOW_BLOOD_SHARE;
            if blood <= low && old_blood > low {
                self.actor_moments.push((actor_guid, ActorMoment::LowBlood));
            }
        }
    }

    /// An actor that comes into the scene in a frenzy is still in it.
    fn recall_frenzy(&mut self, actor_guid: i32) {
        let in_frenzy = self.sessions.iter().any(|session| {
            session
                .session
                .script_runtime
                .host()
                .actor_effect_guid_for_type(actor_guid, EFFECT_TYPE_FRENZY, 0)
                .is_some()
        });
        let known = self
            .world_state
            .actor(actor_guid)
            .is_none_or(crate::RuntimeActorState::is_frenzied);
        if in_frenzy && !known {
            if let Some(actor) = self.world_state.actors.get_mut(&actor_guid) {
                actor.frenzied = true;
            }
            self.apply_frenzy_state_transition(actor_guid, false, true, re_core::clock::now());
        }
    }

    /// Brings on or ends an actor's frenzy. The staked have none.
    pub(crate) fn set_actor_frenzy(
        &mut self,
        actor_guid: i32,
        frenzied: bool,
        effects: &mut ScriptEffects,
    ) {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return;
        };
        if frenzied && actor.flags & THING_AF_STAKED != 0 {
            return;
        }
        if frenzied {
            self.change_actor_effects(actor_guid, &WOUND_EFFECTS, &[], effects);
        }
        let (Some(session), Ok(handle)) = (self.sessions.first_mut(), u32::try_from(actor_guid))
        else {
            return;
        };
        let host = session.session.script_runtime.host_mut();
        host.seed_actor_frenzied(actor_guid, !frenzied);
        host.actor_set_frenzy(&[crate::CodexHostValue::Object(handle)], frenzied);
        self.collect_new_world_command_effects(0, effects, 0);
        let marked = frenzied
            && self
                .player_clan_definitions
                .get(&actor_guid)
                .is_some_and(|clan| clan.weakness_flags & WEAKNESS_FRENZY_MARKS != 0)
            && self.next_game_random_unit() < FRENZY_MARKS_CHANCE;
        if marked {
            self.apply_actor_base_stat_delta(actor_guid, APPEARANCE, -1.0);
        }
        self.actor_moments.push((
            actor_guid,
            if frenzied {
                ActorMoment::Frenzy
            } else {
                ActorMoment::FrenzyOver
            },
        ));
    }

    /// A player has earned a rank: it can hold more blood and take more wounds, and has its
    /// fill of the one and some healing for the other.
    fn give_rank(&mut self, player_guid: i32, rank: usize) {
        let kind = self.actor_archetype_value(player_guid);
        let Some([resource, health]) = RANK_GAINS
            .get(usize::from(kind))
            .and_then(|ranks| ranks.get(rank.checked_sub(1)?))
            .copied()
        else {
            return;
        };
        let (stat, max_stat) = if kind == ACTOR_KIND_HUMAN {
            (MANA, MAX_MANA)
        } else {
            (ACTOR_STAT_BLOOD, ACTOR_STAT_MAX_BLOOD)
        };
        let base = |runtime: &Self, stat| {
            runtime
                .world_state
                .actor(player_guid)
                .and_then(|actor| actor.base_stat_bits.get(&stat))
                .copied()
                .map_or(0.0, f32::from_bits)
        };
        // What effects add to the most there is room for stays for good.
        let room = self.actor_current_stat_value(player_guid, max_stat) + resource;
        self.apply_actor_base_stat_delta(player_guid, max_stat, room - base(self, max_stat));
        let full = self.actor_current_stat_value(player_guid, max_stat);
        self.apply_actor_base_stat_delta(player_guid, stat, full - base(self, stat));

        if let Some(actor) = self.world_state.actor(player_guid) {
            let max_health = f32::from_bits(actor.max_health_bits) + health;
            let health_bits = actor.health_bits;
            self.world_state.seed_actor_health_profile_bits(
                player_guid,
                health_bits,
                max_health.to_bits(),
            );
            for session in &mut self.sessions {
                session
                    .session
                    .script_runtime
                    .host_mut()
                    .seed_actor_health_profile_bits(player_guid, health_bits, max_health.to_bits());
            }
            self.apply_actor_health_increase(player_guid, health);
        }
        self.actor_moments.push((player_guid, ActorMoment::NewRank));
    }

    /// An actor loses its head. Half the time that is its death; else it goes on without,
    /// in fear of whoever struck the blow for good.
    pub fn behead(&mut self, actor_guid: i32, attacker_guid: i32) -> ScriptEffects {
        const LASTS_MS: i32 = 100_000;
        let mut effects = ScriptEffects::default();
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return effects;
        };
        let max_health = f32::from_bits(actor.max_health_bits);
        let flags2 = actor.flags2 | THING_AF2_ISBEHEADED;
        let damage = if self.next_game_random_unit() >= 0.5 {
            max_health * 10.0
        } else {
            self.apply_afraid_transition(
                actor_guid,
                attacker_guid,
                re_core::clock::now(),
                true,
                &mut effects,
            );
            if let Some(actor) = self.world_state.actors.get_mut(&actor_guid) {
                actor.ai_mode_locked = true;
            }
            max_health * 0.2
        };
        if let Some(actor) = self.world_state.actors.get_mut(&actor_guid) {
            actor.flags2 = flags2;
        }
        self.seed_actor_flags(actor_guid, flags2, true);
        if let Some(session) = self.sessions.first_mut() {
            session
                .session
                .script_runtime
                .host_mut()
                .add_actor_effect_by_value(actor_guid, "ef_beheaded", damage.to_bits(), LASTS_MS);
            self.collect_new_world_command_effects(0, &mut effects, 0);
        }
        effects
    }
}
