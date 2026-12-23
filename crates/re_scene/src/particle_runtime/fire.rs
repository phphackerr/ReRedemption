//! Fire and flame emitters.

use super::*;

/// How far each axis of a flame's velocity may stray, as a fraction of it.
const FLAME_VELOCITY_VARIANCE: f32 = 0.5;

impl ParticleEmitterState {
    pub(crate) fn tick_fire_records(&mut self, delta_ms: f32) {
        let dt_seconds = delta_ms / 1000.0;
        let velocity_delta = self.fire_velocity_delta(dt_seconds);
        let drag_scale = 1.0 - self.config.drag_per_second * dt_seconds;
        // Fire drifts back over the spot it rose from; flames fly free.
        let pulled_back = self.config.emitter_type == ParticleEmitterType::Fire;

        for particle in &mut self.particles {
            particle.age_ms += delta_ms;
            if particle.age_ms >= particle.lifetime_ms {
                continue;
            }

            particle.velocity_units_per_second[0] += velocity_delta[0];
            particle.velocity_units_per_second[1] += velocity_delta[1];
            particle.velocity_units_per_second[2] += velocity_delta[2];

            if self.config.drag_per_second != 0.0 {
                particle.velocity_units_per_second[0] *= drag_scale;
                particle.velocity_units_per_second[1] *= drag_scale;
                particle.velocity_units_per_second[2] *= drag_scale;
            }

            particle.position[0] += particle.velocity_units_per_second[0] * dt_seconds;
            particle.position[1] += particle.velocity_units_per_second[1] * dt_seconds;
            particle.position[2] += particle.velocity_units_per_second[2] * dt_seconds;

            if !pulled_back {
                continue;
            }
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
        let turbulence = self.config.turbulence;
        if turbulence != 0.0 {
            let direction = self.rand_unit_vector();
            let magnitude = turbulence * dt_seconds;
            let push = [
                direction[0] * magnitude,
                direction[1] * magnitude,
                direction[2] * magnitude,
            ];
            if self.config.emitter_type == ParticleEmitterType::Flame {
                // A turbulent flame is pushed about in place of falling.
                delta = push;
            } else {
                delta[0] += push[0];
                delta[1] += push[1];
                delta[2] += push[2];
            }
        }
        delta
    }

    /// Births the fire or flame particles due over the last `delta_ms`: one per birth interval
    /// plus up to the interval variance, never catching up on more than a lifespan, each slot
    /// taken in turn even from a particle still alive.
    pub(crate) fn emit_fire_particles(
        &mut self,
        delta_ms: f32,
        origin: [f32; 3],
        orientation_degrees: [f32; 3],
    ) {
        if self.config.max_particles == 0 || self.config.lifetime_ms <= 0.0 {
            return;
        }
        if self.config.birth_interval_ms <= 0.0 {
            if self.particles.is_empty() {
                self.spawn_particles(origin, self.static_particle_count(), 0.0);
            }
            return;
        }
        // How far the time is past the next birth.
        self.emit_accumulator_ms += delta_ms;
        if self.emit_accumulator_ms > self.config.lifetime_ms {
            self.emit_accumulator_ms = self.config.lifetime_ms;
        }
        let start = self.previous_origin.unwrap_or(origin);
        let moved = [
            origin[0] - start[0],
            origin[1] - start[1],
            origin[2] - start[2],
        ];
        while self.emit_accumulator_ms > 0.0 {
            let age_ms = self.emit_accumulator_ms;
            // Born where the emitter was when the birth was due.
            let back = age_ms / delta_ms;
            let point = self.emit_shape_point(origin, orientation_degrees);
            let point = [
                point[0] - moved[0] * back,
                point[1] - moved[1] * back,
                point[2] - moved[2] * back,
            ];
            let particle = self.spawn_fire_particle(point, age_ms, orientation_degrees);
            self.store_slot_particle(particle);
            let mut interval_ms = self.birth_interval_ms();
            if self.config.birth_interval_variance_ms != 0 {
                interval_ms +=
                    (self.fast_next_u32() % self.config.birth_interval_variance_ms) as f32;
            }
            self.emit_accumulator_ms -= interval_ms.max(1.0);
        }
    }

    fn spawn_fire_particle(
        &mut self,
        point: [f32; 3],
        age_ms: f32,
        orientation_degrees: [f32; 3],
    ) -> ParticleInstance {
        let id = self.next_particle_id;
        self.next_particle_id = self.next_particle_id.wrapping_add(1).max(1);
        let frame = (self.fast_next_u32() & 3) as u8;
        let texture_frame =
            if self.sprite_atlas_frame_count() > 1 || self.config.texture_indices.len() > 1 {
                frame
            } else {
                0
            };
        let size = self.config.start_size
            + self.rand_unit() * self.config.size_variance * self.config.start_size;
        let mut lifetime_ms = self.config.lifetime_ms.floor();
        let lifetime_variance = self.config.lifetime_variance_ms.max(0.0) as u32;
        if lifetime_variance != 0 {
            lifetime_ms += (self.fast_next_u32() % lifetime_variance) as f32;
        }
        let (mut position, velocity) = if self.config.emitter_type == ParticleEmitterType::Flame {
            // Flames leave along their velocity, turned with the emitter, each axis scaled by
            // 0.75 to 1.25.
            let along = crate::thing_transform_vector_for_orientation(
                orientation_degrees,
                self.config.velocity_units_per_second,
            )
            .unwrap_or(self.config.velocity_units_per_second);
            let spread = FLAME_VELOCITY_VARIANCE;
            let base = 1.0 - spread * 0.5;
            let velocity = [
                (self.rand_unit() * spread + base) * along[0],
                (self.rand_unit() * spread + base) * along[1],
                (self.rand_unit() * spread + base) * along[2],
            ];
            (point, velocity)
        } else {
            let distance = self.fast_mantissa_unit()
                * (self.config.max_distance - self.config.min_distance)
                + self.config.min_distance;
            let direction = self.rand_unit_vector();
            let position = [
                point[0] + direction[0] * distance,
                point[1] + direction[1] * distance,
                point[2] + direction[2] * distance,
            ];
            let speed = (self.config.max_speed - self.config.min_speed) * self.rand_unit()
                + self.config.min_speed;
            (
                position,
                [
                    direction[0] * speed,
                    direction[1] * speed,
                    direction[2] * speed,
                ],
            )
        };
        let age_seconds = age_ms * 0.001;
        position[0] += velocity[0] * age_seconds;
        position[1] += velocity[1] * age_seconds;
        position[2] += velocity[2] * age_seconds;
        ParticleInstance {
            id,
            age_ms,
            lifetime_ms,
            size,
            texture_frame,
            position,
            spawn_anchor_xy: [point[0], point[1]],
            velocity_units_per_second: velocity,
            game_color_rgba: None,
        }
    }

    /// Puts `particle` in the next slot, replacing whatever particle still held it.
    pub(crate) fn store_slot_particle(&mut self, particle: ParticleInstance) {
        let slots = self.slots();
        if slots == 0 {
            return;
        }
        if self.fire_slot_index >= slots {
            self.fire_slot_index = 0;
        }
        let index = self.fire_slot_index;
        if let Some(previous) = self.fire_slot_ids.get(index).copied() {
            self.particles.retain(|existing| existing.id != previous);
            self.fire_slot_ids[index] = particle.id;
        } else {
            self.fire_slot_ids.push(particle.id);
        }
        if particle.age_ms < particle.lifetime_ms {
            self.particles.push(particle);
        }
        self.fire_slot_index = (index + 1) % slots;
    }

    /// A point of the emitter's shape around `origin`, turned with the emitter: 1 a line
    /// along the emit direction, 2 a disc, 3 a rectangle, 4 a ball (not moved to the
    /// emitter), 5 a cylinder, 6 a box, 7 a ring; anything else the origin itself.
    pub(crate) fn emit_shape_point(
        &mut self,
        origin: [f32; 3],
        orientation_degrees: [f32; 3],
    ) -> [f32; 3] {
        let radius = self.config.emit_radius;
        let height = self.config.emit_height;
        let width = self.config.emit_width;
        let local = match self.config.emit_shape {
            1 => {
                let along = self.rand_unit();
                let line = self.config.emit_vector;
                [line[0] * along, line[1] * along, line[2] * along]
            }
            2 => {
                let [x, y] = self.rand_disc_point(radius);
                [x, y, 0.0]
            }
            3 => {
                let x = (self.rand_unit() - 0.5) * width * 2.0;
                let y = (self.rand_unit() - 0.5) * height * 2.0;
                [x, y, 0.0]
            }
            4 => {
                let span = radius * 2.0;
                loop {
                    let point = [
                        self.rand_unit() * span - radius,
                        self.rand_unit() * span - radius,
                        self.rand_unit() * span - radius,
                    ];
                    if vector_length_squared(point) <= radius * radius {
                        return point;
                    }
                }
            }
            5 => {
                let [x, y] = self.rand_disc_point(radius);
                [x, y, self.rand_unit() * height]
            }
            6 => {
                let x = (self.rand_unit() - 0.5) * width * 2.0;
                let y = (self.rand_unit() - 0.5) * height * 2.0;
                let z = (self.rand_unit() - 0.5) * radius * 2.0;
                [x, y, z]
            }
            7 => {
                let angle = (self.rand_unit() * 360.0).to_radians();
                let z = self.rand_unit() * height;
                [angle.sin() * radius, angle.cos() * radius, z]
            }
            _ => return origin,
        };
        let offset = crate::thing_transform_vector_for_orientation(orientation_degrees, local)
            .unwrap_or(local);
        [
            origin[0] + offset[0],
            origin[1] + offset[1],
            origin[2] + offset[2],
        ]
    }

    /// A point in the disc of `radius`, drawn again until it falls inside.
    fn rand_disc_point(&mut self, radius: f32) -> [f32; 2] {
        let span = radius * 2.0;
        loop {
            let x = self.rand_unit() * span - radius;
            let y = self.rand_unit() * span - radius;
            if x * x + y * y <= radius * radius {
                return [x, y];
            }
        }
    }

    pub(crate) fn uses_fire_record_update(&self) -> bool {
        matches!(
            self.config.emitter_type,
            ParticleEmitterType::Fire | ParticleEmitterType::Flame
        )
    }
}
