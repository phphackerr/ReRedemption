use super::*;
use re_formats::{build_particle_emitter_runtime, parse_npd};

fn emitter_plan(source: &[u8]) -> ParticleEmitterPlan {
    let table = parse_npd("game.npd", source).unwrap();
    let emitter = build_particle_emitter_runtime(&table.emitters[0]);
    ParticleEmitterPlan {
        emitter,
        material_index: Some(7),
        material_blend: ParticleMaterialBlend::Additive,
        template_resolved: false,
        texture_indices: vec![3],
    }
}

#[test]
fn config_preserves_common_particle_runtime_fields() {
    let plan = emitter_plan(
        b"
        gas smoke
          material smoke
          maxparticles 12
          birthrate 100
          lifespan 1000
          startsize 4
          endsize 8
          startcolor 0x80402010
          endcolor 0xff806040
          velocity (1,2,3)
          velocityvar 5
          gravity -10
          drag 200
        end
        ",
    );

    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);

    assert_eq!(config.name, "smoke");
    assert_eq!(config.material_blend, ParticleMaterialBlend::Additive);
    assert_eq!(config.max_particles, 12);
    assert_eq!(config.birth_interval_ms, 100.0);
    assert_eq!(config.lifetime_ms, 1000.0);
    assert_eq!(config.start_size, 4.0);
    assert_eq!(config.end_size, 8.0);
    assert_eq!(config.velocity_units_per_second, [1.0, 2.0, 3.0]);
    assert_eq!(config.velocity_variance, 5.0);
    assert_eq!(config.gravity_units_per_second2, -10.0);
    assert_eq!(config.drag_per_second, 0.2);
    assert_eq!(
        config.start_color_rgba,
        [
            0x40 as f32 / 255.0,
            0x20 as f32 / 255.0,
            0x10 as f32 / 255.0,
            0x80 as f32 / 255.0
        ]
    );
    assert_eq!(
        config.end_color_rgba,
        [
            0x80 as f32 / 255.0,
            0x60 as f32 / 255.0,
            0x40 as f32 / 255.0,
            1.0
        ]
    );
}

#[test]
fn disabled_emission_ages_existing_particles_without_spawning_new_ones() {
    let plan = emitter_plan(
        b"
        gas smoke
          material smoke
          maxparticles 8
          birthrate 100
          lifespan 1000
          startsize 1
          endsize 1
          minspeed 10
          maxspeed 10
          gravity 0
          drag 0
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);
    state.tick(100.0, [0.0, 0.0, 0.0]);
    assert_eq!(state.particles.len(), 1);
    let age_before = state.particles[0].age_ms;
    let position_before = state.particles[0].position;

    state.tick_with_emission(250.0, [0.0, 0.0, 0.0], false);

    assert_eq!(state.particles.len(), 1);
    assert!(state.particles[0].age_ms > age_before);
    assert_ne!(state.particles[0].position, position_before);
}

#[test]
fn gas_live_update_uses_linear_drag_and_runtime_turbulence() {
    let drag_plan = emitter_plan(
        b"
        gas dragTest
          material fireball
          maxparticles 8
          birthrate 100
          lifespan 1000
          startsize 8
          minspeed 0
          maxspeed 0
          gravity 0
          drag 100
          turbulence 0
        end
        ",
    );
    let mut drag_state =
        ParticleEmitterState::new(ParticleEmitterRuntimeConfig::from_plan(&drag_plan));
    drag_state.particles.push(ParticleInstance {
        id: 1,
        age_ms: 0.0,
        lifetime_ms: 1000.0,
        size: 8.0,
        texture_frame: 0,
        position: [0.0; 3],
        spawn_anchor_xy: [0.0; 2],
        velocity_units_per_second: [10.0, 0.0, 0.0],
        game_color_rgba: None,
    });

    drag_state.tick_gas_records(100.0);

    let particle = &drag_state.particles[0];
    assert_eq!(particle.age_ms, 100.0);
    assert!((particle.velocity_units_per_second[0] - 9.9).abs() < 0.0001);
    assert!((particle.position[0] - 0.99).abs() < 0.0001);

    let turbulence_plan = emitter_plan(
        b"
        gas fireballSmall
          material fireball
          maxparticles 8
          birthrate 100
          lifespan 1000
          startsize 8
          minspeed 0
          maxspeed 0
          gravity 0
          drag 0
          turbulence 6
          growthrate -25
        end
        ",
    );
    let mut turbulence_state =
        ParticleEmitterState::new(ParticleEmitterRuntimeConfig::from_plan(&turbulence_plan));
    turbulence_state.particles.push(ParticleInstance {
        id: 1,
        age_ms: 0.0,
        lifetime_ms: 1000.0,
        size: 8.0,
        texture_frame: 0,
        position: [0.0; 3],
        spawn_anchor_xy: [0.0; 2],
        velocity_units_per_second: [0.0; 3],
        game_color_rgba: None,
    });

    let rng_before = turbulence_state.rng;
    turbulence_state.tick_gas_records(100.0);

    assert_ne!(turbulence_state.rng, rng_before);
    assert!(
        vector_length_squared(turbulence_state.particles[0].velocity_units_per_second) > 0.0001
    );
    assert!((turbulence_state.particles[0].size - 5.5).abs() < 0.0001);
    assert!((turbulence_state.billboard_snapshot()[0].size - 5.5).abs() < 0.0001);
}

#[test]
fn gas_spawn_consumes_random_streams_in_order() {
    let plan = emitter_plan(
        b"
        gas gasRng
          material fireball
          maxparticles 1
          birthrate 100
          lifespan 1000
          lifetimevar 500
          startsize 10
          sizevar 0.5
          mindist 10
          maxdist 20
          minspeed 30
          maxspeed 40
          turbulence 0
          gravity 0
          drag 0
        end
        ",
    );
    let game_random = re_core::rng::SharedRandom::default();
    let fast_random = re_core::rng::SharedFastRandom::default();
    let mut state = ParticleEmitterState::new_with_random_streams(
        ParticleEmitterRuntimeConfig::from_plan(&plan),
        game_random.clone(),
        fast_random.clone(),
    );

    state.spawn_gas_particle([0.0; 3], 0.0);

    assert_eq!(state.particles.len(), 1);
    let particle = &state.particles[0];
    assert_eq!(particle.texture_frame, 3);
    let size_unit = 41.0 / 32767.0;
    assert!((particle.size - (10.0 + size_unit * 5.0)).abs() < 0.0001);
    let expected_speed = 30.0 + (15724.0 / 32767.0) * 10.0;
    assert!(
        (vector_length_squared(particle.velocity_units_per_second).sqrt() - expected_speed).abs()
            < 0.0001
    );
    let expected_lifetime = 1000.0 + (11478.0 / 32767.0) * 500.0;
    assert!((particle.lifetime_ms - expected_lifetime).abs() < 0.0001);

    // One fast-LCG step is consumed for record+0; seven C rand() values are
    // consumed for size, distance, direction xyz, speed, and lifetime.
    assert_eq!(fast_random.next_u32(), 0x4750_2932);
    assert_eq!(game_random.next_i15(), 29358);
}

