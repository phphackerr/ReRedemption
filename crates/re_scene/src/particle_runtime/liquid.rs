//! Liquid and spurt emitters.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SpurtSource {
    pub(crate) position: [f32; 3],
    pub(crate) direction: [f32; 3],
    pub(crate) next_emit_ms: f32,
    pub(crate) expires_ms: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LiquidSource {
    pub(crate) offset: [f32; 3],
    pub(crate) direction: [f32; 3],
    pub(crate) velocity: [f32; 3],
    pub(crate) remaining_emits: u32,
}

impl ParticleEmitterState {
    pub(crate) fn tick_spurt_emitter(
        &mut self,
        delta_ms: f32,
        origin: [f32; 3],
        emission_enabled: bool,
    ) {
        self.tick_generic_particles(delta_ms);
        self.particles
            .retain(|particle| particle.age_ms < particle.lifetime_ms);
        self.spurt_time_ms += delta_ms;
        if !emission_enabled || self.config.group_count == 0 || self.config.max_particles == 0 {
            return;
        }

        if self.spurt_sources.len() != self.config.group_count {
            self.spurt_sources.clear();
            self.spurt_sources.resize(
                self.config.group_count,
                SpurtSource {
                    position: origin,
                    direction: [0.0, 0.0, 1.0],
                    next_emit_ms: 0.0,
                    expires_ms: 0.0,
                },
            );
        }

        for source_index in 0..self.spurt_sources.len() {
            if self.spurt_sources[source_index].expires_ms <= self.spurt_time_ms {
                self.spurt_sources[source_index] = self.new_spurt_source(origin);
            }

            let lifetime_ms = self.config.lifetime_ms.max(0.0);
            if lifetime_ms <= 0.0 {
                continue;
            }
            if self.spurt_time_ms - self.spurt_sources[source_index].next_emit_ms > lifetime_ms {
                self.spurt_sources[source_index].next_emit_ms = self.spurt_time_ms - lifetime_ms;
            }

            while self.spurt_sources[source_index].next_emit_ms < self.spurt_time_ms {
                let source = self.spurt_sources[source_index];
                let emit_time_ms = source.next_emit_ms;
                self.spawn_spurt_particle(source, emit_time_ms);
                let interval_ms = self.spurt_birth_interval_ms();
                self.spurt_sources[source_index].next_emit_ms += interval_ms;
                if interval_ms <= 0.0 {
                    break;
                }
            }
        }
    }

    pub(crate) fn new_spurt_source(&mut self, origin: [f32; 3]) -> SpurtSource {
        let position = self.object_spawn_position(origin);
        let random_direction = self.fast_random_unit_vector();
        let velocity_variance = self.config.velocity_variance.max(0.0);
        let base = self.config.velocity_units_per_second;
        let direction = normalized_or(
            [
                base[0] + random_direction[0] * velocity_variance,
                base[1] + random_direction[1] * velocity_variance,
                base[2] + random_direction[2] * velocity_variance,
            ],
            [0.0, 0.0, 1.0],
        );
        let min_group_ms = self.config.min_group_ms.max(0.0);
        let max_group_ms = self.config.max_group_ms.max(min_group_ms);
        let group_ms = if max_group_ms > min_group_ms {
            self.fast_range_f32(min_group_ms, max_group_ms)
        } else {
            min_group_ms
        };
        SpurtSource {
            position,
            direction,
            next_emit_ms: self.spurt_time_ms,
            expires_ms: self.spurt_time_ms + group_ms,
        }
    }

