use re_assets::DataError;
use re_assets::{AssetClass, AssetDirectoryEntry, AssetProvider};
use re_core::normalize_asset_path;
use re_formats::{
    JavaClassField, JavaClassFile, JavaClassMethod, JavaConstantPoolEntry, JavaConstantPoolTag,
    java_class_name_at, java_constant_utf8_at, parse_java_classfile,
};
use std::collections::HashMap;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodexBytecodeScan {
    pub ready: bool,
    pub game_classes_only: bool,
    pub class_count: usize,
    pub method_count: usize,
    pub decoded_method_count: usize,
    pub failed_method_count: usize,
    pub instruction_count: usize,
    pub unique_opcode_count: usize,
    pub code_bytes: u32,
    pub branch_instruction_count: usize,
    pub invoke_instruction_count: usize,
    pub field_instruction_count: usize,
    pub new_instruction_count: usize,
    pub wide_instruction_count: usize,
    pub table_switch_count: usize,
    pub lookup_switch_count: usize,
    pub fly_entered_instructions: usize,
    pub sample_ok: bool,
    pub reference_ready: bool,
    pub reference_class_count: usize,
    pub reference_method_count: usize,
    pub reference_scanned_method_count: usize,
    pub reference_failed_method_count: usize,
    pub reference_count: usize,
    pub reference_invalid_constant_count: usize,
    pub class_reference_count: usize,
    pub string_reference_count: usize,
    pub constant_reference_count: usize,
    pub field_reference_count: usize,
    pub method_reference_count: usize,
    pub interface_method_reference_count: usize,
    pub invoke_dynamic_reference_count: usize,
    pub resolved_target_class_count: usize,
    pub unresolved_target_class_count: usize,
    pub resolved_target_member_count: usize,
    pub unresolved_target_member_count: usize,
    pub game_target_class_reference_count: usize,
    pub java_runtime_target_class_reference_count: usize,
    pub native_method_reference_count: usize,
    pub game_native_method_reference_count: usize,
    pub quest_load_reference_count: usize,
    pub camera_set_shot_reference_count: usize,
    pub reference_sample_ok: bool,
}

#[derive(Debug, Clone)]
struct LoadedClass {
    class: JavaClassFile,
    game_class: bool,
    java_runtime_class: bool,
}

#[derive(Debug, Clone, Default)]
struct BytecodeCatalog {
    ready: bool,
    game_classes_only: bool,
    methods: Vec<BytecodeMethodInfo>,
    class_count: usize,
    method_count: usize,
    decoded_method_count: usize,
    failed_method_count: usize,
    instruction_count: usize,
    unique_opcode_count: usize,
    code_bytes: u32,
    branch_instruction_count: usize,
    invoke_instruction_count: usize,
    field_instruction_count: usize,
    new_instruction_count: usize,
    wide_instruction_count: usize,
    table_switch_count: usize,
    lookup_switch_count: usize,
}

#[derive(Debug, Clone, Default)]
struct BytecodeMethodInfo {
    class_name: String,
    method_name: String,
    descriptor: String,
    code_size: u32,
    instruction_count: usize,
    decoded: bool,
    failed_offset: u32,
    failed_opcode: u8,
    failure_reason: String,
}

#[derive(Debug, Clone)]
struct DecodeAggregate {
    opcode_counts: [usize; 256],
    instruction_count: usize,
    branch_instruction_count: usize,
    invoke_instruction_count: usize,
    field_instruction_count: usize,
    new_instruction_count: usize,
    wide_instruction_count: usize,
    table_switch_count: usize,
    lookup_switch_count: usize,
}

