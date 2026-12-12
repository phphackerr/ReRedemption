//! Tests: timed actor effects and visual shell/alpha/scale ramps.

use super::*;

#[test]
pub(crate) fn periodic_effects_use_one_ms_first_tick_then_definition_cadence() {
    let mut state = ActorEffectRuntimeState {
        expiry_game_time_ms: 0,
        next_tick_game_time_ms: 101,
    };

    assert!(!GameRuntime::periodic_effect_tick_due(
        Some(10),
        state.next_tick_game_time_ms,
        100,
    ));
    for effect_type in [2, 5, 8, 10] {
        assert!(GameRuntime::periodic_effect_tick_due(
            Some(effect_type),
            state.next_tick_game_time_ms,
            101,
        ));
    }
    assert!(!GameRuntime::periodic_effect_tick_due(
        Some(3),
        state.next_tick_game_time_ms,
        101,
    ));
    state.next_tick_game_time_ms = GameRuntime::actor_effect_next_tick_game_time_ms(101, 250);
    assert!(!GameRuntime::periodic_effect_tick_due(
        Some(10),
        state.next_tick_game_time_ms,
        350,
    ));
    assert!(GameRuntime::periodic_effect_tick_due(
        Some(10),
        state.next_tick_game_time_ms,
        351,
    ));
    assert_eq!(
        GameRuntime::actor_effect_first_tick_game_time_ms(100, 250),
        101
    );
    assert_eq!(GameRuntime::actor_effect_first_tick_game_time_ms(100, 0), 0);
    assert_eq!(
        GameRuntime::actor_effect_next_tick_game_time_ms(100, -50),
        50
    );
    for effect_type in [1, 4, 7, 9] {
        assert!(GameRuntime::actor_effect_expired(Some(effect_type), 0, 0,));
    }
    assert!(!GameRuntime::actor_effect_expired(Some(10), 1000, 999,));
    assert!(GameRuntime::actor_effect_expired(Some(10), 1000, 1000,));
    assert_eq!(GameRuntime::actor_effect_expiry_game_time_ms(500, 0), 0);
    assert_eq!(
        GameRuntime::actor_effect_expiry_game_time_ms(500, -100),
        400
    );
}

#[test]
pub(crate) fn actor_expand_effect_changes_only_expiry_and_keeps_tick_cadence() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    runtime.started_at = Instant::now() - Duration::from_secs(1);
    runtime.actor_effect_runtimes.insert(
        77,
        ActorEffectRuntimeState {
            expiry_game_time_ms: 0,
            next_tick_game_time_ms: 777,
        },
    );

    runtime.sync_actor_state_from_world_commands(&[
        crate::RuntimeWorldCommand::ActorExpandEffect {
            actor_guid: 22,
            effect_guid: 77,
            duration: 500,
            append_duration: true,
        },
    ]);
    assert_eq!(runtime.actor_effect_runtimes[&77].expiry_game_time_ms, 500);
    assert_eq!(
        runtime.actor_effect_runtimes[&77].next_tick_game_time_ms,
        777
    );

    let replace_game_time_before = runtime.game_time_ms_at(Instant::now());
    runtime.sync_actor_state_from_world_commands(&[
        crate::RuntimeWorldCommand::ActorExpandEffect {
            actor_guid: 22,
            effect_guid: 77,
            duration: 250,
            append_duration: false,
        },
    ]);
    let replace_game_time_after = runtime.game_time_ms_at(Instant::now());
    let expiry = runtime.actor_effect_runtimes[&77].expiry_game_time_ms;
    assert!(expiry >= replace_game_time_before.wrapping_add(250));
    assert!(expiry <= replace_game_time_after.wrapping_add(250));
    assert_eq!(
        runtime.actor_effect_runtimes[&77].next_tick_game_time_ms,
        777
    );

    runtime.sync_actor_state_from_world_commands(&[
        crate::RuntimeWorldCommand::ActorExpandEffect {
            actor_guid: 22,
            effect_guid: 77,
            duration: 0,
            append_duration: false,
        },
    ]);
    let runtime_state = &runtime.actor_effect_runtimes[&77];
    let now_game_time = runtime.game_time_ms_at(Instant::now());
    assert_ne!(runtime_state.expiry_game_time_ms, 0);
    assert!(runtime_state.expiry_game_time_ms <= now_game_time);
}

