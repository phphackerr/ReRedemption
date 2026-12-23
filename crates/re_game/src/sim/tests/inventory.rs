//! Tests: inventory, equipment, belt and held items.

use super::*;

#[test]
pub(crate) fn inventory_icon_size_codes_match_grid_dimensions() {
    assert_eq!(inventory_icon_grid_size(None), (1, 1));
    assert_eq!(inventory_icon_grid_size(Some(0)), (1, 1));
    assert_eq!(inventory_icon_grid_size(Some(1)), (1, 2));
    assert_eq!(inventory_icon_grid_size(Some(2)), (1, 3));
    assert_eq!(inventory_icon_grid_size(Some(3)), (1, 4));
    assert_eq!(inventory_icon_grid_size(Some(4)), (2, 2));
    assert_eq!(inventory_icon_grid_size(Some(5)), (2, 3));
    assert_eq!(inventory_icon_grid_size(Some(6)), (2, 4));
    assert_eq!(inventory_icon_grid_size(Some(7)), (2, 1));
    assert_eq!(inventory_icon_grid_size(Some(8)), (1, 1));
}

#[test]
pub(crate) fn active_weapon_inventory_filter_accepts_only_weapon_things() {
    let mut world_state = crate::RuntimeWorldState::default();
    for guid in [10, 11] {
        world_state.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
            owner_guid: 0,
            spawned_guid: guid,
            template_name: None,
            near_distance_bits: None,
            near_flags: None,
        });
    }
    world_state.things.get_mut(&10).expect("armor").kind = crate::RuntimeThingKind::Armor;
    world_state.things.get_mut(&11).expect("weapon").kind = crate::RuntimeThingKind::Weapon;

    assert!(!runtime_thing_is_weapon_item(
        world_state.thing(10).expect("armor")
    ));
    assert!(runtime_thing_is_weapon_item(
        world_state.thing(11).expect("weapon")
    ));
}

#[test]
pub(crate) fn equipment_compatibility_blocks_two_handed_conflicts() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(22, crate::RuntimeThingKind::Actor);
    for (guid, kind, category, flags) in [
        (30, crate::RuntimeThingKind::Weapon, 1, 0x0000_8000),
        (31, crate::RuntimeThingKind::Armor, 3, 0),
        (32, crate::RuntimeThingKind::Item, 10, 0),
    ] {
        world.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
            owner_guid: 0,
            spawned_guid: guid,
            template_name: None,
            near_distance_bits: None,
            near_flags: None,
        });
        world.seed_thing_kind(guid, kind);
        world.things.get_mut(&guid).expect("item").item_category = category;
        world.item_flags.insert(guid, flags);
    }
    let mut runtime = GameRuntime::from_world_state(world);

    runtime
        .world_state
        .seed_actor_utility_item_slot(22, 32, true);
    assert!(!runtime.item_equipment_compatible(22, 30));
    runtime
        .world_state
        .seed_actor_utility_item_slot(22, 32, false);
    assert!(runtime.item_equipment_compatible(22, 30));

    runtime.world_state.seed_actor_weapon_slot(22, 30, true);
    assert!(!runtime.item_equipment_compatible(22, 31));
    assert!(!runtime.item_equipment_compatible(22, 32));

    runtime
        .world_state
        .actors
        .get_mut(&22)
        .expect("actor")
        .current_weapon_guid = None;
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorShapeShift {
            actor_guid: 22,
            template_name: Some(700),
            flags: 0,
            original_template_name: None,
        });
    assert!(!runtime.item_equipment_compatible(22, 31));
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorEndShapeShift {
            actor_guid: 22,
            old_template_name: Some(700),
            restored_template_name: None,
        });
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorOverrideWeapon {
            actor_guid: 22,
            weapon_guid: 0,
            weapon_template: Some(701),
            remove_shield: false,
            remove_hands: false,
        });
    assert!(!runtime.item_equipment_compatible(22, 30));
    assert!(runtime.item_equipment_compatible(22, 31));
}

