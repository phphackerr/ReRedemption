use super::*;
use re_formats::{JavaClassFile, JavaClassMethod};

fn callback_method(
    name: &str,
    descriptor: &str,
    code: &[u8],
    max_stack: u16,
    max_locals: u16,
) -> JavaClassMethod {
    JavaClassMethod {
        access_flags: 0,
        name: name.to_owned(),
        descriptor: descriptor.to_owned(),
        attribute_count: 0,
        static_method: false,
        native_method: false,
        abstract_method: false,
        constructor: false,
        class_initializer: false,
        has_code: true,
        max_stack,
        max_locals,
        code_size: code.len() as u32,
        code: code.to_vec(),
        exception_table: Vec::new(),
        code_attribute_count: 0,
    }
}

fn callback_class(name: &str, method: JavaClassMethod) -> JavaClassFile {
    JavaClassFile {
        relative_path: format!("{name}.class"),
        class_name: name.to_owned(),
        super_class_name: String::new(),
        minor_version: 0,
        major_version: 45,
        access_flags: 0,
        constant_pool_count: 0,
        constant_pool: Vec::new(),
        interfaces: Vec::new(),
        fields: Vec::new(),
        methods: vec![method],
        class_attribute_count: 0,
    }
}

fn callback_binding(
    class_name: &str,
    thing_handle: u32,
    thing_index: usize,
    callback_name: &str,
    descriptor: &str,
) -> CodexSceneScriptBinding {
    CodexSceneScriptBinding {
        scene_name: "test".to_owned(),
        thing_index,
        thing_handle,
        class_name: class_name.to_owned(),
        source: CodexSceneScriptSource::CodexParam,
        constructor_descriptor: None,
        constructor_args: Vec::new(),
        callbacks: vec![CodexSceneCallback {
            name: callback_name.to_owned(),
            descriptor: descriptor.to_owned(),
            table_offset: 0,
        }],
    }
}

#[test]
fn normalizes_scene_script_candidates() {
    assert_eq!(
        normalize_script_candidate("Codex\\SP\\CNVT_3_1.class"),
        Some("CNVT_3_1".to_owned())
    );
    assert_eq!(
        normalize_script_candidate("HavenRest.java"),
        Some("HavenRest".to_owned())
    );
    assert_eq!(
        normalize_script_candidate("Scripts/DOCK_33_1_Main.CLASS"),
        Some("DOCK_33_1_Main".to_owned())
    );
    assert_eq!(normalize_script_candidate(""), None);
}

#[test]
fn builds_default_callback_args_from_descriptor() {
    assert_eq!(
        default_args_for_descriptor("(IFFFF)V"),
        Some(vec![
            CodexHostValue::Int(0),
            CodexHostValue::FloatBits(0),
            CodexHostValue::FloatBits(0),
            CodexHostValue::FloatBits(0),
            CodexHostValue::FloatBits(0),
        ])
    );
}

#[test]
fn template_thing_script_registers_direct_clicked_callback() {
    const DESC: &str = "(III)V";
    let teleporter = callback_class(
        "Teleporter",
        callback_method("clicked", DESC, &[0xb1], 0, 4),
    );
    let runtime = crate::codex::host::test_script_runtime(vec![teleporter]);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: Vec::new(),
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    let instance_index = session
        .instantiate_template_thing_script("Teleporter", 77)
        .expect("template script instance");
    assert_eq!(
        session.scene_runtime.instances[instance_index]
            .binding
            .thing_handle,
        77
    );
    let targets = session
        .script_runtime
        .host()
        .script_callback_targets_for_thing(77, "clicked");
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].class_name, "Teleporter");
    assert_eq!(targets[0].capture_id, 0);

    let invocations = session.clicked(77, 23);
    assert_eq!(invocations.len(), 1);
    assert!(matches!(
        invocations[0].1.exit,
        CodexScriptExit::ReturnedVoid
    ));

    session.deactivate_template_thing_scripts(77);
    assert!(
        session
            .script_runtime
            .host()
            .script_callback_targets_for_thing(77, "clicked")
            .is_empty()
    );
    assert!(session.clicked(77, 23).is_empty());
}

#[test]
fn a_script_made_with_nothing_given_is_constructed_with_all_its_constructor_takes() {
    const DESC: &str = "(FILjava/lang/String;LCodexActor;)V";
    let mut class = callback_class("Wanderer", callback_method("<init>", DESC, &[0xb1], 0, 5));
    class
        .methods
        .push(callback_method("touched", "(III)V", &[0xb1], 0, 4));
    let mut session = CodexSceneSession {
        script_runtime: crate::codex::host::test_script_runtime(vec![class]),
        scene_runtime: CodexSceneRuntime {
            plan: CodexSceneScriptPlan::default(),
            instances: Vec::new(),
        },
    };
    let index = session
        .instantiate_template_thing_script("Wanderer", 77)
        .unwrap();
    let instance = &session.scene_runtime.instances[index];
    assert_eq!(
        instance.binding.constructor_args,
        [
            CodexSceneConstructorArg::FloatBits(0),
            CodexSceneConstructorArg::Int(0),
            CodexSceneConstructorArg::Null,
            CodexSceneConstructorArg::Null,
        ]
    );
    assert!(matches!(
        instance.constructor.as_ref().unwrap().exit,
        CodexScriptExit::ReturnedVoid
    ));
}

