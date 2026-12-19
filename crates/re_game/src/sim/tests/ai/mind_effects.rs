//! Tests: aI under mind effects: afraid, dazed, mesmerized, majesty, possession and frenzy.

use super::*;

#[test]
pub(crate) fn mesmerized_follows_saved_target_and_restores_base_mode_when_target_disappears() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [20, 30, 40] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(20, Some(AI_MODE_RAW_MESMERIZED));
    world_state.seed_actor_ai_mode(30, Some(AI_MODE_RAW_DONOTHING));
    world_state.seed_actor_ai_mode(40, Some(AI_MODE_RAW_DONOTHING));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 20,
        target_guid: 30,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut mesmerized = test_actor_ai_profile();
    mesmerized.initial_mode_raw = AI_MODE_RAW_ENEMYSEARCH;
    runtime.actor_ai_profiles.insert(20, mesmerized);
    for actor_guid in [30, 40] {
        let mut profile = test_actor_ai_profile();
        profile.initial_mode_raw = AI_MODE_RAW_DONOTHING;
        runtime.actor_ai_profiles.insert(actor_guid, profile);
    }
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 30), [500.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 40), [40.0, 0.0, 0.0]);

    let _tick =
        runtime.advance_mesmerized_locomotion(1.0 / 60.0, None, &BTreeSet::new(), &BTreeSet::new());
    let actor = runtime.world_state.actor(20).expect("mesmerized actor");
    assert_eq!(actor.target_guid, Some(30));
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_MESMERIZED));
    assert!(actor.action_attack.is_none());
    assert!(runtime.actor_mesmerized_destinations.contains_key(&20));
    let deadline = *runtime
        .actor_next_mesmerized_at
        .get(&20)
        .expect("mesmerized deadline");
    assert!(deadline >= Instant::now() + Duration::from_millis(700));

    runtime.world_state.actors.remove(&30);
    let restore_started_at = Instant::now();
    runtime.advance_mesmerized_locomotion(1.0 / 60.0, None, &BTreeSet::new(), &BTreeSet::new());
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.target_guid),
        None
    );
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_ENEMYSEARCH)
    );
    let restored_deadline = runtime
        .actor_next_search_at
        .get(&20)
        .copied()
        .expect("restored enemy-search deadline");
    assert!(restored_deadline >= restore_started_at + Duration::from_millis(100));
    assert!(!runtime.actor_next_mesmerized_at.contains_key(&20));
}

#[test]
pub(crate) fn frenzied_scan_attacks_nearest_ai_actor_on_two_second_cadence() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [20, 30, 40, 50] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(20, Some(AI_MODE_RAW_FRENZIED));
    for actor_guid in [30, 40, 50] {
        world_state.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_DONOTHING));
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut frenzied = test_actor_ai_profile();
    frenzied.attack_alt_probability = 0.0;
    runtime.actor_ai_profiles.insert(20, frenzied);
    for actor_guid in [30, 40, 50] {
        let mut profile = test_actor_ai_profile();
        profile.initial_mode_raw = AI_MODE_RAW_DONOTHING;
        runtime.actor_ai_profiles.insert(actor_guid, profile);
    }
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 30), [400.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 40), [250.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 50), [600.0, 0.0, 0.0]);

    let mut expected_random = re_core::rng::Random::default();
    assert!(expected_random.next_unit() <= 0.9);
    let expected_next_random = expected_random.next_unit();
    let before = Instant::now();
    let tick = runtime.advance_frenzied_targets(None, &BTreeSet::new(), &BTreeSet::new());

    let actor = runtime.world_state.actor(20).expect("frenzied actor");
    assert_eq!(actor.target_guid, Some(40));
    assert_eq!(
        actor.action_attack.map(|attack| attack.target_guid),
        Some(40)
    );
    assert_eq!(
        actor.action_attack.map(|attack| attack.attack_mode),
        Some(0)
    );
    assert!(tick.discipline_requests.is_empty());
    assert_eq!(runtime.next_game_random_unit(), expected_next_random);
    assert!(
        runtime
            .actor_next_frenzied_at
            .get(&20)
            .is_some_and(|deadline| *deadline >= before + Duration::from_millis(1900))
    );

    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
            actor_guid: 20,
            target_guid: 30,
        });
    let second = runtime.advance_frenzied_targets(None, &BTreeSet::new(), &BTreeSet::new());
    assert!(second.discipline_requests.is_empty());
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.target_guid),
        Some(30)
    );
}

