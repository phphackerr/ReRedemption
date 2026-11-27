//! Class loading and member resolution.

use super::*;

#[derive(Debug, Clone)]
pub struct LoadedClass {
    pub class: JavaClassFile,
    pub game_class: bool,
    pub java_runtime_class: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ClassLookupContext<'a> {
    pub(crate) classes: &'a [LoadedClass],
    pub(crate) class_map: &'a HashMap<String, usize>,
}

pub fn load_codex_classes(provider: &AssetProvider) -> Result<Vec<LoadedClass>, DataError> {
    let mut classes = Vec::new();
    for entry in enumerate_codex_class_tree(provider) {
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

pub(crate) fn enumerate_codex_class_tree(provider: &AssetProvider) -> Vec<AssetDirectoryEntry> {
    let mut out = Vec::new();
    for entry in provider.enumerate("") {
        if entry.directory {
            let normalized = normalize_asset_path(&entry.relative_path);
            if matches!(normalized.as_str(), "java" | "javax" | "sun" | "sunw") {
                out.extend(enumerate_asset_tree(provider, &entry.relative_path));
            }
        } else if entry.relative_path.to_ascii_lowercase().ends_with(".class") {
            out.push(entry);
        }
    }
    out.sort_by(|left, right| {
        normalize_asset_path(&left.relative_path).cmp(&normalize_asset_path(&right.relative_path))
    });
    out
}

pub fn build_class_map(classes: &[LoadedClass]) -> HashMap<String, usize> {
    let mut map = HashMap::with_capacity(classes.len());
    for (index, loaded) in classes.iter().enumerate() {
        if !loaded.class.class_name.is_empty() {
            map.entry(loaded.class.class_name.clone()).or_insert(index);
        }
    }
    map
}

pub fn resolve_member_reference(
    class: &JavaClassFile,
    cp_index: u16,
    expected_tag: JavaConstantPoolTag,
) -> Option<MemberRef> {
    let entry = constant_at(class, cp_index)?;
    if entry.tag != expected_tag as u8 {
        return None;
    }
    let target_class = class_name_at(class, entry.index1)?;
    let (target_name, target_descriptor) = resolve_name_and_type(class, entry.index2)?;
    Some(MemberRef {
        target_class,
        target_name,
        target_descriptor,
    })
}

pub fn resolve_class_reference(class: &JavaClassFile, cp_index: u16) -> Option<String> {
    class_name_at(class, cp_index)
}

pub(crate) fn resolve_name_and_type(class: &JavaClassFile, index: u16) -> Option<(String, String)> {
    let entry = constant_at(class, index)?;
    if entry.tag != JavaConstantPoolTag::NameAndType as u8 {
        return None;
    }
    let name = utf8_at(class, entry.index1)?;
    let descriptor = utf8_at(class, entry.index2)?;
    Some((name, descriptor))
}

pub fn find_method_in_hierarchy<'a>(
    classes: &'a [LoadedClass],
    class_map: &HashMap<String, usize>,
    class_name: &str,
    method_name: &str,
    descriptor: &str,
) -> Option<(&'a LoadedClass, &'a JavaClassMethod)> {
    let mut current = class_name.to_owned();
    for _ in 0..64 {
        if current.is_empty() {
            break;
        }
        let class = find_class(classes, class_map, &current)?;
        for method in &class.class.methods {
            if method.name == method_name && method.descriptor == descriptor {
                return Some((class, method));
            }
        }
        current = class.class.super_class_name.clone();
    }
    None
}

pub(crate) fn find_class<'a>(
    classes: &'a [LoadedClass],
    class_map: &HashMap<String, usize>,
    class_name: &str,
) -> Option<&'a LoadedClass> {
    class_map
        .get(class_name)
        .and_then(|&index| classes.get(index))
}

pub(crate) fn resolve_ldc_value(
    class: Option<&JavaClassFile>,
    index: u16,
    wide: bool,
) -> Option<VmValue> {
    let class = class?;
    let entry = constant_at(class, index)?;
    match entry.tag {
        tag if tag == JavaConstantPoolTag::Integer as u8 && !wide => {
            Some(VmValue::Int(entry.data as u32 as i32))
        }
        tag if tag == JavaConstantPoolTag::Float as u8 && !wide => {
            Some(VmValue::Float(f32::from_bits(entry.data as u32)))
        }
        tag if tag == JavaConstantPoolTag::Long as u8 && wide => {
            Some(VmValue::Long(entry.data as i64))
        }
        tag if tag == JavaConstantPoolTag::Double as u8 && wide => {
            Some(VmValue::Double(f64::from_bits(entry.data)))
        }
        tag if tag == JavaConstantPoolTag::String as u8 && !wide => {
            let value = utf8_at(class, entry.index1)?;
            Some(VmValue::Object(java_string_constant_handle(
                &class.class_name,
                &value,
            )))
        }
        tag if tag == JavaConstantPoolTag::Class as u8 && !wide => {
            Some(VmValue::Object(u32::from(entry.index1)))
        }
        tag if tag == JavaConstantPoolTag::MethodType as u8 && !wide => {
            Some(VmValue::Object(u32::from(entry.index1)))
        }
        _ => None,
    }
}

pub(crate) fn enumerate_asset_tree(
    provider: &AssetProvider,
    directory: &str,
) -> Vec<AssetDirectoryEntry> {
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

pub fn instruction_len_for_read_only_scan(code: &[u8], pc: usize, opcode: u8) -> Option<usize> {
    let len = match opcode {
        0x00..=0x0f | 0x1a..=0x35 | 0x3b..=0x83 | 0x85..=0x98 | 0xac..=0xb1 | 0xbe => 1,
        0x10 | 0x12 | 0x15..=0x19 | 0x36..=0x3a | 0xa9 | 0xbc => 2,
        0x11
        | 0x13
        | 0x14
        | 0x84
        | 0x99..=0xa8
        | 0xb2..=0xb8
        | 0xbb
        | 0xbd
        | 0xc0
        | 0xc1
        | 0xc6
        | 0xc7 => 3,
        0xb9 | 0xc8 | 0xc9 => 5,
        0xaa => table_switch_len_for_scan(code, pc)?,
        0xab => lookup_switch_len_for_scan(code, pc)?,
        _ => return None,
    };
    pc.checked_add(len).filter(|&end| end <= code.len())?;
    Some(len)
}

pub fn table_switch_len_for_scan(code: &[u8], pc: usize) -> Option<usize> {
    let aligned = switch_aligned_offset(code, pc)?;
    let low = read_s4(code, aligned + 4)?;
    let high = read_s4(code, aligned + 8)?;
    if high < low {
        return None;
    }
    let entry_count = i64::from(high)
        .checked_sub(i64::from(low))?
        .checked_add(1)?;
    let entry_bytes = usize::try_from(entry_count).ok()?.checked_mul(4)?;
    aligned
        .checked_sub(pc)?
        .checked_add(12)?
        .checked_add(entry_bytes)
}

pub fn lookup_switch_len_for_scan(code: &[u8], pc: usize) -> Option<usize> {
    let aligned = switch_aligned_offset(code, pc)?;
    let pair_count = read_s4(code, aligned + 4)?;
    if pair_count < 0 {
        return None;
    }
    let pair_bytes = usize::try_from(pair_count).ok()?.checked_mul(8)?;
    aligned
        .checked_sub(pc)?
        .checked_add(8)?
        .checked_add(pair_bytes)
}
