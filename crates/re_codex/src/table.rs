use re_assets::DataError;
use re_assets::{AssetClass, AssetDirectoryEntry, AssetProvider};
use re_core::normalize_asset_path;
use re_formats::{
    JAVA_ACC_INTERFACE, JavaClassFile, JavaConstantPoolEntry, JavaConstantPoolTag,
    java_class_name_at, java_constant_utf8_at, parse_java_classfile,
};
use std::collections::HashMap;

const INVALID_ID: u32 = u32::MAX;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodexVmTableScan {
    pub ready: bool,
    pub class_count: usize,
    pub game_class_count: usize,
    pub java_runtime_class_count: usize,
    pub interface_class_count: usize,
    pub method_count: usize,
    pub field_count: usize,
    pub code_method_count: usize,
    pub native_method_count: usize,
    pub game_native_method_count: usize,
    pub descriptor_failed_method_count: usize,
    pub descriptor_failed_field_count: usize,
    pub reference_link_count: usize,
    pub source_method_resolved_count: usize,
    pub source_method_unresolved_count: usize,
    pub target_class_resolved_count: usize,
    pub target_class_unresolved_count: usize,
    pub target_member_resolved_count: usize,
    pub target_member_unresolved_count: usize,
    pub method_link_count: usize,
    pub field_link_count: usize,
    pub class_link_count: usize,
    pub string_link_count: usize,
    pub constant_link_count: usize,
    pub native_method_link_count: usize,
    pub game_native_method_link_count: usize,
    pub java_runtime_method_link_count: usize,
    pub fly_entered_id: u32,
    pub camera_set_shot_id: u32,
    pub sample_ok: bool,
}

#[derive(Debug, Clone)]
struct LoadedClass {
    class: JavaClassFile,
    game_class: bool,
    java_runtime_class: bool,
}

#[derive(Debug, Clone, Default)]
struct ClassTable {
    class_name: String,
    super_class_name: String,
    super_class_id: u32,
    game_class: bool,
    java_runtime_class: bool,
    interface_class: bool,
}

#[derive(Debug, Clone, Default)]
struct MethodTable {
    class_id: u32,
    class_name: String,
    method_name: String,
    descriptor: String,
    static_method: bool,
    native_method: bool,
    has_code: bool,
    parameter_slot_count: u32,
    local_argument_slot_count: u32,
}

#[derive(Debug, Clone, Default)]
struct FieldTable {
    class_name: String,
    field_name: String,
    descriptor: String,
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
    source_class: String,
    source_method: String,
    source_descriptor: String,
    target_class: String,
    target_name: String,
    target_descriptor: String,
}

#[derive(Debug, Clone, Default)]
struct LookupMaps {
    class_ids: HashMap<String, u32>,
    method_ids: HashMap<String, u32>,
    field_ids: HashMap<String, u32>,
}

#[derive(Debug, Clone, Default)]
struct TableCatalog {
    classes: Vec<ClassTable>,
    methods: Vec<MethodTable>,
    fields: Vec<FieldTable>,
    references: Vec<ReferenceInfo>,
    scan: CodexVmTableScan,
}

