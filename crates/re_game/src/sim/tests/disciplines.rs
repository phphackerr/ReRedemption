//! Tests: discipline selection, casting and blood costs.

use super::*;

#[test]
pub(crate) fn discipline_pane_navigation_is_saved_per_player() {
    let mut world_state = crate::RuntimeWorldState::default();
    for player_guid in [5, 6] {
        world_state.seed_actor_health_profile_bits(
            player_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid });
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    let mut runtime = GameRuntime::from_world_state(world_state);
    assert!(runtime.save_current_player_discipline_pane_group_index(6));
    let player_five = runtime.world_state.player(5).expect("player five");
    assert_eq!(player_five.discipline_pane_group_index, 6);
    assert_eq!(player_five.discipline_pane_tab_offset, 0);
    assert!(runtime.save_current_player_discipline_pane_tab_offset(2));
    let player_five = runtime.world_state.player(5).expect("player five");
    assert_eq!(player_five.discipline_pane_tab_offset, 2);

    runtime.render_positions.insert((0, 6), [120.0, 40.0, 8.0]);
    runtime
        .switch_status_bar_player(6)
        .expect("party hotspot switch");
    assert!(runtime.save_current_player_discipline_pane_group_index(4));
    assert!(runtime.save_current_player_discipline_pane_tab_offset(1));
    let player_six = runtime.world_state.player(6).expect("player six");
    assert_eq!(player_six.discipline_pane_group_index, 4);
    assert_eq!(player_six.discipline_pane_tab_offset, 1);

    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    let player_five = runtime.world_state.player(5).expect("player five restored");
    assert_eq!(player_five.discipline_pane_group_index, 6);
    assert_eq!(player_five.discipline_pane_tab_offset, 2);
}

#[test]
pub(crate) fn support_discipline_uses_shared_ai_cooldown_and_party_update_deadline() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(7, 10.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_ai_mode(7, Some(AI_MODE_RAW_PARTY));
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.discipline_heal_rate_ms = 1234;
    runtime.actor_ai_profiles.insert(7, profile);
    let now = Instant::now();

    runtime.mark_ai_support_discipline_started(7, now);

    assert_eq!(
        runtime.actor_next_ai_support_at.get(&7),
        Some(&(now + Duration::from_millis(1234)))
    );
    assert_eq!(
        runtime.actor_next_party_follow_at.get(&7),
        Some(&(now + Duration::from_millis(800)))
    );
}

#[test]
pub(crate) fn party_walker_dynamic_collision_matches_forward_filter_and_broadcast_radius() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [6, 7, 8, 30] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.seed_thing_collision_profile(
            actor_guid,
            THING_COLLIDE_CYL,
            10.0f32.to_bits(),
            72.0f32.to_bits(),
        );
    }
    for player_guid in [6, 7, 8] {
        world_state.seed_actor_ai_mode(player_guid, Some(AI_MODE_RAW_PARTY));
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid });
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 6), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [60.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 8), [180.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 30), [15.0, 0.0, 0.0]);

    assert_eq!(
        runtime.walker_dynamic_blocker_at(6, [0.0, 0.0, 0.0], [10.0, 0.0, 0.0]),
        Some(30)
    );
    assert_eq!(
        runtime.walker_dynamic_blocker_at(6, [0.0, 0.0, 0.0], [-10.0, 0.0, 0.0]),
        None
    );

    let now = Instant::now();
    assert_eq!(runtime.broadcast_party_walker_collision_event(6, now), 1);
    assert_eq!(runtime.actor_party_avoid_guid.get(&7), Some(&6));
    assert!(!runtime.actor_party_avoid_guid.contains_key(&8));
}

