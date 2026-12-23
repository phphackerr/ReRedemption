use crate::*;

mod away;
mod clicks;
pub(crate) mod credits;
pub(crate) mod cursor;
mod dialogs;
#[cfg(test)]
mod every_level;
// They open a hidden window from beside the main thread, which only Windows allows.
#[cfg(all(test, windows))]
mod every_scene;
mod frame;
pub(crate) mod hotkeys;
mod keyboard;
mod leave;
mod mouse;
pub(crate) mod options;
mod placement;
mod pointer;
pub(crate) mod saves;
mod touch;
mod typing;
pub(crate) use typing::TypedKeys;
pub(crate) mod video;

pub(crate) fn status_party_current_only_modifier(keys: &re_input::KeyboardState) -> bool {
    keys.control() || keys.shift()
}

pub(crate) fn status_party_regroup_active(keys: &re_input::KeyboardState) -> bool {
    !keys.shift()
}

fn backend(chosen: re_config::Backend) -> Option<wgpu::Backend> {
    use re_config::Backend;
    Some(match chosen {
        Backend::Auto => return None,
        Backend::Dx12 => wgpu::Backend::Dx12,
        Backend::Vulkan => wgpu::Backend::Vulkan,
        Backend::Metal => wgpu::Backend::Metal,
        Backend::OpenGl => wgpu::Backend::Gl,
    })
}

/// How the window covers the screen, or `None` for a window like any other. A screen that has
/// no such resolution keeps its own. It also keeps its refresh rate where it can.
fn full_screen(
    display: re_config::DisplayMode,
    size: PhysicalSize<u32>,
    monitor: Option<winit::monitor::MonitorHandle>,
) -> Option<winit::window::Fullscreen> {
    use re_config::DisplayMode;
    use winit::window::Fullscreen;
    let mode = match display {
        DisplayMode::Window => return None,
        DisplayMode::Borderless => None,
        DisplayMode::FullScreen => monitor.and_then(|monitor| {
            let rate = monitor.refresh_rate_millihertz();
            let modes = monitor.video_modes().filter(|mode| mode.size() == size);
            modes.max_by_key(|mode| {
                let own_rate = Some(mode.refresh_rate_millihertz()) == rate;
                (mode.bit_depth(), own_rate, mode.refresh_rate_millihertz())
            })
        }),
    };
    Some(mode.map_or(Fullscreen::Borderless(None), Fullscreen::Exclusive))
}

/// Going back on a phone is what Escape is on a keyboard.
fn skips_video(key: &winit::keyboard::Key) -> bool {
    use winit::keyboard::{Key, NamedKey};
    matches!(
        key,
        Key::Named(NamedKey::Space | NamedKey::Enter | NamedKey::Escape | NamedKey::BrowserBack)
    )
}

/// A mouse moved by more than this many counts at once is in somebody's hand.
const MOUSE_TAKES_OVER: f64 = 2.5;

