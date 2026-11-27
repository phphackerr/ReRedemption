//! Fire and flame emitters.

use super::*;

impl ParticleEmitterState {
    pub(crate) fn tick_fire_records(&mut self, delta_ms: f32) {
        let dt_seconds = delta_ms / 1000.0;
        let velocity_delta = self.fire_velocity_delta(dt_seconds);
        let drag_scale = if self.config.drag_per_second > 0.0 {
            1.0 - self.config.drag_per_second * dt_seconds
        } else {
            1.0
        };

        for particle in &mut self.particles {
            particle.age_ms += delta_ms;
            if particle.age_ms >= particle.lifetime_ms {
                continue;
            }

            particle.velocity_units_per_second[0] += velocity_delta[0];
            particle.velocity_units_per_second[1] += velocity_delta[1];
            particle.velocity_units_per_second[2] += velocity_delta[2];

            if self.config.drag_per_second > 0.0 {
                particle.velocity_units_per_second[0] *= drag_scale;
                particle.velocity_units_per_second[1] *= drag_scale;
                particle.velocity_units_per_second[2] *= drag_scale;
            }

            particle.position[0] += particle.velocity_units_per_second[0] * dt_seconds;
            particle.position[1] += particle.velocity_units_per_second[1] * dt_seconds;
            particle.position[2] += particle.velocity_units_per_second[2] * dt_seconds;

            particle.velocity_units_per_second[0] -=
                (particle.position[0] - particle.spawn_anchor_xy[0]) * dt_seconds;
            particle.velocity_units_per_second[1] -=
                (particle.position[1] - particle.spawn_anchor_xy[1]) * dt_seconds;
        }
    }

    pub(crate) fn fire_velocity_delta(&mut self, dt_seconds: f32) -> [f32; 3] {
        let mut delta = [
            0.0,
            0.0,
            -self.config.gravity_units_per_second2 * dt_seconds,
        ];
        let turbulence = self.config.turbulence.max(0.0);
        if turbulence > 0.0 {
            let direction = self.fast_random_unit_vector();
            let magnitude = turbulence * dt_seconds;
            delta[0] += direction[0] * magnitude;
            delta[1] += direction[1] * magnitude;
            delta[2] += direction[2] * magnitude;
        }
        delta
    }

    pub(crate) fn uses_fire_record_update(&self) -> bool {
        matches!(
            self.config.emitter_type,
            ParticleEmitterType::Fire | ParticleEmitterType::Flame
        )
    }
}