#[test]
pub(crate) fn discipline_pointer_candidate_filter_skips_wrong_nearer_object_class() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 30,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world_state.things.get_mut(&30).expect("spawned item").kind = crate::RuntimeThingKind::Item;
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 20), [10.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 30), [20.0, 0.0, 0.0]);

    assert!(!runtime.discipline_object_target_allowed(
        5,
        20,
        crate::RuntimeThingKind::Actor,
        DISCIPLINE_TARGET_INVENTORY,
        100.0,
    ));
    assert!(runtime.discipline_object_target_allowed(
        5,
        30,
        crate::RuntimeThingKind::Item,
        DISCIPLINE_TARGET_INVENTORY,
        100.0,
    ));
    assert!(!runtime.discipline_object_target_allowed(
        5,
        30,
        crate::RuntimeThingKind::Item,
        DISCIPLINE_TARGET_INVENTORY,
        15.0,
    ));
}

#[test]
pub(crate) fn discipline_target_validator_matches_actor_and_corpse_rules() {
    let mut world_state = crate::RuntimeWorldState::default();
    for guid in [5, 20, 21] {
        world_state.seed_actor_health_profile_bits(guid, 100.0f32.to_bits(), 100.0f32.to_bits());
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 20), [10.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 21), [15.0, 0.0, 0.0]);
    runtime.thing_game_types.insert(20, THING_TYPE_ACTOR);
    runtime.thing_game_types.insert(21, THING_TYPE_PLAYER);
    runtime.actor_ai_profiles.insert(
        5,
        ActorAiProfile {
            team: Some(1),
            ..test_actor_ai_profile()
        },
    );
    runtime.actor_ai_profiles.insert(
        20,
        ActorAiProfile {
            team: Some(2),
            ..test_actor_ai_profile()
        },
    );
    runtime.actor_ai_profiles.insert(
        21,
        ActorAiProfile {
            team: Some(2),
            ..test_actor_ai_profile()
        },
    );

    assert!(runtime.discipline_object_target_allowed(
        5,
        20,
        crate::RuntimeThingKind::Actor,
        DISCIPLINE_TARGET_ENEMY,
        100.0,
    ));
    runtime
        .world_state
        .actors
        .get_mut(&20)
        .expect("actor")
        .flags = THING_AF_TALKTO;
    assert!(!runtime.discipline_object_target_allowed(
        5,
        20,
        crate::RuntimeThingKind::Actor,
        DISCIPLINE_TARGET_ENEMY,
        100.0,
    ));
    runtime
        .world_state
        .actors
        .get_mut(&20)
        .expect("actor")
        .flags = THING_AF_PICKUP;
    assert!(!runtime.discipline_object_target_allowed(
        5,
        20,
        crate::RuntimeThingKind::Actor,
        DISCIPLINE_TARGET_ENEMY,
        100.0,
    ));

    // The live/dead split is the internal DEAD bit, not raw HP.
    runtime
        .world_state
        .actors
        .get_mut(&20)
        .expect("actor")
        .flags = 0;
    runtime
        .world_state
        .actors
        .get_mut(&20)
        .expect("actor")
        .health_bits = 0.0f32.to_bits();
    assert!(runtime.discipline_object_target_allowed(
        5,
        20,
        crate::RuntimeThingKind::Actor,
        DISCIPLINE_TARGET_ENEMY,
        100.0,
    ));

    runtime
        .world_state
        .actors
        .get_mut(&20)
        .expect("actor")
        .flags = THING_AF_DEAD;
    assert!(!runtime.discipline_object_target_allowed(
        5,
        20,
        crate::RuntimeThingKind::Actor,
        DISCIPLINE_TARGET_DEAD,
        100.0,
    ));
    runtime
        .actor_corpse_target_until
        .insert(20, Instant::now() + Duration::from_secs(1));
    assert!(runtime.discipline_object_target_allowed(
        5,
        20,
        crate::RuntimeThingKind::Actor,
        DISCIPLINE_TARGET_DEAD,
        100.0,
    ));
    runtime
        .actor_corpse_target_until
        .insert(20, Instant::now() - Duration::from_secs(1));
    assert!(!runtime.discipline_object_target_allowed(
        5,
        20,
        crate::RuntimeThingKind::Actor,
        DISCIPLINE_TARGET_DEAD,
        100.0,
    ));

    // Dead player type 7 bypasses the ordinary-actor corpse-window test.
    runtime
        .world_state
        .actors
        .get_mut(&21)
        .expect("player actor")
        .flags = THING_AF_DEAD;
    assert!(runtime.discipline_object_target_allowed(
        5,
        21,
        crate::RuntimeThingKind::Player,
        DISCIPLINE_TARGET_DEAD,
        100.0,
    ));

    // Friendly corpses additionally require the FRIENDLY target bit.
    runtime
        .actor_ai_profiles
        .get_mut(&20)
        .expect("profile")
        .team = Some(1);
    runtime
        .actor_corpse_target_until
        .insert(20, Instant::now() + Duration::from_secs(1));
    assert!(!runtime.discipline_object_target_allowed(
        5,
        20,
        crate::RuntimeThingKind::Actor,
        DISCIPLINE_TARGET_DEAD,
        100.0,
    ));
    assert!(runtime.discipline_object_target_allowed(
        5,
        20,
        crate::RuntimeThingKind::Actor,
        DISCIPLINE_TARGET_DEAD | DISCIPLINE_TARGET_FRIENDLY,
        100.0,
    ));
}

