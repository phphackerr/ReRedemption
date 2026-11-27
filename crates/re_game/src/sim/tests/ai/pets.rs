//! Tests: pet AI.

use super::*;

#[test]
pub(crate) fn ai_hostile_event_party_and_owned_pet_route_through_party_assist() {
    let build_runtime = |event_mode: i32, pet_owner_in_party: bool| {
        let mut world_state = crate::RuntimeWorldState::default();
        for actor_guid in [5, 6, 7, 8] {
            world_state.seed_actor_health_profile_bits(
                actor_guid,
                100.0f32.to_bits(),
                100.0f32.to_bits(),
            );
        }
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
        for party_guid in [5, 8] {
            world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty {
                player_guid: party_guid,
            });
            world_state.seed_actor_ai_mode(party_guid, Some(AI_MODE_RAW_PARTY));
        }
        world_state.seed_actor_ai_mode(6, Some(event_mode));
        if event_mode == AI_MODE_RAW_PARTY {
            world_state
                .apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid: 6 });
        } else {
            world_state.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
                owner_guid: 5,
                spawned_guid: 6,
                template_name: None,
                near_distance_bits: None,
                near_flags: None,
            });
            if !pet_owner_in_party {
                world_state.apply_command(&crate::RuntimeWorldCommand::PlayerRemoveFromParty {
                    player_guid: 5,
                });
            }
        }

        let mut runtime = GameRuntime::from_world_state(world_state);
        runtime.actor_ai_profiles.insert(6, test_actor_ai_profile());
        runtime.actor_ai_profiles.insert(8, test_actor_ai_profile());
        runtime.thing_game_types.insert(5, THING_TYPE_PLAYER);
        runtime.thing_game_types.insert(6, THING_TYPE_ACTOR);
        runtime.thing_game_types.insert(7, THING_TYPE_ACTOR);
        runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
        runtime.render_positions.insert((0, 6), [100.0, 0.0, 0.0]);
        runtime.render_positions.insert((0, 7), [200.0, 0.0, 0.0]);
        runtime.render_positions.insert((0, 8), [150.0, 0.0, 0.0]);
        runtime
    };

    let mut party = build_runtime(AI_MODE_RAW_PARTY, true);
    let _ = party.apply_ai_hostile_event(6, 7);
    assert_eq!(
        party
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        Some(7)
    );
    assert_eq!(
        party
            .world_state
            .actor(8)
            .and_then(|actor| actor.action_attack)
            .map(|attack| attack.target_guid),
        Some(7)
    );

    let mut owned_pet = build_runtime(AI_MODE_RAW_PET, true);
    let _ = owned_pet.apply_ai_hostile_event(6, 7);
    assert_eq!(
        owned_pet
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        Some(7)
    );

    let mut unowned_party_pet = build_runtime(AI_MODE_RAW_PET, false);
    let blocked_effects = unowned_party_pet.apply_ai_hostile_event(6, 7);
    assert_eq!(blocked_effects.new_world_commands, 0);
    assert_eq!(
        unowned_party_pet
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        None
    );
}

#[test]
pub(crate) fn pet_actor_follows_spawn_owner_on_cadence() {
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
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [400.0, 0.0, 0.0]);

    let first = runtime.advance_pet_locomotion(1.0 / 60.0, None);
    assert!(first.render_updates.is_empty());
    let destination = runtime
        .actor_pet_destinations
        .get(&5)
        .copied()
        .expect("pet formation destination");
    assert!((destination[0] - 270.0).abs() < 0.01);
    let deadline = *runtime.actor_next_pet_at.get(&5).expect("pet deadline");

    runtime.render_positions.insert((0, 7), [600.0, 0.0, 0.0]);
    runtime.advance_pet_locomotion(1.0 / 60.0, None);
    assert_eq!(runtime.actor_pet_destinations.get(&5), Some(&destination));
    assert_eq!(runtime.actor_next_pet_at.get(&5), Some(&deadline));
}

#[test]
pub(crate) fn pet_link_effect_enters_pet_inherits_master_target_and_unlinks_to_base_mode() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_ENEMYSEARCH));
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 7,
        target_guid: 9,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.thing_game_types.insert(5, THING_TYPE_ACTOR);
    runtime.thing_game_types.insert(7, THING_TYPE_ACTOR);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
    let now = Instant::now();

    runtime.apply_pet_effect_started(5, 99, Some((0x1b, 0)), 7, now);

    assert_eq!(runtime.actor_pet_master_guids.get(&5), Some(&7));
    assert!(runtime.actor_pet_linked_flags.contains(&5));
    assert_eq!(runtime.actor_pet_master_slots.get(&7), Some(&[5, 0, 0, 0]));
    assert_eq!(
        runtime
            .actor_pet_effects
            .get(&99)
            .map(|state| (state.master_guid, state.pet_guid)),
        Some((7, 5))
    );
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_PET)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        Some(9)
    );
    assert_eq!(
        runtime.actor_next_pet_at.get(&5),
        Some(&(now + Duration::from_millis(100)))
    );

    let ended_at = now + Duration::from_secs(1);
    runtime.apply_pet_effect_ended(99, ended_at);
    assert!(!runtime.actor_pet_master_guids.contains_key(&5));
    assert!(!runtime.actor_pet_linked_flags.contains(&5));
    assert_eq!(runtime.actor_pet_master_slots.get(&7), Some(&[0, 0, 0, 0]));
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_ENEMYSEARCH)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.target_guid),
        None
    );
    assert_eq!(
        runtime.actor_next_search_at.get(&5),
        Some(&(ended_at + Duration::from_millis(100)))
    );
}

