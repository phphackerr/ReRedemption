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
    /// Handle of the scene's `thing_index`-th thing.
    pub fn thing_handle(&self, thing_index: usize) -> u32 {
        self.thing_handles
            .get(thing_index)
            .copied()
            .unwrap_or_else(|| thing_handle_from_index(thing_index))
    }

    /// Numbers the scene's things on from `base`, so they do not collide with those of scenes
    /// loaded before it.
    pub fn rebase_thing_handles(&mut self, base: u32) {
        self.assign_thing_handles(
            (0..self.thing_count)
                .map(|index| thing_handle_from_index(index).saturating_add(base))
                .collect(),
        );
    }

    /// Gives the scene's things the guids `handles` lists, by index.
    pub fn assign_thing_handles(&mut self, handles: Vec<u32>) {
        self.thing_handles = handles;
        let handle = |plan: &Self, index| plan.thing_handle(index);
        let handles: Vec<u32> = (0..self.thing_count).map(|i| handle(self, i)).collect();
        let of = |index: usize| {
            handles
                .get(index)
                .copied()
                .unwrap_or_else(|| thing_handle_from_index(index))
        };
        for binding in &mut self.cast_id_bindings {
            binding.thing_handle = of(binding.thing_index);
        }
        for binding in &mut self.script_bindings {
            binding.thing_handle = of(binding.thing_index);
            for arg in &mut binding.constructor_args {
                if let CodexSceneConstructorArg::SceneThing {
                    thing_index,
                    thing_handle,
                    ..
                } = arg
                {
                    *thing_handle = of(*thing_index);
                }
            }
        }
    }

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
