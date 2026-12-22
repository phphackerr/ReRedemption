//! Tests: enemy search, aggro, guarding, chasing and target validation.

use super::*;

/// Gives every actor the upright shape actors have in the game.
fn give_actors_bodies(world_state: &mut crate::RuntimeWorldState) {
    for guid in world_state.actors.keys().copied().collect::<Vec<_>>() {
        world_state.seed_thing_collision_profile(
            guid,
            THING_COLLIDE_CYL,
            16.0f32.to_bits(),
            64.0f32.to_bits(),
        );
    }
}

#[test]
pub(crate) fn npc_attack_reach_uses_planar_body_clearance() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [20, 30] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_render_bounds.insert(
        20,
        TriggerBounds {
            min: [-30.0, -30.0, 0.0],
            max: [30.0, 30.0, 100.0],
        },
    );
    runtime.actor_render_bounds.insert(
        30,
        TriggerBounds {
            min: [-30.0, -30.0, 0.0],
            max: [30.0, 30.0, 100.0],
        },
    );
    let clearance = runtime
        .actor_body_planar_clearance(20, [0.0, 0.0, 0.0], 30, [120.0, 0.0, 0.0])
        .expect("vertical overlap");
    assert_eq!(clearance, 60.0);
    assert!(attack_distance_in_range(clearance, None, 64.0));
    assert!(!attack_distance_in_range(120.0, None, 64.0));

    runtime.actor_render_bounds.insert(
        30,
        TriggerBounds {
            min: [-30.0, -30.0, 0.0],
            max: [30.0, 30.0, 100.0],
        },
    );
    assert!(
        runtime
            .actor_body_planar_clearance(20, [0.0, 0.0, 0.0], 30, [120.0, 0.0, 200.0])
            .is_none()
    );
}

#[test]
pub(crate) fn a_body_is_measured_where_the_actor_stands_by_its_collide_radius() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [20, 30] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.seed_thing_collision_profile(
            actor_guid,
            THING_COLLIDE_CYL,
            20.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    // A model posed with its arms spread is far wider than the body it collides with.
    for actor_guid in [20, 30] {
        runtime.actor_render_bounds.insert(
            actor_guid,
            TriggerBounds {
                min: [-80.0, -20.0, 0.0],
                max: [80.0, 40.0, 100.0],
            },
        );
    }

    let clearance = runtime
        .actor_body_planar_clearance(20, [500.0, 500.0, 0.0], 30, [600.0, 500.0, 0.0])
        .expect("vertical overlap");

    assert_eq!(clearance, 60.0);
}

#[test]
pub(crate) fn attack_start_allows_ai_paused_attacker() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_health_profile_bits(7, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetFlags {
        actor_guid: 5,
        old_flags: 0,
        new_flags: THING_AF_AIPAUSED,
        changed_flags: THING_AF_AIPAUSED,
        flags2: false,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 7), [64.0, 0.0, 0.0]);

    assert!(
        runtime
            .set_player_attack_target(7, MOTION_SWORDSLASH)
            .is_some()
    );
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.action_attack)
            .map(|attack| attack.target_guid),
        Some(7)
    );

    let reports = runtime.prune_invalid_player_combat_targets(5, [0.0, 0.0, 0.0], None);
    assert!(reports.is_empty());

    let sources = runtime.active_player_combat_sources(5, [0.0, 0.0, 0.0]);
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].target.actor_guid, 7);
}

#[test]
pub(crate) fn player_attack_can_target_ai_paused_monster_like_game() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_health_profile_bits(7, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetFlags {
        actor_guid: 7,
        old_flags: 0,
        new_flags: THING_AF_AIPAUSED,
        changed_flags: THING_AF_AIPAUSED,
        flags2: false,
    });
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 5,
        target_guid: 7,
        attack_mode: MOTION_SWORDSLASH,
        control_mod: 0,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 7), [100.0, 0.0, 0.0]);

    let sources = runtime.active_player_combat_sources(5, [0.0, 0.0, 0.0]);

    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].target.actor_guid, 7);
}

#[test]
pub(crate) fn party_mode_zero_search_acquires_nearest_hostile_before_follow() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7, 20, 21] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(7, Some(AI_MODE_RAW_PARTY));
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    for player_guid in [5, 7] {
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid });
    }
    world_state
        .players
        .get_mut(&7)
        .expect("party player")
        .party_mode = 0;

    give_actors_bodies(&mut world_state);
    let mut runtime = GameRuntime::from_world_state(world_state);
    for (actor_guid, team) in [(5, 1), (7, 1), (20, 2), (21, 2)] {
        let mut profile = test_actor_ai_profile();
        profile.team = Some(team);
        profile.search_distance = 2500.0;
        runtime.actor_ai_profiles.insert(actor_guid, profile);
    }
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 20), [800.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 21), [400.0, 0.0, 0.0]);
    let now = Instant::now();

    let tick =
        runtime.advance_party_self_preservation(now, &BTreeSet::new(), &BTreeSet::new(), None);

    assert!(tick.discipline_requests.is_empty());
    assert_eq!(
        runtime
            .world_state
            .actor(7)
            .and_then(|actor| actor.target_guid),
        Some(21)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(7)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_PARTY)
    );
    assert_eq!(runtime.actor_next_party_follow_at.get(&7), Some(&now));
    assert!(runtime.actor_party_skip_follow_once.contains(&7));

    runtime.advance_party_follow_locomotion(5, 1.0 / 60.0, None);
    assert!(!runtime.actor_party_skip_follow_once.contains(&7));
    assert!(!runtime.actor_party_follow_destinations.contains_key(&7));
    // It fights the one it found instead of following.
    let attack = runtime
        .world_state
        .actor(7)
        .and_then(|actor| actor.action_attack);
    assert_eq!(attack.map(|attack| attack.target_guid), Some(21));
    assert!(!runtime.actor_next_party_follow_at.contains_key(&7));
}

