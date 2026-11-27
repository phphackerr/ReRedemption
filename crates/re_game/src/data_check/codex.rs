//! Script class file scan.

use super::*;

pub(crate) const CODEX_NATIVE_METHOD_COUNT: usize = 447;

#[derive(Debug, Default)]
pub(crate) struct CodexClassfileScan {
    pub(crate) ready: bool,
    pub(crate) class_file_count: usize,
    pub(crate) parsed_class_count: usize,
    pub(crate) failed_class_count: usize,
    pub(crate) game_codex_class_count: usize,
    pub(crate) java_runtime_class_count: usize,
    pub(crate) interface_count: usize,
    pub(crate) field_count: usize,
    pub(crate) method_count: usize,
    pub(crate) method_with_code_count: usize,
    pub(crate) native_method_count: usize,
    pub(crate) game_native_method_count: usize,
    pub(crate) abstract_method_count: usize,
    pub(crate) constructor_count: usize,
    pub(crate) class_initializer_count: usize,
    pub(crate) total_code_bytes: u32,
    pub(crate) max_method_code_bytes: u32,
    pub(crate) fly_entered_code: u32,
    pub(crate) sample_ok: bool,
}

pub(crate) fn scan_codex_classfiles(
    provider: &AssetProvider,
) -> Result<CodexClassfileScan, DataError> {
    let mut scan = CodexClassfileScan::default();
    let mut codex_found = false;
    let mut codex_camera_found = false;
    let mut codex_camera_set_shot = false;
    let mut fly_region_found = false;
    let mut fly_entered_has_code = false;
    let mut java_string_found = false;

    for entry in enumerate_asset_tree(provider, "") {
        if entry.directory || !entry.relative_path.to_ascii_lowercase().ends_with(".class") {
            continue;
        }
        scan.class_file_count += 1;
        let blob = provider.open(&entry.relative_path, AssetClass::Misc)?;
        let class = match parse_java_classfile(&entry.relative_path, &blob.bytes) {
            Ok(class) => class,
            Err(_) => {
                scan.failed_class_count += 1;
                continue;
            }
        };

        scan.parsed_class_count += 1;
        let game_class = is_game_codex_class_path(&entry.relative_path);
        let java_runtime_class = is_java_runtime_class_path(&entry.relative_path);
        if game_class {
            scan.game_codex_class_count += 1;
        }
        if java_runtime_class {
            scan.java_runtime_class_count += 1;
        }
        if class.access_flags & re_formats::JAVA_ACC_INTERFACE != 0 {
            scan.interface_count += 1;
        }
        scan.field_count += class.fields.len();
        scan.method_count += class.methods.len();

        for method in &class.methods {
            if method.has_code {
                scan.method_with_code_count += 1;
                scan.total_code_bytes = scan.total_code_bytes.saturating_add(method.code_size);
                scan.max_method_code_bytes = scan.max_method_code_bytes.max(method.code_size);
            }
            if method.native_method {
                scan.native_method_count += 1;
                if game_class {
                    scan.game_native_method_count += 1;
                }
            }
            if method.abstract_method {
                scan.abstract_method_count += 1;
            }
            if method.constructor {
                scan.constructor_count += 1;
            }
            if method.class_initializer {
                scan.class_initializer_count += 1;
            }
        }

        match class.class_name.as_str() {
            "Codex" => {
                codex_found = game_class;
            }
            "CodexCamera" => {
                codex_camera_found = game_class;
                codex_camera_set_shot = class.methods.iter().any(|method| {
                    method.name == "SetShot"
                        && (method.descriptor == "(III IIF)V" || method.descriptor == "(IIIIIF)V")
                        && method.native_method
                        && !method.has_code
                });
            }
            "FlyRegion" => {
                fly_region_found = game_class;
                if let Some(method) = class
                    .methods
                    .iter()
                    .find(|method| method.name == "entered" && method.descriptor == "(III)V")
                {
                    fly_entered_has_code = method.has_code;
                    scan.fly_entered_code = method.code_size;
                }
            }
            "java/lang/String" => {
                java_string_found = java_runtime_class;
            }
            _ => {}
        }
    }

    scan.sample_ok = codex_found
        && codex_camera_found
        && codex_camera_set_shot
        && fly_region_found
        && fly_entered_has_code
        && scan.fly_entered_code == 41
        && java_string_found;
    scan.ready = scan.failed_class_count == 0
        && scan.parsed_class_count == scan.class_file_count
        && scan.game_native_method_count == CODEX_NATIVE_METHOD_COUNT;
    Ok(scan)
}

pub(crate) fn is_java_runtime_class_path(path: &str) -> bool {
    let path = normalize_asset_path(path);
    path.starts_with("java\\")
        || path.starts_with("javax\\")
        || path.starts_with("sun\\")
        || path.starts_with("sunw\\")
}

pub(crate) fn is_game_codex_class_path(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".class") && !path.contains('\\') && !path.contains('/')
}

pub(crate) fn codex_strings_for_thing(thing: &re_formats::NsdThing) -> Vec<String> {
    let mut values = Vec::new();
    for param in &thing.codex_params {
        if param.has_text
            && is_useful_string(&param.text)
            && !values.iter().any(|item| item == &param.text)
        {
            values.push(param.text.clone());
        }
    }
    values
}

pub(crate) fn codex_strings_for_resource_binding(thing: &re_formats::NsdThing) -> Vec<String> {
    thing
        .codex_params
        .iter()
        .filter(|param| param.has_text && is_useful_string(&param.text))
        .map(|param| param.text.clone())
        .collect()
}
