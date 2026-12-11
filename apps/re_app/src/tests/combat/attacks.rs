//! Attack execution and hit resolution.

use super::*;

#[test]
pub(crate) fn control_clears_chase_when_pending_attack_target_dies() {
    let mut control = WindowControlState {
        move_target: Some([10.0, 20.0, 0.0]),
        move_pace: None,
        pending_interactable: None,
        pending_use_check_at: None,
        pending_teleporter: None,
        pending_pickup_item: None,
        pending_drop_item: None,
        pending_unstake: None,
        pending_attack_target: Some(7),
        pending_discipline_approach: None,
        ..WindowControlState::default()
    };

    control.clear_for_actor_death(7, 5);

    assert_eq!(control.move_target, None);
    assert_eq!(control.pending_attack_target, None);
}

pub(crate) fn test_attack_target(distance: f32) -> CombatTarget {
    CombatTarget {
        actor_guid: 20,
        thing_handle: 20,
        thing_index: 0,
        position: [distance, 0.0, 0.0],
        distance,
        health: 100.0,
        flags: 0,
    }
}

pub(crate) fn test_pending_player_attack(
    player_guid: i32,
    target_guid: i32,
) -> WindowPendingCombatAttack {
    let now = Instant::now();
    WindowPendingCombatAttack {
        started_at: now,
        release_at: now + Duration::from_millis(120),
        later_contacts: Vec::new(),
        clip_ends_at: None,
        blow_landed: false,
        source: WindowPendingCombatSource::Player(PlayerCombatSource {
            player_guid,
            target: CombatTarget {
                actor_guid: target_guid,
                thing_handle: target_guid as u32,
                thing_index: 0,
                position: [0.0; 3],
                distance: 0.0,
                health: 100.0,
                flags: 0,
            },
            distance: 0.0,
            damage: 10.0,
            damage_type: 0,
            min_range: None,
            range: 128.0,
            range_far: Some(128.0),
            projectile_template_name: None,
            muzzle_flash_template_name: None,
            projectile_speed: None,
            projectile_velocity: None,
            projectile_flags: 0,
            projectile_damage: None,
            projectile_damage_type: None,
            projectile_explosion_template: None,
            projectile_lifetime_ms: None,
            projectile_max_distance: None,
            projectile_physics_flags: 0,
            projectile_restitution: 1.0,
            projectile_gravity: 200.0,
            projectile_world_effect: None,
            weapon_accuracy: 0.0,
            weapon_attack_flags: 0,
            weapon_special_action_type: 0,
            weapon_special_action_value: 200.0,
            weapon_special_action_probability: 0.5,
            cooldown: Duration::from_millis(500),
            weapon_template_name: None,
            weapon_script_class_name: None,
            weapon_attack_mode: 0,
            attack_mode: 0,
            motion_mode: MOTION_SWORDSLASH,
            control_mod: 0,
        }),
    }
}

#[test]
pub(crate) fn starting_player_attack_interrupts_active_discipline_without_refunding_cooldown() {
    let pending = test_pending_player_attack(5, 7);
    let WindowPendingCombatSource::Player(source) = pending.source else {
        panic!("player source");
    };
    let mut shell = WindowShell::default();
    shell.active_discipline_casts.insert(
        5,
        WindowActiveDisciplineCast {
            expires_at: Instant::now() + Duration::from_secs(1),
            motion_mode: 147,
            source_session_index: 0,
            source_item_guid: 0,
            target_guid: 0,
            target_position_bits: None,
            discipline_name: Some(100),
            level: 1,
            flags: 0x01,
            max_distance_bits: 9999.0f32.to_bits(),
        },
    );
    let cooldown = Instant::now() + Duration::from_secs(2);
    shell.discipline_cooldowns.insert((5, Some(100)), cooldown);

    shell.start_pending_player_attack(source, Instant::now());

    assert!(!shell.active_discipline_casts.contains_key(&5));
    assert_eq!(
        shell.discipline_cooldowns.get(&(5, Some(100))),
        Some(&cooldown)
    );
    assert!(shell.combat.pending_attacks.contains_key(&5));
}

#[test]
pub(crate) fn pending_player_attack_target_change_clears_old_windup() {
    let mut combat = WindowCombatState::default();
    combat
        .pending_attacks
        .insert(5, test_pending_player_attack(5, 7));
    combat.last_actor_attacks.insert(5, Instant::now());

    assert!(combat.clear_pending_attack_if_target_differs(5, 9));
    assert!(!combat.pending_attacks.contains_key(&5));
    assert!(!combat.last_actor_attacks.contains_key(&5));
}

#[test]
pub(crate) fn pending_player_attack_same_target_keeps_windup() {
    let mut combat = WindowCombatState::default();
    combat
        .pending_attacks
        .insert(5, test_pending_player_attack(5, 7));
    combat.last_actor_attacks.insert(5, Instant::now());

    assert!(!combat.clear_pending_attack_if_target_differs(5, 7));
    assert!(combat.pending_attacks.contains_key(&5));
    assert!(combat.last_actor_attacks.contains_key(&5));
}

