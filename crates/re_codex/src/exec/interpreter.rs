//! Bytecode interpreter loop and script invocation.

use super::*;

/// How deep scripts may call into each other.
pub(crate) const MAX_STRUCTURAL_INLINE_DEPTH: u8 = 32;
/// A method that has run this long is caught in a loop with no way out.
pub(crate) const MAX_METHOD_STEPS: u32 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodexScriptExit {
    ReturnedVoid,
    ReturnedValue,
    NeedsHostBoundary,
    Unsupported,
    StepLimit,
    /// The script ran into an error of its own, and nothing in it catches that.
    Threw(ScriptError),
    Fault,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexScriptInvocation {
    pub exit: CodexScriptExit,
    pub steps: u32,
    pub pc: usize,
    pub opcode: u8,
    pub native_calls: u32,
    pub return_value: Option<CodexHostValue>,
}

#[derive(Debug, Clone)]
pub struct CodexScriptRuntime<H> {
    pub(crate) classes: Arc<[LoadedClass]>,
    pub(crate) class_map: Arc<HashMap<String, usize>>,
    pub(crate) host: H,
    pub(crate) heap: Vec<VmArray>,
    pub(crate) objects: BTreeMap<u32, VmObject>,
    pub(crate) static_fields: BTreeMap<String, VmValue>,
    pub(crate) next_object_id: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum VmValue {
    Unknown,
    Null,
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Object(u32),
    Array(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionExit {
    ReturnedVoid,
    ReturnedValue,
    NeedsHostBoundary,
    Unsupported,
    StepLimit,
    Threw(ScriptError),
    Fault,
}

impl ExecutionExit {
    /// Whether what the script did up to here holds: also when an error of its own stopped it.
    pub(crate) fn leaves_things_as_they_are(self) -> bool {
        matches!(
            self,
            Self::ReturnedVoid | Self::ReturnedValue | Self::Threw(_)
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExecutionResult {
    pub exit: ExecutionExit,
    pub steps: u32,
    pub pc: usize,
    pub opcode: u8,
    pub stack_depth: usize,
    pub native_stub_invokes: u32,
    pub(crate) return_value: Option<VmValue>,
    pub(crate) heap: Vec<VmArray>,
    pub(crate) objects: BTreeMap<u32, VmObject>,
    pub(crate) static_fields: BTreeMap<String, VmValue>,
    pub next_object_id: u32,
}

pub fn execute_method(class: &JavaClassFile, method: &JavaClassMethod) -> ExecutionResult {
    execute_code_with_initial_state(Some(class), method, initial_state_for_method(method))
}

#[cfg(test)]
pub(crate) fn execute_method_with_structural_members(
    class: &JavaClassFile,
    method: &JavaClassMethod,
) -> ExecutionResult {
    execute_code_with_native_host_context(
        Some(class),
        method,
        initial_state_for_method(method),
        None,
        None,
        true,
        0,
    )
}

pub(crate) fn execute_code(
    class: Option<&JavaClassFile>,
    method: &JavaClassMethod,
    initial_locals: &[VmValue],
) -> ExecutionResult {
    execute_code_with_initial_state(
        class,
        method,
        InitialState {
            locals: initial_locals.to_vec(),
            heap: Vec::new(),
            objects: BTreeMap::new(),
            static_fields: BTreeMap::new(),
            next_object_id: 2,
            minds_errors: false,
        },
    )
}

pub(crate) fn script_exit_from_execution(exit: ExecutionExit) -> CodexScriptExit {
    match exit {
        ExecutionExit::ReturnedVoid => CodexScriptExit::ReturnedVoid,
        ExecutionExit::ReturnedValue => CodexScriptExit::ReturnedValue,
        ExecutionExit::NeedsHostBoundary => CodexScriptExit::NeedsHostBoundary,
        ExecutionExit::Unsupported => CodexScriptExit::Unsupported,
        ExecutionExit::StepLimit => CodexScriptExit::StepLimit,
        ExecutionExit::Threw(error) => CodexScriptExit::Threw(error),
        ExecutionExit::Fault => CodexScriptExit::Fault,
    }
}

pub(crate) fn target_method_returns_void(method: &JavaClassMethod) -> bool {
    method
        .descriptor
        .split_once(')')
        .is_some_and(|(_, return_descriptor)| return_descriptor == "V")
}

pub(crate) fn method_is_structural_inline_safe(method: &JavaClassMethod) -> bool {
    let mut pc = 0usize;
    while pc < method.code.len() {
        let opcode = method.code[pc];
        match opcode {
            0xba | 0xbf | 0xc2 | 0xc3 | 0xc5 => return false,
            0xc4 => return false,
            _ => {
                let Some(len) = instruction_len_for_read_only_scan(&method.code, pc, opcode) else {
                    return false;
                };
                pc = pc.saturating_add(len);
            }
        }
    }
    true
}

pub(crate) fn execute_codex_item_remove_from_inventory(
    context: &mut NativeHostContext<'_, '_>,
    frame: &mut VmFrame,
    args: &[CodexHostValue],
    inline_depth: u8,
) -> Option<CodexNativeOutcome> {
    if inline_depth >= MAX_STRUCTURAL_INLINE_DEPTH || args.len() != 1 {
        return None;
    }
    let item_guid = host_value_to_int(args[0])?;
    let Some((actor_guid, worn, blocked_before_callbacks)) =
        context.host.item_inventory_removal_context(item_guid)
    else {
        return Some(context.host.call_native(CodexNativeCall {
            class_name: "CodexItem",
            method_name: "RemoveItemFromInventory",
            descriptor: "()I",
            static_method: false,
            args,
        }));
    };

    if blocked_before_callbacks {
        return Some(CodexNativeOutcome::Returned(CodexHostValue::Int(0)));
    }

    if worn {
        for target in context
            .host
            .script_callback_targets_for_thing(item_guid, "unworn")
        {
            let callback_args = [
                CodexHostValue::Int(item_guid),
                CodexHostValue::Int(actor_guid),
                CodexHostValue::Int(target.capture_id),
            ];
            if matches!(
                execute_registered_script_callback(
                    context,
                    frame,
                    &target,
                    "unworn",
                    "(III)Z",
                    &callback_args,
                    inline_depth,
                ),
                Some(CodexHostValue::Boolean(false))
            ) {
                return Some(CodexNativeOutcome::Returned(CodexHostValue::Int(0)));
            }
        }
        for target in context
            .host
            .script_callback_targets_for_thing(actor_guid, "actorunworn")
        {
            let callback_args = [
                CodexHostValue::Int(actor_guid),
                CodexHostValue::Int(item_guid),
                CodexHostValue::Int(target.capture_id),
            ];
            if matches!(
                execute_registered_script_callback(
                    context,
                    frame,
                    &target,
                    "actorunworn",
                    "(III)Z",
                    &callback_args,
                    inline_depth,
                ),
                Some(CodexHostValue::Boolean(false))
            ) {
                return Some(CodexNativeOutcome::Returned(CodexHostValue::Int(0)));
            }
        }
    }

    Some(context.host.call_native(CodexNativeCall {
        class_name: "CodexItem",
        method_name: "RemoveItemFromInventory",
        descriptor: "()I",
        static_method: false,
        args,
    }))
}

pub(crate) fn execute_codex_actor_add_to_inventory(
    context: &mut NativeHostContext<'_, '_>,
    frame: &mut VmFrame,
    args: &[CodexHostValue],
    inline_depth: u8,
) -> Option<CodexNativeOutcome> {
    if inline_depth >= MAX_STRUCTURAL_INLINE_DEPTH || args.len() != 2 {
        return None;
    }
    let actor_guid = host_value_to_int(args[0])?;
    let item_guid = host_value_to_int(args[1])?;

    // The pickup script message is sent before world/inventory state is
    // mutated. Preserve that ordering at the VM/host boundary so a pickup
    // veto cannot require rollback.
    for target in context
        .host
        .script_callback_targets_for_thing(item_guid, "pickup")
    {
        let callback_args = [
            CodexHostValue::Int(item_guid),
            CodexHostValue::Int(actor_guid),
            CodexHostValue::Int(target.capture_id),
        ];
        if matches!(
            execute_registered_script_callback(
                context,
                frame,
                &target,
                "pickup",
                "(III)Z",
                &callback_args,
                inline_depth,
            ),
            Some(CodexHostValue::Boolean(false))
        ) {
            return Some(CodexNativeOutcome::Returned(CodexHostValue::Boolean(false)));
        }
    }

    Some(context.host.call_native(CodexNativeCall {
        class_name: "CodexActor",
        method_name: "AddToActorInventory",
        descriptor: "(I)Z",
        static_method: false,
        args,
    }))
}

pub(crate) fn execute_registered_script_callback(
    context: &mut NativeHostContext<'_, '_>,
    frame: &mut VmFrame,
    target: &crate::abi::ScriptCallbackTarget,
    method_name: &str,
    descriptor: &str,
    args: &[CodexHostValue],
    inline_depth: u8,
) -> Option<CodexHostValue> {
    let loaded = find_class(context.classes, context.class_map, &target.class_name)?.clone();
    let method = loaded
        .class
        .methods
        .iter()
        .find(|method| {
            method.name == method_name
                && method.descriptor == descriptor
                && method.has_code
                && !method.native_method
                && !method.abstract_method
        })?
        .clone();
    let object_handle = u32::try_from(target.script_guid).ok()?;
    let mut invoke_args = Vec::with_capacity(args.len() + 1);
    invoke_args.push(CodexHostValue::Object(object_handle));
    invoke_args.extend_from_slice(args);
    let mut initial_state = initial_state_for_script_invoke(&method, &invoke_args)?;
    initial_state.heap = frame.heap.clone();
    initial_state.objects = frame.objects.clone();
    initial_state.static_fields = frame.static_fields.clone();
    initial_state.next_object_id = frame.next_object_id;
    initial_state.minds_errors = frame.minds_errors;
    let result = execute_code_with_native_host_context(
        Some(&loaded.class),
        &method,
        initial_state,
        Some(context),
        None,
        true,
        inline_depth.saturating_add(1),
    );
    if !result.exit.leaves_things_as_they_are() {
        return None;
    }
    frame.heap = result.heap.clone();
    frame.objects = result.objects.clone();
    frame.static_fields = result.static_fields.clone();
    frame.next_object_id = result.next_object_id;
    script_return_value_to_host(&method, &result)
}

pub(crate) fn vm_value_to_float_bits(value: VmValue) -> Option<u32> {
    match value {
        VmValue::Float(value) => Some(value.to_bits()),
        VmValue::Double(value) => Some((value as f32).to_bits()),
        VmValue::Int(value) => Some((value as f32).to_bits()),
        VmValue::Long(value) => Some((value as f32).to_bits()),
        VmValue::Unknown => Some(0.0f32.to_bits()),
        VmValue::Null | VmValue::Object(_) | VmValue::Array(_) => None,
    }
}

#[derive(Debug, Clone)]
pub(crate) struct VmFrame {
    pub(crate) locals: Vec<VmValue>,
    pub(crate) stack: Vec<VmValue>,
    pub(crate) heap: Vec<VmArray>,
    pub(crate) objects: BTreeMap<u32, VmObject>,
    pub(crate) static_fields: BTreeMap<String, VmValue>,
    pub(crate) next_object_id: u32,
    pub(crate) pc: usize,
    pub(crate) steps: u32,
    pub(crate) native_stub_invokes: u32,
    pub(crate) max_steps: u32,
    pub(crate) minds_errors: bool,
    /// An error that came up in what the instruction at `pc` called.
    pub(crate) thrown: Option<ScriptError>,
}

pub(crate) fn load_local(frame: &mut VmFrame, opcode: u8, index: usize) -> bool {
    let Some(value) = frame.locals.get(index).cloned() else {
        return false;
    };
    let value = match opcode {
        0x15 => match value {
            VmValue::Int(_) => value,
            VmValue::Unknown => VmValue::Int(0),
            _ => return false,
        },
        0x16 => match value {
            VmValue::Long(_) => value,
            VmValue::Unknown => VmValue::Long(0),
            VmValue::Int(value) => VmValue::Long(i64::from(value)),
            _ => return false,
        },
        0x17 => match value {
            VmValue::Float(_) => value,
            VmValue::Unknown => VmValue::Float(0.0),
            VmValue::Int(value) => VmValue::Float(value as f32),
            _ => return false,
        },
        0x18 => match value {
            VmValue::Double(_) => value,
            VmValue::Unknown => VmValue::Double(0.0),
            VmValue::Float(value) => VmValue::Double(f64::from(value)),
            VmValue::Int(value) => VmValue::Double(f64::from(value)),
            _ => return false,
        },
        0x19 => match value {
            VmValue::Null | VmValue::Object(_) | VmValue::Array(_) | VmValue::Unknown => value,
            _ => return false,
        },
        _ => return false,
    };
    frame.push(value);
    true
}

pub(crate) fn store_local(frame: &mut VmFrame, opcode: u8, index: usize) -> bool {
    if index >= frame.locals.len() {
        return false;
    }
    let value = match opcode {
        0x36 => VmValue::Int(match frame.pop_int() {
            Some(value) => value,
            None => return false,
        }),
        0x37 => VmValue::Long(match frame.pop_long() {
            Some(value) => value,
            None => return false,
        }),
        0x38 => VmValue::Float(match frame.pop_float() {
            Some(value) => value,
            None => return false,
        }),
        0x39 => VmValue::Double(match frame.pop_double() {
            Some(value) => value,
            None => return false,
        }),
        0x3a => match frame.pop_reference() {
            Some(value) => value,
            None => return false,
        },
        _ => return false,
    };
    frame.locals[index] = value;
    true
}

pub(crate) fn dup_x1(frame: &mut VmFrame) -> bool {
    let Some(value1) = frame.stack.pop() else {
        return false;
    };
    let Some(value2) = frame.stack.pop() else {
        return false;
    };
    frame.stack.push(value1.clone());
    frame.stack.push(value2);
    frame.stack.push(value1);
    true
}

pub(crate) fn dup_x2(frame: &mut VmFrame) -> bool {
    let Some(value1) = frame.stack.pop() else {
        return false;
    };
    let Some(value2) = frame.stack.pop() else {
        return false;
    };
    let Some(value3) = frame.stack.pop() else {
        return false;
    };
    frame.stack.push(value1.clone());
    frame.stack.push(value3);
    frame.stack.push(value2);
    frame.stack.push(value1);
    true
}

pub(crate) fn dup2(frame: &mut VmFrame) -> bool {
    if frame.stack.len() < 2 {
        return false;
    }
    let value2 = frame.stack[frame.stack.len() - 2].clone();
    let value1 = frame.stack[frame.stack.len() - 1].clone();
    frame.stack.push(value2);
    frame.stack.push(value1);
    true
}

pub(crate) fn dup2_x1(frame: &mut VmFrame) -> bool {
    let Some(value1) = frame.stack.pop() else {
        return false;
    };
    let Some(value2) = frame.stack.pop() else {
        return false;
    };
    let Some(value3) = frame.stack.pop() else {
        return false;
    };
    frame.stack.push(value2.clone());
    frame.stack.push(value1.clone());
    frame.stack.push(value3);
    frame.stack.push(value2);
    frame.stack.push(value1);
    true
}

pub(crate) fn dup2_x2(frame: &mut VmFrame) -> bool {
    let Some(value1) = frame.stack.pop() else {
        return false;
    };
    let Some(value2) = frame.stack.pop() else {
        return false;
    };
    let Some(value3) = frame.stack.pop() else {
        return false;
    };
    let Some(value4) = frame.stack.pop() else {
        return false;
    };
    frame.stack.push(value2.clone());
    frame.stack.push(value1.clone());
    frame.stack.push(value4);
    frame.stack.push(value3);
    frame.stack.push(value2);
    frame.stack.push(value1);
    true
}

pub(crate) fn swap(frame: &mut VmFrame) -> bool {
    if frame.stack.len() < 2 {
        return false;
    }
    let len = frame.stack.len();
    frame.stack.swap(len - 1, len - 2);
    true
}

pub(crate) fn increment_local(frame: &mut VmFrame, index: usize, delta: i32) -> bool {
    let Some(value) = frame.locals.get_mut(index) else {
        return false;
    };
    let current = match value {
        VmValue::Int(value) => *value,
        VmValue::Unknown => 0,
        _ => return false,
    };
    *value = VmValue::Int(current.wrapping_add(delta));
    true
}

pub(crate) fn execute_int_binary(frame: &mut VmFrame, opcode: u8) -> bool {
    let Some(right) = frame.pop_int() else {
        return false;
    };
    let Some(left) = frame.pop_int() else {
        return false;
    };
    let value = match opcode {
        0x60 => left.wrapping_add(right),
        0x64 => left.wrapping_sub(right),
        0x68 => left.wrapping_mul(right),
        0x6c if right != 0 => left.wrapping_div(right),
        0x70 if right != 0 => left.wrapping_rem(right),
        0x6c | 0x70 => return false,
        0x78 => left.wrapping_shl((right & 0x1f) as u32),
        0x7a => left.wrapping_shr((right & 0x1f) as u32),
        0x7c => ((left as u32) >> (right & 0x1f)) as i32,
        0x7e => left & right,
        0x80 => left | right,
        0x82 => left ^ right,
        _ => return false,
    };
    frame.push(VmValue::Int(value));
    true
}

pub(crate) fn execute_long_binary(frame: &mut VmFrame, opcode: u8) -> bool {
    if opcode == 0x79 || opcode == 0x7b || opcode == 0x7d {
        let Some(shift) = frame.pop_int() else {
            return false;
        };
        let Some(left) = frame.pop_long() else {
            return false;
        };
        let value = match opcode {
            0x79 => left.wrapping_shl((shift & 0x3f) as u32),
            0x7b => left.wrapping_shr((shift & 0x3f) as u32),
            0x7d => ((left as u64) >> (shift & 0x3f)) as i64,
            _ => return false,
        };
        frame.push(VmValue::Long(value));
        return true;
    }

    let Some(right) = frame.pop_long() else {
        return false;
    };
    let Some(left) = frame.pop_long() else {
        return false;
    };
    let value = match opcode {
        0x61 => left.wrapping_add(right),
        0x65 => left.wrapping_sub(right),
        0x69 => left.wrapping_mul(right),
        0x6d if right != 0 => left.wrapping_div(right),
        0x71 if right != 0 => left.wrapping_rem(right),
        0x6d | 0x71 => return false,
        0x7f => left & right,
        0x81 => left | right,
        0x83 => left ^ right,
        _ => return false,
    };
    frame.push(VmValue::Long(value));
    true
}

pub(crate) fn execute_float_binary(frame: &mut VmFrame, opcode: u8) -> bool {
    let Some(right) = frame.pop_float() else {
        return false;
    };
    let Some(left) = frame.pop_float() else {
        return false;
    };
    let value = match opcode {
        0x62 => left + right,
        0x66 => left - right,
        0x6a => left * right,
        0x6e => left / right,
        0x72 => left % right,
        _ => return false,
    };
    frame.push(VmValue::Float(value));
    true
}

pub(crate) fn execute_double_binary(frame: &mut VmFrame, opcode: u8) -> bool {
    let Some(right) = frame.pop_double() else {
        return false;
    };
    let Some(left) = frame.pop_double() else {
        return false;
    };
    let value = match opcode {
        0x63 => left + right,
        0x67 => left - right,
        0x6b => left * right,
        0x6f => left / right,
        0x73 => left % right,
        _ => return false,
    };
    frame.push(VmValue::Double(value));
    true
}

pub(crate) fn execute_conversion(frame: &mut VmFrame, opcode: u8) -> bool {
    let value = match opcode {
        0x85 => {
            let Some(value) = frame.pop_int() else {
                return false;
            };
            VmValue::Long(i64::from(value))
        }
        0x86 => {
            let Some(value) = frame.pop_int() else {
                return false;
            };
            VmValue::Float(value as f32)
        }
        0x87 => {
            let Some(value) = frame.pop_int() else {
                return false;
            };
            VmValue::Double(f64::from(value))
        }
        0x88 => {
            let Some(value) = frame.pop_long() else {
                return false;
            };
            VmValue::Int(value as i32)
        }
        0x89 => {
            let Some(value) = frame.pop_long() else {
                return false;
            };
            VmValue::Float(value as f32)
        }
        0x8a => {
            let Some(value) = frame.pop_long() else {
                return false;
            };
            VmValue::Double(value as f64)
        }
        0x8b => {
            let Some(value) = frame.pop_float() else {
                return false;
            };
            VmValue::Int(value as i32)
        }
        0x8c => {
            let Some(value) = frame.pop_float() else {
                return false;
            };
            VmValue::Long(value as i64)
        }
        0x8d => {
            let Some(value) = frame.pop_float() else {
                return false;
            };
            VmValue::Double(f64::from(value))
        }
        0x8e => {
            let Some(value) = frame.pop_double() else {
                return false;
            };
            VmValue::Int(value as i32)
        }
        0x8f => {
            let Some(value) = frame.pop_double() else {
                return false;
            };
            VmValue::Long(value as i64)
        }
        0x90 => {
            let Some(value) = frame.pop_double() else {
                return false;
            };
            VmValue::Float(value as f32)
        }
        0x91 => {
            let Some(value) = frame.pop_int() else {
                return false;
            };
            VmValue::Int((value as i8) as i32)
        }
        0x92 => {
            let Some(value) = frame.pop_int() else {
                return false;
            };
            VmValue::Int((value as u16) as i32)
        }
        0x93 => {
            let Some(value) = frame.pop_int() else {
                return false;
            };
            VmValue::Int((value as i16) as i32)
        }
        _ => return false,
    };
    frame.push(value);
    true
}

pub(crate) fn value_to_int(value: VmValue) -> i32 {
    match value {
        VmValue::Int(value) => value,
        VmValue::Long(value) => value as i32,
        VmValue::Float(value) => value as i32,
        VmValue::Double(value) => value as i32,
        VmValue::Unknown => 0,
        VmValue::Null | VmValue::Object(_) | VmValue::Array(_) => 0,
    }
}

pub(crate) fn value_to_long(value: VmValue) -> i64 {
    match value {
        VmValue::Long(value) => value,
        VmValue::Int(value) => i64::from(value),
        VmValue::Unknown => 0,
        VmValue::Float(_)
        | VmValue::Double(_)
        | VmValue::Null
        | VmValue::Object(_)
        | VmValue::Array(_) => 0,
    }
}

pub(crate) fn value_to_float(value: VmValue) -> f32 {
    match value {
        VmValue::Float(value) => value,
        VmValue::Int(value) => value as f32,
        VmValue::Long(value) => value as f32,
        VmValue::Double(value) => value as f32,
        VmValue::Unknown => 0.0,
        VmValue::Null | VmValue::Object(_) | VmValue::Array(_) => 0.0,
    }
}

pub(crate) fn value_to_double(value: VmValue) -> f64 {
    match value {
        VmValue::Double(value) => value,
        VmValue::Float(value) => f64::from(value),
        VmValue::Int(value) => f64::from(value),
        VmValue::Long(value) => value as f64,
        VmValue::Unknown => 0.0,
        VmValue::Null | VmValue::Object(_) | VmValue::Array(_) => 0.0,
    }
}

pub(crate) fn value_to_reference(value: VmValue) -> VmValue {
    match value {
        VmValue::Null | VmValue::Object(_) | VmValue::Array(_) | VmValue::Unknown => value,
        VmValue::Int(_) | VmValue::Long(_) | VmValue::Float(_) | VmValue::Double(_) => {
            VmValue::Unknown
        }
    }
}

pub(crate) fn execute_long_compare(frame: &mut VmFrame) -> bool {
    let Some(right) = frame.pop_long() else {
        return false;
    };
    let Some(left) = frame.pop_long() else {
        return false;
    };
    let value = if left < right {
        -1
    } else if left > right {
        1
    } else {
        0
    };
    frame.push(VmValue::Int(value));
    true
}

pub(crate) fn execute_float_or_double_compare(frame: &mut VmFrame, opcode: u8) -> bool {
    let (left, right) = if opcode == 0x95 || opcode == 0x96 {
        let Some(right) = frame.pop_float() else {
            return false;
        };
        let Some(left) = frame.pop_float() else {
            return false;
        };
        (f64::from(left), f64::from(right))
    } else {
        let Some(right) = frame.pop_double() else {
            return false;
        };
        let Some(left) = frame.pop_double() else {
            return false;
        };
        (left, right)
    };

    let value = if left.is_nan() || right.is_nan() {
        if opcode == 0x95 || opcode == 0x97 {
            -1
        } else {
            1
        }
    } else if left < right {
        -1
    } else if left > right {
        1
    } else {
        0
    };
    frame.push(VmValue::Int(value));
    true
}

pub(crate) fn execute_branch(
    code: &[u8],
    frame: &mut VmFrame,
    pc: usize,
    opcode: u8,
) -> Option<usize> {
    let target = branch_target(code, pc)?;
    let fallthrough = pc.checked_add(3)?;
    let take = match opcode {
        0x99 => frame.pop_int()? == 0,
        0x9a => frame.pop_int()? != 0,
        0x9b => frame.pop_int()? < 0,
        0x9c => frame.pop_int()? >= 0,
        0x9d => frame.pop_int()? > 0,
        0x9e => frame.pop_int()? <= 0,
        0x9f => {
            let right = frame.pop_int()?;
            let left = frame.pop_int()?;
            left == right
        }
        0xa0 => {
            let right = frame.pop_int()?;
            let left = frame.pop_int()?;
            left != right
        }
        0xa1 => {
            let right = frame.pop_int()?;
            let left = frame.pop_int()?;
            left < right
        }
        0xa2 => {
            let right = frame.pop_int()?;
            let left = frame.pop_int()?;
            left >= right
        }
        0xa3 => {
            let right = frame.pop_int()?;
            let left = frame.pop_int()?;
            left > right
        }
        0xa4 => {
            let right = frame.pop_int()?;
            let left = frame.pop_int()?;
            left <= right
        }
        0xa5 => {
            let right = frame.pop_reference()?;
            let left = frame.pop_reference()?;
            references_equal(&left, &right)
        }
        0xa6 => {
            let right = frame.pop_reference()?;
            let left = frame.pop_reference()?;
            !references_equal(&left, &right)
        }
        0xa7 => true,
        0xc6 => reference_is_null(&frame.pop_reference()?),
        0xc7 => !reference_is_null(&frame.pop_reference()?),
        _ => return None,
    };
    if take {
        Some(target)
    } else {
        Some(fallthrough)
    }
}

pub(crate) fn execute_table_switch(code: &[u8], frame: &mut VmFrame, pc: usize) -> Option<usize> {
    let key = frame.pop_int()?;
    let aligned = switch_aligned_offset(code, pc)?;
    let default_offset = read_s4(code, aligned)?;
    let low = read_s4(code, aligned + 4)?;
    let high = read_s4(code, aligned + 8)?;
    if high < low {
        return None;
    }
    let branch_offset = if key >= low && key <= high {
        let index = (key - low) as usize;
        read_s4(code, aligned + 12 + index.checked_mul(4)?)?
    } else {
        default_offset
    };
    branch_target_from_offset(code, pc, branch_offset)
}

pub(crate) fn execute_lookup_switch(code: &[u8], frame: &mut VmFrame, pc: usize) -> Option<usize> {
    let key = frame.pop_int()?;
    let aligned = switch_aligned_offset(code, pc)?;
    let default_offset = read_s4(code, aligned)?;
    let pair_count = read_s4(code, aligned + 4)?;
    if pair_count < 0 {
        return None;
    }

    let mut branch_offset = default_offset;
    let mut offset = aligned + 8;
    for _ in 0..pair_count {
        let match_value = read_s4(code, offset)?;
        let case_offset = read_s4(code, offset + 4)?;
        if match_value == key {
            branch_offset = case_offset;
            break;
        }
        offset = offset.checked_add(8)?;
    }
    branch_target_from_offset(code, pc, branch_offset)
}

pub(crate) fn switch_aligned_offset(code: &[u8], pc: usize) -> Option<usize> {
    let after_opcode = pc.checked_add(1)?;
    let padding = (4 - (after_opcode & 3)) & 3;
    let aligned = after_opcode.checked_add(padding)?;
    (aligned <= code.len()).then_some(aligned)
}

pub(crate) fn branch_target(code: &[u8], pc: usize) -> Option<usize> {
    let offset = i32::from(read_s2(code, pc + 1)?);
    branch_target_from_offset(code, pc, offset)
}

pub(crate) fn branch_target_from_offset(code: &[u8], pc: usize, offset: i32) -> Option<usize> {
    let target = (pc as i64).checked_add(i64::from(offset))?;
    if !(0..=code.len() as i64).contains(&target) {
        return None;
    }
    Some(target as usize)
}

pub(crate) fn register_string_constants(host: &mut impl CodexHost, classes: &[LoadedClass]) {
    for loaded in classes {
        for entry in &loaded.class.constant_pool {
            if entry.tag != JavaConstantPoolTag::String as u8 {
                continue;
            }
            let Some(value) = utf8_at(&loaded.class, entry.index1) else {
                continue;
            };
            let handle = java_string_constant_handle(&loaded.class.class_name, &value);
            host.register_string(handle, value);
        }
    }
}

pub(crate) fn constant_at(class: &JavaClassFile, index: u16) -> Option<&JavaConstantPoolEntry> {
    if index == 0 {
        return None;
    }
    class.constant_pool.get(index as usize)
}

pub(crate) fn utf8_at(class: &JavaClassFile, index: u16) -> Option<String> {
    java_constant_utf8_at(&class.constant_pool, index).map(ToOwned::to_owned)
}

pub(crate) fn class_name_at(class: &JavaClassFile, index: u16) -> Option<String> {
    let entry = constant_at(class, index)?;
    if entry.tag != JavaConstantPoolTag::Class as u8 {
        return None;
    }
    utf8_at(class, entry.index1)
}

pub(crate) fn reference_is_null(value: &VmValue) -> bool {
    matches!(value, VmValue::Null)
}

pub(crate) fn references_equal(left: &VmValue, right: &VmValue) -> bool {
    match (left, right) {
        (VmValue::Null, VmValue::Null) => true,
        (VmValue::Object(left), VmValue::Object(right)) => left == right,
        (VmValue::Array(left), VmValue::Array(right)) => left == right,
        (VmValue::Unknown, VmValue::Unknown) => true,
        _ => false,
    }
}

pub(crate) fn parse_parameter_kinds(descriptor: &str) -> Vec<SlotKind> {
    let bytes = descriptor.as_bytes();
    if bytes.first() != Some(&b'(') {
        return Vec::new();
    }

    let mut out = Vec::new();
    let mut offset = 1usize;
    while offset < bytes.len() && bytes[offset] != b')' {
        let Some(kind) = parse_type_kind(descriptor, &mut offset) else {
            return Vec::new();
        };
        out.push(kind);
    }
    out
}

pub(crate) fn parse_type_kind(descriptor: &str, offset: &mut usize) -> Option<SlotKind> {
    let bytes = descriptor.as_bytes();
    if *offset >= bytes.len() {
        return None;
    }
    if bytes[*offset] == b'[' {
        while *offset < bytes.len() && bytes[*offset] == b'[' {
            *offset += 1;
        }
        if *offset >= bytes.len() {
            return None;
        }
        if bytes[*offset] == b'L' {
            read_object_descriptor(descriptor, offset)?;
        } else {
            *offset += 1;
        }
        return Some(SlotKind::Array);
    }

    match bytes[*offset] as char {
        'Z' | 'B' | 'C' | 'S' | 'I' => {
            *offset += 1;
            Some(SlotKind::Int)
        }
        'J' => {
            *offset += 1;
            Some(SlotKind::Long)
        }
        'F' => {
            *offset += 1;
            Some(SlotKind::Float)
        }
        'D' => {
            *offset += 1;
            Some(SlotKind::Double)
        }
        'L' => {
            read_object_descriptor(descriptor, offset)?;
            Some(SlotKind::Reference)
        }
        _ => None,
    }
}

pub fn is_return_only_method(method: &JavaClassMethod) -> bool {
    method.code.as_slice() == [0xb1]
}

pub(crate) fn result(exit: ExecutionExit, steps: u32, pc: usize, opcode: u8) -> ExecutionResult {
    result_with_stack(exit, steps, pc, opcode, 0, 0)
}

pub(crate) fn result_with_frame_state(
    exit: ExecutionExit,
    steps: u32,
    pc: usize,
    opcode: u8,
    frame: &VmFrame,
) -> ExecutionResult {
    let mut result = result_with_stack(
        exit,
        steps,
        pc,
        opcode,
        frame.stack.len(),
        frame.native_stub_invokes,
    );
    copy_frame_state_into_result(&mut result, frame);
    result
}

pub(crate) fn result_with_frame_return_value(
    exit: ExecutionExit,
    steps: u32,
    pc: usize,
    opcode: u8,
    return_value: VmValue,
    frame: &VmFrame,
) -> ExecutionResult {
    let mut result = ExecutionResult {
        exit,
        steps,
        pc,
        opcode,
        stack_depth: 0,
        native_stub_invokes: frame.native_stub_invokes,
        return_value: Some(return_value),
        heap: Vec::new(),
        objects: BTreeMap::new(),
        static_fields: BTreeMap::new(),
        next_object_id: 0,
    };
    copy_frame_state_into_result(&mut result, frame);
    result
}

pub(crate) fn copy_frame_state_into_result(result: &mut ExecutionResult, frame: &VmFrame) {
    result.heap = frame.heap.clone();
    result.objects = frame.objects.clone();
    result.static_fields = frame.static_fields.clone();
    result.next_object_id = frame.next_object_id;
}

pub(crate) fn result_with_stack(
    exit: ExecutionExit,
    steps: u32,
    pc: usize,
    opcode: u8,
    stack_depth: usize,
    native_stub_invokes: u32,
) -> ExecutionResult {
    ExecutionResult {
        exit,
        steps,
        pc,
        opcode,
        stack_depth,
        native_stub_invokes,
        return_value: None,
        heap: Vec::new(),
        objects: BTreeMap::new(),
        static_fields: BTreeMap::new(),
        next_object_id: 0,
    }
}

pub(crate) fn read_u1(code: &[u8], offset: usize) -> Option<u8> {
    code.get(offset).copied()
}

pub fn read_u2(code: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_be_bytes([
        *code.get(offset)?,
        *code.get(offset + 1)?,
    ]))
}

pub(crate) fn read_s1(code: &[u8], offset: usize) -> Option<i8> {
    code.get(offset).copied().map(|byte| byte as i8)
}

pub(crate) fn read_s2(code: &[u8], offset: usize) -> Option<i16> {
    read_u2(code, offset).map(|value| value as i16)
}

pub(crate) fn read_s4(code: &[u8], offset: usize) -> Option<i32> {
    Some(i32::from_be_bytes([
        *code.get(offset)?,
        *code.get(offset + 1)?,
        *code.get(offset + 2)?,
        *code.get(offset + 3)?,
    ]))
}

pub(crate) fn is_game_codex_class_path(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".class") && !path.contains('\\') && !path.contains('/')
}

impl<H: CodexHost> CodexScriptRuntime<H> {
    /// A copy whose host random streams no longer advance with `self`.
    pub fn detached_clone(&self) -> Self
    where
        H: Clone,
    {
        let mut cloned = self.clone();
        cloned.host = self.host.detached_clone();
        cloned
    }

    /// Loads every script class from the game data. `make_host` receives the
    /// host-method catalog built from those classes and returns the host.
    pub fn load_with_host(
        provider: &AssetProvider,
        make_host: impl FnOnce(CodexNativeCatalog) -> H,
    ) -> Result<Self, DataError> {
        let classes = load_codex_classes(provider)?;
        let catalog = build_codex_native_catalog_from_game_class_files(
            classes
                .iter()
                .filter(|loaded| loaded.game_class)
                .map(|loaded| &loaded.class),
        );
        let mut host = make_host(catalog);
        register_string_constants(&mut host, &classes);
        Ok(Self::from_loaded(classes, host))
    }

    /// Builds a runtime over already parsed classes, all treated as game classes.
    pub fn from_classes(classes: Vec<JavaClassFile>, host: H) -> Self {
        let classes = classes
            .into_iter()
            .map(|class| LoadedClass {
                class,
                game_class: true,
                java_runtime_class: false,
            })
            .collect::<Vec<_>>();
        Self::from_loaded(classes, host)
    }

    fn from_loaded(classes: Vec<LoadedClass>, host: H) -> Self {
        let class_map = build_class_map(&classes);
        Self {
            classes: classes.into(),
            class_map: Arc::new(class_map),
            host,
            heap: Vec::new(),
            objects: BTreeMap::new(),
            static_fields: BTreeMap::new(),
            next_object_id: 2,
        }
    }

    pub fn class_count(&self) -> usize {
        self.classes.len()
    }

    pub fn class_names(&self) -> impl Iterator<Item = &str> {
        self.classes
            .iter()
            .map(|loaded| loaded.class.class_name.as_str())
    }

    pub fn has_class(&self, class_name: &str) -> bool {
        self.class_map.contains_key(class_name)
    }

    pub fn has_method(&self, class_name: &str, method_name: &str, descriptor: &str) -> bool {
        find_method_in_hierarchy(
            self.classes.as_ref(),
            self.class_map.as_ref(),
            class_name,
            method_name,
            descriptor,
        )
        .is_some()
    }

    pub fn host(&self) -> &H {
        &self.host
    }

    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    pub fn register_host_string(&mut self, namespace: &str, value: &str) -> u32 {
        let handle = java_string_constant_handle(namespace, value);
        self.host.register_string(handle, value.to_owned());
        handle
    }

    pub fn invoke_instance(
        &mut self,
        class_name: &str,
        method_name: &str,
        descriptor: &str,
        object_handle: u32,
        args: &[CodexHostValue],
    ) -> Option<CodexScriptInvocation> {
        let mut invoke_args = Vec::with_capacity(args.len() + 1);
        invoke_args.push(CodexHostValue::Object(object_handle));
        invoke_args.extend_from_slice(args);
        self.invoke(class_name, method_name, descriptor, &invoke_args)
    }

    pub fn invoke(
        &mut self,
        class_name: &str,
        method_name: &str,
        descriptor: &str,
        args: &[CodexHostValue],
    ) -> Option<CodexScriptInvocation> {
        let loaded = find_class(self.classes.as_ref(), self.class_map.as_ref(), class_name)?;
        let method = loaded.class.methods.iter().find(|method| {
            method.name == method_name
                && method.descriptor == descriptor
                && method.has_code
                && !method.native_method
                && !method.abstract_method
        })?;
        let mut initial_state = initial_state_for_script_invoke(method, args)?;
        initial_state.heap = self.heap.clone();
        initial_state.objects = self.objects.clone();
        initial_state.static_fields = self.static_fields.clone();
        initial_state.next_object_id = self.next_object_id;
        initial_state.minds_errors = true;
        let mut native_host_context = NativeHostContext {
            classes: self.classes.as_ref(),
            class_map: self.class_map.as_ref(),
            host: &mut self.host,
        };
        let result = execute_code_with_native_host_context(
            Some(&loaded.class),
            method,
            initial_state,
            Some(&mut native_host_context),
            Some(ClassLookupContext {
                classes: self.classes.as_ref(),
                class_map: self.class_map.as_ref(),
            }),
            true,
            0,
        );
        if result.exit.leaves_things_as_they_are() {
            self.heap = result.heap.clone();
            self.objects = result.objects.clone();
            self.static_fields = result.static_fields.clone();
            self.next_object_id = result.next_object_id;
        }
        if !matches!(
            result.exit,
            ExecutionExit::ReturnedVoid | ExecutionExit::ReturnedValue
        ) {
            self.host.script_broke_off(
                &format!("{class_name}.{method_name}{descriptor}"),
                &format!(
                    "{:?} at {}, op {:#04x}",
                    result.exit, result.pc, result.opcode
                ),
            );
        }
        Some(CodexScriptInvocation {
            exit: script_exit_from_execution(result.exit),
            steps: result.steps,
            pc: result.pc,
            opcode: result.opcode,
            native_calls: result.native_stub_invokes,
            return_value: script_return_value_to_host(method, &result),
        })
    }
}
