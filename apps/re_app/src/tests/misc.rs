//! Tests: remaining shell behaviour.

use super::*;

#[test]
pub(crate) fn region_planes_use_only_embedded_resource_records() {
    let authored = [[0.25_f32, -0.5, 0.75, 12.5]];
    let planes = region_planes(&authored);
    assert_eq!(
        planes,
        vec![RegionPlane {
            normal: [0.25, -0.5, 0.75],
            distance: 12.5,
        }]
    );
    assert!(region_planes(&[]).is_empty());
}

#[test]
pub(crate) fn region_sector_links_cap_each_sector_at_thirty_two_authored_regions() {
    let mut region_sector_links = (0..34)
        .map(|thing_index| {
            (
                thing_index,
                if thing_index == 33 {
                    vec![7, 8]
                } else {
                    vec![7]
                },
            )
        })
        .collect::<BTreeMap<_, _>>();

    cap_region_sector_links(&mut region_sector_links);

    for thing_index in 0..32 {
        assert_eq!(region_sector_links[&thing_index], vec![7]);
    }
    assert!(region_sector_links[&32].is_empty());
    assert_eq!(region_sector_links[&33], vec![8]);
}

#[test]
pub(crate) fn region_volume_tests_world_point_in_local_half_spaces() {
    let rotation = [20.0, -35.0, 70.0];
    let origin = [100.0, -50.0, 25.0];
    let volume = RegionVolume {
        thing_guid: 99,
        origin,
        rotation_degrees: rotation,
        sector_links: vec![3],
        planes: region_planes(&[
            [1.0, 0.0, 0.0, 1.0],
            [-1.0, 0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0, 1.0],
            [0.0, -1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0, 1.0],
            [0.0, 0.0, -1.0, 1.0],
        ]),
    };
    let world_point = |local: [f32; 3]| {
        let rotated = re_scene::thing_transform_vector_for_orientation(rotation, local)
            .expect("finite transform");
        [
            origin[0] + rotated[0],
            origin[1] + rotated[1],
            origin[2] + rotated[2],
        ]
    };

    assert!(volume.contains_world_point(world_point([0.0, 0.0, 0.0])));
    assert!(volume.contains_world_point(world_point([1.0, 0.0, 0.0])));
    assert!(!volume.contains_world_point(world_point([1.01, 0.0, 0.0])));

    let moved_origin = [250.0, 75.0, -10.0];
    let moved_center = moved_origin;
    assert!(!volume.contains_world_point(moved_center));
    assert!(volume.contains_world_point_at(moved_center, moved_origin, [0.0; 3]));
}

#[test]
pub(crate) fn object_particle_runtime_emits_owned_template_spawns_without_billboards() {
    let provider = re_assets::AssetProvider::new();
    let table = re_formats::parse_npd(
        "game.npd",
        b"
            object firestorm
              template proj_firestorm
              lifespan 2000
              birthrate 125
              emitshape 2
              emitRadius 70
            end
            ",
    )
    .unwrap();
    let plan = re_scene::build_particle_fx_runtime_plan_from_table(&provider, &[], &table).unwrap();
    let config = re_scene::build_particle_runtime_configs(&plan)
        .into_iter()
        .next()
        .unwrap();
    let mut runtime = WindowSceneParticleRuntime::empty();
    assert!(runtime.append_runtime_emitter(42, config, [10.0, 20.0, 30.0], true));

    assert!(runtime.advance_and_snapshot(0).is_empty());
    assert!(runtime.advance_and_snapshot(1000).is_empty());
    let spawns = runtime.drain_object_spawns();

    assert_eq!(spawns.len(), 8);
    assert!(spawns.iter().all(|spawn| {
        spawn.owner_guid == 42
            && spawn.spawn.template_name == "proj_firestorm"
            && spawn.spawn.lifetime_ms == 2000.0
    }));
}

#[test]
pub(crate) fn the_particles_of_a_thing_outlast_it() {
    let provider = re_assets::AssetProvider::new();
    let table = re_formats::parse_npd(
        "game.npd",
        b"
            fire smoke
              lifespan 1000
              birthrate 100
              maxparticles 20
              startsize 4
            end
            ",
    )
    .unwrap();
    let plan = re_scene::build_particle_fx_runtime_plan_from_table(&provider, &[], &table).unwrap();
    let config = re_scene::build_particle_runtime_configs(&plan).remove(0);
    let mut runtime = WindowSceneParticleRuntime::empty();
    runtime.append_runtime_emitter(42, config, [0.0; 3], true);
    runtime.advance_and_snapshot(0);
    let burning = runtime.advance_and_snapshot(1000).len();
    assert!(burning > 3);

    runtime.show_runtime_emitter(42, false);
    assert!(runtime.advance_and_snapshot(1100).is_empty());
    runtime.show_runtime_emitter(42, true);
    assert!(runtime.advance_and_snapshot(1200).len() > 3);

    assert!(runtime.let_go_of_runtime_emitter(42));
    let left = runtime.advance_and_snapshot(1700).len();
    assert!(left > 0 && left < burning);
    assert!(runtime.advance_and_snapshot(4000).is_empty());
    assert!(runtime.emitters.is_empty());
}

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

pub(crate) fn test_player_state() -> WindowPlayerState {
    WindowPlayerState {
        controller: re_game::PlayerController::new([0.0; 3]),
        collision: re_game::WorldCollisionMesh::from_indexed_vertices(&[], &[]),
        collision_triangle_foley_ids: Vec::new(),
        current_sector_index: None,
        visual: None,
        enabled: true,
        noclip: false,
        health: PLAYER_MAX_HEALTH,
        max_health: PLAYER_MAX_HEALTH,
    }
}

#[test]
pub(crate) fn player_control_requires_enabled_positive_finite_health() {
    let mut player = test_player_state();
    assert!(player.is_alive());
    assert!(player.can_accept_control());

    player.health = 0.0;
    assert!(!player.is_alive());
    assert!(!player.can_accept_control());

    player.health = f32::NAN;
    assert!(!player.is_alive());
    assert!(!player.can_accept_control());

    player.health = 1.0;
    player.enabled = false;
    assert!(player.is_alive());
    assert!(!player.can_accept_control());
}

#[test]
pub(crate) fn control_resets_when_current_player_dies() {
    let mut control = WindowControlState {
        move_target: Some([10.0, 20.0, 0.0]),
        move_pace: None,
        pending_interactable: Some(PendingInteract {
            session_index: 1,
            thing_handle: 2,
        }),
        pending_use_check_at: None,
        pending_teleporter: Some(9),
        pending_pickup_item: Some(3),
        pending_drop_item: None,
        pending_unstake: None,
        pending_attack_target: Some(7),
        pending_discipline_approach: None,
        ..WindowControlState::default()
    };

    control.clear_for_actor_death(5, 5);

    assert_eq!(control.move_target, None);
    assert_eq!(control.pending_interactable, None);
    assert_eq!(control.pending_teleporter, None);
    assert_eq!(control.pending_pickup_item, None);
    assert_eq!(control.pending_attack_target, None);
}

