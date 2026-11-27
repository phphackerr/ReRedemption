//! Inline emulation of the Java runtime classes scripts use.

use super::*;

pub(crate) fn execute_java_runtime_invoke(
    current_class: Option<&JavaClassFile>,
    method: &JavaClassMethod,
    frame: &mut VmFrame,
    pc: usize,
    opcode: u8,
) -> Option<bool> {
    if opcode == 0xba {
        return None;
    }
    let current_class = current_class?;
    let cp_index = read_u2(&method.code, pc + 1)?;
    let expected = if opcode == 0xb9 {
        JavaConstantPoolTag::InterfaceMethodref
    } else {
        JavaConstantPoolTag::Methodref
    };
    let reference = resolve_member_reference(current_class, cp_index, expected)?;

    if reference.target_class == "java/lang/Math" {
        if opcode != 0xb8 || !execute_java_math_invoke(&reference, frame) {
            return None;
        }
    } else if reference.target_class == "java/lang/StringBuffer" {
        if !execute_string_buffer_invoke(&reference, frame) {
            return Some(false);
        }
    } else if is_java_to_string_helper(&reference) {
        pop_java_invoke_locals(frame, &reference.target_descriptor, true)?;
        frame.push(VmValue::Unknown);
    } else {
        return None;
    }

    frame.pc += invoke_instruction_len(opcode)?;
    Some(true)
}

pub(crate) fn execute_java_math_invoke(reference: &MemberRef, frame: &mut VmFrame) -> bool {
    match (
        reference.target_name.as_str(),
        reference.target_descriptor.as_str(),
    ) {
        ("random", "()D") => frame.push(VmValue::Double(0.5)),
        ("sqrt", "(D)D") => {
            let Some(value) = frame.pop_double() else {
                return false;
            };
            frame.push(VmValue::Double(value.sqrt()));
        }
        ("max", "(II)I") => {
            let Some(right) = frame.pop_int() else {
                return false;
            };
            let Some(left) = frame.pop_int() else {
                return false;
            };
            frame.push(VmValue::Int(left.max(right)));
        }
        ("max", "(JJ)J") => {
            let Some(right) = frame.pop_long() else {
                return false;
            };
            let Some(left) = frame.pop_long() else {
                return false;
            };
            frame.push(VmValue::Long(left.max(right)));
        }
        ("max", "(FF)F") => {
            let Some(right) = frame.pop_float() else {
                return false;
            };
            let Some(left) = frame.pop_float() else {
                return false;
            };
            frame.push(VmValue::Float(left.max(right)));
        }
        ("max", "(DD)D") => {
            let Some(right) = frame.pop_double() else {
                return false;
            };
            let Some(left) = frame.pop_double() else {
                return false;
            };
            frame.push(VmValue::Double(left.max(right)));
        }
        _ => return false,
    }
    true
}

pub(crate) fn execute_string_buffer_invoke(reference: &MemberRef, frame: &mut VmFrame) -> bool {
    match reference.target_name.as_str() {
        "<init>" if reference.target_descriptor.ends_with(")V") => {
            pop_java_invoke_locals(frame, &reference.target_descriptor, false).is_some()
        }
        "append"
            if reference
                .target_descriptor
                .ends_with(")Ljava/lang/StringBuffer;") =>
        {
            let Some(locals) = pop_java_invoke_locals(frame, &reference.target_descriptor, false)
            else {
                return false;
            };
            frame.push(locals.first().cloned().unwrap_or(VmValue::Unknown));
            true
        }
        "toString" if reference.target_descriptor == "()Ljava/lang/String;" => {
            let Some(_locals) = pop_java_invoke_locals(frame, &reference.target_descriptor, false)
            else {
                return false;
            };
            frame.push(VmValue::Unknown);
            true
        }
        _ => false,
    }
}

pub(crate) fn is_java_to_string_helper(reference: &MemberRef) -> bool {
    matches!(
        (
            reference.target_class.as_str(),
            reference.target_name.as_str(),
            reference.target_descriptor.as_str()
        ),
        ("java/lang/Float", "toString", "(F)Ljava/lang/String;")
            | ("java/lang/Double", "toString", "(D)Ljava/lang/String;")
            | ("java/lang/Integer", "toString", "(I)Ljava/lang/String;")
    )
}

#[derive(Debug, Clone)]
pub(crate) struct JavaInvokeTarget {
    pub(crate) class: JavaClassFile,
    pub(crate) method: JavaClassMethod,
}

