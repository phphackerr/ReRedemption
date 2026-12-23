//! Window resize and per-frame update/render.

use crate::*;

/// A frame that takes this long is felt as a stall and is logged.
const SLOW_FRAME_MS: f32 = 40.0;

type DrawnPicture = Result<re_render::SurfaceFrameStatus, re_render::RenderBackendError>;

impl WindowShell {
    pub(crate) fn on_resized(&mut self, size: PhysicalSize<u32>) {
        if let Some(renderer) = &mut self.renderer {
            renderer.resize(size);
        }
        self.sync_console_text_input();
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// The game stands still while the escape menu, the save screen, a book or note, the map or
    /// the advancement screen is open, and while the player has paused it. Closing one of those
    /// screens also ends a pause the player asked for.
    pub(crate) fn sync_game_pause(&mut self) {
        let screen_open = self.escape_menu.is_some()
            || self.frontend_menu == Some(WindowFrontendMenu::Save)
            || self.read_text.is_some()
            || self.map.is_some()
            || self.advancement.is_some();
        if self.pausing_screen_open && !screen_open {
            self.pause_requested = false;
        }
        self.pausing_screen_open = screen_open;
        re_core::clock::set_paused(screen_open || self.pause_requested);
    }

    /// Whether the world goes undrawn: while the advancement screen is open, and while panes
    /// stand on both sides of the view (the vault or the character or quest pane on the left with
    /// the inventory or discipline pane on the right), leaving no room for it.
    pub(crate) fn world_view_hidden(&self) -> bool {
        let left_pane = self.left_pane_open();
        let right_pane = self.inventory_open || self.discipline_open;
        self.advancement.is_some() || (left_pane && right_pane)
    }

    /// The half of the screen the world is drawn in while the status bar is up with a single
    /// side pane open: the half the pane leaves free.
    pub(crate) fn world_view_half(&self) -> Option<re_scene::CameraViewHalf> {
        if !self.status_bar_shown() {
            return None;
        }
        let left_pane = self.vault_open || self.character_open || self.quest_open;
        let right_pane = self.inventory_open || self.discipline_open;
        match (left_pane, right_pane) {
            (true, false) => Some(re_scene::CameraViewHalf::Right),
            (false, true) => Some(re_scene::CameraViewHalf::Left),
            _ => None,
        }
    }

    /// Logs a player who moved further in one frame than any walk or run could take them.
    fn report_player_position_jump(&mut self) {
        const JUMP: f32 = 64.0;
        let position = self.player_position_for_interaction();
        let last = std::mem::replace(&mut self.last_frame_player_position, position);
        if let (Some(from), Some(to)) = (last, position) {
            let distance = glam::Vec3::from_array(from).distance(glam::Vec3::from_array(to));
            if distance > JUMP {
                self.console.runtime.print(format!(
                    "player_position_jump from=({:.1},{:.1},{:.1}) to=({:.1},{:.1},{:.1}) distance={distance:.1}",
                    from[0], from[1], from[2], to[0], to[1], to[2]
                ));
                self.emit_pending_console_output();
            }
        }
    }

    /// Logs an actor whose model is drawn away from where the actor stands, once each time
    /// it drifts off.
    fn report_actor_model_drift(&mut self) {
        const DRIFT: f32 = 32.0;
        let (Some(runtime), Some(scene_renderer)) = (&self.script_runtime, &self.scene_renderer)
        else {
            return;
        };
        let mut drifted = BTreeSet::new();
        let mut reports = Vec::new();
        for (actor_guid, thing_index, position) in runtime.actor_model_anchors() {
            let Some(model) = scene_renderer.model_thing_origin(thing_index) else {
                continue;
            };
            let dx = model[0] - position[0];
            let dy = model[1] - position[1];
            let distance = (dx * dx + dy * dy).sqrt();
            if distance <= DRIFT {
                continue;
            }
            drifted.insert(actor_guid);
            if !self.drifted_actor_models.contains(&actor_guid) {
                reports.push(format!(
                    "actor_model_drift actor={actor_guid} model=({:.1},{:.1},{:.1}) actor_at=({:.1},{:.1},{:.1}) distance={distance:.1}",
                    model[0], model[1], model[2], position[0], position[1], position[2]
                ));
            }
        }
        self.drifted_actor_models = drifted;
        if reports.is_empty() {
            return;
        }
        for report in reports {
            self.console.runtime.print(report);
        }
        self.emit_pending_console_output();
    }

    /// Music and ambience stay back while a conversation runs or a letter is read aloud.
    fn sync_background_volume(&mut self) {
        let voice_heard = self.read_text.is_some() || self.conversation_ui_open;
        if let Some(audio) = &mut self.audio {
            audio.set_background_lowered(voice_heard);
        }
    }

    /// Fits the camera to the part of the window the world shows in: above the status bar
    /// while it is up, and in the half an open side pane leaves free.
    pub(super) fn sync_camera_view_area(&mut self) {
        let view_half = self.world_view_half();
        let above_status_bar = self.status_bar_shown();
        if let Some(camera) = &mut self.camera {
            camera.view_half = view_half;
            camera.above_status_bar = above_status_bar;
        }
    }

    /// Shows what scripts did in a step of the world.
    pub(super) fn apply_script_advance_report(&mut self, report: ScriptAdvanceReport) {
        if report.new_world_commands != 0
            && let Some(script_runtime) = &self.script_runtime
        {
            self.sequence_exit_state
                .apply_script_runtime(script_runtime);
        }
        self.apply_script_render_updates(&report.render_updates);
        self.apply_actor_motion_updates(&report.actor_motion_updates);
        if report.world_move_stopped {
            self.game_control.move_target = None;
        }
        self.console_print_script_sequence_events(&report.sequence_events);
        self.apply_script_sequence_events(&report.sequence_events);
        if !report.sequence_events.is_empty() {
            self.emit_pending_console_output();
        }
    }

    /// Draws the world and the UI as they are now. `None` while there is nothing to draw on.
    fn draw_picture(&mut self) -> Option<DrawnPicture> {
        let world_hidden = self.world_view_hidden();
        let drawn = match (
            &mut self.renderer,
            &mut self.scene_renderer,
            self.camera.as_ref(),
        ) {
            // Screens that cover both sides of the view leave the world undrawn: black behind
            // their panes.
            (Some(renderer), Some(_), _) if world_hidden => match self.console_overlay.as_ref() {
                Some(console_overlay) => {
                    renderer.render_clear_color_with_console(console_overlay, wgpu::Color::BLACK)
                }
                None => renderer.render_clear_color(wgpu::Color::BLACK),
            },
            (Some(renderer), Some(scene_renderer), Some(camera)) => {
                match (
                    self.particle_renderer
                        .as_mut()
                        .filter(|_| !self.console.hide_particles),
                    self.console_overlay.as_ref(),
                ) {
                    (Some(particle_renderer), Some(console_overlay)) => renderer
                        .render_scene_with_particles_and_console_with_camera(
                            scene_renderer,
                            particle_renderer,
                            console_overlay,
                            camera,
                        ),
                    (Some(particle_renderer), None) => renderer
                        .render_scene_with_particles_with_camera(
                            scene_renderer,
                            particle_renderer,
                            camera,
                        ),
                    (None, Some(console_overlay)) => renderer
                        .render_scene_with_console_with_camera(
                            scene_renderer,
                            console_overlay,
                            camera,
                        ),
                    (None, None) => renderer.render_scene_with_camera(scene_renderer, camera),
                }
            }
            (Some(renderer), Some(scene_renderer), None) => renderer.render_scene(scene_renderer),
            (Some(renderer), None, _) => match self.console_overlay.as_ref() {
                Some(console_overlay) => renderer.render_clear_with_console(console_overlay),
                None => renderer.render_clear(),
            },
            (None, _, _) => return None,
        };
        Some(drawn)
    }

    /// Lays the plate that says the game is loading over the picture on screen. It stays up
    /// until the next frame is drawn.
    pub(crate) fn show_loading_plate(&mut self) {
        let Some((width, height)) = self.surface_size() else {
            return;
        };
        if self.console_overlay.is_none() {
            return;
        }
        // What comes after a movie comes out of the dark, not out of what was there before it.
        let after_movie = self.loading_ahead.is_some();
        let mut frame = if after_movie {
            Default::default()
        } else {
            self.console_overlay_frame(width, height)
        };
        frame.panels.push(self.panel_skin.loading.clone());
        if let (Some(renderer), Some(overlay)) = (&self.renderer, &mut self.console_overlay) {
            overlay.update_frame(renderer.device(), renderer.queue(), width, height, &frame);
        }
        let drawn = match (&mut self.renderer, &self.console_overlay) {
            (Some(renderer), Some(overlay)) if after_movie => {
                Some(renderer.render_clear_color_with_console(overlay, wgpu::Color::BLACK))
            }
            _ => self.draw_picture(),
        };
        if let Some(Err(error)) = drawn {
            tracing::warn!("no loading plate: {error}");
        }
    }

    pub(crate) fn on_redraw_requested(&mut self, event_loop: &ActiveEventLoop) {
        if self.console.max_fps > 0.
            && let Some(last) = self.console.last_draw
        {
            let budget = std::time::Duration::from_secs_f64(1. / self.console.max_fps as f64);
            if let Some(rest) = budget.checked_sub(last.elapsed()) {
                std::thread::sleep(rest);
            }
        }
        let frame_start = Instant::now();
        // The loading of a scene is not a slow frame.
        if let Some(last) = self.console.last_draw.replace(frame_start)
            && !self.scene_just_loaded
        {
            self.performance.frame(frame_start - last);
        }
        self.scene_just_loaded = false;
        self.sync_game_pause();
        self.sync_background_volume();
        // The world moves on by the game clock's step: nothing while the game is paused.
        let game_step = re_core::clock::tick(frame_start);
        let game_now = re_core::clock::now();
        let simulation_dt = game_step.as_secs_f32().min(0.05);
        self.game_frame_dt = simulation_dt;
        self.report_player_position_jump();
        self.report_actor_model_drift();
        let camera_start = Instant::now();
        self.advance_camera_path(simulation_dt);
        self.advance_cutscene_camera(simulation_dt);
        self.apply_keyboard_camera_motion();
        self.advance_player_camera();
        self.sync_camera_view_area();
        self.sync_cursor_confinement();
        self.sync_spatial_audio();
        let camera_ms = elapsed_ms(camera_start);

        let scene_update_start = Instant::now();
        let animation_time_ms = game_now
            .saturating_duration_since(*self.animation_start.get_or_insert(game_now))
            .as_millis() as u64;
        let screen_effect_time_ms = self
            .script_runtime
            .as_ref()
            .map(|runtime| runtime.current_game_time_ms(game_now));
        let frozen_model_thing_guids = self
            .script_runtime
            .as_ref()
            .map(frozen_model_animation_thing_guids)
            .filter(|guids| !guids.is_empty());
        let conversation_lipsync_update = self.conversation_lipsync.as_ref().map(|state| {
            let sample = self
                .audio
                .as_ref()
                .and_then(AudioRuntime::conversation_voice_position)
                .and_then(|position| conversation_lipsync_sample(position, &state.shape_timeline));
            (state.speaker_guid, sample)
        });
        if let Some((speaker_guid, sample)) = conversation_lipsync_update {
            self.shape_mouth(speaker_guid, sample);
        }
        self.update_spoken_line(game_now);
        // The lights of things take their places before the scene animates, so the models they
        // fall on and the shadows they cast follow them in the same frame.
        self.sync_thing_lights(game_now);
        self.sync_surface_marks(game_now);
        let crossed_animation_events = if let (Some(renderer), Some(scene_renderer)) =
            (&self.renderer, &mut self.scene_renderer)
        {
            let crossed_animation_events = scene_renderer.set_animation_time_ms(
                renderer.queue(),
                animation_time_ms,
                frozen_model_thing_guids.as_ref(),
            );
            if let Some(screen_effect_time_ms) = screen_effect_time_ms {
                scene_renderer.set_screen_effect_time_ms(renderer.queue(), screen_effect_time_ms);
            }
            crossed_animation_events
        } else {
            Vec::new()
        };
        self.sync_runtime_model_scale(game_now);
        self.sync_runtime_model_attachments();
        self.sync_runtime_model_alpha(game_now);
        self.sync_runtime_model_shells(game_now);
        self.consume_footstep_animation_events(&crossed_animation_events);
        self.consume_foley_animation_events(&crossed_animation_events);
        self.consume_combat_animation_events(&crossed_animation_events);
        self.consume_keytag_animation_events(&crossed_animation_events);
        let scene_update_ms = elapsed_ms(scene_update_start);

        let particle_update_start = Instant::now();
        self.sync_runtime_particle_positions();
        let camera_eye = self.camera.as_ref().map(|camera| camera.eye_position());
        let twinkle_collision = self.player.as_ref().map(|player| &player.collision);
        let twinkle_runtime_collision = self.script_runtime.as_ref();
        if let (Some(renderer), Some(particle_runtime)) =
            (&self.renderer, &mut self.particle_runtime)
        {
            particle_runtime.set_view_position(camera_eye);
            particle_runtime.set_density(self.options.particle_density());
            let mut billboards = particle_runtime.advance_and_snapshot(animation_time_ms);
            if let (Some(script_runtime), Some(game_time_ms), Some(particle_plan)) = (
                self.script_runtime.as_ref(),
                screen_effect_time_ms,
                self.particle_fx_plan_cache.as_ref(),
            ) && let Some(flare_texture_index) = particle_plan
                .textures
                .iter()
                .position(|texture| texture.name.eq_ignore_ascii_case("LensFlare_object.tga"))
            {
                billboards.extend(
                    script_runtime.lens_flare_billboards(game_time_ms, flare_texture_index),
                );
            } else if let (None, Some(particle_plan)) = (
                self.script_runtime.as_ref(),
                self.particle_fx_plan_cache.as_ref(),
            ) && let Some(flare_texture_index) = particle_plan
                .textures
                .iter()
                .position(|texture| texture.name.eq_ignore_ascii_case("LensFlare_object.tga"))
            {
                billboards.extend(particle_runtime.authored_lens_flare_billboards(
                    animation_time_ms.min(u32::MAX as u64) as u32,
                    flare_texture_index,
                ));
            }
            if let Some(particle_plan) = self.particle_fx_plan_cache.as_ref()
                && let Some(walk_target_texture_index) = particle_plan
                    .textures
                    .iter()
                    .position(|texture| texture.name.eq_ignore_ascii_case("WalkTarget.tga"))
            {
                billboards.extend(
                    particle_runtime.walk_target_billboards(game_now, walk_target_texture_index),
                );
            }
            billboards.extend(particle_runtime.twinkle_billboards(
                game_now,
                camera_eye,
                twinkle_collision,
                twinkle_runtime_collision,
            ));
            let upload = re_render::build_particle_billboard_upload(&billboards);
            // A renderer lacking a texture a particle now uses is built again with it, keeping
            // the textures it had; textures that cannot be read do not count.
            let mut kept_textures = BTreeSet::new();
            if let (Some(particle_renderer), Some(particle_plan)) = (
                self.particle_renderer.as_ref(),
                self.particle_fx_plan_cache.as_ref(),
            ) && billboards
                .iter()
                .flat_map(|billboard| billboard.texture_indices.iter().copied())
                .any(|index| {
                    !particle_renderer.has_texture(index)
                        && particle_plan.textures.get(index).is_some_and(|texture| {
                            let key = texture.name.to_ascii_lowercase();
                            !self.particle_texture_cache.missing.contains_key(&key)
                                && !self.particle_texture_cache.decode_errors.contains_key(&key)
                        })
                })
            {
                kept_textures.extend(particle_renderer.texture_indices());
                self.particle_renderer = None;
            }
            if let Some(particle_renderer) = &mut self.particle_renderer {
                particle_renderer.replace_upload(renderer.device(), upload);
            } else if !billboards.is_empty()
                && let Some(particle_plan) = self.particle_fx_plan_cache.as_ref()
            {
                // The walk target and lens flare textures are kept ready, as at scene load.
                let engine_textures = ["LensFlare_object.tga", "WalkTarget.tga"]
                    .into_iter()
                    .filter_map(|name| {
                        particle_plan
                            .textures
                            .iter()
                            .position(|texture| texture.name.eq_ignore_ascii_case(name))
                    });
                let texture_indices = billboards
                    .iter()
                    .flat_map(|billboard| billboard.texture_indices.iter().copied())
                    .chain(kept_textures)
                    .chain(engine_textures)
                    .chain(particle_runtime.twinkle_texture_indices())
                    .collect::<BTreeSet<_>>();
                let texture_report = load_particle_texture_uploads_for_indices(
                    &self.provider,
                    particle_plan,
                    texture_indices,
                    &mut self.particle_texture_cache,
                );
                match re_render::ParticleRenderPipeline::new(
                    renderer.device(),
                    renderer.queue(),
                    renderer.scene_format(),
                    upload,
                    &texture_report.textures,
                ) {
                    Ok(pipeline) => self.particle_renderer = Some(pipeline),
                    Err(error) => self
                        .console
                        .runtime
                        .print(format!("particle_runtime_pipeline_error {error}")),
                }
            }
        }
        let object_spawns = self
            .particle_runtime
            .as_mut()
            .map(WindowSceneParticleRuntime::drain_object_spawns)
            .unwrap_or_default();
        if !object_spawns.is_empty() {
            let now = game_now;
            let mut render_updates = Vec::new();
            if let Some(script_runtime) = &mut self.script_runtime {
                for object_spawn in &object_spawns {
                    let report = script_runtime.spawn_particle_object(
                        object_spawn.owner_guid,
                        &object_spawn.spawn,
                        now,
                    );
                    render_updates.extend(report.render_updates);
                }
            }
            if !render_updates.is_empty() {
                self.apply_script_render_updates(&render_updates);
            }
        }
        self.tell_where_the_player_stands();
        let script_advance_report = if let Some(script_runtime) = &mut self.script_runtime {
            let collision = self.player.as_ref().map(|player| &player.collision);
            Some(script_runtime.advance_timers(collision))
        } else {
            None
        };
        let world_move_stopped = script_advance_report
            .as_ref()
            .is_some_and(|report| report.world_move_stopped);
        if let Some(report) = script_advance_report {
            self.apply_script_advance_report(report);
        }
        self.advance_actor_discipline_casts();
        self.advance_feeding(if world_move_stopped {
            0.0
        } else {
            simulation_dt
        });
        self.advance_game_over();
        self.advance_majesty_state();
        self.advance_actor_combat_targets();
        self.advance_pending_combat_attacks();
        self.advance_active_projectiles(simulation_dt);
        let explosion_update_now = game_now;
        self.advance_active_explosions(explosion_update_now);
        self.advance_active_nex_things(explosion_update_now);
        self.advance_pending_motion_restores();
        self.advance_shown_actions();
        self.advance_actor_idles();
        if !world_move_stopped {
            self.advance_dazed_locomotion(simulation_dt);
            self.advance_mesmerized_locomotion(simulation_dt);
            self.advance_afraid_locomotion(simulation_dt);
        }
        self.advance_possessing_state();
        if !world_move_stopped {
            self.advance_pedwander_locomotion(simulation_dt);
            self.advance_pedfly_locomotion(simulation_dt);
            self.advance_pet_locomotion(simulation_dt);
            self.advance_npc_chase(simulation_dt);
            self.advance_party_chase(simulation_dt);
            self.advance_party_follow_locomotion(simulation_dt);
        }
        self.advance_entered_triggers();
        self.advance_player_combat();
        self.advance_npc_combat();
        self.advance_actor_effects();
        self.play_actor_hurts();
        self.advance_actor_conditions();
        // A conversation started this frame reaches its first line in it too, so the camera
        // the line takes and the status bar the conversation hides go together.
        if !self.scene_just_loaded
            && let Some(report) = self
                .script_runtime
                .as_mut()
                .map(|runtime| runtime.advance_conversations())
        {
            self.apply_script_advance_report(report);
        }
        self.sync_runtime_model_rollover(simulation_dt);
        self.sync_runtime_model_viewer_visibility();
        self.sync_runtime_model_surface_visibility();
        self.sync_player_health_from_script_runtime();
        self.update_quest_flash(frame_start);
        let particle_update_ms = elapsed_ms(particle_update_start);

        let console_update_start = Instant::now();
        self.sync_status_bar_heads();
        let console_size = self
            .renderer
            .as_ref()
            .map(|renderer| (renderer.config().width, renderer.config().height));
        let console_frame =
            console_size.map(|(width, height)| self.console_overlay_frame(width, height));
        if let Some(window) = self.window.clone() {
            let custom_cursor_visible = console_frame.as_ref().is_some_and(|frame| {
                frame.held_inventory_item.is_some()
                    || frame
                        .discipline
                        .as_ref()
                        .is_some_and(|pane| pane.drag_cursor.is_some())
            });
            let look = self.cursor_look(custom_cursor_visible);
            let blank = self.wear_cursor(&window, look);
            // The mouse cursor is hidden while a script holds the camera, unless a
            // conversation waits for an answer to be picked.
            window.set_cursor_visible(
                !(custom_cursor_visible && !blank)
                    && !(self.script_camera_owned && self.conversation_choices.is_none())
                    && !self.first_person_view,
            );
        }
        if let (Some(renderer), Some(console_overlay)) = (&self.renderer, &mut self.console_overlay)
        {
            console_overlay.update_frame(
                renderer.device(),
                renderer.queue(),
                renderer.config().width,
                renderer.config().height,
                console_frame
                    .as_ref()
                    .expect("console frame was built from renderer"),
            );
        }
        let console_update_ms = elapsed_ms(console_update_start);

        // A scene loaded during this frame has had no turn to move its camera, pose its models
        // or fade yet: the last picture stays up until the next frame has done that.
        if self.scene_just_loaded {
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }

        // Scripts may have hidden or shown the status bar since the frame began.
        self.sync_camera_view_area();
        let render_start = Instant::now();
        let Some(result) = self.draw_picture() else {
            return;
        };
        let render_ms = elapsed_ms(render_start);
        let surface_timing = self
            .renderer
            .as_ref()
            .map(re_render::SurfaceRenderer::last_frame_timing)
            .unwrap_or_default();
        // Counting what is in view takes a while: only for a frame that is told about.
        let counted = self.perf.report_is_due() || elapsed_ms(frame_start) >= SLOW_FRAME_MS;
        let scene_stats = self
            .scene_renderer
            .as_ref()
            .filter(|_| counted)
            .map(|scene| scene.stats());
        let scene_animation_timing = self
            .scene_renderer
            .as_ref()
            .map(|scene| scene.last_animation_update_timing())
            .unwrap_or_default();
        let particle_stats = self
            .particle_renderer
            .as_ref()
            .map(|particles| particles.stats());
        let diagnostics = WindowFrameDiagnostics {
            frame_ms: elapsed_ms(frame_start),
            camera_ms,
            scene_update_ms,
            scene_anim_total_ms: scene_animation_timing.total_ms,
            scene_anim_light_styles_ms: scene_animation_timing.light_styles_ms,
            scene_anim_visible_ms: scene_animation_timing.visible_model_drawables_ms,
            scene_anim_model_ms: scene_animation_timing.model_animation_ms,
            scene_anim_model_light_ms: scene_animation_timing.model_light_styles_ms,
            scene_anim_material_ms: scene_animation_timing.material_animation_ms,
            particle_update_ms,
            console_update_ms,
            render_ms,
            surface_acquire_ms: surface_timing.acquire_ms,
            surface_encode_ms: surface_timing.encode_ms,
            surface_submit_present_ms: surface_timing.submit_present_ms,
            draw_items: scene_stats.as_ref().map_or(0, |stats| stats.draw_items),
            visible_draw_items: scene_stats
                .as_ref()
                .map_or(0, |stats| stats.visible_draw_items),
            culled_draw_items: scene_stats
                .as_ref()
                .map_or(0, |stats| stats.culled_draw_items),
            world_dynamic_lights: scene_stats
                .as_ref()
                .map_or(0, |stats| stats.world_dynamic_lights),
            world_shadowblobs: scene_stats
                .as_ref()
                .map_or(0, |stats| stats.world_shadowblobs),
            silhouette_shadows: scene_stats
                .as_ref()
                .map_or(0, |stats| stats.silhouette_shadows),
            model_animation_drawables: scene_stats
                .as_ref()
                .map_or(0, |stats| stats.model_animation_drawables),
            visible_model_drawables: scene_stats
                .as_ref()
                .map_or(0, |stats| stats.visible_model_drawables),
            model_light_style_vertices: scene_stats
                .as_ref()
                .map_or(0, |stats| stats.model_light_style_vertices),
            particle_billboards: particle_stats.as_ref().map_or(0, |stats| stats.billboards),
            particle_draw_items: particle_stats.as_ref().map_or(0, |stats| stats.draw_items),
            status: result.as_ref().ok().copied(),
        };
        if diagnostics.frame_ms >= SLOW_FRAME_MS {
            println!("slow_frame {}", format_frame_diagnostics(diagnostics));
        }
        if let Some(line) = self.perf.record(diagnostics) {
            println!("{line}");
            self.console.runtime.print(line);
        }
        match result {
            Ok(re_render::SurfaceFrameStatus::Presented)
            | Ok(re_render::SurfaceFrameStatus::PresentedSuboptimal) => {
                self.process_one_static_scene_preload();
            }
            Ok(re_render::SurfaceFrameStatus::Reconfigured)
            | Ok(re_render::SurfaceFrameStatus::SkippedTimeout)
            | Ok(re_render::SurfaceFrameStatus::SkippedOccluded) => {
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            Err(error) => {
                self.failure = Some(anyhow::anyhow!("render frame failed: {error}"));
                event_loop.exit();
            }
        }
    }
}
