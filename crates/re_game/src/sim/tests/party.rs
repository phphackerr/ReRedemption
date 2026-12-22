//! Tests: party members, current player and formation.

use super::*;

#[test]
pub(crate) fn persistent_player_rpg_state_overrides_new_scene_defaults_only_for_present_players() {
    let mut old_world = crate::RuntimeWorldState::default();
    old_world.seed_thing_kind(7, crate::RuntimeThingKind::Player);
    old_world.seed_actor_base_stat_bits(7, 4, 55.0f32.to_bits());
    old_world.seed_actor_stat_bits(7, 4, 60.0f32.to_bits());
    {
        let player = old_world.players.get_mut(&7).expect("old player");
        player.unspent_experience = 1_234;
        player.total_experience_awarded = 5_678;
    }
    let old_runtime = GameRuntime::from_world_state(old_world);
    let mut persistent = PersistentRpgState::default();
    persistent.capture_from_runtime(&old_runtime);

    let mut new_world = crate::RuntimeWorldState::default();
    new_world.seed_thing_kind(7, crate::RuntimeThingKind::Player);
    new_world.seed_actor_base_stat_bits(7, 4, 20.0f32.to_bits());
    new_world.seed_actor_stat_bits(7, 4, 30.0f32.to_bits());
    new_world.seed_thing_kind(8, crate::RuntimeThingKind::Player);
    new_world.seed_actor_base_stat_bits(8, 4, 10.0f32.to_bits());

    let types = BTreeMap::from([(7, THING_TYPE_PLAYER), (8, THING_TYPE_ACTOR)]);
    persistent.seed_world_for_present_players(&mut new_world, &types);

    let player_actor = new_world.actor(7).expect("new player actor");
    assert_eq!(
        player_actor.base_stat_bits.get(&4),
        Some(&55.0f32.to_bits())
    );
    assert_eq!(player_actor.stat_bits.get(&4), Some(&60.0f32.to_bits()));
    let player = new_world.players.get(&7).expect("new player");
    assert_eq!(player.unspent_experience, 1_234);
    assert_eq!(player.total_experience_awarded, 5_678);

    let absent = new_world.actor(8).expect("non-present persistent player");
    assert_eq!(absent.base_stat_bits.get(&4), Some(&10.0f32.to_bits()));
}

/// A scene whose script gives player 7 each of `models` in turn, after `persistent`.
pub(crate) fn scene_that_sets_player_models(
    persistent: &PersistentRpgState,
    models: &[&str],
) -> GameRuntime {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(7, crate::RuntimeThingKind::Player);
    let mut script_runtime = crate::codex::host::test_script_runtime(Vec::new());
    let host = script_runtime.host_mut();
    for &model in models {
        let handle = host.intern_host_string(model);
        host.thing_set_model(&[
            crate::CodexHostValue::Object(7),
            crate::CodexHostValue::Object(handle),
        ]);
    }
    world.apply_commands(host.world_commands());
    let scene_runtime =
        crate::CodexSceneRuntime::instantiate(Default::default(), &mut script_runtime);
    let mut runtime = GameRuntime::from_world_state(world);
    runtime.sessions.push(ScriptSession {
        scene_path: String::new(),
        thing_index_offset: 0,
        thing_guids: Default::default(),
        player_visual_guid: None,
        alternate_starts: Vec::new(),
        session: crate::CodexSceneSession {
            script_runtime,
            scene_runtime,
        },
        frame_positions: BTreeMap::new(),
        frame_aux_vectors: BTreeMap::new(),
        interactables: Vec::new(),
        capturable_regions: Vec::new(),
        applied_world_command_count: 0,
        applied_conversation_event_count: 0,
        applied_conversation_feedback_count: 0,
        applied_buy_sell_event_count: 0,
        applied_text_event_count: 0,
        applied_console_print_event_count: 0,
        last_timer_tick: Instant::now(),
    });
    runtime.carried_looks = persistent.carried_looks();
    runtime
}

