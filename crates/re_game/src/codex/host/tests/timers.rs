//! Tests: timer and expiry host methods.

use super::*;

pub(crate) fn timer_test_catalog() -> CodexNativeCatalog {
    test_catalog(vec![
        test_native_method(0, "Codex", "SetTimer", "(IIIFFFF)Z", false),
        test_native_method(1, "Codex", "KillTimer", "(II)Z", false),
        test_native_method(2, "Codex", "KillAllTimers", "(I)Z", false),
    ])
}

#[test]
pub(crate) fn runtime_dispatch_tracks_timers() {
    let mut host = RuntimeCodexHost::new(timer_test_catalog());
    let receiver = CodexHostValue::Object(1);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "SetTimer",
            descriptor: "(IIIFFFF)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(100),
                CodexHostValue::Int(250),
                CodexHostValue::Int(7),
                CodexHostValue::FloatBits(0.0f32.to_bits()),
                CodexHostValue::FloatBits(0.0f32.to_bits()),
                CodexHostValue::FloatBits(0.0f32.to_bits()),
                CodexHostValue::FloatBits(0.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.timer_count(), 1);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "KillTimer",
            descriptor: "(II)Z",
            static_method: false,
            args: &[receiver, CodexHostValue::Int(100), CodexHostValue::Int(7)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.timer_count(), 0);
}

#[test]
pub(crate) fn runtime_dispatch_records_story_commands() {
    let mut host = RuntimeCodexHost::new(story_command_test_catalog());
    host.register_string(21, "stores/testshop");
    host.register_string(22, "shop_desc");
    host.seed_buy_catalog(
        "stores/testshop.nbs",
        re_formats::parse_buy(b"d test_item 1\n"),
    );
    let receiver = CodexHostValue::Object(1);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "ExecuteConversation",
            descriptor: "(ILjava/lang/String;Ljava/lang/String;III)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(100),
                CodexHostValue::Object(11),
                CodexHostValue::Object(12),
                CodexHostValue::Int(3),
                CodexHostValue::Int(200),
                CodexHostValue::Int(300),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.conversation_events(),
        &[RuntimeConversationEvent::Execute {
            script_guid: 100,
            conversation_name: Some(11),
            conversation_file: Some(12),
            flags: 3,
            starter_guid: 200,
            npc_guid: 300,
        }]
    );

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "AddBuySell",
            descriptor: "(ILjava/lang/String;ILjava/lang/String;IFFI)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(100),
                CodexHostValue::Object(21),
                CodexHostValue::Int(400),
                CodexHostValue::Object(22),
                CodexHostValue::Int(5),
                CodexHostValue::FloatBits(1.25f32.to_bits()),
                CodexHostValue::FloatBits(0.5f32.to_bits()),
                CodexHostValue::Int(6),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.buy_sell_events(),
        &[RuntimeBuySellEvent::Add {
            script_guid: 100,
            filename: Some(21),
            thing_guid: 400,
            description_id: Some(22),
            flags: 5,
            buy_rate_bits: 1.25f32.to_bits(),
            sell_rate_bits: 0.5f32.to_bits(),
            sell_flags: 6,
        }]
    );

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "ExecuteText",
            descriptor: "(IIILjava/lang/String;)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(100),
                CodexHostValue::Int(200),
                CodexHostValue::Int(400),
                CodexHostValue::Object(31),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.text_events(),
        &[RuntimeTextEvent {
            script_guid: 100,
            owner_guid: 200,
            thing_guid: 400,
            text_name: Some(31),
        }]
    );

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexConsole",
            method_name: "PrintNLS",
            descriptor: "(IILjava/lang/String;I)V",
            static_method: true,
            args: &[
                CodexHostValue::Int(200),
                CodexHostValue::Int(0),
                CodexHostValue::Object(32),
                CodexHostValue::Int(0x00ff00),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert_eq!(
        host.console_print_events(),
        &[RuntimeConsolePrintEvent {
            operation: crate::ConsoleOperation::Print,
            client_guid: 200,
            flags: 0,
            message: Some(32),
            color: 0x00ff00,
            localized: true,
        }]
    );

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "PlayVideo",
            descriptor: "(ILjava/lang/String;I)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(100),
                CodexHostValue::Object(41),
                CodexHostValue::Int(7),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.video_events(),
        &[RuntimeVideoEvent {
            script_guid: 100,
            bink_name: Some(41),
            id: 7,
        }]
    );
    assert_eq!(host.take_video_events().len(), 1);
    assert!(host.take_video_events().is_empty());
}