#[test]
pub(crate) fn rollover_candidate_allows_selected_friendly_discipline_target() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 20), [10.0, 0.0, 0.0]);
    runtime.actor_ai_profiles.insert(
        5,
        ActorAiProfile {
            team: Some(7),
            ..test_actor_ai_profile()
        },
    );
    runtime.actor_ai_profiles.insert(
        20,
        ActorAiProfile {
            team: Some(7),
            ..test_actor_ai_profile()
        },
    );
    let empty = BTreeSet::new();

    assert!(!runtime.rollover_candidate_allowed(
        5,
        20,
        THING_TYPE_ACTOR,
        DISCIPLINE_TARGET_AREA,
        100.0,
        &empty,
        &empty,
    ));
    assert!(runtime.rollover_candidate_allowed(
        5,
        20,
        THING_TYPE_ACTOR,
        DISCIPLINE_TARGET_FRIENDLY,
        100.0,
        &empty,
        &empty,
    ));
}

#[test]
pub(crate) fn discipline_cast_method_descriptor_matches_target_overloads() {
    assert_eq!(discipline_cast_method_descriptor(0, None), "(II)I");
    assert_eq!(discipline_cast_method_descriptor(33, None), "(III)I");
    assert_eq!(
        discipline_cast_method_descriptor(0, Some([1, 2, 3])),
        "(IIFFF)I"
    );
    assert_eq!(
        discipline_cast_method_descriptor(33, Some([1, 2, 3])),
        "(IIFFF)I"
    );
}

#[test]
pub(crate) fn discipline_cancast_arguments_match_native_callback_signature() {
    let no_position = discipline_cancast_arguments(3, 22, 33, None);
    assert_eq!(
        no_position,
        [
            crate::codex::host::CodexHostValue::Int(3),
            crate::codex::host::CodexHostValue::Int(22),
            crate::codex::host::CodexHostValue::Int(33),
            crate::codex::host::CodexHostValue::FloatBits(0.0f32.to_bits()),
            crate::codex::host::CodexHostValue::FloatBits(0.0f32.to_bits()),
            crate::codex::host::CodexHostValue::FloatBits(0.0f32.to_bits()),
            crate::codex::host::CodexHostValue::Boolean(false),
        ]
    );
    let position = [10.0f32.to_bits(), 20.0f32.to_bits(), 30.0f32.to_bits()];
    let with_position = discipline_cancast_arguments(2, 44, 0, Some(position));
    assert_eq!(
        with_position,
        [
            crate::codex::host::CodexHostValue::Int(2),
            crate::codex::host::CodexHostValue::Int(44),
            crate::codex::host::CodexHostValue::Int(0),
            crate::codex::host::CodexHostValue::FloatBits(position[0]),
            crate::codex::host::CodexHostValue::FloatBits(position[1]),
            crate::codex::host::CodexHostValue::FloatBits(position[2]),
            crate::codex::host::CodexHostValue::Boolean(true),
        ]
    );
}

