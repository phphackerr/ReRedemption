//! Tests: frenzy, the weakness of the wounded, and what a new rank gives.

use super::lasting_effects::{HUMAN, VAMPIRE, scene};
use super::*;

const DEFINITIONS: &[u8] = b"\
ef_frenzy none 0 none 24 0 0 0x40 0 0 0 0 0 0 0 0 0
ef_frz_strength none 0 none 3 0 5 0x40 0 0 0 20 0 0 0 0 0
ef_frz_dexterity none 0 none 3 1 5 0x40 0 0 0 -10 0 0 0 0 0
ef_decreasefrenzy none 0 none 2 8 5 0x40 2000 0 0 -2 -4 -6 -8 -10 -12
ef_decreasefrenzyfast none 0 none 2 8 5 0x40 500 0 0 -2 -4 -6 -8 -10 -12
ef_dmg_dexterity none 0 none 3 1 5 0x40 0 0 0 0 0 -5 -10 -10 0
ef_dmg_strength none 0 none 3 0 5 0x40 0 0 0 0 0 0 -5 -10 0
ef_dmg_movespeed none 0 none 17 0 6 0x40 0 0 0 1.0 1.0 0.8 0.60 0.40 0.10
";

fn wounded_scene() -> GameRuntime {
    let mut runtime = scene(&PersistentRpgState::default());
    for session in &mut runtime.sessions {
        let host = session.session.script_runtime.host_mut();
        host.seed_effect_definitions(re_formats::parse_ned(DEFINITIONS));
        for actor in [HUMAN, VAMPIRE] {
            for stat in [0, 1] {
                host.seed_actor_base_stat_bits(actor, stat, 40f32.to_bits());
            }
        }
    }
    runtime.advance_conditions();
    runtime
}

fn wound(runtime: &mut GameRuntime, actor: i32, damage: f32) {
    let target = CombatTarget {
        actor_guid: actor,
        thing_handle: actor as u32,
        thing_index: 0,
        position: [0.0; 3],
        distance: 0.0,
        health: 100.0,
        flags: 0,
    };
    runtime.damage_actor(target, damage, 1, 0, None);
    runtime.advance_conditions();
}

fn stat(runtime: &GameRuntime, actor: i32, stat: i32) -> f32 {
    runtime.actor_current_stat_value(actor, stat)
}

#[test]
fn a_wound_stirs_the_beast_by_its_depth() {
    // Half its blood, no temper to speak of, no great wits.
    assert_eq!(frenzy_from_wound(10.0, 1, 50.0, 0.0, 10.0), 6.25);
    // Fire frightens the beast.
    assert_eq!(frenzy_from_wound(10.0, 4, 50.0, 0.0, 10.0), 7.8125);
    assert!(
        frenzy_from_wound(10.0, 1, 50.0, 0.0, 50.0) < frenzy_from_wound(10.0, 1, 50.0, 0.0, 10.0)
    );
    let mut runtime = wounded_scene();
    wound(&mut runtime, VAMPIRE, 10.0);
    assert_eq!(stat(&runtime, VAMPIRE, 8), 36.25);
    wound(&mut runtime, HUMAN, 10.0);
    // A human has no beast to stir.
    assert_eq!(stat(&runtime, HUMAN, 8), 30.0);
}

#[test]
fn frenzy_breaks_out_at_its_height_and_ends_when_it_has_burnt_low() {
    let mut runtime = wounded_scene();
    let moments = |runtime: &mut GameRuntime| {
        runtime.advance_conditions();
        runtime
            .take_actor_moments()
            .into_iter()
            .map(|(actor, moment)| {
                assert_eq!(actor, VAMPIRE);
                moment
            })
            .collect::<Vec<_>>()
    };
    let frenzied =
        |runtime: &GameRuntime| runtime.world_state.actor(VAMPIRE).unwrap().is_frenzied();
    runtime.apply_actor_base_stat_delta(VAMPIRE, 8, 55.0);
    assert_eq!(moments(&mut runtime), [ActorMoment::NearFrenzy]);
    runtime.apply_actor_base_stat_delta(VAMPIRE, 8, 20.0);
    assert_eq!(moments(&mut runtime), [ActorMoment::Frenzy]);
    assert!(frenzied(&runtime));
    assert_eq!(stat(&runtime, VAMPIRE, 0), 60.0);
    assert_eq!(stat(&runtime, VAMPIRE, 1), 30.0);
    runtime.apply_actor_base_stat_delta(VAMPIRE, 8, -75.0);
    assert_eq!(moments(&mut runtime), []);
    runtime.apply_actor_base_stat_delta(VAMPIRE, 8, -5.0);
    assert_eq!(moments(&mut runtime), [ActorMoment::FrenzyOver]);
    assert!(!frenzied(&runtime));
    assert_eq!(stat(&runtime, VAMPIRE, 0), 40.0);
}

