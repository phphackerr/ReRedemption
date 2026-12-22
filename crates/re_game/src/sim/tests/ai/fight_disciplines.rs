//! Tests: enemies and companions using disciplines in a fight.

use super::super::lasting_effects::{HUMAN, VAMPIRE, scene};
use super::*;

/// Mending 1, Might 2, Bolt 10 and reaching 200, Curse 11 and reaching 500, Drink 6 and
/// reaching 60, Eyes 5, Wolf 3: with blood costs of 2, but 90 for the curse.
fn disciplines() -> String {
    let line = |name: &str, flags: &str, kind: u32, reach: f32, cost: u32| {
        format!(
            "{name} DGRP_Test icon Discipline{name} - {flags} {kind} 0.0 {reach:.1} 0.0 2 500 \
             {cost} {cost} {cost} {cost} {cost} 0 0 0 0 0 - - - - - -\n"
        )
    };
    [
        line("Mending", "0x01", 1, 0.0, 2),
        line("Might", "0x01", 2, 0.0, 2),
        line("Bolt", "0x28", 10, 200.0, 2),
        line("Curse", "0x08", 11, 500.0, 90),
        line("Drink", "0x18", 6, 60.0, 2),
        line("Eyes", "0x01", 5, 0.0, 2),
        line("Wolf", "0x01", 3, 0.0, 2),
    ]
    .concat()
}

/// A vampire enemy with disciplines that has just found a human a hundred away.
fn fight(known: &[&str]) -> (GameRuntime, Instant) {
    let mut runtime = scene(&PersistentRpgState::default());
    for actor in [HUMAN, VAMPIRE] {
        runtime
            .actor_ai_profiles
            .insert(actor, test_actor_ai_profile());
    }
    let definitions = disciplines();
    for session in &mut runtime.sessions {
        let host = session.session.script_runtime.host_mut();
        host.seed_discipline_definitions(re_formats::parse_ndd(definitions.as_bytes()));
        for (stat, value) in [(6, 50f32), (16, 100.0)] {
            host.seed_actor_base_stat_bits(VAMPIRE, stat, value.to_bits());
        }
        for name in known {
            host.seed_actor_discipline_name(VAMPIRE, name, 1, None);
        }
    }
    runtime.seed_thing_position(HUMAN, [100.0, 0.0, 0.0]);
    runtime.seed_thing_position(VAMPIRE, [0.0, 0.0, 0.0]);
    runtime.turn_actor_on(
        VAMPIRE,
        HUMAN,
        Some((AI_MODE_RAW_ENEMYSEARCH, AI_MODE_RAW_ENEMY)),
        &mut ScriptEffects::default(),
    );
    (runtime, re_core::clock::now())
}

fn condition() -> FightCondition {
    FightCondition {
        low_health: false,
        very_low_health: false,
        low_blood: false,
        vampire: true,
        companion: false,
        odds: 1,
        target_age: Duration::from_secs(60),
    }
}

fn sure(used: DisciplineUse) -> FightChoice {
    FightChoice::Discipline(used, 1.0)
}

#[test]
fn odds_go_by_how_strong_the_sides_are() {
    let odds = [(1, 0), (31, 10), (30, 10), (11, 10), (10, 10), (9, 10)];
    assert_eq!(
        odds.map(|(us, them)| fight_odds(us, them)),
        [0, 1, 2, 3, 4, 5]
    );
    assert_eq!([8, 5, 0].map(|us| fight_odds(us, 10)), [6, 7, 7]);
}

