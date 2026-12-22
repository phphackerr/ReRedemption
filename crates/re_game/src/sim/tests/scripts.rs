//! Tests: script sessions, callbacks, sequences, timers, teleporters and regions.

use super::*;

#[test]
pub(crate) fn sequence_advance_prepare_applies_scene_override_before_modal_and_preserves_target() {
    let mut sequence = crate::RuntimeSequenceState {
        setup_advance: Some(crate::RuntimeSequenceSetupAdvanceState {
            location: Some(11),
            scene: Some(22),
            entrance_num: 3,
        }),
        ..crate::RuntimeSequenceState::default()
    };

    prepare_sequence_advance_state(&mut sequence, true);

    assert_eq!(sequence.changed_scenes.get(&Some(11)), Some(&Some(22)));
    assert_eq!(
        sequence.setup_advance,
        Some(crate::RuntimeSequenceSetupAdvanceState {
            location: Some(11),
            scene: None,
            entrance_num: 3,
        })
    );
}

#[test]
pub(crate) fn region_candidates_follow_authored_thing_order_not_handle_order() {
    let make_hit = |thing_index: usize, thing_handle: u32, sector_links: Vec<u32>| InteractionHit {
        interactable: Interactable {
            session_index: 0,
            scene_path: "test.nsd".to_owned(),
            thing_handle,
            thing_index,
            class_names: Vec::new(),
            callbacks: BTreeSet::from(["entered".to_owned(), "exited".to_owned()]),
            position: [0.0; 3],
            trigger_bounds: None,
            region_volume: Some(RegionVolume {
                thing_guid: thing_handle as i32,
                origin: [0.0; 3],
                rotation_degrees: [0.0; 3],
                sector_links,
                planes: vec![RegionPlane {
                    normal: [1.0, 0.0, 0.0],
                    distance: 1.0,
                }],
            }),
        },
        distance: 0.0,
    };

    let mut candidates = vec![
        (true, make_hit(9, 1, vec![4])),
        (true, make_hit(2, 99, vec![4])),
    ];
    sort_region_candidates(&mut candidates);
    assert_eq!(
        candidates
            .iter()
            .map(|(_, hit)| hit.interactable.thing_handle)
            .collect::<Vec<_>>(),
        vec![99, 1]
    );
}

#[test]
pub(crate) fn region_sector_change_exits_old_only_regions_in_old_slot_order() {
    let make_hit = |thing_index: usize, thing_handle: u32, sector_links: Vec<u32>| InteractionHit {
        interactable: Interactable {
            session_index: 0,
            scene_path: "test.nsd".to_owned(),
            thing_handle,
            thing_index,
            class_names: Vec::new(),
            callbacks: BTreeSet::from(["exited".to_owned()]),
            position: [0.0; 3],
            trigger_bounds: None,
            region_volume: Some(RegionVolume {
                thing_guid: thing_handle as i32,
                origin: [0.0; 3],
                rotation_degrees: [0.0; 3],
                sector_links,
                planes: Vec::new(),
            }),
        },
        distance: 0.0,
    };
    let mut candidates = vec![
        (false, make_hit(8, 10, vec![3])),
        (true, make_hit(5, 20, vec![3, 4])),
        (false, make_hit(1, 30, vec![3])),
        (true, make_hit(7, 40, vec![4])),
    ];
    sort_region_candidates(&mut candidates);
    let previous_inside = BTreeSet::from([(0, 10), (0, 20), (0, 30)]);
    let exits = region_old_only_exit_hits(&candidates, &previous_inside, 3, 4);
    assert_eq!(
        exits
            .iter()
            .map(|hit| hit.interactable.thing_handle)
            .collect::<Vec<_>>(),
        vec![30, 10]
    );
}