pub fn scan_codex_vm_table(provider: &AssetProvider) -> Result<CodexVmTableScan, DataError> {
    let classes = load_codex_classes(provider)?;
    let mut catalog = TableCatalog::default();
    let mut lookups = LookupMaps::default();
    build_tables(&classes, &mut catalog, &mut lookups);
    scan_reference_links(&classes, &lookups, &mut catalog);

    let fly_entered_id = find_direct_method_id(&lookups, "FlyRegion", "entered", "(III)V");
    let camera_set_shot_id = find_direct_method_id(&lookups, "CodexCamera", "SetShot", "(IIIIIF)V");
    catalog.scan.fly_entered_id = fly_entered_id;
    catalog.scan.camera_set_shot_id = camera_set_shot_id;
    catalog.scan.sample_ok = fly_entered_id != INVALID_ID
        && catalog.methods[fly_entered_id as usize].has_code
        && catalog.methods[fly_entered_id as usize].local_argument_slot_count == 4
        && camera_set_shot_id != INVALID_ID
        && catalog.methods[camera_set_shot_id as usize].native_method
        && catalog.methods[camera_set_shot_id as usize].static_method
        && catalog.methods[camera_set_shot_id as usize].parameter_slot_count == 6
        && has_linked_target(&catalog, "CodexQuest", "Load", "(Ljava/lang/String;)I")
        && has_linked_target(&catalog, "CodexCamera", "SetShot", "(IIIIIF)V");

    catalog.scan.reference_link_count = catalog.references.len();
    catalog.scan.ready = catalog.scan.class_count == classes.len()
        && catalog.scan.method_count == catalog.methods.len()
        && catalog.scan.field_count == catalog.fields.len()
        && catalog.scan.descriptor_failed_method_count == 0
        && catalog.scan.descriptor_failed_field_count == 0
        && catalog.scan.source_method_unresolved_count == 0
        && catalog.scan.target_class_unresolved_count == 0
        && catalog.scan.target_member_unresolved_count == 0
        && catalog.scan.reference_link_count > 0;
    Ok(catalog.scan)
}

fn load_codex_classes(provider: &AssetProvider) -> Result<Vec<LoadedClass>, DataError> {
    let mut classes = Vec::new();
    for entry in enumerate_asset_tree(provider, "") {
        if entry.directory || !entry.relative_path.to_ascii_lowercase().ends_with(".class") {
            continue;
        }
        let blob = provider.open(&entry.relative_path, AssetClass::Misc)?;
        classes.push(LoadedClass {
            game_class: is_game_codex_class_path(&entry.relative_path),
            java_runtime_class: is_java_runtime_class_path(&entry.relative_path),
            class: parse_java_classfile(&entry.relative_path, &blob.bytes)?,
        });
    }
    Ok(classes)
}

fn build_tables(classes: &[LoadedClass], catalog: &mut TableCatalog, lookups: &mut LookupMaps) {
    lookups.class_ids.reserve(classes.len());

    for loaded in classes {
        let class_id = catalog.classes.len() as u32;
        let class_table = ClassTable {
            class_name: loaded.class.class_name.clone(),
            super_class_name: loaded.class.super_class_name.clone(),
            super_class_id: INVALID_ID,
            game_class: loaded.game_class,
            java_runtime_class: loaded.java_runtime_class,
            interface_class: loaded.class.access_flags & JAVA_ACC_INTERFACE != 0,
        };
        lookups
            .class_ids
            .entry(class_table.class_name.clone())
            .or_insert(class_id);

        for method in &loaded.class.methods {
            let descriptor = parse_method_slots(&method.descriptor);
            let method_id = catalog.methods.len() as u32;
            if descriptor.is_none() {
                catalog.scan.descriptor_failed_method_count += 1;
            }
            let (parameter_slot_count, return_slot_count) = descriptor.unwrap_or_default();
            let method_table = MethodTable {
                class_id,
                class_name: loaded.class.class_name.clone(),
                method_name: method.name.clone(),
                descriptor: method.descriptor.clone(),
                static_method: method.static_method,
                native_method: method.native_method,
                has_code: method.has_code,
                parameter_slot_count,
                local_argument_slot_count: parameter_slot_count
                    + if method.static_method { 0 } else { 1 },
            };
            let _ = return_slot_count;
            if method_table.has_code {
                catalog.scan.code_method_count += 1;
            }
            if method_table.native_method {
                catalog.scan.native_method_count += 1;
                if loaded.game_class {
                    catalog.scan.game_native_method_count += 1;
                }
            }
            lookups
                .method_ids
                .entry(member_key(
                    &method_table.class_name,
                    &method_table.method_name,
                    &method_table.descriptor,
                ))
                .or_insert(method_id);
            catalog.methods.push(method_table);
        }

        for field in &loaded.class.fields {
            let field_id = catalog.fields.len() as u32;
            if parse_field_slots(&field.descriptor).is_none() {
                catalog.scan.descriptor_failed_field_count += 1;
            }
            let field_table = FieldTable {
                class_name: loaded.class.class_name.clone(),
                field_name: field.name.clone(),
                descriptor: field.descriptor.clone(),
            };
            lookups
                .field_ids
                .entry(member_key(
                    &field_table.class_name,
                    &field_table.field_name,
                    &field_table.descriptor,
                ))
                .or_insert(field_id);
            catalog.fields.push(field_table);
        }

        if class_table.game_class {
            catalog.scan.game_class_count += 1;
        }
        if class_table.java_runtime_class {
            catalog.scan.java_runtime_class_count += 1;
        }
        if class_table.interface_class {
            catalog.scan.interface_class_count += 1;
        }
        catalog.classes.push(class_table);
    }

    for class in &mut catalog.classes {
        class.super_class_id = find_class_id(lookups, &class.super_class_name);
    }

    catalog.scan.class_count = catalog.classes.len();
    catalog.scan.method_count = catalog.methods.len();
    catalog.scan.field_count = catalog.fields.len();
}