#[test]
pub(crate) fn a_look_scripts_gave_a_player_holds_until_they_change_it() {
    let mut persistent = PersistentRpgState::default();
    let mut look_after = |models: &[&str]| {
        let runtime = scene_that_sets_player_models(&persistent, models);
        persistent.capture_from_runtime(&runtime);
        persistent.players[&7].look.model_name.clone()
    };
    assert_eq!(look_after(&[]), None);
    assert_eq!(
        look_after(&["christof.nod", "christof_wounded.nod"]).as_deref(),
        Some("christof_wounded.nod")
    );
    assert_eq!(look_after(&[]).as_deref(), Some("christof_wounded.nod"));
    assert_eq!(
        look_after(&["christof_human.nod"]).as_deref(),
        Some("christof_human.nod")
    );
}

#[test]
pub(crate) fn a_look_a_campaign_was_saved_with_holds_until_scripts_change_it() {
    let saved = PersistentPlayerLook {
        model_name: Some("christof_human.nod".to_owned()),
        head_model_name: None,
        foley_name: Some("christof_human.nag".to_owned()),
    };
    let persistent = PersistentRpgState {
        saved_looks: [(7, saved.clone())].into(),
        ..Default::default()
    };
    let runtime = scene_that_sets_player_models(&persistent, &[]);
    assert_eq!(runtime.thing_look(7), saved);
    let runtime = scene_that_sets_player_models(&persistent, &["christof.nod"]);
    let look = runtime.thing_look(7);
    assert_eq!(look.model_name.as_deref(), Some("christof.nod"));
    assert_eq!(look.foley_name, saved.foley_name);
}

#[test]
pub(crate) fn a_players_money_goes_with_them_instead_of_their_starting_cash() {
    let mut old_runtime = scene_that_sets_player_models(&PersistentRpgState::default(), &[]);
    old_runtime.sessions[0]
        .session
        .script_runtime
        .host_mut()
        .seed_actor_gold(7, 120);
    let mut persistent = PersistentRpgState::default();
    persistent.capture_from_runtime(&old_runtime);
    assert_eq!(persistent.players[&7].gold, 120);

    let types = BTreeMap::from([(7, THING_TYPE_PLAYER)]);
    let mut host = crate::RuntimeCodexHost::default();
    // The cash the player's profile starts them with, given again as the scene makes them.
    host.seed_actor_gold(7, 50);
    persistent.seed_host_for_present_players(&mut host, &types);
    assert_eq!(host.actor_gold(7), 120);
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(7, crate::RuntimeThingKind::Player);
    persistent.seed_world_for_present_players(&mut world, &types);
    assert_eq!(world.actor(7).map(|actor| actor.gold), Some(120));
}

#[test]
pub(crate) fn a_carried_item_keeps_its_cell_and_one_in_hand_has_none() {
    let mut runtime = scene_that_sets_player_models(&PersistentRpgState::default(), &[]);
    for item_guid in [30, 31] {
        runtime
            .world_state
            .seed_thing_kind(item_guid, crate::RuntimeThingKind::Item);
    }
    let host = runtime.sessions[0].session.script_runtime.host_mut();
    for (item_guid, template) in [(30, "bloodvial"), (31, "torch")] {
        let handle = host.intern_host_string(template);
        host.seed_thing_template_name(item_guid, Some(handle));
        runtime
            .world_state
            .seed_thing_template_name(item_guid, Some(handle));
    }
    host.seed_actor_inventory_item_placement(
        7,
        30,
        crate::RuntimeInventoryPlacement {
            slot_code: 0x400,
            grid_x: Some(3),
            grid_y: Some(2),
        },
    );
    let actor = runtime.world_state.actor_mut(7).expect("player");
    actor.inventory = vec![30];
    actor.held_item_guid = Some(31);
    runtime.world_state.item_flags.insert(30, 0x80);

    let carried = runtime.carried_items(7);
    assert_eq!(
        carried,
        vec![
            CarriedItem {
                guid: 30,
                template_name: "bloodvial".to_owned(),
                flags: 0x80,
                charges: 0,
                slot_code: 0x400,
                grid_cell: Some([3, 2]),
            },
            CarriedItem {
                guid: 31,
                template_name: "torch".to_owned(),
                flags: 0,
                charges: 0,
                slot_code: 0x400,
                grid_cell: None,
            },
        ]
    );
}

#[test]
pub(crate) fn console_switches_turned_on_before_a_scene_hold_in_it() {
    let mut old_runtime = scene_that_sets_player_models(&PersistentRpgState::default(), &[]);
    old_runtime
        .console_gameplay("freecasting", &[])
        .expect("freecasting");
    let mut runtime = scene_that_sets_player_models(&PersistentRpgState::default(), &[]);
    runtime.keep_console_switches(old_runtime.console_switches());
    assert!(runtime.console_switches.contains("freecasting"));
    assert!(
        runtime.sessions[0]
            .session
            .script_runtime
            .host()
            .free_casting
    );
}

