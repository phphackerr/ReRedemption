use re_core::rng::{Random, SharedRandom};

const MAX_LIGHT_STYLES: usize = 32;

const TORCH_SPEED: [f32; 4] = [0.0, 0.05, 0.025, 0.1];
const TORCH_MIN: [f32; 4] = [0.0, 0.95, 0.8, 0.7];
const PULSE_SPEED: [(usize, f32); 3] = [(4, 0.001), (5, 0.002), (6, 0.002)];
const PULSE_MIN: [(usize, f32); 3] = [(4, 0.0), (5, 0.2), (6, 0.5)];
const FLUORESCENT_RANDOM_SCALE: [(usize, f32); 3] = [(7, 2000.0), (8, 1000.0), (9, 600.0)];
const FLUORESCENT_INITIAL_INTERVAL_MS: [(usize, f32); 3] = [(7, 1000.0), (8, 500.0), (9, 300.0)];
const FLUORESCENT_INITIAL_ON: [(usize, bool); 3] = [(7, false), (8, true), (9, false)];

#[derive(Debug, Clone)]
pub struct LightStyleRuntime {
    enabled: [bool; MAX_LIGHT_STYLES],
    values: [f32; MAX_LIGHT_STYLES],
    accumulators: [f32; MAX_LIGHT_STYLES],
    pulse_increasing: [bool; MAX_LIGHT_STYLES],
    fluorescent_interval_ms: [f32; MAX_LIGHT_STYLES],
    fluorescent_on: [bool; MAX_LIGHT_STYLES],
    random: Random,
    shared_random: Option<SharedRandom>,
}

impl Default for LightStyleRuntime {
    fn default() -> Self {
        let mut runtime = Self {
            enabled: [true; MAX_LIGHT_STYLES],
            values: [1.0; MAX_LIGHT_STYLES],
            accumulators: [0.0; MAX_LIGHT_STYLES],
            pulse_increasing: [false; MAX_LIGHT_STYLES],
            fluorescent_interval_ms: [0.0; MAX_LIGHT_STYLES],
            fluorescent_on: [true; MAX_LIGHT_STYLES],
            random: Random::default(),
            shared_random: None,
        };
        for style in 1..=3 {
            runtime.values[style] = 1.0;
        }
        for (style, min_value) in PULSE_MIN {
            runtime.values[style] = min_value;
            runtime.accumulators[style] = min_value;
            runtime.pulse_increasing[style] = true;
        }
        for (style, interval_ms) in FLUORESCENT_INITIAL_INTERVAL_MS {
            runtime.fluorescent_interval_ms[style] = interval_ms;
        }
        for (style, on) in FLUORESCENT_INITIAL_ON {
            runtime.fluorescent_on[style] = on;
            runtime.values[style] = if on { 1.0 } else { 0.0 };
        }
        runtime
    }
}

impl LightStyleRuntime {
    pub fn set_random_stream(&mut self, random: SharedRandom) {
        self.shared_random = Some(random);
    }

    fn next_random_unit(&mut self) -> f32 {
        self.shared_random
            .as_ref()
            .map_or_else(|| self.random.next_unit(), SharedRandom::next_unit)
    }

