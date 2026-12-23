//! Trail and beam emitters.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TrailRecord {
    pub(crate) particle_id: u32,
    pub(crate) start: [f32; 3],
    pub(crate) end: [f32; 3],
    pub(crate) remaining_life_fraction: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BeamRecord {
    pub(crate) particle_id: u32,
    pub(crate) remaining_life_fraction: f32,
    pub(crate) width: f32,
    pub(crate) sample_offsets: Vec<f32>,
    pub(crate) texture_u: f32,
    pub(crate) next_update_ms: f32,
    pub(crate) twist_degrees: f32,
}

pub(crate) fn regenerate_beam_offsets(
    record: &mut BeamRecord,
    sinus: bool,
    turbulence: f32,
    frequency: f32,
    segment_size: f32,
    distance: f32,
    game_random: Option<&re_core::rng::SharedRandom>,
    rng: &mut ParticleRng,
) {
    if record.sample_offsets.is_empty() {
        return;
    }
    let last = record.sample_offsets.len() - 1;
    // One rand() value is consumed before the subtype branch. Sinus uses it
    // as the phase offset; noise still consumes it before drawing per-sample RNG.
    let random_phase = particle_random_unit(game_random, rng) * (turbulence * 2.0);
    if sinus {
        let half_distance = distance * 0.5;
        for (index, offset) in record.sample_offsets.iter_mut().enumerate() {
            let along = index as f32 * segment_size;
            let envelope = if half_distance > 0.0001 {
                1.0 - (along - half_distance).abs() / half_distance
            } else {
                0.0
            };
            let phase_degrees = (random_phase + along) * frequency;
            *offset = phase_degrees.to_radians().sin() * turbulence * envelope;
        }
    } else {
        for (index, offset) in record.sample_offsets.iter_mut().enumerate() {
            if index == 0 || index == last {
                *offset = 0.0;
            } else {
                *offset = particle_random_unit(game_random, rng) * (turbulence * 2.0) - turbulence;
            }
        }
    }
    record.twist_degrees = particle_random_unit(game_random, rng) * 360.0;
}

impl ParticleEmitterState {
    pub fn set_beam_endpoint(&mut self, endpoint: Option<[f32; 3]>) {
        self.beam_endpoint = endpoint;
    }

    /// Draws the trail with a line lying at `line` in the world from now on.
    pub fn set_trail_line(&mut self, line: [[f32; 3]; 2]) {
        self.trail_line = Some(line);
    }

    pub(crate) fn tick_trail_records(
        &mut self,
        delta_ms: f32,
        origin: [f32; 3],
        orientation_degrees: [f32; 3],
        emission_enabled: bool,
    ) {
        self.trail_time_ms += delta_ms;
        if emission_enabled
            && self.config.max_particles != 0
            && self.trail_next_emit_ms <= self.trail_time_ms
        {
            self.spawn_trail_record(origin, orientation_degrees);
            // A thinner trail is drawn on more often.
            let interval_ms = (self.config.birth_interval_ms.floor() * self.density).floor();
            self.trail_next_emit_ms = self.trail_time_ms + interval_ms.max(1.0);
        }

        let life_delta = delta_ms / self.config.lifetime_ms.max(1.0);
        for record in &mut self.trail_records {
            if record.remaining_life_fraction <= 0.0 {
                continue;
            }
            record.remaining_life_fraction = (record.remaining_life_fraction - life_delta).max(0.0);
            if let Some(particle) = self
                .particles
                .iter_mut()
                .find(|particle| particle.id == record.particle_id)
            {
                particle.age_ms = (1.0 - record.remaining_life_fraction) * particle.lifetime_ms;
            }
        }
    }

