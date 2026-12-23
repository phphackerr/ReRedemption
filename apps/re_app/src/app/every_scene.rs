//! Plays every scene of the game a little and writes down what its scripts ran into.

use crate::*;
use re_game::CodexHostValue;
use std::fmt::Write as _;

/// How long a scene is left to itself, in steps of half a second.
const STEPS: usize = 40;
/// How often every handler is called, each time about something else.
const ROUNDS: usize = 4;

/// The chronicle and location a scene belongs to: the one that starts with it, or else one
/// that lies in the same level.
fn place_of(chronicles: &[re_scene::ChronicleInfo], scene: &str) -> Option<(String, String)> {
    let level = scene.split('_').next().unwrap_or(scene);
    let stem = |name: &str| {
        let name = name.rsplit(['\\', '/']).next().unwrap_or(name);
        name.split('.').next().unwrap_or(name).to_ascii_lowercase()
    };
    let places = || {
        let all = chronicles.iter().flat_map(|c| &c.locations);
        all.map(|place| (place, stem(&place.initial_scene_name)))
    };
    places()
        .find(|(_, first)| *first == scene.to_ascii_lowercase())
        .or_else(|| {
            places().find(|(place, _)| {
                let name = stem(&place.level_name);
                let name = name.split_once('_').map_or(&name[..], |(_, name)| name);
                name.eq_ignore_ascii_case(level)
            })
        })
        .map(|(place, _)| (place.chronicle_name.clone(), place.name.clone()))
}

/// Values for a handler's parameters. The guids it hears about come from `guids`.
fn values_for(descriptor: &str, round: usize, guids: &[i32]) -> Option<Vec<CodexHostValue>> {
    let mut values = Vec::new();
    let params = descriptor.strip_prefix('(')?.split(')').next()?;
    if params.contains('L') {
        return None;
    }
    for (index, kind) in params.chars().enumerate() {
        values.push(match kind {
            'F' => CodexHostValue::FloatBits([0f32, 1.0, 25.0, 100.0][round % 4].to_bits()),
            'Z' => CodexHostValue::Boolean(round % 2 == 0),
            _ if index == 0 && round > 0 => CodexHostValue::Int(round as i32 - 1),
            _ => CodexHostValue::Int(guids[(index + round) % guids.len()]),
        });
    }
    Some(values)
}

fn new_place(chronicle: &str, location: &str) -> WindowLoadRequest {
    WindowLoadRequest::Chronicle {
        chronicle: chronicle.to_owned(),
        location: Some(location.to_owned()),
        entrance: None,
    }
}

fn play(shell: &mut WindowShell, clock: &mut Instant) {
    let mut wait = |shell: &mut WindowShell, steps: usize| {
        for _ in 0..steps {
            *clock += Duration::from_millis(500);
            re_core::clock::tick(*clock);
            let Some(runtime) = &mut shell.script_runtime else {
                return;
            };
            let collision = shell.player.as_ref().map(|player| &player.collision);
            runtime.advance_timers(collision);
            runtime.advance_conversations();
            shell.advance_actor_combat_targets();
        }
    };
    wait(shell, STEPS);
    let runtime = shell.script_runtime.as_ref();
    let things = runtime.map_or(Vec::new(), |runtime| {
        runtime.interactables().cloned().collect()
    });
    for thing in things {
        let Some(runtime) = &mut shell.script_runtime else {
            return;
        };
        runtime.activate_interactable(&thing);
        wait(shell, 1);
        if let Some(runtime) = &mut shell.script_runtime {
            while runtime.abort_live_conversation(true).is_some() {}
        }
    }
    wait(shell, 4);
    for round in 0..ROUNDS {
        let Some(runtime) = &mut shell.script_runtime else {
            return;
        };
        let player = runtime.current_player_guid();
        let mut guids = vec![player];
        let others = runtime.world_state.actors.keys().copied();
        guids.extend(others.filter(|&guid| guid != player).take(3));
        for (name, descriptor, _) in re_game::SCRIPT_CALLBACKS {
            let Some(values) = values_for(descriptor, round, &guids) else {
                continue;
            };
            // What saves and loads has its own tests.
            if ["save", "restore", "restored"].contains(name) {
                continue;
            }
            for session in &mut runtime.sessions {
                let scripts = &session.session.scene_runtime.instances;
                let has = scripts.iter().any(|script| {
                    let mut handlers = script.binding.callbacks.iter();
                    handlers.any(|c| c.name == *name && c.descriptor == *descriptor)
                });
                if has {
                    session.session.invoke_callbacks_with_args(name, &values);
                }
            }
        }
        while runtime.abort_live_conversation(true).is_some() {}
        wait(shell, 4);
    }
}

#[cfg(target_os = "windows")]
fn hidden_renderer() -> Result<re_render::SurfaceRenderer> {
    hidden_renderer_through(None)
}

#[cfg(target_os = "windows")]
fn hidden_renderer_through(backend: Option<wgpu::Backend>) -> Result<re_render::SurfaceRenderer> {
    use winit::platform::windows::EventLoopBuilderExtWindows;
    let events = winit::event_loop::EventLoop::builder()
        .with_any_thread(true)
        .build()?;
    #[allow(deprecated)]
    let window = Arc::new(events.create_window(Window::default_attributes().with_visible(false))?);
    let mut config = re_render::RenderSurfaceConfig::from_window_size(window.inner_size());
    config.backend = backend;
    Ok(pollster::block_on(re_render::SurfaceRenderer::new(
        window, config,
    ))?)
}

/// The university of Prague, where Wilhem has just joined the leader.
#[cfg(target_os = "windows")]
fn with_wilhem(
    provider: &Arc<re_assets::AssetProvider>,
    renderer: re_render::SurfaceRenderer,
) -> Result<WindowShell> {
    let mut shell = WindowShell {
        renderer: Some(renderer),
        provider: provider.clone(),
        ..Default::default()
    };
    let request = WindowLoadRequest::ChronicleScene {
        chronicle: "prague.nsc".into(),
        location: "University".into(),
        scene: "UNIV_7_7.nsd".into(),
        entrance: None,
    };
    shell.try_scene_request(request, None, None)?;
    let runtime = shell.script_runtime.as_mut().context("No runtime")?;
    let mut things = runtime.world_state.things.keys().copied();
    let wilhem = things.find(|&guid| {
        let name = runtime.thing_template_name(guid);
        name.is_some_and(|name| name.eq_ignore_ascii_case("wilhem"))
    });
    let join = re_game::RuntimeWorldCommand::PlayerAddToParty {
        player_guid: wilhem.context("Nobody waits")?,
    };
    runtime.world_state.apply_command(&join);
    Ok(shell)
}

/// The names of those in the party, the leader first.
#[cfg(target_os = "windows")]
fn party_of(shell: &WindowShell) -> Vec<String> {
    let runtime = shell.script_runtime.as_ref().unwrap();
    let leader = runtime.current_player_guid();
    let mut party: Vec<_> = runtime.world_state.players.keys().copied().collect();
    party.sort_by_key(|&guid| (guid != leader, guid));
    party
        .into_iter()
        .filter_map(|guid| runtime.thing_template_name(guid))
        .map(|name| name.to_ascii_lowercase())
        .collect()
}

#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn the_party_goes_from_chronicle_to_chronicle() -> Result<()> {
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &root)?;
    let mut shell = with_wilhem(&Arc::new(provider), hidden_renderer()?)?;
    let party = party_of(&shell);
    assert_eq!(party, ["christof", "wilhem"]);
    let guids = |shell: &WindowShell| {
        let runtime = shell.script_runtime.as_ref().unwrap();
        runtime
            .world_state
            .players
            .keys()
            .copied()
            .collect::<Vec<_>>()
    };
    let known = guids(&shell);
    for chronicle in ["prague2.nsc", "vienna.nsc", "london.nsc", "new_york.nsc"] {
        let request = WindowLoadRequest::Chronicle {
            chronicle: chronicle.into(),
            location: None,
            entrance: None,
        };
        shell.try_scene_request(request, None, None)?;
        // Samuel joins them as New York begins.
        assert!(party_of(&shell).starts_with(&party), "in {chronicle}");
        assert!(guids(&shell).starts_with(&known), "in {chronicle}");
        assert!(shell.saves.loaded.is_none(), "in {chronicle}");
    }
    Ok(())
}

/// Lets everyone fight and walk for a while.
#[cfg(target_os = "windows")]
fn live(shell: &mut WindowShell, clock: &mut Instant, seconds: usize) {
    // What a scene started while it loaded counts from then.
    *clock = (*clock).max(Instant::now());
    for _ in 0..seconds * 20 {
        live_for(shell, clock, 50);
    }
}

#[cfg(target_os = "windows")]
fn live_for(shell: &mut WindowShell, clock: &mut Instant, millis: u64) {
    let seconds = millis as f32 / 1000.0;
    *clock += Duration::from_millis(millis);
    re_core::clock::tick(*clock);
    shell.tell_where_the_player_stands();
    let runtime = shell.script_runtime.as_mut().unwrap();
    let collision = shell.player.as_ref().map(|player| &player.collision);
    runtime.advance_timers(collision);
    shell.advance_actor_discipline_casts();
    shell.advance_actor_combat_targets();
    shell.advance_pending_combat_attacks();
    shell.advance_pending_motion_restores();
    shell.advance_pet_locomotion(seconds);
    shell.advance_npc_chase(seconds);
    shell.advance_party_chase(seconds);
    shell.advance_player_combat();
    shell.advance_npc_combat();
    shell.advance_actor_effects();
    shell.play_actor_hurts();
    shell.advance_actor_conditions();
}

/// The leader alone in the mines, with whoever is there already.
#[cfg(target_os = "windows")]
fn in_the_mines(clock: &mut Instant) -> Result<WindowShell> {
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &root)?;
    let mut shell = WindowShell {
        renderer: Some(hidden_renderer()?),
        provider: Arc::new(provider),
        ..Default::default()
    };
    let request = WindowLoadRequest::ChronicleScene {
        chronicle: "prague.nsc".into(),
        location: "SilverMinesNight".into(),
        scene: "SIMN_7_1.nsd".into(),
        entrance: None,
    };
    shell.try_scene_request(request, None, None)?;
    live(&mut shell, clock, 1);
    Ok(shell)
}

/// The leader tries a discipline until it works, and `strings` tell of it.
#[cfg(target_os = "windows")]
fn cast(
    runtime: &mut GameRuntime,
    strings: &BTreeMap<String, String>,
    discipline: &str,
) -> Option<String> {
    let leader = runtime.current_player_guid();
    let scripts = &mut runtime.sessions[0].session.script_runtime;
    let name = scripts.register_host_string("test", discipline);
    let effects = (0..50).find_map(|_| {
        let cast = runtime.invoke_discipline_cast(0, leader, 0, None, Some(name), 4, 0);
        let (invocation, effects) = cast.ok()?;
        (invocation.return_value == Some(CodexHostValue::Int(1))).then_some(effects)
    })?;
    let said = effects
        .sequence_events
        .iter()
        .find_map(|event| match event {
            ScriptSequenceEvent::ConsolePrint {
                message: Some(line),
                argument: Some(parts),
                ..
            } => {
                let line = localized_ui_string(strings, line);
                Some(filled_in(strings, &line, parts))
            }
            _ => None,
        });
    Some(said.unwrap_or_default())
}

/// Majesty awes those who stand by, and shadows gather around friends and no one else.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn disciplines_reach_those_around() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    let runtime = shell.script_runtime.as_mut().unwrap();
    let leader = runtime.current_player_guid();
    let at = runtime.thing_position(leader).context("Nowhere")?;
    let mut put = |template: &str, away: f32| {
        let there = [at[0] + away, at[1], at[2]];
        let made = runtime.spawn_unowned_nex_thing(leader, template, there, [0.0; 3]);
        made.projectile_guid.context("nobody")
    };
    let (foe, friend, far) = (
        put("szlachta", 100.0)?,
        put("szlachta", -100.0)?,
        put("szlachta", 450.0)?,
    );
    let side = runtime
        .world_state
        .actor(leader)
        .and(runtime.actor_team(leader));
    let side = side.context("no side")? as u8;
    let teams = re_game::ActorTeams {
        now: side,
        own: side,
    };
    runtime.set_actor_teams(friend, teams);
    let strings = load_window_nls_catalog(&shell.provider);
    cast(runtime, &strings, "CloakTheGathering").context("no shadows")?;
    let said = cast(runtime, &strings, "Majesty").context("nobody awes")?;
    assert!(said.contains(&strings["majesty"]) && !said.contains('%'));
    live(&mut shell, &mut clock, 3);
    let runtime = shell.script_runtime.as_ref().unwrap();
    // Whether each is cloaked and awed.
    let under = |guid: i32| {
        let effects = runtime.carried_effects(guid);
        ["ef_disc_cloakthegathering", "ef_disc_majesty2"]
            .map(|name| effects.iter().any(|effect| effect.name == name))
    };
    assert_eq!(under(leader), [true, false]);
    assert_eq!(under(friend), [true, true]);
    assert_eq!(under(foe), [false, true]);
    assert_eq!(under(far), [false, false]);
    Ok(())
}

/// A soul called by the leader is on the leader's side and fights those who are not, and all
/// of it still holds once the game is saved and loaded.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn who_is_summoned_fights_for_the_summoner() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    let runtime = shell.script_runtime.as_mut().unwrap();
    let leader = runtime.current_player_guid();
    let before: BTreeSet<i32> = runtime.world_state.actors.keys().copied().collect();
    let strings = load_window_nls_catalog(&shell.provider);
    cast(runtime, &strings, "SummonSoul").context("nobody comes")?;
    let mut actors = runtime.world_state.actors.keys().copied();
    let soul = actors.find(|guid| !before.contains(guid));
    let soul = soul.context("no soul")?;
    let at = runtime.thing_position(leader).context("Nowhere")?;
    // Somewhere the leader sees.
    let collision = &shell.player.as_ref().context("No player")?.collision;
    let foe_at = (0..16).find_map(|turn| {
        let (y, x) = (turn as f32 * std::f32::consts::TAU / 16.0).sin_cos();
        let there = [at[0] + x * 200.0, at[1] + y * 200.0, at[2]];
        let ways = collision.find_ground_path(at, there, 24.0, 90.0, 18.0, 64.0);
        ways.map(|_| there)
    });
    let foe_at = foe_at.context("no room")?;
    let foe = runtime.spawn_unowned_nex_thing(leader, "szlachta", foe_at, [0.0; 3]);
    shell.apply_script_render_updates(&foe.render_updates);
    let foe = foe.projectile_guid.context("no foe")?;
    // Whose side one is on, how it thinks, whom it fights, how it feels and where it stands.
    let state = |shell: &WindowShell, guid: i32| {
        let runtime = shell.script_runtime.as_ref().unwrap();
        let actor = runtime.world_state.actor(guid).unwrap();
        (
            runtime.actor_team(guid),
            actor.ai_mode_raw,
            actor.target_guid,
            f32::from_bits(actor.health_bits),
            runtime.thing_position(guid),
        )
    };
    let (side, mode, ..) = state(&shell, soul);
    assert_eq!((side, mode), (state(&shell, leader).0, Some(2)));
    let whole = state(&shell, foe).3;
    let hurt = (0..20).any(|_| {
        live(&mut shell, &mut clock, 1);
        state(&shell, foe).3 < whole
    });
    assert!(hurt, "the soul does not fight");
    assert_eq!(state(&shell, soul).2, Some(foe));
    let before = [leader, soul, foe].map(|guid| state(&shell, guid));
    let temp = tempfile::tempdir()?;
    shell.game_data = temp.path().to_owned();
    shell.save_slot(1, None)?;
    shell.load_slot(1)?;
    let after = [leader, soul, foe].map(|guid| state(&shell, guid));
    for (before, after) in before.iter().zip(&after) {
        assert_eq!((before.0, before.3), (after.0, after.3));
        let [there, here] = [before.4, after.4].map(|at| glam::Vec3::from(at.unwrap()));
        assert!(there.distance(here) < 1.0, "{there} became {here}");
    }
    // An enemy forgets its fight and looks around anew; a pet stays a pet.
    assert_eq!(after[1].1, Some(2));
    let done = (0..40).any(|_| {
        live(&mut shell, &mut clock, 1);
        state(&shell, foe).3 <= 0.0
    });
    assert!(
        done,
        "after a load the soul fights no more: {:?}",
        state(&shell, soul)
    );
    Ok(())
}

/// A vampire who finds the leader uses the disciplines it has.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn enemies_use_their_disciplines() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    let runtime = shell.script_runtime.as_mut().unwrap();
    let leader = runtime.current_player_guid();
    let at = runtime.thing_position(leader).context("Nowhere")?;
    // Somewhere the leader is seen from.
    let collision = &shell.player.as_ref().context("No player")?.collision;
    let foe_at = (0..16).find_map(|turn| {
        let (y, x) = (turn as f32 * std::f32::consts::TAU / 16.0).sin_cos();
        let there = [at[0] + x * 200.0, at[1] + y * 200.0, at[2]];
        let ways = collision.find_ground_path(at, there, 24.0, 90.0, 18.0, 64.0);
        ways.map(|_| there)
    });
    let foe_at = foe_at.context("no room")?;
    let foe = runtime.spawn_unowned_nex_thing(leader, "tremereneo_da", foe_at, [0.0; 3]);
    shell.apply_script_render_updates(&foe.render_updates);
    let foe = foe.projectile_guid.context("no foe")?;
    let start = format!("discipline_cast_start actor={foe} ");
    let casts = |shell: &WindowShell| {
        let lines = shell.console.runtime.output().iter();
        let casts = lines.filter(|line| line.text.starts_with(&start));
        casts.count()
    };
    let cast = (0..60).any(|_| {
        live(&mut shell, &mut clock, 1);
        casts(&shell) != 0
    });
    let runtime = shell.script_runtime.as_ref().unwrap();
    let state = runtime.world_state.actor(foe);
    assert!(cast, "it uses none: {state:?}");
    Ok(())
}

/// The leader in the mines with a companion.
#[cfg(target_os = "windows")]
fn in_the_mines_with_a_companion(clock: &mut Instant) -> Result<WindowShell> {
    in_the_mines_through(None, clock)
}

