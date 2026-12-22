//! Tests: what the dead and the opened leave behind.

use super::*;

const PLAYER: i32 = 22;
const HOLDER: i32 = 23;

const TREASURE: &[u8] = b"\
ALTER: cash0 P - 0 0 0 0 11 50
CATEG: coins goldbag
CATEG: blades dagger
CLASS: 12
CITEM: coins 100 cash0 0 - 0 - 0
CLASS: 13
CITEM: blades 100 - 0 - 0 - 0
";

fn template(name: &str) -> re_scene::ThingTemplateMetadata {
    let mut template = re_scene::ThingTemplateMetadata {
        collide_type: THING_COLLIDE_CYL,
        collide_radius_bits: 10f32.to_bits(),
        ..Default::default()
    };
    match name {
        "guard" => {
            template.thing_type = Some(THING_TYPE_ACTOR);
            template.treasure_class = 12;
        }
        "keeper" => {
            template.thing_type = Some(THING_TYPE_ACTOR);
            template.treasure_class = 12;
            template.drop_template[..6].copy_from_slice(b"Dagger");
        }
        "goldbag" => {
            template.thing_type = Some(THING_TYPE_ITEM);
            template.item_flags = 0x80;
            template.item_charges = 3;
        }
        "dagger" => template.thing_type = Some(THING_TYPE_WEAPON),
        "chest" | "barrel" | "drum" => {
            template.thing_type = Some(THING_TYPE_CONTAINER);
            template.treasure_class = 12;
            let (health, remains): (f32, &[u8]) = match name {
                "barrel" => (30.0, b"Splinters"),
                "drum" => (30.0, b"Blast"),
                _ => (0.0, b""),
            };
            template.container_health_bits = health.to_bits();
            template.container_flags = i32::from(health > 0.0) << 1;
            template.remains_template[..remains.len()].copy_from_slice(remains);
        }
        "splinters" => template.thing_type = Some(THING_TYPE_PROP),
        "blast" => template.thing_type = Some(THING_TYPE_EXPLOSION),
        _ => unreachable!(),
    }
    template
}

/// A scene of two layers in which something of the template stands, turned a quarter round.
fn scene(holder_template: &str) -> GameRuntime {
    let mut world = crate::RuntimeWorldState::default();
    let kind = match template(holder_template).thing_type {
        Some(THING_TYPE_ACTOR) => crate::RuntimeThingKind::Actor,
        _ => crate::RuntimeThingKind::Prop,
    };
    world.seed_thing_kind(PLAYER, crate::RuntimeThingKind::Actor);
    world.seed_thing_kind(HOLDER, kind);
    if kind == crate::RuntimeThingKind::Actor {
        world.seed_actor_health_profile_bits(HOLDER, 100f32.to_bits(), 100f32.to_bits());
    }
    let mut first = crate::codex::host::test_script_runtime(Vec::new());
    let host = first.host_mut();
    host.seed_treasure_catalog(re_formats::parse_ntt(TREASURE));
    for name in [
        "guard",
        "keeper",
        "goldbag",
        "dagger",
        "chest",
        "barrel",
        "drum",
        "splinters",
        "blast",
    ] {
        host.seed_thing_template_defaults(name, template(name));
    }
    let handle = host.intern_host_string(holder_template);
    host.seed_thing_template_name(HOLDER, Some(handle));
    world.seed_thing_template_name(HOLDER, Some(handle));
    world.seed_thing_collision_profile(HOLDER, THING_COLLIDE_CYL, 20f32.to_bits(), 0);
    let holder = template(holder_template);
    world.seed_container_profile(HOLDER, holder.container_flags, holder.container_health_bits);
    let layers = [first.clone(), first];
    let mut runtime = GameRuntime::from_world_state(world);
    for mut script_runtime in layers {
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
            applied_world_command_count: 0,
            applied_conversation_event_count: 0,
            applied_conversation_feedback_count: 0,
            applied_buy_sell_event_count: 0,
            applied_text_event_count: 0,
            applied_console_print_event_count: 0,
            last_timer_tick: Instant::now(),
        });
    }
    runtime
        .thing_game_types
        .insert(HOLDER, holder.thing_type.unwrap());
    runtime.seed_thing_position(HOLDER, [100.0, 200.0, 0.0]);
    runtime.seed_thing_orientation(HOLDER, [0.0, 0.0, 90.0]);
    runtime
}

fn kill(runtime: &mut GameRuntime) -> ScriptEffects {
    let target = runtime.actor_target_for_guid(HOLDER, [0.0; 3]).unwrap();
    let report = runtime.damage_actor(target, 1000.0, DAMAGE_TYPE_NORMAL, PLAYER, None);
    assert!(report.killed);
    ScriptEffects {
        new_world_commands: report.new_world_commands,
        render_updates: report.render_updates,
        sequence_events: report.sequence_events,
    }
}

