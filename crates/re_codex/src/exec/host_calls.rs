//! Calls from bytecode into the host API.

use super::*;

pub(crate) struct NativeHostContext<'a, 'h> {
    pub(crate) classes: &'a [LoadedClass],
    pub(crate) class_map: &'a HashMap<String, usize>,
    pub(crate) host: &'h mut dyn CodexHost,
}

pub fn execute_method_with_native_host(
    classes: &[LoadedClass],
    class_map: &HashMap<String, usize>,
    loaded: &LoadedClass,
    method: &JavaClassMethod,
    host: &mut dyn CodexHost,
) -> ExecutionResult {
    let mut native_host_context = NativeHostContext {
        classes,
        class_map,
        host,
    };
    execute_code_with_native_host_context(
        Some(&loaded.class),
        method,
        initial_state_for_method(method),
        Some(&mut native_host_context),
        Some(ClassLookupContext { classes, class_map }),
        false,
        0,
    )
}

pub fn execute_method_with_structural_native_host(
    classes: &[LoadedClass],
    class_map: &HashMap<String, usize>,
    loaded: &LoadedClass,
    method: &JavaClassMethod,
    host: &mut dyn CodexHost,
) -> ExecutionResult {
    let mut native_host_context = NativeHostContext {
        classes,
        class_map,
        host,
    };
    execute_code_with_native_host_context(
        Some(&loaded.class),
        method,
        initial_state_for_method(method),
        Some(&mut native_host_context),
        Some(ClassLookupContext { classes, class_map }),
        true,
        0,
    )
}

pub(crate) fn script_return_value_to_host(
    method: &JavaClassMethod,
    result: &ExecutionResult,
) -> Option<CodexHostValue> {
    let descriptor = parse_codex_method_descriptor(&method.descriptor)?;
    match result.exit {
        ExecutionExit::ReturnedVoid => Some(CodexHostValue::Void),
        ExecutionExit::ReturnedValue => {
            vm_return_value_to_host(result.return_value.clone()?, &descriptor.return_type)
        }
        ExecutionExit::NeedsHostBoundary
        | ExecutionExit::Unsupported
        | ExecutionExit::StepLimit
        | ExecutionExit::Fault => None,
    }
}

pub(crate) fn host_value_to_vm_argument(
    value: CodexHostValue,
    value_type: &CodexTypeInfo,
) -> Option<VmValue> {
    match value_type.kind? {
        CodexValueKind::Void => None,
        CodexValueKind::Boolean => Some(VmValue::Int(i32::from(host_value_to_bool(value)?))),
        CodexValueKind::Byte
        | CodexValueKind::Char
        | CodexValueKind::Short
        | CodexValueKind::Int => host_value_to_int(value).map(VmValue::Int),
        CodexValueKind::Long => host_value_to_long(value).map(VmValue::Long),
        CodexValueKind::Float => host_value_to_float(value).map(VmValue::Float),
        CodexValueKind::Double => host_value_to_double(value).map(VmValue::Double),
        CodexValueKind::Object | CodexValueKind::Array => {
            host_value_to_vm_reference(value, value_type.kind?)
        }
    }
}

pub(crate) fn vm_return_value_to_host(
    value: VmValue,
    value_type: &CodexTypeInfo,
) -> Option<CodexHostValue> {
    match value_type.kind? {
        CodexValueKind::Void => Some(CodexHostValue::Void),
        CodexValueKind::Boolean => Some(CodexHostValue::Boolean(value_to_int(value) != 0)),
        CodexValueKind::Byte
        | CodexValueKind::Char
        | CodexValueKind::Short
        | CodexValueKind::Int => Some(CodexHostValue::Int(value_to_int(value))),
        CodexValueKind::Long => Some(CodexHostValue::Long(value_to_long(value))),
        CodexValueKind::Float => Some(CodexHostValue::FloatBits(value_to_float(value).to_bits())),
        CodexValueKind::Double => {
            Some(CodexHostValue::DoubleBits(value_to_double(value).to_bits()))
        }
        CodexValueKind::Object | CodexValueKind::Array => vm_reference_to_plain_host_value(value),
    }
}