#[test]
pub(crate) fn party_mode_zero_search_uses_team_and_search_distance_then_keeps_three_hundred_ms_cadence()
 {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7, 20, 21] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(7, Some(AI_MODE_RAW_PARTY));
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    for player_guid in [5, 7] {
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid });
    }
    world_state
        .players
        .get_mut(&7)
        .expect("party player")
        .party_mode = 0;

    give_actors_bodies(&mut world_state);
    let mut runtime = GameRuntime::from_world_state(world_state);
    for (actor_guid, team) in [(5, 1), (7, 1), (20, 1), (21, 2)] {
        let mut profile = test_actor_ai_profile();
        profile.team = Some(team);
        profile.search_distance = if actor_guid == 7 { 500.0 } else { 2500.0 };
        runtime.actor_ai_profiles.insert(actor_guid, profile);
    }
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 20), [100.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 21), [600.0, 0.0, 0.0]);
    let now = Instant::now();

    let search = |runtime: &mut GameRuntime| {
        runtime.party_mode_zero_search_target(
            7,
            5,
            None,
            &BTreeSet::new(),
            &BTreeSet::new(),
            now,
            &mut ScriptEffects::default(),
        )
    };
    assert_eq!(search(&mut runtime), None);
    assert_eq!(
        runtime
            .world_state
            .actor(7)
            .and_then(|actor| actor.target_guid),
        None
    );
    assert_eq!(
        runtime.actor_next_party_follow_at.get(&7),
        Some(&(now + Duration::from_millis(300)))
    );

    // One that comes near is attacked at once.
    runtime.render_positions.insert((0, 21), [400.0, 0.0, 0.0]);
    assert_eq!(search(&mut runtime), Some(21));
    let attack = runtime
        .world_state
        .actor(7)
        .and_then(|actor| actor.action_attack);
    assert_eq!(attack.map(|attack| attack.target_guid), Some(21));
}

#[test]
pub(crate) fn idle_enemy_search_only_runs_in_enemysearch_mode() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 20] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.seed_actor_ai_mode(20, Some(AI_MODE_RAW_PEDWANDER));
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime
        .actor_ai_profiles
        .insert(20, test_actor_ai_profile());
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);
    let (reports, effects) = runtime.acquire_idle_enemy_targets(
        5,
        [100.0, 0.0, 0.0],
        None,
        &BTreeSet::new(),
        &BTreeSet::new(),
        Instant::now(),
    );
    assert!(reports.is_empty());
    assert_eq!(effects.new_world_commands, 0);
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.target_guid),
        None
    );
}

#[test]
pub(crate) fn idle_enemy_search_acquires_nearest_visible_player_side_target() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 20] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: 6 });
    give_actors_bodies(&mut world_state);
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime
        .actor_ai_profiles
        .insert(20, test_actor_ai_profile());
    runtime.render_positions.insert((0, 6), [80.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);

    let (reports, effects) = runtime.acquire_idle_enemy_targets(
        5,
        [120.0, 0.0, 0.0],
        None,
        &BTreeSet::new(),
        &BTreeSet::new(),
        Instant::now(),
    );

    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].actor_guid, 20);
    assert_eq!(reports[0].target_guid, 6);
    assert_eq!(reports[0].distance, 80.0);
    assert_eq!(effects.new_world_commands, 2);
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.target_guid),
        Some(6)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_ENEMY)
    );
    runtime.clear_actor_combat_target(20);
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_ENEMYSEARCH)
    );
}

#[test]
pub(crate) fn idle_enemy_search_skips_same_team_candidate() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 20] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.party_player_guids = vec![5, 6];
    give_actors_bodies(&mut world_state);
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut enemy_profile = test_actor_ai_profile();
    enemy_profile.team = Some(2);
    runtime.actor_ai_profiles.insert(20, enemy_profile);
    let mut same_team_profile = test_actor_ai_profile();
    same_team_profile.team = Some(2);
    runtime.actor_ai_profiles.insert(5, same_team_profile);
    let mut hostile_profile = test_actor_ai_profile();
    hostile_profile.team = Some(3);
    runtime.actor_ai_profiles.insert(6, hostile_profile);
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 6), [160.0, 0.0, 0.0]);

    let (reports, effects) = runtime.acquire_idle_enemy_targets(
        5,
        [80.0, 0.0, 0.0],
        None,
        &BTreeSet::new(),
        &BTreeSet::new(),
        Instant::now(),
    );

    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].target_guid, 6);
    assert_eq!(effects.new_world_commands, 2);
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.target_guid),
        Some(6)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_ENEMY)
    );
}

#[test]
pub(crate) fn enemy_search_excludes_inactive_and_restrained_allied_victims() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 20, 30] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    give_actors_bodies(&mut world_state);
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut searcher = test_actor_ai_profile();
    searcher.team = Some(12);
    runtime.actor_ai_profiles.insert(20, searcher);
    let mut feeder = test_actor_ai_profile();
    feeder.team = Some(12);
    runtime.actor_ai_profiles.insert(30, feeder);
    let mut victim = test_actor_ai_profile();
    victim.team = Some(5);
    runtime.actor_ai_profiles.insert(6, victim);

    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorSetFlags {
            actor_guid: 5,
            old_flags: 0,
            new_flags: THING_AF_NEUTRAL,
            changed_flags: THING_AF_NEUTRAL,
            flags2: false,
        });
    assert!(runtime.enemy_search_candidate_excluded(
        20,
        5,
        Some(12),
        &BTreeSet::new(),
        &BTreeSet::new()
    ));

    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorSetRestrained {
            actor_guid: 6,
            old_state: false,
            new_state: true,
        });
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
            actor_guid: 6,
            target_guid: 30,
        });
    assert!(runtime.enemy_search_candidate_excluded(
        20,
        6,
        Some(12),
        &BTreeSet::new(),
        &BTreeSet::new()
    ));

    runtime
        .actor_ai_profiles
        .get_mut(&30)
        .expect("feeder profile")
        .team = Some(13);
    assert!(!runtime.enemy_search_candidate_excluded(
        20,
        6,
        Some(12),
        &BTreeSet::new(),
        &BTreeSet::new()
    ));

    // One a script leaves without a shape until later is not there to be found.
    runtime
        .world_state
        .seed_thing_collision_profile(6, THING_COLLIDE_NONE, 0, 0);
    assert!(runtime.enemy_search_candidate_excluded(
        20,
        6,
        Some(12),
        &BTreeSet::new(),
        &BTreeSet::new()
    ));
}