#[test]
fn an_enemy_first_mends_itself_and_harms_last() {
    use DisciplineUse::*;
    let now_and_then = FightChoice::Discipline(Feed, 0.05);
    assert_eq!(condition().choices(), [now_and_then]);
    let even = FightCondition {
        odds: 3,
        ..condition()
    };
    assert_eq!(even.choices(), [now_and_then, sure(Harm)]);
    let fresh = FightCondition {
        odds: 5,
        target_age: Duration::from_millis(1000),
        ..condition()
    };
    let all_out = [Strengthen, Conceal, Summon].map(sure);
    let expected = [&all_out[..], &[now_and_then, sure(Harm)]].concat();
    assert_eq!(fresh.choices(), expected);
    let dying = FightCondition {
        low_health: true,
        low_blood: true,
        ..condition()
    };
    let mending = [
        FightChoice::HealingItem,
        sure(Heal),
        sure(Conceal),
        FightChoice::BloodItem,
    ];
    assert_eq!(dying.choices(), mending);
}

#[test]
fn an_enemy_picks_what_it_can_pay_for_and_reach_with() {
    let known = ["Bolt", "Curse", "Drink", "Mending"];
    let (mut runtime, now) = fight(&known);
    let pick = |runtime: &GameRuntime, used, later| {
        let at = now + Duration::from_millis(later);
        let request = runtime.pick_discipline(VAMPIRE, HUMAN, used, at)?;
        let name = runtime.resolve_optional_string_handle(Some(request.metadata.discipline_name));
        Some((name.unwrap(), request.target_guid))
    };
    let mending = Some(("Mending".to_owned(), 0));
    assert_eq!(pick(&runtime, DisciplineUse::Heal, 0), mending);
    assert_eq!(pick(&runtime, DisciplineUse::Feed, 0), None);
    assert_eq!(pick(&runtime, DisciplineUse::Summon, 0), None);
    let bolt = Some(("Bolt".to_owned(), HUMAN));
    for later in 0..4 {
        assert_eq!(pick(&runtime, DisciplineUse::Harm, later), bolt);
    }
    runtime.seed_thing_position(HUMAN, [300.0, 0.0, 0.0]);
    assert_eq!(pick(&runtime, DisciplineUse::Harm, 0), None);
    // With the blood for both it takes either.
    runtime.seed_thing_position(HUMAN, [50.0, 0.0, 0.0]);
    runtime.apply_actor_base_stat_delta(VAMPIRE, 6, 50.0);
    let picked = (0..4)
        .filter_map(|later| pick(&runtime, DisciplineUse::Harm, later))
        .map(|(name, _)| name)
        .collect::<BTreeSet<_>>();
    assert_eq!(picked.len(), 2, "{picked:?}");
    assert!(pick(&runtime, DisciplineUse::Feed, 0).is_some());
}

#[test]
fn a_discipline_is_used_only_so_often() {
    let (mut runtime, now) = fight(&["Bolt", "Might"]);
    let harm = DisciplineUse::Harm;
    let profile = runtime.actor_ai_profiles.get_mut(&VAMPIRE).unwrap();
    profile.discipline_damage_percent = 1.0;
    profile.discipline_buff_percent = 0.0;
    let may = |runtime: &mut GameRuntime, used, later| {
        let at = now + Duration::from_millis(later);
        runtime.fight_discipline(VAMPIRE, HUMAN, used, at).is_some()
    };
    assert!(may(&mut runtime, harm, 0));
    runtime.note_fight_discipline(VAMPIRE, harm, now);
    assert!(!may(&mut runtime, harm, 3999));
    assert!(may(&mut runtime, harm, 4000));
    runtime.world_state.ai_main_flags |= AIMAIN_FLAG_NOENEMYCASTDAMAGE;
    assert!(!may(&mut runtime, harm, 4000));
    // One not of a mind to strengthen itself lets it be for its usual while and a bit more.
    assert!(!may(&mut runtime, DisciplineUse::Strengthen, 0));
    let next = runtime.actor_next_discipline_at[&(VAMPIRE, DisciplineUse::Strengthen)];
    let wait = (next - now).as_millis();
    assert!((20_000..=25_000).contains(&wait), "{wait}");
}

