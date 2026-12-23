use crate::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WindowConsoleAction {
    Continue,
    Exit,
}

pub(crate) fn window_console_help_line() -> String {
    let mut names = re_game::CONSOLE_COMMANDS
        .iter()
        .chain(re_game::PORT_DEBUG_CONSOLE_COMMANDS.iter())
        .map(|command| command.name)
        .collect::<Vec<_>>();
    names.extend([
        "level",
        "chronicle",
        "perf",
        "profile",
        "player",
        "noclip",
        "scripts",
        "near",
        "interact",
        "use",
        "health",
    ]);
    names.sort_unstable();
    names.dedup();
    names.join(" ")
}

pub(crate) fn normalize_console_scene_path(scene: &str) -> String {
    let scene = scene.trim();
    if scene.to_ascii_lowercase().ends_with(".nsd") {
        scene.to_owned()
    } else {
        format!("{scene}.nsd")
    }
}

pub(crate) fn normalize_console_level_path(level: &str) -> String {
    let level = level.trim();
    if level.to_ascii_lowercase().ends_with(".nil") {
        level.to_owned()
    } else {
        format!("{level}.nil")
    }
}

pub(crate) fn resolve_window_chronicle_scene(
    provider: &re_assets::AssetProvider,
    chronicle_name: &str,
    location_name: Option<&str>,
) -> Result<(re_scene::ChronicleLocation, String)> {
    let chronicle = re_scene::load_chronicle(provider, chronicle_name)
        .with_context(|| format!("loading Chronicle {chronicle_name}"))?;
    let location = match location_name {
        Some(name) => chronicle
            .locations
            .iter()
            .find(|location| chronicle_location_matches(location, name))
            .with_context(|| format!("Chronicle {chronicle_name} has no location {name}"))?,
        None => chronicle
            .locations
            .iter()
            .find(|location| !is_null_scene_name(&location.initial_scene_name))
            .with_context(|| format!("Chronicle {chronicle_name} has no initial scene location"))?,
    }
    .clone();
    let scene_path = default_scene_path_for_window_chronicle_location(provider, &location);
    Ok((location, scene_path))
}

pub(crate) fn build_window_script_sequence_context(
    provider: &re_assets::AssetProvider,
    request: &WindowLoadRequest,
) -> Result<Option<ScriptSequenceContext>> {
    let (chronicle_name, location_name) = match request {
        WindowLoadRequest::Chronicle {
            chronicle,
            location: Some(location),
            ..
        }
        | WindowLoadRequest::ChronicleScene {
            chronicle,
            location,
            ..
        } => (chronicle.as_str(), location.as_str()),
        WindowLoadRequest::Chronicle { location: None, .. }
        | WindowLoadRequest::Scene(_)
        | WindowLoadRequest::Level(_) => return Ok(None),
    };
    let chronicle = re_scene::load_chronicle(provider, chronicle_name)
        .with_context(|| format!("loading Chronicle {chronicle_name}"))?;
    let location_key = asset_stem_key(location_name);
    let current_location_index = chronicle
        .locations
        .iter()
        .position(|location| asset_stem_key(&location.name) == location_key)
        .unwrap_or(0) as i32;
    let location_names = chronicle
        .locations
        .iter()
        .enumerate()
        .map(|(index, location)| (index as i32, location.name.clone()))
        .collect::<Vec<_>>();
    let location_flags = chronicle
        .locations
        .iter()
        .map(|location| (location.name.clone(), location.flags))
        .collect();
    let mut defaults = BTreeMap::<(String, i32), bool>::new();
    for exit in &chronicle.exits {
        let closed = exit.flags & re_scene::CHRONICLE_EXIT_FLAG_CLOSED != 0;
        merge_window_sequence_exit_default(
            &mut defaults,
            &exit.from_location,
            exit.exit_num,
            closed,
        );
        if exit.flags & re_scene::CHRONICLE_EXIT_FLAG_ONEWAY == 0 {
            merge_window_sequence_exit_default(
                &mut defaults,
                &exit.to_location,
                exit.entrance_num,
                closed,
            );
        }
    }
    let exit_defaults = defaults
        .into_iter()
        .map(|((location, exit_num), closed)| ScriptSequenceExitDefault {
            location,
            exit_num,
            closed,
        })
        .collect();
    let start = re_game::ChronicleState {
        portal: chronicle.numbered(chronicle.portal.as_ref()),
        revive: chronicle.numbered(chronicle.revive.as_ref()),
        script: chronicle.script_class.clone(),
        weather: String::new(),
    };
    Ok(Some(ScriptSequenceContext {
        player_template: chronicle.player_template.clone(),
        current_location_index,
        location_names,
        location_flags,
        exit_defaults,
        chronicle: start,
    }))
}