#[test]
pub(crate) fn control_pending_action_includes_non_movement_actions() {
    assert!(!WindowControlState::default().has_pending_action());

    let mut control = WindowControlState {
        move_target: None,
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
    assert!(control.has_pending_action());

    control.pending_attack_target = None;
    control.pending_pickup_item = Some(3);
    assert!(control.has_pending_action());

    control.pending_pickup_item = None;
    control.pending_teleporter = Some(9);
    assert!(control.has_pending_action());

    control.pending_teleporter = None;
    control.pending_drop_item = Some(WindowPendingDrop {
        item_guid: 11,
        target_position: [100.0, 20.0, 0.0],
        next_check_at: Instant::now(),
    });
    assert!(control.has_pending_action());

    control.pending_drop_item = None;
    control.pending_interactable = Some(PendingInteract {
        session_index: 1,
        thing_handle: 2,
    });
    assert!(control.has_pending_action());
}

pub(crate) fn test_item_target(distance: f32) -> ItemTarget {
    ItemTarget {
        item_guid: 10,
        position: [distance, 0.0, 0.0],
        distance,
        template_name: Some("TestItem".to_owned()),
    }
}

#[test]
pub(crate) fn nex_created_thing_timer_removes_runtime_thing_at_deadline() {
    let now = Instant::now();
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.apply_command(&re_game::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 77,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    let runtime = GameRuntime::from_world_state(world_state);
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };
    shell.combat.active_nex_things.push(WindowActiveNexThing {
        thing_guid: 77,
        expires_at: now,
    });

    shell.advance_active_nex_things(now);

    assert!(shell.combat.active_nex_things.is_empty());
    assert!(
        shell
            .script_runtime
            .as_ref()
            .unwrap()
            .world_state
            .thing(77)
            .is_some_and(|thing| thing.removed)
    );
}

#[test]
pub(crate) fn nex_create_timer_uses_absolute_atoi_value() {
    assert_eq!(parse_nex_atoi("-250").wrapping_abs() as u32, 250);
    assert_eq!(parse_nex_atoi("0").wrapping_abs() as u32, 0);
}

#[test]
pub(crate) fn combat_state_reports_pending_work_for_redraw() {
    let mut combat = WindowCombatState::default();
    assert!(!combat.has_pending_work());

    combat
        .pending_attacks
        .insert(5, test_pending_player_attack(5, 7));
    assert!(combat.has_pending_work());

    combat.pending_attacks.clear();
    assert!(!combat.has_pending_work());

    let now = Instant::now();
    combat.active_projectiles.push(WindowActiveProjectile {
        fired_at: now,
        projectile_guid: 99,
        source: WindowProjectileSource::Player(match &test_pending_player_attack(5, 7).source {
            WindowPendingCombatSource::Player(source) => WindowPlayerProjectileSource::from(source),
            WindowPendingCombatSource::Npc(_) => unreachable!(),
        }),
        position: [0.0; 3],
        velocity: [0.0, 800.0, 0.0],
        physics_resting: false,
        traveled_distance: 0.0,
        max_distance: Some(100.0),
        expires_at: None,
    });
    assert!(combat.has_pending_work());
}

#[test]
pub(crate) fn player_health_sync_updates_max_health_from_actor_state() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 125.0f32.to_bits(), 150.0f32.to_bits());
    let actor = world_state.actor(5).expect("actor 5");
    let mut player = test_player_state();

    sync_window_player_health_from_actor(&mut player, actor);

    assert_eq!(player.health, 125.0);
    assert_eq!(player.max_health, 150.0);
}

#[test]
pub(crate) fn player_health_sync_treats_dead_flag_as_zero_health() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 75.0f32.to_bits(), 150.0f32.to_bits());
    world_state.apply_command(&re_game::RuntimeWorldCommand::ActorSetFlags {
        actor_guid: 5,
        old_flags: 0,
        new_flags: THING_AF_DEAD,
        changed_flags: THING_AF_DEAD,
        flags2: false,
    });
    let actor = world_state.actor(5).expect("actor 5");
    let mut player = test_player_state();

    sync_window_player_health_from_actor(&mut player, actor);

    assert_eq!(player.health, 0.0);
    assert_eq!(player.max_health, 150.0);
    assert!(!player.can_accept_control());
}

#[test]
pub(crate) fn discipline_carrier_consumes_only_on_completion_not_cancel() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.seed_starting_inventory_item(
        5,
        30,
        None,
        re_game::RuntimeThingKind::Item,
        0,
        0,
        ITEM_CATEGORY_DISCIPLINE_CARRIER,
        0,
        0,
        &[],
    );
    world_state.apply_command(&re_game::RuntimeWorldCommand::ActorHoldItem {
        actor_guid: 5,
        item_guid: 30,
    });
    let runtime = GameRuntime::from_world_state(world_state);
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };
    shell.active_discipline_casts.insert(
        5,
        WindowActiveDisciplineCast {
            expires_at: Instant::now() + Duration::from_secs(1),
            motion_mode: 147,
            source_session_index: 0,
            source_item_guid: 30,
            target_guid: 6,
            target_position_bits: None,
            discipline_name: Some(100),
            level: 0,
            flags: DISCIPLINE_TARGET_FRIENDLY | DISCIPLINE_TARGET_HEAD,
            max_distance_bits: 500.0f32.to_bits(),
        },
    );

    assert!(shell.cancel_actor_discipline_cast(5, "test_cancel"));
    let runtime = shell.script_runtime.as_ref().expect("runtime");
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.held_item_guid),
        Some(30)
    );
    assert!(!runtime.world_state.thing(30).expect("carrier").removed);

    let runtime = shell.script_runtime.as_mut().expect("runtime");
    assert!(runtime.consume_discipline_carrier(5, 30));
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.held_item_guid),
        None
    );
    assert!(runtime.world_state.thing(30).expect("carrier").removed);
    assert!(runtime.world_state.removed_thing_guids.contains(&30));
}

#[test]
pub(crate) fn discipline_pointer_routing_prioritizes_area_over_object_targets() {
    assert_eq!(
        discipline_pointer_route(
            DISCIPLINE_TARGET_AREA | DISCIPLINE_TARGET_ENEMY | DISCIPLINE_TARGET_INVENTORY
        ),
        DisciplinePointerRoute::Area
    );
    assert_eq!(
        discipline_pointer_route(DISCIPLINE_TARGET_INVENTORY),
        DisciplinePointerRoute::Inventory
    );
    assert_eq!(
        discipline_pointer_route(DISCIPLINE_TARGET_ENEMY),
        DisciplinePointerRoute::Actor
    );
    assert_eq!(
        discipline_pointer_route(DISCIPLINE_TARGET_ENEMY | DISCIPLINE_TARGET_INVENTORY),
        DisciplinePointerRoute::ActorOrInventory
    );
    assert_eq!(
        discipline_pointer_route(DISCIPLINE_TARGET_NONE),
        DisciplinePointerRoute::None
    );
    assert_eq!(
        discipline_pointer_route(DISCIPLINE_TARGET_HEAD),
        DisciplinePointerRoute::UnsupportedTarget
    );
}

