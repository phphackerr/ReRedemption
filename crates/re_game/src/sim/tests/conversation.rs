//! Tests: conversations, voice lines and readable texts.

use super::*;

#[test]
pub(crate) fn live_conversation_uses_deadlines_and_waits_for_real_choice() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    runtime
        .conversation_voice_duration_ms
        .insert("intro_voice".to_owned(), 1_234);
    runtime
        .conversation_voice_duration_ms
        .insert("right_voice".to_owned(), 800);
    runtime
        .conversation_voice_duration_ms
        .insert("done_voice".to_owned(), 600);
    let file = re_formats::parse_nco(
        "test.nco",
        b"CONVERSATION: Test\n\
              EVENT: Start\n\
              LINE: intro_voice Npc 0 125\n\
              ANSWERGOTO: left_voice Left\n\
              ANSWERGOTO: right_voice Right 0 25\n\
              EVENT: Left\n\
              DELAY: 10\n\
              EVENT: Right\n\
              ANSWERRETURN: done_voice 9 0 75\n",
    )
    .expect("parse conversation");
    let conversation = re_formats::find_conversation(&file, "Test")
        .expect("conversation")
        .clone();
    let now = Instant::now();
    runtime.live_conversations.push(LiveConversation {
        session_index: 0,
        script_guid: 700,
        starter_guid: 11,
        flags: 0,
        talking_actor_guid: None,
        weapon_enabled_before: Vec::new(),
        playback: crate::ConversationPlayback::new(conversation).expect("playback"),
        next_advance_at: now,
    });

    let (_, invocations, line_events) = runtime.advance_live_conversation_at(0, now);
    assert_eq!(invocations, 0);
    assert!(matches!(
        line_events.as_slice(),
        [ScriptSequenceEvent::ConversationVoice {
            voice_key,
            volume_percent: 75,
            speaker_guid: 0,
            ..
        }] if voice_key == "intro_voice"
    ));
    let line_deadline = now + std::time::Duration::from_millis(1_234 + 500 + 125);
    assert_eq!(runtime.live_conversations[0].next_advance_at, line_deadline);
    assert_eq!(
        runtime.live_conversations[0]
            .playback
            .current_command_index(),
        Some(0)
    );

    let (_, _, first_answer_events) = runtime.advance_live_conversation_at(0, line_deadline);
    let first_answer_deadline = line_deadline + std::time::Duration::from_millis(50);
    assert!(
        first_answer_events
            .iter()
            .any(|event| matches!(event, ScriptSequenceEvent::ConversationClear))
    );
    assert!(first_answer_events.iter().any(|event| matches!(
        event,
        ScriptSequenceEvent::ConversationChoices { voice_keys, .. }
            if voice_keys == &vec!["left_voice".to_owned()]
    )));
    assert_eq!(
        runtime.live_conversations[0].next_advance_at,
        first_answer_deadline
    );
    assert_eq!(runtime.live_conversations[0].playback.choices().len(), 1);
    assert!(
        !runtime.live_conversations[0]
            .playback
            .is_waiting_for_choice()
    );

    let (_, _, choice_events) = runtime.advance_live_conversation_at(0, first_answer_deadline);
    assert_eq!(runtime.live_conversations[0].playback.choices().len(), 2);
    assert!(
        runtime.live_conversations[0]
            .playback
            .is_waiting_for_choice()
    );
    assert!(runtime.live_conversations[0].playback.is_active());
    assert!(choice_events.iter().any(|event| matches!(
        event,
        ScriptSequenceEvent::ConversationChoices {
            script_guid: 700,
            starter_guid: 11,
            voice_keys,
        } if voice_keys == &vec!["left_voice".to_owned(), "right_voice".to_owned()]
    )));

    assert!(
        runtime
            .choose_live_conversation(700, 11, 9, first_answer_deadline)
            .is_none()
    );
    assert!(
        runtime.live_conversations[0]
            .playback
            .is_waiting_for_choice()
    );

    let right_choice_effects = runtime
        .choose_live_conversation(700, 11, 1, first_answer_deadline)
        .expect("choose right");
    assert!(
        right_choice_effects
            .sequence_events
            .iter()
            .any(|event| matches!(
                event,
                ScriptSequenceEvent::ConversationVoice {
                    voice_key,
                    volume_percent: 75,
                    speaker_guid: 0,
                    ..
                } if voice_key == "right_voice"
            ))
    );
    let right_voice_deadline =
        first_answer_deadline + std::time::Duration::from_millis(800 + 500 + 25);
    assert_eq!(
        runtime.live_conversations[0].next_advance_at,
        right_voice_deadline
    );
    assert_eq!(
        runtime.live_conversations[0].playback.current_event_index(),
        2
    );
    assert_eq!(
        runtime.live_conversations[0]
            .playback
            .current_command_index(),
        None
    );
    assert!(
        !runtime.live_conversations[0]
            .playback
            .is_waiting_for_choice()
    );

    let (_, _, early_events) = runtime.advance_live_conversation_at(
        0,
        right_voice_deadline - std::time::Duration::from_millis(1),
    );
    assert!(early_events.is_empty());
    assert_eq!(
        runtime.live_conversations[0]
            .playback
            .current_command_index(),
        None
    );

    let (_, _, return_choice_events) =
        runtime.advance_live_conversation_at(0, right_voice_deadline);
    assert!(
        runtime.live_conversations[0]
            .playback
            .is_waiting_for_choice()
    );
    assert!(return_choice_events.iter().any(|event| matches!(
        event,
        ScriptSequenceEvent::ConversationChoices { voice_keys, .. }
            if voice_keys == &vec!["done_voice".to_owned()]
    )));

    let return_choice_effects = runtime
        .choose_live_conversation(700, 11, 0, right_voice_deadline)
        .expect("choose return");
    assert!(
        return_choice_effects
            .sequence_events
            .iter()
            .any(|event| matches!(
                event,
                ScriptSequenceEvent::ConversationVoice {
                    voice_key,
                    volume_percent: 75,
                    speaker_guid: 0,
                    ..
                } if voice_key == "done_voice"
            ))
    );
    let return_deadline = right_voice_deadline + std::time::Duration::from_millis(600 + 500 + 75);
    assert_eq!(
        runtime.live_conversations[0].next_advance_at,
        return_deadline
    );
    assert!(runtime.live_conversations[0].playback.is_active());

    let (_, _, early_end_events) = runtime
        .advance_live_conversation_at(0, return_deadline - std::time::Duration::from_millis(1));
    assert!(early_end_events.is_empty());
    assert_eq!(runtime.live_conversations.len(), 1);

    let (_, _, end_events) = runtime.advance_live_conversation_at(0, return_deadline);
    assert!(runtime.live_conversations.is_empty());
    assert!(matches!(
        end_events.as_slice(),
        [
            ScriptSequenceEvent::ConversationUiClose,
            ScriptSequenceEvent::ConversationAutoEnd {
                script_guid: 700,
                starter_guid: 11,
                ..
            }
        ]
    ));
}