#[test]
pub(crate) fn created_chronicle_player_is_current_before_scene_callbacks() {
    let plan = re_scene::PlayerTemplateRuntimePlan {
        actor_guid: PLAYER_VISUAL_THING_GUID,
        template_name: "player".to_owned(),
        profile_name: Some("ChristophDa".to_owned()),
        thing_type: Some(THING_TYPE_PLAYER),
        actor_flags: 0x20,
        ..re_scene::PlayerTemplateRuntimePlan::default()
    };
    let player_guid = i32::try_from(PLAYER_VISUAL_THING_GUID).expect("player guid");

    let mut host = crate::RuntimeCodexHost::default();
    assert_eq!(
        seed_created_player_host(&mut host, &plan),
        Some(player_guid)
    );
    assert_eq!(host.current_player_guid(), player_guid);

    let mut world = crate::RuntimeWorldState::default();
    assert_eq!(
        seed_created_player_world(&mut world, &plan),
        Some(player_guid)
    );
    assert_eq!(world.sequence.current_player_guid, Some(player_guid));
    assert_eq!(world.party_player_guids, vec![player_guid]);
    let actor = world.actor(player_guid).expect("synthetic player actor");
    assert_eq!(actor.flags, 0x20 | THING_AF_INPARTY);
    assert_ne!(actor.flags2 & THING_AF2_PARTY_ACTIVE, 0);
}

#[test]
pub(crate) fn teleporter_arrival_restores_endpoint_and_moves_party_near_it() {
    let mut world = crate::RuntimeWorldState::default();
    for guid in [10, 11] {
        world.seed_thing_kind(guid, crate::RuntimeThingKind::Player);
        world.seed_thing_collision_profile(
            guid,
            THING_COLLIDE_CYL,
            2.0f32.to_bits(),
            8.0f32.to_bits(),
        );
    }
    world.party_player_guids = vec![10, 11];
    let mut runtime = GameRuntime::from_world_state(world);
    runtime
        .world_state
        .things
        .get_mut(&10)
        .unwrap()
        .position_bits = Some([100.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()]);
    runtime
        .world_state
        .things
        .get_mut(&11)
        .unwrap()
        .position_bits = Some([120.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()]);

    let endpoint = PersistentTeleporterEndpoint {
        creator_guid: 22,
        paired_guid: 101,
        location: 1,
        destination_location: 7,
        direction: false,
        portal_entrance: 9,
        template_name: Some("havenPortal".to_owned()),
        position_bits: None,
        orientation_bits: None,
        collide_type: THING_COLLIDE_CYL,
        collide_radius_bits: 4.0f32.to_bits(),
        collide_height_bits: 16.0f32.to_bits(),
        expire_time: 0,
        flags: 0,
    };
    let target = TeleporterArrivalTarget {
        destination_guid: 100,
        position: [0.0, 0.0, 0.0],
        orientation: [0.0, 0.0, 0.0],
    };
    runtime.restore_persistent_teleporter_endpoint(&endpoint, target);
    let _ = runtime.teleport_party_near_endpoint(100, 10, None);

    let first = runtime.thing_position(10).expect("first party position");
    let second = runtime.thing_position(11).expect("second party position");
    assert!(first[1] > 6.0 && first[0].abs() < 0.001);
    assert_ne!(first, second);
    assert_eq!(
        runtime
            .world_state
            .thing(100)
            .map(|thing| thing.prop_linked_guid),
        Some(22)
    );
}

#[test]
pub(crate) fn runtime_target_player_check_matches_only_current_player_guid() {
    assert!(runtime_target_is_current_player(5, 5));
    assert!(!runtime_target_is_current_player(6, 5));
    assert!(!runtime_target_is_current_player(5, 0));
}

#[test]
pub(crate) fn current_player_guid_falls_back_to_runtime_party_player() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: 5 });
    let runtime = GameRuntime::from_world_state(world_state);

    assert_eq!(runtime.current_player_guid(), 5);
    assert_ne!(
        runtime.world_state.actor(5).expect("party actor").flags & THING_AF_INPARTY,
        0
    );
}