#[test]
fn template_thing_script_routes_touched_callback() {
    const DESC: &str = "(III)V";
    let trigger = callback_class(
        "TouchTrigger",
        callback_method("touched", DESC, &[0xb1], 0, 4),
    );
    let runtime = crate::codex::host::test_script_runtime(vec![trigger]);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: Vec::new(),
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    session
        .instantiate_template_thing_script("TouchTrigger", 77)
        .expect("template script instance");
    let targets = session
        .script_runtime
        .host()
        .script_callback_targets_for_thing(77, "touched");
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].class_name, "TouchTrigger");
    assert_eq!(targets[0].capture_id, 0);

    let invocations = session.touched(77, 23);
    assert_eq!(invocations.len(), 1);
    assert!(matches!(
        invocations[0].1.exit,
        CodexScriptExit::ReturnedVoid
    ));
}

#[test]
fn template_thing_script_routes_keytag_callback() {
    const DESC: &str = "(III)V";
    let thing = callback_class(
        "TaggedThing",
        callback_method("keytag", DESC, &[0xb1], 0, 4),
    );
    let runtime = crate::codex::host::test_script_runtime(vec![thing]);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: Vec::new(),
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    session
        .instantiate_template_thing_script("TaggedThing", 77)
        .expect("template script instance");
    let targets = session
        .script_runtime
        .host()
        .script_callback_targets_for_thing(77, "keytag");
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].class_name, "TaggedThing");
    assert_eq!(targets[0].capture_id, 0);

    let invocations = session.keytag(77, 2);
    assert_eq!(invocations.len(), 1);
    assert!(matches!(
        invocations[0].1.exit,
        CodexScriptExit::ReturnedVoid
    ));
}

#[test]
fn template_item_script_routes_dropped_gate_arguments() {
    const DESC: &str = "(IFFFI)Z";
    let item = callback_class(
        "DroppedItem",
        callback_method("dropped", DESC, &[0x04, 0xac], 1, 6),
    );
    let runtime = crate::codex::host::test_script_runtime(vec![item]);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: Vec::new(),
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    session
        .instantiate_template_thing_script("DroppedItem", 77)
        .expect("template script instance");

    let invocations = session.dropped(77, [1.25, -2.5, 3.75]);
    assert_eq!(invocations.len(), 1);
    assert_eq!(
        invocations[0].1.return_value,
        Some(CodexHostValue::Boolean(true))
    );
}

#[test]
fn template_thing_script_routes_actorstill_callback() {
    const DESC: &str = "(II)V";
    let actor = callback_class(
        "StillActor",
        callback_method("actorstill", DESC, &[0xb1], 0, 3),
    );
    let runtime = crate::codex::host::test_script_runtime(vec![actor]);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: Vec::new(),
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    session
        .instantiate_template_thing_script("StillActor", 77)
        .expect("template script instance");
    let targets = session
        .script_runtime
        .host()
        .script_callback_targets_for_thing(77, "actorstill");
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].class_name, "StillActor");
    assert_eq!(targets[0].capture_id, 0);

    let invocations = session.actor_still(77);
    assert_eq!(invocations.len(), 1);
    assert!(matches!(
        invocations[0].1.exit,
        CodexScriptExit::ReturnedVoid
    ));
}

#[test]
fn template_actor_script_routes_awaken_callback() {
    const DESC: &str = "(III)V";
    let actor = callback_class(
        "AwakenActor",
        callback_method("awaken", DESC, &[0xb1], 0, 4),
    );
    let runtime = crate::codex::host::test_script_runtime(vec![actor]);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: Vec::new(),
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    session
        .instantiate_template_thing_script("AwakenActor", 77)
        .expect("template script instance");
    let targets = session
        .script_runtime
        .host()
        .script_callback_targets_for_thing(77, "awaken");
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].class_name, "AwakenActor");
    assert_eq!(targets[0].capture_id, 0);

    let invocations = session.awaken(77, 23);
    assert_eq!(invocations.len(), 1);
    assert!(matches!(
        invocations[0].1.exit,
        CodexScriptExit::ReturnedVoid
    ));
}

#[test]
fn world_exit_state_changed_routes_to_all_active_thing_scripts() {
    const DESC: &str = "()V";
    let watcher = callback_class(
        "ExitWatcher",
        callback_method("exitstatechanged", DESC, &[0xb1], 0, 1),
    );
    let runtime = crate::codex::host::test_script_runtime(vec![watcher]);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: Vec::new(),
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    session
        .instantiate_template_thing_script("ExitWatcher", 77)
        .expect("first template script instance");
    session
        .instantiate_template_thing_script("ExitWatcher", 88)
        .expect("second template script instance");

    let invocations = session.exit_state_changed();
    assert_eq!(invocations.len(), 2);
    assert!(
        invocations
            .iter()
            .all(|(_, invocation)| matches!(invocation.exit, CodexScriptExit::ReturnedVoid))
    );
}