#[test]
pub(crate) fn conversation_legacy_no_auto_end_bit_is_ignored_by_playback_end() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let file = re_formats::parse_nco(
        "no_auto_end.nco",
        b"CONVERSATION: Test\n\
              EVENT: Start\n\
              DELAY: 0\n",
    )
    .expect("parse conversation");
    let conversation = re_formats::find_conversation(&file, "Test")
        .expect("conversation")
        .clone();
    let now = Instant::now();
    runtime.live_conversations.push(LiveConversation {
        session_index: 0,
        script_guid: 701,
        starter_guid: 12,
        flags: 0x2,
        talking_actor_guid: None,
        weapon_enabled_before: Vec::new(),
        playback: crate::ConversationPlayback::new(conversation).expect("playback"),
        next_advance_at: now,
    });

    let (_, _, events) = runtime.advance_live_conversation_at(0, now);
    assert!(runtime.live_conversations.is_empty());
    assert!(events.iter().any(|event| matches!(
        event,
        ScriptSequenceEvent::ConversationAutoEnd {
            script_guid: 701,
            starter_guid: 12,
            ..
        }
    )));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ScriptSequenceEvent::ConversationUiClose))
    );
}

#[test]
pub(crate) fn conversation_legacy_no_auto_ui_bits_are_ignored() {
    assert!(GameRuntime::conversation_auto_opens_ui(0));
    assert!(GameRuntime::conversation_auto_opens_ui(0x1));
    assert!(GameRuntime::conversation_auto_closes_ui(0));
    assert!(GameRuntime::conversation_auto_closes_ui(0x2));
}