#[test]
fn an_enemy_out_of_reach_or_sight_of_its_target_thinks_first() {
    let (mut runtime, now) = fight(&["Eyes"]);
    let nobody = BTreeSet::new();
    let thinking = |runtime: &GameRuntime, in_reach: &BTreeSet<i32>| {
        let thinking = runtime.enemies_thinking(now, &nobody, in_reach, &nobody, &nobody, None);
        thinking
            .iter()
            .map(|enemy| enemy.sees_target)
            .collect::<Vec<_>>()
    };
    let near = BTreeSet::from([VAMPIRE]);
    assert_eq!(thinking(&runtime, &nobody), [true]);
    assert_eq!(thinking(&runtime, &near), [false; 0]);
    runtime.world_state.actors.get_mut(&HUMAN).unwrap().flags |= THING_AF_STARTHIDDEN;
    assert_eq!(thinking(&runtime, &near), [false]);
}

#[test]
fn guards_join_a_guard_that_harms_someone() {
    let (mut runtime, now) = fight(&["Bolt"]);
    const OTHER: i32 = 900;
    let world = &mut runtime.world_state;
    world.seed_actor_health_profile_bits(OTHER, 100f32.to_bits(), 100f32.to_bits());
    world.seed_actor_ai_mode(OTHER, Some(AI_MODE_RAW_ENEMYSEARCH));
    runtime
        .actor_ai_profiles
        .insert(OTHER, test_actor_ai_profile());
    let target = |runtime: &GameRuntime| runtime.world_state.actor(OTHER).unwrap().target_guid;
    for (at, guards, joins) in [
        (600.0, true, false),
        (400.0, false, false),
        (400.0, true, true),
    ] {
        runtime.seed_thing_position(OTHER, [0.0, at, 0.0]);
        for guid in [VAMPIRE, OTHER] {
            let profile = runtime.actor_ai_profiles.get_mut(&guid).unwrap();
            profile.search_style = i32::from(guards) as u32;
        }
        runtime.note_fight_discipline(VAMPIRE, DisciplineUse::Harm, now);
        assert_eq!(target(&runtime) == Some(HUMAN), joins, "{at} {guards}");
    }
    let mode = runtime.world_state.actor(OTHER).unwrap().ai_mode_raw;
    assert_eq!(mode, Some(AI_MODE_RAW_ENEMY));
}

#[test]
fn enemies_who_hear_of_an_unseen_attacker_try_to_see_it() {
    let (mut runtime, now) = fight(&["Eyes"]);
    const VICTIM: i32 = 900;
    let world = &mut runtime.world_state;
    world.seed_actor_health_profile_bits(VICTIM, 100f32.to_bits(), 100f32.to_bits());
    runtime.seed_thing_position(VICTIM, [1000.0, 0.0, 0.0]);
    let nobody = BTreeSet::new();
    let seekers = |runtime: &mut GameRuntime| {
        runtime.tell_of_attacker(VICTIM, HUMAN);
        let requests = runtime.seekers_of_attackers(now, &nobody, &nobody);
        requests
            .iter()
            .map(|request| request.actor_guid)
            .collect::<Vec<_>>()
    };
    assert_eq!(seekers(&mut runtime), [0; 0]);
    runtime.world_state.actors.get_mut(&HUMAN).unwrap().flags |= THING_AF_STARTHIDDEN;
    assert_eq!(seekers(&mut runtime), [VAMPIRE]);
}

/// The vampire of a fight as one of the party of someone else, in one of the party's modes.
pub(super) fn companion(known: &[&str], mode: i32) -> (GameRuntime, Instant) {
    const LEADER: i32 = 901;
    let (mut runtime, now) = fight(known);
    let world = &mut runtime.world_state;
    world.seed_actor_health_profile_bits(LEADER, 100f32.to_bits(), 100f32.to_bits());
    let current = crate::RuntimeWorldCommand::PlayerSetCurrent {
        player_guid: LEADER,
    };
    world.apply_command(&current);
    for player_guid in [LEADER, VAMPIRE] {
        world.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid });
    }
    world.players.get_mut(&VAMPIRE).unwrap().party_mode = mode;
    world.seed_actor_ai_mode(VAMPIRE, Some(AI_MODE_RAW_PARTY));
    runtime.seed_thing_position(LEADER, [0.0, 0.0, 0.0]);
    let fights =
        runtime.set_actor_attack_target(VAMPIRE, HUMAN, 0, &mut ScriptEffects::default(), 0);
    assert!(fights);
    (runtime, now)
}