#[test]
fn gas_birth_scheduler_uses_immediate_emit_and_twenty_ms_jitter() {
    let plan = emitter_plan(
        b"
        gas fireballSmall
          material fireball
          maxparticles 64
          birthrate 6
          lifespan 200
          startsize 8
          minspeed 30
          maxspeed 30
          gravity 0
          drag 0
          turbulence 0
        end
        ",
    );
    let mut state = ParticleEmitterState::new(ParticleEmitterRuntimeConfig::from_plan(&plan));

    state.tick(1.0, [0.0; 3]);

    assert_eq!(state.particles.len(), 1);
    assert!(state.gas_next_emit_ms >= 6.0);
    assert!(state.gas_next_emit_ms <= 25.0);
    let next_emit_ms = state.gas_next_emit_ms;

    state.tick_with_emission((next_emit_ms - 1.0).max(0.0), [0.0; 3], true);
    assert_eq!(state.particles.len(), 1);
    state.tick_with_emission(1.1, [0.0; 3], true);
    assert_eq!(state.particles.len(), 2);
}

#[test]
fn spurt_uses_source_groups_and_constant_live_size() {
    let plan = emitter_plan(
        b"
        spurt headBlood
          material bloodspurt
          lifespan 3000
          numgroups 1
          maxparticles 6000
          startcolor 0xffdfdfdf
          minspeed 20.0
          maxspeed 80.0
          velocity (0.0,0.0,-1.0)
          gravity 300.0
          velocityvar 0.3
          emitshape 2
          emitRadius 1
          birthrate 500
          minstartsize 1.0
          maxstartsize 3.0
          mingroup 1500
          maxgroup 1500
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    assert_eq!(config.group_count, 1);
    assert_eq!(config.min_group_ms, 1500.0);
    assert_eq!(config.max_group_ms, 1500.0);
    assert_eq!(config.min_birth_interval_ms, 500.0);
    assert_eq!(config.max_birth_interval_ms, 500.0);
    assert_eq!(config.min_start_size, 1.0);
    assert_eq!(config.max_start_size, 3.0);

    let mut state = ParticleEmitterState::new(config);
    state.tick(1000.0, [10.0, 20.0, 30.0]);

    assert_eq!(state.spurt_sources.len(), 1);
    assert_eq!(state.particles.len(), 2);
    assert!(
        state
            .particles
            .iter()
            .all(|particle| (1.0..=3.0).contains(&particle.size))
    );
    let billboards = state.billboard_snapshot();
    assert_eq!(billboards.len(), state.particles.len());
    for (billboard, particle) in billboards.iter().zip(&state.particles) {
        assert_eq!(billboard.size, particle.size);
    }
}

#[test]
fn spurt_drops_are_as_old_as_since_they_were_due() {
    let plan = emitter_plan(
        b"
        spurt headBlood
          material bloodspurt
          lifespan 3000
          numgroups 1
          maxparticles 100
          minspeed 20.0
          maxspeed 20.0
          gravity 0
          birthrate 500
          mingroup 1500
          maxgroup 1500
        end
        ",
    );
    let mut state = ParticleEmitterState::new(ParticleEmitterRuntimeConfig::from_plan(&plan));
    // The group is made now and first spurts a frame later.
    state.tick(1.0, [0.0; 3]);
    assert!(state.particles.is_empty());
    state.tick(1.0, [0.0; 3]);
    assert_eq!(state.particles.len(), 1);
    assert_eq!(state.particles[0].age_ms, 1.0);
    state.tick(10.0, [0.0; 3]);
    assert_eq!(state.particles[0].age_ms, 11.0);
}

#[test]
fn fire_emitters_use_drag_default() {
    let plan = emitter_plan(
        b"
        fire flameLarge
          material fireSprite2
          lifespan 2000
          birthrate 20
          startsize 15
          minspeed 20
          maxspeed 25
        end
        ",
    );

    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);

    assert_eq!(config.gravity_units_per_second2, -80.0);
    assert_eq!(config.drag_per_second, 2.0);
}

#[test]
fn fire_turbulence_is_runtime_velocity_delta_not_spawn_velocity() {
    let plan = emitter_plan(
        b"
        fire flameLarge
          material fireSprite2
          maxparticles 1
          birthrate 1
          lifespan 1000
          startsize 1
          minspeed 0
          maxspeed 0
          turbulence 10
          gravity 0
          drag 0
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);

    state.spawn_particles([0.0, 0.0, 0.0], 1, 0.0);

    assert_eq!(state.particles.len(), 1);
    assert_eq!(state.particles[0].velocity_units_per_second, [0.0; 3]);

    state.tick_fire_records(1.0);

    let velocity = state.particles[0].velocity_units_per_second;
    assert!(vector_length_squared(velocity) > 0.0);
}

#[test]
fn fire_update_pulls_lateral_velocity_toward_spawn_anchor() {
    let plan = emitter_plan(
        b"
        fire flameLarge
          material fireSprite2
          maxparticles 1
          birthrate 1
          lifespan 1000
          startsize 1
          minspeed 0
          maxspeed 0
          turbulence 0
          gravity 0
          drag 0
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);
    state.particles.push(ParticleInstance {
        id: 1,
        age_ms: 0.0,
        lifetime_ms: 1000.0,
        size: 1.0,
        texture_frame: 0,
        position: [10.0, 0.0, 0.0],
        spawn_anchor_xy: [0.0, 0.0],
        velocity_units_per_second: [0.0; 3],
        game_color_rgba: None,
    });

    state.tick_fire_records(100.0);

    assert!((state.particles[0].velocity_units_per_second[0] + 1.0).abs() < 0.0001);
    assert_eq!(state.particles[0].velocity_units_per_second[1], 0.0);
    assert_eq!(state.particles[0].velocity_units_per_second[2], 0.0);
}

#[test]
fn fire_billboard_size_fades_with_remaining_life() {
    let plan = emitter_plan(
        b"
        fire flameLarge
          material fireSprite2
          maxparticles 1
          birthrate 1
          lifespan 1000
          lifetimevar 0
          startsize 10
          minspeed 0
          maxspeed 0
          turbulence 0
          gravity 0
          drag 0
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);
    state.spawn_particles([0.0, 0.0, 0.0], 1, 0.0);
    let spawned_size = state.particles[0].size;
    state.particles[0].age_ms = 500.0;

    let billboards = state.billboard_snapshot();

    assert!((billboards[0].size - spawned_size * 0.5).abs() < 0.0001);
}

