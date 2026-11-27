//! Tests: party follower AI.

use super::*;

#[test]
pub(crate) fn party_follow_order_short_circuits_self_preservation_chain() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 7] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            if actor_guid == 7 {
                1.0f32.to_bits()
            } else {
                100.0f32.to_bits()
            },
            100.0f32.to_bits(),
        );
        world_state.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_PARTY));
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty {
            player_guid: actor_guid,
        });
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_ai_profiles.insert(5, test_actor_ai_profile());
    runtime.actor_ai_profiles.insert(7, test_actor_ai_profile());
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 7), [600.0, 0.0, 0.0]);

    let tick = runtime.advance_party_self_preservation(
        Instant::now(),
        &BTreeSet::new(),
        &BTreeSet::new(),
        None,
    );

    assert!(tick.discipline_requests.is_empty());
    assert_eq!(tick.effects.new_world_commands, 0);
    assert!(tick.effects.render_updates.is_empty());
    assert!(tick.effects.sequence_events.is_empty());
    assert!(!runtime.actor_next_ai_support_at.contains_key(&7));
    assert!(!runtime.actor_next_item_blood_at.contains_key(&7));
    assert!(!runtime.actor_next_party_follow_at.contains_key(&7));
}
