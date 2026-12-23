//! Emitter configuration, state and per-frame stepping.

use super::*;

pub(crate) const DEFAULT_DERIVED_PARTICLE_SLOTS: usize = 64;

pub(crate) const MAX_DERIVED_PARTICLE_SLOTS: usize = 4096;

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleEmitterRuntimeConfig {
    pub name: String,
    pub emitter_type: ParticleEmitterType,
    pub template_name: Option<String>,
    pub material_index: Option<usize>,
    pub material_blend: ParticleMaterialBlend,
    pub texture_indices: Vec<usize>,
    pub max_particles: usize,
    pub birth_interval_ms: f32,
    pub min_birth_interval_ms: f32,
    pub max_birth_interval_ms: f32,
    pub lifetime_ms: f32,
    pub lifetime_variance_ms: f32,
    pub start_size: f32,
    pub min_start_size: f32,
    pub max_start_size: f32,
    pub end_size: f32,
    pub size_variance: f32,
    pub growth_rate_per_second: f32,
    pub start_color_rgba: [f32; 4],
    pub start_color_min_rgba: [f32; 4],
    pub start_color_max_rgba: [f32; 4],
    pub end_color_rgba: [f32; 4],
    pub velocity_units_per_second: [f32; 3],
    pub velocity_variance: f32,
    pub rotational_velocity_degrees_per_second: [f32; 3],
    pub streak_length: f32,
    pub render_width: f32,
    pub trail_start_pos: [f32; 3],
    pub trail_end_pos: [f32; 3],
    pub ring_start_height: f32,
    pub ring_end_height: f32,
    pub ring_segments: usize,
    pub ring_start_color_max_rgba: [f32; 4],
    pub ring_end_color_max_rgba: [f32; 4],
    pub beam_sinus: bool,
    pub beam_update_interval_ms: f32,
    pub beam_delay_ms: f32,
    pub beam_count: u32,
    pub beam_segment_size: f32,
    pub beam_frequency: f32,
    pub min_distance: f32,
    pub max_distance: f32,
    pub min_speed: f32,
    pub max_speed: f32,
    pub min_radius: f32,
    pub max_radius: f32,
    pub min_growth: f32,
    pub max_growth: f32,
    pub emit_shape: u32,
    pub emit_radius: f32,
    pub emit_height: f32,
    pub emit_width: f32,
    /// The emit direction as written, unnormalised: the length of a line shape.
    pub emit_vector: [f32; 3],
    /// Up to this many milliseconds are added at random to each birth interval.
    pub birth_interval_variance_ms: u32,
    pub group_count: usize,
    pub min_group_ms: f32,
    pub max_group_ms: f32,
    pub cohesion: f32,
    pub group_cohesion: f32,
    pub turbulence: f32,
    pub emit_dir: [f32; 3],
    pub gravity_units_per_second2: f32,
    pub drag_per_second: f32,
    pub emission_count_hint: u32,
    pub texture_rate: f32,
    pub flags: u32,
}