#[cfg(target_os = "windows")]
fn in_the_mines_through(
    backend: Option<wgpu::Backend>,
    clock: &mut Instant,
) -> Result<WindowShell> {
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &root)?;
    let renderer = hidden_renderer_through(backend)?;
    let mut shell = with_wilhem(&Arc::new(provider), renderer)?;
    shell.remember_departure(&new_place("prague.nsc", "OldTown"));
    let runtime = shell.script_runtime.as_ref().context("No runtime")?;
    shell.persistent_rpg_state.capture_from_runtime(runtime);
    let mines = WindowLoadRequest::ChronicleScene {
        chronicle: "prague.nsc".into(),
        location: "SilverMinesNight".into(),
        scene: "SIMN_7_1.nsd".into(),
        entrance: None,
    };
    shell.try_scene_request(mines, None, None)?;
    live(&mut shell, clock, 1);
    Ok(shell)
}

/// A companion with someone to fight uses the disciplines it has, and strikes too.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn companions_use_their_disciplines() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines_with_a_companion(&mut clock)?;
    let runtime = shell.script_runtime.as_mut().unwrap();
    let leader = runtime.current_player_guid();
    let party = runtime.world_state.players.keys().copied();
    let companion = party.filter(|&guid| guid != leader).last();
    let companion = companion.context("no companion")?;
    let at = runtime.thing_position(leader).context("Nowhere")?;
    let collision = shell.player.as_ref().map(|player| &player.collision);
    let moved = runtime.teleport_party_near_endpoint(leader, leader, collision);
    let mut updates = moved;
    let foes = [60.0, 120.0, 180.0, 240.0].map(|x| {
        let foe_at = [at[0] + x, at[1], at[2]];
        let foe = runtime.spawn_unowned_nex_thing(leader, "tremereneo_da", foe_at, [0.0; 3]);
        updates.extend(foe.render_updates);
        foe.projectile_guid
    });
    for session in &mut runtime.sessions {
        let host = session.session.script_runtime.host_mut();
        for name in ["Potence", "Awe", "BloodHealing"] {
            host.set_actor_discipline_level(companion, name, 1);
        }
    }
    let foe = foes[0].context("no foe")?;
    let effects = &mut ScriptEffects::default();
    let fights = runtime.set_actor_attack_target(companion, foe, 0, effects, 0);
    assert!(fights, "it will not fight");
    // The leader just stands there and is to outlast the fight.
    let actor = runtime.world_state.actors.get_mut(&leader);
    actor.context("no leader")?.health_bits = 1.0e6_f32.to_bits();
    // The companion has a wound to heal.
    let actor = runtime.world_state.actors.get_mut(&companion);
    let actor = actor.context("no companion")?;
    let max_health = actor.max_health_bits;
    let health = (f32::from_bits(max_health) * 0.2).to_bits();
    actor.health_bits = health;
    for session in &mut runtime.sessions {
        let host = session.session.script_runtime.host_mut();
        host.seed_actor_health_profile_bits(companion, health, max_health);
    }
    shell.apply_script_render_updates(&updates);
    let did = |shell: &WindowShell, what: &str| {
        let start = format!("{what} actor={companion} ");
        let mut lines = shell.console.runtime.output().iter();
        lines.any(|line| line.text.starts_with(&start))
    };
    let both = (0..60).any(|_| {
        live(&mut shell, &mut clock, 1);
        did(&shell, "discipline_cast_end") && did(&shell, "combat_attack_start")
    });
    assert!(both, "it only does one of them");
    Ok(())
}

/// A companion from another scene walks after the leader, steps aside when the leader is in the
/// way of its shot, shoots as one shoots a crossbow, and puts that away when the bolts are gone.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn companions_see_to_their_shots() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines_with_a_companion(&mut clock)?;
    let runtime = shell.script_runtime.as_mut().unwrap();
    let leader = runtime.current_player_guid();
    let party = runtime.world_state.players.keys().copied();
    let companion = party.filter(|&guid| guid != leader).last();
    let companion = companion.context("no companion")?;
    let collision = shell.player.as_ref().map(|player| &player.collision);
    let mut updates = runtime.teleport_party_near_endpoint(leader, leader, collision);
    let near = runtime.thing_position(companion).context("Nowhere")?;
    // The leader stands between them, along the tunnel.
    let place = |x: f32| [near[0] - x, near[1], near[2]];
    let mut spawn = |runtime: &mut re_game::sim::GameRuntime, name: &str, x: f32| {
        let made = runtime.spawn_unowned_nex_thing(leader, name, place(x), [0.0; 3]);
        updates.extend(made.render_updates);
        made.projectile_guid.with_context(|| format!("no {name}"))
    };
    let foe = spawn(runtime, "tremereneo_da", 260.0)?;
    let crossbow = spawn(runtime, "crossBow", 0.0)?;
    let mut effects = runtime.pickup_world_item(crossbow, companion);
    updates.append(&mut effects.render_updates);
    let mut change = ScriptEffects::default();
    assert!(runtime.change_actor_weapon(companion, crossbow, &mut change));
    updates.append(&mut change.render_updates);
    let effects = &mut Default::default();
    assert!(runtime.set_actor_attack_target(companion, foe, 0, effects, 0));
    shell.apply_script_render_updates(&updates);
    shell.player.as_mut().unwrap().controller.position = place(100.0);
    let stands = |shell: &WindowShell| {
        let runtime = shell.script_runtime.as_ref();
        runtime.and_then(|runtime| runtime.thing_position(companion))
    };
    let said = |shell: &WindowShell, start: &str| {
        let mut lines = shell.console.runtime.output().iter();
        lines.find_map(|line| Some(line.text.strip_prefix(start)?.to_owned()))
    };
    let shot = format!("combat_projectile_fire actor={companion} target={foe} ");
    let shoots = (0..20).any(|_| {
        live(&mut shell, &mut clock, 1);
        said(&shell, &shot).is_some()
    });
    assert!(shoots, "it does not shoot");
    let now = stands(&shell).context("Nowhere")?;
    assert!((now[1] - near[1]).abs() > 15.0, "{near:?} {now:?}");
    let swing = said(&shell, &format!("combat_attack_start actor={companion} "));
    let swing = swing.context("no attack")?;
    assert!(swing.contains(" motion_mode=73 "), "{swing}");

    let runtime = runtime_of(&mut shell);
    runtime.weapon_attack_ammo_current.insert((crossbow, 0), 0);
    let shots = |shell: &WindowShell| {
        let lines = shell.console.runtime.output().iter();
        lines.filter(|line| line.text.starts_with(&shot)).count()
    };
    live(&mut shell, &mut clock, 2);
    let fired = shots(&shell);
    live(&mut shell, &mut clock, 3);
    assert_eq!(shots(&shell), fired);
    let runtime = runtime_of(&mut shell);
    let in_hand = |runtime: &GameRuntime| Some(runtime.actor_active_weapon_item(companion)?.0);
    assert_eq!(in_hand(runtime), Some(crossbow));
    let made = runtime.spawn_unowned_nex_thing(leader, "broadsword", near, [0.0; 3]);
    let sword = made.projectile_guid.context("no sword")?;
    shell.apply_script_render_updates(&made.render_updates);
    let taken = runtime_of(&mut shell).pickup_world_item(sword, companion);
    shell.apply_window_script_effects("pickup", taken);
    live(&mut shell, &mut clock, 3);
    assert_eq!(in_hand(runtime_of(&mut shell)), Some(sword));

    // With the fight over it goes after the leader.
    runtime_of(&mut shell).clear_actor_combat_target(companion);
    let from = stands(&shell).context("Nowhere")?;
    shell.player.as_mut().unwrap().controller.position = place(-400.0);
    for _ in 0..60 {
        clock += Duration::from_millis(50);
        re_core::clock::tick(clock);
        shell.tell_where_the_player_stands();
        shell.advance_actor_combat_targets();
        shell.advance_party_follow_locomotion(0.05);
    }
    let to = stands(&shell).context("Nowhere")?;
    assert!(to[0] - from[0] > 100.0, "{from:?} {to:?}");
    // What is drawn goes along.
    let plan = shell.scene_plan.as_ref().context("no plan")?;
    let mut drawn = plan.instances.iter();
    let drawn = drawn.find(|instance| instance.thing_guid == companion as u32);
    assert_eq!(drawn.and_then(|drawn| drawn.first_frame_position), Some(to));
    Ok(())
}

/// A submachine gun goes on firing for as long as the mouse button is held over its target, or
/// wherever the cursor points at when it was fired at the ground.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn a_held_button_keeps_a_gun_firing() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines_with_a_companion(&mut clock)?;
    let runtime = shell.script_runtime.as_mut().unwrap();
    let leader = runtime.current_player_guid();
    let from = runtime.actor_position(leader).context("Nowhere")?;
    let mut updates = Vec::new();
    let mut spawn = |runtime: &mut GameRuntime, name: &str, x: f32| {
        let at = [from[0] - x, from[1], from[2]];
        let made = runtime.spawn_unowned_nex_thing(leader, name, at, [0.0; 3]);
        updates.extend(made.render_updates);
        made.projectile_guid.with_context(|| format!("no {name}"))
    };
    let foe = spawn(runtime, "tremereneo_da", 200.0)?;
    let gun = spawn(runtime, "submachineGun", 0.0)?;
    let mut effects = runtime.pickup_world_item(gun, leader);
    updates.append(&mut effects.render_updates);
    let mut change = ScriptEffects::default();
    assert!(runtime.change_actor_weapon(leader, gun, &mut change));
    updates.append(&mut change.render_updates);
    // The foe takes it all standing still, its thoughts paused.
    let actor = runtime.world_state.actors.get_mut(&foe).context("no foe")?;
    actor.flags |= 4;
    actor.health_bits = 1.0e6_f32.to_bits();
    shell.apply_script_render_updates(&updates);
    shell.repeat_attack = false;

    let lines = |shell: &WindowShell, start: &str| {
        let lines = shell.console.runtime.output().iter();
        lines.filter(|line| line.text.starts_with(start)).count()
    };
    let begun = format!("combat_attack_start actor={leader} ");
    let shots = format!("combat_projectile_fire actor={leader} ");
    let order = |shell: &mut WindowShell| {
        let runtime = shell.script_runtime.as_ref().unwrap();
        let target = runtime.actor_target_for_guid(foe, from).unwrap();
        shell.order_player_attack(target, from, false, false);
    };
    let load = |shell: &mut WindowShell, rounds: u32| {
        let runtime = runtime_of(shell);
        runtime.weapon_attack_ammo_current.insert((gun, 0), rounds);
    };

    // One click, one shot.
    load(&mut shell, 30);
    order(&mut shell);
    live(&mut shell, &mut clock, 3);
    assert_eq!((lines(&shell, &begun), lines(&shell, &shots)), (1, 1));

    // Held for three seconds, it fires three rounds a second.
    shell.desktop_input.pointer.left_button = true;
    shell.model_rollover_target = Some(foe);
    order(&mut shell);
    live(&mut shell, &mut clock, 3);
    let fired = lines(&shell, &shots) - 1;
    assert!((7..=10).contains(&fired), "{fired}");
    assert_eq!(lines(&shell, &begun), 2);
    // Each shot spends a burst of three bullets.
    let runtime = runtime_of(&mut shell);
    let burst = runtime.weapon_combat_stats["submachinegun"].attack_modes[0].ammo_cost;
    assert_eq!(burst, Some(3));
    let left = runtime.weapon_attack_ammo_current[&(gun, 0)];
    assert_eq!(left as usize, 30 - 3 * (fired + 1));
    assert!(shell.player_attack_busy());

    // Off its target, or with the button let go, it falls silent.
    shell.model_rollover_target = None;
    live(&mut shell, &mut clock, 1);
    let fired = lines(&shell, &shots);
    live(&mut shell, &mut clock, 2);
    assert_eq!(lines(&shell, &shots), fired);
    assert!(!shell.player_attack_busy());

    // An empty one clicks away.
    let clicks = format!("combat_attack_whiff actor={leader} target={foe} ");
    load(&mut shell, 0);
    shell.model_rollover_target = Some(foe);
    order(&mut shell);
    live(&mut shell, &mut clock, 2);
    assert_eq!(lines(&shell, &shots), fired);
    assert!(lines(&shell, &clicks) >= 4, "{}", lines(&shell, &clicks));
    shell.desktop_input.pointer.left_button = false;
    live(&mut shell, &mut clock, 2);

    // Fired at the ground, it goes on there and not at whoever the cursor is over.
    load(&mut shell, 30);
    let (width, height) = shell.surface_size().context("no surface")?;
    let middle = winit::dpi::PhysicalPosition::new(width as f64 / 2.0, height as f64 / 2.0);
    shell.desktop_input.pointer.last_cursor = Some(middle);
    let spot = shell.mouse_world_hit().context("no ground")?.position;
    shell.desktop_input.pointer.middle_button = true;
    assert!(shell.start_player_ground_shot(spot, false));
    live(&mut shell, &mut clock, 2);
    let more = lines(&shell, &shots) - fired;
    assert!((4..=7).contains(&more), "{more}");
    shell.desktop_input.pointer.last_cursor = None;
    live(&mut shell, &mut clock, 1);
    let fired = lines(&shell, &shots);
    live(&mut shell, &mut clock, 2);
    assert_eq!(lines(&shell, &shots), fired);
    Ok(())
}

/// `SCENE_LOG` is a folder the record goes to; `SCENE_PART` ("2/8") names the share of the
/// scenes to play, so several can run at once.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA, SCENE_LOG and a Windows GPU"]
fn every_scene_plays() -> Result<()> {
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let out = PathBuf::from(std::env::var("SCENE_LOG")?);
    let part = std::env::var("SCENE_PART").unwrap_or("0/1".into());
    let (part, parts) = part.split_once('/').context("SCENE_PART")?;
    let (part, parts) = (part.parse::<usize>()?, parts.parse::<usize>()?);
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &root)?;
    let provider = Arc::new(provider);
    let mut chronicles = re_scene::load_chronicles(&provider)?;
    chronicles.sort_by_key(|c| c.name.to_ascii_lowercase().starts_with("mp_"));
    let log = re_game::ScriptCallLog::default();
    let mut scripts = re_game::load_game_script_runtime(&provider)?;
    scripts.host_mut().listen(log.clone());
    let mut renderer = Some(hidden_renderer()?);
    // Everyone comes from where Wilhem has just joined them.
    let start = {
        let mut shell = with_wilhem(&provider, renderer.take().context("No renderer")?)?;
        shell.remember_departure(&new_place("prague.nsc", "OldTown"));
        let runtime = shell.script_runtime.as_ref().context("No runtime")?;
        shell.persistent_rpg_state.capture_from_runtime(runtime);
        renderer = shell.renderer.take();
        shell.persistent_rpg_state
    };
    anyhow::ensure!(start.saved_companions.len() == 1, "Wilhem stays behind");
    let mut record = String::new();
    let mut clock = Instant::now();
    let scenes = tools::enumerate_scene_paths(&provider);
    for path in scenes.iter().skip(part).step_by(parts) {
        let scene = path
            .rsplit(['\\', '/'])
            .next()
            .unwrap()
            .split('.')
            .next()
            .unwrap();
        // What every scene of a place shares is played with each of them.
        if scene.chars().nth(2) == Some('_') {
            continue;
        }
        // Each scene starts a game of its own.
        let mut shell = WindowShell {
            renderer: renderer.take(),
            provider: provider.clone(),
            codex_runtime_template: Some(scripts.clone()),
            persistent_rpg_state: start.clone(),
            ..Default::default()
        };
        let place = place_of(&chronicles, scene);
        // Who may be with the leader by then.
        let then = place
            .as_ref()
            .map(|(chronicle, _)| chronicle.to_ascii_lowercase());
        let company = match then.as_deref() {
            Some("prague" | "vienna") => ["Wilhem", "Serena", "Erik"],
            _ => ["Pink", "Lily", "Samuel"],
        };
        let along = &mut shell.persistent_rpg_state.saved_companions;
        let one = along[0].clone();
        along.clear();
        for (index, name) in company.into_iter().enumerate() {
            let mut one = one.clone();
            one.name = name.to_owned();
            if index > 0 {
                one.guid = 900_000 + index as u32;
                one.unarmed_guid = None;
            }
            along.push(one);
        }
        let request = match &place {
            Some((chronicle, location)) => WindowLoadRequest::ChronicleScene {
                chronicle: chronicle.clone(),
                location: location.clone(),
                scene: scene.to_owned(),
                entrance: None,
            },
            None => WindowLoadRequest::Scene(path.clone()),
        };
        let (chronicle, location) = place.unwrap_or_default();
        writeln!(record, "S\t{scene}\t{chronicle}\t{location}")?;
        log.lock().unwrap().clear();
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            shell.try_scene_request(request, None, None)?;
            play(&mut shell, &mut clock);
            anyhow::Ok(())
        }));
        match done {
            Ok(Ok(())) => {}
            Ok(Err(error)) => writeln!(record, "E\t{error:#}")?,
            Err(_) => writeln!(record, "E\tpanic")?,
        }
        let mut calls = BTreeMap::<String, usize>::new();
        for call in log.lock().unwrap().drain(..) {
            *calls.entry(call).or_default() += 1;
        }
        for (call, times) in calls {
            writeln!(record, "{call}\t×{times}")?;
        }
        renderer = shell.renderer.take();
        let gpu = renderer.as_ref().context("No renderer")?;
        gpu.queue().submit([]);
        gpu.device().poll(wgpu::PollType::wait_indefinitely())?;
    }
    std::fs::write(out.join(format!("scenes{part}.txt")), record)?;
    Ok(())
}

