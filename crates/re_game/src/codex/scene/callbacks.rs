//! Callback dispatch into script instances.

use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexSceneCallback {
    pub name: String,
    pub descriptor: String,
    pub(crate) table_offset: u32,
}

pub(crate) fn callbacks_for_class(
    runtime: &CodexScriptRuntime,
    class_name: &str,
) -> Vec<CodexSceneCallback> {
    CALLBACKS
        .iter()
        .filter(|(name, descriptor, _)| runtime.has_method(class_name, name, descriptor))
        .map(|(name, descriptor, table_offset)| CodexSceneCallback {
            name: (*name).to_owned(),
            descriptor: (*descriptor).to_owned(),
            table_offset: *table_offset,
        })
        .collect()
}

impl CodexSceneRuntime {
    pub fn callback_count(&self) -> usize {
        self.instances
            .iter()
            .map(|instance| instance.binding.callbacks.len())
            .sum()
    }

    pub(crate) fn invoke_callback(
        &mut self,
        runtime: &mut CodexScriptRuntime,
        instance_index: usize,
        callback_name: &str,
        args: &[CodexHostValue],
    ) -> Option<CodexScriptInvocation> {
        let instance = self.instances.get(instance_index)?;
        let callback = instance
            .binding
            .callbacks
            .iter()
            .find(|callback| callback.name == callback_name)?;
        runtime.invoke_instance(
            &instance.binding.class_name,
            &callback.name,
            &callback.descriptor,
            instance.script_handle,
            args,
        )
    }

    pub(crate) fn invoke_callback_with_default_args(
        &mut self,
        runtime: &mut CodexScriptRuntime,
        instance_index: usize,
        callback_name: &str,
    ) -> Option<CodexScriptInvocation> {
        let instance = self.instances.get(instance_index)?;
        let callback = instance
            .binding
            .callbacks
            .iter()
            .find(|callback| callback.name == callback_name)?;
        let args = default_args_for_descriptor(&callback.descriptor)?;
        self.invoke_callback(runtime, instance_index, callback_name, &args)
    }
}

impl CodexSceneSession {
    pub(crate) fn invoke_callback_with_default_args(
        &mut self,
        instance_index: usize,
        callback_name: &str,
    ) -> Option<CodexScriptInvocation> {
        self.scene_runtime.invoke_callback_with_default_args(
            &mut self.script_runtime,
            instance_index,
            callback_name,
        )
    }

    pub fn invoke_all_callbacks_with_default_args(
        &mut self,
        callback_name: &str,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let indices = self
            .scene_runtime
            .instances
            .iter()
            .enumerate()
            .filter_map(|(index, instance)| {
                instance
                    .binding
                    .callbacks
                    .iter()
                    .any(|callback| callback.name == callback_name)
                    .then_some(index)
            })
            .collect::<Vec<_>>();
        indices
            .into_iter()
            .filter_map(|index| {
                self.invoke_callback_with_default_args(index, callback_name)
                    .map(|result| (index, result))
            })
            .collect()
    }

    /// Calls `callback_name` on every script of the scene that has it.
    pub fn invoke_callbacks_with_args(
        &mut self,
        callback_name: &str,
        args: &[CodexHostValue],
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let indices = self
            .scene_runtime
            .instances
            .iter()
            .enumerate()
            .filter_map(|(index, instance)| {
                instance
                    .binding
                    .callbacks
                    .iter()
                    .any(|callback| callback.name == callback_name)
                    .then_some(index)
            })
            .collect::<Vec<_>>();
        indices
            .into_iter()
            .filter_map(|index| {
                self.scene_runtime
                    .invoke_callback(&mut self.script_runtime, index, callback_name, args)
                    .map(|result| (index, result))
            })
            .collect()
    }

    pub(crate) fn invoke_callbacks_for_thing_with_args(
        &mut self,
        thing_handle: u32,
        callback_name: &str,
        args: &[CodexHostValue],
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let indices = self
            .scene_runtime
            .instances
            .iter()
            .enumerate()
            .filter_map(|(index, instance)| {
                (instance.binding.thing_handle == thing_handle
                    && instance
                        .binding
                        .callbacks
                        .iter()
                        .any(|callback| callback.name == callback_name))
                .then_some(index)
            })
            .collect::<Vec<_>>();
        indices
            .into_iter()
            .filter_map(|index| {
                self.scene_runtime
                    .invoke_callback(&mut self.script_runtime, index, callback_name, args)
                    .map(|result| (index, result))
            })
            .collect()
    }

