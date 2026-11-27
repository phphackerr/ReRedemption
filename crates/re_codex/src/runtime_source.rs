use re_assets::DataError;
use re_assets::{AssetClass, AssetDirectoryEntry, AssetProvider};
use re_core::normalize_asset_path;
use std::collections::{BTreeMap, BTreeSet};

const CODEX_CALLBACK_COUNT: usize = 58;
const CODEX_NATIVE_REGISTRATION_TABLE_COUNT: usize = 18;
const CODEX_NATIVE_METHOD_COUNT: usize = 447;

pub const CALLBACKS: &[(&str, &str, u32)] = &[
    ("tick", "(F)V", 0x028),
    ("timer", "(IFFFF)V", 0x02C),
    ("startup", "(F)V", 0x030),
    ("shutdown", "(F)V", 0x034),
    ("clicked", "(III)V", 0x038),
    ("damaged", "(IIFII)F", 0x03C),
    ("pickup", "(III)Z", 0x040),
    ("dropped", "(IFFFI)Z", 0x044),
    ("worn", "(III)V", 0x048),
    ("unworn", "(III)Z", 0x04C),
    ("used", "(III)Z", 0x050),
    ("cast", "(III)I", 0x054),
    ("cast", "(II)I", 0x058),
    ("cast", "(IIFFF)I", 0x05C),
    ("arrived", "(III)V", 0x060),
    ("created", "(I)V", 0x064),
    ("destroyed", "(II)V", 0x068),
    ("killed", "(III)V", 0x06C),
    ("entered", "(III)V", 0x070),
    ("exited", "(III)V", 0x074),
    ("convended", "(IZI)V", 0x078),
    ("convreached", "(IIIII)V", 0x07C),
    ("beginscene", "(II)V", 0x080),
    ("endscene", "(III)V", 0x084),
    ("buysellended", "(Z)V", 0x088),
    ("buysellquery", "(ZI)Z", 0x08C),
    ("awaken", "(III)V", 0x090),
    ("save", "(I)V", 0x094),
    ("restore", "(I)V", 0x098),
    ("restored", "(I)V", 0x09C),
    ("pathended", "(I)V", 0x0A0),
    ("triggered", "(IIIFFFFI)V", 0x0A4),
    ("advance", "(II)V", 0x0A8),
    ("effectstarted", "(IIII)V", 0x0AC),
    ("effectended", "(IIII)V", 0x0B0),
    ("hit", "(IIFI)V", 0x0B4),
    ("actorcast", "(ILjava/lang/String;III)V", 0x0B8),
    ("convchosen", "(IIIII)V", 0x0BC),
    ("actorfeed", "(IIII)V", 0x0C0),
    ("textended", "(I)V", 0x0C4),
    ("touched", "(III)V", 0x0C8),
    ("keytag", "(III)V", 0x0CC),
    ("soaked", "(IIFIFI)F", 0x0D0),
    ("beginswing", "(IIII)V", 0x0D4),
    ("cancast", "(IIIFFFZ)Z", 0x0D8),
    ("videoended", "(I)V", 0x0DC),
    ("actorworn", "(III)V", 0x0E0),
    ("actorunworn", "(III)Z", 0x0E4),
    ("weatherchanged", "()V", 0x0E8),
    ("actorstill", "(II)V", 0x0EC),
    ("actorunstill", "(II)V", 0x0F0),
    ("stcommand", "(Ljava/lang/String;IFFFF)V", 0x0F4),
    ("canuse", "(III)Z", 0x0F8),
    ("actorcanuse", "(III)Z", 0x0FC),
    ("exitstatechanged", "()V", 0x100),
    ("joined", "(I)V", 0x104),
    ("disconnected", "(I)V", 0x108),
    ("stcommand2", "(Ljava/lang/String;)V", 0x10C),
];