#[test]
pub(crate) fn actor_cast_world_command_becomes_one_shot_shell_update() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let update = runtime.render_update_for_world_command(
        0,
        &crate::RuntimeWorldCommand::ActorActionCast {
            actor_guid: 22,
            target_guid: 33,
            source_item_guid: 0,
            discipline_name: Some(100),
            level: 3,
            flags: 0x4028,
            cast_motion_mode: 147,
            max_distance_bits: 1000.0f32.to_bits(),
            resource_stat: 6,
            resource_cost_bits: 20.0f32.to_bits(),
            resource_sufficient: Some(true),
            recast_time_ms: 800,
        },
    );
    assert_eq!(
        update,
        Some(ScriptRenderUpdate::ActorCast {
            source_session_index: 0,
            actor_guid: 22,
            target_guid: 33,
            source_item_guid: 0,
            target_position_bits: None,
            discipline_name: Some(100),
            level: 3,
            flags: 0x4028,
            motion_mode: 147,
            max_distance_bits: 1000.0f32.to_bits(),
            resource_stat: 6,
            resource_cost_bits: 20.0f32.to_bits(),
            resource_sufficient: Some(true),
            recast_time_ms: 800,
        })
    );
}

#[test]
pub(crate) fn actor_cast_pos_world_command_becomes_one_shot_shell_update() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let position = [10.0f32.to_bits(), 20.0f32.to_bits(), 30.0f32.to_bits()];
    let update = runtime.render_update_for_world_command(
        0,
        &crate::RuntimeWorldCommand::ActorActionCastPos {
            actor_guid: 22,
            position_array: Some(77),
            position_bits: Some(position),
            discipline_name: Some(100),
            level: 2,
            flags: 0x02,
            cast_motion_mode: 146,
            max_distance_bits: 1000.0f32.to_bits(),
            resource_stat: 6,
            resource_cost_bits: 10.0f32.to_bits(),
            resource_sufficient: Some(true),
            recast_time_ms: 900,
        },
    );
    assert_eq!(
        update,
        Some(ScriptRenderUpdate::ActorCast {
            source_session_index: 0,
            actor_guid: 22,
            target_guid: 0,
            source_item_guid: 0,
            target_position_bits: Some(position),
            discipline_name: Some(100),
            level: 2,
            flags: 0x02,
            motion_mode: 146,
            max_distance_bits: 1000.0f32.to_bits(),
            resource_stat: 6,
            resource_cost_bits: 10.0f32.to_bits(),
            resource_sufficient: Some(true),
            recast_time_ms: 900,
        })
    );
}

#[test]
pub(crate) fn hostile_discipline_event_matches_enemysearch_low_health_branches() {
    let build_runtime = |health: f32| {
        let mut world_state = crate::RuntimeWorldState::default();
        world_state.seed_actor_health_profile_bits(5, health.to_bits(), 100.0f32.to_bits());
        world_state.seed_actor_health_profile_bits(7, 100.0f32.to_bits(), 100.0f32.to_bits());
        world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_ENEMYSEARCH));
        let mut runtime = GameRuntime::from_world_state(world_state);
        let mut profile = test_actor_ai_profile();
        profile.initial_mode_raw = AI_MODE_RAW_ENEMYSEARCH;
        profile.low_health_percent = 0.15;
        runtime.actor_ai_profiles.insert(5, profile);
        runtime
    };

    let mut healthy = build_runtime(16.0);
    let healthy_effects = healthy.apply_hostile_discipline_event(5, 7);
    let healthy_actor = healthy.world_state.actor(5).expect("healthy target");
    assert_eq!(healthy_actor.target_guid, Some(7));
    assert_eq!(healthy_actor.ai_mode_raw, Some(AI_MODE_RAW_ENEMY));
    assert_eq!(healthy_effects.new_world_commands, 2);

    let mut low = build_runtime(15.0);
    low.npc_chase_locomotion.insert(5);
    low.party_follow_locomotion.insert(5);
    low.actor_nav_paths.insert(
        5,
        ActorNavPath {
            target: [100.0, 0.0, 0.0],
            waypoints: vec![[50.0, 0.0, 0.0]],
            next_waypoint: 0,
        },
    );
    let low_effects = low.apply_hostile_discipline_event(5, 7);
    let low_actor = low.world_state.actor(5).expect("low-health target");
    assert_eq!(low_actor.target_guid, Some(7));
    assert_eq!(low_actor.ai_mode_raw, Some(AI_MODE_RAW_AFRAID));
    assert_eq!(low_effects.new_world_commands, 2);
    assert!(!low.npc_chase_locomotion.contains(&5));
    assert!(!low.party_follow_locomotion.contains(&5));
    assert!(!low.actor_nav_paths.contains_key(&5));

    let mut mind_blocked = build_runtime(15.0);
    mind_blocked
        .actor_ai_profiles
        .get_mut(&5)
        .expect("target profile")
        .mind_flags |= 1;
    let mind_effects = mind_blocked.apply_hostile_discipline_event(5, 7);
    let mind_actor = mind_blocked
        .world_state
        .actor(5)
        .expect("mind-blocked target");
    assert_eq!(mind_actor.target_guid, None);
    assert_eq!(mind_actor.ai_mode_raw, Some(AI_MODE_RAW_ENEMYSEARCH));
    assert_eq!(mind_effects.new_world_commands, 0);

    let mut lock_blocked = build_runtime(15.0);
    lock_blocked
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorSetAiModeLocked {
            actor_guid: 5,
            old_state: false,
            new_state: true,
        });
    let lock_effects = lock_blocked.apply_hostile_discipline_event(5, 7);
    let lock_actor = lock_blocked
        .world_state
        .actor(5)
        .expect("mode-locked target");
    assert_eq!(lock_actor.target_guid, None);
    assert_eq!(lock_actor.ai_mode_raw, Some(AI_MODE_RAW_ENEMYSEARCH));
    assert_eq!(lock_effects.new_world_commands, 0);
}