    pub(crate) fn spawn_trail_record(&mut self, origin: [f32; 3], orientation_degrees: [f32; 3]) {
        if self.config.max_particles == 0 {
            return;
        }
        let transform = |local: [f32; 3]| {
            let offset = crate::thing_transform_vector_for_orientation(orientation_degrees, local)
                .unwrap_or(local);
            [
                origin[0] + offset[0],
                origin[1] + offset[1],
                origin[2] + offset[2],
            ]
        };
        let [start, end] = self.trail_line.unwrap_or_else(|| {
            [
                transform(self.config.trail_start_pos),
                transform(self.config.trail_end_pos),
            ]
        });
        let id = self.next_particle_id;
        self.next_particle_id = self.next_particle_id.wrapping_add(1).max(1);
        let texture_frame = self.spawn_texture_frame();
        let record = TrailRecord {
            particle_id: id,
            start,
            end,
            remaining_life_fraction: 1.0,
        };
        let particle = ParticleInstance {
            id,
            age_ms: 0.0,
            lifetime_ms: self.config.lifetime_ms.max(1.0),
            size: 0.0,
            texture_frame,
            position: start,
            spawn_anchor_xy: [origin[0], origin[1]],
            velocity_units_per_second: [0.0; 3],
            game_color_rgba: None,
        };

        if self.trail_records.len() < self.config.max_particles {
            self.trail_records.push(record);
            self.particles.push(particle);
        } else {
            let slot = self.trail_slot_index % self.config.max_particles;
            let old_id = self.trail_records[slot].particle_id;
            self.trail_records[slot] = record;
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
        self.trail_slot_index = (self.trail_slot_index + 1) % self.config.max_particles;
    }

    pub(crate) fn trail_billboard_snapshot(&self) -> Vec<ParticleBillboard> {
        if self.trail_records.len() < 2 {
            return Vec::new();
        }
        let mut ordered: Vec<&TrailRecord> = Vec::with_capacity(self.trail_records.len());
        if self.trail_records.len() < self.config.max_particles {
            ordered.extend(self.trail_records.iter());
        } else {
            let split = self.trail_slot_index % self.trail_records.len();
            ordered.extend(self.trail_records[split..].iter());
            ordered.extend(self.trail_records[..split].iter());
        }
        let active = ordered
            .into_iter()
            .filter(|record| record.remaining_life_fraction > 0.0)
            .collect::<Vec<_>>();
        if active.len() < 2 {
            return Vec::new();
        }

        active
            .windows(2)
            .map(|pair| {
                let older = pair[0];
                let newer = pair[1];
                let older_color = lerp_color(
                    self.config.end_color_rgba,
                    self.config.start_color_rgba,
                    older.remaining_life_fraction,
                );
                let newer_color = lerp_color(
                    self.config.end_color_rgba,
                    self.config.start_color_rgba,
                    newer.remaining_life_fraction,
                );
                ParticleBillboard {
                    emitter_name: self.config.name.clone(),
                    particle_id: newer.particle_id,
                    material_index: self.config.material_index,
                    material_blend: self.config.material_blend,
                    texture_indices: self.config.texture_indices.clone(),
                    center: newer.start,
                    size: 0.0,
                    color_rgba: newer_color,
                    age_fraction: 1.0 - newer.remaining_life_fraction,
                    texture_frame: 0,
                    atlas_frame_count: 1,
                    world_corners: Some([older.start, older.end, newer.end, newer.start]),
                    world_corner_colors: Some([older_color, older_color, newer_color, newer_color]),
                    world_corner_uvs: Some([
                        [0.0, older.remaining_life_fraction],
                        [1.0, older.remaining_life_fraction],
                        [1.0, newer.remaining_life_fraction],
                        [0.0, newer.remaining_life_fraction],
                    ]),
                    streak_end: None,
                    streak_offsets: None,
                    streak_basis_origin: None,
                    streak_twist_degrees: None,
                }
            })
            .collect()
    }

    pub(crate) fn tick_beam_records(
        &mut self,
        delta_ms: f32,
        origin: [f32; 3],
        emission_enabled: bool,
    ) {
        self.beam_origin = origin;
        self.beam_time_ms += delta_ms;
        if self.beam_next_emit_ms == 0.0 {
            self.beam_next_emit_ms = self.config.beam_delay_ms;
        }
        if emission_enabled
            && self.beam_endpoint.is_some()
            && self.config.max_particles != 0
            && self.beam_remaining_spawns != 0
            && self.beam_next_emit_ms <= self.beam_time_ms
        {
            self.spawn_beam_record(origin);
            self.beam_next_emit_ms = self.beam_time_ms + self.config.birth_interval_ms.max(1.0);
            if self.config.beam_count != 0 {
                self.beam_remaining_spawns = self.beam_remaining_spawns.saturating_sub(1);
            }
        }

        let life_delta = delta_ms / self.config.lifetime_ms.max(1.0);
        let end_size = self.config.end_size;
        let start_size = self.config.start_size;
        let update_interval = self.config.beam_update_interval_ms.max(0.0);
        let turbulence = self.config.turbulence;
        let frequency = self.config.beam_frequency;
        let sinus = self.config.beam_sinus;
        let texture_delta = self.config.texture_rate * delta_ms * 0.001;
        let beam_distance = self
            .beam_endpoint
            .map(|endpoint| {
                vector_length_squared([
                    endpoint[0] - origin[0],
                    endpoint[1] - origin[1],
                    endpoint[2] - origin[2],
                ])
                .sqrt()
            })
            .unwrap_or(0.0);
        let game_random = self.game_random.clone();
        let mut rng = self.rng;
        for record in &mut self.beam_records {
            if record.remaining_life_fraction <= 0.0 {
                continue;
            }
            // The beam takes a new shape, and its width for the life it has left, only every
            // update interval.
            if update_interval <= 0.0 || record.next_update_ms <= self.beam_time_ms {
                record.width = end_size + (start_size - end_size) * record.remaining_life_fraction;
                regenerate_beam_offsets(
                    record,
                    sinus,
                    turbulence,
                    frequency,
                    self.config.beam_segment_size,
                    beam_distance,
                    game_random.as_ref(),
                    &mut rng,
                );
                record.next_update_ms = self.beam_time_ms + update_interval.max(1.0);
            }
            record.texture_u -= texture_delta;
            record.remaining_life_fraction = (record.remaining_life_fraction - life_delta).max(0.0);
            if let Some(particle) = self
                .particles
                .iter_mut()
                .find(|particle| particle.id == record.particle_id)
            {
                particle.age_ms = (1.0 - record.remaining_life_fraction) * particle.lifetime_ms;
                particle.size = record.width;
            }
        }
        self.rng = rng;
    }

    pub(crate) fn spawn_beam_record(&mut self, origin: [f32; 3]) {
        let Some(endpoint) = self.beam_endpoint else {
            return;
        };
        let delta = [
            endpoint[0] - origin[0],
            endpoint[1] - origin[1],
            endpoint[2] - origin[2],
        ];
        let distance = vector_length_squared(delta).sqrt();
        if distance <= 0.0001 {
            return;
        }
        let sample_count = ((distance / self.config.beam_segment_size).ceil() as usize).max(2);
        let id = self.next_particle_id;
        self.next_particle_id = self.next_particle_id.wrapping_add(1).max(1);
        let mut record = BeamRecord {
            particle_id: id,
            remaining_life_fraction: 1.0,
            width: self.config.start_size,
            sample_offsets: vec![0.0; sample_count],
            texture_u: 0.0,
            next_update_ms: self.beam_time_ms,
            twist_degrees: 0.0,
        };
        let mut rng = self.rng;
        regenerate_beam_offsets(
            &mut record,
            self.config.beam_sinus,
            self.config.turbulence,
            self.config.beam_frequency,
            self.config.beam_segment_size,
            distance,
            self.game_random.as_ref(),
            &mut rng,
        );
        self.rng = rng;
        let particle = ParticleInstance {
            id,
            age_ms: 0.0,
            lifetime_ms: self.config.lifetime_ms.max(1.0),
            size: self.config.start_size,
            texture_frame: 0,
            position: origin,
            spawn_anchor_xy: [origin[0], origin[1]],
            velocity_units_per_second: [0.0; 3],
            game_color_rgba: None,
        };
        if self.beam_records.len() < self.config.max_particles {
            self.beam_records.push(record);
            self.particles.push(particle);
        } else {
            let slot = self.beam_slot_index % self.config.max_particles;
            let old_id = self.beam_records[slot].particle_id;
            self.beam_records[slot] = record;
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
        self.beam_slot_index = (self.beam_slot_index + 1) % self.config.max_particles;
    }

    pub(crate) fn beam_billboard_snapshot(&self) -> Vec<ParticleBillboard> {
        let mut billboards = Vec::new();
        for record in self.beam_records.iter().filter(|record| {
            record.remaining_life_fraction > 0.0 && record.sample_offsets.len() >= 2
        }) {
            let Some(endpoint) = self.beam_endpoint else {
                continue;
            };
            let start = self.beam_origin;
            let direction = [
                endpoint[0] - start[0],
                endpoint[1] - start[1],
                endpoint[2] - start[2],
            ];
            let distance = vector_length_squared(direction).sqrt();
            let samples = self.scaled_count(record.sample_offsets.len()).max(2);
            let samples = samples.min(record.sample_offsets.len());
            let count_minus_one = (samples - 1) as f32;
            let color = lerp_color(
                self.config.end_color_rgba,
                self.config.start_color_rgba,
                record.remaining_life_fraction,
            );
            for segment in 0..samples - 1 {
                let t0 = segment as f32 / count_minus_one;
                let t1 = (segment + 1) as f32 / count_minus_one;
                let point = |t: f32| {
                    [
                        start[0] + direction[0] * t,
                        start[1] + direction[1] * t,
                        start[2] + direction[2] * t,
                    ]
                };
                let p0 = point(t0);
                let p1 = point(t1);
                let u0 = record.texture_u + distance * t0;
                let u1 = record.texture_u + distance * t1;
                billboards.push(ParticleBillboard {
                    emitter_name: self.config.name.clone(),
                    particle_id: record
                        .particle_id
                        .wrapping_mul(1024)
                        .wrapping_add(segment as u32),
                    material_index: self.config.material_index,
                    material_blend: self.config.material_blend,
                    texture_indices: self.config.texture_indices.clone(),
                    center: p0,
                    size: record.width.max(0.0) * 0.5,
                    color_rgba: color,
                    age_fraction: 1.0 - record.remaining_life_fraction,
                    texture_frame: 0,
                    atlas_frame_count: 1,
                    world_corners: None,
                    world_corner_colors: Some([color; 4]),
                    world_corner_uvs: Some([[u0, 0.0], [u0, 1.0], [u1, 1.0], [u1, 0.0]]),
                    streak_end: Some(p1),
                    streak_offsets: Some([
                        record.sample_offsets[segment],
                        record.sample_offsets[segment + 1],
                    ]),
                    streak_basis_origin: Some(start),
                    streak_twist_degrees: Some(record.twist_degrees),
                });
            }
        }
        billboards
    }
}