#[test]
pub(crate) fn conversation_skip_and_abort_flags_match_force_gates() {
    assert!(GameRuntime::conversation_can_skip(0, false));
    assert!(!GameRuntime::conversation_can_skip(
        CONV_XFLAG_NOSKIP,
        false,
    ));
    assert!(GameRuntime::conversation_can_skip(CONV_XFLAG_NOSKIP, true,));

    assert!(!GameRuntime::conversation_can_abort(0, false));
    assert!(GameRuntime::conversation_can_abort(
        CONV_XFLAG_ALLOWABORT,
        false,
    ));
    assert!(GameRuntime::conversation_can_abort(0, true));
}

#[test]
pub(crate) fn conversation_talk_listen_switch_matches_current_talker_state() {
    fn live_conversation(flags: i32) -> LiveConversation {
        let file = re_formats::parse_nco(
            "talk_listen.nco",
            b"CONVERSATION: Test\n\
                  EVENT: Start\n\
                  DELAY: 1\n",
        )
        .expect("parse conversation");
        let conversation = re_formats::find_conversation(&file, "Test")
            .expect("conversation")
            .clone();
        LiveConversation {
            session_index: 0,
            script_guid: 705,
            starter_guid: 16,
            flags,
            talking_actor_guid: None,
            weapon_enabled_before: Vec::new(),
            playback: crate::ConversationPlayback::new(conversation).expect("playback"),
            next_advance_at: Instant::now(),
        }
    }

    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let mut live = live_conversation(0);
    let mut events = Vec::new();

    runtime.set_conversation_talker(&mut live, Some(5), &mut events);
    assert_eq!(live.talking_actor_guid, Some(5));
    assert_eq!(
        events,
        vec![ScriptSequenceEvent::ConversationActorMotion {
            actor_guid: 5,
            motion_mode: MOTION_TALK,
        }]
    );
    assert_eq!(
        runtime
            .world_state
            .thing(5)
            .and_then(|thing| thing.motion)
            .expect("talk motion")
            .motion_set_mode,
        MOTION_TALK
    );

    events.clear();
    runtime.set_conversation_talker(&mut live, Some(6), &mut events);
    assert_eq!(live.talking_actor_guid, Some(6));
    assert_eq!(
        events,
        vec![
            ScriptSequenceEvent::ConversationActorMotion {
                actor_guid: 5,
                motion_mode: MOTION_LISTEN,
            },
            ScriptSequenceEvent::ConversationActorMotion {
                actor_guid: 6,
                motion_mode: MOTION_TALK,
            },
        ]
    );

    events.clear();
    runtime.set_conversation_talker(&mut live, None, &mut events);
    assert_eq!(live.talking_actor_guid, None);
    assert_eq!(
        events,
        vec![ScriptSequenceEvent::ConversationActorMotion {
            actor_guid: 6,
            motion_mode: MOTION_LISTEN,
        }]
    );

    let mut disabled = live_conversation(CONV_XFLAG_NOTALKLISTEN);
    events.clear();
    runtime.set_conversation_talker(&mut disabled, Some(7), &mut events);
    assert!(events.is_empty());
    assert_eq!(disabled.talking_actor_guid, None);
    assert!(
        runtime
            .world_state
            .thing(7)
            .and_then(|thing| thing.motion)
            .is_none()
    );
}

