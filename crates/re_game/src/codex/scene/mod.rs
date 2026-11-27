use crate::codex::host::{
    CodexHostValue, CodexTypeInfo, CodexValueKind, RuntimeThingKind, RuntimeTimerEntry,
    default_host_value_for_type, parse_codex_method_descriptor,
};
use crate::{CodexScriptExit, CodexScriptInvocation, CodexScriptRuntime, DataError};
use re_assets::{AssetClass, AssetProvider, mount_default_game_data};
use re_codex::runtime_source::CALLBACKS;
use re_formats::{NsdCodexParam, NsdScene, NsdThing, parse_nsd};
use re_scene::templates::thing_handle_from_index;
use std::collections::BTreeSet;
use std::path::Path;

mod bindings;
mod callbacks;
mod session;
mod timers;

pub use bindings::*;
pub use callbacks::*;
pub use session::*;
pub use timers::*;

impl CodexSceneScriptPlan {
    pub fn callback_binding_count(&self) -> usize {
        self.script_bindings
            .iter()
            .filter(|binding| !binding.callbacks.is_empty())
            .count()
    }

    pub fn callback_count(&self) -> usize {
        self.script_bindings
            .iter()
            .map(|binding| binding.callbacks.len())
            .sum()
    }
}

impl CodexSceneTimer {
    pub fn params(&self) -> [f32; 4] {
        [
            f32::from_bits(self.param_bits[0]),
            f32::from_bits(self.param_bits[1]),
            f32::from_bits(self.param_bits[2]),
            f32::from_bits(self.param_bits[3]),
        ]
    }

    pub(crate) fn callback_args(&self) -> [CodexHostValue; 5] {
        [
            CodexHostValue::Int(self.timer_id),
            CodexHostValue::FloatBits(self.param_bits[0]),
            CodexHostValue::FloatBits(self.param_bits[1]),
            CodexHostValue::FloatBits(self.param_bits[2]),
            CodexHostValue::FloatBits(self.param_bits[3]),
        ]
    }
}

#[cfg(test)]
mod tests;
