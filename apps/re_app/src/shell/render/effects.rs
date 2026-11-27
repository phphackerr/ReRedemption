//! Visual effects, lights and shadows sync.

use super::*;

impl WindowShell {
    pub(crate) fn start_runtime_model_alpha_ramp(
        &mut self,
        thing_guid: i32,
        command: re_game::RuntimeAlphaState,
        now: Instant,
    ) -> f32 {
        let current_alpha = self
            .model_alpha_ramps
            .get(&thing_guid)
            .map(|entry| {
                model_alpha_ramp_value(
                    entry.start_alpha,
                    f32::from_bits(entry.command.alpha_bits),
                    f32::from_bits(entry.command.ramp_time_bits),
                    now.saturating_duration_since(entry.started_at)
                        .as_secs_f32(),
                )
            })
            .unwrap_or(1.0);
        let target_alpha = f32::from_bits(command.alpha_bits);
        let ramp_milliseconds = f32::from_bits(command.ramp_time_bits);
        let current_alpha = if !ramp_milliseconds.is_finite() || ramp_milliseconds <= 0.0 {
            target_alpha
        } else {
            current_alpha
        };
        self.model_alpha_ramps.insert(
            thing_guid,
            WindowModelAlphaRamp {
                command,
                start_alpha: current_alpha,
                current_alpha,
                started_at: now,
            },
        );
        current_alpha
    }

    pub(crate) fn sync_runtime_model_alpha(&mut self, now: Instant) -> usize {
        let Some(script_runtime) = self.script_runtime.as_ref() else {
            return 0;
        };
        let alpha_states = script_runtime
            .world_state
            .things
            .values()
            .filter_map(|thing| thing.alpha.map(|alpha| (thing.guid, alpha)))
            .collect::<Vec<_>>();
        if alpha_states.is_empty() && self.model_alpha_ramps.is_empty() {
            return 0;
        }
        let active_guids = alpha_states
            .iter()
            .map(|(guid, _)| *guid)
            .collect::<BTreeSet<_>>();
        let stale = self
            .model_alpha_ramps
            .keys()
            .copied()
            .filter(|guid| !active_guids.contains(guid))
            .collect::<Vec<_>>();
        let mut gpu_updates = Vec::new();
        for guid in stale {
            if let Ok(guid_u32) = u32::try_from(guid) {
                gpu_updates.push((guid_u32, 1.0));
            }
            self.model_alpha_ramps.remove(&guid);
        }

        for (guid, command) in alpha_states {
            if self
                .model_alpha_ramps
                .get(&guid)
                .is_none_or(|entry| entry.command != command)
            {
                self.start_runtime_model_alpha_ramp(guid, command, now);
            }
            let target_alpha = f32::from_bits(command.alpha_bits);
            let entry = self
                .model_alpha_ramps
                .get_mut(&guid)
                .expect("active alpha state has a runtime ramp");
            entry.current_alpha = model_alpha_ramp_value(
                entry.start_alpha,
                target_alpha,
                f32::from_bits(command.ramp_time_bits),
                now.saturating_duration_since(entry.started_at)
                    .as_secs_f32(),
            );
            if let Ok(guid_u32) = u32::try_from(guid) {
                gpu_updates.push((guid_u32, entry.current_alpha));
            }
        }
        let Some(renderer) = self.renderer.as_ref() else {
            return 0;
        };
        let Some(scene_renderer) = self.scene_renderer.as_mut() else {
            return 0;
        };
        let mut changed = 0usize;
        for (guid, alpha) in gpu_updates {
            changed += scene_renderer.set_model_alpha_for_thing_guid(renderer.queue(), guid, alpha);
        }
        changed
    }

    pub(crate) fn start_runtime_model_scale_ramp(
        &mut self,
        thing_guid: i32,
        command: re_game::RuntimeScaleState,
        now: Instant,
    ) -> Option<[f32; 3]> {
        let target_scale = model_scale_target(command)?;
        let current_scale = self
            .model_scale_ramps
            .get(&thing_guid)
            .and_then(|entry| {
                let target = model_scale_target(entry.command)?;
                Some(model_scale_ramp_value(
                    entry.start_scale,
                    target,
                    f32::from_bits(entry.command.ramp_time_bits),
                    now.saturating_duration_since(entry.started_at)
                        .as_secs_f32(),
                ))
            })
            .unwrap_or([1.0; 3]);
        let ramp_seconds = f32::from_bits(command.ramp_time_bits);
        let current_scale = if !ramp_seconds.is_finite() || ramp_seconds <= 0.0 {
            target_scale
        } else {
            current_scale
        };
        self.model_scale_ramps.insert(
            thing_guid,
            WindowModelScaleRamp {
                command,
                start_scale: current_scale,
                current_scale,
                started_at: now,
            },
        );
        Some(current_scale)
    }