#[derive(Debug, Clone)]
pub struct ParticleEmitterState {
    pub config: ParticleEmitterRuntimeConfig,
    pub particles: Vec<ParticleInstance>,
    pub(crate) game_random: Option<re_core::rng::SharedRandom>,
    pub(crate) game_fast_random: Option<re_core::rng::SharedFastRandom>,
    /// How dense the particles are set to be, 1 being as their emitters are written.
    pub(crate) density: f32,
    pub(crate) emit_accumulator_ms: f32,
    /// Where the emitter was at the end of the last tick.
    pub(crate) previous_origin: Option<[f32; 3]>,
    /// The particle in each fire, flame or gas slot, filled in turn.
    pub(crate) fire_slot_ids: Vec<u32>,
    pub(crate) fire_slot_index: usize,
    pub(crate) object_time_ms: f32,
    pub(crate) object_next_emit_ms: f32,
    pub(crate) pending_object_spawns: Vec<ParticleObjectSpawn>,
    pub(crate) gas_time_ms: f32,
    pub(crate) gas_next_emit_ms: f32,
    pub(crate) sparks_time_ms: f32,
    pub(crate) sparks_next_emit_ms: f32,
    pub(crate) liquid_time_ms: f32,
    pub(crate) liquid_next_emit_ms: f32,
    pub(crate) liquid_sources: Vec<LiquidSource>,
    /// Whose turn it is among the groups of a liquid; every liquid of a scene counts on from
    /// the last.
    pub(crate) liquid_turn: Arc<AtomicUsize>,
    pub(crate) magic_time_ms: f32,
    pub(crate) magic_next_emit_ms: f32,
    pub(crate) magic_records: Vec<MagicRecord>,
    pub(crate) pad_records: Vec<PadRecord>,
    pub(crate) rain_records: Vec<RainRecord>,
    /// How the rain thins out; none while it falls.
    pub(crate) rain_stop: Option<RainStop>,
    /// Where the scene is seen from, which the rain falls around.
    pub(crate) view_position: Option<[f32; 3]>,
    pub(crate) shock_time_ms: f32,
    pub(crate) shock_next_emit_ms: f32,
    pub(crate) shock_remaining_spawns: u32,
    pub(crate) shock_records: Vec<ShockRecord>,
    pub(crate) shock_slot_index: usize,
    pub(crate) trail_time_ms: f32,
    pub(crate) trail_next_emit_ms: f32,
    pub(crate) trail_records: Vec<TrailRecord>,
    /// Where the line a trail is drawn with lies in the world, when it is not told by the
    /// emitter's own place.
    pub(crate) trail_line: Option<[[f32; 3]; 2]>,
    pub(crate) trail_slot_index: usize,
    pub(crate) ring_owner_origin: [f32; 3],
    pub(crate) ring_owner_orientation_degrees: [f32; 3],
    pub(crate) beam_endpoint: Option<[f32; 3]>,
    pub(crate) beam_origin: [f32; 3],
    pub(crate) beam_time_ms: f32,
    pub(crate) beam_next_emit_ms: f32,
    pub(crate) beam_remaining_spawns: u32,
    pub(crate) beam_records: Vec<BeamRecord>,
    pub(crate) beam_slot_index: usize,
    pub(crate) spurt_time_ms: f32,
    pub(crate) spurt_sources: Vec<SpurtSource>,
    pub(crate) next_particle_id: u32,
    pub(crate) rng: ParticleRng,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleInstance {
    pub id: u32,
    pub age_ms: f32,
    pub lifetime_ms: f32,
    pub size: f32,
    pub texture_frame: u8,
    pub position: [f32; 3],
    pub spawn_anchor_xy: [f32; 2],
    pub velocity_units_per_second: [f32; 3],
    pub game_color_rgba: Option<[f32; 4]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleBillboard {
    pub emitter_name: String,
    pub particle_id: u32,
    pub material_index: Option<usize>,
    pub material_blend: ParticleMaterialBlend,
    pub texture_indices: Vec<usize>,
    pub center: [f32; 3],
    pub size: f32,
    pub color_rgba: [f32; 4],
    pub age_fraction: f32,
    pub texture_frame: u8,
    pub atlas_frame_count: u8,
    pub world_corners: Option<[[f32; 3]; 4]>,
    pub world_corner_colors: Option<[[f32; 4]; 4]>,
    pub world_corner_uvs: Option<[[f32; 2]; 4]>,
    pub streak_end: Option<[f32; 3]>,
    pub streak_offsets: Option<[f32; 2]>,
    pub streak_basis_origin: Option<[f32; 3]>,
    pub streak_twist_degrees: Option<f32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParticleRuntimeSmokeReport {
    pub emitters: usize,
    pub particle_slots: usize,
    pub simulated_emitters: usize,
    pub active_particles: usize,
    pub billboards: usize,
}

pub fn build_particle_runtime_configs(
    plan: &ParticleFxRuntimePlan,
) -> Vec<ParticleEmitterRuntimeConfig> {
    plan.emitters
        .iter()
        .map(ParticleEmitterRuntimeConfig::from_plan)
        .collect()
}

pub fn build_particle_runtime_smoke_report(
    plan: &ParticleFxRuntimePlan,
    simulated_ms: f32,
) -> ParticleRuntimeSmokeReport {
    let configs = build_particle_runtime_configs(plan);
    let mut report = ParticleRuntimeSmokeReport {
        emitters: configs.len(),
        particle_slots: configs.iter().map(|config| config.max_particles).sum(),
        ..ParticleRuntimeSmokeReport::default()
    };

    for config in configs {
        if config.max_particles == 0 {
            continue;
        }
        let mut state = ParticleEmitterState::new(config);
        state.tick(simulated_ms, [0.0; 3]);
        let billboards = state.billboard_snapshot();
        if !state.particles.is_empty() {
            report.simulated_emitters += 1;
        }
        report.active_particles += state.particles.len();
        report.billboards += billboards.len();
    }
    report
}

pub(crate) fn scalar_parameter(emitter: &ParticleEmitterRuntime, keyword: &str) -> Option<f32> {
    emitter
        .parsed_parameters
        .iter()
        .rev()
        .find(|parameter| parameter.keyword.eq_ignore_ascii_case(keyword))
        .and_then(|parameter| match parameter.value {
            ParticleParameterValue::Scalar(value) => Some(value),
            ParticleParameterValue::Integer(value) => Some(value as f32),
            _ => None,
        })
}

pub(crate) fn text_parameter<'a>(
    emitter: &'a ParticleEmitterRuntime,
    keyword: &str,
) -> Option<&'a str> {
    emitter
        .parsed_parameters
        .iter()
        .rev()
        .find(|parameter| parameter.keyword.eq_ignore_ascii_case(keyword))
        .and_then(|parameter| match &parameter.value {
            ParticleParameterValue::Text(value) => Some(value.as_str()),
            _ => None,
        })
}

pub(crate) fn explicit_lifetime_variance_ms(emitter: &ParticleEmitterRuntime) -> Option<f32> {
    scalar_parameter(emitter, "lifetimevar")
        .or_else(|| scalar_parameter(emitter, "lifespanvar"))
        .or_else(|| scalar_parameter(emitter, "lifevar"))
        .or_else(|| scalar_parameter(emitter, "maxlifetime").map(|max| max - emitter.lifetime_ms))
        .or_else(|| scalar_parameter(emitter, "maxlifespan").map(|max| max - emitter.lifetime_ms))
        .map(|value| value.max(0.0))
}

pub(crate) fn default_lifetime_variance_ms(emitter_type: ParticleEmitterType) -> f32 {
    match emitter_type {
        ParticleEmitterType::Gas | ParticleEmitterType::Fire => 1000.0,
        _ => 0.0,
    }
}

pub(crate) fn default_size_variance(emitter_type: ParticleEmitterType) -> f32 {
    match emitter_type {
        ParticleEmitterType::Gas | ParticleEmitterType::Fire | ParticleEmitterType::Flame => 0.25,
        _ => 0.0,
    }
}

pub(crate) fn default_birth_interval_variance_ms(emitter_type: ParticleEmitterType) -> u32 {
    match emitter_type {
        ParticleEmitterType::Gas | ParticleEmitterType::Fire | ParticleEmitterType::Flame => 20,
        _ => 0,
    }
}

pub(crate) fn default_drag_per_second(emitter_type: ParticleEmitterType) -> f32 {
    match emitter_type {
        ParticleEmitterType::Fire | ParticleEmitterType::Flame => normalize_particle_drag(200.0),
        _ => 0.0,
    }
}

pub(crate) fn normalize_particle_drag(raw_drag: f32) -> f32 {
    (raw_drag * 0.01).max(0.0)
}

pub(crate) fn vector_parameter(
    emitter: &ParticleEmitterRuntime,
    keyword: &str,
) -> Option<[f32; 3]> {
    emitter
        .parsed_parameters
        .iter()
        .rev()
        .find(|parameter| parameter.keyword.eq_ignore_ascii_case(keyword))
        .and_then(|parameter| match parameter.value {
            ParticleParameterValue::Vector3(value) => Some(value),
            _ => None,
        })
}

/// What an emitter without its own settings starts with: sizes, the time between births and
/// the reach of its emit shape.
const DEFAULT_SIZE: f32 = 10.0;
const DEFAULT_BIRTH_INTERVAL_MS: f32 = 100.0;
const DEFAULT_EMIT_EXTENT: f32 = 1.0;

/// Rain without its own settings: drops, the box they fall in, and how they fall.
const RAIN_DEFAULT_DROPS: usize = 490;
const RAIN_DEFAULT_BOX_SIZE: f32 = 10_000.0;
const RAIN_DEFAULT_VELOCITY: [f32; 3] = [0.0, 0.0, -100.0];

pub(crate) fn derive_particle_slots(
    emitter: &ParticleEmitterRuntime,
    birth_interval_ms: f32,
    lifetime_ms: f32,
) -> usize {
    if emitter.has_max_particles && emitter.max_particles > 0 {
        return emitter.max_particles as usize;
    }
    if emitter.emitter_type == ParticleEmitterType::Rain {
        return RAIN_DEFAULT_DROPS;
    }
    if matches!(
        emitter.emitter_type,
        ParticleEmitterType::Pad | ParticleEmitterType::Ring | ParticleEmitterType::Shock
    ) && emitter.has_count
        && emitter.count > 0
    {
        return (emitter.count as usize).min(MAX_DERIVED_PARTICLE_SLOTS);
    }
    if emitter.emitter_type == ParticleEmitterType::Beam && birth_interval_ms > 0.0 {
        let slots = if lifetime_ms <= birth_interval_ms {
            2
        } else {
            ((lifetime_ms / birth_interval_ms).floor() as usize).saturating_mul(2)
        };
        return slots.clamp(2, MAX_DERIVED_PARTICLE_SLOTS);
    }
    if matches!(
        emitter.emitter_type,
        ParticleEmitterType::Gas
            | ParticleEmitterType::Fire
            | ParticleEmitterType::Flame
            | ParticleEmitterType::Liquid
    ) && birth_interval_ms > 0.0
    {
        let game_lifetime_ms = if emitter.has_lifetime {
            emitter.lifetime_ms
        } else {
            lifetime_ms
        };
        if game_lifetime_ms <= birth_interval_ms {
            return 2;
        }
        let slots = ((game_lifetime_ms / birth_interval_ms).floor() as usize).saturating_mul(2);
        return slots.clamp(2, MAX_DERIVED_PARTICLE_SLOTS);
    }
    if birth_interval_ms > 0.0 && lifetime_ms > 0.0 {
        let per_birth = if matches!(
            emitter.emitter_type,
            ParticleEmitterType::Sparks | ParticleEmitterType::Spurt
        ) && emitter.has_count
        {
            emitter.count.max(1) as usize
        } else {
            1
        };
        let slots = ((lifetime_ms / birth_interval_ms).ceil() as usize)
            .saturating_add(1)
            .saturating_mul(per_birth);
        return slots.clamp(1, MAX_DERIVED_PARTICLE_SLOTS);
    }
    if emitter.has_count && emitter.count > 0 {
        return (emitter.count as usize).min(MAX_DERIVED_PARTICLE_SLOTS);
    }
    DEFAULT_DERIVED_PARTICLE_SLOTS
}

pub(crate) fn normalized_or(vector: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let length_squared = vector_length_squared(vector);
    if length_squared <= 0.0001 {
        return fallback;
    }
    let inverse_length = 1.0 / length_squared.sqrt();
    [
        vector[0] * inverse_length,
        vector[1] * inverse_length,
        vector[2] * inverse_length,
    ]
}

pub(crate) fn vector_length_squared(vector: [f32; 3]) -> f32 {
    vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]
}