const NATIVE_BINDING_CLASSES: &[(&str, usize)] = &[
    ("CodexActor", 110),
    ("CodexCamera", 11),
    ("Codex", 56),
    ("CodexCollision", 7),
    ("CodexConsole", 5),
    ("CodexThing", 8),
    ("CodexItem", 6),
    ("CodexPlayer", 21),
    ("CodexProjectile", 9),
    ("CodexProp", 3),
    ("CodexQuest", 15),
    ("CodexRegion", 3),
    ("CodexSector", 11),
    ("CodexSequence", 43),
    ("CodexSound", 15),
    ("CodexSystem", 12),
    ("CodexThing", 101),
    ("CodexWorld", 11),
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodexRuntimeSourceScan {
    pub ready: bool,
    pub scripts: usize,
    pub root_scripts: usize,
    pub system_scripts: usize,
    pub single_player_scripts: usize,
    pub multiplayer_scripts: usize,
    pub callbacks: usize,
    pub callbacks_ok: bool,
    pub native_bindings: usize,
    pub native_methods: usize,
    pub native_api_methods: usize,
    pub native_api_classes: usize,
    pub native_static_methods: usize,
    pub native_private_methods: usize,
    pub native_api_sample_ok: bool,
    pub usage_scripts: usize,
    pub usage_scripts_with_native_calls: usize,
    pub usage_scripts_constructing: usize,
    pub usage_constructed_classes: usize,
    pub usage_exact_static_calls: usize,
    pub usage_method_names: usize,
    pub usage_constructor_sites: u32,
    pub usage_static_sites: u32,
    pub usage_member_sites: u32,
    pub usage_unqualified_sites: u32,
    pub usage_sample_ok: bool,
    pub scripts_with_callbacks: usize,
    pub scripts_with_params: usize,
    pub scripts_using_timers: usize,
    pub scripts_capturing_things: usize,
    pub scripts_sample_ok: bool,
}

#[derive(Debug, Clone, Default)]
struct ScriptInfo {
    class_name: String,
    extends_class: String,
    system_script: bool,
    single_player_script: bool,
    multiplayer_script: bool,
    declares_params: bool,
    uses_timers: bool,
    captures_things: bool,
    callbacks: Vec<String>,
}

#[derive(Debug, Clone, Default)]
struct NativeMethodInfo {
    class_name: String,
    method_name: String,
    jni_signature: String,
    static_method: bool,
    private_method: bool,
}

#[derive(Debug, Clone, Default)]
struct NativeApiCatalog {
    methods: Vec<NativeMethodInfo>,
    class_count: usize,
    static_method_count: usize,
    private_method_count: usize,
}

#[derive(Debug, Clone, Default)]
struct ScriptUsageInfo {
    class_name: String,
    constructed_classes: BTreeSet<String>,
    exact_static_calls: BTreeMap<String, u32>,
    method_name_calls: BTreeMap<String, u32>,
    constructor_sites: u32,
    exact_static_sites: u32,
    member_sites: u32,
    unqualified_sites: u32,
}

#[derive(Debug, Clone, Default)]
struct UsageCatalog {
    scripts: Vec<ScriptUsageInfo>,
    constructed_classes: BTreeSet<String>,
    exact_static_call_totals: BTreeMap<String, u32>,
    method_name_call_totals: BTreeMap<String, u32>,
    scripts_with_native_calls: usize,
    scripts_constructing_codex_objects: usize,
    total_constructor_sites: u32,
    total_exact_static_sites: u32,
    total_member_sites: u32,
    total_unqualified_sites: u32,
}

pub fn scan_codex_runtime_source(
    provider: &AssetProvider,
) -> Result<CodexRuntimeSourceScan, DataError> {
    let scripts = load_script_catalog(provider)?;
    let native_api = load_native_api_catalog(provider)?;
    let usage = load_script_usage_catalog(provider, &native_api)?;

    let callbacks_ok = CALLBACKS.len() == CODEX_CALLBACK_COUNT
        && CALLBACKS.first().is_some_and(|item| item.2 == 0x28)
        && CALLBACKS.last().is_some_and(|item| item.2 == 0x10c);
    let native_methods = NATIVE_BINDING_CLASSES
        .iter()
        .map(|(_, count)| *count)
        .sum::<usize>();

    let native_api_sample_ok = native_api.methods.len() == CODEX_NATIVE_METHOD_COUNT
        && native_api.class_count == 17
        && has_native_method(&native_api, "CodexActor", "GetActorType", "()I")
        && has_native_method(&native_api, "CodexCollision", "ThingsInSphere", "([FFI)I")
        && has_native_method(
            &native_api,
            "CodexSequence",
            "ChangeChronicle",
            "(Ljava/lang/String;)V",
        )
        && has_native_method(&native_api, "CodexThing", "SetScale", "(FF)V")
        && has_native_method(&native_api, "CodexThing", "SetScale", "([FF)V")
        && has_native_method(&native_api, "CodexSystem", "GetGameTime", "()I");

    let dark_hunter = usage
        .scripts
        .iter()
        .find(|script| script.class_name == "ClassDarkHunter");
    let click_exit = usage
        .scripts
        .iter()
        .find(|script| script.class_name == "ClickExit");
    let usage_sample_ok = usage.scripts.len() == 300
        && usage.scripts_with_native_calls == 293
        && usage.scripts_constructing_codex_objects == 270
        && usage.constructed_classes.len() == 10
        && usage.exact_static_call_totals.len() == 52
        && usage.method_name_call_totals.len() == 176
        && usage.total_constructor_sites == 1215
        && usage.total_exact_static_sites == 5380
        && usage.total_member_sites == 3005
        && usage.total_unqualified_sites == 1514
        && usage
            .exact_static_call_totals
            .contains_key("CodexSequence.SaveBoolean")
        && usage
            .exact_static_call_totals
            .contains_key("CodexConsole.PrintNLS")
        && dark_hunter.is_some_and(|script| {
            script.constructed_classes.contains("CodexThing")
                && script.method_name_calls.contains_key("SpawnThing")
                && script.method_name_calls.contains_key("AttachThing")
        })
        && click_exit.is_some_and(|script| {
            script.constructed_classes.contains("CodexSound")
                && script.method_name_calls.contains_key("TakeExit")
        });

    let codex_base = scripts.iter().find(|script| script.class_name == "Codex");
    let cnvt = scripts
        .iter()
        .find(|script| script.class_name == "CNVT_3_1");
    let scripts_sample_ok = scripts.len() == 465
        && scripts.iter().filter(|script| script.system_script).count() == 165
        && scripts
            .iter()
            .filter(|script| script.single_player_script)
            .count()
            == 169
        && scripts
            .iter()
            .filter(|script| script.multiplayer_script)
            .count()
            == 26
        && scripts
            .iter()
            .filter(|script| {
                !script.system_script && !script.single_player_script && !script.multiplayer_script
            })
            .count()
            == 105
        && codex_base.is_some_and(|script| script.system_script && script.class_name == "Codex")
        && cnvt.is_some_and(|script| {
            script.single_player_script
                && script.extends_class == "Codex"
                && script.declares_params
                && script.uses_timers
                && script.captures_things
                && script.callbacks.iter().any(|item| item == "beginscene")
                && script.callbacks.iter().any(|item| item == "timer")
        });

    let scan = CodexRuntimeSourceScan {
        ready: callbacks_ok
            && native_methods == CODEX_NATIVE_METHOD_COUNT
            && NATIVE_BINDING_CLASSES.len() == CODEX_NATIVE_REGISTRATION_TABLE_COUNT
            && native_api_sample_ok
            && usage_sample_ok
            && scripts_sample_ok,
        scripts: scripts.len(),
        root_scripts: scripts
            .iter()
            .filter(|script| {
                !script.system_script && !script.single_player_script && !script.multiplayer_script
            })
            .count(),
        system_scripts: scripts.iter().filter(|script| script.system_script).count(),
        single_player_scripts: scripts
            .iter()
            .filter(|script| script.single_player_script)
            .count(),
        multiplayer_scripts: scripts
            .iter()
            .filter(|script| script.multiplayer_script)
            .count(),
        callbacks: CALLBACKS.len(),
        callbacks_ok,
        native_bindings: NATIVE_BINDING_CLASSES.len(),
        native_methods,
        native_api_methods: native_api.methods.len(),
        native_api_classes: native_api.class_count,
        native_static_methods: native_api.static_method_count,
        native_private_methods: native_api.private_method_count,
        native_api_sample_ok,
        usage_scripts: usage.scripts.len(),
        usage_scripts_with_native_calls: usage.scripts_with_native_calls,
        usage_scripts_constructing: usage.scripts_constructing_codex_objects,
        usage_constructed_classes: usage.constructed_classes.len(),
        usage_exact_static_calls: usage.exact_static_call_totals.len(),
        usage_method_names: usage.method_name_call_totals.len(),
        usage_constructor_sites: usage.total_constructor_sites,
        usage_static_sites: usage.total_exact_static_sites,
        usage_member_sites: usage.total_member_sites,
        usage_unqualified_sites: usage.total_unqualified_sites,
        usage_sample_ok,
        scripts_with_callbacks: scripts
            .iter()
            .filter(|script| !script.callbacks.is_empty())
            .count(),
        scripts_with_params: scripts
            .iter()
            .filter(|script| script.declares_params)
            .count(),
        scripts_using_timers: scripts.iter().filter(|script| script.uses_timers).count(),
        scripts_capturing_things: scripts
            .iter()
            .filter(|script| script.captures_things)
            .count(),
        scripts_sample_ok,
    };
    Ok(scan)
}

fn load_script_catalog(provider: &AssetProvider) -> Result<Vec<ScriptInfo>, DataError> {
    let mut scripts = Vec::new();
    for entry in enumerate_asset_tree(provider, "Codex") {
        if entry.directory || !entry.relative_path.to_ascii_lowercase().ends_with(".java") {
            continue;
        }
        let source = read_text(provider, &entry.relative_path)?;
        let mut script = parse_script_source(&source);
        script.system_script = is_system_codex_path(&entry.relative_path);
        script.single_player_script = is_single_player_codex_path(&entry.relative_path);
        script.multiplayer_script = is_multiplayer_codex_path(&entry.relative_path);
        scripts.push(script);
    }
    scripts.sort_by(|left, right| left.class_name.cmp(&right.class_name));
    Ok(scripts)
}

fn load_native_api_catalog(provider: &AssetProvider) -> Result<NativeApiCatalog, DataError> {
    let mut catalog = NativeApiCatalog::default();
    let mut classes = BTreeSet::new();
    for entry in enumerate_asset_tree(provider, "Codex\\System") {
        if entry.directory || !entry.relative_path.to_ascii_lowercase().ends_with(".java") {
            continue;
        }
        let lower = normalize_asset_path(&entry.relative_path);
        if !lower.contains("codex\\system\\codex") {
            continue;
        }
        let source = read_text(provider, &entry.relative_path)?;
        let class_name = parse_class_name(&source).unwrap_or_default();
        if class_name.is_empty() {
            continue;
        }
        for (line_index, line) in source.lines().enumerate() {
            if let Some(method) = parse_declaration_line(line, &class_name, (line_index + 1) as u32)
            {
                if method.static_method {
                    catalog.static_method_count += 1;
                }
                if method.private_method {
                    catalog.private_method_count += 1;
                }
                classes.insert(method.class_name.clone());
                catalog.methods.push(method);
            }
        }
    }
    catalog.class_count = classes.len();
    Ok(catalog)
}

fn load_script_usage_catalog(
    provider: &AssetProvider,
    native_api: &NativeApiCatalog,
) -> Result<UsageCatalog, DataError> {
    let mut catalog = UsageCatalog::default();
    for entry in enumerate_asset_tree(provider, "Codex") {
        if entry.directory
            || !entry.relative_path.to_ascii_lowercase().ends_with(".java")
            || is_system_codex_path(&entry.relative_path)
        {
            continue;
        }
        let source = read_text(provider, &entry.relative_path)?;
        let mut usage = ScriptUsageInfo {
            class_name: parse_class_name(&source).unwrap_or_default(),
            ..Default::default()
        };
        parse_script_usage_source(&source, native_api, &mut usage);

        if !usage.constructed_classes.is_empty() {
            catalog.scripts_constructing_codex_objects += 1;
        }
        if !usage.exact_static_calls.is_empty() || !usage.method_name_calls.is_empty() {
            catalog.scripts_with_native_calls += 1;
        }
        catalog.total_constructor_sites += usage.constructor_sites;
        catalog.total_exact_static_sites += usage.exact_static_sites;
        catalog.total_member_sites += usage.member_sites;
        catalog.total_unqualified_sites += usage.unqualified_sites;
        for class_name in &usage.constructed_classes {
            catalog.constructed_classes.insert(class_name.clone());
        }
        for (key, count) in &usage.exact_static_calls {
            *catalog
                .exact_static_call_totals
                .entry(key.clone())
                .or_default() += count;
        }
        for (name, count) in &usage.method_name_calls {
            *catalog
                .method_name_call_totals
                .entry(name.clone())
                .or_default() += count;
        }
        catalog.scripts.push(usage);
    }
    Ok(catalog)
}

fn parse_script_source(source: &str) -> ScriptInfo {
    let mut script = ScriptInfo {
        class_name: parse_class_name(source).unwrap_or_default(),
        extends_class: parse_extends_class(source).unwrap_or_default(),
        declares_params: source.contains("_params[]") || source.contains("_params []"),
        uses_timers: source.contains("SetTimer("),
        captures_things: source.contains("CaptureThing(") || source.contains("ReleaseCapture("),
        ..Default::default()
    };
    let methods = collect_declared_methods(source);
    if methods.contains("timer") {
        script.uses_timers = true;
    }
    for (name, _, _) in CALLBACKS {
        if methods.contains(*name) {
            script.callbacks.push((*name).to_owned());
        }
    }
    script.callbacks.sort();
    script.callbacks.dedup();
    script
}

fn parse_script_usage_source(
    source: &str,
    native_api: &NativeApiCatalog,
    usage: &mut ScriptUsageInfo,
) {
    let code = strip_java_comments_and_strings(source);
    let native_method_names = native_api
        .methods
        .iter()
        .map(|method| method.method_name.clone())
        .collect::<BTreeSet<_>>();
    let exact_keys = native_api
        .methods
        .iter()
        .map(|method| method_key(&method.class_name, &method.method_name))
        .collect::<BTreeSet<_>>();
    let game_class_names = native_api
        .methods
        .iter()
        .map(|method| method.class_name.clone())
        .collect::<BTreeSet<_>>();

    for class_name in scan_constructor_calls(&code) {
        usage.constructed_classes.insert(class_name);
        usage.constructor_sites += 1;
    }
    for (class_name, method_name) in scan_qualified_calls(&code) {
        let key = method_key(&class_name, &method_name);
        if !exact_keys.contains(&key) {
            continue;
        }
        *usage.exact_static_calls.entry(key).or_default() += 1;
        *usage.method_name_calls.entry(method_name).or_default() += 1;
        usage.exact_static_sites += 1;
    }
    for (receiver, method_name) in scan_member_calls(&code) {
        if receiver.starts_with("Codex") && game_class_names.contains(&receiver) {
            continue;
        }
        if !native_method_names.contains(&method_name) {
            continue;
        }
        *usage.method_name_calls.entry(method_name).or_default() += 1;
        usage.member_sites += 1;
    }
    for method_name in scan_unqualified_calls(&code) {
        if !native_method_names.contains(&method_name) {
            continue;
        }
        *usage.method_name_calls.entry(method_name).or_default() += 1;
        usage.unqualified_sites += 1;
    }
}

fn parse_declaration_line(
    line: &str,
    class_name: &str,
    _source_line: u32,
) -> Option<NativeMethodInfo> {
    let trimmed = line.trim();
    if trimmed.is_empty()
        || trimmed.starts_with("//")
        || !trimmed.contains("native")
        || !trimmed.contains(';')
    {
        return None;
    }
    let open = trimmed.find('(')?;
    let close = trimmed[open..].find(')')? + open;
    let prefix = trimmed[..open].trim();
    let tokens = prefix.split_whitespace().collect::<Vec<_>>();
    if tokens.len() < 4 {
        return None;
    }
    let access = tokens[0];
    if access != "public" && access != "private" && access != "protected" {
        return None;
    }
    let method_name = tokens.last()?.to_string();
    let mut static_method = false;
    let mut native_method = false;
    let mut return_tokens = Vec::new();
    for token in tokens.iter().skip(1).take(tokens.len().saturating_sub(2)) {
        if *token == "static" {
            static_method = true;
        } else if *token == "native" {
            native_method = true;
        } else {
            return_tokens.push(*token);
        }
    }
    if !native_method || return_tokens.is_empty() {
        return None;
    }
    let return_type = normalize_java_type(&return_tokens.join(" "));
    let mut parameter_types = Vec::new();
    for param in split_comma_list(&trimmed[open + 1..close]) {
        if param.trim().is_empty() {
            continue;
        }
        let (param_type, _) = parse_parameter(&param)?;
        parameter_types.push(param_type);
    }
    let mut jni_signature = "(".to_owned();
    for param_type in &parameter_types {
        jni_signature.push_str(&jni_type_signature(param_type));
    }
    jni_signature.push(')');
    jni_signature.push_str(&jni_type_signature(&return_type));
    Some(NativeMethodInfo {
        class_name: class_name.to_owned(),
        method_name,
        jni_signature,
        static_method,
        private_method: access == "private",
    })
}

fn parse_parameter(text: &str) -> Option<(String, String)> {
    let mut tokens = text.split_whitespace().collect::<Vec<_>>();
    if tokens.len() < 2 {
        return None;
    }
    let mut name = tokens.pop()?.to_owned();
    if let Some(stripped) = name.strip_suffix("[]") {
        name = stripped.to_owned();
        tokens.push("[]");
    }
    let type_name = normalize_java_type(&tokens.join(" "));
    (!name.is_empty() && !type_name.is_empty()).then_some((type_name, name))
}

fn normalize_java_type(value: &str) -> String {
    value.chars().filter(|ch| !ch.is_whitespace()).collect()
}

fn jni_type_signature(java_type: &str) -> String {
    let type_name = normalize_java_type(java_type);
    match type_name.as_str() {
        "void" => "V".to_owned(),
        "boolean" => "Z".to_owned(),
        "byte" => "B".to_owned(),
        "char" => "C".to_owned(),
        "short" => "S".to_owned(),
        "int" => "I".to_owned(),
        "long" => "J".to_owned(),
        "float" => "F".to_owned(),
        "double" => "D".to_owned(),
        "String" => "Ljava/lang/String;".to_owned(),
        _ if type_name.ends_with("[]") => {
            format!("[{}", jni_type_signature(&type_name[..type_name.len() - 2]))
        }
        _ => format!("L{type_name};"),
    }
}

fn collect_declared_methods(source: &str) -> BTreeSet<String> {
    let mut methods = BTreeSet::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") || !trimmed.contains('(') || trimmed.ends_with(';') {
            continue;
        }
        let Some(open) = trimmed.find('(') else {
            continue;
        };
        let prefix = trimmed[..open].trim_end();
        let Some(name) = prefix.split_whitespace().last() else {
            continue;
        };
        if is_identifier(name) && !["if", "for", "while", "switch", "catch"].contains(&name) {
            methods.insert(name.to_owned());
        }
    }
    methods
}