#[test]
pub(crate) fn conversation_begin_sets_all_participants_to_listen_even_with_no_talk_listen_flag() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let events = runtime.begin_conversation_listen(&[5, 6]);
    assert_eq!(
        events,
        vec![
            ScriptSequenceEvent::ConversationActorMotion {
                actor_guid: 5,
                motion_mode: MOTION_LISTEN,
            },
            ScriptSequenceEvent::ConversationActorMotion {
                actor_guid: 6,
                motion_mode: MOTION_LISTEN,
            },
        ]
    );
    assert_eq!(
        runtime
            .world_state
            .thing(5)
            .and_then(|thing| thing.motion)
            .expect("first listen")
            .motion_set_mode,
        MOTION_LISTEN
    );
    assert_eq!(
        runtime
            .world_state
            .thing(6)
            .and_then(|thing| thing.motion)
            .expect("second listen")
            .motion_set_mode,
        MOTION_LISTEN
    );

    // Begin-core performs this before any per-line NOTALKLISTEN gate.
    let mut live = {
        let file = re_formats::parse_nco(
            "notalklisten_begin.nco",
            b"CONVERSATION: Test\nEVENT: Start\nDELAY: 1\n",
        )
        .expect("parse conversation");
        LiveConversation {
            session_index: 0,
            script_guid: 706,
            starter_guid: 17,
            flags: CONV_XFLAG_NOTALKLISTEN,
            talking_actor_guid: None,
            weapon_enabled_before: Vec::new(),
            playback: crate::ConversationPlayback::new(
                re_formats::find_conversation(&file, "Test")
                    .expect("conversation")
                    .clone(),
            )
            .expect("playback"),
            next_advance_at: Instant::now(),
        }
    };
    let mut switched = Vec::new();
    runtime.set_conversation_talker(&mut live, Some(5), &mut switched);
    assert!(switched.is_empty());
    assert_eq!(
        runtime
            .world_state
            .thing(5)
            .and_then(|thing| thing.motion)
            .expect("listen remains")
            .motion_set_mode,
        MOTION_LISTEN
    );
}

#[test]
pub(crate) fn conversation_skip_stops_voice_and_forces_next_tick_without_dropping_choices() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let file = re_formats::parse_nco(
        "skip.nco",
        b"CONVERSATION: Test\n\
              EVENT: Start\n\
              ANSWERGOTO: left Left\n\
              ANSWERGOTO: right Right\n\
              EVENT: Left\n\
              DELAY: 1\n\
              EVENT: Right\n\
              DELAY: 1\n",
    )
    .expect("parse conversation");
    let conversation = re_formats::find_conversation(&file, "Test")
        .expect("conversation")
        .clone();
    let now = Instant::now();
    let mut playback = crate::ConversationPlayback::new(conversation).expect("playback");
    let _ = playback.advance();
    let _ = playback.advance();
    assert!(playback.is_waiting_for_choice());
    runtime.live_conversations.push(LiveConversation {
        session_index: 0,
        script_guid: 703,
        starter_guid: 14,
        flags: 0,
        talking_actor_guid: None,
        weapon_enabled_before: Vec::new(),
        playback,
        next_advance_at: now + std::time::Duration::from_secs(30),
    });

    let effects = runtime
        .skip_live_conversation(now, false)
        .expect("skip allowed");
    assert_eq!(
        runtime.live_conversations[0].next_advance_at,
        now + std::time::Duration::from_millis(1)
    );
    assert!(
        runtime.live_conversations[0]
            .playback
            .is_waiting_for_choice()
    );
    assert_eq!(runtime.live_conversations[0].playback.choices().len(), 2);
    assert_eq!(
        effects.sequence_events,
        vec![ScriptSequenceEvent::ConversationClear]
    );
}

