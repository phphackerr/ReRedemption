//! Rain emitters.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RainRecord {
    pub(crate) particle_id: u32,
    pub(crate) turbulence_xy: [f32; 2],
}

impl ParticleEmitterState {
    pub(crate) fn tick_rain_records(&mut self, delta_ms: f32, origin: [f32; 3]) {
        if self.rain_records.is_empty() && self.config.max_particles != 0 {
            let radius = self.config.start_size.max(0.0);
            let count = self.config.max_particles;
            self.rain_records.reserve(count);
            self.particles.reserve(count);
            for _ in 0..count {
                let id = self.next_particle_id;
                self.next_particle_id = self.next_particle_id.wrapping_add(1).max(1);
                let position = [
                    origin[0] + self.fast_range_f32(-radius, radius),
                    origin[1] + self.fast_range_f32(-radius, radius),
                    origin[2] + self.fast_range_f32(-radius, radius),
                ];
                let texture_frame = self.spawn_texture_frame();
                self.rain_records.push(RainRecord {
                    particle_id: id,
                    turbulence_xy: [0.0; 2],
                });
                self.particles.push(ParticleInstance {
                    id,
                    age_ms: 0.0,
                    lifetime_ms: f32::MAX,
                    size: self.config.render_width.max(0.0),
                    texture_frame,
                    position,
                    spawn_anchor_xy: [origin[0], origin[1]],
                    velocity_units_per_second: self.config.velocity_units_per_second,
                    game_color_rgba: Some(self.config.start_color_rgba),
                });
            }
        }

        let dt_seconds = delta_ms * 0.001;
        let turbulence = self.config.turbulence.max(0.0);
        let max_variance = self.config.velocity_variance.max(0.0);
        let radius = self.config.start_size.max(0.0);
        let min = [origin[0] - radius, origin[1] - radius, origin[2] - radius];
        let span = radius * 2.0;

        for index in 0..self.rain_records.len() {
            let jitter = if turbulence > 0.0 {
                [
                    (self.fast_unit() * 2.0 - 1.0) * turbulence * dt_seconds,
                    (self.fast_unit() * 2.0 - 1.0) * turbulence * dt_seconds,
                ]
            } else {
                [0.0; 2]
            };
            let record = &mut self.rain_records[index];
            record.turbulence_xy[0] += jitter[0];
            record.turbulence_xy[1] += jitter[1];
            if max_variance > 0.0 {
                if record.turbulence_xy[0].abs() > max_variance {
                    record.turbulence_xy[0] = 0.0;
                }
                if record.turbulence_xy[1].abs() > max_variance {
                    record.turbulence_xy[1] = 0.0;
                }
            }

            let Some(particle) = self.particles.get_mut(index) else {
                continue;
            };
            particle.position[0] +=
                (self.config.velocity_units_per_second[0] + record.turbulence_xy[0]) * dt_seconds;
            particle.position[1] +=
                (self.config.velocity_units_per_second[1] + record.turbulence_xy[1]) * dt_seconds;
            particle.position[2] += self.config.velocity_units_per_second[2] * dt_seconds;
            if span > 0.0 {
                for axis in 0..3 {
                    particle.position[axis] =
                        (particle.position[axis] - min[axis]).rem_euclid(span) + min[axis];
                }
            }
            particle.size = self.config.render_width.max(0.0);
            particle.game_color_rgba = Some(self.config.start_color_rgba);
        }
    }

    pub fn drain_object_spawns(&mut self) -> Vec<ParticleObjectSpawn> {
        std::mem::take(&mut self.pending_object_spawns)
    }
}