/// The chronicle's own script has it snow wherever the sky is open over Vienna, and a save
/// keeps the weather. A new chronicle starts with a clear sky.
#[test]
#[ignore = "Needs game data and a display"]
fn it_snows_in_vienna() -> Result<()> {
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &root)?;
    let mut shell = with_wilhem(&Arc::new(provider), hidden_renderer()?)?;
    let mut clock = Instant::now();
    let mut falls = |shell: &mut WindowShell, chronicle: &str, location: &str| -> Result<_> {
        let request = WindowLoadRequest::Chronicle {
            chronicle: chronicle.into(),
            location: Some(location.into()),
            entrance: None,
        };
        shell.try_scene_request(request, None, None)?;
        live(shell, &mut clock, 1);
        let runtime = shell.script_runtime.as_ref().context("nothing runs")?;
        let things = runtime.world_state.things.iter();
        let falling = things
            .filter(|(_, thing)| thing.in_world)
            .filter_map(|(&guid, _)| runtime.thing_template_name(guid))
            .filter(|name| ["snow", "drizzle"].contains(&name.as_str()))
            .collect::<Vec<_>>();
        Ok(falling)
    };
    for location in ["OutterStradt", "InnerStradt"] {
        assert_eq!(falls(&mut shell, "vienna.nsc", location)?, ["snow"]);
    }
    let saved = shell.snapshot_slot(None)?.campaign.state();
    assert_eq!(saved.script.as_deref(), Some("ViennaChronicle"));
    assert_eq!(saved.weather, "snow");
    assert_eq!(saved.portal[1], 15);
    assert_ne!(saved.portal[0], 0);
    assert_eq!(falls(&mut shell, "london.nsc", "WestLondon")?, ["drizzle"]);
    Ok(())
}

/// Whatever was gained in the dark ages is gone when the leader wakes in London.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn the_purse_is_empty_on_waking() -> Result<()> {
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &root)?;
    let mut shell = with_wilhem(&Arc::new(provider), hidden_renderer()?)?;
    let gold = |shell: &WindowShell| Some(shell.script_runtime.as_ref()?.current_player_gold());
    shell.run_game_command("cash", &["500".into()])?;
    assert_eq!(gold(&shell), Some(500));
    let request = WindowLoadRequest::Chronicle {
        chronicle: "london.nsc".into(),
        location: Some("SocietyOfLeopold3".into()),
        entrance: None,
    };
    shell.try_scene_request(request, None, None)?;
    live(&mut shell, &mut Instant::now(), 1);
    assert_eq!(gold(&shell), Some(0));
    Ok(())
}

/// The dead man in the knights' cells gets up while the camera stands still, walks to the lever
/// and opens the door with it.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn the_dead_man_opens_the_door() -> Result<()> {
    const GET_UP: i32 = 2;
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &root)?;
    let mut shell = with_wilhem(&Arc::new(provider), hidden_renderer()?)?;
    let request = WindowLoadRequest::Chronicle {
        chronicle: "vienna.nsc".into(),
        location: Some("TeutonicKnightBase4".into()),
        entrance: None,
    };
    shell.try_scene_request(request, None, None)?;
    let runtime = shell.script_runtime.as_mut().context("nothing runs")?;
    while runtime.abort_live_conversation(true).is_some() {}
    let mut values = vec![CodexHostValue::Int(GET_UP)];
    values.resize(5, CodexHostValue::FloatBits(0));
    for session in &mut runtime_of(&mut shell).sessions {
        session.session.invoke_callbacks_with_args("timer", &values);
    }
    shell.script_camera_owned = false;
    let mut clock = Instant::now();
    let mut held = false;
    let mut swung = std::collections::BTreeSet::new();
    let mut swung_when_shown = 0;
    for _ in 0..30 * 20 {
        clock += Duration::from_millis(50);
        re_core::clock::tick(clock);
        let player = shell.player.take();
        let collision = player.as_ref().map(|player| &player.collision);
        let runtime = runtime_of(&mut shell);
        let report = runtime.advance_timers(collision);
        for update in &report.render_updates {
            if let ScriptRenderUpdate::RotatePivot { thing_handle, .. } = *update {
                let name = runtime.thing_template_name(thing_handle as i32);
                if name.is_some_and(|name| name == "metal_swing_2") {
                    swung.insert(thing_handle);
                }
            }
        }
        shell.player = player;
        for event in &report.sequence_events {
            held |= matches!(event, ScriptSequenceEvent::CameraHeld);
            if let ScriptSequenceEvent::CameraPathStarted { path_name, .. } = event
                && path_name.as_deref() == Some("DoorOpen.ncp")
            {
                swung_when_shown = swung.len();
            }
        }
        shell.apply_local_script_sequence_event_effects(&report.sequence_events);
    }
    assert!(held && shell.script_camera_owned);
    // The door the count left by, and the one of the cell.
    assert_eq!(swung_when_shown, 2);
    Ok(())
}

/// Who melds with the earth looks like the floor there.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn earth_covers_who_melds_with_it() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    let strings = load_window_nls_catalog(&shell.provider);
    let runtime = runtime_of(&mut shell);
    let leader = runtime.current_player_guid();
    cast(runtime, &strings, "EarthMeld").context("no meld")?;
    live(&mut shell, &mut clock, 1);
    let runtime = runtime_of(&mut shell);
    let thing = runtime.world_state.thing(leader).context("nobody")?;
    let earth = thing.shell.as_ref().and_then(|shell| shell.material_name);
    let mut hosts = runtime.sessions.iter();
    let earth = hosts.find_map(|session| {
        let host = session.session.script_runtime.host();
        host.string_value(earth?).map(str::to_owned)
    });
    let earth = earth.context("no shell")?;
    let queue = shell.renderer.as_ref().context("no renderer")?.queue();
    let scene = shell.scene_renderer.as_mut().context("no scene")?;
    let shown = scene.set_model_shell_for_thing_guid(queue, leader as u32, &earth, 1.0, 0);
    assert!(shown, "{earth}");
    // It is itself again wherever it goes from here, and once the game is loaded.
    let melded = |shell: &WindowShell| {
        let runtime = shell.script_runtime.as_ref().unwrap();
        let actor = runtime.world_state.actor(leader).unwrap();
        let effects = runtime.carried_effects(leader);
        let effects = effects.iter().filter(|e| e.name.contains("earthmeld"));
        (effects.count(), actor.flags, actor.flags2)
    };
    let before = melded(&shell);
    assert_eq!(before.0, 3);
    let temp = tempfile::tempdir()?;
    shell.game_data = temp.path().to_owned();
    shell.save_slot(1, None)?;
    shell.load_slot(1)?;
    live(&mut shell, &mut clock, 1);
    let after = melded(&shell);
    assert_eq!(after.0, 0);
    let thing = runtime_of(&mut shell).world_state.thing(leader);
    assert!(thing.is_some_and(|thing| thing.shell.is_none()));
    Ok(())
}

fn runtime_of(shell: &mut WindowShell) -> &mut GameRuntime {
    shell.script_runtime.as_mut().expect("nothing runs")
}

/// The controlled vampire goes out of its mind at the height of its frenzy and comes to itself
/// again. A new rank makes it hardier.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn frenzy_and_rank_change_the_leader() -> Result<()> {
    const FRENZY: i32 = 8;
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    let guid = runtime_of(&mut shell).current_player_guid();
    let max_health = |shell: &mut WindowShell| {
        let actor = runtime_of(shell).world_state.actor(guid).cloned();
        actor.map_or(0.0, |actor| f32::from_bits(actor.max_health_bits))
    };
    let before = max_health(&mut shell);
    let award = re_game::RuntimeWorldCommand::PlayerAwardExperience {
        player_guid: guid,
        xp: 5_000,
    };
    runtime_of(&mut shell).world_state.apply_command(&award);
    live(&mut shell, &mut clock, 1);
    assert_eq!(max_health(&mut shell), before + 20.0);

    let frenzied = |shell: &mut WindowShell| {
        let actor = runtime_of(shell).world_state.actor(guid);
        actor.is_some_and(re_game::RuntimeActorState::is_frenzied)
    };
    runtime_of(&mut shell).apply_actor_base_stat_delta(guid, FRENZY, 100.0);
    live(&mut shell, &mut clock, 4);
    assert!(frenzied(&mut shell));
    // It burns out by itself.
    live(&mut shell, &mut clock, 25);
    assert!(!frenzied(&mut shell));
    Ok(())
}

/// Wounds bleed, spark and burn, monsters lose pieces and heads, and everyone dies as fits the
/// wound.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn wounds_and_deaths_look_their_part() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    shell.run_game_command("god", &["on".into()])?;
    let leader = runtime_of(&mut shell).current_player_guid();
    let next = |shell: &mut WindowShell| {
        let things = &runtime_of(shell).world_state.things;
        things.keys().next_back().map_or(0, |guid| guid + 1)
    };
    // What has been made since and is still there.
    let there = |shell: &mut WindowShell, since: i32| {
        let runtime = runtime_of(shell);
        let things = runtime.world_state.things.range(since..);
        let guids = things
            .filter(|(_, thing)| !thing.removed && thing.flags & THING_FLAG_REMOVE == 0)
            .map(|(&guid, _)| guid)
            .collect::<Vec<_>>();
        guids
            .into_iter()
            .filter_map(|guid| Some((guid, runtime.thing_template_name(guid)?.to_lowercase())))
            .collect::<Vec<_>>()
    };
    let count = |things: &[(i32, String)], name: &str| {
        things.iter().filter(|(_, it)| it.starts_with(name)).count()
    };
    let sword = HurtBy::Blow { weapon_flags: 0x40 };
    let make = |shell: &mut WindowShell, clock: &mut Instant, template: &str| -> Result<i32> {
        let since = next(shell);
        shell.run_game_command("addthing", &[template.into()])?;
        live(shell, clock, 1);
        let made = there(shell, since);
        let made = made.iter().find(|(_, name)| name == template);
        Ok(made.context("Nobody came")?.0)
    };
    // Returns what a wound leaves around.
    let wound = |shell: &mut WindowShell, guid: i32, damage: f32, kind: i32, by: HurtBy| {
        let since = next(shell);
        let runtime = runtime_of(shell);
        let target = runtime.actor_target_for_guid(guid, [0.0; 3]).unwrap();
        runtime.damage_actor(target, damage, kind, leader, None);
        runtime.tell_what_hurt(guid, by);
        let begun = Instant::now();
        shell.play_actor_hurts();
        println!("took {:?}", begun.elapsed());
        (since, there(shell, since))
    };

    let guid = make(&mut shell, &mut clock, "zombu")?;
    let (since, marks) = wound(&mut shell, guid, 1.0, 1, HurtBy::Other);
    assert_eq!(count(&marks, "blood0"), 1);
    live(&mut shell, &mut clock, 1);
    assert_eq!(count(&there(&mut shell, since), "blood0"), 0);
    let (_, marks) = wound(&mut shell, guid, 10.0, 3, HurtBy::Other);
    assert!(count(&marks, "syssfx_electricsparks") > 0);
    let (since, marks) = wound(&mut shell, guid, 10.0, 4, HurtBy::Other);
    assert_eq!(count(&marks, "syssfx_firedynalight"), 1);
    live(&mut shell, &mut clock, 1);
    assert_eq!(count(&there(&mut shell, since), "syssfx_fire"), 0);

    // A few blows with a sword take its head off sooner or later.
    let mut heads = 0;
    for _ in 0..12 {
        let guid = make(&mut shell, &mut clock, "zombu")?;
        for _ in 0..3 {
            heads += count(&wound(&mut shell, guid, 24.0, 1, sword).1, "zombu_head");
        }
        let headless = runtime_of(&mut shell).world_state.actor(guid).cloned();
        let headless = headless.is_some_and(|actor| actor.flags2 & THING_AF2_ISBEHEADED != 0);
        assert_eq!(headless, heads > 0);
        if headless {
            break;
        }
    }
    assert_eq!(heads, 1);

    let guid = make(&mut shell, &mut clock, "nosferatuneo_da")?;
    let (since, marks) = wound(&mut shell, guid, 500.0, 1, sword);
    assert_eq!(count(&marks, "skeleton_4"), 1);
    assert!(count(&marks, "vampdeathsmoke") > 0);
    live(&mut shell, &mut clock, 7);
    assert_eq!(count(&there(&mut shell, since), "skeleton_4"), 0);

    let guid = make(&mut shell, &mut clock, "golem")?;
    let (_, marks) = wound(&mut shell, guid, 500.0, 1, sword);
    assert!(count(&marks, "gib_4_") >= 16);
    // The stones it breaks into are seen, not only the dust they trail.
    let guids = marks.iter().filter(|(_, name)| name.starts_with("gib_4_"));
    let drawables = &shell.scene_plan.as_ref().unwrap().drawables;
    for &(guid, _) in guids {
        let drawn = |it: &re_scene::RenderSceneDrawable| it.thing_guid == guid as u32;
        assert!(drawables.iter().any(drawn));
    }
    let golem = runtime_of(&mut shell).world_state.thing(guid);
    assert!(golem.is_none_or(|golem| golem.removed));

    // One who wants no blood sees no pieces and no bones either, and a blow that would take a
    // head kills instead.
    shell
        .options
        .user
        .set(re_config::GAME_OPTIONS, "NoBlood", 1);
    let guid = make(&mut shell, &mut clock, "golem")?;
    let (_, marks) = wound(&mut shell, guid, 500.0, 1, sword);
    assert_eq!(count(&marks, "gib"), 0);
    let golem = runtime_of(&mut shell).world_state.thing(guid);
    assert!(golem.is_none_or(|golem| golem.removed));
    let guid = make(&mut shell, &mut clock, "nosferatuneo_da")?;
    let (_, marks) = wound(&mut shell, guid, 500.0, 1, sword);
    assert_eq!(count(&marks, "skeleton"), 0);
    let mut struck_dead = false;
    for _ in 0..12 {
        let guid = make(&mut shell, &mut clock, "zombu")?;
        for _ in 0..3 {
            let (_, marks) = wound(&mut shell, guid, 24.0, 1, sword);
            assert_eq!(count(&marks, "zombu_head") + count(&marks, "blood"), 0);
            let zombie = runtime_of(&mut shell).world_state.actor(guid);
            let zombie = zombie.context("The zombie is gone")?;
            assert_eq!(zombie.flags2 & THING_AF2_ISBEHEADED, 0);
            struck_dead = zombie.flags & re_game::sim::THING_AF_DEAD != 0;
            if struck_dead {
                break;
            }
        }
        if struck_dead {
            break;
        }
    }
    assert!(struck_dead);
    Ok(())
}

/// Burning wounds, torches in hands and explosions give off light for as long as they burn.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn burning_things_give_off_light() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    shell.run_game_command("god", &["on".into()])?;
    let leader = runtime_of(&mut shell).current_player_guid();
    let lights = |shell: &mut WindowShell| shell.shining_things(re_core::clock::now());
    let begun = Instant::now();
    let before = lights(&mut shell).len();
    println!("all things looked over in {:?}", begun.elapsed());
    let begun = Instant::now();
    lights(&mut shell);
    println!("and once more in {:?}", begun.elapsed());

    let runtime = runtime_of(&mut shell);
    let place = runtime.thing_position(leader).unwrap();
    shell.show_wound(&re_game::sim::ActorHurt {
        actor_guid: leader,
        damage: 10.0,
        damage_type: 4,
        killed: false,
        attacker_guid: 0,
        by: HurtBy::Other,
    });
    let burning = lights(&mut shell);
    let wound = burning.iter().find(|light| light.intensity == 180.0);
    let wound = wound.context("The wound is dark")?;
    let apart = glam::Vec3::from_array(wound.position).distance(glam::Vec3::from_array(place));
    assert!(apart < 120.0, "{apart}");
    shell.sync_thing_lights(re_core::clock::now());
    let renderer = shell.scene_renderer.as_ref().context("Nothing is drawn")?;
    assert_eq!(renderer.stats().world_dynamic_lights, before + 1);
    assert!(renderer.lit_surface_count() > 0);
    live(&mut shell, &mut clock, 2);
    assert_eq!(lights(&mut shell).len(), before);

    // An explosion flares up and dies down, and its light goes with it.
    shell.run_game_command("addthing", &["exp_flash".into()])?;
    let mut brightest = 0.0f32;
    for _ in 0..200 {
        clock += Duration::from_millis(16);
        re_core::clock::tick(clock);
        shell.advance_active_explosions(re_core::clock::now());
        let shining = lights(&mut shell);
        brightest = shining
            .iter()
            .fold(brightest, |most, light| most.max(light.intensity));
    }
    assert!(brightest > 100.0, "{brightest}");
    assert_eq!(lights(&mut shell).len(), before);

    // Those who carry torches light the way with them.
    shell.try_scene_request(new_place("prague.nsc", "OldTown"), None, None)?;
    live(&mut shell, &mut clock, 1);
    let torches = lights(&mut shell);
    let torches = torches.iter().filter(|light| light.intensity == 270.0);
    for torch in torches.clone() {
        let runtime = shell.script_runtime.as_ref().context("No game")?;
        let guid = torch.thing_guid as i32;
        let bearer = shell.dynamic_model_attachments[&guid].parent_guid;
        let bearer = runtime.thing_position(bearer).context("Nobody holds it")?;
        let height = torch.position[2] - bearer[2];
        assert!((10.0..150.0).contains(&height), "{height}");
    }
    assert!(torches.count() > 0);
    Ok(())
}

/// The light of a thing brightens the walls and floor around it, and leaves no trace once out.
#[test]
#[ignore = "GAME_DATA and a GPU"]
fn the_light_of_a_thing_falls_on_the_world() -> Result<()> {
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let config = re_render::OffscreenRenderConfig::default();
    let renderer = pollster::block_on(re_render::HeadlessRenderer::new(config))?;
    let mut scene = load_headless_scene_pipeline(&root, "P1_IN4D.nsd", &renderer)?;
    let camera = scene.default_debug_camera();
    let ahead = camera.eye_position_vec3() + camera.forward_vector() * 150.0;
    let light = re_scene::ThingLight {
        intensity: 270.0,
        radius: 270.0,
        attenuation: 1.0,
        color_rgb: [239.0, 176.0, 29.0],
        light_type: 0,
        style_id: 0,
    };
    let light = light.shining_from(1, ahead.to_array());
    let light = light.context("The light is out")?;
    let mut draw = |lights: &[re_scene::WorldDynamicLightUpload]| {
        // The second picture has the shadows settled.
        scene.set_thing_lights(renderer.device(), lights);
        scene.set_animation_time_ms(renderer.queue(), 0, None);
        renderer.render_scene_offscreen(&mut scene)?;
        scene.set_animation_time_ms(renderer.queue(), 0, None);
        let picture = renderer.render_scene_offscreen(&mut scene)?;
        anyhow::Ok(picture.brightness as f64)
    };
    let same = |left: f64, right: f64| (left / right - 1.0).abs() < 0.001;
    let dark = draw(&[])?;
    let lit = draw(&[light])?;
    assert!(lit > dark * 1.02, "{dark} {lit}");
    // The same light among others in another place of the list shines the same.
    let far = re_scene::WorldDynamicLightUpload {
        thing_guid: 2,
        position: [1.0e6; 3],
        ..light
    };
    assert!(same(draw(&[far, light])?, lit));
    let again = draw(&[])?;
    assert!(same(again, dark), "{dark} {again}");
    Ok(())
}