#[test]
pub(crate) fn frenzy_state_command_enters_and_exits_ai_mode_with_hundred_ms_deadlines() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_ai_mode(20, Some(AI_MODE_RAW_PEDWANDER));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 20,
        target_guid: 30,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    runtime.actor_ai_profiles.insert(20, profile);

    let enter_started_at = Instant::now();
    let enter = crate::RuntimeWorldCommand::ActorSetFrenzyState {
        actor_guid: 20,
        old_state: false,
        new_state: true,
    };
    runtime.world_state.apply_command(&enter);
    runtime.sync_actor_state_from_world_commands(&[enter]);

    let actor = runtime.world_state.actor(20).expect("frenzied actor");
    assert!(actor.frenzied);
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_FRENZIED));
    assert_eq!(actor.target_guid, Some(30));
    let frenzy_deadline = *runtime
        .actor_next_frenzied_at
        .get(&20)
        .expect("frenzy entry deadline");
    assert!(frenzy_deadline >= enter_started_at + Duration::from_millis(100));

    let exit_started_at = Instant::now();
    let exit = crate::RuntimeWorldCommand::ActorSetFrenzyState {
        actor_guid: 20,
        old_state: true,
        new_state: false,
    };
    runtime.world_state.apply_command(&exit);
    runtime.sync_actor_state_from_world_commands(&[exit]);

    let actor = runtime.world_state.actor(20).expect("unfrenzied actor");
    assert!(!actor.frenzied);
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_PEDWANDER));
    assert_eq!(actor.target_guid, None);
    assert!(!runtime.actor_next_frenzied_at.contains_key(&20));
    let restored_deadline = *runtime
        .actor_next_pedwander_at
        .get(&20)
        .expect("restored base-mode deadline");
    assert!(restored_deadline >= exit_started_at + Duration::from_millis(100));
}

#[test]
pub(crate) fn frenzy_state_command_respects_ai_mode_lock_on_entry() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_ai_mode(20, Some(AI_MODE_RAW_PEDWANDER));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetAiModeLocked {
        actor_guid: 20,
        old_state: false,
        new_state: true,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    runtime.actor_ai_profiles.insert(20, profile);

    let enter = crate::RuntimeWorldCommand::ActorSetFrenzyState {
        actor_guid: 20,
        old_state: false,
        new_state: true,
    };
    runtime.world_state.apply_command(&enter);
    runtime.sync_actor_state_from_world_commands(&[enter]);

    let actor = runtime.world_state.actor(20).expect("locked actor");
    assert!(actor.frenzied);
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_PEDWANDER));
    assert!(!runtime.actor_next_frenzied_at.contains_key(&20));
}

#[test]
pub(crate) fn afraid_panic_alert_propagates_threat_by_search_style_and_base_mode() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7, 8, 9, 10] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_AFRAID));
    world_state.seed_actor_ai_mode(8, Some(AI_MODE_RAW_DONOTHING));
    world_state.seed_actor_ai_mode(9, Some(AI_MODE_RAW_PEDWANDER));
    world_state.seed_actor_ai_mode(10, Some(AI_MODE_RAW_PEDWANDER));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 5,
        target_guid: 7,
    });

    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut sender = test_actor_ai_profile();
    sender.search_style = 1;
    runtime.actor_ai_profiles.insert(5, sender);
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
    let mut search_reactor = test_actor_ai_profile();
    search_reactor.search_style = 1;
    search_reactor.initial_mode_raw = AI_MODE_RAW_DONOTHING;
    runtime.actor_ai_profiles.insert(8, search_reactor);
    let mut pedwander = test_actor_ai_profile();
    pedwander.search_style = 0;
    pedwander.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    runtime.actor_ai_profiles.insert(9, pedwander.clone());
    runtime.actor_ai_profiles.insert(10, pedwander);
    for actor_guid in [5, 7, 8, 9, 10] {
        runtime
            .thing_game_types
            .insert(actor_guid, THING_TYPE_ACTOR);
    }
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [2500.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 8), [500.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 9), [750.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 10), [1600.0, 0.0, 0.0]);

    let effects = runtime.apply_ai_panic_alert_event(5, NPC_AFRAID_ALERT_RADIUS);

    assert_eq!(effects.new_world_commands, 4);
    let search_reactor = runtime.world_state.actor(8).expect("search reactor");
    assert_eq!(search_reactor.target_guid, Some(7));
    assert_eq!(search_reactor.ai_mode_raw, Some(AI_MODE_RAW_ENEMY));
    let pedwander = runtime.world_state.actor(9).expect("pedwander reactor");
    assert_eq!(pedwander.target_guid, Some(7));
    assert_eq!(pedwander.ai_mode_raw, Some(AI_MODE_RAW_AFRAID));
    assert!(runtime.actor_next_afraid_alert_at.contains_key(&9));
    let outside = runtime.world_state.actor(10).expect("outside recipient");
    assert_eq!(outside.target_guid, None);
    assert_eq!(outside.ai_mode_raw, Some(AI_MODE_RAW_PEDWANDER));
}

#[test]
pub(crate) fn a_frightened_actor_runs_away_from_what_it_fears() {
    let actor = [0.0, 0.0, 0.0];
    let threat = [300.0, 0.0, 0.0];
    let mut random = re_core::rng::Random::default();
    let mut sides = BTreeSet::new();

    for _ in 0..64 {
        let destination = afraid_destination(actor, threat, &mut random);
        let distance = glam::Vec2::new(destination[0], destination[1]).length();
        assert!((39.9..=240.1).contains(&distance));
        assert!(destination[0] <= 0.01);
        sides.insert(destination[1] > 0.0);
    }
    assert_eq!(sides.len(), 2);
}

