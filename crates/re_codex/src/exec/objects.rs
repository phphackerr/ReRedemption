//! Objects, arrays and field access.

use super::*;

#[derive(Debug, Clone, Default)]
pub struct MemberRef {
    pub target_class: String,
    pub target_name: String,
    pub target_descriptor: String,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct VmArray {
    pub(crate) values: Vec<VmValue>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct VmObject {
    pub(crate) fields: BTreeMap<String, VmValue>,
}

pub fn find_field_in_hierarchy<'a>(
    classes: &'a [LoadedClass],
    class_map: &HashMap<String, usize>,
    class_name: &str,
    field_name: &str,
    descriptor: &str,
) -> Option<&'a LoadedClass> {
    let mut current = class_name.to_owned();
    for _ in 0..64 {
        if current.is_empty() {
            break;
        }
        let class = find_class(classes, class_map, &current)?;
        if class
            .class
            .fields
            .iter()
            .any(|field| field.name == field_name && field.descriptor == descriptor)
        {
            return Some(class);
        }
        current = class.class.super_class_name.clone();
    }
    None
}

pub(crate) fn execute_field_access(
    current_class: Option<&JavaClassFile>,
    method: &JavaClassMethod,
    frame: &mut VmFrame,
    pc: usize,
    opcode: u8,
) -> Option<bool> {
    let current_class = current_class?;
    let cp_index = read_u2(&method.code, pc + 1)?;
    let reference =
        resolve_member_reference(current_class, cp_index, JavaConstantPoolTag::Fieldref)?;
    let key = field_key(&reference);
    match opcode {
        0xb2 => {
            let value = frame
                .static_fields
                .get(&key)
                .cloned()
                .or_else(|| default_vm_value_for_descriptor(&reference.target_descriptor))?;
            frame.push(value);
        }
        0xb3 => {
            let value = pop_vm_value_for_descriptor(frame, &reference.target_descriptor)?;
            frame.static_fields.insert(key, value);
        }
        0xb4 => {
            let receiver = pop_field_receiver(frame)?;
            let value = frame
                .objects
                .get(&receiver)
                .and_then(|object| object.fields.get(&key))
                .cloned()
                .or_else(|| default_vm_value_for_descriptor(&reference.target_descriptor))?;
            frame.push(value);
        }
        0xb5 => {
            let value = pop_vm_value_for_descriptor(frame, &reference.target_descriptor)?;
            let receiver = pop_field_receiver(frame)?;
            frame
                .objects
                .entry(receiver)
                .or_default()
                .fields
                .insert(key, value);
        }
        _ => return None,
    }
    frame.pc += 3;
    Some(true)
}

/// Runs the static initializer of the class whose static field the instruction at `pc` is
/// after, and of the classes it extends, the first time any of them is asked for one. That
/// is where scripts get their lists of lines, doors and the like from.
pub(crate) fn initialize_class_of_static(
    current_class: Option<&JavaClassFile>,
    method: &JavaClassMethod,
    frame: &mut VmFrame,
    pc: usize,
    lookup: Option<ClassLookupContext<'_>>,
) {
    let reference = current_class
        .zip(read_u2(&method.code, pc + 1))
        .and_then(|(class, index)| {
            resolve_member_reference(class, index, JavaConstantPoolTag::Fieldref)
        });
    let (Some(reference), Some(lookup)) = (reference, lookup) else {
        return;
    };
    let mut asked = Vec::new();
    let mut name = reference.target_class;
    while let Some(loaded) = find_class(lookup.classes, lookup.class_map, &name) {
        // Not the name of any field, so it can note down that the class has been seen to.
        let done = format!("{name}.<clinit>");
        if frame.static_fields.insert(done, VmValue::Int(1)).is_some() {
            break;
        }
        asked.push(&loaded.class);
        name.clone_from(&loaded.class.super_class_name);
    }
    for class in asked.into_iter().rev() {
        let mut methods = class.methods.iter();
        let Some(initializer) = methods.find(|method| method.class_initializer && method.has_code)
        else {
            continue;
        };
        let result = execute_code_with_native_host_context(
            Some(class),
            initializer,
            InitialState {
                locals: Vec::new(),
                heap: frame.heap.clone(),
                objects: frame.objects.clone(),
                static_fields: frame.static_fields.clone(),
                next_object_id: frame.next_object_id,
                minds_errors: frame.minds_errors,
            },
            None,
            Some(lookup),
            true,
            0,
        );
        if result.exit.leaves_things_as_they_are() {
            frame.heap = result.heap;
            frame.objects = result.objects;
            frame.static_fields = result.static_fields;
            frame.next_object_id = result.next_object_id;
        }
    }
}