pub(crate) fn argb_to_rgba_f32(argb: u32) -> [f32; 4] {
    let a = ((argb >> 24) & 0xff) as f32 / 255.0;
    let r = ((argb >> 16) & 0xff) as f32 / 255.0;
    let g = ((argb >> 8) & 0xff) as f32 / 255.0;
    let b = (argb & 0xff) as f32 / 255.0;
    [r, g, b, a]
}

pub(crate) fn lerp(left: f32, right: f32, t: f32) -> f32 {
    left + (right - left) * t
}

pub(crate) fn lerp_color(left: [f32; 4], right: [f32; 4], t: f32) -> [f32; 4] {
    [
        lerp(left[0], right[0], t),
        lerp(left[1], right[1], t),
        lerp(left[2], right[2], t),
        lerp(left[3], right[3], t),
    ]
}

pub(crate) fn stable_seed(name: &str) -> u32 {
    let mut hash = 2_166_136_261u32;
    for byte in name.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    hash.max(1)
}

impl ParticleEmitterRuntimeConfig {
    pub fn from_plan(plan: &ParticleEmitterPlan) -> Self {
        let emitter = &plan.emitter;
        let growth_rate = scalar_parameter(emitter, "growthrate").unwrap_or(0.0);
        let start_size = if emitter.has_start_size {
            emitter.start_size
        } else if emitter.emitter_type == ParticleEmitterType::Rain {
            RAIN_DEFAULT_BOX_SIZE
        } else {
            DEFAULT_SIZE
        };
        let end_size = if emitter.has_end_size {
            emitter.end_size
        } else {
            DEFAULT_SIZE
        };
        let birth_interval_ms = if emitter.has_birthrate {
            emitter.birthrate_ms
        } else if emitter.has_min_birthrate && emitter.has_max_birthrate {
            (emitter.min_birthrate_ms + emitter.max_birthrate_ms) * 0.5
        } else {
            DEFAULT_BIRTH_INTERVAL_MS
        };
        let min_birth_interval_ms = if emitter.has_birthrate {
            emitter.birthrate_ms
        } else if emitter.has_min_birthrate {
            emitter.min_birthrate_ms
        } else {
            birth_interval_ms
        };
        let max_birth_interval_ms = if emitter.has_birthrate {
            emitter.birthrate_ms
        } else if emitter.has_max_birthrate {
            emitter.max_birthrate_ms
        } else {
            min_birth_interval_ms
        };
        let lifetime_ms = if emitter.has_lifetime {
            emitter.lifetime_ms
        } else {
            1000.0
        };
        let lifetime_variance_ms = explicit_lifetime_variance_ms(emitter)
            .unwrap_or_else(|| default_lifetime_variance_ms(emitter.emitter_type));
        let size_variance = scalar_parameter(emitter, "sizevar")
            .or_else(|| scalar_parameter(emitter, "sizevariance"))
            .unwrap_or_else(|| default_size_variance(emitter.emitter_type));
        let min_speed = scalar_parameter(emitter, "minspeed")
            .or_else(|| scalar_parameter(emitter, "speed"))
            .unwrap_or(0.0);
        let max_speed = scalar_parameter(emitter, "maxspeed").unwrap_or(min_speed);
        let min_distance = scalar_parameter(emitter, "mindist").unwrap_or(0.0);
        let max_distance = scalar_parameter(emitter, "maxdist").unwrap_or(min_distance);
        let min_radius = scalar_parameter(emitter, "minradius").unwrap_or(0.0);
        let max_radius = scalar_parameter(emitter, "maxradius").unwrap_or(min_radius);
        let min_growth = scalar_parameter(emitter, "mingrowth").unwrap_or(growth_rate);
        let max_growth = scalar_parameter(emitter, "maxgrowth").unwrap_or(min_growth);
        let default_gravity = if matches!(
            emitter.emitter_type,
            ParticleEmitterType::Fire | ParticleEmitterType::Flame
        ) {
            -80.0
        } else {
            0.0
        };
        let default_drag = default_drag_per_second(emitter.emitter_type);

        Self {
            name: emitter.name.clone(),
            emitter_type: emitter.emitter_type,
            template_name: emitter.has_template.then(|| emitter.template_name.clone()),
            material_index: plan.material_index,
            material_blend: plan.material_blend,
            texture_indices: plan.texture_indices.clone(),
            max_particles: derive_particle_slots(
                emitter,
                birth_interval_ms,
                lifetime_ms + lifetime_variance_ms.max(0.0),
            ),
            birth_interval_ms,
            min_birth_interval_ms,
            max_birth_interval_ms,
            lifetime_ms,
            lifetime_variance_ms,
            start_size,
            min_start_size: if emitter.has_min_start_size {
                emitter.min_start_size
            } else {
                start_size
            },
            max_start_size: if emitter.has_max_start_size {
                emitter.max_start_size
            } else if emitter.has_min_start_size {
                emitter.min_start_size
            } else {
                start_size
            },
            end_size,
            size_variance,
            growth_rate_per_second: growth_rate,
            start_color_rgba: argb_to_rgba_f32(if emitter.has_start_color {
                emitter.start_color_argb
            } else {
                0xffff_ffff
            }),
            start_color_min_rgba: argb_to_rgba_f32(if emitter.has_start_color_min {
                emitter.start_color_min_argb
            } else if emitter.has_start_color {
                emitter.start_color_argb
            } else {
                0xffff_ffff
            }),
            start_color_max_rgba: argb_to_rgba_f32(if emitter.has_start_color_max {
                emitter.start_color_max_argb
            } else if emitter.has_start_color_min {
                emitter.start_color_min_argb
            } else if emitter.has_start_color {
                emitter.start_color_argb
            } else {
                0xffff_ffff
            }),
            end_color_rgba: argb_to_rgba_f32(if emitter.has_end_color {
                emitter.end_color_argb
            } else if emitter.has_max_end_color {
                emitter.max_end_color_argb
            } else {
                emitter.start_color_argb
            }),
            velocity_units_per_second: vector_parameter(emitter, "velocity").unwrap_or(
                if emitter.emitter_type == ParticleEmitterType::Rain {
                    RAIN_DEFAULT_VELOCITY
                } else {
                    [0.0; 3]
                },
            ),
            velocity_variance: scalar_parameter(emitter, "velocityvar").unwrap_or(0.0),
            // Written as pitch, turn about the upright axis, roll.
            rotational_velocity_degrees_per_second: vector_parameter(emitter, "rotvel")
                .map_or([0.0; 3], |[pitch, turn, roll]| [pitch, roll, turn]),
            streak_length: scalar_parameter(emitter, "length").unwrap_or(0.0),
            render_width: scalar_parameter(emitter, "width").unwrap_or(start_size),
            trail_start_pos: vector_parameter(emitter, "startpos").unwrap_or([0.0, 10.0, 0.0]),
            trail_end_pos: vector_parameter(emitter, "endpos").unwrap_or([0.0, -10.0, 0.0]),
            ring_start_height: scalar_parameter(emitter, "startheight").unwrap_or(0.0),
            ring_end_height: scalar_parameter(emitter, "endheight").unwrap_or(0.0),
            ring_segments: scalar_parameter(emitter, "numsegs")
                .unwrap_or(20.0)
                .clamp(1.0, 63.0) as usize,
            ring_start_color_max_rgba: argb_to_rgba_f32(if emitter.has_start_color_max {
                emitter.start_color_max_argb
            } else if emitter.has_start_color {
                emitter.start_color_argb
            } else {
                0xffff_ffff
            }),
            ring_end_color_max_rgba: argb_to_rgba_f32(if emitter.has_end_color_max {
                emitter.end_color_max_argb
            } else if emitter.has_end_color {
                emitter.end_color_argb
            } else if emitter.has_start_color_max {
                emitter.start_color_max_argb
            } else {
                0xffff_ffff
            }),
            beam_sinus: text_parameter(emitter, "subtype")
                .is_some_and(|value| value.eq_ignore_ascii_case("sinus")),
            beam_update_interval_ms: scalar_parameter(emitter, "updaterate")
                .unwrap_or(0.0)
                .max(0.0),
            beam_delay_ms: scalar_parameter(emitter, "delay").unwrap_or(0.0).max(0.0),
            beam_count: if emitter.has_count { emitter.count } else { 0 },
            beam_segment_size: scalar_parameter(emitter, "size").unwrap_or(1.0).max(0.001),
            beam_frequency: scalar_parameter(emitter, "frequency").unwrap_or(1.0),
            min_distance,
            max_distance,
            min_speed,
            max_speed,
            min_radius,
            max_radius,
            min_growth,
            max_growth,
            emit_shape: scalar_parameter(emitter, "emitshape")
                .unwrap_or(0.0)
                .max(0.0) as u32,
            emit_radius: scalar_parameter(emitter, "emitradius")
                .unwrap_or(DEFAULT_EMIT_EXTENT)
                .max(0.0),
            emit_height: scalar_parameter(emitter, "emitheight").unwrap_or(DEFAULT_EMIT_EXTENT),
            emit_width: scalar_parameter(emitter, "emitwidth").unwrap_or(DEFAULT_EMIT_EXTENT),
            emit_vector: vector_parameter(emitter, "emitdir").unwrap_or([0.0; 3]),
            birth_interval_variance_ms: default_birth_interval_variance_ms(emitter.emitter_type),
            group_count: scalar_parameter(emitter, "numgroups")
                .unwrap_or(1.0)
                .max(0.0) as usize,
            min_group_ms: scalar_parameter(emitter, "mingroup")
                .unwrap_or(0.0)
                .max(0.0),
            max_group_ms: scalar_parameter(emitter, "maxgroup")
                .unwrap_or(0.0)
                .max(0.0),
            cohesion: scalar_parameter(emitter, "cohesion").unwrap_or(0.0),
            group_cohesion: scalar_parameter(emitter, "groupcohesion").unwrap_or(0.0),
            turbulence: scalar_parameter(emitter, "turbulence").unwrap_or(0.0),
            emit_dir: normalized_or(
                vector_parameter(emitter, "emitdir").unwrap_or([0.0; 3]),
                [0.0, 0.0, 1.0],
            ),
            gravity_units_per_second2: scalar_parameter(emitter, "gravity")
                .unwrap_or(default_gravity),
            drag_per_second: scalar_parameter(emitter, "drag")
                .map(|drag| {
                    if emitter.emitter_type == ParticleEmitterType::Gas {
                        normalize_gas_drag(drag)
                    } else if matches!(
                        emitter.emitter_type,
                        ParticleEmitterType::Fire | ParticleEmitterType::Flame
                    ) {
                        // Fire and flame take any drag, a negative one speeding them up.
                        drag * 0.01
                    } else {
                        normalize_particle_drag(drag)
                    }
                })
                .unwrap_or(default_drag),
            emission_count_hint: if emitter.has_count {
                emitter.count.max(1)
            } else {
                1
            },
            texture_rate: scalar_parameter(emitter, "texturerate").unwrap_or(0.0),
            flags: emitter.flags,
        }
    }
}

