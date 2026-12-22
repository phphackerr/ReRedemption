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
    use winit::platform::windows::EventLoopBuilderExtWindows;
    let events = winit::event_loop::EventLoop::builder()
        .with_any_thread(true)
        .build()?;
    #[allow(deprecated)]
    let window = Arc::new(events.create_window(Window::default_attributes().with_visible(false))?);
    let config = re_render::RenderSurfaceConfig::from_window_size(window.inner_size());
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