#[test]
pub(crate) fn sequence_exit_state_persists_teleporter_endpoints_across_scene_runtime() {
    let mut world = crate::RuntimeWorldState::default();
    world.apply_command(&crate::RuntimeWorldCommand::SequenceCreateTeleporter {
        creator_guid: 22,
        in_guid: 100,
        out_guid: 101,
        in_location: 1,
        out_location: 7,
        portal_entrance: 9,
        expire_time: 5000,
        flags: 0x103,
    });
    let runtime = GameRuntime::from_world_state(world);
    let mut sequence_state = SequenceExitState::default();
    sequence_state.apply_script_runtime(&runtime);

    assert_eq!(
        sequence_state.teleporter_endpoints.get(&100),
        Some(&PersistentTeleporterEndpoint {
            creator_guid: 22,
            paired_guid: 101,
            location: 1,
            destination_location: 7,
            direction: false,
            portal_entrance: 9,
            template_name: None,
            position_bits: None,
            orientation_bits: None,
            collide_type: 0,
            collide_radius_bits: 0,
            collide_height_bits: 0,
            expire_time: 5000,
            flags: 0x103,
        })
    );
    assert_eq!(
        sequence_state.teleporter_endpoints.get(&101),
        Some(&PersistentTeleporterEndpoint {
            creator_guid: 22,
            paired_guid: 100,
            location: 7,
            destination_location: 1,
            direction: true,
            portal_entrance: 9,
            template_name: None,
            position_bits: None,
            orientation_bits: None,
            collide_type: 0,
            collide_radius_bits: 0,
            collide_height_bits: 0,
            expire_time: 5000,
            flags: 0x103,
        })
    );

    let mut reloaded_world = crate::RuntimeWorldState::default();
    sequence_state.seed_runtime_world(&mut reloaded_world);
    assert_eq!(
        reloaded_world.sequence.teleporter_destinations.get(&100),
        Some(&101)
    );
    assert_eq!(
        reloaded_world.sequence.teleporter_destinations.get(&101),
        Some(&100)
    );
    assert_eq!(
        reloaded_world.sequence.teleporter_flags.get(&100),
        Some(&0x103)
    );

    reloaded_world.apply_command(&crate::RuntimeWorldCommand::SequenceClearTeleporter {
        endpoint_guid: 100,
        paired_guid: 101,
    });
    let cleared_runtime = GameRuntime::from_world_state(reloaded_world);
    sequence_state.apply_script_runtime(&cleared_runtime);
    assert!(sequence_state.teleporter_endpoints.is_empty());
}

#[test]
pub(crate) fn teleporter_target_requires_live_world_prop_and_runtime_transform() {
    let mut world = crate::RuntimeWorldState::default();
    world.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 100,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 101,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world.seed_thing_kind(100, crate::RuntimeThingKind::Prop);
    world.seed_thing_kind(101, crate::RuntimeThingKind::Prop);
    world.apply_command(&crate::RuntimeWorldCommand::SequenceCreateTeleporter {
        creator_guid: 22,
        in_guid: 100,
        out_guid: 101,
        in_location: 1,
        out_location: 7,
        portal_entrance: 9,
        expire_time: 0,
        flags: 0,
    });
    world.things.get_mut(&100).unwrap().position_bits =
        Some([30.0f32.to_bits(), 40.0f32.to_bits(), 0.0f32.to_bits()]);
    let mut runtime = GameRuntime::from_world_state(world);

    let target = runtime
        .teleporter_target_for_guid(100, [0.0, 0.0, 0.0])
        .expect("live teleporter target");
    assert_eq!(target.teleporter_guid, 100);
    assert_eq!(target.position, [30.0, 40.0, 0.0]);
    assert!((target.distance - 50.0).abs() < 0.001);

    runtime.world_state.things.get_mut(&100).unwrap().removed = true;
    assert!(
        runtime
            .teleporter_target_for_guid(100, [0.0, 0.0, 0.0])
            .is_none()
    );
}

#[test]
pub(crate) fn render_position_seeding_uses_script_layer_offset() {
    let render_positions_by_index =
        BTreeMap::from([(105, [10.0, 20.0, 30.0]), (106, [40.0, 50.0, 60.0])]);
    let mut render_positions = BTreeMap::from([((2, 6), [1.0, 2.0, 3.0])]);

    seed_render_vectors_for_script_layer(
        2,
        100,
        8,
        &Default::default(),
        &render_positions_by_index,
        &mut render_positions,
    );

    // Handles are global across layers: render thing index + 1.
    assert_eq!(render_positions.get(&(2, 6)), Some(&[1.0, 2.0, 3.0]));
    assert_eq!(render_positions.get(&(2, 106)), Some(&[10.0, 20.0, 30.0]));
    assert_eq!(render_positions.get(&(2, 107)), Some(&[40.0, 50.0, 60.0]));
    assert_eq!(render_positions.get(&(2, 7)), None);
}