pub(crate) fn execute_code_with_native_host_context(
    class: Option<&JavaClassFile>,
    method: &JavaClassMethod,
    initial_state: InitialState,
    mut native_host_context: Option<&mut NativeHostContext<'_, '_>>,
    class_lookup_context: Option<ClassLookupContext<'_>>,
    structural_members: bool,
    inline_depth: u8,
) -> ExecutionResult {
    if method.code_size as usize != method.code.len() {
        return result(ExecutionExit::Fault, 0, 0, 0);
    }
    let class_lookup = native_host_context
        .as_ref()
        .map(|context| ClassLookupContext {
            classes: context.classes,
            class_map: context.class_map,
        });
    let class_lookup_context = class_lookup_context.or(class_lookup);

    let mut frame = VmFrame {
        locals: vec![VmValue::Unknown; method.max_locals as usize],
        stack: Vec::with_capacity(method.max_stack as usize),
        heap: initial_state.heap,
        objects: initial_state.objects,
        static_fields: initial_state.static_fields,
        next_object_id: initial_state.next_object_id.max(2),
        pc: 0,
        steps: 0,
        native_stub_invokes: 0,
        max_steps: (method.code.len() as u32)
            .saturating_mul(4)
            .saturating_add(8),
    };
    for (index, value) in initial_state.locals.into_iter().enumerate() {
        if let Some(local) = frame.locals.get_mut(index) {
            *local = value;
        }
    }

    while frame.pc < method.code.len() {
        if frame.steps >= frame.max_steps {
            return result(ExecutionExit::StepLimit, frame.steps, frame.pc, 0);
        }
        frame.steps += 1;

        let pc = frame.pc;
        let opcode = method.code[pc];
        match opcode {
            0x00 => frame.pc += 1,
            0x01 => {
                frame.push(VmValue::Null);
                frame.pc += 1;
            }
            0x02..=0x08 => {
                frame.push(VmValue::Int(i32::from(opcode) - 0x03));
                frame.pc += 1;
            }
            0x09 | 0x0a => {
                frame.push(VmValue::Long(i64::from(opcode - 0x09)));
                frame.pc += 1;
            }
            0x0b..=0x0d => {
                frame.push(VmValue::Float(f32::from(opcode - 0x0b)));
                frame.pc += 1;
            }
            0x0e | 0x0f => {
                frame.push(VmValue::Double(f64::from(opcode - 0x0e)));
                frame.pc += 1;
            }
            0x10 => {
                let Some(value) = read_s1(&method.code, pc + 1) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                frame.push(VmValue::Int(i32::from(value)));
                frame.pc += 2;
            }
            0x11 => {
                let Some(value) = read_s2(&method.code, pc + 1) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                frame.push(VmValue::Int(i32::from(value)));
                frame.pc += 3;
            }
            0x12 => {
                let Some(index) = read_u1(&method.code, pc + 1) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                let Some(value) = resolve_ldc_value(class, u16::from(index), false) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                frame.push(value);
                frame.pc += 2;
            }
            0x13 | 0x14 => {
                let Some(index) = read_u2(&method.code, pc + 1) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                let Some(value) = resolve_ldc_value(class, index, opcode == 0x14) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                frame.push(value);
                frame.pc += 3;
            }
            0x15..=0x19 => {
                let Some(index) = read_u1(&method.code, pc + 1) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                if !load_local(&mut frame, opcode, usize::from(index)) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 2;
            }
            0x1a..=0x1d => {
                if !load_local(&mut frame, 0x15, usize::from(opcode - 0x1a)) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x1e..=0x21 => {
                if !load_local(&mut frame, 0x16, usize::from(opcode - 0x1e)) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x22..=0x25 => {
                if !load_local(&mut frame, 0x17, usize::from(opcode - 0x22)) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x26..=0x29 => {
                if !load_local(&mut frame, 0x18, usize::from(opcode - 0x26)) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x2a..=0x2d => {
                if !load_local(&mut frame, 0x19, usize::from(opcode - 0x2a)) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x2e..=0x35 => {
                if !array_load(&mut frame, opcode) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x36..=0x3a => {
                let Some(index) = read_u1(&method.code, pc + 1) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                if !store_local(&mut frame, opcode, usize::from(index)) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 2;
            }
            0x3b..=0x3e => {
                if !store_local(&mut frame, 0x36, usize::from(opcode - 0x3b)) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x3f..=0x42 => {
                if !store_local(&mut frame, 0x37, usize::from(opcode - 0x3f)) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x43..=0x46 => {
                if !store_local(&mut frame, 0x38, usize::from(opcode - 0x43)) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x47..=0x4a => {
                if !store_local(&mut frame, 0x39, usize::from(opcode - 0x47)) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x4b..=0x4e => {
                if !store_local(&mut frame, 0x3a, usize::from(opcode - 0x4b)) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x4f..=0x56 => {
                if !array_store(&mut frame, opcode) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x57 => {
                if frame.stack.pop().is_none() {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x58 => {
                if frame.stack.pop().is_none() || frame.stack.pop().is_none() {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x59 => {
                let Some(value) = frame.stack.last().cloned() else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                frame.push(value);
                frame.pc += 1;
            }
            0x5a => {
                if !dup_x1(&mut frame) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x5b => {
                if !dup_x2(&mut frame) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x5c => {
                if !dup2(&mut frame) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x5d => {
                if !dup2_x1(&mut frame) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x5e => {
                if !dup2_x2(&mut frame) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x5f => {
                if !swap(&mut frame) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x60 | 0x64 | 0x68 | 0x6c | 0x70 | 0x78 | 0x7a | 0x7c | 0x7e | 0x80 | 0x82 => {
                if !execute_int_binary(&mut frame, opcode) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x61 | 0x65 | 0x69 | 0x6d | 0x71 | 0x79 | 0x7b | 0x7d | 0x7f | 0x81 | 0x83 => {
                if !execute_long_binary(&mut frame, opcode) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x62 | 0x66 | 0x6a | 0x6e | 0x72 => {
                if !execute_float_binary(&mut frame, opcode) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x63 | 0x67 | 0x6b | 0x6f | 0x73 => {
                if !execute_double_binary(&mut frame, opcode) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x94 => {
                if !execute_long_compare(&mut frame) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x95..=0x98 => {
                if !execute_float_or_double_compare(&mut frame, opcode) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x74 => {
                let Some(value) = frame.pop_int() else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                frame.push(VmValue::Int(value.wrapping_neg()));
                frame.pc += 1;
            }
            0x75 => {
                let Some(value) = frame.pop_long() else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                frame.push(VmValue::Long(value.wrapping_neg()));
                frame.pc += 1;
            }
            0x76 => {
                let Some(value) = frame.pop_float() else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                frame.push(VmValue::Float(-value));
                frame.pc += 1;
            }
            0x77 => {
                let Some(value) = frame.pop_double() else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                frame.push(VmValue::Double(-value));
                frame.pc += 1;
            }
            0x84 => {
                let Some(index) = read_u1(&method.code, pc + 1) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                let Some(delta) = read_s1(&method.code, pc + 2) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                if !increment_local(&mut frame, usize::from(index), i32::from(delta)) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 3;
            }
            0x85..=0x93 => {
                if !execute_conversion(&mut frame, opcode) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0x99..=0xa7 | 0xc6 | 0xc7 => {
                let Some(next_pc) = execute_branch(&method.code, &mut frame, pc, opcode) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                frame.pc = next_pc;
            }
            0xa8 | 0xa9 | 0xc8 | 0xc9 => {
                return result(ExecutionExit::Unsupported, frame.steps, pc, opcode);
            }
            0xaa => {
                let Some(next_pc) = execute_table_switch(&method.code, &mut frame, pc) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                frame.pc = next_pc;
            }
            0xab => {
                let Some(next_pc) = execute_lookup_switch(&method.code, &mut frame, pc) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                frame.pc = next_pc;
            }
            0xac => {
                return if let Some(value) = frame.pop_int() {
                    result_with_frame_return_value(
                        ExecutionExit::ReturnedValue,
                        frame.steps,
                        pc,
                        opcode,
                        VmValue::Int(value),
                        &frame,
                    )
                } else {
                    result(ExecutionExit::Fault, frame.steps, pc, opcode)
                };
            }
            0xad => {
                return if let Some(value) = frame.pop_long() {
                    result_with_frame_return_value(
                        ExecutionExit::ReturnedValue,
                        frame.steps,
                        pc,
                        opcode,
                        VmValue::Long(value),
                        &frame,
                    )
                } else {
                    result(ExecutionExit::Fault, frame.steps, pc, opcode)
                };
            }
            0xae => {
                return if let Some(value) = frame.pop_float() {
                    result_with_frame_return_value(
                        ExecutionExit::ReturnedValue,
                        frame.steps,
                        pc,
                        opcode,
                        VmValue::Float(value),
                        &frame,
                    )
                } else {
                    result(ExecutionExit::Fault, frame.steps, pc, opcode)
                };
            }
            0xaf => {
                return if let Some(value) = frame.pop_double() {
                    result_with_frame_return_value(
                        ExecutionExit::ReturnedValue,
                        frame.steps,
                        pc,
                        opcode,
                        VmValue::Double(value),
                        &frame,
                    )
                } else {
                    result(ExecutionExit::Fault, frame.steps, pc, opcode)
                };
            }
            0xb0 => {
                return if let Some(value) = frame.pop_reference() {
                    result_with_frame_return_value(
                        ExecutionExit::ReturnedValue,
                        frame.steps,
                        pc,
                        opcode,
                        value,
                        &frame,
                    )
                } else {
                    result(ExecutionExit::Fault, frame.steps, pc, opcode)
                };
            }
            0xb1 => {
                return result_with_frame_state(
                    ExecutionExit::ReturnedVoid,
                    frame.steps,
                    pc,
                    opcode,
                    &frame,
                );
            }
            0xbc => {
                let Some(kind) = read_u1(&method.code, pc + 1) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                if !new_primitive_array(&mut frame, kind) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 2;
            }
            0xbd => {
                let Some(_class_index) = read_u2(&method.code, pc + 1) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                if !new_reference_array(&mut frame) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 3;
            }
            0xbe => {
                if !array_length(&mut frame) {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                }
                frame.pc += 1;
            }
            0xb2..=0xba | 0xbb | 0xbf..=0xc1 | 0xc5 => {
                if structural_members && (0xb2..=0xb5).contains(&opcode) {
                    if opcode <= 0xb3 {
                        initialize_class_of_static(
                            class,
                            method,
                            &mut frame,
                            pc,
                            class_lookup_context,
                        );
                    }
                    match execute_field_access(class, method, &mut frame, pc, opcode) {
                        Some(true) => continue,
                        Some(false) => {
                            return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                        }
                        None => {}
                    }
                }
                if (0xb6..=0xb9).contains(&opcode) {
                    if structural_members && let Some(context) = native_host_context.as_deref_mut()
                    {
                        match execute_string_buffer_with_host(
                            &mut *context.host,
                            class,
                            method,
                            &mut frame,
                            pc,
                            opcode,
                        ) {
                            Some(true) => continue,
                            Some(false) => {
                                return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                            }
                            None => {}
                        }
                    }
                    if structural_members {
                        match execute_codex_console_invoke(
                            native_host_context.as_deref_mut(),
                            class,
                            method,
                            &mut frame,
                            pc,
                            opcode,
                        ) {
                            Some(true) => continue,
                            Some(false) => {
                                return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                            }
                            None => {}
                        }
                    }
                    if let Some(context) = native_host_context.as_deref_mut() {
                        match execute_native_host_invoke(
                            context,
                            class,
                            method,
                            &mut frame,
                            pc,
                            opcode,
                            inline_depth,
                        ) {
                            Some(true) => continue,
                            Some(false) => {
                                return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                            }
                            None => {}
                        }
                    }
                    if structural_members {
                        match execute_java_runtime_invoke(
                            native_host_context.as_deref_mut(),
                            class,
                            method,
                            &mut frame,
                            pc,
                            opcode,
                        ) {
                            Some(true) => continue,
                            Some(false) => {
                                return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                            }
                            None => {}
                        }
                        match execute_java_inline_invoke(
                            native_host_context.as_deref_mut(),
                            class_lookup_context,
                            class,
                            method,
                            &mut frame,
                            pc,
                            opcode,
                            inline_depth,
                        ) {
                            Some(true) => continue,
                            Some(false) => {
                                return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                            }
                            None => {}
                        }
                    }
                }
                if structural_members && opcode == 0xbb {
                    match execute_new_object(class, method, &mut frame, pc) {
                        Some(true) => continue,
                        Some(false) => {
                            return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                        }
                        None => {}
                    }
                }
                if structural_members && (opcode == 0xc0 || opcode == 0xc1) {
                    match execute_type_check(class, method, &mut frame, pc, opcode) {
                        Some(true) => continue,
                        Some(false) => {
                            return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                        }
                        None => {}
                    }
                }
                return result_with_stack(
                    ExecutionExit::NeedsHostBoundary,
                    frame.steps,
                    pc,
                    opcode,
                    frame.stack.len(),
                    frame.native_stub_invokes,
                );
            }
            0xc2 | 0xc3 => {
                return result_with_stack(
                    ExecutionExit::NeedsHostBoundary,
                    frame.steps,
                    pc,
                    opcode,
                    frame.stack.len(),
                    frame.native_stub_invokes,
                );
            }
            0xc4 => {
                let Some(modified_opcode) = read_u1(&method.code, pc + 1) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                let Some(index) = read_u2(&method.code, pc + 2) else {
                    return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                };
                if modified_opcode == 0x84 {
                    let Some(delta) = read_s2(&method.code, pc + 4) else {
                        return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                    };
                    if !increment_local(&mut frame, usize::from(index), i32::from(delta)) {
                        return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                    }
                    frame.pc += 6;
                } else if (0x15..=0x19).contains(&modified_opcode) {
                    if !load_local(&mut frame, modified_opcode, usize::from(index)) {
                        return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                    }
                    frame.pc += 4;
                } else if (0x36..=0x3a).contains(&modified_opcode) {
                    if !store_local(&mut frame, modified_opcode, usize::from(index)) {
                        return result(ExecutionExit::Fault, frame.steps, pc, opcode);
                    }
                    frame.pc += 4;
                } else {
                    return result(ExecutionExit::Unsupported, frame.steps, pc, opcode);
                }
            }
            _ => return result(ExecutionExit::Unsupported, frame.steps, pc, opcode),
        }
    }

    result(ExecutionExit::Fault, frame.steps, frame.pc, 0)
}

pub(crate) fn execute_codex_console_invoke(
    mut native_host_context: Option<&mut NativeHostContext<'_, '_>>,
    current_class: Option<&JavaClassFile>,
    method: &JavaClassMethod,
    frame: &mut VmFrame,
    pc: usize,
    opcode: u8,
) -> Option<bool> {
    if opcode != 0xb8 {
        return None;
    }
    let current_class = current_class?;
    let cp_index = read_u2(&method.code, pc + 1)?;
    let reference =
        resolve_member_reference(current_class, cp_index, JavaConstantPoolTag::Methodref)?;
    if reference.target_class != "CodexConsole" || !is_codex_console_method(&reference.target_name)
    {
        return None;
    }
    let locals = pop_java_invoke_locals(frame, &reference.target_descriptor, true)?;
    if let Some(context) = native_host_context.as_deref_mut() {
        record_codex_console_invoke(context, &reference, &locals);
    }
    if !push_default_return_for_method_descriptor(frame, &reference.target_descriptor) {
        return Some(false);
    }
    frame.pc += invoke_instruction_len(opcode)?;
    Some(true)
}

pub(crate) fn record_codex_console_invoke(
    context: &mut NativeHostContext<'_, '_>,
    reference: &MemberRef,
    locals: &[VmValue],
) {
    let localized = match reference.target_name.as_str() {
        "Print" => false,
        "PrintNLS" => true,
        _ => return,
    };
    let descriptor = match reference.target_descriptor.as_str() {
        "(IILjava/lang/String;)V" | "(IILjava/lang/String;I)V" => "(IILjava/lang/String;I)V",
        _ => return,
    };
    let mut args = match locals
        .iter()
        .map(vm_console_arg_to_host_value)
        .collect::<Option<Vec<_>>>()
    {
        Some(args) => args,
        None => return,
    };
    if args.len() == 3 {
        args.push(CodexHostValue::Int(0x00ff_ffff));
    }
    if args.len() != 4 {
        return;
    }
    let method_name = if localized { "PrintNLS" } else { "Print" };
    let _ = context.host.call_native(CodexNativeCall {
        class_name: "CodexConsole",
        method_name,
        descriptor,
        static_method: true,
        args: &args,
    });
}

pub(crate) fn vm_console_arg_to_host_value(value: &VmValue) -> Option<CodexHostValue> {
    match value {
        VmValue::Int(value) => Some(CodexHostValue::Int(*value)),
        VmValue::Object(value) => Some(CodexHostValue::Object(*value)),
        VmValue::Array(value) => Some(CodexHostValue::Array(*value)),
        VmValue::Null | VmValue::Unknown => Some(CodexHostValue::Null),
        VmValue::Long(_) | VmValue::Float(_) | VmValue::Double(_) => None,
    }
}

pub(crate) fn is_codex_console_method(name: &str) -> bool {
    matches!(
        name,
        "Clear"
            | "Print"
            | "PrintNLS"
            | "PrintFormatNLS"
            | "PrintDebug"
            | "PrintError"
            | "PrintException"
            | "Execute"
            | "EnableDebugMessages"
            | "EnableErrorMessages"
            | "EnableExceptMessages"
    )
}

pub(crate) fn execute_native_host_invoke(
    context: &mut NativeHostContext<'_, '_>,
    current_class: Option<&JavaClassFile>,
    method: &JavaClassMethod,
    frame: &mut VmFrame,
    pc: usize,
    opcode: u8,
    inline_depth: u8,
) -> Option<bool> {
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
    let (target_class, target_method) = find_method_in_hierarchy(
        context.classes,
        context.class_map,
        &reference.target_class,
        &reference.target_name,
        &reference.target_descriptor,
    )?;
    if !target_method.native_method || !target_class.game_class {
        return None;
    }

    let descriptor = parse_codex_method_descriptor(&target_method.descriptor)?;
    let Some(args) =
        pop_native_host_arguments(frame, &descriptor.parameters, target_method.static_method)
    else {
        return Some(false);
    };
    let class_name = target_class.class.class_name.clone();
    let method_name = target_method.name.clone();
    let method_descriptor = target_method.descriptor.clone();
    let static_method = target_method.static_method;
    let outcome = if class_name == "CodexActor"
        && method_name == "DamageActor"
        && method_descriptor == "(FII)Z"
        && !static_method
    {
        execute_codex_actor_damage(context, frame, &args, inline_depth).unwrap_or_else(|| {
            context.host.call_native(CodexNativeCall {
                class_name: &class_name,
                method_name: &method_name,
                descriptor: &method_descriptor,
                static_method,
                args: &args,
            })
        })
    } else if class_name == "CodexActor"
        && method_name == "AddToActorInventory"
        && method_descriptor == "(I)Z"
        && !static_method
    {
        execute_codex_actor_add_to_inventory(context, frame, &args, inline_depth).unwrap_or_else(
            || {
                context.host.call_native(CodexNativeCall {
                    class_name: &class_name,
                    method_name: &method_name,
                    descriptor: &method_descriptor,
                    static_method,
                    args: &args,
                })
            },
        )
    } else if class_name == "CodexItem"
        && method_name == "RemoveItemFromInventory"
        && method_descriptor == "()I"
        && !static_method
    {
        execute_codex_item_remove_from_inventory(context, frame, &args, inline_depth)
            .unwrap_or_else(|| {
                context.host.call_native(CodexNativeCall {
                    class_name: &class_name,
                    method_name: &method_name,
                    descriptor: &method_descriptor,
                    static_method,
                    args: &args,
                })
            })
    } else {
        context.host.call_native(CodexNativeCall {
            class_name: &class_name,
            method_name: &method_name,
            descriptor: &method_descriptor,
            static_method,
            args: &args,
        })
    };
    let CodexNativeOutcome::Returned(return_value) = outcome else {
        return Some(false);
    };
    if !push_native_host_return(frame, &descriptor.return_type, return_value) {
        return Some(false);
    }

    frame.native_stub_invokes += 1;
    frame.pc += invoke_instruction_len(opcode)?;
    Some(true)
}

pub(crate) fn execute_codex_actor_damage(
    context: &mut NativeHostContext<'_, '_>,
    frame: &mut VmFrame,
    args: &[CodexHostValue],
    inline_depth: u8,
) -> Option<CodexNativeOutcome> {
    if inline_depth >= MAX_STRUCTURAL_INLINE_DEPTH || args.len() != 4 {
        return None;
    }
    let actor_guid = host_value_to_int(args[0])?;
    let mut damage = f32::from_bits(host_value_to_float_bits(args[1])?).max(0.0);
    let damage_type = host_value_to_int(args[2])?;
    let damager_guid = host_value_to_int(args[3])?;
    let blocked = context.host.actor_damage_blocked(actor_guid, damage_type)?;
    if blocked {
        return Some(CodexNativeOutcome::Returned(CodexHostValue::Boolean(true)));
    }

    for target in context
        .host
        .script_callback_targets_for_thing(actor_guid, "damaged")
    {
        let callback_args = [
            CodexHostValue::Int(actor_guid),
            CodexHostValue::Int(damager_guid),
            CodexHostValue::FloatBits(damage.to_bits()),
            CodexHostValue::Int(damage_type),
            CodexHostValue::Int(target.capture_id),
        ];
        if let Some(CodexHostValue::FloatBits(bits)) = execute_registered_script_callback(
            context,
            frame,
            &target,
            "damaged",
            "(IIFII)F",
            &callback_args,
            inline_depth,
        ) {
            damage = f32::from_bits(bits);
        }
        if damage <= 0.0 {
            return Some(CodexNativeOutcome::Returned(CodexHostValue::Boolean(true)));
        }
    }

    if let Some(mut soaked) = context
        .host
        .actor_damage_soak_roll(actor_guid, damage_type)?
    {
        if soaked != 0.0 {
            for target in context
                .host
                .script_callback_targets_for_thing(actor_guid, "soaked")
            {
                let callback_args = [
                    CodexHostValue::Int(actor_guid),
                    CodexHostValue::Int(damager_guid),
                    CodexHostValue::FloatBits(damage.to_bits()),
                    CodexHostValue::Int(damage_type),
                    CodexHostValue::FloatBits(soaked.to_bits()),
                    CodexHostValue::Int(target.capture_id),
                ];
                if let Some(CodexHostValue::FloatBits(bits)) = execute_registered_script_callback(
                    context,
                    frame,
                    &target,
                    "soaked",
                    "(IIFIFI)F",
                    &callback_args,
                    inline_depth,
                ) {
                    soaked = f32::from_bits(bits);
                }
            }
            damage = (damage - soaked).max(0.0);
            if damage <= 0.0 {
                return Some(CodexNativeOutcome::Returned(CodexHostValue::Boolean(true)));
            }
        }
    }

    let resolved_args = [
        args[0],
        CodexHostValue::FloatBits(damage.to_bits()),
        args[2],
        args[3],
    ];
    Some(context.host.call_native(CodexNativeCall {
        class_name: "CodexActor",
        method_name: "DamageActor",
        descriptor: "(FII)Z",
        static_method: false,
        args: &resolved_args,
    }))
}

pub(crate) fn host_value_to_float_bits(value: CodexHostValue) -> Option<u32> {
    match value {
        CodexHostValue::FloatBits(bits) => Some(bits),
        _ => None,
    }
}

pub(crate) fn pop_native_host_arguments(
    frame: &mut VmFrame,
    parameters: &[CodexTypeInfo],
    static_method: bool,
) -> Option<Vec<CodexHostValue>> {
    let mut args = Vec::with_capacity(parameters.len() + usize::from(!static_method));
    for parameter in parameters.iter().rev() {
        args.push(pop_native_host_value(frame, parameter)?);
    }
    args.reverse();
    if !static_method {
        let receiver = frame.pop_reference()?;
        args.insert(0, vm_receiver_to_host_value(frame, receiver)?);
    }
    Some(args)
}

pub(crate) fn vm_receiver_to_host_value(frame: &VmFrame, value: VmValue) -> Option<CodexHostValue> {
    match value {
        value @ (VmValue::Object(object_id) | VmValue::Array(object_id)) => {
            if let Some(VmValue::Int(guid)) = frame
                .objects
                .get(&object_id)
                .and_then(|object| object.fields.get("Codex.guid:I"))
            {
                Some(CodexHostValue::Int(*guid))
            } else {
                vm_reference_to_host_value(frame, value)
            }
        }
        VmValue::Null | VmValue::Unknown => Some(CodexHostValue::Null),
        VmValue::Int(_) | VmValue::Long(_) | VmValue::Float(_) | VmValue::Double(_) => None,
    }
}

pub(crate) fn pop_native_host_value(
    frame: &mut VmFrame,
    value_type: &CodexTypeInfo,
) -> Option<CodexHostValue> {
    match value_type.kind? {
        CodexValueKind::Void => None,
        CodexValueKind::Boolean
        | CodexValueKind::Byte
        | CodexValueKind::Char
        | CodexValueKind::Short
        | CodexValueKind::Int => frame.pop_int().map(CodexHostValue::Int),
        CodexValueKind::Long => frame.pop_long().map(CodexHostValue::Long),
        CodexValueKind::Float => frame
            .pop_float()
            .map(|value| CodexHostValue::FloatBits(value.to_bits())),
        CodexValueKind::Double => frame
            .pop_double()
            .map(|value| CodexHostValue::DoubleBits(value.to_bits())),
        CodexValueKind::Object | CodexValueKind::Array => {
            let reference = frame.pop_reference()?;
            vm_reference_to_host_value(frame, reference)
        }
    }
}

pub(crate) fn vm_reference_to_host_value(
    frame: &VmFrame,
    value: VmValue,
) -> Option<CodexHostValue> {
    match value {
        VmValue::Null | VmValue::Unknown => Some(CodexHostValue::Null),
        VmValue::Object(value) => Some(CodexHostValue::Object(value)),
        VmValue::Array(value) => Some(
            vm_float_array3_bits(frame, value).map_or(CodexHostValue::Array(value), |bits| {
                CodexHostValue::FloatArray3Handle(value, bits)
            }),
        ),
        VmValue::Int(_) | VmValue::Long(_) | VmValue::Float(_) | VmValue::Double(_) => None,
    }
}

pub(crate) fn vm_reference_to_plain_host_value(value: VmValue) -> Option<CodexHostValue> {
    match value {
        VmValue::Null | VmValue::Unknown => Some(CodexHostValue::Null),
        VmValue::Object(value) => Some(CodexHostValue::Object(value)),
        VmValue::Array(value) => Some(CodexHostValue::Array(value)),
        VmValue::Int(_) | VmValue::Long(_) | VmValue::Float(_) | VmValue::Double(_) => None,
    }
}

pub(crate) fn push_native_host_return(
    frame: &mut VmFrame,
    return_type: &CodexTypeInfo,
    value: CodexHostValue,
) -> bool {
    let Some(kind) = return_type.kind else {
        return false;
    };
    match kind {
        CodexValueKind::Void => matches!(value, CodexHostValue::Void),
        CodexValueKind::Boolean => {
            let Some(value) = host_value_to_bool(value) else {
                return false;
            };
            frame.push(VmValue::Int(i32::from(value)));
            true
        }
        CodexValueKind::Byte
        | CodexValueKind::Char
        | CodexValueKind::Short
        | CodexValueKind::Int => {
            let Some(value) = host_value_to_int(value) else {
                return false;
            };
            frame.push(VmValue::Int(value));
            true
        }
        CodexValueKind::Long => {
            let Some(value) = host_value_to_long(value) else {
                return false;
            };
            frame.push(VmValue::Long(value));
            true
        }
        CodexValueKind::Float => {
            let CodexHostValue::FloatBits(value) = value else {
                return false;
            };
            frame.push(VmValue::Float(f32::from_bits(value)));
            true
        }
        CodexValueKind::Double => {
            let CodexHostValue::DoubleBits(value) = value else {
                return false;
            };
            frame.push(VmValue::Double(f64::from_bits(value)));
            true
        }
        CodexValueKind::Array if matches!(value, CodexHostValue::FloatArray3(_)) => {
            let CodexHostValue::FloatArray3(values) = value else {
                return false;
            };
            allocate_array_values(
                frame,
                values
                    .into_iter()
                    .map(|value| VmValue::Float(f32::from_bits(value)))
                    .collect(),
            )
        }
        CodexValueKind::Object | CodexValueKind::Array => {
            let Some(value) = host_value_to_vm_reference(value, kind) else {
                return false;
            };
            frame.push(value);
            true
        }
    }
}

pub(crate) fn host_value_to_bool(value: CodexHostValue) -> Option<bool> {
    match value {
        CodexHostValue::Boolean(value) => Some(value),
        CodexHostValue::Int(value) => Some(value != 0),
        _ => None,
    }
}

pub(crate) fn host_value_to_int(value: CodexHostValue) -> Option<i32> {
    match value {
        CodexHostValue::Int(value) => Some(value),
        CodexHostValue::Boolean(value) => Some(i32::from(value)),
        _ => None,
    }
}

pub(crate) fn host_value_to_long(value: CodexHostValue) -> Option<i64> {
    match value {
        CodexHostValue::Long(value) => Some(value),
        CodexHostValue::Int(value) => Some(i64::from(value)),
        _ => None,
    }
}

pub(crate) fn host_value_to_float(value: CodexHostValue) -> Option<f32> {
    match value {
        CodexHostValue::FloatBits(value) => Some(f32::from_bits(value)),
        CodexHostValue::Int(value) => Some(value as f32),
        _ => None,
    }
}

pub(crate) fn host_value_to_double(value: CodexHostValue) -> Option<f64> {
    match value {
        CodexHostValue::DoubleBits(value) => Some(f64::from_bits(value)),
        CodexHostValue::FloatBits(value) => Some(f64::from(f32::from_bits(value))),
        CodexHostValue::Int(value) => Some(f64::from(value)),
        _ => None,
    }
}

pub(crate) fn host_value_to_vm_reference(
    value: CodexHostValue,
    expected_kind: CodexValueKind,
) -> Option<VmValue> {
    match value {
        CodexHostValue::Null if expected_kind == CodexValueKind::Array => Some(VmValue::Unknown),
        CodexHostValue::Null => Some(VmValue::Null),
        CodexHostValue::Object(value) => Some(VmValue::Object(value)),
        CodexHostValue::Array(value) => Some(VmValue::Array(value)),
        CodexHostValue::FloatArray3Handle(value, _) => Some(VmValue::Array(value)),
        _ => None,
    }
}