impl Default for DecodeAggregate {
    fn default() -> Self {
        Self {
            opcode_counts: [0; 256],
            instruction_count: 0,
            branch_instruction_count: 0,
            invoke_instruction_count: 0,
            field_instruction_count: 0,
            new_instruction_count: 0,
            wide_instruction_count: 0,
            table_switch_count: 0,
            lookup_switch_count: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReferenceKind {
    Class,
    String,
    Field,
    Method,
    InterfaceMethod,
    InvokeDynamic,
    Constant,
}

impl Default for ReferenceKind {
    fn default() -> Self {
        Self::Constant
    }
}

#[derive(Debug, Clone, Default)]
struct ReferenceInfo {
    kind: ReferenceKind,
    target_class: String,
    target_name: String,
    target_descriptor: String,
    literal_string: String,
    resolved_constant: bool,
    resolved_target_class: bool,
    resolved_target_member: bool,
    target_game_class: bool,
    target_java_runtime_class: bool,
    target_native_method: bool,
}

#[derive(Debug, Clone, Default)]
struct ReferenceCatalog {
    ready: bool,
    references: Vec<ReferenceInfo>,
    class_count: usize,
    method_count: usize,
    scanned_method_count: usize,
    failed_method_count: usize,
    reference_count: usize,
    invalid_constant_reference_count: usize,
    class_reference_count: usize,
    string_reference_count: usize,
    constant_reference_count: usize,
    field_reference_count: usize,
    method_reference_count: usize,
    interface_method_reference_count: usize,
    invoke_dynamic_reference_count: usize,
    resolved_target_class_count: usize,
    unresolved_target_class_count: usize,
    resolved_target_member_count: usize,
    unresolved_target_member_count: usize,
    game_target_class_reference_count: usize,
    java_runtime_target_class_reference_count: usize,
    native_method_reference_count: usize,
    game_native_method_reference_count: usize,
}

pub fn scan_codex_bytecode(provider: &AssetProvider) -> Result<CodexBytecodeScan, DataError> {
    let classes = load_codex_classes(provider)?;
    let bytecode = build_bytecode_catalog(&classes, true);
    let references = build_reference_catalog(&classes, &bytecode, true);

    let fly_entered_instructions = bytecode
        .methods
        .iter()
        .find(|method| {
            method.class_name == "FlyRegion"
                && method.method_name == "entered"
                && method.descriptor == "(III)V"
        })
        .map_or(0, |method| method.instruction_count);

    let sample_ok = bytecode.methods.iter().any(|method| {
        method.class_name == "FlyRegion"
            && method.method_name == "entered"
            && method.descriptor == "(III)V"
            && method.decoded
            && method.code_size == 41
            && method.instruction_count == 21
    });

    let quest_load_reference_count = references
        .references
        .iter()
        .filter(|reference| {
            reference.target_class == "CodexQuest" && reference.target_name == "Load"
        })
        .count();
    let camera_set_shot_reference_count = references
        .references
        .iter()
        .filter(|reference| {
            reference.target_class == "CodexCamera" && reference.target_name == "SetShot"
        })
        .count();
    let reference_sample_ok = quest_load_reference_count > 0
        && camera_set_shot_reference_count > 0
        && references.game_native_method_reference_count > 0
        && references.string_reference_count > 0;

    Ok(CodexBytecodeScan {
        ready: bytecode.ready,
        game_classes_only: bytecode.game_classes_only,
        class_count: bytecode.class_count,
        method_count: bytecode.method_count,
        decoded_method_count: bytecode.decoded_method_count,
        failed_method_count: bytecode.failed_method_count,
        instruction_count: bytecode.instruction_count,
        unique_opcode_count: bytecode.unique_opcode_count,
        code_bytes: bytecode.code_bytes,
        branch_instruction_count: bytecode.branch_instruction_count,
        invoke_instruction_count: bytecode.invoke_instruction_count,
        field_instruction_count: bytecode.field_instruction_count,
        new_instruction_count: bytecode.new_instruction_count,
        wide_instruction_count: bytecode.wide_instruction_count,
        table_switch_count: bytecode.table_switch_count,
        lookup_switch_count: bytecode.lookup_switch_count,
        fly_entered_instructions,
        sample_ok,
        reference_ready: references.ready,
        reference_class_count: references.class_count,
        reference_method_count: references.method_count,
        reference_scanned_method_count: references.scanned_method_count,
        reference_failed_method_count: references.failed_method_count,
        reference_count: references.reference_count,
        reference_invalid_constant_count: references.invalid_constant_reference_count,
        class_reference_count: references.class_reference_count,
        string_reference_count: references.string_reference_count,
        constant_reference_count: references.constant_reference_count,
        field_reference_count: references.field_reference_count,
        method_reference_count: references.method_reference_count,
        interface_method_reference_count: references.interface_method_reference_count,
        invoke_dynamic_reference_count: references.invoke_dynamic_reference_count,
        resolved_target_class_count: references.resolved_target_class_count,
        unresolved_target_class_count: references.unresolved_target_class_count,
        resolved_target_member_count: references.resolved_target_member_count,
        unresolved_target_member_count: references.unresolved_target_member_count,
        game_target_class_reference_count: references.game_target_class_reference_count,
        java_runtime_target_class_reference_count: references
            .java_runtime_target_class_reference_count,
        native_method_reference_count: references.native_method_reference_count,
        game_native_method_reference_count: references.game_native_method_reference_count,
        quest_load_reference_count,
        camera_set_shot_reference_count,
        reference_sample_ok,
    })
}

fn load_codex_classes(provider: &AssetProvider) -> Result<Vec<LoadedClass>, DataError> {
    let mut classes = Vec::new();
    for entry in enumerate_asset_tree(provider, "") {
        if entry.directory || !entry.relative_path.to_ascii_lowercase().ends_with(".class") {
            continue;
        }
        let blob = provider.open(&entry.relative_path, AssetClass::Misc)?;
        let class = parse_java_classfile(&entry.relative_path, &blob.bytes)?;
        classes.push(LoadedClass {
            game_class: is_game_codex_class_path(&entry.relative_path),
            java_runtime_class: is_java_runtime_class_path(&entry.relative_path),
            class,
        });
    }
    Ok(classes)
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

fn build_bytecode_catalog(classes: &[LoadedClass], game_classes_only: bool) -> BytecodeCatalog {
    let mut catalog = BytecodeCatalog {
        game_classes_only,
        ..Default::default()
    };
    let mut aggregate = DecodeAggregate::default();

    for loaded in classes {
        if game_classes_only && !loaded.game_class {
            continue;
        }
        catalog.class_count += 1;
        for method in &loaded.class.methods {
            if !method.has_code {
                continue;
            }

            let mut decoded = BytecodeMethodInfo {
                class_name: loaded.class.class_name.clone(),
                method_name: method.name.clone(),
                descriptor: method.descriptor.clone(),
                code_size: method.code_size,
                ..Default::default()
            };
            catalog.method_count += 1;
            catalog.code_bytes = catalog.code_bytes.saturating_add(method.code_size);

            if method.code_size as usize != method.code.len() {
                decoded.failure_reason = "Code attribute byte count mismatch".to_owned();
            } else if decode_method_bytecode(&method.code, &mut decoded, &mut aggregate) {
                catalog.decoded_method_count += 1;
            }

            if !decoded.decoded {
                catalog.failed_method_count += 1;
            }
            catalog.methods.push(decoded);
        }
    }

    catalog.instruction_count = aggregate.instruction_count;
    catalog.branch_instruction_count = aggregate.branch_instruction_count;
    catalog.invoke_instruction_count = aggregate.invoke_instruction_count;
    catalog.field_instruction_count = aggregate.field_instruction_count;
    catalog.new_instruction_count = aggregate.new_instruction_count;
    catalog.wide_instruction_count = aggregate.wide_instruction_count;
    catalog.table_switch_count = aggregate.table_switch_count;
    catalog.lookup_switch_count = aggregate.lookup_switch_count;
    catalog.unique_opcode_count = aggregate
        .opcode_counts
        .iter()
        .filter(|&&count| count != 0)
        .count();
    catalog.ready = catalog.class_count > 0
        && catalog.method_count > 0
        && catalog.decoded_method_count == catalog.method_count
        && catalog.failed_method_count == 0
        && catalog.instruction_count > 0;
    catalog
}

fn decode_method_bytecode(
    code: &[u8],
    method: &mut BytecodeMethodInfo,
    aggregate: &mut DecodeAggregate,
) -> bool {
    let mut offset = 0usize;
    while offset < code.len() {
        let opcode = code[offset];
        let length = if opcode == 0xaa || opcode == 0xab {
            match decode_switch_length(code, offset, opcode) {
                Ok(length) => length,
                Err(reason) => {
                    method.failed_offset = offset as u32;
                    method.failed_opcode = opcode;
                    method.failure_reason = reason;
                    return false;
                }
            }
        } else if opcode == 0xc4 {
            if offset + 1 >= code.len() {
                method.failed_offset = offset as u32;
                method.failed_opcode = opcode;
                method.failure_reason = "truncated wide opcode".to_owned();
                return false;
            }
            let modified_opcode = code[offset + 1];
            if !is_wide_modified_opcode(modified_opcode) {
                method.failed_offset = offset as u32;
                method.failed_opcode = opcode;
                method.failure_reason = "invalid wide opcode".to_owned();
                return false;
            }
            if modified_opcode == 0x84 { 6 } else { 4 }
        } else {
            let length = fixed_instruction_length(opcode);
            if length == 0 {
                method.failed_offset = offset as u32;
                method.failed_opcode = opcode;
                method.failure_reason = "unknown opcode".to_owned();
                return false;
            }
            length
        };

        if length == 0 || length > code.len() - offset {
            method.failed_offset = offset as u32;
            method.failed_opcode = opcode;
            method.failure_reason = "truncated instruction".to_owned();
            return false;
        }

        method.instruction_count += 1;
        aggregate.instruction_count += 1;
        aggregate.opcode_counts[opcode as usize] += 1;
        if is_branch_opcode(opcode) {
            aggregate.branch_instruction_count += 1;
        }
        if is_invoke_opcode(opcode) {
            aggregate.invoke_instruction_count += 1;
        }
        if is_field_opcode(opcode) {
            aggregate.field_instruction_count += 1;
        }
        if is_new_opcode(opcode) {
            aggregate.new_instruction_count += 1;
        }
        if opcode == 0xc4 {
            aggregate.wide_instruction_count += 1;
        } else if opcode == 0xaa {
            aggregate.table_switch_count += 1;
        } else if opcode == 0xab {
            aggregate.lookup_switch_count += 1;
        }

        offset += length;
    }

    method.decoded = offset == code.len();
    if !method.decoded {
        method.failed_offset = offset as u32;
        method.failure_reason = "method ended off instruction boundary".to_owned();
    }
    method.decoded
}

fn decode_switch_length(code: &[u8], offset: usize, opcode: u8) -> Result<usize, String> {
    let after_opcode = offset
        .checked_add(1)
        .ok_or_else(|| "truncated switch padding".to_owned())?;
    let padding = (4 - (after_opcode & 3)) & 3;
    let aligned = after_opcode
        .checked_add(padding)
        .ok_or_else(|| "truncated switch padding".to_owned())?;
    if aligned > code.len() {
        return Err("truncated switch padding".to_owned());
    }

    if opcode == 0xaa {
        let header_end = aligned
            .checked_add(12)
            .ok_or_else(|| "truncated tableswitch header".to_owned())?;
        if header_end > code.len() {
            return Err("truncated tableswitch header".to_owned());
        }
        let low = read_s4_at(code, aligned + 4);
        let high = read_s4_at(code, aligned + 8);
        if high < low {
            return Err("invalid tableswitch range".to_owned());
        }
        let case_count = (i64::from(high) - i64::from(low) + 1) as usize;
        let total = 1usize
            .checked_add(padding)
            .and_then(|value| value.checked_add(12))
            .and_then(|value| value.checked_add(case_count.checked_mul(4)?))
            .ok_or_else(|| "truncated tableswitch cases".to_owned())?;
        if total > code.len() - offset {
            return Err("truncated tableswitch cases".to_owned());
        }
        return Ok(total);
    }

    if opcode == 0xab {
        let header_end = aligned
            .checked_add(8)
            .ok_or_else(|| "truncated lookupswitch header".to_owned())?;
        if header_end > code.len() {
            return Err("truncated lookupswitch header".to_owned());
        }
        let pair_count = read_s4_at(code, aligned + 4);
        if pair_count < 0 {
            return Err("invalid lookupswitch pair count".to_owned());
        }
        let total = 1usize
            .checked_add(padding)
            .and_then(|value| value.checked_add(8))
            .and_then(|value| value.checked_add((pair_count as usize).checked_mul(8)?))
            .ok_or_else(|| "truncated lookupswitch pairs".to_owned())?;
        if total > code.len() - offset {
            return Err("truncated lookupswitch pairs".to_owned());
        }
        return Ok(total);
    }

    Err("not a switch opcode".to_owned())
}

fn fixed_instruction_length(opcode: u8) -> usize {
    if opcode <= 0x0f {
        return 1;
    }
    if opcode == 0x10
        || opcode == 0x12
        || (0x15..=0x19).contains(&opcode)
        || (0x36..=0x3a).contains(&opcode)
        || opcode == 0xa9
        || opcode == 0xbc
    {
        return 2;
    }
    if opcode == 0x11
        || opcode == 0x13
        || opcode == 0x14
        || opcode == 0x84
        || (0x99..=0xa8).contains(&opcode)
        || (0xb2..=0xb8).contains(&opcode)
        || opcode == 0xbb
        || opcode == 0xbd
        || opcode == 0xc0
        || opcode == 0xc1
        || opcode == 0xc6
        || opcode == 0xc7
    {
        return 3;
    }
    if opcode == 0xc5 {
        return 4;
    }
    if opcode == 0xb9 || opcode == 0xba || opcode == 0xc8 || opcode == 0xc9 {
        return 5;
    }
    if (0x1a..=0x83).contains(&opcode)
        || (0x85..=0x98).contains(&opcode)
        || (0xac..=0xb1).contains(&opcode)
        || opcode == 0xbe
        || opcode == 0xbf
        || opcode == 0xc2
        || opcode == 0xc3
        || opcode == 0xca
        || opcode == 0xfe
        || opcode == 0xff
    {
        return 1;
    }
    0
}

fn build_reference_catalog(
    classes: &[LoadedClass],
    bytecode: &BytecodeCatalog,
    game_classes_only: bool,
) -> ReferenceCatalog {
    let mut catalog = ReferenceCatalog {
        ..Default::default()
    };
    let class_map = build_class_map(classes);

    for loaded in classes {
        if game_classes_only && !loaded.game_class {
            continue;
        }
        catalog.class_count += 1;
        for method in &loaded.class.methods {
            if !method.has_code {
                continue;
            }
            catalog.method_count += 1;
            if scan_method_references(&class_map, classes, loaded, method, &mut catalog) {
                catalog.scanned_method_count += 1;
            } else {
                catalog.failed_method_count += 1;
            }
        }
    }

    catalog.reference_count = catalog.references.len();
    catalog.ready = bytecode.ready
        && catalog.class_count > 0
        && catalog.method_count > 0
        && catalog.scanned_method_count == catalog.method_count
        && catalog.failed_method_count == 0
        && catalog.invalid_constant_reference_count == 0;
    catalog
}

fn scan_method_references(
    class_map: &HashMap<String, usize>,
    classes: &[LoadedClass],
    loaded: &LoadedClass,
    method: &JavaClassMethod,
    catalog: &mut ReferenceCatalog,
) -> bool {
    if method.code_size as usize != method.code.len() {
        return false;
    }

    let mut offset = 0usize;
    while offset < method.code.len() {
        let opcode = method.code[offset];
        let length = if opcode == 0xaa || opcode == 0xab {
            match decode_switch_length(&method.code, offset, opcode) {
                Ok(length) => length,
                Err(_) => return false,
            }
        } else if opcode == 0xc4 {
            if offset + 1 >= method.code.len() {
                return false;
            }
            let modified_opcode = method.code[offset + 1];
            if !is_wide_modified_opcode(modified_opcode) {
                return false;
            }
            if modified_opcode == 0x84 { 6 } else { 4 }
        } else {
            let length = fixed_instruction_length(opcode);
            if length == 0 || length > method.code.len() - offset {
                return false;
            }
            length
        };

        let mut has_reference = false;
        let mut reference = ReferenceInfo::default();

        if opcode == 0x12 {
            has_reference = true;
            let cp_index = u16::from(method.code[offset + 1]);
            reference.kind = ReferenceKind::Constant;
            reference.resolved_constant =
                resolve_ldc_reference(&loaded.class, cp_index, &mut reference);
        } else if opcode == 0x13 || opcode == 0x14 {
            has_reference = true;
            let cp_index = read_u2_at(&method.code, offset + 1);
            reference.kind = ReferenceKind::Constant;
            reference.resolved_constant =
                resolve_ldc_reference(&loaded.class, cp_index, &mut reference);
        } else if (0xb2..=0xb5).contains(&opcode) {
            has_reference = true;
            let cp_index = read_u2_at(&method.code, offset + 1);
            reference.kind = ReferenceKind::Field;
            reference.resolved_constant = resolve_member_reference(
                &loaded.class,
                cp_index,
                JavaConstantPoolTag::Fieldref,
                &mut reference,
            );
        } else if (0xb6..=0xb8).contains(&opcode) {
            has_reference = true;
            let cp_index = read_u2_at(&method.code, offset + 1);
            reference.kind = ReferenceKind::Method;
            reference.resolved_constant = resolve_member_reference(
                &loaded.class,
                cp_index,
                JavaConstantPoolTag::Methodref,
                &mut reference,
            );
        } else if opcode == 0xb9 {
            has_reference = true;
            let cp_index = read_u2_at(&method.code, offset + 1);
            reference.kind = ReferenceKind::InterfaceMethod;
            reference.resolved_constant = resolve_member_reference(
                &loaded.class,
                cp_index,
                JavaConstantPoolTag::InterfaceMethodref,
                &mut reference,
            );
        } else if opcode == 0xba {
            has_reference = true;
            let cp_index = read_u2_at(&method.code, offset + 1);
            reference.kind = ReferenceKind::InvokeDynamic;
            reference.resolved_constant =
                resolve_invoke_dynamic_reference(&loaded.class, cp_index, &mut reference);
        } else if opcode == 0xbb
            || opcode == 0xbd
            || opcode == 0xc0
            || opcode == 0xc1
            || opcode == 0xc5
        {
            has_reference = true;
            let cp_index = read_u2_at(&method.code, offset + 1);
            reference.kind = ReferenceKind::Class;
            reference.resolved_constant =
                resolve_class_reference(&loaded.class, cp_index, &mut reference);
        }

        if has_reference {
            update_reference_target_resolution(class_map, classes, &mut reference);
            add_reference(reference, catalog);
        }

        offset += length;
    }

    offset == method.code.len()
}

fn add_reference(reference: ReferenceInfo, catalog: &mut ReferenceCatalog) {
    if !reference.resolved_constant {
        catalog.invalid_constant_reference_count += 1;
    }
    match reference.kind {
        ReferenceKind::Class => catalog.class_reference_count += 1,
        ReferenceKind::String => catalog.string_reference_count += 1,
        ReferenceKind::Field => catalog.field_reference_count += 1,
        ReferenceKind::Method => catalog.method_reference_count += 1,
        ReferenceKind::InterfaceMethod => catalog.interface_method_reference_count += 1,
        ReferenceKind::InvokeDynamic => catalog.invoke_dynamic_reference_count += 1,
        ReferenceKind::Constant => catalog.constant_reference_count += 1,
    }
    if !reference.target_class.is_empty() {
        if reference.resolved_target_class {
            catalog.resolved_target_class_count += 1;
        } else if class_name_needs_class_file(&reference.target_class) {
            catalog.unresolved_target_class_count += 1;
        }
    }
    if !reference.target_name.is_empty() {
        if reference.resolved_target_member {
            catalog.resolved_target_member_count += 1;
        } else {
            catalog.unresolved_target_member_count += 1;
        }
    }
    if reference.target_game_class {
        catalog.game_target_class_reference_count += 1;
    }
    if reference.target_java_runtime_class {
        catalog.java_runtime_target_class_reference_count += 1;
    }
    if reference.target_native_method {
        catalog.native_method_reference_count += 1;
        if reference.target_game_class {
            catalog.game_native_method_reference_count += 1;
        }
    }
    catalog.references.push(reference);
}

fn update_reference_target_resolution(
    class_map: &HashMap<String, usize>,
    classes: &[LoadedClass],
    reference: &mut ReferenceInfo,
) {
    if reference.target_class.is_empty() {
        return;
    }
    let Some(target_class) = find_class(class_map, classes, &reference.target_class) else {
        return;
    };
    reference.resolved_target_class = true;
    reference.target_game_class = target_class.game_class;
    reference.target_java_runtime_class = target_class.java_runtime_class;

    if reference.target_name.is_empty() || reference.target_descriptor.is_empty() {
        return;
    }
    if reference.kind == ReferenceKind::Field {
        reference.resolved_target_member = find_field_in_hierarchy(
            class_map,
            classes,
            &reference.target_class,
            &reference.target_name,
            &reference.target_descriptor,
        )
        .is_some();
        return;
    }
    if reference.kind == ReferenceKind::Method || reference.kind == ReferenceKind::InterfaceMethod {
        if let Some(method) = find_method_in_hierarchy(
            class_map,
            classes,
            &reference.target_class,
            &reference.target_name,
            &reference.target_descriptor,
        ) {
            reference.resolved_target_member = true;
            reference.target_native_method = method.native_method;
        }
    }
}

fn resolve_member_reference(
    class: &JavaClassFile,
    cp_index: u16,
    expected_tag: JavaConstantPoolTag,
    reference: &mut ReferenceInfo,
) -> bool {
    let Some(entry) = constant_at(class, cp_index) else {
        return false;
    };
    if entry.tag != expected_tag as u8 {
        return false;
    }
    reference.target_class = class_name_at(class, entry.index1);
    let Some((name, descriptor)) = resolve_name_and_type(class, entry.index2) else {
        return false;
    };
    reference.target_name = name;
    reference.target_descriptor = descriptor;
    !reference.target_class.is_empty()
}

fn resolve_class_reference(
    class: &JavaClassFile,
    cp_index: u16,
    reference: &mut ReferenceInfo,
) -> bool {
    reference.target_class = class_name_at(class, cp_index);
    !reference.target_class.is_empty()
}

fn resolve_ldc_reference(
    class: &JavaClassFile,
    cp_index: u16,
    reference: &mut ReferenceInfo,
) -> bool {
    let Some(entry) = constant_at(class, cp_index) else {
        return false;
    };
    match entry.tag {
        tag if tag == JavaConstantPoolTag::String as u8 => {
            reference.kind = ReferenceKind::String;
            reference.literal_string = utf8_at(class, entry.index1);
            true
        }
        tag if tag == JavaConstantPoolTag::Class as u8 => {
            reference.kind = ReferenceKind::Class;
            reference.target_class = utf8_at(class, entry.index1);
            !reference.target_class.is_empty()
        }
        tag if tag == JavaConstantPoolTag::Integer as u8
            || tag == JavaConstantPoolTag::Float as u8
            || tag == JavaConstantPoolTag::Long as u8
            || tag == JavaConstantPoolTag::Double as u8
            || tag == JavaConstantPoolTag::MethodType as u8 =>
        {
            reference.kind = ReferenceKind::Constant;
            true
        }
        _ => false,
    }
}

fn resolve_invoke_dynamic_reference(
    class: &JavaClassFile,
    cp_index: u16,
    reference: &mut ReferenceInfo,
) -> bool {
    let Some(entry) = constant_at(class, cp_index) else {
        return false;
    };
    if entry.tag != JavaConstantPoolTag::InvokeDynamic as u8 {
        return false;
    }
    let Some((name, descriptor)) = resolve_name_and_type(class, entry.index2) else {
        return false;
    };
    reference.target_name = name;
    reference.target_descriptor = descriptor;
    true
}

fn resolve_name_and_type(class: &JavaClassFile, index: u16) -> Option<(String, String)> {
    let entry = constant_at(class, index)?;
    if entry.tag != JavaConstantPoolTag::NameAndType as u8 {
        return None;
    }
    let name = utf8_at(class, entry.index1);
    let descriptor = utf8_at(class, entry.index2);
    if name.is_empty() || descriptor.is_empty() {
        return None;
    }
    Some((name, descriptor))
}

fn build_class_map(classes: &[LoadedClass]) -> HashMap<String, usize> {
    let mut map = HashMap::with_capacity(classes.len());
    for (index, loaded) in classes.iter().enumerate() {
        if !loaded.class.class_name.is_empty() {
            map.entry(loaded.class.class_name.clone()).or_insert(index);
        }
    }
    map
}

fn find_class<'a>(
    class_map: &HashMap<String, usize>,
    classes: &'a [LoadedClass],
    class_name: &str,
) -> Option<&'a LoadedClass> {
    class_map
        .get(class_name)
        .and_then(|&index| classes.get(index))
}

fn find_method_in_hierarchy<'a>(
    class_map: &HashMap<String, usize>,
    classes: &'a [LoadedClass],
    class_name: &str,
    method_name: &str,
    descriptor: &str,
) -> Option<&'a JavaClassMethod> {
    let mut current = class_name.to_owned();
    for _ in 0..64 {
        if current.is_empty() {
            break;
        }
        let class = find_class(class_map, classes, &current)?;
        for method in &class.class.methods {
            if method.name == method_name && method.descriptor == descriptor {
                return Some(method);
            }
        }
        current = class.class.super_class_name.clone();
    }
    None
}