#[test]
fn template_thing_script_routes_beginswing_callback() {
    const DESC: &str = "(IIII)V";
    let actor = callback_class(
        "SwingActor",
        callback_method("beginswing", DESC, &[0xb1], 0, 5),
    );
    let runtime = crate::codex::host::test_script_runtime(vec![actor]);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: Vec::new(),
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    session
        .instantiate_template_thing_script("SwingActor", 77)
        .expect("template script instance");
    let targets = session
        .script_runtime
        .host()
        .script_callback_targets_for_thing(77, "beginswing");
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].class_name, "SwingActor");
    assert_eq!(targets[0].capture_id, 0);

    let invocations = session.beginswing(77, 23, 850);
    assert_eq!(invocations.len(), 1);
    assert!(matches!(
        invocations[0].1.exit,
        CodexScriptExit::ReturnedVoid
    ));
}

#[test]
fn damaged_filter_propagates_float_and_stops_after_negative_return() {
    const DESC: &str = "(IIFII)F";
    // fload_3; fconst_1; fsub; freturn => damage - 1
    let dec = callback_class(
        "Dec",
        callback_method("damaged", DESC, &[0x25, 0x0c, 0x66, 0xae], 2, 6),
    );
    // fconst_0; fconst_1; fsub; freturn => -1
    let stop = callback_class(
        "Stop",
        callback_method("damaged", DESC, &[0x0b, 0x0c, 0x66, 0xae], 2, 6),
    );
    // Would return damage - 1 if reached.
    let after = callback_class(
        "After",
        callback_method("damaged", DESC, &[0x25, 0x0c, 0x66, 0xae], 2, 6),
    );
    let runtime = crate::codex::host::test_script_runtime(vec![dec, stop, after]);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: vec![
            CodexSceneScriptInstance {
                binding: callback_binding("Dec", 7, 0, "damaged", DESC),
                script_handle: 100,
                constructor: None,
            },
            CodexSceneScriptInstance {
                binding: callback_binding("Stop", 7, 1, "damaged", DESC),
                script_handle: 101,
                constructor: None,
            },
            CodexSceneScriptInstance {
                binding: callback_binding("After", 7, 2, "damaged", DESC),
                script_handle: 102,
                constructor: None,
            },
        ],
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    let (damage, invocations) = session.damaged_filtered(7, 9, 10.0, 0);

    assert_eq!(damage, 0.0);
    assert_eq!(invocations.len(), 2);
    assert_eq!(
        invocations[0].1.return_value,
        Some(CodexHostValue::FloatBits(9.0f32.to_bits()))
    );
    assert_eq!(
        invocations[1].1.return_value,
        Some(CodexHostValue::FloatBits((-1.0f32).to_bits()))
    );
}

#[test]
fn buy_sell_query_returns_script_boolean_and_defaults_true_without_callback() {
    const DESC: &str = "(ZI)Z";
    let reject = callback_class(
        "RejectSale",
        callback_method("buysellquery", DESC, &[0x03, 0xac], 1, 3),
    );
    let accept = callback_class(
        "AcceptSale",
        callback_method("buysellquery", DESC, &[0x04, 0xac], 1, 3),
    );
    let runtime = crate::codex::host::test_script_runtime(vec![reject, accept]);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: vec![
            CodexSceneScriptInstance {
                binding: callback_binding("RejectSale", 7, 0, "buysellquery", DESC),
                script_handle: 100,
                constructor: None,
            },
            CodexSceneScriptInstance {
                binding: callback_binding("AcceptSale", 8, 1, "buysellquery", DESC),
                script_handle: 101,
                constructor: None,
            },
        ],
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    assert!(!session.buy_sell_query(100, false, 30));
    assert!(session.buy_sell_query(101, false, 30));
    // Returns true if the target class has no callback.
    assert!(session.buy_sell_query(999, false, 30));
}

#[test]
fn conversation_reached_and_chosen_preserve_five_int_argument_order() {
    const DESC: &str = "(IIIII)V";

    fn checked_void_callback(name: &str, expected: [i8; 5]) -> JavaClassMethod {
        let mut code = Vec::new();
        let mut branches = Vec::new();
        for (index, expected) in expected.into_iter().enumerate() {
            let local = index + 1;
            match local {
                1 => code.push(0x1b),
                2 => code.push(0x1c),
                3 => code.push(0x1d),
                _ => code.extend_from_slice(&[0x15, local as u8]),
            }
            code.extend_from_slice(&[0x10, expected as u8]);
            let branch_pc = code.len();
            code.extend_from_slice(&[0xa0, 0x00, 0x00]);
            branches.push(branch_pc);
        }
        code.push(0xb1);
        let fail_pc = code.len();
        code.push(0xff);
        for branch_pc in branches {
            let offset = i16::try_from(fail_pc as isize - branch_pc as isize).unwrap();
            let [hi, lo] = offset.to_be_bytes();
            code[branch_pc + 1] = hi;
            code[branch_pc + 2] = lo;
        }
        callback_method(name, DESC, &code, 2, 6)
    }

    let mut class = callback_class(
        "ConversationCallbacks",
        checked_void_callback("convreached", [11, 22, 33, 44, 55]),
    );
    class
        .methods
        .push(checked_void_callback("convchosen", [11, 22, 33, 44, 55]));
    let runtime = crate::codex::host::test_script_runtime(vec![class]);
    let mut binding = callback_binding("ConversationCallbacks", 0, 0, "convreached", DESC);
    binding.callbacks.push(CodexSceneCallback {
        name: "convchosen".to_owned(),
        descriptor: DESC.to_owned(),
        table_offset: 0,
    });
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: vec![CodexSceneScriptInstance {
            binding,
            script_handle: 700,
            constructor: None,
        }],
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    let reached = session.conversation_reached(700, [11, 22, 33, 44, 55]);
    assert_eq!(reached.len(), 1);
    assert!(matches!(reached[0].1.exit, CodexScriptExit::ReturnedVoid));

    let chosen = session.conversation_chosen(700, [11, 22, 33, 44, 55]);
    assert_eq!(chosen.len(), 1);
    assert!(matches!(chosen[0].1.exit, CodexScriptExit::ReturnedVoid));

    assert!(
        session
            .conversation_reached(701, [11, 22, 33, 44, 55])
            .is_empty()
    );
}