#[test]
pub(crate) fn runtime_party_membership_mirrors_actor_flag_on_add_and_remove() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());

    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: 5 });
    assert_ne!(
        world_state.actor(5).expect("party actor").flags & THING_AF_INPARTY,
        0
    );

    world_state
        .apply_command(&crate::RuntimeWorldCommand::PlayerRemoveFromParty { player_guid: 5 });
    assert_eq!(
        world_state.actor(5).expect("removed party actor").flags & THING_AF_INPARTY,
        0
    );
}

#[test]
pub(crate) fn status_party_toggle_changes_active_bit_without_changing_roster() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: 5 });
    let mut runtime = GameRuntime::from_world_state(world_state);

    assert_eq!(runtime.world_state.party_player_guids, vec![5]);
    assert_eq!(
        runtime.world_state.actor(5).expect("party actor").flags2 & THING_AF2_PARTY_ACTIVE,
        0
    );
    assert!(runtime.toggle_party_active(5));
    let actor = runtime.world_state.actor(5).expect("active party actor");
    assert_ne!(actor.flags2 & THING_AF2_PARTY_ACTIVE, 0);
    assert_ne!(actor.flags & THING_AF_INPARTY, 0);
    assert_eq!(runtime.world_state.party_player_guids, vec![5]);

    assert!(runtime.toggle_party_active(5));
    let actor = runtime.world_state.actor(5).expect("inactive party actor");
    assert_eq!(actor.flags2 & THING_AF2_PARTY_ACTIVE, 0);
    assert_ne!(actor.flags & THING_AF_INPARTY, 0);
    assert_eq!(runtime.world_state.party_player_guids, vec![5]);

    assert!(!runtime.toggle_party_active(99));
}

#[test]
pub(crate) fn status_party_modes_apply_to_roster_and_regroup_stops_party() {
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
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 5,
        target_guid: 99,
    });
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 6,
        target_guid: 99,
        attack_mode: 0,
        control_mod: 0,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);

    assert_eq!(runtime.current_player_party_mode(), Some(1));
    assert!(runtime.set_party_mode_all(0));
    assert_eq!(runtime.current_player_party_mode(), Some(0));
    assert_eq!(
        runtime
            .world_state
            .players
            .get(&6)
            .map(|player| player.party_mode),
        Some(0)
    );
    assert!(runtime.set_party_mode_all(2));
    assert_eq!(
        runtime
            .world_state
            .players
            .get(&5)
            .map(|player| player.party_mode),
        Some(2)
    );
    assert_eq!(
        runtime
            .world_state
            .players
            .get(&6)
            .map(|player| player.party_mode),
        Some(2)
    );
    assert!(!runtime.set_party_mode_all(9));

    assert!(runtime.set_party_mode_current(1));
    assert_eq!(
        runtime
            .world_state
            .players
            .get(&5)
            .map(|player| player.party_mode),
        Some(1)
    );
    assert_eq!(
        runtime
            .world_state
            .players
            .get(&6)
            .map(|player| player.party_mode),
        Some(2)
    );
    assert!(!runtime.set_party_mode_current(1));

    let affected = runtime.regroup_party(true);
    assert_eq!(affected, vec![5, 6]);
    for player_guid in [5, 6] {
        let actor = runtime.world_state.actor(player_guid).expect("party actor");
        assert_eq!(actor.target_guid, None);
        assert_eq!(actor.action_attack, None);
        assert!(!actor.stopped_action);
        assert_eq!(
            runtime.actor_action_permission(player_guid),
            ActorActionPermission::Allowed
        );
        assert_ne!(actor.flags2 & THING_AF2_PARTY_ACTIVE, 0);
    }

    let affected = runtime.regroup_party(false);
    assert_eq!(affected, vec![5, 6]);
    for player_guid in [5, 6] {
        let actor = runtime.world_state.actor(player_guid).expect("party actor");
        assert_eq!(actor.flags2 & THING_AF2_PARTY_ACTIVE, 0);
    }
}

