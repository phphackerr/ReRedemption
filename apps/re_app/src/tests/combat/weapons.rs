//! Weapon state, ammo and reloads.

use super::*;

#[test]
pub(crate) fn arrow_mesh_uses_event_eight_and_resets_only_on_weapon_change() {
    assert_eq!(arrow_mesh_hidden_for_animation_event(8), Some(false));
    assert_eq!(arrow_mesh_hidden_for_animation_event(4), None);
    assert_eq!(arrow_mesh_hidden_for_animation_event(5), None);

    let weapon30 = ModelSurfaceWeaponKey::Inventory(30);
    let weapon31 = ModelSurfaceWeaponKey::Inventory(31);
    let transient = ModelSurfaceWeaponKey::Template("wolf_claws".to_owned());
    assert!(arrow_mesh_weapon_reset_needed(None, None));
    assert!(arrow_mesh_weapon_reset_needed(None, Some(weapon30.clone())));
    assert!(!arrow_mesh_weapon_reset_needed(
        Some(Some(weapon30.clone())),
        Some(weapon30.clone())
    ));
    assert!(arrow_mesh_weapon_reset_needed(
        Some(Some(weapon30.clone())),
        Some(weapon31)
    ));
    assert!(arrow_mesh_weapon_reset_needed(
        Some(Some(weapon30.clone())),
        Some(transient)
    ));
    assert!(arrow_mesh_weapon_reset_needed(Some(Some(weapon30)), None));
}

#[test]
pub(crate) fn synthetic_player_initial_weapon_prefers_worn_starting_item_over_default() {
    let worn_weapon = re_scene::RenderSceneStartingItemPlan {
        actor_guid: PLAYER_VISUAL_THING_GUID,
        guid: None,
        template_name: "broadsword".to_owned(),
        slot_name: "equip".to_owned(),
        slot_code: 0,
        equip_slot_mask: 0,
        icon_size_code: None,
        weapon_attack_flags: [0; 2],
        thing_type: Some(5),
        item_category: 1,
        item_subtype: 0,
        item_flags: 0x0020_0000,
        charges: 0,
        item_value: 0,
        item_sell_mask: 0,
        use_effect_name: None,
        use_effect_level: 0,
        read_text_name: None,
        requirements: [None; 10],
        requirement_count: 0,
        effects: Vec::new(),
        grid_cell: None,
    };
    let mut player = re_scene::PlayerTemplateRuntimePlan {
        actor_guid: PLAYER_VISUAL_THING_GUID,
        template_name: "Christof".to_owned(),
        profile_name: None,
        profile: re_formats::PlayerProfile::default(),
        thing_type: Some(THING_TYPE_PLAYER),
        thing_flags: 0,
        actor_flags: 0,
        collide_type: 0,
        collide_radius_bits: 0,
        collide_height_bits: 0,
        health_bits: 0,
        max_health_bits: 0,
        base_stat_bits: Vec::new(),
        soak_bits: [0; 10],
        archetype: None,
        default_weapon_template: Some("Punch".to_owned()),
        starting_items: vec![worn_weapon],
        made_first: Vec::new(),
        unarmed_guid: None,
        overlay_guid: None,
        head_model_name: None,
    };

    assert_eq!(
        initial_player_weapon_template_name(&player),
        Some("broadsword")
    );
    player.starting_items.clear();
    assert_eq!(initial_player_weapon_template_name(&player), Some("Punch"));
}
