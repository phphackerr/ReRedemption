use super::*;

#[test]
fn model_lod_presets_match_endpoints() {
    let low = model_lod_preset(0).expect("preset 0");
    assert_eq!(low.scale.to_bits(), 0x3d23_d70a);
    assert_eq!(low.min_distance, 100.0);
    assert_eq!(low.min, 0.0);
    assert_eq!(low.max, 0.5);

    let full = model_lod_preset(9).expect("preset 9");
    assert_eq!(full.scale.to_bits(), 0x3a83_126f);
    assert_eq!(full.min_distance, 1000.0);
    assert_eq!(full.min, 1.0);
    assert_eq!(full.max, 1.0);
    assert!(model_lod_preset(10).is_none());
}

#[test]
fn glow_material_synthesizes_base_and_glow_passes() {
    let material =
        parse_nam("texture CFrosette2_NY.tga\nglow CFrosette2_glow_NY.tga\nglowramp 4\n").unwrap();

    let passes = material_pass_sources(&material);
    assert_eq!(passes.len(), 2);
    assert_eq!(passes[0].texture_name, "CFrosette2_NY.tga");
    assert_eq!(passes[0].blend_mode, None);
    assert_eq!(passes[1].texture_name, "CFrosette2_glow_NY.tga");
    assert_eq!(passes[1].blend_mode.as_deref(), Some("glow"));
    assert_eq!(material.glow_ramp, 4);
}

#[test]
fn implied_model_material_texture_keeps_stakegun_alias() {
    assert_eq!(
        implied_model_material_texture_name("stake_stake"),
        "stake.tga"
    );
    assert_eq!(
        implied_model_material_texture_name("stakeGun1"),
        "stakeGun1.tga"
    );
}

#[test]
fn material_binding_merges_sources() {
    let mut materials = BTreeMap::new();
    append_material_binding(&mut materials, "Stone", true, false, false);
    append_material_binding(&mut materials, "stone", false, true, true);

    let binding = materials.get("stone").expect("merged material");
    assert_eq!(binding.material_name, "Stone");
    assert!(binding.from_model);
    assert!(binding.from_embedded_static);
    assert!(binding.from_level);
}

#[test]
fn starting_item_effects_begin_with_the_last_the_template_lists() {
    let modifiers = vec![
        not_modifier_string(0xa6, "healBlood"),
        not_modifier_u32(0xa7, 3),
        not_modifier_u32(0xa8, 4),
        not_modifier_u32(0xa9, 5),
        not_modifier_string(0xaa, "healHealth"),
        not_modifier_u32(0xab, 6),
        not_modifier_string(0xae, "buffSpeed"),
    ];

    assert_eq!(
        item_effects_from_modifiers(&modifiers),
        vec![
            RenderSceneStartingItemEffectPlan {
                name: "buffSpeed".to_owned(),
                level: -1,
                value_bits: 0,
                duration_ms: 0,
            },
            RenderSceneStartingItemEffectPlan {
                name: "healHealth".to_owned(),
                level: 6,
                value_bits: 0,
                duration_ms: 0,
            },
            RenderSceneStartingItemEffectPlan {
                name: "healBlood".to_owned(),
                level: 3,
                value_bits: 4,
                duration_ms: 5,
            },
        ]
    );
}

#[test]
fn starting_item_slot_policy_matches_player_parser() {
    assert_eq!(game_item_equip_slot_mask(1), 0x4408);
    assert_eq!(game_item_equip_slot_mask(2), 0x4401);
    assert_eq!(game_item_equip_slot_mask(3), 0x4410);
    assert_eq!(game_item_equip_slot_mask(4), 0x4580);
    assert_eq!(game_item_equip_slot_mask(5), 0x4402);
    assert_eq!(game_item_equip_slot_mask(6), 0x4460);
    assert_eq!(game_item_equip_slot_mask(7), 0x4c00);
    assert_eq!(game_item_equip_slot_mask(8), 0x4404);
    assert_eq!(game_item_equip_slot_mask(9), 0x4400);
    assert_eq!(starting_item_slot_code("main", 0), 0x400);
    assert_eq!(starting_item_slot_code("belt", 0), 0x200);
    assert_eq!(
        starting_item_slot_code("equip", game_item_equip_slot_mask(1)),
        0x08
    );
    assert_eq!(starting_item_slot_code("equip", 0x48), 0x08);
    assert_eq!(starting_item_slot_code("equip", 0x100), 0x100);
    assert_eq!(starting_item_slot_code("equip", 0), 0);
    assert_eq!(starting_item_slot_code("unknown", 0xff), 0);
    assert_eq!(starting_item_flags("main", 0x40), 0x40);
    assert_eq!(starting_item_flags("belt", 0x40), 0x40);
    assert_eq!(starting_item_flags("equip", 0x40), 0x0020_0040);
}

#[test]
fn equipped_weapon_profile_item_uses_right_weapon_slot() {
    let files = [re_formats::NotTemplateFile {
        name: "test".to_owned(),
        magic: 0,
        version: 1,
        templates: vec![re_formats::NotTemplate {
            name: "broadsword".to_owned(),
            modifier_offset: 0,
            modifiers: vec![
                not_modifier_u32(MOD_THING_TYPE, THING_TYPE_WEAPON),
                not_modifier_u32(MOD_ITEM_CATEGORY, 1),
                not_modifier_u32(MOD_ITEM_FLAGS, 0x02),
            ],
        }],
    }];
    let mut plans = Vec::new();
    append_actor_starting_item_plans(
        &files,
        77,
        &[NpcStartingItem {
            template_name: "broadsword".to_owned(),
            slot_name: "equip".to_owned(),
        }],
        &mut plans,
    )
    .expect("starting item plan");

    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0].template_name, "broadsword");
    assert_eq!(plans[0].equip_slot_mask, 0x4408);
    assert_eq!(plans[0].slot_code, 0x08);
    assert_eq!(plans[0].item_flags, 0x0020_0002);
}

#[test]
fn thing_template_metadata_reads_flattened_type_and_flags() {
    let files = [re_formats::NotTemplateFile {
        name: "test".to_owned(),
        magic: 0,
        version: 1,
        templates: vec![re_formats::NotTemplate {
            name: "spawnedprop".to_owned(),
            modifier_offset: 0,
            modifiers: vec![
                not_modifier_u32(MOD_THING_TYPE, 2),
                not_modifier_u32(0x07, 0x0008_0040),
                not_modifier_string(MOD_TEMPLATE_SCRIPT_CLASS, "Teleporter"),
                not_modifier_string(MOD_ACTOR_CAST_NAME, "StoryTeller"),
                not_modifier_u32(MOD_THING_MOVE_TYPE, 3),
                not_modifier_u32(MOD_THING_COLLIDE_TYPE, 2),
                not_modifier_u32(MOD_THING_COLLIDE_RADIUS, 18.0f32.to_bits()),
                not_modifier_u32(MOD_THING_COLLIDE_HEIGHT, 48.0f32.to_bits()),
                not_modifier_i32(MOD_THING_HIT_SOUND_CLASS, 8),
            ],
        }],
    }];

    let metadata = thing_template_metadata_from_templates(&files, "SpawnedProp")
        .expect("metadata")
        .expect("template");
    assert_eq!(metadata.thing_type, Some(2));
    assert_eq!(metadata.thing_flags, Some(0x0008_0040));
    assert_eq!(
        std::str::from_utf8(&metadata.script_class_name[..10]).unwrap(),
        "Teleporter"
    );
    assert_eq!(metadata.actor_cast_name(), Some("StoryTeller"));
    assert_eq!(metadata.move_type, 3);
    assert_eq!(metadata.collide_type, 2);
    assert_eq!(f32::from_bits(metadata.collide_radius_bits), 18.0);
    assert_eq!(f32::from_bits(metadata.collide_height_bits), 48.0);
    assert_eq!(metadata.container_flags, 0);
    assert_eq!(f32::from_bits(metadata.container_health_bits), 0.0);
    assert_eq!(metadata.hit_sound_class, 8);
}

