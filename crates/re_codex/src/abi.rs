//! Script host ABI: values, calls, the host trait and the host-method catalog.

use crate::exec::{LoadedClass, load_codex_classes};
use re_assets::{AssetProvider, DataError};
use re_formats::{JavaClassFile, JavaClassMethod};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodexValueKind {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodexHostValue {
    Void,
    Boolean(bool),
    Int(i32),
    Long(i64),
    FloatBits(u32),
    DoubleBits(u64),
    Object(u32),
    Array(u32),
    FloatArray3([u32; 3]),
    FloatArray3Handle(u32, [u32; 3]),
    Null,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodexNativeOutcome {
    Returned(CodexHostValue),
    Unimplemented,
    Fault,
}

#[derive(Debug, Clone, Copy)]
pub struct CodexNativeCall<'a> {
    pub class_name: &'a str,
    pub method_name: &'a str,
    pub descriptor: &'a str,
    pub static_method: bool,
    pub args: &'a [CodexHostValue],
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NativeMethodAbi {
    pub id: u16,
    pub class_name: String,
    pub method_name: String,
    pub descriptor: String,
    pub static_method: bool,
    pub private_method: bool,
    pub parameters: Vec<CodexTypeInfo>,
    pub return_type: CodexTypeInfo,
    pub parameter_slot_count: u32,
    pub local_argument_slot_count: u32,
    pub parsed: bool,
}

impl NativeMethodAbi {
    pub fn local_argument_value_count(&self) -> usize {
        self.parameters.len() + if self.static_method { 0 } else { 1 }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodexNativeCatalog {
    pub methods: Vec<NativeMethodAbi>,
    pub duplicate_method_count: usize,
    pub method_indices: BTreeMap<String, usize>,
}

impl CodexNativeCatalog {
    pub fn lookup(
        &self,
        class_name: &str,
        method_name: &str,
        descriptor: &str,
    ) -> Option<&NativeMethodAbi> {
        let key = native_method_key(class_name, method_name, descriptor);
        self.method_indices
            .get(&key)
            .and_then(|&index| self.methods.get(index))
    }

    pub fn unique_method_count(&self) -> usize {
        self.method_indices.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptCallbackTarget {
    pub script_guid: i32,
    pub class_name: String,
    pub capture_id: i32,
}

impl CodexNativeOutcomeInspect for CodexNativeOutcome {
    fn inspect_faults(self, host: &mut StubCodexHost) -> Self {
        match self {
            CodexNativeOutcome::Fault => host.fault_calls += 1,
            CodexNativeOutcome::Unimplemented => host.unimplemented_calls += 1,
            CodexNativeOutcome::Returned(_) => {}
        }
        self
    }
}

pub trait CodexNativeOutcomeInspect {
    fn inspect_faults(self, host: &mut StubCodexHost) -> Self;
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodexTypeInfo {
    pub kind: Option<CodexValueKind>,
    pub class_name: String,
    pub slot_count: u32,
}

pub fn default_host_value_for_type(value_type: &CodexTypeInfo) -> Option<CodexHostValue> {
    match value_type.kind? {
        CodexValueKind::Void => Some(CodexHostValue::Void),
        CodexValueKind::Boolean => Some(CodexHostValue::Boolean(false)),
        CodexValueKind::Byte
        | CodexValueKind::Char
        | CodexValueKind::Short
        | CodexValueKind::Int => Some(CodexHostValue::Int(0)),
        CodexValueKind::Long => Some(CodexHostValue::Long(0)),
        CodexValueKind::Float => Some(CodexHostValue::FloatBits(0.0f32.to_bits())),
        CodexValueKind::Double => Some(CodexHostValue::DoubleBits(0.0f64.to_bits())),
        CodexValueKind::Object | CodexValueKind::Array => Some(CodexHostValue::Null),
    }
}

pub fn build_codex_native_catalog(
    provider: &AssetProvider,
) -> Result<CodexNativeCatalog, DataError> {
    let classes = load_codex_classes(provider)?;
    Ok(build_codex_native_catalog_from_classes(&classes))
}

pub fn build_codex_native_catalog_from_game_class_files<'a>(
    classes: impl IntoIterator<Item = &'a JavaClassFile>,
) -> CodexNativeCatalog {
    build_codex_native_catalog_from_class_files(classes)
}

pub fn build_codex_native_catalog_from_classes(classes: &[LoadedClass]) -> CodexNativeCatalog {
    build_codex_native_catalog_from_class_files(
        classes
            .iter()
            .filter(|loaded| loaded.game_class)
            .map(|loaded| &loaded.class),
    )
}

pub fn build_codex_native_catalog_from_class_files<'a>(
    classes: impl IntoIterator<Item = &'a JavaClassFile>,
) -> CodexNativeCatalog {
    let mut methods = Vec::new();
    let mut method_indices = BTreeMap::new();
    let mut duplicate_method_count = 0usize;

    for class in classes {
        for method in &class.methods {
            if !method.native_method {
                continue;
            }
            let key = native_method_key(&class.class_name, &method.name, &method.descriptor);
            if method_indices.contains_key(&key) {
                duplicate_method_count += 1;
            } else {
                method_indices.insert(key, methods.len());
            }
            methods.push(build_native_method_abi(methods.len() as u16, class, method));
        }
    }

    CodexNativeCatalog {
        methods,
        duplicate_method_count,
        method_indices,
    }
}

pub fn build_native_method_abi(
    id: u16,
    class: &JavaClassFile,
    method: &JavaClassMethod,
) -> NativeMethodAbi {
    let descriptor = parse_codex_method_descriptor(&method.descriptor);
    let parameter_slot_count = descriptor
        .as_ref()
        .map_or(0, |descriptor| descriptor.parameter_slot_count);
    let local_argument_slot_count = parameter_slot_count + if method.static_method { 0 } else { 1 };
    NativeMethodAbi {
        id,
        class_name: class.class_name.clone(),
        method_name: method.name.clone(),
        descriptor: method.descriptor.clone(),
        static_method: method.static_method,
        private_method: method.access_flags & 0x0002 != 0,
        parameter_slot_count,
        local_argument_slot_count,
        parameters: descriptor
            .as_ref()
            .map_or_else(Vec::new, |descriptor| descriptor.parameters.clone()),
        return_type: descriptor
            .as_ref()
            .map_or_else(CodexTypeInfo::default, |descriptor| {
                descriptor.return_type.clone()
            }),
        parsed: descriptor.is_some(),
    }
}

pub fn native_method_key(class_name: &str, method_name: &str, descriptor: &str) -> String {
    format!("{class_name}\0{method_name}\0{descriptor}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexMethodDescriptor {
    pub parameters: Vec<CodexTypeInfo>,
    pub return_type: CodexTypeInfo,
    pub parameter_slot_count: u32,
}

pub fn parse_codex_method_descriptor(descriptor: &str) -> Option<CodexMethodDescriptor> {
    let bytes = descriptor.as_bytes();
    if bytes.first() != Some(&b'(') {
        return None;
    }

    let mut offset = 1usize;
    let mut parameters = Vec::new();
    let mut parameter_slot_count = 0u32;
    while offset < bytes.len() && bytes[offset] != b')' {
        let parameter = parse_type_descriptor(descriptor, &mut offset, false)?;
        parameter_slot_count += parameter.slot_count;
        parameters.push(parameter);
    }
    if offset >= bytes.len() || bytes[offset] != b')' {
        return None;
    }
    offset += 1;
    let return_type = parse_type_descriptor(descriptor, &mut offset, true)?;
    (offset == bytes.len()).then_some(CodexMethodDescriptor {
        parameters,
        return_type,
        parameter_slot_count,
    })
}

pub fn parse_type_descriptor(
    descriptor: &str,
    offset: &mut usize,
    allow_void: bool,
) -> Option<CodexTypeInfo> {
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

    if dimensions > 0 {
        if bytes[*offset] == b'L' {
            read_object_descriptor(descriptor, offset)?;
        } else if matches!(
            bytes[*offset] as char,
            'Z' | 'B' | 'C' | 'S' | 'I' | 'J' | 'F' | 'D'
        ) {
            *offset += 1;
        } else {
            return None;
        }
        return Some(CodexTypeInfo {
            kind: Some(CodexValueKind::Array),
            class_name: String::new(),
            slot_count: 1,
        });
    }

    match bytes[*offset] as char {
        'V' if allow_void => primitive(offset, CodexValueKind::Void, 0),
        'Z' => primitive(offset, CodexValueKind::Boolean, 1),
        'B' => primitive(offset, CodexValueKind::Byte, 1),
        'C' => primitive(offset, CodexValueKind::Char, 1),
        'S' => primitive(offset, CodexValueKind::Short, 1),
        'I' => primitive(offset, CodexValueKind::Int, 1),
        'J' => primitive(offset, CodexValueKind::Long, 2),
        'F' => primitive(offset, CodexValueKind::Float, 1),
        'D' => primitive(offset, CodexValueKind::Double, 2),
        'L' => {
            let class_name = read_object_descriptor(descriptor, offset)?;
            Some(CodexTypeInfo {
                kind: Some(CodexValueKind::Object),
                class_name,
                slot_count: 1,
            })
        }
        _ => None,
    }
}

pub fn primitive(
    offset: &mut usize,
    kind: CodexValueKind,
    slot_count: u32,
) -> Option<CodexTypeInfo> {
    *offset += 1;
    Some(CodexTypeInfo {
        kind: Some(kind),
        class_name: String::new(),
        slot_count,
    })
}

pub fn read_object_descriptor(descriptor: &str, offset: &mut usize) -> Option<String> {
    let class_start = offset.checked_add(1)?;
    let class_end = descriptor[class_start..].find(';')? + class_start;
    if class_end == class_start {
        return None;
    }
    *offset = class_end + 1;
    Some(descriptor[class_start..class_end].to_owned())
}

/// The game API scripts call into, plus the few hooks the interpreter needs
/// while running a host call.
pub trait CodexHost {
    fn call_native(&mut self, call: CodexNativeCall<'_>) -> CodexNativeOutcome;

    fn script_callback_targets_for_thing(
        &self,
        _thing_guid: i32,
        _callback_name: &str,
    ) -> Vec<ScriptCallbackTarget> {
        Vec::new()
    }

    fn item_inventory_removal_context(&self, _item_guid: i32) -> Option<(i32, bool, bool)> {
        None
    }

    fn actor_damage_blocked(&self, _actor_guid: i32, _damage_type: i32) -> Option<bool> {
        None
    }

    /// Soak for one hit on `actor_guid`.
    ///
    /// `None`: the host has no soak data, so the damage call is passed through
    /// untouched. `Some(None)`: the actor has no soak for this damage type and no
    /// rolls are drawn. `Some(Some(amount))`: the absorbed amount.
    fn actor_damage_soak_roll(
        &mut self,
        _actor_guid: i32,
        _damage_type: i32,
    ) -> Option<Option<f32>> {
        None
    }

    /// Registers a string constant under `handle` so scripts can resolve it.
    fn register_string(&mut self, _handle: u32, _value: String) {}

    /// Text of the string `handle` names. `None` when the host keeps no string text.
    fn string_text(&self, _handle: u32) -> Option<String> {
        None
    }

    /// Makes `value` a string scripts can pass to natives and returns its handle. `None`
    /// when the host keeps no string text.
    fn intern_string(&mut self, _value: String) -> Option<u32> {
        None
    }

    /// Told of a script method that could not be run to its end.
    fn script_broke_off(&mut self, _method: &str, _how: &str) {}

    /// The next number of the stream scripts draw from, from 0 up to but not including 1.
    fn next_script_random(&mut self) -> f64 {
        0.5
    }

    /// A copy whose random streams no longer advance together with `self`.
    fn detached_clone(&self) -> Self
    where
        Self: Sized + Clone,
    {
        self.clone()
    }
}

#[derive(Debug, Clone, Default)]
pub struct StubCodexHost {
    /// Copies of the host share it.
    catalog: std::sync::Arc<CodexNativeCatalog>,
    pub calls: usize,
    pub unimplemented_calls: usize,
    pub fault_calls: usize,
}

impl StubCodexHost {
    pub fn new(catalog: CodexNativeCatalog) -> Self {
        Self {
            catalog: catalog.into(),
            calls: 0,
            unimplemented_calls: 0,
            fault_calls: 0,
        }
    }

    pub fn catalog(&self) -> &CodexNativeCatalog {
        &self.catalog
    }

    pub fn call_by_id(&mut self, method_id: u16, args: &[CodexHostValue]) -> CodexNativeOutcome {
        self.calls += 1;
        let Some(method) = self.catalog.methods.get(method_id as usize) else {
            self.unimplemented_calls += 1;
            return CodexNativeOutcome::Unimplemented;
        };
        dispatch_stub(method, args).inspect_faults(self)
    }
}

impl CodexHost for StubCodexHost {
    fn call_native(&mut self, call: CodexNativeCall<'_>) -> CodexNativeOutcome {
        self.calls += 1;
        let Some(method) = self
            .catalog
            .lookup(call.class_name, call.method_name, call.descriptor)
        else {
            self.unimplemented_calls += 1;
            return CodexNativeOutcome::Unimplemented;
        };
        if method.static_method != call.static_method {
            self.fault_calls += 1;
            return CodexNativeOutcome::Fault;
        }
        dispatch_stub(method, call.args).inspect_faults(self)
    }
}

pub fn dispatch_stub(method: &NativeMethodAbi, args: &[CodexHostValue]) -> CodexNativeOutcome {
    if !method.parsed || args.len() != method.local_argument_value_count() {
        return CodexNativeOutcome::Fault;
    }
    match default_host_value_for_type(&method.return_type) {
        Some(value) => CodexNativeOutcome::Returned(value),
        None => CodexNativeOutcome::Fault,
    }
}
