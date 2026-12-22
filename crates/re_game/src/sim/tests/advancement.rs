//! Tests: character advancement: stat and discipline costs, spending and reverting.

use super::*;

#[test]
pub(crate) fn advancement_rows_and_cost_tiers_match_game() {
    assert_eq!(
        ADVANCEMENT_STAT_ROWS,
        [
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
        ]
    );
    assert_eq!(advancement_stat_cost(49.0), Some(196));
    assert_eq!(advancement_stat_cost(50.0), Some(250));
    assert_eq!(advancement_stat_cost(60.0), Some(360));
    assert_eq!(advancement_stat_cost(70.0), Some(560));
    assert_eq!(advancement_stat_cost(80.0), Some(800));
    assert_eq!(advancement_stat_cost(90.0), Some(1_350));
    assert!(!advancement_stat_enabled_for_archetype(10, 0));
    assert!(!advancement_stat_enabled_for_archetype(10, 1));
    assert!(advancement_stat_enabled_for_archetype(10, 2));
    assert!(advancement_stat_enabled_for_archetype(0, 0));
}

#[test]
pub(crate) fn advancement_groups_follow_authored_ndg_order_not_ndd_first_seen_order() {
    let definitions = re_formats::parse_ndd(
            b"Beta DGRP_B betaIcon - - 0x01 0 0.0 9999.0 0.0 0 100 10 10 10 10 10 1000 1000 1000 1000 1000 - - - - - -\n\
              Alpha DGRP_A alphaIcon - - 0x01 0 0.0 9999.0 0.0 0 100 10 10 10 10 10 1000 1000 1000 1000 1000 - - - - - -\n",
        )
        .definitions;
    let actor_disciplines = ["alpha".to_owned(), "beta".to_owned()]
        .into_iter()
        .collect::<BTreeSet<_>>();
    assert_eq!(
        advancement_discipline_group_order(
            &["dgrp_a".to_owned(), "dgrp_b".to_owned()],
            &definitions,
            &actor_disciplines,
        ),
        vec!["dgrp_a".to_owned(), "dgrp_b".to_owned()]
    );
    assert_eq!(
        advancement_discipline_group_order(&[], &definitions, &actor_disciplines),
        vec!["dgrp_b".to_owned(), "dgrp_a".to_owned()]
    );
    assert_eq!(
        discipline_pane_learned_names(vec![
            ("Locked".to_owned(), -1),
            ("LevelOne".to_owned(), 0),
            ("LevelFive".to_owned(), 4),
        ]),
        ["levelone".to_owned(), "levelfive".to_owned()]
            .into_iter()
            .collect::<BTreeSet<_>>()
    );
}

#[test]
pub(crate) fn player_status_uses_total_experience_boundaries() {
    assert_eq!(player_status_key(0, 4_999), Some("UI_STATUS_FLEDGELING"));
    assert_eq!(player_status_key(0, 5_000), Some("UI_STATUS_NEONATE"));
    assert_eq!(player_status_key(0, 10_000), Some("UI_STATUS_ANCILLAE"));
    assert_eq!(player_status_key(0, 50_000), Some("UI_STATUS_ELDER"));
    assert_eq!(player_status_key(0, 200_000), Some("UI_STATUS_METHUSELAH"));
    assert_eq!(player_status_key(1, 5_000), Some("UI_STATUS_GHOUL1"));
    assert_eq!(player_status_key(2, 50_000), Some("UI_STATUS_HUMAN3"));
    assert_eq!(player_status_key(3, 50_000), None);
}

