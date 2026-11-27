use re_assets::DataError;
use re_assets::{AssetClass, AssetDirectoryEntry, AssetProvider};
use re_core::normalize_asset_path;
use re_formats::{JavaClassFile, parse_java_classfile};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodexVmFrameScan {
    pub ready: bool,
    pub game_classes_only: bool,
    pub class_count: usize,
    pub method_count: usize,
    pub field_count: usize,
    pub parsed_method_descriptor_count: usize,
    pub failed_method_descriptor_count: usize,
    pub parsed_field_descriptor_count: usize,
    pub failed_field_descriptor_count: usize,
    pub code_method_count: usize,
    pub native_method_count: usize,
    pub abstract_method_count: usize,
    pub static_method_count: usize,
    pub instance_method_count: usize,
    pub constructor_count: usize,
    pub class_initializer_count: usize,
    pub void_return_method_count: usize,
    pub non_void_return_method_count: usize,
    pub object_return_method_count: usize,
    pub array_return_method_count: usize,
    pub zero_parameter_method_count: usize,
    pub total_parameter_slots: u32,
    pub total_local_argument_slots: u32,
    pub total_return_slots: u32,
    pub max_parameter_slots: u32,
    pub max_local_argument_slots: u32,
    pub max_return_slots: u32,
    pub max_method_parameter_count: usize,
    pub max_code_stack_slots: u16,
    pub max_code_local_slots: u16,
    pub code_frame_ok_count: usize,
    pub code_frame_local_underflow_count: usize,
    pub fly_entered_locals: u32,
    pub camera_set_shot_args: u32,
    pub descriptor_sample_ok: bool,
    pub sample_ok: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValueKind {
    Void,
    Boolean,
    Byte,
    Char,
    Short,
    Int,
    Long,
    Float,
    Double,
    Object,
    Array,
}

impl Default for ValueKind {
    fn default() -> Self {
        Self::Void
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct TypeInfo {
    kind: ValueKind,
    slot_count: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct MethodDescriptorInfo {
    parameters: Vec<TypeInfo>,
    return_type: TypeInfo,
    parameter_slot_count: u32,
    return_slot_count: u32,
    parsed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct FieldDescriptorInfo {
    slot_count: u32,
    parsed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct MethodFrameInfo {
    class_name: String,
    method_name: String,
    descriptor: String,
    static_method: bool,
    native_method: bool,
    abstract_method: bool,
    constructor: bool,
    class_initializer: bool,
    has_code: bool,
    max_stack: u16,
    max_locals: u16,
    parameter_count: usize,
    parameter_slot_count: u32,
    local_argument_slot_count: u32,
    return_slot_count: u32,
    descriptor_ok: bool,
    frame_ok: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct FieldFrameInfo;

#[derive(Debug, Clone)]
struct LoadedClass {
    class: JavaClassFile,
}

pub fn scan_codex_vm_frame(provider: &AssetProvider) -> Result<CodexVmFrameScan, DataError> {
    let classes = load_game_codex_classes(provider)?;
    let mut scan = CodexVmFrameScan {
        game_classes_only: true,
        ..Default::default()
    };
    let mut methods = Vec::new();
    let mut fields = Vec::new();

    for loaded in &classes {
        scan.class_count += 1;

        for field in &loaded.class.fields {
            let descriptor = parse_field_descriptor(&field.descriptor);
            if descriptor.parsed {
                scan.parsed_field_descriptor_count += 1;
            } else {
                scan.failed_field_descriptor_count += 1;
            }
            scan.field_count += 1;
            fields.push(FieldFrameInfo);
        }

        for method in &loaded.class.methods {
            let descriptor = parse_method_descriptor(&method.descriptor);
            let descriptor_ok = descriptor.parsed;
            let parameter_count = descriptor.parameters.len();
            let parameter_slot_count = descriptor.parameter_slot_count;
            let local_argument_slot_count =
                parameter_slot_count + if method.static_method { 0 } else { 1 };
            let return_slot_count = descriptor.return_slot_count;
            let frame_ok = descriptor_ok
                && (!method.has_code || u32::from(method.max_locals) >= local_argument_slot_count);

            let frame = MethodFrameInfo {
                class_name: loaded.class.class_name.clone(),
                method_name: method.name.clone(),
                descriptor: method.descriptor.clone(),
                static_method: method.static_method,
                native_method: method.native_method,
                abstract_method: method.abstract_method,
                constructor: method.constructor,
                class_initializer: method.class_initializer,
                has_code: method.has_code,
                max_stack: method.max_stack,
                max_locals: method.max_locals,
                parameter_count,
                parameter_slot_count,
                local_argument_slot_count,
                return_slot_count,
                descriptor_ok,
                frame_ok,
            };

            if descriptor.return_type.kind == ValueKind::Object {
                scan.object_return_method_count += 1;
            } else if descriptor.return_type.kind == ValueKind::Array {
                scan.array_return_method_count += 1;
            }
            update_method_counters(&frame, &mut scan);
            methods.push(frame);
        }
    }

    let descriptor_sample = parse_method_descriptor("(ILjava/lang/String;[F)J");
    scan.descriptor_sample_ok = descriptor_sample.parsed
        && descriptor_sample.parameter_slot_count == 3
        && descriptor_sample.return_slot_count == 2
        && descriptor_sample.parameters.len() == 3;

    let fly_entered = methods.iter().find(|method| {
        method.class_name == "FlyRegion"
            && method.method_name == "entered"
            && method.descriptor == "(III)V"
    });
    let camera_set_shot = methods.iter().find(|method| {
        method.class_name == "CodexCamera"
            && method.method_name == "SetShot"
            && method.descriptor == "(IIIIIF)V"
    });
    scan.fly_entered_locals = fly_entered.map_or(0, |method| method.local_argument_slot_count);
    scan.camera_set_shot_args = camera_set_shot.map_or(0, |method| method.parameter_slot_count);
    scan.sample_ok = scan.descriptor_sample_ok
        && fly_entered.is_some_and(|method| {
            method.has_code
                && !method.static_method
                && method.parameter_count == 3
                && method.parameter_slot_count == 3
                && method.local_argument_slot_count == 4
                && method.return_slot_count == 0
                && method.frame_ok
        })
        && camera_set_shot.is_some_and(|method| {
            method.native_method
                && method.static_method
                && method.parameter_count == 6
                && method.parameter_slot_count == 6
                && method.local_argument_slot_count == 6
                && method.return_slot_count == 0
        });

    scan.ready = scan.class_count > 0
        && scan.method_count == methods.len()
        && scan.field_count == fields.len()
        && scan.failed_method_descriptor_count == 0
        && scan.failed_field_descriptor_count == 0
        && scan.code_frame_local_underflow_count == 0;
    Ok(scan)
}

fn load_game_codex_classes(provider: &AssetProvider) -> Result<Vec<LoadedClass>, DataError> {
    let mut classes = Vec::new();
    for entry in enumerate_asset_tree(provider, "") {
        if entry.directory
            || !entry.relative_path.to_ascii_lowercase().ends_with(".class")
            || !is_game_codex_class_path(&entry.relative_path)
        {
            continue;
        }
        let blob = provider.open(&entry.relative_path, AssetClass::Misc)?;
        classes.push(LoadedClass {
            class: parse_java_classfile(&entry.relative_path, &blob.bytes)?,
        });
    }
    Ok(classes)
}

fn update_method_counters(method: &MethodFrameInfo, scan: &mut CodexVmFrameScan) {
    scan.method_count += 1;
    if method.descriptor_ok {
        scan.parsed_method_descriptor_count += 1;
    } else {
        scan.failed_method_descriptor_count += 1;
    }
    if method.has_code {
        scan.code_method_count += 1;
        scan.max_code_stack_slots = scan.max_code_stack_slots.max(method.max_stack);
        scan.max_code_local_slots = scan.max_code_local_slots.max(method.max_locals);
        if method.frame_ok {
            scan.code_frame_ok_count += 1;
        } else {
            scan.code_frame_local_underflow_count += 1;
        }
    }
    if method.native_method {
        scan.native_method_count += 1;
    }
    if method.abstract_method {
        scan.abstract_method_count += 1;
    }
    if method.static_method {
        scan.static_method_count += 1;
    } else {
        scan.instance_method_count += 1;
    }
    if method.constructor {
        scan.constructor_count += 1;
    }
    if method.class_initializer {
        scan.class_initializer_count += 1;
    }
    if method.return_slot_count == 0 {
        scan.void_return_method_count += 1;
    } else {
        scan.non_void_return_method_count += 1;
    }
    if method.parameter_count == 0 {
        scan.zero_parameter_method_count += 1;
    }
    scan.total_parameter_slots += method.parameter_slot_count;
    scan.total_local_argument_slots += method.local_argument_slot_count;
    scan.total_return_slots += method.return_slot_count;
    scan.max_parameter_slots = scan.max_parameter_slots.max(method.parameter_slot_count);
    scan.max_local_argument_slots = scan
        .max_local_argument_slots
        .max(method.local_argument_slot_count);
    scan.max_return_slots = scan.max_return_slots.max(method.return_slot_count);
    scan.max_method_parameter_count = scan.max_method_parameter_count.max(method.parameter_count);
}

fn parse_method_descriptor(descriptor: &str) -> MethodDescriptorInfo {
    let mut info = MethodDescriptorInfo::default();
    let bytes = descriptor.as_bytes();
    if bytes.first() != Some(&b'(') {
        return info;
    }

    let mut offset = 1usize;
    while offset < bytes.len() && bytes[offset] != b')' {
        let Some(parameter) = parse_type_descriptor(descriptor, &mut offset, false) else {
            return info;
        };
        info.parameter_slot_count += parameter.slot_count;
        info.parameters.push(parameter);
    }
    if offset >= bytes.len() || bytes[offset] != b')' {
        return info;
    }
    offset += 1;
    let Some(return_type) = parse_type_descriptor(descriptor, &mut offset, true) else {
        return info;
    };
    if offset != bytes.len() {
        return info;
    }

    info.return_slot_count = return_type.slot_count;
    info.return_type = return_type;
    info.parsed = true;
    info
}

fn parse_field_descriptor(descriptor: &str) -> FieldDescriptorInfo {
    let mut offset = 0usize;
    let Some(type_info) = parse_type_descriptor(descriptor, &mut offset, false) else {
        return FieldDescriptorInfo::default();
    };
    if offset != descriptor.len() {
        return FieldDescriptorInfo::default();
    }
    FieldDescriptorInfo {
        slot_count: type_info.slot_count,
        parsed: true,
    }
}

fn parse_type_descriptor(
    descriptor: &str,
    offset: &mut usize,
    allow_void: bool,
) -> Option<TypeInfo> {
    let bytes = descriptor.as_bytes();
    if *offset >= bytes.len() {
        return None;
    }

    let mut dimensions = 0usize;
    while *offset < bytes.len() && bytes[*offset] == b'[' {
        dimensions += 1;
        *offset += 1;
    }
    if *offset >= bytes.len() {
        return None;
    }

    let ch = bytes[*offset] as char;
    if dimensions > 0 {
        if ch == 'V' {
            return None;
        }
        if ch == 'L' {
            read_object_descriptor(descriptor, offset)?;
        } else if matches!(ch, 'Z' | 'B' | 'C' | 'S' | 'I' | 'J' | 'F' | 'D') {
            *offset += 1;
        } else {
            return None;
        }
        return Some(TypeInfo {
            kind: ValueKind::Array,
            slot_count: 1,
        });
    }

    match ch {
        'V' if allow_void => {
            *offset += 1;
            Some(TypeInfo {
                kind: ValueKind::Void,
                slot_count: 0,
            })
        }
        'Z' => primitive(offset, ValueKind::Boolean),
        'B' => primitive(offset, ValueKind::Byte),
        'C' => primitive(offset, ValueKind::Char),
        'S' => primitive(offset, ValueKind::Short),
        'I' => primitive(offset, ValueKind::Int),
        'J' => primitive_slots(offset, ValueKind::Long, 2),
        'F' => primitive(offset, ValueKind::Float),
        'D' => primitive_slots(offset, ValueKind::Double, 2),
        'L' => {
            read_object_descriptor(descriptor, offset)?;
            Some(TypeInfo {
                kind: ValueKind::Object,
                slot_count: 1,
            })
        }
        _ => None,
    }
}

fn primitive(offset: &mut usize, kind: ValueKind) -> Option<TypeInfo> {
    primitive_slots(offset, kind, 1)
}

fn primitive_slots(offset: &mut usize, kind: ValueKind, slot_count: u32) -> Option<TypeInfo> {
    *offset += 1;
    Some(TypeInfo { kind, slot_count })
}

fn read_object_descriptor(descriptor: &str, offset: &mut usize) -> Option<()> {
    let class_start = offset.checked_add(1)?;
    let class_end = descriptor[class_start..].find(';')? + class_start;
    if class_end == class_start {
        return None;
    }
    *offset = class_end + 1;
    Some(())
}

fn enumerate_asset_tree(provider: &AssetProvider, directory: &str) -> Vec<AssetDirectoryEntry> {
    let mut out = Vec::new();
    let mut stack = vec![directory.to_owned()];
    while let Some(dir) = stack.pop() {
        for entry in provider.enumerate(&dir) {
            if entry.directory {
                stack.push(entry.relative_path.clone());
            }
            out.push(entry);
        }
    }
    out.sort_by(|left, right| {
        normalize_asset_path(&left.relative_path).cmp(&normalize_asset_path(&right.relative_path))
    });
    out
}

fn is_game_codex_class_path(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".class") && !path.contains('\\') && !path.contains('/')
}
