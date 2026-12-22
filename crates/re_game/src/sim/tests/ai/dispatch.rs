//! Tests: aI update scheduling and mode dispatch.

use super::*;

pub(crate) fn test_actor_ai_profile() -> ActorAiProfile {
    ActorAiProfile {
        class_name: "TestAI".to_owned(),
        team: None,
        behavior_class: 0,
        interest_num: -1,
        wander_radius: 0.0,
        walk_speed: NPC_CHASE_SPEED,
        run_speed: NPC_CHASE_SPEED,
        move_flags: 0,
        move_rate_ms: 2000,
        move_distance: 100.0,
        mind_flags: 0,
        initial_mode_raw: AI_MODE_RAW_ENEMYSEARCH,
        attack_type: 0,
        attack_flags: 0,
        attack_rate_ms: 0,
        attack_alt_probability: 0.0,
        chase_distance: 512.0,
        search_style: 0,
        search_distance: 1000.0,
        break_distance: 768.0,
        very_low_health_percent: 0.3,
        low_health_percent: 0.15,
        high_damage_percent: 0.2,
        low_blood_percent: 0.3,
        discipline_heal_rate_ms: 2000,
        discipline_buff_rate_ms: 20000,
        discipline_buff_percent: 0.75,
        discipline_damage_rate_ms: 4000,
        discipline_damage_percent: 0.5,
        discipline_feed_rate_ms: 12000,
        discipline_feed_percent: 0.5,
        item_heal_rate_ms: 2000,
        item_blood_rate_ms: 2000,
        feed_duration_ms: 5000,
        wakeup_delay_ms: 0,
        disciplines: Vec::new(),
    }
}

#[test]
pub(crate) fn npc_melee_release_does_not_require_projectile_line_of_sight() {
    assert!(!has_projectile_template(None));
    assert!(!has_projectile_template(Some("")));
    assert!(has_projectile_template(Some("bolt")));
}

#[test]
pub(crate) fn ai_dispatch_gate_matches_global_and_secondary_pause_bits() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world);

    assert!(runtime.ai_dispatch_update_allowed(5));

    runtime.world_state.ai_main_flags = 0x04;
    assert!(!runtime.ai_dispatch_update_allowed(5));
    runtime.world_state.ai_main_flags = 0;

    runtime
        .world_state
        .actors
        .get_mut(&5)
        .expect("actor")
        .flags2 |= AI_ACTOR_DISPATCH_BLOCKED_FLAG2;
    assert!(!runtime.ai_dispatch_update_allowed(5));
    runtime
        .world_state
        .actors
        .get_mut(&5)
        .expect("actor")
        .flags2 = 0;

    runtime.world_state.actors.get_mut(&5).expect("actor").flags |= THING_AF_AIPAUSED;
    assert!(!runtime.ai_dispatch_update_allowed(5));
}

#[test]
pub(crate) fn ai_dispatch_gate_rejects_authored_sector_flag_two() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world);
    runtime.render_positions.insert((0, 5), [5.0, 0.0, 0.0]);

    let mut collision = crate::WorldCollisionMesh::from_indexed_vertices(&[], &[]);
    collision.set_sector_topology(&[re_scene::RenderLevelSectorTopologyPlan {
        flags: 0x02,
        containment_planes: vec![
            re_scene::RenderLevelPlanePlan {
                normal: [1.0, 0.0, 0.0],
                distance: 0.0,
            },
            re_scene::RenderLevelPlanePlan {
                normal: [-1.0, 0.0, 0.0],
                distance: -10.0,
            },
        ],
        portals: Vec::new(),
    }]);

    assert!(!runtime.ai_dispatch_update_allowed_in_world(5, Some(&collision)));
    assert!(runtime.ai_dispatch_update_allowed_in_world(5, None));
}

#[test]
pub(crate) fn npc_ground_move_uses_world_collision() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let vertices = vec![
        [-100.0, -100.0, 0.0],
        [100.0, -100.0, 0.0],
        [-100.0, 100.0, 0.0],
        [100.0, -100.0, 0.0],
        [100.0, 100.0, 0.0],
        [-100.0, 100.0, 0.0],
        [30.0, -100.0, 0.0],
        [30.0, 100.0, 0.0],
        [30.0, -100.0, 120.0],
    ];
    let collision =
        crate::WorldCollisionMesh::from_indexed_vertices(&vertices, &[0, 1, 2, 3, 4, 5, 6, 7, 8]);
    let resolved = runtime.resolve_actor_ground_move(
        5,
        [0.0, 0.0, 0.0],
        [40.0, 0.0, 0.0],
        [40.0, 0.0, 0.0],
        Some(&collision),
    );
    assert_eq!(resolved, [0.0, 0.0, 0.0]);
}