#[test]
pub(crate) fn pedwander_mind_flag_1000_uses_short_cadence() {
    let mut random = re_core::rng::Random::default();
    let (_, delay) = pedwander_decision(&[], -1, [0.0, 0.0, 0.0], 0.0, 0x1000, &mut random);
    assert!((Duration::from_millis(1000)..=Duration::from_millis(2000)).contains(&delay));
}

/// Actor 5 afraid of actor 7, which stands `threat_distance` away.
fn afraid_runtime(threat_distance: f32) -> GameRuntime {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_AFRAID));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 5,
        target_guid: 7,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    runtime.actor_ai_profiles.insert(5, profile);
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime
        .render_positions
        .insert((0, 7), [threat_distance, 0.0, 0.0]);
    runtime.seed_thing_position(5, [0.0, 0.0, 0.0]);
    runtime.seed_thing_position(7, [threat_distance, 0.0, 0.0]);
    runtime
}

#[test]
pub(crate) fn a_fright_lasts_while_its_cause_is_in_sight() {
    let none = BTreeSet::new();
    let mut near = afraid_runtime(300.0);
    near.advance_afraid_locomotion(1.0 / 60.0, None, &none, &none);
    let actor = near.world_state.actor(5).expect("afraid actor");
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_AFRAID));
    assert_eq!(actor.target_guid, Some(7));
    let destination = near.actor_afraid_destinations[&5];
    assert!(destination[0] <= 0.01);

    // It keeps to the way it chose until it gets there.
    near.actor_next_afraid_at.remove(&5);
    near.advance_afraid_locomotion(1.0 / 60.0, None, &none, &none);
    assert_eq!(near.actor_afraid_destinations[&5], destination);

    let mut far = afraid_runtime(5000.0);
    far.actor_afraid_previous_mode
        .insert(5, AI_MODE_RAW_ENEMYSEARCH);
    far.advance_afraid_locomotion(1.0 / 60.0, None, &none, &none);
    let actor = far.world_state.actor(5).expect("calmed actor");
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_PEDWANDER));
    assert_eq!(actor.target_guid, None);
    assert!(far.actor_afraid_destinations.is_empty());
}

#[test]
pub(crate) fn an_actor_looks_at_what_it_feared_once_the_fear_wears_off() {
    let now = re_core::clock::now();
    let mut runtime = afraid_runtime(300.0);
    assert!(
        runtime
            .restore_actor_from_ai_effect(5, AI_MODE_RAW_AFRAID, now)
            .is_some()
    );
    let actor = runtime.world_state.actor(5).expect("calmed actor");
    assert_eq!(actor.target_guid, None);

    // A daze leaves it looking where it looked.
    let mut runtime = afraid_runtime(300.0);
    assert!(
        runtime
            .restore_actor_from_ai_effect(5, AI_MODE_RAW_DAZED, now)
            .is_none()
    );
}

#[test]
pub(crate) fn a_busy_frightened_actor_neither_runs_nor_cries_out() {
    let none = BTreeSet::new();
    let mut runtime = afraid_runtime(300.0);
    runtime.sync_actor_action_recovery_deadlines(BTreeMap::from([(
        5,
        re_core::clock::now() + Duration::from_secs(5),
    )]));
    let tick = runtime.advance_afraid_locomotion(1.0 / 60.0, None, &none, &none);
    assert!(tick.cries.is_empty());
    assert!(runtime.actor_afraid_destinations.is_empty());
    assert!(!runtime.actor_next_afraid_foley_at.contains_key(&5));
}

#[test]
pub(crate) fn fright_stops_the_walk_it_finds() {
    let none = BTreeSet::new();
    let mut runtime = afraid_runtime(300.0);
    runtime.seed_actor_ai_mode(5, Some(AI_MODE_RAW_PEDWANDER));
    runtime
        .actor_pedwander_destinations
        .insert(5, [100.0, 0.0, 0.0]);
    assert!(runtime.play_actor_motion_set_mode(5, MOTION_WALK, true, 1.0));
    runtime.pedwander_locomotion.insert(5);

    let now = re_core::clock::now();
    let mut effects = ScriptEffects::default();
    assert!(runtime.apply_afraid_transition(5, 7, now, false, &mut effects));
    assert!(runtime.actor_pedwander_destinations.is_empty());
    runtime
        .actor_next_afraid_at
        .insert(5, now + Duration::from_secs(5));
    let tick = runtime.advance_afraid_locomotion(1.0 / 60.0, None, &none, &none);
    assert_eq!(tick.motion_updates.len(), 1);
    assert_eq!(tick.motion_updates[0].motion_mode, MOTION_STAND);
}

