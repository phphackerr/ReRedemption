//! Errors scripts run into, and the places in them that mind those.

use super::*;

/// What stops a script, or sends it to the part of it that catches errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptError {
    /// Something was asked of nothing.
    NullPointer,
    /// An array has no such place.
    ArrayIndex(i32),
    NegativeArraySize,
    DivisionByZero,
    /// Calls went too deep.
    StackOverflow,
}

/// Object field holding an error's message, as a host string handle.
pub(crate) const ERROR_MESSAGE_FIELD: &str = "java/lang/Throwable.message";

impl ScriptError {
    /// Whether a part of a script that catches `class` catches this.
    fn is_a(self, class: &str) -> bool {
        let own: &[&str] = match self {
            Self::NullPointer => &["NullPointerException"],
            Self::ArrayIndex(_) => &[
                "ArrayIndexOutOfBoundsException",
                "IndexOutOfBoundsException",
            ],
            Self::NegativeArraySize => &["NegativeArraySizeException"],
            Self::DivisionByZero => &["ArithmeticException"],
            Self::StackOverflow => &["StackOverflowError", "VirtualMachineError", "Error"],
        };
        let is_error = matches!(self, Self::StackOverflow);
        class.strip_prefix("java/lang/").is_some_and(|class| {
            own.contains(&class)
                || class == "Throwable"
                || (!is_error && matches!(class, "Exception" | "RuntimeException"))
        })
    }

    fn message(self) -> Option<String> {
        match self {
            Self::ArrayIndex(index) => Some(index.to_string()),
            Self::DivisionByZero => Some("/ by zero".to_owned()),
            Self::NullPointer | Self::NegativeArraySize | Self::StackOverflow => None,
        }
    }
}

/// The error the instruction at `pc` is about to run into with what lies on the stack.
pub(crate) fn error_ahead(
    class: Option<&JavaClassFile>,
    method: &JavaClassMethod,
    frame: &VmFrame,
    pc: usize,
    opcode: u8,
) -> Option<ScriptError> {
    let under = |depth: usize| {
        let place = frame.stack.len().checked_sub(depth + 1)?;
        frame.stack.get(place)
    };
    let missing = |depth: usize| {
        matches!(under(depth), Some(VmValue::Null)).then_some(ScriptError::NullPointer)
    };
    let beyond = |array: usize, index: usize| {
        let (Some(&VmValue::Array(id)), Some(&VmValue::Int(at))) = (under(array), under(index))
        else {
            return missing(array);
        };
        let length = frame.heap.get(id as usize)?.values.len();
        let within = usize::try_from(at).is_ok_and(|at| at < length);
        (!within).then_some(ScriptError::ArrayIndex(at))
    };
    match opcode {
        0x2e..=0x35 => beyond(1, 0),
        0x4f..=0x56 => beyond(2, 1),
        0x6c | 0x70 if under(0) == Some(&VmValue::Int(0)) => Some(ScriptError::DivisionByZero),
        0x6d | 0x71 if under(0) == Some(&VmValue::Long(0)) => Some(ScriptError::DivisionByZero),
        0xb4 | 0xbe => missing(0),
        0xb5 => missing(1),
        0xb6 | 0xb7 | 0xb9 => {
            let expected = if opcode == 0xb9 {
                JavaConstantPoolTag::InterfaceMethodref
            } else {
                JavaConstantPoolTag::Methodref
            };
            let index = read_u2(&method.code, pc + 1)?;
            let called = resolve_member_reference(class?, index, expected)?;
            missing(parse_parameter_kinds(&called.target_descriptor).len())
        }
        0xbc | 0xbd => matches!(under(0), Some(VmValue::Int(count)) if *count < 0)
            .then_some(ScriptError::NegativeArraySize),
        _ => None,
    }
}

/// Where a method goes on after an error at `pc`, if it catches it.
pub(crate) fn catching_part(
    class: Option<&JavaClassFile>,
    method: &JavaClassMethod,
    pc: usize,
    error: ScriptError,
) -> Option<usize> {
    let part = method.exception_table.iter().find(|part| {
        (usize::from(part.start)..usize::from(part.end)).contains(&pc)
            && (part.catches == 0
                || class
                    .and_then(|class| class_name_at(class, part.catches))
                    .is_some_and(|name| error.is_a(&name)))
    })?;
    Some(usize::from(part.handler))
}

/// Leaves the error itself as all there is on the stack, for the part that catches it.
pub(crate) fn hand_over_error(
    context: Option<&mut NativeHostContext<'_, '_>>,
    frame: &mut VmFrame,
    error: ScriptError,
) {
    let message = error.message();
    let message = match (message, context) {
        (None, _) => VmValue::Null,
        (Some(message), Some(context)) => context
            .host
            .intern_string(message)
            .map_or(VmValue::Unknown, VmValue::Object),
        (Some(_), None) => VmValue::Unknown,
    };
    let id = frame.next_object_id;
    frame.next_object_id = id.saturating_add(1);
    let fields = [(ERROR_MESSAGE_FIELD.to_owned(), message)].into();
    frame.objects.insert(id, VmObject { fields });
    frame.stack.clear();
    frame.push(VmValue::Object(id));
}