impl ParticleEmitterState {
    pub fn new(config: ParticleEmitterRuntimeConfig) -> Self {
        Self::new_with_optional_randoms(config, None, None)
    }

    /// Sets how dense the particles are: fewer of them at a time, and most kinds less often.
    pub fn set_density(&mut self, density: f32) {
        if density == self.density {
            return;
        }
        self.density = density;
        let slots = self.slots();
        match self.config.emitter_type {
            ParticleEmitterType::Rain if self.rain_stop.is_none() => {
                self.rain_records.clear();
                self.particles.clear();
            }
            ParticleEmitterType::Pad
            | ParticleEmitterType::Shock
            | ParticleEmitterType::Ring
            | ParticleEmitterType::Trail
            | ParticleEmitterType::Beam => {}
            _ => {
                let let_go = self
                    .fire_slot_ids
                    .split_off(slots.min(self.fire_slot_ids.len()));
                self.particles
                    .retain(|particle| !let_go.contains(&particle.id));
                self.particles.truncate(slots);
            }
        }
    }

    /// Counts the turns of liquid groups together with whoever else holds `turn`.
    pub fn share_liquid_turn(&mut self, turn: Arc<AtomicUsize>) {
        self.liquid_turn = turn;
    }

    /// How many particles there are at most at the density set.
    pub(crate) fn slots(&self) -> usize {
        self.scaled_count(self.config.max_particles)
    }