#[test]
fn fire_scene_start_warmup_uses_lifespan() {
    let plan = emitter_plan(
        b"
        fire flameLarge
          material fireSprite2
          lifespan 2000
          birthrate 20
          startsize 15
          minspeed 0
          maxspeed 0
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let state = ParticleEmitterState::new(config);

    assert_eq!(state.initial_warmup_ms(), 2000.0);
}

#[test]
fn object_emitters_do_not_render_as_billboards() {
    let plan = emitter_plan(
        b"
        object firestorm
          template proj_firestorm
          lifespan 2000
          birthrate 125
          emitshape 2
          emitRadius 70
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);

    state.tick(1000.0, [0.0, 0.0, 0.0]);

    assert!(state.particles.is_empty());
    assert!(state.billboard_snapshot().is_empty());
    let spawns = state.drain_object_spawns();
    assert_eq!(spawns.len(), 8);
    assert!(spawns.iter().all(|spawn| {
        spawn.template_name == "proj_firestorm"
            && spawn.lifetime_ms == 2000.0
            && spawn.position[0] * spawn.position[0] + spawn.position[1] * spawn.position[1]
                <= 70.0 * 70.0
            && spawn.position[2] == 0.0
    }));
}

#[test]
fn object_emitter_catchup_is_clamped_to_lifetime_window() {
    let plan = emitter_plan(
        b"
        object firestorm
          template proj_firestorm
          lifespan 2000
          birthrate 125
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);

    state.tick_with_emission(5000.0, [1.0, 2.0, 3.0], true);

    let spawns = state.drain_object_spawns();
    assert_eq!(spawns.len(), 16);
    assert!(spawns.iter().all(|spawn| spawn.position == [1.0, 2.0, 3.0]));
}

#[test]
fn object_emitter_points_turn_with_the_emitter() {
    let plan = emitter_plan(
        b"
        object firestorm
          template proj_firestorm
          lifespan 2000
          birthrate 125
          emitshape 3
          emitwidth 50
          emitheight 20
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut plain = ParticleEmitterState::new(config.clone());
    let mut turned = ParticleEmitterState::new(config);
    let origin = [100.0, 200.0, 300.0];
    let orientation = [0.0, 0.0, 90.0];

    plain.tick_with_transform_and_emission(500.0, origin, [0.0; 3], true);
    turned.tick_with_transform_and_emission(500.0, origin, orientation, true);

    let plain = plain.drain_object_spawns();
    let turned = turned.drain_object_spawns();
    assert_eq!(plain.len(), 4);
    assert_eq!(turned.len(), 4);
    for (plain, turned) in plain.iter().zip(&turned) {
        let local = [
            plain.position[0] - origin[0],
            plain.position[1] - origin[1],
            plain.position[2] - origin[2],
        ];
        assert!(local[0].abs() <= 50.0 && local[1].abs() <= 20.0);
        let expected = crate::thing_transform_vector_for_orientation(orientation, local).unwrap();
        for axis in 0..3 {
            assert!((turned.position[axis] - origin[axis] - expected[axis]).abs() < 0.001);
        }
    }
}

#[test]
fn emitters_without_settings_start_from_the_shared_defaults() {
    let plan = emitter_plan(
        b"
        pad bare
          material ankhs
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    assert_eq!(config.start_size, 10.0);
    assert_eq!(config.end_size, 10.0);
    assert_eq!(config.birth_interval_ms, 100.0);
    assert_eq!(config.lifetime_ms, 1000.0);
    assert_eq!(config.emit_radius, 1.0);
    assert_eq!(config.emit_height, 1.0);
    assert_eq!(config.emit_width, 1.0);
}

#[test]
fn emitter_state_ticks_and_builds_billboard_snapshot() {
    let plan = emitter_plan(
        b"
        gas smoke
          material smoke
          maxparticles 3
          birthrate 100
          lifespan 1000
          startsize 2
          endsize 6
          startcolor 0xffffffff
          endcolor 0x7f000000
          minspeed 10
          maxspeed 10
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);

    state.tick(250.0, [1.0, 2.0, 3.0]);
    assert_eq!(state.particles.len(), 3);
    state.tick(500.0, [1.0, 2.0, 3.0]);
    assert_eq!(state.particles.len(), 3);

    let billboards = state.billboard_snapshot();
    assert_eq!(billboards.len(), 3);
    assert_eq!(billboards[0].material_index, Some(7));
    assert_eq!(
        billboards[0].material_blend,
        ParticleMaterialBlend::Additive
    );
    assert_eq!(billboards[0].texture_indices, [3]);
    assert_ne!(billboards[0].center, [1.0, 2.0, 3.0]);
    assert!(billboards[0].size > 2.0);
    assert!(billboards[0].color_rgba[3] < 1.0);
}

#[test]
fn trail_builds_world_strip_from_endpoint_history() {
    let plan = emitter_plan(
        b"
        trail knifeTrail
          material bladetrail2
          maxparticles 8
          startpos (0,-8,-5)
          endpos (0,-8,5)
          lifespan 100
          birthrate 10
          startcolor 0xff303030
          endcolor 0x00000000
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);

    state.tick_with_transform(10.0, [1.0, 2.0, 3.0], [0.0; 3]);
    state.tick_with_transform(10.0, [11.0, 2.0, 3.0], [0.0; 3]);

    assert_eq!(state.trail_records.len(), 2);
    let billboards = state.billboard_snapshot();
    assert_eq!(billboards.len(), 1);
    let quad = &billboards[0];
    assert_eq!(
        quad.world_corners,
        Some([
            [1.0, -6.0, -2.0],
            [1.0, -6.0, 8.0],
            [11.0, -6.0, 8.0],
            [11.0, -6.0, -2.0],
        ])
    );
    let uvs = quad.world_corner_uvs.unwrap();
    assert_eq!(uvs[0][0], 0.0);
    assert_eq!(uvs[1][0], 1.0);
    assert_eq!(uvs[2][0], 1.0);
    assert_eq!(uvs[3][0], 0.0);
    assert!(uvs[0][1] < uvs[2][1]);
    let colors = quad.world_corner_colors.unwrap();
    assert_eq!(colors[0], colors[1]);
    assert_eq!(colors[2], colors[3]);
    assert!(colors[0][3] < colors[2][3]);

    // A blade tells where its line lies; let go of, the trail fades away.
    state.set_trail_line([[5.0, 0.0, 0.0], [5.0, 9.0, 0.0]]);
    state.tick_with_transform(10.0, [11.0, 2.0, 3.0], [0.0; 3]);
    let corners = state.billboard_snapshot()[1].world_corners.unwrap();
    assert_eq!(corners[2..], [[5.0, 9.0, 0.0], [5.0, 0.0, 0.0]]);
    assert!(!state.is_spent());
    state.tick_with_emission(200.0, [11.0, 2.0, 3.0], false);
    assert!(state.is_spent());
}

#[test]
fn ring_builds_closed_cylindrical_strip() {
    let plan = emitter_plan(
        b"
        ring ringtest
          material skullFlames
          maxparticles 2
          lifespan 1000
          startsize 10
          growthrate 0
          startcolor 0xff000000
          endcolor 0x00000000
          startcolormax 0xffffffff
          endcolormax 0xff000000
          startheight 20
          endheight 10
          texturerate 2
          rotvel (0,0,0)
          count 1
          birthrate 1000
          numsegs 4
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);

    state.tick_with_transform(10.0, [1.0, 2.0, 3.0], [0.0; 3]);

    let billboards = state.billboard_snapshot();
    assert_eq!(billboards.len(), 4);
    let first = &billboards[0];
    let last = &billboards[3];
    let first_corners = first.world_corners.unwrap();
    let last_corners = last.world_corners.unwrap();
    assert!((first_corners[0][0] - 11.0).abs() < 0.0001);
    assert!((first_corners[1][2] - 23.9).abs() < 0.001);
    assert!((last_corners[2][0] - first_corners[1][0]).abs() < 0.0001);
    assert!((last_corners[2][1] - first_corners[1][1]).abs() < 0.0001);
    assert!((last_corners[2][2] - first_corners[1][2]).abs() < 0.0001);
    let first_uvs = first.world_corner_uvs.unwrap();
    assert_eq!(first_uvs, [[0.0, 0.0], [0.0, 1.0], [0.5, 1.0], [0.5, 0.0]]);
    let colors = first.world_corner_colors.unwrap();
    assert_ne!(colors[0], colors[1]);
    assert_eq!(colors[0], colors[3]);
    assert_eq!(colors[1], colors[2]);
}

#[test]
fn beam_requires_second_thing_frame_and_builds_segment_strip() {
    let plan = emitter_plan(
        b"
        beam redLaser
          material laserbeamred
          subtype sinus
          lifespan 1000
          birthrate 1000
          updaterate 10
          delay 0
          count 1
          startsize 8
          endsize 4
          startcolor 0xffffffff
          endcolor 0x00000000
          turbulence 0
          texturerate 2
          size 25
          frequency 3
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    assert!(config.beam_sinus);
    assert_eq!(config.beam_segment_size, 25.0);
    let mut state = ParticleEmitterState::new(config);

    state.tick(10.0, [0.0, 0.0, 0.0]);
    assert!(state.beam_records.is_empty());
    assert!(state.billboard_snapshot().is_empty());

    state.set_beam_endpoint(Some([100.0, 0.0, 0.0]));
    state.tick(10.0, [0.0, 0.0, 0.0]);

    assert_eq!(state.beam_records.len(), 1);
    assert_eq!(state.beam_records[0].sample_offsets.len(), 4);
    assert_eq!(state.beam_remaining_spawns, 0);
    let billboards = state.billboard_snapshot();
    assert_eq!(billboards.len(), 3);
    assert_eq!(billboards[0].center, [0.0, 0.0, 0.0]);
    assert!((billboards[0].size - state.beam_records[0].width * 0.5).abs() < 0.0001);
    assert_eq!(billboards[0].streak_offsets, Some([0.0, 0.0]));
    assert_eq!(billboards[0].streak_basis_origin, Some([0.0, 0.0, 0.0]));
    assert!(
        billboards[2]
            .streak_end
            .is_some_and(|end| (end[0] - 100.0).abs() < 0.001)
    );
    assert!(
        billboards
            .iter()
            .all(|billboard| billboard.world_corner_uvs.is_some())
    );

    state.set_beam_endpoint(Some([200.0, 0.0, 0.0]));
    state.tick_with_emission(10.0, [10.0, 0.0, 0.0], false);
    let moved = state.billboard_snapshot();
    assert_eq!(moved[0].center, [10.0, 0.0, 0.0]);
    assert_eq!(moved[0].streak_basis_origin, Some([10.0, 0.0, 0.0]));
    assert!(
        moved[2]
            .streak_end
            .is_some_and(|end| (end[0] - 200.0).abs() < 0.001)
    );
}

#[test]
fn beam_noise_offsets_match_rand15_range() {
    let mut record = BeamRecord {
        particle_id: 1,
        remaining_life_fraction: 1.0,
        width: 1.0,
        sample_offsets: vec![0.0; 5],
        texture_u: 0.0,
        next_update_ms: 0.0,
        twist_degrees: 0.0,
    };
    let mut rng = ParticleRng { state: 1 };

    regenerate_beam_offsets(&mut record, false, 4.0, 1.0, 25.0, 100.0, None, &mut rng);

    assert_eq!(record.sample_offsets[0], 0.0);
    assert_eq!(record.sample_offsets[4], 0.0);
    assert!((record.sample_offsets[1] - 0.508_68).abs() < 0.0001);
    assert!((record.sample_offsets[2] - -2.453_57).abs() < 0.0001);
    assert!((record.sample_offsets[3] - 2.469_92).abs() < 0.0001);
    assert!((record.twist_degrees - 210.603_35).abs() < 0.0001);
}

#[test]
fn beam_shared_random_consumes_one_global_stream() {
    let shared = re_core::rng::SharedRandom::default();
    let mut first = BeamRecord {
        particle_id: 1,
        remaining_life_fraction: 1.0,
        width: 1.0,
        sample_offsets: vec![0.0; 5],
        texture_u: 0.0,
        next_update_ms: 0.0,
        twist_degrees: 0.0,
    };
    let mut second = first.clone();
    second.particle_id = 2;
    let mut first_local = ParticleRng { state: 123 };
    let mut second_local = ParticleRng { state: 456 };
    let first_local_before = first_local;
    let second_local_before = second_local;

    regenerate_beam_offsets(
        &mut first,
        false,
        4.0,
        1.0,
        25.0,
        100.0,
        Some(&shared),
        &mut first_local,
    );
    regenerate_beam_offsets(
        &mut second,
        false,
        4.0,
        1.0,
        25.0,
        100.0,
        Some(&shared),
        &mut second_local,
    );

    assert_eq!(first_local, first_local_before);
    assert_eq!(second_local, second_local_before);
    assert_ne!(first.sample_offsets, second.sample_offsets);
    assert_eq!(shared.next_i15(), 5705);
}

#[test]
fn particle_emitters_share_fast_random_stream() {
    let plan = emitter_plan(
        b"
        gas smoke
          material smoke
          maxparticles 4
          birthrate 100
          lifespan 1000
          startsize 1
          endsize 1
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let game_random = re_core::rng::SharedRandom::default();
    let fast_random = re_core::rng::SharedFastRandom::default();
    let mut first = ParticleEmitterState::new_with_random_streams(
        config.clone(),
        game_random.clone(),
        fast_random.clone(),
    );
    let mut second =
        ParticleEmitterState::new_with_random_streams(config, game_random, fast_random.clone());
    let first_local_before = first.rng;
    let second_local_before = second.rng;

    assert_eq!(first.fast_next_u32(), 0x3c6e_f35f);
    assert_eq!(second.fast_next_u32(), 0x4750_2932);
    assert_eq!(first.rng, first_local_before);
    assert_eq!(second.rng, second_local_before);
    assert_eq!(fast_random.next_u32(), 0xd1cc_f6e9);
}

#[test]
fn beam_sinus_offsets_match_distance_envelope() {
    let mut record = BeamRecord {
        particle_id: 1,
        remaining_life_fraction: 1.0,
        width: 1.0,
        sample_offsets: vec![0.0; 4],
        texture_u: 0.0,
        next_update_ms: 0.0,
        twist_degrees: 0.0,
    };
    let mut rng = ParticleRng { state: 1 };

    regenerate_beam_offsets(&mut record, true, 4.0, 3.0, 25.0, 100.0, None, &mut rng);

    assert!((record.sample_offsets[0] - 0.0).abs() < 0.0001);
    assert!((record.sample_offsets[1] - 1.932_12).abs() < 0.0001);
    assert!((record.sample_offsets[2] - 1.998_18).abs() < 0.0001);
    assert!((record.sample_offsets[3] - -1.414_95).abs() < 0.0001);
}

#[test]
fn smoke_report_covers_plan_emitters() {
    let plan = crate::ParticleFxRuntimePlan {
        emitters: vec![emitter_plan(
            b"
            sparks hit
              material spark
              count 4
              minbirthrate 100
              maxbirthrate 100
              lifespan 1000
              startsize 1
            end
            ",
        )],
        ..crate::ParticleFxRuntimePlan::default()
    };

    let report = build_particle_runtime_smoke_report(&plan, 100.0);

    assert_eq!(report.emitters, 1);
    assert_eq!(report.simulated_emitters, 1);
    assert!((1..=4).contains(&report.active_particles));
    assert_eq!(report.billboards, report.active_particles);
}

#[test]
fn sparks_use_random_bursts_color_and_same_frame_gravity() {
    let plan = emitter_plan(
        b"
        sparks blueSparks
          material fireSprite
          maxparticles 20
          lifespan 1000
          minbirthrate 100
          maxbirthrate 100
          startsize 0.5
          count 4
          startcolormin 0x80808080
          startcolormax 0xc0c0c0ff
          velocity (0,0,100)
          velocityvar 0
          gravity 200
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);

    state.tick(10.0, [1.0, 2.0, 3.0]);

    assert!((1..=4).contains(&state.particles.len()));
    assert_eq!(state.sparks_next_emit_ms, 100.0);
    for particle in &state.particles {
        assert_eq!(particle.age_ms, 0.0);
        assert_eq!(particle.size, 0.5);
        assert!(particle.game_color_rgba.is_some());
        assert!((particle.velocity_units_per_second[2] - 98.0).abs() < 0.0001);
        assert!(particle.position[2] > 3.0);
    }
    let first_color = state.billboard_snapshot()[0].color_rgba;
    assert_eq!(first_color, state.particles[0].game_color_rgba.unwrap());

    state.tick_with_emission(10.0, [1.0, 2.0, 3.0], false);
    assert_eq!(state.particles[0].age_ms, 10.0);
    assert_eq!(state.billboard_snapshot()[0].color_rgba, first_color);
}

#[test]
fn liquid_uses_source_groups_and_cohesion_spawn_gate() {
    let plan = emitter_plan(
        b"
        liquid waterspray
          material fireSprite
          maxparticles 32
          lifespan 100
          birthrate 8
          startsize 2
          mindist 10
          maxdist 10
          minspeed 100
          maxspeed 100
          cohesion 1
          numgroups 2
          mingroup 2
          maxgroup 2
          groupcohesion 1
          gravity 0
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);

    state.tick(1.0, [1.0, 2.0, 3.0]);

    // Groups leave along where the emitter faces.
    assert_eq!(state.liquid_sources.len(), 2);
    assert_eq!(state.liquid_sources[0].direction, [0.0, 1.0, 0.0]);
    assert_eq!(state.liquid_sources[0].remaining_emits, 1);
    assert_eq!(state.liquid_turn.load(Ordering::Relaxed), 1);
    assert_eq!(state.particles.len(), 1);
    let particle = &state.particles[0];
    assert_eq!(particle.size, 2.0);
    assert_eq!(particle.age_ms, 1.0);
    assert_eq!(particle.velocity_units_per_second, [0.0, 100.0, 0.0]);
    // Born at the group's point and moved for this frame only.
    assert!((particle.position[1] - 12.1).abs() < 0.0001);
    assert_eq!(particle.position[2], 3.0);
    assert!(particle.lifetime_ms >= 100.0 && particle.lifetime_ms <= 1099.0);
    assert!(state.liquid_next_emit_ms >= 8.0 && state.liquid_next_emit_ms <= 27.0);
}

#[test]
fn liquid_source_reset_consumes_fast_and_c_rand_streams() {
    let plan = emitter_plan(
        b"
        liquid waterspray
          material fireSprite
          maxparticles 32
          lifespan 100
          birthrate 8
          startsize 2
          mindist 10
          maxdist 20
          minspeed 100
          maxspeed 200
          cohesion 0.5
          numgroups 1
          mingroup 2
          maxgroup 5
          groupcohesion 1
          gravity 0
        end
        ",
    );
    let game_random = re_core::rng::SharedRandom::default();
    let fast_random = re_core::rng::SharedFastRandom::default();
    let mut state = ParticleEmitterState::new_with_random_streams(
        ParticleEmitterRuntimeConfig::from_plan(&plan),
        game_random.clone(),
        fast_random.clone(),
    );

    let source = state.new_liquid_source([0.0; 3]);

    assert!(vector_length_squared(source.direction) > 0.999);
    assert!(source.remaining_emits >= 2 && source.remaining_emits < 5);
    // Reset source: 3 fast direction values, 3 fast offset scales,
    // 1 C rand() speed, and 1 fast group-count value.
    assert_eq!(fast_random.next_u32(), 0xa3d9_5fa8);
    assert_eq!(game_random.next_i15(), 18467);
}

#[test]
fn liquid_live_spawn_uses_fast_frame_lifetime_and_c_rand_size() {
    let plan = emitter_plan(
        b"
        liquid waterspray
          material fireSprite
          maxparticles 4
          lifespan 100
          startsize 10
          sizevar 0.5
          gravity 0
        end
        ",
    );
    let game_random = re_core::rng::SharedRandom::default();
    let fast_random = re_core::rng::SharedFastRandom::default();
    let mut state = ParticleEmitterState::new_with_random_streams(
        ParticleEmitterRuntimeConfig::from_plan(&plan),
        game_random.clone(),
        fast_random.clone(),
    );
    let source = LiquidSource {
        offset: [1.0, 2.0, 3.0],
        direction: [0.0, 0.0, 1.0],
        velocity: [0.0, 0.0, 10.0],
        remaining_emits: 1,
    };

    let particle = state.spawn_liquid_particle([10.0, 20.0, 30.0], source, 0.0);

    assert_eq!(particle.texture_frame, 3);
    assert_eq!(particle.lifetime_ms, 862.0);
    let signed_size_unit = (41.0 / 32767.0) * 2.0 - 1.0;
    assert!((particle.size - (10.0 + signed_size_unit * 5.0)).abs() < 0.0001);
    assert_eq!(particle.position, [11.0, 22.0, 33.0]);
    assert_eq!(particle.age_ms, 0.0);
    assert_eq!(fast_random.next_u32(), 0xd1cc_f6e9);
    assert_eq!(game_random.next_i15(), 18467);
}

#[test]
fn liquid_failed_cohesion_roll_passes_the_turn_without_a_birth() {
    let plan = emitter_plan(
        b"
        liquid waterspray
          material fireSprite
          maxparticles 1000
          lifespan 100000
          birthrate 8
          startsize 2
          numgroups 3
          mingroup 1000
          maxgroup 1000
          groupcohesion 0.5
          gravity 0
        end
        ",
    );
    let mut state = ParticleEmitterState::new(ParticleEmitterRuntimeConfig::from_plan(&plan));
    state.tick(2000.0, [0.0; 3]);
    let used: u32 = state
        .liquid_sources
        .iter()
        .map(|source| 1000 - source.remaining_emits)
        .sum();
    // Each birth takes one from its group; the rolls that failed took nothing.
    assert!(state.particles.len() > 50);
    assert_eq!(used as usize, state.particles.len());
}

#[test]
fn liquid_drops_keep_their_size_and_start_colour() {
    let plan = emitter_plan(
        b"
        liquid blood
          material fireSprite
          lifespan 1000
          birthrate 10
          startsize 4
          endsize 40
          startcolor 0xff800000
          endcolor 0x00000000
          numgroups 1
          mingroup 5
          maxgroup 5
          groupcohesion 1
          minspeed 10
          gravity 0
        end
        ",
    );
    let mut state = ParticleEmitterState::new(ParticleEmitterRuntimeConfig::from_plan(&plan));
    // Without maxparticles there are twice as many slots as live drops.
    assert_eq!(state.config.max_particles, 200);
    state.tick(500.0, [0.0; 3]);
    let billboards = state.billboard_snapshot();
    assert!(!billboards.is_empty());
    for billboard in billboards {
        assert_eq!(billboard.size, 4.0);
        assert_eq!(billboard.color_rgba, state.config.start_color_rgba);
    }
}

#[test]
fn pad_uses_progress_reverse_rotation_and_world_geometry() {
    let plan = emitter_plan(
        b"
        pad ankhsPad
          material ankhs
          maxparticles 4
          lifespan 1000
          startsize 40
          endsize 0.1
          startcolor 0xff870101
          endcolor 0x00000000
          count 1
          rotvel (0,90,0)
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    assert_eq!(
        config.rotational_velocity_degrees_per_second,
        [0.0, 0.0, 90.0]
    );
    let mut state = ParticleEmitterState::new(config);

    state.tick_with_transform(250.0, [1.0, 2.0, 3.0], [0.0; 3]);

    assert_eq!(state.particles.len(), 1);
    assert_eq!(state.pad_records.len(), 1);
    assert!((state.pad_records[0].progress - 0.25).abs() < 0.0001);
    assert!((state.particles[0].size - 10.075).abs() < 0.0001);
    assert_eq!(state.particles[0].position, [1.0, 2.0, 4.0]);
    let billboard = &state.billboard_snapshot()[0];
    assert!((billboard.age_fraction - 0.25).abs() < 0.0001);
    let corners = billboard.world_corners.expect("pad world corners");
    // It turns lying flat.
    assert!(corners.iter().all(|corner| (corner[2] - 4.0).abs() < 0.01));
    assert!((corners[0][0] - corners[3][0]).abs() > 1.0);

    state.tick_with_transform_and_emission(250.0, [1.0, 2.0, 3.0], [0.0; 3], false);
    assert_eq!(state.pad_records[0].progress, 0.0);
    assert!(state.billboard_snapshot().is_empty());
}

#[test]
fn rain_uses_persistent_volume_and_streak_geometry() {
    let plan = emitter_plan(
        b"
        rain lightRain
          material rainsprite
          maxparticles 4
          startsize 100
          length 0.05
          width 5
          velocity (0,50,-500)
          velocityvar 0
          turbulence 0
          startcolor 0xa0505050
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    assert_eq!(config.streak_length, 0.05);
    assert_eq!(config.render_width, 5.0);
    let mut state = ParticleEmitterState::new(config);

    state.tick(100.0, [10.0, 20.0, 30.0]);

    assert_eq!(state.particles.len(), 4);
    assert_eq!(state.rain_records.len(), 4);
    let billboards = state.billboard_snapshot();
    assert_eq!(billboards.len(), 4);
    assert!(billboards.iter().all(|billboard| billboard.size == 5.0));
    let first = &billboards[0];
    let end = first.streak_end.expect("rain streak end");
    assert!((end[0] - first.center[0]).abs() < 0.0001);
    assert!((end[1] - first.center[1] - 2.5).abs() < 0.0001);
    assert!((end[2] - first.center[2] + 25.0).abs() < 0.0001);
    for particle in &state.particles {
        assert!((-40.0..=60.0).contains(&particle.position[0]));
        assert!((-30.0..=70.0).contains(&particle.position[1]));
        assert!((-20.0..=80.0).contains(&particle.position[2]));
    }
}

fn rain_state(settings: &str) -> ParticleEmitterState {
    let text = format!(
        "rain testRain
  material rainsprite
{settings}
end
"
    );
    let plan = emitter_plan(text.as_bytes());
    ParticleEmitterState::new(ParticleEmitterRuntimeConfig::from_plan(&plan))
}

#[test]
fn rain_falls_in_a_box_around_the_view() {
    let mut state = rain_state(
        "  maxparticles 50
  startsize 100
  width 2
  velocity (0,0,-500)
  turbulence 0",
    );
    state.set_view_position(Some([1000.0, -2000.0, 300.0]));
    for _ in 0..10 {
        state.tick(33.0, [0.0; 3]);
        for particle in &state.particles {
            assert!((950.0..=1050.0).contains(&particle.position[0]));
            assert!((-2050.0..=-1950.0).contains(&particle.position[1]));
            assert!((250.0..=350.0).contains(&particle.position[2]));
        }
    }
    assert_eq!(state.particles.len(), 50);
}

#[test]
fn rain_defaults_fill_a_wide_box() {
    let state = rain_state("  width 2");
    assert_eq!(state.config.max_particles, 490);
    assert_eq!(state.config.start_size, 10_000.0);
    assert_eq!(state.config.birth_interval_ms, 100.0);
    assert_eq!(state.config.velocity_units_per_second, [0.0, 0.0, -100.0]);
}

#[test]
fn rain_drift_is_dropped_beyond_the_velocity_variance() {
    let mut state = rain_state(
        "  maxparticles 8
  startsize 100000
  velocity (0,0,0)
  turbulence 100
  velocityvar 0",
    );
    state.tick(1.0, [0.0; 3]);
    let before: Vec<_> = state
        .particles
        .iter()
        .map(|particle| particle.position)
        .collect();
    state.tick(100.0, [0.0; 3]);
    // Without room to drift the walk starts over every frame and the drops stay put.
    for (particle, position) in state.particles.iter().zip(before) {
        assert_eq!(particle.position, position);
    }
    assert!(
        state
            .rain_records
            .iter()
            .all(|record| record.turbulence_xy == [0.0; 2])
    );
}

#[test]
fn stopped_rain_thins_a_drop_per_birth_interval() {
    let mut state = rain_state(
        "  maxparticles 20
  birthrate 100
  startsize 100",
    );
    state.tick(10.0, [0.0; 3]);
    assert_eq!(state.particles.len(), 20);
    state.tick_with_emission(10.0, [0.0; 3], false);
    assert_eq!(state.particles.len(), 19);
    state.tick_with_emission(250.0, [0.0; 3], false);
    assert_eq!(state.particles.len(), 17);
    state.tick_with_emission(10_000.0, [0.0; 3], false);
    assert!(state.particles.is_empty());
    state.tick(10.0, [0.0; 3]);
    assert_eq!(state.particles.len(), 20);
}

#[test]
fn shock_uses_remaining_life_growth_and_transform_geometry() {
    let plan = emitter_plan(
        b"
        shock shockwave
          material ringOfFire
          maxparticles 4
          lifespan 1000
          startsize 20
          growthrate 300
          startcolor 0xff2c5b95
          endcolor 0x00000000
          velocity (0,0,500)
          rotvel (0,90,0)
          count 1
          birthrate 200
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);

    state.tick_with_transform(100.0, [1.0, 2.0, 3.0], [0.0; 3]);

    assert_eq!(state.particles.len(), 1);
    assert_eq!(state.shock_records.len(), 1);
    assert_eq!(state.shock_remaining_spawns, 0);
    assert!((state.shock_records[0].remaining_life_fraction - 0.9).abs() < 0.0001);
    assert!((state.particles[0].size - 50.0).abs() < 0.0001);
    // Velocity is parsed but the Shock live-update never applies it.
    assert_eq!(state.particles[0].position, [1.0, 2.0, 4.0]);
    let billboard = &state.billboard_snapshot()[0];
    assert!((billboard.age_fraction - 0.1).abs() < 0.0001);
    assert!(billboard.world_corners.is_some());
    assert!((billboard.color_rgba[3] - 0.9).abs() < 0.01);
}

#[test]
fn magic_uses_orbit_speed_growth_and_remaining_life() {
    let plan = emitter_plan(
        b"
        magic blueMagic
          material LensFlare1_blue
          maxparticles 8
          lifespan 1000
          birthrate 100
          startsize 10
          endsize 0
          startcolor 0xffffffff
          endcolor 0x00000000
          minradius 10
          maxradius 10
          minspeed 0
          maxspeed 0
          mingrowth 5
          maxgrowth 5
          velocity (0,0,0)
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    assert_eq!(config.min_radius, 10.0);
    assert_eq!(config.max_radius, 10.0);
    assert_eq!(config.min_growth, 5.0);
    assert_eq!(config.max_growth, 5.0);
    let mut state = ParticleEmitterState::new(config);

    state.tick(10.0, [1.0, 2.0, 3.0]);

    assert_eq!(state.particles.len(), 1);
    assert_eq!(state.magic_records.len(), 1);
    assert_eq!(state.magic_next_emit_ms, 100.0);
    assert_eq!(state.particles[0].age_ms, 10.0);
    assert!((state.magic_records[0].radius - 10.05).abs() < 0.0001);
    let billboard = &state.billboard_snapshot()[0];
    let dx = billboard.center[0] - 1.0;
    let dy = billboard.center[1] - 2.0;
    assert!(((dx * dx + dy * dy).sqrt() - 10.05).abs() < 0.0001);
    assert!((billboard.size - 9.9).abs() < 0.0001);
    assert!((billboard.color_rgba[3] - 0.99).abs() < 0.01);
}

#[test]
fn fire_births_wait_a_jittered_interval() {
    let plan = emitter_plan(
        b"
        fire flameLarge
          material fireSprite2
          maxparticles 100
          birthrate 100
          lifespan 1000
          startsize 1
          minspeed 0
          maxspeed 0
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    assert_eq!(config.birth_interval_variance_ms, 20);
    let mut state = ParticleEmitterState::new(config);

    state.tick(1000.0, [0.0; 3]);

    // One birth at once, then one every 100 to 119 ms.
    let born = state.next_particle_id - 1;
    assert!((9..=11).contains(&born), "born {born}");
}

#[test]
fn fire_catches_up_on_at_most_a_lifespan() {
    let plan = emitter_plan(
        b"
        fire flameLarge
          material fireSprite2
          maxparticles 100
          birthrate 100
          lifespan 500
          startsize 1
          minspeed 0
          maxspeed 0
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);

    state.tick_step(10_000.0, [0.0; 3], [0.0; 3], true);

    let born = state.next_particle_id - 1;
    assert!((4..=6).contains(&born), "born {born}");
}

#[test]
fn full_fire_reuses_its_oldest_slot() {
    let plan = emitter_plan(
        b"
        fire flameLarge
          material fireSprite2
          maxparticles 2
          birthrate 10
          lifespan 1000
          startsize 1
          minspeed 0
          maxspeed 0
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);

    for _ in 0..20 {
        state.tick(16.0, [0.0; 3]);
    }

    assert!(state.particles.len() <= 2);
    let newest = state.next_particle_id - 1;
    assert!(newest > 2);
    assert!(state.particles.iter().any(|particle| particle.id == newest));
}

#[test]
fn fire_line_shape_spreads_births_along_the_emit_direction() {
    let plan = emitter_plan(
        b"
        fire flameLine
          material fireSprite
          maxparticles 200
          lifespan 1000
          birthrate 5
          startsize 1
          mindist 0
          maxdist 0
          minspeed 0
          maxspeed 0
          emitshape 1
          emitDir (100,0,0)
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);

    for _ in 0..50 {
        let point = state.emit_shape_point([5.0, 6.0, 7.0], [0.0; 3]);
        assert!((5.0..=105.0).contains(&point[0]), "{point:?}");
        assert!((point[1] - 6.0).abs() < 0.0001);
        assert!((point[2] - 7.0).abs() < 0.0001);
    }
}

#[test]
fn fire_disc_shape_stays_within_its_radius() {
    let plan = emitter_plan(
        b"
        fire flameDisc
          material fireSprite
          lifespan 1000
          birthrate 10
          startsize 1
          emitshape 2
          emitRadius 40
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);

    for _ in 0..50 {
        let point = state.emit_shape_point([0.0, 0.0, 3.0], [0.0; 3]);
        assert!(point[0] * point[0] + point[1] * point[1] <= 40.0 * 40.0 + 0.01);
        assert!((point[2] - 3.0).abs() < 0.0001);
    }
}

#[test]
fn moving_fire_is_born_along_the_way() {
    let plan = emitter_plan(
        b"
        fire flameLarge
          material fireSprite2
          maxparticles 100
          birthrate 10
          lifespan 1000
          startsize 1
          mindist 0
          maxdist 0
          minspeed 0
          maxspeed 0
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);
    state.tick(16.0, [0.0; 3]);
    state.particles.clear();

    state.tick(30.0, [30.0, 0.0, 0.0]);

    assert!(!state.particles.is_empty());
    assert!(
        state
            .particles
            .iter()
            .all(|particle| particle.spawn_anchor_xy[0] < 30.0 - 0.0001)
    );
}

#[test]
fn flames_leave_along_their_velocity_and_grow() {
    let plan = emitter_plan(
        b"
        flame throwerFlame
          material fireSprite3
          lifespan 800
          birthrate 10
          startsize 3.0
          endsize 50.0
          velocity (0.0,400.0,0.0)
          drag -50.0
          gravity 0
          turbulence 0.0
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    assert_eq!(config.drag_per_second, -0.5);
    let mut state = ParticleEmitterState::new(config);

    state.emit_fire_particles(1.0, [0.0; 3], [0.0; 3]);

    assert_eq!(state.particles.len(), 1);
    let velocity = state.particles[0].velocity_units_per_second;
    assert_eq!(velocity[0], 0.0);
    assert_eq!(velocity[2], 0.0);
    assert!((300.0..=500.0).contains(&velocity[1]), "{velocity:?}");

    // A negative drag speeds the flame up.
    state.tick_fire_records(100.0);
    assert!(state.particles[0].velocity_units_per_second[1] > velocity[1]);

    state.particles[0].age_ms = 400.0;
    let billboards = state.billboard_snapshot();
    assert!((billboards[0].size - 26.5).abs() < 0.001);
}

#[test]
fn flames_are_not_pulled_back_to_where_they_rose() {
    let plan = emitter_plan(
        b"
        flame flame
          material smokeSprite
          lifespan 1000
          birthrate 10
          velocity (0,0,0)
          gravity 0
          drag 0
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);
    state.particles.push(ParticleInstance {
        id: 1,
        age_ms: 0.0,
        lifetime_ms: 1000.0,
        size: 1.0,
        texture_frame: 0,
        position: [10.0, 0.0, 0.0],
        spawn_anchor_xy: [0.0, 0.0],
        velocity_units_per_second: [0.0; 3],
        game_color_rgba: None,
    });

    state.tick_fire_records(100.0);

    assert_eq!(state.particles[0].velocity_units_per_second, [0.0; 3]);
}

#[test]
fn full_gas_reuses_its_oldest_slot_and_takes_its_shape() {
    let plan = emitter_plan(
        b"
        gas waterdripregion
          material smokeSprite
          lifespan 1000
          birthrate 100
          startsize 1
          emitshape 2
          emitRadius 25
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let slots = config.max_particles;
    let mut state = ParticleEmitterState::new(config);

    for _ in 0..200 {
        state.tick(16.0, [0.0; 3]);
    }

    assert!(state.particles.len() <= slots);
    let newest = state.next_particle_id - 1;
    assert!(newest as usize > slots);
    assert!(state.particles.iter().any(|particle| particle.id == newest));
    assert!(state.particles.iter().all(|particle| {
        let [x, y] = particle.spawn_anchor_xy;
        x * x + y * y <= 25.0 * 25.0 + 0.01
    }));
}

#[test]
fn ring_following_its_owner_keeps_its_own_spin() {
    let plan = emitter_plan(
        b"
        ring ringOfFlames
          material fireSprite
          lifespan 10000
          startsize 50
          startheight 20
          endheight 20
          rotvel (0,45,0)
          count 1
          birthrate 1000
          numsegs 8
          flags 0x1
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);
    let owner = [100.0, 200.0, 0.0];

    state.tick_with_transform(16.0, owner, [0.0; 3]);
    let before = state.billboard_snapshot()[0].world_corners.unwrap()[0];
    for _ in 0..30 {
        state.tick_with_transform(33.0, owner, [0.0; 3]);
    }
    let after = state.billboard_snapshot()[0].world_corners.unwrap()[0];

    let moved = vector_length_squared([
        after[0] - before[0],
        after[1] - before[1],
        after[2] - before[2],
    ]);
    assert!(moved > 1.0, "{before:?} -> {after:?}");
    // Still the ring's radius from the owner's point one unit up.
    let center = [owner[0], owner[1], owner[2] + 1.0];
    let distance = vector_length_squared([
        after[0] - center[0],
        after[1] - center[1],
        after[2] - center[2],
    ])
    .sqrt();
    assert!((distance - 50.0).abs() < 0.5, "{distance}");
}

#[test]
fn beam_width_changes_only_when_the_beam_takes_a_new_shape() {
    let plan = emitter_plan(
        b"
        beam blueElecArc
          material blueLightning
          lifespan 100
          updaterate 100
          startsize 10.0
          endsize 2.0
          birthrate 1000
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);
    state.set_beam_endpoint(Some([100.0, 0.0, 0.0]));

    state.tick(10.0, [0.0; 3]);
    for _ in 0..5 {
        state.tick(10.0, [0.0; 3]);
    }

    assert_eq!(state.beam_records.len(), 1);
    assert_eq!(state.beam_records[0].width, 10.0);
    assert!(state.beam_records[0].remaining_life_fraction < 0.5);
}

#[test]
fn spurt_groups_follow_their_emitter() {
    let plan = emitter_plan(
        b"
        spurt neckBlood
          material bloodspurt
          lifespan 3000
          numgroups 1
          maxparticles 6000
          minspeed 100.0
          maxspeed 100.0
          velocity (0.0,0.0,1.0)
          gravity 0.0
          velocityvar 0.0
          emitshape 2
          emitRadius 5
          birthrate 10
          minstartsize 1.0
          maxstartsize 1.0
          mingroup 100000
          maxgroup 100000
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);

    state.tick(16.0, [0.0; 3]);
    state.tick(16.0, [0.0; 3]);
    state.particles.clear();
    state.tick(16.0, [500.0, 0.0, 0.0]);

    assert!(!state.particles.is_empty());
    for particle in &state.particles {
        // Born at the group's point by the emitter where it now is, then rising for one tick.
        assert!((particle.position[0] - 500.0).abs() <= 5.01, "{particle:?}");
        assert_eq!(particle.velocity_units_per_second, [0.0, 0.0, 100.0]);
        assert!(particle.position[2] > 0.0 && particle.position[2] <= 100.0 * 0.016 + 0.001);
    }
}

#[test]
fn full_sparks_replace_their_oldest_sparks() {
    let plan = emitter_plan(
        b"
        sparks blueSparks
          material fireSprite
          maxparticles 20
          lifespan 1000
          minbirthrate 50
          maxbirthrate 500
          startsize 0.5
          count 10
          velocity (0.0,0.0,100.0)
          velocityvar 120.0
          gravity 280.0
        end
        ",
    );
    let config = ParticleEmitterRuntimeConfig::from_plan(&plan);
    let mut state = ParticleEmitterState::new(config);

    let mut newest_seen = Vec::new();
    for _ in 0..120 {
        state.tick(16.0, [0.0; 3]);
        assert!(state.particles.len() <= 20);
        newest_seen.push(state.next_particle_id);
    }

    // Births never stop for want of room.
    let late = &newest_seen[60..];
    assert!(late.last() > late.first());
}

#[test]
fn thinner_particles_are_fewer_and_rarer() {
    let state_of = |kind: &str| {
        let text = format!(
            "{kind} thinned\n lifespan 1000\n birthrate 100\n maxparticles 10\n startsize 4\nend\n"
        );
        let plan = emitter_plan(text.as_bytes());
        ParticleEmitterState::new(ParticleEmitterRuntimeConfig::from_plan(&plan))
    };
    let mut fire = state_of("fire");
    assert_eq!((fire.slots(), fire.birth_interval_ms()), (10, 100.0));
    fire.tick(1000.0, [0.0; 3]);
    let full = fire.particles.len();
    assert!(full > 5);
    fire.set_density(0.5);
    assert_eq!((fire.slots(), fire.birth_interval_ms()), (5, 200.0));
    assert_eq!(fire.particles.len(), 5);
    // Too thin to show anything, births still keep their pace.
    fire.set_density(0.05);
    assert_eq!((fire.slots(), fire.birth_interval_ms()), (0, 1000.0));
    fire.tick(3000.0, [0.0; 3]);
    assert!(fire.is_spent());
    fire.set_density(1.0);
    fire.tick(1000.0, [0.0; 3]);
    assert!(!fire.is_spent());

    let mut rain = state_of("rain");
    rain.tick(10.0, [0.0; 3]);
    assert_eq!(rain.particles.len(), 10);
    rain.set_density(0.5);
    rain.tick(10.0, [0.0; 3]);
    assert_eq!(rain.particles.len(), 5);
    rain.tick_with_emission(401.0, [0.0; 3], false);
    assert!(rain.particles.len() < 5 && !rain.is_spent());
    rain.tick_with_emission(3000.0, [0.0; 3], false);
    assert!(rain.is_spent());
}
