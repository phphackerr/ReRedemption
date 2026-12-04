//! Tests: host-call dispatch and value conversion.

use super::*;

pub(crate) fn test_native_method(
    id: u16,
    class_name: &str,
    method_name: &str,
    descriptor_text: &str,
    static_method: bool,
) -> NativeMethodAbi {
    let descriptor = parse_codex_method_descriptor(descriptor_text).unwrap();
    NativeMethodAbi {
        id,
        class_name: class_name.to_owned(),
        method_name: method_name.to_owned(),
        descriptor: descriptor_text.to_owned(),
        static_method,
        private_method: false,
        parameters: descriptor.parameters,
        return_type: descriptor.return_type,
        parameter_slot_count: descriptor.parameter_slot_count,
        local_argument_slot_count: descriptor.parameter_slot_count
            + if static_method { 0 } else { 1 },
        parsed: true,
    }
}

pub(crate) fn test_catalog(methods: Vec<NativeMethodAbi>) -> CodexNativeCatalog {
    let mut method_indices = BTreeMap::new();
    for (index, method) in methods.iter().enumerate() {
        method_indices.insert(
            native_method_key(&method.class_name, &method.method_name, &method.descriptor),
            index,
        );
    }
    CodexNativeCatalog {
        methods,
        duplicate_method_count: 0,
        method_indices,
    }
}

pub(crate) fn story_command_test_catalog() -> CodexNativeCatalog {
    test_catalog(vec![
        test_native_method(
            0,
            "Codex",
            "ExecuteConversation",
            "(ILjava/lang/String;Ljava/lang/String;III)Z",
            false,
        ),
        test_native_method(1, "Codex", "BeginConversation", "(III)Z", false),
        test_native_method(2, "Codex", "EndConversation", "(III)Z", false),
        test_native_method(3, "Codex", "ExecuteBuySell", "(IIII)Z", false),
        test_native_method(
            4,
            "Codex",
            "AddBuySell",
            "(ILjava/lang/String;ILjava/lang/String;IFFI)Z",
            false,
        ),
        test_native_method(5, "Codex", "BeginBuySell", "(II)Z", false),
        test_native_method(6, "Codex", "EndBuySell", "(II)Z", false),
        test_native_method(10, "Codex", "RefillAllBuySells", "()V", false),
        test_native_method(7, "Codex", "ExecuteText", "(IIILjava/lang/String;)Z", false),
        test_native_method(8, "Codex", "PlayVideo", "(ILjava/lang/String;I)Z", false),
        test_native_method(
            9,
            "CodexConsole",
            "PrintNLS",
            "(IILjava/lang/String;I)V",
            true,
        ),
    ])
}

