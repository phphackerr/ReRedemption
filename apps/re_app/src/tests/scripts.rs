//! Tests: scene loading and scripted sequences.

use super::*;

#[test]
pub(crate) fn conversation_lipsync_samples_thirty_hz_floor_frames() {
    let timeline = [0, 1, 2, 3];
    let sample = conversation_lipsync_sample(std::time::Duration::from_millis(50), &timeline)
        .expect("sample");
    assert_eq!(sample.shape1, 1);
    assert_eq!(sample.shape2, 2);
    assert!((sample.lerp - 0.5).abs() < 0.0001);

    let clamped = conversation_lipsync_sample(std::time::Duration::from_millis(500), &timeline)
        .expect("clamped sample");
    assert_eq!(clamped.shape1, 2);
    assert_eq!(clamped.shape2, 3);
    assert!(clamped.lerp.abs() < 0.0001);
    assert!(conversation_lipsync_sample(std::time::Duration::ZERO, &[0]).is_none());
}

pub(crate) fn test_teleporter_target(distance: f32) -> TeleporterTarget {
    TeleporterTarget {
        teleporter_guid: 30,
        position: [distance, 0.0, 0.0],
        distance,
    }
}

#[test]
pub(crate) fn startup_player_motion_suppresses_default_stand_seed() {
    let player_guid = 5;
    let mut world_state = re_game::RuntimeWorldState::default();
    world_state.seed_thing_kind(player_guid, re_game::RuntimeThingKind::Player);
    world_state.seed_actor_health_profile_bits(player_guid, 100.0f32.to_bits(), 100.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world_state);
    assert!(!window_script_runtime_has_current_player_motion(Some(
        &runtime
    )));

    // An action leaves the motion channel empty: the stand still goes under it.
    assert!(runtime.play_actor_motion_set_mode(player_guid, 189, false, 30.0));
    assert!(!window_script_runtime_has_current_player_motion(Some(
        &runtime
    )));

    assert!(runtime.play_actor_motion_set_mode(player_guid, 189, true, 30.0));
    assert!(window_script_runtime_has_current_player_motion(Some(
        &runtime
    )));
    assert!(!window_script_runtime_has_current_player_motion(None));
}

#[test]
pub(crate) fn conversation_auto_end_content_cleanup_is_separate_from_ui_close_event() {
    let mut shell = WindowShell::default();
    shell.apply_local_script_sequence_event_effects(&[
        ScriptSequenceEvent::ConversationUiOpen,
        ScriptSequenceEvent::ConversationChoices {
            script_guid: 700,
            starter_guid: 11,
            voice_keys: vec!["answer".to_owned()],
        },
    ]);
    assert!(shell.conversation_ui_open);
    assert!(shell.conversation_choices.is_some());

    shell.apply_local_script_sequence_event_effects(&[ScriptSequenceEvent::ConversationAutoEnd {
        script_guid: 700,
        starter_guid: 11,
        invocations: 0,
    }]);
    assert!(shell.conversation_ui_open);
    assert!(shell.conversation_choices.is_none());
    assert!(shell.conversation_subtitles.is_empty());

    shell.apply_local_script_sequence_event_effects(&[ScriptSequenceEvent::ConversationUiClose]);
    assert!(!shell.conversation_ui_open);
}

#[test]
pub(crate) fn scripted_text_event_resolves_ntx_and_tracks_textended_origin() {
    let table = re_formats::parse_ntx(
        "test.ntx",
        b"<TEXT ScriptEntry>\n<TITLE Script title>\n<P>\nScript body\n</TEXT>\n",
    )
    .expect("ntx");
    let text = table.texts.into_iter().next().expect("text");
    let mut runtime = GameRuntime::from_world_state(re_game::RuntimeWorldState::default());
    std::sync::Arc::make_mut(&mut runtime.read_text_catalog)
        .insert(text.key.to_ascii_lowercase(), text.clone());
    let mut shell = WindowShell {
        script_runtime: Some(runtime),
        ..WindowShell::default()
    };

    shell.apply_local_script_sequence_event_effects(&[ScriptSequenceEvent::Text {
        script_guid: 501,
        owner_guid: 7,
        thing_guid: 200,
        text_name: Some("scriptentry".to_owned()),
    }]);

    assert_eq!(shell.read_text, Some(text));
    assert_eq!(shell.read_text_script_guid, 501);
    assert_eq!(shell.read_text_owner_guid, 7);

    shell.close_read_text();
    assert!(shell.read_text.is_none());
    assert_eq!(shell.read_text_script_guid, 0);
    assert_eq!(shell.read_text_owner_guid, 0);
}