fn parse_class_name(source: &str) -> Option<String> {
    let tokens = source.split_whitespace().collect::<Vec<_>>();
    for window in tokens.windows(3) {
        if window[0] == "public" && window[1] == "class" {
            return Some(clean_identifier(window[2]));
        }
    }
    None
}

fn parse_extends_class(source: &str) -> Option<String> {
    let tokens = source.split_whitespace().collect::<Vec<_>>();
    for window in tokens.windows(5) {
        if window[0] == "public" && window[1] == "class" && window[3] == "extends" {
            return Some(clean_identifier(window[4]));
        }
    }
    None
}

fn clean_identifier(value: &str) -> String {
    value.trim_matches(|ch: char| !is_ident_char(ch)).to_owned()
}

fn scan_constructor_calls(code: &str) -> Vec<String> {
    let mut output = Vec::new();
    let bytes = code.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        if !starts_with_word(code, index, "new") {
            index += 1;
            continue;
        }
        let mut cursor = skip_ascii_space(bytes, index + 3);
        let Some((class_name, next)) = parse_identifier_at(code, cursor) else {
            index += 3;
            continue;
        };
        cursor = skip_ascii_space(bytes, next);
        if class_name.starts_with("Codex") && bytes.get(cursor) == Some(&b'(') {
            output.push(class_name);
        }
        index += 3;
    }
    output
}