#[test]
pub(crate) fn conversation_abort_tears_down_live_playback_without_normal_progress() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    let file = re_formats::parse_nco(
        "abort.nco",
        b"CONVERSATION: Test\n\
              EVENT: Start\n\
              DELAY: 1000\n",
    )
    .expect("parse conversation");
    let conversation = re_formats::find_conversation(&file, "Test")
        .expect("conversation")
        .clone();
    runtime.live_conversations.push(LiveConversation {
        session_index: 0,
        script_guid: 704,
        starter_guid: 15,
        flags: CONV_XFLAG_ALLOWABORT,
        talking_actor_guid: None,
        weapon_enabled_before: Vec::new(),
        playback: crate::ConversationPlayback::new(conversation).expect("playback"),
        next_advance_at: Instant::now() + std::time::Duration::from_secs(30),
    });

    let effects = runtime
        .abort_live_conversation(false)
        .expect("abort allowed");
    assert!(runtime.live_conversations.is_empty());
    assert!(
        effects
            .sequence_events
            .iter()
            .any(|event| matches!(event, ScriptSequenceEvent::ConversationClear))
    );
    assert!(
        effects
            .sequence_events
            .iter()
            .any(|event| matches!(event, ScriptSequenceEvent::ConversationUiClose))
    );
    assert!(effects.sequence_events.iter().any(|event| matches!(
        event,
        ScriptSequenceEvent::ConversationAutoEnd {
            script_guid: 704,
            starter_guid: 15,
            ..
        }
    )));
}

#[test]
pub(crate) fn explicit_end_conversation_silently_tears_down_current_live_playback() {
    let file = re_formats::parse_nco(
        "explicit_end.nco",
        b"CONVERSATION: Test\n\
              EVENT: Start\n\
              DELAY: 1000\n",
    )
    .expect("parse conversation");
    let conversation = re_formats::find_conversation(&file, "Test")
        .expect("conversation")
        .clone();
    for begin_end_flags in [0, 0x1, 0x2, 0x4, 0x7] {
        let mut world_state = crate::RuntimeWorldState::default();
        world_state.seed_thing_kind(5, crate::RuntimeThingKind::Actor);
        world_state
            .actors
            .get_mut(&5)
            .expect("actor")
            .weapon_enabled = Some(false);
        let mut runtime = GameRuntime::from_world_state(world_state);
        runtime.thing_game_types.insert(5, THING_TYPE_PLAYER);
        runtime.live_conversations.push(LiveConversation {
            session_index: 0,
            script_guid: 702,
            starter_guid: 13,
            flags: 0,
            talking_actor_guid: None,
            weapon_enabled_before: vec![(5, None)],
            playback: crate::ConversationPlayback::new(conversation.clone()).expect("playback"),
            next_advance_at: Instant::now(),
        });

        let events = runtime.end_current_live_conversation_explicit(begin_end_flags);
        assert!(runtime.live_conversations.is_empty());
        assert_eq!(
            runtime.world_state.actor(5).expect("actor").weapon_enabled,
            None
        );
        assert_eq!(
            events,
            vec![
                ScriptSequenceEvent::ConversationClear,
                ScriptSequenceEvent::ConversationUiClose,
            ]
        );
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, ScriptSequenceEvent::ConversationAutoEnd { .. }))
        );
    }
}

