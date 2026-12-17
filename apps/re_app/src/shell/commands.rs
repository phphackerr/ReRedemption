//! Console actions requiring a live window, renderer or audio mixer.
use crate::*;
use anyhow::{bail, ensure};

fn enabled(args: &[String], current: bool) -> Result<bool> {
    Ok(
        match args.first().map(|s| s.to_ascii_lowercase()).as_deref() {
            None | Some("toggle") => !current,
            Some("on" | "true" | "1") => true,
            Some("off" | "false" | "0") => false,
            _ => bail!("Expected on or off"),
        },
    )
}

fn read_visual_parameters(args: &[String], params: &mut [f32]) -> Result<()> {
    for (dst, arg) in params.iter_mut().zip(args.iter().skip(1)) {
        let n = arg.parse::<f32>()?;
        ensure!(n.is_finite(), "Expected finite number");
        *dst = n;
    }
    Ok(())
}
impl WindowShell {
    pub(crate) fn run_game_command(&mut self, cmd: &str, args: &[String]) -> Result<()> {
        let first = || args.first().map(String::as_str).context("Missing argument");
        let number = |max: f32| -> Result<f32> {
            let v = first()?.parse::<f32>()?;
            ensure!((0.0..=max).contains(&v), "Expected 0..{max}");
            Ok(v)
        };
        let on = !args.first().is_some_and(|s| s.eq_ignore_ascii_case("off"));
        match cmd {
            "pause" | "resume" => {
                self.pause_requested = cmd == "pause";
                self.sync_game_pause();
                self.console
                    .runtime
                    .print(format!("paused {}", self.pause_requested));
            }
            "maxfps" => {
                let fps = if args.is_empty() {
                    0.
                } else {
                    number(f32::MAX)?
                };
                ensure!(fps == 0. || fps >= 0.001, "Invalid frame limit");
                self.console.max_fps = fps;
                self.console
                    .runtime
                    .print(format!("maxfps {}", self.console.max_fps));
            }
            "timescale" => {
                if !args.is_empty() {
                    re_core::clock::set_time_scale(number(20.)?);
                }
                self.console
                    .runtime
                    .print(format!("timescale {}", re_core::clock::time_scale()));
            }
            "framerate" => {
                self.console.show_fps = first()?.parse::<i32>()? != 0;
            }
            "getcls" => {
                let (chronicle, location) = self
                    .current_chronicle_context()
                    .context("No active chronicle")?;
                let game = self.script_runtime.as_ref().context("No game")?;
                let scene = self.script_sequence_string(game.world_state.sequence.current_scene);
                self.console.runtime.print(format!(
                    "Chronicle: {chronicle}  Location: {location}  Scene: {scene}"
                ));
            }
            "idkfa" => return self.run_game_command("freeammo", args),
            "particles" | "heads" => {
                let hidden = if cmd == "particles" {
                    &mut self.console.hide_particles
                } else {
                    &mut self.console.hide_heads
                };
                if !args.is_empty() {
                    *hidden = !enabled(args, !*hidden)?;
                }
                self.console.runtime.print(format!("{cmd} {}", !*hidden));
            }
            "lightblobs" => {
                self.console_layer(&["lightblobs".into(), if on { "on" } else { "off" }.into()])
            }
            "prelights" => {
                self.console.disable_prelights = !on;
                self.rebuild_scene_renderer_from_retained_plan();
            }
            "shadow" | "fog" => {
                let visual = &mut self.scene_plan.as_mut().context("No scene")?.visual;
                if cmd == "shadow" {
                    if !args.is_empty() {
                        let mode = match first()? {
                            "off" => 0,
                            "on" => 3,
                            v => v.parse::<u32>()?,
                        };
                        ensure!(mode <= 5, "Expected shadow type 0..5");
                        let mut params = [
                            visual.shadow_detail,
                            visual.shadow_height,
                            visual.shadow_full_distance,
                            visual.shadow_max_distance,
                        ];
                        read_visual_parameters(args, &mut params)?;
                        visual.shadow_mode = mode;
                        [
                            visual.shadow_detail,
                            visual.shadow_height,
                            visual.shadow_full_distance,
                            visual.shadow_max_distance,
                        ] = params;
                    }
                    self.console.runtime.print(format!(
                        "Shadow detail: {} {:.2} {:.2} {:.2} {:.2}",
                        visual.shadow_mode,
                        visual.shadow_detail,
                        visual.shadow_height,
                        visual.shadow_full_distance,
                        visual.shadow_max_distance
                    ));
                } else {
                    let mode = first()?.parse::<u32>()?;
                    ensure!(mode <= 3, "Expected fog mode 0..3");
                    let mut params = [0.; 5];
                    read_visual_parameters(args, &mut params)?;
                    let [r, g, b, start, end] = params;
                    let fog = &mut visual.fog;
                    fog.mode = mode;
                    fog.enabled = mode != 0;
                    fog.color_rgb = [r, g, b];
                    fog.start_or_density = start;
                    fog.end = end;
                }
                if !args.is_empty() {
                    self.rebuild_scene_renderer_from_retained_plan();
                }
            }
            "playmusic" | "stopmusic" | "musicvolume" | "playambient" | "stopambient"
            | "ambientvolume" | "soundcache" => {
                let audio = self.audio.as_mut().context("Audio is disabled")?;
                match cmd {
                    "playmusic" => {
                        audio.start_music(&self.provider, first()?, 1.)?;
                    }
                    "playambient" => {
                        audio.start_ambient(&self.provider, first()?, 1.)?;
                    }
                    "stopmusic" => audio.stop_music(),
                    "stopambient" => audio.stop_ambient(),
                    "musicvolume" | "ambientvolume" => {
                        let v = first()?.parse::<u32>()?.min(100) as f32 / 100.;
                        if cmd == "musicvolume" {
                            audio.set_music_volume(v);
                        } else {
                            audio.set_ambient_volume(v);
                        }
                    }
                    _ => {
                        if let Some(v) = args.first() {
                            audio.set_sound_cache_limit(v.parse::<u32>()? as usize);
                        }
                        self.console.runtime.print(format!(
                            "Sound Cache Size: {} bytes.",
                            audio.sound_cache_limit()
                        ));
                    }
                }
            }
            "scenelist" | "jump" => {
                let chronicle = match &self.current_request {
                    Some(
                        WindowLoadRequest::Chronicle { chronicle, .. }
                        | WindowLoadRequest::ChronicleScene { chronicle, .. },
                    ) => chronicle.clone(),
                    _ => bail!("No active chronicle"),
                };
                let locations = re_scene::load_chronicle(&self.provider, &chronicle)?.locations;
                if cmd == "scenelist" {
                    for (i, l) in locations.into_iter().enumerate() {
                        self.console.runtime.print(format!("Loc {i}: {}", l.name));
                    }
                } else {
                    let raw = first()?;
                    let (name, entrance) = raw
                        .split_once(',')
                        .map_or((raw, None), |(n, e)| (n, Some(e)));
                    let entrance = entrance
                        .filter(|e| !e.is_empty())
                        .or_else(|| args.get(1).map(String::as_str))
                        .map(str::parse)
                        .transpose()?;
                    let l = if let Some(index) = name.strip_prefix('#') {
                        locations.get(index.parse::<usize>()?)
                    } else {
                        locations
                            .iter()
                            .find(|l| chronicle_location_matches(l, name))
                    }
                    .context("Unknown location")?;
                    self.console_load_request(WindowLoadRequest::Chronicle {
                        chronicle,
                        location: Some(l.name.clone()),
                        entrance,
                    });
                }
            }
            "advancement" => {
                let player_guid = self
                    .script_runtime
                    .as_ref()
                    .context("No game")?
                    .current_player_guid();
                self.apply_script_sequence_events(&[ScriptSequenceEvent::Advance { player_guid }]);
            }
            "vault" => self.open_vault(),
            "savepath" => {
                let path = &self
                    .camera_path
                    .as_ref()
                    .context("No active camera path")?
                    .path;
                let name = first()?.trim_end_matches(".ncp");
                ensure!(
                    !name.is_empty()
                        && name
                            .chars()
                            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-')),
                    "Invalid path name"
                );
                let dir = self.game_data.join("paths");
                std::fs::create_dir_all(&dir)?;
                let mut file = std::fs::File::create_new(dir.join(format!("{name}.ncp")))?;
                std::io::Write::write_all(&mut file, &path.encode())?;
                self.console.runtime.print(format!("Saved {name}.ncp"));
            }
            "combatmessages" => {
                self.console.combat_messages = on;
                self.console
                    .runtime
                    .print(format!("combatmessages {}", self.console.combat_messages));
            }
            "maxopenedlocs" => {
                if !args.is_empty() {
                    let limit = first()?.parse::<i32>()?.clamp(2, 99) as usize;
                    self.console.max_scenes = Some(limit);
                    while self.static_scene_cache.len() > limit {
                        self.static_scene_cache.pop_first();
                    }
                }
                self.console.runtime.print(format!(
                    "maxopenedlocs {}",
                    self.console
                        .max_scenes
                        .unwrap_or(MAX_WINDOW_STATIC_SCENE_CACHE_ENTRIES)
                ));
            }
            "loadpath" => {
                let path_name = first()?.to_owned();
                let speed = args
                    .get(1)
                    .map(|v| v.parse())
                    .transpose()?
                    .unwrap_or(1.0f32);
                ensure!(speed.is_finite(), "Invalid speed");
                ensure!(
                    self.start_camera_path(CameraPathRequest {
                        path_name,
                        speed,
                        source_session_index: 0,
                        client_guid: 0,
                        script_guid: 0
                    }),
                    "Path unavailable"
                );
            }
            "read" => {
                let key = first()?.to_lowercase();
                let game = self.script_runtime.as_ref().context("No game")?;
                let text = game
                    .read_text_catalog
                    .get(&key)
                    .context("Unknown text")?
                    .clone();
                self.apply_script_sequence_events(&[ScriptSequenceEvent::ReadText {
                    owner_guid: game.current_player_guid(),
                    thing_guid: 0,
                    text,
                }]);
            }
            "endgame" => {
                self.open_frontend(re_ui::FrontendMenuPage::Main);
                if self.console.active {
                    self.toggle_window_console();
                }
            }
            "aitrace" => {
                self.console.ai_trace = args
                    .first()
                    .map(|v| v.parse::<i32>())
                    .transpose()?
                    .unwrap_or(0)
                    != 0;
                self.console
                    .runtime
                    .print(format!("aitrace {}", self.console.ai_trace));
            }
            "sky" => self.console_layer(&["sky".into(), if on { "on" } else { "off" }.into()]),
            "hands" => {
                self.console.hands = Some(on);
                self.sync_runtime_model_surface_visibility();
            }
            "zclip" | "thinglights" => {
                let plan = self.scene_plan.as_mut().context("No scene")?;
                match cmd {
                    "zclip" => {
                        if !args.is_empty() {
                            plan.visual.fog.far_clip = number(1_000_000.)?;
                        }
                        self.console
                            .runtime
                            .print(format!("zclip {}", plan.visual.fog.far_clip));
                    }
                    "thinglights" => {
                        if !args.is_empty() {
                            plan.visual.max_thing_lights = first()?.parse::<u32>()?.min(8);
                        }
                        self.console
                            .runtime
                            .print(format!("thinglights {}", plan.visual.max_thing_lights));
                    }
                    _ => unreachable!(),
                }
                if !args.is_empty() {
                    self.rebuild_scene_renderer_from_retained_plan();
                }
            }
            "modellod" => {
                let plan = self.scene_plan.as_mut().context("No scene")?;
                if !args.is_empty() {
                    plan.visual.model_lod_scale = number(f32::MAX)?;
                }
                self.console
                    .runtime
                    .print(format!("modellod {}", plan.visual.model_lod_scale));
                if !args.is_empty() {
                    self.rebuild_scene_renderer_from_retained_plan();
                }
            }
            "vertexlight" | "numshadows" => {
                let v = self
                    .options
                    .console_display(cmd, args.first().map(String::as_str))?;
                if !args.is_empty()
                    && let Some(plan) = self.scene_plan.as_mut()
                {
                    match cmd {
                        "numshadows" => plan.visual.max_thing_shadows = v,
                        _ => {}
                    }
                    if cmd != "vertexlight" {
                        self.rebuild_scene_renderer_from_retained_plan();
                    }
                }
                if cmd == "vertexlight" {
                    self.console_layer(&[
                        "Lightmaps".into(),
                        if v == 0 { "on" } else { "off" }.into(),
                    ]);
                }
                if cmd == "numshadows" {
                    self.console_layer(&[
                        "silhouettes".into(),
                        if v > 0 { "on" } else { "off" }.into(),
                    ]);
                }
                self.console.runtime.print(format!("{cmd} {v}"));
            }

            "addthing" | "emit" => {
                let (name, particle) = if cmd == "emit" {
                    let base = self
                        .runtime_particle_config_for_template("testemitter")
                        .context("Missing testemitter particle")?;
                    let config = if let Some(name) = args.first() {
                        self.particle_runtime_config_cache
                            .as_ref()
                            .and_then(|configs| {
                                configs.iter().find(|c| c.name.eq_ignore_ascii_case(name))
                            })
                            .cloned()
                            .context("Unknown particle")?
                    } else {
                        base
                    };
                    ("testemitter", Some(config))
                } else {
                    (first()?, None)
                };
                let runtime = self.script_runtime.as_mut().context("No game")?;
                let id = runtime.current_player_guid();
                let pos = runtime
                    .thing_position(id)
                    .context("Missing player position")?;
                let report = runtime.spawn_unowned_nex_thing(id, name, pos, [0.; 3]);
                let guid = report.projectile_guid.context("Spawn failed")?;
                self.apply_script_render_updates(&report.render_updates);
                if let Some(config) = particle {
                    let random = self.script_runtime.as_ref().map(GameRuntime::random_stream);
                    let particles = self.particle_runtime.get_or_insert_with(|| {
                        WindowSceneParticleRuntime::empty_with_random(random)
                    });
                    particles.remove_runtime_emitter(guid);
                    particles.append_runtime_emitter(guid, config, pos, true);
                    self.particle_renderer = None;
                }
                self.console.runtime.print(format!("{name} {guid}"));
            }
            "enemycount" | "totals" => {
                use std::io::Write;
                let game = self.script_runtime.as_mut().context("No game")?;
                let counts = cmd == "enemycount";
                let lines = game.console_scene_report(counts);
                let scene_handle = game.world_state.sequence.current_scene;
                if let Some(name) = args.first() {
                    ensure!(
                        !name.is_empty()
                            && name
                                .chars()
                                .all(|c| c.is_alphanumeric() || "_-. ".contains(c))
                            && !name.ends_with(['.', ' ']),
                        "Expected a file name"
                    );
                    let mut file = std::fs::File::create_new(self.game_data.join(name))?;
                    if let Some((_, location)) = self.current_chronicle_context() {
                        writeln!(file, "Level : {location}")?;
                        writeln!(
                            file,
                            "Scene : {}\n",
                            self.script_sequence_string(scene_handle)
                        )?;
                    }
                    for line in &lines {
                        writeln!(file, "{line}")?;
                    }
                    self.console
                        .runtime
                        .print(format!("Report saved to {name}"));
                }
                if !counts || args.is_empty() {
                    let skip = if counts {
                        0
                    } else {
                        lines.len().saturating_sub(3)
                    };
                    for line in lines.into_iter().skip(skip) {
                        self.console.runtime.print(line);
                    }
                }
            }
            "statustest" => {}
            "camtest" => {
                if first()?.eq_ignore_ascii_case("side") {
                    self.console.camera_side = !self.console.camera_side;
                    self.console.runtime.print(format!(
                        "Camera side is now: {}",
                        u8::from(self.console.camera_side)
                    ));
                } else {
                    let [shot, angle, distance, ..] = args else {
                        bail!("Expected camtest <shot> <angle> <distance>")
                    };
                    let (shot, angle, distance) =
                        (shot.parse()?, angle.parse()?, distance.parse()?);
                    let game = self.script_runtime.as_ref().context("No game")?;
                    let id = game.current_player_guid();
                    let other = game
                        .world_state
                        .actors
                        .keys()
                        .copied()
                        .find(|&guid| {
                            guid != id
                                && game.thing_belongs_to_current_location(guid)
                                && game.thing_position(guid).is_some()
                        })
                        .unwrap_or(0);
                    self.setup_cutscene_camera(id, other);
                    self.set_cutscene_camera_shot(
                        shot,
                        angle,
                        distance,
                        self.console.camera_side,
                        500,
                    );
                }
            }

            "ping" | "netstat" => bail!("No multiplayer session"),
            "shell" => {
                let id = self
                    .script_runtime
                    .as_ref()
                    .context("No player")?
                    .current_player_guid();
                if args.is_empty() || first()? == "off" {
                    self.clear_runtime_model_shell(id);
                } else {
                    let alpha = args
                        .get(1)
                        .map(|v| v.parse())
                        .transpose()?
                        .unwrap_or(1.0f32);
                    ensure!((0.0..=1.).contains(&alpha), "Invalid alpha");
                    self.set_runtime_model_shell(
                        id,
                        first()?.into(),
                        0,
                        alpha,
                        alpha,
                        0.,
                        re_core::clock::now(),
                    );
                }
            }
            "throwgib" => {
                let template = first()?;
                let metadata = self
                    .render_build_cache
                    .thing_template_metadata(&self.provider, template)?
                    .context("Unknown gib template")?;
                let game = self.script_runtime.as_mut().context("No game")?;
                let id = game.current_player_guid();
                let animation = self.scene_plan.as_ref().and_then(|plan| {
                    plan.drawables
                        .iter()
                        .filter(|d| d.thing_guid == id as u32)
                        .find_map(|d| d.animation.as_ref())
                });
                let bone = animation.and_then(|anim| {
                    anim.tags
                        .iter()
                        .find(|tag| tag.tag_id == Some(19))
                        .map(|tag| tag.bone_index as usize)
                        .or_else(|| {
                            (!anim.bones.is_empty())
                                .then(|| game.next_random_i15() as usize % anim.bones.len())
                        })
                });
                let pos = bone
                    .and_then(|bone| {
                        self.scene_renderer
                            .as_mut()?
                            .model_bone_world_matrix_for_thing_guid(id as u32, bone)
                    })
                    .map(|matrix| re_scene::mat34_transform_point(matrix, [0.; 3]))
                    .or_else(|| game.thing_position(id))
                    .context("Missing player position")?;
                let report = game.spawn_unowned_nex_thing(id, template, pos, [0.; 3]);
                let guid = report.projectile_guid.context("Cannot spawn gib")?;
                self.apply_script_render_updates(&report.render_updates);
                if let Some(game) = self.script_runtime.as_mut()
                    && game
                        .world_state
                        .thing(guid)
                        .is_some_and(|t| t.move_type == 3)
                {
                    let mut direction = glam::Vec3::from_array(std::array::from_fn(|_| {
                        game.next_game_random_unit() * 2. - 1.
                    }))
                    .normalize_or_zero();
                    direction.z = direction.z.abs();
                    let base =
                        glam::Vec3::from_array(metadata.linear_velocity_bits.map(f32::from_bits));
                    let velocity = (base + direction * 20.).to_array();
                    game.seed_thing_velocity(guid, velocity);
                    if let Some(stats) = self
                        .render_build_cache
                        .projectile_template_combat_stats(&self.provider, template)?
                    {
                        if let Some(thing) = game.world_state.things.get_mut(&guid) {
                            thing.owner_guid = Some(id);
                        }
                        game.seed_thing_physics_flags(guid, stats.physics_flags as i32);
                        let source = WindowProjectileSource::from_script_template(
                            id,
                            template.to_owned(),
                            stats,
                        );
                        self.track_projectile(
                            source,
                            guid,
                            pos,
                            velocity,
                            direction.to_array(),
                            re_core::clock::now(),
                        );
                    }
                }
            }
            "roomtype" => {
                let audio = self.audio.as_mut().context("Audio is disabled")?;
                if !args.is_empty() {
                    let room = first()?.parse::<u8>()?;
                    ensure!(room <= 25, "Expected 0..25");
                    audio.set_room_type(room);
                }
                self.console
                    .runtime
                    .print(format!("roomtype {}", audio.room_type()));
            }
            _ => {
                let game = self.script_runtime.as_mut().context("No game")?;
                let (text, effects) = game.console_gameplay(cmd, args)?;
                self.apply_window_script_effects(cmd, effects);
                self.console.runtime.print(text);
            }
        }
        Ok(())
    }
}