#[test]
pub(crate) fn window_entrance_falls_back_to_alternate_start_index() {
    let player_start = re_scene::RenderSceneCameraStartPlan {
        position: [1.0, 2.0, 3.0],
        forward: [0.0, 1.0, 0.0],
        sector_index: 1,
        start_index: 0,
        entrance_num: 0,
        order: 0,
    };
    let alternate_start = re_scene::RenderSceneCameraStartPlan {
        position: [10.0, 20.0, 30.0],
        forward: [1.0, 0.0, 0.0],
        sector_index: 2,
        start_index: 1,
        entrance_num: 99,
        order: 0,
    };
    let plan = re_scene::RenderScenePlan {
        player_starts: vec![player_start],
        alternate_starts: vec![player_start, alternate_start],
        ..re_scene::RenderScenePlan::default()
    };

    assert_eq!(
        select_window_entrance_start(
            &plan,
            1,
            WindowEntranceStartSource::MergedAlternate,
            WindowEntranceStartSource::MergedPlayer,
        ),
        Some((alternate_start, WindowEntranceStartSource::MergedAlternate))
    );
}

#[test]
pub(crate) fn window_entrance_prefers_player_start_entrance_over_alternate_start_index() {
    let player_start = re_scene::RenderSceneCameraStartPlan {
        position: [1.0, 2.0, 3.0],
        forward: [0.0, 1.0, 0.0],
        sector_index: 1,
        start_index: 0,
        entrance_num: 10,
        order: 0,
    };
    let alternate_start = re_scene::RenderSceneCameraStartPlan {
        position: [10.0, 20.0, 30.0],
        forward: [1.0, 0.0, 0.0],
        sector_index: 2,
        start_index: 10,
        entrance_num: 99,
        order: 0,
    };
    let plan = re_scene::RenderScenePlan {
        player_starts: vec![player_start],
        alternate_starts: vec![alternate_start],
        ..re_scene::RenderScenePlan::default()
    };

    assert_eq!(
        select_window_entrance_start(
            &plan,
            10,
            WindowEntranceStartSource::MergedAlternate,
            WindowEntranceStartSource::MergedPlayer,
        ),
        Some((player_start, WindowEntranceStartSource::MergedPlayer))
    );
}

#[test]
pub(crate) fn window_entrance_uses_matching_player_start_entrance() {
    let other_entrance_start = re_scene::RenderSceneCameraStartPlan {
        position: [1.0, 2.0, 3.0],
        forward: [0.0, 1.0, 0.0],
        sector_index: 1,
        start_index: 0,
        entrance_num: 10,
        order: 0,
    };
    let target_entrance_start = re_scene::RenderSceneCameraStartPlan {
        position: [4.0, 5.0, 6.0],
        forward: [0.0, -1.0, 0.0],
        sector_index: 7,
        start_index: 1,
        entrance_num: 1,
        order: 0,
    };
    let plan = re_scene::RenderScenePlan {
        player_starts: vec![other_entrance_start, target_entrance_start],
        alternate_starts: Vec::new(),
        ..re_scene::RenderScenePlan::default()
    };

    assert_eq!(
        select_window_entrance_start(
            &plan,
            1,
            WindowEntranceStartSource::MergedAlternate,
            WindowEntranceStartSource::MergedPlayer,
        ),
        Some((
            target_entrance_start,
            WindowEntranceStartSource::MergedPlayer
        ))
    );
}