#[test]
fn can_use_stops_before_capture_chain_when_direct_callback_rejects() {
    const DESC: &str = "(III)Z";
    let capture = callback_class(
        "CaptureAccept",
        callback_method("canuse", DESC, &[0x04, 0xac], 1, 4),
    );
    let direct = callback_class(
        "DirectReject",
        callback_method("canuse", DESC, &[0x03, 0xac], 1, 4),
    );
    let mut runtime = crate::codex::host::test_script_runtime(vec![capture, direct]);
    runtime.host_mut().seed_capture(7, 500, 42);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: vec![
            CodexSceneScriptInstance {
                binding: callback_binding("CaptureAccept", 7, usize::MAX, "canuse", DESC),
                script_handle: 500,
                constructor: None,
            },
            CodexSceneScriptInstance {
                binding: callback_binding("DirectReject", 7, 0, "canuse", DESC),
                script_handle: 501,
                constructor: None,
            },
        ],
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    assert!(session.asks_about_use(7, 9));
    assert!(!session.asks_about_use(8, 7));
    let invocations = session.can_use(7, 9);

    assert_eq!(invocations.len(), 1);
    assert_eq!(invocations[0].0, 1);
    assert_eq!(
        invocations[0].1.return_value,
        Some(CodexHostValue::Boolean(false))
    );
}

#[test]
fn used_stops_before_capture_chain_when_direct_callback_rejects() {
    const DESC: &str = "(III)Z";
    let capture = callback_class(
        "CaptureAccept",
        callback_method("used", DESC, &[0x04, 0xac], 1, 4),
    );
    let direct = callback_class(
        "DirectReject",
        callback_method("used", DESC, &[0x03, 0xac], 1, 4),
    );
    let mut runtime = crate::codex::host::test_script_runtime(vec![capture, direct]);
    runtime.host_mut().seed_capture(7, 500, 42);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: vec![
            CodexSceneScriptInstance {
                binding: callback_binding("CaptureAccept", 7, usize::MAX, "used", DESC),
                script_handle: 500,
                constructor: None,
            },
            CodexSceneScriptInstance {
                binding: callback_binding("DirectReject", 7, 0, "used", DESC),
                script_handle: 501,
                constructor: None,
            },
        ],
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    let invocations = session.used(7, 9);

    assert_eq!(invocations.len(), 1);
    assert_eq!(invocations[0].0, 1);
    assert_eq!(
        invocations[0].1.return_value,
        Some(CodexHostValue::Boolean(false))
    );
}

#[test]
fn pickup_stops_before_capture_chain_when_direct_callback_rejects() {
    const DESC: &str = "(III)Z";
    let capture = callback_class(
        "CaptureAccept",
        callback_method("pickup", DESC, &[0x04, 0xac], 1, 4),
    );
    let direct = callback_class(
        "DirectReject",
        callback_method("pickup", DESC, &[0x03, 0xac], 1, 4),
    );
    let mut runtime = crate::codex::host::test_script_runtime(vec![capture, direct]);
    runtime.host_mut().seed_capture(7, 500, 42);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: vec![
            CodexSceneScriptInstance {
                binding: callback_binding("CaptureAccept", 7, usize::MAX, "pickup", DESC),
                script_handle: 500,
                constructor: None,
            },
            CodexSceneScriptInstance {
                binding: callback_binding("DirectReject", 7, 0, "pickup", DESC),
                script_handle: 501,
                constructor: None,
            },
        ],
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    let invocations = session.pickup(7, 9);

    assert_eq!(invocations.len(), 1);
    assert_eq!(invocations[0].0, 1);
    assert_eq!(
        invocations[0].1.return_value,
        Some(CodexHostValue::Boolean(false))
    );
}