#[test]
pub(crate) fn clearing_pending_attack_also_clears_cooldown_marker() {
    let mut combat = WindowCombatState::default();
    combat
        .pending_attacks
        .insert(5, test_pending_player_attack(5, 7));
    combat.last_actor_attacks.insert(5, Instant::now());

    assert!(combat.clear_pending_attack(5));
    assert!(!combat.pending_attacks.contains_key(&5));
    assert!(!combat.last_actor_attacks.contains_key(&5));
    assert!(!combat.clear_pending_attack(5));
}

#[test]
pub(crate) fn released_attack_starts_action_recovery_window() {
    let mut attack = test_pending_player_attack(5, 7);
    attack.release_at = Instant::now() - Duration::from_millis(1);
    let recovery = match &attack.source {
        WindowPendingCombatSource::Player(source) => source.cooldown,
        WindowPendingCombatSource::Npc(_) => unreachable!("player attack"),
    };
    let mut shell = WindowShell {
        player: Some(test_player_state()),
        ..WindowShell::default()
    };
    shell.combat.pending_attacks.insert(5, attack);

    let before = Instant::now();
    shell.advance_pending_combat_attacks();

    let until = shell
        .combat
        .action_recovery_until
        .get(&5)
        .copied()
        .expect("action recovery");
    assert!(until >= before + recovery);
}

#[test]
pub(crate) fn passive_ai_modes_do_not_promote_on_damage_aggro() {
    for passive_mode in [AI_MODE_RAW_ASLEEP, AI_MODE_RAW_NEUTRAL, AI_MODE_RAW_STATIC] {
        let mut world_state = re_game::RuntimeWorldState::default();
        world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
        world_state.seed_actor_health_profile_bits(7, 100.0f32.to_bits(), 100.0f32.to_bits());
        world_state.seed_actor_ai_mode(5, Some(passive_mode));
        let mut runtime = GameRuntime::from_world_state(world_state);
        let mut profile = test_actor_ai_profile();
        profile.initial_mode_raw = passive_mode;
        runtime.actor_ai_profiles.insert(5, profile);
        let mut effects = ScriptEffects::default();

        runtime.aggro_actor_on_damage(5, 7, &mut effects, 0);

        let actor = runtime.world_state.actor(5).expect("actor");
        assert_eq!(actor.target_guid, None);
        assert_eq!(actor.ai_mode_raw, Some(passive_mode));
        assert_eq!(effects.new_world_commands, 0);
    }
}

#[test]
pub(crate) fn party_attack_approach_has_no_artificial_ai_break_limit() {
    let actor = [0.0, 0.0, 0.0];
    let target = [5000.0, 0.0, 0.0];

    let party_step = actor_attack_approach_destination(actor, target, 128.0, 120.0, 1.0 / 60.0)
        .expect("party attack approach");
    assert!(party_step[0] > 0.0);

    assert_eq!(
        npc_chase_destination(actor, target, 128.0, 768.0, 1024.0, 1.0 / 60.0),
        None
    );
}

#[test]
pub(crate) fn melee_hit_roll_matches_offense_defense_and_penalties() {
    assert!(melee_hit_roll(
        0.5, 0.5, 10.0, 20.0, 2.0, 20.0, 2.0, false, None,
    ));
    // Float-to-int conversion truncates toward zero, so a positive sub-one margin is still a miss.
    assert!(!melee_hit_roll(
        0.5, 0.5, 1.8, 10.0, 0.0, 10.0, 0.0, false, None,
    ));
    assert!(melee_hit_roll(
        0.0, 1.0, 0.0, 0.0, 0.0, 20.0, 0.0, true, None,
    ));
    assert!(melee_hit_roll(
        0.0,
        1.0,
        0.0,
        0.0,
        0.0,
        8.0,
        0.0,
        false,
        Some(0.5),
    ));
    assert!(!melee_hit_roll(
        0.0,
        1.0,
        0.0,
        0.0,
        0.0,
        8.0,
        0.0,
        false,
        Some(0.19),
    ));
}

#[test]
pub(crate) fn runtime_motion_tag_sampler_uses_attack_pose_and_world_transform() {
    let animation = re_scene::ModelAnimationUpload {
        duration_ms: 60.0,
        motion_tags: vec![re_scene::ModelAnimationMotionTagUpload {
            name: "weapon".to_owned(),
            tag_id: Some(MOTIONTAG_WEAPON),
            bone_index: 0,
            offset: [1.0, 0.0, 0.0],
            has_offset: true,
        }],
        bones: vec![re_scene::ModelAnimationBoneUpload {
            rest_translate: [0.0, 0.0, 0.0],
            rest_matrix_inverse: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
            parent_id: -1,
        }],
        tracks: vec![re_scene::ModelAnimationTrackUpload {
            bone_index: 0,
            track_type: 1,
            keys: vec![re_scene::ModelAnimationKeyUpload {
                frame_ms: 0.0,
                frame_scale: 0.0,
                value: [2.0, 0.0, 0.0],
                c_factor: [0.0; 3],
                b_factor: [0.0; 3],
                a_factor: [0.0; 3],
            }],
        }],
        ..re_scene::ModelAnimationUpload::default()
    };
    let position = re_scene::sample_model_animation_motion_tag_position(
        &animation,
        MOTIONTAG_WEAPON,
        0,
        [0.0; 3],
        Some([10.0, 20.0, 30.0]),
        Some([0.0, 0.0, 0.0]),
    )
    .unwrap();
    assert_eq!(position, [13.0, 20.0, 30.0]);
}