pub(crate) fn world_state_test_catalog() -> CodexNativeCatalog {
    test_catalog(vec![
        test_native_method(0, "Codex", "AIGetMainFlags", "()I", true),
        test_native_method(1, "Codex", "AISetMainFlags", "(I)I", true),
        test_native_method(2, "Codex", "AIClearMainFlags", "(I)I", true),
        test_native_method(3, "Codex", "GetWeatherEffect", "()Ljava/lang/String;", true),
        test_native_method(
            4,
            "Codex",
            "SetWeatherEffect",
            "(Ljava/lang/String;)V",
            true,
        ),
        test_native_method(
            5,
            "CodexSound",
            "StartMusic",
            "(Ljava/lang/String;I)Z",
            true,
        ),
        test_native_method(
            6,
            "CodexSound",
            "GetMusicName",
            "()Ljava/lang/String;",
            true,
        ),
        test_native_method(7, "CodexSound", "GetMusicVolume", "()I", true),
        test_native_method(8, "CodexSound", "StopMusic", "()V", true),
        test_native_method(300, "CodexSound", "SetMusicVolume", "(I)V", true),
        test_native_method(
            301,
            "CodexSound",
            "StartAmbient",
            "(Ljava/lang/String;I)Z",
            true,
        ),
        test_native_method(302, "CodexSound", "StopAmbient", "()V", true),
        test_native_method(303, "CodexSound", "SetAmbientVolume", "(I)V", true),
        test_native_method(304, "CodexSound", "Stop", "()V", false),
        test_native_method(
            305,
            "CodexSound",
            "CreateLocal",
            "(ILjava/lang/String;IIII)I",
            false,
        ),
        test_native_method(
            306,
            "CodexSound",
            "CreateAtPos",
            "(ILjava/lang/String;FFIII[F)I",
            false,
        ),
        test_native_method(9, "CodexSequence", "GetChronicleFlag", "(I)Z", true),
        test_native_method(10, "CodexSequence", "SetChronicleFlag", "(I)Z", true),
        test_native_method(11, "CodexSequence", "ToggleChronicleFlag", "(I)Z", true),
        test_native_method(12, "CodexCamera", "AddFade", "(IFFFZ)I", true),
        test_native_method(399, "CodexCamera", "AddFilter", "(IFI)I", true),
        test_native_method(400, "CodexActor", "GetActorType", "()I", false),
        test_native_method(401, "CodexActor", "SetActorType", "(I)I", false),
        test_native_method(13, "CodexActor", "GetActorHealth", "()F", false),
        test_native_method(14, "CodexActor", "GetActorMaxHealth", "()F", false),
        test_native_method(15, "CodexActor", "SetActorMaxHealth", "(F)F", false),
        test_native_method(114, "CodexActor", "GetActorBaseSoak", "(I)F", false),
        test_native_method(115, "CodexActor", "SetActorBaseSoak", "(IF)F", false),
        test_native_method(16, "CodexSequence", "SaveBoolean", "(Z)Z", true),
        test_native_method(17, "CodexSequence", "RestoreBoolean", "()Z", true),
        test_native_method(18, "CodexSequence", "SaveInt", "(I)Z", true),
        test_native_method(19, "CodexSequence", "RestoreInt", "()I", true),
        test_native_method(20, "CodexSequence", "SaveFloat", "(F)Z", true),
        test_native_method(21, "CodexSequence", "RestoreFloat", "()F", true),
        test_native_method(
            22,
            "CodexSequence",
            "SaveString",
            "(Ljava/lang/String;)I",
            true,
        ),
        test_native_method(
            23,
            "CodexSequence",
            "RestoreString",
            "()Ljava/lang/String;",
            true,
        ),
        test_native_method(
            24,
            "CodexThing",
            "SpawnThing",
            "(Ljava/lang/String;)I",
            false,
        ),
        test_native_method(25, "CodexThing", "GetRenderFlags", "()I", false),
        test_native_method(26, "CodexThing", "SetRenderFlags", "(I)I", false),
        test_native_method(27, "CodexThing", "ClearRenderFlags", "(I)I", false),
        test_native_method(28, "CodexThing", "GetPhysicsFlags", "()I", false),
        test_native_method(29, "CodexThing", "SetPhysicsFlags", "(I)I", false),
        test_native_method(30, "CodexThing", "ClearPhysicsFlags", "(I)I", false),
        test_native_method(31, "CodexThing", "GetCollideType", "()I", false),
        test_native_method(32, "CodexThing", "SetCollideType", "(I)I", false),
        test_native_method(33, "CodexThing", "SetVelocity", "([F)Z", false),
        test_native_method(34, "CodexThing", "SetRotVelocity", "([F)Z", false),
        test_native_method(196, "CodexThing", "GetVelocity", "()[F", false),
        test_native_method(197, "CodexThing", "GetRotVelocity", "()[F", false),
        test_native_method(198, "CodexThing", "IsMoving", "()Z", false),
        test_native_method(199, "CodexThing", "GetMoveType", "()I", false),
        test_native_method(200, "CodexThing", "SetMoveType", "(I)I", false),
        test_native_method(
            201,
            "CodexThing",
            "FireProjectileAtThing",
            "(Ljava/lang/String;I[F)I",
            false,
        ),
        test_native_method(
            202,
            "CodexThing",
            "FireProjectileAtPos",
            "(Ljava/lang/String;[F[F)I",
            false,
        ),
        test_native_method(
            35,
            "CodexThing",
            "GetDescriptionID",
            "()Ljava/lang/String;",
            false,
        ),
        test_native_method(
            36,
            "CodexThing",
            "SetDescriptionID",
            "(Ljava/lang/String;)Z",
            false,
        ),
        test_native_method(37, "CodexActor", "SendActorToPos", "([FF)Z", false),
        test_native_method(38, "CodexActor", "StopActorAction", "()V", false),
        test_native_method(39, "CodexActor", "HealActor", "(F)Z", false),
        test_native_method(40, "CodexThing", "SetPosition", "([F)Z", false),
        test_native_method(41, "CodexThing", "GetPosition", "()[F", false),
        test_native_method(42, "CodexThing", "SetOrientation", "([F)Z", false),
        test_native_method(43, "CodexThing", "GetOrientation", "()[F", false),
        test_native_method(44, "CodexThing", "LookAtThing", "(I)Z", false),
        test_native_method(45, "CodexThing", "LookAtPos", "([F)Z", false),
        test_native_method(47, "CodexActor", "DamageActor", "(FII)Z", false),
        test_native_method(48, "CodexActor", "ReviveActor", "(FF)Z", false),
        test_native_method(49, "CodexActor", "CancelActorAction", "()Z", false),
        test_native_method(50, "CodexActor", "ActorActionAttack", "(III)Z", false),
        test_native_method(
            185,
            "CodexActor",
            "ActorActionCast",
            "(ILjava/lang/String;)Z",
            false,
        ),
        test_native_method(
            186,
            "CodexActor",
            "ActorActionCastPos",
            "([FLjava/lang/String;)Z",
            false,
        ),
        test_native_method(187, "CodexProjectile", "GetProjectileFlags", "()I", false),
        test_native_method(188, "CodexProjectile", "SetProjectileFlags", "(I)I", false),
        test_native_method(
            189,
            "CodexProjectile",
            "ClearProjectileFlags",
            "(I)I",
            false,
        ),
        test_native_method(190, "CodexProjectile", "GetProjectileDamage", "()I", false),
        test_native_method(191, "CodexProjectile", "SetProjectileDamage", "(I)I", false),
        test_native_method(
            192,
            "CodexProjectile",
            "GetProjectileDamageType",
            "()I",
            false,
        ),
        test_native_method(
            193,
            "CodexProjectile",
            "SetProjectileDamageType",
            "(I)I",
            false,
        ),
        test_native_method(194, "CodexProjectile", "GetProjectileOwner", "()I", false),
        test_native_method(195, "CodexProjectile", "SetProjectileOwner", "(I)I", false),
        test_native_method(81, "CodexActor", "ActorFrenzy", "()Z", false),
        test_native_method(82, "CodexActor", "ActorUnfrenzy", "()Z", false),
        test_native_method(83, "CodexActor", "IsActorRestrained", "()Z", false),
        test_native_method(84, "CodexActor", "ActorRestrain", "()Z", false),
        test_native_method(85, "CodexActor", "ActorUnrestrain", "()Z", false),
        test_native_method(86, "CodexActor", "ActorStill", "()Z", false),
        test_native_method(
            51,
            "CodexThing",
            "GetTemplateName",
            "()Ljava/lang/String;",
            false,
        ),
        test_native_method(
            52,
            "CodexActor",
            "ActorShapeShift",
            "(Ljava/lang/String;I)Z",
            false,
        ),
        test_native_method(53, "CodexActor", "ActorEndShapeShift", "()Z", false),
        test_native_method(54, "CodexActor", "IsActorShapeShifted", "()Z", false),
        test_native_method(55, "CodexActor", "AIIsAfraid", "()I", false),
        test_native_method(56, "CodexActor", "AIIsDazed", "()I", false),
        test_native_method(57, "CodexActor", "AIIsMesmerized", "()I", false),
        test_native_method(58, "CodexActor", "AIIsPossessing", "()I", false),
        test_native_method(59, "CodexActor", "AIIsPet", "()I", false),
        test_native_method(60, "CodexActor", "AIGetNumPets", "()I", false),
        test_native_method(61, "CodexActor", "AIGetMindFlags", "()I", false),
        test_native_method(181, "CodexActor", "AIGetMode", "()I", false),
        test_native_method(182, "CodexActor", "AIIsModeLocked", "()Z", false),
        test_native_method(183, "CodexActor", "AILockMode", "()Z", false),
        test_native_method(184, "CodexActor", "AIUnlockMode", "()Z", false),
        test_native_method(185, "CodexActor", "AIIsFrenzied", "()Z", false),
        test_native_method(186, "CodexActor", "AIIsPossessed", "()Z", false),
        test_native_method(62, "CodexActor", "GetActorStat", "(I)F", false),
        test_native_method(63, "CodexActor", "SetActorStat", "(IF)F", false),
        test_native_method(64, "CodexActor", "GetActorBaseStat", "(I)F", false),
        test_native_method(65, "CodexActor", "SetActorBaseStat", "(IF)F", false),
        test_native_method(
            66,
            "CodexActor",
            "SetActorDisciplineLevel",
            "(Ljava/lang/String;I)Z",
            false,
        ),
        test_native_method(
            67,
            "CodexActor",
            "GetActorDisciplineLevel",
            "(Ljava/lang/String;)I",
            false,
        ),
        test_native_method(
            68,
            "CodexActor",
            "SetActorDisciplineSlot",
            "(Ljava/lang/String;I)Z",
            false,
        ),
        test_native_method(69, "CodexActor", "GetActorHeldItem", "()I", false),
        test_native_method(70, "CodexActor", "DestroyActorHeldItem", "()Z", false),
        test_native_method(71, "CodexActor", "EnableActorArmor", "(Z)V", false),
        test_native_method(72, "CodexActor", "AddToActorInventory", "(I)Z", false),
        test_native_method(73, "CodexActor", "GetActorFirstInventoryItem", "()I", false),
        test_native_method(
            74,
            "CodexActor",
            "SetActorNoItemArmor",
            "(Ljava/lang/String;)V",
            false,
        ),
        test_native_method(75, "CodexItem", "GetItemFlags", "()I", false),
        test_native_method(76, "CodexItem", "SetItemFlags", "(I)I", false),
        test_native_method(77, "CodexItem", "ClearItemFlags", "(I)I", false),
        test_native_method(78, "CodexItem", "GetPrevInventoryItem", "()I", false),
        test_native_method(79, "CodexItem", "GetNextInventoryItem", "()I", false),
        test_native_method(80, "CodexItem", "RemoveItemFromInventory", "()I", false),
        test_native_method(87, "CodexPlayer", "GetCurrentPlayer", "()I", true),
        test_native_method(
            88,
            "CodexPlayer",
            "GetPlayerName",
            "()Ljava/lang/String;",
            false,
        ),
        test_native_method(
            89,
            "CodexPlayer",
            "SetPlayerName",
            "(Ljava/lang/String;)Z",
            false,
        ),
        test_native_method(90, "CodexPlayer", "AwardPlayerExperience", "(I)Z", false),
        test_native_method(
            91,
            "CodexPlayer",
            "GetPlayerGroupLevel",
            "(Ljava/lang/String;)I",
            false,
        ),
        test_native_method(
            92,
            "CodexPlayer",
            "SetPlayerGroupLevel",
            "(Ljava/lang/String;I)I",
            false,
        ),
        test_native_method(93, "CodexPlayer", "GetNumPartyPlayers", "()I", true),
        test_native_method(94, "CodexPlayer", "GetPartyPlayer", "(I)I", true),
        test_native_method(95, "CodexPlayer", "AddToParty", "()Z", false),
        test_native_method(96, "CodexPlayer", "RemoveFromParty", "()Z", false),
        test_native_method(97, "CodexPlayer", "AwardPartyExperience", "(I)V", true),
        test_native_method(98, "CodexPlayer", "GetMaxMPPlayers", "()I", true),
        test_native_method(99, "CodexPlayer", "GetNumMPPlayers", "()I", true),
        test_native_method(100, "CodexPlayer", "GetMPPlayer", "(I)I", true),
        test_native_method(
            101,
            "CodexPlayer",
            "GetPlayerDisciplineState",
            "(Ljava/lang/String;)Z",
            false,
        ),
        test_native_method(
            102,
            "CodexPlayer",
            "SetPlayerDisciplineState",
            "(Ljava/lang/String;Z)Z",
            false,
        ),
        test_native_method(
            103,
            "CodexPlayer",
            "GetPlayerDisciplineReloadTime",
            "(I)I",
            false,
        ),
        test_native_method(104, "CodexThing", "StopMotion", "()V", false),
        test_native_method(105, "CodexThing", "StopAction", "()V", false),
        test_native_method(106, "CodexThing", "FreezeAnimations", "()Z", false),
        test_native_method(107, "CodexThing", "UnfreezeAnimations", "()Z", false),
        test_native_method(108, "CodexActor", "StopActorMotion", "()V", false),
        test_native_method(109, "CodexThing", "SetAlpha", "(FF)V", false),
        test_native_method(110, "CodexThing", "SetScale", "(FF)V", false),
        test_native_method(111, "CodexThing", "SetScale", "([FF)V", false),
        test_native_method(
            112,
            "CodexThing",
            "SetShell",
            "(Ljava/lang/String;IFFFF)V",
            false,
        ),
        test_native_method(113, "CodexThing", "EndShell", "()V", false),
        test_native_method(39, "Codex", "IsActorGuid", "(I)Z", true),
        test_native_method(40, "Codex", "IsPlayerGuid", "(I)Z", true),
        test_native_method(41, "Codex", "IsItemGuid", "(I)Z", true),
        test_native_method(42, "Codex", "IsArmorGuid", "(I)Z", true),
        test_native_method(43, "Codex", "IsWeaponGuid", "(I)Z", true),
        test_native_method(44, "Codex", "IsRegionGuid", "(I)Z", true),
        test_native_method(45, "Codex", "IsPropGuid", "(I)Z", true),
        test_native_method(46, "CodexThing", "GetFramePosition", "(I)[F", false),
        test_native_method(47, "CodexThing", "GetFrameOrientation", "(I)[F", false),
        test_native_method(48, "CodexThing", "SetFrameOrientation", "(I[F)Z", false),
        test_native_method(49, "CodexThing", "GetNumFrames", "()I", false),
        test_native_method(50, "CodexThing", "GetCurFrame", "()I", false),
        test_native_method(51, "CodexThing", "GetGoalFrame", "()I", false),
        test_native_method(52, "CodexThing", "ClearFrames", "()Z", false),
        test_native_method(53, "CodexThing", "AllocateFrames", "(I)Z", false),
        test_native_method(54, "CodexThing", "MoveToFrame", "(IF)Z", false),
    ])
}

