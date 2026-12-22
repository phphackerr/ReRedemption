use crate::*;

pub(crate) struct WindowSceneLoadResult {
    pub(crate) scene_path: String,
    pub(crate) resolved_request: WindowLoadRequest,
    pub(crate) music_name: Option<String>,
    pub(crate) ambient_sound_name: Option<String>,
    pub(crate) sector_sounds: Vec<re_scene::RenderSceneSectorSoundPlan>,
    pub(crate) point_sounds: Vec<re_scene::RenderScenePointSoundPlan>,
    pub(crate) scene_plan: Option<re_scene::RenderScenePlan>,
    pub(crate) scene_upload: Option<re_scene::RenderSceneUpload>,
    pub(crate) scene_bounds: Option<re_scene::SceneBounds>,
    pub(crate) scene_renderer: Option<re_render::SceneRenderPipeline>,
    pub(crate) particle_renderer: Option<re_render::ParticleRenderPipeline>,
    pub(crate) particle_runtime: Option<WindowSceneParticleRuntime>,
    pub(crate) script_runtime: Option<GameRuntime>,
    pub(crate) player: Option<WindowPlayerState>,
    pub(crate) teleporter_arrival_target: Option<TeleporterArrivalTarget>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowEntranceStartSelection {
    pub(crate) entrance: i32,
    pub(crate) start: Option<(
        re_scene::RenderSceneCameraStartPlan,
        WindowEntranceStartSource,
    )>,
    pub(crate) player_start_count: usize,
    pub(crate) alternate_start_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WindowEntranceStartSource {
    MergedAlternate,
    MergedPlayer,
}

/// Where the things of a scene about to load get their guids from.
pub(crate) struct SceneGuidContext<'a> {
    /// A save the game is loading (`true`), or the one it was last saved to or loaded from.
    pub(crate) save: Option<(&'a re_game::sim::save::SaveGame, bool)>,
    /// The guids the things of each scene went by when it was last loaded, by its path.
    pub(crate) remembered: &'a mut BTreeMap<String, re_scene::templates::ThingGuids>,
    /// The location being loaded, when the save is of its chronicle.
    location: Option<String>,
    /// What the actors of the scene carried when the save was made, by their index in it.
    saved_items: Vec<(usize, Vec<re_save::nsg::ItemUpdate>)>,
}

impl<'a> SceneGuidContext<'a> {
    pub(crate) fn new(
        save: Option<(&'a re_game::sim::save::SaveGame, bool)>,
        remembered: &'a mut BTreeMap<String, re_scene::templates::ThingGuids>,
    ) -> Self {
        Self {
            save,
            remembered,
            location: None,
            saved_items: Vec::new(),
        }
    }

    fn at_location(&mut self, chronicle: &str, location: &str) -> &mut Self {
        self.location = self
            .save
            .filter(|(save, _)| {
                asset_stem_key(chronicle) == asset_stem_key(&save.campaign.chronicle)
            })
            .map(|_| location.to_owned());
        self
    }

    /// Gives the things of the scene at `loaded_path` their guids. A game being loaded takes
    /// them from the save; a scene loaded before gets back the guids it had, as a location keeps
    /// its things when it is left; a location saved earlier takes them from the save; any other
    /// scene takes new ones.
    fn number(
        &mut self,
        counter: &re_game::GuidCounter,
        effects: &re_game::GuidCounter,
        loaded_path: &str,
        instances: &[re_scene::RenderSceneInstance],
        layer_offsets: &[usize],
        leader: Option<(u32, &str)>,
    ) -> Result<re_scene::templates::ThingGuids> {
        let loading = self
            .save
            .filter(|(_, loading)| *loading)
            .map(|(save, _)| save);
        if let Some(save) = loading {
            // The game goes on from the save: guids given since belong to a game left behind.
            self.remembered.clear();
            counter.set(save.next_thing_guid()?);
            effects.set(save.next_effect_guid());
        }
        let saved = self
            .save
            .zip(self.location.as_deref())
            .and_then(|((save, _), location)| save.scene_guids(location));
        self.saved_items = saved.as_ref().map_or_else(Vec::new, |saved| {
            saved
                .items(layer_offsets)
                .map(|(index, items)| (index, items.to_vec()))
                .collect()
        });
        let remembered = self
            .remembered
            .get(loaded_path)
            .filter(|table| instances.iter().all(|i| table.contains(i.thing_index)));
        let mut guids = match (saved, remembered) {
            (_, Some(table)) => table.clone(),
            (Some(saved), None) => saved.number(counter, instances, layer_offsets),
            (None, None) => counter.number_scene(instances, layer_offsets),
        };
        // The party's leader, when the scene has them as a player of its own, goes by the
        // guid they keep from scene to scene.
        if let Some((leader_guid, template)) = leader
            && !guids.entries().any(|(_, guid)| guid == leader_guid)
            && let Some(player) = instances.iter().find(|instance| {
                instance.thing_type == Some(7)
                    && instance
                        .template_name
                        .as_deref()
                        .is_some_and(|name| name.eq_ignore_ascii_case(template))
            })
        {
            guids.insert(player.thing_index, leader_guid);
        }
        self.remembered
            .insert(loaded_path.to_owned(), guids.clone());
        Ok(guids)
    }
}

pub(crate) fn load_window_request_pipeline(
    provider: &re_assets::AssetProvider,
    request: &WindowLoadRequest,
    renderer: &SceneGpu,
    static_scene_cache: &mut BTreeMap<String, WindowStaticSceneCacheEntry>,
    bitmap_cache: &mut BitmapTextureLoadCache,
    particle_texture_cache: &mut ParticleTextureLoadCache,
    render_build_cache: &mut re_scene::RenderSceneBuildCache,
    particle_fx_plan_cache: &mut Option<re_scene::ParticleFxRuntimePlan>,
    particle_runtime_config_cache: &mut Option<Vec<re_scene::ParticleEmitterRuntimeConfig>>,
    codex_runtime_template: &mut Option<re_game::CodexScriptRuntime>,
    game_fast_random: re_core::rng::SharedFastRandom,
    sequence_exit_state: &SequenceExitState,
    persistent_rpg_state: &PersistentRpgState,
    pending_teleporter_arrival: Option<WindowPendingTeleporterArrival>,
    scene_guids: &mut SceneGuidContext<'_>,
) -> Result<WindowSceneLoadResult> {
    match request {
        WindowLoadRequest::Scene(scene_path) => {
            let scene_path = normalize_console_scene_path(scene_path);
            if let Some(resolution) = re_scene::resolve_chronicle_scene(provider, &scene_path)
                .with_context(|| format!("resolving chronicle scene for {scene_path}"))?
            {
                let scene_override = match resolution.reason {
                    re_scene::ChronicleSceneResolutionReason::InitialSceneName => {
                        scene_path.clone()
                    }
                    re_scene::ChronicleSceneResolutionReason::LocationName
                    | re_scene::ChronicleSceneResolutionReason::LevelName => {
                        resolution.scene_name.clone()
                    }
                };
                return load_window_chronicle_pipeline(
                    provider,
                    &resolution.chronicle_name,
                    Some(&resolution.location_name),
                    Some(&scene_override),
                    None,
                    renderer,
                    static_scene_cache,
                    bitmap_cache,
                    particle_texture_cache,
                    render_build_cache,
                    particle_fx_plan_cache,
                    particle_runtime_config_cache,
                    codex_runtime_template,
                    game_fast_random,
                    sequence_exit_state,
                    persistent_rpg_state,
                    pending_teleporter_arrival,
                    scene_guids,
                );
            }
            let plan = re_scene::build_render_scene_plan_with_cache(
                provider,
                &scene_path,
                render_build_cache,
            )
            .with_context(|| format!("building raw scene plan for {scene_path}"))?;
            let alternate_starts = plan.alternate_starts.clone();
            load_window_plan_pipeline(
                provider,
                plan,
                &scene_path,
                vec![ScriptSceneLayer {
                    scene_path: scene_path.clone(),
                    thing_index_offset: 0,
                    alternate_starts,
                }],
                renderer,
                WindowLoadRequest::Scene(scene_path.clone()),
                None,
                static_scene_cache,
                bitmap_cache,
                particle_texture_cache,
                render_build_cache,
                particle_fx_plan_cache,
                particle_runtime_config_cache,
                codex_runtime_template,
                game_fast_random,
                sequence_exit_state,
                persistent_rpg_state,
                None,
                scene_guids,
            )
        }
        WindowLoadRequest::Level(level_path) => {
            let level_path = normalize_console_level_path(level_path);
            let plan = re_scene::build_render_level_plan_with_cache(
                provider,
                &level_path,
                render_build_cache,
            )
            .with_context(|| format!("building raw level plan for {level_path}"))?;
            load_window_plan_pipeline(
                provider,
                plan,
                &level_path,
                Vec::new(),
                renderer,
                WindowLoadRequest::Level(level_path.clone()),
                None,
                static_scene_cache,
                bitmap_cache,
                particle_texture_cache,
                render_build_cache,
                particle_fx_plan_cache,
                particle_runtime_config_cache,
                codex_runtime_template,
                game_fast_random,
                sequence_exit_state,
                persistent_rpg_state,
                None,
                scene_guids,
            )
        }
        WindowLoadRequest::Chronicle {
            chronicle,
            location,
            entrance,
        } => load_window_chronicle_pipeline(
            provider,
            chronicle,
            location.as_deref(),
            None,
            *entrance,
            renderer,
            static_scene_cache,
            bitmap_cache,
            particle_texture_cache,
            render_build_cache,
            particle_fx_plan_cache,
            particle_runtime_config_cache,
            codex_runtime_template,
            game_fast_random,
            sequence_exit_state,
            persistent_rpg_state,
            pending_teleporter_arrival,
            scene_guids,
        ),
        WindowLoadRequest::ChronicleScene {
            chronicle,
            location,
            scene,
            entrance,
        } => load_window_chronicle_pipeline(
            provider,
            chronicle,
            Some(location),
            Some(scene.as_str()),
            *entrance,
            renderer,
            static_scene_cache,
            bitmap_cache,
            particle_texture_cache,
            render_build_cache,
            particle_fx_plan_cache,
            particle_runtime_config_cache,
            codex_runtime_template,
            game_fast_random,
            sequence_exit_state,
            persistent_rpg_state,
            pending_teleporter_arrival,
            scene_guids,
        ),
    }
}

pub(crate) fn load_window_chronicle_pipeline(
    provider: &re_assets::AssetProvider,
    chronicle: &str,
    location_name: Option<&str>,
    scene_override: Option<&str>,
    entrance: Option<i32>,
    renderer: &SceneGpu,
    static_scene_cache: &mut BTreeMap<String, WindowStaticSceneCacheEntry>,
    bitmap_cache: &mut BitmapTextureLoadCache,
    particle_texture_cache: &mut ParticleTextureLoadCache,
    render_build_cache: &mut re_scene::RenderSceneBuildCache,
    particle_fx_plan_cache: &mut Option<re_scene::ParticleFxRuntimePlan>,
    particle_runtime_config_cache: &mut Option<Vec<re_scene::ParticleEmitterRuntimeConfig>>,
    codex_runtime_template: &mut Option<re_game::CodexScriptRuntime>,
    game_fast_random: re_core::rng::SharedFastRandom,
    sequence_exit_state: &SequenceExitState,
    persistent_rpg_state: &PersistentRpgState,
    pending_teleporter_arrival: Option<WindowPendingTeleporterArrival>,
    scene_guids: &mut SceneGuidContext<'_>,
) -> Result<WindowSceneLoadResult> {
    let (location, default_scene_path) =
        resolve_window_chronicle_scene(provider, chronicle, location_name)?;
    let changed_scene = scene_override
        .is_none()
        .then(|| sequence_exit_state.changed_scene(&location.name))
        .flatten();
    let scene_path = if let Some(scene) = scene_override {
        normalize_console_scene_path(scene)
    } else if let Some(scene) = changed_scene.as_deref() {
        scene_path_for_window_chronicle_location(provider, &location, Some(scene))
    } else {
        default_scene_path
    };
    let base_scene_path = scene_path_from_level_name(&location.level_name);
    println!(
        "window_chronicle chronicle={} location={} level={} base_scene={} scene={}",
        chronicle, location.name, location.level_name, base_scene_path, scene_path
    );
    let initial_plan_start = Instant::now();
    let initial_plan =
        re_scene::build_render_scene_plan_with_cache(provider, &scene_path, render_build_cache)
            .with_context(|| {
                format!("building chronicle scene plan for {chronicle}:{scene_path}")
            })?;
    let entrance_start = entrance.map(|entrance| WindowEntranceStartSelection {
        entrance,
        start: None,
        player_start_count: initial_plan.player_starts.len(),
        alternate_start_count: initial_plan.alternate_starts.len(),
    });
    let initial_plan_ms = elapsed_ms(initial_plan_start);
    let mut base_plan_ms = 0.0;
    let mut merge_ms = 0.0;
    let (plan, script_scene_layers, loaded_path) = if asset_stem_key(&base_scene_path)
        == asset_stem_key(&scene_path)
    {
        let alternate_starts = initial_plan.alternate_starts.clone();
        (
            initial_plan,
            vec![ScriptSceneLayer {
                scene_path: scene_path.clone(),
                thing_index_offset: 0,
                alternate_starts,
            }],
            scene_path.clone(),
        )
    } else {
        let base_plan_start = Instant::now();
        match re_scene::build_render_scene_plan_with_cache(
            provider,
            &base_scene_path,
            render_build_cache,
        ) {
            Ok(base_plan) => {
                base_plan_ms = elapsed_ms(base_plan_start);
                let merge_start = Instant::now();
                let overlay_thing_index_offset = base_plan.instances.len();
                let base_alternate_starts = base_plan.alternate_starts.clone();
                let overlay_alternate_starts = initial_plan.alternate_starts.clone();
                let merged = merge_render_scene_layers(base_plan, initial_plan);
                merge_ms = elapsed_ms(merge_start);
                (
                    merged,
                    vec![
                        ScriptSceneLayer {
                            scene_path: base_scene_path.clone(),
                            thing_index_offset: 0,
                            alternate_starts: base_alternate_starts,
                        },
                        ScriptSceneLayer {
                            scene_path: scene_path.clone(),
                            thing_index_offset: overlay_thing_index_offset,
                            alternate_starts: overlay_alternate_starts,
                        },
                    ],
                    format!("{}+{}", base_scene_path, scene_path),
                )
            }
            Err(error) => {
                base_plan_ms = elapsed_ms(base_plan_start);
                println!(
                    "window_chronicle_base_scene_missing chronicle={} location={} base_scene={} error={}",
                    chronicle, location.name, base_scene_path, error
                );
                let alternate_starts = initial_plan.alternate_starts.clone();
                (
                    initial_plan,
                    vec![ScriptSceneLayer {
                        scene_path: scene_path.clone(),
                        thing_index_offset: 0,
                        alternate_starts,
                    }],
                    scene_path.clone(),
                )
            }
        }
    };
    println!(
        "window_chronicle_plan path={} initial_plan_ms={:.1} base_plan_ms={:.1} merge_ms={:.1}",
        loaded_path, initial_plan_ms, base_plan_ms, merge_ms
    );
    let resolved_request = match scene_override {
        Some(_) => WindowLoadRequest::ChronicleScene {
            chronicle: chronicle.to_owned(),
            location: location.name.clone(),
            scene: scene_path,
            entrance,
        },
        None => WindowLoadRequest::Chronicle {
            chronicle: chronicle.to_owned(),
            location: Some(location.name.clone()),
            entrance,
        },
    };
    load_window_plan_pipeline(
        provider,
        plan,
        &loaded_path,
        script_scene_layers,
        renderer,
        resolved_request,
        entrance_start,
        static_scene_cache,
        bitmap_cache,
        particle_texture_cache,
        render_build_cache,
        particle_fx_plan_cache,
        particle_runtime_config_cache,
        codex_runtime_template,
        game_fast_random,
        sequence_exit_state,
        persistent_rpg_state,
        pending_teleporter_arrival,
        scene_guids.at_location(chronicle, &location.name),
    )
}

pub(crate) fn load_window_plan_pipeline(
    provider: &re_assets::AssetProvider,
    mut plan: re_scene::RenderScenePlan,
    loaded_path: &str,
    script_scene_layers: Vec<ScriptSceneLayer>,
    renderer: &SceneGpu,
    resolved_request: WindowLoadRequest,
    entrance_start: Option<WindowEntranceStartSelection>,
    static_scene_cache: &mut BTreeMap<String, WindowStaticSceneCacheEntry>,
    bitmap_cache: &mut BitmapTextureLoadCache,
    particle_texture_cache: &mut ParticleTextureLoadCache,
    render_build_cache: &mut re_scene::RenderSceneBuildCache,
    particle_fx_plan_cache: &mut Option<re_scene::ParticleFxRuntimePlan>,
    particle_runtime_config_cache: &mut Option<Vec<re_scene::ParticleEmitterRuntimeConfig>>,
    codex_runtime_template: &mut Option<re_game::CodexScriptRuntime>,
    game_fast_random: re_core::rng::SharedFastRandom,
    sequence_exit_state: &SequenceExitState,
    persistent_rpg_state: &PersistentRpgState,
    pending_teleporter_arrival: Option<WindowPendingTeleporterArrival>,
    scene_guids: &mut SceneGuidContext<'_>,
) -> Result<WindowSceneLoadResult> {
    let total_start = Instant::now();
    // The scene's things take their guids before anything is added to the scene.
    if codex_runtime_template.is_none() {
        *codex_runtime_template = Some(re_game::load_game_script_runtime(provider)?);
    }
    let layer_offsets: Vec<usize> = script_scene_layers
        .iter()
        .map(|layer| layer.thing_index_offset)
        .collect();
    let sequence_context = build_window_script_sequence_context(provider, &resolved_request)?;
    let leader_template = persistent_rpg_state.saved_template.as_deref().or_else(|| {
        sequence_context
            .as_ref()
            .and_then(|context| context.player_template.as_deref())
    });
    // Others a scene has for players are those who may join the leader there.
    let synthetic_player_plan = if plan.instances.iter().any(|instance| {
        instance.thing_type == Some(7)
            && leader_template.is_none_or(|leader| {
                let name = instance.template_name.as_deref();
                name.is_some_and(|name| name.eq_ignore_ascii_case(leader))
            })
    }) {
        None
    } else if let Some(player_template) = leader_template {
        let plan = render_build_cache
            .player_template_runtime_plan(
                provider,
                player_template,
                persistent_rpg_state
                    .leader_guid
                    .unwrap_or(PLAYER_VISUAL_THING_GUID),
            )
            .with_context(|| {
                format!("building Chronicle player template {player_template} for {loaded_path}")
            })?;
        // The leader keeps their guid from scene to scene. One entering the first scene is
        // made before its things: what their template makes takes guids first, then they do.
        match (
            plan,
            persistent_rpg_state.leader_guid,
            codex_runtime_template.as_ref(),
        ) {
            (Some(mut player), None, Some(runtime)) => {
                let counter = runtime.host().thing_guids();
                for made in player.made_first.clone() {
                    let guid = counter.take();
                    match made {
                        re_scene::templates::MadeFirst::Item(Some(i)) => {
                            if let Some(item) = player.starting_items.get_mut(i) {
                                item.guid = Some(guid);
                            }
                        }
                        re_scene::templates::MadeFirst::UnarmedWeapon => {
                            player.unarmed_guid = Some(guid);
                        }
                        re_scene::templates::MadeFirst::Overlay => {
                            player.overlay_guid = Some(guid);
                        }
                        re_scene::templates::MadeFirst::Item(None) => {}
                    }
                }
                player.actor_guid = counter.take();
                for item in &mut player.starting_items {
                    item.actor_guid = player.actor_guid;
                }
                Some(player)
            }
            (Some(mut player), Some(_), _) => {
                player.unarmed_guid = persistent_rpg_state.leader_unarmed_guid;
                Some(player)
            }
            (plan, _, _) => plan,
        }
    } else {
        None
    };
    let mut thing_guids = match codex_runtime_template.as_ref() {
        Some(runtime) => scene_guids.number(
            runtime.host().thing_guids(),
            runtime.host().effect_guids(),
            loaded_path,
            &plan.instances,
            &layer_offsets,
            persistent_rpg_state.leader_guid.zip(leader_template),
        )?,
        None => Default::default(),
    };
    plan.renumber_things(&thing_guids);
    // A saved actor carries what it carried when the save was made, not what its template
    // gives it.
    for (index, items) in std::mem::take(&mut scene_guids.saved_items) {
        let actor_guid = thing_guids.guid(index);
        let mut carried = render_build_cache
            .saved_inventory_plan(provider, items.iter().map(|item| item.template.clone()))?;
        anyhow::ensure!(carried.len() == items.len(), "Missing inventory template");
        for (item, record) in carried.iter_mut().zip(&items) {
            item.actor_guid = actor_guid;
            item.guid = Some(record.guid);
            if record.held {
                item.slot_code = 0;
                item.grid_cell = None;
            } else if let Some([slot, x, y]) = record.placement {
                item.slot_code = slot;
                item.grid_cell = Some([x, y]);
            }
            if let Some(flags) = record.flags {
                item.item_flags = flags;
            }
            item.charges = record.charges;
        }
        plan.starting_items
            .retain(|item| item.actor_guid != actor_guid);
        plan.starting_items.extend(carried);
    }
    if let Some(WindowEntranceStartSelection {
        entrance,
        mut start,
        mut player_start_count,
        mut alternate_start_count,
    }) = entrance_start
    {
        if start.is_none() {
            start = select_window_entrance_start(
                &plan,
                entrance,
                WindowEntranceStartSource::MergedAlternate,
                WindowEntranceStartSource::MergedPlayer,
            );
            player_start_count = plan.player_starts.len();
            alternate_start_count = plan.alternate_starts.len();
        }
        if let Some((start, source)) = start {
            plan.debug_camera_start = Some(start);
            println!(
                "window_entrance_start path={} entrance={} source={} start_index={} start_entrance={} order={} position={:.1},{:.1},{:.1} forward={:.3},{:.3},{:.3} sector={}",
                loaded_path,
                entrance,
                window_entrance_start_source_name(source),
                start.start_index,
                start.entrance_num,
                start.order,
                start.position[0],
                start.position[1],
                start.position[2],
                start.forward[0],
                start.forward[1],
                start.forward[2],
                start.sector_index
            );
        } else {
            println!(
                "window_entrance_start path={} entrance={} source=missing player_starts={} alternate_starts={}",
                loaded_path, entrance, player_start_count, alternate_start_count
            );
        }
    }
    for (i, companion) in persistent_rpg_state.saved_companions.iter().enumerate() {
        re_scene::append_template_instance_to_render_scene_plan_with_cache(
            provider,
            &mut plan,
            render_build_cache,
            WINDOW_PLAYER_VISUAL_THING_INDEX + 1 + i,
            companion.guid,
            &companion.name,
            companion.position.map(f32::from_bits),
            [0., 0., f32::from_bits(companion.yaw)],
        )?;
        // A companion keeps the unarmed weapon they came with.
        if let Some(weapon) = companion.unarmed_guid {
            thing_guids.set_made(
                WINDOW_PLAYER_VISUAL_THING_INDEX + 1 + i,
                vec![(re_scene::templates::MadeFirst::UnarmedWeapon, weapon)],
            );
        }
    }
    let persistent_teleporter_count = sequence_context
        .as_ref()
        .map(|context| {
            append_window_persistent_teleporters_to_render_plan(
                provider,
                &mut plan,
                render_build_cache,
                sequence_exit_state,
                context.current_location_index,
            )
        })
        .transpose()?
        .unwrap_or_default();
    // Things added to the scene keep the guids they came with.
    for instance in &plan.instances {
        if thing_guids.index(instance.thing_guid) != Some(instance.thing_index) {
            thing_guids.insert(instance.thing_index, instance.thing_guid);
        }
    }
    let teleporter_arrival_target = pending_teleporter_arrival.and_then(|pending| {
        resolve_window_teleporter_arrival_target(&plan, sequence_exit_state, pending)
    });
    let render_interaction_positions = build_window_interaction_positions_from_render_plan(&plan);
    let render_interaction_bounds = build_window_interaction_bounds_from_render_plan(&plan);
    let render_region_volumes = build_window_region_volumes_from_render_plan(&plan);
    let actor_render_bounds = build_window_actor_render_bounds_from_render_plan(&plan);
    let thing_render_bounds = build_window_thing_render_bounds_from_render_plan(&plan);
    let thing_game_types = build_window_thing_types_from_render_plan(&plan);
    let thing_flags = build_window_thing_flags_from_render_plan(&plan);
    let thing_render_flags = build_window_thing_render_flags_from_render_plan(&plan);
    let thing_collision_profiles = build_window_thing_collision_profiles_from_render_plan(&plan);
    let plan_player_visual = append_window_player_visual_to_render_plan(
        provider,
        &mut plan,
        render_build_cache,
        synthetic_player_plan.as_ref(),
        synthetic_player_plan
            .as_ref()
            .map_or(PLAYER_VISUAL_THING_GUID, |player| player.actor_guid),
    );
    apply_carried_looks_to_render_plan(
        provider,
        &mut plan,
        render_build_cache,
        persistent_rpg_state,
    )
    .with_context(|| format!("dressing the players as they came into {loaded_path}"))?;
    let upload_start = Instant::now();
    // Runtime teleporter instances are Chronicle state, not immutable scene content, and so
    // are the players' models. Never reuse a cached upload that predates either.
    let cached_static_scene = static_scene_cache.remove(loaded_path).filter(|cached| {
        persistent_teleporter_count == 0
            && persistent_rpg_state.saved_companions.is_empty()
            && cached.player_models == window_player_models(&plan)
            && cached.thing_guids == scene_thing_guids(&plan)
            && cached.player_visual.map(|visual| visual.thing_guid)
                == plan_player_visual.map(|visual| visual.thing_guid)
    });
    let (
        upload,
        bounds,
        mut scene_renderer,
        cached_player_visual,
        bitmap_report,
        bitmaps_ms,
        gpu_resources_ms,
        scene_renderer_ms,
        static_cache_hit,
    ) = if let Some(mut cached) = cached_static_scene {
        cached.upload.debug_camera_start = plan
            .debug_camera_start
            .map(scene_camera_start_upload_from_render_start);
        (
            cached.upload,
            cached.bounds,
            cached.scene_renderer,
            cached.player_visual,
            BitmapTextureLoadReport::default(),
            0.0,
            0.0,
            0.0,
            true,
        )
    } else {
        let upload = re_scene::build_scene_upload(&plan);
        let bounds = re_scene::SceneBounds::from_upload(&upload);
        let bitmap_start = Instant::now();
        let bitmap_report = load_bitmap_textures_for_upload(provider, &upload, bitmap_cache);
        let bitmaps_ms = elapsed_ms(bitmap_start);
        if bitmap_report.missing != 0 || bitmap_report.decode_errors != 0 {
            bail!(
                "window scene bitmap load failed: missing={} decode_errors={}",
                bitmap_report.missing,
                bitmap_report.decode_errors
            );
        }
        let resources_start = Instant::now();
        let resources = re_render::upload_scene_static_resources_with_bitmaps(
            renderer.device(),
            renderer.queue(),
            &upload,
            &bitmap_report.textures,
        )?;
        let gpu_resources_ms = elapsed_ms(resources_start);
        let scene_renderer_start = Instant::now();
        let scene_renderer = re_render::SceneRenderPipeline::new(
            renderer.device(),
            renderer.queue(),
            renderer.scene_format(),
            resources,
            bounds,
        );
        let scene_renderer_ms = elapsed_ms(scene_renderer_start);
        (
            upload,
            bounds,
            scene_renderer,
            plan_player_visual,
            bitmap_report,
            bitmaps_ms,
            gpu_resources_ms,
            scene_renderer_ms,
            false,
        )
    };
    let upload_ms = elapsed_ms(upload_start);
    let player = build_window_player_state(provider, &upload, &plan, bounds, cached_player_visual);
    if let Some(player) = &player
        && let Some(visual) = player.visual
    {
        let position = player.controller.position;
        let sector_index = player
            .collision
            .floor_at_xy_near(position[0], position[1], position[2], 96.0, 512.0)
            .and_then(|hit| hit.sector_index);
        scene_renderer.relight_model_drawables_by_thing_sectors(
            renderer.queue(),
            &[(visual.thing_index, sector_index)],
        );
    }
    let actor_weapon_templates = build_window_actor_weapon_templates(&plan.actor_weapons);
    let template_ai = render_build_cache
        .actor_ai_catalog(provider)
        .with_context(|| format!("reading how actors behave for {loaded_path}"))?;
    // Those who came along behave as their templates say, like those the scene has.
    let came = synthetic_player_plan
        .iter()
        .map(|leader| (leader.actor_guid, &leader.template_name));
    let along = persistent_rpg_state.saved_companions.iter();
    for (guid, name) in came.chain(along.map(|companion| (companion.guid, &companion.name))) {
        let ai = template_ai.iter().find(|ai| {
            let template = ai.actor_template_name.as_deref();
            template.is_some_and(|template| template.eq_ignore_ascii_case(name.trim()))
        });
        if let Some(ai) = ai
            && plan.actor_ai.iter().all(|known| known.thing_guid != guid)
        {
            let mut ai = ai.clone();
            ai.thing_guid = guid;
            plan.actor_ai.push(ai);
        }
    }
    let actor_ai_profiles = build_window_actor_ai_profiles(&plan.actor_ai);
    let actor_mind_flags = build_window_actor_mind_flags(&plan.actor_ai);
    let actor_health_bits = build_actor_health_bits(&plan.instances);
    let thing_motion_tags = build_window_thing_motion_tags(&plan);
    let player_head_model_guids = plan
        .instances
        .iter()
        .filter_map(|instance| {
            (instance.thing_type == Some(7) && instance.head_drawable_index.is_some())
                .then(|| i32::try_from(instance.thing_guid).ok())
                .flatten()
        })
        .chain(
            synthetic_player_plan
                .as_ref()
                .filter(|player| player.head_model_name.is_some())
                .and_then(|player| i32::try_from(player.actor_guid).ok()),
        )
        .collect::<BTreeSet<_>>();
    let item_template_metadata = render_build_cache
        .thing_template_metadata_catalog(provider)
        .with_context(|| format!("building thing template metadata for {loaded_path}"))?;
    // Every weapon a player may come to hold needs its combat stats, not only the ones the
    // scene's actors start with.
    let weapon_template_names = item_template_metadata
        .iter()
        .filter(|(_, metadata)| metadata.thing_type == Some(5))
        .map(|(name, _)| name.clone());
    let weapon_combat_stats = build_weapon_combat_stats(
        provider,
        &plan.weapon_fx,
        weapon_template_names,
        render_build_cache,
    )
    .with_context(|| format!("building weapon combat stats for {loaded_path}"))?;
    let synthetic_player_render_transform = synthetic_player_plan.as_ref().and_then(|_| {
        player.as_ref().and_then(|player| {
            player
                .visual
                .map(|visual| (visual.position, [0.0, 0.0, visual.yaw_degrees]))
        })
    });
    let script_start = Instant::now();
    let script_runtime = match load_script_runtime(
        provider,
        &plan.instances,
        &script_scene_layers,
        &thing_guids,
        &render_interaction_positions,
        &render_interaction_bounds,
        &render_region_volumes,
        &actor_render_bounds,
        &thing_render_bounds,
        &thing_game_types,
        &thing_flags,
        &thing_render_flags,
        &thing_motion_tags,
        &player_head_model_guids,
        &thing_collision_profiles,
        &actor_weapon_templates,
        &actor_ai_profiles,
        template_ai,
        &plan.starting_items,
        &plan.interest_points,
        &actor_mind_flags,
        &actor_health_bits,
        &weapon_combat_stats,
        &item_template_metadata,
        codex_runtime_template,
        sequence_context.as_ref(),
        synthetic_player_plan.as_ref(),
        synthetic_player_render_transform,
        sequence_exit_state,
        persistent_rpg_state,
        voice_timing_catalog(provider),
    ) {
        Ok(script_runtime) => script_runtime,
        Err(error) => {
            println!("window_scene_scripts path={loaded_path} error={error:#}");
            None
        }
    };
    let scripts_ms = elapsed_ms(script_start);
    let script_runtime = script_runtime.map(|mut runtime| {
        runtime.scene_treasure_classes = plan
            .instances
            .iter()
            .filter_map(|instance| {
                let guid = i32::try_from(instance.thing_guid).ok()?;
                Some((guid, instance.treasure_class?))
            })
            .collect();
        runtime.set_scene_sounds(&plan.music_name, &plan.ambient_sound_name);
        if let Some(level) = &plan.level {
            runtime.set_sectors(&level.sector_topology);
        }
        runtime
    });
    if let Some(script_runtime) = script_runtime.as_ref() {
        scene_renderer.set_random_stream(script_runtime.random_stream());
    }
    let particle_random = script_runtime.as_ref().map(GameRuntime::random_stream);
    let stats = scene_renderer.stats();
    let model_motion_sets = plan
        .drawables
        .iter()
        .filter(|drawable| drawable.motion_set.is_some())
        .count();
    let model_motion_entries = plan
        .drawables
        .iter()
        .filter_map(|drawable| drawable.motion_set.as_ref())
        .map(|motion_set| motion_set.motions.len())
        .sum::<usize>();
    println!(
        "window_scene path={} draw_items={} sky_items={} world_items={} model_items={} world_dynamic_lights={} world_shadowblobs={} silhouette_shadows={} model_light_style_vertices={} actor_ai={} actor_mind_flags={} actor_healths={} model_motion_sets={} model_motion_entries={} draw_bind_groups={} fallback_bind_groups={} bitmap_loaded={} bitmap_rgba_bytes={} static_cache={}",
        loaded_path,
        stats.draw_items,
        stats.sky_items,
        stats.world_items,
        stats.model_items,
        stats.world_dynamic_lights,
        stats.world_shadowblobs,
        stats.silhouette_shadows,
        stats.model_light_style_vertices,
        plan.actor_ai.len(),
        actor_mind_flags.len(),
        actor_health_bits.len(),
        model_motion_sets,
        model_motion_entries,
        stats.draw_bind_groups,
        stats.fallback_bind_groups,
        bitmap_report.loaded,
        bitmap_report.rgba_bytes,
        if static_cache_hit { "hit" } else { "miss" }
    );
    let particles_start = Instant::now();
    let particle_overlay = if !script_scene_layers.is_empty()
        || !plan.weapon_fx.is_empty()
        || plan.drawables.iter().any(is_torch_weapon_drawable)
    {
        load_window_scene_particle_pipeline(
            provider,
            &script_scene_layers,
            &thing_guids,
            &plan,
            renderer,
            particle_texture_cache,
            render_build_cache,
            particle_fx_plan_cache,
            particle_runtime_config_cache,
            particle_random,
            Some(game_fast_random),
        )
        .with_context(|| format!("building window particle overlay for {loaded_path}"))?
    } else {
        None
    };
    let (particle_renderer, particle_runtime) = particle_overlay
        .map(|(particle_renderer, particle_runtime)| {
            (Some(particle_renderer), Some(particle_runtime))
        })
        .unwrap_or((None, None));
    let particles_ms = elapsed_ms(particles_start);
    println!(
        "window_load_stages path={} upload_ms={:.1} scripts_ms={:.1} bitmaps_ms={:.1} gpu_resources_ms={:.1} scene_renderer_ms={:.1} particles_ms={:.1} total_ms={:.1}",
        loaded_path,
        upload_ms,
        scripts_ms,
        bitmaps_ms,
        gpu_resources_ms,
        scene_renderer_ms,
        particles_ms,
        elapsed_ms(total_start)
    );
    Ok(WindowSceneLoadResult {
        scene_path: loaded_path.to_owned(),
        resolved_request,
        music_name: (!plan.music_name.is_empty()).then(|| plan.music_name.clone()),
        ambient_sound_name: (!plan.ambient_sound_name.is_empty())
            .then(|| plan.ambient_sound_name.clone()),
        sector_sounds: plan.sector_sounds.clone(),
        point_sounds: plan.point_sounds.clone(),
        scene_plan: Some(plan),
        scene_upload: Some(upload),
        scene_bounds: bounds,
        scene_renderer: Some(scene_renderer),
        particle_renderer,
        particle_runtime,
        script_runtime,
        player,
        teleporter_arrival_target,
    })
}

pub(crate) fn build_window_thing_motion_tags(
    plan: &re_scene::RenderScenePlan,
) -> BTreeMap<i32, Vec<re_scene::RenderModelMotionTagPlan>> {
    primary_motion_drawable_indices(&plan.instances)
        .into_iter()
        .filter_map(|(thing_guid, drawable_index)| {
            let drawable = plan.drawables.get(drawable_index)?;
            let tags = drawable.animation.as_ref()?.tags.clone();
            (!tags.is_empty()).then_some((thing_guid, tags))
        })
        .collect()
}

pub(crate) fn primary_motion_drawable_indices(
    instances: &[re_scene::RenderSceneInstance],
) -> BTreeMap<i32, usize> {
    instances
        .iter()
        .filter_map(|instance| {
            let thing_guid = i32::try_from(instance.thing_guid).ok()?;
            let drawable_index = usize::try_from(instance.drawable_index?).ok()?;
            Some((thing_guid, drawable_index))
        })
        .collect()
}

pub(crate) fn append_window_persistent_teleporters_to_render_plan(
    provider: &re_assets::AssetProvider,
    plan: &mut re_scene::RenderScenePlan,
    render_build_cache: &mut re_scene::RenderSceneBuildCache,
    sequence_exit_state: &SequenceExitState,
    current_location_index: i32,
) -> Result<usize> {
    let mut appended = 0usize;
    let mut next_thing_index = plan
        .instances
        .iter()
        .map(|instance| instance.thing_index)
        .chain(plan.drawables.iter().map(|drawable| drawable.thing_index))
        .max()
        .map(|index| index.saturating_add(1))
        .unwrap_or(0);
    for (&endpoint_guid, endpoint) in &sequence_exit_state.teleporter_endpoints {
        if endpoint.location != current_location_index {
            continue;
        }
        let Some(template_name) = endpoint.template_name.as_deref() else {
            continue;
        };
        let Ok(thing_guid) = u32::try_from(endpoint_guid) else {
            continue;
        };
        if plan
            .instances
            .iter()
            .any(|instance| instance.thing_guid == thing_guid)
        {
            continue;
        }
        let transform = if let Some(position_bits) = endpoint.position_bits {
            Some((
                position_bits.map(f32::from_bits),
                endpoint
                    .orientation_bits
                    .map(|bits| bits.map(f32::from_bits))
                    .unwrap_or([0.0; 3]),
            ))
        } else {
            select_window_entrance_start(
                plan,
                endpoint.portal_entrance,
                WindowEntranceStartSource::MergedAlternate,
                WindowEntranceStartSource::MergedPlayer,
            )
            .map(|(start, _)| {
                (
                    start.position,
                    [
                        0.0,
                        0.0,
                        player_visual_yaw_degrees_from_forward(start.forward),
                    ],
                )
            })
        };
        let Some((position, orientation)) = transform else {
            continue;
        };
        if re_scene::append_template_instance_to_render_scene_plan_with_cache(
            provider,
            plan,
            render_build_cache,
            next_thing_index,
            thing_guid,
            template_name,
            position,
            orientation,
        )? {
            next_thing_index = next_thing_index.saturating_add(1);
            appended += 1;
        }
    }
    Ok(appended)
}

pub(crate) fn resolve_window_teleporter_arrival_target(
    plan: &re_scene::RenderScenePlan,
    sequence_exit_state: &SequenceExitState,
    pending: WindowPendingTeleporterArrival,
) -> Option<TeleporterArrivalTarget> {
    let endpoint = sequence_exit_state
        .teleporter_endpoints
        .get(&pending.destination_guid)?;
    if endpoint.location != pending.destination_location {
        return None;
    }
    if let Some(position_bits) = endpoint.position_bits {
        return Some(TeleporterArrivalTarget {
            destination_guid: pending.destination_guid,
            position: position_bits.map(f32::from_bits),
            orientation: endpoint
                .orientation_bits
                .map(|bits| bits.map(f32::from_bits))
                .unwrap_or([0.0; 3]),
        });
    }
    let (start, _) = select_window_entrance_start(
        plan,
        endpoint.portal_entrance,
        WindowEntranceStartSource::MergedAlternate,
        WindowEntranceStartSource::MergedPlayer,
    )?;
    Some(TeleporterArrivalTarget {
        destination_guid: pending.destination_guid,
        position: start.position,
        orientation: [
            0.0,
            0.0,
            player_visual_yaw_degrees_from_forward(start.forward),
        ],
    })
}

pub(crate) fn load_window_scene_particle_pipeline(
    provider: &re_assets::AssetProvider,
    scene_layers: &[ScriptSceneLayer],
    thing_guids: &re_scene::templates::ThingGuids,
    render_plan: &re_scene::RenderScenePlan,
    renderer: &SceneGpu,
    particle_texture_cache: &mut ParticleTextureLoadCache,
    render_build_cache: &mut re_scene::RenderSceneBuildCache,
    particle_fx_plan_cache: &mut Option<re_scene::ParticleFxRuntimePlan>,
    particle_runtime_config_cache: &mut Option<Vec<re_scene::ParticleEmitterRuntimeConfig>>,
    game_random: Option<re_core::rng::SharedRandom>,
    game_fast_random: Option<re_core::rng::SharedFastRandom>,
) -> Result<
    Option<(
        re_render::ParticleRenderPipeline,
        WindowSceneParticleRuntime,
    )>,
> {
    let mut merged_scene_particle_plan = re_scene::SceneParticlePlan {
        scene_path: scene_layers
            .iter()
            .map(|layer| layer.scene_path.as_str())
            .collect::<Vec<_>>()
            .join("+"),
        scene_name: scene_layers
            .iter()
            .map(|layer| layer.scene_path.as_str())
            .collect::<Vec<_>>()
            .join("+"),
        ..re_scene::SceneParticlePlan::default()
    };
    let template_files = render_build_cache
        .template_files(provider)
        .context("loading particle template cache")?;
    if particle_fx_plan_cache.is_none() {
        let mut particle_plan = re_scene::build_particle_fx_runtime_plan(provider, &template_files)
            .context("building global particle fx runtime plan")?;
        re_scene::ensure_particle_texture(&mut particle_plan, "LensFlare_object.tga");
        re_scene::ensure_particle_texture(&mut particle_plan, "WalkTarget.tga");
        *particle_fx_plan_cache = Some(particle_plan);
        *particle_runtime_config_cache = None;
    }
    if let Some(particle_plan) = particle_fx_plan_cache.as_mut() {
        for twinkle in &render_plan.twinkles {
            re_scene::ensure_particle_material(provider, particle_plan, &twinkle.material_name)
                .with_context(|| format!("loading twinkle material {}", twinkle.material_name))?;
        }
    }
    let particle_plan = particle_fx_plan_cache
        .as_ref()
        .expect("particle fx plan cache initialized");
    if particle_runtime_config_cache.is_none() {
        *particle_runtime_config_cache =
            Some(re_scene::build_particle_runtime_configs(particle_plan));
    }
    let particle_configs = particle_runtime_config_cache
        .as_ref()
        .expect("particle runtime config cache initialized");
    let mut source_summaries = Vec::new();

    for layer in scene_layers {
        let scene_path = &layer.scene_path;
        let mut scene_particle_plan = re_scene::build_scene_particle_plan_with_templates(
            provider,
            scene_path,
            &template_files,
            particle_plan,
        )
        .with_context(|| format!("building scene particle plan for {scene_path}"))?;
        // Same index/handle shift as the merged render plan for this layer.
        for instance in &mut scene_particle_plan.instances {
            instance.thing_index += layer.thing_index_offset;
            instance.thing_guid = thing_guids.guid(instance.thing_index);
        }
        source_summaries.push(format!(
            "{}:{}",
            scene_path,
            scene_particle_plan.instances.len()
        ));
        merged_scene_particle_plan.missing_emitters += scene_particle_plan.missing_emitters;
        merged_scene_particle_plan.unresolved_templates += scene_particle_plan.unresolved_templates;
        merged_scene_particle_plan
            .instances
            .extend(scene_particle_plan.instances);
    }

    let mut particle_runtime = WindowSceneParticleRuntime::warmed_with_randoms(
        &merged_scene_particle_plan,
        particle_configs,
        1000.0,
        game_random,
        game_fast_random,
    );
    let weapon_fx_emitters =
        particle_runtime.append_weapon_fx_emitters(render_plan, particle_configs, 1000.0);
    let torch_lights = particle_runtime.append_carried_torch_lights(render_plan);
    let lens_flare_sources = particle_runtime.append_authored_lens_flare_sources(render_plan);
    let twinkle_sources = particle_runtime.append_twinkle_sources(render_plan, particle_plan);
    let billboards = particle_runtime.advance_and_snapshot(0);
    let upload = re_render::build_particle_billboard_upload(&billboards);
    let flare_texture_index = particle_plan
        .textures
        .iter()
        .position(|texture| texture.name.eq_ignore_ascii_case("LensFlare_object.tga"));
    let walk_target_texture_index = particle_plan
        .textures
        .iter()
        .position(|texture| texture.name.eq_ignore_ascii_case("WalkTarget.tga"));
    let texture_indices = billboards
        .iter()
        .flat_map(|billboard| billboard.texture_indices.iter().copied())
        .chain(flare_texture_index)
        .chain(walk_target_texture_index)
        .chain(particle_runtime.twinkle_texture_indices())
        .collect::<BTreeSet<_>>();
    let texture_report = load_particle_texture_uploads_for_indices(
        provider,
        particle_plan,
        texture_indices,
        particle_texture_cache,
    );
    let particle_renderer = re_render::ParticleRenderPipeline::new(
        renderer.device(),
        renderer.queue(),
        renderer.scene_format(),
        upload,
        &texture_report.textures,
    )?;
    let stats = particle_renderer.stats();
    println!(
        "window_scene_particles path={} sources={} instances={} weapon_fx_emitters={} torch_lights={} lens_flare_sources={} twinkle_sources={} billboards={} draw_items={} gpu_textures={} fallback_texture_batches={} texture_loaded={} texture_missing={} texture_decode_errors={}",
        merged_scene_particle_plan.scene_path,
        source_summaries.join(","),
        merged_scene_particle_plan.instances.len(),
        weapon_fx_emitters,
        torch_lights,
        lens_flare_sources,
        twinkle_sources,
        stats.billboards,
        stats.draw_items,
        stats.gpu_textures,
        stats.fallback_texture_batches,
        texture_report.loaded,
        texture_report.missing,
        texture_report.decode_errors
    );
    Ok(Some((particle_renderer, particle_runtime)))
}

pub(crate) fn load_headless_scene_pipeline(
    game_data: &PathBuf,
    scene_path: &str,
    renderer: &re_render::HeadlessRenderer,
) -> Result<re_render::SceneRenderPipeline> {
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, game_data)
        .with_context(|| format!("mounting game files at {}", game_data.display()))?;
    let plan = re_scene::build_render_scene_plan(&provider, scene_path)
        .with_context(|| format!("building render scene plan for {scene_path}"))?;
    let upload = re_scene::build_scene_upload(&plan);
    let bounds = re_scene::SceneBounds::from_upload(&upload);
    let mut bitmap_cache = BitmapTextureLoadCache::default();
    let bitmap_report = load_bitmap_textures_for_upload(&provider, &upload, &mut bitmap_cache);
    if bitmap_report.missing != 0 || bitmap_report.decode_errors != 0 {
        bail!(
            "headless scene bitmap load failed: missing={} decode_errors={}",
            bitmap_report.missing,
            bitmap_report.decode_errors
        );
    }
    let resources = re_render::upload_scene_static_resources_with_bitmaps(
        renderer.device(),
        renderer.queue(),
        &upload,
        &bitmap_report.textures,
    )?;
    Ok(re_render::SceneRenderPipeline::new(
        renderer.device(),
        renderer.queue(),
        renderer.scene_format(),
        resources,
        bounds,
    ))
}

/// Voice line timings for the game runtime. Measuring every recording takes a while, so it is
/// done for the first scene only: the game data stays the same while the game runs.
pub(crate) fn voice_timing_catalog(provider: &re_assets::AssetProvider) -> VoiceTimingCatalog {
    static CATALOG: std::sync::OnceLock<VoiceTimingCatalog> = std::sync::OnceLock::new();
    CATALOG
        .get_or_init(|| {
            let (voice_duration, conversation_voice_duration_ms, conversation_voice_subtitles) =
                re_audio::load_voice_duration_catalog(provider);
            VoiceTimingCatalog {
                voice_duration,
                conversation_voice_duration_ms,
                conversation_voice_subtitles,
            }
        })
        .clone()
}