/// Fire scorches the floor for a while, and a severed head leaves blood where it lands.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn blasts_and_thrown_pieces_leave_marks() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    shell.run_game_command("god", &["on".into()])?;
    let leader = runtime_of(&mut shell).current_player_guid();
    let marks = |shell: &WindowShell, name: &str| {
        let marks = shell.scene_renderer.as_ref().unwrap().marks();
        let marks = marks.iter().filter(|mark| mark.material_name == name);
        marks.map(|mark| mark.strength).collect::<Vec<_>>()
    };
    // Things fly and burn on as they do in a game.
    let burn = |shell: &mut WindowShell, clock: &mut Instant, seconds: usize| {
        *clock = (*clock).max(Instant::now());
        for _ in 0..seconds * 50 {
            *clock += Duration::from_millis(20);
            re_core::clock::tick(*clock);
            let now = re_core::clock::now();
            shell.advance_active_explosions(now);
            shell.advance_active_projectiles(0.02);
            shell.sync_surface_marks(now);
        }
    };
    shell.run_game_command("addthing", &["exp_firestorm".into()])?;
    burn(&mut shell, &mut clock, 2);
    let scorched = marks(&shell, "bulletmark1");
    println!("{} surfaces scorched", scorched.len());
    assert!(!scorched.is_empty() && scorched.iter().all(|&strength| strength == 1.0));

    shell.throw_pieces(leader, &[("szlachta_head".into(), 0)], leader);
    burn(&mut shell, &mut clock, 4);
    let bloody = marks(&shell, "dclbloodspatter3");
    println!("{} surfaces bloodied", bloody.len());
    assert!(!bloody.is_empty());
    // A model come or gone changes nothing about the marks.
    assert_eq!(marks(&shell, "bulletmark1").len(), scorched.len());

    burn(&mut shell, &mut clock, 22);
    assert!(marks(&shell, "bulletmark1").is_empty());
    assert!(marks(&shell, "dclbloodspatter3").is_empty());
    Ok(())
}

/// Heads and pieces of a body fly off, come down and lie there until their time is over.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn thrown_pieces_are_seen_flying() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    shell.run_game_command("god", &["on".into()])?;
    let since = |shell: &mut WindowShell| {
        let things = &runtime_of(shell).world_state.things;
        things.keys().next_back().map_or(0, |guid| guid + 1)
    };
    let drawn_at = |shell: &WindowShell, guid: i32| {
        let instances = &shell.scene_plan.as_ref()?.instances;
        let instance = instances.iter().find(|it| it.thing_guid == guid as u32)?;
        let renderer = shell.scene_renderer.as_ref()?;
        let hidden = renderer.hidden_model_thing_indices();
        let place = renderer.model_thing_placement(instance.thing_index)?.0;
        (!hidden.contains(&instance.thing_index)).then(|| glam::Vec3::from_array(place))
    };
    let first = since(&mut shell);
    shell.run_game_command("addthing", &["zombu".into()])?;
    live(&mut shell, &mut clock, 1);
    let runtime = runtime_of(&mut shell);
    let body = runtime.world_state.actors.range(first..).next();
    let body = *body.context("Nobody came")?.0;

    for (name, pieces) in [("zombu_head", 10), ("gib_2_1", 10)] {
        let first = since(&mut shell);
        let owner = if name == "gib_2_1" { body } else { 0 };
        let tag = if name == "gib_2_1" { 0 } else { 0x13 };
        shell.throw_pieces(body, &vec![(name.into(), tag); pieces], owner);
        let made = runtime_of(&mut shell).world_state.things.range(first..);
        let made = made.map(|(&guid, _)| guid).collect::<Vec<_>>();
        let started = made
            .iter()
            .filter_map(|&guid| Some((guid, drawn_at(&shell, guid)?)))
            .collect::<Vec<_>>();
        assert_eq!(started.len(), pieces);
        let mut farthest = vec![0.0_f32; pieces];
        let mut last = started.iter().map(|it| it.1).collect::<Vec<_>>();
        clock = clock.max(Instant::now());
        for _ in 0..200 {
            clock += Duration::from_millis(20);
            re_core::clock::tick(clock);
            shell.advance_active_projectiles(0.02);
            for (index, &(guid, start)) in started.iter().enumerate() {
                if let Some(place) = drawn_at(&shell, guid) {
                    farthest[index] = farthest[index].max(place.distance(start));
                    last[index] = place;
                }
            }
        }
        let still = started.iter().filter(|it| drawn_at(&shell, it.0).is_some());
        println!(
            "{name}: {} of {pieces} lie there, went {farthest:?}",
            still.count()
        );
        let went = farthest.iter().filter(|&&far| far > 20.0).count();
        assert!(went * 10 >= pieces * 7, "{went} of {pieces} flew");
        let fell = started
            .iter()
            .zip(&last)
            .filter(|(it, last)| last.z < it.1.z);
        assert!(fell.count() * 2 >= pieces);
    }
    Ok(())
}

/// Scorches darken the wall they are on and blood reddens it.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn marks_are_seen_on_the_walls() -> Result<()> {
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let config = re_render::OffscreenRenderConfig::default();
    let renderer = pollster::block_on(re_render::HeadlessRenderer::new(config))?;
    let mut scene = load_headless_scene_pipeline(&root, "P1_IN4D.nsd", &renderer)?;
    let camera = scene.default_debug_camera();
    let ahead = camera.eye_position_vec3() + camera.forward_vector() * 150.0;
    let mut brightness = |material_name: Option<&str>| {
        let marks = material_name.map_or_else(Vec::new, |material_name| {
            scene.throw_mark(&re_render::MarkThrow {
                position: ahead.to_array(),
                facing: [0.0, 0.0, 1.0],
                yaw_degrees: 30.0,
                size: 700.0,
                material_name,
            })
        });
        assert_eq!(marks.is_empty(), material_name.is_none());
        scene.set_marks(renderer.device(), renderer.queue(), marks);
        scene.set_animation_time_ms(renderer.queue(), 0, None);
        let picture = renderer.render_scene_offscreen(&mut scene)?;
        anyhow::Ok(picture.brightness as f64)
    };
    brightness(None)?;
    let clean = brightness(None)?;
    for name in ["BulletMark1", "ExplosionMark1", "DCLBloodSpatter3"] {
        let marked = brightness(Some(name))?;
        println!("{name}: {clean} {marked}");
        assert!(marked < clean * 0.998, "{name}: {clean} {marked}");
    }
    let again = brightness(None)?;
    assert!((again / clean - 1.0).abs() < 0.001, "{clean} {again}");
    Ok(())
}

/// A scene drawn anew after a change shows what it did: the same poses, shadows and pictures.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn a_changed_scene_looks_as_it_did() -> Result<()> {
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &root)?;
    let config = re_render::OffscreenRenderConfig::default();
    let renderer = pollster::block_on(re_render::HeadlessRenderer::new(config))?;
    let (device, queue) = (renderer.device(), renderer.queue());
    for name in ["P1_IN4D.nsd", "UNIV_7_7.nsd", "SIMN_7_1.nsd"] {
        let plan = re_scene::build_render_scene_plan(&provider, name)?;
        let upload = re_scene::build_scene_upload(&plan);
        let bitmaps =
            load_bitmap_textures_for_upload(&provider, &upload, &mut Default::default()).textures;
        let resources = re_render::upload_scene_static_resources_with_bitmaps(
            device, queue, &upload, &bitmaps,
        )?;
        let bounds = re_scene::SceneBounds::from_upload(&upload);
        let format = renderer.scene_format();
        let mut scene =
            re_render::SceneRenderPipeline::new(device, queue, format, resources, bounds);
        for time_ms in [0, 700, 1_400] {
            scene.set_animation_time_ms(queue, time_ms, None);
            renderer.render_scene_offscreen(&mut scene)?;
        }
        let before = renderer.render_scene_offscreen(&mut scene)?;

        let upload = re_scene::build_scene_upload_after(&plan, Some(upload));
        let resources = re_render::upload_changed_scene_static_resources(
            device,
            queue,
            &upload,
            &bitmaps,
            Some(scene.resources()),
        )?;
        scene.set_model_surface_hidden_for_thing_guid(1, true, "arrowmeshshape", true);
        let mut scene = scene.rebuilt_with_resources(device, queue, resources, bounds, &[]);
        // It is hidden already.
        assert!(!scene.set_model_surface_hidden_for_thing_guid(1, true, "arrowmeshshape", true));
        let after = renderer.render_scene_offscreen(&mut scene)?;
        println!("{name}: {} {}", before.brightness, after.brightness);
        println!("{name}: {:x} {:x}", before.color_hash, after.color_hash);
        assert_eq!(before.visible_draw_items, after.visible_draw_items);
        assert!((after.brightness as f64 / before.brightness as f64 - 1.0).abs() < 0.0005);
    }
    Ok(())
}

/// Models added to a scene on the graphics card, and those changed there, look as they do in a
/// scene made with them.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn models_join_and_change_as_if_always_there() -> Result<()> {
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &root)?;
    let config = re_render::OffscreenRenderConfig::default();
    let renderer = pollster::block_on(re_render::HeadlessRenderer::new(config))?;
    let (device, queue) = (renderer.device(), renderer.queue());
    let mut seen = BTreeSet::new();
    for name in ["P1_IN4D.nsd", "UNIV_7_7.nsd"] {
        let mut plan = re_scene::build_render_scene_plan(&provider, name)?;
        let mut models = re_scene::RenderSceneBuildCache::default();
        let start = plan.debug_camera_start.context("No camera")?;
        let ahead = glam::Vec3::from_array(start.forward).normalize_or_zero();
        let side = ahead.cross(glam::Vec3::Z).normalize_or_zero();
        // In front of the camera, side by side.
        let mut place = 0..;
        let mut add = |plan: &mut re_scene::RenderScenePlan, templates: &[&str]| -> Result<()> {
            for (template, place) in templates.iter().zip(&mut place) {
                let last = plan.instances.iter().map(|it| it.thing_index).max();
                let index = last.unwrap_or_default() + 1;
                let aside = (place % 9) as f32 * 12.0 - 48.0;
                let position =
                    glam::Vec3::from_array(start.position) + ahead * 120.0 + side * aside;
                let added = re_scene::append_template_instance_to_render_scene_plan_with_cache(
                    &provider,
                    plan,
                    &mut models,
                    index,
                    900_000 + index as u32,
                    template,
                    position.to_array(),
                    [0.0, 0.0, 30.0],
                )?;
                assert!(added, "{template}");
            }
            Ok(())
        };
        // Someone has to cast a shadow already.
        add(&mut plan, &["zombu"])?;
        let shown = re_scene::build_scene_upload(&plan);
        let mut cache = Default::default();
        let bitmaps = load_bitmap_textures_for_upload(&provider, &shown, &mut cache).textures;
        let make = |upload: &re_scene::RenderSceneUpload, bitmaps: &[_]| -> Result<_> {
            let resources = re_render::upload_scene_static_resources_with_bitmaps(
                device, queue, upload, bitmaps,
            )?;
            let bounds = re_scene::SceneBounds::from_upload(upload);
            let format = renderer.scene_format();
            Ok(re_render::SceneRenderPipeline::new(
                device, queue, format, resources, bounds,
            ))
        };
        let mut scene = make(&shown, &bitmaps)?;
        let before = renderer.render_scene_offscreen(&mut scene)?;
        // One picture differs a little from the next even when nothing changes: lights flicker.
        let noise = before.brightness / 100_000;

        let mut upload = shown;
        let mut update = |plan: &re_scene::RenderScenePlan,
                          scene: &mut re_render::SceneRenderPipeline,
                          cache: &mut _,
                          changed: &[usize]|
         -> Result<re_scene::RenderSceneUpload> {
            let pictures = upload.textures.len();
            let remade = re_scene::update_models_in_upload(plan, &mut upload, changed)
                .context("It has to be built again")?;
            let brought = load_bitmap_textures(&provider, &upload.textures[pictures..], cache);
            scene.update_models(device, queue, &upload, &brought.textures, &remade, changed)?;
            Ok(upload.clone())
        };
        let check = |plan: &re_scene::RenderScenePlan,
                     scene: &mut re_render::SceneRenderPipeline,
                     cache: &mut _,
                     mut upload: re_scene::RenderSceneUpload,
                     what: &str|
         -> Result<u64> {
            let anew = re_scene::build_scene_upload(plan);
            let bitmaps = load_bitmap_textures_for_upload(&provider, &anew, cache).textures;
            let resources = re_render::upload_scene_static_resources_with_bitmaps(
                device, queue, &anew, &bitmaps,
            )?;
            // Its lights flicker in step, but no model carries on with its clip.
            let bounds = re_scene::SceneBounds::from_upload(&anew);
            let all = (0..anew.drawables.len()).collect::<Vec<_>>();
            let mut made = scene.rebuilt_with_resources(device, queue, resources, bounds, &all);
            assert_eq!(upload.drawables, anew.drawables);
            assert_eq!(upload.silhouette_shadows, anew.silhouette_shadows);
            // Pictures that came later are at the end, and those no longer needed stay.
            assert!(upload.textures.len() >= anew.textures.len());
            upload.textures = anew.textures.clone();
            assert!(upload == anew);
            let mut last = 0;
            for time_ms in [0, 0, 700] {
                scene.set_animation_time_ms(queue, time_ms, None);
                made.set_animation_time_ms(queue, time_ms, None);
                let changed = renderer.render_scene_offscreen(scene)?;
                let made = renderer.render_scene_offscreen(&mut made)?;
                println!(
                    "{name}, {what}: {} {} {}",
                    before.brightness, changed.brightness, made.brightness
                );
                assert_eq!(changed.visible_draw_items, made.visible_draw_items);
                assert!(made.brightness.abs_diff(changed.brightness) < noise);
                last = made.brightness;
            }
            Ok(last)
        };

        // The last are more than there is room for.
        for templates in [&["gib_4_0"][..], &["arrow", "Christof"], &["gib_4_1"; 120]] {
            add(&mut plan, templates)?;
            update(&plan, &mut scene, &mut cache, &[])?;
        }
        let joined = update(&plan, &mut scene, &mut cache, &[])?;
        let mut last = check(&plan, &mut scene, &mut cache, joined, "joined")?;

        let guid_of = |plan: &re_scene::RenderScenePlan, template: &str| {
            let mut things = plan.instances.iter().rev();
            let is_it = |name: &str| name.eq_ignore_ascii_case(template);
            things
                .find(|thing| thing.template_name.as_deref().is_some_and(is_it))
                .map(|thing| thing.thing_guid)
                .context("Not in the scene")
        };
        let christof = guid_of(&plan, "Christof")?;
        let zombu = guid_of(&plan, "zombu")?;
        let steps = [
            ("sword", "broadsword"),
            ("mace", "mace"),
            ("shield", "buckler"),
            ("no weapon", ""),
            ("sword again", "broadsword"),
            ("armour", "chain"),
            ("no head", ""),
            ("no armour", ""),
        ];
        for (what, model) in steps {
            let changed = match what {
                "shield" => {
                    re_scene::set_actor_secondary_armor_drawable_in_render_scene_plan_with_cache(
                        &provider,
                        &mut plan,
                        &mut models,
                        christof,
                        model,
                    )?
                    .into_iter()
                    .collect()
                }
                "no weapon" => re_scene::deactivate_actor_weapon_drawable_in_render_scene_plan(
                    &mut plan, christof,
                )
                .into_iter()
                .collect(),
                "armour" | "no armour" => {
                    re_scene::set_actor_no_item_armor_variant_in_render_scene_plan_with_cache(
                        &provider,
                        &mut plan,
                        &mut models,
                        christof,
                        model,
                    )?
                }
                "no head" => {
                    assert!(
                        re_scene::replace_model_drawable_in_render_scene_plan_with_cache(
                            &provider,
                            &mut plan,
                            &mut models,
                            zombu,
                            "zombu_nohead.nod",
                        )?
                    );
                    let index = model_drawable_index_for_guid(&plan, zombu);
                    index.into_iter().collect::<Vec<_>>()
                }
                _ => re_scene::set_actor_weapon_drawable_in_render_scene_plan_with_cache(
                    &provider,
                    &mut plan,
                    &mut models,
                    christof,
                    model,
                )?
                .into_iter()
                .collect(),
            };
            assert!(!changed.is_empty(), "{what}");
            let upload = update(&plan, &mut scene, &mut cache, &changed)?;
            let now = check(&plan, &mut scene, &mut cache, upload, what)?;
            if now.abs_diff(last) > 2 * noise {
                seen.insert(what);
            }
            last = now;
        }
    }
    println!("seen: {seen:?}");
    assert_eq!(seen.len(), 8, "Each change shows in one of the scenes");
    Ok(())
}