    pub fn capture_count(&self) -> usize {
        self.script_runtime.host().capture_count()
    }

    pub fn worn(
        &mut self,
        item_handle: u32,
        wearer_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        self.invoke_item_actor_callback(item_handle, "worn", wearer_guid)
    }

    pub(crate) fn unworn(
        &mut self,
        item_handle: u32,
        wearer_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(item_guid) = i32::try_from(item_handle).ok() else {
            return Vec::new();
        };
        let mut invocations = Vec::new();
        let args = |capture_id| {
            vec![
                CodexHostValue::Int(item_guid),
                CodexHostValue::Int(wearer_guid),
                CodexHostValue::Int(capture_id),
            ]
        };

        for index in self.thing_direct_callback_targets(item_handle, "unworn") {
            let Some(result) = self.scene_runtime.invoke_callback(
                &mut self.script_runtime,
                index,
                "unworn",
                &args(0),
            ) else {
                continue;
            };
            let rejected = matches!(
                result.return_value,
                Some(CodexHostValue::Boolean(false) | CodexHostValue::Int(0))
            );
            invocations.push((index, result));
            if rejected {
                return invocations;
            }
        }

        // Captures are checked for the unworn callback but the worn callback is
        // dispatched, mirroring the actor-side actorunworn slot alias.
        for (index, capture_id) in self.thing_capture_callback_targets_only(item_handle, "unworn") {
            if let Some(result) = self.scene_runtime.invoke_callback(
                &mut self.script_runtime,
                index,
                "worn",
                &args(capture_id),
            ) {
                invocations.push((index, result));
            }
        }
        invocations
    }

    pub(crate) fn actor_worn(
        &mut self,
        actor_handle: u32,
        item_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        self.invoke_actor_item_callback(actor_handle, "actorworn", item_guid)
    }

    pub(crate) fn actor_unworn(
        &mut self,
        actor_handle: u32,
        item_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(actor_guid) = i32::try_from(actor_handle).ok() else {
            return Vec::new();
        };
        let mut invocations = Vec::new();
        let args = |capture_id| {
            vec![
                CodexHostValue::Int(actor_guid),
                CodexHostValue::Int(item_guid),
                CodexHostValue::Int(capture_id),
            ]
        };

        for index in self.thing_direct_callback_targets(actor_handle, "actorunworn") {
            let Some(result) = self.scene_runtime.invoke_callback(
                &mut self.script_runtime,
                index,
                "actorunworn",
                &args(0),
            ) else {
                continue;
            };
            let rejected = matches!(
                result.return_value,
                Some(CodexHostValue::Boolean(false) | CodexHostValue::Int(0))
            );
            invocations.push((index, result));
            if rejected {
                return invocations;
            }
        }

        // Captures are checked for actorunworn but actorworn is then dispatched.
        // Keep that asymmetry intact.
        for (index, capture_id) in
            self.thing_capture_callback_targets_only(actor_handle, "actorunworn")
        {
            if let Some(result) = self.scene_runtime.invoke_callback(
                &mut self.script_runtime,
                index,
                "actorworn",
                &args(capture_id),
            ) {
                invocations.push((index, result));
            }
        }
        invocations
    }

    pub(crate) fn invoke_script_direct_callback<const N: usize>(
        &mut self,
        script_guid: i32,
        callback_name: &str,
        args: [i32; N],
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(script_handle) = u32::try_from(script_guid).ok() else {
            return Vec::new();
        };
        let values = args.map(CodexHostValue::Int);
        let indices = self
            .scene_runtime
            .instances
            .iter()
            .enumerate()
            .filter_map(|(index, instance)| {
                (instance.script_handle == script_handle
                    && instance
                        .binding
                        .callbacks
                        .iter()
                        .any(|callback| callback.name == callback_name))
                .then_some(index)
            })
            .collect::<Vec<_>>();
        indices
            .into_iter()
            .filter_map(|index| {
                self.scene_runtime
                    .invoke_callback(&mut self.script_runtime, index, callback_name, &values)
                    .map(|result| (index, result))
            })
            .collect()
    }

