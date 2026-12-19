//! Tests: effects actors always have, and effects that go into saves and between scenes.

use super::*;

pub(super) const HUMAN: i32 = 22;
pub(super) const VAMPIRE: i32 = 23;
const ARMOR: [i32; 2] = [40, 41];

const DEFINITIONS: &[u8] = b"\
ef_decreasefrenzy none 0 none 2 8 5 0x0 2000 0 0 -2 -2 -2 -2 -2 -2
ef_increasebloodot none 0 none 2 6 5 0x0 6000 0 0 1 1 1 1 1 1
ef_increasemanaot none 0 none 2 17 5 0x0 4000 0 0 1 1 1 1 1 1
ef_increasebloodpoolsize none 0 none 3 16 5 0x0 0 0 0 25 25 25 25 25 25
ef_soak_normal none 0 none 6 0 5 0x0 0 0 0 10 10 10 10 10 10
ef_dread none 0 none 3 0 5 0x100 0 0 0 5 5 5 5 5 5
";

/// A scene of two layers with a human and a vampire in it, as it is before play.
pub(super) fn scene(progress: &PersistentRpgState) -> GameRuntime {
    let mut world = crate::RuntimeWorldState::default();
    let mut first = crate::codex::host::test_script_runtime(Vec::new());
    first
        .host_mut()
        .seed_effect_definitions(re_formats::parse_ned(DEFINITIONS));
    let hosts = [first.clone(), first];
    let mut runtime = GameRuntime::from_world_state(Default::default());
    runtime.time_before_scene_ms = progress.game_time_ms;
    for mut script_runtime in hosts {
        let host = script_runtime.host_mut();
        for (actor, archetype) in [(HUMAN, 2), (VAMPIRE, 0)] {
            host.seed_actor_archetype(actor, archetype);
            world.seed_thing_kind(actor, crate::RuntimeThingKind::Actor);
            world.seed_actor_health_profile_bits(actor, 100f32.to_bits(), 100f32.to_bits());
            host.seed_actor_health_profile_bits(actor, 100f32.to_bits(), 100f32.to_bits());
            for (stat, value) in [
                (6, 50f32),
                (7, 10.),
                (8, 30.),
                (16, 100.),
                (17, 40.),
                (18, 80.),
            ] {
                host.seed_actor_base_stat_bits(actor, stat, value.to_bits());
                world.seed_actor_base_stat_bits(actor, stat, value.to_bits());
            }
        }
        // The second layer has no actors of its own.
        let made = if runtime.sessions.is_empty() {
            vec![HUMAN, VAMPIRE]
        } else {
            Vec::new()
        };
        give_effects_before_scripts(
            host,
            &runtime.sessions,
            &mut world,
            progress,
            made.into_iter(),
        );
        world.apply_commands(host.world_commands());
        let applied_world_command_count = host.world_commands().len();
        let scene_runtime =
            crate::CodexSceneRuntime::instantiate(Default::default(), &mut script_runtime);
        runtime.sessions.push(ScriptSession {
            scene_path: String::new(),
            thing_index_offset: 0,
            thing_guids: Default::default(),
            player_visual_guid: None,
            alternate_starts: Vec::new(),
            session: crate::CodexSceneSession {
                script_runtime,
                scene_runtime,
            },
            frame_positions: BTreeMap::new(),
            frame_aux_vectors: BTreeMap::new(),
            interactables: Vec::new(),
            capturable_regions: Vec::new(),
            applied_world_command_count,
            applied_conversation_event_count: 0,
            applied_conversation_feedback_count: 0,
            applied_buy_sell_event_count: 0,
            applied_text_event_count: 0,
            applied_console_print_event_count: 0,
            last_timer_tick: Instant::now(),
        });
    }
    runtime.world_state = world;
    runtime.share_effects_given_at_start();
    runtime
}

fn names(runtime: &GameRuntime, actor: i32) -> Vec<String> {
    runtime
        .carried_effects(actor)
        .into_iter()
        .map(|effect| effect.name)
        .collect()
}

fn give(runtime: &mut GameRuntime, item: i32, node: usize, effect: &str, mode: i32) -> i32 {
    let guid = runtime.sessions[0]
        .session
        .script_runtime
        .host_mut()
        .add_item_actor_effect_at_node_mode(HUMAN, item, effect, 0, 0, 0, node, mode)
        .unwrap();
    runtime.collect_new_world_command_effects(0, &mut ScriptEffects::default(), 0);
    guid
}

