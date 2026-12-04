//! Spark, shock, magic, ring, pad and object emitters.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MagicRecord {
    pub(crate) particle_id: u32,
    pub(crate) center: [f32; 3],
    pub(crate) angle_degrees: f32,
    pub(crate) angular_velocity_degrees_per_second: f32,
    pub(crate) radius: f32,
    pub(crate) growth_per_second: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PadRecord {
    pub(crate) particle_id: u32,
    pub(crate) orientation_degrees: [f32; 3],
    pub(crate) progress: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ShockRecord {
    pub(crate) particle_id: u32,
    pub(crate) orientation_degrees: [f32; 3],
    pub(crate) remaining_life_fraction: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleObjectSpawn {
    pub emitter_name: String,
    pub template_name: String,
    pub position: [f32; 3],
    pub lifetime_ms: f32,
}

impl ParticleEmitterState {
    pub(crate) fn tick_sparks_records(&mut self, delta_ms: f32) {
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

    pub(crate) fn emit_sparks_particles(
        &mut self,
        origin: [f32; 3],
        orientation_degrees: [f32; 3],
        frame_delta_ms: f32,
    ) {
        if self.config.max_particles == 0 || self.config.lifetime_ms <= 0.0 {
            return;
        }
        let lifetime_ms = self.config.lifetime_ms.max(0.0);
        if self.sparks_time_ms - self.sparks_next_emit_ms > lifetime_ms {
            self.sparks_next_emit_ms = self.sparks_time_ms - lifetime_ms;
        }
        let start = self.previous_origin.unwrap_or(origin);
        let moved = [
            origin[0] - start[0],
            origin[1] - start[1],
            origin[2] - start[2],
        ];
        while self.sparks_next_emit_ms < self.sparks_time_ms {
            let backdate_ms = (self.sparks_time_ms - self.sparks_next_emit_ms).max(0.0);
            // Each burst leaves where the emitter was when it was due.
            let back = backdate_ms / frame_delta_ms.max(0.001);
            let point = self.emit_shape_point(origin, orientation_degrees);
            let point = [
                point[0] - moved[0] * back,
                point[1] - moved[1] * back,
                point[2] - moved[2] * back,
            ];
            let burst = (self.rand_unit() * self.config.emission_count_hint as f32) as usize + 1;
            self.spawn_sparks_burst(point, burst, backdate_ms, frame_delta_ms);
            self.sparks_next_emit_ms += self.sparks_birth_interval_ms();
        }
    }

    pub(crate) fn sparks_birth_interval_ms(&mut self) -> f32 {
        let min_ms = self.config.min_birth_interval_ms.max(0.0);
        let max_ms = self.config.max_birth_interval_ms.max(min_ms);
        if max_ms > min_ms {
            let span = (max_ms - min_ms).max(1.0) as u32;
            min_ms + (self.fast_next_u32() % span) as f32
        } else {
            min_ms.max(1.0)
        }
    }

    pub(crate) fn spawn_sparks_burst(
        &mut self,
        origin: [f32; 3],
        count: usize,
        backdate_ms: f32,
        frame_delta_ms: f32,
    ) {
        for _ in 0..count {
            let variance_speed = self.rand_unit() * self.config.velocity_variance;
            let direction = self.rand_unit_vector();
            let mut velocity = [
                self.config.velocity_units_per_second[0] + direction[0] * variance_speed,
                self.config.velocity_units_per_second[1] + direction[1] * variance_speed,
                self.config.velocity_units_per_second[2] + direction[2] * variance_speed,
            ];
            let backdate_seconds = backdate_ms * 0.001;
            let mut position = [
                origin[0] + velocity[0] * backdate_seconds,
                origin[1] + velocity[1] * backdate_seconds,
                origin[2] + velocity[2] * backdate_seconds,
            ];
            let frame_dt_seconds = frame_delta_ms.max(0.0) * 0.001;
            velocity[2] -= self.config.gravity_units_per_second2 * frame_dt_seconds;
            position[0] += velocity[0] * frame_dt_seconds;
            position[1] += velocity[1] * frame_dt_seconds;
            position[2] += velocity[2] * frame_dt_seconds;
            let color_t = self.rand_unit();
            let game_color_rgba = Some(lerp_color(
                self.config.start_color_min_rgba,
                self.config.start_color_max_rgba,
                color_t,
            ));
            let id = self.next_particle_id;
            self.next_particle_id = self.next_particle_id.wrapping_add(1).max(1);
            let texture_frame = self.spawn_texture_frame();
            // Catch-up advances spawn position but still assigns death from the
            // current absolute game time, so the particle starts at age zero here.
            self.store_slot_particle(ParticleInstance {
                id,
                age_ms: 0.0,
                lifetime_ms: self.config.lifetime_ms.max(0.0),
                size: self.config.start_size.max(0.0),
                texture_frame,
                position,
                spawn_anchor_xy: [origin[0], origin[1]],
                velocity_units_per_second: velocity,
                game_color_rgba,
            });
        }
    }

    pub(crate) fn tick_pad_records(
        &mut self,
        delta_ms: f32,
        origin: [f32; 3],
        orientation_degrees: [f32; 3],
        emission_enabled: bool,
    ) {
        if self.pad_records.is_empty() && emission_enabled && self.config.max_particles != 0 {
            let count = usize::try_from(self.config.emission_count_hint.max(1))
                .unwrap_or(usize::MAX)
                .min(self.config.max_particles);
            for _ in 0..count {
                let id = self.next_particle_id;
                self.next_particle_id = self.next_particle_id.wrapping_add(1).max(1);
                let texture_frame = self.spawn_texture_frame();
                self.pad_records.push(PadRecord {
                    particle_id: id,
                    orientation_degrees,
                    progress: 0.0,
                });
                self.particles.push(ParticleInstance {
                    id,
                    age_ms: 0.0,
                    lifetime_ms: self.config.lifetime_ms.max(1.0),
                    size: self.config.end_size.max(0.0),
                    texture_frame,
                    position: [origin[0], origin[1], origin[2] + 1.0],
                    spawn_anchor_xy: [origin[0], origin[1]],
                    velocity_units_per_second: [0.0; 3],
                    game_color_rgba: Some(self.config.end_color_rgba),
                });
            }
        }

        let dt_seconds = delta_ms * 0.001;
        let progress_delta = delta_ms / self.config.lifetime_ms.max(1.0);
        for record in &mut self.pad_records {
            if emission_enabled {
                record.progress = (record.progress + progress_delta).min(1.0);
            } else {
                record.progress = (record.progress - progress_delta).max(0.0);
            }
            if record.progress > 0.0 {
                record.orientation_degrees = crate::integrate_game_thing_rotational_velocity(
                    record.orientation_degrees,
                    self.config.rotational_velocity_degrees_per_second,
                    dt_seconds,
                );
            }
            let Some(particle) = self
                .particles
                .iter_mut()
                .find(|particle| particle.id == record.particle_id)
            else {
                continue;
            };
            particle.age_ms = record.progress * particle.lifetime_ms;
            particle.size = self.config.end_size
                + (self.config.start_size - self.config.end_size) * record.progress;
            particle.position = [origin[0], origin[1], origin[2] + 1.0];
            particle.game_color_rgba = Some(lerp_color(
                self.config.end_color_rgba,
                self.config.start_color_rgba,
                record.progress,
            ));
        }
    }

    pub(crate) fn tick_shock_records(
        &mut self,
        delta_ms: f32,
        origin: [f32; 3],
        orientation_degrees: [f32; 3],
        emission_enabled: bool,
    ) {
        self.shock_time_ms += delta_ms;
        if emission_enabled && self.config.max_particles != 0 && self.shock_remaining_spawns != 0 {
            let interval_ms = self.config.birth_interval_ms.max(1.0);
            while self.shock_next_emit_ms <= self.shock_time_ms && self.shock_remaining_spawns != 0
            {
                self.spawn_shock_particle(origin, orientation_degrees);
                self.shock_next_emit_ms += interval_ms;
                self.shock_remaining_spawns = self.shock_remaining_spawns.wrapping_sub(1);
            }
        }

        let dt_seconds = delta_ms * 0.001;
        let life_delta = delta_ms / self.config.lifetime_ms.max(1.0);
        for record in &mut self.shock_records {
            if record.remaining_life_fraction <= 0.0 {
                continue;
            }
            record.remaining_life_fraction = (record.remaining_life_fraction - life_delta).max(0.0);
            let Some(particle) = self
                .particles
                .iter_mut()
                .find(|particle| particle.id == record.particle_id)
            else {
                continue;
            };
            if record.remaining_life_fraction <= 0.0 {
                particle.age_ms = particle.lifetime_ms;
                continue;
            }
            record.orientation_degrees = crate::integrate_game_thing_rotational_velocity(
                record.orientation_degrees,
                self.config.rotational_velocity_degrees_per_second,
                dt_seconds,
            );
            particle.size += self.config.growth_rate_per_second * dt_seconds;
            particle.age_ms = (1.0 - record.remaining_life_fraction) * particle.lifetime_ms;
            particle.game_color_rgba = Some(lerp_color(
                self.config.end_color_rgba,
                self.config.start_color_rgba,
                record.remaining_life_fraction,
            ));
        }
    }

    pub(crate) fn spawn_shock_particle(&mut self, origin: [f32; 3], orientation_degrees: [f32; 3]) {
        if self.config.max_particles == 0 {
            return;
        }
        let orientation_degrees = if self.config.flags & 1 != 0 {
            [0.0; 3]
        } else {
            orientation_degrees
        };
        let id = self.next_particle_id;
        self.next_particle_id = self.next_particle_id.wrapping_add(1).max(1);
        let texture_frame = self.spawn_texture_frame();
        let particle = ParticleInstance {
            id,
            age_ms: 0.0,
            lifetime_ms: self.config.lifetime_ms.max(1.0),
            size: self.config.start_size,
            texture_frame,
            position: [origin[0], origin[1], origin[2] + 1.0],
            spawn_anchor_xy: [origin[0], origin[1]],
            velocity_units_per_second: [0.0; 3],
            game_color_rgba: Some(self.config.start_color_rgba),
        };
        let record = ShockRecord {
            particle_id: id,
            orientation_degrees,
            remaining_life_fraction: 1.0,
        };

        if self.shock_records.len() < self.config.max_particles {
            self.shock_records.push(record);
            self.particles.push(particle);
        } else {
            let slot = self.shock_slot_index % self.config.max_particles;
            let old_id = self.shock_records[slot].particle_id;
            self.shock_records[slot] = record;
            if let Some(existing) = self
                .particles
                .iter_mut()
                .find(|particle| particle.id == old_id)
            {
                *existing = particle;
            } else {
                self.particles.push(particle);
            }
        }
        self.shock_slot_index = (self.shock_slot_index + 1) % self.config.max_particles;
    }

    pub(crate) fn ring_billboard_snapshot(&self) -> Vec<ParticleBillboard> {
        let segments = self.config.ring_segments.max(1);
        let texture_step = self.config.texture_rate / segments as f32;
        let mut billboards = Vec::new();
        for record in self
            .shock_records
            .iter()
            .filter(|record| record.remaining_life_fraction > 0.0)
        {
            let Some(particle) = self
                .particles
                .iter()
                .find(|particle| particle.id == record.particle_id)
            else {
                continue;
            };
            let remaining = record.remaining_life_fraction;
            let height = self.config.ring_end_height
                + (self.config.ring_start_height - self.config.ring_end_height) * remaining;
            let base_color = lerp_color(
                self.config.end_color_rgba,
                self.config.start_color_rgba,
                remaining,
            );
            let top_color = lerp_color(
                self.config.ring_end_color_max_rgba,
                self.config.ring_start_color_max_rgba,
                remaining,
            );
            let follows_owner = self.config.flags & 1 != 0;
            let center = if follows_owner {
                [
                    self.ring_owner_origin[0],
                    self.ring_owner_origin[1],
                    self.ring_owner_origin[2] + 1.0,
                ]
            } else {
                particle.position
            };
            // The ring keeps its own spin; one that follows its owner is also carried and
            // turned with the owner, standing one unit up in the owner's frame.
            let transform = |local: [f32; 3]| {
                let spun = crate::thing_transform_vector_for_orientation(
                    record.orientation_degrees,
                    local,
                )
                .unwrap_or(local);
                if follows_owner {
                    let raised = [spun[0], spun[1], spun[2] + 1.0];
                    let offset = crate::thing_transform_vector_for_orientation(
                        self.ring_owner_orientation_degrees,
                        raised,
                    )
                    .unwrap_or(raised);
                    [
                        self.ring_owner_origin[0] + offset[0],
                        self.ring_owner_origin[1] + offset[1],
                        self.ring_owner_origin[2] + offset[2],
                    ]
                } else {
                    [
                        center[0] + spun[0],
                        center[1] + spun[1],
                        center[2] + spun[2],
                    ]
                }
            };
            for segment in 0..segments {
                let next = segment + 1;
                let angle0 = std::f32::consts::TAU * segment as f32 / segments as f32;
                let angle1 = std::f32::consts::TAU * next as f32 / segments as f32;
                let radius = particle.size;
                let bottom0 = transform([radius * angle0.cos(), radius * angle0.sin(), 0.0]);
                let top0 = transform([radius * angle0.cos(), radius * angle0.sin(), height]);
                let bottom1 = transform([radius * angle1.cos(), radius * angle1.sin(), 0.0]);
                let top1 = transform([radius * angle1.cos(), radius * angle1.sin(), height]);
                let u0 = segment as f32 * texture_step;
                let u1 = next as f32 * texture_step;
                billboards.push(ParticleBillboard {
                    emitter_name: self.config.name.clone(),
                    particle_id: record
                        .particle_id
                        .wrapping_mul(64)
                        .wrapping_add(segment as u32),
                    material_index: self.config.material_index,
                    material_blend: self.config.material_blend,
                    texture_indices: self.config.texture_indices.clone(),
                    center,
                    size: 0.0,
                    color_rgba: base_color,
                    age_fraction: 1.0 - remaining,
                    texture_frame: 0,
                    atlas_frame_count: 1,
                    world_corners: Some([bottom0, top0, top1, bottom1]),
                    world_corner_colors: Some([base_color, top_color, top_color, base_color]),
                    world_corner_uvs: Some([[u0, 0.0], [u0, 1.0], [u1, 1.0], [u1, 0.0]]),
                    streak_end: None,
                    streak_offsets: None,
                    streak_basis_origin: None,
                    streak_twist_degrees: None,
                });
            }
        }
        billboards
    }

    pub(crate) fn emit_magic_particles(&mut self, origin: [f32; 3]) {
        if self.config.max_particles == 0 || self.config.lifetime_ms <= 0.0 {
            return;
        }
        let lifetime_ms = self.config.lifetime_ms.max(0.0);
        if self.magic_time_ms - self.magic_next_emit_ms > lifetime_ms {
            self.magic_next_emit_ms = self.magic_time_ms - lifetime_ms;
        }

        while self.magic_next_emit_ms < self.magic_time_ms {
            let backdate_ms = (self.magic_time_ms - self.magic_next_emit_ms).max(0.0);
            self.spawn_magic_particle(origin, backdate_ms);
            self.magic_next_emit_ms += self.magic_birth_interval_ms();
            if self.particles.len() >= self.config.max_particles {
                break;
            }
        }
    }

    pub(crate) fn magic_birth_interval_ms(&mut self) -> f32 {
        let min_ms = self.config.min_birth_interval_ms.max(0.0);
        let max_ms = self.config.max_birth_interval_ms.max(min_ms);
        if max_ms != min_ms {
            min_ms + self.fast_unit() * (max_ms - min_ms)
        } else {
            min_ms.max(1.0)
        }
    }

    pub(crate) fn spawn_magic_particle(&mut self, origin: [f32; 3], backdate_ms: f32) {
        if self.particles.len() >= self.config.max_particles {
            return;
        }
        let dt_seconds = backdate_ms * 0.001;
        let center = [
            origin[0] + self.config.velocity_units_per_second[0] * dt_seconds,
            origin[1] + self.config.velocity_units_per_second[1] * dt_seconds,
            origin[2] + self.config.velocity_units_per_second[2] * dt_seconds,
        ];
        let angular_velocity = self.config.min_speed
            + self.fast_unit() * (self.config.max_speed - self.config.min_speed);
        let radius = self.config.min_radius
            + self.fast_unit() * (self.config.max_radius - self.config.min_radius);
        let growth = self.config.min_growth
            + self.fast_unit() * (self.config.max_growth - self.config.min_growth);
        let angle_degrees = self.fast_unit() * 360.0;
        let id = self.next_particle_id;
        self.next_particle_id = self.next_particle_id.wrapping_add(1).max(1);
        let texture_frame = self.spawn_texture_frame();

        self.magic_records.push(MagicRecord {
            particle_id: id,
            center,
            angle_degrees,
            angular_velocity_degrees_per_second: angular_velocity,
            radius,
            growth_per_second: growth,
        });
        self.particles.push(ParticleInstance {
            id,
            age_ms: 0.0,
            lifetime_ms: self.config.lifetime_ms.max(0.0),
            size: self.config.start_size.max(0.0),
            texture_frame,
            position: center,
            spawn_anchor_xy: [origin[0], origin[1]],
            velocity_units_per_second: self.config.velocity_units_per_second,
            game_color_rgba: None,
        });
    }

    pub(crate) fn tick_magic_records(&mut self, delta_ms: f32) {
        let dt_seconds = delta_ms * 0.001;
        for particle in &mut self.particles {
            particle.age_ms += delta_ms;
        }
        for record in &mut self.magic_records {
            let Some(particle) = self
                .particles
                .iter_mut()
                .find(|particle| particle.id == record.particle_id)
            else {
                continue;
            };
            if particle.age_ms >= particle.lifetime_ms {
                continue;
            }
            record.center[0] += self.config.velocity_units_per_second[0] * dt_seconds;
            record.center[1] += self.config.velocity_units_per_second[1] * dt_seconds;
            record.center[2] += self.config.velocity_units_per_second[2] * dt_seconds;
            record.angle_degrees += record.angular_velocity_degrees_per_second * dt_seconds;
            record.radius += record.growth_per_second * dt_seconds;
            particle.position = record.center;
        }
    }

    pub(crate) fn tick_object_emitter(
        &mut self,
        delta_ms: f32,
        origin: [f32; 3],
        emission_enabled: bool,
    ) {
        self.object_time_ms += delta_ms;
        if !emission_enabled {
            return;
        }
        let Some(template_name) = self.config.template_name.clone() else {
            return;
        };
        let lifetime_ms = self.config.lifetime_ms.max(0.0);
        if lifetime_ms <= 0.0 {
            self.object_next_emit_ms = self.object_time_ms;
            return;
        }
        if self.object_time_ms - self.object_next_emit_ms > lifetime_ms {
            self.object_next_emit_ms = self.object_time_ms - lifetime_ms;
        }
        let interval_ms = self.config.birth_interval_ms.max(1.0);
        while self.object_next_emit_ms < self.object_time_ms {
            let position = self.object_spawn_position(origin);
            self.pending_object_spawns.push(ParticleObjectSpawn {
                emitter_name: self.config.name.clone(),
                template_name: template_name.clone(),
                position,
                lifetime_ms,
            });
            self.object_next_emit_ms += interval_ms;
        }
    }

    pub(crate) fn object_spawn_position(&mut self, origin: [f32; 3]) -> [f32; 3] {
        if self.config.emit_shape != 2 || self.config.emit_radius <= 0.0 {
            return origin;
        }
        let radius = self.config.emit_radius;
        for _ in 0..64 {
            let x = self.fast_signed_unit() * radius;
            let y = self.fast_signed_unit() * radius;
            if x * x + y * y <= radius * radius {
                return [origin[0] + x, origin[1] + y, origin[2]];
            }
        }
        origin
    }
}