#[test]
pub(crate) fn find_bone_seeding_uses_primary_body_drawable_not_player_head() {
    let instance = re_scene::RenderSceneInstance {
        made_first: Vec::new(),
        weapon_overlay: false,
        thing_index: 5,
        thing_guid: 22,
        template_name: Some("christof".to_owned()),
        actor_npc_reference: Some("ChristophDa".to_owned()),
        display_name_key: None,
        thing_type: Some(7),
        thing_flags: None,
        collide_type: 0,
        collide_radius_bits: 0,
        collide_height_bits: 0,
        proximity_radius_bits: 0,
        container_flags: 0,
        container_health_bits: 0,
        treasure_class: None,
        actor_health_bits: None,
        actor_max_health_bits: None,
        actor_walk_speed_bits: None,
        actor_run_speed_bits: None,
        actor_base_stat_bits: Vec::new(),
        actor_soak_bits: [0; 10],
        actor_archetype: None,
        actor_flags: None,
        actor_experience: None,
        model_name: Some("christof.nod".to_owned()),
        model_loaded: true,
        model_materials: Vec::new(),
        head_model_name: Some("christofH.nod".to_owned()),
        head_motion_set_name: Some("ChristofDaHead.nms".to_owned()),
        head_drawable_index: Some(9),
        embedded_static_materials: Vec::new(),
        motion_set_name: Some("Christof.nms".to_owned()),
        drawable_index: Some(3),
        render_flags_defined: false,
        model_flags_defined: false,
        frame_count: 1,
        first_frame_position: Some([0.0; 3]),
        first_frame_aux_vector: Some([0.0; 3]),
        sector_links: Vec::new(),
        surface_values: Vec::new(),
    };

    let selected = primary_motion_drawable_indices(&[instance]);
    assert_eq!(selected.get(&22), Some(&3));
    assert_ne!(selected.get(&22), Some(&9));
}

#[test]
pub(crate) fn discipline_cast_scheduler_gate_matches_range_team_and_cooldown() {
    let mut world_state = re_game::RuntimeWorldState::default();
    for actor_guid in [22, 33] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 22), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 33), [30.0, 40.0, 0.0]);
    let mut caster_profile = test_actor_ai_profile();
    caster_profile.team = Some(2);
    runtime.actor_ai_profiles.insert(22, caster_profile);
    let mut target_profile = test_actor_ai_profile();
    target_profile.team = Some(3);
    runtime.actor_ai_profiles.insert(33, target_profile);

    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };
    let now = Instant::now();
    assert_eq!(
        shell.discipline_cast_scheduler_gate(22, 33, None, Some(100), 0x08, 50.0, Some(true), now),
        Ok(())
    );
    shell
        .script_runtime
        .as_mut()
        .expect("runtime")
        .world_state
        .actors
        .get_mut(&22)
        .expect("caster")
        .flags |= THING_AF_NODISC;
    assert_eq!(
        shell.discipline_cast_scheduler_gate(22, 33, None, Some(100), 0x08, 50.0, Some(true), now),
        Err("actor_no_disciplines")
    );
    {
        let caster = shell
            .script_runtime
            .as_mut()
            .expect("runtime")
            .world_state
            .actors
            .get_mut(&22)
            .expect("caster");
        caster.flags &= !THING_AF_NODISC;
        caster.flags |= THING_AF_NOSHAPEDISC;
    }
    assert_eq!(
        shell.discipline_cast_scheduler_gate(22, 33, None, Some(100), 0x08, 50.0, Some(true), now),
        Ok(())
    );
    assert_eq!(
        shell.discipline_cast_scheduler_gate(
            22,
            33,
            None,
            Some(100),
            0x08 | DISCIPLINE_FLAG_CHANGES_SHAPE,
            50.0,
            Some(true),
            now,
        ),
        Err("actor_no_shape_disciplines")
    );
    {
        let runtime = shell.script_runtime.as_mut().expect("runtime");
        runtime
            .world_state
            .actors
            .get_mut(&22)
            .expect("caster")
            .flags &= !THING_AF_NOSHAPEDISC;
        runtime
            .world_state
            .apply_command(&re_game::RuntimeWorldCommand::ActorShapeShift {
                actor_guid: 22,
                template_name: Some(1),
                flags: 0,
                original_template_name: Some(2),
            });
    }
    assert_eq!(
        shell.discipline_cast_scheduler_gate(22, 33, None, Some(100), 0x08, 50.0, Some(true), now),
        Err("actor_shape_shifted")
    );
    {
        let runtime = shell.script_runtime.as_mut().expect("runtime");
        runtime
            .world_state
            .apply_command(&re_game::RuntimeWorldCommand::ActorEndShapeShift {
                actor_guid: 22,
                old_template_name: Some(1),
                restored_template_name: Some(2),
            });
        runtime
            .world_state
            .actors
            .get_mut(&22)
            .expect("caster")
            .flags2 |= THING_AF2_ISBEHEADED;
    }
    assert_eq!(
        shell.discipline_cast_scheduler_gate(22, 33, None, Some(100), 0x08, 50.0, Some(true), now),
        Err("actor_beheaded")
    );
    shell
        .script_runtime
        .as_mut()
        .expect("runtime")
        .world_state
        .actors
        .get_mut(&22)
        .expect("caster")
        .flags2 &= !THING_AF2_ISBEHEADED;
    shell
        .combat
        .action_recovery_until
        .insert(22, now + Duration::from_millis(500));
    assert_eq!(
        shell.discipline_cast_scheduler_gate(22, 33, None, Some(100), 0x08, 50.0, Some(true), now),
        Err("actor_action_recovery")
    );
    shell.combat.action_recovery_until.remove(&22);
    shell
        .script_runtime
        .as_mut()
        .expect("runtime")
        .world_state
        .actors
        .get_mut(&22)
        .expect("caster")
        .flags2 |= COMBAT_ACTOR_ACTION_LOCKED_FLAG2;
    assert_eq!(
        shell.discipline_cast_scheduler_gate(22, 33, None, Some(100), 0x08, 50.0, Some(true), now),
        Err("actor_action_locked")
    );
    shell
        .script_runtime
        .as_mut()
        .expect("runtime")
        .world_state
        .actors
        .get_mut(&22)
        .expect("caster")
        .flags2 &= !COMBAT_ACTOR_ACTION_LOCKED_FLAG2;
    assert_eq!(
        shell.discipline_cast_scheduler_gate(22, 33, None, Some(100), 0x08, 49.0, Some(true), now),
        Err("target_out_of_range")
    );
    assert_eq!(
        shell.discipline_cast_scheduler_gate(22, 33, None, Some(100), 0x10, 50.0, Some(true), now),
        Err("target_not_friendly")
    );

    shell
        .script_runtime
        .as_mut()
        .expect("runtime")
        .world_state
        .apply_command(&re_game::RuntimeWorldCommand::ActorSetFlags {
            actor_guid: 33,
            old_flags: 0,
            new_flags: THING_AF_NEUTRAL,
            changed_flags: THING_AF_NEUTRAL,
            flags2: false,
        });
    assert_eq!(
        shell.discipline_cast_scheduler_gate(
            22,
            33,
            None,
            Some(100),
            0x08 | 0x20,
            50.0,
            Some(true),
            now
        ),
        Err("hostile_target_inactive")
    );
    assert_eq!(
        shell.discipline_cast_scheduler_gate(22, 33, None, Some(100), 0x08, 50.0, Some(true), now),
        Ok(())
    );
    shell
        .script_runtime
        .as_mut()
        .expect("runtime")
        .world_state
        .apply_command(&re_game::RuntimeWorldCommand::ActorSetFlags {
            actor_guid: 33,
            old_flags: THING_AF_NEUTRAL,
            new_flags: 0,
            changed_flags: THING_AF_NEUTRAL,
            flags2: false,
        });

    shell
        .script_runtime
        .as_mut()
        .expect("runtime")
        .actor_ai_profiles
        .get_mut(&33)
        .expect("target profile")
        .team = Some(2);
    assert_eq!(
        shell.discipline_cast_scheduler_gate(22, 33, None, Some(100), 0x10, 50.0, Some(true), now),
        Ok(())
    );
    shell
        .script_runtime
        .as_mut()
        .expect("runtime")
        .world_state
        .apply_command(&re_game::RuntimeWorldCommand::ActorSetFlags {
            actor_guid: 33,
            old_flags: 0,
            new_flags: THING_AF_TALKTO,
            changed_flags: THING_AF_TALKTO,
            flags2: false,
        });
    assert_eq!(
        shell.discipline_cast_scheduler_gate(
            22,
            33,
            None,
            Some(100),
            0x10 | 0x20,
            50.0,
            Some(true),
            now
        ),
        Ok(())
    );
    assert_eq!(
        shell.discipline_cast_scheduler_gate(22, 33, None, Some(100), 0x08, 50.0, Some(true), now),
        Err("target_not_enemy")
    );

    assert_eq!(
        shell.discipline_cast_scheduler_gate(22, 33, None, Some(100), 0x10, 50.0, Some(false), now),
        Err("insufficient_resource")
    );

    shell
        .discipline_cooldowns
        .insert((22, Some(100)), now + Duration::from_millis(800));
    assert_eq!(
        shell.discipline_cast_scheduler_gate(22, 33, None, Some(100), 0x10, 50.0, Some(true), now),
        Err("discipline_cooldown")
    );
}

