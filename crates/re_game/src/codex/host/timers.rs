//! Timer and expiry host methods.

use super::*;

impl RuntimeCodexHost {
    pub(crate) fn timer_count(&self) -> usize {
        self.timers.len()
    }

    pub(crate) fn timer_entries(&self) -> Vec<RuntimeTimerEntry> {
        self.timers
            .iter()
            .map(|(&(script_guid, timer_id), timer)| RuntimeTimerEntry {
                script_guid,
                timer_id,
                delay_ms: timer.delay_ms,
                params: timer.params,
            })
            .collect()
    }

    pub(crate) fn drain_timers(&mut self) -> Vec<RuntimeTimerEntry> {
        let timers = self.timer_entries();
        self.timers.clear();
        timers
    }

    pub(crate) fn drain_due_timers(&mut self, elapsed_ms: i32) -> Vec<RuntimeTimerEntry> {
        let elapsed_ms = elapsed_ms.max(0);
        let timer_keys = self.timers.keys().copied().collect::<Vec<_>>();
        let mut due = Vec::new();

        for key @ (script_guid, timer_id) in timer_keys {
            let Some(timer) = self.timers.get_mut(&key) else {
                continue;
            };
            timer.delay_ms = timer.delay_ms.saturating_sub(elapsed_ms);
            if timer.delay_ms <= 0 {
                due.push(RuntimeTimerEntry {
                    script_guid,
                    timer_id,
                    delay_ms: timer.delay_ms,
                    params: timer.params,
                });
            }
        }

        for timer in &due {
            self.timers.remove(&(timer.script_guid, timer.timer_id));
        }

        due
    }

    pub fn seed_thing_expire_time(&mut self, thing_guid: i32, expire_time: i32) {
        if thing_guid == 0 || expire_time == 0 {
            self.thing_expire_time_by_guid.remove(&thing_guid);
        } else {
            self.thing_expire_time_by_guid
                .insert(thing_guid, expire_time);
        }
    }

    pub(crate) fn set_timer(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 8 {
            return CodexNativeOutcome::Fault;
        }
        let Some(script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(timer_delay) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(timer_id) = int_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(param0) = float_bits_arg(args, 4) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(param1) = float_bits_arg(args, 5) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(param2) = float_bits_arg(args, 6) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(param3) = float_bits_arg(args, 7) else {
            return CodexNativeOutcome::Fault;
        };
        self.timers.insert(
            (script_guid, timer_id),
            RuntimeTimerState {
                delay_ms: timer_delay,
                params: [param0, param1, param2, param3],
            },
        );
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn thing_get_expire_time(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        if thing_guid == 0 || !self.thing_kinds_by_guid.contains_key(&thing_guid) {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(0));
        }
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.thing_expire_time_by_guid
                .get(&thing_guid)
                .copied()
                .unwrap_or(0),
        ))
    }

    pub(crate) fn thing_set_expire_time(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(new_expire_time) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if thing_guid == 0 || !self.thing_kinds_by_guid.contains_key(&thing_guid) {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(0));
        }
        let old_expire_time = self
            .thing_expire_time_by_guid
            .get(&thing_guid)
            .copied()
            .unwrap_or(0);
        self.seed_thing_expire_time(thing_guid, new_expire_time);
        self.world_commands
            .push(RuntimeWorldCommand::ThingSetExpireTime {
                thing_guid,
                old_expire_time,
                new_expire_time,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_expire_time))
    }
}