#[test]
fn thing_template_metadata_preserves_item_profile() {
    let files = [re_formats::NotTemplateFile {
        name: "test".to_owned(),
        magic: 0,
        version: 1,
        templates: vec![re_formats::NotTemplate {
            name: "spawnedweapon".to_owned(),
            modifier_offset: 0,
            modifiers: vec![
                not_modifier_u32(MOD_THING_TYPE, THING_TYPE_WEAPON),
                not_modifier_string(MOD_THING_DISPLAY_NAME, "RPG_TEST_WEAPON"),
                not_modifier_u32(MOD_ITEM_ICON_SIZE, 7),
                not_modifier_string(MOD_ITEM_ICON_BITMAP, "TestWeaponIcon.tga"),
                not_modifier_u32(MOD_ITEM_CATEGORY, 1),
                not_modifier_u32(MOD_ITEM_SUBTYPE, 3),
                not_modifier_u32(MOD_ITEM_FLAGS, 0x40),
                not_modifier_u32(MOD_ITEM_CHARGES, 4),
                not_modifier_u32(MOD_ITEM_VALUE, 125),
                not_modifier_u32(MOD_ITEM_SELL_MASK, 0x24),
                not_modifier_string(MOD_ITEM_USE_EFFECT, "BloodStrength"),
                not_modifier_i32(MOD_ITEM_USE_EFFECT_LEVEL, 3),
                not_modifier_string(MOD_ITEM_READ_TEXT, "BookEntry"),
                not_modifier_string(MOD_ITEM_CUSTOM_NAME, "RPG_TEST_CUSTOM_NAME"),
                not_modifier_string(MOD_ITEM_DESCRIPTION, "RPG_TEST_DESCRIPTION"),
                not_modifier_string(0xa6, "ef_price"),
                not_modifier_u32(0xa7, 2),
                not_modifier_u32(0xa8, 1.5f32.to_bits()),
                not_modifier_u32(0xa9, 4),
                not_modifier_u32(0xce, 1),
                not_modifier_u32(0xcf, 3),
                not_modifier_u32(0xd0, 0x13),
                not_modifier_u32(0xd1, 0),
                not_modifier_u32(MOD_WEAPON_ATTACK0_FLAGS, 0x20),
                not_modifier_u32(MOD_WEAPON_ATTACK1_FLAGS, 0x55),
            ],
        }],
    }];

    let metadata = thing_template_metadata_from_templates(&files, "SpawnedWeapon")
        .expect("metadata")
        .expect("template");
    assert_eq!(metadata.thing_type, Some(THING_TYPE_WEAPON));
    assert_eq!(
        std::str::from_utf8(&metadata.display_name_key[..15]).unwrap(),
        "RPG_TEST_WEAPON"
    );
    assert_eq!(metadata.item_equip_slot_mask, 0x4408);
    assert_eq!(metadata.item_icon_size_code, Some(7));
    assert_eq!(metadata.item_icon_name(), Some("TestWeaponIcon.tga"));
    assert_eq!(metadata.item_category, 1);
    assert_eq!(metadata.item_subtype, 3);
    assert_eq!(metadata.item_flags, 0x40);
    assert_eq!(metadata.item_charges, 4);
    assert_eq!(metadata.item_value, 125);
    assert_eq!(metadata.item_sell_mask, 0x24);
    assert_eq!(
        std::str::from_utf8(&metadata.item_custom_name_key[..20]).unwrap(),
        "RPG_TEST_CUSTOM_NAME"
    );
    assert_eq!(
        std::str::from_utf8(&metadata.item_description_key[..20]).unwrap(),
        "RPG_TEST_DESCRIPTION"
    );
    assert_eq!(metadata.item_effect_count, 1);
    let effect = metadata.item_effects[0].expect("item effect");
    assert_eq!(std::str::from_utf8(&effect.name[..8]).unwrap(), "ef_price");
    assert_eq!(effect.level, 2);
    assert_eq!(effect.value_bits, 1.5f32.to_bits());
    assert_eq!(effect.duration_ms, 4);
    assert_eq!(
        std::str::from_utf8(&metadata.item_use_effect_name[..13]).unwrap(),
        "BloodStrength"
    );
    assert_eq!(metadata.item_use_effect_level, 3);
    assert_eq!(
        std::str::from_utf8(&metadata.item_read_text_name[..9]).unwrap(),
        "BookEntry"
    );
    assert_eq!(metadata.item_requirement_count, 2);
    assert_eq!(
        metadata.item_requirements[..2],
        [
            Some(ThingItemRequirementMetadata {
                slot: 1,
                stat_id: 0x13,
                value_bits: Some(0),
            }),
            Some(ThingItemRequirementMetadata {
                slot: 0,
                stat_id: 1,
                value_bits: Some(3),
            }),
        ]
    );
    assert_eq!(metadata.weapon_attack_flags, [0x20, 0x55]);
}

#[test]
fn thing_template_metadata_reads_container_durability() {
    let files = [re_formats::NotTemplateFile {
        name: "test".to_owned(),
        magic: 0,
        version: 1,
        templates: vec![re_formats::NotTemplate {
            name: "breakablecrate".to_owned(),
            modifier_offset: 0,
            modifiers: vec![
                not_modifier_u32(MOD_THING_TYPE, 8),
                not_modifier_i32(MOD_CONTAINER_HEALTH, 125),
                not_modifier_u32(MOD_THING_PROXIMITY_RADIUS, 64.0f32.to_bits()),
            ],
        }],
    }];

    let metadata = thing_template_metadata_from_templates(&files, "BreakableCrate")
        .expect("metadata")
        .expect("template");
    assert_eq!(metadata.thing_type, Some(8));
    assert_eq!(metadata.container_flags, 2);
    assert_eq!(f32::from_bits(metadata.container_health_bits), 125.0);
    assert_eq!(f32::from_bits(metadata.proximity_radius_bits), 64.0);
}

#[test]
fn weapon_fx_plan_reads_overlay_modifiers() {
    let files = [re_formats::NotTemplateFile {
        name: "test".to_owned(),
        magic: 0,
        version: 1,
        templates: vec![
            re_formats::NotTemplate {
                name: "weapflame".to_owned(),
                modifier_offset: 0,
                modifiers: vec![
                    not_modifier_u32(MOD_THING_TYPE, THING_TYPE_WEAPON),
                    not_modifier_u32(MOD_WEAPON_ATTACK0_FLAGS, 0x240),
                    not_modifier_string(MOD_WEAPON_OVERLAY_TEMPLATE, "flameLine"),
                    not_modifier_vec3(MOD_WEAPON_TRAIL_START, [1.0, 2.0, 3.0]),
                    not_modifier_vec3(MOD_WEAPON_TRAIL_END, [4.0, 5.0, 6.0]),
                ],
            },
            re_formats::NotTemplate {
                name: "flameline".to_owned(),
                modifier_offset: 0,
                modifiers: vec![
                    not_modifier_u32(MOD_THING_TYPE, 2),
                    not_modifier_string(MOD_PARTICLE_EMITTER_NAME, "flameLine"),
                ],
            },
        ],
    }];

    let plan =
        build_weapon_fx_plan_for_actor(&files, 7, 123, Some("guard".to_owned()), "weapFlame")
            .expect("weapon fx")
            .expect("overlay plan");

    assert_eq!(plan.thing_index, 7);
    assert_eq!(plan.thing_guid, 123);
    assert_eq!(plan.actor_template_name.as_deref(), Some("guard"));
    assert_eq!(plan.weapon_template_name, "weapflame");
    assert_eq!(plan.overlay_template_name, "flameLine");
    assert_eq!(plan.overlay_thing_type, Some(2));
    assert_eq!(plan.emitter_name.as_deref(), Some("flameLine"));
    assert_eq!(plan.attack_mode, 0);
    assert_eq!(plan.attack_flags, 0x240);
    assert!(plan.attach_enabled);
    assert_eq!(plan.motion_tag, WEAPON_OVERLAY_MOTION_TAG);
    assert_eq!(plan.attachment_flags, WEAPON_OVERLAY_ATTACHMENT_FLAGS);
    assert_eq!(plan.trail_line, [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]);
    let trail = weapon_trail(&files, "weapFlame").expect("trail");
    assert_eq!(
        trail,
        Some(WeaponTrail {
            overlay_template_name: "flameLine".to_owned(),
            line: [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]],
        })
    );
}

#[test]
fn weapon_special_action_modifier_does_not_select_attack1_overlay() {
    let files = [re_formats::NotTemplateFile {
        name: "test".to_owned(),
        magic: 0,
        version: 1,
        templates: vec![re_formats::NotTemplate {
            name: "weapholy".to_owned(),
            modifier_offset: 0,
            modifiers: vec![
                not_modifier_u32(MOD_THING_TYPE, THING_TYPE_WEAPON),
                not_modifier_i32(MOD_WEAPON_SPECIAL_ACTION_TYPE, 1),
                not_modifier_u32(MOD_WEAPON_ATTACK0_FLAGS, 0),
                not_modifier_u32(MOD_WEAPON_ATTACK1_FLAGS, 0x200),
                not_modifier_string(MOD_WEAPON_OVERLAY_TEMPLATE, "holyLine"),
            ],
        }],
    }];

    let plan = build_weapon_fx_plan_for_actor(&files, 0, 0, None, "weapHoly")
        .expect("weapon fx")
        .expect("overlay plan");

    assert_eq!(plan.attack_mode, 0);
    assert_eq!(plan.attack_flags, 0);
    assert!(!plan.attach_enabled);
    assert_eq!(weapon_trail(&files, "weapHoly").expect("trail"), None);
}

