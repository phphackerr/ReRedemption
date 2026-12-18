//! Tests: how the bodies of the dead go.

use super::*;

const ENEMY: i32 = 5;
const PASSER_BY: i32 = 6;
const PLAYER: i32 = 7;

/// Those who fade from sight at the next moment of play `after_ms` from `now`.
fn fading(runtime: &mut GameRuntime, now: Instant, after_ms: u64) -> Vec<i32> {
    let mut report = ScriptAdvanceReport::default();
    runtime.advance_fading_bodies(now + Duration::from_millis(after_ms), &mut report);
    report
        .render_updates
        .iter()
        .map(|update| match *update {
            ScriptRenderUpdate::ModelAlpha {
                thing_guid,
                alpha_bits,
                ramp_time_bits,
            } => {
                assert_eq!((alpha_bits, f32::from_bits(ramp_time_bits)), (0, 4_800.));
                thing_guid
            }
            ref other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn the_dead_fade_and_only_townsfolk_and_players_stay() {
    let mut world = crate::RuntimeWorldState::default();
    for actor in [ENEMY, PASSER_BY, PLAYER] {
        world.seed_thing_kind(actor, crate::RuntimeThingKind::Actor);
    }
    let mut runtime = GameRuntime::from_world_state(world);
    runtime.time_before_scene_ms = 100_000;
    runtime.thing_game_types.insert(PLAYER, THING_TYPE_PLAYER);
    runtime
        .actor_ai_profiles
        .insert(ENEMY, test_actor_ai_profile());
    let mut townsfolk = test_actor_ai_profile();
    townsfolk.initial_mode_raw = AI_MODE_RAW_PEDWANDER;
    runtime.actor_ai_profiles.insert(PASSER_BY, townsfolk);

    let now = runtime.started_at;
    for actor in [ENEMY, PASSER_BY, PLAYER] {
        runtime.lay_out_body(actor, now);
    }
    let gone_at =
        |runtime: &GameRuntime, actor| runtime.world_state.thing(actor).unwrap().expire_time_ms;
    assert_eq!(gone_at(&runtime, ENEMY), 135_000);
    assert_eq!(gone_at(&runtime, PASSER_BY), 0);
    assert_eq!(gone_at(&runtime, PLAYER), 0);

    // A save keeps when each body fades, in the time of the whole game.
    let saved = runtime.actor_traits(ENEMY);
    assert_eq!(saved.body_fades_at, 130_000);

    assert!(fading(&mut runtime, now, 5_000).is_empty());
    assert_eq!(fading(&mut runtime, now, 5_001), [PLAYER]);
    assert!(fading(&mut runtime, now, 30_000).is_empty());

    // One brought back to life in time neither fades nor goes.
    runtime.raise_body(ENEMY);
    assert_eq!(gone_at(&runtime, ENEMY), 0);
    assert_eq!(fading(&mut runtime, now, 30_001), [PASSER_BY]);
    assert!(!runtime.actor_corpse_targetable(PASSER_BY, crate::RuntimeThingKind::Actor));

    runtime.restore_actor_traits(ENEMY, &saved);
    assert!(runtime.actor_corpse_targetable(ENEMY, crate::RuntimeThingKind::Actor));
    assert_eq!(fading(&mut runtime, now, 30_001), [ENEMY]);
}
