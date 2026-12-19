//! Host method catalog: ABI from class files, descriptors and coverage scans.

use super::*;
use re_codex::exec::load_codex_classes;

pub(crate) fn scan_codex_host_abi(provider: &AssetProvider) -> Result<CodexHostAbiScan, DataError> {
    let classes = load_codex_classes(provider)?;
    let catalog = build_codex_native_catalog_from_classes(&classes);
    let mut scan = CodexHostAbiScan::default();
    let mut game_classes = BTreeSet::new();

    for method in &catalog.methods {
        game_classes.insert(method.class_name.clone());
        update_scan_from_abi(method, &mut scan);
    }

    scan.class_count = game_classes.len();
    scan.native_method_count = catalog.methods.len();
    scan.unique_method_count = catalog.unique_method_count();
    scan.duplicate_method_count = catalog.duplicate_method_count;
    scan.catalog_ready =
        scan.unique_method_count == scan.native_method_count && scan.duplicate_method_count == 0;
    scan.stub_dispatch_returnable_methods = catalog
        .methods
        .iter()
        .filter(|method| default_host_value_for_type(&method.return_type).is_some())
        .count();
    scan.stub_dispatch_unreturnable_methods =
        catalog.methods.len() - scan.stub_dispatch_returnable_methods;
    scan.sample_stub_dispatch_ok = scan_stub_dispatch_samples(&catalog);
    scan.stub_dispatch_ready = scan.stub_dispatch_returnable_methods == scan.native_method_count
        && scan.stub_dispatch_unreturnable_methods == 0
        && scan.sample_stub_dispatch_ok;
    scan.sample_runtime_quest_ok = scan_runtime_quest_sample(&catalog);
    scan.sample_runtime_timer_ok = scan_runtime_timer_sample(&catalog);
    scan.sample_runtime_world_state_ok = scan_runtime_world_state_sample(&catalog);
    scan.runtime_dispatch_ready = scan.sample_runtime_quest_ok
        && scan.sample_runtime_timer_ok
        && scan.sample_runtime_world_state_ok;
    scan.sample_camera_set_shot_ok = catalog.methods.iter().any(|method| {
        method.class_name == "CodexCamera"
            && method.method_name == "SetShot"
            && method.descriptor == "(IIIIIF)V"
            && method.static_method
            && method.parameter_slot_count == 6
            && method.return_type.kind == Some(CodexValueKind::Void)
    });
    scan.sample_quest_load_ok = catalog.methods.iter().any(|method| {
        method.class_name == "CodexQuest"
            && method.method_name == "Load"
            && method.descriptor == "(Ljava/lang/String;)I"
            && method.static_method
            && method.parameter_slot_count == 1
            && method
                .parameters
                .first()
                .is_some_and(|parameter| parameter.class_name == "java/lang/String")
            && method.return_type.kind == Some(CodexValueKind::Int)
    });
    scan.sample_collision_things_in_sphere_ok = catalog.methods.iter().any(|method| {
        method.class_name == "CodexCollision"
            && method.method_name == "ThingsInSphere"
            && method.descriptor == "([FFI)I"
            && !method.static_method
            && method.parameter_slot_count == 3
            && method
                .parameters
                .first()
                .is_some_and(|parameter| parameter.kind == Some(CodexValueKind::Array))
            && method.return_type.kind == Some(CodexValueKind::Int)
    });
    scan.sample_ok = scan.sample_camera_set_shot_ok
        && scan.sample_quest_load_ok
        && scan.sample_collision_things_in_sphere_ok;
    scan.ready = scan.class_count == CODEX_GAME_CLASS_COUNT
        && scan.native_method_count == CODEX_GAME_NATIVE_METHOD_COUNT
        && scan.descriptor_failed_count == 0
        && scan.descriptor_ok_count == scan.native_method_count
        && scan.catalog_ready
        && scan.stub_dispatch_ready
        && scan.runtime_dispatch_ready
        && scan.sample_ok;
    Ok(scan)
}