    pub(crate) fn invoke_item_actor_callback(
        &mut self,
        item_handle: u32,
        callback_name: &str,
        actor_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(item_guid) = i32::try_from(item_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_callback(item_handle, callback_name, |capture_id| {
            vec![
                CodexHostValue::Int(item_guid),
                CodexHostValue::Int(actor_guid),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn invoke_actor_item_callback(
        &mut self,
        actor_handle: u32,
        callback_name: &str,
        item_guid: i32,
    ) -> Vec<(usize, CodexScriptInvocation)> {
        let Some(actor_guid) = i32::try_from(actor_handle).ok() else {
            return Vec::new();
        };
        self.invoke_thing_capture_callback(actor_handle, callback_name, |capture_id| {
            vec![
                CodexHostValue::Int(actor_guid),
                CodexHostValue::Int(item_guid),
                CodexHostValue::Int(capture_id),
            ]
        })
    }

    pub(crate) fn thing_capture_callback_targets(
        &self,
        thing_handle: u32,
        callback_name: &str,
    ) -> Vec<(usize, i32)> {
        self.thing_direct_callback_targets(thing_handle, callback_name)
            .into_iter()
            .map(|index| (index, 0))
            .chain(self.thing_capture_callback_targets_only(thing_handle, callback_name))
            .collect()
    }

    pub(crate) fn thing_direct_callback_targets(
        &self,
        thing_handle: u32,
        callback_name: &str,
    ) -> BTreeSet<usize> {
        let Some(thing_guid) = i32::try_from(thing_handle).ok() else {
            return BTreeSet::new();
        };
        let direct_script_guids = self
            .script_runtime
            .host()
            .direct_script_guids_for_thing_callback(thing_guid, callback_name)
            .into_iter()
            .filter_map(|guid| u32::try_from(guid).ok())
            .collect::<BTreeSet<_>>();
        self.scene_runtime
            .instances
            .iter()
            .enumerate()
            .filter_map(|(index, instance)| {
                let authored_direct = instance.binding.thing_index != usize::MAX
                    && instance.binding.thing_handle == thing_handle
                    && instance
                        .binding
                        .callbacks
                        .iter()
                        .any(|callback| callback.name == callback_name);
                let dynamic_direct = instance.binding.thing_index == usize::MAX
                    && direct_script_guids.contains(&instance.script_handle);
                (authored_direct || dynamic_direct).then_some(index)
            })
            .collect()
    }

    pub(crate) fn thing_capture_callback_targets_only(
        &self,
        thing_handle: u32,
        callback_name: &str,
    ) -> BTreeSet<(usize, i32)> {
        let Some(thing_guid) = i32::try_from(thing_handle).ok() else {
            return BTreeSet::new();
        };
        let mut capture_targets = BTreeSet::new();

        for capture in self
            .script_runtime
            .host()
            .capture_entries_for_thing(thing_guid)
        {
            let Some(script_handle) = u32::try_from(capture.script_guid).ok() else {
                continue;
            };
            let Some((index, _)) =
                self.scene_runtime
                    .instances
                    .iter()
                    .enumerate()
                    .find(|(_, instance)| {
                        instance.script_handle == script_handle
                            && instance
                                .binding
                                .callbacks
                                .iter()
                                .any(|callback| callback.name == callback_name)
                    })
            else {
                continue;
            };
            capture_targets.insert((index, capture.capture_id));
        }
        capture_targets
    }

    pub(crate) fn invoke_thing_capture_callback<F>(
        &mut self,
        thing_handle: u32,
        callback_name: &str,
        mut args_for_capture: F,
    ) -> Vec<(usize, CodexScriptInvocation)>
    where
        F: FnMut(i32) -> Vec<CodexHostValue>,
    {
        self.thing_capture_callback_targets(thing_handle, callback_name)
            .into_iter()
            .filter_map(|(index, capture_id)| {
                let args = args_for_capture(capture_id);
                self.scene_runtime
                    .invoke_callback(&mut self.script_runtime, index, callback_name, &args)
                    .map(|result| (index, result))
            })
            .collect()
    }

    pub(crate) fn invoke_thing_capture_bool_callback<F>(
        &mut self,
        thing_handle: u32,
        callback_name: &str,
        mut args_for_capture: F,
    ) -> Vec<(usize, CodexScriptInvocation)>
    where
        F: FnMut(i32) -> Vec<CodexHostValue>,
    {
        let targets = self.thing_capture_callback_targets(thing_handle, callback_name);
        let mut invocations = Vec::new();
        for (index, capture_id) in targets {
            let args = args_for_capture(capture_id);
            let Some(result) = self.scene_runtime.invoke_callback(
                &mut self.script_runtime,
                index,
                callback_name,
                &args,
            ) else {
                continue;
            };
            let rejected = matches!(
                result.return_value,
                Some(CodexHostValue::Boolean(false) | CodexHostValue::Int(0))
            );
            invocations.push((index, result));
            if rejected {
                break;
            }
        }
        invocations
    }
}
