//! Operand stack, locals and descriptor-driven slots.

use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SlotKind {
    Int,
    Long,
    Float,
    Double,
    Reference,
    Array,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct InitialState {
    pub(crate) locals: Vec<VmValue>,
    pub(crate) heap: Vec<VmArray>,
    pub(crate) objects: BTreeMap<u32, VmObject>,
    pub(crate) static_fields: BTreeMap<String, VmValue>,
    pub(crate) next_object_id: u32,
}

pub(crate) fn execute_code_with_initial_state(
    class: Option<&JavaClassFile>,
    method: &JavaClassMethod,
    initial_state: InitialState,
) -> ExecutionResult {
    execute_code_with_native_host_context(class, method, initial_state, None, None, false, 0)
}

pub(crate) fn initial_state_for_script_invoke(
    method: &JavaClassMethod,
    args: &[CodexHostValue],
) -> Option<InitialState> {
    let descriptor = parse_codex_method_descriptor(&method.descriptor)?;
    let expected_args = descriptor.parameters.len() + usize::from(!method.static_method);
    if args.len() != expected_args {
        return None;
    }

    let mut state = InitialState::default();
    let mut arg_index = 0usize;
    if !method.static_method {
        state.locals.push(host_value_to_vm_reference(
            *args.get(arg_index)?,
            CodexValueKind::Object,
        )?);
        arg_index += 1;
    }

    for parameter in &descriptor.parameters {
        let value = host_value_to_vm_argument(*args.get(arg_index)?, parameter)?;
        state.locals.push(value);
        if parameter.slot_count == 2 {
            state.locals.push(VmValue::Unknown);
        }
        arg_index += 1;
    }

    state.next_object_id = state
        .locals
        .iter()
        .filter_map(|value| match value {
            VmValue::Object(id) => Some(*id),
            _ => None,
        })
        .max()
        .unwrap_or(1)
        .saturating_add(1)
        .max(2);
    Some(state)
}

pub(crate) fn push_default_return_for_method_descriptor(
    frame: &mut VmFrame,
    descriptor: &str,
) -> bool {
    let Some((_, return_descriptor)) = descriptor.split_once(')') else {
        return false;
    };
    if return_descriptor == "V" {
        return true;
    }
    let Some(value) = default_vm_value_for_descriptor(return_descriptor) else {
        return false;
    };
    frame.push(value);
    true
}

pub(crate) fn locals_from_invoke_values(
    values: Vec<VmValue>,
    parameter_kinds: &[SlotKind],
    static_method: bool,
) -> Vec<VmValue> {
    let mut locals = Vec::new();
    let mut values = values.into_iter();
    if !static_method {
        if let Some(receiver) = values.next() {
            locals.push(receiver);
        }
    }
    for kind in parameter_kinds {
        if let Some(value) = values.next() {
            locals.push(value);
            if matches!(kind, SlotKind::Long | SlotKind::Double) {
                locals.push(VmValue::Unknown);
            }
        }
    }
    locals
}

pub(crate) fn pop_vm_value_for_slot_kind(frame: &mut VmFrame, kind: &SlotKind) -> Option<VmValue> {
    match kind {
        SlotKind::Int => frame.pop_int().map(VmValue::Int),
        SlotKind::Long => frame.pop_long().map(VmValue::Long),
        SlotKind::Float => frame.pop_float().map(VmValue::Float),
        SlotKind::Double => frame.pop_double().map(VmValue::Double),
        SlotKind::Reference | SlotKind::Array => frame.pop_reference(),
    }
}

pub(crate) fn default_vm_value_for_descriptor(descriptor: &str) -> Option<VmValue> {
    match parse_field_slot_kind(descriptor)? {
        SlotKind::Int => Some(VmValue::Int(0)),
        SlotKind::Long => Some(VmValue::Long(0)),
        SlotKind::Float => Some(VmValue::Float(0.0)),
        SlotKind::Double => Some(VmValue::Double(0.0)),
        SlotKind::Reference => Some(VmValue::Null),
        SlotKind::Array => Some(VmValue::Unknown),
    }
}

pub(crate) fn pop_vm_value_for_descriptor(
    frame: &mut VmFrame,
    descriptor: &str,
) -> Option<VmValue> {
    match parse_field_slot_kind(descriptor)? {
        SlotKind::Int => frame.pop_int().map(VmValue::Int),
        SlotKind::Long => frame.pop_long().map(VmValue::Long),
        SlotKind::Float => frame.pop_float().map(VmValue::Float),
        SlotKind::Double => frame.pop_double().map(VmValue::Double),
        SlotKind::Reference | SlotKind::Array => frame.pop_reference(),
    }
}

pub(crate) fn invoke_instruction_len(opcode: u8) -> Option<usize> {
    match opcode {
        0xb6..=0xb8 => Some(3),
        0xb9 | 0xba => Some(5),
        _ => None,
    }
}

pub(crate) fn initial_state_for_method(method: &JavaClassMethod) -> InitialState {
    let mut state = InitialState::default();
    if !method.static_method {
        state.locals.push(VmValue::Object(1));
    }
    for kind in parse_parameter_kinds(&method.descriptor) {
        match kind {
            SlotKind::Int => state.locals.push(VmValue::Int(1)),
            SlotKind::Long => {
                state.locals.push(VmValue::Long(1));
                state.locals.push(VmValue::Unknown);
            }
            SlotKind::Float => state.locals.push(VmValue::Float(1.0)),
            SlotKind::Double => {
                state.locals.push(VmValue::Double(1.0));
                state.locals.push(VmValue::Unknown);
            }
            SlotKind::Reference => state
                .locals
                .push(VmValue::Object(state.locals.len() as u32 + 1)),
            SlotKind::Array => {
                let array_id = state.heap.len() as u32;
                state.heap.push(VmArray {
                    values: vec![VmValue::Unknown; 8],
                });
                state.locals.push(VmValue::Array(array_id));
            }
        }
    }
    state.next_object_id = state
        .locals
        .iter()
        .filter_map(|value| match value {
            VmValue::Object(id) => Some(*id),
            _ => None,
        })
        .max()
        .unwrap_or(1)
        .saturating_add(1)
        .max(2);
    state
}

impl<H: CodexHost> CodexScriptRuntime<H> {
    pub fn constructor_descriptors(&self, class_name: &str) -> Vec<String> {
        find_class(self.classes.as_ref(), self.class_map.as_ref(), class_name)
            .map(|loaded| {
                loaded
                    .class
                    .methods
                    .iter()
                    .filter(|method| {
                        method.name == "<init>"
                            && method.has_code
                            && !method.native_method
                            && !method.abstract_method
                    })
                    .map(|method| method.descriptor.clone())
                    .collect()
            })
            .unwrap_or_default()
    }
}
