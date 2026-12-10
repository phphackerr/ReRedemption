use super::*;
use crate::codex::scene::{
    CodexSceneConstructorArg, CodexSceneScriptBinding, CodexSceneScriptPlan, CodexSceneScriptSource,
};

#[test]
fn player_experience_tracks_unspent_and_total_pools() {
    let mut world = RuntimeWorldState::default();
    world.seed_thing_kind(10, RuntimeThingKind::Player);

    world.apply_command(&RuntimeWorldCommand::PlayerAwardExperience {
        player_guid: 10,
        xp: 25,
    });
    world.apply_command(&RuntimeWorldCommand::PlayerAwardExperience {
        player_guid: 10,
        xp: 100_000_000,
    });

    let player = world.players.get(&10).expect("player");
    assert_eq!(player.experience_awards, vec![25, 100_000_000]);
    assert_eq!(player.unspent_experience, PLAYER_EXPERIENCE_MAX);
    assert_eq!(player.total_experience_awarded, PLAYER_EXPERIENCE_MAX);
}

#[test]
fn actor_stat_commands_keep_current_and_base_arrays_independent() {
    let mut world = RuntimeWorldState::default();
    world.seed_thing_kind(22, RuntimeThingKind::Actor);
    world.apply_command(&RuntimeWorldCommand::ActorSetStat {
        actor_guid: 22,
        stat: 6,
        old_stat_bits: 80.0f32.to_bits(),
        new_stat_bits: 30.0f32.to_bits(),
    });
    world.apply_command(&RuntimeWorldCommand::ActorSetBaseStat {
        actor_guid: 22,
        stat: 6,
        old_stat_bits: 80.0f32.to_bits(),
        new_stat_bits: 100.0f32.to_bits(),
    });

    let actor = world.actor(22).expect("actor");
    assert_eq!(actor.stat_bits.get(&6), Some(&30.0f32.to_bits()));
    assert_eq!(actor.base_stat_bits.get(&6), Some(&100.0f32.to_bits()));
}

#[test]
fn party_experience_awards_each_live_party_player_and_skips_dead_players() {
    let mut world = RuntimeWorldState::default();
    for guid in [10, 11, 12] {
        world.seed_thing_kind(guid, RuntimeThingKind::Player);
        world.apply_command(&RuntimeWorldCommand::PlayerAddToParty { player_guid: guid });
    }
    world.actors.get_mut(&12).expect("dead actor").flags |= THING_AF_DEAD;

    world.apply_command(&RuntimeWorldCommand::PlayerAwardPartyExperience { xp: -50 });

    assert_eq!(world.party_xp_awards, vec![-50]);
    for guid in [10, 11] {
        let player = world.players.get(&guid).expect("live party player");
        assert_eq!(player.experience_awards, vec![50]);
        assert_eq!(player.unspent_experience, 50);
        assert_eq!(player.total_experience_awarded, 50);
    }
    let dead = world.players.get(&12).expect("dead party player");
    assert!(dead.experience_awards.is_empty());
    assert_eq!(dead.unspent_experience, 0);
    assert_eq!(dead.total_experience_awarded, 0);
}

#[test]
fn player_party_mode_command_tracks_per_slot_mode() {
    let mut world = RuntimeWorldState::default();
    world.seed_thing_kind(10, RuntimeThingKind::Player);
    world.apply_command(&RuntimeWorldCommand::PlayerAddToParty { player_guid: 10 });
    assert_eq!(
        world.players.get(&10).map(|player| player.party_mode),
        Some(1)
    );

    world.apply_command(&RuntimeWorldCommand::PlayerSetPartyMode {
        player_guid: 10,
        old_mode: 1,
        new_mode: 0,
    });
    assert_eq!(
        world.players.get(&10).map(|player| player.party_mode),
        Some(0)
    );

    world.apply_command(&RuntimeWorldCommand::PlayerSetPartyMode {
        player_guid: 10,
        old_mode: 0,
        new_mode: 9,
    });
    assert_eq!(
        world.players.get(&10).map(|player| player.party_mode),
        Some(0)
    );
}

#[test]
fn player_discipline_pane_navigation_defaults_match_bytes() {
    let mut world = RuntimeWorldState::default();
    world.seed_thing_kind(10, RuntimeThingKind::Player);
    world.apply_command(&RuntimeWorldCommand::PlayerAddToParty { player_guid: 10 });
    let player = world.players.get(&10).expect("seeded player");
    assert_eq!(player.discipline_pane_group_index, 0);
    assert_eq!(player.discipline_pane_tab_offset, 0);
}

#[test]
fn seeded_thing_flags_are_replaced_by_full_runtime_flag_word() {
    let mut world = RuntimeWorldState::default();
    world.seed_thing_flags(20, 0x10040);
    assert_eq!(world.thing(20).map(|thing| thing.flags), Some(0x10040));
    world.apply_command(&RuntimeWorldCommand::ThingSetFlags {
        thing_guid: 20,
        old_flags: 0x10040,
        new_flags: 0x100c0,
        changed_flags: 0x80,
    });
    assert_eq!(world.thing(20).map(|thing| thing.flags), Some(0x100c0));
}