impl WindowShell {
    /// The UI's drawing with all of its skins and fonts.
    pub(crate) fn overlay_for(
        &self,
        renderer: &re_render::SurfaceRenderer,
    ) -> re_render::UiOverlayPipeline {
        let mut console_overlay =
            re_render::UiOverlayPipeline::new(renderer.device(), renderer.surface_format());
        console_overlay.set_rollover_font(self.rollover_font.clone());
        console_overlay.set_rollover_backgrounds(
            renderer.device(),
            renderer.queue(),
            self.rollover_backgrounds.as_ref(),
        );
        console_overlay.set_advancement_skin(
            renderer.device(),
            renderer.queue(),
            self.advancement_skin.as_ref(),
        );
        console_overlay.set_frontend_menu_skin(
            renderer.device(),
            renderer.queue(),
            self.frontend_menu_skin.as_ref(),
        );
        console_overlay.set_quest_skin(
            renderer.device(),
            renderer.queue(),
            self.quest_skin.as_ref(),
        );
        console_overlay.set_inventory_skin(
            renderer.device(),
            renderer.queue(),
            self.inventory_skin.as_ref(),
        );
        console_overlay.set_status_bar_skin(
            renderer.device(),
            renderer.queue(),
            self.status_bar_skin.as_ref(),
        );
        let art = load_window_touch_art(&self.provider);
        console_overlay.set_touch_art(
            renderer.device(),
            renderer.queue(),
            art.each_ref().map(Option::as_ref),
        );
        console_overlay.set_conversation_skin(
            renderer.device(),
            renderer.queue(),
            self.conversation_skin.as_ref(),
        );
        console_overlay.set_buy_sell_skin(
            renderer.device(),
            renderer.queue(),
            self.buy_sell_skin.as_ref(),
        );
        console_overlay.set_panel_textures(
            renderer.device(),
            renderer.queue(),
            &self.panel_skin.pictures,
        );
        console_overlay.set_read_text_skin(
            renderer.device(),
            renderer.queue(),
            self.read_text_skin.as_ref(),
        );
        console_overlay.set_rollover_large_font(self.rollover_large_font.clone());
        console_overlay.set_scene_title_font(self.scene_title_font.clone());
        console_overlay.set_game_over_font(self.game_over_font.clone());
        console_overlay.set_status_bar_font(self.status_bar_font.clone());
        console_overlay.set_escape_menu_skin(
            renderer.device(),
            renderer.queue(),
            self.escape_menu_skin.as_ref(),
        );
        console_overlay.set_rollover_large_backgrounds(
            renderer.device(),
            renderer.queue(),
            self.rollover_large_backgrounds.as_ref(),
        );
        console_overlay
    }
}

