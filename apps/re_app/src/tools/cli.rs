use crate::*;

pub fn run() -> Result<()> {
    #[cfg(not(target_os = "android"))]
    if std::env::args_os().len() <= 1 {
        return crate::launcher::run();
    }
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let args = parse_args()?;
    if args.check_assets {
        print_asset_check(&args)?;
    }
    if args.particle_fx_plan {
        run_particle_fx_plan(&args.game_data)?;
    }
    if let Some(simulated_ms) = args.particle_runtime_smoke_ms {
        run_particle_runtime_smoke(&args.game_data, simulated_ms)?;
    }
    if let Some(simulated_ms) = args.particle_render_plan_ms {
        run_particle_render_plan(&args.game_data, simulated_ms)?;
    }
    if let Some(simulated_ms) = args.particle_gpu_smoke_ms {
        run_particle_gpu_smoke(&args.game_data, simulated_ms)?;
    }
    if let Some(template_name) = &args.particle_template {
        run_particle_template_resolution(&args.game_data, template_name)?;
    }
    if let Some(scene_path) = &args.scene_particle_plan {
        run_scene_particle_plan(&args.game_data, scene_path)?;
    }
    if let Some(scene_path) = &args.render_scene {
        print_render_scene_report(&args, scene_path)?;
    }
    if let Some(scene_path) = &args.render_scene_drawables {
        run_render_scene_drawables(&args.game_data, scene_path)?;
    }
    if let Some(scene_path) = &args.render_scene_gpu_smoke {
        run_render_scene_gpu_smoke(&args.game_data, scene_path)?;
    }
    if let Some(scene_path) = &args.render_scene_particles_gpu_smoke {
        run_render_scene_particles_gpu_smoke(&args.game_data, scene_path)?;
    }
    if args.render_scene_gpu_smoke_limit.is_some() {
        run_render_scene_gpu_smoke_batch(&args)?;
    }
    if args.render_scene_smoke_limit.is_some() {
        run_render_scene_smoke(&args)?;
    }
    if let Some(scene_path) = &args.scene_plan {
        print_scene_plan(&args, scene_path)?;
    }
    if args.scene_smoke_limit.is_some() {
        run_scene_smoke(&args)?;
    }
    if !args.console_commands.is_empty() {
        run_console_commands(&args.console_commands);
    }

    if args.window {
        run_window_shell(&args)?;
    }

    Ok(())
}

pub(crate) fn run_console_commands(commands: &[String]) {
    let mut console = re_game::ConsoleRuntime::new();
    for command in commands {
        let outcome = console.execute_line(command);
        let parsed_command = outcome
            .parsed
            .as_ref()
            .map(|parsed| parsed.command.as_str())
            .unwrap_or("");
        let scope = outcome
            .spec
            .map(|spec| format!("{:?}", spec.scope))
            .unwrap_or_else(|| "None".to_owned());
        println!(
            "console_command input={:?} command={} status={:?} scope={}",
            outcome.input, parsed_command, outcome.status, scope
        );
    }
    for line in console.output() {
        println!("console_output kind={:?} text={:?}", line.kind, line.text);
    }
}

pub(crate) fn parse_args() -> Result<Args> {
    parse(std::env::args().skip(1))
}