#[test]
fn weapon_combat_stats_reads_damage_modifiers() {
    let files = [re_formats::NotTemplateFile {
        name: "test".to_owned(),
        magic: 0,
        version: 1,
        templates: vec![
            re_formats::NotTemplate {
                name: "broadsword".to_owned(),
                modifier_offset: 0,
                modifiers: vec![
                    not_modifier_u32(MOD_THING_TYPE, THING_TYPE_WEAPON),
                    not_modifier_string(MOD_TEMPLATE_SCRIPT_CLASS, "ItemWeaponDread"),
                    not_modifier_u32(MOD_WEAPON_DAMAGE_MIN, 30),
                    not_modifier_i32(MOD_WEAPON_MOTION_CLASS, 1),
                    not_modifier_u32(MOD_WEAPON_DAMAGE_MAX, 40),
                    not_modifier_u32(MOD_WEAPON_ATTACK0_DAMAGE_TYPE, 2),
                    not_modifier_string(MOD_WEAPON_ATTACK0_PROJECTILE_TEMPLATE, "bolt"),
                    not_modifier_string(MOD_WEAPON_ATTACK0_MUZZLE_FLASH_TEMPLATE, "muzzleFlash"),
                    not_modifier_u32(MOD_WEAPON_ATTACK0_AMMO_TYPE, 9),
                    not_modifier_u32(MOD_WEAPON_ATTACK0_AMMO, 12),
                    not_modifier_u32(MOD_WEAPON_ATTACK0_AMMO_COST, 2),
                    not_modifier_u32(MOD_WEAPON_ATTACK0_RECOVERY_TIME, 0.75_f32.to_bits()),
                    not_modifier_u32(MOD_WEAPON_ATTACK0_RANGE_NEAR, 24.0_f32.to_bits()),
                    not_modifier_u32(MOD_WEAPON_ATTACK0_RANGE_FAR, 112.0_f32.to_bits()),
                    not_modifier_u32(MOD_WEAPON_ATTACK0_ACCURACY, 12.5_f32.to_bits()),
                    not_modifier_u32(MOD_WEAPON_ATTACK0_FLAGS, 0x240),
                ],
            },
            re_formats::NotTemplate {
                name: "bolt".to_owned(),
                modifier_offset: 0,
                modifiers: vec![
                    not_modifier_u32(MOD_THING_TYPE, THING_TYPE_PROJECTILE),
                    not_modifier_u32(MOD_PROJECTILE_FLAGS, 0x140),
                    not_modifier_vec3(MOD_THING_VELOCITY, [3.0, 4.0, 12.0]),
                    not_modifier_i32(MOD_PROJECTILE_DAMAGE, 35),
                    not_modifier_i32(MOD_PROJECTILE_DAMAGE_TYPE, 2),
                    not_modifier_string(MOD_PROJECTILE_EXPLOSION_TEMPLATE, "blast"),
                    not_modifier_i32(MOD_THING_LIFETIME_MS, 2500),
                    not_modifier_u32(MOD_PROJECTILE_MAX_DISTANCE, 1000.0_f32.to_bits()),
                    not_modifier_u32(MOD_THING_PHYSICS_FLAGS, 5),
                    not_modifier_u32(MOD_THING_RESTITUTION, 0.65_f32.to_bits()),
                    not_modifier_u32(MOD_THING_GRAVITY, 300.0_f32.to_bits()),
                    not_modifier_string(MOD_THING_WORLD_EFFECT, "impact_spark"),
                ],
            },
        ],
    }];

    let stats = weapon_template_combat_stats_from_templates(&files, "Broadsword")
        .expect("weapon stats")
        .expect("weapon template");

    assert_eq!(stats.template_name, "broadsword");
    assert_eq!(stats.script_class_name.as_deref(), Some("ItemWeaponDread"));
    assert_eq!(stats.min_damage, Some(30.0));
    assert_eq!(stats.motion_class, 1);
    assert_eq!(stats.max_damage, Some(40.0));
    assert_eq!(stats.average_damage, Some(35.0));
    assert_eq!(stats.selected_damage, Some(30.0));
    assert_eq!(stats.selected_damage_type, Some(2));
    assert_eq!(
        stats.selected_projectile_template_name.as_deref(),
        Some("bolt")
    );
    assert_eq!(
        stats.selected_muzzle_flash_template_name.as_deref(),
        Some("muzzleFlash")
    );
    assert_eq!(
        stats.attack_modes[0].muzzle_flash_template_name.as_deref(),
        Some("muzzleFlash")
    );
    assert_eq!(stats.attack_modes[0].ammo_current, Some(12));
    assert_eq!(stats.attack_modes[0].ammo_max, Some(12));
    assert_eq!(stats.attack_modes[0].ammo_type, Some(9));
    assert_eq!(stats.attack_modes[0].ammo_cost, Some(2));
    assert_eq!(stats.selected_projectile_speed, Some(13.0));
    assert_eq!(stats.selected_projectile_velocity, Some([3.0, 4.0, 12.0]));
    assert_eq!(stats.selected_projectile_flags, Some(0x140));
    assert_eq!(stats.selected_projectile_damage, Some(35));
    assert_eq!(stats.selected_projectile_damage_type, Some(2));
    assert_eq!(
        stats.selected_projectile_explosion_template.as_deref(),
        Some("blast")
    );
    assert_eq!(stats.selected_projectile_lifetime_ms, Some(2500));
    assert_eq!(stats.selected_projectile_max_distance, Some(1000.0));
    assert_eq!(stats.selected_projectile_physics_flags, Some(5));
    assert_eq!(stats.selected_projectile_restitution, Some(0.65));
    assert_eq!(stats.selected_projectile_gravity, Some(300.0));
    assert_eq!(
        stats.selected_projectile_world_effect.as_deref(),
        Some("impact_spark")
    );
    assert_eq!(stats.recovery_time_ms, Some(750));
    assert_eq!(stats.range_near, Some(24.0));
    assert_eq!(stats.range_far, Some(112.0));
    assert_eq!(stats.selected_range, Some(112.0));
    assert_eq!(stats.selected_accuracy, Some(12.5));
    assert_eq!(stats.attack_flags, 0x240);
    assert_eq!(stats.attack_modes[0].damage, Some(30.0));
    assert_eq!(stats.attack_modes[0].damage_type, Some(2));
    assert_eq!(
        stats.attack_modes[0].projectile_template_name.as_deref(),
        Some("bolt")
    );
    assert_eq!(stats.attack_modes[0].projectile_speed, Some(13.0));
    assert_eq!(
        stats.attack_modes[0].projectile_velocity,
        Some([3.0, 4.0, 12.0])
    );
    assert_eq!(stats.attack_modes[0].projectile_flags, Some(0x140));
    assert_eq!(stats.attack_modes[0].projectile_damage, Some(35));
    assert_eq!(stats.attack_modes[0].projectile_damage_type, Some(2));
    assert_eq!(
        stats.attack_modes[0]
            .projectile_explosion_template
            .as_deref(),
        Some("blast")
    );
    assert_eq!(stats.attack_modes[0].projectile_lifetime_ms, Some(2500));
    assert_eq!(stats.attack_modes[0].projectile_max_distance, Some(1000.0));
    assert_eq!(stats.attack_modes[0].projectile_physics_flags, Some(5));
    assert_eq!(stats.attack_modes[0].projectile_restitution, Some(0.65));
    assert_eq!(stats.attack_modes[0].projectile_gravity, Some(300.0));
    assert_eq!(
        stats.attack_modes[0].projectile_world_effect.as_deref(),
        Some("impact_spark")
    );
    assert_eq!(stats.attack_modes[0].recovery_time_ms, Some(750));
    assert_eq!(stats.attack_modes[0].accuracy, Some(12.5));
    assert_eq!(stats.attack_modes[0].selected_range, Some(112.0));
}

#[test]
fn weapon_combat_stats_keep_attack0_selected_and_preserve_attack1_metadata() {
    let files = [re_formats::NotTemplateFile {
        name: "test".to_owned(),
        magic: 0,
        version: 1,
        templates: vec![
            re_formats::NotTemplate {
                name: "crossbow".to_owned(),
                modifier_offset: 0,
                modifiers: vec![
                    not_modifier_u32(MOD_THING_TYPE, THING_TYPE_WEAPON),
                    not_modifier_i32(MOD_WEAPON_SPECIAL_ACTION_TYPE, 1),
                    not_modifier_u32(MOD_WEAPON_DAMAGE_MIN, 10),
                    not_modifier_u32(MOD_WEAPON_DAMAGE_MAX, 40),
                    not_modifier_u32(MOD_WEAPON_ATTACK0_DAMAGE_TYPE, 1),
                    not_modifier_u32(MOD_WEAPON_ATTACK1_DAMAGE_TYPE, 4),
                    not_modifier_string(MOD_WEAPON_ATTACK1_PROJECTILE_TEMPLATE, "firebolt"),
                    not_modifier_u32(MOD_WEAPON_ATTACK0_RECOVERY_TIME, 0.6_f32.to_bits()),
                    not_modifier_u32(MOD_WEAPON_ATTACK1_RECOVERY_TIME, 1.1_f32.to_bits()),
                    not_modifier_u32(MOD_WEAPON_ATTACK0_RANGE_FAR, 96.0_f32.to_bits()),
                    not_modifier_u32(MOD_WEAPON_ATTACK1_RANGE_FAR, 320.0_f32.to_bits()),
                    not_modifier_u32(MOD_WEAPON_ATTACK1_FLAGS, 0x200),
                ],
            },
            re_formats::NotTemplate {
                name: "firebolt".to_owned(),
                modifier_offset: 0,
                modifiers: vec![
                    not_modifier_u32(MOD_THING_TYPE, THING_TYPE_PROJECTILE),
                    not_modifier_u32(MOD_PROJECTILE_FLAGS, 0x20),
                    not_modifier_vec3(MOD_THING_VELOCITY, [0.0, 400.0, 0.0]),
                    not_modifier_i32(MOD_PROJECTILE_DAMAGE, 60),
                    not_modifier_i32(MOD_PROJECTILE_DAMAGE_TYPE, 4),
                    not_modifier_u32(MOD_PROJECTILE_MAX_DISTANCE, 1200.0_f32.to_bits()),
                ],
            },
        ],
    }];

    let stats = weapon_template_combat_stats_from_templates(&files, "Crossbow")
        .expect("weapon stats")
        .expect("weapon template");

    assert_eq!(stats.attack_mode, 0);
    assert_eq!(stats.selected_damage, Some(10.0));
    assert_eq!(stats.selected_damage_type, Some(1));
    assert_eq!(stats.selected_projectile_template_name, None);
    assert_eq!(stats.selected_projectile_speed, None);
    assert_eq!(stats.selected_projectile_velocity, None);
    assert_eq!(stats.selected_projectile_flags, None);
    assert_eq!(stats.selected_projectile_damage, None);
    assert_eq!(stats.selected_projectile_damage_type, None);
    assert_eq!(stats.selected_projectile_max_distance, None);
    assert_eq!(stats.recovery_time_ms, Some(600));
    assert_eq!(stats.range_far, Some(96.0));
    assert_eq!(stats.selected_range, Some(96.0));
    assert_eq!(stats.attack_flags, 0);
    assert_eq!(stats.special_action_type, 1);
    assert_eq!(stats.special_action_value, 200.0);
    assert_eq!(stats.special_action_probability, 0.5);
    assert_eq!(stats.attack_modes[0].damage, Some(10.0));
    assert_eq!(stats.attack_modes[0].damage_type, Some(1));
    assert_eq!(stats.attack_modes[1].damage, Some(40.0));
    assert_eq!(stats.attack_modes[1].damage_type, Some(4));
    assert_eq!(
        stats.attack_modes[1].projectile_template_name.as_deref(),
        Some("firebolt")
    );
    assert_eq!(stats.attack_modes[1].projectile_speed, Some(400.0));
    assert_eq!(
        stats.attack_modes[1].projectile_velocity,
        Some([0.0, 400.0, 0.0])
    );
    assert_eq!(stats.attack_modes[1].projectile_flags, Some(0x20));
    assert_eq!(stats.attack_modes[1].projectile_damage, Some(60));
    assert_eq!(stats.attack_modes[1].projectile_damage_type, Some(4));
    assert_eq!(stats.attack_modes[1].projectile_max_distance, Some(1200.0));
    assert_eq!(stats.attack_modes[1].recovery_time_ms, Some(1100));
    assert_eq!(stats.attack_modes[1].selected_range, Some(320.0));
}