pub(crate) fn sequence_exit_test_catalog() -> CodexNativeCatalog {
    test_catalog(vec![
        test_native_method(0, "CodexSequence", "GetCurrentLocation", "()I", true),
        test_native_method(
            1,
            "CodexSequence",
            "GetLocationName",
            "(I)Ljava/lang/String;",
            true,
        ),
        test_native_method(
            2,
            "CodexSequence",
            "IsExitValid",
            "(Ljava/lang/String;I)Z",
            true,
        ),
        test_native_method(
            3,
            "CodexSequence",
            "IsExitClosed",
            "(Ljava/lang/String;I)Z",
            true,
        ),
        test_native_method(
            4,
            "CodexSequence",
            "OpenExit",
            "(Ljava/lang/String;I)V",
            true,
        ),
        test_native_method(
            5,
            "CodexSequence",
            "CloseExit",
            "(Ljava/lang/String;I)V",
            true,
        ),
        test_native_method(
            6,
            "CodexSequence",
            "ChangeExit",
            "(Ljava/lang/String;ILjava/lang/String;I)Z",
            true,
        ),
    ])
}

#[test]
pub(crate) fn parses_native_method_descriptor() {
    let descriptor = parse_codex_method_descriptor("([FFI)I").unwrap();
    assert_eq!(descriptor.parameter_slot_count, 3);
    assert_eq!(descriptor.parameters.len(), 3);
    assert_eq!(descriptor.parameters[0].kind, Some(CodexValueKind::Array));
    assert_eq!(descriptor.parameters[1].kind, Some(CodexValueKind::Float));
    assert_eq!(descriptor.parameters[2].kind, Some(CodexValueKind::Int));
    assert_eq!(descriptor.return_type.kind, Some(CodexValueKind::Int));
}