#[test]
fn actor_unworn_stops_before_capture_chain_when_direct_callback_rejects() {
    const DESC: &str = "(III)Z";
    let capture = callback_class(
        "CaptureAccept",
        callback_method("actorunworn", DESC, &[0x04, 0xac], 1, 4),
    );
    let direct = callback_class(
        "DirectReject",
        callback_method("actorunworn", DESC, &[0x03, 0xac], 1, 4),
    );
    let mut runtime = crate::codex::host::test_script_runtime(vec![capture, direct]);
    runtime.host_mut().seed_capture(7, 500, 42);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: vec![
            CodexSceneScriptInstance {
                binding: callback_binding("CaptureAccept", 7, usize::MAX, "actorunworn", DESC),
                script_handle: 500,
                constructor: None,
            },
            CodexSceneScriptInstance {
                binding: callback_binding("DirectReject", 7, 0, "actorunworn", DESC),
                script_handle: 501,
                constructor: None,
            },
        ],
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    let invocations = session.actor_unworn(7, 9);

    assert_eq!(invocations.len(), 1);
    assert_eq!(invocations[0].0, 1);
    assert_eq!(
        invocations[0].1.return_value,
        Some(CodexHostValue::Boolean(false))
    );
}

#[test]
fn actor_unworn_capture_uses_actorworn_slot_alias() {
    const UNWORN_DESC: &str = "(III)Z";
    const WORN_DESC: &str = "(III)V";
    let mut capture = callback_class(
        "CaptureAlias",
        callback_method("actorunworn", UNWORN_DESC, &[0x04, 0xac], 1, 4),
    );
    capture
        .methods
        .push(callback_method("actorworn", WORN_DESC, &[0xb1], 0, 4));
    let direct = callback_class(
        "DirectAccept",
        callback_method("actorunworn", UNWORN_DESC, &[0x04, 0xac], 1, 4),
    );
    let mut runtime = crate::codex::host::test_script_runtime(vec![capture, direct]);
    runtime.host_mut().seed_capture(7, 500, 42);
    let mut capture_binding =
        callback_binding("CaptureAlias", 7, usize::MAX, "actorunworn", UNWORN_DESC);
    capture_binding.callbacks.push(CodexSceneCallback {
        name: "actorworn".to_owned(),
        descriptor: WORN_DESC.to_owned(),
        table_offset: 0,
    });
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: vec![
            CodexSceneScriptInstance {
                binding: capture_binding,
                script_handle: 500,
                constructor: None,
            },
            CodexSceneScriptInstance {
                binding: callback_binding("DirectAccept", 7, 0, "actorunworn", UNWORN_DESC),
                script_handle: 501,
                constructor: None,
            },
        ],
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    let invocations = session.actor_unworn(7, 9);

    assert_eq!(invocations.len(), 2);
    assert_eq!(invocations[0].0, 1);
    assert_eq!(
        invocations[0].1.return_value,
        Some(CodexHostValue::Boolean(true))
    );
    assert_eq!(invocations[1].0, 0);
    assert!(matches!(
        invocations[1].1.exit,
        CodexScriptExit::ReturnedVoid
    ));
    assert_eq!(invocations[1].1.return_value, Some(CodexHostValue::Void));
}

#[test]
fn unworn_stops_before_capture_chain_when_direct_callback_rejects() {
    const DESC: &str = "(III)Z";
    let capture = callback_class(
        "CaptureAccept",
        callback_method("unworn", DESC, &[0x04, 0xac], 1, 4),
    );
    let direct = callback_class(
        "DirectReject",
        callback_method("unworn", DESC, &[0x03, 0xac], 1, 4),
    );
    let mut runtime = crate::codex::host::test_script_runtime(vec![capture, direct]);
    runtime.host_mut().seed_capture(7, 500, 42);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: vec![
            CodexSceneScriptInstance {
                binding: callback_binding("CaptureAccept", 7, usize::MAX, "unworn", DESC),
                script_handle: 500,
                constructor: None,
            },
            CodexSceneScriptInstance {
                binding: callback_binding("DirectReject", 7, 0, "unworn", DESC),
                script_handle: 501,
                constructor: None,
            },
        ],
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    let invocations = session.unworn(7, 9);

    assert_eq!(invocations.len(), 1);
    assert_eq!(invocations[0].0, 1);
    assert_eq!(
        invocations[0].1.return_value,
        Some(CodexHostValue::Boolean(false))
    );
}

#[test]
fn unworn_capture_uses_worn_slot_alias() {
    const UNWORN_DESC: &str = "(III)Z";
    const WORN_DESC: &str = "(III)V";
    let mut capture = callback_class(
        "CaptureAlias",
        callback_method("unworn", UNWORN_DESC, &[0x04, 0xac], 1, 4),
    );
    capture
        .methods
        .push(callback_method("worn", WORN_DESC, &[0xb1], 0, 4));
    let direct = callback_class(
        "DirectAccept",
        callback_method("unworn", UNWORN_DESC, &[0x04, 0xac], 1, 4),
    );
    let mut runtime = crate::codex::host::test_script_runtime(vec![capture, direct]);
    runtime.host_mut().seed_capture(7, 500, 42);
    let mut capture_binding =
        callback_binding("CaptureAlias", 7, usize::MAX, "unworn", UNWORN_DESC);
    capture_binding.callbacks.push(CodexSceneCallback {
        name: "worn".to_owned(),
        descriptor: WORN_DESC.to_owned(),
        table_offset: 0,
    });
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: vec![
            CodexSceneScriptInstance {
                binding: capture_binding,
                script_handle: 500,
                constructor: None,
            },
            CodexSceneScriptInstance {
                binding: callback_binding("DirectAccept", 7, 0, "unworn", UNWORN_DESC),
                script_handle: 501,
                constructor: None,
            },
        ],
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    let invocations = session.unworn(7, 9);

    assert_eq!(invocations.len(), 2);
    assert_eq!(invocations[0].0, 1);
    assert_eq!(
        invocations[0].1.return_value,
        Some(CodexHostValue::Boolean(true))
    );
    assert_eq!(invocations[1].0, 0);
    assert!(matches!(
        invocations[1].1.exit,
        CodexScriptExit::ReturnedVoid
    ));
    assert_eq!(invocations[1].1.return_value, Some(CodexHostValue::Void));
}