#[test]
pub(crate) fn conversation_weapon_lifecycle_matches_remove_and_restore_flags() {
    fn playback() -> crate::ConversationPlayback {
        let file = re_formats::parse_nco(
            "weapon_flags.nco",
            b"CONVERSATION: Test\n\
                  EVENT: Start\n\
                  DELAY: 1\n",
        )
        .expect("parse conversation");
        crate::ConversationPlayback::new(
            re_formats::find_conversation(&file, "Test")
                .expect("conversation")
                .clone(),
        )
        .expect("playback")
    }

    for (flags, expected_after_begin, expected_after_end) in [
        (0, Some(false), None),
        (CONV_XFLAG_NOREMOVEWEAPONS, None, None),
        (CONV_XFLAG_NORESTOREWEAPONS, Some(false), Some(false)),
    ] {
        let mut world = crate::RuntimeWorldState::default();
        world.seed_thing_kind(7, crate::RuntimeThingKind::Actor);
        world.seed_thing_kind(8, crate::RuntimeThingKind::Actor);
        let mut runtime = GameRuntime::from_world_state(world);
        runtime.thing_game_types.insert(7, THING_TYPE_PLAYER);
        runtime.thing_game_types.insert(8, THING_TYPE_ACTOR);

        let actor_guids = vec![7, 8];
        let weapon_enabled_before = runtime.begin_conversation_weapons(&actor_guids, flags);
        assert_eq!(
            runtime.world_state.actor(7).unwrap().weapon_enabled,
            expected_after_begin
        );
        assert_eq!(runtime.world_state.actor(8).unwrap().weapon_enabled, None);
        // Only the player's hands open, and with the weapon back they are fists again.
        let open_handed = |put_away: bool| put_away.then_some(7).into_iter().collect();
        let expected_hands: std::collections::BTreeSet<i32> =
            open_handed(expected_after_begin.is_some());
        assert_eq!(runtime.open_handed_actors(), expected_hands);
        let mut render_updates = Vec::new();
        runtime.drain_conversation_weapon_redraws(&mut render_updates);
        let expected_redraws = if expected_after_begin.is_some() {
            vec![ScriptRenderUpdate::ActorWeaponVisibilitySet { actor_guid: 7 }]
        } else {
            Vec::new()
        };
        assert_eq!(render_updates, expected_redraws);

        let live = LiveConversation {
            session_index: 0,
            script_guid: 1,
            starter_guid: 7,
            flags,
            talking_actor_guid: None,
            weapon_enabled_before,
            playback: playback(),
            next_advance_at: Instant::now(),
        };
        runtime.end_conversation_weapons(&live);
        let expected_hands: std::collections::BTreeSet<i32> =
            open_handed(expected_after_end.is_some());
        assert_eq!(runtime.open_handed_actors(), expected_hands);
        assert_eq!(
            runtime.world_state.actor(7).unwrap().weapon_enabled,
            expected_after_end
        );
        assert_eq!(runtime.world_state.actor(8).unwrap().weapon_enabled, None);
        let mut render_updates = Vec::new();
        runtime.drain_conversation_weapon_redraws(&mut render_updates);
        let expected_redraws = if expected_after_begin != expected_after_end {
            vec![ScriptRenderUpdate::ActorWeaponVisibilitySet { actor_guid: 7 }]
        } else {
            Vec::new()
        };
        assert_eq!(render_updates, expected_redraws);
    }
}

#[test]
pub(crate) fn conversation_chosen_args_use_post_transition_event_and_full_answer_duration() {
    assert_eq!(
        GameRuntime::conversation_chosen_args(11, 7, 2, 1_325, 42),
        [11, 7, 2, 1_325, 42]
    );
}

#[test]
pub(crate) fn conversation_text_time_matches_strtok_word_formula_and_copy_limit() {
    assert_eq!(GameRuntime::voice_text_duration_ms(""), 500);
    assert_eq!(GameRuntime::voice_text_duration_ms("one"), 850);
    assert_eq!(
        GameRuntime::voice_text_duration_ms(" one\r\ttwo\nthree "),
        1_550
    );
    assert_eq!(GameRuntime::voice_text_duration_ms("one,two"), 850);

    let overlong = "a ".repeat(600);
    assert_eq!(
        GameRuntime::voice_text_duration_ms(&overlong),
        512 * 350 + 500
    );
}

#[test]
pub(crate) fn conversation_duration_uses_text_fallback_only_without_audio() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    runtime
        .conversation_voice_subtitles
        .insert("spoken".to_owned(), "one two three".to_owned());

    assert_eq!(
        runtime.conversation_voice_or_text_duration_ms("spoken", 0, 125),
        1_550 + 500 + 125
    );
    assert_eq!(
        runtime.conversation_voice_or_text_duration_ms("missing", 0, 125),
        500 + 500 + 125
    );
    assert_eq!(
        runtime.conversation_voice_or_text_duration_ms("spoken", 0x10, 125),
        125
    );

    runtime
        .conversation_voice_duration_ms
        .insert("spoken".to_owned(), 1_234);
    assert_eq!(
        runtime.conversation_voice_or_text_duration_ms("spoken", 0, 125),
        1_234 + 500 + 125
    );
}