#[test]
pub(crate) fn player_discipline_out_of_range_starts_approach_state() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.apply_command(&re_game::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 22 });
    for actor_guid in [22, 33] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 22), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 33), [100.0, 0.0, 0.0]);
    runtime.actor_ai_profiles.insert(
        22,
        ActorAiProfile {
            team: Some(1),
            ..test_actor_ai_profile()
        },
    );
    runtime.actor_ai_profiles.insert(
        33,
        ActorAiProfile {
            team: Some(2),
            ..test_actor_ai_profile()
        },
    );
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        player: Some(test_player_state()),
        ..WindowShell::default()
    };

    assert!(shell.start_actor_discipline_cast(
        0,
        0,
        22,
        33,
        None,
        Some(100),
        3,
        DISCIPLINE_TARGET_ENEMY,
        147,
        10.0f32.to_bits(),
        6,
        5.0f32.to_bits(),
        Some(true),
        800,
    ));
    let pending = shell
        .game_control
        .pending_discipline_approach
        .expect("discipline approach");
    assert_eq!(pending.source_item_guid, 0);
    assert_eq!(pending.actor_guid, 22);
    assert_eq!(pending.target_guid, 33);
    assert_eq!(pending.discipline_name, Some(100));
    assert_eq!(pending.level, 3);
    assert_eq!(shell.game_control.move_target, Some([100.0, 0.0, 0.0]));
    assert!(shell.active_discipline_casts.is_empty());

    shell
        .script_runtime
        .as_mut()
        .expect("runtime")
        .render_positions
        .insert((0, 33), [5.0, 0.0, 0.0]);
    shell.advance_pending_mouse_action();
    assert!(shell.game_control.pending_discipline_approach.is_none());
    assert_eq!(shell.game_control.move_target, None);

    let runtime = shell.script_runtime.as_mut().expect("runtime");
    runtime.render_positions.insert((0, 33), [100.0, 0.0, 0.0]);
    runtime.world_state.seed_thing_flags(33, THING_FLAG_REMOVE);
    assert!(!shell.start_actor_discipline_cast(
        0,
        0,
        22,
        33,
        None,
        Some(100),
        3,
        DISCIPLINE_TARGET_ENEMY,
        147,
        10.0f32.to_bits(),
        6,
        5.0f32.to_bits(),
        Some(true),
        800,
    ));
    assert!(shell.game_control.pending_discipline_approach.is_none());
}

#[test]
pub(crate) fn discipline_carrier_out_of_range_approach_preserves_source_item() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.apply_command(&re_game::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 22 });
    for actor_guid in [22, 33] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.seed_starting_inventory_item(
        22,
        30,
        None,
        re_game::RuntimeThingKind::Item,
        0,
        0,
        ITEM_CATEGORY_DISCIPLINE_CARRIER,
        0,
        0,
        &[],
    );
    world_state.apply_command(&re_game::RuntimeWorldCommand::ActorHoldItem {
        actor_guid: 22,
        item_guid: 30,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 22), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 33), [100.0, 0.0, 0.0]);
    runtime.actor_ai_profiles.insert(
        22,
        ActorAiProfile {
            team: Some(1),
            ..test_actor_ai_profile()
        },
    );
    runtime.actor_ai_profiles.insert(
        33,
        ActorAiProfile {
            team: Some(2),
            ..test_actor_ai_profile()
        },
    );
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        player: Some(test_player_state()),
        ..WindowShell::default()
    };

    assert!(shell.start_actor_discipline_cast(
        0,
        30,
        22,
        33,
        None,
        Some(100),
        0,
        DISCIPLINE_TARGET_ENEMY | DISCIPLINE_TARGET_HEAD,
        147,
        10.0f32.to_bits(),
        6,
        0.0f32.to_bits(),
        Some(true),
        800,
    ));
    let pending = shell
        .game_control
        .pending_discipline_approach
        .expect("carrier discipline approach");
    assert_eq!(pending.source_item_guid, 30);
    assert_eq!(pending.actor_guid, 22);
    assert_eq!(pending.target_guid, 33);
    assert_eq!(pending.level, 0);
}