#[test]
pub(crate) fn party_formation_slots_match_six_position_layout() {
    let actor = [300.0, 0.0, 12.0];
    let leader = [0.0, 0.0, 4.0];
    let expected = [
        [130.0, 0.0, 12.0],
        [91.92388, 91.92388, 12.0],
        [91.92388, -91.92388, 12.0],
        [80.0, 0.0, 12.0],
        [56.568542, 56.568542, 12.0],
        [56.568542, -56.568542, 12.0],
    ];
    for (slot, expected) in expected.into_iter().enumerate() {
        let actual = party_formation_destination(actor, leader, slot as u32, 1.0, 0.0, 0.0)
            .expect("formation destination");
        for axis in 0..3 {
            assert!((actual[axis] - expected[axis]).abs() < 0.001);
        }
    }
}

#[test]
pub(crate) fn party_formation_scale_matches_member_modes() {
    assert_eq!(party_formation_scale(0), 2.5);
    assert_eq!(party_formation_scale(1), 1.0);
    assert_eq!(party_formation_scale(2), 0.8);
    assert_eq!(party_formation_scale(99), 1.0);
}

#[test]
pub(crate) fn party_formation_stop_uses_collision_clearance() {
    let actor = [220.0, 0.0, 0.0];
    let leader = [0.0, 0.0, 0.0];
    assert!(party_formation_destination(actor, leader, 0, 1.0, 20.0, 20.0).is_none());
    assert!(party_formation_destination(actor, leader, 0, 1.0, 0.0, 0.0).is_some());

    let vertically_separated = [100.0, 0.0, 200.0];
    assert!(party_formation_destination(vertically_separated, leader, 0, 1.0, 0.0, 0.0,).is_some());
}

#[test]
pub(crate) fn follow_formation_retries_next_slot_when_first_shape_is_blocked() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    let runtime = GameRuntime::from_world_state(world_state);
    let collision = crate::WorldCollisionMesh::from_indexed_vertices(
        &[
            [130.0, -30.0, 0.0],
            [130.0, 30.0, 0.0],
            [130.0, 30.0, 100.0],
        ],
        &[0, 1, 2],
    );

    let destination = runtime
        .follow_formation_destination(
            5,
            [600.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            0,
            1.0,
            0.0,
            0.0,
            Some(&collision),
        )
        .expect("fallback formation slot");

    assert!((destination[0] - 91.92388).abs() < 0.01);
    assert!((destination[1] - 91.92388).abs() < 0.01);
}

#[test]
pub(crate) fn party_actor_follows_current_player_on_eight_hundred_ms_cadence() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_PARTY));
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    for player_guid in [5, 6, 7] {
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid });
    }
    world_state
        .players
        .get_mut(&7)
        .expect("party player")
        .party_mode = 0;
    let mut runtime = GameRuntime::from_world_state(world_state);
    for actor_guid in [5, 6, 7] {
        let mut profile = test_actor_ai_profile();
        profile.initial_mode_raw = AI_MODE_RAW_PARTY;
        runtime.actor_ai_profiles.insert(actor_guid, profile);
    }
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 6), [100.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [600.0, 0.0, 0.0]);

    let first = runtime.advance_party_follow_locomotion(5, 1.0 / 60.0, None);
    // The near one waits, the far one sets off.
    assert!(!first.render_updates.is_empty());
    assert!(!runtime.actor_party_follow_destinations.contains_key(&6));
    assert_eq!(runtime.actor_position(6), Some([100.0, 0.0, 0.0]));
    let destination = runtime
        .actor_party_follow_destinations
        .get(&7)
        .copied()
        .expect("party formation destination");
    assert!((destination[0] - 229.8097).abs() < 0.001);
    assert!((destination[1] - 229.8097).abs() < 0.001);
    let deadline = *runtime
        .actor_next_party_follow_at
        .get(&7)
        .expect("party follow deadline");

    runtime.render_positions.insert((0, 5), [50.0, 0.0, 0.0]);
    runtime.advance_party_follow_locomotion(5, 1.0 / 60.0, None);
    assert_eq!(
        runtime.actor_party_follow_destinations.get(&7),
        Some(&destination)
    );
    assert_eq!(runtime.actor_next_party_follow_at.get(&7), Some(&deadline));
}

#[test]
pub(crate) fn party_walker_collision_event_forces_next_update_and_saves_sender_once() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_PARTY));
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty {
            player_guid: actor_guid,
        });
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let now = Instant::now();

    assert!(runtime.apply_party_walker_collision_event(7, 6, now));
    assert_eq!(runtime.actor_party_avoid_guid.get(&7), Some(&6));
    let deadline = *runtime
        .actor_next_party_follow_at
        .get(&7)
        .expect("forced party update");
    assert!(deadline >= now + Duration::from_millis(1));
    assert!(deadline < now + Duration::from_millis(10));
}