/// The things made, as the window is told to draw them, with their templates.
fn made(runtime: &GameRuntime, effects: &ScriptEffects) -> Vec<(i32, String)> {
    effects
        .render_updates
        .iter()
        .filter_map(|update| match *update {
            ScriptRenderUpdate::ParticleThingSpawned { thing_guid, .. } => {
                Some((thing_guid, runtime.thing_template_name(thing_guid).unwrap()))
            }
            _ => None,
        })
        .collect()
}

fn sounds(effects: &ScriptEffects) -> Vec<(i32, u32)> {
    effects
        .sequence_events
        .iter()
        .filter_map(|event| match *event {
            ScriptSequenceEvent::ThingFoley { thing_guid, mode } => Some((thing_guid, mode)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_dead_leave_a_draw_from_their_treasure_class_beside_them() {
    let mut runtime = scene("guard");
    let effects = kill(&mut runtime);
    let left = made(&runtime, &effects);
    let [(gold, name)] = left.as_slice() else {
        panic!("{left:?}");
    };
    assert_eq!(name, "goldbag");
    assert_eq!(sounds(&effects), [(*gold, 0x12)]);

    // It lies in the world, in no one's inventory, with the amount drawn in every layer.
    let thing = runtime.world_state.thing(*gold).unwrap();
    assert!(thing.in_world && thing.owner_guid.is_none());
    assert!((11..=50).contains(&thing.item_charges));
    for session in &runtime.sessions {
        let host = session.session.script_runtime.host();
        assert_eq!(host.item_charges(*gold), Some(thing.item_charges));
    }

    // A little more than the two radii away, the way the body faces, and turned that way.
    assert_eq!(runtime.resolve_pending_move_near(None), 1);
    let place = runtime.thing_position(*gold).unwrap();
    let off = [place[0] - 100.0, place[1] - 200.0];
    assert!(
        off[1].abs() < 0.01 && (off[0] + 33.0).abs() < 0.01,
        "{off:?}"
    );
    assert_eq!(runtime.thing_orientation(*gold), Some([0.0, 0.0, 90.0]));
}

#[test]
fn a_template_s_own_drop_and_the_scene_s_class_come_first() {
    let mut runtime = scene("keeper");
    // What the template always leaves is left whatever the scene says.
    runtime.scene_treasure_classes.insert(HOLDER, 12);
    let effects = kill(&mut runtime);
    assert_eq!(made(&runtime, &effects)[0].1, "Dagger");

    let mut runtime = scene("guard");
    runtime.scene_treasure_classes.insert(HOLDER, 13);
    let effects = kill(&mut runtime);
    assert_eq!(made(&runtime, &effects)[0].1, "dagger");

    let mut runtime = scene("guard");
    runtime.scene_treasure_classes.insert(HOLDER, 0);
    let effects = kill(&mut runtime);
    assert!(made(&runtime, &effects).is_empty());
}

#[test]
fn one_killed_by_a_script_leaves_its_loot_once() {
    let mut runtime = scene("guard");
    let host = runtime.sessions[1].session.script_runtime.host_mut();
    host.seed_actor_health_profile_bits(HOLDER, 100f32.to_bits(), 100f32.to_bits());
    host.actor_damage(&[
        crate::CodexHostValue::Object(HOLDER as u32),
        crate::CodexHostValue::FloatBits(500f32.to_bits()),
        crate::CodexHostValue::Int(DAMAGE_TYPE_NORMAL),
        crate::CodexHostValue::Int(PLAYER),
    ]);
    let mut effects = ScriptEffects::default();
    runtime.collect_new_world_command_effects(1, &mut effects, 0);
    assert_eq!(made(&runtime, &effects).len(), 1);
}

/// The motions the window is told to play.
fn motions(effects: &ScriptEffects) -> Vec<(i32, i32, bool, f32)> {
    effects
        .render_updates
        .iter()
        .filter_map(|update| match *update {
            ScriptRenderUpdate::ModelMotionSetMode {
                thing_guid,
                motion_set_mode,
                motion,
                speed_bits,
            } => Some((
                thing_guid,
                motion_set_mode,
                motion,
                f32::from_bits(speed_bits),
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn a_chest_is_opened_by_hand_and_stays_open() {
    let mut runtime = scene("chest");
    assert!(!runtime.actor_is_attack_target(HOLDER));
    assert_eq!(runtime.damage_container(HOLDER, 500.0).0, None);
    let Some(ClickTarget::Interactable(hit)) = runtime.click_target_for_thing(HOLDER, [0.0; 3])
    else {
        panic!("a closed chest is there to be opened");
    };
    let key = PendingInteract::from_interactable(&hit.interactable);
    assert!(runtime.interactable_by_key(key).is_some());

    let report = runtime.activate_interactable(&hit.interactable);
    let effects = ScriptEffects {
        new_world_commands: report.new_world_commands,
        render_updates: report.render_updates,
        sequence_events: report.sequence_events,
    };
    let left = made(&runtime, &effects);
    assert_eq!(left.len(), 1);
    assert_eq!(sounds(&effects), [(left[0].0, 0x12), (HOLDER, 1)]);
    assert_eq!(motions(&effects), [(HOLDER, 0x79, false, 30.0)]);
    let chest = runtime.world_state.thing(HOLDER).unwrap();
    assert!(chest.is_opened_container() && chest.in_world && chest.action.is_some());
    assert_ne!(chest.flags & THING_FLAG_NOHIGHLIGHT, 0);

    // Nothing more comes of it.
    assert!(runtime.click_target_for_thing(HOLDER, [0.0; 3]).is_none());
    assert!(runtime.interactable_by_key(key).is_none());
    let again = runtime.open_container(HOLDER, PLAYER);
    assert!(again.render_updates.is_empty() && again.sequence_events.is_empty());
}

#[test]
fn a_barrel_is_broken_and_its_pieces_fade() {
    let mut runtime = scene("barrel");
    let Some(ClickTarget::Attack(target)) = runtime.click_target_for_thing(HOLDER, [0.0; 3]) else {
        panic!("a barrel is there to be broken");
    };
    assert_eq!((target.actor_guid, target.health), (HOLDER, 30.0));
    assert!(runtime.actor_is_attack_target(HOLDER));

    let (health, effects) = runtime.damage_container(HOLDER, 10.0);
    assert_eq!(health, Some(20.0));
    assert!(made(&runtime, &effects).is_empty());

    let (health, effects) = runtime.damage_container(HOLDER, 25.0);
    assert_eq!(health, Some(-5.0));
    let left = made(&runtime, &effects);
    let [(_, gold), (pieces, splinters)] = left.as_slice() else {
        panic!("{left:?}");
    };
    assert_eq!(
        (gold.as_str(), splinters.as_str()),
        ("goldbag", "Splinters")
    );
    assert!(motions(&effects).is_empty());
    assert!(
        effects
            .render_updates
            .contains(&ScriptRenderUpdate::ParticleThingRemoved { thing_guid: HOLDER })
    );
    assert!(runtime.world_state.thing(HOLDER).unwrap().removed);
    assert!(!runtime.actor_is_attack_target(HOLDER));
    assert_eq!(runtime.thing_position(*pieces), Some([100.0, 200.0, 0.0]));
    assert_eq!(runtime.thing_orientation(*pieces), Some([0.0, 0.0, 90.0]));

    // The gold still finds its spot beside where the barrel stood.
    assert_eq!(runtime.resolve_pending_move_near(None), 1);

    let gone_at = runtime.world_state.thing(*pieces).unwrap().expire_time_ms;
    let now_ms = runtime.game_time_ms_at(re_core::clock::now()) as i32;
    assert!((now_ms + 9_000..=now_ms + 10_000).contains(&gone_at));
    let mut report = ScriptAdvanceReport::default();
    runtime.advance_fading_bodies(re_core::clock::now(), &mut report);
    assert_eq!(
        report.render_updates,
        [ScriptRenderUpdate::ModelAlpha {
            thing_guid: *pieces,
            alpha_bits: 0,
            ramp_time_bits: 9_000f32.to_bits(),
        }]
    );
}

#[test]
fn a_drum_goes_up_in_an_explosion_it_is_the_cause_of() {
    let mut runtime = scene("drum");
    let (_, effects) = runtime.damage_container(HOLDER, 30.0);
    let left = made(&runtime, &effects);
    assert_eq!(left[1].1, "Blast");
    let blast = runtime.world_state.thing(left[1].0).unwrap();
    assert_eq!(blast.owner_guid, Some(HOLDER));
    assert_eq!(blast.expire_time_ms, 0);
}

#[test]
fn a_player_fights_a_container_until_it_breaks() {
    let mut runtime = scene("barrel");
    runtime
        .world_state
        .seed_actor_health_profile_bits(PLAYER, 100f32.to_bits(), 100f32.to_bits());
    let mut effects = ScriptEffects::default();
    assert!(runtime.set_actor_attack_target(PLAYER, HOLDER, 66, &mut effects, 0));
    assert!(
        runtime
            .prune_invalid_player_combat_target(PLAYER, [100.0, 170.0, 0.0], None)
            .is_none()
    );
    assert!(
        runtime
            .active_player_combat_source(PLAYER, [100.0, 170.0, 0.0])
            .is_some_and(|source| source.target.actor_guid == HOLDER)
    );
    let _ = runtime.damage_container(HOLDER, 30.0);
    assert_eq!(
        runtime
            .prune_invalid_player_combat_target(PLAYER, [100.0, 170.0, 0.0], None)
            .map(|report| report.reason),
        Some("target_inactive")
    );
}