#[test]
pub(crate) fn afraid_effect_exit_restores_base_mode_with_hundred_ms_deadline() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_ai_mode(20, Some(AI_MODE_RAW_AFRAID));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 20,
        target_guid: 30,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    runtime.actor_ai_profiles.insert(20, profile);
    runtime
        .actor_afraid_previous_mode
        .insert(20, AI_MODE_RAW_ENEMY);
    runtime
        .actor_afraid_destinations
        .insert(20, [10.0, 0.0, 0.0]);
    let now = Instant::now();

    runtime.restore_actor_from_ai_effect(20, AI_MODE_RAW_AFRAID, now);

    let actor = runtime.world_state.actor(20).expect("afraid actor");
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_PEDWANDER));
    assert_eq!(actor.target_guid, None);
    assert_eq!(
        runtime.actor_next_pedwander_at.get(&20),
        Some(&(now + Duration::from_millis(100)))
    );
    assert!(!runtime.actor_afraid_previous_mode.contains_key(&20));
    assert!(!runtime.actor_afraid_destinations.contains_key(&20));
    assert!(!runtime.actor_next_afraid_at.contains_key(&20));
}

#[test]
pub(crate) fn dazed_effect_exit_restores_base_mode_with_hundred_ms_deadline() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_ai_mode(20, Some(AI_MODE_RAW_DAZED));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 20,
        target_guid: 30,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.initial_mode_raw = AI_MODE_RAW_ENEMYSEARCH;
    runtime.actor_ai_profiles.insert(20, profile);
    runtime
        .actor_dazed_destinations
        .insert(20, [10.0, 0.0, 0.0]);
    let now = Instant::now();

    runtime.restore_actor_from_ai_effect(20, AI_MODE_RAW_DAZED, now);

    let actor = runtime.world_state.actor(20).expect("dazed actor");
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_ENEMYSEARCH));
    assert_eq!(actor.target_guid, None);
    assert_eq!(
        runtime.actor_next_search_at.get(&20),
        Some(&(now + Duration::from_millis(100)))
    );
    assert!(!runtime.actor_dazed_destinations.contains_key(&20));
    assert!(!runtime.actor_next_dazed_at.contains_key(&20));
}

#[test]
pub(crate) fn mind_effect_starts_set_target_mode_and_deadlines() {
    fn build_runtime() -> GameRuntime {
        let mut world_state = crate::RuntimeWorldState::default();
        for actor_guid in [20, 30] {
            world_state.seed_actor_health_profile_bits(
                actor_guid,
                100.0f32.to_bits(),
                100.0f32.to_bits(),
            );
            world_state.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_PEDWANDER));
        }
        let mut runtime = GameRuntime::from_world_state(world_state);
        let mut profile = test_actor_ai_profile();
        profile.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
        runtime.actor_ai_profiles.insert(20, profile);
        runtime
            .actor_ai_profiles
            .insert(30, test_actor_ai_profile());
        runtime
    }

    let now = Instant::now();
    let mut mesmerized = build_runtime();
    mesmerized.apply_mind_effect_started(20, 0x17, 30, now);
    let actor = mesmerized.world_state.actor(20).expect("mesmerized actor");
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_MESMERIZED));
    assert_eq!(actor.target_guid, Some(30));
    assert_eq!(
        mesmerized.actor_next_mesmerized_at.get(&20),
        Some(&(now + Duration::from_millis(100)))
    );

    let mut dazed = build_runtime();
    dazed.apply_mind_effect_started(20, 0x1a, 30, now);
    let actor = dazed.world_state.actor(20).expect("dazed actor");
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_DAZED));
    assert_eq!(actor.target_guid, Some(30));
    assert_eq!(
        dazed.actor_next_dazed_at.get(&20),
        Some(&(now + Duration::from_millis(100)))
    );

    let mut afraid = build_runtime();
    afraid.apply_mind_effect_started(20, 0x19, 30, now);
    let actor = afraid.world_state.actor(20).expect("afraid actor");
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_AFRAID));
    assert_eq!(actor.target_guid, Some(30));
    assert_eq!(
        afraid.actor_next_afraid_at.get(&20),
        Some(&(now + Duration::from_millis(100)))
    );
    assert_eq!(
        afraid.actor_next_afraid_alert_at.get(&20),
        Some(&(now + Duration::from_millis(100)))
    );
    assert_eq!(
        afraid.actor_next_afraid_foley_at.get(&20),
        Some(&(now + Duration::from_millis(1000)))
    );
}