#[test]
pub(crate) fn shape_shift_weapon_override_replaces_inventory_weapon_for_combat() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(22, crate::RuntimeThingKind::Actor);
    let mut runtime = GameRuntime::from_world_state(world);

    runtime
        .actor_shape_shift_weapon_templates
        .insert(22, Some("feral_claws".to_owned()));
    assert_eq!(
        runtime.actor_active_weapon_template_name(22).as_deref(),
        Some("feral_claws")
    );
    assert_eq!(runtime.actor_active_weapon_item(22), None);
    assert_eq!(
        runtime.model_fist_visibility_snapshot(),
        vec![(
            22,
            false,
            Some(ModelSurfaceWeaponKey::Template("feral_claws".to_owned()))
        )]
    );

    runtime.actor_shape_shift_weapon_templates.insert(22, None);
    assert_eq!(
        runtime.actor_active_weapon_template_name(22).as_deref(),
        Some("punch")
    );
    assert_eq!(runtime.actor_active_weapon_item(22), None);
    assert_eq!(
        runtime.model_fist_visibility_snapshot(),
        vec![(22, false, None)]
    );
}

#[test]
pub(crate) fn armor_wear_routes_visible_and_secondary_to_render_channels() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(22, crate::RuntimeThingKind::Actor);
    for (guid, item_type) in [(30, 3), (80, 8)] {
        world.seed_starting_inventory_item(
            22,
            guid,
            None,
            crate::RuntimeThingKind::Armor,
            0,
            0x200,
            item_type,
            0,
            0,
            &[],
        );
    }
    let mut runtime = GameRuntime::from_world_state(world);

    let secondary = runtime.set_item_worn_state(30, 22, true);
    assert_eq!(
        secondary.render_updates,
        vec![ScriptRenderUpdate::ActorShieldVariantSet { actor_guid: 22 }]
    );
    assert_eq!(
        runtime
            .world_state
            .actor(22)
            .and_then(|actor| actor.secondary_armor_guid),
        Some(30)
    );

    let visible = runtime.set_item_worn_state(80, 22, true);
    assert_eq!(
        visible.render_updates,
        vec![ScriptRenderUpdate::ActorArmorVariantSet {
            actor_guid: 22,
            armor_name: [0u8; 32],
        }]
    );
    assert_eq!(
        runtime
            .world_state
            .actor(22)
            .and_then(|actor| actor.visible_armor_guid),
        Some(80)
    );

    let removed = runtime.set_item_worn_state(80, 22, false);
    assert_eq!(
        removed.render_updates,
        vec![ScriptRenderUpdate::ActorArmorVariantSet {
            actor_guid: 22,
            armor_name: [0u8; 32],
        }]
    );
    assert_eq!(
        runtime
            .world_state
            .actor(22)
            .and_then(|actor| actor.visible_armor_guid),
        None
    );

    let secondary_removed = runtime.set_item_worn_state(30, 22, false);
    assert_eq!(
        secondary_removed.render_updates,
        vec![ScriptRenderUpdate::ActorShieldVariantSet { actor_guid: 22 }]
    );
    assert_eq!(
        runtime
            .world_state
            .actor(22)
            .and_then(|actor| actor.secondary_armor_guid),
        None
    );
}

#[test]
pub(crate) fn weapon_wear_and_unwear_emit_actor_weapon_variant_update() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(22, crate::RuntimeThingKind::Actor);
    world.seed_starting_inventory_item(
        22,
        30,
        None,
        crate::RuntimeThingKind::Weapon,
        0,
        0x200,
        1,
        0,
        0,
        &[],
    );
    let mut runtime = GameRuntime::from_world_state(world);

    let worn = runtime.set_item_worn_state(30, 22, true);
    assert!(
        worn.render_updates
            .contains(&ScriptRenderUpdate::ActorWeaponVariantSet { actor_guid: 22 })
    );
    assert_eq!(
        runtime
            .world_state
            .actor(22)
            .and_then(|actor| actor.current_weapon_guid),
        Some(30)
    );

    let unworn = runtime.set_item_worn_state(30, 22, false);
    assert!(
        unworn
            .render_updates
            .contains(&ScriptRenderUpdate::ActorWeaponVariantSet { actor_guid: 22 })
    );
    assert_eq!(
        runtime
            .world_state
            .actor(22)
            .and_then(|actor| actor.current_weapon_guid),
        None
    );
}