pub(crate) fn merge_window_sequence_exit_default(
    defaults: &mut BTreeMap<(String, i32), bool>,
    location: &str,
    exit_num: i32,
    closed: bool,
) {
    defaults
        .entry((asset_stem_key(location), exit_num))
        .and_modify(|existing| *existing &= closed)
        .or_insert(closed);
}

pub(crate) fn default_scene_path_for_window_chronicle_location(
    provider: &re_assets::AssetProvider,
    location: &re_scene::ChronicleLocation,
) -> String {
    scene_path_for_window_chronicle_location(provider, location, None)
}

pub(crate) fn scene_path_for_window_chronicle_location(
    provider: &re_assets::AssetProvider,
    location: &re_scene::ChronicleLocation,
    scene_override: Option<&str>,
) -> String {
    let base_scene_path = scene_path_from_level_name(&location.level_name);
    if let Some(scene) = scene_override
        .map(str::trim)
        .filter(|scene| !scene.is_empty() && !is_null_scene_name(scene))
    {
        let scene_path = normalize_console_scene_path(scene);
        if provider.exists(&scene_path, re_assets::AssetClass::Scene) {
            return scene_path;
        }
        return base_scene_path;
    }

    if is_null_scene_name(&location.initial_scene_name) {
        return base_scene_path;
    }
    let scene_path = normalize_console_scene_path(&location.initial_scene_name);
    if provider.exists(&scene_path, re_assets::AssetClass::Scene) {
        scene_path
    } else {
        base_scene_path
    }
}

pub(crate) fn loaded_path_for_window_chronicle_location(
    provider: &re_assets::AssetProvider,
    location: &re_scene::ChronicleLocation,
    scene_override: Option<&str>,
) -> String {
    let scene_path = scene_path_for_window_chronicle_location(provider, location, scene_override);
    let base_scene_path = scene_path_from_level_name(&location.level_name);
    if asset_stem_key(&base_scene_path) == asset_stem_key(&scene_path) {
        scene_path
    } else {
        format!("{}+{}", base_scene_path, scene_path)
    }
}

pub(crate) fn prune_static_scene_cache_to_budget(
    cache: &mut BTreeMap<String, WindowStaticSceneCacheEntry>,
    keep: &BTreeSet<String>,
    queue: &VecDeque<WindowStaticScenePreloadTarget>,
    limit: Option<usize>,
) {
    while cache.len() > limit.unwrap_or(MAX_WINDOW_STATIC_SCENE_CACHE_ENTRIES) {
        let remove_key = cache
            .keys()
            .find(|path| {
                !keep.contains(*path)
                    && !queue
                        .iter()
                        .any(|target| target.loaded_path.as_str() == path.as_str())
            })
            .cloned()
            .or_else(|| cache.keys().find(|path| !keep.contains(*path)).cloned())
            .or_else(|| cache.keys().next().cloned());
        let Some(remove_key) = remove_key else {
            break;
        };
        cache.remove(&remove_key);
    }
}

pub(crate) fn build_window_static_chronicle_plan(
    provider: &re_assets::AssetProvider,
    chronicle: &str,
    location: &str,
    scene_override: Option<&str>,
    render_build_cache: &mut re_scene::RenderSceneBuildCache,
) -> Result<(re_scene::RenderScenePlan, String, Vec<usize>)> {
    let (location, default_scene_path) =
        resolve_window_chronicle_scene(provider, chronicle, Some(location))?;
    let scene_path = scene_override
        .map(|scene| scene_path_for_window_chronicle_location(provider, &location, Some(scene)))
        .unwrap_or(default_scene_path);
    let base_scene_path = scene_path_from_level_name(&location.level_name);
    let initial_plan =
        re_scene::build_render_scene_plan_with_cache(provider, &scene_path, render_build_cache)
            .with_context(|| format!("building preload scene plan for {chronicle}:{scene_path}"))?;
    if asset_stem_key(&base_scene_path) == asset_stem_key(&scene_path) {
        return Ok((initial_plan, scene_path, vec![0]));
    }
    match re_scene::build_render_scene_plan_with_cache(
        provider,
        &base_scene_path,
        render_build_cache,
    ) {
        Ok(base_plan) => {
            let layer_offsets = vec![0, base_plan.instances.len()];
            Ok((
                merge_render_scene_layers(base_plan, initial_plan),
                format!("{}+{}", base_scene_path, scene_path),
                layer_offsets,
            ))
        }
        Err(_) => Ok((initial_plan, scene_path, vec![0])),
    }
}