    pub(crate) fn scaled_count(&self, count: usize) -> usize {
        (count as f32 * self.density).max(0.0) as usize
    }

    /// How long from one birth to the next at the density set, which counts for no less than a
    /// tenth.
    pub(crate) fn birth_interval_ms(&self) -> f32 {
        (self.config.birth_interval_ms.floor() / self.density.max(0.1)).floor()
    }

    /// Whether nothing is left to see of an emitter that has stopped.
    pub fn is_spent(&self) -> bool {
        match self.config.emitter_type {
            // They go with the thing they are on.
            ParticleEmitterType::Beam | ParticleEmitterType::Object => true,
            ParticleEmitterType::Trail => self
                .trail_records
                .iter()
                .all(|record| record.remaining_life_fraction <= 0.0),
            ParticleEmitterType::Shock | ParticleEmitterType::Ring => self
                .shock_records
                .iter()
                .all(|record| record.remaining_life_fraction <= 0.0),
            ParticleEmitterType::Pad => {
                self.pad_records.iter().all(|record| record.progress <= 0.0)
            }
            _ => self.particles.is_empty(),
        }
    }

    pub(crate) fn fast_next_u32(&mut self) -> u32 {
        self.game_fast_random.as_ref().map_or_else(
            || self.rng.next_u32(),
            re_core::rng::SharedFastRandom::next_u32,
        )
    }

    pub(crate) fn fast_unit(&mut self) -> f32 {
        self.game_fast_random.as_ref().map_or_else(
            || self.rng.unit(),
            re_core::rng::SharedFastRandom::next_unit,
        )
    }

    pub(crate) fn fast_mantissa_unit(&mut self) -> f32 {
        let bits = 0x3f80_0000 | (self.fast_next_u32() & 0x007f_ffff);
        f32::from_bits(bits) - 1.0
    }

    pub(crate) fn fast_mantissa_signed_unit(&mut self) -> f32 {
        self.fast_mantissa_unit() * 2.0 - 1.0
    }

    pub(crate) fn fast_signed_unit(&mut self) -> f32 {
        self.fast_unit() * 2.0 - 1.0
    }

    pub(crate) fn fast_range_f32(&mut self, min: f32, max: f32) -> f32 {
        if max <= min {
            min
        } else {
            min + (max - min) * self.fast_unit()
        }
    }