#[test]
pub(crate) fn discipline_area_cast_uses_position_without_max_distance_gate() {
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(22, 100.0f32.to_bits(), 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 22), [0.0, 0.0, 0.0]);
    let shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };
    let now = Instant::now();
    let far_position = Some([
        10_000.0f32.to_bits(),
        20_000.0f32.to_bits(),
        0.0f32.to_bits(),
    ]);
    assert_eq!(
        shell.discipline_cast_scheduler_gate(
            22,
            0,
            far_position,
            Some(101),
            0x02,
            1.0,
            Some(true),
            now,
        ),
        Ok(())
    );
    assert_eq!(
        shell.discipline_cast_scheduler_gate(22, 0, None, Some(101), 0x02, 1.0, Some(true), now,),
        Err("missing_area_target")
    );
}

#[test]
pub(crate) fn expired_discipline_cast_is_removed_before_perception_tick() {
    let mut shell = WindowShell::default();
    shell.active_discipline_casts.insert(
        22,
        WindowActiveDisciplineCast {
            expires_at: Instant::now() - Duration::from_millis(1),
            motion_mode: 147,
            source_session_index: 0,
            source_item_guid: 0,
            target_guid: 0,
            target_position_bits: None,
            discipline_name: None,
            level: 1,
            flags: 0x01,
            max_distance_bits: 9999.0f32.to_bits(),
        },
    );
    shell.advance_actor_discipline_casts();
    assert!(!shell.active_discipline_casts.contains_key(&22));
}

#[test]
pub(crate) fn actor_stop_action_cancels_active_discipline_without_refunding_cooldown() {
    let mut runtime = GameRuntime::from_world_state(re_game::RuntimeWorldState::default());
    let update = runtime
        .render_update_for_world_command(
            0,
            &re_game::RuntimeWorldCommand::ActorStopAction { actor_guid: 22 },
        )
        .expect("stop action update");
    assert_eq!(
        update,
        ScriptRenderUpdate::ActorActionStopped { actor_guid: 22 }
    );
    let mut shell = WindowShell::default();
    shell.active_discipline_casts.insert(
        22,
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
    shell.discipline_cooldowns.insert((22, Some(100)), cooldown);

    shell.apply_script_render_updates(&[update]);

    assert!(!shell.active_discipline_casts.contains_key(&22));
    assert_eq!(
        shell.discipline_cooldowns.get(&(22, Some(100))),
        Some(&cooldown)
    );
}

#[test]
pub(crate) fn actor_death_cleanup_clears_navigation_and_locomotion_state() {
    let mut runtime = GameRuntime::from_world_state(re_game::RuntimeWorldState::default());
    runtime.actor_nav_paths.insert(
        22,
        ActorNavPath {
            target: [10.0, 0.0, 0.0],
            waypoints: vec![[5.0, 0.0, 0.0]],
            next_waypoint: 0,
        },
    );
    runtime
        .actor_next_search_at
        .insert(22, Instant::now() + Duration::from_secs(1));
    runtime.npc_chase_locomotion.insert(22);
    runtime.party_chase_locomotion.insert(22);
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };

    shell.clear_actor_combat_state(22);

    let runtime = shell.script_runtime.as_ref().expect("runtime");
    assert!(!runtime.actor_nav_paths.contains_key(&22));
    assert!(!runtime.actor_next_search_at.contains_key(&22));
    assert!(!runtime.npc_chase_locomotion.contains(&22));
    assert!(!runtime.party_chase_locomotion.contains(&22));
}