fn scan_qualified_calls(code: &str) -> Vec<(String, String)> {
    scan_dotted_calls(code)
        .into_iter()
        .filter(|(receiver, _)| receiver.starts_with("Codex"))
        .collect()
}

fn scan_member_calls(code: &str) -> Vec<(String, String)> {
    scan_dotted_calls(code)
}

fn scan_dotted_calls(code: &str) -> Vec<(String, String)> {
    let bytes = code.as_bytes();
    let mut output = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        let Some((receiver, next)) = parse_identifier_at(code, index) else {
            index += 1;
            continue;
        };
        let mut cursor = skip_ascii_space(bytes, next);
        if bytes.get(cursor) != Some(&b'.') {
            index = next;
            continue;
        }
        cursor = skip_ascii_space(bytes, cursor + 1);
        let Some((method, next_method)) = parse_identifier_at(code, cursor) else {
            index = cursor;
            continue;
        };
        cursor = skip_ascii_space(bytes, next_method);
        if bytes.get(cursor) == Some(&b'(') {
            output.push((receiver, method));
        }
        index = next_method;
    }
    output
}

fn scan_unqualified_calls(code: &str) -> Vec<String> {
    let bytes = code.as_bytes();
    let mut output = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        let ident_start = if index == 0 {
            0
        } else if !is_ident_byte(bytes[index]) && bytes[index] != b'.' {
            index + 1
        } else {
            index += 1;
            continue;
        };
        let Some((name, next)) = parse_identifier_no_boundary(code, ident_start) else {
            index += 1;
            continue;
        };
        let cursor = skip_ascii_space(bytes, next);
        if bytes.get(cursor) == Some(&b'(') {
            output.push(name);
            index = cursor + 1;
            continue;
        }
        index += 1;
    }
    output
}