#[test]
pub(crate) fn pet_link_effect_enforces_four_slot_master_capacity() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 7, 8, 9, 10] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_ENEMYSEARCH));
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    for actor_guid in [5, 6, 7, 8, 9, 10] {
        runtime
            .thing_game_types
            .insert(actor_guid, THING_TYPE_ACTOR);
        runtime
            .actor_ai_profiles
            .insert(actor_guid, test_actor_ai_profile());
    }
    let now = Instant::now();
    for (effect_guid, pet_guid) in [(101, 5), (102, 6), (103, 8), (104, 9), (105, 10)] {
        runtime.apply_pet_effect_started(pet_guid, effect_guid, Some((0x1b, 0)), 7, now);
    }

    assert_eq!(runtime.actor_pet_master_slots.get(&7), Some(&[5, 6, 8, 9]));
    assert!(!runtime.actor_pet_effects.contains_key(&105));
    assert!(!runtime.actor_pet_master_guids.contains_key(&10));
    assert_eq!(
        runtime
            .world_state
            .actor(10)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_ENEMYSEARCH)
    );
}

#[test]
pub(crate) fn pet_master_destructor_unlinks_slots_without_consuming_effects() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 6, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_ENEMYSEARCH));
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    for actor_guid in [5, 6, 7] {
        runtime
            .thing_game_types
            .insert(actor_guid, THING_TYPE_ACTOR);
        runtime
            .actor_ai_profiles
            .insert(actor_guid, test_actor_ai_profile());
    }
    let now = Instant::now();
    runtime.apply_pet_effect_started(5, 101, Some((0x1b, 0)), 7, now);
    runtime.apply_pet_effect_started(6, 102, Some((0x1b, 0)), 7, now);
    assert_eq!(runtime.actor_pet_master_slots.get(&7), Some(&[5, 6, 0, 0]));

    let destroyed_at = now + Duration::from_secs(1);
    runtime.destroy_pet_master(7, destroyed_at);

    assert!(!runtime.actor_pet_master_slots.contains_key(&7));
    assert!(!runtime.actor_pet_master_guids.contains_key(&5));
    assert!(!runtime.actor_pet_master_guids.contains_key(&6));
    assert!(!runtime.actor_pet_linked_flags.contains(&5));
    assert!(!runtime.actor_pet_linked_flags.contains(&6));
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_ENEMYSEARCH)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(6)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_ENEMYSEARCH)
    );
    // Destroying a pet AI unlinks pets but does not destroy the RPG effect
    // records themselves; their later Ended callback must be harmless.
    assert!(runtime.actor_pet_effects.contains_key(&101));
    assert!(runtime.actor_pet_effects.contains_key(&102));
    runtime.apply_pet_effect_ended(101, destroyed_at + Duration::from_secs(1));
    assert!(!runtime.actor_pet_effects.contains_key(&101));
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_ENEMYSEARCH)
    );
}

#[test]
pub(crate) fn ai_dispatch_pause_blocks_new_pet_decision_without_clearing_existing_order() {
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
    world_state.ai_main_flags = 0x04;
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [400.0, 0.0, 0.0]);
    runtime.actor_pet_destinations.insert(5, [270.0, 0.0, 0.0]);

    runtime.advance_pet_locomotion(1.0 / 60.0, None);

    assert_eq!(
        runtime.actor_pet_destinations.get(&5),
        Some(&[270.0, 0.0, 0.0])
    );
    assert!(!runtime.actor_next_pet_at.contains_key(&5));
}

#[test]
pub(crate) fn pet_far_formation_order_keeps_walk_order() {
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
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [600.0, 0.0, 0.0]);

    runtime.advance_pet_locomotion(1.0 / 60.0, None);

    assert_eq!(
        runtime.actor_pet_destinations.get(&5),
        Some(&[470.0, 0.0, 0.0])
    );
}

#[test]
pub(crate) fn pet_combat_target_short_circuits_follow() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 7,
        spawned_guid: 5,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    for actor_guid in [5, 7, 9] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_PET));
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 5,
        target_guid: 9,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
    runtime.actor_ai_profiles.insert(9, test_actor_ai_profile());
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [400.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 9), [100.0, 0.0, 0.0]);
    runtime.actor_pet_destinations.insert(5, [270.0, 0.0, 0.0]);

    let tick = runtime.advance_pet_locomotion(1.0 / 60.0, None);

    assert!(tick.render_updates.is_empty());
    assert!(!runtime.actor_pet_destinations.contains_key(&5));
    assert!(!runtime.actor_nav_paths.contains_key(&5));
}

#[test]
pub(crate) fn pet_actor_without_master_keeps_mode_without_follow_order() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_actor_ai_mode(5, Some(AI_MODE_RAW_PET));
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);

    runtime.advance_pet_locomotion(1.0 / 60.0, None);

    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.ai_mode_raw),
        Some(AI_MODE_RAW_PET)
    );
    assert!(!runtime.actor_pet_destinations.contains_key(&5));
}