fn scan_reference_links(classes: &[LoadedClass], lookups: &LookupMaps, catalog: &mut TableCatalog) {
    for loaded in classes {
        if !loaded.game_class {
            continue;
        }
        for method in &loaded.class.methods {
            if !method.has_code {
                continue;
            }
            let mut offset = 0usize;
            while offset < method.code.len() {
                let opcode = method.code[offset];
                let Some(length) = instruction_length(&method.code, offset, opcode) else {
                    break;
                };
                if let Some(reference) = read_reference_at(&loaded.class, method, offset, opcode) {
                    add_reference_link(lookups, reference, catalog);
                }
                offset += length;
            }
        }
    }
}

fn read_reference_at(
    class: &JavaClassFile,
    method: &re_formats::JavaClassMethod,
    offset: usize,
    opcode: u8,
) -> Option<ReferenceInfo> {
    let mut reference = ReferenceInfo {
        source_class: class.class_name.clone(),
        source_method: method.name.clone(),
        source_descriptor: method.descriptor.clone(),
        ..Default::default()
    };

    if opcode == 0x12 {
        let cp_index = u16::from(method.code[offset + 1]);
        resolve_ldc_reference(class, cp_index, &mut reference)?;
        return Some(reference);
    }
    if opcode == 0x13 || opcode == 0x14 {
        let cp_index = read_u2_at(&method.code, offset + 1);
        resolve_ldc_reference(class, cp_index, &mut reference)?;
        return Some(reference);
    }
    if (0xb2..=0xb5).contains(&opcode) {
        let cp_index = read_u2_at(&method.code, offset + 1);
        reference.kind = ReferenceKind::Field;
        resolve_member_reference(
            class,
            cp_index,
            JavaConstantPoolTag::Fieldref,
            &mut reference,
        )?;
        return Some(reference);
    }
    if (0xb6..=0xb8).contains(&opcode) {
        let cp_index = read_u2_at(&method.code, offset + 1);
        reference.kind = ReferenceKind::Method;
        resolve_member_reference(
            class,
            cp_index,
            JavaConstantPoolTag::Methodref,
            &mut reference,
        )?;
        return Some(reference);
    }
    if opcode == 0xb9 {
        let cp_index = read_u2_at(&method.code, offset + 1);
        reference.kind = ReferenceKind::InterfaceMethod;
        resolve_member_reference(
            class,
            cp_index,
            JavaConstantPoolTag::InterfaceMethodref,
            &mut reference,
        )?;
        return Some(reference);
    }
    if opcode == 0xba {
        let cp_index = read_u2_at(&method.code, offset + 1);
        reference.kind = ReferenceKind::InvokeDynamic;
        resolve_invoke_dynamic_reference(class, cp_index, &mut reference)?;
        return Some(reference);
    }
    if opcode == 0xbb || opcode == 0xbd || opcode == 0xc0 || opcode == 0xc1 || opcode == 0xc5 {
        let cp_index = read_u2_at(&method.code, offset + 1);
        reference.kind = ReferenceKind::Class;
        reference.target_class = class_name_at(class, cp_index);
        if reference.target_class.is_empty() {
            return None;
        }
        return Some(reference);
    }

    None
}

