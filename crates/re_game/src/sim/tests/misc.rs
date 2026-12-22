//! Tests: remaining runtime helpers.

use super::*;

#[test]
pub(crate) fn lens_flare_pulse_matches_five_second_window() {
    assert_eq!(lens_flare_pulse(4_999), None);
    assert_eq!(lens_flare_pulse(5_000), Some(0.0));
    assert!((lens_flare_pulse(5_250).unwrap() - 1.0).abs() < 0.0001);
    assert!(lens_flare_pulse(5_500).unwrap().abs() < 0.0001);
    assert_eq!(lens_flare_pulse(5_501), None);
    assert!((lens_flare_pulse(10_250).unwrap() - 1.0).abs() < 0.0001);
}

#[test]
pub(crate) fn spawned_template_metadata_seeds_kind_and_flags() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    runtime.seed_thing_template_metadata(
        30,
        re_scene::ThingTemplateMetadata {
            actor_start: None,
            thing_type: Some(THING_TYPE_ITEM),
            thing_flags: Some(THING_FLAG_SECRET as u32),
            drop_template: [0; 32],
            remains_template: [0; 32],
            actor_aura: 0,
            treasure_class: 0,
            actor_team: None,
            actor_clan: [0; 32],
            actor_walk_speed_bits: 0,
            actor_run_speed_bits: 0,
            actor_experience: 0,
            actor_head_model: [0; 32],
            script_class_name: [0; 32],
            actor_cast_name: [0; 32],
            display_name_key: [0; 32],
            item_custom_name_key: [0; 32],
            item_description_key: [0; 32],
            item_equip_slot_mask: 0,
            item_icon_size_code: Some(0),
            item_icon_name: [0; 32],
            item_category: 9,
            item_subtype: 7,
            item_flags: 0x40,
            item_charges: 3,
            item_value: 125,
            item_sell_mask: 0x24,
            armor_mesh_name: [0; 32],
            item_effects: [None; 10],
            item_effect_count: 0,
            item_use_effect_name: [0; 32],
            item_use_effect_level: 0,
            item_read_text_name: [0; 32],
            item_requirements: [None; 10],
            item_requirement_count: 0,
            weapon_attack_flags: [0, 0],
            actor_unarmed_weapon: [0; 32],
            weapon_makes_overlay: false,
            actor_weapon_tag: false,
            move_type: 3,
            collide_type: THING_COLLIDE_CYL,
            collide_radius_bits: 14.0f32.to_bits(),
            collide_height_bits: 30.0f32.to_bits(),
            proximity_radius_bits: 0,
            container_flags: 0,
            container_health_bits: 0,
            hit_sound_class: 0,
            lifetime_ms: 0,
            appearance: 0,
            gib_kind: 0,
            linear_velocity_bits: [1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()],
            rotational_velocity_bits: [4.0f32.to_bits(), 5.0f32.to_bits(), 6.0f32.to_bits()],
            projectile_flags: 0,
            projectile_damage: 0,
            projectile_damage_type: -1,
            projectile_max_distance_bits: 0,
        },
    );

    assert_eq!(runtime.thing_game_types.get(&30), Some(&THING_TYPE_ITEM));
    let thing = runtime.world_state.thing(30).expect("spawned thing");
    assert_eq!(thing.kind, crate::RuntimeThingKind::Item);
    assert_eq!(thing.flags, THING_FLAG_SECRET);
    assert_eq!(thing.move_type, 3);
    assert_eq!(thing.collide_type, THING_COLLIDE_CYL);
    assert_eq!(f32::from_bits(thing.collide_radius_bits), 14.0);
    assert_eq!(
        thing.velocity_bits.map(|bits| bits.map(f32::from_bits)),
        Some([1.0, 2.0, 3.0])
    );
    assert_eq!(
        thing.rot_velocity_bits.map(|bits| bits.map(f32::from_bits)),
        Some([4.0, 5.0, 6.0])
    );
    assert_eq!(f32::from_bits(thing.collide_height_bits), 30.0);
}

#[test]
pub(crate) fn team_compatibility_matches_special_cases() {
    assert!(actor_teams_allied(Some(10), Some(11), None));
    assert!(actor_teams_allied(Some(11), Some(10), None));
    assert!(actor_teams_allied(Some(12), Some(12), None));
    assert!(actor_teams_allied(Some(12), Some(5), Some(12)));
    assert!(!actor_teams_allied(Some(12), Some(5), None));
    assert!(!actor_teams_allied(None, Some(5), Some(12)));
    assert!(actor_teams_allied(Some(11), Some(3), Some(10)));
    assert!(actor_teams_allied(Some(11), Some(3), Some(11)));
    assert!(actor_teams_allied(Some(10), Some(3), Some(11)));
    assert!(actor_teams_allied(Some(10), Some(3), Some(10)));
    assert!(actor_teams_allied(Some(8), Some(3), None));
    assert!(actor_teams_allied(Some(4), Some(3), Some(4)));
}

#[test]
pub(crate) fn ground_surface_below_uses_shape_dependent_probe_depth() {
    fn floor_at(z: f32) -> crate::WorldCollisionMesh {
        crate::WorldCollisionMesh::from_indexed_vertices(
            &[[-20.0, -20.0, z], [20.0, -20.0, z], [0.0, 20.0, z]],
            &[0, 1, 2],
        )
    }

    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(20, crate::RuntimeThingKind::Actor);
    world.seed_thing_collision_profile(20, THING_COLLIDE_CYL, 20.0f32.to_bits(), 80.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world);

    let cylinder_floor = floor_at(-80.0);
    assert_eq!(
        runtime
            .ground_surface_below(20, [0.0, 0.0, 0.0], &cylinder_floor)
            .map(|hit| hit.z),
        Some(-80.0)
    );

    runtime
        .world_state
        .seed_thing_collision_profile(20, THING_COLLIDE_BBOX, 20.0f32.to_bits(), 0);
    runtime.thing_render_bounds.insert(
        20,
        TriggerBounds {
            min: [-4.0, -4.0, -30.0],
            max: [4.0, 4.0, 30.0],
        },
    );
    let bbox_floor = floor_at(-110.0);
    assert_eq!(
        runtime
            .ground_surface_below(20, [0.0, 0.0, 0.0], &bbox_floor)
            .map(|hit| hit.z),
        Some(-110.0)
    );

    runtime.thing_render_bounds.insert(
        20,
        TriggerBounds {
            min: [-4.0, -4.0, 10.0],
            max: [4.0, 4.0, 30.0],
        },
    );
    assert_eq!(
        runtime.ground_surface_below(20, [0.0, 0.0, 0.0], &bbox_floor),
        None
    );
}