#[test]
fn rebased_scene_plan_handles_follow_the_layer_offset() {
    let mut plan = CodexSceneScriptPlan {
        scene_name: "overlay".to_owned(),
        thing_count: 3,
        thing_handles: Vec::new(),
        cast_id_bindings: vec![crate::CodexSceneCastIdBinding {
            cast_id: "guard".to_owned(),
            thing_index: 1,
            thing_handle: 2,
        }],
        thing_template_names: Vec::new(),
        thing_description_keys: Vec::new(),
        thing_frame_positions: Vec::new(),
        thing_frame_aux_vectors: Vec::new(),
        script_bindings: vec![CodexSceneScriptBinding {
            scene_name: "overlay".to_owned(),
            thing_index: 2,
            thing_handle: 3,
            class_name: "WalkCycle".to_owned(),
            source: CodexSceneScriptSource::TemplateRecord,
            constructor_descriptor: None,
            constructor_args: vec![crate::CodexSceneConstructorArg::SceneThing {
                thing_index: 0,
                thing_handle: 1,
                class_name: "WalkCycle".to_owned(),
            }],
            callbacks: Vec::new(),
        }],
        codex_param_candidate_count: 0,
        template_record_candidate_count: 0,
        unresolved_candidate_count: 0,
    };

    plan.rebase_thing_handles(40);

    assert_eq!(plan.thing_handle(0), 41);
    assert_eq!(plan.cast_id_bindings[0].thing_handle, 42);
    assert_eq!(plan.script_bindings[0].thing_handle, 43);
    assert_eq!(
        plan.script_bindings[0].constructor_args[0],
        crate::CodexSceneConstructorArg::SceneThing {
            thing_index: 0,
            thing_handle: 41,
            class_name: "WalkCycle".to_owned(),
        }
    );
    // Local indices are untouched; rebasing again is relative to the current base.
    assert_eq!(plan.script_bindings[0].thing_index, 2);
    plan.rebase_thing_handles(0);
    assert_eq!(plan.script_bindings[0].thing_handle, 3);
}

#[test]
pub(crate) fn shield_enable_command_emits_channel_visibility_update() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    for enable in [false, true] {
        assert_eq!(
            runtime.render_update_for_world_command(
                0,
                &crate::RuntimeWorldCommand::ActorEnableShield {
                    actor_guid: 22,
                    enable,
                },
            ),
            Some(ScriptRenderUpdate::ActorShieldVisibilitySet { actor_guid: 22 })
        );
    }
}

#[test]
pub(crate) fn armor_enable_command_emits_channel_visibility_update() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(22, crate::RuntimeThingKind::Actor);
    let mut runtime = GameRuntime::from_world_state(world);

    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorEnableArmor {
            actor_guid: 22,
            enable: false,
        });
    assert!(runtime.actor_armor_render_hidden(22));
    assert_eq!(
        runtime.render_update_for_world_command(
            0,
            &crate::RuntimeWorldCommand::ActorEnableArmor {
                actor_guid: 22,
                enable: false,
            },
        ),
        Some(ScriptRenderUpdate::ActorArmorVisibilitySet { actor_guid: 22 })
    );

    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorEnableArmor {
            actor_guid: 22,
            enable: true,
        });
    assert!(!runtime.actor_armor_render_hidden(22));
    assert_eq!(
        runtime.render_update_for_world_command(
            0,
            &crate::RuntimeWorldCommand::ActorEnableArmor {
                actor_guid: 22,
                enable: true,
            },
        ),
        Some(ScriptRenderUpdate::ActorArmorVisibilitySet { actor_guid: 22 })
    );
}

#[test]
pub(crate) fn script_binding_ownership_includes_constructor_scene_things() {
    let binding = crate::CodexSceneScriptBinding {
        scene_name: "CNVT_3_1".to_owned(),
        thing_index: 2,
        thing_handle: 3,
        class_name: "CNVT_3_1".to_owned(),
        source: crate::CodexSceneScriptSource::CodexParam,
        constructor_descriptor: None,
        constructor_args: vec![crate::CodexSceneConstructorArg::SceneThing {
            thing_index: 4,
            thing_handle: 5,
            class_name: "CodexItem".to_owned(),
        }],
        callbacks: Vec::new(),
    };

    assert!(codex_script_binding_explicitly_owns_thing_handle(
        &binding, 3
    ));
    assert!(codex_script_binding_explicitly_owns_thing_handle(
        &binding, 5
    ));
    assert!(!codex_script_binding_explicitly_owns_thing_handle(
        &binding, 6
    ));
}