#[test]
fn companions_drink_more_often_and_look_after_themselves_by_their_mode() {
    let sated = FightCondition {
        companion: true,
        ..condition()
    };
    let drink = |chance| FightChoice::Discipline(DisciplineUse::Feed, chance);
    assert_eq!(sated.choices(), [drink(0.1)]);
    let thirsty = FightCondition {
        low_blood: true,
        odds: 4,
        ..sated
    };
    let expected = [
        FightChoice::BloodItem,
        drink(0.3),
        drink(0.1),
        sure(DisciplineUse::Harm),
    ];
    assert_eq!(thirsty.choices(), expected);
    // At half its health one that attacks mends itself, and one that holds back does not.
    for (mode, mends) in [(0, true), (1, true), (2, false)] {
        let (mut runtime, now) = companion(&["Mending"], mode);
        let actor = runtime.world_state.actors.get_mut(&VAMPIRE).unwrap();
        actor.health_bits = (f32::from_bits(actor.max_health_bits) * 0.5).to_bits();
        let profile = runtime.actor_ai_profiles.get_mut(&VAMPIRE).unwrap();
        profile.low_health_percent = 0.5;
        profile.very_low_health_percent = 0.1;
        let choices = runtime.fight_choices(VAMPIRE, now);
        let mend = sure(DisciplineUse::Heal);
        assert_eq!(choices.contains(&mend), mends, "{mode}");
    }
}

#[test]
fn companions_do_what_the_player_lets_them() {
    let (mut runtime, now) = companion(&["Bolt", "Mending", "Eyes"], 1);
    runtime
        .actor_ai_profiles
        .get_mut(&VAMPIRE)
        .unwrap()
        .discipline_damage_percent = 1.0;
    let may = |runtime: &mut GameRuntime, used| {
        runtime
            .fight_discipline(VAMPIRE, HUMAN, used, now)
            .is_some()
    };
    let (harm, heal) = (DisciplineUse::Harm, DisciplineUse::Heal);
    // What keeps enemies from it does not keep companions.
    runtime.world_state.ai_main_flags = AIMAIN_FLAG_NOENEMYCAST | AIMAIN_FLAG_NOENEMYCASTDAMAGE;
    assert!(may(&mut runtime, harm) && may(&mut runtime, heal));
    assert!(!runtime.fight_choices(VAMPIRE, now).is_empty());
    runtime.companion_orders.harm = false;
    assert!(!may(&mut runtime, harm) && may(&mut runtime, heal));
    runtime.companion_orders = CompanionOrders {
        only_quick_disciplines: true,
        ..Default::default()
    };
    assert!(!may(&mut runtime, harm) && !may(&mut runtime, heal));
    for session in &mut runtime.sessions {
        let host = session.session.script_runtime.host_mut();
        assert!(host.assign_actor_discipline_hot_slot(VAMPIRE, "Bolt", 2));
    }
    assert!(may(&mut runtime, harm) && !may(&mut runtime, heal));
    runtime.world_state.ai_main_flags = AIMAIN_FLAG_NOPARTYCAST;
    assert_eq!(runtime.fight_choices(VAMPIRE, now), []);
}