/// The body and head model each player of a scene is drawn with.
pub(crate) type WindowPlayerModels = BTreeMap<u32, (Option<String>, Option<String>)>;

pub(crate) fn window_player_models(plan: &re_scene::RenderScenePlan) -> WindowPlayerModels {
    let mut models = plan
        .instances
        .iter()
        .filter(|instance| instance.thing_type == Some(7))
        .map(|instance| {
            (
                instance.thing_guid,
                (
                    instance.model_name.clone(),
                    instance.head_model_name.clone(),
                ),
            )
        })
        .collect::<WindowPlayerModels>();
    // A player the Chronicle brings into the scene is drawn without an instance of their own.
    for drawable in &plan.drawables {
        if drawable.thing_index == WINDOW_PLAYER_VISUAL_THING_INDEX {
            models
                .entry(drawable.thing_guid)
                .or_insert_with(|| (Some(drawable.model_name.clone()), None));
        }
    }
    models
}

/// Gives the players of a scene about to load the models they left the last scene with.
pub(crate) fn apply_carried_looks_to_render_plan(
    provider: &re_assets::AssetProvider,
    plan: &mut re_scene::RenderScenePlan,
    render_build_cache: &mut re_scene::RenderSceneBuildCache,
    persistent_rpg_state: &PersistentRpgState,
) -> Result<()> {
    for (player_guid, (model_name, head_model_name)) in window_player_models(plan) {
        let Some(look) = i32::try_from(player_guid)
            .ok()
            .and_then(|guid| persistent_rpg_state.player_look(guid))
        else {
            continue;
        };
        if let Some(carried) = look.model_name.as_deref()
            && !model_name
                .as_deref()
                .is_some_and(|drawn| drawn.eq_ignore_ascii_case(carried))
        {
            re_scene::replace_model_drawable_in_render_scene_plan_with_cache(
                provider,
                plan,
                render_build_cache,
                player_guid,
                carried,
            )?;
        }
        if let Some(carried) = look.head_model_name.as_deref()
            && head_model_name
                .as_deref()
                .is_some_and(|drawn| !drawn.eq_ignore_ascii_case(carried))
        {
            re_scene::replace_player_head_drawable_in_render_scene_plan_with_cache(
                provider,
                plan,
                render_build_cache,
                player_guid,
                carried,
            )?;
        }
    }
    Ok(())
}

pub(crate) fn append_window_player_visual_to_render_plan(
    provider: &re_assets::AssetProvider,
    plan: &mut re_scene::RenderScenePlan,
    render_build_cache: &mut re_scene::RenderSceneBuildCache,
    player_template: Option<&re_scene::PlayerTemplateRuntimePlan>,
    thing_guid: u32,
) -> Option<WindowPlayerVisualState> {
    let (position, yaw_degrees) = window_player_visual_start_from_render_plan(plan);
    match re_scene::append_model_drawable_to_render_scene_plan_with_cache(
        provider,
        plan,
        render_build_cache,
        WINDOW_PLAYER_VISUAL_THING_INDEX,
        thing_guid,
        player_template.map(|player| player.template_name.clone()),
        Some(7),
        WINDOW_PLAYER_VISUAL_MODEL,
        Some(WINDOW_PLAYER_VISUAL_MOTION_SET),
        position,
        [0.0, 0.0, yaw_degrees],
    ) {
        Ok(true) => {
            if let Some(player_template) = player_template {
                plan.appended_thing_collisions.insert(
                    thing_guid,
                    re_scene::ThingCollisionShapePlan {
                        collide_type: player_template.collide_type,
                        collide_radius_bits: player_template.collide_radius_bits,
                        collide_height_bits: player_template.collide_height_bits,
                    },
                );
                let equipped_weapon = initial_player_weapon_template_name(player_template);
                if let Some(weapon_template) = equipped_weapon {
                    let _ = re_scene::set_actor_weapon_drawable_in_render_scene_plan_with_cache(
                        provider,
                        plan,
                        render_build_cache,
                        thing_guid,
                        weapon_template,
                    );
                }
            }
            Some(WindowPlayerVisualState {
                thing_index: WINDOW_PLAYER_VISUAL_THING_INDEX,
                thing_guid,
                position,
                yaw_degrees,
                motion_mode: 0,
                motion_speed: 0.0,
            })
        }
        Ok(false) => {
            println!(
                "window_player_visual status=missing model={} motion_set={}",
                WINDOW_PLAYER_VISUAL_MODEL, WINDOW_PLAYER_VISUAL_MOTION_SET
            );
            None
        }
        Err(error) => {
            println!(
                "window_player_visual status=error model={} motion_set={} error={:#}",
                WINDOW_PLAYER_VISUAL_MODEL, WINDOW_PLAYER_VISUAL_MOTION_SET, error
            );
            None
        }
    }
}