#[test]
pub(crate) fn window_interactables_keep_pointer_and_touch_callbacks() {
    let plan = CodexSceneScriptPlan {
        scene_name: "test_scene.nsd".to_owned(),
        thing_count: 3,
        thing_frame_positions: vec![
            vec![[1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()]],
            vec![[8.0f32.to_bits(), 9.0f32.to_bits(), 10.0f32.to_bits()]],
            vec![[16.0f32.to_bits(), 17.0f32.to_bits(), 18.0f32.to_bits()]],
        ],
        script_bindings: vec![
            CodexSceneScriptBinding {
                scene_name: "test_scene.nsd".to_owned(),
                thing_index: 0,
                thing_handle: 10,
                class_name: "DoorA".to_owned(),
                source: CodexSceneScriptSource::CodexParam,
                constructor_descriptor: None,
                constructor_args: Vec::new(),
                callbacks: vec![CodexSceneCallback {
                    name: "clicked".to_owned(),
                    descriptor: "(III)V".to_owned(),
                    table_offset: 4,
                }],
            },
            CodexSceneScriptBinding {
                scene_name: "test_scene.nsd".to_owned(),
                thing_index: 0,
                thing_handle: 10,
                class_name: "DoorAlias".to_owned(),
                source: CodexSceneScriptSource::TemplateRecord,
                constructor_descriptor: None,
                constructor_args: Vec::new(),
                callbacks: vec![CodexSceneCallback {
                    name: "entered".to_owned(),
                    descriptor: "(III)V".to_owned(),
                    table_offset: 8,
                }],
            },
            CodexSceneScriptBinding {
                scene_name: "test_scene.nsd".to_owned(),
                thing_index: 1,
                thing_handle: 11,
                class_name: "TouchTrigger".to_owned(),
                source: CodexSceneScriptSource::TemplateRecord,
                constructor_descriptor: None,
                constructor_args: Vec::new(),
                callbacks: vec![CodexSceneCallback {
                    name: "touched".to_owned(),
                    descriptor: "(III)V".to_owned(),
                    table_offset: 12,
                }],
            },
        ],
        ..Default::default()
    };

    let interactables = build_interactables_from_plan(
        2,
        "test_scene.nsd",
        100,
        &plan,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    );

    assert_eq!(interactables.len(), 2);
    let interactable = &interactables[0];
    assert_eq!(interactable.session_index, 2);
    assert_eq!(interactable.scene_path, "test_scene.nsd");
    assert_eq!(interactable.thing_handle, 10);
    assert_eq!(interactable.thing_index, 100);
    assert_eq!(interactable.position, [1.0, 2.0, 3.0]);
    assert_eq!(
        interactable.class_names,
        vec!["DoorA".to_owned(), "DoorAlias".to_owned()]
    );
    assert!(interactable.callbacks.contains("clicked"));
    assert!(interactable.callbacks.contains("entered"));
    assert!(interactables[1].callbacks.contains("touched"));
}

#[test]
pub(crate) fn things_spawned_while_a_scene_starts_reach_the_renderer() {
    let update = crate::sim::combat::initial_static_render_update_for_world_command(
        1,
        &crate::RuntimeWorldCommand::ThingSpawn {
            owner_guid: 9,
            spawned_guid: 40,
            template_name: Some(7),
            near_distance_bits: None,
            near_flags: None,
        },
    );
    assert_eq!(
        update,
        Some(ScriptRenderUpdate::ParticleThingSpawned {
            source_session_index: 1,
            thing_guid: 40,
            owner_guid: 9,
            template_name: Some(7),
        })
    );
}