#[test]
pub(crate) fn any_other_party_member_can_be_chosen() {
    let mut world_state = crate::RuntimeWorldState::default();
    for player_guid in [5, 6] {
        world_state.seed_actor_health_profile_bits(
            player_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid });
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 6), [120.0, 40.0, 8.0]);

    let switched = runtime
        .switch_status_bar_player(6)
        .expect("party hotspot switch");
    assert_eq!(runtime.current_player_guid(), 6);
    assert_eq!(switched.0, [120.0, 40.0, 8.0]);

    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorHoldItem {
            actor_guid: 6,
            item_guid: 30,
        });
    // What a member holds in the hand stays with that member.
    runtime.render_positions.insert((0, 5), [0.0; 3]);
    assert!(runtime.switch_status_bar_player(5).is_some());
    assert_eq!(runtime.current_player_guid(), 5);
    assert_eq!(
        runtime.world_state.actor(6).unwrap().held_item_guid,
        Some(30)
    );
    assert!(runtime.switch_status_bar_player(99).is_none());
}

#[test]
pub(crate) fn status_hotspot_transfers_held_item_at_distance_boundary() {
    let mut world_state = crate::RuntimeWorldState::default();
    for player_guid in [5, 6] {
        world_state.seed_actor_health_profile_bits(
            player_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid });
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorHoldItem {
        actor_guid: 5,
        item_guid: 30,
    });
    let mut runtime = GameRuntime::from_world_state(world_state);
    runtime.render_positions.insert((0, 5), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 6), [400.0, 0.0, 0.0]);

    assert_eq!(runtime.transfer_status_bar_held_item(6), Some(30));
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.held_item_guid),
        None
    );
    assert_eq!(
        runtime
            .world_state
            .actor(6)
            .and_then(|actor| actor.held_item_guid),
        Some(30)
    );

    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorHoldItem {
            actor_guid: 6,
            item_guid: 0,
        });
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ActorHoldItem {
            actor_guid: 5,
            item_guid: 30,
        });
    runtime.render_positions.insert((0, 6), [400.01, 0.0, 0.0]);
    assert_eq!(runtime.transfer_status_bar_held_item(6), None);
    assert_eq!(
        runtime
            .world_state
            .actor(5)
            .and_then(|actor| actor.held_item_guid),
        Some(30)
    );
    assert_eq!(
        runtime
            .world_state
            .actor(6)
            .and_then(|actor| actor.held_item_guid),
        None
    );
}