#[test]
pub(crate) fn conversation_voice_volume_matches_flag_priority() {
    assert_eq!(GameRuntime::conversation_voice_volume_percent(0), 75);
    assert_eq!(GameRuntime::conversation_voice_volume_percent(1), 50);
    assert_eq!(GameRuntime::conversation_voice_volume_percent(2), 63);
    assert_eq!(GameRuntime::conversation_voice_volume_percent(4), 87);
    assert_eq!(GameRuntime::conversation_voice_volume_percent(8), 100);
    assert_eq!(GameRuntime::conversation_voice_volume_percent(1 | 8), 50);
    assert_eq!(GameRuntime::conversation_voice_volume_percent(2 | 8), 63);
    assert_eq!(GameRuntime::conversation_voice_volume_percent(4 | 8), 87);
}

#[test]
pub(crate) fn conversation_party_teleport_uses_alternate_start_lookup() {
    let starts = vec![
        re_scene::RenderSceneCameraStartPlan {
            position: [116.0, 196.0, 0.0],
            forward: [1.0, 0.0, 0.0],
            sector_index: 8,
            start_index: 0,
            entrance_num: 0,
            order: 0,
        },
        re_scene::RenderSceneCameraStartPlan {
            position: [809.0, -144.0, 0.0],
            forward: [0.707, -0.707, 0.0],
            sector_index: 7,
            start_index: 1,
            entrance_num: 1,
            order: 0,
        },
    ];

    let start = conversation_start_for_party_order(&starts, 0, 1).expect("conversation entrance 0");
    assert_eq!(start.position, [116.0, 196.0, 0.0]);
    assert_eq!(start.forward, [1.0, 0.0, 0.0]);
    assert_eq!(start.sector_index, 8);
    assert!(conversation_start_for_party_order(&starts, 9, 0).is_none());

    let commands = party_teleport_transform_commands(
        &starts,
        &crate::RuntimeWorldCommand::TeleportPartyToConversation {
            actor_guid: i32::try_from(PLAYER_VISUAL_THING_GUID).expect("player guid"),
            entrance_num: 0,
        },
    );
    assert_eq!(commands.len(), 2);
    assert!(matches!(
        commands[0],
        crate::RuntimeWorldCommand::ThingSetPosition {
            thing_guid,
            position_bits: Some(bits),
            ..
        } if thing_guid == i32::try_from(PLAYER_VISUAL_THING_GUID).expect("player guid")
            && bits.map(f32::from_bits) == [116.0, 196.0, 0.0]
    ));
    assert!(matches!(
        commands[1],
        crate::RuntimeWorldCommand::ThingSetOrientation {
            thing_guid,
            orientation_bits: Some(bits),
            ..
        } if thing_guid == i32::try_from(PLAYER_VISUAL_THING_GUID).expect("player guid")
            && bits.map(f32::from_bits)
                == [0.0, 0.0, player_visual_yaw_degrees_from_forward([1.0, 0.0, 0.0])]
    ));
}

#[test]
pub(crate) fn read_text_resolution_requires_known_ntx_record_and_returns_canonical_key() {
    let table = re_formats::parse_ntx(
        "test.ntx",
        b"<TEXT BookEntry>\n<TITLE Test>\n<P>\nBody\n</TEXT>\n",
    )
    .expect("ntx");
    let catalog = table
        .texts
        .into_iter()
        .map(|text| (text.key.to_ascii_lowercase(), text))
        .collect::<BTreeMap<_, _>>();

    assert_eq!(
        resolved_read_text(&catalog, "bookentry").map(|text| text.key),
        Some("BookEntry".to_owned())
    );
    assert_eq!(resolved_read_text(&catalog, "MissingEntry"), None);
}