fn parse_identifier_no_boundary(source: &str, index: usize) -> Option<(String, usize)> {
    let bytes = source.as_bytes();
    let first = *bytes.get(index)?;
    if !is_ident_start_byte(first) {
        return None;
    }
    let mut end = index + 1;
    while bytes.get(end).is_some_and(|byte| is_ident_byte(*byte)) {
        end += 1;
    }
    Some((source[index..end].to_owned(), end))
}

fn parse_identifier_at(source: &str, index: usize) -> Option<(String, usize)> {
    let bytes = source.as_bytes();
    let first = *bytes.get(index)?;
    if index > 0 && is_ident_byte(bytes[index - 1]) {
        return None;
    }
    if !is_ident_start_byte(first) {
        return None;
    }
    let mut end = index + 1;
    while bytes.get(end).is_some_and(|byte| is_ident_byte(*byte)) {
        end += 1;
    }
    Some((source[index..end].to_owned(), end))
}

fn starts_with_word(source: &str, index: usize, word: &str) -> bool {
    source[index..].starts_with(word)
        && previous_non_space(source.as_bytes(), index).is_none_or(|ch| !is_ident_byte(ch))
        && source
            .as_bytes()
            .get(index + word.len())
            .is_none_or(|ch| !is_ident_byte(*ch))
}