#[test]
pub(crate) fn healing_item_selection_matches_belt_filter_weight_and_time_modulo() {
    let mut world = crate::RuntimeWorldState::default();

    let seed = |world: &mut crate::RuntimeWorldState,
                item_guid: i32,
                slot_code: u32,
                flags: i32,
                effect_name: &str| {
        world.seed_starting_inventory_item(
            22,
            item_guid,
            None,
            crate::RuntimeThingKind::Item,
            flags,
            slot_code,
            10,
            0,
            1,
            &[crate::RuntimeItemTemplateEffectState {
                name: effect_name.to_owned(),
                level: -1,
                value_bits: 10.0f32.to_bits(),
                duration_ms: 0,
            }],
        );
    };

    seed(&mut world, 101, 0x400, 0, "heal_main");
    seed(&mut world, 102, 0x200, 0, "heal_belt_a");
    seed(&mut world, 103, 0x200, 0, "heal_belt_b");
    seed(&mut world, 104, 0x200, 0x0001_0000, "heal_ignored");

    // Inventory linking inserts at the head, so after skipping the
    // ignored item and main inventory the weighted order is 103x5, 102x5.
    let resolve = |name: &str| match name {
        "heal_main" | "heal_belt_a" => Some((9, 0)),
        "heal_belt_b" | "heal_ignored" => Some((10, 0)),
        _ => None,
    };
    assert_eq!(
        healing_item_selection(&world, 22, true, true, 0, resolve),
        Some(103)
    );
    assert_eq!(
        healing_item_selection(&world, 22, true, true, 4, resolve),
        Some(103)
    );
    assert_eq!(
        healing_item_selection(&world, 22, true, true, 5, resolve),
        Some(102)
    );
    assert_eq!(
        healing_item_selection(&world, 22, true, true, 9, resolve),
        Some(102)
    );
    assert_eq!(
        healing_item_selection(&world, 22, true, true, 10, resolve),
        Some(103)
    );

    // Without the player-only belt restriction, the main healing item is
    // also eligible and belt candidates retain their x5 weighting.
    assert_eq!(
        healing_item_selection(&world, 22, true, false, 10, resolve),
        Some(101)
    );
}

#[test]
pub(crate) fn blood_item_selection_matches_resource_subtype_and_belt_weighting() {
    let mut world = crate::RuntimeWorldState::default();

    let seed = |world: &mut crate::RuntimeWorldState, item_guid: i32, effect_name: &str| {
        world.seed_starting_inventory_item(
            22,
            item_guid,
            None,
            crate::RuntimeThingKind::Item,
            0,
            0x200,
            10,
            0,
            1,
            &[crate::RuntimeItemTemplateEffectState {
                name: effect_name.to_owned(),
                level: -1,
                value_bits: 10.0f32.to_bits(),
                duration_ms: 0,
            }],
        );
    };

    seed(&mut world, 201, "blood_type1");
    seed(&mut world, 202, "blood_type2");
    seed(&mut world, 203, "mana_type1");
    seed(&mut world, 204, "wrong_type");

    let resolve = |name: &str| match name {
        "blood_type1" => Some((1, 6)),
        "blood_type2" => Some((2, 6)),
        "mana_type1" => Some((1, 0x11)),
        "wrong_type" => Some((9, 0)),
        _ => None,
    };

    assert_eq!(
        blood_item_selection(&world, 22, true, false, 0, 0, resolve),
        Some(202)
    );
    assert_eq!(
        blood_item_selection(&world, 22, true, false, 2, 0, resolve),
        Some(203)
    );
}

#[test]
pub(crate) fn world_item_pickup_into_hand_holds_it_and_hides_it() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 30,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world_state.things.get_mut(&30).expect("spawned item").kind = crate::RuntimeThingKind::Item;

    let mut runtime = GameRuntime::from_world_state(world_state);
    let effects = runtime.pickup_world_item_into_hand(30, 5);

    let actor = runtime.world_state.actor(5).expect("picker");
    assert_eq!(actor.held_item_guid, Some(30));
    assert!(actor.inventory.is_empty());
    let item = runtime.world_state.thing(30).expect("held item");
    assert!(!item.in_world);
    assert_ne!(item.render_flags & THING_RENDERFLAG_DONTRENDER, 0);
    assert!(
        effects
            .render_updates
            .contains(&ScriptRenderUpdate::DynamicModelSetHidden {
                thing_guid: 30,
                hidden: true,
            })
    );
    // A full hand takes nothing more.
    runtime
        .world_state
        .apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
            owner_guid: 0,
            spawned_guid: 31,
            template_name: None,
            near_distance_bits: None,
            near_flags: None,
        });
    runtime
        .world_state
        .things
        .get_mut(&31)
        .expect("second item")
        .kind = crate::RuntimeThingKind::Item;
    let _ = runtime.pickup_world_item_into_hand(31, 5);
    assert_eq!(
        runtime.world_state.actor(5).expect("picker").held_item_guid,
        Some(30)
    );
    assert!(runtime.world_state.thing(31).expect("second item").in_world);
}