#[test]
pub(crate) fn mind_effect_start_guards_match_mindflags_and_mode_matrix() {
    fn build_runtime(mind_flags: u32, mode: i32) -> GameRuntime {
        let mut world_state = crate::RuntimeWorldState::default();
        world_state.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
        world_state.seed_actor_ai_mode(20, Some(mode));
        let mut runtime = GameRuntime::from_world_state(world_state);
        let mut profile = test_actor_ai_profile();
        profile.mind_flags = mind_flags;
        runtime.actor_ai_profiles.insert(20, profile);
        runtime
    }

    assert!(!build_runtime(0x04, AI_MODE_RAW_PEDWANDER).mind_effect_start_allowed(20, 0x17));
    assert!(!build_runtime(0x01, AI_MODE_RAW_PEDWANDER).mind_effect_start_allowed(20, 0x19));
    assert!(!build_runtime(0x02, AI_MODE_RAW_PEDWANDER).mind_effect_start_allowed(20, 0x1a));

    assert!(!build_runtime(0, AI_MODE_RAW_FRENZIED).mind_effect_start_allowed(20, 0x17));
    for mode in [
        AI_MODE_RAW_FRENZIED,
        AI_MODE_RAW_MESMERIZED,
        AI_MODE_RAW_DAZED,
    ] {
        assert!(!build_runtime(0, mode).mind_effect_start_allowed(20, 0x19));
    }
    for mode in [AI_MODE_RAW_FRENZIED, AI_MODE_RAW_MESMERIZED] {
        assert!(!build_runtime(0, mode).mind_effect_start_allowed(20, 0x1a));
    }

    assert!(build_runtime(0, AI_MODE_RAW_PEDWANDER).mind_effect_start_allowed(20, 0x17));
    assert!(build_runtime(0, AI_MODE_RAW_AFRAID).mind_effect_start_allowed(20, 0x1a));
    assert!(build_runtime(0, AI_MODE_RAW_DAZED).mind_effect_start_allowed(20, 0x17));
}

#[test]
pub(crate) fn a_frightened_actor_cries_out_by_chance_then_holds_its_tongue() {
    let none = BTreeSet::new();
    let mut expected = re_core::rng::Random::default();
    assert!(expected.next_unit() < 0.5);
    let destination = afraid_destination([0.0; 3], [300.0, 0.0, 0.0], &mut expected);

    let mut runtime = afraid_runtime(300.0);
    let before = re_core::clock::now();
    let tick = runtime.advance_afraid_locomotion(1.0 / 60.0, None, &none, &none);
    assert_eq!(tick.cries, vec![5]);
    assert_eq!(runtime.actor_afraid_destinations[&5], destination);
    assert!(runtime.actor_next_afraid_foley_at[&5] >= before + Duration::from_millis(4900));
}

#[test]
pub(crate) fn dazed_actor_uses_random_stagger_destination_and_cadence() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_DAZED));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 5,
        target_guid: 7,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [400.0, 0.0, 0.0]);

    let mut expected_random = re_core::rng::Random::default();
    let expected_destination =
        dazed_destination([0.0, 0.0, 0.0], &mut expected_random).expect("destination");
    let expected_next_random = expected_random.next_unit();

    let tick = runtime.advance_dazed_locomotion(1.0 / 60.0, None);

    assert!(tick.render_updates.is_empty());
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        Some(7)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_DAZED)
    );
    let destination = runtime
        .actor_dazed_destinations
        .get(&5)
        .copied()
        .expect("dazed random destination");
    for axis in 0..3 {
        assert!((destination[axis] - expected_destination[axis]).abs() < 0.001);
    }
    let deadline = *runtime.actor_next_dazed_at.get(&5).expect("dazed deadline");
    assert!(deadline >= Instant::now() + Duration::from_millis(400));
    assert_eq!(runtime.next_game_random_unit(), expected_next_random);
}

#[test]
pub(crate) fn pet_link_special_flag_unlink_forces_afraid_and_keeps_pet_bit() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_ENEMYSEARCH));
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(5, THING_TYPE_ACTOR);
    runtime.thing_game_types.insert(7, THING_TYPE_ACTOR);
    let mut pet_profile = test_actor_ai_profile();
    pet_profile.mind_flags = 1;
    runtime.actor_ai_profiles.insert(5, pet_profile);
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
    let now = Instant::now();
    runtime.world_state.actors.get_mut(&5).expect("pet").flags |= 0x1000;
    runtime.apply_pet_effect_started(5, 99, Some((0x1b, 0)), 7, now);
    assert_eq!(
        runtime
            .world_state
            .thing(5)
            .map(|thing| thing.render_flags & 1),
        Some(1),
    );
    runtime
        .world_state
        .actors
        .get_mut(&5)
        .expect("pet")
        .ai_mode_locked = true;

    runtime.apply_pet_effect_ended(99, now + Duration::from_secs(1));

    assert!(!runtime.actor_pet_master_guids.contains_key(&5));
    assert!(runtime.actor_pet_linked_flags.contains(&5));
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_AFRAID)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        Some(7)
    );
    // It fades from sight and is gone five seconds later.
    let gone_at = runtime.game_time_ms_at(now + Duration::from_secs(6)) as i32;
    assert_eq!(
        runtime
            .world_state
            .thing(5)
            .map(|thing| thing.expire_time_ms),
        Some(gone_at)
    );
    let mut report = ScriptAdvanceReport::default();
    runtime.advance_fading_bodies(now + Duration::from_secs(1), &mut report);
    assert!(matches!(
        report.render_updates[..],
        [ScriptRenderUpdate::ModelAlpha {
            thing_guid: 5,
            alpha_bits: 0,
            ..
        }]
    ));
}

#[test]
pub(crate) fn frenzy_exit_restores_effect_linked_pet_mode() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_ENEMYSEARCH));
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(5, THING_TYPE_ACTOR);
    runtime.thing_game_types.insert(7, THING_TYPE_ACTOR);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
    let now = Instant::now();
    runtime.apply_pet_effect_started(5, 99, Some((0x1b, 0)), 7, now);

    runtime.apply_frenzy_state_transition(5, false, true, now);
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_FRENZIED)
    );
    runtime.apply_frenzy_state_transition(5, true, false, now + Duration::from_secs(1));
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_PET)
    );
}