fn previous_non_space(bytes: &[u8], index: usize) -> Option<u8> {
    let mut cursor = index;
    while cursor > 0 {
        cursor -= 1;
        if !bytes[cursor].is_ascii_whitespace() {
            return Some(bytes[cursor]);
        }
    }
    None
}

fn skip_ascii_space(bytes: &[u8], mut index: usize) -> usize {
    while bytes
        .get(index)
        .is_some_and(|byte| byte.is_ascii_whitespace())
    {
        index += 1;
    }
    index
}

fn is_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    chars.next().is_some_and(is_ident_start) && chars.all(is_ident_char)
}

fn is_ident_start(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphabetic()
}

fn is_ident_char(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphanumeric()
}

fn is_ident_start_byte(byte: u8) -> bool {
    byte == b'_' || byte.is_ascii_alphabetic()
}

fn is_ident_byte(byte: u8) -> bool {
    byte == b'_' || byte.is_ascii_alphanumeric()
}

fn strip_java_comments_and_strings(source: &str) -> String {
    #[derive(Clone, Copy)]
    enum State {
        Normal,
        LineComment,
        BlockComment,
        StringLiteral,
        CharLiteral,
    }

    let mut output = String::with_capacity(source.len());
    let mut state = State::Normal;
    let mut escaped = false;
    let bytes = source.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        let ch = bytes[index] as char;
        let next = bytes.get(index + 1).map_or('\0', |byte| *byte as char);
        match state {
            State::Normal => {
                if ch == '/' && next == '/' {
                    output.push(' ');
                    output.push(' ');
                    index += 1;
                    state = State::LineComment;
                } else if ch == '/' && next == '*' {
                    output.push(' ');
                    output.push(' ');
                    index += 1;
                    state = State::BlockComment;
                } else if ch == '"' {
                    output.push(' ');
                    state = State::StringLiteral;
                    escaped = false;
                } else if ch == '\'' {
                    output.push(' ');
                    state = State::CharLiteral;
                    escaped = false;
                } else {
                    output.push(ch);
                }
            }
            State::LineComment => {
                if ch == '\n' {
                    output.push('\n');
                    state = State::Normal;
                } else {
                    output.push(' ');
                }
            }
            State::BlockComment => {
                if ch == '*' && next == '/' {
                    output.push(' ');
                    output.push(' ');
                    index += 1;
                    state = State::Normal;
                } else {
                    output.push(if ch == '\n' { '\n' } else { ' ' });
                }
            }
            State::StringLiteral => {
                output.push(if ch == '\n' { '\n' } else { ' ' });
                if !escaped && ch == '"' {
                    state = State::Normal;
                }
                escaped = !escaped && ch == '\\';
                if ch != '\\' {
                    escaped = false;
                }
            }
            State::CharLiteral => {
                output.push(if ch == '\n' { '\n' } else { ' ' });
                if !escaped && ch == '\'' {
                    state = State::Normal;
                }
                escaped = !escaped && ch == '\\';
                if ch != '\\' {
                    escaped = false;
                }
            }
        }
        index += 1;
    }
    output
}