#[test]
pub(crate) fn enemy_search_perception_requires_sense_at_least_visibility() {
    assert!(!actor_perception_blocks_target(0.0, 0.0));
    assert!(actor_perception_blocks_target(0.0, 1.0));
    assert!(actor_perception_blocks_target(2.0, 3.0));
    assert!(!actor_perception_blocks_target(3.0, 3.0));
    assert!(!actor_perception_blocks_target(4.0, 3.0));
}

#[test]
pub(crate) fn enemy_search_visibility_matches_swing_and_movement_reductions() {
    assert_eq!(actor_effective_visibility(8.0, false, false, false), 8);
    assert_eq!(actor_effective_visibility(8.0, false, false, true), 7);
    assert_eq!(actor_effective_visibility(8.0, false, true, false), 5);
    assert_eq!(actor_effective_visibility(8.0, false, true, true), 5);
    assert_eq!(actor_effective_visibility(8.0, true, true, true), 3);
    assert_eq!(actor_effective_visibility(4.0, true, false, false), 0);
    assert_eq!(actor_effective_visibility(2.0, false, true, false), 0);
    assert_eq!(actor_effective_visibility(0.0, false, false, true), 0);
}

#[test]
pub(crate) fn idle_enemy_search_respects_main_flag_and_cadence() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 20] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.ai_main_flags = AIMAIN_FLAG_NOENEMYSEARCH;
    give_actors_bodies(&mut world_state);
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime
        .actor_ai_profiles
        .insert(20, test_actor_ai_profile());
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);
    let now = Instant::now();

    let (blocked, _) = runtime.acquire_idle_enemy_targets(
        5,
        [100.0, 0.0, 0.0],
        None,
        &BTreeSet::new(),
        &BTreeSet::new(),
        now,
    );
    assert!(blocked.is_empty());
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.target_guid),
        None
    );

    // It looks again whether it may a second later.
    runtime.world_state.ai_main_flags = 0;
    let now = now + Duration::from_millis(1000);
    let (first, _) = runtime.acquire_idle_enemy_targets(
        5,
        [2000.0, 0.0, 0.0],
        None,
        &BTreeSet::new(),
        &BTreeSet::new(),
        now,
    );
    assert!(first.is_empty());
    let next_search = runtime
        .actor_next_search_at
        .get(&20)
        .copied()
        .expect("search cadence");

    let (too_early, _) = runtime.acquire_idle_enemy_targets(
        5,
        [100.0, 0.0, 0.0],
        None,
        &BTreeSet::new(),
        &BTreeSet::new(),
        now + Duration::from_millis(499),
    );
    assert!(too_early.is_empty());
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.target_guid),
        None
    );
    assert_eq!(
        runtime.actor_next_search_at.get(&20).copied(),
        Some(next_search)
    );

    let (ready, _) = runtime.acquire_idle_enemy_targets(
        5,
        [100.0, 0.0, 0.0],
        None,
        &BTreeSet::new(),
        &BTreeSet::new(),
        now + Duration::from_millis(500),
    );
    assert_eq!(ready.len(), 1);
    assert_eq!(ready[0].target_guid, 5);
}

#[test]
pub(crate) fn idle_enemy_search_does_not_run_guard_wanted_style_as_generic_hostile_search() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 20] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut guard_profile = test_actor_ai_profile();
    guard_profile.search_style = 1;
    runtime.actor_ai_profiles.insert(20, guard_profile);
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);

    let (reports, effects) = runtime.acquire_idle_enemy_targets(
        5,
        [100.0, 0.0, 0.0],
        None,
        &BTreeSet::new(),
        &BTreeSet::new(),
        Instant::now(),
    );

    assert!(reports.is_empty());
    assert_eq!(effects.new_world_commands, 0);
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.target_guid),
        None
    );
}

#[test]
pub(crate) fn idle_guard_wanted_search_marks_suspicious_actor_and_acquires_nearest_offender() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 20, 30] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 30,
        target_guid: 5,
        attack_mode: 0,
        control_mod: 0,
    });
    give_actors_bodies(&mut world_state);
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut guard_profile = test_actor_ai_profile();
    guard_profile.team = Some(2);
    guard_profile.search_style = 1;
    runtime.actor_ai_profiles.insert(20, guard_profile);
    let mut offender_profile = test_actor_ai_profile();
    offender_profile.team = Some(3);
    offender_profile.initial_mode_raw = AI_MODE_RAW_DONOTHING;
    runtime.actor_ai_profiles.insert(30, offender_profile);
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 30), [80.0, 0.0, 0.0]);

    let now = Instant::now();
    let (reports, effects) = runtime.acquire_idle_enemy_targets(
        5,
        [200.0, 0.0, 0.0],
        None,
        &BTreeSet::new(),
        &BTreeSet::new(),
        now,
    );

    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].actor_guid, 20);
    assert_eq!(reports[0].target_guid, 30);
    assert_eq!(reports[0].search_style, 1);
    assert_eq!(effects.new_world_commands, 2);
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_ENEMY)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.target_guid),
        Some(30)
    );
    assert!(
        runtime
            .actor_wanted_until
            .get(&30)
            .is_some_and(|until| *until >= now + WANTED_DURATION)
    );
}