#[test]
pub(crate) fn window_entrance_falls_back_to_player_when_alternate_index_missing() {
    let alternate_start = re_scene::RenderSceneCameraStartPlan {
        position: [10.0, 20.0, 30.0],
        forward: [1.0, 0.0, 0.0],
        sector_index: 2,
        start_index: 0,
        entrance_num: 99,
        order: 0,
    };
    let player_start = re_scene::RenderSceneCameraStartPlan {
        position: [1.0, 2.0, 3.0],
        forward: [0.0, 1.0, 0.0],
        sector_index: 1,
        start_index: 0,
        entrance_num: 10,
        order: 0,
    };
    let plan = re_scene::RenderScenePlan {
        player_starts: vec![player_start],
        alternate_starts: vec![alternate_start],
        ..re_scene::RenderScenePlan::default()
    };

    assert_eq!(
        select_window_entrance_start(
            &plan,
            10,
            WindowEntranceStartSource::MergedAlternate,
            WindowEntranceStartSource::MergedPlayer,
        ),
        Some((player_start, WindowEntranceStartSource::MergedPlayer))
    );
}

#[test]
pub(crate) fn closed_chronicle_exit_does_not_win_reverse_resolution() {
    let chronicle_info = re_scene::ChronicleInfo {
        exits: vec![
            re_scene::ChronicleExit {
                from_location: "OldTownDay".to_owned(),
                exit_num: 11,
                to_location: "NQuarter".to_owned(),
                entrance_num: 0,
                flags: re_scene::CHRONICLE_EXIT_FLAG_CLOSED,
                ..Default::default()
            },
            re_scene::ChronicleExit {
                from_location: "OldTown".to_owned(),
                exit_num: 11,
                to_location: "NQuarter".to_owned(),
                entrance_num: 0,
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let shell = WindowShell::default();

    assert_eq!(
        shell.resolve_reverse_chronicle_exit_target(&chronicle_info, "NQuarter", 0),
        Some(("OldTown".to_owned(), 11))
    );
}

#[test]
pub(crate) fn sequence_change_scene_updates_state_without_immediate_transition() {
    let shell = WindowShell::default();
    let event = ScriptSequenceEvent::ChangeScene {
        location: Some("OldTown".to_owned()),
        scene: Some("OLDT_7_4.nsd".to_owned()),
    };

    assert!(
        shell
            .window_request_for_script_sequence_event(&event)
            .unwrap()
            .is_none()
    );
}

#[test]
pub(crate) fn script_motion_speed_is_frames_per_second_not_a_time_multiplier() {
    assert_eq!(script_motion_render_speed(30.0), 1.0);
    assert_eq!(script_motion_render_speed(15.0), 0.5);
    assert_eq!(script_motion_render_speed(45.0), 1.5);
    assert_eq!(script_motion_render_speed(0.0), 1.0);
}

#[test]
pub(crate) fn a_motion_loops_unless_its_entry_stops_or_pauses_at_the_end() {
    let with_flags = |flags: u32| WindowMotionModeResolution {
        flags,
        ..WindowMotionModeResolution::new(MOTION_STAND)
    };
    assert!(with_flags(0).loops());
    assert!(with_flags(re_formats::MOTION_LOW_PRIORITY).loops());
    assert!(!with_flags(re_formats::MOTION_NO_LOOP).loops());
    assert!(!with_flags(re_formats::MOTION_END_PAUSE).loops());
    assert!(!with_flags(re_formats::MOTION_NO_LOOP | re_formats::MOTION_END_PAUSE).loops());
}

#[test]
pub(crate) fn a_variable_motion_plays_up_to_a_quarter_faster_or_slower() {
    let mut shell = WindowShell {
        script_runtime: Some(GameRuntime::from_world_state(
            re_game::RuntimeWorldState::default(),
        )),
        ..WindowShell::default()
    };
    let with_flags = |flags: u32| WindowMotionModeResolution {
        flags,
        ..WindowMotionModeResolution::new(MOTION_STAND)
    };
    assert_eq!(
        shell.motion_entry_speed(&with_flags(re_formats::MOTION_LOW_PRIORITY), 2.0),
        2.0
    );

    let mut expected = re_core::rng::Random::default();
    for _ in 0..20 {
        let speed = shell.motion_entry_speed(&with_flags(re_formats::MOTION_VARIABLE), 2.0);
        let unit = expected.next_unit();
        assert!((speed - (2.0 + (unit * 0.5 - 0.25) * 2.0)).abs() < 1e-5);
        assert!((1.5..=2.5).contains(&speed));
    }
}