#[test]
pub(crate) fn world_item_pickup_detaches_only_after_pickup_gate_accepts() {
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 30,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world_state.things.get_mut(&30).expect("spawned item").kind = crate::RuntimeThingKind::Item;
    assert!(world_state.thing(30).expect("world item").in_world);

    let mut runtime = GameRuntime::from_world_state(world_state);
    let effects = runtime.pickup_world_item(30, 5);

    let item = runtime.world_state.thing(30).expect("picked item");
    assert!(!item.in_world);
    assert!(!item.removed);
    assert_ne!(item.render_flags & THING_RENDERFLAG_DONTRENDER, 0);
    assert_eq!(
        runtime.world_state.actor(5).expect("picker").inventory,
        vec![30]
    );
    assert_eq!(effects.new_world_commands, 2);
    assert_eq!(
        effects.sequence_events,
        vec![ScriptSequenceEvent::ThingFoley {
            thing_guid: 30,
            mode: 0x13,
        }]
    );
}

#[test]
pub(crate) fn held_inventory_world_drop_clamps_to_fifty_units_and_restores_world_item() {
    let collision = crate::WorldCollisionMesh::from_indexed_vertices(
        &[
            [-200.0, -200.0, 0.0],
            [200.0, -200.0, 0.0],
            [200.0, 200.0, 0.0],
            [-200.0, 200.0, 0.0],
        ],
        &[0, 1, 2, 0, 2, 3],
    );
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_thing_kind(5, crate::RuntimeThingKind::Player);
    world_state.seed_actor_health_profile_bits(5, 100.0f32.to_bits(), 100.0f32.to_bits());
    world_state.apply_command(&crate::RuntimeWorldCommand::ThingSetPosition {
        thing_guid: 5,
        position_array: None,
        position_bits: Some([0.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()]),
    });
    world_state.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 30,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world_state.things.get_mut(&30).expect("spawned item").kind = crate::RuntimeThingKind::Item;
    world_state.seed_thing_render_flags(30, THING_RENDERFLAG_DONTRENDER);
    world_state.apply_command(&crate::RuntimeWorldCommand::ThingSetOrientation {
        thing_guid: 30,
        orientation_array: None,
        orientation_bits: Some([10.0f32.to_bits(), 20.0f32.to_bits(), 30.0f32.to_bits()]),
    });
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorHoldItem {
        actor_guid: 5,
        item_guid: 30,
    });

    let mut runtime = GameRuntime::from_world_state(world_state);
    let effects = runtime.drop_current_player_held_inventory_item(
        [100.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        &collision,
    );

    let actor = runtime.world_state.actor(5).expect("player");
    assert_eq!(actor.held_item_guid, None);
    let item = runtime.world_state.thing(30).expect("dropped item");
    assert!(item.in_world);
    assert_eq!(item.render_flags & THING_RENDERFLAG_DONTRENDER, 0);
    assert_eq!(runtime.thing_position(30), Some([50.0, 0.0, 0.0]));
    assert_eq!(runtime.thing_orientation(30), Some([0.0, 0.0, 0.0]));
    assert_eq!(effects.new_world_commands, 5);
    assert!(
        effects
            .render_updates
            .contains(&ScriptRenderUpdate::DynamicModelSetHidden {
                thing_guid: 30,
                hidden: false,
            })
    );
    assert!(
        effects
            .render_updates
            .contains(&ScriptRenderUpdate::DynamicModelSetPosition {
                thing_guid: 30,
                to: [50.0, 0.0, 0.0],
            })
    );
    assert!(
        effects
            .render_updates
            .contains(&ScriptRenderUpdate::DynamicModelSetOrientation {
                thing_guid: 30,
                to: [0.0, 0.0, 0.0],
            })
    );
}