#[test]
pub(crate) fn guard_goes_after_an_unseen_target_until_its_time_is_up() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 20] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.seed_actor_ai_mode(20, Some(AI_MODE_RAW_GUARD));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 20,
        target_guid: 5,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    runtime.actor_ai_profiles.insert(20, profile);
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);
    runtime
        .actor_guard_until
        .insert(20, Instant::now() + Duration::from_secs(10));
    runtime
        .actor_guard_return_mode
        .insert(20, AI_MODE_RAW_PEDWANDER);
    let wall = super::super::combat::sight_wall([-1.0, 0.0, 0.0, -50.0], -20.0, 80.0);

    runtime.advance_npc_chase(
        5,
        [100.0, 0.0, 0.0],
        1.0 / 60.0,
        &BTreeSet::new(),
        &BTreeSet::new(),
        Some(&wall),
    );

    let actor = runtime.world_state.actor(20).expect("guard actor");
    assert_eq!(actor.target_guid, Some(5));
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_GUARD));
    assert_eq!(
        runtime.actor_guard_move_destinations.get(&20),
        Some(&[100.0, 0.0, 0.0])
    );

    let now = Instant::now();
    runtime.actor_guard_until.insert(20, now);
    runtime.actor_next_guard_update_at.insert(20, now);
    runtime.advance_npc_chase(
        5,
        [100.0, 0.0, 0.0],
        1.0 / 60.0,
        &BTreeSet::new(),
        &BTreeSet::new(),
        Some(&wall),
    );

    let actor = runtime.world_state.actor(20).expect("guard actor");
    assert_eq!(actor.target_guid, None);
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_PEDWANDER));
    assert!(!runtime.actor_guard_until.contains_key(&20));
    assert!(!runtime.actor_next_guard_update_at.contains_key(&20));
    assert!(!runtime.actor_guard_move_destinations.contains_key(&20));
    assert!(runtime.actor_next_pedwander_at.contains_key(&20));
}

#[test]
pub(crate) fn enemy_lost_visibility_enters_guard_with_one_second_deadline() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 20] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.seed_actor_ai_mode(20, Some(AI_MODE_RAW_ENEMY));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 20,
        target_guid: 5,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    runtime.actor_ai_profiles.insert(20, profile);
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);
    let wall = super::super::combat::sight_wall([-1.0, 0.0, 0.0, -50.0], -20.0, 80.0);
    let before = Instant::now();

    runtime.advance_npc_chase(
        5,
        [100.0, 0.0, 0.0],
        1.0 / 60.0,
        &BTreeSet::new(),
        &BTreeSet::new(),
        Some(&wall),
    );

    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_GUARD)
    );
    let deadline = runtime
        .actor_next_guard_update_at
        .get(&20)
        .copied()
        .expect("guard inherited enemy deadline");
    assert!(deadline >= before + Duration::from_millis(1000));
    assert!(!runtime.actor_guard_move_destinations.contains_key(&20));
    assert!(!runtime.actor_next_guard_move_at.contains_key(&20));
    assert!(!runtime.actor_enemy_move_destinations.contains_key(&20));
}

#[test]
pub(crate) fn ai_dispatch_pause_blocks_guard_target_validation_without_clearing_order() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 20] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.seed_actor_ai_mode(20, Some(AI_MODE_RAW_GUARD));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 20,
        target_guid: 5,
    });
    world_state.ai_main_flags |= AIMAIN_FLAG_PAUSED;
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    runtime.actor_ai_profiles.insert(20, profile);
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);
    runtime
        .actor_guard_return_mode
        .insert(20, AI_MODE_RAW_PEDWANDER);
    runtime
        .actor_guard_until
        .insert(20, Instant::now() + Duration::from_secs(10));
    runtime
        .actor_guard_move_destinations
        .insert(20, [100.0, 0.0, 0.0]);
    let saved_deadline = Instant::now() + Duration::from_secs(5);
    runtime
        .actor_next_guard_update_at
        .insert(20, saved_deadline);
    let wall = super::super::combat::sight_wall([-1.0, 0.0, 0.0, -50.0], -20.0, 80.0);

    runtime.advance_npc_chase(
        5,
        [100.0, 0.0, 0.0],
        1.0 / 60.0,
        &BTreeSet::new(),
        &BTreeSet::new(),
        Some(&wall),
    );

    let actor = runtime.world_state.actor(20).expect("guard actor");
    assert_eq!(actor.target_guid, Some(5));
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_GUARD));
    assert_eq!(
        runtime.actor_next_guard_update_at.get(&20),
        Some(&saved_deadline)
    );
    assert_eq!(
        runtime.actor_guard_move_destinations.get(&20),
        Some(&[100.0, 0.0, 0.0])
    );
}

#[test]
pub(crate) fn guard_action_recovery_copies_exact_deadline_before_target_validation() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 20] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.seed_actor_ai_mode(20, Some(AI_MODE_RAW_GUARD));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 20,
        target_guid: 5,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    runtime.actor_ai_profiles.insert(20, profile);
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);
    runtime
        .actor_guard_return_mode
        .insert(20, AI_MODE_RAW_PEDWANDER);
    runtime
        .actor_guard_until
        .insert(20, Instant::now() + Duration::from_secs(10));
    let recovery_deadline = Instant::now() + Duration::from_secs(2);
    runtime.sync_actor_action_recovery_deadlines(BTreeMap::from([(20, recovery_deadline)]));
    let wall = super::super::combat::sight_wall([-1.0, 0.0, 0.0, -50.0], -20.0, 80.0);

    runtime.advance_npc_chase(
        5,
        [100.0, 0.0, 0.0],
        1.0 / 60.0,
        &BTreeSet::new(),
        &BTreeSet::new(),
        Some(&wall),
    );

    let actor = runtime.world_state.actor(20).expect("guard actor");
    assert_eq!(actor.target_guid, Some(5));
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_GUARD));
    assert_eq!(
        runtime.actor_next_guard_update_at.get(&20),
        Some(&recovery_deadline)
    );
}

#[test]
pub(crate) fn guard_move_order_overwrites_update_deadline_to_five_hundred_ms() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 20] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.seed_actor_ai_mode(20, Some(AI_MODE_RAW_GUARD));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 20,
        target_guid: 5,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    runtime.actor_ai_profiles.insert(20, profile);
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);
    runtime
        .actor_guard_until
        .insert(20, Instant::now() + Duration::from_secs(10));
    let before = Instant::now();

    runtime.advance_npc_chase(
        5,
        [500.0, 0.0, 0.0],
        1.0 / 60.0,
        &BTreeSet::new(),
        &BTreeSet::new(),
        None,
    );

    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_GUARD)
    );
    let update_deadline = *runtime
        .actor_next_guard_update_at
        .get(&20)
        .expect("guard update deadline");
    let move_deadline = *runtime
        .actor_next_guard_move_at
        .get(&20)
        .expect("guard move deadline");
    assert_eq!(update_deadline, move_deadline);
    assert!(update_deadline >= before + Duration::from_millis(450));
}