pub(crate) fn execute_new_object(
    current_class: Option<&JavaClassFile>,
    method: &JavaClassMethod,
    frame: &mut VmFrame,
    pc: usize,
) -> Option<bool> {
    let current_class = current_class?;
    let cp_index = read_u2(&method.code, pc + 1)?;
    resolve_class_reference(current_class, cp_index)?;
    let object_id = frame.next_object_id;
    frame.next_object_id = frame.next_object_id.checked_add(1)?;
    frame.objects.insert(object_id, VmObject::default());
    frame.push(VmValue::Object(object_id));
    frame.pc += 3;
    Some(true)
}

pub(crate) fn execute_type_check(
    current_class: Option<&JavaClassFile>,
    method: &JavaClassMethod,
    frame: &mut VmFrame,
    pc: usize,
    opcode: u8,
) -> Option<bool> {
    let current_class = current_class?;
    let cp_index = read_u2(&method.code, pc + 1)?;
    resolve_class_reference(current_class, cp_index)?;
    if opcode == 0xc1 {
        let reference = frame.pop_reference()?;
        let matches_type = !matches!(reference, VmValue::Null);
        frame.push(VmValue::Int(i32::from(matches_type)));
    }
    frame.pc += 3;
    Some(true)
}

pub(crate) fn field_key(reference: &MemberRef) -> String {
    format!(
        "{}.{}:{}",
        reference.target_class, reference.target_name, reference.target_descriptor
    )
}

pub(crate) fn pop_field_receiver(frame: &mut VmFrame) -> Option<u32> {
    match frame.pop_reference()? {
        VmValue::Object(value) | VmValue::Array(value) => Some(value),
        VmValue::Null | VmValue::Unknown => Some(0),
        VmValue::Int(_) | VmValue::Long(_) | VmValue::Float(_) | VmValue::Double(_) => None,
    }
}

pub(crate) fn parse_field_slot_kind(descriptor: &str) -> Option<SlotKind> {
    let mut offset = 0;
    let kind = parse_type_kind(descriptor, &mut offset)?;
    (offset == descriptor.len()).then_some(kind)
}

pub(crate) fn vm_float_array3_bits(frame: &VmFrame, array_id: u32) -> Option<[u32; 3]> {
    let values = &frame.heap.get(array_id as usize)?.values;
    if values.len() < 3 {
        return None;
    }
    Some([
        vm_value_to_float_bits(values.first()?.clone())?,
        vm_value_to_float_bits(values.get(1)?.clone())?,
        vm_value_to_float_bits(values.get(2)?.clone())?,
    ])
}

pub(crate) fn new_primitive_array(frame: &mut VmFrame, kind: u8) -> bool {
    let Some(count) = frame.pop_int() else {
        return false;
    };
    if count < 0 {
        return false;
    }
    let default = match kind {
        4 | 5 | 8 | 9 | 10 => VmValue::Int(0),
        6 => VmValue::Float(0.0),
        7 => VmValue::Double(0.0),
        11 => VmValue::Long(0),
        _ => return false,
    };
    allocate_array(frame, count as usize, default)
}

pub(crate) fn new_reference_array(frame: &mut VmFrame) -> bool {
    let Some(count) = frame.pop_int() else {
        return false;
    };
    if count < 0 {
        return false;
    }
    allocate_array(frame, count as usize, VmValue::Null)
}

pub(crate) fn allocate_array(frame: &mut VmFrame, count: usize, default: VmValue) -> bool {
    allocate_array_values(frame, vec![default; count])
}

pub(crate) fn allocate_array_values(frame: &mut VmFrame, values: Vec<VmValue>) -> bool {
    let Ok(id) = u32::try_from(frame.heap.len()) else {
        return false;
    };
    frame.heap.push(VmArray { values });
    frame.push(VmValue::Array(id));
    true
}

pub(crate) fn array_length(frame: &mut VmFrame) -> bool {
    let Some(array_id) = frame.pop_array_id() else {
        return false;
    };
    let Some(array) = frame.heap.get(array_id as usize) else {
        frame.push(VmValue::Int(0));
        return true;
    };
    let Ok(length) = i32::try_from(array.values.len()) else {
        return false;
    };
    frame.push(VmValue::Int(length));
    true
}