#[test]
pub(crate) fn held_inventory_world_drop_measures_reach_from_where_the_player_stands() {
    let collision = crate::WorldCollisionMesh::from_indexed_vertices(
        &[
            [-200.0, -200.0, 0.0],
            [200.0, -200.0, 0.0],
            [200.0, 200.0, 0.0],
            [-200.0, 200.0, 0.0],
        ],
        &[0, 1, 2, 0, 2, 3],
    );
    let mut world_state = crate::RuntimeWorldState::default();
    world_state.seed_thing_kind(5, crate::RuntimeThingKind::Player);
    // The runtime still has the player where they started.
    world_state.apply_command(&crate::RuntimeWorldCommand::ThingSetPosition {
        thing_guid: 5,
        position_array: None,
        position_bits: Some([0.0f32.to_bits(), 0.0f32.to_bits(), 0.0f32.to_bits()]),
    });
    world_state.apply_command(&crate::RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 30,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world_state.things.get_mut(&30).expect("spawned item").kind = crate::RuntimeThingKind::Item;
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorHoldItem {
        actor_guid: 5,
        item_guid: 30,
    });

    let mut runtime = GameRuntime::from_world_state(world_state);
    // The player has walked to x=150 and drops the item a little further on.
    let _ = runtime.drop_current_player_held_inventory_item(
        [170.0, 0.0, 0.0],
        [150.0, 0.0, 0.0],
        &collision,
    );

    assert_eq!(runtime.thing_position(30), Some([170.0, 0.0, 0.0]));
    // Clicking it picks it up again.
    assert!(matches!(
        runtime.click_target_for_thing(30, [150.0, 0.0, 0.0]),
        Some(ClickTarget::Item(target)) if target.item_guid == 30 && target.position == [170.0, 0.0, 0.0]
    ));
    let effects = runtime.pickup_world_item(30, 5);
    assert!(
        runtime
            .world_state
            .actor(5)
            .is_some_and(|actor| actor.inventory.contains(&30))
    );
    assert!(
        effects
            .render_updates
            .contains(&ScriptRenderUpdate::DynamicModelSetHidden {
                thing_guid: 30,
                hidden: true,
            })
    );
}

#[test]
pub(crate) fn status_head_target_requires_head_bit_and_preserves_held_carrier_priority() {
    assert!(status_bar_selected_head_target_allowed(
        None,
        Some(DISCIPLINE_TARGET_FRIENDLY | DISCIPLINE_TARGET_HEAD),
    ));
    assert!(!status_bar_selected_head_target_allowed(
        None,
        Some(DISCIPLINE_TARGET_FRIENDLY),
    ));
    assert!(!status_bar_selected_head_target_allowed(None, None));
    assert!(!status_bar_selected_head_target_allowed(
        Some(ITEM_CATEGORY_DISCIPLINE_CARRIER),
        Some(DISCIPLINE_TARGET_FRIENDLY | DISCIPLINE_TARGET_HEAD),
    ));
}

#[test]
pub(crate) fn actor_set_no_item_armor_becomes_ordered_model_variant_update() {
    let mut runtime = GameRuntime::from_world_state(crate::RuntimeWorldState::default());
    assert_eq!(
        runtime.render_update_for_world_command(
            5,
            &crate::RuntimeWorldCommand::ActorSetNoItemArmor {
                actor_guid: 22,
                armor_template: Some(91),
            },
        ),
        Some(ScriptRenderUpdate::ActorNoItemArmorSet {
            source_session_index: 5,
            actor_guid: 22,
            armor_name: Some(91),
        })
    );
}