#[test]
pub(crate) fn hidden_actor_effect_is_silently_discarded_before_tick_or_expiry() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(22, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorAddEffect {
        actor_guid: 22,
        effect_guid: 77,
        effect_name: None,
        duration: 10_000,
        level: 0,
        creator_guid: 0,
        flags: 0x0200_0000,
        weapon_guid: 0,
        weapon_value_bits: 0,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.actor_effect_runtimes.insert(
        77,
        ActorEffectRuntimeState {
            expiry_game_time_ms: 10_000,
            next_tick_game_time_ms: 1,
        },
    );

    let report = runtime.advance_actor_effects(Instant::now() + Duration::from_millis(2));

    assert!(report.ticks.is_empty());
    assert!(report.script_effects.sequence_events.is_empty());
    assert!(!runtime.actor_effect_runtimes.contains_key(&77));
    assert!(
        runtime
            .world_state
            .actor(22)
            .is_some_and(|actor| actor.effects.iter().all(|effect| effect.effect_guid != 77))
    );
}

#[test]
pub(crate) fn camera_world_commands_become_timed_screen_effect_updates() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let before = runtime.current_game_time_ms(Instant::now());
    let cases = [
        (
            crate::RuntimeWorldCommand::CameraFade {
                fade_guid: 7,
                client_guid: 1,
                initial_bits: 255.0f32.to_bits(),
                target_bits: 0.0f32.to_bits(),
                fade_time_bits: 1.5f32.to_bits(),
                bounce: true,
            },
            re_scene::CameraScreenEffectCommand::Fade {
                effect_guid: 7,
                initial: 255.0,
                target: 0.0,
                duration_seconds: 1.5,
                bounce: true,
            },
        ),
        (
            crate::RuntimeWorldCommand::CameraFlash {
                flash_guid: 8,
                client_guid: 1,
                initial_bits: 0.0f32.to_bits(),
                target_bits: 255.0f32.to_bits(),
                fade_time_bits: 0.25f32.to_bits(),
                color: 0x00ff_8040,
                bounce: false,
            },
            re_scene::CameraScreenEffectCommand::Flash {
                effect_guid: 8,
                initial: 0.0,
                target: 255.0,
                duration_seconds: 0.25,
                color: 0x00ff_8040,
                bounce: false,
            },
        ),
        (
            crate::RuntimeWorldCommand::CameraFilter {
                filter_guid: 9,
                client_guid: 1,
                filter_time_bits: 2.0f32.to_bits(),
                color: 0x0012_3456,
            },
            re_scene::CameraScreenEffectCommand::Filter {
                effect_guid: 9,
                duration_seconds: 2.0,
                color: 0x0012_3456,
            },
        ),
        (
            crate::RuntimeWorldCommand::CameraClearAllEffects { client_guid: 1 },
            re_scene::CameraScreenEffectCommand::Clear,
        ),
    ];
    for (world_command, expected) in cases {
        let update = runtime
            .render_update_for_world_command(0, &world_command)
            .expect("camera screen effect render update");
        let ScriptRenderUpdate::CameraScreenEffect {
            start_time_ms,
            command,
        } = update
        else {
            panic!("expected camera screen effect update");
        };
        assert_eq!(command, expected);
        assert!(start_time_ms >= before);
        assert!(start_time_ms <= runtime.current_game_time_ms(Instant::now()));
    }
}

#[test]
pub(crate) fn thing_end_shell_becomes_ordered_model_shell_clear_update() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    assert_eq!(
        runtime.render_update_for_world_command(
            0,
            &crate::RuntimeWorldCommand::ThingEndShell { thing_guid: 22 },
        ),
        Some(ScriptRenderUpdate::ModelShellClear { thing_guid: 22 })
    );
}

#[test]
pub(crate) fn actor_action_permission_blocks_effect_action_disable_state() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_actor_health_profile_bits(20, 100.0f32.to_bits(), 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world);

    assert_eq!(
        runtime.actor_action_permission(20),
        ActorActionPermission::Allowed
    );
    runtime.actor_effect_action_disabled.insert(20);
    assert_eq!(
        runtime.actor_action_permission(20),
        ActorActionPermission::Blocked
    );
    assert_eq!(
        runtime.actor_attack_permission(20),
        ActorActionPermission::Blocked
    );
    runtime.actor_effect_action_disabled.remove(&20);
    assert_eq!(
        runtime.actor_action_permission(20),
        ActorActionPermission::Allowed
    );
}

#[test]
pub(crate) fn composed_actor_sim_effect_state_maps_alpha_scale_and_neutral_zero() {
    let mut world = crate::RuntimeWorldState::default();
    world.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 20,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    let mut runtime = GameRuntime::from_world_state(world);

    runtime.apply_composed_actor_sim_effect_state(20, 0.0, 0.0);
    let thing = runtime.world_state.thing(20).expect("thing");
    assert_eq!(
        thing.alpha.map(|state| f32::from_bits(state.alpha_bits)),
        Some(1.0)
    );
    assert_eq!(
        thing
            .scale
            .and_then(|state| state.scale_bits)
            .map(f32::from_bits),
        Some(1.0)
    );

    runtime.apply_composed_actor_sim_effect_state(20, 0.35, 100.0);
    let thing = runtime.world_state.thing(20).expect("thing");
    assert_eq!(
        thing.alpha.map(|state| f32::from_bits(state.alpha_bits)),
        Some(0.35)
    );
    assert_eq!(
        thing
            .scale
            .and_then(|state| state.scale_bits)
            .map(f32::from_bits),
        Some(50.0)
    );
    assert_eq!(
        thing.alpha.map(|state| state.ramp_time_bits),
        Some(0.0f32.to_bits())
    );
    assert_eq!(
        thing.scale.map(|state| state.ramp_time_bits),
        Some(0.0f32.to_bits())
    );
}

#[test]
fn a_camera_fade_maps_to_its_screen_effect_and_other_commands_to_none() {
    let fade = crate::RuntimeWorldCommand::CameraFade {
        fade_guid: 1,
        client_guid: 1,
        initial_bits: 0.0f32.to_bits(),
        target_bits: 255.0f32.to_bits(),
        fade_time_bits: 3.0f32.to_bits(),
        bounce: false,
    };
    assert_eq!(
        camera_screen_effect_command(&fade),
        Some(re_scene::CameraScreenEffectCommand::Fade {
            effect_guid: 1,
            initial: 0.0,
            target: 255.0,
            duration_seconds: 3.0,
            bounce: false,
        })
    );
    let release = crate::RuntimeWorldCommand::CameraRelease { client_guid: 1 };
    assert_eq!(camera_screen_effect_command(&release), None);
}
