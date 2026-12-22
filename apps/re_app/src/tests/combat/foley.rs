//! Combat foley and voice reactions.

use super::*;

#[test]
pub(crate) fn material_foley_sound_classes_match_enum() {
    assert_eq!(material_foley_id_from_sound(Some("carpet")), 0);
    assert_eq!(material_foley_id_from_sound(Some("wet")), 3);
    assert_eq!(material_foley_id_from_sound(Some("wood")), 7);
    assert_eq!(material_foley_id_from_sound(Some("creaky")), 8);
    assert_eq!(material_foley_id_from_sound(Some("silent")), 9);
    assert_eq!(material_foley_id_from_sound(None), 5);
    assert_eq!(material_foley_id_from_sound(Some("unknown")), 5);
}

#[test]
pub(crate) fn weapon_foley_modes_match_binary_table() {
    // Foley mode table order.
    assert_eq!(WEAPON_OUT_OF_AMMO_FOLEY_MODE, "outofammo");
    assert_eq!(ITEM_USE_FOLEY_MODE, "use");
    assert_eq!(INVENTORY_FULL_FOLEY_MODE, "vox_inventoryfull");
    assert_eq!(CANNOT_AFFORD_FOLEY_MODE, "vox_cannotafford");
    assert_eq!(thing_foley_mode_name(0x12), Some("drop"));
    assert_eq!(thing_foley_mode_name(0x13), Some("pickup"));
    assert_eq!(thing_foley_mode_name(0x14), Some("wear"));
    assert_eq!(thing_foley_mode_name(0x15), Some("remove"));
    assert_eq!(thing_foley_mode_name(0x16), Some("use"));
    assert_eq!(thing_foley_mode_name(0x17), None);
    assert_eq!(ui_foley_mode_name(7), Some("afterpurchaseda"));
    assert_eq!(ui_foley_mode_name(8), Some("afterpurchasemd"));
    assert_eq!(ui_foley_mode_name(9), Some("aftersellda"));
    assert_eq!(ui_foley_mode_name(10), Some("aftersellmd"));
    assert_eq!(ui_foley_mode_name(11), Some("cantbuy"));
    assert_eq!(ui_foley_mode_name(12), None);
    assert_eq!(party_command_foley_mode_name(0x84), Some("vox_regroup"));
    assert_eq!(party_command_foley_mode_name(0x85), Some("vox_startfollow"));
    assert_eq!(party_command_foley_mode_name(0x86), Some("vox_stopfollow"));
    assert_eq!(party_command_foley_mode_name(0x88), Some("vox_attackmode"));
    assert_eq!(party_command_foley_mode_name(0x89), Some("vox_neutral"));
    assert_eq!(party_command_foley_mode_name(0x8A), Some("vox_defendmode"));
    assert_eq!(party_command_foley_mode_name(0x8B), None);
    assert_eq!(
        buy_sell_insufficient_gold_ui_foley_mode(0),
        "afterpurchaseda"
    );
    assert_eq!(
        buy_sell_insufficient_gold_ui_foley_mode(1),
        "afterpurchasemd"
    );
    assert_eq!(buy_sell_success_ui_foley_mode(0), "aftersellda");
    assert_eq!(buy_sell_success_ui_foley_mode(1), "aftersellmd");
}

#[test]
pub(crate) fn foley_entry_parser_matches_defaults_and_flags() {
    let defaults = foley_entry_from_tokens("hit.wav", std::iter::empty::<&str>());
    assert_eq!(defaults.sound_name, "hit.wav");
    assert_eq!(defaults.volume, 0.75);
    assert_eq!(defaults.frequency_multiplier, 1.0);
    assert_eq!(defaults.min_distance, 200.0);
    assert_eq!(defaults.max_distance, 1000.0);
    assert_eq!(defaults.flags, 0x02);

    let overridden = foley_entry_from_tokens(
        "hit.wav",
        [
            "2.0",
            "1.25",
            "64",
            "512",
            "local",
            "looping",
            "hipriority",
            "linktothing",
            "true3d",
            "voice",
        ],
    );
    assert_eq!(overridden.volume, 1.0);
    assert_eq!(overridden.frequency_multiplier, 1.25);
    assert_eq!(overridden.min_distance, 64.0);
    assert_eq!(overridden.max_distance, 512.0);
    // local clears linkto*, then linktothing clears local again.
    assert_eq!(overridden.flags, 0x04 | 0x08 | 0x01 | 0x20 | 0x100);
}