#[test]
fn actor_can_use_stops_capture_chain_on_first_rejection() {
    const DESC: &str = "(III)Z";
    let capture_accept = callback_class(
        "CaptureAccept",
        callback_method("actorcanuse", DESC, &[0x04, 0xac], 1, 4),
    );
    let capture_reject = callback_class(
        "CaptureReject",
        callback_method("actorcanuse", DESC, &[0x03, 0xac], 1, 4),
    );
    let capture_after = callback_class(
        "CaptureAfter",
        callback_method("actorcanuse", DESC, &[0x04, 0xac], 1, 4),
    );
    let direct = callback_class(
        "DirectAccept",
        callback_method("actorcanuse", DESC, &[0x04, 0xac], 1, 4),
    );
    let mut runtime = crate::codex::host::test_script_runtime(vec![
        capture_accept,
        capture_reject,
        capture_after,
        direct,
    ]);
    runtime.host_mut().seed_capture(7, 500, 10);
    runtime.host_mut().seed_capture(7, 501, 11);
    runtime.host_mut().seed_capture(7, 502, 12);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: vec![
            CodexSceneScriptInstance {
                binding: callback_binding("CaptureAccept", 7, usize::MAX, "actorcanuse", DESC),
                script_handle: 500,
                constructor: None,
            },
            CodexSceneScriptInstance {
                binding: callback_binding("CaptureReject", 7, usize::MAX, "actorcanuse", DESC),
                script_handle: 501,
                constructor: None,
            },
            CodexSceneScriptInstance {
                binding: callback_binding("CaptureAfter", 7, usize::MAX, "actorcanuse", DESC),
                script_handle: 502,
                constructor: None,
            },
            CodexSceneScriptInstance {
                binding: callback_binding("DirectAccept", 7, 0, "actorcanuse", DESC),
                script_handle: 503,
                constructor: None,
            },
        ],
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    let invocations = session.actor_can_use(7, 21);

    assert_eq!(
        invocations
            .iter()
            .map(|(index, _)| *index)
            .collect::<Vec<_>>(),
        vec![3, 0, 1]
    );
    assert_eq!(
        invocations
            .last()
            .and_then(|(_, result)| result.return_value),
        Some(CodexHostValue::Boolean(false))
    );
}

#[test]
fn actor_item_callbacks_use_actor_then_item_argument_order() {
    const BOOL_DESC: &str = "(III)Z";
    const VOID_DESC: &str = "(III)V";
    // Return true only when local 1 is actor GUID 7 and local 2 is item GUID 21.
    let bool_arg_check = [
        0x1b, 0x10, 0x07, 0xa0, 0x00, 0x0b, 0x1c, 0x10, 0x15, 0xa0, 0x00, 0x05, 0x04, 0xac, 0x03,
        0xac,
    ];
    // Return normally for the same argument order; branch to an unsupported opcode otherwise.
    let void_arg_check = [
        0x1b, 0x10, 0x07, 0xa0, 0x00, 0x0a, 0x1c, 0x10, 0x15, 0xa0, 0x00, 0x04, 0xb1, 0xff,
    ];
    let mut actor = callback_class(
        "EquipmentActor",
        callback_method("actorcanuse", BOOL_DESC, &bool_arg_check, 2, 4),
    );
    actor.methods.push(callback_method(
        "actorworn",
        VOID_DESC,
        &void_arg_check,
        2,
        4,
    ));
    actor.methods.push(callback_method(
        "actorunworn",
        BOOL_DESC,
        &bool_arg_check,
        2,
        4,
    ));
    let runtime = crate::codex::host::test_script_runtime(vec![actor]);
    let mut binding = callback_binding("EquipmentActor", 7, 0, "actorcanuse", BOOL_DESC);
    binding.callbacks.push(CodexSceneCallback {
        name: "actorworn".to_owned(),
        descriptor: VOID_DESC.to_owned(),
        table_offset: 0,
    });
    binding.callbacks.push(CodexSceneCallback {
        name: "actorunworn".to_owned(),
        descriptor: BOOL_DESC.to_owned(),
        table_offset: 0,
    });
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: vec![CodexSceneScriptInstance {
            binding,
            script_handle: 500,
            constructor: None,
        }],
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    let can_use = session.actor_can_use(7, 21);
    assert_eq!(can_use.len(), 1);
    assert_eq!(
        can_use[0].1.return_value,
        Some(CodexHostValue::Boolean(true))
    );

    let worn = session.actor_worn(7, 21);
    assert_eq!(worn.len(), 1);
    assert!(matches!(worn[0].1.exit, CodexScriptExit::ReturnedVoid));

    let unworn = session.actor_unworn(7, 21);
    assert_eq!(unworn.len(), 1);
    assert_eq!(
        unworn[0].1.return_value,
        Some(CodexHostValue::Boolean(true))
    );
}

