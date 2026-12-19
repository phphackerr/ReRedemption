//! Remaining runtime helpers.

use super::*;

pub(crate) const ROLLOVER_RAY_LIMIT: f32 = 2000.0;

pub const ADVANCEMENT_STAT_ROWS: [(i32, &str); 10] = [
    (0, "Strength"),
    (1, "Dexterity"),
    (2, "Stamina"),
    (3, "Perception"),
    (4, "Intelligence"),
    (5, "Wits"),
    (10, "Faith"),
    (11, "Charisma"),
    (12, "Manipulation"),
    (13, "Appearance"),
];

pub fn lens_flare_pulse(game_time_ms: u32) -> Option<f32> {
    const FIRST_FLARE_MS: u32 = 5_000;
    const FLARE_PERIOD_MS: u32 = 5_000;
    const FLARE_WINDOW_MS: u32 = 500;

    if game_time_ms < FIRST_FLARE_MS {
        return None;
    }
    let elapsed_ms = (game_time_ms - FIRST_FLARE_MS) % FLARE_PERIOD_MS;
    if elapsed_ms > FLARE_WINDOW_MS {
        return None;
    }
    Some(
        ((elapsed_ms as f32) * 0.002 * std::f32::consts::PI)
            .sin()
            .max(0.0),
    )
}

impl GameRuntime {
    pub(crate) fn fixed_runtime_name(value: &str) -> [u8; 32] {
        let mut out = [0u8; 32];
        let bytes = value.as_bytes();
        let len = bytes.len().min(31);
        out[..len].copy_from_slice(&bytes[..len]);
        out
    }

    pub fn random_stream(&self) -> re_core::rng::SharedRandom {
        self.game_random.clone()
    }

    pub(crate) fn walker_dynamic_blocker_at(
        &self,
        actor_guid: i32,
        from: [f32; 3],
        candidate: [f32; 3],
    ) -> Option<i32> {
        let direction =
            (glam::Vec3::from_array(candidate) - glam::Vec3::from_array(from)).try_normalize()?;
        self.world_state
            .things
            .values()
            .filter(|thing| thing.guid != actor_guid)
            .filter(|thing| thing.collide_type != THING_COLLIDE_NONE)
            .filter(|thing| thing.flags & THING_FLAG_DISABLECOLLIDE == 0)
            .filter_map(|thing| {
                let target_position = self.thing_position(thing.guid)?;
                if let Some(target_actor) = self.world_state.actor(thing.guid)
                    && target_actor.flags & THING_AF_AIPAUSED != 0
                {
                    return None;
                }
                let ahead = (glam::Vec3::from_array(target_position)
                    - glam::Vec3::from_array(from))
                .dot(direction);
                if ahead <= 0.0
                    || !self.actor_collision_shapes_overlap_within_range(
                        actor_guid,
                        candidate,
                        thing.guid,
                        target_position,
                        0.0,
                    )
                {
                    return None;
                }
                Some((
                    thing.guid,
                    glam::Vec3::from_array(target_position).distance(glam::Vec3::from_array(from)),
                ))
            })
            .min_by(|left, right| left.1.total_cmp(&right.1))
            .map(|(guid, _)| guid)
    }

    pub(crate) fn ground_surface_below(
        &self,
        thing_guid: i32,
        position: [f32; 3],
        collision: &crate::WorldCollisionMesh,
    ) -> Option<crate::WorldFloorHit> {
        let thing = self.world_state.thing(thing_guid)?;
        let probe_down = match thing.collide_type {
            THING_COLLIDE_SPHERE => 140.0 + f32::from_bits(thing.collide_radius_bits).max(0.0),
            THING_COLLIDE_BBOX => {
                let lower_z = self
                    .thing_render_bounds
                    .get(&thing_guid)
                    .map(|bounds| bounds.min[2])
                    .unwrap_or(0.0);
                140.0 - lower_z
            }
            _ => 140.0,
        };
        collision.walk_floor_near(
            position[0],
            position[1],
            position[2] + 50.0,
            0.0,
            probe_down.max(0.0),
        )
    }

    /// The campaign's game time, which goes on from scene to scene and from a save.
    pub fn game_time_ms_at(&self, now: Instant) -> u32 {
        let here = now.saturating_duration_since(self.started_at).as_millis();
        self.time_before_scene_ms
            .saturating_add(u32::try_from(here).unwrap_or(u32::MAX))
    }

    pub fn current_game_time_ms(&self, now: Instant) -> u32 {
        self.game_time_ms_at(now)
    }