#[test]
pub(crate) fn actor_death_cleanup_cancels_active_discipline_without_refunding_cooldown() {
    let mut shell = WindowShell::default();
    shell.active_discipline_casts.insert(
        22,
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
    shell.discipline_cooldowns.insert((22, Some(100)), cooldown);

    shell.clear_actor_combat_state(22);

    assert!(!shell.active_discipline_casts.contains_key(&22));
    assert_eq!(
        shell.discipline_cooldowns.get(&(22, Some(100))),
        Some(&cooldown)
    );
}

#[test]
pub(crate) fn runtime_nad_replacement_preserves_mouth_shapes() {
    let base = re_scene::ModelAnimationUpload {
        mouth_shapes: vec![re_scene::ModelAnimationMouthShapeUpload {
            shape: 'c',
            bone_index: 2,
            rotation: [1.0, 2.0, 3.0],
            translation: [4.0, 5.0, 6.0],
            has_translation: true,
        }],
        ..re_scene::ModelAnimationUpload::default()
    };
    let animation = re_formats::NadAnimation {
        name: "attack".to_owned(),
        version: re_formats::NAD_VERSION_3,
        flags: 0,
        duration_frames: 10.0,
        tracks: Vec::new(),
        tags: Vec::new(),
    };

    let replaced =
        model_animation_upload_from_nad(&base, "actor.nms", "attack", "slash.nad", animation);

    assert_eq!(replaced.mouth_shapes, base.mouth_shapes);
}

#[test]
pub(crate) fn readable_item_event_opens_one_modal_until_closed() {
    let mut table = re_formats::parse_ntx(
            "test.ntx",
            b"<TEXT First>\n<TITLE First title>\n<P>\nFirst body\n</TEXT>\n<TEXT Second>\n<TITLE Second title>\n<P>\nSecond body\n</TEXT>\n",
        )
        .expect("ntx");
    let first = table.texts.remove(0);
    let second = table.texts.remove(0);
    let mut shell = WindowShell::default();

    shell.apply_local_script_sequence_event_effects(&[ScriptSequenceEvent::ReadText {
        owner_guid: 6,
        thing_guid: 200,
        text: first.clone(),
    }]);
    assert_eq!(shell.read_text, Some(first.clone()));
    assert_eq!(shell.read_text_script_guid, 0);
    assert_eq!(shell.read_text_owner_guid, 6);

    shell.apply_local_script_sequence_event_effects(&[ScriptSequenceEvent::ReadText {
        owner_guid: 6,
        thing_guid: 201,
        text: second,
    }]);
    assert_eq!(shell.read_text, Some(first));

    shell.close_read_text();
    assert!(shell.read_text.is_none());
    assert_eq!(shell.read_text_script_guid, 0);
    assert_eq!(shell.read_text_owner_guid, 0);
}

#[test]
pub(crate) fn limp_motion_resolution_falls_back_to_walk_entry() {
    let mut shell = WindowShell::default();
    shell.scene_upload = Some(re_scene::RenderSceneUpload {
        drawables: vec![re_scene::ModelUploadDrawable {
            thing_guid: 5,
            motion_set: Some(re_scene::ModelMotionSetUpload {
                name: "actor".to_owned(),
                motions: vec![re_scene::ModelMotionEntryUpload {
                    mode: "walk".to_owned(),
                    animation_name: "walk_anim".to_owned(),
                    ..Default::default()
                }],
            }),
            ..Default::default()
        }],
        ..Default::default()
    });

    let resolution = shell.resolve_render_thing_motion_mode(5, MOTION_LIMP);
    assert_eq!(resolution.mode_name, "limp");
    assert_eq!(resolution.entry_mode, "walk");
    assert_eq!(resolution.animation_name, "walk_anim");
}

#[test]
pub(crate) fn player_head_motion_resolves_separate_motion_set() {
    let mut shell = WindowShell::default();
    shell.scene_upload = Some(re_scene::RenderSceneUpload {
        drawables: vec![
            re_scene::ModelUploadDrawable {
                thing_guid: 5,
                motion_set: Some(re_scene::ModelMotionSetUpload {
                    name: "Christof.nms".to_owned(),
                    motions: vec![re_scene::ModelMotionEntryUpload {
                        mode: "stand".to_owned(),
                        animation_name: "body_stand".to_owned(),
                        ..Default::default()
                    }],
                }),
                ..Default::default()
            },
            re_scene::ModelUploadDrawable {
                thing_guid: 5,
                motion_set: Some(re_scene::ModelMotionSetUpload {
                    name: "ChristofDaHead.nms".to_owned(),
                    motions: vec![re_scene::ModelMotionEntryUpload {
                        mode: "stand".to_owned(),
                        animation_name: "head_stand".to_owned(),
                        ..Default::default()
                    }],
                }),
                ..Default::default()
            },
        ],
        ..Default::default()
    });

    let body = shell.resolve_render_drawable_motion_mode(0, MOTION_STAND);
    let head = shell.resolve_render_drawable_motion_mode(1, MOTION_STAND);
    assert_eq!(body.motion_set_name, "Christof.nms");
    assert_eq!(body.animation_name, "body_stand");
    assert_eq!(head.motion_set_name, "ChristofDaHead.nms");
    assert_eq!(head.animation_name, "head_stand");
    assert_eq!(body.motion_set_mode, MOTION_STAND);
    assert_eq!(head.motion_set_mode, MOTION_STAND);
}

#[test]
fn scene_title_key_names_the_scene_played_over_a_location() {
    assert_eq!(
        scene_title_key("p1_cnvt.nsd+scenes/CNVT_3_1.nsd").as_deref(),
        Some("cnvt_3_1s")
    );
    assert_eq!(scene_title_key("p1_cnvt.nsd"), None);
}

#[test]
fn scene_title_fades_in_holds_and_fades_out() {
    let at = |ms| scene_title_alpha(std::time::Duration::from_millis(ms));
    assert_eq!(at(0), Some(0.0));
    assert_eq!(at(1_000), Some(0.5));
    assert_eq!(at(4_000), Some(1.0));
    assert_eq!(at(7_000), Some(0.5));
    assert_eq!(at(8_000), None);
}

#[test]
fn released_camera_sits_behind_the_player_looking_down() {
    let mut player = test_player_state();
    player.controller.yaw_radians = 1.0;
    let mut camera = re_scene::SceneDebugCamera::from_bounds(None);
    camera.yaw_radians = -2.0;
    camera.pitch_radians = -0.4;

    place_camera_behind_player(&mut camera, Some(&player), PLAYER_CAMERA_RELEASE_DISTANCE);

    let eye_offset = camera.eye_offset();
    let player_forward = glam::Vec2::new(-1.0f32.cos(), -1.0f32.sin());
    assert!(glam::Vec2::new(eye_offset.x, eye_offset.y).dot(player_forward) < 0.0);
    assert!(eye_offset.z > 0.0);
    assert_eq!(camera.distance, PLAYER_CAMERA_RELEASE_DISTANCE);
    let position = player.controller.position;
    assert_eq!(
        camera.target,
        [
            position[0],
            position[1],
            position[2] + re_input::PLAYER_CAMERA_AIM_HEIGHT
        ]
    );
}

#[test]
fn a_camera_against_a_wall_holds_still() {
    // A wall across the view, 200 units behind what the camera looks at.
    let wall = [
        [200.0, -900.0, -900.0],
        [200.0, 900.0, -900.0],
        [200.0, 0.0, 900.0],
    ];
    let mut mesh = re_game::WorldCollisionMesh::from_indexed_vertices(&wall, &[0, 1, 2]);
    mesh.set_view_planes(vec![Some([-1.0, 0.0, 0.0, -200.0])]);
    for frames_per_second in [30.0, 60.0, 144.0, 500.0] {
        let mut camera = re_scene::SceneDebugCamera::from_bounds(None);
        camera.target = [0.0; 3];
        camera.yaw_radians = 0.0;
        camera.pitch_radians = 0.0;
        camera.distance = 50.0;
        for frame in 0..1000 {
            follow_at_distance(&mut camera, 354.0, 1.0 / frames_per_second, Some(&mesh));
            let settled = frame as f32 / frames_per_second > 0.3;
            assert!(
                !settled || (camera.distance - 190.0).abs() < 0.001,
                "{} at {frames_per_second} frames a second",
                camera.distance
            );
        }
        // Once nothing is in the way it eases back out.
        follow_at_distance(&mut camera, 354.0, 0.1, None);
        assert!((camera.distance - 290.0).abs() < 0.01);
    }
}

#[test]
pub(crate) fn a_motion_played_over_an_action_waits_until_the_action_ends() {
    let mut runtime = GameRuntime::from_world_state(re_game::RuntimeWorldState::default());
    runtime.play_actor_motion_set_mode(22, 140, false, 30.0);
    let update = runtime
        .render_update_for_world_command(
            0,
            &re_game::RuntimeWorldCommand::ThingStopAction { thing_guid: 22 },
        )
        .expect("stop action update");
    assert_eq!(
        update,
        ScriptRenderUpdate::ModelActionStopped { thing_guid: 22 }
    );
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };
    shell.combat.shown_actions.insert(
        22,
        WindowShownAction {
            thing_guid: 22,
            ends_at: Some(Instant::now()),
            started_at_ms: 0,
            motion_snapshots: Vec::new(),
            pending_motion: None,
        },
    );

    assert!(shell.play_scripted_motion_set_mode(22, 3, true, 1.0));
    assert_eq!(
        shell
            .combat
            .shown_actions
            .get(&22)
            .and_then(|action| action.pending_motion),
        Some((3, 1.0))
    );

    // The clip has run out, so the action ends and the thing is left with its motion.
    shell.advance_shown_actions();
    assert!(shell.combat.shown_actions.is_empty());
    assert!(
        shell
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.thing(22))
            .is_some_and(|thing| thing.action.is_none())
    );
}