#[test]
fn transient_effect_callback_is_routed_only_through_capture() {
    const DESC: &str = "(IIFII)F";
    let class = callback_class(
        "Effect",
        callback_method("damaged", DESC, &[0x25, 0xae], 1, 6),
    );
    let mut runtime = crate::codex::host::test_script_runtime(vec![class]);
    runtime.host_mut().seed_capture(7, 500, 42);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: vec![CodexSceneScriptInstance {
            binding: callback_binding("Effect", 7, usize::MAX, "damaged", DESC),
            script_handle: 500,
            constructor: None,
        }],
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    let (damage, invocations) = session.damaged_filtered(7, 9, 12.0, 0);

    assert_eq!(damage, 12.0);
    assert_eq!(invocations.len(), 1);
    assert_eq!(invocations[0].0, 0);
}
#[test]
fn soaked_filter_propagates_float_between_callbacks() {
    const DESC: &str = "(IIFIFI)F";
    // fload 5; fconst_1; fsub; freturn => soak - 1
    let first = callback_class(
        "SoakA",
        callback_method("soaked", DESC, &[0x17, 0x05, 0x0c, 0x66, 0xae], 2, 7),
    );
    let second = callback_class(
        "SoakB",
        callback_method("soaked", DESC, &[0x17, 0x05, 0x0c, 0x66, 0xae], 2, 7),
    );
    let runtime = crate::codex::host::test_script_runtime(vec![first, second]);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: vec![
            CodexSceneScriptInstance {
                binding: callback_binding("SoakA", 7, 0, "soaked", DESC),
                script_handle: 200,
                constructor: None,
            },
            CodexSceneScriptInstance {
                binding: callback_binding("SoakB", 7, 1, "soaked", DESC),
                script_handle: 201,
                constructor: None,
            },
        ],
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    let (soak, invocations) = session.soaked_filtered(7, 9, 20.0, 0, 6.0);

    assert_eq!(soak, 4.0);
    assert_eq!(invocations.len(), 2);
    assert_eq!(
        invocations[0].1.return_value,
        Some(CodexHostValue::FloatBits(5.0f32.to_bits()))
    );
    assert_eq!(
        invocations[1].1.return_value,
        Some(CodexHostValue::FloatBits(4.0f32.to_bits()))
    );
}
#[test]
fn damaged_filter_runs_direct_target_before_capture_chain() {
    const DESC: &str = "(IIFII)F";
    let capture = callback_class(
        "Capture",
        callback_method("damaged", DESC, &[0x25, 0x0d, 0x6a, 0xae], 2, 6),
    );
    let direct = callback_class(
        "Direct",
        callback_method("damaged", DESC, &[0x25, 0x0c, 0x66, 0xae], 2, 6),
    );
    let mut runtime = crate::codex::host::test_script_runtime(vec![capture, direct]);
    runtime.host_mut().seed_capture(7, 500, 42);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: vec![
            CodexSceneScriptInstance {
                binding: callback_binding("Capture", 7, usize::MAX, "damaged", DESC),
                script_handle: 500,
                constructor: None,
            },
            CodexSceneScriptInstance {
                binding: callback_binding("Direct", 7, 0, "damaged", DESC),
                script_handle: 501,
                constructor: None,
            },
        ],
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    let (damage, invocations) = session.damaged_filtered(7, 9, 10.0, 0);

    assert_eq!(damage, 18.0);
    assert_eq!(
        invocations
            .iter()
            .map(|(index, _)| *index)
            .collect::<Vec<_>>(),
        vec![1, 0]
    );
}

#[test]
fn text_ended_runs_origin_script_before_actor_capture_chain() {
    const DESC: &str = "(I)V";
    let capture = callback_class("Capture", callback_method("textended", DESC, &[0xb1], 0, 2));
    let direct = callback_class("Direct", callback_method("textended", DESC, &[0xb1], 0, 2));
    let mut runtime = crate::codex::host::test_script_runtime(vec![capture, direct]);
    runtime.host_mut().seed_capture(7, 500, 42);
    let scene_runtime = CodexSceneRuntime {
        plan: CodexSceneScriptPlan::default(),
        instances: vec![
            CodexSceneScriptInstance {
                binding: callback_binding("Capture", 7, usize::MAX, "textended", DESC),
                script_handle: 500,
                constructor: None,
            },
            CodexSceneScriptInstance {
                binding: callback_binding("Direct", 0, usize::MAX, "textended", DESC),
                script_handle: 501,
                constructor: None,
            },
        ],
    };
    let mut session = CodexSceneSession {
        script_runtime: runtime,
        scene_runtime,
    };

    let invocations = session.text_ended(501, 7);

    assert_eq!(
        invocations
            .iter()
            .map(|(index, _)| *index)
            .collect::<Vec<_>>(),
        vec![1, 0]
    );
    assert!(session.text_ended(0, 7).is_empty());
}