#[test]
pub(crate) fn idle_guard_wanted_search_drops_expired_marker() {
    let mut world_state = crate::RuntimeWorldState::default();
    for actor_guid in [5, 20, 30] {
        world_state.seed_actor_health_profile_bits(
            actor_guid,
            100.0f32.to_bits(),
            100.0f32.to_bits(),
        );
    }
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid: 5 });
    let mut runtime = GameRuntime::from_world_state(world_state);
    let mut guard_profile = test_actor_ai_profile();
    guard_profile.team = Some(2);
    guard_profile.search_style = 1;
    runtime.actor_ai_profiles.insert(20, guard_profile);
    let mut offender_profile = test_actor_ai_profile();
    offender_profile.team = Some(3);
    offender_profile.initial_mode_raw = AI_MODE_RAW_DONOTHING;
    runtime.actor_ai_profiles.insert(30, offender_profile);
    runtime.render_positions.insert((0, 20), [0.0, 0.0, 0.0]);
    runtime.render_positions.insert((0, 30), [80.0, 0.0, 0.0]);
    let now = Instant::now();
    runtime
        .actor_wanted_until
        .insert(30, now - Duration::from_millis(1));

    let (reports, effects) = runtime.acquire_idle_enemy_targets(
        5,
        [200.0, 0.0, 0.0],
        None,
        &BTreeSet::new(),
        &BTreeSet::new(),
        now,
    );

    assert!(reports.is_empty());
    assert_eq!(effects.new_world_commands, 0);
    assert!(!runtime.actor_wanted_until.contains_key(&30));
}

#[test]
pub(crate) fn weapon_attack_charge_consumption_matches_item_decrement() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(6, crate::RuntimeThingKind::Actor);
    world.seed_starting_inventory_item(
        6,
        200,
        None,
        crate::RuntimeThingKind::Weapon,
        ITEM_FLAG_BEINGWORN,
        0x400,
        0,
        0,
        2,
        &[],
    );
    let mut runtime = GameRuntime::from_world_state(world);
    runtime
        .actor_weapon_templates
        .insert(6, "chargegun".to_owned());

    assert_eq!(runtime.consume_active_weapon_item_charge(6, 1), Some(1));
    assert_eq!(
        runtime.world_state.thing(200).expect("weapon").item_charges,
        1
    );
    assert_eq!(runtime.consume_active_weapon_item_charge(6, 1), Some(0));
    assert_eq!(
        runtime.world_state.thing(200).expect("weapon").item_charges,
        0
    );
    assert_eq!(
        runtime
            .world_state
            .item_flags
            .get(&200)
            .copied()
            .unwrap_or(0)
            & 0x0010_0000,
        0x0010_0000
    );
}

#[test]
pub(crate) fn item_use_category_twelve_consumes_and_exhausts_or_destroys_charges() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(6, crate::RuntimeThingKind::Actor);
    world.seed_starting_inventory_item(
        6,
        200,
        None,
        crate::RuntimeThingKind::Item,
        0,
        0x200,
        12,
        0,
        2,
        &[],
    );
    world.seed_starting_inventory_item(
        6,
        201,
        None,
        crate::RuntimeThingKind::Item,
        0x1,
        0x200,
        12,
        0,
        1,
        &[],
    );
    let mut runtime = GameRuntime::from_world_state(world);

    let (first_result, first_use) = runtime.use_item_with_result(200, 6);
    assert!(!first_result);
    assert_eq!(
        first_use.sequence_events,
        vec![ScriptSequenceEvent::ItemFoley {
            item_guid: 200,
            actor_guid: 6,
            mode: 0x16
        }]
    );
    assert_eq!(
        runtime.world_state.thing(200).expect("item").item_charges,
        1
    );
    assert_eq!(
        runtime
            .world_state
            .item_flags
            .get(&200)
            .copied()
            .unwrap_or(0)
            & 0x0010_0000,
        0
    );
    let (second_result, second_use) = runtime.use_item_with_result(200, 6);
    assert!(!second_result);
    assert_eq!(
        second_use.sequence_events,
        vec![ScriptSequenceEvent::ItemFoley {
            item_guid: 200,
            actor_guid: 6,
            mode: 0x16
        }]
    );
    assert_eq!(
        runtime.world_state.thing(200).expect("item").item_charges,
        0
    );
    assert_eq!(
        runtime
            .world_state
            .item_flags
            .get(&200)
            .copied()
            .unwrap_or(0)
            & 0x0010_0000,
        0x0010_0000
    );
    let (rejected_result, rejected_use) = runtime.use_item_with_result(200, 6);
    assert!(!rejected_result);
    assert!(rejected_use.sequence_events.is_empty());

    let (destroyed_result, destroyed_use) = runtime.use_item_with_result(201, 6);
    assert!(destroyed_result);
    assert_eq!(
        destroyed_use.sequence_events,
        vec![ScriptSequenceEvent::ItemFoley {
            item_guid: 201,
            actor_guid: 6,
            mode: 0x16
        }]
    );
    let destroyed = runtime
        .world_state
        .thing(201)
        .expect("destroyed item tombstone");
    assert!(destroyed.removed);
    assert!(!destroyed.in_world);
    assert!(runtime.world_state.removed_thing_guids.contains(&201));
    assert!(
        runtime
            .world_state
            .actor(6)
            .is_some_and(|actor| !actor.inventory.contains(&201))
    );
}

