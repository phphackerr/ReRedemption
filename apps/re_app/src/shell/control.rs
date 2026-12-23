use crate::*;

/// A shell that fades in, then out again, and gives way to none but its betters.
const SHELL_COMES_AND_GOES: u32 = 0x5000;

impl WindowShell {
    /// Selects the first of the player's disciplines named in `names`, with its sound.
    pub(crate) fn select_current_player_named_discipline(&mut self, names: &[&str]) -> bool {
        let Some(script_runtime) = &mut self.script_runtime else {
            return false;
        };
        let actor_guid = script_runtime.current_player_guid();
        if actor_guid == 0 {
            return false;
        }
        let selected = script_runtime.select_actor_named_discipline(actor_guid, names);
        if selected {
            self.consume_ui_foley_rng("disciplineselect");
            self.console.runtime.print(format!(
                "discipline_select actor={actor_guid} name={}",
                names.join("|")
            ));
        }
        selected
    }

    pub(crate) fn select_current_player_discipline_slot(&mut self, slot: i32) -> bool {
        let Some(script_runtime) = &mut self.script_runtime else {
            return false;
        };
        let actor_guid = script_runtime.current_player_guid();
        if actor_guid == 0 {
            return false;
        }
        let selected = script_runtime.select_actor_discipline_slot(actor_guid, slot);
        if selected {
            self.console.runtime.print(format!(
                "discipline_slot_select actor={} slot={}",
                actor_guid, slot
            ));
        }
        selected
    }