#[test]
fn companions_favour_the_disciplines_in_their_quick_slots() {
    let (mut runtime, now) = companion(&["Bolt", "Curse"], 1);
    runtime.apply_actor_base_stat_delta(VAMPIRE, 6, 50.0);
    for session in &mut runtime.sessions {
        let host = session.session.script_runtime.host_mut();
        assert!(host.assign_actor_discipline_hot_slot(VAMPIRE, "Bolt", 0));
    }
    let bolts = (0..12)
        .filter_map(|later| {
            let at = now + Duration::from_millis(later);
            runtime.pick_discipline(VAMPIRE, HUMAN, DisciplineUse::Harm, at)
        })
        .filter(|request| f32::from_bits(request.metadata.resource_cost_bits) == 2.0)
        .count();
    assert_eq!(bolts, 10);
}

#[test]
fn companions_strengthen_themselves_only_with_blood_to_spare() {
    // The discipline takes 2, and 25, 30 or 43 are to be left by the mode.
    for (mode, blood, may) in [
        (0, 27.0, true),
        (1, 27.0, false),
        (1, 32.0, true),
        (2, 44.0, false),
        (2, 46.0, true),
    ] {
        let (mut runtime, now) = companion(&["Might"], mode);
        runtime.apply_actor_base_stat_delta(VAMPIRE, 6, blood - 50.0);
        let profile = runtime.actor_ai_profiles.get_mut(&VAMPIRE).unwrap();
        profile.discipline_buff_percent = 2.0;
        let used = DisciplineUse::Strengthen;
        let request = runtime.fight_discipline(VAMPIRE, HUMAN, used, now);
        assert_eq!(request.is_some(), may, "{mode} {blood}");
    }
}

#[test]
fn companions_summon_help_only_with_blood_to_spare() {
    // Whatever the mode, 30 are to be left.
    for (mode, blood, may) in [(0, 31.0, false), (0, 33.0, true), (2, 33.0, true)] {
        let (mut runtime, now) = companion(&["Wolf"], mode);
        runtime.apply_actor_base_stat_delta(VAMPIRE, 6, blood - 50.0);
        let request = runtime.fight_discipline(VAMPIRE, HUMAN, DisciplineUse::Summon, now);
        assert_eq!(request.is_some(), may, "{mode} {blood}");
    }
    let (mut enemy, now) = fight(&["Wolf"]);
    enemy.apply_actor_base_stat_delta(VAMPIRE, 6, -40.0);
    let request = enemy.fight_discipline(VAMPIRE, HUMAN, DisciplineUse::Summon, now);
    assert!(request.is_some());
}

#[test]
fn a_companion_thinks_at_its_own_pace_and_of_each_new_foe_at_once() {
    let (mut runtime, now) = companion(&["Bolt"], 1);
    assert_eq!(runtime.fighting_companions(), [(VAMPIRE, HUMAN)]);
    let profile = runtime.actor_ai_profiles.get_mut(&VAMPIRE).unwrap();
    profile.attack_rate_ms = 500;
    let mut thinks = |against, later| {
        let at = now + Duration::from_millis(later);
        runtime.companion_thinks(VAMPIRE, against, at, None)
    };
    assert!(thinks(HUMAN, 0));
    assert!(!thinks(HUMAN, 499));
    assert!(thinks(901, 499));
    assert!(thinks(901, 999));
}

#[test]
fn the_party_hears_of_its_own_being_hurt_by_someone_unseen() {
    let (mut runtime, now) = companion(&["Eyes"], 1);
    runtime.world_state.actors.get_mut(&HUMAN).unwrap().flags |= THING_AF_STARTHIDDEN;
    const STRANGER: i32 = 902;
    let world = &mut runtime.world_state;
    world.seed_actor_health_profile_bits(STRANGER, 100f32.to_bits(), 100f32.to_bits());
    runtime.seed_thing_position(STRANGER, [50.0, 0.0, 0.0]);
    let nobody = BTreeSet::new();
    for (victim, seekers) in [(901, 1), (STRANGER, 0)] {
        runtime.tell_of_attacker(victim, HUMAN);
        let requests = runtime.seekers_of_attackers(now, &nobody, &nobody);
        assert_eq!(requests.len(), seekers, "{victim}");
    }
}