#[cfg(all(test, target_os = "windows"))]
impl WindowShell {
    pub(crate) fn check_console_roundtrip(&mut self) -> Result<()> {
        let shell = self;
        shell.toggle_window_console();
        let skin = shell
            .console
            .skin
            .as_ref()
            .context("Missing console skin")?;
        assert_eq!(skin.edit, [192., 466., 256., 14.]);
        assert!(!skin.background.is_empty());
        let gold = shell.script_runtime.as_ref().unwrap().current_player_gold();
        shell.execute_window_console_line("CaSh 35");
        shell.execute_window_console_line("cash 35");
        assert_eq!(
            shell.script_runtime.as_ref().unwrap().current_player_gold(),
            35
        );
        shell.run_game_command("dropcash", &["37".into()])?;
        let game = shell.script_runtime.as_ref().unwrap();
        assert_eq!(game.current_player_gold(), 35);
        let bag = game
            .world_state
            .things
            .values()
            .find(|thing| {
                thing.item_charges == 37
                    && game
                        .thing_template_name(thing.guid)
                        .is_some_and(|name| name.eq_ignore_ascii_case("GoldBag"))
            })
            .context("No gold bag")?
            .guid;
        let player = game.current_player_guid();
        let effects = shell
            .script_runtime
            .as_mut()
            .unwrap()
            .pickup_world_item(bag, player);
        shell.apply_window_script_effects("pickup", effects);
        assert_eq!(
            shell.script_runtime.as_ref().unwrap().current_player_gold(),
            72
        );
        shell.execute_window_console_line(&format!("cash {gold}"));
        shell.execute_window_console_line("pause");
        assert!(shell.pause_requested);
        shell.execute_window_console_line("resume");
        assert!(!shell.pause_requested);
        shell.execute_window_console_line("pack");
        let id = shell.script_runtime.as_ref().unwrap().current_player_guid();
        for (line, frozen) in [("freeze", true), ("freeze", true), ("freeze off", false)] {
            shell.execute_window_console_line(line);
            assert_eq!(
                shell.script_runtime.as_ref().unwrap().world_state.things[&id].animations_frozen,
                frozen
            );
        }
        assert!(!shell.pause_requested);
        shell.run_game_command("speed", &["2".into()])?;
        assert!(
            shell
                .script_runtime
                .as_ref()
                .unwrap()
                .actor_move_speed_multiplier(id)
                > 1.
        );
        shell.run_game_command("speed", &["0".into()])?;
        assert_eq!(
            shell
                .script_runtime
                .as_ref()
                .unwrap()
                .actor_move_speed_multiplier(id),
            1.
        );
        let xp = shell.script_runtime.as_ref().unwrap().world_state.players[&id].unspent_experience;
        shell.execute_window_console_line("xp 40");
        assert_eq!(
            shell.script_runtime.as_ref().unwrap().world_state.players[&id].unspent_experience,
            xp + 40
        );
        shell.execute_window_console_line("god 1");
        let hp = shell.script_runtime.as_ref().unwrap().world_state.actors[&id].health_bits;
        shell.execute_window_console_line("damageme 2");
        assert_eq!(
            shell.script_runtime.as_ref().unwrap().world_state.actors[&id].health_bits,
            hp
        );
        shell.execute_window_console_line("god 0");
        shell.execute_window_console_line("setchronflag 42");
        shell.execute_window_console_line("getchronflag 42");
        assert_eq!(
            shell.console.runtime.output().last().unwrap().text,
            "flag 42 1"
        );
        shell.execute_window_console_line("clearchronflag 42");
        shell.execute_window_console_line("timescale 0.5");
        assert_eq!(re_core::clock::time_scale(), 0.5);
        shell.execute_window_console_line("timescale 1");
        shell.run_game_command("aura", &["Test aura".into()])?;
        for session in &shell.script_runtime.as_ref().unwrap().sessions {
            assert_eq!(
                session.session.script_runtime.host().actor_aura(id),
                "Test aura"
            );
        }
        shell.run_game_command("throwgib", &["gib_4_0".into()])?;
        let gib = shell
            .combat
            .active_projectiles
            .last()
            .context("No gib in flight")?;
        assert_eq!(gib.source.attacker_guid(), id);
        assert!(gib.expires_at.is_some());
        let start = gib.position;
        shell.advance_active_projectiles(0.016);
        assert!(
            shell
                .combat
                .active_projectiles
                .last()
                .is_none_or(|g| g.position != start)
        );

        shell.toggle_window_console();

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_commands_and_history() {
        let mut shell = WindowShell::default();
        for line in [
            "maxfps 90.5",
            "particles off",
            "framerate 2",
            "heads off",
            "particles",
            "heads",
            "echo \"hello world\"",
        ] {
            shell.execute_window_console_line(line);
        }
        assert_eq!(shell.console.max_fps, 90.5);
        assert!(shell.console.hide_particles && shell.console.hide_heads && shell.console.show_fps);
        assert_eq!(
            shell.console.runtime.output().last().unwrap().text,
            "hello world"
        );
        shell.navigate_console_history(-1);
        assert_eq!(shell.console.input, "echo \"hello world\"");
        shell.execute_window_console_line("maxfps NaN");
        assert_eq!(shell.console.max_fps, 90.5);
        shell.execute_window_console_line("maxfps");
        assert_eq!(shell.console.max_fps, 0.);
        shell.execute_window_console_line("clear");
        assert!(shell.console.runtime.output().is_empty());
    }
}