#[test]
pub(crate) fn dazed_actor_does_not_restore_base_mode_when_target_disappears() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_DAZED));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 5,
        target_guid: 7,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    runtime.actor_ai_profiles.insert(5, profile);
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);

    runtime.advance_dazed_locomotion(1.0 / 60.0, None);

    let actor = runtime.world_state.actor(5).expect("dazed actor");
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_DAZED));
    assert_eq!(actor.target_guid, Some(7));
    assert!(runtime.actor_dazed_destinations.contains_key(&5));
}

#[test]
pub(crate) fn dazed_actor_retries_in_two_hundred_ms_when_random_destination_has_no_ground() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_DAZED));
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    let collision = crate::WorldCollisionMesh::from_indexed_vertices(&[], &[]);

    runtime.advance_dazed_locomotion(1.0 / 60.0, Some(&collision));

    assert!(!runtime.actor_dazed_destinations.contains_key(&5));
    let deadline = *runtime
        .actor_next_dazed_at
        .get(&5)
        .expect("dazed retry deadline");
    let remaining = deadline.saturating_duration_since(Instant::now());
    assert!(remaining <= Duration::from_millis(200));
    assert!(remaining >= Duration::from_millis(100));
}

#[test]
pub(crate) fn majesty_invalid_target_restores_base_mode_without_removing_effect() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_health_profile_bits(7, 0.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_MAJESTY));
    world_state.seed_actor_ai_mode(7, Some(AI_MODE_RAW_DONOTHING));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 5,
        target_guid: 7,
    });
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorAddEffect {
        actor_guid: 5,
        effect_guid: 99,
        effect_name: None,
        duration: 10000,
        level: 1,
        creator_guid: 7,
        flags: 0,
        weapon_guid: 0,
        weapon_value_bits: 0,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut recipient_profile = test_actor_ai_profile();
    recipient_profile.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    runtime.actor_ai_profiles.insert(5, recipient_profile);
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
    runtime.actor_majesty_effects.insert(
        99,
        MajestyEffectState {
            recipient_guid: 5,
            source_guid: 7,
        },
    );

    let restore_started_at = Instant::now();
    let effects =
        runtime.advance_majesty_state(Instant::now(), None, &BTreeSet::new(), &BTreeSet::new());

    assert_eq!(effects.new_world_commands, 0);
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_PEDWANDER)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(7)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_DONOTHING)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        None
    );
    assert!(runtime.actor_majesty_effects.contains_key(&99));
    assert!(
        runtime
            .world_state
            .actor(5)
            .is_some_and(|actor| actor.effects.iter().any(|effect| effect.effect_guid == 99))
    );
    let restored_deadline = runtime
        .actor_next_pedwander_at
        .get(&5)
        .copied()
        .expect("restored pedwander deadline");
    assert!(restored_deadline >= restore_started_at + Duration::from_millis(100));
    assert!(!runtime.actor_next_majesty_at.contains_key(&5));
}

#[test]
pub(crate) fn majesty_update_uses_two_hundred_fifty_ms_cadence() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_MAJESTY));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 5,
        target_guid: 7,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [100.0, 0.0, 0.0]);
    let now = Instant::now();

    runtime.advance_majesty_state(now, None, &BTreeSet::new(), &BTreeSet::new());
    let deadline = *runtime
        .actor_next_majesty_at
        .get(&5)
        .expect("majesty deadline");
    assert_eq!(deadline, now + Duration::from_millis(250));
    runtime.advance_majesty_state(
        now + Duration::from_millis(100),
        None,
        &BTreeSet::new(),
        &BTreeSet::new(),
    );
    assert_eq!(runtime.actor_next_majesty_at.get(&5), Some(&deadline));
}

