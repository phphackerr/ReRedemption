//! Gas emitters.

use super::*;

pub(crate) fn normalize_gas_drag(raw_drag: f32) -> f32 {
    raw_drag * 0.001
}

impl ParticleEmitterState {
    pub(crate) fn tick_gas_records(&mut self, delta_ms: f32) {
        let dt_seconds = delta_ms * 0.001;
        let turbulence_delta = if self.config.turbulence != 0.0 {
            let direction = self.rand_unit_vector();
            let magnitude = self.config.turbulence * dt_seconds;
            [
                direction[0] * magnitude,
                direction[1] * magnitude,
                direction[2] * magnitude,
            ]
        } else {
            [0.0; 3]
        };
        let drag_scale = 1.0 - self.config.drag_per_second * dt_seconds;

        for particle in &mut self.particles {
            particle.age_ms += delta_ms;
            if particle.age_ms >= particle.lifetime_ms {
                continue;
            }

            particle.size =
                (particle.size + self.config.growth_rate_per_second * dt_seconds).max(0.0);

            particle.velocity_units_per_second[0] += turbulence_delta[0];
            particle.velocity_units_per_second[1] += turbulence_delta[1];
            particle.velocity_units_per_second[2] +=
                turbulence_delta[2] - self.config.gravity_units_per_second2 * dt_seconds;

            if self.config.drag_per_second != 0.0 {
                particle.velocity_units_per_second[0] *= drag_scale;
                particle.velocity_units_per_second[1] *= drag_scale;
                particle.velocity_units_per_second[2] *= drag_scale;
            }

            particle.position[0] += particle.velocity_units_per_second[0] * dt_seconds;
            particle.position[1] += particle.velocity_units_per_second[1] * dt_seconds;
            particle.position[2] += particle.velocity_units_per_second[2] * dt_seconds;
        }
    }

    pub(crate) fn emit_gas_particles(
        &mut self,
        delta_ms: f32,
        origin: [f32; 3],
        orientation_degrees: [f32; 3],
    ) {
        if self.config.max_particles == 0 || self.config.lifetime_ms <= 0.0 {
            return;
        }
        let lifetime_ms = self.config.lifetime_ms.max(0.0);
        if self.gas_time_ms - self.gas_next_emit_ms > lifetime_ms {
            self.gas_next_emit_ms = self.gas_time_ms - lifetime_ms;
        }

        let birthrate_ms = self.config.birth_interval_ms.max(0.0);
        if birthrate_ms <= 0.0 {
            return;
        }
        let start = self.previous_origin.unwrap_or(origin);
        let moved = [
            origin[0] - start[0],
            origin[1] - start[1],
            origin[2] - start[2],
        ];
        while self.gas_next_emit_ms < self.gas_time_ms {
            let backdate_ms = (self.gas_time_ms - self.gas_next_emit_ms).max(0.0);
            // Born where the emitter was when the birth was due.
            let back = backdate_ms / delta_ms;
            let point = self.emit_shape_point(origin, orientation_degrees);
            let point = [
                point[0] - moved[0] * back,
                point[1] - moved[1] * back,
                point[2] - moved[2] * back,
            ];
            self.spawn_gas_particle(point, backdate_ms);
            let mut interval_ms = birthrate_ms;
            if self.config.birth_interval_variance_ms != 0 {
                interval_ms +=
                    (self.fast_next_u32() % self.config.birth_interval_variance_ms) as f32;
            }
            self.gas_next_emit_ms += interval_ms;
        }
    }

    /// Births a gas particle at `origin`, `backdate_ms` old, into the next slot.
    pub(crate) fn spawn_gas_particle(&mut self, origin: [f32; 3], backdate_ms: f32) {
        let id = self.next_particle_id;
        self.next_particle_id = self.next_particle_id.wrapping_add(1).max(1);

        // The separate fast LCG is advanced once and state & 3 is stored in the
        // live record even though this field is not consumed by the Gas draw path.
        let texture_frame = (self.fast_next_u32() & 3) as u8;

        let size_unit = self.rand_unit();
        let size = self.config.start_size
            + size_unit * self.config.size_variance.max(0.0) * self.config.start_size;

        let distance_unit = self.rand_unit();
        let min_distance = self.config.min_distance;
        let max_distance = self.config.max_distance.max(min_distance);
        let distance = min_distance + distance_unit * (max_distance - min_distance);

        let direction = self.rand_unit_vector();
        let mut position = [
            origin[0] + direction[0] * distance,
            origin[1] + direction[1] * distance,
            origin[2] + direction[2] * distance,
        ];

        let speed_unit = self.rand_unit();
        let min_speed = self.config.min_speed;
        let max_speed = self.config.max_speed.max(min_speed);
        let speed = min_speed + speed_unit * (max_speed - min_speed);
        let velocity = [
            direction[0] * speed,
            direction[1] * speed,
            direction[2] * speed,
        ];

        let lifetime_unit = self.rand_unit();
        let lifetime_ms =
            self.config.lifetime_ms + lifetime_unit * self.config.lifetime_variance_ms.max(0.0);
        let age_ms = backdate_ms.clamp(0.0, lifetime_ms.max(0.0));
        if age_ms > 0.0 {
            let age_seconds = age_ms * 0.001;
            position[0] += velocity[0] * age_seconds;
            position[1] += velocity[1] * age_seconds;
            position[2] += velocity[2] * age_seconds;
        }

        self.store_slot_particle(ParticleInstance {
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