#[test]
fn actor_health_stats_use_actor_modifiers() {
    let modifiers = [
        not_modifier_u32(MOD_ACTOR_HEALTH, 100),
        not_modifier_u32(MOD_ACTOR_MAX_HEALTH, 200),
        not_modifier_u32(MOD_ACTOR_BASE_STAT_START, 20.0f32.to_bits()),
        not_modifier_u32(MOD_ACTOR_BASE_STAT_START + 6, 80.0f32.to_bits()),
        not_modifier_u32(0x93, 120.0f32.to_bits()),
        not_modifier_u32(0x1f, 30.0f32.to_bits()),
        not_modifier_u32(0x20, 60.0f32.to_bits()),
        not_modifier_u32(MOD_ACTOR_SOAK_START, 3.0f32.to_bits()),
        not_modifier_u32(MOD_ACTOR_SOAK_START + 9, 7.5f32.to_bits()),
        not_modifier_u32(MOD_ACTOR_ARCHETYPE, 2),
    ];

    assert_eq!(
        actor_stat_bits(Some(THING_TYPE_ACTOR), Some(&modifiers), MOD_ACTOR_HEALTH),
        Some(100.0f32.to_bits())
    );
    assert_eq!(
        actor_max_health_bits(Some(THING_TYPE_PLAYER), Some(&modifiers)),
        Some(200.0f32.to_bits())
    );
    assert_eq!(
        actor_max_health_bits(Some(THING_TYPE_WEAPON), Some(&modifiers)),
        None
    );
    let soak = actor_soak_bits(Some(THING_TYPE_ACTOR), Some(&modifiers));
    assert_eq!(f32::from_bits(soak[0]), 3.0);
    assert_eq!(f32::from_bits(soak[9]), 7.5);
    assert_eq!(
        actor_soak_bits(Some(THING_TYPE_WEAPON), Some(&modifiers)),
        [0; 10]
    );
    assert_eq!(
        actor_base_stat_bits(Some(THING_TYPE_ACTOR), Some(&modifiers)),
        (0..ACTOR_STAT_COUNT as i32)
            .map(|stat| match stat {
                6 => 80.0f32,
                16 => 120.0,
                17 => 30.0,
                18 => 60.0,
                // As every stat a template does not name.
                _ => 20.0,
            })
            .enumerate()
            .map(|(stat, value)| (stat as i32, value.to_bits()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        actor_archetype(Some(THING_TYPE_ACTOR), Some(&modifiers)),
        Some(2)
    );
    let bare = actor_start(Some(THING_TYPE_ACTOR), &[]).unwrap();
    assert_eq!(bare.health_bits, 100.0f32.to_bits());
    assert_eq!(bare.max_health_bits, 100.0f32.to_bits());
    assert_eq!(bare.archetype, 0);
    assert_eq!(bare.experience, ACTOR_DEFAULT_EXPERIENCE);
    let animal = [not_modifier_u32(MOD_ACTOR_ARCHETYPE, 3)];
    assert_eq!(
        actor_archetype(Some(THING_TYPE_ACTOR), Some(&animal)),
        Some(3)
    );
    assert_eq!(actor_start(Some(THING_TYPE_WEAPON), &modifiers), None);
}

#[test]
fn a_thing_gives_off_the_light_of_its_template_whatever_its_flags() {
    let torch = crate::templates::render_refs_from_modifiers(&[
        not_modifier_u32(0x07, 0x20),
        not_modifier_vec3(0x79, [270.0, 0.0, 0.0]),
        not_modifier_vec3(0x7b, [239.0, 135.0, 43.0]),
        not_modifier_u32(0x7e, 1),
    ]);
    let torch = ThingLight::from_render_refs(&torch).expect("torch flame light");
    assert_eq!((torch.attenuation, torch.style_id), (1.0, 1));

    let light = torch
        .shining_from(4, [10.0, 20.0, 30.0])
        .expect("light in the world");
    assert_eq!(light.thing_guid, 4);
    assert_ne!(light.thing_index, usize::MAX);
    assert_eq!(light.position, [10.0, 20.0, 30.0]);
    assert_eq!(light.intensity, 270.0);
    assert!((light.color_rgb[0] - 239.0 / 255.0).abs() < 0.0001);
    let out = ThingLight {
        intensity: 0.0,
        ..torch
    };
    assert!(out.shining_from(4, [0.0; 3]).is_none());

    // A radius of its own spreads the light over that distance.
    let fireball = crate::templates::render_refs_from_modifiers(&[
        not_modifier_vec3(0x79, [150.0, 0.0, 0.0]),
        not_modifier_vec3(0x7f, [50.0, 0.0, 0.0]),
    ]);
    let fireball = ThingLight::from_render_refs(&fireball).expect("fireball light");
    assert_eq!((fireball.radius, fireball.attenuation), (50.0, 3.0));

    let dark = crate::templates::render_refs_from_modifiers(&[not_modifier_u32(0x07, 0x80)]);
    assert!(ThingLight::from_render_refs(&dark).is_none());
}

#[test]
fn level_local_light_preserves_direction_and_cone() {
    let mut raw = [0u8; 0x48];
    raw[0x04..0x08].copy_from_slice(&1u32.to_le_bytes());
    raw[0x1c..0x20].copy_from_slice(&200.0f32.to_le_bytes());
    raw[0x20..0x24].copy_from_slice(&1.0f32.to_le_bytes());
    raw[0x24..0x28].copy_from_slice(&0.25f32.to_le_bytes());
    raw[0x28..0x2c].copy_from_slice(&(-0.5f32).to_le_bytes());
    raw[0x2c..0x30].copy_from_slice(&10.0f32.to_le_bytes());
    raw[0x30..0x34].copy_from_slice(&20.0f32.to_le_bytes());
    raw[0x34..0x38].copy_from_slice(&30.0f32.to_le_bytes());
    raw[0x3c..0x40].copy_from_slice(&0.75f32.to_le_bytes());
    raw[0x40..0x44].copy_from_slice(&100.0f32.to_le_bytes());
    raw[0x44..0x48].copy_from_slice(&2.0f32.to_le_bytes());

    let light = decode_level_local_light(&raw).expect("level local light");

    assert_eq!(light.light_type, 1);
    assert_eq!(light.position, [10.0, 20.0, 30.0]);
    assert_eq!(light.direction, [1.0, 0.25, -0.5]);
    assert_eq!(light.cone_dot, 0.75);
    assert_eq!(light.radius, 100.0);
    assert_eq!(light.attenuation, 2.0);
}

#[test]
fn local_model_light_score_matches_radius_and_cone_rules() {
    let point = RenderLocalLightPlan {
        thing_index: usize::MAX,
        thing_guid: 0,
        sector_index: None,
        position: [100.0, 0.0, 0.0],
        direction: [0.0, 0.0, -1.0],
        color_rgb: [1.0; 3],
        intensity: 200.0,
        radius: 200.0,
        attenuation: 1.0,
        light_type: 0,
        cone_dot: -1.0,
        style_id: 0,
    };
    let (score, _) = score_local_light_for_position(&point, [0.0; 3], 25.0).unwrap();
    assert!((score - 125.0).abs() < 0.0001);

    let cone = RenderLocalLightPlan {
        position: [0.0; 3],
        direction: [1.0, 0.0, 0.0],
        intensity: 200.0,
        radius: 100.0,
        attenuation: 1.0,
        light_type: 1,
        cone_dot: 0.8,
        ..point
    };
    assert!(score_local_light_for_position(&cone, [50.0, 0.0, 0.0], 10.0).is_some());
    assert!(score_local_light_for_position(&cone, [0.0, 50.0, 0.0], 10.0).is_none());
}

#[test]
fn motion_tag_sampler_applies_bone_pose_and_scene_frame() {
    let animation = RenderModelAnimationPlan {
        motion_set_name: "test.nms".to_owned(),
        mode: "stand".to_owned(),
        animation_name: "idle.nad".to_owned(),
        duration_ms: 30.0,
        event_tags: Vec::new(),
        bone_count: 1,
        bones: vec![RenderModelBonePlan {
            rest_translate: [10.0, 0.0, 0.0],
            rest_matrix_inverse: [0.0; 12],
            parent_id: -1,
        }],
        tags: vec![RenderModelMotionTagPlan {
            name: "Weapon".to_owned(),
            tag_id: Some(WEAPON_OVERLAY_MOTION_TAG),
            bone_index: 0,
            offset: [1.0, 2.0, 3.0],
            has_offset: true,
        }],
        mouths: Vec::new(),
        tracks: Vec::new(),
        hold_first_frame: false,
        plays_once: false,
    };

    let position = sample_render_model_motion_tag_position(
        &animation,
        WEAPON_OVERLAY_MOTION_TAG,
        0,
        [4.0, 0.0, 0.0],
        Some([100.0, 0.0, 0.0]),
        None,
    )
    .expect("tag position");

    assert_eq!(position, [115.0, 2.0, 3.0]);
}

#[test]
fn motion_tag_ids_match_shipped_codex_enum() {
    assert_eq!(motion_tag_id("root"), Some(1));
    assert_eq!(motion_tag_id("lfoot"), Some(5));
    assert_eq!(motion_tag_id("rfoot"), Some(9));
    assert_eq!(motion_tag_id("chest"), Some(17));
    assert_eq!(motion_tag_id("head"), Some(19));
    assert_eq!(motion_tag_id("rwrist"), Some(24));
    assert_eq!(motion_tag_id("rfingers"), Some(25));
    assert_eq!(motion_tag_id("weapon"), Some(26));
    assert_eq!(motion_tag_id("lfingers"), Some(30));
    assert_eq!(motion_tag_id("user0"), Some(34));
    assert_eq!(motion_tag_id("user9"), Some(43));
}

#[test]
fn model_animation_plan_preserves_nad_event_tags() {
    let animation = re_formats::NadAnimation {
        name: "attack".to_owned(),
        version: re_formats::NAD_VERSION_3,
        flags: 0,
        duration_frames: 29.0,
        tracks: Vec::new(),
        tags: vec![
            re_formats::NadTag {
                frame: 15.0,
                tag_type: 5,
            },
            re_formats::NadTag {
                frame: 20.0,
                tag_type: 7,
            },
        ],
    };
    let plan = model_animation_plan_from_nad(
        "combat.nms",
        "swordslash",
        "attack.nad",
        animation,
        &[],
        &[],
        &[],
    );
    assert_eq!(
        plan.event_tags,
        vec![
            RenderModelAnimationEventPlan {
                frame: 15.0,
                tag_type: 5,
            },
            RenderModelAnimationEventPlan {
                frame: 20.0,
                tag_type: 7,
            },
        ]
    );
}

#[test]
fn model_animation_plan_preserves_valid_mouth_shapes() {
    let animation = re_formats::NadAnimation {
        name: "talk".to_owned(),
        version: re_formats::NAD_VERSION_3,
        flags: 0,
        duration_frames: 10.0,
        tracks: Vec::new(),
        tags: Vec::new(),
    };
    let bones = vec![test_bone([0.0; 3], [0.0; 12], -1)];
    let mouths = vec![
        re_formats::MotionMouthShape {
            shape: 'a',
            bone_index: 0,
            rotation: re_core::Vec3 {
                x: 1.0,
                y: 2.0,
                z: 3.0,
            },
            translation: re_core::Vec3 {
                x: 4.0,
                y: 5.0,
                z: 6.0,
            },
            has_translation: true,
        },
        re_formats::MotionMouthShape {
            shape: 'b',
            bone_index: 7,
            rotation: re_core::Vec3::default(),
            translation: re_core::Vec3::default(),
            has_translation: false,
        },
    ];

    let plan = model_animation_plan_from_nad(
        "actor.nms",
        "stand",
        "idle.nad",
        animation,
        &bones,
        &[],
        &mouths,
    );

    assert_eq!(plan.mouths.len(), 1);
    assert_eq!(
        plan.mouths[0],
        RenderModelMouthShapePlan {
            shape: 'a',
            bone_index: 0,
            rotation: [1.0, 2.0, 3.0],
            translation: [4.0, 5.0, 6.0],
            has_translation: true,
        }
    );
}

#[test]
fn motion_set_plan_keeps_motion_metadata_without_loading_clips() {
    let motion_set = MotionSet {
        name: "actor".to_owned(),
        motions: vec![
            re_formats::MotionEntry {
                mode: "stand".to_owned(),
                animation_name: "idle".to_owned(),
                flags: 0,
            },
            re_formats::MotionEntry {
                mode: "attack".to_owned(),
                animation_name: "slash".to_owned(),
                flags: re_formats::MOTION_NO_LOOP | re_formats::MOTION_HIGH_PRIORITY,
            },
        ],
        tags: Vec::new(),
        mouths: Vec::new(),
    };

    let plan = model_motion_set_plan_from_nms("actor.nms", &motion_set);

    assert_eq!(plan.motion_set_name, "actor.nms");
    assert_eq!(plan.motions.len(), 2);
    assert_eq!(plan.motions[0].index, 0);
    assert_eq!(plan.motions[0].mode, "stand");
    assert_eq!(plan.motions[0].animation_name, "idle");
    assert_eq!(plan.motions[1].index, 1);
    assert_eq!(plan.motions[1].mode, "attack");
    assert_eq!(plan.motions[1].animation_name, "slash");
    assert_eq!(
        plan.motions[1].flags,
        re_formats::MOTION_NO_LOOP | re_formats::MOTION_HIGH_PRIORITY
    );
}

#[test]
fn nil_sector_vertex_payload_decodes_texture_and_lightmap_uvs() {
    let (base_uv, lightmap_uv) =
        decode_nil_sector_vertex_uv([0x41e4_0000, 0xc024_8000, 0x3f36_8000, 0x3cb0_0000]);

    assert_eq!(base_uv, [28.5, 3.570_312_5]);
    assert_eq!(lightmap_uv, [0.712_890_6, 0.021_484_375]);
}

#[test]
fn thing_position_falls_back_to_template_record_payload() {
    let thing = re_formats::NsdThing {
        template_records: vec![template_record_vec3(2, [1280.0, 328.0, 0.0])],
        frame_count: 0,
        frames: Vec::new(),
        codex_params: Vec::new(),
        has_static_model: false,
        static_model: None,
        sector_links: Vec::new(),
        surface_values: Vec::new(),
        surface_offset: 0,
    };

    assert_eq!(
        first_thing_frame_position(&thing),
        Some([1280.0, 328.0, 0.0])
    );
}

#[test]
fn embedded_static_geometry_uses_local_vertices_and_materials() {
    let model = re_formats::NsdStaticModel {
        source_offset: 0,
        marker: 1,
        materials: vec!["door".to_owned()],
        vertices: (0..3)
            .map(|index| re_formats::NsdStaticVertex {
                position: re_core::Vec3 {
                    x: index as f32,
                    y: 0.0,
                    z: 0.0,
                },
                normal: re_core::Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 1.0,
                },
                uv: re_core::Vec2 {
                    x: index as f32,
                    y: 0.0,
                },
                weight: 1.0,
                bone_num: 0,
                reserved: [0; 3],
            })
            .collect(),
        faces: vec![re_formats::NsdStaticFace {
            vertex_indices: [0, 1, 2],
        }],
        groups: vec![re_formats::NsdStaticGroup {
            material_id: 0,
            first_face: 0,
            first_vertex: 0,
            num_faces: 1,
            num_vertices: 3,
            min_vertices: 0,
            flags: 0,
            bone_num: 0,
            mesh_num: 0,
        }],
        bounds_min: re_core::Vec3::default(),
        bounds_max: re_core::Vec3 {
            x: 2.0,
            y: 0.0,
            z: 0.0,
        },
        vertex_count: 3,
        face_count: 1,
        group_count: 1,
        flags: 0,
        collision_planes: Vec::new(),
    };

    let runtime = build_embedded_static_runtime("static", &model, &[]).expect("runtime");
    let geometry =
        build_embedded_static_geometry("static", &model, Some(&runtime)).expect("geometry");
    assert_eq!(geometry.batches[0].material_name.as_deref(), Some("door"));
    assert_eq!(geometry.indices, [0, 1, 2]);
}

#[test]
fn level_inference_uses_scene_name_when_header_names_are_placeholders() {
    let entries = vec![
        "levels/P1_OTDY.nil".to_owned(),
        "levels/N1_SEW2.nil".to_owned(),
    ];

    let candidates = inferred_level_candidates_from_entries(&entries, "scenes\\P1_OTDY", "S", "L");

    assert_eq!(candidates, vec!["levels/P1_OTDY.nil"]);
}

#[test]
fn pass_only_material_uses_first_bitmap_pass_as_base_texture() {
    let material = parse_nam("pass 0 lantern1.tga fullbright").unwrap();

    assert_eq!(
        material_texture_names(&material, "3d/Materials/lantern1"),
        vec!["lantern1.tga"]
    );
}

#[test]
fn pass_texture_precedes_definition_texture_for_single_pass_preview() {
    let material = parse_nam("texture fallback.tga\npass 0 rendered.tga fullbright").unwrap();

    assert_eq!(
        material_texture_names(&material, "3d/Materials/test"),
        vec!["rendered.tga", "fallback.tga"]
    );
}

#[test]
fn max_thing_shadows_keeps_default_and_ten_cap() {
    assert_eq!(DEFAULT_MAX_THING_SHADOWS, 4);
    assert_eq!(clamp_max_thing_shadows(0), 0);
    assert_eq!(clamp_max_thing_shadows(4), 4);
    assert_eq!(clamp_max_thing_shadows(10), 10);
    assert_eq!(clamp_max_thing_shadows(11), 10);
    assert_eq!(clamp_max_thing_shadows(u32::MAX), 10);
}

#[test]
fn max_thing_lights_keeps_default_and_eight_cap() {
    assert_eq!(DEFAULT_MAX_THING_LIGHTS, 8);
    assert_eq!(clamp_max_thing_lights(0), 0);
    assert_eq!(clamp_max_thing_lights(4), 4);
    assert_eq!(clamp_max_thing_lights(8), 8);
    assert_eq!(clamp_max_thing_lights(9), 8);
    assert_eq!(clamp_max_thing_lights(u32::MAX), 8);
}

#[test]
fn shipped_shadow_distance_defaults_match_render_options() {
    assert_eq!(DEFAULT_SHADOW_DETAIL_INDEX, 9);
    assert_eq!(DEFAULT_SHADOW_MODE, 3);
    assert_eq!(DEFAULT_SHADOW_HEIGHT, 4.0);
    assert_eq!(DEFAULT_SHADOW_DETAIL, 1.0);
    assert_eq!(DEFAULT_SHADOW_MAX_DISTANCE, 6000.0);
    assert_eq!(DEFAULT_SHADOW_FULL_DISTANCE, 3000.0);
}

#[test]
fn shadow_detail_presets_match_options_callback() {
    let expected = [
        (0, 0.0, 2.0, 1000.0, 500.0),
        (1, 0.1, 2.0, 1000.0, 500.0),
        (1, 0.1, 2.0, 2000.0, 1000.0),
        (2, 0.15, 2.0, 2000.0, 1000.0),
        (2, 0.15, 3.0, 3000.0, 1600.0),
        (3, 0.15, 3.0, 3000.0, 1600.0),
        (3, 0.25, 3.0, 3000.0, 1600.0),
        (3, 0.5, 3.0, 4000.0, 2000.0),
        (3, 0.8, 3.0, 4000.0, 2000.0),
        (3, 1.0, 4.0, 6000.0, 3000.0),
    ];
    for (index, &(mode, detail, height, max_distance, full_distance)) in expected.iter().enumerate()
    {
        assert_eq!(
            shadow_detail_preset(index as u32),
            Some(ShadowDetailPreset {
                mode,
                detail,
                height,
                max_distance,
                full_distance,
            })
        );
    }
    assert_eq!(shadow_detail_preset(10), None);
}

#[test]
fn nsd_environment_fog_fields_map_to_visual_plan() {
    let environment = re_formats::NsdEnvironment {
        music_name: String::new(),
        ambient_sound_name: String::new(),
        field_9c: 0,
        field_c0: 0,
        field_e4: 0,
        field_90: 0,
        field_70: 1,
        vector_74: re_core::Vec3 {
            x: 32.0,
            y: 64.0,
            z: 96.0,
        },
        field_80: 10.0f32.to_bits(),
        field_84: 100.0f32.to_bits(),
        field_88: 10000.0f32.to_bits(),
        field_8c: 7,
        material_name: String::new(),
        material_animation_name: String::new(),
    };
    let provider = AssetProvider::new();
    let visual = build_render_visual_plan(&provider, &environment);

    assert!(visual.fog.enabled);
    assert_eq!(visual.fog.mode, 1);
    assert!((visual.fog.color_rgb[0] - 32.0 / 255.0).abs() < 0.0001);
    assert_eq!(visual.fog.start_or_density, 10.0);
    assert_eq!(visual.fog.end, 100.0);
    assert_eq!(visual.fog.far_clip, 10000.0);
    assert_eq!(visual.fog.raw_flags, 7);
}

#[test]
fn nsd_player_start_transform_maps_to_debug_camera_start() {
    let start = re_formats::NsdWorldStart {
        sector_index: 12,
        transform: re_core::Mat34 {
            values: [
                1.0, 0.0, 0.0, 0.25, 0.75, 0.0, 0.0, 0.0, 1.0, 10.0, 20.0, 30.0,
            ],
        },
        field_34: 0,
        field_38: 0,
        raw_record: [0; 0x3c],
    };
    let camera_start = camera_start_from_world_start(7, &start).expect("camera start");

    assert_eq!(camera_start.position, [10.0, 20.0, 30.0]);
    assert_eq!(camera_start.sector_index, 12);
    assert_eq!(camera_start.start_index, 7);
    assert_eq!(camera_start.entrance_num, 0);
    assert_eq!(camera_start.order, 0);
    assert!((camera_start.forward[0] - 0.31622776).abs() < 0.0001);
    assert!((camera_start.forward[1] - 0.94868326).abs() < 0.0001);
    assert_eq!(camera_start.forward[2], 0.0);
}

#[test]
fn level_geometry_fan_triangulates_sector_group() {
    let world = NilWorld {
        name: "test".to_owned(),
        magic: 0,
        version: 27,
        global_light_raw: [0; 0x48],
        ambient_color: re_core::Vec3::default(),
        materials: vec!["wall".to_owned()],
        sectors: vec![NilSector {
            flags: 0,
            ambient_color: re_core::Vec3::default(),
            num_sector_planes: 0,
            num_surface_planes: 1,
            num_bsp_nodes: 0,
            num_vertices: 4,
            num_sector_vertices: 4,
            num_surfaces: 1,
            num_groups: 1,
            num_portals: 0,
            num_aux_records: 0,
            sector_planes: Vec::new(),
            surface_planes: vec![re_formats::NilPlane {
                normal: re_core::Vec3 {
                    x: 0.0,
                    y: 1.0,
                    z: 0.0,
                },
                distance: 0.0,
            }],
            bsp_nodes: Vec::new(),
            vertices: vec![
                re_core::Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                re_core::Vec3 {
                    x: 1.0,
                    y: 0.0,
                    z: 0.0,
                },
                re_core::Vec3 {
                    x: 1.0,
                    y: 1.0,
                    z: 0.0,
                },
                re_core::Vec3 {
                    x: 0.0,
                    y: 1.0,
                    z: 0.0,
                },
            ],
            sector_vertices: (0..4)
                .map(|index| re_formats::NilSectorVertex {
                    vertex_index: index,
                    field_02: 0,
                    flags: 0,
                    payload_words: [0; 4],
                    raw: [0; 0x18],
                })
                .collect(),
            groups: vec![re_formats::NilGroup {
                item_count: 1,
                surface_count: 1,
                vertex_count_hint: 4,
                material_index_raw: 0,
                flags: 7,
                items: vec![re_formats::NilGroupItem {
                    resource_index_raw: 0,
                    value: 42,
                }],
            }],
            surfaces: vec![NilSurface {
                plane_index: 0,
                vertex_count: 4,
                path_node_index_raw: 9,
            }],
            portals: Vec::new(),
            aux_records: Vec::new(),
        }],
        path_graph: re_formats::NilPathGraph::default(),
        lightmaps: vec![re_formats::NilLightmap {
            width: 1,
            height: 1,
            rgb565_pixels: vec![0],
        }],
    };

    let geometry = build_level_geometry(&world).expect("geometry");
    assert_eq!(geometry.batches.len(), 1);
    assert_eq!(geometry.polygons.len(), 1);
    assert_eq!(geometry.vertices.len(), 4);
    assert_eq!(geometry.indices, [0, 1, 2, 0, 2, 3]);
    assert_eq!(geometry.batches[0].material_name.as_deref(), Some("wall"));
    assert_eq!(geometry.batches[0].lightmap_refs[0].lightmap_index, 0);
    assert_eq!(geometry.batches[0].lightmap_refs[0].value, 42);
}

#[test]
fn model_geometry_applies_saved_surface_colors() {
    let model = NodModel {
        name: "test_model".to_owned(),
        version: 7,
        flags: 0,
        bounds: re_formats::Bounds3 {
            min: re_core::Vec3::default(),
            max: re_core::Vec3 {
                x: 1.0,
                y: 1.0,
                z: 0.0,
            },
        },
        materials: vec!["skin".to_owned()],
        bones: Vec::new(),
        mesh_names: vec!["body".to_owned()],
        vertices: (0..3)
            .map(|index| re_formats::NodVertex {
                position: re_core::Vec3 {
                    x: index as f32,
                    y: 0.0,
                    z: 0.0,
                },
                normal: re_core::Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 1.0,
                },
                uv: re_core::Vec2 {
                    x: index as f32,
                    y: 0.0,
                },
                weight: 1.0,
                bone_num: 0,
                reserved: [0; 3],
            })
            .collect(),
        lod_collapse_indices: Vec::new(),
        faces: vec![re_formats::NodFace {
            vertex_indices: [0, 1, 2],
        }],
        groups: vec![NodMeshGroup {
            material_id: 0,
            first_face: 0,
            first_vertex: 0,
            num_faces: 1,
            num_vertices: 3,
            min_vertices: 0,
            flags: 0,
            bone_num: 0,
            mesh_num: 0,
        }],
        num_vertices: 3,
        num_faces: 1,
    };

    let colors = [0xff00_0000, 0xff00_ff00, 0xffff_ffff];
    let runtime = build_model_instance_runtime(&model, Some(&colors)).expect("runtime");
    assert!(runtime.surface_color_count_matches_group_vertices);
    assert!(runtime.surfaces[0].has_saved_colors);

    let geometry = build_model_geometry(&model, Some(&runtime)).expect("geometry");
    assert_eq!(geometry.batches.len(), 1);
    assert_eq!(geometry.batches[0].material_name.as_deref(), Some("skin"));
    assert_eq!(geometry.batches[0].mesh_name.as_deref(), Some("body"));
    assert_eq!(geometry.indices, [0, 1, 2]);
    assert!(
        geometry
            .vertices
            .iter()
            .all(|vertex| vertex.has_prelit_color)
    );
    assert_eq!(geometry.vertices[1].color_argb, 0xff00_ff00);
}