    pub fn initial_warmup_ms(&self) -> f32 {
        if self.uses_fire_record_update() && self.config.birth_interval_ms > 0.0 {
            self.config.lifetime_ms.max(0.0)
        } else {
            0.0
        }
    }

    pub fn tick(&mut self, delta_ms: f32, origin: [f32; 3]) {
        self.tick_with_emission(delta_ms, origin, true);
    }

    pub fn tick_with_transform(
        &mut self,
        delta_ms: f32,
        origin: [f32; 3],
        orientation_degrees: [f32; 3],
    ) {
        self.tick_with_transform_and_emission(delta_ms, origin, orientation_degrees, true);
    }

    pub fn tick_with_emission(&mut self, delta_ms: f32, origin: [f32; 3], emission_enabled: bool) {
        self.tick_with_transform_and_emission(delta_ms, origin, [0.0; 3], emission_enabled);
    }

    pub fn tick_with_transform_and_emission(
        &mut self,
        delta_ms: f32,
        origin: [f32; 3],
        orientation_degrees: [f32; 3],
        emission_enabled: bool,
    ) {
        if delta_ms <= 0.0 {
            return;
        }
        if self.config.emitter_type == ParticleEmitterType::Object {
            self.tick_object_emitter(delta_ms, origin, orientation_degrees, emission_enabled);
            return;
        }

        // Long ticks run in steps, the emitter moving along between them.
        let start = self.previous_origin.unwrap_or(origin);
        let mut elapsed_ms = 0.0;
        while elapsed_ms < delta_ms {
            let step_ms = (delta_ms - elapsed_ms).min(33.334);
            elapsed_ms += step_ms;
            let t = (elapsed_ms / delta_ms).min(1.0);
            let step_origin = [
                start[0] + (origin[0] - start[0]) * t,
                start[1] + (origin[1] - start[1]) * t,
                start[2] + (origin[2] - start[2]) * t,
            ];
            self.tick_step(step_ms, step_origin, orientation_degrees, emission_enabled);
            self.previous_origin = Some(step_origin);
        }
        self.previous_origin = Some(origin);
    }

    pub(crate) fn tick_step(
        &mut self,
        delta_ms: f32,
        origin: [f32; 3],
        orientation_degrees: [f32; 3],
        emission_enabled: bool,
    ) {
        if self.config.emitter_type == ParticleEmitterType::Pad {
            self.tick_pad_records(delta_ms, origin, orientation_degrees, emission_enabled);
            return;
        }
        if self.config.emitter_type == ParticleEmitterType::Rain {
            self.tick_rain_records(delta_ms, origin, emission_enabled);
            return;
        }
        if self.config.emitter_type == ParticleEmitterType::Shock {
            self.tick_shock_records(delta_ms, origin, orientation_degrees, emission_enabled);
            return;
        }
        if self.config.emitter_type == ParticleEmitterType::Ring {
            self.ring_owner_origin = origin;
            self.ring_owner_orientation_degrees = orientation_degrees;
            self.tick_shock_records(delta_ms, origin, orientation_degrees, emission_enabled);
            if self.config.flags & 1 != 0 {
                for record in &self.shock_records {
                    if record.remaining_life_fraction <= 0.0 {
                        continue;
                    }
                    if let Some(particle) = self
                        .particles
                        .iter_mut()
                        .find(|particle| particle.id == record.particle_id)
                    {
                        particle.position = [origin[0], origin[1], origin[2] + 1.0];
                    }
                }
            }
            return;
        }
        if self.config.emitter_type == ParticleEmitterType::Trail {
            self.tick_trail_records(delta_ms, origin, orientation_degrees, emission_enabled);
            return;
        }
        if self.config.emitter_type == ParticleEmitterType::Beam {
            self.tick_beam_records(delta_ms, origin, emission_enabled);
            return;
        }
        if self.config.emitter_type == ParticleEmitterType::Spurt {
            self.tick_spurt_emitter(delta_ms, origin, orientation_degrees, emission_enabled);
            return;
        }
        if self.config.emitter_type == ParticleEmitterType::Gas {
            self.gas_time_ms += delta_ms;
            if emission_enabled {
                self.emit_gas_particles(delta_ms, origin, orientation_degrees);
            }
            self.tick_gas_records(delta_ms);
            self.particles
                .retain(|particle| particle.age_ms < particle.lifetime_ms);
            return;
        }
        if self.config.emitter_type == ParticleEmitterType::Sparks {
            self.sparks_time_ms += delta_ms;
            self.tick_sparks_records(delta_ms);
            self.particles
                .retain(|particle| particle.age_ms < particle.lifetime_ms);
            if emission_enabled {
                self.emit_sparks_particles(origin, orientation_degrees, delta_ms);
            }
            return;
        }
        if self.config.emitter_type == ParticleEmitterType::Liquid {
            self.tick_liquid_emitter(delta_ms, origin, orientation_degrees, emission_enabled);
            return;
        }
        if self.config.emitter_type == ParticleEmitterType::Magic {
            self.magic_time_ms += delta_ms;
            if emission_enabled {
                self.emit_magic_particles(origin);
            }
            self.tick_magic_records(delta_ms);
            self.particles
                .retain(|particle| particle.age_ms < particle.lifetime_ms);
            self.magic_records.retain(|record| {
                self.particles
                    .iter()
                    .any(|particle| particle.id == record.particle_id)
            });
            return;
        }
        if self.uses_fire_record_update() {
            if emission_enabled {
                self.emit_fire_particles(delta_ms, origin, orientation_degrees);
            }
            self.tick_fire_records(delta_ms);
            self.particles
                .retain(|particle| particle.age_ms < particle.lifetime_ms);
            return;
        }

        self.tick_generic_particles(delta_ms);
        self.particles
            .retain(|particle| particle.age_ms < particle.lifetime_ms);
        if emission_enabled {
            self.emit_particles(delta_ms, origin, false);
        }
    }