    pub(crate) fn spawn_spurt_particle(&mut self, source: SpurtSource, emit_time_ms: f32) {
        if self.particles.len() >= self.config.max_particles {
            return;
        }
        let min_speed = self.config.min_speed.max(0.0);
        let max_speed = self.config.max_speed.max(min_speed);
        let speed = if max_speed > min_speed {
            self.fast_range_f32(min_speed, max_speed)
        } else {
            min_speed
        };
        let min_size = self.config.min_start_size.max(0.0);
        let max_size = self.config.max_start_size.max(min_size);
        let size = if max_size > min_size {
            self.fast_range_f32(min_size, max_size)
        } else {
            min_size
        };
        let lifetime_ms = self.config.lifetime_ms.max(0.0);
        let age_ms = (self.spurt_time_ms - emit_time_ms).clamp(0.0, lifetime_ms);
        let age_seconds = age_ms / 1000.0;
        let mut velocity = [
            source.direction[0] * speed,
            source.direction[1] * speed,
            source.direction[2] * speed,
        ];
        velocity[2] -= self.config.gravity_units_per_second2 * age_seconds;
        let position = [
            source.position[0] + velocity[0] * age_seconds,
            source.position[1] + velocity[1] * age_seconds,
            source.position[2] + velocity[2] * age_seconds,
        ];
        let id = self.next_particle_id;
        self.next_particle_id = self.next_particle_id.wrapping_add(1).max(1);
        let texture_frame = self.spawn_texture_frame();
        self.particles.push(ParticleInstance {
            id,
            age_ms,
            lifetime_ms,
            size,
            texture_frame,
            position,
            spawn_anchor_xy: [source.position[0], source.position[1]],
            velocity_units_per_second: velocity,
            game_color_rgba: None,
        });
    }

    pub(crate) fn spurt_birth_interval_ms(&mut self) -> f32 {
        let min_ms = self.config.min_birth_interval_ms.max(0.0);
        let max_ms = self.config.max_birth_interval_ms.max(min_ms);
        if max_ms > min_ms {
            self.fast_range_f32(min_ms, max_ms).max(1.0)
        } else {
            min_ms.max(1.0)
        }
    }

    pub(crate) fn tick_liquid_records(&mut self, delta_ms: f32) {
        let dt_seconds = delta_ms * 0.001;
        for particle in &mut self.particles {
            particle.age_ms += delta_ms;
            if particle.age_ms >= particle.lifetime_ms {
                continue;
            }
            particle.velocity_units_per_second[2] -=
                self.config.gravity_units_per_second2 * dt_seconds;
            particle.position[0] += particle.velocity_units_per_second[0] * dt_seconds;
            particle.position[1] += particle.velocity_units_per_second[1] * dt_seconds;
            particle.position[2] += particle.velocity_units_per_second[2] * dt_seconds;
        }
    }

    pub(crate) fn emit_liquid_particles(&mut self, origin: [f32; 3]) {
        if self.config.max_particles == 0 || self.config.group_count == 0 {
            return;
        }
        if self.liquid_sources.len() != self.config.group_count {
            self.liquid_sources.clear();
            self.liquid_sources.resize(
                self.config.group_count,
                LiquidSource {
                    offset: [0.0; 3],
                    direction: [0.0, 0.0, 1.0],
                    velocity: [0.0; 3],
                    remaining_emits: 0,
                },
            );
            self.liquid_source_index = 0;
        }

        let lifetime_window_ms = self.config.lifetime_ms.max(0.0) + 999.0;
        if self.liquid_time_ms - self.liquid_next_emit_ms > lifetime_window_ms {
            self.liquid_next_emit_ms = self.liquid_time_ms - lifetime_window_ms;
        }

        let birthrate_ms = self.config.birth_interval_ms.max(0.0);
        if birthrate_ms <= 0.0 {
            return;
        }
        while self.liquid_next_emit_ms < self.liquid_time_ms {
            let source_index = self.liquid_source_index % self.liquid_sources.len();
            if self.liquid_sources[source_index].remaining_emits == 0 {
                self.liquid_sources[source_index] = self.new_liquid_source();
            }

            // The global fast stream is advanced once without using the value, then
            // the following state is converted through the mantissa float path for
            // the group-cohesion roll.
            let _ = self.fast_next_u32();
            let cohesion_roll = self.fast_mantissa_unit();
            if cohesion_roll < self.config.group_cohesion.clamp(0.0, 1.0) {
                let source = self.liquid_sources[source_index];
                let backdate_ms = (self.liquid_time_ms - self.liquid_next_emit_ms).max(0.0);
                self.spawn_liquid_particle(origin, source, backdate_ms);
            }

            self.liquid_sources[source_index].remaining_emits = self.liquid_sources[source_index]
                .remaining_emits
                .saturating_sub(1);
            self.liquid_source_index = (source_index + 1) % self.liquid_sources.len();
            self.liquid_next_emit_ms += birthrate_ms + (self.fast_next_u32() % 20) as f32;
            if self.particles.len() >= self.config.max_particles {
                break;
            }
        }
    }

