//! Per-model visual state: shells, alpha/scale ramps, attachments and shape shifts.

use super::*;

#[derive(Default)]
pub(crate) struct WindowShellOptions {
    #[cfg(target_os = "android")]
    pub(crate) android_app: Option<winit::platform::android::activity::AndroidApp>,
}

pub(crate) fn run_window_shell_with_event_loop(
    args: &Args,
    event_loop: EventLoop<()>,
    _options: WindowShellOptions,
) -> Result<()> {
    let mut provider = re_assets::AssetProvider::new();
    let start = &args.start;
    StartOptions::mount(&mut provider, &args.game_data, start.user_folder.as_deref())
        .with_context(|| format!("mounting game files at {}", args.game_data.display()))?;
    let asked = start.settings(&re_config::Settings::load_game(&provider));
    re_config::set_start_settings(asked);
    let (voice_catalog, voice_subtitle_catalog) = load_voice_catalog(&provider);
    let localized_strings = load_window_nls_catalog(&provider);
    let rollover_font = load_window_rollover_font(&provider);
    let rollover_backgrounds = load_window_rollover_backgrounds(&provider);
    let rollover_large_font = load_window_bitmap_font(&provider, r"ui\DefaultFont.nfd");
    let scene_title_font = load_window_bitmap_font(&provider, r"ui\morpheus20.nfd");
    let game_over_font = load_window_bitmap_font(&provider, r"ui\defaultFont15.nfd");
    let status_bar_font = load_window_bitmap_font(&provider, r"ui\defaultFont10.nfd");
    let game_settings = re_config::Settings::load_game(&provider);
    let player_camera = re_input::PlayerCameraRig {
        mouse_pitch: game_settings
            .flag(re_config::GAME_OPTIONS, "MousePitch")
            .unwrap_or(true),
        ..re_input::PlayerCameraRig::default()
    };
    let player_camera_auto_slew = game_settings
        .flag(re_config::GAME_OPTIONS, "AutoSlew")
        .unwrap_or(false)
        .then(re_input::AutoSlew::default);
    let engine = re_config::EngineSettings::read(&game_settings);
    re_render::set_smooth_edges(engine.smooth_edges);
    let repeat_attack = game_settings
        .flag(re_config::GAME_OPTIONS, "RepeatAttack")
        .unwrap_or(true);
    let rollover_large_backgrounds = load_window_rollover_large_backgrounds(&provider);
    // These have the most pictures, and are read side by side.
    let (advancement_skin, frontend_menu_skin, quest_skin, inventory_skin) =
        std::thread::scope(|scope| {
            let advancement = scope.spawn(|| load_window_advancement_skin(&provider));
            let frontend_menu = scope.spawn(|| load_window_frontend_menu_skin(&provider));
            let quest = scope.spawn(|| load_window_quest_skin(&provider));
            let inventory = load_window_inventory_skin(&provider);
            const PANICKED: &str = "reading the pictures of the menus panicked";
            (
                advancement.join().expect(PANICKED),
                frontend_menu.join().expect(PANICKED),
                quest.join().expect(PANICKED),
                inventory,
            )
        });
    let status_bar_skin = load_window_status_bar_skin(&provider);
    let panel_skin = load_window_panel_skin(&provider);
    let message_log = re_ui::MessageLog::new(
        status_bar_skin
            .as_ref()
            .map_or(re_ui::MESSAGE_LOG_DEFAULT_LIMIT, |skin| {
                skin.layout.message_limit
            }),
    );
    let escape_menu_skin = load_window_escape_menu_skin(&provider);
    let conversation_skin = load_window_conversation_skin(&provider);
    let buy_sell_skin = load_window_buy_sell_skin(&provider);
    let read_text_skin = load_window_read_text_skin(&provider);
    let mut audio = match AudioRuntime::open() {
        _ if start.no_sound => None,
        Ok(audio) => Some(audio),
        Err(error) => {
            eprintln!("audio_output unavailable: {error:#}");
            None
        }
    };
    println!(
        "window_console ready=true stdin=true toggle_key=Backquote interact_key=F commands=\"help map <scene.nsd> level <level.nil> chronicle <chronicle.nsc> [location] reload whereis exits scripts near [radius] interact [radius] inventory wear <item|first|worn> unwear <item|first|worn> useitem <item|first|worn> health player <on|off> noclip <on|off> cam_speed <value> teleport <x> <y> <z> gamma <value> fog <on|off> layer [name] [on|off] stats\""
    );
    let options = crate::app::options::Options::new(&provider);
    if let Some(audio) = &mut audio {
        options.apply_audio(audio);
    }
    let companion_orders = options.companion_orders();
    let new_game = start.new_game(&provider);
    let mut app = WindowShell {
        options,
        provider: provider.into(),
        audio,
        voice_catalog,
        voice_subtitle_catalog,
        localized_strings,
        rollover_font,
        rollover_backgrounds,
        rollover_large_font,
        rollover_large_backgrounds,
        scene_title_font,
        game_over_font,
        status_bar_font,
        message_log,
        message_log_grip: None,
        panel_skin,
        player_camera,
        player_camera_auto_slew,
        player_camera_glide: None,
        repeat_attack,
        companion_orders,
        advancement_skin,
        frontend_menu_skin,
        quest_skin,
        inventory_skin,
        status_bar_skin,
        escape_menu_skin,
        conversation_skin,
        buy_sell_skin,
        read_text_skin,
        game_fast_random: re_core::rng::SharedFastRandom::from_seed(fast_random_seed_ms()),
        game_data: args.game_data.clone(),
        user_folder: start.user_folder.clone(),
        engine: re_config::EngineSettings {
            display: start.display.unwrap_or(engine.display),
            frame_rate: match engine.frame_rate {
                re_config::FrameRate::VSync if start.no_vsync => re_config::FrameRate::Unlimited,
                rate => rate,
            },
            ..engine
        },
        new_game,
        current_request: args.window_request.clone(),
        video: crate::app::video::VideoPlayer::new(
            args.no_video || engine.skip_videos,
            args.video_filter
                .unwrap_or_else(|| video_filter(engine.video_scaling)),
        ),
        frontend_menu: args
            .window_request
            .is_none()
            .then_some(WindowFrontendMenu::Main),
        command_rx: Some(spawn_stdin_console_thread()),
        #[cfg(target_os = "android")]
        android_app: _options.android_app,
        ..WindowShell::default()
    };
    if let re_config::FrameRate::Limit(most) = engine.frame_rate {
        app.console.max_fps = most as f32;
    }
    app.console.performance = engine.performance;
    app.console.performance_side = engine.performance_side;
    app.hands.settings = re_config::TouchSettings::read(&game_settings);
    event_loop.run_app(&mut app)?;
    app.failure.take().map_or(Ok(()), Err)
}