/// A staked vampire stays as the stake left it until someone pulls the stake out.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn a_stake_holds_a_vampire_until_it_is_pulled_out() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    shell.run_game_command("god", &["on".into()])?;
    let leader = runtime_of(&mut shell).current_player_guid();
    let motion = |shell: &mut WindowShell, guid: i32| runtime_of(shell).actor_motion_set_mode(guid);
    let since = runtime_of(&mut shell)
        .world_state
        .things
        .keys()
        .next_back()
        .map_or(0, |guid| guid + 1);
    shell.run_game_command("addthing", &["nosferatuneo_da".into()])?;
    live(&mut shell, &mut clock, 1);
    let runtime = runtime_of(&mut shell);
    let guids = runtime
        .world_state
        .things
        .range(since..)
        .map(|(&guid, _)| guid)
        .collect::<Vec<_>>();
    let guid = guids
        .into_iter()
        .find(|&guid| runtime.world_state.actor(guid).is_some())
        .context("Nobody came")?;
    let effects = runtime_of(&mut shell).apply_stake_actor(guid).1;
    shell.apply_window_script_effects("stake", effects);
    live(&mut shell, &mut clock, 8);
    assert_eq!(motion(&mut shell, guid), Some(MOTION_STAKED));

    shell.pull_stake(leader, guid);
    let place = runtime_of(&mut shell).actor_position(guid).unwrap();
    let before = shell.player.as_ref().unwrap().controller.position;
    let apart = glam::Vec2::new(place[0] - before[0], place[1] - before[1]).length();
    assert!((apart - 60.0).abs() < 1.0, "{apart}");
    shell.advance_actor_conditions();
    assert_eq!(motion(&mut shell, guid), Some(MOTION_UNSTAKED));
    let now = re_core::clock::now();
    for guid in [leader, guid] {
        assert!(shell.combat.action_recovery_until[&guid] > now);
    }
    live(&mut shell, &mut clock, 6);
    assert_eq!(motion(&mut shell, guid), Some(MOTION_STAND));

    shell.run_game_command("stakeme", &[])?;
    live(&mut shell, &mut clock, 15);
    assert_eq!(motion(&mut shell, leader), Some(MOTION_STAKED));
    // It works itself out in the end.
    live(&mut shell, &mut clock, 10);
    assert_eq!(motion(&mut shell, leader), Some(MOTION_STAND));
    Ok(())
}

/// An enemy at rest gets up when it first sees the leader, and is not to be hurried.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn an_enemy_at_rest_gets_up_to_fight() -> Result<()> {
    const AWAKEN: i32 = 149;
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    shell.run_game_command("god", &["on".into()])?;
    let since = runtime_of(&mut shell)
        .world_state
        .things
        .keys()
        .next_back()
        .map_or(0, |guid| guid + 1);
    shell.run_game_command("addthing", &["corpse_awaken".into()])?;
    let runtime = runtime_of(&mut shell);
    let actors = runtime.world_state.actors.range(since..);
    let guid = *actors.map(|(guid, _)| guid).next().context("Nobody came")?;
    let mut rose = false;
    let mut struck_too_soon = false;
    for _ in 0..8 {
        live(&mut shell, &mut clock, 1);
        let rises = runtime_of(&mut shell).actor_motion_set_mode(guid) == Some(AWAKEN);
        rose |= rises;
        struck_too_soon |= rises && shell.combat.pending_attacks.contains_key(&guid);
    }
    assert!(rose && !struck_too_soon);
    Ok(())
}

/// The character the player takes the lead of shines white for a moment.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn the_new_leader_shines() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines_with_a_companion(&mut clock)?;
    let runtime = runtime_of(&mut shell);
    let leader = runtime.current_player_guid();
    let mut party = runtime.world_state.party_player_guids.iter().copied();
    let next = party.find(|&guid| guid != 0 && guid != leader);
    let next = next.context("no companion")?;
    let collision = shell.player.as_ref().map(|player| &player.collision);
    let runtime = shell.script_runtime.as_mut().unwrap();
    runtime.teleport_party_near_endpoint(leader, leader, collision);
    assert!(shell.switch_status_bar_player(next));
    let since = re_core::clock::now();
    let mut shine = |seconds: f32| {
        shell.sync_runtime_model_shells(since + Duration::from_secs_f32(seconds));
        let shown = shell.model_shells.get(&next);
        shown.map(|shown| (shown.material_name.clone(), shown.current_alpha))
    };
    let (material, alpha) = shine(0.1).context("no shine")?;
    assert_eq!(material, "shellSprite_white");
    assert!((alpha - 0.5).abs() < 0.05, "{alpha}");
    assert_eq!(shine(0.21).map(|(_, alpha)| alpha), Some(1.0));
    assert!(shine(0.3).is_some());
    assert!(shine(0.5).is_none());
    Ok(())
}

/// The leader breaks a barrel that an attack is ordered at.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn barrels_break_under_attack() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    let request = WindowLoadRequest::ChronicleScene {
        chronicle: "prague.nsc".into(),
        location: "OldTownDay".into(),
        scene: "OTDY_4_1.nsd".into(),
        entrance: None,
    };
    shell.try_scene_request(request, None, None)?;
    live(&mut shell, &mut clock, 1);
    let things = &runtime_of(&mut shell).world_state.things;
    let whole = |thing: &&re_game::RuntimeThingState| thing.is_breakable_container();
    let barrel = things.values().find(whole).context("no barrel")?.guid;
    let runtime = runtime_of(&mut shell);
    let mut near = runtime.thing_position(barrel).context("Nowhere")?;
    near[1] += 80.0;
    let target = runtime.actor_target_for_guid(barrel, near);
    let target = target.context("nothing to strike")?;
    let player = shell.player.as_mut().context("no player")?;
    player.controller.position = near;
    shell.tell_where_the_player_stands();
    shell.order_player_attack(target, near, false, false);
    live(&mut shell, &mut clock, 3);
    let runtime = runtime_of(&mut shell);
    assert!(runtime.actor_target_for_guid(barrel, near).is_none());
    Ok(())
}

/// A monster its script sends to and fro sees whoever comes up to it and leaves its round.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn a_walking_guard_notices_the_leader() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    let request = WindowLoadRequest::ChronicleScene {
        chronicle: "prague.nsc".into(),
        location: "SilverMines".into(),
        scene: "SIM1_5_1.nsd".into(),
        entrance: None,
    };
    shell.try_scene_request(request, None, None)?;
    live(&mut shell, &mut clock, 1);
    let actors = runtime_of(&mut shell).world_state.actors.keys();
    let places: Vec<_> = actors.copied().collect();
    let place = |shell: &mut WindowShell, guid| runtime_of(shell).actor_position(guid);
    let starts: Vec<_> = places
        .into_iter()
        .filter_map(|guid| Some((guid, place(&mut shell, guid)?)))
        .collect();
    live(&mut shell, &mut clock, 5);
    let walkers: Vec<_> = starts
        .into_iter()
        .filter(|&(guid, start)| place(&mut shell, guid).is_some_and(|now| now != start))
        .collect();
    let leader = runtime_of(&mut shell).current_player_guid();
    let mut noticed = 0;
    for (guid, start) in walkers {
        let template = runtime_of(&mut shell).thing_template_name(guid);
        if template.as_deref() != Some("szlachta") {
            continue;
        }
        // The way it has come is clear.
        let player = shell.player.as_mut().context("no player")?;
        player.controller.position = start;
        live(&mut shell, &mut clock, 2);
        let runtime = runtime_of(&mut shell);
        let enemy = runtime.world_state.actor(guid).context("gone")?;
        println!("{guid}: {:?}", enemy.target_guid);
        assert_eq!(enemy.target_guid, Some(leader));
        noticed += 1;
    }
    assert!(noticed > 0);
    Ok(())
}

/// What a discipline lights around its bearer goes out in its own time, and the aura under
/// the bearer's feet goes once the bearer dies.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn auras_go_out() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    let runtime = runtime_of(&mut shell);
    let leader = runtime.current_player_guid();
    let at = runtime.thing_position(leader).context("Nowhere")?;
    let foe = runtime.spawn_unowned_nex_thing(leader, "szlachta", at, [0.0; 3]);
    shell.apply_script_render_updates(&foe.render_updates);
    let foe = foe.projectile_guid.context("no foe")?;
    let wait = |shell: &mut WindowShell, clock: &mut Instant, ms: u64| {
        *clock = (*clock).max(Instant::now());
        for _ in 0..ms / 50 {
            *clock += Duration::from_millis(50);
            re_core::clock::tick(*clock);
            let report = runtime_of(shell).advance_timers(None);
            shell.apply_script_render_updates(&report.render_updates);
        }
    };
    let lit = |shell: &WindowShell| {
        let particles = shell.particle_runtime.iter();
        let mut lit: Vec<_> = particles
            .flat_map(|particles| &particles.emitters)
            .filter(|emitter| emitter.thing_guid.is_some_and(|guid| guid > foe))
            .map(|emitter| emitter.state.config.name.clone())
            .collect();
        lit.sort();
        lit
    };
    wait(&mut shell, &mut clock, 50);
    // One is done to oneself, the other to someone.
    for (discipline, target) in [("Potence", 0), ("BloodRage", foe)] {
        let scripts = &mut runtime_of(&mut shell).sessions[0].session.script_runtime;
        let name = scripts.register_host_string("test", discipline);
        let runtime = runtime_of(&mut shell);
        // It fails now and then.
        let effects = (0..50).find_map(|_| {
            let cast = runtime.invoke_discipline_cast(0, foe, target, None, Some(name), 4, 0);
            let (invocation, effects) = cast.ok()?;
            (invocation.return_value == Some(CodexHostValue::Int(1))).then_some(effects)
        });
        let effects = effects.with_context(|| format!("{discipline} is never cast"))?;
        shell.apply_window_script_effects("test", effects);
    }
    assert_eq!(lit(&shell), ["redMagic", "ringTower", "sawToothBlue"]);
    wait(&mut shell, &mut clock, 1500);
    assert_eq!(lit(&shell), ["redMagic", "sawToothBlue"]);
    wait(&mut shell, &mut clock, 1000);
    assert_eq!(lit(&shell), ["sawToothBlue"]);
    let runtime = runtime_of(&mut shell);
    let target = runtime.actor_target_for_guid(foe, [0.0; 3]).unwrap();
    let hit = runtime.damage_actor(target, 5000.0, 1, leader, None);
    shell.apply_script_render_updates(&hit.render_updates);
    assert!(!lit(&shell).contains(&"sawToothBlue".to_owned()));
    Ok(())
}

/// Told to put an item down some way off, the leader walks there without a stop and leaves it
/// on the way.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn an_item_is_put_down_on_the_way() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    live(&mut shell, &mut clock, 1);
    let player = shell.player.as_ref().context("No player")?;
    let at = player.controller.position;
    let spot = (0..16).find_map(|turn| {
        let (y, x) = (turn as f32 * std::f32::consts::TAU / 16.0).sin_cos();
        let there = [at[0] + x * 220.0, at[1] + y * 220.0, at[2]];
        let way = player.collision.walk_route(at, there, 24.0, true);
        (way != re_game::WalkRoute::Closed).then_some(there)
    });
    let spot = spot.context("no room")?;
    let runtime = runtime_of(&mut shell);
    let leader = runtime.current_player_guid();
    let made = runtime.spawn_unowned_nex_thing(leader, "potionmajorhealth", at, [0.0; 3]);
    let item = made.projectile_guid.context("no item")?;
    runtime.pickup_world_item_into_hand(item, leader);
    let held = |shell: &mut WindowShell| {
        let actor = runtime_of(shell).world_state.actor(leader);
        actor.is_some_and(|actor| actor.held_item_guid == Some(item))
    };
    assert!(held(&mut shell));
    assert!(shell.start_held_inventory_drop(spot));
    let mut stood = 0;
    let mut steps = 0;
    while held(&mut shell) && steps < 200 {
        clock += Duration::from_millis(50);
        re_core::clock::tick(clock);
        let before = shell
            .player
            .as_ref()
            .map(|player| player.controller.position);
        shell.apply_keyboard_player_motion(0.05);
        let after = shell
            .player
            .as_ref()
            .map(|player| player.controller.position);
        stood += usize::from(before == after);
        shell.advance_pending_mouse_action();
        steps += 1;
    }
    println!("{steps} steps, {stood} of them standing");
    assert!(steps < 200 && stood <= 2);
    let lies = runtime_of(&mut shell)
        .thing_position(item)
        .context("lost")?;
    assert!(glam::Vec2::new(lies[0] - spot[0], lies[1] - spot[1]).length() < 1.0);
    Ok(())
}

/// What the leader puts on changes the numbers on the sheet, a drink is gone once drunk, and
/// both are heard.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn rings_and_drinks_do_their_part() -> Result<()> {
    const BACKPACK: u32 = 0x400;
    const BELT: u32 = 0x200;
    const FINGER: u32 = 0x80;
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    live(&mut shell, &mut clock, 1);
    shell.run_game_command("noitemstatchecks", &[])?;
    let player = shell.player.as_ref().context("No player")?;
    let at = player.controller.position;
    let leader = runtime_of(&mut shell).current_player_guid();
    let give = |shell: &mut WindowShell, name: &str| {
        let runtime = runtime_of(shell);
        let made = runtime.spawn_unowned_nex_thing(leader, name, at, [0.0; 3]);
        let item = made.projectile_guid.context("no item")?;
        runtime.pickup_world_item(item, leader);
        anyhow::Ok(item)
    };
    let take = |shell: &mut WindowShell, item: i32| {
        let (held, effects) = runtime_of(shell).begin_current_player_inventory_drag(item);
        assert!(held);
        effects
    };
    let put = |shell: &mut WindowShell, slot: u32| {
        runtime_of(shell).place_current_player_held_inventory_item(slot, 0, 0)
    };
    let heard = |shell: &mut WindowShell, effects: &re_game::sim::ScriptEffects| {
        let mut modes = Vec::new();
        for event in &effects.sequence_events {
            let re_game::sim::ScriptSequenceEvent::ItemFoley {
                item_guid, mode, ..
            } = *event
            else {
                continue;
            };
            let name = thing_foley_mode_name(mode).unwrap();
            assert!(!shell.thing_foley_mode_entries(item_guid, name).is_empty());
            modes.push(name);
        }
        modes
    };
    let appearance = |shell: &mut WindowShell| {
        let rows = runtime_of(shell).advancement_stat_rows(leader);
        let row = rows.iter().find(|row| row.0 == 13).unwrap();
        (row.2, row.3)
    };

    let ring = give(&mut shell, "ringSilver")?;
    let (own, _) = appearance(&mut shell);
    let taken = take(&mut shell, ring);
    assert_eq!(heard(&mut shell, &taken), ["remove"]);
    let worn = put(&mut shell, FINGER);
    assert_eq!(heard(&mut shell, &worn), ["wear"; 2]);
    assert_eq!(appearance(&mut shell), (own, own + 10.0));
    take(&mut shell, ring);
    assert_eq!(appearance(&mut shell), (own, own));
    put(&mut shell, BACKPACK);
    assert_eq!(appearance(&mut shell), (own, own));

    let drinks = [
        give(&mut shell, "potionHealth")?,
        give(&mut shell, "potionHealth")?,
    ];
    // Both went to the belt, next to what was there; the second goes to the free corner of the backpack.
    take(&mut shell, drinks[1]);
    let runtime = runtime_of(&mut shell);
    runtime.place_current_player_held_inventory_item(BACKPACK, 9, 3);
    let left = |shell: &mut WindowShell| {
        let runtime = runtime_of(shell);
        let items = &runtime.world_state.actor(leader).unwrap().inventory;
        drinks.map(|drink| items.contains(&drink))
    };
    assert_eq!(left(&mut shell), [true; 2]);
    // The next one takes the place of the one that is gone.
    let drunk = runtime_of(&mut shell).use_current_player_belt_slot(1);
    assert_eq!(heard(&mut shell, &drunk), ["use", "wear"]);
    assert_eq!(left(&mut shell), [false, true]);
    let drunk = runtime_of(&mut shell).use_current_player_belt_slot(1);
    assert_eq!(heard(&mut shell, &drunk), ["use"]);
    assert_eq!(left(&mut shell), [false; 2]);
    let drunk = runtime_of(&mut shell).use_current_player_belt_slot(1);
    assert!(drunk.sequence_events.is_empty());
    Ok(())
}