pub(crate) fn array_load(frame: &mut VmFrame, opcode: u8) -> bool {
    let Some(index) = frame.pop_int() else {
        return push_default_array_load_value(frame, opcode);
    };
    let Some(array_id) = frame.pop_array_id() else {
        return push_default_array_load_value(frame, opcode);
    };
    if index < 0 {
        return push_default_array_load_value(frame, opcode);
    }
    let value = frame
        .heap
        .get(array_id as usize)
        .and_then(|array| array.values.get(index as usize))
        .cloned()
        .unwrap_or(VmValue::Unknown);
    let value = match opcode {
        0x2e | 0x33 | 0x34 | 0x35 => VmValue::Int(value_to_int(value)),
        0x2f => VmValue::Long(value_to_long(value)),
        0x30 => VmValue::Float(value_to_float(value)),
        0x31 => VmValue::Double(value_to_double(value)),
        0x32 => value_to_reference(value),
        _ => return false,
    };
    frame.push(value);
    true
}

pub(crate) fn push_default_array_load_value(frame: &mut VmFrame, opcode: u8) -> bool {
    let value = match opcode {
        0x2e | 0x33 | 0x34 | 0x35 => VmValue::Int(0),
        0x2f => VmValue::Long(0),
        0x30 => VmValue::Float(0.0),
        0x31 => VmValue::Double(0.0),
        0x32 => VmValue::Unknown,
        _ => return false,
    };
    frame.push(value);
    true
}

pub(crate) fn array_store(frame: &mut VmFrame, opcode: u8) -> bool {
    let value = match opcode {
        0x4f | 0x54 | 0x55 | 0x56 => {
            let Some(value) = frame.pop_int() else {
                return false;
            };
            VmValue::Int(value)
        }
        0x50 => {
            let Some(value) = frame.pop_long() else {
                return false;
            };
            VmValue::Long(value)
        }
        0x51 => {
            let Some(value) = frame.pop_float() else {
                return false;
            };
            VmValue::Float(value)
        }
        0x52 => {
            let Some(value) = frame.pop_double() else {
                return false;
            };
            VmValue::Double(value)
        }
        0x53 => {
            let Some(value) = frame.pop_reference() else {
                return false;
            };
            value
        }
        _ => return false,
    };
    let Some(index) = frame.pop_int() else {
        return false;
    };
    let Some(array_id) = frame.pop_array_id() else {
        return false;
    };
    if index < 0 {
        return false;
    }
    if !ensure_array_index(frame, array_id, index as usize) {
        return false;
    };
    let Some(slot) = frame
        .heap
        .get_mut(array_id as usize)
        .and_then(|array| array.values.get_mut(index as usize))
    else {
        return false;
    };
    *slot = value;
    true
}

pub(crate) fn ensure_array_index(frame: &mut VmFrame, array_id: u32, index: usize) -> bool {
    let Ok(array_index) = usize::try_from(array_id) else {
        return false;
    };
    while frame.heap.len() <= array_index {
        frame.heap.push(VmArray { values: Vec::new() });
    }
    let Some(array) = frame.heap.get_mut(array_index) else {
        return false;
    };
    if array.values.len() <= index {
        array.values.resize(index + 1, VmValue::Unknown);
    }
    true
}

pub(crate) fn read_object_descriptor(descriptor: &str, offset: &mut usize) -> Option<()> {
    let class_start = offset.checked_add(1)?;
    let class_end = descriptor[class_start..].find(';')? + class_start;
    if class_end == class_start {
        return None;
    }
    *offset = class_end + 1;
    Some(())
}

impl<H: CodexHost> CodexScriptRuntime<H> {
    pub fn allocate_object_handle(&mut self) -> u32 {
        let handle = self.next_object_id.max(2);
        self.next_object_id = self.next_object_id.saturating_add(1).max(2);
        self.objects.entry(handle).or_default();
        handle
    }

    pub fn set_object_int_field(
        &mut self,
        object_handle: u32,
        class_name: &str,
        field_name: &str,
        descriptor: &str,
        value: i32,
    ) {
        self.objects
            .entry(object_handle)
            .or_default()
            .fields
            .insert(
                format!("{class_name}.{field_name}:{descriptor}"),
                VmValue::Int(value),
            );
    }
}