#[test]
fn things_attached_while_a_scene_starts_reach_the_renderer() {
    let update = crate::sim::combat::initial_static_render_update_for_world_command(
        1,
        &crate::RuntimeWorldCommand::ThingAttach {
            thing_guid: 6,
            attach_guid: 40,
            attach_bone: 17,
            offset_array: None,
            offset_bits: Some([0, 27.5f32.to_bits(), 0]),
            flags: 0x1,
        },
    );
    assert_eq!(
        update,
        Some(ScriptRenderUpdate::ParticleAttached {
            child_guid: 40,
            parent_guid: 6,
            attach_bone: 17,
            offset_bits: Some([0, 27.5f32.to_bits(), 0]),
            flags: 0x1,
        })
    );
}

#[test]
pub(crate) fn regions_without_a_script_of_their_own_can_still_be_captured() {
    let volume = |thing_guid: i32| RegionVolume {
        thing_guid,
        origin: [thing_guid as f32, 0.0, 0.0],
        rotation_degrees: [0.0; 3],
        sector_links: vec![1],
        planes: Vec::new(),
    };
    let volumes = BTreeMap::from([(4usize, volume(5)), (9usize, volume(10))]);
    let scripted = Interactable {
        session_index: 1,
        scene_path: "test.nsd".to_owned(),
        thing_handle: 5,
        thing_index: 4,
        class_names: vec!["RegionScript".to_owned()],
        callbacks: BTreeSet::from(["entered".to_owned()]),
        position: [0.0; 3],
        trigger_bounds: None,
        region_volume: Some(volume(5)),
    };

    let regions = crate::sim::combat::capturable_regions_for_session(
        1,
        "test.nsd",
        &[scripted],
        &volumes,
        &Default::default(),
    );

    // The region a script of this layer owns is left to it; the other one is kept, with no
    // callbacks of its own until some script captures it.
    assert_eq!(regions.len(), 1);
    assert_eq!(regions[0].session_index, 1);
    assert_eq!(regions[0].thing_index, 9);
    assert_eq!(regions[0].thing_handle, 10);
    assert_eq!(regions[0].position, [10.0, 0.0, 0.0]);
    assert!(regions[0].callbacks.is_empty());
    assert_eq!(regions[0].region_volume, Some(volume(10)));
}

/// Moving the party to a conversation makes more orders out of one; none of them is an order
/// given before.
#[test]
pub(crate) fn a_conversation_does_not_repeat_earlier_orders() {
    use crate::CodexHostValue::Int;
    let mut runtime = super::party::scene_that_sets_player_models(&Default::default(), &[]);
    runtime.sessions[0].alternate_starts = vec![re_scene::RenderSceneCameraStartPlan {
        position: [1.0, 2.0, 3.0],
        forward: [1.0, 0.0, 0.0],
        sector_index: 0,
        start_index: 0,
        entrance_num: 0,
        order: 0,
    }];
    let saves = |runtime: &mut GameRuntime| {
        let mut effects = ScriptEffects::default();
        runtime.collect_new_world_command_effects(0, &mut effects, 0);
        effects
            .sequence_events
            .iter()
            .filter(|event| matches!(event, ScriptSequenceEvent::SaveGame))
            .count()
    };
    fn host(runtime: &mut GameRuntime) -> &mut crate::RuntimeCodexHost {
        runtime.sessions[0].session.script_runtime.host_mut()
    }
    host(&mut runtime).sequence_save_game(&[]);
    assert_eq!(saves(&mut runtime), 1);
    host(&mut runtime).teleport_party_to_conversation(&[Int(7), Int(0)]);
    assert_eq!(saves(&mut runtime), 0);
    assert_eq!(runtime.thing_position(7), Some([1.0, 2.0, 3.0]));
}

#[test]
pub(crate) fn a_script_that_stops_someone_drops_their_orders() {
    let mut runtime = super::party::scene_that_sets_player_models(&Default::default(), &[]);
    let dropped = |runtime: &mut GameRuntime, command: crate::RuntimeWorldCommand| {
        runtime.sequence_events_for_recent_world_commands(0, &[command])
    };
    for command in [
        crate::RuntimeWorldCommand::ThingStop { thing_guid: 7 },
        crate::RuntimeWorldCommand::ActorStopAction { actor_guid: 7 },
    ] {
        assert_eq!(
            dropped(&mut runtime, command),
            vec![ScriptSequenceEvent::ActorOrdersDropped { actor_guid: 7 }]
        );
    }
}
