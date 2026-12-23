//! Rain emitters.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RainRecord {
    pub(crate) particle_id: u32,
    pub(crate) turbulence_xy: [f32; 2],
}

/// Rain that has stopped: since when, when it next thins by a drop, and how many are left of
/// those it has at full density.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RainStop {
    elapsed_ms: f32,
    next_thin_ms: f32,
    left: usize,
}

impl ParticleEmitterState {
    /// Where the scene is seen from; rain falls in a box around it.
    pub fn set_view_position(&mut self, position: Option<[f32; 3]>) {
        self.view_position = position;
    }

    /// Rain keeps its drops in a box `startsize` across around where the scene is seen from.
    /// Drops fall at the emitter's velocity, drift sideways by a random walk and wrap round
    /// the box. Once stopped, the rain thins by a drop each birth interval.
    pub(crate) fn tick_rain_records(
        &mut self,
        delta_ms: f32,
        origin: [f32; 3],
        emission_enabled: bool,
    ) {
        let size = self.config.start_size;
        if emission_enabled && self.rain_stop.take().is_some() {
            // Rain that starts again falls in full.
            self.rain_records.clear();
            self.particles.clear();
        }
        if self.rain_records.is_empty() && self.rain_stop.is_none() {
            let count = self.slots();
            self.rain_records.reserve(count);
            self.particles.reserve(count);
            for _ in 0..count {
                let id = self.next_particle_id;
                self.next_particle_id = self.next_particle_id.wrapping_add(1).max(1);
                let mut position = [0.0; 3];
                for axis in &mut position {
                    *axis = (self.rand_unit() - 0.5) * size * 2.0;
                }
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
                    spawn_anchor_xy: [0.0; 2],
                    velocity_units_per_second: self.config.velocity_units_per_second,
                    game_color_rgba: Some(self.config.start_color_rgba),
                });
            }
        }

        let dt_seconds = delta_ms * 0.001;
        let turbulence_step = self.config.turbulence * dt_seconds;
        if turbulence_step != 0.0 {
            let max_turbulence = self.config.velocity_variance;
            for index in 0..self.rain_records.len() {
                let x = (self.rand_unit() * 2.0 - 1.0) * turbulence_step;
                let y = (self.rand_unit() * 2.0 - 1.0) * turbulence_step;
                let record = &mut self.rain_records[index];
                record.turbulence_xy[0] += x;
                record.turbulence_xy[1] += y;
                for value in &mut record.turbulence_xy {
                    if value.abs() > max_turbulence {
                        *value = 0.0;
                    }
                }
                let turbulence = record.turbulence_xy;
                if let Some(particle) = self.particles.get_mut(index) {
                    particle.position[0] += turbulence[0] * dt_seconds;
                    particle.position[1] += turbulence[1] * dt_seconds;
                }
            }
        }

        if !emission_enabled {
            let mut stop = self.rain_stop.unwrap_or(RainStop {
                elapsed_ms: 0.0,
                next_thin_ms: 0.0,
                left: self.config.max_particles,
            });
            stop.elapsed_ms += delta_ms;
            let interval_ms = self.birth_interval_ms();
            while self.scaled_count(stop.left) > 0 && stop.next_thin_ms < stop.elapsed_ms {
                stop.left -= 1;
                if interval_ms <= 0.0 {
                    stop.left = 0;
                }
                stop.next_thin_ms += interval_ms;
            }
            self.rain_stop = Some(stop);
            let count = self.scaled_count(stop.left);
            self.rain_records.truncate(count);
            self.particles.truncate(count);
        }

        let center = self.view_position.unwrap_or(origin);
        let min = center.map(|axis| axis - size * 0.5);
        let max = center.map(|axis| axis + size * 0.5);
        let velocity = self.config.velocity_units_per_second;
        for particle in &mut self.particles {
            for axis in 0..3 {
                let mut value = particle.position[axis] + velocity[axis] * dt_seconds;
                if value > max[axis] {
                    value = (value - min[axis]) % size + min[axis];
                } else if value < min[axis] {
                    value = max[axis] - (max[axis] - value) % size;
                }
                particle.position[axis] = value;
            }
            particle.size = self.config.render_width.max(0.0);
            particle.game_color_rgba = Some(self.config.start_color_rgba);
        }
    }

    pub fn drain_object_spawns(&mut self) -> Vec<ParticleObjectSpawn> {
        std::mem::take(&mut self.pending_object_spawns)
    }
}
