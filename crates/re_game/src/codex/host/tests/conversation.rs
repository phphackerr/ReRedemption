//! Tests: conversation, voice and readable-text host methods.

use super::*;

#[test]
pub(crate) fn execute_conversation_validates_seeded_conversation_catalog() {
    let mut host = RuntimeCodexHost::new(story_command_test_catalog());
    host.register_string(11, "TestConversation");
    host.register_string(12, "Conversations\\TestFile.nco");
    host.register_string(13, "MissingConversation");
    host.register_string(14, "MissingFile.nco");
    host.seed_conversation("testfile.nco", "testconversation");
    let receiver = CodexHostValue::Object(1);

    let execute = |host: &mut RuntimeCodexHost, name_handle, file_handle| {
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "ExecuteConversation",
            descriptor: "(ILjava/lang/String;Ljava/lang/String;III)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(100),
                CodexHostValue::Object(name_handle),
                CodexHostValue::Object(file_handle),
                CodexHostValue::Int(4),
                CodexHostValue::Int(200),
                CodexHostValue::Int(300),
            ],
        })
    };

    assert_eq!(
        execute(&mut host, 11, 12),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.conversation_events().len(), 1);

    assert_eq!(
        execute(&mut host, 13, 12),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(
        execute(&mut host, 11, 14),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(host.conversation_events().len(), 1);
}

#[test]
pub(crate) fn play_voice_returns_whole_second_duration_and_rejects_unknown_voice() {
    let catalog = test_catalog(vec![test_native_method(
        0,
        "CodexSound",
        "PlayVoice",
        "(ILjava/lang/String;I)F",
        true,
    )]);
    let mut host = RuntimeCodexHost::new(catalog);
    host.register_string(77, "Christof_17_1_584");
    host.register_string(78, "missing_voice");
    host.set_voice_timing(crate::VoiceTimingCatalog::with_durations(&[(
        "christof_17_1_584",
        6_900,
    )]));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSound",
            method_name: "PlayVoice",
            descriptor: "(ILjava/lang/String;I)F",
            static_method: true,
            args: &[
                CodexHostValue::Int(22),
                CodexHostValue::Object(77),
                CodexHostValue::Int(75),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(6.0f32.to_bits()))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::SoundPlayVoice {
            source_guid: 22,
            voice_id: Some(77),
            volume: 75,
        })
    ));
    let command_count = host.world_commands().len();
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSound",
            method_name: "PlayVoice",
            descriptor: "(ILjava/lang/String;I)F",
            static_method: true,
            args: &[
                CodexHostValue::Int(22),
                CodexHostValue::Object(78),
                CodexHostValue::Int(75),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(0.0f32.to_bits()))
    );
    assert_eq!(host.world_commands().len(), command_count);
}
