//! Tests: drinking blood.

use super::lasting_effects::{HUMAN, VAMPIRE, scene};
use super::*;

const BLOOD: i32 = 6;
const HUMANITY: i32 = 7;

/// A human and a vampire beside each other, with this much blood each.
fn pair(human_blood: f32, vampire_blood: f32) -> GameRuntime {
    let mut runtime = scene(&PersistentRpgState::default());
    for (actor, blood) in [(HUMAN, human_blood), (VAMPIRE, vampire_blood)] {
        let change = blood - runtime.actor_current_stat_value(actor, BLOOD);
        runtime.apply_actor_base_stat_delta(actor, BLOOD, change);
        for session in &mut runtime.sessions {
            let host = session.session.script_runtime.host_mut();
            host.seed_actor_base_stat_bits(actor, 15, 1.0f32.to_bits());
        }
        runtime
            .actor_ai_profiles
            .insert(actor, test_actor_ai_profile());
    }
    runtime.seed_thing_position(HUMAN, [100.0, 0.0, 0.0]);
    runtime.seed_thing_position(VAMPIRE, [0.0, 0.0, 0.0]);
    runtime
}

fn set_flags(runtime: &mut GameRuntime, actor: i32, flags: i32) {
    runtime.world_state.seed_actor_start_flags(actor, flags);
}

fn blood(runtime: &GameRuntime, actor: i32) -> f32 {
    runtime.actor_current_stat_value(actor, BLOOD)
}

#[test]
fn a_hold_is_never_sure_nor_hopeless() {
    assert_eq!(feed_hold_chance(2, 30.0, 20.0, 0.0), 50.0);
    assert_eq!(feed_hold_chance(5, 90.0, 10.0, 0.0), 95.0);
    assert_eq!(feed_hold_chance(-2, 10.0, 60.0, 20.0), 5.0);
}

#[test]
fn letting_go_kills_only_one_low_on_blood() {
    assert!(!feed_release_kills(1, 25.0, 1.0));
    assert!(feed_release_kills(1, 10.0, 0.5));
    assert!(!feed_release_kills(1, 10.0, 0.3));
    // A practised drinker leaves more of them alive.
    assert!(!feed_release_kills(5, 10.0, 1.0));
    assert!(feed_release_kills(-2, 10.0, 1.0));
}

#[test]
fn some_are_not_to_be_drunk_from() {
    let mut runtime = pair(50.0, 50.0);
    assert_eq!(runtime.feed_refusal(VAMPIRE, HUMAN, true), None);
    let barred = Some(FeedRefusal::Barred);
    assert_eq!(runtime.feed_refusal(VAMPIRE, HUMAN, false), barred);
    for flag in [THING_AF_NOFEED, THING_AF_ETHEREAL, THING_AF_DEAD] {
        set_flags(&mut runtime, HUMAN, flag);
        assert_eq!(runtime.feed_refusal(VAMPIRE, HUMAN, true), barred);
    }
}

#[test]
fn a_full_vampire_leaves_the_harmless_alone() {
    let mut runtime = pair(50.0, 100.0);
    assert_eq!(runtime.feed_refusal(VAMPIRE, HUMAN, true), None);
    set_flags(&mut runtime, HUMAN, THING_AF_NEUTRAL);
    assert_eq!(
        runtime.feed_refusal(VAMPIRE, HUMAN, true),
        Some(FeedRefusal::Sated)
    );
}

#[test]
fn blood_passes_sip_by_sip_until_the_victim_is_let_go() {
    let mut runtime = pair(50.0, 10.0);
    assert!(runtime.feed_in_reach(VAMPIRE, [50.0, 0.0, 0.0], HUMAN));
    assert!(!runtime.feed_in_reach(VAMPIRE, [-500.0, 0.0, 0.0], HUMAN));
    runtime.begin_feeding(VAMPIRE, HUMAN, false);
    assert_eq!(runtime.feeder_of(HUMAN), Some(VAMPIRE));
    for actor in [HUMAN, VAMPIRE] {
        assert_eq!(
            runtime.actor_action_permission(actor),
            ActorActionPermission::Blocked
        );
    }
    assert_eq!(
        runtime.feed_refusal(VAMPIRE, HUMAN, true),
        Some(FeedRefusal::Taken)
    );
    for _ in 0..2 {
        assert_eq!(runtime.sip_blood(VAMPIRE).0, FeedSip::GoesOn);
    }
    assert_eq!(blood(&runtime, HUMAN), 44.0);
    assert_eq!(blood(&runtime, VAMPIRE), 16.0);
    assert_eq!(
        runtime.feed_victim_blood(VAMPIRE).map(|(blood, _)| blood),
        Some(44.0)
    );
    assert!(!runtime.letting_go_kills(VAMPIRE));
    runtime.end_feeding(VAMPIRE);
    for actor in [HUMAN, VAMPIRE] {
        assert!(!runtime.actor_in_feeding(actor));
        assert_eq!(
            runtime.actor_action_permission(actor),
            ActorActionPermission::Allowed
        );
    }
}

#[test]
fn a_companion_keeps_some_blood_to_itself() {
    let mut runtime = pair(15.0, 10.0);
    assert!(runtime.gives_wrist(HUMAN));
    runtime.begin_feeding(VAMPIRE, HUMAN, true);
    assert_eq!(runtime.sip_blood(VAMPIRE).0, FeedSip::GoesOn);
    assert_eq!(runtime.sip_blood(VAMPIRE).0, FeedSip::Denied);
    assert_eq!(blood(&runtime, HUMAN), 12.0);
    assert!(!runtime.letting_go_kills(VAMPIRE));
}

#[test]
fn an_innocent_drunk_dry_costs_humanity() {
    let mut runtime = pair(3.0, 10.0);
    set_flags(&mut runtime, HUMAN, THING_AF_HUMANITYLOSS);
    set_flags(&mut runtime, VAMPIRE, THING_AF_HUMANITYTRACK);
    let humanity = runtime.actor_current_stat_value(VAMPIRE, HUMANITY);
    runtime.begin_feeding(VAMPIRE, HUMAN, false);
    assert_eq!(runtime.sip_blood(VAMPIRE).0, FeedSip::Drained);
    assert!(runtime.killing_costs_humanity(HUMAN, VAMPIRE));
    let report = runtime.drain_feed_victim(VAMPIRE).unwrap();
    assert!(report.killed);
    assert!(!runtime.actor_in_feeding(HUMAN));
    assert_eq!(
        runtime.world_state.actor(HUMAN).unwrap().flags & THING_AF_DEAD,
        THING_AF_DEAD
    );
    assert_eq!(
        runtime.actor_current_stat_value(VAMPIRE, HUMANITY),
        humanity - 5.0
    );
    assert_eq!(runtime.take_humanity_losses(), [VAMPIRE]);
    assert!(runtime.take_humanity_losses().is_empty());
}