#[test]
pub(crate) fn guard_in_range_enters_enemy_with_two_hundred_fifty_ms_deadline() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 20] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.seed_thing_collision_profile(
            actor_guid,
            THING_COLLIDE_CYL,
            20.0f32.to_bits(),
            80.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.seed_actor_ai_mode(20, Some(AI_MODE_RAW_GUARD));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 20,
        target_guid: 5,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    runtime.actor_ai_profiles.insert(20, profile);
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);
    runtime
        .actor_guard_until
        .insert(20, Instant::now() + Duration::from_secs(10));
    runtime
        .actor_guard_return_mode
        .insert(20, AI_MODE_RAW_PEDWANDER);
    let before = Instant::now();

    runtime.advance_npc_chase(
        5,
        [100.0, 0.0, 0.0],
        1.0 / 60.0,
        &BTreeSet::new(),
        &BTreeSet::new(),
        None,
    );

    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_ENEMY)
    );
    let deadline = runtime
        .actor_next_enemy_move_at
        .get(&20)
        .copied()
        .expect("enemy inherited guard deadline");
    assert!(deadline >= before + Duration::from_millis(250));
    assert!(!runtime.actor_enemy_move_destinations.contains_key(&20));
    assert!(!runtime.actor_next_guard_update_at.contains_key(&20));
}

#[test]
pub(crate) fn guard_range_gate_uses_collision_shape_overlap_and_far_range() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [20, 30] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.seed_thing_collision_profile(
            actor_guid,
            THING_COLLIDE_CYL,
            20.0f32.to_bits(),
            80.0f32.to_bits(),
        );
    }
    let mut runtime = GameRuntime::from_world_state(world_state);

    assert!(runtime.actor_collision_shapes_overlap_within_range(
        20,
        [0.0, 0.0, 0.0],
        30,
        [140.0, 0.0, 0.0],
        100.0,
    ));
    assert!(!runtime.actor_collision_shapes_overlap_within_range(
        20,
        [0.0, 0.0, 0.0],
        30,
        [141.0, 0.0, 0.0],
        100.0,
    ));
    assert!(!runtime.actor_collision_shapes_overlap_within_range(
        20,
        [0.0, 0.0, 0.0],
        30,
        [40.0, 0.0, 81.0],
        100.0,
    ));

    runtime
        .world_state
        .seed_thing_collision_profile(20, THING_COLLIDE_BBOX, 20.0f32.to_bits(), 0);
    runtime.thing_render_bounds.insert(
        20,
        TriggerBounds {
            min: [-4.0, -4.0, -10.0],
            max: [4.0, 4.0, 30.0],
        },
    );
    runtime.actor_render_bounds.insert(
        20,
        TriggerBounds {
            min: [-4.0, -4.0, -1000.0],
            max: [4.0, 4.0, -900.0],
        },
    );
    assert!(runtime.actor_collision_shapes_overlap_within_range(
        20,
        [0.0, 0.0, 100.0],
        30,
        [0.0, 0.0, 80.0],
        0.0,
    ));
    assert!(!runtime.actor_collision_shapes_overlap_within_range(
        20,
        [0.0, 0.0, 100.0],
        30,
        [0.0, 0.0, 131.0],
        0.0,
    ));
}

#[test]
pub(crate) fn idle_enemy_search_can_choose_nearer_hostile_ai_actor_before_player() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 20, 30] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    give_actors_bodies(&mut world_state);
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut searcher = test_actor_ai_profile();
    searcher.team = Some(2);
    runtime.actor_ai_profiles.insert(20, searcher);
    let mut hostile = test_actor_ai_profile();
    hostile.team = Some(3);
    hostile.initial_mode_raw = AI_MODE_RAW_DONOTHING;
    runtime.actor_ai_profiles.insert(30, hostile);
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 30), [100.0, 0.0, 0.0]);

    let (reports, effects) = runtime.acquire_idle_enemy_targets(
        5,
        [500.0, 0.0, 0.0],
        None,
        &BTreeSet::new(),
        &BTreeSet::new(),
        Instant::now(),
    );

    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].actor_guid, 20);
    assert_eq!(reports[0].target_guid, 30);
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.target_guid),
        Some(30)
    );
    assert_eq!(effects.new_world_commands, 2);
}

#[test]
pub(crate) fn idle_enemy_search_requires_initial_line_of_sight() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 20] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime
        .actor_ai_profiles
        .insert(20, test_actor_ai_profile());
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);
    let collision = super::super::combat::sight_wall([-1.0, 0.0, 0.0, -50.0], -20.0, 80.0);

    let (reports, effects) = runtime.acquire_idle_enemy_targets(
        5,
        [100.0, 0.0, 0.0],
        Some(&collision),
        &BTreeSet::new(),
        &BTreeSet::new(),
        Instant::now(),
    );

    assert!(reports.is_empty());
    assert_eq!(effects.new_world_commands, 0);
    assert_eq!(
        runtime
            .world_state
            .actor(20)
            .and_then(|actor| actor.target_guid),
        None
    );
}

#[test]
pub(crate) fn actor_damage_aggro_targets_damager_for_live_ai_actor() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_health_profile_bits(7, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetStill {
        actor_guid: 5,
        old_state: false,
        new_state: true,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    let mut effects = ScriptEffects::default();

    runtime.react_to_damage(5, 7, 1.0, &mut effects);

    let actor = runtime.world_state.actor(5).expect("actor");
    assert_eq!(actor.target_guid, Some(7));
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_ENEMY));
    assert!(!actor.still);
    assert_eq!(effects.new_world_commands, 3);
}