#[test]
fn deep_wounds_slow_and_weaken_until_they_heal() {
    let mut runtime = wounded_scene();
    let state = |runtime: &GameRuntime| {
        [
            stat(runtime, HUMAN, 0),
            stat(runtime, HUMAN, 1),
            runtime.actor_move_speed_multiplier(HUMAN),
        ]
    };
    wound(&mut runtime, HUMAN, 25.0);
    assert_eq!(state(&runtime), [40.0, 40.0, 1.0]);
    wound(&mut runtime, HUMAN, 40.0);
    assert_eq!(state(&runtime), [40.0, 35.0, 0.8]);
    wound(&mut runtime, HUMAN, 20.0);
    assert_eq!(state(&runtime), [35.0, 30.0, 0.4]);
    runtime.apply_actor_health_increase(HUMAN, 80.0);
    runtime.advance_conditions();
    assert_eq!(state(&runtime), [40.0, 40.0, 1.0]);
}

#[test]
fn a_vampire_says_once_that_its_blood_runs_low() {
    let mut runtime = wounded_scene();
    for (loss, said) in [(-20.0, 0), (-15.0, 1), (-5.0, 0)] {
        runtime.apply_actor_base_stat_delta(VAMPIRE, ACTOR_STAT_BLOOD, loss);
        runtime.advance_conditions();
        assert_eq!(runtime.take_actor_moments().len(), said);
    }
}

#[test]
fn a_new_rank_adds_blood_and_health() {
    let mut runtime = wounded_scene();
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::PlayerAwardExperience {
            player_guid: VAMPIRE,
            xp: 4_999,
        });
    runtime.advance_conditions();
    assert!(runtime.take_actor_moments().is_empty());
    wound(&mut runtime, VAMPIRE, 30.0);
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::PlayerAwardExperience {
            player_guid: VAMPIRE,
            xp: 1,
        });
    runtime.advance_conditions();
    assert_eq!(
        runtime.take_actor_moments(),
        [(VAMPIRE, ActorMoment::NewRank)]
    );
    assert_eq!(stat(&runtime, VAMPIRE, ACTOR_STAT_MAX_BLOOD), 120.0);
    assert_eq!(stat(&runtime, VAMPIRE, ACTOR_STAT_BLOOD), 120.0);
    let actor = runtime.world_state.actor(VAMPIRE).unwrap();
    assert_eq!(f32::from_bits(actor.max_health_bits), 120.0);
    assert_eq!(f32::from_bits(actor.health_bits), 90.0);
}

#[test]
fn an_actor_wakes_once_when_it_first_has_an_enemy() {
    let mut runtime = wounded_scene();
    runtime.take_actor_moments();
    let mut profile = test_actor_ai_profile();
    profile.wakeup_delay_ms = 1500;
    runtime.actor_ai_profiles.insert(VAMPIRE, profile);
    let actor = runtime.world_state.actors.get_mut(&VAMPIRE).unwrap();
    actor.ai_mode_raw = Some(AI_MODE_RAW_ENEMYSEARCH);
    actor.flags |= THING_AF_STARTHIDDEN;
    runtime.advance_conditions();
    assert_eq!(runtime.take_actor_moments(), []);
    let target = |runtime: &mut GameRuntime, target_guid: i32| {
        runtime
            .world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                actor_guid: VAMPIRE,
                target_guid,
            });
        runtime.advance_conditions();
        runtime.take_actor_moments()
    };
    let woke = ActorMoment::WokeUp {
        stirs: true,
        delay_ms: 1500,
    };
    assert_eq!(target(&mut runtime, HUMAN), [(VAMPIRE, woke)]);
    let flags = runtime.world_state.actor(VAMPIRE).unwrap().flags;
    assert_eq!(flags & THING_AF_STARTHIDDEN, 0);
    assert_eq!(target(&mut runtime, 0), []);
    assert_eq!(target(&mut runtime, HUMAN), []);
}

#[test]
fn a_find_is_told_of_and_a_rich_one_is_worth_a_word_now_and_then() {
    let mut runtime = wounded_scene();
    assert_eq!(runtime.current_player_guid(), 0);
    runtime.world_state.sequence.current_player_guid = Some(VAMPIRE);
    runtime.take_actor_moments();
    let mut gain = |delta: i32, picked_up: bool| {
        let mut moments = Vec::new();
        for _ in 0..200 {
            runtime
                .world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorAddGold {
                    actor_guid: VAMPIRE,
                    delta,
                    picked_up,
                });
            runtime.advance_conditions();
            moments.extend(runtime.take_actor_moments());
        }
        let count = |wanted| moments.iter().filter(|(_, it)| *it == wanted).count();
        (
            count(ActorMoment::PickedUpGold(delta)),
            count(ActorMoment::GotGold),
        )
    };
    assert_eq!(gain(10, true), (200, 0));
    let (told, words) = gain(11, true);
    assert_eq!(told, 200);
    assert!((15..=70).contains(&words), "{words}");
    assert_eq!(gain(11, false).0, 0);
}