#[test]
pub(crate) fn party_collision_escape_consumes_sender_and_uses_eighty_unit_first_step() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_PARTY));
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty {
            player_guid: actor_guid,
        });
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    let mut runtime = GameRuntime::from_world_state(world_state);
    for actor_guid in [5, 6, 7] {
        let mut profile = test_actor_ai_profile();
        profile.initial_mode_raw = AI_MODE_RAW_PARTY;
        runtime.actor_ai_profiles.insert(actor_guid, profile);
    }
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 6), [190.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [200.0, 0.0, 0.0]);
    let event_time = Instant::now() - Duration::from_millis(10);
    assert!(runtime.apply_party_walker_collision_event(7, 6, event_time));
    let before = Instant::now();

    runtime.advance_party_follow_locomotion(5, 1.0 / 60.0, None);

    assert_eq!(
        runtime.actor_party_follow_destinations.get(&7),
        Some(&[280.0, 0.0, 0.0])
    );
    assert!(!runtime.actor_party_avoid_guid.contains_key(&7));
    let deadline = *runtime
        .actor_next_party_follow_at
        .get(&7)
        .expect("escape retry deadline");
    assert!(deadline >= before + Duration::from_millis(450));
    assert!(deadline < before + Duration::from_millis(600));
}

#[test]
pub(crate) fn player_set_head_model_becomes_ordered_head_replace_update() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    assert_eq!(
        runtime.render_update_for_world_command(
            4,
            &crate::RuntimeWorldCommand::PlayerSetHeadModel {
                player_guid: 22,
                head_model_name: Some(81),
            },
        ),
        Some(ScriptRenderUpdate::PlayerHeadModelSet {
            source_session_index: 4,
            player_guid: 22,
            model_name: Some(81),
        })
    );
}

#[test]
pub(crate) fn party_assist_targets_match_mode_and_distance_filters() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 7, 8, 9, 10, 11] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    for party_guid in [6, 8, 9, 10, 11] {
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty {
            player_guid: party_guid,
        });
        world_state.seed_actor_ai_mode(party_guid, Some(AI_MODE_RAW_PARTY));
    }
    world_state
        .players
        .get_mut(&6)
        .expect("event actor")
        .party_mode = 2;
    world_state
        .players
        .get_mut(&9)
        .expect("defensive actor")
        .party_mode = 2;
    world_state.seed_actor_ai_mode(11, Some(AI_MODE_RAW_PEDFLY));

    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 6), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 8), [100.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 9), [100.0, 20.0, 0.0]);
    runtime.render_positions.insert((0, 10), [1300.0, 0.0, 0.0]);
    runtime
        .render_positions
        .insert((0, 11), [100.0, -20.0, 0.0]);

    let mut effects = ScriptEffects::default();
    runtime.set_party_attack_targets(6, 7, MOTION_SWORDSLASH, &mut effects);

    for actor_guid in [6, 8] {
        assert_eq!(
            runtime
                .world_state
                .actor(actor_guid)
                .and_then(|actor| actor.action_attack)
                .map(|attack| attack.target_guid),
            Some(7)
        );
    }
    for actor_guid in [9, 10, 11] {
        assert_eq!(
            runtime
                .world_state
                .actor(actor_guid)
                .and_then(|actor| actor.action_attack),
            None
        );
    }
}

#[test]
pub(crate) fn party_assist_rejects_only_party_flagged_player_targets() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    // Materialize player state for 7 without making it a party member.
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 7 });
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    for party_guid in [5, 6] {
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty {
            player_guid: party_guid,
        });
        world_state.seed_actor_ai_mode(party_guid, Some(AI_MODE_RAW_PARTY));
    }

    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 6), [100.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [200.0, 0.0, 0.0]);
    let mut effects = ScriptEffects::default();

    runtime.set_party_attack_targets(6, 7, MOTION_SWORDSLASH, &mut effects);
    assert_eq!(
        runtime
            .world_state
            .actor(6)
            .and_then(|actor| actor.action_attack)
            .map(|attack| attack.target_guid),
        Some(7)
    );

    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
            actor_guid: 6,
            target_guid: 0,
        });
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: 7 });
    runtime.set_party_attack_targets(6, 7, MOTION_SWORDSLASH, &mut effects);
    assert_eq!(
        runtime
            .world_state
            .actor(6)
            .and_then(|actor| actor.action_attack),
        None
    );
}