#[test]
pub(crate) fn conversation_move_stop_is_one_shot_and_motion_only() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSendToPos {
        actor_guid: 5,
        position_array: Some(1),
        position_bits: Some([100.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()]),
        speed_bits: 100.0f32.to_bits(),
    });
    world_state.actors.get_mut(&5).expect("actor").action_attack =
        Some(crate::RuntimeActorActionAttackState {
            target_guid: 9,
            attack_mode: 2,
            control_mod: 3,
        });
    let mut runtime = GameRuntime::from_world_state(world_state);
    assert!(runtime.play_actor_motion_set_mode(5, MOTION_WALK, true, 1.0));
    runtime.npc_chase_locomotion.insert(5);
    runtime.actor_nav_paths.insert(
        5,
        ActorNavPath {
            target: [100.0, 0.0, 0.0],
            waypoints: vec![[50.0, 0.0, 0.0]],
            next_waypoint: 0,
        },
    );
    runtime.actor_dazed_destinations.insert(5, [25.0, 0.0, 0.0]);
    runtime
        .actor_enemy_move_destinations
        .insert(5, [50.0, 0.0, 0.0]);
    runtime
        .actor_guard_move_destinations
        .insert(5, [75.0, 0.0, 0.0]);
    let enemy_deadline = Instant::now() + Duration::from_secs(1);
    let guard_deadline = Instant::now() + Duration::from_secs(2);
    runtime.actor_next_enemy_move_at.insert(5, enemy_deadline);
    runtime.actor_next_guard_move_at.insert(5, guard_deadline);
    runtime.world_move_stop_pending = true;

    let updates = runtime
        .consume_world_move_stop()
        .expect("one-shot move stop");
    assert_eq!(
        updates,
        vec![ActorMotionUpdate {
            actor_guid: 5,
            motion_mode: MOTION_STAND,
            speed: 1.0,
        }]
    );
    let actor = runtime.world_state.actor(5).expect("actor");
    assert!(actor.send_to_pos.is_none());
    assert_eq!(actor.action_attack.expect("attack intent").target_guid, 9);
    assert!(!actor.stopped_action);
    assert!(runtime.actor_nav_paths.is_empty());
    assert!(runtime.npc_chase_locomotion.is_empty());
    assert!(runtime.actor_dazed_destinations.is_empty());
    assert!(runtime.actor_enemy_move_destinations.is_empty());
    assert!(runtime.actor_guard_move_destinations.is_empty());
    assert_eq!(
        runtime.actor_next_enemy_move_at.get(&5),
        Some(&enemy_deadline)
    );
    assert_eq!(
        runtime.actor_next_guard_move_at.get(&5),
        Some(&guard_deadline)
    );
    assert_eq!(
        runtime
            .world_state
            .thing(5)
            .and_then(|thing| thing.motion)
            .map(|motion| motion.motion_set_mode),
        Some(MOTION_STAND)
    );
    assert!(runtime.consume_world_move_stop().is_none());

    runtime.world_move_stop_pending = true;
    let report = runtime.advance_timers(None);
    assert!(report.world_move_stopped);
    let report = runtime.advance_timers(None);
    assert!(!report.world_move_stopped);
}

#[test]
fn a_conversation_holds_its_actors_until_it_ends() {
    fn playback() -> crate::ConversationPlayback {
        let file = re_formats::parse_nco(
            "hold.nco",
            b"CONVERSATION: Test\n\
                  EVENT: Start\n\
                  DELAY: 1\n",
        )
        .expect("parse conversation");
        crate::ConversationPlayback::new(
            re_formats::find_conversation(&file, "Test")
                .expect("conversation")
                .clone(),
        )
        .expect("playback")
    }

    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(7, crate::RuntimeThingKind::Actor);
    world.seed_thing_kind(8, crate::RuntimeThingKind::Actor);
    world.seed_thing_kind(9, crate::RuntimeThingKind::Actor);
    let mut runtime = GameRuntime::from_world_state(world);
    let actor_guids = vec![7, 8];
    let weapon_enabled_before = runtime.begin_conversation_weapons(&actor_guids, 0);
    runtime.hold_conversation_actors(&actor_guids);
    let held = |runtime: &GameRuntime, guid| {
        runtime.world_state.actor(guid).unwrap().flags2 & AI_ACTOR_DISPATCH_BLOCKED_FLAG2 != 0
    };
    assert!(held(&runtime, 7));
    assert!(held(&runtime, 8));
    assert!(!held(&runtime, 9));

    let live = LiveConversation {
        session_index: 0,
        script_guid: 1,
        starter_guid: 7,
        flags: 0,
        talking_actor_guid: None,
        weapon_enabled_before,
        playback: playback(),
        next_advance_at: Instant::now(),
    };
    runtime.release_conversation_actors(&live);
    assert!(!held(&runtime, 7));
    assert!(!held(&runtime, 8));
}