#[test]
pub(crate) fn runtime_dispatch_tracks_world_state() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "AISetMainFlags",
            descriptor: "(I)I",
            static_method: true,
            args: &[CodexHostValue::Int(0x18)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "AIClearMainFlags",
            descriptor: "(I)I",
            static_method: true,
            args: &[CodexHostValue::Int(0x08)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x18))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "AIGetMainFlags",
            descriptor: "()I",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x10))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "SetWeatherEffect",
            descriptor: "(Ljava/lang/String;)V",
            static_method: true,
            args: &[CodexHostValue::Object(42)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "GetWeatherEffect",
            descriptor: "()Ljava/lang/String;",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Object(42))
    );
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
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSound",
            method_name: "GetMusicName",
            descriptor: "()Ljava/lang/String;",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Object(99))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSound",
            method_name: "StartMusic",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: true,
            args: &[CodexHostValue::Null, CodexHostValue::Int(55)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSound",
            method_name: "GetMusicName",
            descriptor: "()Ljava/lang/String;",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Null)
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSound",
            method_name: "GetMusicVolume",
            descriptor: "()I",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(55))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "SetChronicleFlag",
            descriptor: "(I)Z",
            static_method: true,
            args: &[CodexHostValue::Int(7)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "GetChronicleFlag",
            descriptor: "(I)Z",
            static_method: true,
            args: &[CodexHostValue::Int(7)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "ToggleChronicleFlag",
            descriptor: "(I)Z",
            static_method: true,
            args: &[CodexHostValue::Int(7)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexCamera",
            method_name: "AddFade",
            descriptor: "(IFFFZ)I",
            static_method: true,
            args: &[
                CodexHostValue::Int(5),
                CodexHostValue::FloatBits(0.0f32.to_bits()),
                CodexHostValue::FloatBits(255.0f32.to_bits()),
                CodexHostValue::FloatBits(1.5f32.to_bits()),
                CodexHostValue::Boolean(false),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::CameraFade {
            fade_guid: 1,
            client_guid: 5,
            target_bits,
            ..
        }) if *target_bits == 255.0f32.to_bits()
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexCamera",
            method_name: "AddFilter",
            descriptor: "(IFI)I",
            static_method: true,
            args: &[
                CodexHostValue::Int(5),
                CodexHostValue::FloatBits(13.5f32.to_bits()),
                CodexHostValue::Int(0x0080_80ff),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(2))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::CameraFilter {
            filter_guid: 2,
            client_guid: 5,
            filter_time_bits,
            color: 0x0080_80ff,
        }) if *filter_time_bits == 13.5f32.to_bits()
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorHealth",
            descriptor: "()F",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(100.0f32.to_bits()))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorMaxHealth",
            descriptor: "()F",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(100.0f32.to_bits()))
    );
    host.register_string(77, "saved value");
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "SaveBoolean",
            descriptor: "(Z)Z",
            static_method: true,
            args: &[CodexHostValue::Boolean(true)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "RestoreBoolean",
            descriptor: "()Z",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "RestoreBoolean",
            descriptor: "()Z",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "SaveInt",
            descriptor: "(I)Z",
            static_method: true,
            args: &[CodexHostValue::Int(123)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "RestoreInt",
            descriptor: "()I",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(123))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "SaveFloat",
            descriptor: "(F)Z",
            static_method: true,
            args: &[CodexHostValue::FloatBits(2.5f32.to_bits())],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "RestoreFloat",
            descriptor: "()F",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(2.5f32.to_bits()))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "SaveString",
            descriptor: "(Ljava/lang/String;)I",
            static_method: true,
            args: &[CodexHostValue::Object(77)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(11))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "RestoreString",
            descriptor: "()Ljava/lang/String;",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Object(77))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SpawnThing",
            descriptor: "(Ljava/lang/String;)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Object(77)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1_000_000))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingSpawn {
            owner_guid: 22,
            spawned_guid: 1_000_000,
            template_name: Some(77),
            ..
        })
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetTemplateName",
            descriptor: "()Ljava/lang/String;",
            static_method: false,
            args: &[CodexHostValue::Object(1_000_000)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Object(77))
    );
    let projectile_guid = host
        .fire_projectile_at_thing(22, "test_projectile", 31, None)
        .expect("projectile guid");
    assert_eq!(projectile_guid, 1_000_001);
    let projectile_template = match host.world_commands().last() {
        Some(RuntimeWorldCommand::ThingFireProjectileAtThing {
            owner_guid,
            projectile_guid,
            template_name,
            target_guid,
            fire_offset_array,
            fire_offset_bits,
        }) => {
            assert_eq!(*owner_guid, 22);
            assert_eq!(*projectile_guid, 1_000_001);
            assert_eq!(*target_guid, 31);
            assert_eq!(*fire_offset_array, None);
            assert_eq!(*fire_offset_bits, None);
            *template_name
        }
        command => panic!("unexpected projectile command: {command:?}"),
    };
    assert_eq!(
        projectile_template.and_then(|handle| host.string_value(handle)),
        Some("test_projectile")
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorShapeShift",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(77),
                CodexHostValue::Int(0x20),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorShapeShift {
            actor_guid: 22,
            template_name: Some(77),
            flags: 0x20,
            original_template_name: None,
        })
    ));
    let command_count = host.world_commands().len();
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorShapeShift",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(78),
                CodexHostValue::Int(0),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(host.world_commands().len(), command_count);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "IsActorShapeShifted",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorEndShapeShift",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorEndShapeShift {
            actor_guid: 22,
            old_template_name: Some(77),
            restored_template_name: None,
        })
    ));
    let command_count = host.world_commands().len();
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorEndShapeShift",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(host.world_commands().len(), command_count);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "IsActorShapeShifted",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SetRenderFlags",
            descriptor: "(I)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(0x05)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "ClearRenderFlags",
            descriptor: "(I)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(0x01)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x05))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetRenderFlags",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x04))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SetPhysicsFlags",
            descriptor: "(I)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(0x12)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "ClearPhysicsFlags",
            descriptor: "(I)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(0x02)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x12))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetPhysicsFlags",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x10))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SetCollideType",
            descriptor: "(I)I",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(3)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetCollideType",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(3))
    );
    host.set_thing_frame_positions(
        22,
        vec![
            [1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()],
            [4.0f32.to_bits(), 5.0f32.to_bits(), 6.0f32.to_bits()],
        ],
    );
    host.set_thing_frame_aux_vectors(
        22,
        vec![
            [10.0f32.to_bits(), 20.0f32.to_bits(), 30.0f32.to_bits()],
            [40.0f32.to_bits(), 50.0f32.to_bits(), 60.0f32.to_bits()],
        ],
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetFramePosition",
            descriptor: "(I)[F",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(1)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatArray3([
            4.0f32.to_bits(),
            5.0f32.to_bits(),
            6.0f32.to_bits()
        ]))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetNumFrames",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(2))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetCurFrame",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "MoveToFrame",
            descriptor: "(IF)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Int(1),
                CodexHostValue::FloatBits(150.0f32.to_bits())
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetGoalFrame",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    host.set_thing_current_frame(22, 1);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetCurFrame",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetFrameOrientation",
            descriptor: "(I)[F",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(1)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatArray3([
            40.0f32.to_bits(),
            50.0f32.to_bits(),
            60.0f32.to_bits()
        ]))
    );
    let frame_orientation = [15.0f32.to_bits(), 25.0f32.to_bits(), 35.0f32.to_bits()];
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SetFrameOrientation",
            descriptor: "(I[F)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Int(1),
                CodexHostValue::FloatArray3Handle(87, frame_orientation)
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingSetFrameOrientation {
            thing_guid: 22,
            frame_num: 1,
            orientation_array: Some(87),
            orientation_bits: Some(bits),
        }) if *bits == frame_orientation
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetFrameOrientation",
            descriptor: "(I)[F",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(1)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatArray3(frame_orientation))
    );
    let moved_position = [7.0f32.to_bits(), 8.0f32.to_bits(), 9.0f32.to_bits()];
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SetPosition",
            descriptor: "([F)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatArray3Handle(88, moved_position)
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingSetPosition {
            thing_guid: 22,
            position_array: Some(88),
            position_bits: Some(bits),
        }) if *bits == moved_position
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetPosition",
            descriptor: "()[F",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatArray3(moved_position))
    );
    let moved_orientation = [70.0f32.to_bits(), 80.0f32.to_bits(), 90.0f32.to_bits()];
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SetOrientation",
            descriptor: "([F)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatArray3Handle(89, moved_orientation)
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingSetOrientation {
            thing_guid: 22,
            orientation_array: Some(89),
            orientation_bits: Some(bits),
        }) if *bits == moved_orientation
    ));
    let look_at_position = [12.0f32.to_bits(), 13.0f32.to_bits(), 14.0f32.to_bits()];
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "LookAtPos",
            descriptor: "([F)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatArray3Handle(90, look_at_position)
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingLookAtPos {
            thing_guid: 22,
            position_array: Some(90),
            position_bits: Some(bits),
        }) if *bits == look_at_position
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetOrientation",
            descriptor: "()[F",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatArray3(moved_orientation))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "ClearFrames",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingClearFrames {
            thing_guid: 22,
            old_frame_count: 2,
        })
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetNumFrames",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SetVelocity",
            descriptor: "([F)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatArray3Handle(
                    88,
                    [1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits(),]
                ),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingSetVelocity {
            thing_guid: 22,
            velocity_array: Some(88),
            velocity_bits: Some(bits),
            rotational: false,
        }) if bits.map(f32::from_bits) == [1.0, 2.0, 3.0]
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetVelocity",
            descriptor: "()[F",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatArray3([
            1.0f32.to_bits(),
            2.0f32.to_bits(),
            3.0f32.to_bits(),
        ]))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SetRotVelocity",
            descriptor: "([F)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatArray3Handle(
                    89,
                    [4.0f32.to_bits(), 5.0f32.to_bits(), 6.0f32.to_bits(),]
                ),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetRotVelocity",
            descriptor: "()[F",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatArray3([
            4.0f32.to_bits(),
            5.0f32.to_bits(),
            6.0f32.to_bits(),
        ]))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "SetDescriptionID",
            descriptor: "(Ljava/lang/String;)Z",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Object(77)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "GetDescriptionID",
            descriptor: "()Ljava/lang/String;",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Object(77))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "SendActorToPos",
            descriptor: "([FF)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Array(88),
                CodexHostValue::FloatBits(90.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "StopActorAction",
            descriptor: "()V",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "HealActor",
            descriptor: "(F)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatBits(10.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorSetHealth {
            actor_guid: 22,
            old_health_bits,
            new_health_bits,
        }) if *old_health_bits == 100.0f32.to_bits()
            && *new_health_bits == 100.0f32.to_bits()
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "DamageActor",
            descriptor: "(FII)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatBits(25.0f32.to_bits()),
                CodexHostValue::Int(DAMAGE_TYPE_NORMAL),
                CodexHostValue::Int(7),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorDamage {
            actor_guid: 22,
            old_health_bits,
            new_health_bits,
            damage_bits,
            damage_type: DAMAGE_TYPE_NORMAL,
            damager_guid: 7,
        }) if *old_health_bits == 100.0f32.to_bits()
            && *new_health_bits == 75.0f32.to_bits()
            && *damage_bits == 25.0f32.to_bits()
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ReviveActor",
            descriptor: "(FF)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::FloatBits(100.0f32.to_bits()),
                CodexHostValue::FloatBits(100.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorSetHealth {
            actor_guid: 22,
            new_health_bits,
            ..
        }) if *new_health_bits == 100.0f32.to_bits()
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "ActorActionAttack",
            descriptor: "(III)Z",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Int(44),
                CodexHostValue::Int(2),
                CodexHostValue::Int(3),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorActionAttack {
            actor_guid: 22,
            target_guid: 44,
            attack_mode: 2,
            control_mod: 3,
        })
    ));
    assert_eq!(host.actor_targets_by_guid.get(&22), Some(&44));
    host.seed_actor_ai_mode(22, Some(3));
    host.seed_actor_mind_flags(22, 0x04);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AIGetMindFlags",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x04))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AIGetNumPets",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AIIsMesmerized",
            descriptor: "()I",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "CancelActorAction",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ActorStopAction { actor_guid: 22 })
    ));
    host.register_thing_kind(222, RuntimeThingKind::Actor);
    host.register_thing_kind(333, RuntimeThingKind::Player);
    host.register_thing_kind(444, RuntimeThingKind::Weapon);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "IsActorGuid",
            descriptor: "(I)Z",
            static_method: true,
            args: &[CodexHostValue::Int(222)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "IsActorGuid",
            descriptor: "(I)Z",
            static_method: true,
            args: &[CodexHostValue::Int(333)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "IsPlayerGuid",
            descriptor: "(I)Z",
            static_method: true,
            args: &[CodexHostValue::Int(333)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "IsItemGuid",
            descriptor: "(I)Z",
            static_method: true,
            args: &[CodexHostValue::Int(444)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
}

#[test]
pub(crate) fn thing_motion_action_and_animation_methods_track_runtime_state() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "StopMotion",
            descriptor: "()V",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingStopMotion { thing_guid: 22 })
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "StopAction",
            descriptor: "()V",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingStopAction { thing_guid: 22 })
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "StopActorMotion",
            descriptor: "()V",
            static_method: false,
            args: &[CodexHostValue::Object(33)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingStopMotion { thing_guid: 33 })
    ));

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "FreezeAnimations",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingSetAnimationsFrozen {
            thing_guid: 22,
            old_state: false,
            new_state: true,
        })
    ));
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexThing",
            method_name: "UnfreezeAnimations",
            descriptor: "()Z",
            static_method: false,
            args: &[CodexHostValue::Object(22)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert!(matches!(
        host.world_commands().last(),
        Some(RuntimeWorldCommand::ThingSetAnimationsFrozen {
            thing_guid: 22,
            old_state: true,
            new_state: false,
        })
    ));
}