#[test]
pub(crate) fn majesty_effect_start_respects_mind_immunity_lock_and_effect_modes() {
    fn build_runtime() -> GameRuntime {
        let mut world_state = crate::RuntimeWorldState::default();
        for actor_guid in [5, 7] {
            world_state.seed_actor_health_profile_bits(
                actor_guid,
                100.0f32.to_bits(),
                100.0f32.to_bits(),
            );
            world_state.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_PEDWANDER));
        }
        let mut runtime = GameRuntime::from_world_state(world_state);
        runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
        runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
        runtime
    }

    let allowed = build_runtime();
    assert!(allowed.majesty_effect_start_allowed(5, Some((0x20, 0)), 7));

    let mut immune = build_runtime();
    immune
        .actor_ai_profiles
        .get_mut(&5)
        .expect("recipient profile")
        .mind_flags |= 0x10;
    assert!(!immune.majesty_effect_start_allowed(5, Some((0x20, 0)), 7));

    let mut locked = build_runtime();
    locked
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorSetAiModeLocked {
            actor_guid: 5,
            old_state: false,
            new_state: true,
        });
    assert!(!locked.majesty_effect_start_allowed(5, Some((0x20, 0)), 7));

    for blocked_mode in [
        AI_MODE_RAW_FRENZIED,
        AI_MODE_RAW_MESMERIZED,
        AI_MODE_RAW_DAZED,
        AI_MODE_RAW_AFRAID,
    ] {
        let mut blocked = build_runtime();
        blocked
            .world_state
            .seed_actor_ai_mode(5, Some(blocked_mode));
        assert!(!blocked.majesty_effect_start_allowed(5, Some((0x20, 0)), 7));
    }

    let mut no_ai_state = build_runtime();
    no_ai_state.world_state.seed_actor_ai_mode(5, None);
    assert!(!no_ai_state.majesty_effect_start_allowed(5, Some((0x20, 0)), 7));

    let mut player_creator = build_runtime();
    player_creator.thing_game_types.insert(9, THING_TYPE_PLAYER);
    assert!(player_creator.majesty_effect_start_allowed(5, Some((0x20, 0)), 9));

    let mut prop_creator = build_runtime();
    prop_creator.thing_game_types.insert(9, THING_TYPE_PROP);
    assert!(!prop_creator.majesty_effect_start_allowed(5, Some((0x20, 0)), 9));
}

#[test]
pub(crate) fn mind_effects_require_existing_ai_state_and_exit_resets_blocked_start() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(5, None);
    world_state.seed_actor_ai_mode(7, Some(AI_MODE_RAW_PEDWANDER));
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());

    for effect_type in [0x17, 0x19, 0x1a] {
        assert!(!runtime.mind_effect_start_allowed(5, effect_type));
    }

    runtime
        .world_state
        .seed_actor_ai_mode(5, Some(AI_MODE_RAW_FRENZIED));
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
            actor_guid: 5,
            target_guid: 7,
        });
    let now = Instant::now();
    let base_mode = runtime.actor_ai_profiles[&5].initial_mode_raw;
    runtime.restore_actor_from_ai_effect(5, AI_MODE_RAW_DAZED, now);
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.ai_mode_raw),
        Some(base_mode)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        None
    );

    runtime.world_state.seed_actor_ai_mode(5, Some(base_mode));
    runtime.thing_game_types.insert(9, THING_TYPE_PLAYER);
    runtime.apply_mind_effect_started(5, 0x1a, 9, now);
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_DAZED)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        Some(9)
    );

    runtime.world_state.seed_actor_ai_mode(5, Some(base_mode));
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
            actor_guid: 5,
            target_guid: 0,
        });
    runtime.seed_actor_target(5, 0);
    runtime.thing_game_types.insert(10, THING_TYPE_PROP);
    runtime.apply_mind_effect_started(5, 0x1a, 10, now);
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.ai_mode_raw),
        Some(base_mode)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        None
    );
}

#[test]
pub(crate) fn majesty_effect_exit_resets_blocked_start_but_does_not_create_ai_state() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_FRENZIED));
    world_state.seed_actor_ai_mode(7, Some(AI_MODE_RAW_PEDWANDER));
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    runtime.actor_ai_profiles.insert(5, profile);
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());

    assert!(!runtime.majesty_effect_start_allowed(5, Some((0x20, 0)), 7));
    assert!(!runtime.actor_majesty_effects.contains_key(&99));
    runtime.apply_majesty_effect_ended_for_actor(5, 99);
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_PEDWANDER)
    );

    runtime.world_state.seed_actor_ai_mode(5, None);
    runtime.apply_majesty_effect_ended_for_actor(5, 100);
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.ai_mode_raw),
        None
    );
}

#[test]
pub(crate) fn possessing_effect_requires_ai_state_on_both_actors() {
    fn build_runtime() -> GameRuntime {
        let mut world_state = crate::RuntimeWorldState::default();
        for actor_guid in [5, 7] {
            world_state.seed_actor_health_profile_bits(
                actor_guid,
                100.0f32.to_bits(),
                100.0f32.to_bits(),
            );
            world_state.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_PEDWANDER));
        }
        let mut runtime = GameRuntime::from_world_state(world_state);
        runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
        runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
        runtime
    }

    let allowed = build_runtime();
    assert!(allowed.possessing_effect_start_allowed(7, Some((0x1c, 0)), 5));

    let mut no_target_ai = build_runtime();
    no_target_ai.world_state.seed_actor_ai_mode(7, None);
    assert!(!no_target_ai.possessing_effect_start_allowed(7, Some((0x1c, 0)), 5));

    let mut no_possessor_ai = build_runtime();
    no_possessor_ai.world_state.seed_actor_ai_mode(5, None);
    assert!(!no_possessor_ai.possessing_effect_start_allowed(7, Some((0x1c, 0)), 5));
}