/// The view goes along with the leader through the lane to Unorna's house without a jerk: past
/// the corners of the houses, over the talk before the door and when a script turns the leader.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn the_view_goes_steadily_to_the_door() -> Result<()> {
    const FULL: f32 = 354.87;
    const FRAME: f32 = 0.016;
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &root)?;
    let mut shell = WindowShell {
        renderer: Some(hidden_renderer()?),
        provider: Arc::new(provider),
        ..Default::default()
    };
    let request = WindowLoadRequest::ChronicleScene {
        chronicle: "prague.nsc".into(),
        location: "GoldenLaneDay".into(),
        scene: "GOLDD_4_1.nsd".into(),
        entrance: None,
    };
    shell.try_scene_request(request, None, None)?;

    // Seen from every side, a corner pushes the camera in once and not again and again.
    let collision = &shell.player.as_ref().context("No player")?.collision;
    let [from, to] = [[-400.0_f32, -1318.0], [-76.0, -1235.0]];
    for heading in 0..72 {
        let mut camera = shell.camera.context("no camera")?;
        camera.yaw_radians = (heading as f32 * 5.0).to_radians();
        camera.pitch_radians = PLAYER_CAMERA_PITCH_DEGREES.to_radians();
        camera.distance = FULL;
        let mut pushed_in: Option<i32> = None;
        for step in 0..=300 {
            let along = step as f32 / 300.0;
            let [x, y] = [0, 1].map(|axis| from[axis] + (to[axis] - from[axis]) * along);
            let floor = collision.floor_at_xy_near(x, y, 10.0, 96.0, 512.0);
            let z = floor.map_or(0.0, |hit| hit.z);
            camera.target = [x, y, z + re_input::PLAYER_CAMERA_AIM_HEIGHT];
            let before = camera.distance;
            follow_at_distance(&mut camera, FULL, FRAME, Some(collision));
            if camera.distance < before - 20.0 {
                let again = before > FULL - 1.0 && pushed_in.is_some_and(|last| step - last < 30);
                assert!(!again, "{} degrees, step {step}", heading * 5);
                pushed_in = Some(step);
            }
        }
    }

    let mut clock = Instant::now();
    let mut last: Option<(re_scene::SceneDebugCamera, [f32; 3], bool)> = None;
    let (mut talks, mut arrived) = (0, false);
    for frame in 0..1500 {
        std::thread::sleep(Duration::from_millis(2));
        clock += Duration::from_secs_f32(FRAME);
        re_core::clock::tick(clock);
        shell.game_frame_dt = FRAME;
        shell.advance_cutscene_camera(FRAME);
        shell.apply_keyboard_camera_motion();
        shell.advance_player_camera();
        shell.tell_where_the_player_stands();
        let runtime = shell.script_runtime.as_mut().unwrap();
        let collision = shell.player.as_ref().map(|player| &player.collision);
        let report = runtime.advance_timers(collision);
        shell.apply_script_advance_report(report);
        shell.advance_entered_triggers();
        let report = runtime_of(&mut shell).advance_conversations();
        shell.apply_script_advance_report(report);

        let camera = shell.camera.context("no camera")?;
        let at = shell.player.as_ref().unwrap().controller.position;
        let held = shell.script_camera_owned;
        if let Some((before, stood, was_held)) = last {
            if held == was_held && !held {
                let far = |a: [f32; 3], b: [f32; 3]| {
                    glam::Vec3::from_array(a).distance(glam::Vec3::from_array(b))
                };
                let moved = far(before.eye_position(), camera.eye_position());
                assert!(moved < far(stood, at) + 52.0, "{moved} in frame {frame}");
                assert_eq!(before.yaw_radians, camera.yaw_radians);
            }
            talks += i32::from(held && !was_held);
        }
        last = Some((camera, at, held));
        if held || shell.game_control.move_target.is_some() || frame % 30 != 0 {
            continue;
        }
        let door = [-76.0, -1235.0, 0.0];
        arrived = (at[0] - door[0]).hypot(at[1] - door[1]) < 20.0;
        if arrived {
            break;
        }
        let spot = [[-120.0, -1300.0, 0.0], door][usize::from(talks > 0)];
        shell.game_control.move_target = Some(spot);
    }
    assert!(arrived && talks == 1);

    let leader = runtime_of(&mut shell).current_player_guid();
    let yaw = |shell: &WindowShell| shell.camera.unwrap().yaw_radians;
    let facing = |shell: &WindowShell| shell.player.as_ref().unwrap().controller.yaw_radians;
    let (view, faced) = (yaw(&shell), facing(&shell));
    shell.apply_script_render_updates(&[ScriptRenderUpdate::DynamicModelSetOrientation {
        thing_guid: leader,
        to: [0.0, 0.0, 200.0],
    }]);
    assert_ne!(facing(&shell), faced);
    assert_eq!(yaw(&shell), view);
    Ok(())
}

#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn the_view_goes_steadily_up_the_mine() -> Result<()> {
    const FULL: f32 = 354.87;
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &root)?;
    let mut shell = WindowShell {
        renderer: Some(hidden_renderer()?),
        provider: Arc::new(provider),
        ..Default::default()
    };
    let request = WindowLoadRequest::ChronicleScene {
        chronicle: "prague.nsc".into(),
        location: "SilverMines".into(),
        scene: "SIM1_5_1.nsd".into(),
        entrance: None,
    };
    shell.try_scene_request(request, None, None)?;
    let collision = &shell.player.as_ref().context("a player")?.collision;
    let [start, goal] = [[218.0, 2060.0, -71.0], [-944.0, 2216.0, 128.0]];
    let re_game::WalkRoute::Through(stops) = collision.walk_route(start, goal, 30.0, true) else {
        bail!("no way up the mine");
    };
    let mut path = vec![start];
    for stop in stops {
        for _ in 0..1000 {
            let from = path[path.len() - 1];
            let (at, _, there) = collision.walk_towards(from, stop, 4.0, 30.0);
            path.push(at);
            if there {
                break;
            }
        }
    }
    assert!(path.len() > 300, "{} steps", path.len());
    for heading in (-90..=90).step_by(5) {
        let mut camera = shell.camera.context("a camera")?;
        camera.yaw_radians = (heading as f32).to_radians();
        camera.pitch_radians = PLAYER_CAMERA_PITCH_DEGREES.to_radians();
        camera.distance = FULL;
        for (step, at) in path.iter().enumerate() {
            let before = camera.distance;
            camera.target = [at[0], at[1], at[2] + 128.0];
            follow_at_distance(&mut camera, FULL, 1.0 / 60.0, Some(collision));
            assert!(
                step == 0 || camera.distance > before - 20.0,
                "heading {heading}, at {at:?}: {before} -> {}",
                camera.distance
            );
        }
    }
    Ok(())
}

/// What an actor puts away is gone from the shadow too, and is back there with it.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn what_is_put_away_casts_no_shadow() -> Result<()> {
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let config = re_render::OffscreenRenderConfig::default();
    let renderer = pollster::block_on(re_render::HeadlessRenderer::new(config))?;
    let mut scene = load_headless_scene_pipeline(&root, "UNIV_7_7.nsd", &renderer)?;
    let mut held = std::collections::BTreeSet::new();
    for shadow in &scene.resources().silhouette_shadows {
        let own = shadow.source_ranges[0].drawable_index;
        let parts = shadow.source_ranges.iter();
        held.extend(
            parts
                .map(|part| (part.drawable_index, part.batch_index))
                .filter(|part| part.0 != own),
        );
    }
    println!("{} held parts cast shadows", held.len());
    assert!(!held.is_empty());
    let mut time_ms = 0;
    let mut without_shadow = |scene: &mut re_render::SceneRenderPipeline| {
        time_ms += 50;
        scene.set_animation_time_ms(renderer.queue(), time_ms, None);
        renderer.render_scene_offscreen(scene)?;
        anyhow::Ok(scene.resources().parts_without_shadow.clone())
    };
    assert!(without_shadow(&mut scene)?.is_empty());
    for &(drawable, _) in &held {
        scene.set_model_drawable_hidden(drawable, true);
    }
    assert_eq!(without_shadow(&mut scene)?, held);
    for &(drawable, _) in &held {
        scene.set_model_drawable_hidden(drawable, false);
    }
    assert!(without_shadow(&mut scene)?.is_empty());
    Ok(())
}

/// The second blow of a sword draws its trail along the blade; the first does not.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn a_swung_sword_leaves_a_trail() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    let request = WindowLoadRequest::ChronicleScene {
        chronicle: "prague.nsc".into(),
        location: "OldTownDay".into(),
        scene: "OTDY_4_1.nsd".into(),
        entrance: None,
    };
    shell.try_scene_request(request, None, None)?;
    live(&mut shell, &mut clock, 1);
    let things = &runtime_of(&mut shell).world_state.things;
    let whole = |thing: &&re_game::RuntimeThingState| thing.is_breakable_container();
    let barrels: Vec<i32> = things.values().filter(whole).map(|b| b.guid).collect();
    for (barrel, second) in barrels.into_iter().zip([false, true]) {
        let runtime = runtime_of(&mut shell);
        let mut near = runtime.thing_position(barrel).context("Nowhere")?;
        near[1] += 80.0;
        let target = runtime.actor_target_for_guid(barrel, near);
        let target = target.context("nothing to strike")?;
        let player = shell.player.as_mut().context("no player")?;
        player.controller.position = near;
        shell.tell_where_the_player_stands();
        shell.order_player_attack(target, near, second, false);
        let (mut longest, mut widest) = (0, 0.0f32);
        for _ in 0..180 {
            live_for(&mut shell, &mut clock, 16);
            let time_ms = shell.current_scene_animation_time_ms();
            let renderer = shell.renderer.as_ref().context("no renderer")?;
            let scene = shell.scene_renderer.as_mut().context("no scene")?;
            scene.set_animation_time_ms(renderer.queue(), time_ms, None);
            shell.sync_runtime_particle_positions();
            let particles = shell.particle_runtime.as_mut().context("no particles")?;
            particles.advance_and_snapshot(time_ms);
            let particles = shell.particle_runtime.as_ref().context("no particles")?;
            for emitter in particles
                .emitters
                .iter()
                .filter(|e| e.weapon_trail.is_some())
            {
                let quads = emitter.state.billboard_snapshot();
                longest = longest.max(quads.len());
                for corners in quads.iter().filter_map(|quad| quad.world_corners) {
                    let [a, b] = [corners[0], corners[1]].map(glam::Vec3::from_array);
                    widest = widest.max(a.distance(b));
                    assert!(a.distance(near.into()) < 200.0, "{a} is far from {near:?}");
                }
            }
        }
        assert_eq!(longest > 3, second, "{longest} pieces");
        assert_eq!(widest > 40.0, second, "{widest} across");
        let particles = shell.particle_runtime.as_ref().context("no particles")?;
        assert!(particles.weapon_trails().is_empty(), "the trail stays");
    }
    Ok(())
}

/// The face of a member in the bar bites, drinks and rests again.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn bar_faces_follow_a_feeding() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines(&mut clock)?;
    let renderer = shell.renderer.as_ref().context("no renderer")?;
    let overlay = re_render::UiOverlayPipeline::new(renderer.device(), renderer.surface_format());
    shell.console_overlay = Some(overlay);
    let guid = runtime_of(&mut shell).current_player_guid();
    let mut shown = |shell: &mut WindowShell, moment: Option<HeadMoment>, seconds: usize| {
        live(shell, &mut clock, seconds);
        if let Some(moment) = moment {
            shell.status_bar_head_moment(guid, moment);
        }
        shell.sync_status_bar_heads();
        shell.status_bar_heads.shown()
    };
    assert_eq!(shown(&mut shell, None, 1), [Some("head_idle")]);
    let bites = shown(&mut shell, Some(HeadMoment::Bites), 1);
    assert_eq!(bites, [Some("head_bite")]);
    let drinks = shown(&mut shell, Some(HeadMoment::Drinks), 1);
    assert_eq!(drinks, [Some("head_feed")]);
    assert_eq!(shown(&mut shell, None, 20), [Some("head_feed")]);
    let rests = shown(&mut shell, Some(HeadMoment::LetsGo), 0);
    assert_eq!(rests, [Some("head_idle")]);
    shown(&mut shell, Some(HeadMoment::Bites), 0);
    assert_eq!(shown(&mut shell, None, 20), [Some("head_idle")]);
    Ok(())
}

/// Writes the frame as it is now to `TOUCH_PICTURES`, if that names a folder.
#[cfg(target_os = "windows")]
fn picture(shell: &mut WindowShell, clock: &mut Instant, name: &str) -> Result<Vec<u8>> {
    live_for(shell, clock, 16);
    shell.sync_status_bar_heads();
    shell.sync_runtime_model_rollover(1.0);
    shell.sync_camera_view_area();
    let (width, height) = shell.surface_size().context("no surface")?;
    let frame = shell.console_overlay_frame(width, height);
    let renderer = shell.renderer.as_mut().context("no renderer")?;
    let overlay = shell.console_overlay.as_mut().context("no overlay")?;
    overlay.update_frame(renderer.device(), renderer.queue(), width, height, &frame);
    let scene = shell.scene_renderer.as_mut().context("no scene")?;
    let camera = shell.camera.as_ref().context("no camera")?;
    let runtime = shell.script_runtime.as_ref().context("no scripts")?;
    scene.set_screen_effect_time_ms(renderer.queue(), runtime.current_game_time_ms(*clock));
    let pixels = renderer.picture_with_console(scene, overlay, camera)?;
    if let Ok(folder) = std::env::var("TOUCH_PICTURES") {
        let mut file = format!("P6 {width} {height} 255\n").into_bytes();
        file.extend(pixels.chunks(4).flat_map(|pixel| &pixel[..3]));
        std::fs::write(PathBuf::from(folder).join(format!("{name}.ppm")), file)?;
    }
    Ok(pixels)
}

/// Puts a finger on the screen, moves it or takes it off.
#[cfg(target_os = "windows")]
fn finger(shell: &mut WindowShell, id: u64, phase: TouchPhase, [x, y]: [f32; 2]) {
    shell.hands.led_by = LedBy::Fingers;
    let released = shell.handle_touch(Touch {
        device_id: winit::event::DeviceId::dummy(),
        phase,
        location: PhysicalPosition::new(f64::from(x), f64::from(y)),
        force: None,
        id,
    });
    if let Some(at) = released {
        shell.lift_pointer(&|| (), at);
    }
}

/// The mines on a phone's screen, with a companion, a bar and disciplines on it.
#[cfg(target_os = "windows")]
fn in_the_mines_with_a_bar(clock: &mut Instant) -> Result<WindowShell> {
    with_a_bar(in_the_mines_with_a_companion(clock)?)
}

#[cfg(target_os = "windows")]
fn with_a_bar(mut shell: WindowShell) -> Result<WindowShell> {
    let provider = shell.provider.clone();
    shell.status_bar_skin = load_window_status_bar_skin(&provider);
    shell.inventory_skin = load_window_inventory_skin(&provider);
    shell.advancement_skin = load_window_advancement_skin(&provider);
    shell.localized_strings = load_window_nls_catalog(&provider);
    shell.rollover_font = load_window_rollover_font(&provider);
    shell.rollover_backgrounds = load_window_rollover_backgrounds(&provider);
    shell.rollover_large_font = load_window_bitmap_font(&provider, r"ui\DefaultFont.nfd");
    shell.rollover_large_backgrounds = load_window_rollover_large_backgrounds(&provider);
    shell.status_bar_font = load_window_bitmap_font(&provider, r"ui\defaultFont10.nfd");
    let runtime = runtime_of(&mut shell);
    let leader = runtime.current_player_guid();
    let known = ["Feed", "BloodHealing", "Awe", "Berserk", "TheftOfVitae"];
    for (slot, name) in known.into_iter().enumerate() {
        for session in &mut runtime.sessions {
            let host = session.session.script_runtime.host_mut();
            host.set_actor_discipline_level(leader, name, 2);
        }
        runtime.assign_actor_discipline_hot_slot(leader, name, slot as i32);
    }
    assert!(shell.select_current_player_discipline_slot(1));
    shell.push_status_message("Christof gains 100 experience", 0xffff_ffff);
    let renderer = shell.renderer.as_mut().context("no renderer")?;
    renderer.resize(PhysicalSize::new(2400, 1080));
    let renderer = shell.renderer.as_ref().context("no renderer")?;
    shell.console_overlay = Some(shell.overlay_for(renderer));
    if let Some(camera) = &mut shell.camera {
        place_camera_behind_player(
            camera,
            shell.player.as_ref(),
            PLAYER_CAMERA_SCENE_START_DISTANCE,
        );
    }
    shell.sync_and_apply_player_visual_to_controller();
    Ok(shell)
}

/// Puts a foe who bears any number of strikes in front of the player.
#[cfg(target_os = "windows")]
fn foe_ahead(shell: &mut WindowShell, aside: f32) -> Result<i32> {
    let runtime = runtime_of(shell);
    let leader = runtime.current_player_guid();
    let at = runtime.actor_position(leader).context("Nowhere")?;
    let made = runtime.spawn_unowned_nex_thing(
        leader,
        "tremereneo_da",
        [at[0] - 90.0, at[1] + aside, at[2]],
        [0.0; 3],
    );
    let foe = made.projectile_guid.context("no foe")?;
    let actor = runtime.world_state.actors.get_mut(&foe).context("no foe")?;
    actor.flags |= 4;
    actor.health_bits = 1.0e6_f32.to_bits();
    shell.apply_script_render_updates(&made.render_updates);
    Ok(foe)
}

/// How many times the player has struck.
#[cfg(target_os = "windows")]
fn strikes(shell: &WindowShell) -> usize {
    let begun = format!("combat_attack_start actor={} ", shell.current_player_guid());
    let lines = shell.console.runtime.output().iter();
    lines.filter(|line| line.text.starts_with(&begun)).count()
}

/// Lets frames pass with the controls at work.
#[cfg(target_os = "windows")]
fn lead(shell: &mut WindowShell, clock: &mut Instant, frames: usize) {
    for _ in 0..frames {
        live_for(shell, clock, 16);
        shell.game_frame_dt = 0.016;
        shell.sync_runtime_model_rollover(0.016);
        shell.advance_touches();
        shell.advance_pad();
        shell.apply_keyboard_camera_motion();
    }
}