#[test]
pub(crate) fn runtime_sequence_exit_methods_use_seeded_chronicle_context() {
    let mut host = RuntimeCodexHost::new(sequence_exit_test_catalog());
    host.set_sequence_current_location(7);
    host.set_sequence_location_name(7, "OldTown");
    host.seed_sequence_exit_default("OldTownDay", 11, true);
    host.seed_sequence_exit_default("OldTown", 11, false);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "GetCurrentLocation",
            descriptor: "()I",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(7))
    );
    let CodexNativeOutcome::Returned(CodexHostValue::Object(location_name)) =
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "GetLocationName",
            descriptor: "(I)Ljava/lang/String;",
            static_method: true,
            args: &[CodexHostValue::Int(7)],
        })
    else {
        panic!("GetLocationName did not return a string handle");
    };
    assert_eq!(host.string_value(location_name), Some("OldTown"));
    let CodexNativeOutcome::Returned(CodexHostValue::Object(location_name)) =
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "GetLocationName",
            descriptor: "(I)Ljava/lang/String;",
            static_method: true,
            args: &[CodexHostValue::Int(999)],
        })
    else {
        panic!("GetLocationName did not return a string handle");
    };
    assert_eq!(
        host.string_value(location_name),
        Some("*** ERROR : Invalid Location ***")
    );

    let old_town = host.intern_host_string("OldTown");
    let old_town_day = host.intern_host_string("OldTownDay");
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "IsExitValid",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: true,
            args: &[CodexHostValue::Object(old_town), CodexHostValue::Int(11)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "IsExitClosed",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: true,
            args: &[CodexHostValue::Object(old_town), CodexHostValue::Int(11)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "IsExitValid",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: true,
            args: &[
                CodexHostValue::Object(old_town_day),
                CodexHostValue::Int(11),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "IsExitClosed",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: true,
            args: &[
                CodexHostValue::Object(old_town_day),
                CodexHostValue::Int(11),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "IsExitValid",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: true,
            args: &[CodexHostValue::Object(old_town), CodexHostValue::Int(99)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
}

#[test]
pub(crate) fn runtime_sequence_open_and_close_exit_override_defaults() {
    let mut host = RuntimeCodexHost::new(sequence_exit_test_catalog());
    host.seed_sequence_exit_default("OldTownDay", 11, true);
    let old_town_day = host.intern_host_string("OldTownDay");

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "OpenExit",
            descriptor: "(Ljava/lang/String;I)V",
            static_method: true,
            args: &[
                CodexHostValue::Object(old_town_day),
                CodexHostValue::Int(11),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "IsExitClosed",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: true,
            args: &[
                CodexHostValue::Object(old_town_day),
                CodexHostValue::Int(11),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "CloseExit",
            descriptor: "(Ljava/lang/String;I)V",
            static_method: true,
            args: &[
                CodexHostValue::Object(old_town_day),
                CodexHostValue::Int(11),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "IsExitClosed",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: true,
            args: &[
                CodexHostValue::Object(old_town_day),
                CodexHostValue::Int(11),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
}

#[test]
pub(crate) fn runtime_sequence_change_exit_requires_chronicle_slot() {
    let mut host = RuntimeCodexHost::new(sequence_exit_test_catalog());
    host.set_sequence_location_name(0, "OldTown");
    host.set_sequence_location_name(1, "Inn4Stags");
    host.seed_sequence_exit_default("OldTown", 10, false);
    let old_town = host.intern_host_string("OldTown");
    let inn4_stags = host.intern_host_string("Inn4Stags");
    let missing = host.intern_host_string("MissingLocation");

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "ChangeExit",
            descriptor: "(Ljava/lang/String;ILjava/lang/String;I)Z",
            static_method: true,
            args: &[
                CodexHostValue::Object(old_town),
                CodexHostValue::Int(10),
                CodexHostValue::Object(inn4_stags),
                CodexHostValue::Int(0),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    let command_count = host.world_commands().len();

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "ChangeExit",
            descriptor: "(Ljava/lang/String;ILjava/lang/String;I)Z",
            static_method: true,
            args: &[
                CodexHostValue::Object(old_town),
                CodexHostValue::Int(99),
                CodexHostValue::Object(inn4_stags),
                CodexHostValue::Int(0),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(host.world_commands().len(), command_count);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "ChangeExit",
            descriptor: "(Ljava/lang/String;ILjava/lang/String;I)Z",
            static_method: true,
            args: &[
                CodexHostValue::Object(old_town),
                CodexHostValue::Int(10),
                CodexHostValue::Object(missing),
                CodexHostValue::Int(0),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(host.world_commands().len(), command_count);
}

#[test]
pub(crate) fn exit_state_from_another_session_replaces_this_hosts_own() {
    let mut host = RuntimeCodexHost::new(sequence_exit_test_catalog());
    let convent = host.intern_host_string("Convent");
    let is_closed = |host: &mut RuntimeCodexHost| {
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "IsExitClosed",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: true,
            args: &[CodexHostValue::Object(convent), CodexHostValue::Int(1)],
        })
    };
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSequence",
            method_name: "OpenExit",
            descriptor: "(Ljava/lang/String;I)V",
            static_method: true,
            args: &[CodexHostValue::Object(convent), CodexHostValue::Int(1)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );

    host.apply_shared_exit_state("Convent", 1, true);
    assert_eq!(
        is_closed(&mut host),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );

    host.apply_shared_exit_state("convent", 1, false);
    assert_eq!(
        is_closed(&mut host),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
}

#[test]
fn console_commands_queue_in_order_and_reject_script_file_writes() {
    let mut host = RuntimeCodexHost::new(timer_test_catalog());
    let mut run = |line: &str| {
        let handle = host.intern_host_string(line);
        host.call_real(CodexNativeCall {
            class_name: "CodexConsole",
            method_name: "Execute",
            descriptor: "(Ljava/lang/String;)Z",
            static_method: true,
            args: &[CodexHostValue::Object(handle)],
        })
    };
    for (line, ok) in [
        ("echo test", true),
        ("savepath test", false),
        ("quit", false),
        ("cash 10", true),
    ] {
        assert_eq!(
            run(line),
            Some(CodexNativeOutcome::Returned(CodexHostValue::Boolean(ok)))
        );
    }
    let events = host.console_print_events();
    assert_eq!(events.len(), 2);
    assert_eq!(
        host.string_value(events[1].message.unwrap()),
        Some("cash 10")
    );
}
