//! Tests: sound, music and video host methods.

use super::*;

#[test]
pub(crate) fn sound_runtime_emits_playback_control_commands() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    let title = host.intern_host_string("Anezka_Theme.mp3");

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSound",
            method_name: "CreateLocal",
            descriptor: "(ILjava/lang/String;IIII)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(500),
                CodexHostValue::Int(12),
                CodexHostValue::Object(55),
                CodexHostValue::Int(80),
                CodexHostValue::Int(-10),
                CodexHostValue::Int(0x200),
                CodexHostValue::Int(7),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::SoundCreateLocal {
            sound_guid: 1,
            script_guid: 12,
            name: Some(55),
            volume: 80,
            pan: -10,
            flags: 0x200,
            client_guid: 7,
        })
    ));
    let position_bits = [1.25f32.to_bits(), (-2.5f32).to_bits(), 9.0f32.to_bits()];
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSound",
            method_name: "CreateAtPos",
            descriptor: "(ILjava/lang/String;FFIII[F)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(501),
                CodexHostValue::Int(13),
                CodexHostValue::Object(56),
                CodexHostValue::FloatBits(100.0f32.to_bits()),
                CodexHostValue::FloatBits(900.0f32.to_bits()),
                CodexHostValue::Int(75),
                CodexHostValue::Int(5),
                CodexHostValue::Int(0x400),
                CodexHostValue::FloatArray3(position_bits),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(2))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::SoundCreateAtPos {
            sound_guid: 2,
            script_guid: 13,
            name: Some(56),
            min_dist_bits,
            max_dist_bits,
            volume: 75,
            pan: 5,
            flags: 0x400,
            position_bits: actual,
        }) if *min_dist_bits == 100.0f32.to_bits()
            && *max_dist_bits == 900.0f32.to_bits()
            && *actual == position_bits
    ));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSound",
            method_name: "StartMusic",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: true,
            args: &[CodexHostValue::Object(title), CodexHostValue::Int(64)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::SoundStartMusic { name: Some(name), volume: 64 })
            if *name == title
    ));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSound",
            method_name: "SetMusicVolume",
            descriptor: "(I)V",
            static_method: true,
            args: &[CodexHostValue::Int(37)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::SoundSetMusicVolume { volume: 37 })
    ));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSound",
            method_name: "StopMusic",
            descriptor: "()V",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::SoundStopMusic)
    ));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSound",
            method_name: "StartAmbient",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: true,
            args: &[CodexHostValue::Object(title), CodexHostValue::Int(82)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::SoundStartAmbient { name: Some(name), volume: 82 })
            if *name == title
    ));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSound",
            method_name: "Stop",
            descriptor: "()V",
            static_method: false,
            args: &[CodexHostValue::Object(1234)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::SoundStop { sound_guid: 1234 })
    ));
}

/// Music for a talk gives way to the scene's own once the talk is over, whichever layer asks.
#[test]
fn what_played_before_can_be_brought_back() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    let mut other = host.clone();
    let track = |name: &str| Track {
        name: name.into(),
        volume: 100,
    };
    let playing = std::sync::Arc::new(std::sync::Mutex::new(Playing {
        music: track("MD_Explore_1.mp3"),
        ambient: Track::default(),
    }));
    for host in [&mut host, &mut other] {
        host.seed_playing(playing.clone());
    }
    let (name, volume) = (
        host.track_name(|playing| &playing.music),
        host.track_volume(|playing| &playing.music),
    );
    let (
        CodexNativeOutcome::Returned(name),
        CodexNativeOutcome::Returned(volume @ CodexHostValue::Int(100)),
    ) = (name, volume)
    else {
        panic!("the scene plays nothing");
    };
    host.stop_music(&[]);
    let quiet = other.track_name(|playing| &playing.music);
    let empty = other.intern_host_string("");
    assert_eq!(
        quiet,
        CodexNativeOutcome::Returned(CodexHostValue::Object(empty))
    );
    let talk = host.intern_host_string("MD_Conversation_1.mp3");
    host.start_music(&[CodexHostValue::Object(talk), CodexHostValue::Int(50)]);
    let louder = other.track_volume(|playing| &playing.music);
    assert_eq!(
        louder,
        CodexNativeOutcome::Returned(CodexHostValue::Int(50))
    );
    host.stop_music(&[]);
    let back = host.start_music(&[name, volume]);
    assert_eq!(
        back,
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    let now = playing.lock().unwrap().music.clone();
    assert_eq!(now, track("MD_Explore_1.mp3"));
}