pub(crate) fn parse(args: impl Iterator<Item = String>) -> Result<Args> {
    let mut game_data = PathBuf::from(".");
    let mut check_assets = false;
    let mut particle_fx_plan = false;
    let mut particle_runtime_smoke_ms = None;
    let mut particle_render_plan_ms = None;
    let mut particle_gpu_smoke_ms = None;
    let mut particle_template = None;
    let mut scene_particle_plan = None;
    let mut scene_plan = None;
    let mut render_scene = None;
    let mut render_scene_drawables = None;
    let mut render_scene_gpu_smoke = None;
    let mut render_scene_particles_gpu_smoke = None;
    let mut render_scene_gpu_smoke_limit = None;
    let mut render_scene_smoke_limit = None;
    let mut render_scene_smoke_strict = false;
    let mut scene_call = None;
    let mut scene_fire_timers = false;
    let mut scene_tick_ms = None;
    let mut scene_smoke_limit = None;
    let mut scene_smoke_strict = false;
    let mut console_commands = Vec::new();
    let mut no_video = false;
    let mut video_filter = None;
    let mut window = false;
    let mut window_request = None;
    let mut window_location = None;

    let mut start = StartOptions::default();

    let mut args = args.peekable();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--video-catmull-rom" => video_filter = Some(re_render::VideoFilter::Enhanced),
            "--video-linear" => video_filter = Some(re_render::VideoFilter::Linear),
            "--video-fsr-denoise" => video_filter = Some(re_render::VideoFilter::FsrDenoise),
            "--video-lanczos" => video_filter = Some(re_render::VideoFilter::Lanczos),
            "--video-fsr" => video_filter = Some(re_render::VideoFilter::Fsr),
            flag if ["--no-video", "-novideo", "/novideo"]
                .iter()
                .any(|name| flag.eq_ignore_ascii_case(name)) =>
            {
                no_video = true
            }
            "--game-data" => {
                let value = args.next().context("--game-data needs a path")?;
                game_data = PathBuf::from(value);
            }
            "--check-assets" => check_assets = true,
            "--particle-fx-plan" => particle_fx_plan = true,
            "--particle-runtime-smoke-ms" => {
                let value = args
                    .next()
                    .context("--particle-runtime-smoke-ms needs milliseconds")?;
                particle_runtime_smoke_ms = Some(value.parse::<f32>().with_context(|| {
                    format!("invalid --particle-runtime-smoke-ms value: {value}")
                })?);
            }
            "--particle-render-plan-ms" => {
                let value = args
                    .next()
                    .context("--particle-render-plan-ms needs milliseconds")?;
                particle_render_plan_ms = Some(value.parse::<f32>().with_context(|| {
                    format!("invalid --particle-render-plan-ms value: {value}")
                })?);
            }
            "--particle-gpu-smoke-ms" => {
                let value = args
                    .next()
                    .context("--particle-gpu-smoke-ms needs milliseconds")?;
                particle_gpu_smoke_ms =
                    Some(value.parse::<f32>().with_context(|| {
                        format!("invalid --particle-gpu-smoke-ms value: {value}")
                    })?);
            }
            "--particle-template" => {
                particle_template = Some(
                    args.next()
                        .context("--particle-template needs a template name")?,
                );
            }
            "--scene-particle-plan" => {
                scene_particle_plan = Some(
                    args.next()
                        .context("--scene-particle-plan needs a scene path")?,
                );
            }
            "--scene-plan" => {
                scene_plan = Some(args.next().context("--scene-plan needs a scene path")?);
            }
            "--render-scene" => {
                render_scene = Some(args.next().context("--render-scene needs a scene path")?);
            }
            "--render-scene-drawables" => {
                render_scene_drawables = Some(
                    args.next()
                        .context("--render-scene-drawables needs a scene path")?,
                );
            }
            "--render-scene-gpu-smoke" => {
                render_scene_gpu_smoke = Some(
                    args.next()
                        .context("--render-scene-gpu-smoke needs a scene path")?,
                );
            }
            "--render-scene-particles-gpu-smoke" => {
                render_scene_particles_gpu_smoke = Some(
                    args.next()
                        .context("--render-scene-particles-gpu-smoke needs a scene path")?,
                );
            }
            "--render-scene-gpu-smoke-limit" => {
                let value = args
                    .next()
                    .context("--render-scene-gpu-smoke-limit needs a count")?;
                render_scene_gpu_smoke_limit = Some(value.parse::<usize>().with_context(|| {
                    format!("invalid --render-scene-gpu-smoke-limit value: {value}")
                })?);
            }
            "--render-scene-smoke-limit" => {
                let value = args
                    .next()
                    .context("--render-scene-smoke-limit needs a count")?;
                render_scene_smoke_limit = Some(value.parse::<usize>().with_context(|| {
                    format!("invalid --render-scene-smoke-limit value: {value}")
                })?);
            }
            "--render-scene-smoke-strict" => render_scene_smoke_strict = true,
            "--scene-call" => {
                scene_call = Some(args.next().context("--scene-call needs a callback name")?);
            }
            "--scene-fire-timers" => scene_fire_timers = true,
            "--scene-tick-ms" => {
                let value = args.next().context("--scene-tick-ms needs milliseconds")?;
                scene_tick_ms = Some(
                    value
                        .parse::<i32>()
                        .with_context(|| format!("invalid --scene-tick-ms value: {value}"))?,
                );
            }
            "--scene-smoke-limit" => {
                let value = args.next().context("--scene-smoke-limit needs a count")?;
                scene_smoke_limit = Some(
                    value
                        .parse::<usize>()
                        .with_context(|| format!("invalid --scene-smoke-limit value: {value}"))?,
                );
            }
            "--scene-smoke-strict" => scene_smoke_strict = true,
            "--console-command" => {
                console_commands.push(
                    args.next()
                        .context("--console-command needs a command line")?,
                );
            }
            "--window" => window = true,
            "--window-scene" => {
                window = true;
                window_request = Some(WindowLoadRequest::Scene(
                    args.next().context("--window-scene needs a scene path")?,
                ));
            }
            "--window-level" => {
                window = true;
                window_request = Some(WindowLoadRequest::Level(
                    args.next().context("--window-level needs a level path")?,
                ));
            }
            "--window-chronicle" => {
                window = true;
                window_request = Some(WindowLoadRequest::Chronicle {
                    chronicle: args
                        .next()
                        .context("--window-chronicle needs a chronicle path")?,
                    location: window_location.clone(),
                    entrance: None,
                });
            }
            "--window-location" => {
                let location = args
                    .next()
                    .context("--window-location needs a location name")?;
                window_location = Some(location.clone());
                if let Some(WindowLoadRequest::Chronicle {
                    location: existing, ..
                }) = &mut window_request
                {
                    *existing = Some(location);
                }
            }
            "--help" | "-h" | "-?" | "/?" => {
                print_help();
                std::process::exit(0);
            }
            other if other.starts_with("--") => bail!("unknown argument: {other}"),
            other if start.take(other, &mut args) => window = true,
            other => eprintln!("unknown argument: {other}"),
        }
    }

    Ok(Args {
        no_video: no_video || start.no_cutscenes,
        start,
        video_filter,
        game_data,
        check_assets,
        particle_fx_plan,
        particle_runtime_smoke_ms,
        particle_render_plan_ms,
        particle_gpu_smoke_ms,
        particle_template,
        scene_particle_plan,
        scene_plan,
        render_scene,
        render_scene_drawables,
        render_scene_gpu_smoke,
        render_scene_particles_gpu_smoke,
        render_scene_gpu_smoke_limit,
        render_scene_smoke_limit,
        render_scene_smoke_strict,
        scene_call,
        scene_fire_timers,
        scene_tick_ms,
        scene_smoke_limit,
        scene_smoke_strict,
        console_commands,
        window,
        window_request,
    })
}