pub(crate) fn scan_stub_dispatch_samples(catalog: &CodexNativeCatalog) -> bool {
    let mut host = StubCodexHost::new(catalog.clone());
    let camera_args = [
        CodexHostValue::Int(0),
        CodexHostValue::Int(0),
        CodexHostValue::Int(0),
        CodexHostValue::Int(0),
        CodexHostValue::Int(0),
        CodexHostValue::FloatBits(0.0f32.to_bits()),
    ];
    let quest_args = [CodexHostValue::Null];
    let collision_args = [
        CodexHostValue::Object(1),
        CodexHostValue::Array(1),
        CodexHostValue::FloatBits(0.0f32.to_bits()),
        CodexHostValue::Int(0),
    ];

    matches!(
        host.call_native(CodexNativeCall {
            class_name: "CodexCamera",
            method_name: "SetShot",
            descriptor: "(IIIIIF)V",
            static_method: true,
            args: &camera_args,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    ) && matches!(
        host.call_native(CodexNativeCall {
            class_name: "CodexQuest",
            method_name: "Load",
            descriptor: "(Ljava/lang/String;)I",
            static_method: true,
            args: &quest_args,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    ) && matches!(
        host.call_native(CodexNativeCall {
            class_name: "CodexCollision",
            method_name: "ThingsInSphere",
            descriptor: "([FFI)I",
            static_method: false,
            args: &collision_args,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    )
}

pub(crate) fn scan_runtime_quest_sample(catalog: &CodexNativeCatalog) -> bool {
    let mut host = RuntimeCodexHost::new(catalog.clone());
    host.seed_quest_definition(
        "sample",
        QuestDefinition {
            items: vec![Default::default()],
            ..Default::default()
        },
    );
    let load_args = [CodexHostValue::Object(host.intern_host_string("Sample"))];
    let CodexNativeOutcome::Returned(CodexHostValue::Int(quest_guid)) =
        host.call_native(CodexNativeCall {
            class_name: "CodexQuest",
            method_name: "Load",
            descriptor: "(Ljava/lang/String;)I",
            static_method: true,
            args: &load_args,
        })
    else {
        return false;
    };

    let quest_ref = CodexHostValue::Object(quest_guid as u32);
    let set_args = [quest_ref, CodexHostValue::Int(0x05)];
    let get_args = [quest_ref];
    let clear_args = [quest_ref, CodexHostValue::Int(0x01)];
    let item_set_args = [quest_ref, CodexHostValue::Int(0), CodexHostValue::Int(0x20)];
    let item_get_args = [quest_ref, CodexHostValue::Int(0)];

    matches!(
        host.call_native(CodexNativeCall {
            class_name: "CodexQuest",
            method_name: "SetFlags",
            descriptor: "(I)I",
            static_method: false,
            args: &set_args,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    ) && matches!(
        host.call_native(CodexNativeCall {
            class_name: "CodexQuest",
            method_name: "GetFlags",
            descriptor: "()I",
            static_method: false,
            args: &get_args,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x05))
    ) && matches!(
        host.call_native(CodexNativeCall {
            class_name: "CodexQuest",
            method_name: "ClearFlags",
            descriptor: "(I)I",
            static_method: false,
            args: &clear_args,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x05))
    ) && host.quest_flags(quest_guid) == Some(0)
        && matches!(
            host.call_native(CodexNativeCall {
                class_name: "CodexQuest",
                method_name: "SetItemFlags",
                descriptor: "(II)I",
                static_method: false,
                args: &item_set_args,
            }),
            CodexNativeOutcome::Returned(CodexHostValue::Int(0))
        )
        && matches!(
            host.call_native(CodexNativeCall {
                class_name: "CodexQuest",
                method_name: "GetItemFlags",
                descriptor: "(I)I",
                static_method: false,
                args: &item_get_args,
            }),
            CodexNativeOutcome::Returned(CodexHostValue::Int(0x20))
        )
}

pub(crate) fn scan_runtime_timer_sample(catalog: &CodexNativeCatalog) -> bool {
    let mut host = RuntimeCodexHost::new(catalog.clone());
    let receiver = CodexHostValue::Object(1);
    let set_args = [
        receiver,
        CodexHostValue::Int(2001),
        CodexHostValue::Int(1500),
        CodexHostValue::Int(7),
        CodexHostValue::FloatBits(1.0f32.to_bits()),
        CodexHostValue::FloatBits(2.0f32.to_bits()),
        CodexHostValue::FloatBits(3.0f32.to_bits()),
        CodexHostValue::FloatBits(4.0f32.to_bits()),
    ];
    let kill_args = [receiver, CodexHostValue::Int(2001), CodexHostValue::Int(7)];

    matches!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "SetTimer",
            descriptor: "(IIIFFFF)Z",
            static_method: false,
            args: &set_args,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    ) && host.timer_count() == 1
        && matches!(
            host.call_native(CodexNativeCall {
                class_name: "Codex",
                method_name: "KillTimer",
                descriptor: "(II)Z",
                static_method: false,
                args: &kill_args,
            }),
            CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
        )
        && host.timer_count() == 0
}

pub(crate) fn scan_runtime_world_state_sample(catalog: &CodexNativeCatalog) -> bool {
    let mut host = RuntimeCodexHost::new(catalog.clone());
    let weather_args = [CodexHostValue::Object(501)];
    let music_args = [CodexHostValue::Object(601), CodexHostValue::Int(77)];
    let ai_set_args = [CodexHostValue::Int(0x12)];
    let ai_clear_args = [CodexHostValue::Int(0x02)];

    matches!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "NetIsConnected",
            descriptor: "()Z",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    ) && matches!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "SetWeatherEffect",
            descriptor: "(Ljava/lang/String;)V",
            static_method: true,
            args: &weather_args,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    ) && matches!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "GetWeatherEffect",
            descriptor: "()Ljava/lang/String;",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Object(501))
    ) && matches!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSound",
            method_name: "StartMusic",
            descriptor: "(Ljava/lang/String;I)Z",
            static_method: true,
            args: &music_args,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    ) && matches!(
        host.call_native(CodexNativeCall {
            class_name: "CodexSound",
            method_name: "GetMusicVolume",
            descriptor: "()I",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(77))
    ) && matches!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "AISetMainFlags",
            descriptor: "(I)I",
            static_method: true,
            args: &ai_set_args,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    ) && matches!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "AIClearMainFlags",
            descriptor: "(I)I",
            static_method: true,
            args: &ai_clear_args,
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x12))
    ) && matches!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "AIGetMainFlags",
            descriptor: "()I",
            static_method: true,
            args: &[],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Int(0x10))
    )
}