#[test]
pub(crate) fn commanded_party_attack_retargets_members_already_fighting() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 7, 8] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    for party_guid in [5, 6] {
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty {
            player_guid: party_guid,
        });
        world_state.seed_actor_ai_mode(party_guid, Some(AI_MODE_RAW_PARTY));
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 6,
        target_guid: 8,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 6), [100.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [200.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 8), [100.0, 100.0, 0.0]);
    let member_attack = |runtime: &GameRuntime| {
        runtime
            .world_state
            .actor(6)
            .and_then(|actor| actor.action_attack)
            .map(|attack| attack.target_guid)
    };

    let mut effects = ScriptEffects::default();
    runtime.set_party_attack_targets(5, 7, MOTION_SWORDSLASH, &mut effects);
    assert_eq!(member_attack(&runtime), None);

    runtime.set_party_attack_targets_with(5, 7, MOTION_SWORDSLASH, true, &mut effects);
    assert_eq!(member_attack(&runtime), Some(7));
}

#[test]
pub(crate) fn recalling_the_party_stops_only_members_travelling_with_the_leader() {
    let mut world_state = crate::RuntimeWorldState::default();
    for player_guid in [5, 6, 10] {
        world_state.seed_actor_health_profile_bits(
            player_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid });
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    for actor_guid in [5, 6] {
        world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetFlags {
            actor_guid,
            old_flags: 0,
            new_flags: THING_AF2_PARTY_ACTIVE,
            changed_flags: THING_AF2_PARTY_ACTIVE,
            flags2: true,
        });
    }
    for actor_guid in [5, 6, 10] {
        world_state.apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
            actor_guid,
            target_guid: 99,
            attack_mode: 0,
            control_mod: 0,
        });
    }
    let mut runtime = GameRuntime::from_world_state(world_state);

    assert_eq!(runtime.recall_active_party(), vec![6]);
    let attack = |guid| {
        runtime
            .world_state
            .actor(guid)
            .and_then(|actor| actor.action_attack)
            .map(|attack| attack.target_guid)
    };
    assert_eq!(attack(6), None);
    assert_eq!(attack(5), Some(99));
    assert_eq!(attack(10), Some(99));
}

#[test]
pub(crate) fn a_created_player_carries_its_own_stats_into_the_scene() {
    let plan = re_scene::PlayerTemplateRuntimePlan {
        actor_guid: PLAYER_VISUAL_THING_GUID,
        template_name: "christof".to_owned(),
        thing_type: Some(THING_TYPE_PLAYER),
        health_bits: 100.0f32.to_bits(),
        max_health_bits: 100.0f32.to_bits(),
        base_stat_bits: vec![(1, 20.0f32.to_bits())],
        ..re_scene::PlayerTemplateRuntimePlan::default()
    };
    let player_guid = i32::try_from(PLAYER_VISUAL_THING_GUID).expect("player guid");
    let scene_actors = BTreeMap::from([(
        7,
        ActorHealthProfile {
            health_bits: 50.0f32.to_bits(),
            max_health_bits: 50.0f32.to_bits(),
            base_stat_bits: vec![(1, 15.0f32.to_bits())],
            soak_bits: [0; 10],
            archetype: None,
            actor_flags: None,
            experience: None,
        },
    )]);

    let profiles = actor_health_profiles_with_player(&scene_actors, Some(&plan));

    let mut host = crate::RuntimeCodexHost::default();
    for (&actor_guid, profile) in &profiles {
        for &(stat, bits) in &profile.base_stat_bits {
            host.seed_actor_base_stat_bits(actor_guid, stat, bits);
        }
    }
    assert_eq!(
        host.actor_stat_bits_if_known(player_guid, 1),
        Some(20.0f32.to_bits())
    );
    assert_eq!(host.actor_stat_bits_if_known(7, 1), Some(15.0f32.to_bits()));
}