#[test]
pub(crate) fn parses_string_parameter_descriptor() {
    let descriptor = parse_codex_method_descriptor("(Ljava/lang/String;)I").unwrap();
    assert_eq!(descriptor.parameter_slot_count, 1);
    assert_eq!(descriptor.parameters[0].class_name, "java/lang/String");
    assert_eq!(descriptor.return_type.kind, Some(CodexValueKind::Int));
}

#[test]
pub(crate) fn stub_dispatch_returns_typed_default_value() {
    let descriptor = parse_codex_method_descriptor("(Ljava/lang/String;)I").unwrap();
    let mut method_indices = BTreeMap::new();
    method_indices.insert(
        native_method_key("CodexQuest", "Load", "(Ljava/lang/String;)I"),
        0,
    );
    let catalog = CodexNativeCatalog {
        methods: vec![NativeMethodAbi {
            id: 0,
            class_name: "CodexQuest".to_owned(),
            method_name: "Load".to_owned(),
            descriptor: "(Ljava/lang/String;)I".to_owned(),
            static_method: true,
            private_method: false,
            parameters: descriptor.parameters,
            return_type: descriptor.return_type,
            parameter_slot_count: descriptor.parameter_slot_count,
            local_argument_slot_count: descriptor.parameter_slot_count,
            parsed: true,
        }],
        duplicate_method_count: 0,
        method_indices,
    };
    let mut host = StubCodexHost::new(catalog);
    let args = [CodexHostValue::Null];
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexQuest",
            method_name: "Load",
            descriptor: "(Ljava/lang/String;)I",
            static_method: true,
            args: &args,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    );
}