pub(crate) fn update_scan_from_abi(method: &NativeMethodAbi, scan: &mut CodexHostAbiScan) {
    if method.parsed {
        scan.descriptor_ok_count += 1;
    } else {
        scan.descriptor_failed_count += 1;
        return;
    }

    if method.static_method {
        scan.static_method_count += 1;
    } else {
        scan.instance_method_count += 1;
    }
    if method.private_method {
        scan.private_method_count += 1;
    }

    match method.return_type.kind {
        Some(CodexValueKind::Void) => scan.void_return_count += 1,
        Some(CodexValueKind::Boolean) => scan.boolean_return_count += 1,
        Some(CodexValueKind::Int)
        | Some(CodexValueKind::Byte)
        | Some(CodexValueKind::Char)
        | Some(CodexValueKind::Short) => scan.int_return_count += 1,
        Some(CodexValueKind::Float) => scan.float_return_count += 1,
        Some(CodexValueKind::Object) => scan.object_return_count += 1,
        Some(CodexValueKind::Array) => scan.array_return_count += 1,
        Some(CodexValueKind::Long) | Some(CodexValueKind::Double) | None => {}
    }

    if method.parameters.iter().any(|parameter| {
        matches!(
            parameter.kind,
            Some(
                CodexValueKind::Boolean
                    | CodexValueKind::Byte
                    | CodexValueKind::Char
                    | CodexValueKind::Short
                    | CodexValueKind::Int
            )
        )
    }) {
        scan.methods_with_int_params += 1;
    }
    if method
        .parameters
        .iter()
        .any(|parameter| parameter.kind == Some(CodexValueKind::Float))
    {
        scan.methods_with_float_params += 1;
    }
    if method
        .parameters
        .iter()
        .any(|parameter| parameter.class_name == "java/lang/String")
    {
        scan.methods_with_string_params += 1;
    }
    if method
        .parameters
        .iter()
        .any(|parameter| parameter.kind == Some(CodexValueKind::Array))
    {
        scan.methods_with_array_params += 1;
    }

    scan.total_parameter_slots += method.parameter_slot_count;
    scan.max_parameter_slots = scan.max_parameter_slots.max(method.parameter_slot_count);
    scan.max_parameter_count = scan.max_parameter_count.max(method.parameters.len());
}

pub(crate) fn normalize_buy_sell_filename(filename: &str) -> String {
    let mut filename = normalize_asset_path(filename.trim());
    if filename.is_empty() {
        return filename;
    }
    let last_component = filename.rsplit('/').next().unwrap_or(filename.as_str());
    if !last_component.contains('.') {
        filename.push_str(".nbs");
    }
    filename
}