#[test]
pub(crate) fn a_model_with_its_motion_stopped_drops_to_its_rest_pose() {
    let mut runtime = GameRuntime::from_world_state(re_game::RuntimeWorldState::default());
    let update = runtime
        .render_update_for_world_command(
            0,
            &re_game::RuntimeWorldCommand::ThingStopMotion { thing_guid: 22 },
        )
        .expect("stop motion update");
    assert_eq!(
        update,
        ScriptRenderUpdate::ModelMotionStopped { thing_guid: 22 }
    );
    runtime
        .world_state
        .apply_command(&re_game::RuntimeWorldCommand::ThingStopMotion { thing_guid: 22 });
    // The model is not frozen: it has a pose of its own to show.
    assert!(!frozen_model_animation_thing_guids(&runtime).contains(&22));

    let playing = re_scene::ModelAnimationUpload {
        name: "set:stand:clip".to_owned(),
        duration_ms: 40.0,
        event_tags: vec![re_scene::ModelAnimationEventUpload {
            frame: 3.0,
            tag_type: 1,
        }],
        tracks: vec![re_scene::ModelAnimationTrackUpload::default()],
        bones: vec![re_scene::ModelAnimationBoneUpload::default()],
        ..re_scene::ModelAnimationUpload::default()
    };
    let rest = rest_pose_animation(&playing, false);
    assert!(rest.tracks.is_empty() && rest.event_tags.is_empty());
    assert_eq!(rest.bones, playing.bones);
    assert!(rest.no_fade_in);
    assert!(!rest_pose_animation(&playing, true).no_fade_in);
}

#[test]
pub(crate) fn the_players_walk_waits_under_an_action() {
    let mut player = test_player_state();
    player.visual = Some(WindowPlayerVisualState {
        thing_index: 0,
        thing_guid: 22,
        position: [0.0; 3],
        yaw_degrees: 0.0,
        motion_mode: MOTION_STAND,
        motion_speed: 1.0,
    });
    let mut shell = WindowShell {
        player: Some(player),
        ..WindowShell::default()
    };
    shell.combat.shown_actions.insert(
        22,
        WindowShownAction {
            thing_guid: 22,
            ends_at: None,
            started_at_ms: 0,
            motion_snapshots: Vec::new(),
            pending_motion: None,
        },
    );

    assert!(shell.set_player_visual_motion_mode(MOTION_WALK, 1.0));
    assert_eq!(
        shell
            .combat
            .shown_actions
            .get(&22)
            .and_then(|action| action.pending_motion),
        Some((MOTION_WALK, 1.0))
    );
    assert_eq!(
        shell
            .player
            .as_ref()
            .and_then(|player| player.visual)
            .map(|visual| visual.motion_mode),
        Some(MOTION_WALK)
    );
}

/// A player walking, under an action that keeps what their motion is to be.
fn shell_with_walking_player() -> WindowShell {
    let mut player = test_player_state();
    player.visual = Some(WindowPlayerVisualState {
        thing_index: 0,
        thing_guid: 22,
        position: [0.0; 3],
        yaw_degrees: 0.0,
        motion_mode: MOTION_WALK,
        motion_speed: 1.0,
    });
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.apply_command(&re_game::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 22 });
    let mut shell = WindowShell {
        player: Some(player),
        camera: Some(re_scene::SceneDebugCamera::from_bounds(None)),
        script_runtime: Some(GameRuntime::from_world_state(world_state)),
        ..WindowShell::default()
    };
    shell.combat.shown_actions.insert(
        22,
        WindowShownAction {
            thing_guid: 22,
            ends_at: None,
            started_at_ms: 0,
            motion_snapshots: Vec::new(),
            pending_motion: None,
        },
    );
    shell
}

fn player_motion(shell: &WindowShell) -> Option<i32> {
    let visual = shell.player.as_ref()?.visual?;
    Some(visual.motion_mode)
}

#[test]
pub(crate) fn the_menu_leaves_a_walk_to_go_on() {
    let mut shell = shell_with_walking_player();
    shell.current_request = Some(WindowLoadRequest::Scene("test.nsd".into()));
    shell.game_control.move_target = Some([500.0, 0.0, 0.0]);
    shell.toggle_escape_menu();
    assert!(shell.escape_menu.is_some());
    // No time passes under the menu.
    shell.game_frame_dt = 0.0;
    shell.apply_keyboard_camera_motion();
    shell.toggle_escape_menu();
    assert!(shell.escape_menu.is_none());
    assert_eq!(shell.game_control.move_target, Some([500.0, 0.0, 0.0]));
    assert_eq!(player_motion(&shell), Some(MOTION_WALK));
}

#[test]
pub(crate) fn a_player_whose_walk_was_called_off_stands() {
    for camera_taken in [false, true] {
        let mut shell = shell_with_walking_player();
        shell.script_camera_owned = camera_taken;
        shell.game_frame_dt = 0.0;
        shell.apply_keyboard_camera_motion();
        assert_eq!(player_motion(&shell), Some(MOTION_WALK));
        shell.game_frame_dt = 0.02;
        shell.apply_keyboard_camera_motion();
        assert_eq!(player_motion(&shell), Some(MOTION_STAND));
    }
}

#[test]
pub(crate) fn a_motion_a_script_gave_the_player_is_left_alone() {
    let mut shell = shell_with_walking_player();
    shell.play_scripted_motion_set_mode(22, MOTION_RUN, true, 1.0);
    shell.game_frame_dt = 0.02;
    shell.apply_keyboard_camera_motion();
    let action = shell.combat.shown_actions.get(&22).expect("action");
    assert_eq!(action.pending_motion, Some((MOTION_RUN, 1.0)));
}

#[test]
pub(crate) fn a_player_who_opens_a_scene_in_an_action_stands_under_it() {
    let mut player = test_player_state();
    player.visual = Some(WindowPlayerVisualState {
        thing_index: 0,
        thing_guid: 22,
        position: [0.0; 3],
        yaw_degrees: 0.0,
        motion_mode: 0,
        motion_speed: 0.0,
    });
    let mut shell = WindowShell {
        player: Some(player),
        ..WindowShell::default()
    };
    shell.combat.shown_actions.insert(
        22,
        WindowShownAction {
            thing_guid: 22,
            ends_at: None,
            started_at_ms: 0,
            motion_snapshots: Vec::new(),
            pending_motion: None,
        },
    );

    shell.seed_default_player_motion_if_unscripted();
    assert_eq!(
        shell
            .combat
            .shown_actions
            .get(&22)
            .and_then(|action| action.pending_motion),
        Some((MOTION_STAND, COMBAT_MOTION_SPEED))
    );
}

#[test]
pub(crate) fn a_weapon_change_under_an_action_leaves_the_action_and_queues_the_motion() {
    let mut runtime = GameRuntime::from_world_state(re_game::RuntimeWorldState::default());
    runtime.play_actor_motion_set_mode(22, 3, true, 30.0);
    runtime.play_actor_motion_set_mode(22, 140, false, 30.0);
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };
    shell.combat.shown_actions.insert(
        22,
        WindowShownAction {
            thing_guid: 22,
            ends_at: None,
            started_at_ms: 0,
            motion_snapshots: Vec::new(),
            pending_motion: None,
        },
    );

    shell.defer_motion_after_weapon_change(22, 22);

    assert_eq!(
        shell
            .combat
            .shown_actions
            .get(&22)
            .and_then(|action| action.pending_motion),
        Some((3, 1.0))
    );
}