    pub(crate) fn new_liquid_source(&mut self) -> LiquidSource {
        let random = normalized_or(
            [
                self.fast_mantissa_signed_unit(),
                self.fast_mantissa_signed_unit(),
                self.fast_mantissa_signed_unit(),
            ],
            [0.0, 0.0, 1.0],
        );
        let cohesion = self.config.cohesion.clamp(0.0, 1.0);
        let spread = 1.0 - cohesion;
        let direction = normalized_or(
            [
                random[0] * spread,
                random[1] * spread,
                1.0 + random[2] * spread,
            ],
            [0.0, 0.0, 1.0],
        );
        let max_distance = self.config.max_distance.max(self.config.min_distance);
        let min_distance = self.config.min_distance;
        let distance_range = max_distance - min_distance;
        let offset_scale = [
            min_distance + self.fast_mantissa_unit() * distance_range,
            min_distance + self.fast_mantissa_unit() * distance_range,
            min_distance + self.fast_mantissa_unit() * distance_range,
        ];
        let max_speed = self.config.max_speed.max(self.config.min_speed);
        let min_speed = self.config.min_speed;
        let speed = min_speed + self.rand_unit() * (max_speed - min_speed);
        let min_group = self.config.min_group_ms.max(1.0) as u32;
        let max_group = self.config.max_group_ms.max(min_group as f32) as u32;
        let remaining_emits = if max_group > min_group {
            min_group + (self.fast_mantissa_unit() * (max_group - min_group) as f32).floor() as u32
        } else {
            let _ = self.fast_mantissa_unit();
            min_group
        };
        LiquidSource {
            offset: [
                direction[0] * offset_scale[0],
                direction[1] * offset_scale[1],
                direction[2] * offset_scale[2],
            ],
            direction,
            velocity: [
                direction[0] * speed,
                direction[1] * speed,
                direction[2] * speed,
            ],
            remaining_emits,
        }
    }

    pub(crate) fn spawn_liquid_particle(
        &mut self,
        origin: [f32; 3],
        source: LiquidSource,
        backdate_ms: f32,
    ) {
        if self.particles.len() >= self.config.max_particles {
            return;
        }
        let texture_frame = (self.fast_next_u32() & 3) as u8;
        let lifetime_ms = self.config.lifetime_ms.max(0.0) + (self.fast_next_u32() % 1000) as f32;
        let size_random = self.rand_unit() * 2.0 - 1.0;
        let size = self.config.start_size
            + size_random * self.config.size_variance.max(0.0) * self.config.start_size;
        let age_ms = backdate_ms.clamp(0.0, lifetime_ms);
        let age_seconds = age_ms * 0.001;
        let mut velocity = source.velocity;
        velocity[2] -= self.config.gravity_units_per_second2 * age_seconds;
        let position = [
            origin[0] + source.offset[0] + velocity[0] * age_seconds,
            origin[1] + source.offset[1] + velocity[1] * age_seconds,
            origin[2] + source.offset[2] + velocity[2] * age_seconds,
        ];
        let id = self.next_particle_id;
        self.next_particle_id = self.next_particle_id.wrapping_add(1).max(1);
        self.particles.push(ParticleInstance {
            id,
            age_ms,
            lifetime_ms,
            size,
            texture_frame,
            position,
            spawn_anchor_xy: [origin[0], origin[1]],
            velocity_units_per_second: velocity,
            game_color_rgba: None,
        });
    }
}