#[test]
pub(crate) fn ai_hostile_event_normalizes_projectile_owner_and_rejects_player_pairs() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7, 9] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_ENEMYSEARCH));
    world_state.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 7,
        spawned_guid: 30,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });

    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.initial_mode_raw = AI_MODE_RAW_ENEMYSEARCH;
    profile.low_health_percent = 0.15;
    runtime.actor_ai_profiles.insert(5, profile.clone());
    runtime.thing_game_types.insert(5, THING_TYPE_ACTOR);
    runtime.thing_game_types.insert(7, THING_TYPE_ACTOR);
    runtime.thing_game_types.insert(30, THING_TYPE_PROJECTILE);

    let effects = runtime.apply_ai_hostile_event(5, 30);
    assert_eq!(effects.new_world_commands, 2);
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        Some(7)
    );

    runtime
        .world_state
        .seed_actor_ai_mode(5, Some(AI_MODE_RAW_ENEMYSEARCH));
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
            actor_guid: 5,
            target_guid: 0,
        });
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 9 });
    runtime.thing_game_types.insert(5, THING_TYPE_PLAYER);
    runtime.thing_game_types.insert(9, THING_TYPE_PLAYER);
    runtime.actor_ai_profiles.insert(5, profile);

    let blocked = runtime.apply_ai_hostile_event(5, 9);
    assert_eq!(blocked.new_world_commands, 0);
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        None
    );
}

/// An actor (5) in an AI mode, fighting someone else (8), and the one who strikes it (7).
fn runtime_with_fight(mode: i32, initial_mode: i32) -> GameRuntime {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7, 8] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 5,
        target_guid: 8,
        attack_mode: MOTION_SWORDSLASH,
        control_mod: 0,
    });
    world_state.seed_actor_ai_mode(5, Some(mode));
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.initial_mode_raw = initial_mode;
    profile.high_damage_percent = 0.3;
    runtime.actor_ai_profiles.insert(5, profile);
    runtime
}

#[test]
pub(crate) fn a_heavy_wound_turns_a_fighting_enemy_on_the_attacker() {
    for mode in [AI_MODE_RAW_ENEMY, AI_MODE_RAW_GUARD] {
        let mut runtime = runtime_with_fight(mode, AI_MODE_RAW_ENEMYSEARCH);
        let mut effects = ScriptEffects::default();

        // A scratch does not distract it.
        runtime.react_to_damage(5, 7, 29.0, &mut effects);
        let actor = runtime.world_state.actor(5).expect("actor");
        assert_eq!(actor.target_guid, Some(8));
        assert_eq!(actor.ai_mode_raw, Some(mode));

        runtime.react_to_damage(5, 7, 31.0, &mut effects);
        let actor = runtime.world_state.actor(5).expect("actor");
        assert_eq!(actor.target_guid, Some(7));
        assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_ENEMY));
        assert_eq!(actor.action_attack, None);
    }
}

#[test]
pub(crate) fn a_wound_is_weighed_against_the_health_it_leaves() {
    let mut runtime = runtime_with_fight(AI_MODE_RAW_ENEMY, AI_MODE_RAW_ENEMYSEARCH);
    runtime.render_positions.insert((0, 5), [0.0; 3]);
    let target = runtime
        .actor_target_for_guid(5, [0.0; 3])
        .expect("damage target");
    let report = runtime.damage_actor(target, 24.0, 0, 7, None);
    assert!(!report.killed);
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        Some(7)
    );
}

#[test]
pub(crate) fn a_struck_passer_by_takes_fright() {
    let mut runtime = runtime_with_fight(AI_MODE_RAW_PEDWANDER, AI_MODE_RAW_PEDWANDER);
    let mut effects = ScriptEffects::default();

    runtime.react_to_damage(5, 7, 1.0, &mut effects);

    let actor = runtime.world_state.actor(5).expect("actor");
    assert_eq!(actor.target_guid, Some(7));
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_AFRAID));
}

#[test]
pub(crate) fn blows_break_the_spell_on_a_mesmerized_enemy() {
    let mut runtime = runtime_with_fight(AI_MODE_RAW_MESMERIZED, AI_MODE_RAW_ENEMYSEARCH);
    let mut effects = ScriptEffects::default();

    for _ in 0..64 {
        runtime.react_to_damage(5, 7, 1.0, &mut effects);
    }

    let actor = runtime.world_state.actor(5).expect("actor");
    assert_eq!(actor.target_guid, Some(7));
    assert_eq!(actor.ai_mode_raw, Some(AI_MODE_RAW_ENEMY));
}

#[test]
pub(crate) fn a_wound_alerts_watchful_actors_near_the_attacker() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 7, 9] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(7, Some(AI_MODE_RAW_PARTY));
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    let mut alerted_profile = test_actor_ai_profile();
    alerted_profile.search_style = 1;
    runtime.actor_ai_profiles.insert(6, alerted_profile.clone());
    runtime.actor_ai_profiles.insert(9, alerted_profile);
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 6), [1500.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 9), [2100.0, 0.0, 0.0]);
    let mut effects = ScriptEffects::default();

    runtime.react_to_damage(5, 7, 1.0, &mut effects);

    let alerted = runtime.world_state.actor(6).expect("alerted actor");
    assert_eq!(alerted.target_guid, Some(7));
    assert_eq!(alerted.ai_mode_raw, Some(AI_MODE_RAW_ENEMY));
    let distant = runtime.world_state.actor(9).expect("distant actor");
    assert_eq!(distant.target_guid, None);
}

#[test]
pub(crate) fn party_chase_actor_guids_exclude_current_pending_and_moving_actors() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    for player_guid in [5, 6, 7, 8, 9] {
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid });
        world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
            actor_guid: player_guid,
            target_guid: 20,
            attack_mode: MOTION_SWORDSLASH,
            control_mod: 0,
        });
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: 10 });
    let now = Instant::now();
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_move_animations.insert(
        (0, 9),
        ScriptActorWalk::new(0, 9, 9, [10.0, 0.0, 0.0], 100.0, now),
    );
    let pending_attack_actors = BTreeSet::from([7]);

    assert_eq!(
        runtime.party_chase_actor_guids(5, &pending_attack_actors),
        vec![6, 8]
    );
}