#[test]
pub(crate) fn pickup_callback_dispatch_prefers_explicit_scene_owner() {
    assert_eq!(script_dispatch_session_indices(Some(1), 3), vec![1]);
    assert_eq!(script_dispatch_session_indices(None, 3), vec![0, 1, 2]);
    assert_eq!(script_dispatch_session_indices(Some(4), 3), vec![0, 1, 2]);
}

#[test]
pub(crate) fn an_item_in_hand_goes_along_to_the_next_scene_in_hand() {
    let with_torch = |persistent: &PersistentRpgState| {
        let mut runtime = scene_that_sets_player_models(persistent, &[]);
        let host = runtime.sessions[0].session.script_runtime.host_mut();
        let item = crate::RuntimeThingKind::Item;
        // Made as whatever is carried into a scene is.
        let name = host.seed_starting_inventory_item(
            7,
            50,
            "torch",
            item,
            0,
            0x400,
            0,
            Some(0),
            [0; 2],
            0,
            0,
            0,
        );
        let world = &mut runtime.world_state;
        world.seed_starting_inventory_item(7, 50, name, item, 0, 0x400, 0, 0, 0, &[]);
        runtime
    };
    let mut runtime = with_torch(&PersistentRpgState::default());
    assert!(runtime.begin_current_player_inventory_drag(50).0);
    let mut persistent = PersistentRpgState::default();
    persistent.capture_from_runtime(&runtime);
    assert_eq!(persistent.held_items, BTreeMap::from([(7, 50)]));

    let mut runtime = with_torch(&persistent);
    runtime.restore_held_items(&persistent.held_items);
    let actor = runtime.world_state.actor(7).unwrap();
    assert_eq!(actor.held_item_guid, Some(50));
    assert!(actor.inventory.is_empty());
    let host = runtime.sessions[0].session.script_runtime.host();
    assert_eq!(host.actor_held_inventory_item(7), 50);
    assert_eq!(host.item_inventory_placement(50), None);
}

#[test]
pub(crate) fn an_item_is_first_placed_where_it_is_first_put_down() {
    let collision = crate::WorldCollisionMesh::from_indexed_vertices(
        &[
            [-200.0, -200.0, 0.0],
            [200.0, -200.0, 0.0],
            [200.0, 200.0, 0.0],
            [-200.0, 200.0, 0.0],
        ],
        &[0, 1, 2, 0, 2, 3],
    );
    let mut runtime = scene_that_sets_player_models(&PersistentRpgState::default(), &[]);
    runtime
        .world_state
        .seed_thing_kind(50, crate::RuntimeThingKind::Item);
    let put_down = |runtime: &mut GameRuntime, x: f32| {
        runtime.hold_item_from_inventory(7, 50, &mut ScriptEffects::default());
        let at = [x, 30.0, 0.0];
        runtime.drop_current_player_held_inventory_item(at, at, &collision);
        assert_eq!(runtime.thing_position(50), Some(at));
    };
    put_down(&mut runtime, 40.0);
    put_down(&mut runtime, 80.0);
    assert_eq!(runtime.first_places[&50][9..], [40.0, 30.0, 0.0]);
}