    pub fn lens_flare_billboards(
        &self,
        game_time_ms: u32,
        texture_index: usize,
    ) -> Vec<re_scene::ParticleBillboard> {
        let Some(pulse) = lens_flare_pulse(game_time_ms) else {
            return Vec::new();
        };
        self.world_state
            .things
            .values()
            .filter(|thing| {
                thing.in_world
                    && !thing.removed
                    && thing.attachment.is_none()
                    && thing.render_flags & THING_RENDERFLAG_DONTRENDER == 0
                    && thing.render_flags & 0x20 != 0
            })
            .filter_map(|thing| {
                let center = self.thing_position(thing.guid)?;
                Some((thing.guid, center))
            })
            .take(32)
            .enumerate()
            .map(|(index, (_, center))| re_scene::ParticleBillboard {
                emitter_name: "__engine_lens_flare".to_owned(),
                particle_id: 0xf100_0000u32.wrapping_add(index as u32),
                material_index: None,
                material_blend: re_scene::ParticleMaterialBlend::Additive,
                texture_indices: vec![texture_index],
                center,
                size: pulse * 28.0,
                color_rgba: [pulse, pulse, pulse, pulse],
                age_fraction: 0.0,
                texture_frame: 0,
                atlas_frame_count: 1,
                world_corners: None,
                world_corner_colors: None,
                world_corner_uvs: None,
                streak_end: None,
                streak_offsets: None,
                streak_basis_origin: None,
                streak_twist_degrees: None,
            })
            .collect()
    }

    pub fn instant_for_game_time_ms(&self, game_time_ms: i32) -> Option<Instant> {
        (game_time_ms != 0).then(|| {
            let here = (game_time_ms as u32).saturating_sub(self.time_before_scene_ms);
            self.started_at
                .checked_add(Duration::from_millis(u64::from(here)))
                .unwrap_or(self.started_at)
        })
    }

    pub fn spawn_particle_object(
        &mut self,
        owner_guid: i32,
        spawn: &re_scene::ParticleObjectSpawn,
        now: Instant,
    ) -> ProjectileFireReport {
        if owner_guid == 0 || spawn.template_name.trim().is_empty() {
            return ProjectileFireReport::default();
        }
        let Some(session_index) = self
            .sessions
            .iter()
            .position(|_| self.world_state.thing(owner_guid).is_some())
        else {
            return ProjectileFireReport::default();
        };
        let Some(thing_guid) = self.sessions[session_index]
            .session
            .script_runtime
            .host_mut()
            .spawn_unowned_thing_from_template(&spawn.template_name)
        else {
            return ProjectileFireReport::default();
        };
        let (new_commands, render_updates) =
            self.apply_new_world_commands_for_session(session_index);
        // The thing faces the way its owner does.
        if let Some(orientation) = self
            .world_state
            .thing(owner_guid)
            .and_then(|owner| owner.orientation_bits)
        {
            if let Some(thing) = self.world_state.things.get_mut(&thing_guid) {
                thing.orientation_bits = Some(orientation);
            }
            self.sessions[session_index]
                .session
                .script_runtime
                .host_mut()
                .seed_thing_orientation_bits(thing_guid, orientation);
        }
        self.seed_thing_position(thing_guid, spawn.position);
        if spawn.lifetime_ms > 0.0 && spawn.lifetime_ms.is_finite() {
            let lifetime_ms = spawn.lifetime_ms.min(u32::MAX as f32) as u32;
            let expire_time_ms = self.game_time_ms_at(now).wrapping_add(lifetime_ms) as i32;
            self.seed_thing_expire_time(thing_guid, expire_time_ms);
        }
        ProjectileFireReport {
            projectile_guid: Some(thing_guid),
            new_world_commands: new_commands.len(),
            render_updates,
        }
    }

    pub fn next_game_random_unit(&mut self) -> f32 {
        self.game_random.next_unit()
    }

    pub fn next_random_i15(&mut self) -> u32 {
        self.game_random.next_i15()
    }

    pub fn text_ended(&mut self, script_guid: i32, actor_guid: i32) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        if script_guid == 0 || actor_guid == 0 {
            return effects;
        }
        for session_index in 0..self.sessions.len() {
            let invocations = {
                let session = &mut self.sessions[session_index];
                session.session.text_ended(script_guid, actor_guid).len()
            };
            if invocations == 0 {
                continue;
            }
            effects
                .sequence_events
                .extend(self.sequence_events_for_recent_world_commands(session_index, &[]));
            effects
                .sequence_events
                .extend(self.auto_complete_recent_conversations_for_session(session_index));
            self.collect_new_world_command_effects(session_index, &mut effects, 0);
        }
        effects
    }

    pub fn resolve_optional_string_handle(&self, handle: Option<u32>) -> Option<String> {
        let handle = handle?;
        self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .string_value(handle)
                .map(str::to_owned)
        })
    }
}