#[test]
fn a_thing_turned_then_moved_turns_about_where_the_move_leaves_it() {
    let updates = [
        ScriptRenderUpdate::RotatePivot {
            thing_index: 4,
            thing_handle: 63,
            pivot: [100.0, 0.0, 0.0],
            rotation_degrees: [0.0, 0.0, 30.0],
        },
        ScriptRenderUpdate::Translate {
            thing_index: 4,
            thing_handle: 63,
            from: [100.0, 0.0, 0.0],
            to: [103.0, 4.0, 0.0],
        },
        ScriptRenderUpdate::Translate {
            thing_index: 7,
            thing_handle: 64,
            from: [0.0; 3],
            to: [50.0, 0.0, 0.0],
        },
        ScriptRenderUpdate::RotatePivot {
            thing_index: 7,
            thing_handle: 64,
            pivot: [50.0, 0.0, 0.0],
            rotation_degrees: [0.0, 0.0, -10.0],
        },
    ];

    assert_eq!(
        rotations_after_translations(&updates),
        vec![
            (4, [103.0, 4.0, 0.0], [0.0, 0.0, 30.0]),
            (7, [50.0, 0.0, 0.0], [0.0, 0.0, -10.0]),
        ]
    );
}

#[test]
fn a_model_already_where_its_thing_stands_is_moved_no_further() {
    let updates = [
        ScriptRenderUpdate::RotatePivot {
            thing_index: 4,
            thing_handle: 63,
            pivot: [100.0, 0.0, 0.0],
            rotation_degrees: [0.0, 0.0, 30.0],
        },
        ScriptRenderUpdate::Translate {
            thing_index: 4,
            thing_handle: 63,
            from: [100.0, 0.0, 0.0],
            to: [150.0, 40.0, 0.0],
        },
        ScriptRenderUpdate::Translate {
            thing_index: 7,
            thing_handle: 64,
            from: [0.0; 3],
            to: [50.0, 0.0, 0.0],
        },
    ];
    let standing = |thing_index: usize, _| {
        (thing_index == 4).then_some(([150.0, 40.0, 0.0], Some([0.0, 0.0, 30.0])))
    };

    // Moved and turned as told, and a thing nothing is known of by as much as the update says.
    assert_eq!(
        model_moves(&updates, standing, |_| Some((
            [100.0, 0.0, 0.0],
            Some([0.0; 3])
        ))),
        (
            vec![(4, [50.0, 40.0, 0.0]), (7, [50.0, 0.0, 0.0])],
            vec![(4, [150.0, 40.0, 0.0], [0.0, 0.0, 30.0])]
        )
    );
    // A scene built anew in between has it there already.
    assert_eq!(
        model_moves(&updates[..2], standing, |_| Some((
            [150.0, 40.0, 0.0],
            Some([0.0, 0.0, 30.0])
        ))),
        (vec![(4, [0.0; 3])], vec![(4, [150.0, 40.0, 0.0], [0.0; 3])])
    );
}

#[test]
fn the_driven_player_model_is_left_to_the_controller() {
    assert!(player_model_follows_controller(9_999_000, 9_999_000, true));
    // A player the controller has let go of is moved as a model of its own.
    assert!(!player_model_follows_controller(
        9_999_000, 9_999_000, false
    ));
    assert!(!player_model_follows_controller(1_000_001, 9_999_000, true));
    assert!(!player_model_follows_controller(0, 0, true));
}

#[test]
fn a_conversation_hides_the_status_bar_and_holds_the_player() {
    let mut shell = WindowShell::default();
    shell.current_request = Some(WindowLoadRequest::Scene("test.nsd".to_owned()));
    shell.inventory_open = true;
    shell.game_control.move_target = Some([100.0, 0.0, 0.0]);
    assert!(shell.status_bar_shown());

    shell.apply_local_script_sequence_event_effects(&[ScriptSequenceEvent::ConversationUiOpen]);
    assert!(!shell.status_bar_shown());
    assert!(!shell.inventory_open);
    assert_eq!(shell.game_control.move_target, None);

    shell.apply_local_script_sequence_event_effects(&[ScriptSequenceEvent::ConversationUiClose]);
    assert!(shell.status_bar_shown());
}

#[test]
fn spoken_lines_go_into_the_subtitle_box_under_their_speaker() {
    let mut shell = WindowShell::default();
    shell.rollover_large_font = Some(re_ui::RolloverBitmapFont {
        nominal_height: 12,
        bitmap_width: 1,
        bitmap_height: 1,
        glyphs: [re_ui::RolloverBitmapGlyph {
            advance: 6,
            ..re_ui::RolloverBitmapGlyph::default()
        }; 256],
        bitmap: vec![0],
    });
    shell
        .voice_subtitle_catalog
        .insert("anezka_1".to_owned(), "Thy wound!".to_owned());
    let voice = |speaker_name: &str| ScriptSequenceEvent::ConversationVoice {
        voice_key: "Anezka_1".to_owned(),
        volume_percent: 75,
        speaker_guid: 62,
        speaker_name: speaker_name.to_owned(),
    };

    shell.apply_local_script_sequence_event_effects(&[
        ScriptSequenceEvent::ConversationUiOpen,
        voice("Anezka"),
    ]);
    let frame = shell
        .conversation_overlay_frame()
        .expect("conversation shown");
    assert_eq!(
        frame
            .subtitle_lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>(),
        vec!["<Anezka> Thy wound!"]
    );
    assert!(!frame.choices_shown);

    // A new conversation starts with an empty box.
    shell.apply_local_script_sequence_event_effects(&[ScriptSequenceEvent::ConversationUiClose]);
    assert!(shell.conversation_overlay_frame().is_none());
    shell.apply_local_script_sequence_event_effects(&[ScriptSequenceEvent::ConversationUiOpen]);
    assert!(shell.conversation_subtitles.is_empty());
}

#[test]
fn only_a_walk_over_the_ground_can_be_hurried() {
    let mut control = WindowControlState::default();
    assert!(control.walk_runs(50.0, true));
    assert!(!control.walk_runs(299.0, false));
    assert!(control.walk_runs(300.0, false));

    control.pending_pickup_item = Some(7);
    assert!(!control.walk_runs(300.0, true));
    assert!(control.walk_runs(301.0, false));

    control.pending_pickup_item = None;
    control.pending_attack_target = Some(7);
    assert!(control.walk_runs(50.0, false));

    // What it walks up to moving off does not change its pace.
    control.move_target = Some([1.0, 0.0, 0.0]);
    control.move_pace = Some(([1.0, 0.0, 0.0], true));
    control.aim_walk_at([2.0, 0.0, 0.0]);
    assert_eq!(control.move_pace, Some(([2.0, 0.0, 0.0], true)));
}