fn has_native_method(
    catalog: &NativeApiCatalog,
    class_name: &str,
    method_name: &str,
    signature: &str,
) -> bool {
    catalog.methods.iter().any(|method| {
        method.class_name == class_name
            && method.method_name == method_name
            && method.jni_signature == signature
    })
}

fn method_key(class_name: &str, method_name: &str) -> String {
    format!("{class_name}.{method_name}")
}

fn split_comma_list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(|item| item.trim().to_owned())
        .collect()
}

fn read_text(provider: &AssetProvider, path: &str) -> Result<String, DataError> {
    let blob = provider.open(path, AssetClass::Misc)?;
    Ok(String::from_utf8_lossy(&blob.bytes).into_owned())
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

fn is_system_codex_path(path: &str) -> bool {
    normalize_asset_path(path).starts_with("codex\\system\\")
}

fn is_single_player_codex_path(path: &str) -> bool {
    normalize_asset_path(path).starts_with("codex\\sp\\")
}

fn is_multiplayer_codex_path(path: &str) -> bool {
    normalize_asset_path(path).starts_with("codex\\mp\\")
}
#[cfg(test)]
mod callback_signature_tests {
    use super::CALLBACKS;

    #[test]
    fn actorcast_matches_native_callback_signature() {
        assert!(
            CALLBACKS
                .iter()
                .any(|entry| { *entry == ("actorcast", "(ILjava/lang/String;III)V", 0x0B8) })
        );
    }
}