#[test]
pub(crate) fn active_npc_combat_sources_use_current_player_position_without_render_actor() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 20,
        target_guid: 5,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime
        .actor_ai_profiles
        .insert(20, test_actor_ai_profile());
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);

    let sources = runtime.active_npc_combat_sources(5, [64.0, 0.0, 0.0], 0);

    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].actor_guid, 20);
    assert_eq!(sources[0].target_guid, 5);
    assert!(sources[0].player_target);
    assert_eq!(sources[0].distance, 64.0);
}

#[test]
pub(crate) fn active_npc_combat_sources_can_target_party_member_positions() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 20] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: 6 });
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 20,
        target_guid: 6,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime
        .actor_ai_profiles
        .insert(20, test_actor_ai_profile());
    runtime.render_positions.insert((0, 6), [48.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);

    let sources = runtime.active_npc_combat_sources(5, [900.0, 0.0, 0.0], 0);

    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].actor_guid, 20);
    assert_eq!(sources[0].target_guid, 6);
    assert!(!sources[0].player_target);
    assert_eq!(sources[0].distance, 48.0);
}

#[test]
pub(crate) fn active_npc_combat_sources_exclude_player_side_attackers() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 20] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: 6 });
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 6,
        target_guid: 20,
        attack_mode: MOTION_SWORDSLASH,
        control_mod: 0,
    });
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 20,
        target_guid: 6,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime
        .actor_ai_profiles
        .insert(20, test_actor_ai_profile());
    runtime.render_positions.insert((0, 6), [64.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);

    let sources = runtime.active_npc_combat_sources(5, [900.0, 0.0, 0.0], 0);

    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].actor_guid, 20);
    assert_eq!(sources[0].target_guid, 6);
}

#[test]
pub(crate) fn actor_awaken_requires_first_nonzero_ai_target() {
    assert!(actor_awaken_target_transition(true, 23, false));
    assert!(!actor_awaken_target_transition(false, 23, false));
    assert!(!actor_awaken_target_transition(true, 0, false));
    assert!(!actor_awaken_target_transition(true, 23, true));
}

#[test]
pub(crate) fn target_change_marks_only_current_ai_mode_update_due() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world.seed_actor_ai_mode(5, Some(AI_MODE_RAW_PARTY));
    let mut runtime = GameRuntime::from_world_state(world);
    let now = Instant::now();
    let future = now + Duration::from_secs(10);
    runtime.actor_next_party_follow_at.insert(5, future);
    runtime.actor_next_ai_support_at.insert(5, future);
    runtime.actor_next_item_blood_at.insert(5, future);

    runtime.mark_ai_update_due(5, now);

    assert_eq!(runtime.actor_next_party_follow_at.get(&5), Some(&now));
    assert_eq!(runtime.actor_next_ai_support_at.get(&5), Some(&future));
    assert_eq!(runtime.actor_next_item_blood_at.get(&5), Some(&future));
    assert!(!runtime.actor_next_pet_at.contains_key(&5));
}

#[test]
pub(crate) fn an_enemy_keeps_a_target_however_far_it_is() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_health_profile_bits(7, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 5,
        target_guid: 7,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [5000.0, 0.0, 0.0]);

    let reports = runtime.prune_invalid_actor_combat_targets(0, [0.0, 0.0, 0.0], None);

    assert!(reports.is_empty(), "{reports:?}");
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        Some(7)
    );
}

#[test]
pub(crate) fn actor_combat_target_prune_clears_inactive_ai_actor() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 0.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_health_profile_bits(7, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 5,
        target_guid: 7,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());

    let reports = runtime.prune_invalid_actor_combat_targets(0, [0.0, 0.0, 0.0], None);

    assert_eq!(
        reports,
        vec![ActorTargetClearReport {
            actor_guid: 5,
            target_guid: 7,
            reason: "actor_inactive",
            distance: None,
            break_distance: None,
        }]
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
pub(crate) fn npc_attack_rate_is_separate_from_weapon_windup() {
    let weapon_recovery = Duration::from_millis(600);
    let decision = npc_attack_decision_cooldown(weapon_recovery, Some(2000));
    assert_eq!(decision, Duration::from_millis(2000));
    assert_eq!(
        attack_release_delay(weapon_recovery),
        Duration::from_millis(200)
    );
    assert_eq!(attack_release_delay(decision), Duration::from_millis(450));
    assert_eq!(
        npc_attack_decision_cooldown(Duration::from_millis(2400), Some(500)),
        Duration::from_millis(2400)
    );
}

#[test]
pub(crate) fn enemy_reposition_uses_yaw_random_and_move_distance() {
    let mut random = re_core::rng::Random::default();
    let destination = enemy_reposition_destination(
        [0.0, 0.0, 0.0],
        [100.0, 0.0, 0.0],
        10.0,
        10.0,
        100.0,
        &mut random,
    )
    .expect("enemy reposition");

    let mut expected_random = re_core::rng::Random::default();
    let expected_angle = expected_random.next_unit() * 60.0 - 30.0;
    let expected_travel = (expected_random.next_unit() * 100.0).max(50.0);
    let actual = glam::Vec3::from_array(destination);
    assert!((actual.length() - expected_travel).abs() < 0.001);
    assert!((actual.y.atan2(actual.x).to_degrees() - expected_angle).abs() < 0.001);
    assert_eq!(destination[2], 0.0);
}

#[test]
pub(crate) fn enemy_reposition_preserves_50_unit_minimum_before_clearance_cap() {
    let mut random = re_core::rng::Random::default();
    let destination = enemy_reposition_destination(
        [0.0, 0.0, 0.0],
        [40.0, 0.0, 0.0],
        10.0,
        10.0,
        10.0,
        &mut random,
    )
    .expect("minimum-distance move");
    assert!((glam::Vec3::from_array(destination).length() - 50.0).abs() < 0.001);

    let mut blocked_random = re_core::rng::Random::default();
    assert_eq!(
        enemy_reposition_destination(
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            10.0,
            10.0,
            100.0,
            &mut blocked_random,
        ),
        None
    );
    assert_eq!(blocked_random.next_i15(), 41);
}

#[test]
pub(crate) fn chase_locomotion_returns_walk_to_stand_without_overwriting_combat_motion() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world_state);
    assert!(runtime.play_actor_motion_set_mode(5, MOTION_WALK, true, 1.0));

    let previous = BTreeSet::from([5]);
    let updates = runtime.sync_chase_locomotion(&previous, &BTreeSet::new());
    assert_eq!(
        updates,
        vec![ActorMotionUpdate {
            actor_guid: 5,
            motion_mode: MOTION_STAND,
            speed: 1.0,
        }]
    );
    assert_eq!(
        runtime
            .world_state
            .thing(5)
            .and_then(|thing| thing.motion)
            .map(|motion| motion.motion_set_mode),
        Some(MOTION_STAND)
    );

    assert!(runtime.play_actor_motion_set_mode(5, MOTION_SWORDSLASH, true, 1.0));
    let updates = runtime.sync_chase_locomotion(&previous, &BTreeSet::new());
    assert!(updates.is_empty());
    assert_eq!(
        runtime
            .world_state
            .thing(5)
            .and_then(|thing| thing.motion)
            .map(|motion| motion.motion_set_mode),
        Some(MOTION_SWORDSLASH)
    );
}