    pub(crate) fn tick_generic_particles(&mut self, delta_ms: f32) {
        let dt_seconds = delta_ms / 1000.0;
        for particle in &mut self.particles {
            particle.age_ms += delta_ms;
            particle.velocity_units_per_second[2] -=
                self.config.gravity_units_per_second2 * dt_seconds;
            if self.config.drag_per_second > 0.0 {
                let drag = (-self.config.drag_per_second * dt_seconds).exp();
                particle.velocity_units_per_second[0] *= drag;
                particle.velocity_units_per_second[1] *= drag;
                particle.velocity_units_per_second[2] *= drag;
            }
            particle.position[0] += particle.velocity_units_per_second[0] * dt_seconds;
            particle.position[1] += particle.velocity_units_per_second[1] * dt_seconds;
            particle.position[2] += particle.velocity_units_per_second[2] * dt_seconds;
        }
    }

    pub(crate) fn emit_particles(&mut self, delta_ms: f32, origin: [f32; 3], backdate: bool) {
        if self.config.max_particles == 0 || self.config.lifetime_ms <= 0.0 {
            return;
        }
        if self.config.birth_interval_ms <= 0.0 {
            if self.particles.is_empty() {
                self.spawn_particles(origin, self.static_particle_count(), 0.0);
            }
            return;
        }

        self.emit_accumulator_ms += delta_ms;
        while self.emit_accumulator_ms >= self.config.birth_interval_ms {
            self.emit_accumulator_ms -= self.config.birth_interval_ms;
            let spawn_count = self.spawn_count_per_birth();
            let backdate_ms = if backdate {
                self.emit_accumulator_ms
            } else {
                0.0
            };
            self.spawn_particles(origin, spawn_count, backdate_ms);
            if self.particles.len() >= self.slots() {
                self.emit_accumulator_ms = 0.0;
                break;
            }
        }
    }

    pub fn billboard_snapshot(&self) -> Vec<ParticleBillboard> {
        if self.config.emitter_type == ParticleEmitterType::Object {
            return Vec::new();
        }
        if self.config.emitter_type == ParticleEmitterType::Trail {
            return self.trail_billboard_snapshot();
        }
        if self.config.emitter_type == ParticleEmitterType::Ring {
            return self.ring_billboard_snapshot();
        }
        if self.config.emitter_type == ParticleEmitterType::Beam {
            return self.beam_billboard_snapshot();
        }
        self.particles
            .iter()
            .filter(|particle| {
                if self.config.emitter_type == ParticleEmitterType::Pad {
                    return self
                        .pad_records
                        .iter()
                        .find(|record| record.particle_id == particle.id)
                        .is_some_and(|record| record.progress > 0.0);
                }
                if self.config.emitter_type == ParticleEmitterType::Shock {
                    return self
                        .shock_records
                        .iter()
                        .find(|record| record.particle_id == particle.id)
                        .is_some_and(|record| record.remaining_life_fraction > 0.0);
                }
                true
            })
            .map(|particle| {
                let age_fraction = (particle.age_ms / particle.lifetime_ms).clamp(0.0, 1.0);
                let size = if self.config.emitter_type == ParticleEmitterType::Flame {
                    // Flames grow from the start size to the end size, whatever their own.
                    lerp(self.config.start_size, self.config.end_size, age_fraction)
                } else if self.uses_fire_record_update() {
                    particle.size * (1.0 - age_fraction)
                } else if matches!(
                    self.config.emitter_type,
                    ParticleEmitterType::Gas
                        | ParticleEmitterType::Spurt
                        | ParticleEmitterType::Liquid
                        | ParticleEmitterType::Pad
                        | ParticleEmitterType::Shock
                        | ParticleEmitterType::Rain
                ) {
                    particle.size
                } else {
                    particle.size_at(self.config.end_size, self.config.start_size, age_fraction)
                };
                let center = if self.config.emitter_type == ParticleEmitterType::Magic {
                    self.magic_records
                        .iter()
                        .find(|record| record.particle_id == particle.id)
                        .map(|record| {
                            let angle = record.angle_degrees.to_radians();
                            [
                                record.center[0] + angle.cos() * record.radius,
                                record.center[1] + angle.sin() * record.radius,
                                record.center[2],
                            ]
                        })
                        .unwrap_or(particle.position)
                } else {
                    particle.position
                };
                let world_corners = if self.config.emitter_type == ParticleEmitterType::Pad {
                    self.pad_records
                        .iter()
                        .find(|record| record.particle_id == particle.id)
                        .map(|record| {
                            let local = [
                                [-size, -size, 0.0],
                                [size, -size, 0.0],
                                [size, size, 0.0],
                                [-size, size, 0.0],
                            ];
                            local.map(|corner| {
                                let offset = crate::thing_transform_vector_for_orientation(
                                    record.orientation_degrees,
                                    corner,
                                )
                                .unwrap_or(corner);
                                [
                                    center[0] + offset[0],
                                    center[1] + offset[1],
                                    center[2] + offset[2],
                                ]
                            })
                        })
                } else if self.config.emitter_type == ParticleEmitterType::Shock {
                    self.shock_records
                        .iter()
                        .find(|record| record.particle_id == particle.id)
                        .map(|record| {
                            let local = [
                                [-size, -size, 0.0],
                                [size, -size, 0.0],
                                [size, size, 0.0],
                                [-size, size, 0.0],
                            ];
                            local.map(|corner| {
                                let offset = crate::thing_transform_vector_for_orientation(
                                    record.orientation_degrees,
                                    corner,
                                )
                                .unwrap_or(corner);
                                [
                                    center[0] + offset[0],
                                    center[1] + offset[1],
                                    center[2] + offset[2],
                                ]
                            })
                        })
                } else {
                    None
                };
                let streak_end = if self.config.emitter_type == ParticleEmitterType::Rain
                    && self.config.streak_length != 0.0
                {
                    Some([
                        center[0]
                            + self.config.velocity_units_per_second[0] * self.config.streak_length,
                        center[1]
                            + self.config.velocity_units_per_second[1] * self.config.streak_length,
                        center[2]
                            + self.config.velocity_units_per_second[2] * self.config.streak_length,
                    ])
                } else {
                    None
                };
                ParticleBillboard {
                    emitter_name: self.config.name.clone(),
                    particle_id: particle.id,
                    material_index: self.config.material_index,
                    material_blend: self.config.material_blend,
                    texture_indices: self.config.texture_indices.clone(),
                    center,
                    size: size.max(0.0),
                    color_rgba: particle.game_color_rgba.unwrap_or_else(|| {
                        lerp_color(
                            self.config.start_color_rgba,
                            self.config.end_color_rgba,
                            age_fraction,
                        )
                    }),
                    age_fraction,
                    texture_frame: particle.texture_frame,
                    atlas_frame_count: self.sprite_atlas_frame_count(),
                    world_corners,
                    world_corner_colors: None,
                    world_corner_uvs: None,
                    streak_end,
                    streak_offsets: None,
                    streak_basis_origin: None,
                    streak_twist_degrees: None,
                }
            })
            .collect()
    }

