//! Inline emulation of the Java runtime classes scripts use.

use super::*;

pub(crate) fn execute_java_runtime_invoke(
    context: Option<&mut NativeHostContext<'_, '_>>,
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
        if opcode != 0xb8 || !execute_java_math_invoke(context, &reference, frame) {
            return None;
        }
    } else if reference.target_class == "java/lang/StringBuffer" {
        if !execute_string_buffer_invoke(&reference, frame) {
            return Some(false);
        }
    } else if reference.target_name == "getMessage"
        && reference.target_descriptor == "()Ljava/lang/String;"
    {
        let VmValue::Object(error) = frame.pop_reference()? else {
            return Some(false);
        };
        let fields = frame.objects.get(&error).map(|error| &error.fields);
        let message = fields.and_then(|fields| fields.get(ERROR_MESSAGE_FIELD));
        frame.push(message.cloned().unwrap_or(VmValue::Null));
    } else if is_java_to_string_helper(&reference) {
        pop_java_invoke_locals(frame, &reference.target_descriptor, true)?;
        frame.push(VmValue::Unknown);
    } else {
        return None;
    }

    frame.pc += invoke_instruction_len(opcode)?;
    Some(true)
}

pub(crate) fn execute_java_math_invoke(
    context: Option<&mut NativeHostContext<'_, '_>>,
    reference: &MemberRef,
    frame: &mut VmFrame,
) -> bool {
    match (
        reference.target_name.as_str(),
        reference.target_descriptor.as_str(),
    ) {
        ("random", "()D") => {
            let drawn = context.map_or(0.5, |context| context.host.next_script_random());
            frame.push(VmValue::Double(drawn));
        }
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

/// Object field holding a StringBuffer's text, as a host string handle.
const STRING_BUFFER_TEXT_FIELD: &str = "java/lang/StringBuffer.text";

/// String building with real text. A script's `name + "_L"` compiles to StringBuffer calls;
/// the buffer keeps its text as a host string, so the result reaches natives as a string
/// they can read. A part whose text is not known leaves the result unknown.
pub(crate) fn execute_string_buffer_with_host(
    host: &mut dyn CodexHost,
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
    let name = reference.target_name.as_str();
    let descriptor = reference.target_descriptor.as_str();
    let supported = match reference.target_class.as_str() {
        "java/lang/StringBuffer" => match name {
            "<init>" => matches!(descriptor, "()V" | "(Ljava/lang/String;)V"),
            "append" => descriptor.ends_with(")Ljava/lang/StringBuffer;"),
            "toString" => descriptor == "()Ljava/lang/String;",
            _ => false,
        },
        "java/lang/String" if name == "equalsIgnoreCase" => {
            opcode == 0xb6 && descriptor == "(Ljava/lang/String;)Z"
        }
        "java/lang/String" => {
            opcode == 0xb8 && name == "valueOf" && descriptor.ends_with(")Ljava/lang/String;")
        }
        "java/lang/Float" | "java/lang/Double" | "java/lang/Integer" => {
            opcode == 0xb8 && is_java_to_string_helper(&reference)
        }
        _ => false,
    };
    if !supported {
        return None;
    }

    let kinds = parse_parameter_kinds(descriptor);
    let mut args = Vec::with_capacity(kinds.len());
    for kind in kinds.iter().rev() {
        args.push(pop_vm_value_for_slot_kind(frame, kind)?);
    }
    args.reverse();
    let receiver = if opcode == 0xb8 {
        None
    } else {
        Some(frame.pop_reference()?)
    };
    let parameter_type = descriptor.as_bytes().get(1).copied();
    let argument_text = args
        .first()
        .and_then(|value| vm_value_text(&*host, value, parameter_type));

    match name {
        "<init>" => {
            let text = if args.is_empty() {
                Some(String::new())
            } else {
                argument_text
            };
            set_string_buffer_text(host, frame, receiver.as_ref(), text);
        }
        "append" => {
            let text = string_buffer_text(&*host, frame, receiver.as_ref())
                .zip(argument_text)
                .map(|(text, appended)| text + &appended);
            set_string_buffer_text(host, frame, receiver.as_ref(), text);
            frame.push(receiver.unwrap_or(VmValue::Unknown));
        }
        "toString" if receiver.is_some() => {
            let text = string_buffer_text(&*host, frame, receiver.as_ref());
            frame.push(host_string_value(host, text));
        }
        "equalsIgnoreCase" => {
            // Nothing equals no text at all.
            let own = receiver.and_then(|value| match value {
                VmValue::Object(handle) => host.string_text(handle),
                _ => None,
            });
            let other = match args.first() {
                Some(VmValue::Object(handle)) => host.string_text(*handle),
                _ => None,
            };
            let equal = own.zip(other).is_some_and(|(own, other)| {
                own == other || own.to_lowercase() == other.to_lowercase()
            });
            frame.push(VmValue::Int(i32::from(equal)));
        }
        _ => {
            // String.valueOf and the like
            frame.push(host_string_value(host, argument_text));
        }
    }
    frame.pc += invoke_instruction_len(opcode)?;
    Some(true)
}

fn host_string_value(host: &mut dyn CodexHost, text: Option<String>) -> VmValue {
    text.and_then(|text| host.intern_string(text))
        .map_or(VmValue::Unknown, VmValue::Object)
}

fn string_buffer_text(
    host: &dyn CodexHost,
    frame: &VmFrame,
    receiver: Option<&VmValue>,
) -> Option<String> {
    let Some(VmValue::Object(object_id)) = receiver else {
        return None;
    };
    match frame
        .objects
        .get(object_id)?
        .fields
        .get(STRING_BUFFER_TEXT_FIELD)?
    {
        VmValue::Object(handle) => host.string_text(*handle),
        _ => None,
    }
}

fn set_string_buffer_text(
    host: &mut dyn CodexHost,
    frame: &mut VmFrame,
    receiver: Option<&VmValue>,
    text: Option<String>,
) {
    let Some(VmValue::Object(object_id)) = receiver else {
        return;
    };
    let handle = text.and_then(|text| host.intern_string(text));
    let Some(object) = frame.objects.get_mut(object_id) else {
        return;
    };
    match handle {
        Some(handle) => {
            object
                .fields
                .insert(STRING_BUFFER_TEXT_FIELD.to_owned(), VmValue::Object(handle));
        }
        None => {
            object.fields.remove(STRING_BUFFER_TEXT_FIELD);
        }
    }
}

/// The text Java gives `value` when it is appended to a string. `parameter_type` is the
/// descriptor letter of the parameter it was passed as.
fn vm_value_text(
    host: &dyn CodexHost,
    value: &VmValue,
    parameter_type: Option<u8>,
) -> Option<String> {
    match (value, parameter_type) {
        (VmValue::Null, _) => Some("null".to_owned()),
        (VmValue::Int(value), Some(b'Z')) => Some((*value != 0).to_string()),
        (VmValue::Int(value), Some(b'C')) => {
            char::from_u32(u32::from(*value as u16)).map(String::from)
        }
        (VmValue::Int(value), _) => Some(value.to_string()),
        (VmValue::Long(value), _) => Some(value.to_string()),
        (VmValue::Float(value), _) => {
            Some(java_decimal_text(f64::from(*value), &format!("{value:e}")))
        }
        (VmValue::Double(value), _) => Some(java_decimal_text(*value, &format!("{value:e}"))),
        (VmValue::Object(handle), _) => host.string_text(*handle),
        (VmValue::Array(_) | VmValue::Unknown, _) => None,
    }
}

/// Decimal text the way Java writes it: there is always a digit after the point ("2.0"), and
/// very large and very small numbers get an exponent ("1.5E10"). `shortest` is the number in
/// as few digits as tell it from its neighbours, with an exponent ("1.5e10").
pub(crate) fn java_decimal_text(value: f64, shortest: &str) -> String {
    if !value.is_finite() {
        let sign = if value < 0.0 { "-" } else { "" };
        return if value.is_nan() {
            "NaN".to_owned()
        } else {
            format!("{sign}Infinity")
        };
    }
    let (digits, exponent) = shortest.split_once('e').unwrap_or((shortest, "0"));
    let with_point = |text: &str| match text.contains('.') {
        true => text.to_owned(),
        false => format!("{text}.0"),
    };
    if value != 0.0 && !(1.0e-3..1.0e7).contains(&value.abs()) {
        return format!("{}E{exponent}", with_point(digits));
    }
    let (sign, digits) = digits.strip_prefix('-').map_or(("", digits), |d| ("-", d));
    let mut plain = digits.replace('.', "");
    let point = 1 + exponent.parse::<i32>().unwrap_or_default();
    if point <= 0 {
        plain = format!("0.{}{plain}", "0".repeat(point.unsigned_abs() as usize));
    } else {
        let point = point as usize;
        while plain.len() < point {
            plain.push('0');
        }
        if plain.len() > point {
            plain.insert(point, '.');
        }
    }
    format!("{sign}{}", with_point(&plain))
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
    if inline_depth >= MAX_STRUCTURAL_INLINE_DEPTH {
        if !frame.minds_errors {
            return None;
        }
        frame.thrown = Some(ScriptError::StackOverflow);
        return Some(true);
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
            minds_errors: frame.minds_errors,
        },
        native_host_context.as_deref_mut(),
        class_lookup_context,
        true,
        inline_depth.saturating_add(1),
    );
    let mut thrown = None;
    match result.exit {
        ExecutionExit::Threw(error) => thrown = Some(error),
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
    if thrown.is_some() {
        // It comes up here too, at this very call.
        frame.thrown = thrown;
        return Some(true);
    }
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