    pub(crate) fn handle_console_keyboard(
        &mut self,
        event_loop: &ActiveEventLoop,
        event: &KeyEvent,
    ) -> bool {
        let code = match event.physical_key {
            PhysicalKey::Code(code) => Some(code),
            _ => None,
        };
        if event.state == ElementState::Pressed && code == Some(KeyCode::Backquote) {
            if event.repeat {
                return true;
            }
            self.toggle_window_console();
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        if !self.console.active {
            return false;
        }
        if event.state != ElementState::Pressed {
            return true;
        }

        match code {
            Some(KeyCode::Escape) => {
                self.console.active = false;
                self.console.history_cursor = None;
                self.sync_console_text_input();
                self.update_window_title();
            }
            Some(KeyCode::Enter) | Some(KeyCode::NumpadEnter) => {
                let input = std::mem::take(&mut self.console.input);
                self.console.history_cursor = None;
                if self.execute_window_console_line(&input) == WindowConsoleAction::Exit {
                    event_loop.exit();
                }
            }
            Some(KeyCode::Backspace) => {
                self.console.input.pop();
                self.console.history_cursor = None;
                self.update_window_title();
            }
            Some(KeyCode::Delete) => {
                self.console.input.clear();
                self.console.history_cursor = None;
                self.update_window_title();
            }
            Some(KeyCode::PageUp) => {
                self.console.scroll = (self.console.scroll + 6)
                    .min(self.console.runtime.output().len().saturating_sub(1));
            }
            Some(KeyCode::PageDown) => {
                self.console.scroll = self.console.scroll.saturating_sub(6);
            }
            Some(KeyCode::Tab) => {
                let prefix = self.console.input.to_ascii_lowercase();
                let matches: Vec<_> = window_console_help_line()
                    .split_whitespace()
                    .filter(|s| s.starts_with(&prefix))
                    .map(str::to_owned)
                    .collect();
                if matches.len() == 1 {
                    self.console.input = format!("{} ", matches[0]);
                } else if !matches.is_empty() {
                    for chunk in matches.chunks(3) {
                        self.console.runtime.print(chunk.join(" "));
                    }
                }
            }
            Some(KeyCode::ArrowUp) => {
                self.navigate_console_history(-1);
            }
            Some(KeyCode::ArrowDown) => {
                self.navigate_console_history(1);
            }
            _ => {
                if let Some(text) = &event.text {
                    self.commit_console_text(event_loop, text);
                }
            }
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        true
    }

    pub(crate) fn handle_console_ime(&mut self, event_loop: &ActiveEventLoop, event: Ime) -> bool {
        if !self.console.active {
            return false;
        }
        match event {
            Ime::Commit(text) => self.commit_console_text(event_loop, &text),
            Ime::Enabled | Ime::Preedit(_, _) | Ime::Disabled => {}
        }
        true
    }

    pub(crate) fn commit_console_text(&mut self, event_loop: &ActiveEventLoop, text: &str) {
        let mut submitted = false;
        for ch in text.chars() {
            match ch {
                '\r' | '\n' => {
                    if !submitted {
                        let input = std::mem::take(&mut self.console.input);
                        self.console.history_cursor = None;
                        if self.execute_window_console_line(&input) == WindowConsoleAction::Exit {
                            event_loop.exit();
                        }
                        submitted = true;
                    }
                }
                ch if ch.is_control() => {}
                ch => {
                    self.console.input.push(ch);
                    self.console.history_cursor = None;
                    submitted = false;
                }
            }
        }
        self.sync_console_text_input();
        self.update_window_title();
    }

    pub(crate) fn navigate_console_history(&mut self, direction: i32) {
        let len = self.console.runtime.history().len();
        if len == 0 {
            return;
        }
        let next = match (self.console.history_cursor, direction.cmp(&0)) {
            (None, std::cmp::Ordering::Less) => Some(len - 1),
            (None, std::cmp::Ordering::Greater) => None,
            (Some(index), std::cmp::Ordering::Less) => Some(index.saturating_sub(1)),
            (Some(index), std::cmp::Ordering::Greater) if index + 1 < len => Some(index + 1),
            (Some(_), std::cmp::Ordering::Greater) => None,
            (cursor, _) => cursor,
        };
        let input = next
            .and_then(|index| self.console.runtime.history().get(index).cloned())
            .unwrap_or_default();
        self.console.history_cursor = next;
        self.console.input = input;
        self.update_window_title();
    }

    pub(crate) fn poll_stdin_console_commands(&mut self, event_loop: &ActiveEventLoop) -> bool {
        loop {
            let line = match self.command_rx.as_ref().map(Receiver::try_recv) {
                Some(Ok(line)) => line,
                Some(Err(TryRecvError::Empty)) | None => return false,
                Some(Err(TryRecvError::Disconnected)) => {
                    self.command_rx = None;
                    return false;
                }
            };
            if self.execute_window_console_line(&line) == WindowConsoleAction::Exit {
                event_loop.exit();
                return true;
            }
        }
    }

    pub(crate) fn execute_window_console_line(&mut self, line: &str) -> WindowConsoleAction {
        self.console.scroll = 0;
        let input = line.trim();
        let Some(parsed) = re_game::parse_console_line(input) else {
            return WindowConsoleAction::Continue;
        };

        let action = match parsed.command.as_str() {
            "commands" | "help" => {
                self.console.runtime.record_input_line(input);
                let names = window_console_help_line();
                let prefix = parsed
                    .args
                    .first()
                    .map(|s| s.to_ascii_lowercase())
                    .unwrap_or_default();
                for group in names
                    .split_whitespace()
                    .filter(|n| n.starts_with(&prefix))
                    .collect::<Vec<_>>()
                    .chunks(3)
                {
                    self.console.runtime.print(group.join(" "));
                }
                WindowConsoleAction::Continue
            }
            "map" | "changescene" | "loadscene" => {
                self.console.runtime.record_input_line(input);
                match parsed.args.first() {
                    Some(scene) => {
                        self.console_load_request(WindowLoadRequest::Scene(scene.clone()))
                    }
                    None => self
                        .console
                        .runtime
                        .print_error("usage: map <scene.nsd|scene>"),
                }
                WindowConsoleAction::Continue
            }
            "level" | "loadlevel" => {
                self.console.runtime.record_input_line(input);
                match parsed.args.first() {
                    Some(level) => {
                        self.console_load_request(WindowLoadRequest::Level(level.clone()))
                    }
                    None => self
                        .console
                        .runtime
                        .print_error("usage: level <level.nil|level>"),
                }
                WindowConsoleAction::Continue
            }
            "chronicle" | "loadchronicle" | "changechronicle" => {
                self.console.runtime.record_input_line(input);
                match parsed.args.first() {
                    Some(chronicle) => self.console_load_request(WindowLoadRequest::Chronicle {
                        chronicle: chronicle.clone(),
                        location: parsed.args.get(1).cloned(),
                        entrance: None,
                    }),
                    None => self
                        .console
                        .runtime
                        .print_error("usage: chronicle <chronicle.nsc|chronicle> [location]"),
                }
                WindowConsoleAction::Continue
            }
            "reload" => {
                self.console.runtime.record_input_line(input);
                match self.current_request.clone() {
                    Some(request) => self.console_load_request(request),
                    None => self
                        .console
                        .runtime
                        .print_error("no load request available"),
                }
                WindowConsoleAction::Continue
            }
            "scene" => {
                self.console.runtime.record_input_line(input);
                self.console.runtime.print(format!(
                    "scene={} request={}",
                    self.scene_path.as_deref().unwrap_or("<none>"),
                    self.current_request
                        .as_ref()
                        .map(WindowLoadRequest::label)
                        .unwrap_or_else(|| "<none>".to_owned())
                ));
                WindowConsoleAction::Continue
            }
            "whereis" => {
                self.console.runtime.record_input_line(input);
                self.console_print_camera();
                WindowConsoleAction::Continue
            }
            "exits" | "routes" => {
                self.console.runtime.record_input_line(input);
                self.console_exits();
                WindowConsoleAction::Continue
            }
            "scripts" => {
                self.console.runtime.record_input_line(input);
                self.console_scripts();
                WindowConsoleAction::Continue
            }
            "quest" | "quests" => {
                self.console.runtime.record_input_line(input);
                self.quest_open = !self.quest_open;
                self.console
                    .runtime
                    .print(format!("quest_pane={}", self.quest_open));
                WindowConsoleAction::Continue
            }
            "near" => {
                self.console.runtime.record_input_line(input);
                self.console_near(parsed.args.first().map(String::as_str));
                WindowConsoleAction::Continue
            }
            "interact" | "use" => {
                self.console.runtime.record_input_line(input);
                let radius = parsed
                    .args
                    .first()
                    .and_then(|value| parse_console_f32(value, "radius").ok())
                    .unwrap_or(DEFAULT_INTERACTION_RADIUS);
                self.activate_nearest_interaction(radius);
                WindowConsoleAction::Continue
            }
            "inventory" | "items" => {
                self.console.runtime.record_input_line(input);
                self.console_inventory();
                WindowConsoleAction::Continue
            }
            "wear" => {
                self.console.runtime.record_input_line(input);
                self.console_set_item_worn(parsed.args.first().map(String::as_str), true);
                WindowConsoleAction::Continue
            }
            "unwear" | "unworn" => {
                self.console.runtime.record_input_line(input);
                self.console_set_item_worn(parsed.args.first().map(String::as_str), false);
                WindowConsoleAction::Continue
            }
            "useitem" => {
                self.console.runtime.record_input_line(input);
                self.console_use_item(parsed.args.first().map(String::as_str));
                WindowConsoleAction::Continue
            }
            "health" => {
                self.console.runtime.record_input_line(input);
                self.console_health();
                WindowConsoleAction::Continue
            }
            "player" => {
                self.console.runtime.record_input_line(input);
                self.console_player(parsed.args.first().map(String::as_str));
                WindowConsoleAction::Continue
            }
            "noclip" => {
                self.console.runtime.record_input_line(input);
                self.console_noclip(parsed.args.first().map(String::as_str));
                WindowConsoleAction::Continue
            }
            "cam_speed" => {
                self.console.runtime.record_input_line(input);
                self.console_camera_speed(parsed.args.first().map(String::as_str));
                WindowConsoleAction::Continue
            }
            "teleport" | "tp" | "jump" if parsed.command != "jump" || parsed.args.len() == 3 => {
                self.console.runtime.record_input_line(input);
                self.console_teleport(&parsed.args);
                WindowConsoleAction::Continue
            }
            "lookat" => {
                self.console.runtime.record_input_line(input);
                self.console_look_at(&parsed.args);
                WindowConsoleAction::Continue
            }
            "gamma" => {
                self.console.runtime.record_input_line(input);
                self.console_gamma(parsed.args.first().map(String::as_str));
                WindowConsoleAction::Continue
            }
            "fog"
                if !parsed
                    .args
                    .first()
                    .is_some_and(|v| v.parse::<u32>().is_ok()) =>
            {
                self.console.runtime.record_input_line(input);
                self.console_fog(parsed.args.first().map(String::as_str));
                WindowConsoleAction::Continue
            }
            "gammaramp" => {
                self.console.runtime.record_input_line(input);
                self.console_gamma_ramp(parsed.args.first().map(String::as_str));
                WindowConsoleAction::Continue
            }
            "layer" => {
                self.console.runtime.record_input_line(input);
                self.console_layer(&parsed.args);
                WindowConsoleAction::Continue
            }
            "stats" => {
                self.console.runtime.record_input_line(input);
                self.console_stats();
                WindowConsoleAction::Continue
            }
            "perf" | "profile" => {
                self.console.runtime.record_input_line(input);
                self.console_perf(parsed.args.first().map(String::as_str));
                WindowConsoleAction::Continue
            }
            "quit" | "exit" => {
                self.console.runtime.record_input_line(input);
                self.console.runtime.print("quitting");
                WindowConsoleAction::Exit
            }
            cmd if re_game::CONSOLE_COMMANDS.iter().any(|s| s.name == cmd) && cmd != "echo" => {
                self.console.runtime.record_input_line(input);
                if let Err(e) = self.run_game_command(cmd, &parsed.args) {
                    self.console.runtime.print_error(format!("{cmd}: {e}"));
                }
                WindowConsoleAction::Continue
            }
            _ => {
                self.console.runtime.execute_line(input);
                WindowConsoleAction::Continue
            }
        };

        self.emit_pending_console_output();
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        action
    }

    /// Loads what the player picked, with no fades left over. The game's own scene changes keep
    /// them: a scene left in the dark opens in the dark, until a script lights it up.
    pub(crate) fn console_load_request(&mut self, request: WindowLoadRequest) {
        if let (Some(renderer), Some(scene_renderer)) = (&self.renderer, &mut self.scene_renderer) {
            scene_renderer.set_screen_effects(renderer.queue(), Default::default());
        }
        self.console_load_request_with_end_scene(request, None);
    }

    pub(crate) fn console_load_request_with_end_scene(
        &mut self,
        request: WindowLoadRequest,
        exit_num: Option<i32>,
    ) {
        if let Err(error) = self.try_scene_request(request, exit_num, None) {
            self.console.runtime.print_error(format!("{error:#}"));
        }
    }

    pub(crate) fn try_scene_request(
        &mut self,
        request: WindowLoadRequest,
        exit_num: Option<i32>,
        save: Option<(
            &re_game::sim::save::SaveGame,
            SequenceExitState,
            PersistentRpgState,
        )>,
    ) -> Result<()> {
        anyhow::ensure!(self.renderer.is_some(), "renderer is not ready yet");
        let console_switches = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::console_switches)
            .unwrap_or_default();
        if self.loading_ahead.as_ref().is_none_or(|a| !a.ready()) {
            self.show_loading_plate();
        }
        let loaded_ahead = self.take_loaded_ahead(&request);
        self.collect_static_scene_preload_results();
        let restored = save.is_some();
        if let Some(chronicle) = request.chronicle() {
            let chronicle = chronicle.to_owned();
            self.read_chronicle_strings(&chronicle);
        }
        if save.is_none() {
            self.run_end_scene_callbacks(exit_num.unwrap_or(-1));
            self.remember_departure(&request);
            if let Some(script_runtime) = &self.script_runtime {
                self.persistent_rpg_state
                    .capture_from_runtime(script_runtime);
            }
            self.carry_player_inventory();
            // Only the party goes on into another chronicle. What scripts remember, the
            // journal, the exits, the portals and the places seen stay with the one left.
            let left = self.current_request.as_ref().and_then(|r| r.chronicle());
            if let (Some(left), Some(entered)) = (left, request.chronicle())
                && asset_stem_key(left) != asset_stem_key(entered)
            {
                self.sequence_exit_state = SequenceExitState::default();
                self.persistent_rpg_state.forget_quests();
                self.thing_guid_tables.clear();
            }
        }
        let screen_effects = self
            .scene_renderer
            .as_ref()
            .map(|scene_renderer| scene_renderer.screen_effects().carried_into_next_scene())
            .unwrap_or_default();
        let departed = if save.is_none() {
            self.take_shown_scene()
        } else {
            None
        };
        let renderer = SceneGpu::of(self.renderer.as_ref().expect("renderer checked above"));
        let request_label = request.label();
        let load_start = Instant::now();
        let loaded = loaded_ahead.unwrap_or_else(|| {
            load_window_request_pipeline(
                &self.provider,
                &request,
                &renderer,
                &mut self.static_scene_cache,
                &mut self.bitmap_cache,
                &mut self.particle_texture_cache,
                &mut self.render_build_cache,
                &mut self.particle_fx_plan_cache,
                &mut self.particle_runtime_config_cache,
                &mut self.codex_runtime_template,
                self.game_fast_random.clone(),
                save.as_ref().map_or(&self.sequence_exit_state, |s| &s.1),
                save.as_ref().map_or(&self.persistent_rpg_state, |s| &s.2),
                if save.is_some() {
                    None
                } else {
                    self.pending_teleporter_arrival
                },
                &mut SceneGuidContext::new(
                    match save.as_ref() {
                        Some((snapshot, ..)) => Some((*snapshot, true)),
                        None => self.saves.loaded.as_ref().map(|snapshot| (snapshot, false)),
                    },
                    &mut self.thing_guid_tables,
                ),
            )
        });
        match loaded {
            Ok(mut loaded) => {
                if let Some(runtime) = loaded.script_runtime.as_mut() {
                    runtime.keep_console_switches(console_switches);
                }
                if let Some((snapshot, exits, mut progress)) = save {
                    let runtime = loaded
                        .script_runtime
                        .as_mut()
                        .context("Missing game runtime")?;
                    snapshot.restore(runtime)?;
                    let actor = &snapshot.campaign.party[snapshot.campaign.active];
                    if let Some(player) = &mut loaded.player {
                        player.health = actor.health;
                        player.max_health = actor.max_health;
                        let [x, y, z] = actor.position;
                        player.current_sector_index = player
                            .collision
                            .floor_at_xy_near(x, y, z, 96., 512.)
                            .and_then(|hit| hit.sector_index);
                    }
                    progress.capture_from_runtime(runtime);
                    progress.saved_inventory = None;
                    self.persistent_rpg_state = progress;
                    self.sequence_exit_state = exits;
                    self.quest_flash_started_at = None;
                    self.pending_teleporter_arrival = None;
                    self.game_control = Default::default();
                    self.desktop_input.keys.clear();
                } else if let Some(snapshot) = self.saves.loaded.as_ref()
                    && let Some(runtime) = loaded.script_runtime.as_mut()
                    && let WindowLoadRequest::Chronicle {
                        chronicle,
                        location: Some(location),
                        ..
                    } = &loaded.resolved_request
                    && asset_stem_key(chronicle) == asset_stem_key(&snapshot.campaign.chronicle)
                    && let Err(error) = snapshot.restore_location(runtime, location)
                {
                    self.console
                        .runtime
                        .print_error(format!("Restoring {location} failed: {error:#}"));
                }
                let resolved_request = loaded.resolved_request.clone();
                let teleporter_arrival_target = loaded.teleporter_arrival_target;
                self.camera = loaded
                    .scene_upload
                    .as_ref()
                    .map(|upload| default_window_camera(upload, loaded.scene_bounds));
                self.scene_renderer = loaded.scene_renderer;
                self.scene_plan = loaded.scene_plan;
                self.removed_dynamic_model_guids.clear();
                self.dynamic_model_attachments.clear();
                self.thing_lights.clear();
                self.surface_marks.clear();
                self.scene_upload = loaded.scene_upload;
                self.scene_bounds = loaded.scene_bounds;
                self.particle_renderer = loaded.particle_renderer;
                self.particle_runtime = loaded.particle_runtime;
                self.script_runtime = loaded.script_runtime;
                if let Some(audio) = &mut self.audio {
                    audio.stop_read_text();
                    audio.stop_music();
                    audio.stop_ambient();
                    audio.stop_scene_environment_sounds();
                    if let Some(name) = loaded.music_name.as_deref()
                        && let Err(error) = audio.start_music(&self.provider, name, 1.0)
                    {
                        eprintln!("audio_scene_music failed sound={name}: {error:#}");
                    }
                    if let Some(name) = loaded.ambient_sound_name.as_deref()
                        && let Err(error) = audio.start_ambient(&self.provider, name, 1.0)
                    {
                        eprintln!("audio_scene_ambient failed sound={name}: {error:#}");
                    }
                }
                self.clear_moving_foley();
                self.read_text = None;
                self.read_text_script_guid = 0;
                self.read_text_owner_guid = 0;
                self.hide_buy_sell();
                self.scene_sector_sounds = loaded.sector_sounds;
                self.scene_point_sounds = loaded.point_sounds;
                // What the last scene's actors were doing goes before the new scene's opening
                // script puts its own actions on show.
                self.combat = WindowCombatState::default();
                self.active_discipline_casts.clear();
                self.discipline_cooldowns.clear();
                self.player = loaded.player;
                if let (Some(renderer), Some(scene_renderer)) =
                    (&self.renderer, &mut self.scene_renderer)
                {
                    scene_renderer.set_screen_effects(renderer.queue(), screen_effects);
                }
                // The scene's animations are timed from here. What the opening script plays has to
                // start by the new scene's clock: by the last one's it would stand in its bind
                // pose for as long as that scene had lasted.
                self.animation_start = Some(re_core::clock::now());
                self.sync_initial_script_render_state();
                self.sync_player_controller_to_initial_script_transform();
                if let Some(script_runtime) = &self.script_runtime {
                    self.sequence_exit_state
                        .apply_script_runtime(script_runtime);
                }
                if let (Some(pending), Some(target)) =
                    (self.pending_teleporter_arrival, teleporter_arrival_target)
                    && pending.destination_guid == target.destination_guid
                    && let Some(endpoint) = self
                        .sequence_exit_state
                        .teleporter_endpoints
                        .get(&target.destination_guid)
                        .cloned()
                {
                    let collision = self.player.as_ref().map(|player| player.collision.clone());
                    let (updates, current_player_position, finish_effects) = if let Some(runtime) =
                        &mut self.script_runtime
                    {
                        runtime.restore_persistent_teleporter_endpoint(&endpoint, target);
                        let updates = runtime.teleport_party_near_endpoint(
                            target.destination_guid,
                            pending.player_guid,
                            collision.as_ref(),
                        );
                        let current_player_position = runtime.thing_position(pending.player_guid);
                        let finish_effects = runtime
                            .finish_teleporter_arrival(target.destination_guid, pending.direction);
                        (updates, current_player_position, finish_effects)
                    } else {
                        (Vec::new(), None, ScriptEffects::default())
                    };
                    self.apply_script_render_updates(&updates);
                    if let (Some(player), Some(position)) =
                        (&mut self.player, current_player_position)
                    {
                        player.controller.position = position;
                    }
                    if finish_effects.new_world_commands != 0
                        || !finish_effects.render_updates.is_empty()
                        || !finish_effects.sequence_events.is_empty()
                    {
                        self.apply_window_script_effects(
                            "script_teleporter_finish",
                            finish_effects,
                        );
                    }
                    if let Some(script_runtime) = &self.script_runtime {
                        self.sequence_exit_state
                            .apply_script_runtime(script_runtime);
                    }
                    self.pending_teleporter_arrival = None;
                    self.console.runtime.print(format!(
                        "script_teleporter_arrival player={} destination={} moved_party={} position={:.1},{:.1},{:.1}",
                        pending.player_guid,
                        target.destination_guid,
                        updates.len().max(usize::from(current_player_position.is_some())),
                        target.position[0],
                        target.position[1],
                        target.position[2],
                    ));
                }
                self.current_request = Some(resolved_request);
                self.scene_path = Some(loaded.scene_path.clone());
                // Where the party has been stays on the map.
                if let Some((_, location)) = self.current_chronicle_context() {
                    let visible = re_scene::CHRONICLE_LOCATION_FLAG_MAP_VISIBLE;
                    let known = &self.sequence_exit_state.location_flags;
                    known.change(&location, visible, 0);
                }
                // The scripts remember what they open a scene with, and do not open it so again.
                // It is saved before that, to be opened in the same way when it is loaded.
                if !restored {
                    self.autosave();
                }
                self.begin_shown_scene();
                if let Some(camera) = &mut self.camera {
                    place_camera_behind_player(
                        camera,
                        self.player.as_ref(),
                        PLAYER_CAMERA_SCENE_START_DISTANCE,
                    );
                }
                self.sync_and_apply_player_visual_to_controller();
                self.seed_default_player_motion_if_unscripted();
                self.run_initial_script_events();
                self.start_scene_title();
                self.scene_just_loaded = true;
                self.schedule_neighbor_static_preloads();
                self.console.runtime.print(format!(
                    "loaded {} -> {} load_ms={:.1}",
                    request_label,
                    loaded.scene_path,
                    elapsed_ms(load_start)
                ));
                self.update_window_title();
                Ok(())
            }
            Err(error) => {
                if let Some(scene) = departed {
                    self.put_back_shown_scene(scene);
                }
                Err(error).with_context(|| format!("failed to load {request_label}"))
            }
        }
    }

    /// Takes the scene on screen away, to be put back if the next one fails to load. It is not
    /// kept for a later visit: its things have moved, turned and changed since it was built,
    /// and a scene is entered with everything where the scene file puts it.
    fn take_shown_scene(&mut self) -> Option<ShownScene> {
        Some(ShownScene {
            renderer: self.scene_renderer.take()?,
            upload: self.scene_upload.take(),
            bounds: self.scene_bounds.take(),
        })
    }

    fn put_back_shown_scene(&mut self, scene: ShownScene) {
        self.scene_renderer = Some(scene.renderer);
        self.scene_upload = scene.upload;
        self.scene_bounds = scene.bounds;
    }

    pub(crate) fn schedule_neighbor_static_preloads(&mut self) {
        let Some((chronicle_name, current_location)) = self.current_chronicle_context() else {
            self.static_scene_preload_queue.clear();
            self.static_scene_preload_keep.clear();
            self.static_scene_cache.clear();
            self.dispatch_static_scene_preload_schedule();
            return;
        };
        let Some(current_loaded_path) = self.scene_path.clone() else {
            return;
        };
        let Ok(chronicle) = re_scene::load_chronicle(&self.provider, &chronicle_name) else {
            return;
        };
        let current_key = asset_stem_key(&current_location);
        let mut keep = BTreeSet::from([current_loaded_path.clone()]);
        let mut targets = Vec::new();
        for exit in &chronicle.exits {
            let target_location = if asset_stem_key(&exit.from_location) == current_key {
                Some(exit.to_location.as_str())
            } else if exit.flags & re_scene::CHRONICLE_EXIT_FLAG_ONEWAY == 0
                && asset_stem_key(&exit.to_location) == current_key
            {
                Some(exit.from_location.as_str())
            } else {
                None
            };
            let Some(target_location) = target_location else {
                continue;
            };
            let Some(location) = chronicle
                .locations
                .iter()
                .find(|location| chronicle_location_matches(location, target_location))
            else {
                continue;
            };
            let scene_override = self.sequence_exit_state.changed_scene(&location.name);
            let loaded_path = loaded_path_for_window_chronicle_location(
                &self.provider,
                location,
                scene_override.as_deref(),
            );
            if !keep.insert(loaded_path.clone()) {
                continue;
            }
            // The scene takes its guids now, as it will when it loads, unless a save gives
            // them.
            let thing_guids = self.thing_guid_tables.get(&loaded_path).cloned();
            let saved = self.saves.loaded.as_ref().is_some_and(|save| {
                asset_stem_key(&save.campaign.chronicle) == asset_stem_key(&chronicle_name)
                    && save.scene_guids(&location.name).is_some()
            });
            let guid_counter = (thing_guids.is_none() && !saved)
                .then(|| {
                    self.codex_runtime_template
                        .as_ref()
                        .map(|runtime| runtime.host().thing_guids().clone())
                })
                .flatten();
            targets.push(WindowStaticScenePreloadTarget {
                chronicle: chronicle_name.clone(),
                location: location.name.clone(),
                scene_override,
                loaded_path,
                thing_guids,
                guid_counter,
                player_guid: self.persistent_rpg_state.leader_guid,
            });
        }
        self.static_scene_preload_keep = keep;
        self.static_scene_preload_queue = targets
            .into_iter()
            .filter(|target| {
                target.loaded_path != current_loaded_path
                    && !self.static_scene_cache.contains_key(&target.loaded_path)
            })
            .take(MAX_WINDOW_STATIC_SCENE_CACHE_ENTRIES)
            .collect();
        prune_static_scene_cache_to_budget(
            &mut self.static_scene_cache,
            &self.static_scene_preload_keep,
            &self.static_scene_preload_queue,
            self.console.max_scenes,
        );
        self.dispatch_static_scene_preload_schedule();
    }

    pub(crate) fn process_one_static_scene_preload(&mut self) {
        self.collect_static_scene_preload_results();
    }

    pub(crate) fn dispatch_static_scene_preload_schedule(&mut self) {
        self.static_scene_preload_generation = self.static_scene_preload_generation.wrapping_add(1);
        let Some(worker) = &self.static_scene_preload_worker else {
            return;
        };
        let _ = worker
            .command_tx
            .send(WindowStaticScenePreloadWorkerCommand::Schedule {
                generation: self.static_scene_preload_generation,
                targets: self.static_scene_preload_queue.iter().cloned().collect(),
            });
    }

    pub(crate) fn collect_static_scene_preload_results(&mut self) {
        loop {
            let Some(worker) = &self.static_scene_preload_worker else {
                return;
            };
            let result = match worker.result_rx.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.static_scene_preload_worker = None;
                    return;
                }
            };
            if result.generation != self.static_scene_preload_generation {
                continue;
            }
            let target = result.target;
            self.static_scene_preload_queue
                .retain(|queued| queued.loaded_path != target.loaded_path);
            match result.result {
                Ok((loaded_path, entry, timings)) => {
                    if target.guid_counter.is_some()
                        && !self.thing_guid_tables.contains_key(&loaded_path)
                    {
                        let mut guids = re_scene::templates::ThingGuids::default();
                        for &(index, guid) in &entry.thing_guids {
                            guids.insert(index, guid);
                        }
                        self.thing_guid_tables.insert(loaded_path.clone(), guids);
                    }
                    if self.scene_path.as_deref() != Some(loaded_path.as_str()) {
                        self.static_scene_cache.insert(loaded_path.clone(), entry);
                    }
                    prune_static_scene_cache_to_budget(
                        &mut self.static_scene_cache,
                        &self.static_scene_preload_keep,
                        &self.static_scene_preload_queue,
                        self.console.max_scenes,
                    );
                    println!(
                        "window_preload_static_scene path={} location={} status=loaded plan_ms={:.1} upload_ms={:.1} bitmaps_ms={:.1} gpu_resources_ms={:.1} scene_renderer_ms={:.1} total_ms={:.1} cache_entries={} queue={} thread=background",
                        loaded_path,
                        target.location,
                        timings.plan_ms,
                        timings.upload_ms,
                        timings.bitmaps_ms,
                        timings.gpu_resources_ms,
                        timings.scene_renderer_ms,
                        result.total_ms,
                        self.static_scene_cache.len(),
                        self.static_scene_preload_queue.len()
                    );
                }
                Err(error) => println!(
                    "window_preload_static_scene path={} location={} status=error error={} thread=background",
                    target.loaded_path, target.location, error
                ),
            }
        }
    }

    pub(crate) fn console_print_camera(&mut self) {
        let Some(camera) = &self.camera else {
            self.console.runtime.print_error("camera is not ready");
            return;
        };
        let eye = camera.eye_position();
        let forward = camera.forward_direction();
        self.console.runtime.print(format!(
            "scene={} eye={:.3},{:.3},{:.3} target={:.3},{:.3},{:.3} forward={:.4},{:.4},{:.4} yaw={:.4} pitch={:.4} distance={:.3} speed={:.3}",
            self.scene_path.as_deref().unwrap_or("<none>"),
            eye[0],
            eye[1],
            eye[2],
            camera.target[0],
            camera.target[1],
            camera.target[2],
            forward[0],
            forward[1],
            forward[2],
            camera.yaw_radians,
            camera.pitch_radians,
            camera.distance,
            camera.move_speed
        ));
        if let Some(player) = &self.player {
            self.console.runtime.print(format!(
                "player enabled={} noclip={} pos={:.3},{:.3},{:.3} eye={:.3},{:.3},{:.3} grounded={} collision_triangles={} walkable={} walls={}",
                player.enabled,
                player.noclip,
                player.controller.position[0],
                player.controller.position[1],
                player.controller.position[2],
                player.controller.eye_position()[0],
                player.controller.eye_position()[1],
                player.controller.eye_position()[2],
                player.controller.grounded,
                player.collision.triangle_count(),
                player.collision.walkable_triangle_count(),
                player.collision.wall_triangle_count()
            ));
        }
    }

    pub(crate) fn console_player(&mut self, value: Option<&str>) {
        let Some(player) = &mut self.player else {
            self.console
                .runtime
                .print_error("player controller is not ready");
            return;
        };
        let Some(value) = value else {
            self.console.runtime.print(format!(
                "player={} pos={:.3},{:.3},{:.3}",
                if player.enabled { "on" } else { "off" },
                player.controller.position[0],
                player.controller.position[1],
                player.controller.position[2]
            ));
            return;
        };
        let Some(enabled) = parse_console_bool_toggle(value, player.enabled) else {
            self.console
                .runtime
                .print_error("usage: player <on|off|toggle>");
            return;
        };
        player.enabled = enabled;
        let player_ref = self.player.as_ref();
        if let Some(camera) = &mut self.camera {
            sync_camera_to_player(camera, player_ref);
        }
        self.set_player_visual_hidden(!enabled);
        self.console.runtime.print(format!("player={enabled}"));
    }

    pub(crate) fn console_noclip(&mut self, value: Option<&str>) {
        let Some(player) = &mut self.player else {
            self.console
                .runtime
                .print_error("player controller is not ready");
            return;
        };
        let Some(value) = value else {
            self.console
                .runtime
                .print(format!("noclip={}", player.noclip));
            return;
        };
        let Some(enabled) = parse_console_bool_toggle(value, player.noclip) else {
            self.console
                .runtime
                .print_error("usage: noclip <on|off|toggle>");
            return;
        };
        player.noclip = enabled;
        self.console.runtime.print(format!("noclip={enabled}"));
    }

    pub(crate) fn console_scripts(&mut self) {
        let Some(script_runtime) = &self.script_runtime else {
            self.console
                .runtime
                .print_error("script runtime is not ready");
            return;
        };
        let world = &script_runtime.world_state;
        self.console.runtime.print(format!(
            "scripts sessions={} interactables={} applied_commands={} things={} actors={} players={} sounds={} materials={} current_scene={}:{}",
            script_runtime.sessions.len(),
            script_runtime.interactables().count(),
            world.applied_command_count,
            world.things.len(),
            world.actors.len(),
            world.players.len(),
            world.sounds.len(),
            world.materials.len(),
            self.script_sequence_string(world.sequence.current_location),
            self.script_sequence_string(world.sequence.current_scene),
        ));
        for session in &script_runtime.sessions {
            self.console.runtime.print(format!(
                "script_scene={} instances={} constructed={} callbacks={} captures={} interactables={} world_commands={}",
                session.scene_path,
                session.session.scene_runtime.instance_count(),
                session.session.scene_runtime.constructed_count(),
                session.session.scene_runtime.callback_count(),
                session.session.capture_count(),
                session.interactables.len(),
                session.session.script_runtime.host().world_commands().len()
            ));
        }
    }

    pub(crate) fn console_exits(&mut self) {
        let Some((chronicle_name, current_location)) = self.current_chronicle_context() else {
            self.console
                .runtime
                .print_error("current request is not a Chronicle location");
            return;
        };
        let chronicle_info = match re_scene::load_chronicle(&self.provider, &chronicle_name) {
            Ok(info) => info,
            Err(error) => {
                self.console.runtime.print_error(format!(
                    "failed to load Chronicle {chronicle_name}: {error:#}"
                ));
                return;
            }
        };
        let Some(location) = chronicle_info
            .locations
            .iter()
            .find(|location| chronicle_location_matches(location, &current_location))
        else {
            self.console.runtime.print_error(format!(
                "Chronicle {chronicle_name} has no location {current_location}"
            ));
            return;
        };

        let mut lines = Vec::new();
        let current_scene_override = self.sequence_exit_state.changed_scene(&location.name);
        let current_loaded_path = loaded_path_for_window_chronicle_location(
            &self.provider,
            location,
            current_scene_override.as_deref(),
        );
        lines.push(format!(
            "exits chronicle={} location={} path={} changed_scenes={} changed_exits={} open_exits={} closed_exits={}",
            chronicle_name,
            location.name,
            current_loaded_path,
            self.sequence_exit_state.changed_scenes.len(),
            self.sequence_exit_state.changed_exits.len(),
            self.sequence_exit_state.open_exits.len(),
            self.sequence_exit_state.closed_exits.len(),
        ));

        let current_key = asset_stem_key(&location.name);
        let mut direct_exit_nums = BTreeSet::new();
        for exit in chronicle_info
            .exits
            .iter()
            .filter(|exit| asset_stem_key(&exit.from_location) == current_key)
        {
            direct_exit_nums.insert(exit.exit_num);
            let default_target = (exit.to_location.clone(), exit.entrance_num);
            let changed_target = self.changed_exit_target(&location.name, exit.exit_num);
            let effective_target = changed_target.clone().unwrap_or(default_target.clone());
            let closed =
                self.is_chronicle_exit_closed(&chronicle_info, &location.name, exit.exit_num);
            let scene_path = self
                .chronicle_location_loaded_path(&chronicle_info, &effective_target.0)
                .unwrap_or_else(|| "<missing-location>".to_owned());
            lines.push(format!(
                "exit {} direct closed={} changed={} flags=0x{:08x} default={} entrance={} effective={} entrance={} scene={}",
                exit.exit_num,
                closed,
                changed_target.is_some(),
                exit.flags,
                default_target.0,
                default_target.1,
                effective_target.0,
                effective_target.1,
                scene_path,
            ));
        }

        for ((location_key, exit_num), (target_location, target_entrance)) in
            &self.sequence_exit_state.changed_exits
        {
            if location_key != &current_key || direct_exit_nums.contains(exit_num) {
                continue;
            }
            let closed = self.is_chronicle_exit_closed(&chronicle_info, &location.name, *exit_num);
            let scene_path = self
                .chronicle_location_loaded_path(&chronicle_info, target_location)
                .unwrap_or_else(|| "<missing-location>".to_owned());
            lines.push(format!(
                "exit {} changed_only closed={} effective={} entrance={} scene={}",
                exit_num, closed, target_location, target_entrance, scene_path,
            ));
        }

        let mut reverse_rows = BTreeSet::new();
        for exit in chronicle_info.exits.iter().filter(|exit| {
            exit.flags & re_scene::CHRONICLE_EXIT_FLAG_ONEWAY == 0
                && asset_stem_key(&exit.to_location) == current_key
        }) {
            if self.is_chronicle_exit_closed(&chronicle_info, &exit.from_location, exit.exit_num) {
                continue;
            }
            if !reverse_rows.insert((exit.entrance_num, exit.from_location.clone(), exit.exit_num))
            {
                continue;
            }
            let scene_path = self
                .chronicle_location_loaded_path(&chronicle_info, &exit.from_location)
                .unwrap_or_else(|| "<missing-location>".to_owned());
            lines.push(format!(
                "exit {} reverse closed=false flags=0x{:08x} source={} source_exit={} effective={} entrance={} scene={}",
                exit.entrance_num,
                exit.flags,
                exit.from_location,
                exit.exit_num,
                exit.from_location,
                exit.exit_num,
                scene_path,
            ));
        }

        if lines.len() == 1 {
            lines.push("exits none".to_owned());
        }
        for line in lines {
            self.console.runtime.print(line);
        }
    }

    pub(crate) fn chronicle_location_loaded_path(
        &self,
        chronicle_info: &re_scene::ChronicleInfo,
        location_name: &str,
    ) -> Option<String> {
        let location = chronicle_info
            .locations
            .iter()
            .find(|location| chronicle_location_matches(location, location_name))?;
        let scene_override = self.sequence_exit_state.changed_scene(&location.name);
        Some(loaded_path_for_window_chronicle_location(
            &self.provider,
            location,
            scene_override.as_deref(),
        ))
    }

    pub(crate) fn console_near(&mut self, radius: Option<&str>) {
        let radius = radius
            .and_then(|value| parse_console_f32(value, "radius").ok())
            .unwrap_or(DEFAULT_INTERACTION_RADIUS);
        let Some(position) = self.player_position_for_interaction() else {
            self.console
                .runtime
                .print_error("player/camera position is not ready");
            return;
        };
        let Some(script_runtime) = &self.script_runtime else {
            self.console
                .runtime
                .print_error("script runtime is not ready");
            return;
        };
        let hits = script_runtime
            .nearest_interactions(position, radius)
            .into_iter()
            .take(8)
            .collect::<Vec<_>>();
        if hits.is_empty() {
            self.console
                .runtime
                .print(format!("near radius={radius:.1} none"));
            return;
        }
        for hit in hits {
            let callbacks = hit
                .interactable
                .callbacks
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join(",");
            self.console.runtime.print(format!(
                "near distance={:.1} scene={} thing={} index={} class={} callbacks={} pos={:.1},{:.1},{:.1}",
                hit.distance,
                hit.interactable.scene_path,
                hit.interactable.thing_handle,
                hit.interactable.thing_index,
                hit.interactable.class_names.join("|"),
                callbacks,
                hit.interactable.position[0],
                hit.interactable.position[1],
                hit.interactable.position[2],
            ));
        }
    }

    pub(crate) fn activate_nearest_interaction(&mut self, radius: f32) {
        let Some(query) = self.interaction_query() else {
            self.console
                .runtime
                .print_error("player/camera position is not ready");
            self.emit_pending_console_output();
            return;
        };
        let (hit, report) = {
            let Some(script_runtime) = &mut self.script_runtime else {
                self.console
                    .runtime
                    .print_error("script runtime is not ready");
                self.emit_pending_console_output();
                return;
            };
            let Some(hit) = script_runtime.best_interaction(query, radius) else {
                let diagnostic = script_runtime.interaction_diagnostic(query, radius);
                self.console.runtime.print(diagnostic);
                self.emit_pending_console_output();
                return;
            };
            let report = script_runtime.activate_interactable(&hit.interactable);
            (hit, report)
        };
        self.apply_interaction_report(hit, report);
    }

    pub(crate) fn apply_interaction_report(
        &mut self,
        hit: InteractionHit,
        report: InteractionReport,
    ) {
        self.apply_interaction_report_with_label("interact", hit, report);
    }

    pub(crate) fn apply_entered_trigger_report(
        &mut self,
        hit: InteractionHit,
        report: InteractionReport,
    ) {
        self.apply_interaction_report_with_label("region_trigger", hit, report);
    }

    pub(crate) fn apply_interaction_report_with_label(
        &mut self,
        label: &str,
        hit: InteractionHit,
        report: InteractionReport,
    ) {
        let moved_drawables = self.apply_script_render_updates(&report.render_updates);
        self.console.runtime.print(format!(
            "{label} scene={} thing={} index={} class={} distance={:.1} callback={} invocations={} new_commands={} render_updates={} moved_drawables={}",
            hit.interactable.scene_path,
            hit.interactable.thing_handle,
            hit.interactable.thing_index,
            hit.interactable.class_names.join("|"),
            hit.distance,
            report.callback_name,
            report.invocations,
            report.new_world_commands,
            report.render_updates.len(),
            moved_drawables
        ));
        if report.invocations == 0 {
            self.console
                .runtime
                .print_error("interaction had no matching script callback/capture");
        }
        if report.new_world_commands != 0
            && let Some(script_runtime) = &self.script_runtime
        {
            self.sequence_exit_state
                .apply_script_runtime(script_runtime);
        }
        self.console_print_script_sequence_events(&report.sequence_events);
        self.apply_script_sequence_events(&report.sequence_events);
        self.emit_pending_console_output();
    }

    pub(crate) fn set_game_player_attack_target(
        &mut self,
        target_guid: i32,
        attack_mode: i32,
    ) -> Option<ScriptEffects> {
        let player_guid = self
            .script_runtime
            .as_ref()
            .map(|script_runtime| script_runtime.current_player_guid())
            .unwrap_or(0);
        self.combat
            .clear_pending_attack_if_target_differs(player_guid, target_guid);
        self.script_runtime.as_mut().and_then(|script_runtime| {
            script_runtime.set_player_attack_target(target_guid, attack_mode)
        })
    }

    /// Like [`Self::set_game_player_attack_target`], but the whole party switches to the
    /// target too.
    pub(crate) fn set_game_player_party_attack_target(
        &mut self,
        target_guid: i32,
        attack_mode: i32,
    ) -> Option<ScriptEffects> {
        let player_guid = self
            .script_runtime
            .as_ref()
            .map(|script_runtime| script_runtime.current_player_guid())
            .unwrap_or(0);
        self.combat
            .clear_pending_attack_if_target_differs(player_guid, target_guid);
        self.script_runtime.as_mut().and_then(|script_runtime| {
            script_runtime.set_player_party_attack_target(target_guid, attack_mode)
        })
    }

    /// Party members travelling with the leader stop what they are doing and follow again.
    pub(crate) fn recall_active_party(&mut self) {
        let recalled = self
            .script_runtime
            .as_mut()
            .map(GameRuntime::recall_active_party)
            .unwrap_or_default();
        for actor_guid in recalled {
            self.cancel_actor_discipline_cast(actor_guid, "party_recall");
            self.combat.clear_pending_attack(actor_guid);
        }
    }

    pub(crate) fn set_party_assist_attack_target(
        &mut self,
        event_actor_guid: i32,
        target_guid: i32,
    ) -> ScriptEffects {
        let Some(script_runtime) = &mut self.script_runtime else {
            return ScriptEffects::default();
        };
        let mut effects = ScriptEffects::default();
        script_runtime.set_party_attack_targets(
            event_actor_guid,
            target_guid,
            MOTION_SWORDSLASH,
            &mut effects,
        );
        effects
    }

    pub(crate) fn is_player_side_actor_guid(&self, actor_guid: i32) -> bool {
        self.script_runtime.as_ref().is_some_and(|script_runtime| {
            actor_guid == script_runtime.current_player_guid()
                || script_runtime.world_state.players.contains_key(&actor_guid)
        })
    }

    pub(crate) fn handle_right_click(&mut self, cursor: PhysicalPosition<f64>) {
        if self.console.active
            || !self
                .player
                .as_ref()
                .is_some_and(WindowPlayerState::can_accept_control)
        {
            return;
        }
        let Some((width, height)) = self.surface_size() else {
            return;
        };
        let Some(camera) = self.camera.as_ref() else {
            return;
        };
        let Some(collision) = self.player.as_ref().map(|player| &player.collision) else {
            return;
        };
        let Some(script_runtime) = self.script_runtime.as_ref() else {
            return;
        };
        let actor_guid = script_runtime.current_player_guid();
        if actor_guid == 0 {
            return;
        }
        if self.player_feeds() {
            self.order_ends_player_feeding();
            return;
        }
        let Some((discipline_flags, discipline_max_distance)) =
            script_runtime.selected_discipline_targeting(actor_guid)
        else {
            return;
        };
        let route = discipline_pointer_route(discipline_flags);
        let pick_actor = matches!(
            route,
            DisciplinePointerRoute::Area
                | DisciplinePointerRoute::Actor
                | DisciplinePointerRoute::ActorOrInventory
        );
        let pick_item = matches!(
            route,
            DisciplinePointerRoute::Area
                | DisciplinePointerRoute::Inventory
                | DisciplinePointerRoute::ActorOrInventory
        );
        let swinging_actors = self
            .combat
            .pending_attacks
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        let discipline_casting_actors = self
            .active_discipline_casts
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        let world_target = self.script_runtime.as_ref().and_then(|runtime| {
            runtime.screen_discipline_world_target(
                camera,
                collision,
                [cursor.x, cursor.y],
                width,
                height,
                pick_actor,
                pick_item,
                discipline_flags,
                discipline_max_distance,
                &swinging_actors,
                &discipline_casting_actors,
            )
        });
        let actor_target_guid = world_target
            .filter(|(_, _, kind)| {
                matches!(
                    kind,
                    re_game::RuntimeThingKind::Actor | re_game::RuntimeThingKind::Player
                )
            })
            .map(|(_, guid, _)| guid)
            .unwrap_or(0);
        let item_target_guid = world_target
            .filter(|(_, _, kind)| {
                matches!(
                    kind,
                    re_game::RuntimeThingKind::Item
                        | re_game::RuntimeThingKind::Weapon
                        | re_game::RuntimeThingKind::Armor
                )
            })
            .map(|(_, guid, _)| guid)
            .unwrap_or(0);
        let floor_position = matches!(route, DisciplinePointerRoute::Area)
            .then(|| {
                screen_floor_hit_from_camera(camera, [cursor.x, cursor.y], width, height, collision)
            })
            .flatten()
            .map(|hit| hit.position);
        let area_position = matches!(route, DisciplinePointerRoute::Area)
            .then(|| {
                world_target
                    .and_then(|(_, guid, _)| self.script_runtime.as_ref()?.thing_position(guid))
                    .or(floor_position)
            })
            .flatten();
        self.cast_selected_discipline(route, actor_target_guid, item_target_guid, area_position);
    }

    /// Casts the chosen discipline at an actor, an item or a spot, whichever `route` it takes.
    pub(crate) fn cast_selected_discipline(
        &mut self,
        route: DisciplinePointerRoute,
        actor_target_guid: i32,
        item_target_guid: i32,
        area_position: Option<[f32; 3]>,
    ) {
        let Some(script_runtime) = &mut self.script_runtime else {
            return;
        };
        let actor_guid = script_runtime.current_player_guid();
        let effects = match route {
            DisciplinePointerRoute::Area => area_position.and_then(|position| {
                script_runtime.cast_selected_discipline_position(actor_guid, position)
            }),
            DisciplinePointerRoute::Actor => (actor_target_guid != 0)
                .then(|| {
                    script_runtime.cast_selected_discipline_target(actor_guid, actor_target_guid)
                })
                .flatten(),
            DisciplinePointerRoute::Inventory => (item_target_guid != 0)
                .then(|| {
                    script_runtime
                        .cast_selected_discipline_item_target(actor_guid, item_target_guid)
                })
                .flatten(),
            DisciplinePointerRoute::ActorOrInventory => {
                if actor_target_guid != 0 {
                    script_runtime.cast_selected_discipline_target(actor_guid, actor_target_guid)
                } else if item_target_guid != 0 {
                    script_runtime
                        .cast_selected_discipline_item_target(actor_guid, item_target_guid)
                } else {
                    None
                }
            }
            DisciplinePointerRoute::None => {
                script_runtime.cast_selected_discipline_target(actor_guid, 0)
            }
            DisciplinePointerRoute::UnsupportedTarget => None,
        };
        let Some(effects) = effects else {
            self.refuse_order();
            return;
        };
        // With Space held a discipline is cast from where the player stands: a target out
        // of reach is not walked to.
        self.stationary_discipline_cast = self.desktop_input.keys.space();
        self.apply_window_script_effects("discipline_secondary", effects);
        self.stationary_discipline_cast = false;
    }

    pub(crate) fn handle_left_click(&mut self) {
        if self.console.active {
            return;
        }
        if !self
            .player
            .as_ref()
            .is_some_and(WindowPlayerState::can_accept_control)
        {
            self.game_control = WindowControlState::default();
            self.stop_player_action();
            return;
        }
        if self.order_ends_player_feeding() {
            return;
        }
        let Some(cursor) = self.desktop_input.pointer.last_cursor else {
            return;
        };
        let floor_click_hit = self.mouse_world_hit();
        let floor_click_position = floor_click_hit.map(|hit| hit.position);
        let Some(player_position) = self
            .player_position_for_interaction()
            .or(floor_click_position)
        else {
            return;
        };

        // A click acts on the thing under the cursor, the one highlighted.
        let hovered_click_target = self.model_rollover_target.and_then(|thing_guid| {
            self.script_runtime
                .as_ref()?
                .click_target_for_thing(thing_guid, player_position)
        });
        if let Some(click_target) = hovered_click_target {
            self.handle_click_target(click_target, player_position);
            return;
        }

        let screen_click_target = self.surface_size().and_then(|(width, height)| {
            let camera = self.camera.as_ref()?;
            let script_runtime = self.script_runtime.as_ref()?;
            let collision = &self.player.as_ref()?.collision;
            script_runtime.game_screen_click_target(
                camera,
                collision,
                [cursor.x, cursor.y],
                width,
                height,
                player_position,
            )
        });
        if let Some(click_target) = screen_click_target {
            self.handle_click_target(click_target, player_position);
            return;
        }

        let Some(click_position) = floor_click_position else {
            self.refuse_order();
            return;
        };
        let surface_size = self.surface_size();
        let click_target = self.script_runtime.as_ref().and_then(|script_runtime| {
            // A thing with a collision shape is only clicked through that shape, so a click on
            // the floor beside it stays on the floor.
            let under_cursor = |thing_guid: i32| {
                let (Some((width, height)), Some(camera)) = (surface_size, self.camera.as_ref())
                else {
                    return true;
                };
                !script_runtime.cursor_ray_misses_thing(
                    camera,
                    [cursor.x, cursor.y],
                    width,
                    height,
                    thing_guid,
                )
            };
            best_click_target(
                script_runtime
                    .nearest_clicked_interaction(click_position, CLICK_INTERACTION_RADIUS)
                    .filter(|hit| under_cursor(hit.interactable.thing_handle as i32)),
                script_runtime
                    .click_teleporter_target(click_position, CLICK_INTERACTION_RADIUS)
                    .filter(|target| under_cursor(target.teleporter_guid)),
                script_runtime
                    .click_item_target(click_position, CLICK_INTERACTION_RADIUS)
                    .filter(|target| under_cursor(target.item_guid)),
                script_runtime
                    .click_staked_target(click_position, CLICK_ACTOR_RADIUS)
                    .filter(|target| under_cursor(target.actor_guid)),
                script_runtime
                    .click_attack_target(click_position, CLICK_ACTOR_RADIUS)
                    .filter(|target| under_cursor(target.actor_guid)),
            )
        });
        if let Some(click_target) = click_target {
            self.handle_click_target(click_target, player_position);
            return;
        }

        // Alt fires a ranged weapon at the spot; Shift (or the middle button) uses the
        // weapon's second attack mode.
        if self.desktop_input.keys.alt() {
            let alternate = self.desktop_input.keys.shift() || self.middle_click;
            if self.start_player_ground_shot(click_position, alternate) {
                self.console.runtime.print(format!(
                    "mouse_ground_shot position=({:.1},{:.1},{:.1})",
                    click_position[0], click_position[1], click_position[2]
                ));
                self.emit_pending_console_output();
                return;
            }
        }
        // Only a floor meant for it is walked on: not water, a wall or a roof.
        if !floor_click_hit
            .zip(self.player.as_ref())
            .is_some_and(|(hit, player)| player.collision.can_walk_on(hit.triangle_index))
        {
            self.refuse_order();
            return;
        }
        // Ctrl gathers the party where the player is going.
        if self.desktop_input.keys.control() {
            self.recall_active_party();
        }
        if self.player_attack_busy() {
            return;
        }
        // Space turns the player to face the spot instead of walking there.
        if self.desktop_input.keys.space() {
            let player_guid = self
                .script_runtime
                .as_ref()
                .map(GameRuntime::current_player_guid)
                .unwrap_or(0);
            if player_guid != 0 {
                self.face_actor_towards_position(player_guid, click_position);
            }
            return;
        }
        // A spot where the player would stand inside another thing is refused.
        if let Some(runtime) = self.script_runtime.as_ref()
            && runtime.walk_destination_taken(runtime.current_player_guid(), click_position)
        {
            self.refuse_order();
            return;
        }
        // The player is sent no nearer the walls round the clicked floor than its own width.
        let click_position = floor_click_hit
            .zip(self.player.as_ref())
            .zip(self.script_runtime.as_ref())
            .and_then(|((hit, player), runtime)| {
                player.collision.keep_off_walls(
                    click_position,
                    hit.triangle_index,
                    runtime.actor_collision_radius(runtime.current_player_guid()),
                )
            })
            .unwrap_or(click_position);
        // A floor there is no way to is not walked to.
        if self
            .player
            .as_ref()
            .zip(self.script_runtime.as_ref())
            .is_some_and(|(player, runtime)| {
                player.collision.walk_route(
                    player.controller.position,
                    click_position,
                    runtime.actor_collision_radius(runtime.current_player_guid()),
                    true,
                ) == re_game::WalkRoute::Closed
            })
        {
            self.refuse_order();
            return;
        }
        self.game_control.move_target = Some(click_position);
        self.game_control.pending_interactable = None;
        self.game_control.pending_teleporter = None;
        self.game_control.pending_pickup_item = None;
        self.game_control.pending_drop_item = None;
        self.game_control.pending_unstake = None;
        self.game_control.pending_feed_target = None;
        self.game_control.pending_attack_target = None;
        self.game_control.pending_discipline_approach = None;
        if let (Some(particle_runtime), Some(hit)) = (&mut self.particle_runtime, floor_click_hit) {
            particle_runtime.begin_walk_target_pulse(hit, re_core::clock::now());
        }
        self.stop_player_action();
    }

    pub(crate) fn handle_click_target(
        &mut self,
        click_target: ClickTarget,
        player_position: [f32; 3],
    ) {
        if self.player_attack_busy() {
            return;
        }
        match click_target {
            ClickTarget::Interactable(hit) => {
                let (in_reach, approach_point) = self.player_use_reach(&hit.interactable);
                if in_reach {
                    self.game_control = WindowControlState::default();
                    self.stop_player_action();
                    self.stop_player_walk();
                    let report = {
                        let Some(script_runtime) = &mut self.script_runtime else {
                            return;
                        };
                        script_runtime.activate_interactable(&hit.interactable)
                    };
                    self.apply_interaction_report(hit, report);
                } else if let Some(approach_point) = approach_point {
                    // Walks to the thing, checking now and then whether it is in reach.
                    self.stop_player_action();
                    self.game_control.move_target = Some(approach_point);
                    self.game_control.pending_interactable =
                        Some(PendingInteract::from_interactable(&hit.interactable));
                    self.game_control.pending_use_check_at =
                        Some(re_core::clock::now() + Duration::from_millis(USE_REACH_CHECK_MS));
                    self.game_control.pending_teleporter = None;
                    self.game_control.pending_pickup_item = None;
                    self.game_control.pending_drop_item = None;
                    self.game_control.pending_unstake = None;
                    self.game_control.pending_feed_target = None;
                    self.game_control.pending_attack_target = None;
                    self.game_control.pending_discipline_approach = None;
                } else {
                    // Nowhere to stand to use it: the player only stops.
                    self.game_control = WindowControlState::default();
                    self.stop_player_action();
                    self.stop_player_walk();
                }
            }
            ClickTarget::Teleporter(target) => {
                let distance_to_player = interaction_distance(player_position, target.position);
                if distance_to_player <= DEFAULT_INTERACTION_RADIUS {
                    self.game_control = WindowControlState::default();
                    self.stop_player_action();
                    self.stop_player_walk();
                    let effects = self.script_runtime.as_mut().map(|runtime| {
                        let player_guid = runtime.current_player_guid();
                        runtime.activate_teleporter(target.teleporter_guid, player_guid)
                    });
                    if let Some(effects) = effects {
                        self.apply_window_script_effects("script_teleporter_activate", effects);
                    }
                } else {
                    self.stop_player_action();
                    self.game_control.move_target = Some(target.position);
                    self.game_control.pending_interactable = None;
                    self.game_control.pending_teleporter = Some(target.teleporter_guid);
                    self.game_control.pending_pickup_item = None;
                    self.game_control.pending_drop_item = None;
                    self.game_control.pending_unstake = None;
                    self.game_control.pending_feed_target = None;
                    self.game_control.pending_attack_target = None;
                    self.game_control.pending_discipline_approach = None;
                }
            }
            ClickTarget::Item(target) => {
                let distance_to_player = interaction_distance(player_position, target.position);
                if distance_to_player <= DEFAULT_INTERACTION_RADIUS {
                    self.game_control = WindowControlState::default();
                    self.stop_player_action();
                    self.stop_player_walk();
                    self.pick_up_world_item(target.item_guid);
                } else if self.desktop_input.keys.space() {
                    // Space only takes what is already within reach.
                    self.game_control = WindowControlState::default();
                    self.stop_player_action();
                    self.stop_player_walk();
                } else {
                    self.stop_player_action();
                    self.game_control.move_target = Some(target.position);
                    self.game_control.pending_interactable = None;
                    self.game_control.pending_teleporter = None;
                    self.game_control.pending_pickup_item = Some(target.item_guid);
                    self.game_control.pending_drop_item = None;
                    self.game_control.pending_unstake = None;
                    self.game_control.pending_feed_target = None;
                    self.game_control.pending_attack_target = None;
                    self.game_control.pending_discipline_approach = None;
                }
                self.console.runtime.print(format!(
                    "mouse_pickup item={} template={} distance={:.1}",
                    target.item_guid,
                    target.template_name.as_deref().unwrap_or("none"),
                    distance_to_player
                ));
                self.emit_pending_console_output();
            }
            ClickTarget::Unstake(target) => {
                let player_guid = self
                    .script_runtime
                    .as_ref()
                    .map(GameRuntime::current_player_guid)
                    .unwrap_or(0);
                let approach_radius = self
                    .script_runtime
                    .as_ref()
                    .map(|runtime| (60.0 - runtime.actor_collision_radius(player_guid)).max(0.0))
                    .unwrap_or(60.0);
                let distance_to_player = interaction_distance(player_position, target.position);
                self.stop_player_action();
                self.game_control.pending_interactable = None;
                self.game_control.pending_teleporter = None;
                self.game_control.pending_pickup_item = None;
                self.game_control.pending_drop_item = None;
                self.game_control.pending_attack_target = None;
                self.game_control.pending_discipline_approach = None;
                if distance_to_player <= approach_radius {
                    self.game_control.move_target = None;
                    self.game_control.pending_unstake = None;
                    self.game_control.pending_feed_target = None;
                    self.pull_stake(player_guid, target.actor_guid);
                } else {
                    self.game_control.move_target = Some(target.position);
                    self.game_control.pending_unstake = Some(WindowPendingUnstake {
                        target_guid: target.actor_guid,
                        next_check_at: re_core::clock::now(),
                    });
                }
            }
            ClickTarget::Attack(target) => {
                // Shift (or the middle button) attacks with the weapon's second attack mode;
                // a plain click uses the first. Ctrl sends the whole party at the target.
                let alternate = self.desktop_input.keys.shift() || self.middle_click;
                let commanded = self.desktop_input.keys.control();
                self.order_player_attack(target, player_position, alternate, commanded);
            }
        }
    }

    /// Sends the player to attack a target, once: `alternate` picks the weapon's second attack
    /// mode, `commanded` sends the whole party along. With Space held the player attacks from
    /// where they stand instead of closing in. A player still busy with the last attack
    /// ignores the order.
    pub(crate) fn order_player_attack(
        &mut self,
        target: CombatTarget,
        player_position: [f32; 3],
        alternate: bool,
        commanded: bool,
    ) {
        if self.player_attack_busy() {
            return;
        }
        self.combat.swung_player = None;
        let stationary = self.desktop_input.keys.space();
        if let Some(script_runtime) = &mut self.script_runtime {
            let player_guid = script_runtime.current_player_guid();
            script_runtime.select_actor_weapon_attack_mode(player_guid, u32::from(alternate));
        }
        let distance_to_player = interaction_distance(player_position, target.position);
        let reach = self
            .script_runtime
            .as_ref()
            .map(|script_runtime| {
                script_runtime.actor_attack_reach(
                    script_runtime.current_player_guid(),
                    player_position,
                    target.actor_guid,
                    target.position,
                )
            })
            .unwrap_or(distance_to_player);
        let approach_radius = self
            .script_runtime
            .as_ref()
            .map(|script_runtime| {
                script_runtime.player_attack_approach_radius(
                    script_runtime.current_player_guid(),
                    MOTION_SWORDSLASH,
                )
            })
            .unwrap_or(ATTACK_APPROACH_RADIUS);
        self.game_control.move_target =
            (!stationary && reach > approach_radius).then_some(target.position);
        self.game_control.pending_interactable = None;
        self.game_control.pending_teleporter = None;
        self.game_control.pending_pickup_item = None;
        self.game_control.pending_drop_item = None;
        self.game_control.pending_unstake = None;
        self.game_control.pending_feed_target = None;
        self.game_control.pending_attack_target = (!stationary).then_some(target.actor_guid);
        self.game_control.pending_discipline_approach = None;
        let attack_effects = if commanded {
            self.set_game_player_party_attack_target(target.actor_guid, MOTION_SWORDSLASH)
        } else {
            self.set_game_player_attack_target(target.actor_guid, MOTION_SWORDSLASH)
        };
        if let Some(effects) = attack_effects {
            self.apply_window_script_effects("script_actor_unstill", effects);
        } else if reach <= approach_radius {
            self.game_control.move_target = None;
            self.game_control.pending_attack_target = None;
        }
        self.console.runtime.print(format!(
            "mouse_attack target={} distance={:.1}",
            target.actor_guid, distance_to_player
        ));
        self.emit_pending_console_output();
    }

    pub(crate) fn advance_pending_mouse_action(&mut self) {
        if !self
            .player
            .as_ref()
            .is_some_and(WindowPlayerState::can_accept_control)
        {
            self.game_control = WindowControlState::default();
            self.stop_player_action();
            return;
        }
        let Some(player_position) = self.player_position_for_interaction() else {
            return;
        };

        if let Some(pending) = self.game_control.pending_drop_item {
            let now = re_core::clock::now();
            if now < pending.next_check_at {
                return;
            }
            let still_holding_item = self.script_runtime.as_ref().is_some_and(|runtime| {
                runtime
                    .world_state
                    .actor(runtime.current_player_guid())
                    .is_some_and(|actor| actor.held_item_guid == Some(pending.item_guid))
            });
            if !still_holding_item {
                self.game_control.reset();
                self.stop_player_action();
                return;
            }
            let distance = (glam::Vec3::from_array(pending.target_position)
                - glam::Vec3::from_array(player_position))
            .length();
            if distance > 50.0 {
                self.game_control.aim_walk_at(pending.target_position);
                self.game_control.pending_drop_item = Some(WindowPendingDrop {
                    next_check_at: now + Duration::from_millis(500),
                    ..pending
                });
                return;
            }
            self.game_control.reset();
            self.stop_player_action();
            self.stop_player_walk();
            let effects = self
                .player
                .as_ref()
                .map(|player| &player.collision)
                .zip(self.script_runtime.as_mut())
                .map(|(collision, runtime)| {
                    runtime.drop_current_player_held_inventory_item(
                        pending.target_position,
                        player_position,
                        collision,
                    )
                });
            if let Some(effects) = effects {
                self.apply_window_script_effects("inventory_world_drop_complete", effects);
            }
            return;
        }

        if let Some(pending) = self.game_control.pending_discipline_approach {
            let target_swinging = self
                .combat
                .pending_attacks
                .contains_key(&pending.target_guid);
            let target_discipline_casting = self
                .active_discipline_casts
                .contains_key(&pending.target_guid);
            if !self.script_runtime.as_ref().is_some_and(|script_runtime| {
                script_runtime.actor_can_perceive_target(
                    pending.actor_guid,
                    pending.target_guid,
                    target_swinging,
                    target_discipline_casting,
                )
            }) {
                self.game_control.reset();
                self.stop_player_action();
                return;
            }
            let Some(target_position) = self
                .script_runtime
                .as_ref()
                .and_then(|script_runtime| script_runtime.thing_position(pending.target_guid))
            else {
                self.game_control.reset();
                self.stop_player_action();
                return;
            };
            let max_distance = f32::from_bits(pending.max_distance_bits);
            let distance = (glam::Vec3::from_array(target_position)
                - glam::Vec3::from_array(player_position))
            .length();
            if !max_distance.is_finite() || max_distance < 0.0 {
                self.game_control.reset();
                self.stop_player_action();
                return;
            }
            if distance > max_distance {
                self.game_control.aim_walk_at(target_position);
                return;
            }
            self.game_control.reset();
            let started = self.start_actor_discipline_cast(
                pending.source_session_index,
                pending.source_item_guid,
                pending.actor_guid,
                pending.target_guid,
                None,
                pending.discipline_name,
                pending.level,
                pending.flags,
                pending.motion_mode,
                pending.max_distance_bits,
                pending.resource_stat,
                pending.resource_cost_bits,
                pending.resource_sufficient,
                pending.recast_time_ms,
            );
            self.console.runtime.print(format!(
                "discipline_approach_complete actor={} target={} distance={:.1} started={}",
                pending.actor_guid, pending.target_guid, distance, started,
            ));
            return;
        }

        if let Some(pending) = self.game_control.pending_interactable {
            let Some(hit) = self.script_runtime.as_ref().and_then(|script_runtime| {
                script_runtime
                    .interactable_by_key(pending)
                    .map(|interactable| {
                        let distance = interaction_distance(player_position, interactable.position);
                        InteractionHit {
                            interactable,
                            distance,
                        }
                    })
            }) else {
                self.game_control.reset();
                self.stop_player_action();
                return;
            };
            let now = re_core::clock::now();
            if self
                .game_control
                .pending_use_check_at
                .is_some_and(|check_at| now < check_at)
            {
                return;
            }
            if !self.player_use_reach(&hit.interactable).0 {
                self.game_control.pending_use_check_at =
                    Some(now + Duration::from_millis(USE_REACH_CHECK_MS));
                return;
            }
            self.game_control = WindowControlState::default();
            self.stop_player_walk();
            let report = {
                let Some(script_runtime) = &mut self.script_runtime else {
                    return;
                };
                script_runtime.activate_interactable(&hit.interactable)
            };
            self.apply_interaction_report(hit, report);
            return;
        }

        if let Some(teleporter_guid) = self.game_control.pending_teleporter {
            let Some(target) = self.script_runtime.as_ref().and_then(|runtime| {
                runtime.teleporter_target_for_guid(teleporter_guid, player_position)
            }) else {
                self.game_control.reset();
                self.stop_player_action();
                return;
            };
            if target.distance > DEFAULT_INTERACTION_RADIUS {
                self.game_control.aim_walk_at(target.position);
                return;
            }
            self.game_control = WindowControlState::default();
            self.stop_player_walk();
            let effects = self.script_runtime.as_mut().map(|runtime| {
                let player_guid = runtime.current_player_guid();
                runtime.activate_teleporter(teleporter_guid, player_guid)
            });
            if let Some(effects) = effects {
                self.apply_window_script_effects("script_teleporter_activate", effects);
            }
            return;
        }

        if let Some(item_guid) = self.game_control.pending_pickup_item {
            let Some(target) = self.script_runtime.as_ref().and_then(|script_runtime| {
                script_runtime.item_target_for_guid(item_guid, player_position)
            }) else {
                self.game_control.reset();
                self.stop_player_action();
                return;
            };
            if target.distance > DEFAULT_INTERACTION_RADIUS {
                self.game_control.aim_walk_at(target.position);
                return;
            }
            self.game_control = WindowControlState::default();
            self.stop_player_walk();
            self.pick_up_world_item(item_guid);
            return;
        }

        if let Some(pending) = self.game_control.pending_unstake {
            let now = re_core::clock::now();
            if now < pending.next_check_at {
                return;
            }
            let Some(target) = self.script_runtime.as_ref().and_then(|script_runtime| {
                script_runtime.actor_target_for_guid(pending.target_guid, player_position)
            }) else {
                self.game_control.reset();
                self.stop_player_action();
                return;
            };
            let target_staked = self.script_runtime.as_ref().is_some_and(|runtime| {
                runtime
                    .world_state
                    .actor(pending.target_guid)
                    .is_some_and(|actor| actor.flags & THING_AF_STAKED != 0)
            });
            if !target_staked {
                self.game_control.reset();
                self.stop_player_action();
                return;
            }
            let player_guid = self
                .script_runtime
                .as_ref()
                .map(GameRuntime::current_player_guid)
                .unwrap_or(0);
            let approach_radius = self
                .script_runtime
                .as_ref()
                .map(|runtime| (60.0 - runtime.actor_collision_radius(player_guid)).max(0.0))
                .unwrap_or(60.0);
            if target.distance > approach_radius {
                self.game_control.aim_walk_at(target.position);
                self.game_control.pending_unstake = Some(WindowPendingUnstake {
                    target_guid: pending.target_guid,
                    next_check_at: now + Duration::from_millis(250),
                });
                return;
            }
            self.game_control.reset();
            self.pull_stake(player_guid, pending.target_guid);
            return;
        }

        if let Some(target_guid) = self.game_control.pending_attack_target {
            let Some(target) = self.script_runtime.as_ref().and_then(|script_runtime| {
                script_runtime.actor_target_for_guid(target_guid, player_position)
            }) else {
                self.game_control.reset();
                self.stop_player_action();
                return;
            };
            let approach_radius = self
                .script_runtime
                .as_ref()
                .map(|script_runtime| {
                    script_runtime.player_attack_approach_radius(
                        script_runtime.current_player_guid(),
                        MOTION_SWORDSLASH,
                    )
                })
                .unwrap_or(ATTACK_APPROACH_RADIUS);
            let reach = self
                .script_runtime
                .as_ref()
                .map(|script_runtime| {
                    script_runtime.actor_attack_reach(
                        script_runtime.current_player_guid(),
                        player_position,
                        target_guid,
                        target.position,
                    )
                })
                .unwrap_or(target.distance);
            if reach > approach_radius {
                self.game_control.aim_walk_at(target.position);
                return;
            }
            self.game_control.move_target = None;
            let attack_effects = self.set_game_player_attack_target(target_guid, MOTION_SWORDSLASH);
            if let Some(effects) = attack_effects {
                self.apply_window_script_effects("script_actor_unstill", effects);
            } else {
                self.game_control.move_target = None;
                self.game_control.pending_attack_target = None;
            }
        }
    }

    /// Whether the current player has an item in hand.
    pub(crate) fn current_player_holds_item(&self) -> bool {
        self.script_runtime.as_ref().is_some_and(|runtime| {
            runtime
                .world_state
                .actor(runtime.current_player_guid())
                .is_some_and(|actor| actor.held_item_guid.is_some())
        })
    }

    /// The player takes a world item within reach: into the hand while the inventory is open,
    /// so it can be put where wanted, otherwise straight into the inventory.
    pub(crate) fn pick_up_world_item(&mut self, item_guid: i32) {
        let inventory_open = self.inventory_open;
        let Some(script_runtime) = self.script_runtime.as_mut() else {
            return;
        };
        let player_guid = script_runtime.current_player_guid();
        let effects = if inventory_open {
            script_runtime.pickup_world_item_into_hand(item_guid, player_guid)
        } else {
            script_runtime.pickup_world_item(item_guid, player_guid)
        };
        self.apply_window_script_effects("script_item_pickup", effects);
    }

    /// Puts the item in hand down at the world spot under the pointer: the player walks there
    /// first. Alt throws a throwable weapon at the spot instead (Shift, or the middle button,
    /// with its second mode); Space drops it at once.
    pub(crate) fn put_held_item_in_world(&mut self) -> bool {
        if self.player_attack_busy() {
            return false;
        }
        let Some(hit) = self.mouse_world_hit() else {
            return false;
        };
        let alternate = self.desktop_input.keys.shift() || self.middle_click;
        if self.desktop_input.keys.alt() && self.start_held_weapon_throw(hit.position, alternate) {
            // The throw takes the item; nothing is put down.
            return true;
        }
        if self.desktop_input.keys.is_pressed(KeyCode::Space) {
            if let Some(player_position) = self.player_position_for_interaction()
                && let Some(collision) = self.player.as_ref().map(|player| &player.collision)
                && let Some(script_runtime) = &mut self.script_runtime
            {
                let effects = script_runtime.drop_current_player_held_inventory_item(
                    hit.position,
                    player_position,
                    collision,
                );
                self.apply_window_script_effects("inventory_world_drop_force", effects);
            }
            return true;
        }
        // The player has to be able to walk there.
        let closed = self
            .player
            .as_ref()
            .zip(self.script_runtime.as_ref())
            .is_some_and(|(player, runtime)| {
                !player.collision.can_walk_on(hit.triangle_index)
                    || player.collision.walk_route(
                        player.controller.position,
                        hit.position,
                        runtime.actor_collision_radius(runtime.current_player_guid()),
                        true,
                    ) == re_game::WalkRoute::Closed
            });
        if closed {
            self.refuse_order();
        }
        if closed || !self.start_held_inventory_drop(hit.position) {
            return false;
        }
        if let Some(particle_runtime) = &mut self.particle_runtime {
            particle_runtime.begin_walk_target_pulse(hit, re_core::clock::now());
        }
        true
    }

    pub(crate) fn start_held_inventory_drop(&mut self, target_position: [f32; 3]) -> bool {
        let Some(item_guid) = self.script_runtime.as_ref().and_then(|runtime| {
            runtime
                .world_state
                .actor(runtime.current_player_guid())
                .and_then(|actor| actor.held_item_guid)
        }) else {
            return false;
        };
        self.stop_player_action();
        self.game_control = WindowControlState {
            move_target: Some(target_position),
            pending_drop_item: Some(WindowPendingDrop {
                item_guid,
                target_position,
                next_check_at: re_core::clock::now(),
            }),
            ..WindowControlState::default()
        };
        true
    }

    /// Whether the current player can use `interactable` from where they stand, and where they
    /// would walk to use it.
    pub(crate) fn player_use_reach(&self, interactable: &Interactable) -> (bool, Option<[f32; 3]>) {
        let (Some(runtime), Some(player), Some(position)) = (
            self.script_runtime.as_ref(),
            self.player.as_ref(),
            self.player_position_for_interaction(),
        ) else {
            return (false, None);
        };
        let player_guid = runtime.current_player_guid();
        if runtime.use_target_in_reach(player_guid, position, interactable) {
            return (true, None);
        }
        let approach =
            runtime.use_approach_point(player_guid, position, interactable, &player.collision);
        (false, approach)
    }

    /// The player stands still where they are, as a walk that reached its goal does. Called
    /// when an order completes on arrival: once nothing is pending the walk is no longer
    /// stepped, so its motion would otherwise keep playing.
    pub(crate) fn stop_player_walk(&mut self) {
        self.update_player_visual_locomotion(false, false, 1.0);
    }

    /// Stands a player who is no longer being walked, whatever it was that ended the walk. A
    /// paused game leaves them in mid-step.
    pub(crate) fn settle_player_walk(&mut self) {
        let walks = self
            .player
            .as_ref()
            .and_then(|player| player.visual.as_ref())
            .is_some_and(|visual| Self::locomotion_motion_mode(visual.motion_mode));
        if walks && self.game_frame_dt > 0.0 {
            self.stop_player_walk();
        }
    }

    pub(crate) fn stop_player_action(&mut self) {
        self.halt_player_attack();
        let player_guid = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::current_player_guid)
            .unwrap_or(0);
        self.end_actor_weapon_throw(player_guid);
    }

    /// Drops the player's attack without giving back a weapon taken up for a throw.
    pub(crate) fn halt_player_attack(&mut self) {
        if let Some(script_runtime) = &mut self.script_runtime {
            let player_guid = script_runtime.current_player_guid();
            script_runtime.clear_actor_combat_target(player_guid);
            self.combat.clear_pending_attack(player_guid);
        }
    }

    /// Alt-release of a throwable weapon held on the cursor over the ground: the player
    /// takes it up and throws it at the spot. Returns whether a throw started.
    pub(crate) fn start_held_weapon_throw(&mut self, point: [f32; 3], alternate: bool) -> bool {
        let Some((player_guid, effects)) = self.script_runtime.as_mut().and_then(|runtime| {
            let player_guid = runtime.current_player_guid();
            runtime
                .begin_held_weapon_throw(player_guid)
                .map(|effects| (player_guid, effects))
        }) else {
            return false;
        };
        self.apply_window_script_effects("weapon_throw_begin", effects);
        if self.start_player_ground_shot(point, alternate) {
            return true;
        }
        self.end_actor_weapon_throw(player_guid);
        false
    }

    pub(crate) fn end_actor_weapon_throw(&mut self, actor_guid: i32) {
        let effects = self
            .script_runtime
            .as_mut()
            .and_then(|runtime| runtime.end_held_weapon_throw(actor_guid));
        if let Some(effects) = effects {
            self.apply_window_script_effects("weapon_throw_end", effects);
        }
    }

    pub(crate) fn activate_party_active_toggle(&mut self, player_guid: i32) -> bool {
        let active = {
            let Some(runtime) = self.script_runtime.as_mut() else {
                return false;
            };
            if !runtime.toggle_party_active(player_guid) {
                return false;
            }
            runtime
                .world_state
                .actor(player_guid)
                .is_some_and(|actor| actor.flags2 & THING_AF2_PARTY_ACTIVE != 0)
        };
        if let Some(foley_mode) = party_command_foley_mode_name(if active { 0x85 } else { 0x86 }) {
            let _ = self.consume_thing_foley_rng(player_guid, foley_mode);
        }
        true
    }

    pub(crate) fn activate_party_mode(&mut self, mode: i32, current_only: bool) -> bool {
        let current_player_guid = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::current_player_guid)
            .unwrap_or(0);
        let foley_mode = match mode {
            0 => party_command_foley_mode_name(0x88),
            1 => party_command_foley_mode_name(0x89),
            2 => party_command_foley_mode_name(0x8A),
            _ => None,
        };
        if current_player_guid != 0
            && let Some(foley_mode) = foley_mode
        {
            let _ = self.consume_thing_foley_rng(current_player_guid, foley_mode);
        }
        // Told alone, a member answers half the time.
        if current_only
            && self
                .script_runtime
                .as_mut()
                .is_some_and(|runtime| runtime.next_random_i15() < 0x4000)
            && let Some(answer) = party_mode_answer_foley_name(mode)
        {
            let _ = self.consume_thing_foley_rng(current_player_guid, answer);
        }
        self.script_runtime.as_mut().is_some_and(|runtime| {
            if current_only {
                runtime.set_party_mode_current(mode)
            } else {
                runtime.set_party_mode_all(mode)
            }
        })
    }

    pub(crate) fn activate_party_regroup(&mut self, active: bool) -> bool {
        let current_player_guid = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::current_player_guid)
            .unwrap_or(0);
        let current_player_dead = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.actor(current_player_guid))
            .is_some_and(|actor| actor.flags & THING_AF_DEAD != 0);
        if current_player_guid != 0 && !current_player_dead {
            let foley_mode = party_command_foley_mode_name(if active { 0x84 } else { 0x86 });
            if let Some(foley_mode) = foley_mode {
                let _ = self.consume_thing_foley_rng(current_player_guid, foley_mode);
            }
        }
        let affected = self
            .script_runtime
            .as_mut()
            .map(|runtime| runtime.regroup_party(active))
            .unwrap_or_default();
        if affected.is_empty() {
            return false;
        }
        for actor_guid in affected.iter().copied() {
            self.cancel_actor_discipline_cast(actor_guid, "party_regroup");
            self.combat.clear_pending_attack(actor_guid);
        }
        if affected.contains(&current_player_guid) {
            self.game_control.reset();
        }
        true
    }

    pub(crate) fn switch_status_bar_player(&mut self, player_guid: i32) -> bool {
        let old_player_guid = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::current_player_guid)
            .unwrap_or(0);
        if old_player_guid == 0 || old_player_guid == player_guid {
            return false;
        }
        let switched = self
            .script_runtime
            .as_mut()
            .and_then(|runtime| runtime.switch_status_bar_player(player_guid));
        let Some((position, orientation, health, max_health)) = switched else {
            return false;
        };
        if let Some(runtime) = self.script_runtime.as_ref() {
            let (group_index, tab_offset) = runtime.current_player_discipline_pane_navigation();
            self.discipline_pane.group_index = group_index;
            self.discipline_pane.tab_offset = tab_offset;
            self.discipline_pane.row_offsets.clear();
        }
        self.game_control = WindowControlState::default();
        self.combat.clear_pending_attack(old_player_guid);
        let left_at = self
            .player
            .as_ref()
            .map(|player| player.controller.position);
        let visual_update = self.player.as_mut().and_then(|player| {
            player.controller.position = position;
            if let Some(orientation) = orientation {
                player.controller.yaw_radians =
                    visual_yaw_degrees_to_player_controller_yaw(orientation[2]);
            }
            player.current_sector_index = player
                .controller
                .snap_to_world(&player.collision)
                .and_then(|hit| hit.sector_index)
                .or(player.current_sector_index);
            if health.is_finite() {
                player.health = health.max(0.0);
            }
            if max_health.is_finite() && max_health > 0.0 {
                player.max_health = max_health;
                player.health = player.health.min(player.max_health);
            }
            sync_window_player_visual_state_to_controller(player)
        });
        self.apply_player_visual_update(visual_update);
        self.glide_camera_to_player(left_at);
        self.show_chosen(player_guid);
        true
    }

    /// Shines white for a moment on the character the player now leads.
    fn show_chosen(&mut self, player_guid: i32) {
        self.set_runtime_model_shell(
            player_guid,
            "shellSprite_white".to_owned(),
            SHELL_COMES_AND_GOES,
            0.0,
            1.0,
            0.2,
            re_core::clock::now(),
        );
    }

    pub(crate) fn activate_status_bar_hotspot(&mut self, player_guid: i32) -> bool {
        let has_held_item = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.world_state.actor(runtime.current_player_guid()))
            .and_then(|actor| actor.held_item_guid)
            .is_some();
        if has_held_item {
            let transferred_item_guid = self
                .script_runtime
                .as_mut()
                .and_then(|runtime| runtime.transfer_status_bar_held_item(player_guid));
            let Some(item_guid) = transferred_item_guid else {
                self.refuse_order();
                return false;
            };
            if let Some(foley_mode) = thing_foley_mode_name(0x14) {
                let _ = self.consume_thing_foley_rng(item_guid, foley_mode);
            }
            return true;
        }
        self.switch_status_bar_player(player_guid)
    }

    pub(crate) fn activate_status_bar_head_target(&mut self, player_guid: i32) -> bool {
        let effects = self.script_runtime.as_mut().and_then(|runtime| {
            let actor_guid = runtime.current_player_guid();
            runtime.cast_selected_status_bar_head_target(actor_guid, player_guid)
        });
        let Some(effects) = effects else {
            self.refuse_order();
            return false;
        };
        self.apply_window_script_effects("discipline_status_head", effects);
        true
    }

    pub(crate) fn face_actor_towards_position(
        &mut self,
        actor_guid: i32,
        target_position: [f32; 3],
    ) -> (usize, usize) {
        let current_player_guid = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::current_player_guid)
            .unwrap_or(0);
        let controlled_player = actor_guid == current_player_guid && self.player.is_some();
        // The player the controller drives is turned below, on its own: a turn sent on as
        // a script's would swing the camera round with it.
        let updates = if controlled_player {
            if let (Some(script_runtime), Some(player)) =
                (self.script_runtime.as_mut(), self.player.as_ref())
            {
                script_runtime.seed_thing_facing(
                    actor_guid,
                    player.controller.position,
                    target_position,
                );
            }
            Vec::new()
        } else {
            self.script_runtime
                .as_mut()
                .and_then(|script_runtime| {
                    script_runtime.face_actor_towards_position(actor_guid, target_position)
                })
                .into_iter()
                .collect::<Vec<_>>()
        };
        let mut moved_drawables = self.apply_script_render_updates(&updates);
        if actor_guid == current_player_guid {
            let visual_update = self.player.as_mut().and_then(|player| {
                let delta = [
                    target_position[0] - player.controller.position[0],
                    target_position[1] - player.controller.position[1],
                ];
                if delta[0].abs() <= 0.0001 && delta[1].abs() <= 0.0001 {
                    return None;
                }
                player.controller.yaw_radians = movement_yaw_from_direction(delta);
                sync_window_player_visual_state_to_controller(player)
            });
            moved_drawables += self.apply_player_visual_update(visual_update);
        }
        (updates.len(), moved_drawables)
    }

    pub(crate) fn player_side_actor_position(
        &self,
        actor_guid: i32,
        current_player_position: [f32; 3],
    ) -> Option<[f32; 3]> {
        let current_player_guid = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::current_player_guid)
            .unwrap_or(0);
        if actor_guid == current_player_guid {
            return Some(current_player_position);
        }
        self.script_runtime
            .as_ref()
            .and_then(|script_runtime| script_runtime.actor_position(actor_guid))
    }
}