fn find_field_in_hierarchy<'a>(
    class_map: &HashMap<String, usize>,
    classes: &'a [LoadedClass],
    class_name: &str,
    field_name: &str,
    descriptor: &str,
) -> Option<&'a JavaClassField> {
    let mut current = class_name.to_owned();
    for _ in 0..64 {
        if current.is_empty() {
            break;
        }
        let class = find_class(class_map, classes, &current)?;
        for field in &class.class.fields {
            if field.name == field_name && field.descriptor == descriptor {
                return Some(field);
            }
        }
        current = class.class.super_class_name.clone();
    }
    None
}

fn constant_at(class: &JavaClassFile, index: u16) -> Option<&JavaConstantPoolEntry> {
    if index == 0 {
        return None;
    }
    class.constant_pool.get(index as usize)
}

fn utf8_at(class: &JavaClassFile, index: u16) -> String {
    java_constant_utf8_at(&class.constant_pool, index)
        .unwrap_or_default()
        .to_owned()
}

fn class_name_at(class: &JavaClassFile, index: u16) -> String {
    java_class_name_at(&class.constant_pool, index).unwrap_or_default()
}

fn is_branch_opcode(opcode: u8) -> bool {
    (0x99..=0xa8).contains(&opcode)
        || opcode == 0xaa
        || opcode == 0xab
        || (0xc6..=0xc9).contains(&opcode)
}