fn video_filter(scaling: re_config::VideoScaling) -> re_render::VideoFilter {
    use re_config::VideoScaling as Scaling;
    use re_render::VideoFilter as Filter;
    match scaling {
        Scaling::Lanczos => Filter::Lanczos,
        Scaling::Linear => Filter::Linear,
        Scaling::CatmullRom => Filter::Enhanced,
        Scaling::Fsr => Filter::Fsr,
        Scaling::FsrDenoise => Filter::FsrDenoise,
    }
}

#[derive(Default)]
pub(crate) struct WindowShell {
    pub(crate) game_data: PathBuf,
    pub(crate) user_folder: Option<PathBuf>,
    pub(crate) engine: re_config::EngineSettings,
    /// Why the game had to end by itself.
    pub(crate) failure: Option<anyhow::Error>,
    /// Where a new game begins, when it was asked to begin elsewhere than it does.
    pub(crate) new_game: Option<WindowLoadRequest>,
    pub(crate) provider: Arc<re_assets::AssetProvider>,
    pub(crate) audio: Option<AudioRuntime>,
    pub(crate) voice_catalog: BTreeMap<String, String>,
    pub(crate) voice_subtitle_catalog: BTreeMap<String, String>,
    pub(crate) localized_strings: BTreeMap<String, String>,
    pub(crate) rollover_font: Option<re_ui::RolloverBitmapFont>,
    pub(crate) rollover_backgrounds: Option<re_ui::RolloverBackgroundAssets>,
    pub(crate) rollover_large_font: Option<re_ui::RolloverBitmapFont>,
    pub(crate) scene_title_font: Option<re_ui::RolloverBitmapFont>,
    pub(crate) game_over_font: Option<re_ui::RolloverBitmapFont>,
    /// The status bar message box's font and messages.
    pub(crate) status_bar_font: Option<re_ui::RolloverBitmapFont>,
    pub(crate) message_log: re_ui::MessageLog,
    /// The box that waits for the player's answer, and the pictures of it and other panels.
    pub(crate) dialog: Option<WindowDialog>,
    pub(crate) panel_skin: WindowPanelSkin,
    /// The game saves itself as each scene is entered.
    pub(crate) autosaves: bool,
    /// The button on the inventory pane that throws money away is held down.
    pub(crate) gold_button_pressed: bool,
    /// Where on the message box's slider the mouse holds it, up from its foot.
    pub(crate) message_log_grip: Option<f32>,
    pub(crate) scene_title: Option<WindowSceneTitle>,
    /// How the game ended, while it is told.
    pub(crate) game_over: Option<WindowGameOver>,
    /// Party members that died since the last frame.
    pub(crate) fallen_members: Vec<i32>,
    /// The hovered thing's description boxes as they fade in and out.
    pub(crate) rollover_fade: RolloverFade,
    pub(crate) rollover_large_backgrounds: Option<re_ui::RolloverBackgroundAssets>,
    pub(crate) advancement_skin: Option<re_ui::AdvancementSkinAssets>,
    pub(crate) frontend_menu_skin: Option<re_ui::FrontendMenuSkinAssets>,
    pub(crate) quest_skin: Option<re_ui::QuestSkinAssets>,
    pub(crate) inventory_skin: Option<re_ui::InventorySkinAssets>,
    pub(crate) status_bar_skin: Option<re_ui::StatusBarSkinAssets>,
    pub(crate) escape_menu_skin: Option<re_ui::EscapeMenuSkinAssets>,
    /// The conversation's boxes and the answer box's art.
    pub(crate) conversation_skin: Option<re_ui::ConversationSkinAssets>,
    /// The menu Escape opens during play, with the button the mouse holds down.
    pub(crate) escape_menu: Option<WindowEscapeMenu>,
    pub(crate) game_fast_random: re_core::rng::SharedFastRandom,
    pub(crate) scene_sector_sounds: Vec<re_scene::RenderSceneSectorSoundPlan>,
    pub(crate) scene_point_sounds: Vec<re_scene::RenderScenePointSoundPlan>,
    pub(crate) moving_foley_things: BTreeSet<i32>,
    pub(crate) scene_path: Option<String>,
    pub(crate) current_request: Option<WindowLoadRequest>,
    pub(crate) pending_teleporter_arrival: Option<WindowPendingTeleporterArrival>,
    pub(crate) command_rx: Option<Receiver<String>>,
    pub(crate) window: Option<Arc<Window>>,
    pub(crate) window_id: Option<WindowId>,
    pub(crate) renderer: Option<re_render::SurfaceRenderer>,
    pub(crate) scene_renderer: Option<re_render::SceneRenderPipeline>,
    pub(crate) scene_plan: Option<re_scene::RenderScenePlan>,
    pub(crate) scene_upload: Option<re_scene::RenderSceneUpload>,
    pub(crate) scene_bounds: Option<re_scene::SceneBounds>,
    pub(crate) particle_renderer: Option<re_render::ParticleRenderPipeline>,
    pub(crate) particle_runtime: Option<WindowSceneParticleRuntime>,
    pub(crate) script_runtime: Option<GameRuntime>,
    pub(crate) console_overlay: Option<re_render::UiOverlayPipeline>,
    pub(crate) read_text: Option<re_formats::ChronicleText>,
    pub(crate) read_text_script_guid: i32,
    pub(crate) read_text_owner_guid: i32,
    pub(crate) read_text_skin: Option<re_ui::ReadTextSkinAssets>,
    /// How far the open text is pushed up, what of its window is held down, and where on the
    /// slider the cursor took hold of it.
    pub(crate) read_text_scroll: i32,
    pub(crate) read_text_pressed: Option<re_ui::ReadTextControl>,
    pub(crate) read_text_slider_grip: f32,
    pub(crate) buy_sell: Option<WindowBuySellState>,
    pub(crate) buy_sell_skin: Option<re_ui::BuySellSkinAssets>,
    pub(crate) advancement: Option<WindowAdvancementState>,
    /// The status bar is put away by its key.
    pub(crate) status_bar_hidden: bool,
    pub(crate) quest_open: bool,
    pub(crate) inventory_open: bool,
    /// The vault screen is open beside the inventory; its OK button is held down.
    pub(crate) vault_open: bool,
    pub(crate) vault_ok_pressed: bool,
    pub(crate) character_open: bool,
    pub(crate) discipline_open: bool,
    pub(crate) discipline_pane: WindowDisciplinePaneState,
    pub(crate) map: Option<WindowMapState>,
    pub(crate) map_button_pressed: bool,
    pub(crate) regroup_button_pressed: bool,
    pub(crate) inventory_drag_item_guid: Option<i32>,
    pub(crate) inventory_drag_cell_offset: Option<(u32, u32)>,
    /// Where the pointer was when the dragged item was picked up: let go without moving away,
    /// the item stays held for the next click to put down.
    pub(crate) inventory_drag_press_cursor: Option<PhysicalPosition<f64>>,
    pub(crate) quest_flash_started_at: Option<Instant>,
    pub(crate) quest_flash_visible: bool,
    pub(crate) credits: crate::app::credits::CreditsRoll,
    pub(crate) video: crate::app::video::VideoPlayer,
    pub(crate) options: crate::app::options::Options,
    pub(crate) saves: crate::app::saves::SaveMenu,
    pub(crate) frontend_menu: Option<WindowFrontendMenu>,
    pub(crate) frontend_menu_pressed_button: Option<usize>,
    pub(crate) conversation_ui_open: bool,
    pub(crate) conversation_choices: Option<WindowConversationChoiceState>,
    /// The lines spoken so far in the running conversation.
    pub(crate) conversation_subtitles: re_ui::ConversationSubtitles,
    pub(crate) conversation_lipsync: Option<WindowConversationLipsyncState>,
    /// Who speaks a line outside a conversation, and how their mouth goes with it.
    pub(crate) spoken_lipsync: Option<WindowConversationLipsyncState>,
    /// Until when the text of a line spoken outside a conversation shows.
    pub(crate) spoken_text_until: Option<Instant>,
    pub(crate) camera: Option<re_scene::SceneDebugCamera>,
    pub(crate) camera_path: Option<WindowActiveCameraPath>,
    /// The cutscene camera a script holds, if any.
    pub(crate) cutscene_camera: Option<WindowCutsceneCamera>,
    pub(crate) script_camera_owned: bool,
    /// How the player steers the character and the camera.
    pub(crate) control_scheme: re_input::ControlScheme,
    pub(crate) player_camera: re_input::PlayerCameraRig,
    /// The camera on its way from the character led before to the one led now.
    pub(crate) player_camera_glide: Option<PlayerCameraGlide>,
    /// Turns the camera behind the player when the game's AutoSlew option is on.
    pub(crate) player_camera_auto_slew: Option<re_input::AutoSlew>,
    /// The game's RepeatAttack option: holding the button over an enemy strikes it again.
    pub(crate) repeat_attack: bool,
    /// What the game's options let companions do of their own accord.
    pub(crate) companion_orders: re_game::sim::CompanionOrders,
    pub(crate) player_camera_clock: f32,
    pub(crate) player_camera_last_frame: Option<Instant>,
    /// Where free look holds the cursor while it lasts.
    pub(crate) player_camera_free_look_anchor: Option<PhysicalPosition<f64>>,
    /// The camera looks out of the player's eyes while the first-person key is held.
    pub(crate) first_person_view: bool,
    /// The click being handled came from the middle button, which acts like a left click
    /// with Shift held.
    pub(crate) middle_click: bool,
    /// The discipline being started was cast with Space held, so it does not walk to its target.
    pub(crate) stationary_discipline_cast: bool,
    /// How far the game clock moved on this frame, in seconds.
    pub(crate) game_frame_dt: f32,
    /// Where the player stood when the last frame began, to tell when the player jumps.
    pub(crate) last_frame_player_position: Option<[f32; 3]>,
    /// Actors whose model was last seen away from where the actor stands.
    pub(crate) drifted_actor_models: BTreeSet<i32>,
    /// The player paused the game with the Pause key.
    pub(crate) pause_requested: bool,
    /// A screen that pauses the game was open last frame.
    pub(crate) pausing_screen_open: bool,
    pub(crate) window_focused: bool,
    /// The player is in another app, and there is nothing to draw on.
    pub(crate) is_away: bool,
    pub(crate) cursor_confined: bool,
    pub(crate) cursors: crate::app::cursor::CursorSet,
    pub(crate) player: Option<WindowPlayerState>,
    pub(crate) combat: WindowCombatState,
    pub(crate) active_discipline_casts: BTreeMap<i32, WindowActiveDisciplineCast>,
    pub(crate) discipline_cooldowns: BTreeMap<(i32, Option<u32>), Instant>,
    pub(crate) discipline_use_counts: BTreeMap<(i32, Option<u32>), i32>,
    pub(crate) game_control: WindowControlState,
    pub(crate) model_alpha_ramps: BTreeMap<i32, WindowModelAlphaRamp>,
    pub(crate) model_scale_ramps: BTreeMap<i32, WindowModelScaleRamp>,
    pub(crate) model_shells: BTreeMap<i32, WindowModelShellState>,
    pub(crate) actor_shape_shift_render_snapshots:
        BTreeMap<i32, WindowActorShapeShiftRenderSnapshot>,
    pub(crate) actor_shape_shift_foley_names: BTreeMap<i32, String>,
    /// Actors a conversation opened the hands of, and whether their body has such hands to
    /// show in place of its fists.
    pub(crate) open_hands_shown: BTreeMap<i32, bool>,
    pub(crate) model_surface_weapon_by_actor: BTreeMap<i32, Option<ModelSurfaceWeaponKey>>,
    pub(crate) model_rollover_target: Option<i32>,
    /// The thing the description box describes: a belt or inventory item under the pointer,
    /// else the world thing under it.
    pub(crate) rollover_described_guid: Option<i32>,
    pub(crate) model_rollover_item_usable: Option<(i32, u64, bool)>,
    pub(crate) model_rollover_intensities: BTreeMap<i32, f32>,
    /// Highlight colour of each thing that is or was under the cursor, chosen when the cursor
    /// reaches it and kept while its highlight fades out.
    pub(crate) model_rollover_colors: BTreeMap<i32, [u8; 3]>,
    pub(crate) removed_dynamic_model_guids: BTreeSet<i32>,
    pub(crate) scene_changes: SceneChanges,
    pub(crate) thing_lights: WindowThingLights,
    pub(crate) surface_marks: WindowMarks,
    pub(crate) dynamic_model_attachments: BTreeMap<i32, WindowDynamicModelAttachment>,
    pub(crate) desktop_input: DesktopInput,
    /// What was typed last, to leave out what a phone tells twice.
    pub(crate) typed_keys: TypedKeys<PhysicalKey, KeyEvent>,
    pub(crate) touch_input: TouchInputState,
    pub(crate) hands: HandControls,
    pub(crate) pads: PadControls,
    /// The stick that leads the player is out far enough for a run.
    pub(crate) stick_runs: bool,
    pub(crate) console: WindowConsoleState,
    pub(crate) animation_start: Option<Instant>,
    /// A scene was loaded during the current frame.
    pub(crate) scene_just_loaded: bool,
    pub(crate) perf: WindowPerfDiagnostics,
    pub(crate) performance: Performance,
    /// The size the system's font was last made ready in for the overlay there is.
    pub(crate) performance_letter_size: Option<u32>,
    pub(crate) bitmap_cache: BitmapTextureLoadCache,
    pub(crate) particle_texture_cache: ParticleTextureLoadCache,
    pub(crate) render_build_cache: re_scene::RenderSceneBuildCache,
    pub(crate) particle_fx_plan_cache: Option<re_scene::ParticleFxRuntimePlan>,
    pub(crate) particle_runtime_config_cache: Option<Vec<re_scene::ParticleEmitterRuntimeConfig>>,
    pub(crate) codex_runtime_template: Option<re_game::CodexScriptRuntime>,
    pub(crate) persistent_rpg_state: PersistentRpgState,
    pub(crate) motion_animation_cache: BTreeMap<String, Option<re_formats::NadAnimation>>,
    pub(crate) status_bar_heads: StatusBarHeadsState,
    pub(crate) sequence_exit_state: SequenceExitState,
    /// The scene loading while a movie plays.
    pub(crate) loading_ahead: Option<SceneLoadAhead>,
    /// Scenes planned ahead, by path.
    pub(crate) static_scene_cache: BTreeMap<String, PlannedScene>,
    /// The guids the things of each scene went by when it was last loaded, by its path.
    pub(crate) thing_guid_tables: BTreeMap<String, re_scene::templates::ThingGuids>,
    pub(crate) static_scene_preload_queue: VecDeque<WindowStaticScenePreloadTarget>,
    pub(crate) static_scene_preload_keep: BTreeSet<String>,
    pub(crate) static_scene_preload_generation: u64,
    pub(crate) static_scene_preload_worker: Option<WindowStaticScenePreloadWorker>,
    #[cfg(target_os = "android")]
    pub(crate) android_app: Option<winit::platform::android::activity::AndroidApp>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WindowDynamicModelAttachment {
    pub(crate) parent_guid: i32,
    pub(crate) bone_index: i32,
    pub(crate) relative_matrix: [f32; 12],
    pub(crate) flags: i32,
}

pub(crate) fn actor_rollover_argb(health: f32, max_health: f32) -> u32 {
    let health = if health.is_finite() {
        health.max(0.0)
    } else {
        0.0
    };
    let max_health = if max_health.is_finite() {
        max_health.max(0.0)
    } else {
        0.0
    };
    // Uses health / (maxHealth + 1) * 255 and the classic 12582912.0
    // float-to-nearest-integer trick, then emits ARGB(255, 255, n, n).
    let shade = ((health / (max_health + 1.0)) * 255.0)
        .round()
        .clamp(0.0, 255.0) as u32;
    0xffff_0000 | (shade << 8) | shade
}

pub(crate) fn model_rollover_intensity(current: f32, active: bool, dt: f32) -> f32 {
    let current = if current.is_finite() {
        current.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
    if active {
        (current + 3.0 * dt).min(1.0)
    } else {
        (current - 3.0 * dt).max(0.0)
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowModelAlphaRamp {
    pub(crate) command: re_game::RuntimeAlphaState,
    pub(crate) start_alpha: f32,
    pub(crate) current_alpha: f32,
    pub(crate) started_at: Instant,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowModelScaleRamp {
    pub(crate) command: re_game::RuntimeScaleState,
    pub(crate) start_scale: [f32; 3],
    pub(crate) current_scale: [f32; 3],
    /// The scale of the last frame.
    pub(crate) shown_scale: [f32; 3],
    pub(crate) started_at: Instant,
}

#[derive(Debug, Clone)]
pub(crate) struct WindowModelShellState {
    pub(crate) material_name: String,
    pub(crate) flags: u32,
    pub(crate) start_alpha: f32,
    pub(crate) end_alpha: f32,
    pub(crate) current_alpha: f32,
    pub(crate) ramp_seconds: f32,
    pub(crate) phase_started_at: Instant,
}

pub(crate) fn shell_clamp_alpha(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub(crate) fn shell_intensity_at(state: &WindowModelShellState, now: Instant) -> (f32, bool) {
    if !state.ramp_seconds.is_finite() || state.ramp_seconds <= 0.0 {
        return (shell_clamp_alpha(state.end_alpha), true);
    }
    let elapsed = now
        .saturating_duration_since(state.phase_started_at)
        .as_secs_f32();
    let phase = (elapsed / state.ramp_seconds).clamp(0.0, 1.0);
    (
        state.start_alpha + (state.end_alpha - state.start_alpha) * phase,
        phase >= 1.0,
    )
}

pub(crate) fn model_alpha_ramp_value(
    start_alpha: f32,
    target_alpha: f32,
    ramp_milliseconds: f32,
    elapsed_seconds: f32,
) -> f32 {
    if !target_alpha.is_finite() {
        return 1.0;
    }
    if !ramp_milliseconds.is_finite() || ramp_milliseconds <= 0.0 {
        return target_alpha;
    }
    let elapsed_seconds = if elapsed_seconds.is_finite() {
        elapsed_seconds.max(0.0)
    } else {
        ramp_milliseconds * 0.001
    };
    let ramp_seconds = ramp_milliseconds * 0.001;
    let t = (elapsed_seconds / ramp_seconds).clamp(0.0, 1.0);
    start_alpha + (target_alpha - start_alpha) * t
}

pub(crate) fn model_scale_target(command: re_game::RuntimeScaleState) -> Option<[f32; 3]> {
    let scale = if let Some(bits) = command.scale_bits {
        let value = f32::from_bits(bits);
        [value; 3]
    } else {
        command.scale_vector_bits?.map(f32::from_bits)
    };
    Some(scale.map(|value| {
        if value.is_finite() {
            value.clamp(0.01, 50.0)
        } else {
            1.0
        }
    }))
}

pub(crate) fn model_scale_ramp_value(
    start_scale: [f32; 3],
    target_scale: [f32; 3],
    ramp_seconds: f32,
    elapsed_seconds: f32,
) -> [f32; 3] {
    if !ramp_seconds.is_finite() || ramp_seconds <= 0.0 {
        return target_scale;
    }
    let elapsed_seconds = if elapsed_seconds.is_finite() {
        elapsed_seconds.max(0.0)
    } else {
        ramp_seconds
    };
    let t = (elapsed_seconds / ramp_seconds).clamp(0.0, 1.0);
    [
        start_scale[0] + (target_scale[0] - start_scale[0]) * t,
        start_scale[1] + (target_scale[1] - start_scale[1]) * t,
        start_scale[2] + (target_scale[2] - start_scale[2]) * t,
    ]
}

pub(crate) fn frozen_model_animation_thing_guids(script_runtime: &GameRuntime) -> BTreeSet<u32> {
    script_runtime
        .world_state
        .things
        .values()
        .filter(|thing| thing.animations_frozen)
        .filter_map(|thing| u32::try_from(thing.guid).ok())
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WindowRuntimeParticleAttachment {
    pub(crate) parent_guid: i32,
    pub(crate) offset: [f32; 3],
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct WindowEscapeMenu {
    pub(crate) pressed_button: Option<usize>,
}