fn template_record_vec3(record_type: u32, values: [f32; 3]) -> re_formats::NsdTemplateRecord {
    let mut payload = [0u8; 0x20];
    for (index, value) in values.into_iter().enumerate() {
        payload[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    re_formats::NsdTemplateRecord {
        record_type,
        payload,
        payload_string: String::new(),
    }
}

fn not_modifier_u32(modifier_type: u32, value: u32) -> NotModifier {
    let mut payload = [0u8; 0x20];
    payload[0..4].copy_from_slice(&value.to_le_bytes());
    NotModifier {
        modifier_type,
        payload,
        payload_string: String::new(),
    }
}

fn not_modifier_i32(modifier_type: u32, value: i32) -> NotModifier {
    let mut payload = [0u8; 0x20];
    payload[0..4].copy_from_slice(&value.to_le_bytes());
    NotModifier {
        modifier_type,
        payload,
        payload_string: String::new(),
    }
}

fn not_modifier_vec3(modifier_type: u32, values: [f32; 3]) -> NotModifier {
    let mut payload = [0u8; 0x20];
    for (index, value) in values.into_iter().enumerate() {
        payload[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    NotModifier {
        modifier_type,
        payload,
        payload_string: String::new(),
    }
}

fn not_modifier_vec4(modifier_type: u32, values: [f32; 4]) -> NotModifier {
    let mut payload = [0u8; 0x20];
    for (index, value) in values.into_iter().enumerate() {
        payload[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    NotModifier {
        modifier_type,
        payload,
        payload_string: String::new(),
    }
}

#[test]
fn twinkle_modifiers_decode_material_size_and_argb_channel_order() {
    let refs = crate::templates::render_refs_from_modifiers(&[
        not_modifier_string(0x60, "twinkleGlow"),
        not_modifier_u32(0x61, 18.5f32.to_bits()),
        not_modifier_vec4(0x62, [17.0, 34.0, 51.0, 68.0]),
    ]);
    let twinkle = refs.twinkle.expect("twinkle metadata");

    assert_eq!(twinkle.material_name, "twinkleGlow");
    assert_eq!(twinkle.size, 18.5);
    assert_eq!(twinkle.color_argb, 0x4411_2233);
}

#[test]
fn weapon_model_name_uses_actor_appearance_index() {
    assert_eq!(
        actor_weapon_model_name("christof", "sword", 0, 3),
        "sword_3"
    );
    assert_eq!(
        actor_weapon_model_name(
            "christof_armor2",
            "claws",
            WEAPON_ATTACK_FLAG_USE_ACTOR_MESH_NAME,
            7,
        ),
        "christof_armor2_claws"
    );
}

#[test]
fn thing_orientation_matrix_roundtrips_nonsingular_angles() {
    let orientation = [20.0, -30.0, 40.0];
    let decoded =
        thing_orientation_degrees_from_mat34(thing_mat34_from_orientation_degrees(orientation));
    for (actual, expected) in decoded.into_iter().zip(orientation) {
        assert!((actual - expected).abs() < 0.0001, "{actual} != {expected}");
    }
}

#[test]
fn thing_inverse_orientation_transform_roundtrips_mixed_axes() {
    let orientation = [20.0, -30.0, 40.0];
    let local = [3.0, -7.0, 11.0];
    let world =
        thing_transform_vector_for_orientation(orientation, local).expect("orientation transform");
    let decoded = thing_inverse_transform_vector_for_orientation(orientation, world)
        .expect("inverse orientation transform");
    for (actual, expected) in decoded.into_iter().zip(local) {
        assert!((actual - expected).abs() < 0.0001, "{actual} != {expected}");
    }
}

#[test]
fn camera_euler_transform_uses_render_camera_basis() {
    let angles = [20.0, 30.0, 40.0];
    let camera_forward =
        camera_transform_vector_for_orientation(angles, [0.0, 1.0, 0.0]).expect("camera transform");
    let thing_forward =
        thing_transform_vector_for_orientation(angles, [0.0, 1.0, 0.0]).expect("thing transform");

    assert!(
        camera_forward
            .into_iter()
            .zip(thing_forward)
            .any(|(camera, thing)| (camera - thing).abs() > 0.001),
        "camera and thing Euler paths must remain distinct"
    );
}

#[test]
fn thing_orientation_matrix_matches_gimbal_lock_folding() {
    let positive = thing_orientation_degrees_from_mat34(thing_mat34_from_orientation_degrees([
        90.0, 25.0, 35.0,
    ]));
    assert!((positive[0] - 90.0).abs() < 0.0001);
    assert!((positive[1] - 60.0).abs() < 0.0001);
    assert!(positive[2].abs() < 0.0001);

    let negative = thing_orientation_degrees_from_mat34(thing_mat34_from_orientation_degrees([
        -90.0, 25.0, 35.0,
    ]));
    assert!((negative[0] + 90.0).abs() < 0.0001);
    assert!((negative[1] + 10.0).abs() < 0.0001);
    assert!(negative[2].abs() < 0.0001);
}

#[test]
fn thing_rotational_velocity_uses_matrix_composition() {
    let orientation =
        integrate_game_thing_rotational_velocity([0.0, 0.0, 0.0], [10.0, 20.0, 30.0], 0.5);
    for (actual, expected) in orientation
        .into_iter()
        .zip([4.9238496, 10.037423, 14.129615])
    {
        assert!((actual - expected).abs() < 0.0002, "{actual} != {expected}");
    }
}

#[test]
fn thing_forward_orientation_matches_projectile_basis_builder() {
    assert_eq!(
        thing_orientation_for_forward([0.0, 1.0, 0.0]),
        Some([0.0, 0.0, -0.0])
    );

    let right = thing_orientation_for_forward([1.0, 0.0, 0.0]).expect("right");
    assert!(right[0].abs() < 0.0001);
    assert!(right[1].abs() < 0.0001);
    assert!((right[2] + 90.0).abs() < 0.0001);

    let up = thing_orientation_for_forward([0.0, 0.0, 1.0]).expect("up");
    assert!((up[0] - 90.0).abs() < 0.0001);
    assert!(up[1].abs() < 0.0001);
    assert!(up[2].abs() < 0.0001);

    assert_eq!(thing_orientation_for_forward([0.0; 3]), None);
}

#[test]
fn thing_orientation_transforms_projectile_fire_offset() {
    let transformed = thing_transform_vector_for_orientation([0.0, 0.0, -90.0], [0.0, 10.0, 0.0])
        .expect("finite transform");
    assert!((transformed[0] - 10.0).abs() < 0.0001);
    assert!(transformed[1].abs() < 0.0001);
    assert!(transformed[2].abs() < 0.0001);
    assert_eq!(
        thing_transform_vector_for_orientation([f32::NAN, 0.0, 0.0], [1.0; 3]),
        None,
    );
}

fn test_bone(rest_translate: [f32; 3], rest_matrix_inverse: [f32; 12], parent_id: i16) -> NodBone {
    NodBone {
        rest_translate: re_core::Vec3::from(rest_translate),
        rest_matrix_inverse: re_core::Mat34 {
            values: rest_matrix_inverse,
        },
        sibling_id: -1,
        child_id: -1,
        parent_id,
    }
}

fn not_modifier_string(modifier_type: u32, value: &str) -> NotModifier {
    let mut payload = [0u8; 0x20];
    let bytes = value.as_bytes();
    let len = bytes.len().min(payload.len().saturating_sub(1));
    payload[..len].copy_from_slice(&bytes[..len]);
    NotModifier {
        modifier_type,
        payload,
        payload_string: value.to_owned(),
    }
}

#[test]
fn orientation_rotation_between_turns_one_orientation_into_another() {
    let from = [0.0, -90.0, 90.0];
    let to = [20.0, 10.0, -35.0];
    let rotation = crate::thing_orientation_rotation_between(from, to);
    for local in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
        let via_from = thing_transform_vector_for_orientation(from, local).unwrap();
        let rotated = thing_transform_vector_for_orientation(rotation, via_from).unwrap();
        let direct = thing_transform_vector_for_orientation(to, local).unwrap();
        for (a, b) in rotated.into_iter().zip(direct) {
            assert!((a - b).abs() < 1e-4, "{rotated:?} != {direct:?}");
        }
    }
    let reached = crate::thing_orientation_after_rotation(from, rotation);
    for local in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
        let a = thing_transform_vector_for_orientation(reached, local).unwrap();
        let b = thing_transform_vector_for_orientation(to, local).unwrap();
        for (x, y) in a.into_iter().zip(b) {
            assert!((x - y).abs() < 1e-4);
        }
    }
}

#[test]
fn yaw_only_orientation_changes_stay_a_plain_angle_difference() {
    assert_eq!(
        crate::thing_orientation_rotation_between([0.0, 0.0, 170.0], [0.0, 0.0, -170.0]),
        [0.0, 0.0, 20.0]
    );
    assert_eq!(
        crate::thing_orientation_after_rotation([0.0, 0.0, 30.0], [0.0, 0.0, 15.0]),
        [0.0, 0.0, 45.0]
    );
}

#[test]
fn things_play_only_idle_and_ambient_motions_by_themselves() {
    let motion = |mode: &str| re_formats::MotionEntry {
        mode: mode.to_owned(),
        animation_name: format!("{mode}.nad"),
        flags: 0,
    };
    let motion_set = |motions: Vec<re_formats::MotionEntry>| MotionSet {
        name: "prop".to_owned(),
        motions,
        tags: Vec::new(),
        mouths: Vec::new(),
    };

    let sheet = motion_set(vec![motion("special9")]);
    let selected = select_default_motion(&sheet).expect("a motion to pose with");
    assert_eq!(selected.mode, "special9");
    assert!(!motion_plays_by_itself(&selected.mode));

    let chest = motion_set(vec![motion("deathslow"), motion("deathquick")]);
    let selected = select_default_motion(&chest).expect("a motion to pose with");
    assert!(!motion_plays_by_itself(&selected.mode));

    let flag = motion_set(vec![motion("create")]);
    let selected = select_default_motion(&flag).expect("the flag's motion");
    assert!(motion_plays_by_itself(&selected.mode));

    let actor = motion_set(vec![motion("walk"), motion("Stand")]);
    let selected = select_default_motion(&actor).expect("the idle motion");
    assert_eq!(selected.mode, "Stand");
    assert!(motion_plays_by_itself(&selected.mode));
}

#[test]
fn camera_sees_eighty_degrees_across_the_four_by_three_frame() {
    use crate::camera::vertical_fov_for_aspect;
    let horizontal =
        |aspect: f32| 2.0 * ((vertical_fov_for_aspect(aspect) * 0.5).tan() * aspect).atan();
    // Wider windows keep the frame's height of view and see more to the sides.
    for aspect in [4.0 / 3.0, 16.0 / 9.0, 21.0 / 9.0] {
        assert!((vertical_fov_for_aspect(aspect).to_degrees() - 64.366).abs() < 0.01);
    }
    assert!((horizontal(4.0 / 3.0).to_degrees() - 80.0).abs() < 1e-3);
    assert!(horizontal(16.0 / 9.0).to_degrees() > 96.0);
    // Narrower windows keep the frame's width of view.
    assert!((horizontal(1.0).to_degrees() - 80.0).abs() < 1e-3);
}

#[test]
fn the_world_is_seen_in_the_part_of_the_screen_panes_and_the_status_bar_leave_free() {
    use crate::camera::{CameraViewHalf, SceneDebugCamera};
    let mut camera = SceneDebugCamera::from_bounds(None);
    camera.target = [0.0, 0.0, 0.0];
    camera.up_direction = None;
    camera.yaw_radians = std::f32::consts::PI;
    camera.pitch_radians = 0.0;
    camera.distance = 100.0;
    let eye = glam::Vec3::from_array(camera.eye_position());
    let forward = glam::Vec3::from_array(camera.forward_direction());
    let right = forward.cross(glam::Vec3::Z).normalize();
    let ndc = |camera: &SceneDebugCamera, point: glam::Vec3| {
        let clip = glam::Mat4::from_cols_array_2d(&camera.view_projection_matrix(640, 480))
            * point.extend(1.0);
        glam::Vec2::new(clip.x / clip.w, clip.y / clip.w)
    };
    let ahead = eye + forward * 50.0;
    // Twenty degrees to the right: the edge of a half's forty-degree view.
    let edge = eye + (forward + right * 20f32.to_radians().tan()) * 50.0;
    let above = eye + (forward + glam::Vec3::Z * 0.3) * 50.0;

    camera.view_half = Some(CameraViewHalf::Left);
    assert!((ndc(&camera, ahead) - glam::Vec2::new(-0.5, 0.0)).length() < 1e-4);
    assert!((ndc(&camera, edge).x - 0.0).abs() < 1e-4);
    let left_above = ndc(&camera, above).y;

    camera.view_half = Some(CameraViewHalf::Right);
    assert!((ndc(&camera, ahead) - glam::Vec2::new(0.5, 0.0)).length() < 1e-4);
    assert!((ndc(&camera, edge).x - 1.0).abs() < 1e-4);

    // Up and down the view is a little closer than the full screen's, as it is across.
    camera.view_half = None;
    let full_above = ndc(&camera, above).y;
    let full_scale = 1.0 / 40f32.to_radians().tan();
    let half_scale = 1.0 / 20f32.to_radians().tan() * 0.5;
    assert!((left_above / full_above - half_scale / full_scale).abs() < 1e-3);

    // Above the status bar the view's centre rises to the middle of the 364 rows over it, at
    // the same scale.
    camera.above_status_bar = true;
    let centre = 1.0 - 364.0 / 480.0;
    assert!((ndc(&camera, ahead) - glam::Vec2::new(0.0, centre)).length() < 1e-4);
    assert!((ndc(&camera, above).y - centre - full_above).abs() < 1e-4);
    assert_eq!(camera.view_rect(640, 480), Some([0, 0, 640, 364]));
    camera.view_half = Some(CameraViewHalf::Right);
    assert_eq!(camera.view_rect(640, 480), Some([320, 0, 320, 364]));
    assert!((ndc(&camera, ahead) - glam::Vec2::new(0.5, centre)).length() < 1e-4);
    camera.view_half = None;
    camera.above_status_bar = false;
    assert_eq!(camera.view_rect(640, 480), None);
}

#[test]
fn render_settings_come_from_the_render_section() {
    let settings = re_config::Settings::parse(
        "[render]\ngamma=3333B33F58\nshadowMaxDist=0080BB4580\n[renderCustom]\ngamma=0000803FBF\n",
    );
    assert!((render_gamma(&settings).unwrap() - 1.4).abs() < 0.0001);
    assert_eq!(
        render_nonnegative_float(&settings, "shadowMaxDist"),
        Some(6000.0)
    );
    let negative = re_config::Settings::parse("[render]\nshadowMaxDist=000080BF00\n");
    assert_eq!(render_nonnegative_float(&negative, "shadowMaxDist"), None);
}

#[test]
fn player_profile_stats_lay_over_template_stats() {
    let profile = re_formats::parse_npc(
        b"strength 0 100 130\nwits 25 100 20\nbloodpool 0 1000 100\nblood 0 1000 150\n\
          manapool 0 1000 110\nmana 0 100 110\nsoak_cold 7\n",
    );
    let mut base_stat_bits = vec![
        (0, 20.0f32.to_bits()),
        (6, 80.0f32.to_bits()),
        (11, 20.0f32.to_bits()),
    ];
    let mut soak_bits = [0; 10];
    apply_player_profile_stats(&profile, &mut base_stat_bits, &mut soak_bits);
    let stats = base_stat_bits
        .iter()
        .map(|&(stat, bits)| (stat, f32::from_bits(bits)))
        .collect::<Vec<_>>();
    assert_eq!(
        stats,
        vec![
            (0, 100.0),
            (5, 25.0),
            (6, 100.0),
            (11, 20.0),
            (16, 100.0),
            (17, 110.0),
            (18, 110.0),
        ]
    );
    assert_eq!(soak_bits[7], 7.0f32.to_bits());
}

#[test]
fn player_template_move_speeds_fall_back_to_walking_for_running() {
    let files = vec![re_formats::NotTemplateFile {
        name: "test".to_owned(),
        magic: 0,
        version: 1,
        templates: vec![
            re_formats::NotTemplate {
                name: "walker".to_owned(),
                modifier_offset: 0,
                modifiers: vec![
                    not_modifier_u32(MOD_THING_TYPE, THING_TYPE_PLAYER),
                    not_modifier_u32(MOD_ACTOR_WALK_SPEED, 115.0f32.to_bits()),
                ],
            },
            re_formats::NotTemplate {
                name: "runner".to_owned(),
                modifier_offset: 0,
                modifiers: vec![
                    not_modifier_u32(MOD_THING_TYPE, THING_TYPE_PLAYER),
                    not_modifier_u32(MOD_ACTOR_WALK_SPEED, 115.0f32.to_bits()),
                    not_modifier_u32(MOD_ACTOR_RUN_SPEED, 250.0f32.to_bits()),
                ],
            },
        ],
    }];
    let provider = AssetProvider::new();
    let mut cache = RenderSceneBuildCache {
        template_files: Some(files.into()),
        ..RenderSceneBuildCache::default()
    };
    assert_eq!(
        cache.actor_template_move_speeds(&provider, "Runner"),
        Some((115.0, 250.0))
    );
    assert_eq!(
        cache.actor_template_move_speeds(&provider, "walker"),
        Some((115.0, 115.0))
    );
    assert_eq!(cache.actor_template_move_speeds(&provider, "missing"), None);
}

#[test]
fn a_weapon_without_a_set_reach_strikes_from_its_default_reach() {
    let files = [re_formats::NotTemplateFile {
        name: "test".to_owned(),
        magic: 0,
        version: 1,
        templates: vec![re_formats::NotTemplate {
            name: "claw".to_owned(),
            modifier_offset: 0,
            modifiers: vec![
                not_modifier_u32(MOD_THING_TYPE, THING_TYPE_WEAPON),
                not_modifier_u32(MOD_WEAPON_ATTACK1_RANGE_FAR, 70.0_f32.to_bits()),
            ],
        }],
    }];

    let stats = weapon_template_combat_stats_from_templates(&files, "claw")
        .expect("weapon stats")
        .expect("weapon template");

    assert_eq!(stats.range_far, Some(50.0));
    assert_eq!(stats.range_near, Some(20.0));
    assert_eq!(stats.attack_modes[0].range_far, Some(50.0));
    assert_eq!(stats.attack_modes[1].range_far, Some(70.0));
    assert_eq!(stats.attack_modes[1].range_near, Some(20.0));
}

#[test]
fn an_item_a_player_was_made_with_keeps_the_guid_it_took() {
    use crate::templates::{MadeFirst, ThingGuids};
    let instance = crate::RenderSceneInstance {
        made_first: vec![MadeFirst::Item(Some(0)), MadeFirst::UnarmedWeapon],
        weapon_overlay: false,
        thing_index: 4,
        thing_guid: 5,
        template_name: None,
        actor_npc_reference: None,
        display_name_key: None,
        thing_type: None,
        thing_flags: None,
        collide_type: 0,
        collide_radius_bits: 0,
        collide_height_bits: 0,
        proximity_radius_bits: 0,
        container_flags: 0,
        container_health_bits: 0,
        treasure_class: None,
        actor_health_bits: None,
        actor_max_health_bits: None,
        actor_walk_speed_bits: None,
        actor_run_speed_bits: None,
        actor_base_stat_bits: Vec::new(),
        actor_soak_bits: [0; 10],
        actor_archetype: None,
        actor_flags: None,
        actor_experience: None,
        model_name: None,
        model_loaded: false,
        model_materials: Vec::new(),
        head_model_name: None,
        head_motion_set_name: None,
        head_drawable_index: None,
        embedded_static_materials: Vec::new(),
        motion_set_name: None,
        drawable_index: None,
        render_flags_defined: false,
        model_flags_defined: false,
        frame_count: 0,
        first_frame_position: None,
        first_frame_aux_vector: None,
        sector_links: vec![9],
        surface_values: Vec::new(),
    };
    let item = RenderSceneStartingItemPlan {
        actor_guid: 5,
        guid: None,
        template_name: "broadsword".to_owned(),
        slot_name: "equip".to_owned(),
        slot_code: 0,
        equip_slot_mask: 0,
        icon_size_code: None,
        weapon_attack_flags: [0; 2],
        thing_type: Some(5),
        item_category: 0,
        item_subtype: 0,
        item_flags: 0,
        charges: 0,
        item_value: 0,
        item_sell_mask: 0,
        use_effect_name: None,
        use_effect_level: 0,
        read_text_name: None,
        requirements: Default::default(),
        requirement_count: 0,
        effects: Vec::new(),
        grid_cell: None,
    };
    let mut plan = RenderScenePlan {
        instances: vec![instance],
        starting_items: vec![item],
        ..Default::default()
    };
    let mut guids = ThingGuids::default();
    guids.set_made(
        4,
        vec![
            (MadeFirst::Item(Some(0)), 36),
            (MadeFirst::UnarmedWeapon, 37),
        ],
    );
    guids.insert(4, 38);
    plan.renumber_things(&guids);
    assert_eq!(plan.instances[0].thing_guid, 38);
    assert_eq!(plan.starting_items[0].actor_guid, 38);
    assert_eq!(plan.starting_items[0].guid, Some(36));
}

#[test]
fn solid_materials_hide_the_back_of_faces() {
    let plain = crate::RenderModelMaterialPlan {
        material_slot: None,
        name: "coat".to_owned(),
        definition_loaded: true,
        implied_from_tga: true,
        texture_names: Vec::new(),
        pass_sources: Vec::new(),
        default_slide_uv_bits: [0; 2],
        texture_count: 0,
        pass_count: 0,
        num_frames: 0,
        page_flip_ms: 0,
        glow_ramp_style: 0,
        flicker_style: 0,
        fully_lit: false,
        add_blend: false,
        sub_blend: false,
        alpha_test: false,
        masked: false,
        two_sided: false,
        one_sided: false,
    };
    let shows = |material: &crate::RenderModelMaterialPlan, alpha| {
        super::materials::shows_front_faces_only(material, || alpha)
    };
    assert!(shows(&plain, false));
    assert!(!shows(&plain, true));
    let mut lining = plain.clone();
    lining.two_sided = true;
    assert!(!shows(&lining, false));
    let mut leaves = lining.clone();
    leaves.masked = true;
    assert!(shows(&leaves, true));
    let mut flame = plain;
    flame.add_blend = true;
    assert!(!shows(&flame, false));
}