fn is_invoke_opcode(opcode: u8) -> bool {
    (0xb6..=0xba).contains(&opcode)
}

fn is_field_opcode(opcode: u8) -> bool {
    (0xb2..=0xb5).contains(&opcode)
}

fn is_new_opcode(opcode: u8) -> bool {
    opcode == 0xbb || opcode == 0xbc || opcode == 0xbd || opcode == 0xc5
}

fn is_wide_modified_opcode(opcode: u8) -> bool {
    (0x15..=0x19).contains(&opcode)
        || (0x36..=0x3a).contains(&opcode)
        || opcode == 0x84
        || opcode == 0xa9
}

fn read_u2_at(code: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([code[offset], code[offset + 1]])
}

fn read_s4_at(code: &[u8], offset: usize) -> i32 {
    i32::from_be_bytes([
        code[offset],
        code[offset + 1],
        code[offset + 2],
        code[offset + 3],
    ])
}

fn class_name_needs_class_file(class_name: &str) -> bool {
    !class_name.is_empty() && !class_name.starts_with('[')
}

fn is_java_runtime_class_path(path: &str) -> bool {
    let path = normalize_asset_path(path);
    path.starts_with("java\\")
        || path.starts_with("javax\\")
        || path.starts_with("sun\\")
        || path.starts_with("sunw\\")
}

fn is_game_codex_class_path(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".class") && !path.contains('\\') && !path.contains('/')
}
