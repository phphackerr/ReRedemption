use crate::abi::{
    CodexHost, CodexHostValue, CodexNativeCall, CodexNativeCatalog, CodexNativeOutcome,
    CodexTypeInfo, CodexValueKind, build_codex_native_catalog_from_game_class_files,
    parse_codex_method_descriptor,
};
use re_assets::DataError;
use re_assets::{AssetClass, AssetDirectoryEntry, AssetProvider};
use re_core::normalize_asset_path;
use re_formats::{
    JavaClassFile, JavaClassMethod, JavaConstantPoolEntry, JavaConstantPoolTag,
    java_constant_utf8_at, parse_java_classfile,
};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

mod classes;
mod errors;
mod frames;
mod host_calls;
mod interpreter;
mod java_runtime;
mod objects;
mod synthetic;

pub use classes::*;
pub use errors::*;
pub(crate) use frames::*;
pub use host_calls::*;
pub use interpreter::*;
pub(crate) use java_runtime::*;
pub use objects::*;
pub use synthetic::*;

impl VmFrame {
    pub(crate) fn push(&mut self, value: VmValue) {
        self.stack.push(value);
    }

    pub(crate) fn pop_int(&mut self) -> Option<i32> {
        match self.stack.pop()? {
            VmValue::Int(value) => Some(value),
            VmValue::Long(value) => Some(value as i32),
            VmValue::Float(value) => Some(value as i32),
            VmValue::Double(value) => Some(value as i32),
            VmValue::Unknown => Some(0),
            VmValue::Null | VmValue::Object(_) | VmValue::Array(_) => None,
        }
    }

    pub(crate) fn pop_long(&mut self) -> Option<i64> {
        match self.stack.pop()? {
            VmValue::Long(value) => Some(value),
            VmValue::Int(value) => Some(i64::from(value)),
            VmValue::Unknown => Some(0),
            VmValue::Float(_)
            | VmValue::Double(_)
            | VmValue::Null
            | VmValue::Object(_)
            | VmValue::Array(_) => None,
        }
    }

    pub(crate) fn pop_float(&mut self) -> Option<f32> {
        match self.stack.pop()? {
            VmValue::Float(value) => Some(value),
            VmValue::Double(value) => Some(value as f32),
            VmValue::Int(value) => Some(value as f32),
            VmValue::Unknown => Some(0.0),
            VmValue::Long(_) | VmValue::Null | VmValue::Object(_) | VmValue::Array(_) => None,
        }
    }

    pub(crate) fn pop_double(&mut self) -> Option<f64> {
        match self.stack.pop()? {
            VmValue::Double(value) => Some(value),
            VmValue::Float(value) => Some(f64::from(value)),
            VmValue::Int(value) => Some(f64::from(value)),
            VmValue::Unknown => Some(0.0),
            VmValue::Long(_) | VmValue::Null | VmValue::Object(_) | VmValue::Array(_) => None,
        }
    }

    pub(crate) fn pop_reference(&mut self) -> Option<VmValue> {
        match self.stack.pop()? {
            value @ (VmValue::Null | VmValue::Object(_) | VmValue::Array(_) | VmValue::Unknown) => {
                Some(value)
            }
            VmValue::Int(_) | VmValue::Long(_) | VmValue::Float(_) | VmValue::Double(_) => None,
        }
    }

    pub(crate) fn pop_array_id(&mut self) -> Option<u32> {
        match self.stack.pop()? {
            VmValue::Array(id) | VmValue::Object(id) => Some(id),
            VmValue::Null | VmValue::Unknown => Some(0),
            VmValue::Int(_) | VmValue::Long(_) | VmValue::Float(_) | VmValue::Double(_) => None,
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod replay;
