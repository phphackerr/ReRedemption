//! Script timers.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodexSceneTimer {
    pub instance_index: usize,
    pub thing_handle: u32,
    pub script_handle: u32,
    pub timer_id: i32,
    pub delay_ms: i32,
    pub(crate) param_bits: [u32; 4],
}

impl CodexSceneRuntime {
    pub(crate) fn timer_from_entry(&self, entry: RuntimeTimerEntry) -> Option<CodexSceneTimer> {
        let script_handle = u32::try_from(entry.script_guid).ok()?;
        let (instance_index, instance) =
            self.instances.iter().enumerate().find(|(_, instance)| {
                instance.script_handle == script_handle
                    && instance
                        .binding
                        .callbacks
                        .iter()
                        .any(|callback| callback.name == "timer")
            })?;

        Some(CodexSceneTimer {
            instance_index,
            thing_handle: instance.binding.thing_handle,
            script_handle,
            timer_id: entry.timer_id,
            delay_ms: entry.delay_ms,
            param_bits: entry.params,
        })
    }
}

impl CodexSceneSession {
    pub fn pending_timers(&self) -> Vec<CodexSceneTimer> {
        self.script_runtime
            .host()
            .timer_entries()
            .into_iter()
            .filter_map(|entry| self.scene_runtime.timer_from_entry(entry))
            .collect()
    }

    pub fn fire_pending_timers_now(&mut self) -> Vec<(CodexSceneTimer, CodexScriptInvocation)> {
        let timers = self
            .script_runtime
            .host_mut()
            .drain_timers()
            .into_iter()
            .filter_map(|entry| self.scene_runtime.timer_from_entry(entry))
            .collect::<Vec<_>>();
        self.invoke_scene_timers(timers)
    }

    pub fn advance_timers(
        &mut self,
        elapsed_ms: i32,
    ) -> Vec<(CodexSceneTimer, CodexScriptInvocation)> {
        let timers = self
            .script_runtime
            .host_mut()
            .drain_due_timers(elapsed_ms)
            .into_iter()
            .filter_map(|entry| self.scene_runtime.timer_from_entry(entry))
            .collect::<Vec<_>>();
        self.invoke_scene_timers(timers)
    }

    pub fn timer(
        &mut self,
        thing_handle: u32,
        timer_id: i32,
        params: [f32; 4],
    ) -> Vec<(usize, CodexScriptInvocation)> {
        self.invoke_callbacks_for_thing_with_args(
            thing_handle,
            "timer",
            &[
                CodexHostValue::Int(timer_id),
                CodexHostValue::FloatBits(params[0].to_bits()),
                CodexHostValue::FloatBits(params[1].to_bits()),
                CodexHostValue::FloatBits(params[2].to_bits()),
                CodexHostValue::FloatBits(params[3].to_bits()),
            ],
        )
    }

    pub(crate) fn invoke_scene_timers(
        &mut self,
        timers: Vec<CodexSceneTimer>,
    ) -> Vec<(CodexSceneTimer, CodexScriptInvocation)> {
        timers
            .into_iter()
            .filter_map(|timer| {
                let args = timer.callback_args();
                self.scene_runtime
                    .invoke_callback(
                        &mut self.script_runtime,
                        timer.instance_index,
                        "timer",
                        &args,
                    )
                    .map(|result| (timer, result))
            })
            .collect()
    }
}