    pub(crate) fn sync_runtime_model_scale(&mut self, now: Instant) -> usize {
        let Some(script_runtime) = self.script_runtime.as_ref() else {
            return 0;
        };
        let scale_states = script_runtime
            .world_state
            .things
            .values()
            .filter_map(|thing| thing.scale.map(|scale| (thing.guid, scale)))
            .collect::<Vec<_>>();
        if scale_states.is_empty() && self.model_scale_ramps.is_empty() {
            return 0;
        }
        let active_guids = scale_states
            .iter()
            .map(|(guid, _)| *guid)
            .collect::<BTreeSet<_>>();
        let stale = self
            .model_scale_ramps
            .keys()
            .copied()
            .filter(|guid| !active_guids.contains(guid))
            .collect::<Vec<_>>();
        let mut gpu_updates = Vec::new();
        for guid in stale {
            if let Ok(guid_u32) = u32::try_from(guid) {
                gpu_updates.push((guid_u32, [1.0; 3]));
            }
            self.model_scale_ramps.remove(&guid);
        }

        for (guid, command) in scale_states {
            let Some(target_scale) = model_scale_target(command) else {
                continue;
            };
            if self
                .model_scale_ramps
                .get(&guid)
                .is_none_or(|entry| entry.command != command)
            {
                self.start_runtime_model_scale_ramp(guid, command, now);
            }
            let Some(entry) = self.model_scale_ramps.get_mut(&guid) else {
                continue;
            };
            entry.current_scale = model_scale_ramp_value(
                entry.start_scale,
                target_scale,
                f32::from_bits(command.ramp_time_bits),
                now.saturating_duration_since(entry.started_at)
                    .as_secs_f32(),
            );
            if let Ok(guid_u32) = u32::try_from(guid) {
                gpu_updates.push((guid_u32, entry.current_scale));
            }
        }
        let Some(renderer) = self.renderer.as_ref() else {
            return 0;
        };
        let Some(scene_renderer) = self.scene_renderer.as_mut() else {
            return 0;
        };
        gpu_updates
            .into_iter()
            .map(|(guid, scale)| {
                scene_renderer.set_model_scale_for_thing_guid(renderer.queue(), guid, scale)
            })
            .sum()
    }

    pub(crate) fn set_runtime_model_shell(
        &mut self,
        thing_guid: i32,
        material_name: String,
        flags: u32,
        start_alpha: f32,
        end_alpha: f32,
        ramp_seconds: f32,
        now: Instant,
    ) -> bool {
        if let Some(existing) = self.model_shells.get(&thing_guid)
            && (flags & 0x3000) < (existing.flags & 0x3000)
        {
            return false;
        }
        let start_alpha = shell_clamp_alpha(start_alpha);
        let end_alpha = shell_clamp_alpha(end_alpha);
        let ramp_seconds = if ramp_seconds.is_finite() {
            ramp_seconds
        } else {
            0.0
        };
        let current_alpha = if ramp_seconds <= 0.0 {
            end_alpha
        } else {
            start_alpha
        };
        self.model_shells.insert(
            thing_guid,
            WindowModelShellState {
                material_name: material_name.clone(),
                flags,
                start_alpha,
                end_alpha,
                current_alpha,
                ramp_seconds,
                phase_started_at: now,
            },
        );
        let (Some(renderer), Some(scene_renderer)) =
            (self.renderer.as_ref(), self.scene_renderer.as_mut())
        else {
            return true;
        };
        let Ok(thing_guid) = u32::try_from(thing_guid) else {
            return false;
        };
        scene_renderer.set_model_shell_for_thing_guid(
            renderer.queue(),
            thing_guid,
            &material_name,
            current_alpha,
            flags,
        )
    }

    pub(crate) fn clear_runtime_model_shell(&mut self, thing_guid: i32) -> bool {
        let removed = self.model_shells.remove(&thing_guid).is_some();
        if let Ok(thing_guid) = u32::try_from(thing_guid)
            && let Some(scene_renderer) = self.scene_renderer.as_mut()
        {
            scene_renderer.clear_model_shell_for_thing_guid(thing_guid);
        }
        removed
    }

    pub(crate) fn sync_runtime_model_shells(&mut self, now: Instant) -> usize {
        if self.model_shells.is_empty() {
            return 0;
        }
        let mut updates = Vec::new();
        let mut clears = Vec::new();
        for (&thing_guid, state) in &mut self.model_shells {
            let (intensity, completed) = shell_intensity_at(state, now);
            state.current_alpha = shell_clamp_alpha(intensity);
            if completed && state.ramp_seconds > 0.0 {
                if state.flags & 0xC000 == 0 {
                    if state.end_alpha == 0.0 {
                        clears.push(thing_guid);
                        continue;
                    }
                } else {
                    std::mem::swap(&mut state.start_alpha, &mut state.end_alpha);
                    state.flags &= !0x4000;
                    state.phase_started_at = now;
                    state.current_alpha = state.start_alpha;
                }
            }
            if let Ok(guid) = u32::try_from(thing_guid) {
                updates.push((
                    guid,
                    state.material_name.clone(),
                    state.current_alpha,
                    state.flags,
                ));
            }
        }
        for &thing_guid in &clears {
            self.model_shells.remove(&thing_guid);
        }

        let Some(renderer) = self.renderer.as_ref() else {
            return 0;
        };
        let Some(scene_renderer) = self.scene_renderer.as_mut() else {
            return 0;
        };
        let mut changed = 0usize;
        for (guid, material_name, intensity, flags) in updates {
            changed += usize::from(scene_renderer.set_model_shell_for_thing_guid(
                renderer.queue(),
                guid,
                &material_name,
                intensity,
                flags,
            ));
        }
        for thing_guid in clears {
            if let Ok(guid) = u32::try_from(thing_guid) {
                changed += usize::from(scene_renderer.clear_model_shell_for_thing_guid(guid));
            }
        }
        changed
    }
}