fn soak(runtime: &GameRuntime, layer: usize) -> f32 {
    f32::from_bits(
        runtime.sessions[layer]
            .session
            .script_runtime
            .host()
            .actor_soak_bits(HUMAN)[0],
    )
}

fn stat(runtime: &GameRuntime, actor: i32, stat: i32) -> f32 {
    f32::from_bits(runtime.world_state.actor(actor).unwrap().stat_bits[&stat])
}

#[test]
fn humans_recover_and_the_beast_calms_down() {
    let mut runtime = scene(&PersistentRpgState::default());
    assert_eq!(
        names(&runtime, HUMAN),
        ["ef_increasemanaot", "ef_increasebloodot"]
    );
    assert_eq!(names(&runtime, VAMPIRE), ["ef_decreasefrenzy"]);
    // Each has a guid of its own whichever layer's scripts ask.
    for session in &runtime.sessions {
        let host = session.session.script_runtime.host();
        assert_eq!(host.actor_effect_guids(HUMAN), [1, 2]);
        assert_eq!(host.actor_effect_guids(VAMPIRE), [3]);
    }
    let start = runtime.started_at;
    runtime.advance_actor_effects(start + Duration::from_secs(60));
    runtime.advance_actor_effects(start + Duration::from_secs(61));
    assert_eq!(stat(&runtime, HUMAN, 6), 51.);
    assert_eq!(stat(&runtime, HUMAN, 17), 41.);
    assert_eq!(stat(&runtime, VAMPIRE, 8), 28.);
    assert_eq!(stat(&runtime, VAMPIRE, 6), 50.);
}

#[test]
fn a_bigger_blood_pool_holds_more_blood() {
    let mut runtime = scene(&PersistentRpgState::default());
    runtime.apply_actor_base_stat_delta(HUMAN, 6, 500.);
    assert_eq!(stat(&runtime, HUMAN, 6), 100.);
    give(&mut runtime, ARMOR[0], 0, "ef_increasebloodpoolsize", 1);
    runtime.apply_actor_base_stat_delta(HUMAN, 6, 500.);
    assert_eq!(stat(&runtime, HUMAN, 6), 125.);
}

#[test]
fn two_items_that_give_one_effect_keep_it_apart_in_a_save() {
    let mut runtime = scene(&PersistentRpgState::default());
    runtime.time_before_scene_ms = 70_000;
    let given = ARMOR.map(|item| give(&mut runtime, item, 0, "ef_soak_normal", 1));
    give(&mut runtime, 42, 0, "ef_dread", 2);
    assert_eq!((soak(&runtime, 0), soak(&runtime, 1)), (20., 20.));
    let saved = runtime.saved_effects(HUMAN);
    let worn: Vec<_> = saved
        .iter()
        .filter(|effect| effect.name == "ef_soak_normal")
        .map(|effect| (effect.guid, effect.creator, effect.flags))
        .collect();
    assert_eq!(
        worn,
        [0, 1].map(|n| (given[n] as u32, ARMOR[n] as u32, 0x100_0001))
    );
    // What only lasts while it is cast is not saved, but goes with the actor.
    assert!(saved.iter().all(|effect| effect.name != "ef_dread"));
    assert!(names(&runtime, HUMAN).contains(&"ef_dread".to_owned()));
    let links = ARMOR.map(|item| runtime.item_effect_links(item));

    let mut loaded = scene(&PersistentRpgState {
        game_time_ms: 70_000,
        ..Default::default()
    });
    loaded.restore_saved_effects(
        HUMAN,
        &saved,
        ARMOR
            .iter()
            .zip(&links)
            .map(|(&item, links)| (item as u32, links.as_slice())),
    );
    loaded.number_effects_from(7);
    assert_eq!(loaded.saved_effects(HUMAN), saved);
    assert_eq!((soak(&loaded, 0), soak(&loaded, 1)), (20., 20.));
    assert_eq!(loaded.effect_guid_counter().unwrap().next(), 7);

    // Taking one of them off ends only its own effect.
    loaded.remove_item_effect_nodes(HUMAN, ARMOR[0], &mut ScriptEffects::default());
    assert_eq!((soak(&loaded, 0), soak(&loaded, 1)), (10., 10.));
    let left: Vec<_> = loaded
        .saved_effects(HUMAN)
        .iter()
        .map(|effect| effect.guid)
        .collect();
    assert_eq!(left, [saved[0].guid, saved[1].guid, given[1] as u32]);
}

