const MAX_SCREEN_EFFECTS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CameraScreenEffectCommand {
    Fade {
        effect_guid: i32,
        initial: f32,
        target: f32,
        duration_seconds: f32,
        bounce: bool,
    },
    Flash {
        effect_guid: i32,
        initial: f32,
        target: f32,
        duration_seconds: f32,
        color: u32,
        bounce: bool,
    },
    Filter {
        effect_guid: i32,
        duration_seconds: f32,
        color: u32,
    },
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraScreenEffectOutput {
    pub fade_intensity: f32,
    pub flash_intensity: f32,
    pub flash_color: u32,
    pub filter_color: Option<u32>,
    pub filter_phase: f32,
}

impl Default for CameraScreenEffectOutput {
    fn default() -> Self {
        Self {
            fade_intensity: 255.0,
            flash_intensity: 0.0,
            flash_color: 0,
            filter_color: None,
            filter_phase: 0.0,
        }
    }
}

impl CameraScreenEffectOutput {
    pub fn fade_subtractive_rgb(self) -> [f32; 3] {
        let value = ((255.0 - self.fade_intensity) / 255.0).clamp(0.0, 1.0);
        [value; 3]
    }

    pub fn flash_additive_rgb(self) -> [f32; 3] {
        scaled_color_rgb(self.flash_color, self.flash_intensity / 255.0)
    }

    pub fn filter_rgb(self, light_style_one: f32) -> Option<[f32; 3]> {
        let color = self.filter_color?;
        let scale = 1.0 - light_style_one * 0.25;
        Some(scaled_color_rgb_trunc(color, scale))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum ScreenEffectKind {
    Fade,
    Flash,
    Filter,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ScreenEffectSlot {
    kind: ScreenEffectKind,
    effect_guid: i32,
    end_time_ms: u32,
    phase_duration_ms: u32,
    initial: f32,
    current: f32,
    target: f32,
    rate_per_ms: f32,
    color: u32,
    bounce: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CameraScreenEffectRuntime {
    slots: [Option<ScreenEffectSlot>; MAX_SCREEN_EFFECTS],
    last_update_ms: Option<u32>,
    output: CameraScreenEffectOutput,
}

impl Default for CameraScreenEffectRuntime {
    fn default() -> Self {
        Self {
            slots: [None; MAX_SCREEN_EFFECTS],
            last_update_ms: None,
            output: CameraScreenEffectOutput::default(),
        }
    }
}

impl CameraScreenEffectRuntime {
    /// Starts or clears effects. What they show is worked out at once, so a picture drawn right
    /// after already has them.
    pub fn apply_command(&mut self, now_ms: u32, command: CameraScreenEffectCommand) -> bool {
        self.update(now_ms);
        let accepted = self.start_command(now_ms, command);
        self.update(now_ms);
        accepted
    }

    /// The effects as the next scene takes them over: running ones go on from where they are,
    /// on a clock that starts over from zero, and a finished fade still holds the screen.
    pub fn carried_into_next_scene(&self) -> Self {
        let elapsed_ms = self.last_update_ms.unwrap_or(0);
        let mut carried = self.clone();
        for slot in carried.slots.iter_mut().flatten() {
            slot.end_time_ms = slot.end_time_ms.saturating_sub(elapsed_ms);
        }
        carried.last_update_ms = Some(0);
        carried
    }

    fn start_command(&mut self, now_ms: u32, command: CameraScreenEffectCommand) -> bool {
        match command {
            CameraScreenEffectCommand::Fade {
                effect_guid,
                initial,
                target,
                duration_seconds,
                bounce,
            } => self.add_fade_ms(
                now_ms,
                effect_guid,
                initial,
                target,
                seconds_to_ms(duration_seconds),
                bounce,
            ),
            CameraScreenEffectCommand::Flash {
                effect_guid,
                initial,
                target,
                duration_seconds,
                color,
                bounce,
            } => self.add_flash_ms(
                now_ms,
                effect_guid,
                initial,
                target,
                seconds_to_ms(duration_seconds),
                color,
                bounce,
            ),
            CameraScreenEffectCommand::Filter {
                effect_guid,
                duration_seconds,
                color,
            } => self.add_filter_ms(now_ms, effect_guid, seconds_to_ms(duration_seconds), color),
            CameraScreenEffectCommand::Clear => {
                self.clear();
                true
            }
        }
    }

    /// Moves the effects on to `now_ms`. A fade or flash that has ended leaves the screen as it
    /// left it, until another one starts or all are cleared.
    pub fn update(&mut self, now_ms: u32) -> CameraScreenEffectOutput {
        let delta_ms = self
            .last_update_ms
            .map_or(0, |previous| now_ms.wrapping_sub(previous));
        self.last_update_ms = Some(now_ms);

        let mut fade_intensity = 255.0f32;
        let mut flash_intensity = 0.0f32;
        let mut flash_color = 0u32;
        let mut filter_color = None;
        let mut fading = false;
        let mut flashing = false;
        let mut bounce_commands = Vec::new();

        for slot_index in 0..MAX_SCREEN_EFFECTS {
            let Some(mut slot) = self.slots[slot_index] else {
                continue;
            };
            if slot.kind == ScreenEffectKind::Filter {
                if now_ms >= slot.end_time_ms {
                    self.slots[slot_index] = None;
                } else {
                    filter_color = Some(slot.color);
                }
                continue;
            }

            let expired = now_ms >= slot.end_time_ms;
            if expired {
                slot.current = slot.target;
            } else {
                slot.current += delta_ms as f32 * slot.rate_per_ms;
                self.slots[slot_index] = Some(slot);
            }

            match slot.kind {
                ScreenEffectKind::Fade => {
                    fading = true;
                    fade_intensity = fade_intensity.min(slot.current);
                }
                ScreenEffectKind::Flash => {
                    flashing = true;
                    if slot.current > flash_intensity {
                        flash_intensity = slot.current;
                        flash_color = slot.color;
                    }
                }
                ScreenEffectKind::Filter => unreachable!(),
            }

            if expired {
                self.slots[slot_index] = None;
                if slot.bounce {
                    bounce_commands.push(slot);
                }
            }
        }

        for slot in bounce_commands {
            match slot.kind {
                ScreenEffectKind::Fade => {
                    self.add_fade_ms(
                        now_ms,
                        slot.effect_guid,
                        slot.target,
                        slot.initial,
                        slot.phase_duration_ms,
                        false,
                    );
                }
                ScreenEffectKind::Flash => {
                    self.add_flash_ms(
                        now_ms,
                        slot.effect_guid,
                        slot.target,
                        slot.initial,
                        slot.phase_duration_ms,
                        slot.color,
                        false,
                    );
                }
                ScreenEffectKind::Filter => unreachable!(),
            }
        }

        if fading {
            self.output.fade_intensity = fade_intensity;
        }
        if flashing {
            self.output.flash_intensity = flash_intensity;
            self.output.flash_color = flash_color;
        }
        self.output.filter_color = filter_color;
        self.output
    }

    pub fn advance_filter_phase_for_render(&mut self) -> f32 {
        let phase = self.output.filter_phase;
        if self.output.filter_color.is_some() {
            self.output.filter_phase += 0.02;
        }
        phase
    }

    pub fn output(&self) -> CameraScreenEffectOutput {
        self.output
    }

    pub fn active_slot_count(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    fn clear(&mut self) {
        self.slots.fill(None);
        self.output = CameraScreenEffectOutput::default();
    }

    fn add_fade_ms(
        &mut self,
        now_ms: u32,
        effect_guid: i32,
        initial: f32,
        target: f32,
        duration_ms: u32,
        bounce: bool,
    ) -> bool {
        self.add_ranged_effect(
            now_ms,
            ScreenEffectKind::Fade,
            effect_guid,
            initial,
            target,
            duration_ms,
            0,
            bounce,
        )
    }

    fn add_flash_ms(
        &mut self,
        now_ms: u32,
        effect_guid: i32,
        initial: f32,
        target: f32,
        duration_ms: u32,
        color: u32,
        bounce: bool,
    ) -> bool {
        self.add_ranged_effect(
            now_ms,
            ScreenEffectKind::Flash,
            effect_guid,
            initial,
            target,
            duration_ms,
            color,
            bounce,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn add_ranged_effect(
        &mut self,
        now_ms: u32,
        kind: ScreenEffectKind,
        effect_guid: i32,
        initial: f32,
        target: f32,
        duration_ms: u32,
        color: u32,
        bounce: bool,
    ) -> bool {
        let Some(slot) = self.slots.iter_mut().find(|slot| slot.is_none()) else {
            return false;
        };
        let phase_duration_ms = if bounce {
            duration_ms >> 1
        } else {
            duration_ms
        };
        let rate_per_ms = if phase_duration_ms == 0 {
            0.0
        } else {
            (target - initial) / phase_duration_ms as f32
        };
        *slot = Some(ScreenEffectSlot {
            kind,
            effect_guid,
            end_time_ms: now_ms.wrapping_add(phase_duration_ms),
            phase_duration_ms,
            initial,
            current: initial,
            target,
            rate_per_ms,
            color,
            bounce,
        });
        true
    }

    fn add_filter_ms(
        &mut self,
        now_ms: u32,
        effect_guid: i32,
        duration_ms: u32,
        color: u32,
    ) -> bool {
        let Some(slot) = self.slots.iter_mut().find(|slot| slot.is_none()) else {
            return false;
        };
        *slot = Some(ScreenEffectSlot {
            kind: ScreenEffectKind::Filter,
            effect_guid,
            end_time_ms: now_ms.wrapping_add(duration_ms),
            phase_duration_ms: duration_ms,
            initial: 0.0,
            current: 0.0,
            target: 0.0,
            rate_per_ms: 0.0,
            color,
            bounce: false,
        });
        true
    }
}

fn seconds_to_ms(seconds: f32) -> u32 {
    if !seconds.is_finite() {
        return 0;
    }
    (seconds * 1000.0).trunc() as i32 as u32
}

fn scaled_color_rgb(color: u32, scale: f32) -> [f32; 3] {
    let scale = scale.max(0.0);
    [
        ((color >> 16) & 0xff) as f32 / 255.0 * scale,
        ((color >> 8) & 0xff) as f32 / 255.0 * scale,
        (color & 0xff) as f32 / 255.0 * scale,
    ]
}

fn scaled_color_rgb_trunc(color: u32, scale: f32) -> [f32; 3] {
    let channel = |shift: u32| {
        let raw = ((color >> shift) & 0xff) as f32;
        (raw * scale).trunc().clamp(0.0, 255.0) / 255.0
    };
    [channel(16), channel(8), channel(0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_uses_minimum_and_bounce_half_duration() {
        let mut runtime = CameraScreenEffectRuntime::default();
        assert!(runtime.apply_command(
            100,
            CameraScreenEffectCommand::Fade {
                effect_guid: 1,
                initial: 255.0,
                target: 0.0,
                duration_seconds: 2.0,
                bounce: true,
            },
        ));
        assert_eq!(runtime.active_slot_count(), 1);
        assert_eq!(runtime.update(600).fade_intensity, 127.5);
        let turning_point = runtime.update(1100);
        assert_eq!(turning_point.fade_intensity, 0.0);
        assert_eq!(runtime.active_slot_count(), 1);
        assert_eq!(runtime.update(1600).fade_intensity, 127.5);
        assert_eq!(runtime.update(2100).fade_intensity, 255.0);
    }

    fn fade(initial: f32, target: f32, duration_seconds: f32) -> CameraScreenEffectCommand {
        CameraScreenEffectCommand::Fade {
            effect_guid: 1,
            initial,
            target,
            duration_seconds,
            bounce: false,
        }
    }

    #[test]
    fn a_finished_fade_holds_the_screen_until_the_next_one() {
        let mut runtime = CameraScreenEffectRuntime::default();
        runtime.apply_command(0, fade(255.0, 0.0, 3.0));
        assert_eq!(runtime.update(3000).fade_intensity, 0.0);
        assert_eq!(runtime.active_slot_count(), 0);
        assert_eq!(runtime.update(3500).fade_intensity, 0.0);

        runtime.apply_command(4000, fade(0.0, 255.0, 2.0));
        assert_eq!(runtime.output().fade_intensity, 0.0);
        assert_eq!(runtime.update(5000).fade_intensity, 127.5);
        assert_eq!(runtime.update(6000).fade_intensity, 255.0);

        runtime.apply_command(7000, fade(255.0, 0.0, 0.0));
        assert_eq!(runtime.output().fade_intensity, 0.0);
        runtime.apply_command(7100, CameraScreenEffectCommand::Clear);
        assert_eq!(runtime.update(7200).fade_intensity, 255.0);
    }

    #[test]
    fn effects_go_on_in_the_next_scene() {
        let mut runtime = CameraScreenEffectRuntime::default();
        runtime.apply_command(10_000, fade(255.0, 0.0, 2.0));
        runtime.update(11_000);
        let mut next = runtime.carried_into_next_scene();
        assert_eq!(next.output().fade_intensity, 127.5);
        assert_eq!(next.update(500).fade_intensity, 63.75);
        assert_eq!(next.update(1000).fade_intensity, 0.0);

        let mut next = next.carried_into_next_scene();
        assert_eq!(next.update(20).fade_intensity, 0.0);
        next.apply_command(20, fade(0.0, 255.0, 3.0));
        assert_eq!(next.output().fade_intensity, 0.0);
    }

    #[test]
    fn flash_uses_strongest_slot_and_its_color() {
        let mut runtime = CameraScreenEffectRuntime::default();
        runtime.apply_command(
            0,
            CameraScreenEffectCommand::Flash {
                effect_guid: 1,
                initial: 0.0,
                target: 100.0,
                duration_seconds: 1.0,
                color: 0xff0000,
                bounce: false,
            },
        );
        runtime.apply_command(
            0,
            CameraScreenEffectCommand::Flash {
                effect_guid: 2,
                initial: 0.0,
                target: 200.0,
                duration_seconds: 1.0,
                color: 0x00ff00,
                bounce: false,
            },
        );
        let output = runtime.update(500);
        assert_eq!(output.flash_intensity, 100.0);
        assert_eq!(output.flash_color, 0x00ff00);
    }

    #[test]
    fn filter_uses_last_active_slot_and_light_style_modulation() {
        let mut runtime = CameraScreenEffectRuntime::default();
        runtime.apply_command(
            10,
            CameraScreenEffectCommand::Filter {
                effect_guid: 1,
                duration_seconds: 2.0,
                color: 0xff8040,
            },
        );
        runtime.apply_command(
            10,
            CameraScreenEffectCommand::Filter {
                effect_guid: 2,
                duration_seconds: 1.0,
                color: 0x4080ff,
            },
        );
        let output = runtime.update(500);
        assert_eq!(output.filter_color, Some(0x4080ff));
        assert_eq!(
            output.filter_rgb(1.0),
            Some([48.0 / 255.0, 96.0 / 255.0, 191.0 / 255.0])
        );
        assert_eq!(runtime.advance_filter_phase_for_render(), 0.0);
        assert_eq!(runtime.advance_filter_phase_for_render(), 0.02);
        assert_eq!(runtime.update(1010).filter_color, Some(0xff8040));
    }

    #[test]
    fn screen_effect_queue_caps_at_eight_and_clear_resets_globals() {
        let mut runtime = CameraScreenEffectRuntime::default();
        for effect_guid in 1..=MAX_SCREEN_EFFECTS as i32 {
            assert!(runtime.apply_command(
                0,
                CameraScreenEffectCommand::Filter {
                    effect_guid,
                    duration_seconds: 10.0,
                    color: effect_guid as u32,
                },
            ));
        }
        assert!(!runtime.apply_command(
            0,
            CameraScreenEffectCommand::Filter {
                effect_guid: 9,
                duration_seconds: 10.0,
                color: 9,
            },
        ));
        assert!(runtime.apply_command(1, CameraScreenEffectCommand::Clear));
        assert_eq!(runtime.active_slot_count(), 0);
        assert_eq!(runtime.output(), CameraScreenEffectOutput::default());
    }
}