    pub(crate) fn spawn_particles(&mut self, origin: [f32; 3], count: usize, backdate_ms: f32) {
        let available = self.slots().saturating_sub(self.particles.len());
        for _ in 0..available.min(count) {
            let id = self.next_particle_id;
            self.next_particle_id = self.next_particle_id.wrapping_add(1).max(1);
            let texture_frame = self.spawn_texture_frame();
            let lifetime_ms = self.spawn_lifetime_ms();
            let size = self.spawn_size();
            let direction = self.spawn_direction();
            let mut position = self.spawn_position(origin, direction);
            let mut velocity = self.spawn_velocity(direction);
            if self.config.velocity_variance > 0.0 {
                velocity[0] += self.fast_signed_unit() * self.config.velocity_variance;
                velocity[1] += self.fast_signed_unit() * self.config.velocity_variance;
                velocity[2] += self.fast_signed_unit() * self.config.velocity_variance;
            }
            self.apply_turbulence(&mut velocity);
            let age_ms = backdate_ms.clamp(0.0, lifetime_ms);
            if age_ms > 0.0 {
                let backdate_seconds = age_ms / 1000.0;
                position[0] += velocity[0] * backdate_seconds;
                position[1] += velocity[1] * backdate_seconds;
                position[2] += velocity[2] * backdate_seconds;
            }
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

    pub(crate) fn apply_turbulence(&mut self, velocity: &mut [f32; 3]) {
        let turbulence = self.config.turbulence.max(0.0);
        if turbulence <= 0.0 {
            return;
        }

        match self.config.emitter_type {
            ParticleEmitterType::Fire | ParticleEmitterType::Flame | ParticleEmitterType::Gas => {}
            _ => {
                velocity[0] += self.fast_signed_unit() * turbulence;
                velocity[1] += self.fast_signed_unit() * turbulence;
                velocity[2] += self.fast_signed_unit() * turbulence;
            }
        }
    }

    pub(crate) fn spawn_lifetime_ms(&mut self) -> f32 {
        let variance = self.config.lifetime_variance_ms.max(0.0);
        if variance <= 0.0 {
            self.config.lifetime_ms
        } else {
            self.config.lifetime_ms + self.fast_range_f32(0.0, variance)
        }
    }

    pub(crate) fn spawn_size(&mut self) -> f32 {
        let variance = self.config.size_variance.max(0.0);
        if variance <= 0.0 {
            self.config.start_size
        } else {
            self.config.start_size + self.fast_unit() * variance * self.config.start_size
        }
    }

    pub(crate) fn spawn_texture_frame(&mut self) -> u8 {
        if self.sprite_atlas_frame_count() > 1 || self.config.texture_indices.len() > 1 {
            (self.fast_next_u32() & 3) as u8
        } else {
            0
        }
    }

    pub(crate) fn sprite_atlas_frame_count(&self) -> u8 {
        1
    }

    pub(crate) fn spawn_direction(&mut self) -> [f32; 3] {
        match self.config.emitter_type {
            ParticleEmitterType::Flame => {
                let base = if vector_length_squared(self.config.velocity_units_per_second) > 0.0 {
                    self.config.velocity_units_per_second
                } else {
                    self.config.emit_dir
                };
                normalized_or(
                    [
                        base[0] + self.fast_signed_unit() * self.config.turbulence * 0.05,
                        base[1] + self.fast_signed_unit() * self.config.turbulence * 0.05,
                        base[2] + self.fast_signed_unit() * self.config.turbulence * 0.05,
                    ],
                    self.config.emit_dir,
                )
            }
            _ => self.fast_random_unit_vector(),
        }
    }

    pub(crate) fn spawn_position(&mut self, origin: [f32; 3], direction: [f32; 3]) -> [f32; 3] {
        let max_distance = self
            .config
            .max_distance
            .max(self.config.min_distance)
            .max(0.0);
        if max_distance <= 0.0 {
            return origin;
        }
        let min_distance = self.config.min_distance.clamp(0.0, max_distance);
        let distance = self.fast_range_f32(min_distance, max_distance);
        [
            origin[0] + direction[0] * distance,
            origin[1] + direction[1] * distance,
            origin[2] + direction[2] * distance,
        ]
    }

    pub(crate) fn spawn_velocity(&mut self, direction: [f32; 3]) -> [f32; 3] {
        let max_speed = self.config.max_speed.max(self.config.min_speed).max(0.0);
        if max_speed > 0.0 {
            let min_speed = self.config.min_speed.clamp(0.0, max_speed);
            let speed = self.fast_range_f32(min_speed, max_speed);
            return [
                direction[0] * speed,
                direction[1] * speed,
                direction[2] * speed,
            ];
        }
        self.config.velocity_units_per_second
    }

    pub(crate) fn spawn_count_per_birth(&self) -> usize {
        match self.config.emitter_type {
            ParticleEmitterType::Sparks | ParticleEmitterType::Spurt => {
                self.config.emission_count_hint as usize
            }
            _ => 1,
        }
    }

    pub(crate) fn static_particle_count(&self) -> usize {
        match self.config.emitter_type {
            ParticleEmitterType::Pad
            | ParticleEmitterType::Ring
            | ParticleEmitterType::Shock
            | ParticleEmitterType::Beam => self.config.emission_count_hint as usize,
            _ => 1,
        }
    }
}