#[test]
pub(crate) fn hostile_discipline_party_target_sets_current_player_target_only() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7, 9] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 7 });
    let mut runtime = GameRuntime::from_world_state(world_state);

    let effects = runtime.apply_hostile_discipline_party_target(7, 5);
    assert_eq!(
        runtime
            .world_state
            .actor(7)
            .and_then(|actor| actor.target_guid),
        Some(5)
    );
    assert_eq!(effects.new_world_commands, 1);

    let ignored = runtime.apply_hostile_discipline_party_target(9, 5);
    assert_eq!(
        runtime
            .world_state
            .actor(9)
            .and_then(|actor| actor.target_guid),
        None
    );
    assert_eq!(ignored.new_world_commands, 0);
}

#[test]
pub(crate) fn discipline_ai_alert_event_matches_base_mode_and_search_style_reactions() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 7, 8] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 7 });
    world_state.seed_actor_ai_mode(7, Some(AI_MODE_RAW_PARTY));
    world_state.seed_actor_ai_mode(8, Some(AI_MODE_RAW_PEDWANDER));
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    let mut search_reactor = test_actor_ai_profile();
    search_reactor.behavior_class = 0;
    // AiClass SearchStyle drives this. Keep BehaviorClass deliberately
    // non-1 so this test rejects the old field interpretation.
    search_reactor.search_style = 1;
    search_reactor.initial_mode_raw = AI_MODE_RAW_DONOTHING;
    runtime.actor_ai_profiles.insert(6, search_reactor);
    let mut pedwander = test_actor_ai_profile();
    pedwander.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    pedwander.search_style = 0;
    runtime.actor_ai_profiles.insert(8, pedwander);
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 6), [1000.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [500.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 8), [750.0, 0.0, 0.0]);

    let effects = runtime.apply_discipline_ai_alert_event(5);

    let search_reactor = runtime.world_state.actor(6).expect("search reactor");
    assert_eq!(search_reactor.target_guid, Some(5));
    assert_eq!(search_reactor.ai_mode_raw, Some(AI_MODE_RAW_ENEMY));
    let party = runtime.world_state.actor(7).expect("party actor");
    assert_eq!(party.target_guid, None);
    assert_eq!(party.ai_mode_raw, Some(AI_MODE_RAW_PARTY));
    let pedwander = runtime.world_state.actor(8).expect("pedwander actor");
    assert_eq!(pedwander.target_guid, Some(5));
    assert_eq!(pedwander.ai_mode_raw, Some(AI_MODE_RAW_AFRAID));
    assert_eq!(effects.new_world_commands, 4);
}