#[test]
pub(crate) fn moving_foley_tracks_mover_handle_lifecycle() {
    let mut shell = WindowShell::default();
    shell.sync_moving_foley(77, MOTION_WALK);
    assert!(shell.moving_foley_things.contains(&77));
    shell.sync_moving_foley(77, MOTION_RUN);
    assert_eq!(shell.moving_foley_things.len(), 1);
    shell.sync_moving_foley(77, MOTION_STAND);
    assert!(!shell.moving_foley_things.contains(&77));

    shell.sync_moving_foley(88, MOTION_LIMP);
    assert!(shell.moving_foley_things.contains(&88));
    shell.clear_moving_foley();
    assert!(shell.moving_foley_things.is_empty());
}

#[test]
pub(crate) fn a_surface_sounds_as_its_own_material() {
    let mut player = test_player_state();
    // The first triangle has no area, and the mesh leaves it out.
    let square = |x: f32| [[x, 0.0, 0.0], [x + 10.0, 0.0, 0.0], [x, 10.0, 0.0]];
    let vertices = [square(0.0), square(20.0), square(40.0)].concat();
    player.collision = re_game::WorldCollisionMesh::from_indexed_vertices(
        &vertices,
        &[0, 0, 1, 0, 1, 2, 3, 4, 5, 6, 7, 8],
    );
    player.collision_triangle_foley_ids = vec![Some(5), Some(1), Some(4), None];
    let sound = |x: f32| {
        let hit = player.collision.walk_floor_near(x, 2.0, 0.0, 1.0, 1.0);
        player.surface_foley_id(hit.unwrap().triangle_index)
    };
    assert_eq!([sound(2.0), sound(22.0), sound(42.0)], [1, 4, 7]);
}

#[test]
pub(crate) fn foley_surface_rng_requires_multiple_variants_of_same_mode() {
    let one = "walk_wood Sounds\\one.wav\nwalk_stone Sounds\\stone.wav\n";
    assert!(!foley_mode_has_multiple_variants(one, "walk_wood"));

    let two = "; comment\nwalk_wood Sounds\\one.wav\nWALK_WOOD Sounds\\two.wav 1 2 3\n";
    assert!(foley_mode_has_multiple_variants(two, "walk_wood"));

    let malformed = "walk_wood\nwalk_wood Sounds\\one.wav\n";
    assert!(!foley_mode_has_multiple_variants(malformed, "walk_wood"));

    // Mode slot 1 is "activate"; container destruction dispatches exactly
    // this slot before projectile hit Foley.
    let activate = "activate Sounds\\break1.wav\nactivate Sounds\\break2.wav\n";
    assert_eq!(CONTAINER_OPEN_FOLEY_MODE, "activate");
    assert_eq!(thing_foley_mode_name(1), Some(CONTAINER_OPEN_FOLEY_MODE));
    assert!(foley_mode_has_multiple_variants(
        activate,
        CONTAINER_OPEN_FOLEY_MODE,
    ));
}

#[test]
pub(crate) fn a_wound_sounds_by_its_damage_type() {
    let names = |damage_type, killed| hurt_foley_mode_names(damage_type, killed);
    assert_eq!(
        names(0, false),
        Some(["damage".to_owned(), "vox_damage".to_owned()])
    );
    assert_eq!(
        names(9, false),
        Some(["damage_disease".to_owned(), "vox_damage_disease".to_owned()])
    );
    assert_eq!(
        names(1, true),
        Some(["vox_death_lethal".to_owned(), "death_lethal".to_owned()])
    );
    assert_eq!(names(10, false), None);
}

#[test]
fn everyone_dies_as_fits_the_wound() {
    for (staked, damage, damage_type, motion_mode) in [
        (true, 50.0, 5, MOTION_DEATHSTAKED),
        (false, 20.0, 5, MOTION_DEATHQUICK),
        (false, 19.0, 5, MOTION_DEATHSUNLIGHT),
        (false, 10.0, 6, MOTION_DEATHSUNLIGHT),
        (false, 10.0, 1, MOTION_DEATHSLOW),
    ] {
        assert_eq!(death_motion(staked, damage, damage_type), motion_mode);
    }
}