#[test]
pub(crate) fn killing_an_actor_earns_its_experience_for_the_living_party() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(7, crate::RuntimeThingKind::Player);
    world.seed_thing_kind(8, crate::RuntimeThingKind::Player);
    world.seed_thing_kind(9, crate::RuntimeThingKind::Player);
    world.seed_thing_kind(20, crate::RuntimeThingKind::Actor);
    world.seed_thing_kind(21, crate::RuntimeThingKind::Actor);
    world.seed_actor_experience(20, 20);
    world.party_player_guids = vec![7, 8, 9];
    world.seed_actor_start_flags(9, THING_AF_DEAD);
    let mut runtime = GameRuntime::from_world_state(world);

    runtime.award_kill_experience(20, 7);
    let earned = |runtime: &GameRuntime, guid: i32| {
        let player = runtime.world_state.players.get(&guid).expect("player");
        (player.unspent_experience, player.total_experience_awarded)
    };
    assert_eq!(earned(&runtime, 7), (20, 20));
    assert_eq!(earned(&runtime, 8), (20, 20));
    assert_eq!(earned(&runtime, 9), (0, 0));

    // An actor whose template names no experience is worth the default.
    runtime.award_kill_experience(21, 8);
    assert_eq!(earned(&runtime, 7).1, 20 + ACTOR_DEFAULT_EXPERIENCE);

    // Nobody earns anything for a kill no player made.
    runtime.award_kill_experience(20, 21);
    assert_eq!(earned(&runtime, 7).1, 20 + ACTOR_DEFAULT_EXPERIENCE);
}

#[test]
pub(crate) fn a_wound_is_kept_once_until_its_actor_is_dead() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let bits = f32::to_bits;
    runtime.note_actor_hurt(20, bits(30.0), bits(20.0), 10.0, 1, 0);
    runtime.note_actor_hurt(20, bits(20.0), bits(20.0), 0.0, 1, 0);
    runtime.note_actor_hurt(20, bits(20.0), bits(0.0), 25.0, 4, 0);
    runtime.note_actor_hurt(20, bits(0.0), bits(0.0), 25.0, 4, 0);
    assert_eq!(
        runtime.take_actor_hurts(),
        vec![
            ActorHurt {
                actor_guid: 20,
                damage: 10.0,
                damage_type: 1,
                killed: false,
                attacker_guid: 0,
                by: HurtBy::Other,
            },
            ActorHurt {
                actor_guid: 20,
                damage: 25.0,
                damage_type: 4,
                killed: true,
                attacker_guid: 0,
                by: HurtBy::Other,
            },
        ]
    );
    assert!(runtime.take_actor_hurts().is_empty());
}

#[test]
pub(crate) fn how_likely_a_wound_makes_an_actor_flinch_has_bounds() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(20, crate::RuntimeThingKind::Actor);
    world.seed_thing_kind(21, crate::RuntimeThingKind::Actor);
    world.seed_actor_start_flags(21, THING_AF_STAKED);
    let mut runtime = GameRuntime::from_world_state(world);
    let mut flinches = |guid: i32, damage: f32| {
        (0..2000)
            .filter(|_| runtime.roll_actor_flinch(guid, damage))
            .count()
    };
    let light = flinches(20, 0.1);
    let heavy = flinches(20, 100.0);
    assert!((40..200).contains(&light), "{light}");
    assert!((1800..1990).contains(&heavy), "{heavy}");
    // One with a stake in the heart does not stir.
    assert_eq!(flinches(21, 100.0), 0);
}

#[test]
pub(crate) fn the_living_lead_after_the_dead() {
    let mut world = crate::RuntimeWorldState::default();
    for guid in [5, 6, 7] {
        world.seed_actor_health_profile_bits(guid, 100.0f32.to_bits(), 100.0f32.to_bits());
        world.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: guid });
    }
    let mut runtime = GameRuntime::from_world_state(world);
    runtime.world_state.sequence.current_player_guid = Some(6);
    assert_eq!(runtime.next_living_party_member(), Some(7));
    let die = |runtime: &mut GameRuntime, guid: i32| {
        runtime.world_state.actors.get_mut(&guid).unwrap().flags |= THING_AF_DEAD;
    };
    die(&mut runtime, 6);
    die(&mut runtime, 7);
    assert_eq!(runtime.next_living_party_member(), Some(5));
    assert!(runtime.member_without_humanity().is_none());
    runtime.lay_party_dead();
    assert_eq!(runtime.next_living_party_member(), None);
}