impl ApplicationHandler for WindowShell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            self.come_back(event_loop);
            return;
        }

        let attrs = Window::default_attributes()
            .with_title("ReRedemption")
            .with_inner_size(self.options.window_size())
            .with_fullscreen(
                (self.engine.display == re_config::DisplayMode::Borderless)
                    .then_some(winit::window::Fullscreen::Borderless(None)),
            );
        #[cfg(target_os = "windows")]
        let attrs = {
            use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
            // The program carries its icon; a test does not.
            let icon = |size| {
                let size = winit::dpi::PhysicalSize::new(size, size);
                winit::window::Icon::from_resource(1, Some(size)).ok()
            };
            attrs
                .with_window_icon(icon(32))
                .with_taskbar_icon(icon(256))
        };
        let window = event_loop
            .create_window(attrs)
            .expect("winit window creation failed");
        if self.engine.display == re_config::DisplayMode::Window {
            placement::place(&window, self.options.window_size());
        }
        window.set_ime_allowed(false);
        self.pads.source.start();
        self.make_cursors(event_loop, window.inner_size().height);
        self.autosaves = true;
        let window = Arc::new(window);
        let mut config = re_render::RenderSurfaceConfig::from_window_size(window.inner_size());
        if self.engine.frame_rate != re_config::FrameRate::VSync {
            config.present_mode = wgpu::PresentMode::Immediate;
        }
        config.backend = backend(self.engine.backend);
        let renderer =
            match pollster::block_on(re_render::SurfaceRenderer::new(window.clone(), config)) {
                Ok(renderer) => renderer,
                Err(error) => {
                    self.failure = Some(anyhow::anyhow!("failed to create renderer: {error}"));
                    event_loop.exit();
                    return;
                }
            };
        // DirectX cannot begin to draw on a screen that has just changed its resolution, so the
        // screen changes only now that the renderer is there.
        if self.engine.display == re_config::DisplayMode::FullScreen {
            let monitor = window.current_monitor();
            let monitor = monitor.or_else(|| event_loop.primary_monitor());
            window.set_fullscreen(full_screen(
                self.engine.display,
                self.options.window_size(),
                monitor,
            ));
        }
        info!(
            ?config,
            state = ?renderer.backend_state(),
            surface = ?renderer.config(),
            "created window renderer"
        );
        self.static_scene_preload_worker = Some(start_window_static_scene_preload_worker(
            self.game_data.clone(),
            self.user_folder.clone(),
            self.bitmap_cache.clone(),
        ));
        let mut loaded_scene_path = self.scene_path.clone();
        let (
            scene_renderer,
            scene_plan,
            scene_upload,
            scene_bounds,
            particle_renderer,
            particle_runtime,
            script_runtime,
            player,
            scene_music_name,
            scene_ambient_sound_name,
            scene_sector_sounds,
            scene_point_sounds,
        ) = match self.current_request.as_ref() {
            Some(request) => {
                let load_started = Instant::now();
                match load_window_request_pipeline(
                    &self.provider,
                    request,
                    &SceneGpu::of(&renderer),
                    &mut self.static_scene_cache,
                    &mut self.bitmap_cache,
                    &mut self.particle_texture_cache,
                    &mut self.render_build_cache,
                    &mut self.particle_fx_plan_cache,
                    &mut self.particle_runtime_config_cache,
                    &mut self.codex_runtime_template,
                    self.game_fast_random.clone(),
                    &self.sequence_exit_state,
                    &self.persistent_rpg_state,
                    None,
                    &mut SceneGuidContext::new(None, &mut self.thing_guid_tables),
                ) {
                    Ok(mut loaded) => {
                        if let Some(runtime) = loaded.script_runtime.as_mut() {
                            runtime.begin_scene();
                        }
                        let load_ms = load_started.elapsed().as_secs_f64() * 1000.0;
                        println!(
                            "window_load request={} scene={} load_ms={load_ms:.1}",
                            request.label(),
                            loaded.scene_path
                        );
                        loaded_scene_path = Some(loaded.scene_path);
                        self.current_request = Some(loaded.resolved_request);
                        (
                            loaded.scene_renderer,
                            loaded.scene_plan,
                            loaded.scene_upload,
                            loaded.scene_bounds,
                            loaded.particle_renderer,
                            loaded.particle_runtime,
                            loaded.script_runtime,
                            loaded.player,
                            loaded.music_name,
                            loaded.ambient_sound_name,
                            loaded.sector_sounds,
                            loaded.point_sounds,
                        )
                    }
                    Err(error) => {
                        let request = request.label();
                        self.failure =
                            Some(error.context(format!("failed to load window request {request}")));
                        event_loop.exit();
                        return;
                    }
                }
            }
            None => (
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Vec::new(),
                Vec::new(),
            ),
        };
        let camera = scene_upload
            .as_ref()
            .map(|upload| default_window_camera(upload, scene_bounds));
        self.window_id = Some(window.id());
        self.performance_letter_size = None;
        self.console_overlay = Some(self.overlay_for(&renderer));
        self.renderer = Some(renderer);
        self.scene_renderer = scene_renderer;
        self.scene_plan = scene_plan;
        self.removed_dynamic_model_guids.clear();
        self.dynamic_model_attachments.clear();
        self.thing_lights.clear();
        self.surface_marks.clear();
        self.model_surface_weapon_by_actor.clear();
        self.open_hands_shown.clear();
        self.scene_upload = scene_upload;
        self.scene_bounds = scene_bounds;
        self.particle_renderer = particle_renderer;
        self.particle_runtime = particle_runtime;
        self.script_runtime = script_runtime;
        if let Some(audio) = &mut self.audio {
            audio.stop_read_text();
            audio.stop_music();
            audio.stop_ambient();
            audio.stop_scene_environment_sounds();
            if let Some(name) = scene_music_name.as_deref()
                && let Err(error) = audio.start_music(&self.provider, name, 1.0)
            {
                eprintln!("audio_scene_music failed sound={name}: {error:#}");
            }
            if let Some(name) = scene_ambient_sound_name.as_deref()
                && let Err(error) = audio.start_ambient(&self.provider, name, 1.0)
            {
                eprintln!("audio_scene_ambient failed sound={name}: {error:#}");
            }
        }
        self.clear_moving_foley();
        self.read_text = None;
        self.read_text_script_guid = 0;
        self.read_text_owner_guid = 0;
        self.buy_sell = None;
        self.advancement = None;
        self.scene_sector_sounds = scene_sector_sounds;
        self.scene_point_sounds = scene_point_sounds;
        self.player = player;
        self.sync_initial_script_render_state();
        self.sync_player_controller_to_initial_script_transform();
        if let Some(script_runtime) = &self.script_runtime {
            self.sequence_exit_state
                .apply_script_runtime(script_runtime);
        }
        self.camera = camera;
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
        self.scene_path = loaded_scene_path;
        self.start_scene_title();
        self.schedule_neighbor_static_preloads();
        window.request_redraw();
        self.window = Some(window);
        self.window_focused = true;
        if self.frontend_menu.is_some() {
            self.start_frontend_videos();
        }
        self.update_window_title();
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.go_away();
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        // Raw mouse motion keeps arriving while the cursor rests against a window edge, which
        // is what turns the camera there.
        // Only motion made while the cursor is held inside the window counts; motion made with
        // the cursor elsewhere must not turn the camera once play resumes.
        if let winit::event::DeviceEvent::MouseMotion { delta } = event
            && self.window_focused
            && delta.0.hypot(delta.1) > MOUSE_TAKES_OVER
        {
            self.mouse_leads();
        }
        if let winit::event::DeviceEvent::MouseMotion { delta } = event
            && self.window_focused
            && self.cursor_confined
        {
            self.desktop_input.pointer.raw_motion[0] += delta.0;
            self.desktop_input.pointer.raw_motion[1] += delta.1;
            if self.player_camera_steerable()
                && let Some(window) = &self.window
            {
                window.request_redraw();
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        if Some(window_id) != self.window_id {
            return;
        }

        if self.video.active() {
            match &event {
                WindowEvent::CloseRequested | WindowEvent::Focused(_) | WindowEvent::Resized(_) => {
                }
                WindowEvent::RedrawRequested => return self.draw_video(),
                WindowEvent::KeyboardInput { event, .. } => {
                    if event.state.is_pressed() && !event.repeat && skips_video(&event.logical_key)
                    {
                        self.video.skip();
                    }
                    return;
                }
                WindowEvent::Touch(winit::event::Touch {
                    phase: winit::event::TouchPhase::Started,
                    ..
                }) => return self.video.skip(),
                _ => return,
            }
        }
        // The button a phone goes back with.
        if let WindowEvent::KeyboardInput { event, .. } = &event
            && event.logical_key
                == winit::keyboard::Key::Named(winit::keyboard::NamedKey::BrowserBack)
        {
            if event.state.is_pressed() && !event.repeat {
                self.go_back();
            }
            return;
        }
        match &event {
            WindowEvent::MouseInput { .. } => self.mouse_leads(),
            // It is reported to have moved as windows open and close, too.
            WindowEvent::CursorMoved { .. } if self.led_without_cursor() => return,
            _ => {}
        }
        let takes_text = self.console.active || self.dialog_takes_text();
        let event = match event {
            WindowEvent::KeyboardInput {
                device_id,
                event,
                is_synthetic,
            } if takes_text && cfg!(target_os = "android") => {
                let pressed = event.state.is_pressed();
                let key = event.physical_key;
                let Some(event) = self.typed_keys.pass(key, event, pressed, Instant::now()) else {
                    return;
                };
                WindowEvent::KeyboardInput {
                    device_id,
                    event,
                    is_synthetic,
                }
            }
            event => event,
        };
        if self.dialog.is_some() && !self.console.active && self.on_dialog_event(&event) {
            return;
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput { event, .. } => self.on_keyboard_input(event_loop, event),
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Right,
                ..
            } => self.on_right_mouse_button(state),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                self.desktop_input.pointer.left_button = true;
                self.on_left_mouse_pressed();
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                self.desktop_input.pointer.left_button = false;
                self.on_left_mouse_released(&|| event_loop.exit());
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Forward,
                ..
            } => {
                self.desktop_input.pointer.free_look_button = state == ElementState::Pressed;
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Middle,
                ..
            } => {
                let pressed = state == ElementState::Pressed;
                self.desktop_input.pointer.middle_button = pressed;
                if pressed {
                    self.on_middle_mouse_pressed();
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Back,
                ..
            } => {
                self.desktop_input.pointer.first_person_button = state == ElementState::Pressed;
            }
            WindowEvent::Focused(focused) => {
                self.window_focused = focused;
                if !focused {
                    self.frontend_menu_pressed_button = None;
                    self.options.drag = None;
                    self.options.pressed = None;
                    self.desktop_input.keys.clear();
                    self.desktop_input.pointer.left_button = false;
                    self.desktop_input.pointer.middle_button = false;
                    self.desktop_input.pointer.free_look_button = false;
                    self.desktop_input.pointer.first_person_button = false;
                    self.forget_pad();
                }
                self.sync_cursor_confinement();
            }
            WindowEvent::CursorMoved { position, .. } => self.on_cursor_moved(position),
            // A cursor outside the window has no position on it, so nothing (the edge zones
            // in particular) acts on where it last was.
            WindowEvent::CursorLeft { .. } => {
                self.desktop_input.pointer.last_cursor = None;
                if self.frontend_menu.is_some()
                    && let Some(window) = &self.window
                {
                    window.request_redraw();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => self.on_mouse_wheel(delta),
            WindowEvent::Touch(touch) => self.on_touch(event_loop, touch),
            WindowEvent::Ime(event) => self.on_ime(event_loop, event),
            WindowEvent::Resized(size) => {
                self.make_cursors(event_loop, size.height);
                self.on_resized(size);
            }
            WindowEvent::RedrawRequested => self.on_redraw_requested(event_loop),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.is_away {
            event_loop.set_control_flow(winit::event_loop::ControlFlow::Wait);
            return;
        }
        self.poll_pads(&|| event_loop.exit());
        if self.poll_video() {
            event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(
                self.video.wake_at(),
            ));
            return;
        }
        event_loop.set_control_flow(match self.pads.source.news_in() {
            Some(soon) => winit::event_loop::ControlFlow::WaitUntil(Instant::now() + soon),
            None => winit::event_loop::ControlFlow::Wait,
        });
        if self.pad_used()
            && let Some(window) = &self.window
        {
            window.request_redraw();
        }
        if self.poll_stdin_console_commands(event_loop) {
            return;
        }
        if self.dialog_takes_text()
            && let Some(window) = &self.window
        {
            // The mark after the typed line blinks.
            window.request_redraw();
        }
        if self.frontend_menu == Some(WindowFrontendMenu::Credits) {
            if self.credits.finished() {
                self.open_frontend(WindowFrontendMenu::Main);
            } else if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }
        let has_material_animation = self
            .scene_renderer
            .as_ref()
            .is_some_and(|scene| scene.has_material_animation());
        let has_particle_animation = self.particle_runtime.is_some();
        let has_script_timers = self
            .script_runtime
            .as_ref()
            .is_some_and(GameRuntime::has_pending_timers);
        let has_combat = self.combat.has_pending_work()
            || !self.active_discipline_casts.is_empty()
            || self
                .script_runtime
                .as_ref()
                .is_some_and(GameRuntime::has_active_actor_targets);
        if self.camera_path.is_some()
            || self.has_active_camera_input()
            || self.player_camera_active()
            || has_material_animation
            || has_particle_animation
            || has_script_timers
            || has_combat
        {
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
    }
}

pub fn mouse_wheel_lines(delta: MouseScrollDelta) -> f32 {
    match delta {
        MouseScrollDelta::LineDelta(_, y) => y,
        MouseScrollDelta::PixelDelta(position) => (position.y as f32) / 120.0,
    }
}

pub(crate) fn run_window_shell(args: &Args) -> Result<()> {
    let event_loop = EventLoop::new()?;
    run_window_shell_with_event_loop(args, event_loop, WindowShellOptions::default())
}