/// A gamepad walks, turns the camera, strikes, casts, and leads a pointer through the panes
/// and the menus.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn a_gamepad_leads_the_player() -> Result<()> {
    use re_input::{PadButton, PadChange};
    let mut clock = Instant::now();
    let mut shell = in_the_mines_with_a_bar(&mut clock)?;
    let provider = shell.provider.clone();
    shell.escape_menu_skin = load_window_escape_menu_skin(&provider);
    let renderer = shell.renderer.as_ref().context("no renderer")?;
    shell.console_overlay = Some(shell.overlay_for(renderer));
    let button = |shell: &mut WindowShell, button: PadButton, down: bool| {
        shell.on_pad(PadChange::Button(button, down), &|| ());
    };
    let tap = |shell: &mut WindowShell, which: PadButton| {
        button(shell, which, true);
        button(shell, which, false);
        shell.advance_pad();
    };
    let pause = || thread::sleep(Duration::from_millis(17));

    // The stick leads the player, and the other one turns the camera.
    let from = shell.player_position_for_interaction().context("Nowhere")?;
    shell.on_pad(PadChange::LeftStick([0.0, -1.0]), &|| ());
    assert_eq!(shell.hands.led_by, LedBy::Pad);
    lead(&mut shell, &mut clock, 30);
    let to = shell.player_position_for_interaction().context("Nowhere")?;
    assert!(planar_distance(from, to) > 40.0, "{from:?} to {to:?}");
    shell.on_pad(PadChange::LeftStick([0.0; 2]), &|| ());
    let yaw = |shell: &WindowShell| shell.camera.as_ref().map(|camera| camera.yaw_radians);
    let before = yaw(&shell);
    shell.on_pad(PadChange::RightStick([1.0, 0.0]), &|| ());
    pause();
    shell.advance_pad();
    assert!(yaw(&shell) < before);
    shell.on_pad(PadChange::RightStick([0.0; 2]), &|| ());

    // Of two foes the shoulders choose one, who is struck until the button is let go.
    let foes = [foe_ahead(&mut shell, 60.0)?, foe_ahead(&mut shell, -60.0)?];
    lead(&mut shell, &mut clock, 1);
    let first = shell.hands.aim.context("no aim")?;
    assert!(foes.contains(&first));
    tap(&mut shell, PadButton::RightShoulder);
    let second = shell.hands.aim.context("no aim")?;
    assert!(second != first);
    lead(&mut shell, &mut clock, 5);
    assert_eq!(shell.hands.aim, Some(second), "the choice is lost");
    button(&mut shell, PadButton::RightTrigger, true);
    lead(&mut shell, &mut clock, 300);
    let struck = strikes(&shell);
    assert!(struck >= 2, "{struck} strikes");
    picture(&mut shell, &mut clock, "pad_strike")?;
    // What only stands about is passed over.
    let runtime = shell.script_runtime.as_ref().context("no scripts")?;
    let things = runtime.thing_game_types.keys().copied();
    let named = |guid, part| {
        let name = runtime.thing_template_name(guid);
        name.is_some_and(|name| name.to_ascii_lowercase().starts_with(part))
    };
    let lanterns: Vec<i32> = things.filter(|&guid| named(guid, "lantern")).collect();
    assert!(!lanterns.is_empty());
    assert!(!lanterns.iter().any(|&guid| runtime.hears_clicks(guid)));
    button(&mut shell, PadButton::RightTrigger, false);
    assert!(!shell.strike_button_held());
    tap(&mut shell, PadButton::East);
    assert!(!shell.game_control.has_pending_action());

    // Held, the button of the disciplines opens the wheel, and the stick chooses from it.
    button(&mut shell, PadButton::North, true);
    thread::sleep(Duration::from_millis(330));
    shell.advance_pad();
    assert_eq!(shell.hands.wheel, Some(None));
    let turn = std::f32::consts::TAU / 3.0;
    shell.on_pad(PadChange::LeftStick([turn.sin(), turn.cos()]), &|| ());
    shell.advance_pad();
    assert_eq!(shell.hands.wheel, Some(Some(2)));
    assert!(!shell.stick_walks());
    picture(&mut shell, &mut clock, "pad_wheel")?;
    shell.on_pad(PadChange::LeftStick([0.0; 2]), &|| ());
    button(&mut shell, PadButton::North, false);
    let runtime = shell.script_runtime.as_ref().context("no scripts")?;
    let chosen = status_bar_discipline_slots(runtime).1.context("none")?;
    assert_eq!(chosen.name, "Awe");

    // The pointer takes the scroll from the belt into the bag, arrow by arrow.
    tap(&mut shell, PadButton::Select);
    assert!(shell.inventory_open);
    let items = |shell: &WindowShell| {
        let runtime = shell.script_runtime.as_ref();
        runtime.map(inventory_overlay_items).unwrap_or_default()
    };
    let belt = |shell: &WindowShell| items(shell).into_iter().find(|it| it.slot_code == 0x200);
    let scroll = belt(&shell).context("nothing on the belt")?;
    let over = |shell: &WindowShell| shell.hovered_ui_item_guid() == Some(scroll.item_guid);
    let bar = shell.status_bar_layout();
    let cell = bar.quick_use_slot_rect(2400, 1080, scroll.grid_x);
    let cell = cell.context("no belt")?;
    for _ in 0..12 {
        if over(&shell) {
            break;
        }
        let [x, y] = shell.pad_pointer().context("no pointer")?;
        let [left, top, w, h] = cell;
        let way = [left + w * 0.5 - x, top + h * 0.5 - y];
        let way = match way {
            [right, down] if right.abs() > down.abs() && right > 0.0 => PadButton::Right,
            [right, down] if right.abs() > down.abs() => PadButton::Left,
            [_, down] if down > 0.0 => PadButton::Down,
            _ => PadButton::Up,
        };
        tap(&mut shell, way);
    }
    picture(&mut shell, &mut clock, "pad_items")?;
    assert!(over(&shell), "the belt is out of reach");
    tap(&mut shell, PadButton::South);
    assert!(shell.current_player_holds_item());
    for _ in 0..3 {
        tap(&mut shell, PadButton::Up);
    }
    picture(&mut shell, &mut clock, "pad_held")?;
    tap(&mut shell, PadButton::South);
    assert!(!shell.current_player_holds_item());
    let put = items(&shell)
        .into_iter()
        .find(|it| it.item_guid == scroll.item_guid);
    assert_eq!(put.map(|item| item.slot_code & 0x1ff), Some(0));
    assert!(belt(&shell).is_none());

    // The shoulders turn the panes, and what is open is left with the button on the right.
    tap(&mut shell, PadButton::RightShoulder);
    assert!(shell.character_open && !shell.inventory_open);
    tap(&mut shell, PadButton::LeftShoulder);
    tap(&mut shell, PadButton::LeftShoulder);
    assert!(shell.discipline_open);
    let [x, y] = shell.pad_pointer().context("no pointer")?;
    assert!(shell.point_over_side_pane([x, y]));
    picture(&mut shell, &mut clock, "pad_disciplines")?;
    tap(&mut shell, PadButton::East);
    assert!(!shell.side_pane_open());
    assert_eq!(shell.pad_pointer(), None);

    // The menu opens with the pointer on its first button; the arrows go down its buttons.
    tap(&mut shell, PadButton::Start);
    assert!(shell.escape_menu.is_some());
    shell.advance_pad();
    let top = shell.pad_pointer().context("no pointer")?;
    tap(&mut shell, PadButton::Down);
    let next = shell.pad_pointer().context("no pointer")?;
    picture(&mut shell, &mut clock, "pad_menu")?;
    assert!(
        next[1] > top[1] && (next[0] - top[0]).abs() < 3.0,
        "{top:?} {next:?}"
    );
    tap(&mut shell, PadButton::Up);
    let back = shell.pad_pointer().context("no pointer")?;
    assert!((back[1] - top[1]).abs() < 1.0);
    tap(&mut shell, PadButton::Start);
    assert!(shell.escape_menu.is_none());

    // A finger brings its buttons back.
    finger(&mut shell, 1, TouchPhase::Started, [1500.0, 400.0]);
    finger(&mut shell, 1, TouchPhase::Ended, [1500.0, 400.0]);
    assert!(shell.buttons_replace_bar() && shell.pad_pointer().is_none());
    Ok(())
}

/// The first wound brings textures that no particle of the scene had, and the flames of the
/// scene burn on in the same frame.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA"]
fn a_wound_leaves_the_flames_burning() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines_with_a_bar(&mut clock)?;
    let mut milliseconds = 0;
    let mut frame = |shell: &mut WindowShell| {
        lead(shell, &mut clock, 1);
        milliseconds += 16;
        let started = Instant::now();
        shell.advance_particles(milliseconds, None, clock);
        started.elapsed()
    };
    for _ in 0..5 {
        frame(&mut shell);
    }
    let textures = |shell: &WindowShell| {
        let drawer = shell.particle_renderer.as_ref();
        drawer.map(|drawer| drawer.stats().gpu_textures)
    };
    let before = textures(&shell).context("no flames")?;
    shell.run_game_command("addthing", &["blood0".into()])?;
    // As the frame of the blow is drawn.
    assert_eq!(textures(&shell), Some(before));
    for _ in 0..5 {
        println!("wound {:?}", frame(&mut shell));
    }
    let after = textures(&shell).context("no particles")?;
    println!("particle textures {before} -> {after}");
    assert!(after > before);
    Ok(())
}

/// Has the player begin the conversation `name` and passes over what is said until there are
/// answers to choose from.
#[cfg(target_os = "windows")]
fn talk_until_asked(shell: &mut WindowShell, clock: &mut Instant, name: &str) -> Result<()> {
    use re_game::{CodexHost, CodexNativeCall, CodexNativeOutcome};
    while runtime_of(shell).abort_live_conversation(true).is_some() {}
    shell.apply_local_script_sequence_event_effects(&[ScriptSequenceEvent::ConversationUiClose]);
    shell.conversation_choices = None;
    let runtime = runtime_of(shell);
    let leader = runtime.current_player_guid();
    let session = runtime.sessions.first_mut().context("no scripts")?;
    let host = session.session.script_runtime.host_mut();
    let mut free = (9_000_000..).filter(|&handle| host.string_value(handle).is_none());
    let handles = [free.next().unwrap_or(0), free.next().unwrap_or(0)];
    host.register_string(handles[0], name.to_owned());
    host.register_string(handles[1], format!("Conversations\\{name}.nco"));
    let begun = host.call_native(CodexNativeCall {
        class_name: "Codex",
        method_name: "ExecuteConversation",
        descriptor: "(ILjava/lang/String;Ljava/lang/String;III)Z",
        static_method: false,
        args: &[
            CodexHostValue::Object(1),
            CodexHostValue::Int(-1),
            CodexHostValue::Object(handles[0]),
            CodexHostValue::Object(handles[1]),
            CodexHostValue::Int(4),
            CodexHostValue::Int(leader),
            CodexHostValue::Int(leader),
        ],
    });
    let begun_well = CodexNativeOutcome::Returned(CodexHostValue::Boolean(true));
    anyhow::ensure!(begun == begun_well, "{name}: {begun:?}");
    // What scripts ask for is taken up after one of them was called.
    let runtime = runtime_of(shell);
    let things = runtime.interactables().cloned().collect::<Vec<_>>();
    for thing in things.iter().filter(|thing| thing.session_index == 0) {
        let report = runtime_of(shell).activate_interactable(thing);
        shell.apply_local_script_sequence_event_effects(&report.sequence_events);
        if shell.conversation_ui_open {
            break;
        }
    }
    // The answers come one after another.
    let mut after = 0;
    for _ in 0..200 {
        lead(shell, clock, 1);
        let report = runtime_of(shell).advance_conversations();
        shell.apply_script_advance_report(report);
        if shell.conversation_choices.is_none() {
            shell.skip_current_conversation();
            continue;
        }
        after += 1;
        if after > 30 {
            return Ok(());
        }
    }
    anyhow::bail!("nobody asked anything")
}

/// The answers of a conversation are big enough for a finger, which gives the one it lifts
/// off and may slide away from it.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA"]
fn a_finger_gives_an_answer() -> Result<()> {
    let mut clock = Instant::now();
    let mut shell = in_the_mines_with_a_bar(&mut clock)?;
    let (_, texts) = load_voice_catalog(&shell.provider);
    shell.voice_subtitle_catalog = texts;
    shell.conversation_skin = load_window_conversation_skin(&shell.provider);
    let overlay = shell.console_overlay.as_mut().context("no overlay")?;
    let renderer = shell.renderer.as_ref().context("no renderer")?;
    let skin = shell.conversation_skin.as_ref();
    overlay.set_conversation_skin(renderer.device(), renderer.queue(), skin);

    shell.hands.led_by = LedBy::Mouse;
    talk_until_asked(&mut shell, &mut clock, "12_1_Bill")?;
    shell.add_conversation_subtitle("Bill", "Bill_12_1_113");
    picture(&mut shell, &mut clock, "answers_mouse")?;
    assert!(shell.conversation_answer_cards().is_none());
    shell.hands.led_by = LedBy::Fingers;
    let cards = shell.conversation_answer_cards().context("no answers")?;
    assert_eq!(cards.len(), 2);
    let middle = |card: &re_ui::ConversationAnswerCard| {
        let [x, y, width, height] = card.rect;
        [x + width * 0.5, y + height * 0.5]
    };
    let [first, second] = [middle(&cards[0]), middle(&cards[1])];
    let speaks = |shell: &WindowShell| shell.conversation_choices.is_none();

    // Too soon: the finger was passing over what was said.
    finger(&mut shell, 1, TouchPhase::Started, second);
    finger(&mut shell, 1, TouchPhase::Ended, second);
    assert!(!speaks(&shell));
    std::thread::sleep(Duration::from_millis(400));

    // Slid off the answer, and onto another one.
    finger(&mut shell, 1, TouchPhase::Started, second);
    assert_eq!(shell.hands.answer, Some(1));
    picture(&mut shell, &mut clock, "answers")?;
    finger(&mut shell, 1, TouchPhase::Moved, first);
    finger(&mut shell, 1, TouchPhase::Ended, first);
    assert!(!speaks(&shell));
    // Beside them.
    finger(&mut shell, 1, TouchPhase::Started, [first[0], 200.0]);
    finger(&mut shell, 1, TouchPhase::Ended, [first[0], 200.0]);
    assert!(!speaks(&shell));

    finger(&mut shell, 1, TouchPhase::Started, second);
    finger(&mut shell, 1, TouchPhase::Ended, second);
    assert!(speaks(&shell), "the answer is not given");

    talk_until_asked(&mut shell, &mut clock, "1_1_MeetDominic")?;
    picture(&mut shell, &mut clock, "answers_four")?;
    assert_eq!(
        shell.conversation_answer_cards().map(|cards| cards.len()),
        Some(4)
    );
    talk_until_asked(&mut shell, &mut clock, "6_1_Unorna")?;
    picture(&mut shell, &mut clock, "answers_five")?;
    assert_eq!(
        shell.conversation_answer_cards().map(|cards| cards.len()),
        Some(5)
    );
    Ok(())
}

/// The fingers lead a player through the mines: the stick walks, the button strikes, the
/// wheel chooses and the lists open.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn fingers_lead_the_player() -> Result<()> {
    use re_input::TouchButton;
    let mut clock = Instant::now();
    let mut shell = in_the_mines_with_a_bar(&mut clock)?;
    shell.hands.led_by = LedBy::Fingers;
    let layout = shell.touch_layout().context("no layout")?;
    let middle = |button| layout.button(button).map(|area| area.middle());
    picture(&mut shell, &mut clock, "play")?;
    assert_eq!(shell.drawn_heads(), shell.status_bar_party_guids());

    // Led back towards the camera, the player turns round and comes.
    let rest = layout.stick_rest();
    let from = shell.player_position_for_interaction().context("Nowhere")?;
    finger(&mut shell, 1, TouchPhase::Started, rest);
    let back = [rest[0], rest[1] + layout.stick_reach()];
    finger(&mut shell, 1, TouchPhase::Moved, back);
    lead(&mut shell, &mut clock, 30);
    let to = shell.player_position_for_interaction().context("Nowhere")?;
    assert!(planar_distance(from, to) > 40.0, "{from:?} to {to:?}");
    picture(&mut shell, &mut clock, "walk")?;
    finger(&mut shell, 1, TouchPhase::Ended, back);
    assert!(!shell.stick_walks());

    // The camera turns under a finger on the other side.
    let yaw = |shell: &WindowShell| shell.camera.as_ref().map(|camera| camera.yaw_radians);
    let before = yaw(&shell);
    finger(&mut shell, 2, TouchPhase::Started, [1500.0, 400.0]);
    finger(&mut shell, 2, TouchPhase::Moved, [1600.0, 400.0]);
    finger(&mut shell, 2, TouchPhase::Ended, [1600.0, 400.0]);
    assert!(yaw(&shell) != before);

    // A foe in front is aimed at and struck with the big button until it is let go.
    let foe = foe_ahead(&mut shell, 0.0)?;
    shell.sync_runtime_model_rollover(0.1);
    assert_eq!(shell.hands.aim, Some(foe));
    let act = middle(TouchButton::Act).context("no button")?;
    finger(&mut shell, 3, TouchPhase::Started, act);
    lead(&mut shell, &mut clock, 300);
    let struck = strikes(&shell);
    assert!(struck >= 2, "{struck} strikes");
    picture(&mut shell, &mut clock, "strike")?;
    finger(&mut shell, 3, TouchPhase::Ended, act);
    assert!(!shell.desktop_input.pointer.left_button);

    // Held, the button of the disciplines opens the wheel; the menu opens under its button.
    shell.hands.wheel = Some(Some(1));
    picture(&mut shell, &mut clock, "wheel")?;
    shell.hands.wheel = None;
    for (button, name) in [(TouchButton::Menu, "menu"), (TouchButton::Items, "items")] {
        let spot = middle(button).context("no button")?;
        finger(&mut shell, 4, TouchPhase::Started, spot);
        finger(&mut shell, 4, TouchPhase::Ended, spot);
        picture(&mut shell, &mut clock, name)?;
        shell.hands.list = None;
    }
    assert!(shell.inventory_open);
    // The finger pulls the scroll from the belt into the bag and back.
    let (width, height) = shell.pane_surface_size().context("no surface")?;
    let on_belt = |shell: &WindowShell| {
        let items = inventory_overlay_items(shell.script_runtime.as_ref()?);
        items.into_iter().find(|item| item.slot_code == 0x200)
    };
    let mut scroll = on_belt(&shell).context("nothing on the belt")?;
    let belt = middle(TouchButton::Belt(scroll.grid_x)).context("no belt")?;
    scroll.slot_code = 0x400;
    (scroll.grid_x, scroll.grid_y) = (4, 2);
    let bag = re_ui::inventory_overlay_item_rect(width, height, &scroll);
    let [x, y, w, h] = bag.context("no bag")?;
    let above = layout.unit * 30.0;
    let bag = [x + w * 0.5, y + h * 0.5 + above];
    let mut pull = |shell: &mut WindowShell, from: [f32; 2], to: [f32; 2]| {
        finger(shell, 5, TouchPhase::Started, from);
        let half = [(from[0] + to[0]) * 0.5, (from[1] + to[1]) * 0.5];
        finger(shell, 5, TouchPhase::Moved, half);
        finger(shell, 5, TouchPhase::Moved, to);
        picture(shell, &mut clock, "pull")?;
        finger(shell, 5, TouchPhase::Ended, to);
        anyhow::Ok(())
    };
    pull(&mut shell, belt, bag)?;
    assert!(!shell.current_player_holds_item());
    let runtime = shell.script_runtime.as_ref().context("no scripts")?;
    let items = inventory_overlay_items(runtime);
    let put = items.iter().find(|item| item.item_guid == scroll.item_guid);
    let place = put.map(|item| (item.slot_code & 0x1ff, item.grid_x, item.grid_y));
    assert_eq!(place, Some((0, 4, 2)));
    pull(&mut shell, [bag[0], bag[1] - above], belt)?;
    assert_eq!(
        on_belt(&shell).map(|item| item.item_guid),
        Some(scroll.item_guid)
    );
    // The same corner closes what is open.
    let corner = middle(TouchButton::Menu).context("no button")?;
    finger(&mut shell, 4, TouchPhase::Started, corner);
    finger(&mut shell, 4, TouchPhase::Ended, corner);
    assert!(!shell.side_pane_open());
    shell.hands.list = Some(TouchList::Member(1));
    picture(&mut shell, &mut clock, "member")?;
    shell.hands.list = None;
    shell.press_pane_button(super::hotkeys::StatusBarPane::Disciplines);
    picture(&mut shell, &mut clock, "disciplines")?;
    shell.close_side_panes();
    shell.hands.settings.game_bar = true;
    picture(&mut shell, &mut clock, "bar")?;
    // The largest and the smallest that the launcher lets the player choose.
    for (name, size, left_handed) in [("largest", 1, true), ("smallest", 0, false)] {
        shell.hands.settings = re_config::TouchSettings {
            size: re_config::TouchSettings::SIZES[size],
            opacity: re_config::TouchSettings::OPACITIES[size],
            left_handed,
            ..Default::default()
        };
        picture(&mut shell, &mut clock, name)?;
    }
    Ok(())
}