#[test]
pub(crate) fn native_hostile_event_runs_final_source_ai_alert_broadcast() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7, 8, 9] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_DONOTHING));
    world_state.seed_actor_ai_mode(7, Some(AI_MODE_RAW_ENEMY));
    world_state.seed_actor_ai_mode(8, Some(AI_MODE_RAW_PEDWANDER));
    world_state.seed_actor_ai_mode(9, Some(AI_MODE_RAW_PEDWANDER));

    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut event_target = test_actor_ai_profile();
    event_target.search_style = 0;
    event_target.initial_mode_raw = AI_MODE_RAW_DONOTHING;
    runtime.actor_ai_profiles.insert(5, event_target);
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
    let mut reacts = test_actor_ai_profile();
    reacts.behavior_class = 0;
    reacts.search_style = 1;
    reacts.initial_mode_raw = AI_MODE_RAW_DONOTHING;
    runtime.actor_ai_profiles.insert(8, reacts);
    let mut ignores = test_actor_ai_profile();
    ignores.behavior_class = 1;
    ignores.search_style = 0;
    ignores.initial_mode_raw = AI_MODE_RAW_DONOTHING;
    runtime.actor_ai_profiles.insert(9, ignores);
    runtime.thing_game_types.insert(5, THING_TYPE_ACTOR);
    runtime.thing_game_types.insert(7, THING_TYPE_ACTOR);
    runtime.thing_game_types.insert(8, THING_TYPE_ACTOR);
    runtime.thing_game_types.insert(9, THING_TYPE_ACTOR);
    runtime.render_positions.insert((0, 5), [100.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 8), [500.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 9), [600.0, 0.0, 0.0]);

    let effects = runtime.apply_ai_hostile_event(5, 7);

    // DONOTHING has no local event-3 reaction, so these two commands come
    // solely from the source's final event-0x0E radius broadcast.
    assert_eq!(effects.new_world_commands, 2);
    let reacts = runtime
        .world_state
        .actor(8)
        .expect("search-style recipient");
    assert_eq!(reacts.target_guid, Some(7));
    assert_eq!(reacts.ai_mode_raw, Some(AI_MODE_RAW_ENEMY));
    let ignores = runtime
        .world_state
        .actor(9)
        .expect("non-search-style recipient");
    assert_eq!(ignores.target_guid, None);
    assert_eq!(ignores.ai_mode_raw, Some(AI_MODE_RAW_PEDWANDER));
}

#[test]
pub(crate) fn pet_low_resource_without_type_one_discipline_keeps_follow_update_due() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 7,
        spawned_guid: 5,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_PET));
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.low_blood_percent = 1.0;
    runtime.actor_ai_profiles.insert(5, profile);
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [400.0, 0.0, 0.0]);

    let requests = runtime.advance_pet_self_preservation(Instant::now(), &BTreeSet::new());
    assert!(requests.is_empty());
    assert!(!runtime.actor_next_pet_at.contains_key(&5));

    runtime.advance_pet_locomotion(1.0 / 60.0, None);
    assert_eq!(
        runtime.actor_pet_destinations.get(&5),
        Some(&[270.0, 0.0, 0.0])
    );
    assert!(runtime.actor_next_pet_at.contains_key(&5));
}

#[test]
pub(crate) fn failed_pet_support_discipline_falls_through_to_same_tick_follow() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_health_profile_bits(7, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_ai_mode(7, Some(AI_MODE_RAW_PET));
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut profile = test_actor_ai_profile();
    profile.initial_mode_raw = AI_MODE_RAW_PET;
    runtime.actor_ai_profiles.insert(7, profile);
    let now = Instant::now();
    runtime
        .actor_next_pet_at
        .insert(7, now + Duration::from_millis(1000));

    runtime.mark_pet_support_discipline_failed(7, now);

    assert_eq!(runtime.actor_next_pet_at.get(&7), Some(&now));
}