#[test]
pub(crate) fn stub_dispatch_faults_on_wrong_argument_count() {
    let catalog = test_catalog(vec![test_native_method(
        0,
        "CodexQuest",
        "Load",
        "(Ljava/lang/String;)I",
        true,
    )]);
    let mut host = StubCodexHost::new(catalog);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexQuest",
            method_name: "Load",
            descriptor: "(Ljava/lang/String;)I",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Fault
    );
    assert_eq!(host.fault_calls, 1);
}

#[test]
pub(crate) fn negative_level_add_remains_level_mode_instead_of_becoming_by_value() {
    let mut host = RuntimeCodexHost::new(actor_effect_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_negative none 0 none 19 0 5 0x0 1065353216 0 0 10 20 30 40 50 60\n",
    ));
    host.register_string(191, "ef_negative");

    assert_eq!(
        host.effect_application_metadata("ef_negative", -1, false, 0.0f32.to_bits(), 5000,),
        Some((19, 0, 1.0f32.to_bits(), 5000, 1_065_353_216))
    );
    assert_eq!(
        host.item_effect_application_metadata("ef_negative", -1, 7.5f32.to_bits(), 5000,),
        Some((19, 0, 7.5f32.to_bits(), 5000, 1_065_353_216))
    );

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddActorEffectByLevel",
            descriptor: "(Ljava/lang/String;IIIIIF)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(191),
                CodexHostValue::Int(5000),
                CodexHostValue::Int(-1),
                CodexHostValue::Int(7),
                CodexHostValue::Int(0),
                CodexHostValue::Int(0),
                CodexHostValue::FloatBits(9.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(1))
    );
    assert_eq!(
        host.actor_effects_by_guid
            .get(&1)
            .map(|effect| effect.by_value),
        Some(false)
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorEffectValue",
            descriptor: "(I)F",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(1)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(1.0f32.to_bits()))
    );

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "AddActorEffectByValue",
            descriptor: "(Ljava/lang/String;IFIIIF)I",
            static_method: false,
            args: &[
                CodexHostValue::Object(22),
                CodexHostValue::Object(191),
                CodexHostValue::Int(5000),
                CodexHostValue::FloatBits(7.5f32.to_bits()),
                CodexHostValue::Int(7),
                CodexHostValue::Int(0),
                CodexHostValue::Int(0),
                CodexHostValue::FloatBits(0.0f32.to_bits()),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(2))
    );
    assert_eq!(
        host.actor_effects_by_guid
            .get(&2)
            .map(|effect| effect.by_value),
        Some(true)
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "CodexActor",
            method_name: "GetActorEffectValue",
            descriptor: "(I)F",
            static_method: false,
            args: &[CodexHostValue::Object(22), CodexHostValue::Int(2)],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(7.5f32.to_bits()))
    );
}
