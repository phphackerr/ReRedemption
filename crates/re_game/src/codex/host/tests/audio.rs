//! Tests: sound, music and video host methods.

use super::*;

#[test]
pub(crate) fn sound_runtime_emits_playback_control_commands() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());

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
            args: &[CodexHostValue::Object(99), CodexHostValue::Int(64)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::SoundStartMusic {
            name: Some(99),
            volume: 64
        })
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
            args: &[CodexHostValue::Object(77), CodexHostValue::Int(82)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::SoundStartAmbient {
            name: Some(77),
            volume: 82
        })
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