#[test]
pub(crate) fn possessing_update_keeps_saved_target_and_uses_two_hundred_ms_cadence() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_POSSESSING));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 5,
        target_guid: 7,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    let now = Instant::now();

    let first = runtime.advance_possessing_state(now, None);
    assert!(first.is_empty());
    let actor = runtime.world_state.actor(5).expect("possessing actor");
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_POSSESSING));
    assert_eq!(actor.target_guid, Some(7));
    let deadline = *runtime
        .actor_next_possessing_at
        .get(&5)
        .expect("possessing deadline");
    assert_eq!(deadline, now + Duration::from_millis(200));

    runtime.advance_possessing_state(now + Duration::from_millis(100), None);
    assert_eq!(runtime.actor_next_possessing_at.get(&5), Some(&deadline));
}

#[test]
pub(crate) fn possessing_effect_start_and_end_restore_actor_roles_and_deadlines() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_ENEMYSEARCH));
    world_state.seed_actor_ai_mode(7, Some(AI_MODE_RAW_PEDWANDER));
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut possessor_profile = test_actor_ai_profile();
    possessor_profile.initial_mode_raw = AI_MODE_RAW_ENEMYSEARCH;
    runtime.actor_ai_profiles.insert(5, possessor_profile);
    let mut target_profile = test_actor_ai_profile();
    target_profile.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    runtime.actor_ai_profiles.insert(7, target_profile);
    let started_at = Instant::now();

    runtime.apply_possessing_effect_started(7, 99, Some((0x1c, 0)), 5, started_at);

    let possessor = runtime.world_state.actor(5).expect("possessor");
    assert_eq!(possessor.ai_mode_raw, Some(AI_MODE_RAW_POSSESSING));
    assert_eq!(possessor.target_guid, Some(7));
    assert_eq!(
        runtime.actor_next_possessing_at.get(&5),
        Some(&(started_at + Duration::from_millis(100)))
    );
    let target = runtime.world_state.actor(7).expect("possessed target");
    assert_eq!(target.ai_mode_raw, Some(AI_MODE_RAW_PEDWANDER));
    assert_eq!(target.target_guid, None);
    assert_eq!(
        runtime
            .actor_possessing_effects
            .get(&99)
            .map(|state| (state.possessor_guid, state.target_guid,)),
        Some((5, 7))
    );

    let ended_at = started_at + Duration::from_secs(1);
    runtime.apply_possessing_effect_ended(99, ended_at);

    let possessor = runtime.world_state.actor(5).expect("restored possessor");
    assert_eq!(possessor.ai_mode_raw, Some(AI_MODE_RAW_ENEMYSEARCH));
    // Possession changes the possessor mode but does not clear its target.
    assert_eq!(possessor.target_guid, Some(7));
    assert_eq!(
        runtime.actor_next_search_at.get(&5),
        Some(&(ended_at + Duration::from_millis(100)))
    );
    let target = runtime.world_state.actor(7).expect("released target");
    assert_eq!(target.ai_mode_raw, Some(AI_MODE_RAW_PEDWANDER));
    assert_eq!(target.target_guid, None);
    assert!(!runtime.actor_possessing_effects.contains_key(&99));
    assert!(!runtime.actor_next_possessing_at.contains_key(&5));
}

#[test]
pub(crate) fn possessing_effect_start_respects_possessor_mode_lock() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_PEDWANDER));
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetAiModeLocked {
        actor_guid: 7,
        old_state: false,
        new_state: true,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());

    runtime.apply_possessing_effect_started(5, 99, Some((0x1c, 0)), 7, Instant::now());

    assert!(runtime.actor_possessing_effects.is_empty());
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_PEDWANDER)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(7)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_PEDWANDER)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(7)
            .and_then(|actor| actor.target_guid),
        None
    );
    assert!(!runtime.actor_next_possessing_at.contains_key(&7));
}

#[test]
pub(crate) fn possessing_effect_start_respects_mind_immunity_and_possessed_possessor_guard() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7, 9] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_PEDWANDER));
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
    runtime.actor_ai_profiles.insert(9, test_actor_ai_profile());

    runtime
        .actor_ai_profiles
        .get_mut(&7)
        .expect("target profile")
        .mind_flags |= 0x08;
    assert!(!runtime.possessing_effect_start_allowed(7, Some((0x1c, 0)), 5));

    runtime
        .actor_ai_profiles
        .get_mut(&7)
        .expect("target profile")
        .mind_flags &= !0x08;
    runtime.actor_possessing_effects.insert(
        77,
        PossessingEffectState {
            possessor_guid: 9,
            target_guid: 5,
        },
    );
    assert!(!runtime.possessing_effect_start_allowed(7, Some((0x1c, 0)), 5));
}

#[test]
pub(crate) fn possessing_resource_threshold_matches_party_scaling() {
    assert!(possessing_resource_threshold(30.0, 100.0, 0.3, None));
    assert!(!possessing_resource_threshold(30.1, 100.0, 0.3, None));
    assert!(possessing_resource_threshold(36.0, 100.0, 0.3, Some(0)));
    assert!(!possessing_resource_threshold(36.1, 100.0, 0.3, Some(0)));
    assert!(possessing_resource_threshold(22.5, 100.0, 0.3, Some(2)));
    assert!(!possessing_resource_threshold(22.6, 100.0, 0.3, Some(2)));
}