fn add_reference_link(lookups: &LookupMaps, reference: ReferenceInfo, catalog: &mut TableCatalog) {
    let source_method_id = find_direct_method_id(
        lookups,
        &reference.source_class,
        &reference.source_method,
        &reference.source_descriptor,
    );
    if source_method_id != INVALID_ID {
        catalog.scan.source_method_resolved_count += 1;
    } else {
        catalog.scan.source_method_unresolved_count += 1;
    }

    let mut target_class_id = INVALID_ID;
    let mut target_game_class = false;
    let mut target_java_runtime_class = false;
    if target_class_needs_resolution(&reference) {
        target_class_id = find_class_id(lookups, &reference.target_class);
        if target_class_id != INVALID_ID {
            catalog.scan.target_class_resolved_count += 1;
            let class = &catalog.classes[target_class_id as usize];
            target_game_class = class.game_class;
            target_java_runtime_class = class.java_runtime_class;
        } else {
            catalog.scan.target_class_unresolved_count += 1;
        }
    }

    let mut target_member_resolved = false;
    let mut target_native_method = false;
    if reference.kind == ReferenceKind::Field {
        let field_id = find_field_id_in_hierarchy(
            catalog,
            lookups,
            &reference.target_class,
            &reference.target_name,
            &reference.target_descriptor,
        );
        target_member_resolved = field_id != INVALID_ID;
        let _ = field_id;
    } else if reference.kind == ReferenceKind::Method
        || reference.kind == ReferenceKind::InterfaceMethod
    {
        let method_id = find_method_id_in_hierarchy(
            catalog,
            lookups,
            &reference.target_class,
            &reference.target_name,
            &reference.target_descriptor,
        );
        target_member_resolved = method_id != INVALID_ID;
        if target_member_resolved {
            let method = &catalog.methods[method_id as usize];
            target_native_method = method.native_method;
            if method.class_id != INVALID_ID {
                let method_class = &catalog.classes[method.class_id as usize];
                target_game_class = method_class.game_class;
                target_java_runtime_class = method_class.java_runtime_class;
            }
        }
    }

    if !reference.target_name.is_empty() {
        if target_member_resolved {
            catalog.scan.target_member_resolved_count += 1;
        } else {
            catalog.scan.target_member_unresolved_count += 1;
        }
    }
    if target_native_method {
        catalog.scan.native_method_link_count += 1;
        if target_game_class {
            catalog.scan.game_native_method_link_count += 1;
        }
    }
    if (reference.kind == ReferenceKind::Method || reference.kind == ReferenceKind::InterfaceMethod)
        && target_java_runtime_class
    {
        catalog.scan.java_runtime_method_link_count += 1;
    }

    match reference.kind {
        ReferenceKind::Class => catalog.scan.class_link_count += 1,
        ReferenceKind::String => catalog.scan.string_link_count += 1,
        ReferenceKind::Field => catalog.scan.field_link_count += 1,
        ReferenceKind::Method | ReferenceKind::InterfaceMethod | ReferenceKind::InvokeDynamic => {
            catalog.scan.method_link_count += 1
        }
        ReferenceKind::Constant => catalog.scan.constant_link_count += 1,
    }

    let _ = target_class_id;
    catalog.references.push(reference);
}

fn has_linked_target(
    catalog: &TableCatalog,
    target_class: &str,
    target_name: &str,
    target_descriptor: &str,
) -> bool {
    catalog.references.iter().any(|reference| {
        reference.target_class == target_class
            && reference.target_name == target_name
            && reference.target_descriptor == target_descriptor
    })
}