#[test]
fn thing_set_expire_time_preserves_absolute_game_time() {
    let mut world = RuntimeWorldState::default();
    world.apply_command(&RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 20,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world.apply_command(&RuntimeWorldCommand::ThingSetExpireTime {
        thing_guid: 20,
        old_expire_time: 0,
        new_expire_time: 4321,
    });

    assert_eq!(
        world.thing(20).map(|thing| thing.expire_time_ms),
        Some(4321)
    );
}

#[test]
fn thing_spawn_inherits_owner_position_and_orientation() {
    let mut world = RuntimeWorldState::default();
    world.seed_thing_kind(10, RuntimeThingKind::Actor);
    let owner_position = [116.0f32.to_bits(), 196.0f32.to_bits(), 0.0f32.to_bits()];
    let owner_orientation = [0.0f32.to_bits(), 0.0f32.to_bits(), 90.0f32.to_bits()];
    let owner = world.things.get_mut(&10).expect("owner thing");
    owner.position_bits = Some(owner_position);
    owner.orientation_bits = Some(owner_orientation);

    world.apply_command(&RuntimeWorldCommand::ThingSpawn {
        owner_guid: 10,
        spawned_guid: 20,
        template_name: Some(100),
        near_distance_bits: None,
        near_flags: None,
    });

    let spawned = world.thing(20).expect("spawned thing");
    assert_eq!(spawned.position_bits, Some(owner_position));
    assert_eq!(spawned.orientation_bits, Some(owner_orientation));
}

#[test]
fn thing_remove_command_sets_remove_flag_word() {
    let mut world = RuntimeWorldState::default();
    world.apply_command(&RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 20,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world.seed_thing_flags(20, 0x40);
    world.apply_command(&RuntimeWorldCommand::ThingRemove { thing_guid: 20 });

    let thing = world.thing(20).expect("removed thing");
    assert!(thing.removed);
    assert_eq!(thing.flags, 0x40 | THING_FLAG_REMOVE);
    assert!(world.removed_thing_guids.contains(&20));
}

#[test]
fn actor_remove_effect_by_name_only_removes_first_matching_instance() {
    let mut world = RuntimeWorldState::default();
    world.seed_thing_kind(20, RuntimeThingKind::Actor);
    for effect_guid in [10, 11] {
        world.apply_command(&RuntimeWorldCommand::ActorAddEffect {
            actor_guid: 20,
            effect_guid,
            effect_name: Some(100),
            duration: 5000,
            level: 0,
            creator_guid: 7,
            flags: 0,
            weapon_guid: 0,
            weapon_value_bits: 0.0f32.to_bits(),
        });
    }

    world.apply_command(&RuntimeWorldCommand::ActorRemoveEffect {
        actor_guid: 20,
        effect_guid: 0,
        effect_name: Some(100),
    });

    let actor = world.actor(20).expect("actor");
    assert_eq!(actor.effects.len(), 1);
    assert_eq!(actor.effects[0].effect_guid, 11);
}

#[test]
fn actor_expand_effect_updates_duration_with_append_and_replace_modes() {
    let mut world = RuntimeWorldState::default();
    world.seed_thing_kind(20, RuntimeThingKind::Actor);
    world.apply_command(&RuntimeWorldCommand::ActorAddEffect {
        actor_guid: 20,
        effect_guid: 10,
        effect_name: Some(100),
        duration: 1000,
        level: 0,
        creator_guid: 7,
        flags: 0,
        weapon_guid: 0,
        weapon_value_bits: 0.0f32.to_bits(),
    });

    world.apply_command(&RuntimeWorldCommand::ActorExpandEffect {
        actor_guid: 20,
        effect_guid: 10,
        duration: 500,
        append_duration: true,
    });
    assert_eq!(world.actor(20).unwrap().effects[0].duration, 1500);

    world.apply_command(&RuntimeWorldCommand::ActorExpandEffect {
        actor_guid: 20,
        effect_guid: 10,
        duration: 250,
        append_duration: false,
    });
    assert_eq!(world.actor(20).unwrap().effects[0].duration, 250);
}

#[test]
fn applies_thing_and_actor_commands() {
    let mut world = RuntimeWorldState::default();
    world.apply_commands(
        [
            RuntimeWorldCommand::ThingSpawn {
                owner_guid: 10,
                spawned_guid: 20,
                template_name: Some(100),
                near_distance_bits: Some(2.0f32.to_bits()),
                near_flags: Some(7),
            },
            RuntimeWorldCommand::ThingSetPosition {
                thing_guid: 20,
                position_array: Some(200),
                position_bits: Some([1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()]),
            },
            RuntimeWorldCommand::ThingAllocateFrames {
                thing_guid: 20,
                old_frame_count: 0,
                new_frame_count: 2,
            },
            RuntimeWorldCommand::ThingSetFramePosition {
                thing_guid: 20,
                frame_num: 1,
                position_array: Some(201),
                position_bits: Some([4.0f32.to_bits(), 5.0f32.to_bits(), 6.0f32.to_bits()]),
            },
            RuntimeWorldCommand::ThingSetFrameOrientation {
                thing_guid: 20,
                frame_num: 1,
                orientation_array: Some(202),
                orientation_bits: Some([10.0f32.to_bits(), 20.0f32.to_bits(), 30.0f32.to_bits()]),
            },
            RuntimeWorldCommand::ThingPlayMotionSetMode {
                thing_guid: 20,
                motion_set_mode: 3,
                motion: true,
                speed_bits: 1.0f32.to_bits(),
            },
            RuntimeWorldCommand::ThingStopMotion { thing_guid: 20 },
            RuntimeWorldCommand::ThingStopAction { thing_guid: 20 },
            RuntimeWorldCommand::ThingSetAnimationsFrozen {
                thing_guid: 20,
                old_state: false,
                new_state: true,
            },
            RuntimeWorldCommand::ThingFireProjectileAtThing {
                owner_guid: 10,
                projectile_guid: 21,
                template_name: Some(101),
                target_guid: 31,
                fire_offset_array: Some(202),
                fire_offset_bits: Some([1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()]),
            },
            RuntimeWorldCommand::ProjectileSetFlags {
                projectile_guid: 21,
                old_flags: 0,
                new_flags: 2,
                changed_flags: 2,
            },
            RuntimeWorldCommand::ProjectileSetDamage {
                projectile_guid: 21,
                old_damage: 0,
                new_damage: 37,
            },
            RuntimeWorldCommand::ProjectileSetDamageType {
                projectile_guid: 21,
                old_damage_type: -1,
                new_damage_type: 4,
            },
            RuntimeWorldCommand::ProjectileSetOwner {
                projectile_guid: 21,
                old_owner_guid: 10,
                new_owner_guid: 12,
            },
            RuntimeWorldCommand::ActorSetHealth {
                actor_guid: 30,
                old_health_bits: 100.0f32.to_bits(),
                new_health_bits: 25.0f32.to_bits(),
            },
            RuntimeWorldCommand::ActorSetMaxHealth {
                actor_guid: 30,
                old_max_health_bits: 100.0f32.to_bits(),
                new_max_health_bits: 200.0f32.to_bits(),
            },
            RuntimeWorldCommand::ActorDamage {
                actor_guid: 31,
                old_health_bits: 100.0f32.to_bits(),
                new_health_bits: 88.0f32.to_bits(),
                damage_bits: 12.0f32.to_bits(),
                damage_type: 0,
                damager_guid: 30,
            },
            RuntimeWorldCommand::ActorActionAttack {
                actor_guid: 30,
                target_guid: 31,
                attack_mode: 2,
                control_mod: 3,
            },
            RuntimeWorldCommand::AiSetMainFlags {
                old_flags: 0,
                new_flags: 0x40000,
                changed_flags: 0x40000,
            },
            RuntimeWorldCommand::AiClearMainFlags {
                old_flags: 0x40000,
                new_flags: 0,
                changed_flags: 0x40000,
            },
            RuntimeWorldCommand::ActorAddEffectValue {
                actor_guid: 30,
                effect_guid: 301,
                effect_name: Some(300),
                duration: 0,
                value_bits: 8.0f32.to_bits(),
                creator_guid: 10,
                flags: 1,
                int_param: 2,
                float_param_bits: 3.0f32.to_bits(),
            },
        ]
        .iter(),
    );

    let thing = world.thing(20).expect("spawned thing state");
    assert_eq!(thing.owner_guid, Some(10));
    assert_eq!(thing.template_name, Some(100));
    assert_eq!(thing.position_array, Some(200));
    assert_eq!(
        thing.position_bits,
        Some([1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()])
    );
    assert_eq!(thing.frame_count, 2);
    assert_eq!(thing.frame_positions.get(&1), Some(&Some(201)));
    assert_eq!(
        thing.frame_position_bits.get(&1),
        Some(&[4.0f32.to_bits(), 5.0f32.to_bits(), 6.0f32.to_bits()])
    );
    assert_eq!(thing.frame_orientations.get(&1), Some(&Some(202)));
    assert_eq!(
        thing.frame_orientation_bits.get(&1),
        Some(&[10.0f32.to_bits(), 20.0f32.to_bits(), 30.0f32.to_bits()])
    );
    assert!(thing.stopped_motion);
    // Stopping the action only takes it off the model; the thing may still act.
    assert!(!thing.stopped_action);
    assert!(thing.animations_frozen);
    assert!(thing.motion.is_none());
    let projectile = world.thing(21).expect("projectile thing state");
    assert_eq!(projectile.kind, RuntimeThingKind::Projectile);
    assert_eq!(projectile.owner_guid, Some(12));
    assert_eq!(projectile.template_name, Some(101));
    assert_eq!(projectile.projectile_flags, 2);
    assert_eq!(projectile.projectile_damage, 37);
    assert_eq!(projectile.projectile_damage_type, 4);
    assert_eq!(
        world
            .thing(10)
            .expect("projectile owner state")
            .fired_projectiles,
        vec![RuntimeProjectileFireState {
            projectile_guid: 21,
            template_name: Some(101),
            target_guid: 31,
            target_position_array: None,
            target_position_bits: None,
            fire_offset_array: Some(202),
            fire_offset_bits: Some([1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits(),]),
        }]
    );

    let actor = world.actor(30).expect("actor state");
    assert_eq!(f32::from_bits(actor.health_bits), 25.0);
    assert_eq!(actor.target_guid, Some(31));
    assert_eq!(actor.mind_flags, 0);
    assert_eq!(world.ai_main_flags, 0);
    assert_eq!(
        actor.action_attack,
        Some(RuntimeActorActionAttackState {
            target_guid: 31,
            attack_mode: 2,
            control_mod: 3,
        })
    );
    assert_eq!(actor.effects.len(), 1);
    assert_eq!(
        actor.effects[0].payload,
        RuntimeActorEffectPayload::Value {
            value_bits: 8.0f32.to_bits(),
            int_param: 2,
            float_param_bits: 3.0f32.to_bits(),
        }
    );
    let damaged_actor = world.actor(31).expect("damaged actor state");
    assert_eq!(f32::from_bits(damaged_actor.health_bits), 88.0);
    let max_health_actor = world.actor(30).expect("max health actor state");
    assert_eq!(f32::from_bits(max_health_actor.max_health_bits), 200.0);
}

#[test]
fn applies_projectile_at_pos_target_and_offset_payloads() {
    let mut world = RuntimeWorldState::default();
    world.apply_command(&RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 10,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    let target = [40.0f32.to_bits(), 50.0f32.to_bits(), 60.0f32.to_bits()];
    let offset = [1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()];
    world.apply_command(&RuntimeWorldCommand::ThingFireProjectileAtPos {
        owner_guid: 10,
        projectile_guid: 21,
        template_name: Some(101),
        target_position_array: Some(201),
        target_position_bits: Some(target),
        fire_offset_array: Some(202),
        fire_offset_bits: Some(offset),
    });

    let projectile = world.thing(21).expect("projectile");
    assert_eq!(projectile.kind, RuntimeThingKind::Projectile);
    assert_eq!(projectile.owner_guid, Some(10));
    assert_eq!(projectile.template_name, Some(101));
    assert_eq!(
        world.thing(10).expect("owner").fired_projectiles.last(),
        Some(&RuntimeProjectileFireState {
            projectile_guid: 21,
            template_name: Some(101),
            target_guid: 0,
            target_position_array: Some(201),
            target_position_bits: Some(target),
            fire_offset_array: Some(202),
            fire_offset_bits: Some(offset),
        })
    );
}

#[test]
fn unowned_thing_spawn_keeps_runtime_owner_empty() {
    let mut world = RuntimeWorldState::default();
    world.apply_command(&RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 77,
        template_name: Some(101),
        near_distance_bits: None,
        near_flags: None,
    });

    let thing = world.thing(77).expect("spawned thing");
    assert_eq!(thing.owner_guid, None);
    assert_eq!(thing.template_name, Some(101));
}

#[test]
fn container_damage_honors_damageable_and_destroyed_bits() {
    let mut world = RuntimeWorldState::default();
    world.seed_thing_kind(80, RuntimeThingKind::Thing);
    world.seed_container_profile(80, 0, 100.0f32.to_bits());
    assert_eq!(world.damage_container(80, 25.0), Some(0.0));
    assert_eq!(
        world
            .thing(80)
            .map(|thing| f32::from_bits(thing.container_health_bits)),
        Some(100.0),
    );

    world.seed_container_profile(80, 0x02, 100.0f32.to_bits());
    assert_eq!(world.damage_container(80, 25.0), Some(75.0));
    assert_eq!(world.damage_container(80, 100.0), Some(-25.0));
    let container = world.thing(80).expect("container");
    assert_eq!(f32::from_bits(container.container_health_bits), -25.0);
    assert_ne!(container.container_flags & 0x01, 0);

    assert_eq!(world.damage_container(80, 10.0), Some(0.0));
    assert_eq!(
        world
            .thing(80)
            .map(|thing| f32::from_bits(thing.container_health_bits)),
        Some(-25.0),
    );
}

#[test]
fn thing_hit_sound_class_preserves_raw_modifier_value() {
    let mut world = RuntimeWorldState::default();
    world.seed_thing_kind(80, RuntimeThingKind::Thing);
    world.seed_thing_hit_sound_class(80, 8);
    assert_eq!(world.thing(80).map(|thing| thing.hit_sound_class), Some(8));
    world.seed_thing_hit_sound_class(80, 99);
    assert_eq!(world.thing(80).map(|thing| thing.hit_sound_class), Some(99));
}

#[test]
fn actor_armor_slots_follow_item_type_three_and_eight() {
    let mut world = RuntimeWorldState::default();
    world.seed_thing_kind(10, RuntimeThingKind::Actor);
    world.seed_actor_armor_slot(10, 30, 3, true);
    world.seed_actor_armor_slot(10, 80, 8, true);
    let actor = world.actor(10).expect("actor");
    assert_eq!(actor.secondary_armor_guid, Some(30));
    assert_eq!(actor.visible_armor_guid, Some(80));

    world.seed_actor_armor_slot(10, 31, 3, false);
    assert_eq!(
        world.actor(10).and_then(|actor| actor.secondary_armor_guid),
        Some(30)
    );
    world.seed_actor_armor_slot(10, 30, 3, false);
    world.seed_actor_armor_slot(10, 80, 8, false);
    let actor = world.actor(10).expect("actor");
    assert_eq!(actor.secondary_armor_guid, None);
    assert_eq!(actor.visible_armor_guid, None);
}

#[test]
fn actor_utility_slot_follows_item_type_ten() {
    let mut world = RuntimeWorldState::default();
    world.seed_thing_kind(10, RuntimeThingKind::Actor);
    world.seed_actor_utility_item_slot(10, 100, true);
    assert_eq!(
        world.actor(10).and_then(|actor| actor.utility_item_guid),
        Some(100)
    );
    world.seed_actor_utility_item_slot(10, 101, false);
    assert_eq!(
        world.actor(10).and_then(|actor| actor.utility_item_guid),
        Some(100)
    );
    world.seed_actor_utility_item_slot(10, 100, false);
    assert_eq!(
        world.actor(10).and_then(|actor| actor.utility_item_guid),
        None
    );
}

#[test]
fn actor_current_weapon_slot_follows_item_type_one() {
    let mut world = RuntimeWorldState::default();
    world.seed_thing_kind(10, RuntimeThingKind::Actor);
    world.seed_actor_weapon_slot(10, 101, true);
    assert_eq!(
        world.actor(10).and_then(|actor| actor.current_weapon_guid),
        Some(101)
    );
    world.seed_actor_weapon_slot(10, 102, false);
    assert_eq!(
        world.actor(10).and_then(|actor| actor.current_weapon_guid),
        Some(101)
    );
    world.seed_actor_weapon_slot(10, 101, false);
    assert_eq!(
        world.actor(10).and_then(|actor| actor.current_weapon_guid),
        None
    );
}

#[test]
fn clearing_actor_target_also_clears_pending_attack_action() {
    let mut world = RuntimeWorldState::default();
    world.apply_command(&RuntimeWorldCommand::ActorActionAttack {
        actor_guid: 30,
        target_guid: 31,
        attack_mode: 2,
        control_mod: 3,
    });
    assert!(
        world
            .actor(30)
            .and_then(|actor| actor.action_attack)
            .is_some()
    );

    world.apply_command(&RuntimeWorldCommand::ActorSetTarget {
        actor_guid: 30,
        target_guid: 0,
    });

    let actor = world.actor(30).expect("actor");
    assert_eq!(actor.target_guid, None);
    assert_eq!(actor.action_attack, None);
}

#[test]
fn applies_thing_shell_lifecycle_commands() {
    let mut world = RuntimeWorldState::default();
    world.apply_command(&RuntimeWorldCommand::ThingSetShell {
        thing_guid: 20,
        material_name: Some(100),
        flags: 3,
        start_alpha_bits: 0.25f32.to_bits(),
        end_alpha_bits: 0.75f32.to_bits(),
        ramp_time_bits: 1.5f32.to_bits(),
        scale_bits: 2.0f32.to_bits(),
    });

    let thing = world.thing(20).expect("thing state");
    assert_eq!(
        thing.shell,
        Some(RuntimeShellState {
            material_name: Some(100),
            flags: 3,
            start_alpha_bits: 0.25f32.to_bits(),
            end_alpha_bits: 0.75f32.to_bits(),
            ramp_time_bits: 1.5f32.to_bits(),
            scale_bits: 2.0f32.to_bits(),
        })
    );

    world.apply_command(&RuntimeWorldCommand::ThingEndShell { thing_guid: 20 });

    let thing = world.thing(20).expect("thing state");
    assert!(thing.shell.is_none());
}

#[test]
fn applies_item_flag_commands() {
    let mut world = RuntimeWorldState::default();
    world.apply_command(&RuntimeWorldCommand::ItemSetFlags {
        item_guid: 40,
        old_flags: 0,
        new_flags: 0x0020_0000,
        changed_flags: 0x0020_0000,
    });
    assert_eq!(world.item_flags.get(&40), Some(&0x0020_0000));

    world.apply_command(&RuntimeWorldCommand::ItemClearFlags {
        item_guid: 40,
        old_flags: 0x0020_0000,
        new_flags: 0,
        changed_flags: 0x0020_0000,
    });
    assert!(!world.item_flags.contains_key(&40));
}

#[test]
fn seeds_starting_inventory_item_with_template_metadata() {
    let mut world = RuntimeWorldState::default();
    let effects = vec![
        RuntimeItemTemplateEffectState {
            name: "healBlood".to_owned(),
            level: -1,
            value_bits: 10.0f32.to_bits(),
            duration_ms: 0,
        },
        RuntimeItemTemplateEffectState {
            name: "healHealth".to_owned(),
            level: 2,
            value_bits: 0,
            duration_ms: 1000,
        },
    ];
    world.seed_starting_inventory_item(
        22,
        900_000,
        Some(2_000_001),
        RuntimeThingKind::Item,
        0x40,
        0x200,
        10,
        7,
        3,
        &effects,
    );

    let item = world.thing(900_000).expect("starting item");
    assert_eq!(item.kind, RuntimeThingKind::Item);
    assert_eq!(item.owner_guid, Some(22));
    assert_eq!(item.template_name, Some(2_000_001));
    assert_eq!(item.item_template_effects, effects);
    assert_eq!(item.item_inventory_slot_code, 0x200);
    assert_eq!(item.item_category, 10);
    assert_eq!(item.item_subtype, 7);
    assert_eq!(item.item_charges, 3);
    assert!(!item.in_world);
    assert_eq!(world.item_flags.get(&900_000), Some(&0x40));
    assert_eq!(world.actor(22).expect("owner").inventory, vec![900_000]);
}

#[test]
fn inventory_and_held_transitions_detach_items_without_destroying_them() {
    let mut world = RuntimeWorldState::default();
    world.apply_command(&RuntimeWorldCommand::ThingSpawn {
        owner_guid: 22,
        spawned_guid: 30,
        template_name: Some(100),
        near_distance_bits: None,
        near_flags: None,
    });
    assert!(world.thing(30).expect("spawned item").in_world);

    world.apply_command(&RuntimeWorldCommand::ActorHoldItem {
        actor_guid: 22,
        item_guid: 30,
    });
    let held = world.thing(30).expect("held item");
    assert!(!held.in_world);
    assert!(!held.removed);
    assert!(!world.removed_thing_guids.contains(&30));

    world.apply_command(&RuntimeWorldCommand::ActorAddToInventory {
        actor_guid: 22,
        item_guid: 30,
    });
    world
        .thing_mut(30)
        .expect("inventory item")
        .item_inventory_slot_code = 0x400;
    let inventory = world.thing(30).expect("inventory item");
    assert!(!inventory.in_world);
    assert!(!inventory.removed);
    assert_eq!(world.actor(22).expect("actor").held_item_guid, None);
    assert_eq!(world.actor(22).expect("actor").inventory, vec![30]);

    world.apply_command(&RuntimeWorldCommand::ActorHoldItem {
        actor_guid: 22,
        item_guid: 30,
    });
    world.seed_actor_armor_slot(22, 30, 3, true);
    world.seed_actor_utility_item_slot(22, 30, true);
    assert_eq!(
        world.actor(22).expect("actor").secondary_armor_guid,
        Some(30)
    );
    assert_eq!(world.actor(22).expect("actor").utility_item_guid, Some(30));
    assert_eq!(world.actor(22).expect("actor").held_item_guid, Some(30));
    world.apply_command(&RuntimeWorldCommand::ActorRemoveFromInventory {
        actor_guid: 22,
        item_guid: 30,
    });
    assert_eq!(world.actor(22).expect("actor").held_item_guid, None);
    assert_eq!(world.actor(22).expect("actor").secondary_armor_guid, None);
    assert_eq!(world.actor(22).expect("actor").utility_item_guid, None);
    assert!(world.actor(22).expect("actor").inventory.is_empty());
    let detached = world.thing(30).expect("detached item");
    assert!(!detached.in_world);
    assert!(!detached.removed);
    assert_eq!(detached.item_inventory_slot_code, 0);

    world.apply_command(&RuntimeWorldCommand::ThingReturnToWorld { thing_guid: 30 });
    let returned = world.thing(30).expect("returned item");
    assert!(returned.in_world);
    assert!(!returned.removed);
}

#[test]
fn applies_thing_frame_lifecycle_commands() {
    let mut world = RuntimeWorldState::default();
    world.apply_command(&RuntimeWorldCommand::ThingAllocateFrames {
        thing_guid: 20,
        old_frame_count: 0,
        new_frame_count: 3,
    });
    world.apply_command(&RuntimeWorldCommand::ThingMoveToFrame {
        thing_guid: 20,
        frame_num: 2,
        speed_bits: 100.0f32.to_bits(),
    });

    let thing = world.thing(20).expect("frame thing state");
    assert_eq!(thing.frame_count, 3);
    assert_eq!(thing.current_frame, 0);
    assert_eq!(thing.goal_frame, 2);
    assert_eq!(
        thing.move_to_frame,
        Some(RuntimeMoveToFrameState {
            frame_num: 2,
            speed_bits: 100.0f32.to_bits(),
        })
    );

    // Stopping the thing, not its motion, halts its way along its frames.
    world.apply_command(&RuntimeWorldCommand::ThingStop { thing_guid: 20 });
    let thing = world.thing(20).expect("stopped frame thing state");
    assert_eq!(thing.goal_frame, thing.current_frame);
    assert!(thing.move_to_frame.is_none());

    world.apply_command(&RuntimeWorldCommand::ThingClearFrames {
        thing_guid: 20,
        old_frame_count: 3,
    });
    let thing = world.thing(20).expect("cleared frame thing state");
    assert_eq!(thing.frame_count, 0);
    assert_eq!(thing.current_frame, 0);
    assert_eq!(thing.goal_frame, 0);
}

#[test]
fn seed_actor_health_profile_bits_initializes_runtime_actor_health() {
    let mut world = RuntimeWorldState::default();
    world.seed_actor_health_profile_bits(42, 100.0f32.to_bits(), 350.0f32.to_bits());

    let actor = world.actor(42).expect("seeded actor state");
    assert_eq!(f32::from_bits(actor.health_bits), 100.0);
    assert_eq!(f32::from_bits(actor.max_health_bits), 350.0);
    assert_eq!(actor.base_soak_bits, [0; 10]);
    assert!(world.thing(42).is_some());
}

#[test]
fn applies_sequence_camera_and_global_commands() {
    let mut world = RuntimeWorldState::default();
    world.apply_commands(
        [
            RuntimeWorldCommand::ModelPreload {
                model_name: Some(11),
            },
            RuntimeWorldCommand::MaterialSetFrame {
                material: Some(12),
                frame: 3,
            },
            RuntimeWorldCommand::LightStyleSetEnabled {
                light_style: 4,
                enabled: true,
            },
            RuntimeWorldCommand::TeleportPartyToEntrance {
                actor_guid: 100,
                entrance_num: 5,
            },
            RuntimeWorldCommand::SequenceSetReviveLocation {
                location: 6,
                entrance: 7,
            },
            RuntimeWorldCommand::CameraFlash {
                flash_guid: 8,
                client_guid: 100,
                initial_bits: 0.0f32.to_bits(),
                target_bits: 255.0f32.to_bits(),
                fade_time_bits: 1.0f32.to_bits(),
                color: 0xffffff,
                bounce: true,
            },
            RuntimeWorldCommand::CameraFilter {
                filter_guid: 9,
                client_guid: 100,
                filter_time_bits: 2.0f32.to_bits(),
                color: 0x0080_80ff,
            },
            RuntimeWorldCommand::CameraClearAllEffects { client_guid: 100 },
        ]
        .iter(),
    );

    assert!(world.preloaded_models.contains(&Some(11)));
    assert_eq!(world.materials.get(&Some(12)).map(|m| m.frame), Some(3));
    assert_eq!(world.light_styles.get(&4), Some(&true));
    assert_eq!(
        world.sequence.last_party_teleport,
        Some(RuntimePartyTeleportState {
            kind: RuntimePartyTeleportKind::Entrance,
            actor_guid: 100,
            entrance_num: 5,
        })
    );
    assert_eq!(world.sequence.revive_location, Some((6, 7)));
    assert!(world.camera.effects.is_empty());
}

#[test]
fn applies_only_new_host_commands() {
    let commands = [RuntimeWorldCommand::MaterialSetFrame {
        material: Some(42),
        frame: 1,
    }];

    let mut world = RuntimeWorldState::default();
    world.apply_command_log(&commands);
    world.apply_command_log(&commands);

    assert_eq!(world.applied_command_count, 1);
    assert_eq!(world.materials.get(&Some(42)).map(|m| m.frame), Some(1));
}

#[test]
fn teleporter_creation_links_only_prop_endpoints_to_creator_guid() {
    let mut world = RuntimeWorldState::default();
    world.apply_command(&RuntimeWorldCommand::SequenceSetPortalLocation {
        location: 4,
        entrance: 9,
    });
    world.apply_command(&RuntimeWorldCommand::SequenceCreateTeleporter {
        creator_guid: 22,
        in_guid: 100,
        out_guid: 101,
        in_location: 4,
        out_location: 7,
        portal_entrance: 9,
        expire_time: 5000,
        flags: 3,
    });

    // Spawned template metadata is resolved by the shell after the command
    // log is applied, so prop linkage must survive that ordering.
    world.seed_thing_kind(100, RuntimeThingKind::Prop);
    world.seed_thing_kind(101, RuntimeThingKind::Thing);

    assert_eq!(
        world.thing(100).map(|thing| thing.prop_linked_guid),
        Some(22)
    );
    assert_eq!(world.sequence.portal_location, Some((4, 9)));
    assert_eq!(
        world.thing(101).map(|thing| thing.prop_linked_guid),
        Some(0)
    );
    assert_eq!(world.sequence.teleporter_destinations.get(&100), Some(&101));
    assert_eq!(world.sequence.teleporter_destinations.get(&101), Some(&100));
    assert_eq!(
        world.sequence.teleporter_destination_locations.get(&100),
        Some(&7)
    );
    assert_eq!(
        world.sequence.teleporter_destination_locations.get(&101),
        Some(&4)
    );
    assert_eq!(world.sequence.teleporter_directions.get(&100), Some(&false));
    assert_eq!(world.sequence.teleporter_directions.get(&101), Some(&true));
    assert_eq!(
        world.sequence.teleporter_portal_entrances.get(&100),
        Some(&9)
    );
    assert_eq!(world.sequence.teleporter_creator_guids.get(&100), Some(&22));
    assert_eq!(world.sequence.teleporter_flags.get(&100), Some(&3));
    assert_eq!(
        world.sequence.teleporter_expire_times.get(&100),
        Some(&5000)
    );

    world.apply_command(&RuntimeWorldCommand::SequenceActivateTeleporter {
        teleporter_guid: 100,
        paired_guid: 101,
        destination_location: 7,
        direction: false,
        player_guid: 7,
    });
    assert_eq!(
        world.sequence.last_teleporter_activation,
        Some((100, 101, 7, false, 7))
    );
    assert_eq!(world.sequence.teleporter_flags.get(&100), Some(&0x103));
    assert_eq!(world.sequence.teleporter_flags.get(&101), Some(&0x103));

    world.apply_command(&RuntimeWorldCommand::SequenceClearTeleporter {
        endpoint_guid: 100,
        paired_guid: 101,
    });
    assert!(!world.sequence.teleporter_destinations.contains_key(&100));
    assert!(!world.sequence.teleporter_destinations.contains_key(&101));
    assert!(!world.sequence.teleporter_flags.contains_key(&100));
    assert!(!world.sequence.teleporter_flags.contains_key(&101));
}

#[test]
fn seeds_scene_things_frames_and_constructor_kinds() {
    let plan = CodexSceneScriptPlan {
        scene_name: "sample".to_owned(),
        thing_count: 2,
        thing_frame_positions: vec![
            vec![[1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()]],
            Vec::new(),
        ],
        thing_frame_aux_vectors: vec![
            vec![[10.0f32.to_bits(), 20.0f32.to_bits(), 30.0f32.to_bits()]],
            Vec::new(),
        ],
        script_bindings: vec![CodexSceneScriptBinding {
            scene_name: "sample".to_owned(),
            thing_index: 0,
            thing_handle: 1,
            class_name: "SampleScript".to_owned(),
            source: CodexSceneScriptSource::CodexParam,
            constructor_descriptor: None,
            constructor_args: vec![CodexSceneConstructorArg::SceneThing {
                thing_index: 0,
                thing_handle: 1,
                class_name: "CodexPlayer".to_owned(),
            }],
            callbacks: Vec::new(),
        }],
        ..Default::default()
    };

    let world = RuntimeWorldState::from_scene_plan(&plan);

    assert_eq!(world.things.len(), 2);
    let player_thing = world.thing(1).expect("seeded player thing");
    assert_eq!(player_thing.kind, RuntimeThingKind::Player);
    assert_eq!(player_thing.frame_count, 1);
    assert_eq!(
        player_thing.frame_position_bits.get(&0),
        Some(&[1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()])
    );
    assert_eq!(
        player_thing.frame_orientation_bits.get(&0),
        Some(&[10.0f32.to_bits(), 20.0f32.to_bits(), 30.0f32.to_bits()])
    );
    assert!(world.player(1).is_some());
}

#[test]
fn thing_attach_state_is_stored_on_child_and_cleared_by_detach() {
    let mut world = RuntimeWorldState::default();
    world.apply_command(&RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 10,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world.apply_command(&RuntimeWorldCommand::ThingSpawn {
        owner_guid: 0,
        spawned_guid: 20,
        template_name: None,
        near_distance_bits: None,
        near_flags: None,
    });
    world.apply_command(&RuntimeWorldCommand::ThingAttach {
        thing_guid: 10,
        attach_guid: 20,
        attach_bone: 3,
        offset_array: None,
        offset_bits: Some([1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()]),
        flags: 1,
    });

    assert!(
        world
            .thing(10)
            .is_some_and(|thing| thing.attachment.is_none())
    );
    assert!(matches!(
        world.thing(20).and_then(|thing| thing.attachment),
        Some(RuntimeAttachmentState {
            attach_guid: 10,
            attach_bone: 3,
            flags: 1,
            ..
        })
    ));

    world.apply_command(&RuntimeWorldCommand::ThingDetach {
        thing_guid: 10,
        detach_guid: 20,
        autoremove: false,
    });
    assert!(
        world
            .thing(20)
            .is_some_and(|thing| thing.attachment.is_none())
    );
}

#[test]
fn an_action_shows_over_the_motion_until_it_is_stopped() {
    let play = |motion_set_mode: i32, motion: bool| RuntimeWorldCommand::ThingPlayMotionSetMode {
        thing_guid: 22,
        motion_set_mode,
        motion,
        speed_bits: 30.0f32.to_bits(),
    };
    let mut world = RuntimeWorldState::default();
    world.apply_command(&play(1, true));
    world.apply_command(&play(140, false));
    let thing = world.thing(22).expect("thing");
    assert_eq!(thing.motion.map(|motion| motion.motion_set_mode), Some(1));
    assert_eq!(thing.action.map(|action| action.motion_set_mode), Some(140));
    assert_eq!(
        thing.shown_motion().map(|shown| shown.motion_set_mode),
        Some(140)
    );

    // A motion played meanwhile goes underneath the action.
    world.apply_command(&play(3, true));
    let thing = world.thing(22).expect("thing");
    assert_eq!(
        thing.shown_motion().map(|shown| shown.motion_set_mode),
        Some(140)
    );

    world.apply_command(&RuntimeWorldCommand::ActorStopAction { actor_guid: 22 });
    let thing = world.thing(22).expect("thing");
    assert!(thing.action.is_none());
    assert_eq!(
        thing.shown_motion().map(|shown| shown.motion_set_mode),
        Some(3)
    );

    world.apply_command(&play(140, false));
    world.apply_command(&RuntimeWorldCommand::ThingStopAction { thing_guid: 22 });
    assert!(world.thing(22).expect("thing").action.is_none());

    // Stopping the motion leaves the action; stopping the thing halts only its movement.
    world.apply_command(&play(140, false));
    world.apply_command(&RuntimeWorldCommand::ThingStopMotion { thing_guid: 22 });
    let thing = world.thing(22).expect("thing");
    assert!(thing.motion.is_none());
    assert!(thing.action.is_some());
    world.apply_command(&play(1, true));
    world.apply_command(&RuntimeWorldCommand::ThingStop { thing_guid: 22 });
    let thing = world.thing(22).expect("thing");
    assert!(thing.motion.is_some() && thing.action.is_some());
    assert!(!thing.stopped_motion && !thing.stopped_action);
}