#[test]
fn an_effect_overdue_in_a_save_ends_on_the_first_tick() {
    let mut runtime = scene(&PersistentRpgState {
        game_time_ms: 9_000,
        ..Default::default()
    });
    let mut effects = runtime.saved_effects(HUMAN);
    effects[0].ends_at = 8_000;
    effects[1].ends_at = 10_000;
    runtime.restore_saved_effects(HUMAN, &effects, std::iter::empty());
    assert_eq!(names(&runtime, HUMAN).len(), 2);
    runtime.advance_actor_effects(runtime.started_at + Duration::from_millis(1));
    assert_eq!(names(&runtime, HUMAN), ["ef_increasebloodot"]);
    runtime.advance_actor_effects(runtime.started_at + Duration::from_millis(1_000));
    assert!(names(&runtime, HUMAN).is_empty());
}

#[test]
fn death_ends_all_but_what_worn_items_give_and_revival_starts_again() {
    let mut runtime = scene(&PersistentRpgState::default());
    give(&mut runtime, ARMOR[0], 0, "ef_soak_normal", 1);
    give(&mut runtime, 42, 0, "ef_increasebloodpoolsize", 2);
    let target = CombatTarget {
        actor_guid: HUMAN,
        thing_handle: HUMAN as u32,
        thing_index: 0,
        position: [0.; 3],
        distance: 0.,
        health: 100.,
        flags: 0,
    };
    assert!(runtime.damage_actor(target, 500., 0, 0, None).killed);
    assert_eq!(names(&runtime, HUMAN), ["ef_soak_normal"]);

    let revived = runtime.sessions[1]
        .session
        .script_runtime
        .host_mut()
        .actor_revive(&[
            crate::CodexHostValue::Object(HUMAN as u32),
            crate::CodexHostValue::FloatBits(0.25f32.to_bits()),
            crate::CodexHostValue::FloatBits(0.5f32.to_bits()),
        ]);
    assert_eq!(
        revived,
        crate::CodexNativeOutcome::Returned(crate::CodexHostValue::Boolean(true))
    );
    runtime.collect_new_world_command_effects(1, &mut ScriptEffects::default(), 0);
    assert_eq!(
        names(&runtime, HUMAN),
        ["ef_soak_normal", "ef_increasemanaot", "ef_increasebloodot"]
    );
    let actor = runtime.world_state.actor(HUMAN).unwrap();
    assert_eq!(f32::from_bits(actor.health_bits), 25.);
    assert_eq!(actor.flags & THING_AF_DEAD, 0);
    for session in &runtime.sessions {
        let host = session.session.script_runtime.host();
        let stat = |stat| f32::from_bits(host.actor_stat_bits(HUMAN, stat));
        assert_eq!([stat(6), stat(17), stat(8), stat(7)], [50., 40., 0., 20.]);
    }
}

#[test]
pub(crate) fn an_actor_made_in_play_starts_as_its_template_says() {
    const HUNTER: &str = "hunter";
    let mut runtime = scene(&PersistentRpgState::default());
    let mut stat_bits = [20f32.to_bits(); 19];
    stat_bits[0] = 35f32.to_bits();
    let start = re_scene::ActorStart {
        health_bits: 60f32.to_bits(),
        max_health_bits: 70f32.to_bits(),
        stat_bits,
        soak_bits: [3f32.to_bits(); 10],
        archetype: 2,
        flags: 0x40,
        experience: 45,
    };
    for session in &mut runtime.sessions {
        let host = session.session.script_runtime.host_mut();
        host.seed_thing_template_defaults(
            HUNTER,
            re_scene::ThingTemplateMetadata {
                thing_type: Some(THING_TYPE_ACTOR),
                actor_start: Some(start),
                ..Default::default()
            },
        );
    }
    let made = runtime
        .spawn_unowned_nex_thing(HUMAN, HUNTER, [1., 2., 3.], [0.; 3])
        .projectile_guid
        .expect("the actor is made");

    let actor = runtime.world_state.actor(made).unwrap();
    assert_eq!(actor.health_bits, start.health_bits);
    assert_eq!(actor.max_health_bits, start.max_health_bits);
    assert_eq!(actor.base_stat_bits[&0], 35f32.to_bits());
    assert_eq!(actor.base_stat_bits[&18], 20f32.to_bits());
    assert_eq!(actor.base_soak_bits, start.soak_bits);
    assert_eq!((actor.flags, actor.experience), (0x40, 45));
    // What every human has is on it from the start, and once.
    assert_eq!(actor.effects.len(), 2);
    for session in &runtime.sessions {
        let host = session.session.script_runtime.host();
        assert_eq!(host.actor_health_bits(made), start.health_bits);
        assert_eq!(host.actor_archetype(made), Some(2));
        assert_eq!(host.actor_effect_guids(made).len(), 2);
    }
}