fn resolve_member_reference(
    class: &JavaClassFile,
    cp_index: u16,
    expected_tag: JavaConstantPoolTag,
    reference: &mut ReferenceInfo,
) -> Option<()> {
    let entry = constant_at(class, cp_index)?;
    if entry.tag != expected_tag as u8 {
        return None;
    }
    reference.target_class = class_name_at(class, entry.index1);
    let (name, descriptor) = resolve_name_and_type(class, entry.index2)?;
    reference.target_name = name;
    reference.target_descriptor = descriptor;
    (!reference.target_class.is_empty()).then_some(())
}

fn resolve_ldc_reference(
    class: &JavaClassFile,
    cp_index: u16,
    reference: &mut ReferenceInfo,
) -> Option<()> {
    let entry = constant_at(class, cp_index)?;
    match entry.tag {
        tag if tag == JavaConstantPoolTag::String as u8 => {
            reference.kind = ReferenceKind::String;
            Some(())
        }
        tag if tag == JavaConstantPoolTag::Class as u8 => {
            reference.kind = ReferenceKind::Class;
            reference.target_class = utf8_at(class, entry.index1);
            (!reference.target_class.is_empty()).then_some(())
        }
        tag if tag == JavaConstantPoolTag::Integer as u8
            || tag == JavaConstantPoolTag::Float as u8
            || tag == JavaConstantPoolTag::Long as u8
            || tag == JavaConstantPoolTag::Double as u8
            || tag == JavaConstantPoolTag::MethodType as u8 =>
        {
            reference.kind = ReferenceKind::Constant;
            Some(())
        }
        _ => None,
    }
}