    pub fn update_ms(&mut self, delta_ms: f32) {
        if !delta_ms.is_finite() || delta_ms <= 0.0 {
            return;
        }

        for style in 1..=3 {
            if !self.enabled[style] {
                self.values[style] = 0.0;
                continue;
            }
            let speed = TORCH_SPEED[style];
            let min_value = TORCH_MIN[style];
            let random = self.next_random_unit();
            self.accumulators[style] += random * speed * delta_ms;
            self.values[style] = ((1.0 - min_value) * 0.5 * (self.accumulators[style].sin() + 1.0)
                + min_value)
                .clamp(0.0, 1.0);
        }

        for (style, speed) in PULSE_SPEED {
            if !self.enabled[style] {
                self.values[style] = 0.0;
                continue;
            }
            let min_value = pulse_min(style);
            let delta = delta_ms * speed;
            let mut value = self.accumulators[style];
            if self.pulse_increasing[style] {
                value += delta;
                if value > 1.0 {
                    self.pulse_increasing[style] = false;
                    value = 1.0 - value.fract().abs();
                }
            } else {
                value -= delta;
                if value < min_value {
                    self.pulse_increasing[style] = true;
                    value = min_value + value.fract().abs();
                }
            }
            self.accumulators[style] = value;
            self.values[style] = value.clamp(0.0, 1.0);
        }

        for (style, random_scale) in FLUORESCENT_RANDOM_SCALE {
            if !self.enabled[style] {
                self.values[style] = 0.0;
                continue;
            }
            self.accumulators[style] += delta_ms;
            if self.accumulators[style] > self.fluorescent_interval_ms[style] {
                self.fluorescent_on[style] = !self.fluorescent_on[style];
                self.accumulators[style] -= self.fluorescent_interval_ms[style];
                let mut interval = self.next_random_unit() * random_scale;
                if !self.fluorescent_on[style] {
                    interval *= 0.125;
                }
                self.fluorescent_interval_ms[style] = interval.max(1.0);
            }
            self.values[style] = if self.fluorescent_on[style] { 1.0 } else { 0.0 };
        }
    }

    pub fn value(&self, style_id: u32) -> f32 {
        let Ok(style) = usize::try_from(style_id) else {
            return 1.0;
        };
        if style == 0 || style >= MAX_LIGHT_STYLES {
            return 1.0;
        }
        if !self.enabled[style] {
            return 0.0;
        }
        self.values[style].clamp(0.0, 1.0)
    }

    pub fn byte_value(&self, style_id: u32) -> u8 {
        (self.value(style_id) * 255.0).trunc().clamp(0.0, 255.0) as u8
    }

    pub fn set_enabled(&mut self, style_id: u32, enabled: bool) {
        let Ok(style) = usize::try_from(style_id) else {
            return;
        };
        if style < MAX_LIGHT_STYLES {
            self.enabled[style] = enabled;
        }
    }
}

fn pulse_min(style: usize) -> f32 {
    PULSE_MIN
        .iter()
        .find_map(|(candidate, value)| (*candidate == style).then_some(*value))
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_style_can_advance_shared_random_stream() {
        let random = SharedRandom::default();
        let mut runtime = LightStyleRuntime::default();
        for style in [2, 3, 7, 8, 9] {
            runtime.set_enabled(style, false);
        }
        runtime.set_random_stream(random.clone());

        runtime.update_ms(16.0);

        assert_eq!(random.next_i15(), 18467);
    }

    #[test]
    fn torch_style_stays_in_minimum_range() {
        let mut runtime = LightStyleRuntime::default();
        runtime.update_ms(16.0);
        assert!((0.95..=1.0).contains(&runtime.value(1)));
        assert!((0.8..=1.0).contains(&runtime.value(2)));
        assert!((0.7..=1.0).contains(&runtime.value(3)));
    }

    #[test]
    fn disabled_style_returns_zero() {
        let mut runtime = LightStyleRuntime::default();
        runtime.set_enabled(1, false);
        runtime.update_ms(16.0);
        assert_eq!(runtime.value(1), 0.0);
        assert_eq!(runtime.value(0), 1.0);
    }

    #[test]
    fn light_style_byte_value_matches_truncation() {
        let mut runtime = LightStyleRuntime::default();
        runtime.values[4] = 0.5;
        assert_eq!(runtime.byte_value(4), 127);
        runtime.values[4] = 1.0 / 255.0 - 0.000_001;
        assert_eq!(runtime.byte_value(4), 0);
        runtime.values[4] = 1.0 / 255.0;
        assert_eq!(runtime.byte_value(4), 1);
    }
}