pub(crate) fn initial_player_weapon_template_name(
    player_template: &re_scene::PlayerTemplateRuntimePlan,
) -> Option<&str> {
    player_template
        .starting_items
        .iter()
        .find(|item| item.thing_type == Some(5) && item.item_flags & 0x0020_0000 != 0)
        .map(|item| item.template_name.as_str())
        .or(player_template.default_weapon_template.as_deref())
}

pub(crate) fn window_player_visual_start_from_render_plan(
    plan: &re_scene::RenderScenePlan,
) -> ([f32; 3], f32) {
    let start = plan
        .debug_camera_start
        .or_else(|| plan.player_starts.first().copied())
        .or_else(|| plan.alternate_starts.first().copied());
    start
        .map(|start| {
            (
                start.position,
                player_visual_yaw_degrees_from_forward(start.forward),
            )
        })
        .unwrap_or(([0.0, 0.0, 0.0], 0.0))
}

pub(crate) fn visual_yaw_degrees_to_player_controller_yaw(yaw_degrees: f32) -> f32 {
    (yaw_degrees - PLAYER_VISUAL_YAW_OFFSET_DEGREES).to_radians()
}

pub(crate) fn start_window_static_scene_preload_worker(
    game_data: PathBuf,
    user_folder: Option<PathBuf>,
    device: wgpu::Device,
    queue: re_render::FrameQueue,
    surface_format: wgpu::TextureFormat,
) -> WindowStaticScenePreloadWorker {
    let (command_tx, command_rx) = mpsc::channel();
    let (result_tx, result_rx) = mpsc::channel();
    let handle = thread::spawn(move || {
        let mut provider = re_assets::AssetProvider::new();
        let provider_error = StartOptions::mount(&mut provider, &game_data, user_folder.as_deref())
            .err()
            .map(|error| format!("{error:#}"));
        let mut bitmap_cache = BitmapTextureLoadCache::default();
        let mut render_build_cache = re_scene::RenderSceneBuildCache::default();
        let mut generation = 0u64;
        let mut targets = VecDeque::<WindowStaticScenePreloadTarget>::new();
        let mut delay_first_target = false;

        loop {
            if targets.is_empty() {
                match command_rx.recv() {
                    Ok(WindowStaticScenePreloadWorkerCommand::Schedule {
                        generation: new_generation,
                        targets: new_targets,
                    }) => {
                        generation = new_generation;
                        targets = new_targets.into();
                        delay_first_target = true;
                    }
                    Ok(WindowStaticScenePreloadWorkerCommand::Stop) | Err(_) => break,
                }
            }

            if delay_first_target {
                match command_rx.recv_timeout(WINDOW_STATIC_SCENE_PRELOAD_DELAY) {
                    Ok(WindowStaticScenePreloadWorkerCommand::Schedule {
                        generation: new_generation,
                        targets: new_targets,
                    }) => {
                        generation = new_generation;
                        targets = new_targets.into();
                        delay_first_target = true;
                        continue;
                    }
                    Ok(WindowStaticScenePreloadWorkerCommand::Stop) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        delay_first_target = false;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }

            while let Ok(command) = command_rx.try_recv() {
                match command {
                    WindowStaticScenePreloadWorkerCommand::Schedule {
                        generation: new_generation,
                        targets: new_targets,
                    } => {
                        generation = new_generation;
                        targets = new_targets.into();
                        delay_first_target = true;
                    }
                    WindowStaticScenePreloadWorkerCommand::Stop => return,
                }
            }

            let Some(target) = targets.pop_front() else {
                continue;
            };
            let preload_start = Instant::now();
            let result = if let Some(error) = &provider_error {
                Err(format!("preload worker provider mount failed: {error}"))
            } else {
                preload_window_static_scene(
                    &provider,
                    &device,
                    &queue,
                    surface_format,
                    &target,
                    &mut bitmap_cache,
                    &mut render_build_cache,
                )
                .map_err(|error| format!("{error:#}"))
            };
            let _ = result_tx.send(WindowStaticScenePreloadWorkerResult {
                generation,
                target,
                total_ms: elapsed_ms(preload_start),
                result,
            });
            if !targets.is_empty() {
                thread::sleep(WINDOW_STATIC_SCENE_PRELOAD_SPACING);
            }
        }
    });
    WindowStaticScenePreloadWorker {
        command_tx,
        result_rx,
        handle: Some(handle),
    }
}

pub(crate) fn preload_window_static_scene(
    provider: &re_assets::AssetProvider,
    device: &wgpu::Device,
    queue: &re_render::FrameQueue,
    surface_format: wgpu::TextureFormat,
    target: &WindowStaticScenePreloadTarget,
    bitmap_cache: &mut BitmapTextureLoadCache,
    render_build_cache: &mut re_scene::RenderSceneBuildCache,
) -> Result<(
    String,
    WindowStaticSceneCacheEntry,
    WindowStaticScenePreloadTiming,
)> {
    let mut timings = WindowStaticScenePreloadTiming::default();
    let plan_start = Instant::now();
    let (mut plan, loaded_path, layer_offsets) = build_window_static_chronicle_plan(
        provider,
        &target.chronicle,
        &target.location,
        target.scene_override.as_deref(),
        render_build_cache,
    )?;
    let thing_guids = match (&target.thing_guids, &target.guid_counter) {
        (Some(guids), _) if plan.instances.iter().all(|i| guids.contains(i.thing_index)) => {
            Some(guids.clone())
        }
        (_, Some(counter)) => Some(counter.number_scene(&plan.instances, &layer_offsets)),
        _ => None,
    };
    if let Some(guids) = &thing_guids {
        plan.renumber_things(guids);
    }
    // The party's leader enters the scene, unless it has them already.
    let player_visual_guid = target
        .player_guid
        .filter(|&leader| !plan.instances.iter().any(|i| i.thing_guid == leader))
        .unwrap_or(PLAYER_VISUAL_THING_GUID);
    let player_visual = append_window_player_visual_to_render_plan(
        provider,
        &mut plan,
        render_build_cache,
        None,
        player_visual_guid,
    );
    timings.plan_ms = elapsed_ms(plan_start);

    let upload_start = Instant::now();
    let upload = re_scene::build_scene_upload(&plan);
    let bounds = re_scene::SceneBounds::from_upload(&upload);
    timings.upload_ms = elapsed_ms(upload_start);

    let bitmap_start = Instant::now();
    let bitmap_report = load_bitmap_textures_for_upload(provider, &upload, bitmap_cache);
    timings.bitmaps_ms = elapsed_ms(bitmap_start);
    if bitmap_report.missing != 0 || bitmap_report.decode_errors != 0 {
        bail!(
            "preload bitmap load failed: missing={} decode_errors={}",
            bitmap_report.missing,
            bitmap_report.decode_errors
        );
    }

    let resources_start = Instant::now();
    let resources = re_render::upload_scene_static_resources_with_bitmaps(
        device,
        queue,
        &upload,
        &bitmap_report.textures,
    )?;
    timings.gpu_resources_ms = elapsed_ms(resources_start);

    let scene_renderer_start = Instant::now();
    let scene_renderer =
        re_render::SceneRenderPipeline::new(device, queue, surface_format, resources, bounds);
    timings.scene_renderer_ms = elapsed_ms(scene_renderer_start);

    Ok((
        loaded_path,
        WindowStaticSceneCacheEntry {
            upload,
            bounds,
            scene_renderer,
            player_visual,
            player_models: window_player_models(&plan),
            thing_guids: scene_thing_guids(&plan),
        },
        timings,
    ))
}

pub(crate) fn chronicle_location_matches(
    location: &re_scene::ChronicleLocation,
    name: &str,
) -> bool {
    let key = asset_stem_key(name);
    asset_stem_key(&location.name) == key
        || asset_stem_key(&location.level_name) == key
        || asset_stem_key(&location.initial_scene_name) == key
}

pub(crate) fn resolve_direct_chronicle_exit_target(
    chronicle: &re_scene::ChronicleInfo,
    current_location: &str,
    exit_num: i32,
) -> Option<(String, i32)> {
    let current_key = asset_stem_key(current_location);
    chronicle
        .exits
        .iter()
        .find(|exit| {
            asset_stem_key(&exit.from_location) == current_key && exit.exit_num == exit_num
        })
        .map(|exit| (exit.to_location.clone(), exit.entrance_num))
}

pub(crate) fn script_runtime_sequence_exit_contains(
    script_runtime: &GameRuntime,
    exits: &BTreeSet<(Option<u32>, i32)>,
    location: &str,
    exit_num: i32,
) -> bool {
    let location_key = asset_stem_key(location);
    exits.iter().any(|&(location_handle, value_exit_num)| {
        if value_exit_num != exit_num {
            return false;
        }
        let Some(location_name) = script_runtime.resolve_optional_string_handle(location_handle)
        else {
            return false;
        };
        asset_stem_key(&location_name) == location_key
    })
}

pub(crate) fn with_asset_extension(path: &str, extension: &str) -> String {
    let slash = path.rfind(['\\', '/']);
    let dot = path.rfind('.');
    if dot.is_some_and(|dot| slash.is_none_or(|slash| dot > slash)) {
        path.to_owned()
    } else {
        format!("{path}{extension}")
    }
}

pub(crate) fn model_animation_upload_from_nad(
    base: &re_scene::ModelAnimationUpload,
    motion_set_name: &str,
    mode: &str,
    animation_name: &str,
    animation: re_formats::NadAnimation,
) -> re_scene::ModelAnimationUpload {
    re_scene::ModelAnimationUpload {
        name: format!("{motion_set_name}:{mode}:{animation_name}"),
        duration_ms: animation.duration_frames,
        event_tags: animation
            .tags
            .iter()
            .map(|tag| re_scene::ModelAnimationEventUpload {
                frame: tag.frame,
                tag_type: tag.tag_type,
            })
            .collect(),
        motion_tags: base.motion_tags.clone(),
        mouth_shapes: base.mouth_shapes.clone(),
        frame_position: base.frame_position,
        frame_aux_vector: base.frame_aux_vector,
        base_vertices: base.base_vertices.clone(),
        bones: base.bones.clone(),
        tracks: animation
            .tracks
            .into_iter()
            .map(|track| re_scene::ModelAnimationTrackUpload {
                bone_index: track.bone_index,
                track_type: track.track_type,
                keys: track
                    .keys
                    .into_iter()
                    .map(|key| re_scene::ModelAnimationKeyUpload {
                        frame_ms: key.frame,
                        frame_scale: key.frame_scale,
                        value: nad_vec3_to_array(key.value),
                        c_factor: nad_vec3_to_array(key.c_factor),
                        b_factor: nad_vec3_to_array(key.b_factor),
                        a_factor: nad_vec3_to_array(key.a_factor),
                    })
                    .collect(),
            })
            .collect(),
        hold_first_frame: false,
        plays_once: false,
        no_fade_in: false,
    }
}

pub(crate) fn nad_vec3_to_array(value: impl Into<glam::Vec3>) -> [f32; 3] {
    value.into().to_array()
}

pub(crate) fn scene_path_from_level_name(level_name: &str) -> String {
    normalize_console_scene_path(&asset_stem_key(level_name))
}

pub(crate) fn merge_render_scene_layers(
    mut base: re_scene::RenderScenePlan,
    overlay: re_scene::RenderScenePlan,
) -> re_scene::RenderScenePlan {
    let instance_offset = base.instances.len();
    let drawable_offset = base.drawables.len() as u32;

    let overlay_scene_path = overlay.scene_path.clone();
    let overlay_scene_name = overlay.scene_name.clone();
    let overlay_music_name = overlay.music_name.clone();
    let overlay_ambient_sound_name = overlay.ambient_sound_name.clone();
    let overlay_sector_sounds = overlay.sector_sounds.clone();
    let overlay_point_sounds = overlay.point_sounds.clone();
    let overlay_primary = overlay.primary_level_name.clone();
    let overlay_lighting = overlay.lighting_level_name.clone();
    let overlay_sky = overlay.sky.clone();
    let overlay_sky_animation_name = overlay.sky_animation_name.clone();
    let overlay_sky_animation = overlay.sky_animation.clone();
    let overlay_debug_camera_start = overlay.debug_camera_start;
    let overlay_player_starts = overlay.player_starts.clone();
    let overlay_alternate_starts = overlay.alternate_starts.clone();
    let overlay_missing_models = overlay.missing_models;
    let overlay_model_geometry_failures = overlay.model_geometry_failures;
    let overlay_missing_templates = overlay.missing_templates;
    let overlay_embedded_static_instances = overlay.embedded_static_instances;
    let overlay_surface_value_instances = overlay.surface_value_instances;

    // Things of the overlay scene follow the base scene's things: indices and
    // handles are both shifted so they stay unique in the merged scene.
    let handle_offset = u32::try_from(instance_offset).unwrap_or(u32::MAX);
    let rebase_guid = |guid: u32| {
        if guid == 0 {
            0
        } else {
            guid.saturating_add(handle_offset)
        }
    };

    let mut overlay_instances = overlay.instances;
    for instance in &mut overlay_instances {
        instance.thing_index += instance_offset;
        instance.thing_guid = rebase_guid(instance.thing_guid);
        if let Some(drawable_index) = instance.drawable_index {
            instance.drawable_index = Some(drawable_index + drawable_offset);
        }
    }

    let mut overlay_drawables = overlay.drawables;
    for drawable in &mut overlay_drawables {
        drawable.thing_index += instance_offset;
        drawable.thing_guid = rebase_guid(drawable.thing_guid);
    }

    let mut overlay_weapon_fx = overlay.weapon_fx;
    for fx in &mut overlay_weapon_fx {
        fx.thing_index += instance_offset;
        fx.thing_guid = rebase_guid(fx.thing_guid);
    }

    let mut overlay_actor_weapons = overlay.actor_weapons;
    for weapon in &mut overlay_actor_weapons {
        weapon.thing_guid = rebase_guid(weapon.thing_guid);
    }

    // Both layers usually sit on the same level, so the level's own lights (not owned by a
    // thing) arrive twice; keep one copy or every actor is lit and shadowed twice by them.
    let mut overlay_local_lights = overlay.local_lights;
    overlay_local_lights
        .retain(|light| light.thing_index != usize::MAX || !base.local_lights.contains(light));
    for light in &mut overlay_local_lights {
        if light.thing_index != usize::MAX {
            light.thing_index += instance_offset;
            light.thing_guid = rebase_guid(light.thing_guid);
        }
    }

    let mut overlay_actor_ai = overlay.actor_ai;
    for ai in &mut overlay_actor_ai {
        ai.thing_index += instance_offset;
        ai.thing_guid = rebase_guid(ai.thing_guid);
    }
    let mut overlay_twinkles = overlay.twinkles;
    for twinkle in &mut overlay_twinkles {
        twinkle.thing_guid = rebase_guid(twinkle.thing_guid);
    }
    let mut overlay_starting_items = overlay.starting_items;
    for item in &mut overlay_starting_items {
        item.actor_guid = rebase_guid(item.actor_guid);
    }

    base.dependencies.push(overlay_scene_path.clone());
    base.dependencies.extend(overlay.dependencies);
    base.instances.extend(overlay_instances);
    base.drawables.extend(overlay_drawables);
    base.weapon_fx.extend(overlay_weapon_fx);
    base.actor_weapons.extend(overlay_actor_weapons);
    base.local_lights.extend(overlay_local_lights);
    base.actor_ai.extend(overlay_actor_ai);
    base.twinkles.extend(overlay_twinkles);
    base.starting_items.extend(overlay_starting_items);
    base.interest_points.extend(overlay.interest_points);
    base.materials.extend(overlay.materials);
    base.player_starts.extend(overlay_player_starts);
    base.alternate_starts.extend(overlay_alternate_starts);
    base.missing_models += overlay_missing_models;
    base.model_geometry_failures += overlay_model_geometry_failures;
    base.missing_templates += overlay_missing_templates;
    base.embedded_static_instances += overlay_embedded_static_instances;
    base.surface_value_instances += overlay_surface_value_instances;
    base.unique_models = base
        .drawables
        .iter()
        .map(|drawable| drawable.model_name.to_ascii_lowercase())
        .collect::<std::collections::BTreeSet<_>>()
        .len();

    if base.sky.is_none() {
        base.sky = overlay_sky;
        base.sky_animation_name = overlay_sky_animation_name;
        base.sky_animation = overlay_sky_animation;
    }
    if !overlay_music_name.is_empty() {
        base.music_name = overlay_music_name;
    }
    if !overlay_ambient_sound_name.is_empty() {
        base.ambient_sound_name = overlay_ambient_sound_name;
    }
    base.sector_sounds.extend(overlay_sector_sounds);
    base.point_sounds.extend(overlay_point_sounds);
    if base.debug_camera_start.is_none() {
        base.debug_camera_start = overlay_debug_camera_start;
    }

    base.scene_path = format!("{}+{}", base.scene_path, overlay_scene_path);
    base.scene_name = format!("{}+{}", base.scene_name, overlay_scene_name);
    if base.primary_level_name.is_empty() || base.primary_level_name == "S" {
        base.primary_level_name = overlay_primary;
    }
    if base.lighting_level_name.is_empty() || base.lighting_level_name == "L" {
        base.lighting_level_name = overlay_lighting;
    }
    base
}

pub(crate) fn parse_console_f32(value: &str, name: &str) -> std::result::Result<f32, String> {
    value
        .parse::<f32>()
        .map_err(|_| format!("{name} must be a number, got {value:?}"))
}

pub(crate) fn parse_console_i32(value: &str, name: &str) -> std::result::Result<i32, String> {
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        i32::from_str_radix(hex, 16)
            .map_err(|_| format!("{name} must be an integer, got {value:?}"))
    } else {
        value
            .parse::<i32>()
            .map_err(|_| format!("{name} must be an integer, got {value:?}"))
    }
}