fn resolve_invoke_dynamic_reference(
    class: &JavaClassFile,
    cp_index: u16,
    reference: &mut ReferenceInfo,
) -> Option<()> {
    let entry = constant_at(class, cp_index)?;
    if entry.tag != JavaConstantPoolTag::InvokeDynamic as u8 {
        return None;
    }
    let (name, descriptor) = resolve_name_and_type(class, entry.index2)?;
    reference.target_name = name;
    reference.target_descriptor = descriptor;
    Some(())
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

fn find_class_id(lookups: &LookupMaps, class_name: &str) -> u32 {
    lookups
        .class_ids
        .get(class_name)
        .copied()
        .unwrap_or(INVALID_ID)
}

fn find_direct_method_id(
    lookups: &LookupMaps,
    class_name: &str,
    method_name: &str,
    descriptor: &str,
) -> u32 {
    lookups
        .method_ids
        .get(&member_key(class_name, method_name, descriptor))
        .copied()
        .unwrap_or(INVALID_ID)
}

fn find_direct_field_id(
    lookups: &LookupMaps,
    class_name: &str,
    field_name: &str,
    descriptor: &str,
) -> u32 {
    lookups
        .field_ids
        .get(&member_key(class_name, field_name, descriptor))
        .copied()
        .unwrap_or(INVALID_ID)
}

fn find_method_id_in_hierarchy(
    catalog: &TableCatalog,
    lookups: &LookupMaps,
    class_name: &str,
    method_name: &str,
    descriptor: &str,
) -> u32 {
    let mut current = class_name.to_owned();
    for _ in 0..64 {
        if current.is_empty() {
            break;
        }
        let method_id = find_direct_method_id(lookups, &current, method_name, descriptor);
        if method_id != INVALID_ID {
            return method_id;
        }
        let class_id = find_class_id(lookups, &current);
        if class_id == INVALID_ID {
            return INVALID_ID;
        }
        current = catalog.classes[class_id as usize].super_class_name.clone();
    }
    INVALID_ID
}

fn find_field_id_in_hierarchy(
    catalog: &TableCatalog,
    lookups: &LookupMaps,
    class_name: &str,
    field_name: &str,
    descriptor: &str,
) -> u32 {
    let mut current = class_name.to_owned();
    for _ in 0..64 {
        if current.is_empty() {
            break;
        }
        let field_id = find_direct_field_id(lookups, &current, field_name, descriptor);
        if field_id != INVALID_ID {
            return field_id;
        }
        let class_id = find_class_id(lookups, &current);
        if class_id == INVALID_ID {
            return INVALID_ID;
        }
        current = catalog.classes[class_id as usize].super_class_name.clone();
    }
    INVALID_ID
}

fn member_key(class_name: &str, member_name: &str, descriptor: &str) -> String {
    format!("{class_name}\n{member_name}\n{descriptor}")
}

fn target_class_needs_resolution(reference: &ReferenceInfo) -> bool {
    !reference.target_class.is_empty() && !reference.target_class.starts_with('[')
}

fn instruction_length(code: &[u8], offset: usize, opcode: u8) -> Option<usize> {
    if opcode == 0xaa || opcode == 0xab {
        return decode_switch_length(code, offset, opcode);
    }
    if opcode == 0xc4 {
        if offset + 1 >= code.len() {
            return None;
        }
        let modified_opcode = code[offset + 1];
        if !is_wide_modified_opcode(modified_opcode) {
            return None;
        }
        let length = if modified_opcode == 0x84 { 6 } else { 4 };
        return (length <= code.len() - offset).then_some(length);
    }
    let length = fixed_instruction_length(opcode);
    (length != 0 && length <= code.len() - offset).then_some(length)
}

fn decode_switch_length(code: &[u8], offset: usize, opcode: u8) -> Option<usize> {
    let after_opcode = offset.checked_add(1)?;
    let padding = (4 - (after_opcode & 3)) & 3;
    let aligned = after_opcode.checked_add(padding)?;
    if aligned > code.len() {
        return None;
    }

    if opcode == 0xaa {
        if aligned.checked_add(12)? > code.len() {
            return None;
        }
        let low = read_s4_at(code, aligned + 4);
        let high = read_s4_at(code, aligned + 8);
        if high < low {
            return None;
        }
        let case_count = (i64::from(high) - i64::from(low) + 1) as usize;
        let total = 1usize
            .checked_add(padding)?
            .checked_add(12)?
            .checked_add(case_count.checked_mul(4)?)?;
        return (total <= code.len() - offset).then_some(total);
    }

    if opcode == 0xab {
        if aligned.checked_add(8)? > code.len() {
            return None;
        }
        let pair_count = read_s4_at(code, aligned + 4);
        if pair_count < 0 {
            return None;
        }
        let total = 1usize
            .checked_add(padding)?
            .checked_add(8)?
            .checked_add((pair_count as usize).checked_mul(8)?)?;
        return (total <= code.len() - offset).then_some(total);
    }
    None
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

fn parse_method_slots(descriptor: &str) -> Option<(u32, u32)> {
    let bytes = descriptor.as_bytes();
    if bytes.first() != Some(&b'(') {
        return None;
    }
    let mut offset = 1usize;
    let mut parameter_slots = 0u32;
    while offset < bytes.len() && bytes[offset] != b')' {
        parameter_slots += parse_type_slots(descriptor, &mut offset, false)?;
    }
    if offset >= bytes.len() || bytes[offset] != b')' {
        return None;
    }
    offset += 1;
    let return_slots = parse_type_slots(descriptor, &mut offset, true)?;
    (offset == bytes.len()).then_some((parameter_slots, return_slots))
}

fn parse_field_slots(descriptor: &str) -> Option<u32> {
    let mut offset = 0usize;
    let slots = parse_type_slots(descriptor, &mut offset, false)?;
    (offset == descriptor.len()).then_some(slots)
}

fn parse_type_slots(descriptor: &str, offset: &mut usize, allow_void: bool) -> Option<u32> {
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
        return Some(1);
    }

    match ch {
        'V' if allow_void => {
            *offset += 1;
            Some(0)
        }
        'Z' | 'B' | 'C' | 'S' | 'I' | 'F' => {
            *offset += 1;
            Some(1)
        }
        'J' | 'D' => {
            *offset += 1;
            Some(2)
        }
        'L' => {
            read_object_descriptor(descriptor, offset)?;
            Some(1)
        }
        _ => None,
    }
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

fn is_wide_modified_opcode(opcode: u8) -> bool {
    (0x15..=0x19).contains(&opcode)
        || (0x36..=0x3a).contains(&opcode)
        || opcode == 0x84
        || opcode == 0xa9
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