/// Someone with the mind of an enemy, 20, who stands at `at` and belongs at the origin,
/// facing 90 degrees, and the player, 5, far from there.
fn enemy_away_from_home(at: [f32; 3]) -> GameRuntime {
    let mut world_state = crate::RuntimeWorldState::default();
    for guid in [5, 20] {
        world_state.seed_actor_health_profile_bits(guid, 100f32.to_bits(), 100f32.to_bits());
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.seed_actor_ai_mode(20, Some(AI_MODE_RAW_ENEMYSEARCH));
    give_actors_bodies(&mut world_state);
    let mut runtime = GameRuntime::from_world_state(world_state);
    let profile = test_actor_ai_profile();
    runtime.actor_ai_profiles.insert(20, profile);
    runtime.dynamic_things.insert(20);
    runtime
        .scene_places
        .insert(20, ([0.0; 3], [0.0, 0.0, 90.0]));
    runtime.seed_thing_position(20, at);
    runtime
}

/// Lets those without a target look around, with the player at `player`.
fn look_around(runtime: &mut GameRuntime, player: [f32; 3], now: Instant) -> usize {
    let nobody = BTreeSet::new();
    let (found, _) = runtime.acquire_idle_enemy_targets(5, player, None, &nobody, &nobody, now);
    found.len()
}

const FAR_AWAY: [f32; 3] = [9000.0, 0.0, 0.0];

#[test]
fn an_enemy_without_a_target_walks_back_to_its_place_and_turns_as_it_stood() {
    let mut runtime = enemy_away_from_home([200.0, 0.0, 0.0]);
    let mut now = Instant::now();
    for _ in 0..200 {
        now += Duration::from_millis(50);
        assert_eq!(look_around(&mut runtime, FAR_AWAY, now), 0);
        runtime.advance_actor_move_animations(now, None);
    }
    let place = runtime.thing_position(20).unwrap();
    assert!(interaction_distance(place, [0.0; 3]) < 1.0, "{place:?}");
    assert_eq!(runtime.thing_orientation(20), Some([0.0, 0.0, 90.0]));
}

#[test]
fn some_enemies_stay_where_they_are() {
    for (flags, leaves) in [
        (0, true),
        (THING_AF_AINORETURNHOME, false),
        (THING_AF_TALKTO, false),
        (THING_AF_AIPAUSED, false),
    ] {
        let mut runtime = enemy_away_from_home([200.0, 0.0, 0.0]);
        runtime.world_state.actors.get_mut(&20).unwrap().flags |= flags;
        look_around(&mut runtime, FAR_AWAY, Instant::now());
        let walks = runtime.has_active_actor_move_animation(20);
        assert_eq!(walks, leaves, "{flags:x}");
    }
}

#[test]
fn an_enemy_on_its_way_home_goes_after_whoever_it_finds() {
    let mut runtime = enemy_away_from_home([200.0, 0.0, 0.0]);
    let now = Instant::now();
    look_around(&mut runtime, FAR_AWAY, now);
    assert!(runtime.has_active_actor_move_animation(20));
    let player = [500.0, 0.0, 0.0];
    let later = now + ENEMY_SEARCH_INTERVAL;
    assert_eq!(look_around(&mut runtime, player, later), 1);
    let nobody = BTreeSet::new();
    runtime.advance_npc_chase(5, player, 0.05, &nobody, &nobody, None);
    assert!(!runtime.has_active_actor_move_animation(20));
    assert!(runtime.actor_enemy_move_destinations.contains_key(&20));
}

#[test]
fn an_enemy_gives_up_a_target_it_cannot_strike() {
    for (seconds, struck, keeps) in [(5, false, true), (7, false, false), (7, true, true)] {
        let mut runtime = enemy_away_from_home([200.0, 0.0, 0.0]);
        let player = [500.0, 0.0, 0.0];
        assert_eq!(look_around(&mut runtime, player, Instant::now()), 1);
        let nobody = BTreeSet::new();
        runtime.advance_npc_chase(5, player, 0.05, &nobody, &nobody, None);
        runtime.mark_ai_update_due(20, Instant::now());
        if struck {
            runtime.note_actor_struck(20);
        }
        let actor = runtime.world_state.actors.get_mut(&20).unwrap();
        actor.target_since = Instant::now().checked_sub(Duration::from_secs(seconds));
        runtime.advance_npc_chase(5, player, 0.05, &nobody, &nobody, None);
        let actor = runtime.world_state.actor(20).unwrap();
        assert_eq!(actor.target_guid.is_some(), keeps, "{seconds} {struck}");
        let mode = if keeps {
            AI_MODE_RAW_ENEMY
        } else {
            AI_MODE_RAW_ENEMYSEARCH
        };
        assert_eq!(actor.ai_mode_raw, Some(mode));
        // It still walks, and looks around at once.
        assert!(runtime.npc_chase_locomotion.contains(&20));
        if !keeps {
            assert_eq!(look_around(&mut runtime, player, Instant::now()), 1);
        }
    }
}