pub(crate) fn parse_console_vec3(
    args: &[String],
    command: &str,
) -> std::result::Result<[f32; 3], String> {
    if args.len() != 3 {
        return Err(format!("usage: {command} <x> <y> <z>"));
    }
    let x = parse_console_f32(&args[0], "x")?;
    let y = parse_console_f32(&args[1], "y")?;
    let z = parse_console_f32(&args[2], "z")?;
    if !(x.is_finite() && y.is_finite() && z.is_finite()) {
        return Err(format!("{command} coordinates must be finite"));
    }
    Ok([x, y, z])
}

pub(crate) fn console_overlay_line_kind(
    kind: re_game::ConsoleOutputKind,
) -> re_ui::ConsoleOverlayLineKind {
    match kind {
        re_game::ConsoleOutputKind::Normal => re_ui::ConsoleOverlayLineKind::Normal,
        re_game::ConsoleOutputKind::Debug => re_ui::ConsoleOverlayLineKind::Debug,
        re_game::ConsoleOutputKind::Error => re_ui::ConsoleOverlayLineKind::Error,
        re_game::ConsoleOutputKind::Exception => re_ui::ConsoleOverlayLineKind::Exception,
    }
}

pub(crate) fn load_console_skin(provider: &re_assets::AssetProvider) -> Option<re_ui::ConsoleSkin> {
    let open = |path: String| provider.open(path, re_assets::AssetClass::UiLookup).ok();
    let doc = re_formats::parse_nui(&open(r"ui\console.nui".into())?.bytes);
    let edit = doc.elements.iter().find(|e| {
        e.name
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case("consoleEdit"))
    })?;
    let [x, y] = doc.position.map(|v| v as f32);
    let mut background = Vec::new();
    for q in doc.quads {
        let file = open(format!(r"ui\Materials\{}", q.material?))?;
        let image = re_formats::decode_tga(&file.bytes).ok()?;
        let w = image.width as usize;
        let h = image.height as usize;
        if w == 0 || h == 0 {
            return None;
        }
        let sx = q.size[0] as f32 / w as f32;
        let sy = q.size[1] as f32 / h as f32;
        for (row, line) in image.rgba.chunks_exact(w * 4).enumerate() {
            let mut i = 0;
            while i < w {
                let c = &line[i * 4..i * 4 + 4];
                let mut end = i + 1;
                while end < w && &line[end * 4..end * 4 + 4] == c {
                    end += 1;
                }
                if c[3] != 0 {
                    background.push((
                        [
                            x + q.position[0] as f32 + i as f32 * sx,
                            y + q.position[1] as f32 + (h - row - 1) as f32 * sy,
                            (end - i) as f32 * sx,
                            sy,
                        ],
                        std::array::from_fn(|n| c[n] as f32 / 255.),
                    ));
                }
                i = end;
            }
        }
    }
    Some(re_ui::ConsoleSkin {
        edit: [
            x + edit.position[0] as f32,
            y + edit.position[1] as f32,
            edit.size[0] as f32,
            edit.size[1] as f32,
        ],
        background,
    })
}
