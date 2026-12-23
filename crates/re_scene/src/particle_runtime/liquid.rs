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
        orientation_degrees: [f32; 3],
        emission_enabled: bool,
    ) {
        self.spurt_time_ms += delta_ms;
        if self.config.group_count != 0 && self.spurt_sources.len() != self.config.group_count {
            self.spurt_sources = (0..self.config.group_count)
                .map(|_| self.new_spurt_source())
                .collect();
        }
        // New particles are already as old as they were due ago.
        for particle in &mut self.particles {
            particle.age_ms += delta_ms;
        }
        if emission_enabled && self.config.max_particles != 0 {
            self.emit_spurt_particles(origin, orientation_degrees);
        }
        // Spurts only fall.
        let dt_seconds = delta_ms * 0.001;
        for particle in &mut self.particles {
            if particle.age_ms >= particle.lifetime_ms {
                continue;
            }
            particle.velocity_units_per_second[2] -=
                self.config.gravity_units_per_second2 * dt_seconds;
            particle.position[0] += particle.velocity_units_per_second[0] * dt_seconds;
            particle.position[1] += particle.velocity_units_per_second[1] * dt_seconds;
            particle.position[2] += particle.velocity_units_per_second[2] * dt_seconds;
        }
        self.particles
            .retain(|particle| particle.age_ms < particle.lifetime_ms);
    }

    /// Each group's births due by now, from the group's point and direction as the emitter now
    /// stands and faces.
    fn emit_spurt_particles(&mut self, origin: [f32; 3], orientation_degrees: [f32; 3]) {
        let lifetime_ms = self.config.lifetime_ms.max(0.0);
        for index in 0..self.spurt_sources.len() {
            if self.spurt_sources[index].expires_ms <= self.spurt_time_ms {
                self.spurt_sources[index] = self.new_spurt_source();
            }
            let source = self.spurt_sources[index];
            let mut next_ms = source.next_emit_ms.max(self.spurt_time_ms - lifetime_ms);
            while next_ms < self.spurt_time_ms {
                let particle =
                    self.spawn_spurt_particle(source, origin, orientation_degrees, next_ms);
                self.store_slot_particle(particle);
                next_ms += self.spurt_birth_interval_ms();
            }
            self.spurt_sources[index].next_emit_ms = next_ms;
        }
    }

    /// A spurt group: a point of the emit shape and a direction, both in the emitter's own
    /// frame, spurting from now until a random group time has passed.
    pub(crate) fn new_spurt_source(&mut self) -> SpurtSource {
        let position = self.emit_shape_point([0.0; 3], [0.0; 3]);
        let random_direction = self.rand_unit_vector();
        let velocity_variance = self.config.velocity_variance;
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
        let group_ms = (min_group_ms + self.rand_unit() * (max_group_ms - min_group_ms)).floor();
        SpurtSource {
            position,
            direction,
            next_emit_ms: self.spurt_time_ms,
            expires_ms: self.spurt_time_ms + group_ms,
        }
    }

    /// A particle of `source` due at `emit_time_ms`: it leaves the group's point as the
    /// emitter now stands, its age counted from when it was due but not moved on for it.
    pub(crate) fn spawn_spurt_particle(
        &mut self,
        source: SpurtSource,
        origin: [f32; 3],
        orientation_degrees: [f32; 3],
        emit_time_ms: f32,
    ) -> ParticleInstance {
        let size = self.config.min_start_size
            + self.rand_unit() * (self.config.max_start_size - self.config.min_start_size);
        let direction =
            crate::thing_transform_vector_for_orientation(orientation_degrees, source.direction)
                .unwrap_or(source.direction);
        let speed = self.config.min_speed
            + self.rand_unit() * (self.config.max_speed - self.config.min_speed);
        let offset =
            crate::thing_transform_vector_for_orientation(orientation_degrees, source.position)
                .unwrap_or(source.position);
        let position = [
            origin[0] + offset[0],
            origin[1] + offset[1],
            origin[2] + offset[2],
        ];
        let id = self.next_particle_id;
        self.next_particle_id = self.next_particle_id.wrapping_add(1).max(1);
        let texture_frame = self.spawn_texture_frame();
        ParticleInstance {
            id,
            age_ms: (self.spurt_time_ms - emit_time_ms).max(0.0),
            lifetime_ms: self.config.lifetime_ms.max(0.0),
            size,
            texture_frame,
            position,
            spawn_anchor_xy: [position[0], position[1]],
            velocity_units_per_second: [
                direction[0] * speed,
                direction[1] * speed,
                direction[2] * speed,
            ],
            game_color_rgba: None,
        }
    }

    pub(crate) fn spurt_birth_interval_ms(&mut self) -> f32 {
        let min_ms = self.config.min_birth_interval_ms;
        let max_ms = self.config.max_birth_interval_ms;
        (min_ms + self.rand_unit() * (max_ms - min_ms))
            .floor()
            .max(1.0)
    }

    /// Births due by now first, then every drop falls.
    pub(crate) fn tick_liquid_emitter(
        &mut self,
        delta_ms: f32,
        origin: [f32; 3],
        orientation_degrees: [f32; 3],
        emission_enabled: bool,
    ) {
        self.liquid_time_ms += delta_ms;
        for particle in &mut self.particles {
            particle.age_ms += delta_ms;
        }
        if emission_enabled {
            self.emit_liquid_particles(origin, orientation_degrees);
        }
        let dt_seconds = delta_ms * 0.001;
        for particle in &mut self.particles {
            if particle.age_ms >= particle.lifetime_ms {
                continue;
            }
            particle.velocity_units_per_second[2] -=
                self.config.gravity_units_per_second2 * dt_seconds;
            particle.position[0] += particle.velocity_units_per_second[0] * dt_seconds;
            particle.position[1] += particle.velocity_units_per_second[1] * dt_seconds;
            particle.position[2] += particle.velocity_units_per_second[2] * dt_seconds;
        }
        self.particles
            .retain(|particle| particle.age_ms < particle.lifetime_ms);
    }

    /// Births due by now, taking the groups in turn. A group whose roll fails the group
    /// cohesion passes the turn on without a birth.
    pub(crate) fn emit_liquid_particles(
        &mut self,
        origin: [f32; 3],
        orientation_degrees: [f32; 3],
    ) {
        if self.config.max_particles == 0 || self.config.group_count == 0 {
            return;
        }
        if self.liquid_sources.len() != self.config.group_count {
            self.liquid_sources = (0..self.config.group_count)
                .map(|_| self.new_liquid_source(orientation_degrees))
                .collect();
        }
        if self.liquid_next_emit_ms > self.liquid_time_ms {
            return;
        }
        let lifetime_ms = self.config.lifetime_ms.max(0.0);
        if self.liquid_time_ms - self.liquid_next_emit_ms > lifetime_ms {
            self.liquid_next_emit_ms = self.liquid_time_ms - lifetime_ms;
        }
        let birth_interval_ms = self.birth_interval_ms().max(0.0);
        let group_cohesion = self.config.group_cohesion;
        if group_cohesion <= 0.0 {
            // No roll can pass: nothing is ever born.
            return;
        }
        while self.liquid_next_emit_ms < self.liquid_time_ms {
            let index = self.liquid_turn.load(Ordering::Relaxed) % self.liquid_sources.len();
            if self.liquid_sources[index].remaining_emits == 0 {
                self.liquid_sources[index] = self.new_liquid_source(orientation_degrees);
            }
            let _ = self.fast_next_u32();
            if self.fast_mantissa_unit() < group_cohesion {
                let source = self.liquid_sources[index];
                let emit_time_ms = self.liquid_next_emit_ms;
                let particle = self.spawn_liquid_particle(origin, source, emit_time_ms);
                self.store_slot_particle(particle);
                self.liquid_next_emit_ms += (self.fast_next_u32() % 20) as f32 + birth_interval_ms;
                self.liquid_sources[index].remaining_emits =
                    self.liquid_sources[index].remaining_emits.wrapping_sub(1);
            }
            let next = (index + 1) % self.liquid_sources.len();
            self.liquid_turn.store(next, Ordering::Relaxed);
        }
    }

    /// A liquid group: a direction near where the emitter faces (the cohesion says how near),
    /// a point out along it and a velocity along it, fixed in the world from now on, for a
    /// random number of births.
    pub(crate) fn new_liquid_source(&mut self, orientation_degrees: [f32; 3]) -> LiquidSource {
        let forward =
            crate::thing_transform_vector_for_orientation(orientation_degrees, [0.0, 1.0, 0.0])
                .unwrap_or([0.0, 1.0, 0.0]);
        let forward = normalized_or(forward, [0.0, 1.0, 0.0]);
        let random = normalized_or(
            [
                self.fast_mantissa_signed_unit(),
                self.fast_mantissa_signed_unit(),
                self.fast_mantissa_signed_unit(),
            ],
            [0.0, 0.0, 1.0],
        );
        let spread = 1.0 - self.config.cohesion;
        let direction = normalized_or(
            [
                spread * random[0] + forward[0],
                spread * random[1] + forward[1],
                spread * random[2] + forward[2],
            ],
            forward,
        );
        let min_distance = self.config.min_distance;
        let distance_range = self.config.max_distance - min_distance;
        let mut offset = [0.0; 3];
        for (axis, value) in offset.iter_mut().enumerate() {
            *value = (self.fast_mantissa_unit() * distance_range + min_distance) * direction[axis];
        }
        let min_speed = self.config.min_speed;
        let speed = (self.config.max_speed - min_speed) * self.rand_unit() + min_speed;
        let min_group = self.config.min_group_ms as i64;
        let max_group = self.config.max_group_ms as i64;
        let extra = (self.fast_mantissa_unit() * (max_group - min_group) as f32) as i64;
        LiquidSource {
            offset,
            direction,
            velocity: direction.map(|axis| axis * speed),
            remaining_emits: (min_group + extra) as u32,
        }
    }

    /// A drop of `source` due at `emit_time_ms`: it leaves the group's point by the emitter as
    /// it now stands, its age counted from when it was due but not moved on for it.
    pub(crate) fn spawn_liquid_particle(
        &mut self,
        origin: [f32; 3],
        source: LiquidSource,
        emit_time_ms: f32,
    ) -> ParticleInstance {
        let texture_frame = (self.fast_next_u32() & 3) as u8;
        let lifetime_ms = self.config.lifetime_ms.max(0.0) + (self.fast_next_u32() % 1000) as f32;
        let size_random = self.rand_unit() * 2.0 - 1.0;
        let size = size_random * self.config.size_variance * self.config.start_size
            + self.config.start_size;
        let position = [
            origin[0] + source.offset[0],
            origin[1] + source.offset[1],
            origin[2] + source.offset[2],
        ];
        let id = self.next_particle_id;
        self.next_particle_id = self.next_particle_id.wrapping_add(1).max(1);
        ParticleInstance {
            id,
            age_ms: (self.liquid_time_ms - emit_time_ms).max(0.0),
            lifetime_ms,
            size,
            texture_frame,
            position,
            spawn_anchor_xy: [position[0], position[1]],
            velocity_units_per_second: source.velocity,
            game_color_rgba: Some(self.config.start_color_rgba),
        }
    }
}