pub(crate) fn execute_java_inline_invoke(
    mut native_host_context: Option<&mut NativeHostContext<'_, '_>>,
    class_lookup_context: Option<ClassLookupContext<'_>>,
    current_class: Option<&JavaClassFile>,
    method: &JavaClassMethod,
    frame: &mut VmFrame,
    pc: usize,
    opcode: u8,
    inline_depth: u8,
) -> Option<bool> {
    if inline_depth >= MAX_STRUCTURAL_INLINE_DEPTH {
        return None;
    }
    let current_class = current_class?;
    if opcode == 0xba {
        return None;
    }
    let cp_index = read_u2(&method.code, pc + 1)?;
    let expected = if opcode == 0xb9 {
        JavaConstantPoolTag::InterfaceMethodref
    } else {
        JavaConstantPoolTag::Methodref
    };
    let reference = resolve_member_reference(current_class, cp_index, expected)?;
    if execute_java_object_constructor_noop(&reference, frame, pc, opcode).is_some() {
        return Some(true);
    }
    let target = resolve_java_method_for_invoke(class_lookup_context, current_class, &reference)?;
    if target.method.native_method
        || target.method.abstract_method
        || !target.method.has_code
        || !method_is_structural_inline_safe(&target.method)
    {
        return None;
    }
    let static_invoke = opcode == 0xb8;
    if target.method.static_method != static_invoke {
        return None;
    }
    let Some(locals) = pop_java_invoke_locals(
        frame,
        &target.method.descriptor,
        target.method.static_method,
    ) else {
        return None;
    };

    let result = execute_code_with_native_host_context(
        Some(&target.class),
        &target.method,
        InitialState {
            locals,
            heap: frame.heap.clone(),
            objects: frame.objects.clone(),
            static_fields: frame.static_fields.clone(),
            next_object_id: frame.next_object_id,
        },
        native_host_context.as_deref_mut(),
        class_lookup_context,
        true,
        inline_depth.saturating_add(1),
    );
    match result.exit {
        ExecutionExit::ReturnedVoid => {
            if !target_method_returns_void(&target.method) {
                return Some(false);
            }
        }
        ExecutionExit::ReturnedValue => {
            if target_method_returns_void(&target.method) {
                return Some(false);
            }
        }
        ExecutionExit::NeedsHostBoundary
        | ExecutionExit::Unsupported
        | ExecutionExit::StepLimit
        | ExecutionExit::Fault => return None,
    }
    let return_value = result.return_value.clone();
    frame.heap = result.heap;
    frame.objects = result.objects;
    frame.static_fields = result.static_fields;
    frame.next_object_id = result.next_object_id;
    if let Some(return_value) = return_value {
        frame.push(return_value);
    }
    frame.pc += invoke_instruction_len(opcode)?;
    Some(true)
}

pub(crate) fn execute_java_object_constructor_noop(
    reference: &MemberRef,
    frame: &mut VmFrame,
    pc: usize,
    opcode: u8,
) -> Option<()> {
    if opcode != 0xb7
        || !matches!(
            reference.target_class.as_str(),
            "java/lang/Object" | "java/lang/SecurityManager"
        )
        || reference.target_name != "<init>"
        || reference.target_descriptor != "()V"
    {
        return None;
    }
    frame.pop_reference()?;
    frame.pc = pc.checked_add(invoke_instruction_len(opcode)?)?;
    Some(())
}

pub(crate) fn resolve_java_method_for_invoke(
    class_lookup_context: Option<ClassLookupContext<'_>>,
    current_class: &JavaClassFile,
    reference: &MemberRef,
) -> Option<JavaInvokeTarget> {
    if let Some(context) = class_lookup_context {
        return find_method_in_hierarchy(
            context.classes,
            context.class_map,
            &reference.target_class,
            &reference.target_name,
            &reference.target_descriptor,
        )
        .map(|(class, method)| JavaInvokeTarget {
            class: class.class.clone(),
            method: method.clone(),
        });
    }

    if reference.target_class != current_class.class_name {
        return None;
    }
    current_class
        .methods
        .iter()
        .find(|method| {
            method.name == reference.target_name && method.descriptor == reference.target_descriptor
        })
        .cloned()
        .map(|method| JavaInvokeTarget {
            class: current_class.clone(),
            method,
        })
}

pub(crate) fn pop_java_invoke_locals(
    frame: &mut VmFrame,
    descriptor: &str,
    static_method: bool,
) -> Option<Vec<VmValue>> {
    let parameter_kinds = parse_parameter_kinds(descriptor);
    let mut values = Vec::with_capacity(parameter_kinds.len() + usize::from(!static_method));
    for kind in parameter_kinds.iter().rev() {
        values.push(pop_vm_value_for_slot_kind(frame, kind)?);
    }
    values.reverse();
    if !static_method {
        values.insert(0, frame.pop_reference()?);
    }
    Some(locals_from_invoke_values(
        values,
        &parameter_kinds,
        static_method,
    ))
}

pub(crate) fn java_string_constant_handle(class_name: &str, value: &str) -> u32 {
    let mut hash = 0x811c9dc5u32;
    for byte in class_name.bytes().chain([0]).chain(value.bytes()) {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x01000193);
    }
    0x8000_0000 | (hash & 0x7fff_ffff)
}

pub(crate) fn is_java_runtime_class_path(path: &str) -> bool {
    let path = normalize_asset_path(path);
    path.starts_with("java\\")
        || path.starts_with("javax\\")
        || path.starts_with("sun\\")
        || path.starts_with("sunw\\")
}
