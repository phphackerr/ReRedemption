//! Particle random streams.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ParticleRng {
    pub(crate) state: u32,
}

pub(crate) fn particle_random_unit(
    game_random: Option<&re_core::rng::SharedRandom>,
    rng: &mut ParticleRng,
) -> f32 {
    game_random.map_or_else(|| rng.rand15_unit(), re_core::rng::SharedRandom::next_unit)
}

impl ParticleEmitterState {
    pub fn new_with_random(
        config: ParticleEmitterRuntimeConfig,
        game_random: re_core::rng::SharedRandom,
    ) -> Self {
        Self::new_with_optional_randoms(config, Some(game_random), None)
    }

    pub fn new_with_random_streams(
        config: ParticleEmitterRuntimeConfig,
        game_random: re_core::rng::SharedRandom,
        game_fast_random: re_core::rng::SharedFastRandom,
    ) -> Self {
        Self::new_with_optional_randoms(config, Some(game_random), Some(game_fast_random))
    }

    pub(crate) fn new_with_optional_randoms(
        config: ParticleEmitterRuntimeConfig,
        game_random: Option<re_core::rng::SharedRandom>,
        game_fast_random: Option<re_core::rng::SharedFastRandom>,
    ) -> Self {
        let seed = stable_seed(&config.name);
        let shock_remaining_spawns = config.emission_count_hint;
        let beam_remaining_spawns = if config.beam_count == 0 {
            u32::MAX
        } else {
            config.beam_count
        };
        Self {
            config,
            particles: Vec::new(),
            game_random,
            game_fast_random,
            density: 1.0,
            emit_accumulator_ms: 0.0,
            previous_origin: None,
            fire_slot_ids: Vec::new(),
            fire_slot_index: 0,
            object_time_ms: 0.0,
            object_next_emit_ms: 0.0,
            pending_object_spawns: Vec::new(),
            gas_time_ms: 0.0,
            gas_next_emit_ms: 0.0,
            sparks_time_ms: 0.0,
            sparks_next_emit_ms: 0.0,
            liquid_time_ms: 0.0,
            liquid_next_emit_ms: 0.0,
            liquid_sources: Vec::new(),
            liquid_turn: Arc::default(),
            magic_time_ms: 0.0,
            magic_next_emit_ms: 0.0,
            magic_records: Vec::new(),
            pad_records: Vec::new(),
            rain_records: Vec::new(),
            rain_stop: None,
            view_position: None,
            shock_time_ms: 0.0,
            shock_next_emit_ms: 0.0,
            shock_remaining_spawns,
            shock_records: Vec::new(),
            shock_slot_index: 0,
            trail_time_ms: 0.0,
            trail_next_emit_ms: 0.0,
            trail_records: Vec::new(),
            trail_line: None,
            trail_slot_index: 0,
            ring_owner_origin: [0.0; 3],
            ring_owner_orientation_degrees: [0.0; 3],
            beam_endpoint: None,
            beam_origin: [0.0; 3],
            beam_time_ms: 0.0,
            beam_next_emit_ms: 0.0,
            beam_remaining_spawns,
            beam_records: Vec::new(),
            beam_slot_index: 0,
            spurt_time_ms: 0.0,
            spurt_sources: Vec::new(),
            next_particle_id: 1,
            rng: ParticleRng { state: seed },
        }
    }

    pub(crate) fn fast_random_unit_vector(&mut self) -> [f32; 3] {
        for _ in 0..8 {
            let candidate = [
                self.fast_signed_unit(),
                self.fast_signed_unit(),
                self.fast_signed_unit(),
            ];
            if vector_length_squared(candidate) > 0.0001 {
                return normalized_or(candidate, [0.0, 0.0, 1.0]);
            }
        }
        [0.0, 0.0, 1.0]
    }

    pub(crate) fn rand_unit(&mut self) -> f32 {
        self.game_random.as_ref().map_or_else(
            || self.rng.rand15_unit(),
            re_core::rng::SharedRandom::next_unit,
        )
    }

    /// A direction picked evenly: points in the cube outside the unit ball are drawn again.
    pub(crate) fn rand_unit_vector(&mut self) -> [f32; 3] {
        for _ in 0..64 {
            let candidate = [
                self.rand_unit() * 2.0 - 1.0,
                self.rand_unit() * 2.0 - 1.0,
                self.rand_unit() * 2.0 - 1.0,
            ];
            let length_squared = vector_length_squared(candidate);
            if length_squared > 0.0001 && length_squared <= 1.0 {
                return normalized_or(candidate, [0.0, 0.0, 1.0]);
            }
        }
        [0.0, 0.0, 1.0]
    }
}