/// Brings the player to the smith's store.
#[cfg(target_os = "windows")]
fn at_the_smith(shell: &mut WindowShell) -> Result<()> {
    shell.try_scene_request(new_place("prague.nsc", "SmithyDay"), None, None)?;
    let runtime = runtime_of(shell);
    let mut things = runtime.world_state.things.keys().copied();
    let smith = things
        .find(|&guid| runtime.thing_template_name(guid).as_deref() == Some("praguesmithy"))
        .context("no smith")?;
    let place = runtime.thing_position(smith).context("no smith")?;
    let Some(ClickTarget::Interactable(hit)) = runtime.click_target_for_thing(smith, place) else {
        anyhow::bail!("the smith does not listen");
    };
    let report = runtime.activate_interactable(&hit.interactable);
    shell.apply_interaction_report(hit, report);
    let effects = runtime_of(shell).abort_live_conversation(true);
    shell.apply_window_script_effects("conversation_abort", effects.context("no talk")?);
    assert!(shell.buy_sell.is_some());
    Ok(())
}

/// Every window is shown to the fingers, and its lists are pushed along by them.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn fingers_use_every_window() -> Result<()> {
    use WindowFrontendMenu as Page;
    let mut clock = Instant::now();
    let mut shell = in_the_mines_with_a_bar(&mut clock)?;
    let provider = shell.provider.clone();
    shell.game_data = PathBuf::from(std::env::var("GAME_DATA")?);
    shell.escape_menu_skin = load_window_escape_menu_skin(&provider);
    shell.frontend_menu_skin = load_window_frontend_menu_skin(&provider);
    shell.quest_skin = load_window_quest_skin(&provider);
    shell.buy_sell_skin = load_window_buy_sell_skin(&provider);
    shell.read_text_skin = load_window_read_text_skin(&provider);
    shell.panel_skin = load_window_panel_skin(&provider);
    shell.conversation_skin = load_window_conversation_skin(&provider);
    shell.options = super::options::Options::new(&provider);
    let renderer = shell.renderer.as_ref().context("no renderer")?;
    shell.console_overlay = Some(shell.overlay_for(renderer));
    shell.hands.led_by = LedBy::Fingers;
    let (width, height) = shell.surface_size().context("no surface")?;
    // The middle of a part of the canvas.
    let spot = |rect: [f32; 4]| {
        let [x, y, w, h] = re_ui::ui_screen_rect(width as f32, height as f32, rect);
        [x + w * 0.5, y + h * 0.5]
    };
    let tap = |shell: &mut WindowShell, at: [f32; 2]| {
        finger(shell, 7, TouchPhase::Started, at);
        finger(shell, 7, TouchPhase::Ended, at);
    };
    let swipe = |shell: &mut WindowShell, [x, y]: [f32; 2], up: f32| {
        finger(shell, 7, TouchPhase::Started, [x, y]);
        for step in 1..=10 {
            let at = [x, y - up * step as f32 / 10.0];
            finger(shell, 7, TouchPhase::Moved, at);
        }
        thread::sleep(Duration::from_millis(70));
        finger(shell, 7, TouchPhase::Ended, [x, y - up]);
    };

    let middle_of = |[x, y, w, h]: [f32; 4]| [x + w * 0.5, y + h * 0.5];

    // The arrows of a gamepad go from thing to thing in every window as well.
    let pad = |shell: &mut WindowShell, name: &str| {
        use re_input::{PadButton, PadChange};
        let mut found = BTreeSet::new();
        for way in [PadButton::Down, PadButton::Right, PadButton::Up] {
            for _ in 0..2 {
                shell.on_pad(PadChange::Button(way, true), &|| ());
                shell.on_pad(PadChange::Button(way, false), &|| ());
                shell.advance_pad();
                let [x, y] = shell.pad_pointer().unwrap_or_default();
                found.insert([x as i32, y as i32]);
            }
        }
        assert!(found.len() > 1, "{name}: {found:?}");
        shell.release_touches();
        shell.hands.led_by = LedBy::Fingers;
        shell.desktop_input.pointer.last_cursor = None;
    };

    for (page, name) in [
        (Page::Main, "w_main"),
        (Page::SinglePlayer, "w_single"),
        (Page::Load, "w_load"),
        (Page::Save, "w_save"),
        (Page::Options, "w_options"),
        (Page::Gameplay, "w_gameplay"),
        (Page::Controls, "w_controls"),
        (Page::Display, "w_display"),
        (Page::Advanced, "w_advanced"),
        (Page::Sound, "w_sound"),
    ] {
        shell.open_frontend(page);
        picture(&mut shell, &mut clock, name)?;
        pad(&mut shell, name);
        // The words before a box check it, and a list goes along with the finger.
        if let Some((words, check_box)) = shell.frontend_check_boxes(page).pop() {
            let looks = |shell: &WindowShell| shell.frontend_controls(page);
            let before = looks(&shell);
            tap(&mut shell, [words[0] + 20.0, words[1] + words[3] * 0.5]);
            assert_ne!(looks(&shell), before, "{name}");
            if matches!(page, Page::Gameplay | Page::Controls) {
                tap(&mut shell, [check_box[0] + 5.0, check_box[1] + 5.0]);
                assert_eq!(looks(&shell), before, "{name}");
            }
        }
        if page == Page::Save {
            let before = shell.frontend_controls(page);
            swipe(&mut shell, spot([310.0, 250.0, 20.0, 20.0]), 300.0);
            assert_ne!(shell.frontend_controls(page), before);
            swipe(&mut shell, spot([310.0, 250.0, 20.0, 20.0]), -400.0);
            assert_eq!(shell.frontend_controls(page), before);
        }
    }
    shell.frontend_menu = None;
    // The console over a phone's keyboard, and without it.
    shell.toggle_window_console();
    for number in 0..60 {
        let line = format!("echo {number}: something is told, in Russian too: Прага");
        shell.console.runtime.print(line);
    }
    shell
        .console
        .runtime
        .record_input_line("chronicle prague.nsc");
    let keyboard_from = (height as f32 * 0.54) as i32;
    let free = [0, 0, width as i32 - 100, keyboard_from];
    *shell.console.fingers.free.lock().unwrap() = Some(free);
    picture(&mut shell, &mut clock, "w_console")?;
    let places = shell.console_places().context("no console")?;
    let from = middle_of(places.lines);
    swipe(&mut shell, from, -120.0);
    let read = shell.console.scroll;
    assert!(read > 0);
    shell.console.runtime.print("one more");
    picture(&mut shell, &mut clock, "w_console_up")?;
    assert_eq!(shell.console.scroll, read + 1);
    swipe(&mut shell, from, 900.0);
    assert_eq!(shell.console.scroll, 0);
    tap(&mut shell, middle_of(places.older));
    assert_eq!(shell.console.input, "chronicle prague.nsc");
    tap(&mut shell, middle_of(places.newer));
    assert_eq!(shell.console.input, "");
    *shell.console.fingers.free.lock().unwrap() = None;
    picture(&mut shell, &mut clock, "w_console_alone")?;
    let places = shell.console_places().context("no console")?;
    tap(&mut shell, middle_of(places.close));
    assert!(!shell.console.active);
    shell.toggle_escape_menu();
    picture(&mut shell, &mut clock, "w_escape")?;
    pad(&mut shell, "w_escape");
    shell.toggle_escape_menu();

    let guid = shell.current_player_guid();
    let award = re_game::RuntimeWorldCommand::PlayerAwardExperience {
        player_guid: guid,
        xp: 5_000,
    };
    runtime_of(&mut shell).world_state.apply_command(&award);
    shell.apply_script_sequence_events(&[ScriptSequenceEvent::Advance { player_guid: guid }]);
    pad(&mut shell, "w_advancement");
    // Strength is told of first, and then raised.
    let strength = |shell: &WindowShell| {
        let runtime = shell.script_runtime.as_ref();
        runtime.map(|runtime| runtime.advancement_stat_rows(guid)[0].2)
    };
    let before = strength(&shell);
    let word = spot([20.0, 307.0, 40.0, 15.0]);
    tap(&mut shell, word);
    picture(&mut shell, &mut clock, "w_advancement")?;
    assert_eq!(strength(&shell), before);
    tap(&mut shell, word);
    assert_ne!(strength(&shell), before);
    tap(&mut shell, spot([450.0, 296.0, 40.0, 32.0]));
    picture(&mut shell, &mut clock, "w_advancement_two")?;
    shell.advancement = None;
    assert!(shell.open_chronicle_map());
    picture(&mut shell, &mut clock, "w_map")?;
    pad(&mut shell, "w_map");
    shell.map = None;
    for (pane, name) in [
        (super::hotkeys::StatusBarPane::Quests, "w_quests"),
        (super::hotkeys::StatusBarPane::Character, "w_character"),
    ] {
        shell.press_pane_button(pane);
        picture(&mut shell, &mut clock, name)?;
        shell.close_side_panes();
    }
    shell.open_vault();
    picture(&mut shell, &mut clock, "w_vault")?;
    pad(&mut shell, "w_vault");
    shell.close_vault();
    at_the_smith(&mut shell)?;
    picture(&mut shell, &mut clock, "w_shop")?;
    pad(&mut shell, "w_shop");
    let picked = |shell: &WindowShell| shell.buy_sell.as_ref().and_then(|shop| shop.selected);
    let slider = |shell: &WindowShell| shell.buy_sell_overlay_frame().map(|frame| frame.slider);
    let (top, from) = (slider(&shell), [600.0, 600.0]);
    assert_eq!(picked(&shell), Some(0));
    swipe(&mut shell, from, 400.0);
    assert_ne!(slider(&shell), top);
    assert_eq!(picked(&shell), Some(0));
    tap(&mut shell, from);
    assert!(picked(&shell) > Some(0));
    picture(&mut shell, &mut clock, "w_shop_down")?;
    swipe(&mut shell, from, -500.0);
    assert_eq!(slider(&shell), top);
    shell.close_buy_sell(true);
    let book = runtime_of(&mut shell)
        .read_text_catalog
        .values()
        .max_by_key(|text| {
            text.paragraphs
                .iter()
                .map(|part| part.lines.len())
                .sum::<usize>()
        });
    shell.read_text = book.cloned();
    picture(&mut shell, &mut clock, "w_book")?;
    swipe(&mut shell, [1200.0, 500.0], 200.0);
    assert!(shell.read_text_scroll > 0);
    shell.read_text = None;
    shell.ask_gold_to_drop();
    picture(&mut shell, &mut clock, "w_gold")?;
    pad(&mut shell, "w_gold");
    shell.dialog = None;
    shell.toggle_window_console();
    picture(&mut shell, &mut clock, "w_console")?;
    Ok(())
}

/// Whatever a click does something to is aimed at from wherever it is in reach: gates that hang
/// by a point far over the head, and those who stand behind a counter.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn what_can_be_clicked_can_be_aimed_at() -> Result<()> {
    /// The flag of a thing that does not light up under the pointer.
    const NOT_LIT: i32 = 0x40;
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &root)?;
    let mut shell = with_wilhem(&Arc::new(provider), hidden_renderer()?)?;
    let nobody = BTreeSet::new();
    let mut met = BTreeSet::new();
    for location in ["Inn4Stags", "Unorna", "GoldenLane", "Smithy"] {
        shell.try_scene_request(new_place("prague.nsc", location), None, None)?;
        let runtime = shell.script_runtime.as_ref().context("nothing runs")?;
        let player = shell.player.as_ref().context("nobody is there")?;
        let leader = runtime.current_player_guid();
        for (&guid, thing) in &runtime.world_state.things {
            let Some(spot) = runtime.thing_position(guid) else {
                continue;
            };
            let Some(ClickTarget::Interactable(hit)) = runtime.click_target_for_thing(guid, spot)
            else {
                continue;
            };
            if thing.collide_type == 0 || thing.flags & NOT_LIT != 0 || !runtime.hears_clicks(guid)
            {
                continue;
            }
            let (mut in_reach, mut aimed) = (0, 0);
            for step in 0..16 * 12 {
                let (sin, cos) = ((step % 16) as f32 * std::f32::consts::TAU / 16.0).sin_cos();
                let away = 25.0 * (1 + step / 16) as f32;
                let at = [spot[0] + cos * away, spot[1] + sin * away];
                let collision = &player.collision;
                let floor = collision.walk_floor_near(at[0], at[1], spot[2], 60.0, 400.0);
                let Some(floor) = floor else { continue };
                let position = [at[0], at[1], floor.z];
                if !runtime.use_target_in_reach(leader, position, &hit.interactable) {
                    continue;
                }
                let query = AimQuery {
                    position,
                    heading: [-cos, -sin],
                    collision,
                    swinging_actors: &nobody,
                    discipline_casting_actors: &nobody,
                    current: None,
                };
                in_reach += 1;
                aimed += usize::from(
                    runtime.can_be_aimed_at(&query, guid) && runtime.in_view(&query, guid),
                );
            }
            let name = runtime.thing_template_name(guid).unwrap_or_default();
            println!("{location}: {name} {guid} is aimed at from {aimed} of {in_reach} spots");
            assert!(aimed * 4 >= in_reach * 3 && aimed > 0, "{location}: {name}");
            met.insert(name);
        }
    }
    for name in ["barkeep_prague", "unorna", "praguesmithy", "tracker_thing"] {
        assert!(met.contains(name), "{name} is not there");
    }
    Ok(())
}

/// A place that was planned while the party was next door is the one its files make when it is
/// entered without that, and it is entered sooner.
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn a_place_planned_ahead_is_the_same() -> Result<()> {
    const CHRONICLE: &str = "prague.nsc";
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, &root)?;
    let mut shell = with_wilhem(&Arc::new(provider), hidden_renderer()?)?;
    let mut clock = Instant::now();
    let mut enter = |shell: &mut WindowShell, location: &str| -> Result<_> {
        let start = Instant::now();
        shell.try_scene_request(new_place(CHRONICLE, location), None, None)?;
        println!("{location}: {:.0?}", start.elapsed());
        live_for(shell, &mut clock, 16);
        shell.scene_plan.clone().context("no plan")
    };
    for (location, next_door) in [("OldTown", "Unorna"), ("Unorna", "NQuarter")] {
        enter(&mut shell, location)?;
        enter(&mut shell, next_door)?;
        let files = enter(&mut shell, location)?;
        let target = WindowStaticScenePreloadTarget {
            chronicle: CHRONICLE.into(),
            location: location.into(),
            scene_override: shell.sequence_exit_state.changed_scene(location),
            loaded_path: shell.scene_path.clone().context("no scene")?,
        };
        enter(&mut shell, next_door)?;
        let (path, planned, _) = preload_window_static_scene(
            &shell.provider,
            &target,
            &mut Default::default(),
            &mut Default::default(),
        )?;
        assert!(planned.base.is_some());
        shell.static_scene_cache.insert(path, planned);
        let ahead = enter(&mut shell, location)?;
        assert!(shell.static_scene_cache.is_empty(), "the plan was not used");
        assert!(ahead == files, "{location} differs");
    }
    Ok(())
}

/// OpenGL shows the world anew in every frame while the bar is up, and the faces of the whole
/// party.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "GAME_DATA and a Windows GPU"]
fn the_world_goes_on_above_the_bar() -> Result<()> {
    let mut clock = Instant::now();
    let mines = in_the_mines_through(Some(wgpu::Backend::Gl), &mut clock)?;
    let mut shell = with_a_bar(mines)?;
    let (width, height) = shell.surface_size().context("no surface")?;
    let differ = |a: &[u8], b: &[u8], [x, y, columns, rows]: [u32; 4]| {
        let places = (y..y + rows).flat_map(|y| (x..x + columns).map(move |x| (y * width + x) * 4));
        let differ = places.filter(|&at| a[at as usize..][..3] != b[at as usize..][..3]);
        differ.count() as f32 / (columns * rows) as f32
    };
    assert!(shell.status_bar_shown());
    let before = picture(&mut shell, &mut clock, "gl_before")?;
    shell.camera.as_mut().context("no camera")?.yaw_radians += 1.5;
    let after = picture(&mut shell, &mut clock, "gl_after")?;
    let turned = differ(&before, &after, [0, 0, width, height / 2]);
    assert!(turned > 0.5, "{turned} of the world changed");

    shell.hands.led_by = LedBy::Fingers;
    let faces = picture(&mut shell, &mut clock, "gl_faces")?;
    let layout = shell.touch_layout().context("no buttons")?;
    for member in 0..2 {
        let place = layout.button(TouchButton::Member(member));
        let Some(re_input::TouchArea::Square([x, y, side, tall])) = place else {
            anyhow::bail!("no place for {member}");
        };
        let place = [x, y, side, tall].map(|at| at as u32);
        let mut colours = std::collections::BTreeSet::new();
        for y in place[1]..place[1] + place[3] {
            let row = ((y * width + place[0]) * 4) as usize;
            let row = &faces[row..row + place[2] as usize * 4];
            colours.extend(row.chunks(4).map(|pixel| [pixel[0], pixel[1], pixel[2]]));
        }
        println!("member={member} colours={}", colours.len());
        assert!(colours.len() > 500, "no face for {member}");
    }
    Ok(())
}