fn template_thing(template_name: &str) -> re_formats::NsdThing {
    re_formats::NsdThing {
        template_records: vec![re_formats::NsdTemplateRecord {
            record_type: 0,
            payload: [0; 0x20],
            payload_string: template_name.to_owned(),
        }],
        frame_count: 0,
        frames: Vec::new(),
        codex_params: Vec::new(),
        has_static_model: false,
        static_model: None,
        sector_links: Vec::new(),
        surface_values: Vec::new(),
        surface_offset: 0,
    }
}

#[test]
fn actor_cast_names_come_before_template_aliases() {
    let things = vec![template_thing("bed2b"), template_thing("anezka_torch")];
    let mut plan = CodexSceneScriptPlan {
        thing_count: things.len(),
        ..CodexSceneScriptPlan::default()
    };
    for (index, thing) in things.iter().enumerate() {
        append_thing_cast_id_bindings(index, thing, &mut plan);
    }
    plan.rebase_thing_handles(56);
    let names =
        std::collections::BTreeMap::from([("anezka_torch".to_owned(), "Anezka".to_owned())]);

    prepend_actor_cast_name_bindings(&things, &names, &mut plan);

    let first = &plan.cast_id_bindings[0];
    assert_eq!(first.cast_id, "Anezka");
    assert_eq!(first.thing_index, 1);
    assert_eq!(first.thing_handle, 58);
    assert!(
        plan.cast_id_bindings
            .iter()
            .any(|binding| binding.cast_id == "bed2b")
    );
}

#[test]
fn scene_things_without_a_script_run_their_templates_script() {
    const DESC: &str = "(III)V";
    let vault = callback_class(
        "HavenVault",
        callback_method("clicked", DESC, &[0xb1], 0, 4),
    );
    let rest = callback_class("HavenRest", callback_method("clicked", DESC, &[0xb1], 0, 4));
    let runtime = crate::codex::host::test_script_runtime(vec![vault, rest]);
    let mut bed = template_thing("bed2b");
    bed.template_records.push(re_formats::NsdTemplateRecord {
        record_type: 0x0b,
        payload: [0; 0x20],
        payload_string: "HavenRest".to_owned(),
    });
    let scene = re_formats::NsdScene {
        name: "test_scene".to_owned(),
        magic: 0,
        version: 0,
        primary_scene_name: String::new(),
        lighting_scene_name: String::new(),
        flags: 0,
        dependencies: Vec::new(),
        things: vec![template_thing("vault"), bed, template_thing("pitcher1")],
        sound_section_present: false,
        sector_sounds: Vec::new(),
        point_sounds: Vec::new(),
        player_start_count: 0,
        player_starts: Vec::new(),
        conversation_start_count: 0,
        conversation_starts: Vec::new(),
        alternate_start_count: 0,
        alternate_starts: Vec::new(),
        environment: re_formats::NsdEnvironment {
            music_name: String::new(),
            ambient_sound_name: String::new(),
            field_9c: 0,
            field_c0: 0,
            field_e4: 0,
            field_90: 0,
            field_70: 0,
            vector_74: re_core::Vec3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            field_80: 0,
            field_84: 0,
            field_88: 0,
            field_8c: 0,
            material_name: String::new(),
            material_animation_name: String::new(),
        },
    };
    let left_out = scene_thing_constructor_arg_from_value(&scene, u32::MAX, "CodexThing");
    assert_eq!(left_out, CodexSceneConstructorArg::Null);
    let mut plan = build_codex_scene_script_plan_from_scene(&runtime, &scene);
    let classes = std::collections::BTreeMap::from([
        ("vault".to_owned(), "HavenVault".to_owned()),
        ("bed2b".to_owned(), "HavenVault".to_owned()),
    ]);

    append_template_script_bindings(&runtime, &scene, &classes, &mut plan);

    let bound = plan
        .script_bindings
        .iter()
        .map(|binding| (binding.thing_index, binding.class_name.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(bound, vec![(0, "HavenVault"), (1, "HavenRest")]);
    assert_eq!(
        plan.script_bindings[0].source,
        CodexSceneScriptSource::Template
    );
}

#[test]
fn a_script_without_save_callbacks_keeps_nothing_and_goes_on() {
    let mut session = CodexSceneSession {
        script_runtime: crate::codex::host::test_script_runtime(Vec::new()),
        scene_runtime: CodexSceneRuntime {
            plan: CodexSceneScriptPlan::default(),
            instances: vec![CodexSceneScriptInstance {
                binding: callback_binding("Claws", 7, 0, "effectstarted", "(IIII)V"),
                script_handle: 100,
                constructor: None,
            }],
        },
    };
    assert_eq!(session.save_script_data(0), Some(Vec::new()));
    assert!(session.restore_script_data(0, &[]));
    assert!(!session.restore_script_data(0, &[1, 0, 0, 0]));
}