#[test]
pub(crate) fn advancement_discipline_cost_matches_level_and_clan_multipliers() {
    assert_eq!(
        advancement_discipline_cost(500, 1_000, -1, false, 1.0),
        Some(500)
    );
    assert_eq!(
        advancement_discipline_cost(500, 1_000, -1, true, 1.0),
        Some(1_500)
    );
    assert_eq!(
        advancement_discipline_cost(500, 1_000, 0, false, 1.0),
        Some(699)
    );
    assert_eq!(
        advancement_discipline_cost(500, 1_000, 1, false, 1.0),
        Some(1_000)
    );
    assert_eq!(
        advancement_discipline_cost(500, 1_000, 2, false, 1.0),
        Some(2_000)
    );
    assert_eq!(
        advancement_discipline_cost(500, 1_000, 3, false, 1.0),
        Some(4_000)
    );
    assert_eq!(
        advancement_discipline_cost(500, 1_000, 1, false, 1.25),
        Some(1_250)
    );
    assert_eq!(advancement_discipline_cost(500, 1_000, 4, false, 1.0), None);
}

#[test]
pub(crate) fn advancement_honors_clan_stat_caps_and_appearance_weakness() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(7, crate::RuntimeThingKind::Player);
    world.seed_actor_base_stat_bits(7, 13, 25.0f32.to_bits());
    let mut runtime = GameRuntime::from_world_state(world);
    runtime.thing_game_types.insert(7, THING_TYPE_PLAYER);

    let mut caps = [None; 19];
    caps[13] = Some(25.0);
    runtime.player_clan_definitions.insert(
        7,
        re_formats::ClanDefinition {
            beckoning_template: None,
            shape_template: None,
            name: "cappadocian".to_owned(),
            icon: "cappadocianIcon".to_owned(),
            flags: 0,
            advantage_flags: 0,
            weakness_flags: 0,
            discipline_groups: [None, None, None],
            stat_caps: caps,
        },
    );
    assert_eq!(runtime.advancement_stat_cost_for_player(7, 13, 25.0), None);
    assert_eq!(
        runtime.advancement_stat_cost_for_player(7, 12, 25.0),
        Some(100)
    );

    runtime.player_clan_definitions.insert(
        7,
        re_formats::ClanDefinition {
            beckoning_template: None,
            shape_template: None,
            name: "nosferatu".to_owned(),
            icon: "nosferatuIcon".to_owned(),
            flags: 0,
            advantage_flags: 0,
            weakness_flags: 0x4,
            discipline_groups: [None, None, None],
            stat_caps: [None; 19],
        },
    );
    assert_eq!(runtime.advancement_stat_cost_for_player(7, 13, 10.0), None);
    assert_eq!(
        runtime.advancement_stat_cost_for_player(7, 12, 10.0),
        Some(40)
    );
}

#[test]
pub(crate) fn advancement_reset_restores_snapshot_stats_and_experience() {
    let mut world = crate::RuntimeWorldState::default();
    world.seed_thing_kind(7, crate::RuntimeThingKind::Player);
    world.seed_actor_base_stat_bits(7, 0, 40.0f32.to_bits());
    world.seed_actor_stat_bits(7, 0, 45.0f32.to_bits());
    {
        let player = world.players.get_mut(&7).expect("player");
        player.unspent_experience = 1_000;
        player.total_experience_awarded = 5_000;
    }
    let mut runtime = GameRuntime::from_world_state(world);
    runtime.thing_game_types.insert(7, THING_TYPE_PLAYER);
    let snapshot = runtime.advancement_snapshot(7).expect("snapshot");

    runtime
        .world_state
        .seed_actor_base_stat_bits(7, 0, 41.0f32.to_bits());
    runtime
        .world_state
        .seed_actor_stat_bits(7, 0, 46.0f32.to_bits());
    {
        let player = runtime.world_state.players.get_mut(&7).expect("player");
        player.unspent_experience = 840;
    }
    runtime.reset_advancement(&snapshot);

    let actor = runtime.world_state.actor(7).expect("actor");
    assert_eq!(actor.base_stat_bits.get(&0), Some(&40.0f32.to_bits()));
    assert_eq!(actor.stat_bits.get(&0), Some(&45.0f32.to_bits()));
    let player = runtime.world_state.players.get(&7).expect("player");
    assert_eq!(player.unspent_experience, 1_000);
    assert_eq!(player.total_experience_awarded, 5_000);
}
