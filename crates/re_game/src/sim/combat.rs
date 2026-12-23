use super::*;

#[derive(Debug, Clone)]
pub struct ActorHealthProfile {
    pub health_bits: u32,
    pub max_health_bits: u32,
    pub base_stat_bits: Vec<(i32, u32)>,
    pub soak_bits: [u32; 10],
    pub archetype: Option<u8>,
    /// The flags the actor starts with, when its template gives them.
    pub actor_flags: Option<i32>,
    /// The experience killing the actor is worth, when its template gives it.
    pub experience: Option<i32>,
}

pub fn build_actor_health_bits(
    instances: &[re_scene::RenderSceneInstance],
) -> BTreeMap<i32, ActorHealthProfile> {
    instances
        .iter()
        .filter_map(|instance| {
            let actor_guid = i32::try_from(instance.thing_guid).ok()?;
            let default_health_bits = is_actor_instance(instance).then_some(100.0f32.to_bits());
            let max_health_bits = instance.actor_max_health_bits.or(default_health_bits)?;
            let health_bits = instance.actor_health_bits.or(default_health_bits)?;
            Some((
                actor_guid,
                ActorHealthProfile {
                    health_bits,
                    max_health_bits,
                    base_stat_bits: instance.actor_base_stat_bits.clone(),
                    soak_bits: instance.actor_soak_bits,
                    archetype: instance.actor_archetype,
                    actor_flags: instance.actor_flags,
                    experience: instance.actor_experience,
                },
            ))
        })
        .collect()
}

/// The health, stats and soak of every actor in the scene and of the player made for the
/// chronicle, who is not one of the scene's things. Scripts and the world both read the
/// player's stats from here, so a blow the player swings rolls with the player's own.
pub(crate) fn actor_health_profiles_with_player(
    actor_health_bits: &BTreeMap<i32, ActorHealthProfile>,
    synthetic_player_plan: Option<&re_scene::PlayerTemplateRuntimePlan>,
) -> BTreeMap<i32, ActorHealthProfile> {
    let mut profiles = actor_health_bits.clone();
    if let Some(plan) = synthetic_player_plan
        && let Ok(player_guid) = i32::try_from(plan.actor_guid)
    {
        profiles.insert(
            player_guid,
            ActorHealthProfile {
                health_bits: plan.health_bits,
                max_health_bits: plan.max_health_bits,
                base_stat_bits: plan.base_stat_bits.clone(),
                soak_bits: plan.soak_bits,
                archetype: plan.archetype,
                actor_flags: None,
                experience: None,
            },
        );
    }
    profiles
}

pub(crate) fn is_actor_instance(instance: &re_scene::RenderSceneInstance) -> bool {
    matches!(instance.thing_type, Some(0 | 7))
}

/// Combat stats for the weapons the scene's actors hold, `punch`, and the other weapon
/// templates named.
pub fn build_weapon_combat_stats(
    provider: &re_assets::AssetProvider,
    weapon_fx: &[re_scene::RenderSceneWeaponFxPlan],
    weapon_template_names: impl IntoIterator<Item = String>,
    render_build_cache: &mut re_scene::RenderSceneBuildCache,
) -> Result<BTreeMap<String, re_scene::WeaponTemplateCombatStats>> {
    let mut template_names = weapon_fx
        .iter()
        .map(|fx| fx.weapon_template_name.clone())
        .collect::<BTreeSet<_>>();
    template_names.extend(weapon_template_names);
    template_names.insert("punch".to_owned());

    let mut stats = BTreeMap::new();
    for template_name in template_names {
        if let Some(template_stats) =
            render_build_cache.weapon_template_combat_stats(provider, &template_name)?
        {
            stats.insert(
                template_stats.template_name.to_ascii_lowercase(),
                template_stats,
            );
        }
    }
    Ok(stats)
}

pub(crate) fn load_read_text_catalog(
    provider: &re_assets::AssetProvider,
) -> Result<BTreeMap<String, re_formats::ChronicleText>> {
    let mut catalog = BTreeMap::new();
    let mut stack = vec![String::new()];
    while let Some(directory) = stack.pop() {
        for entry in provider.enumerate(&directory) {
            if entry.directory {
                stack.push(entry.relative_path);
                continue;
            }
            if !entry.relative_path.to_ascii_lowercase().ends_with(".ntx") {
                continue;
            }
            let blob = provider.open(&entry.relative_path, re_assets::AssetClass::StringTable)?;
            let Ok(table) = re_formats::parse_ntx(&entry.relative_path, &blob.bytes) else {
                continue;
            };
            for text in table.texts {
                catalog.insert(text.key.to_ascii_lowercase(), text);
            }
        }
    }
    Ok(catalog)
}

pub(crate) fn script_conversation_file_key(value: &str) -> String {
    value
        .trim()
        .replace('/', "\\")
        .rsplit('\\')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

pub(crate) fn load_conversation_catalog(
    provider: &re_assets::AssetProvider,
) -> Result<BTreeMap<String, re_formats::ConversationFile>> {
    let mut catalog = BTreeMap::new();
    let mut stack = vec!["Conversations".to_owned()];
    while let Some(directory) = stack.pop() {
        for entry in provider.enumerate(&directory) {
            if entry.directory {
                stack.push(entry.relative_path);
                continue;
            }
            if !entry.relative_path.to_ascii_lowercase().ends_with(".nco") {
                continue;
            }
            let blob = provider.open(&entry.relative_path, re_assets::AssetClass::Conversation)?;
            let Ok(file) = re_formats::parse_nco(&entry.relative_path, &blob.bytes) else {
                continue;
            };
            catalog.insert(script_conversation_file_key(&entry.relative_path), file);
        }
    }
    Ok(catalog)
}

pub(crate) fn load_buy_sell_catalogs(
    provider: &re_assets::AssetProvider,
) -> Result<Vec<(String, re_formats::BuyCatalog)>> {
    let mut catalogs = Vec::new();
    let mut stack = vec![String::new()];
    while let Some(directory) = stack.pop() {
        for entry in provider.enumerate(&directory) {
            if entry.directory {
                stack.push(entry.relative_path);
                continue;
            }
            if !entry.relative_path.to_ascii_lowercase().ends_with(".nbs") {
                continue;
            }
            let blob = provider.open(&entry.relative_path, re_assets::AssetClass::Store)?;
            catalogs.push((entry.relative_path, re_formats::parse_buy(&blob.bytes)));
        }
    }
    catalogs.sort_by(|left, right| {
        left.0
            .to_ascii_lowercase()
            .cmp(&right.0.to_ascii_lowercase())
    });
    Ok(catalogs)
}

pub(crate) fn load_player_profiles(
    provider: &re_assets::AssetProvider,
    instances: &[re_scene::RenderSceneInstance],
) -> BTreeMap<i32, re_formats::PlayerProfile> {
    instances
        .iter()
        .filter(|instance| instance.thing_type == Some(THING_TYPE_PLAYER))
        .filter_map(|instance| {
            let player_guid = i32::try_from(instance.thing_guid).ok()?;
            let profile_name = instance
                .actor_npc_reference
                .as_deref()
                .or(instance.template_name.as_deref())?
                .trim();
            if profile_name.is_empty() {
                return None;
            }
            let profile_path = if profile_name.to_ascii_lowercase().ends_with(".npc") {
                format!("misc/{profile_name}")
            } else {
                format!("misc/{profile_name}.npc")
            };
            let profile_blob = provider
                .open(&profile_path, re_assets::AssetClass::Store)
                .ok()?;
            let profile = re_formats::parse_npc(&profile_blob.bytes);
            Some((player_guid, profile))
        })
        .collect()
}

pub(crate) fn load_player_clan_definitions(
    provider: &re_assets::AssetProvider,
    profiles: &BTreeMap<i32, re_formats::PlayerProfile>,
) -> BTreeMap<i32, re_formats::ClanDefinition> {
    let Ok(clan_blob) = provider.open("misc/game.ncd", re_assets::AssetClass::Store) else {
        return BTreeMap::new();
    };
    let clan_table = re_formats::parse_ncd(&clan_blob.bytes);
    profiles
        .iter()
        .filter_map(|(&player_guid, profile)| {
            let clan_name = profile.clan.as_deref()?;
            let clan = re_formats::find_clan_definition(&clan_table, clan_name)?.clone();
            Some((player_guid, clan))
        })
        .collect()
}

pub(crate) fn load_discipline_group_definitions(
    provider: &re_assets::AssetProvider,
) -> (
    Vec<String>,
    BTreeMap<String, re_formats::DisciplineGroupDefinition>,
) {
    let Ok(blob) = provider.open("misc/game.ndg", re_assets::AssetClass::Store) else {
        return (Vec::new(), BTreeMap::new());
    };
    let definitions = re_formats::parse_ndg(&blob.bytes).definitions;
    let order = definitions
        .iter()
        .map(|definition| definition.name.clone())
        .collect();
    let definitions = definitions
        .into_iter()
        .map(|definition| (definition.name.clone(), definition))
        .collect();
    (order, definitions)
}

pub(crate) fn seed_player_profile_disciplines(
    host: &mut crate::RuntimeCodexHost,
    player_guid: i32,
    profile: &re_formats::PlayerProfile,
) {
    for discipline in &profile.disciplines {
        host.seed_actor_discipline_name(
            player_guid,
            &discipline.name,
            discipline.level,
            (discipline.quick_slot >= 0).then_some(discipline.quick_slot),
        );
    }
}

pub(crate) fn seed_player_profile_progress(
    world_state: &mut crate::RuntimeWorldState,
    player_guid: i32,
    profile: &re_formats::PlayerProfile,
) {
    let Some(player) = world_state.players.get_mut(&player_guid) else {
        return;
    };
    if let Some(experience) = profile.experience {
        player.unspent_experience = experience;
    }
    if let Some(total_experience) = profile.total_experience {
        player.total_experience_awarded = total_experience;
    }
}

pub(crate) fn seed_created_player_host(
    host: &mut crate::RuntimeCodexHost,
    plan: &re_scene::PlayerTemplateRuntimePlan,
) -> Option<i32> {
    let player_guid = i32::try_from(plan.actor_guid).ok()?;
    host.seed_current_player_guid(player_guid);
    if let Some(cast_id) = plan.profile.name.as_deref() {
        host.set_cast_id(cast_id, player_guid);
    }
    host.seed_actor_flags(player_guid, plan.actor_flags | THING_AF_INPARTY, false);
    host.seed_actor_flags(player_guid, THING_AF2_PARTY_ACTIVE, true);
    // The profile's cash is added to the party's gold as the player is made.
    if let Some(cash) = plan.profile.cash {
        let gold = host.actor_gold(player_guid).wrapping_add(cash);
        host.seed_actor_gold(player_guid, gold);
    }
    Some(player_guid)
}

pub(crate) fn seed_created_player_world(
    world_state: &mut crate::RuntimeWorldState,
    plan: &re_scene::PlayerTemplateRuntimePlan,
) -> Option<i32> {
    let player_guid = i32::try_from(plan.actor_guid).ok()?;
    world_state.seed_thing_kind(player_guid, crate::RuntimeThingKind::Player);
    world_state.apply_command(&crate::RuntimeWorldCommand::PlayerSetCurrent { player_guid });
    if !world_state.party_player_guids.contains(&player_guid) {
        world_state.apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid });
    }
    let flags = plan.actor_flags | THING_AF_INPARTY;
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetFlags {
        actor_guid: player_guid,
        old_flags: 0,
        new_flags: flags,
        changed_flags: flags,
        flags2: false,
    });
    world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetFlags {
        actor_guid: player_guid,
        old_flags: 0,
        new_flags: THING_AF2_PARTY_ACTIVE,
        changed_flags: THING_AF2_PARTY_ACTIVE,
        flags2: true,
    });
    Some(player_guid)
}

pub(crate) fn runtime_kind_for_type(game_type: u32) -> crate::RuntimeThingKind {
    match game_type {
        THING_TYPE_ACTOR => crate::RuntimeThingKind::Actor,
        THING_TYPE_PLAYER => crate::RuntimeThingKind::Player,
        THING_TYPE_ITEM => crate::RuntimeThingKind::Item,
        THING_TYPE_WEAPON => crate::RuntimeThingKind::Weapon,
        THING_TYPE_ARMOR => crate::RuntimeThingKind::Armor,
        THING_TYPE_PROP => crate::RuntimeThingKind::Prop,
        _ => crate::RuntimeThingKind::Thing,
    }
}

/// Makes the things of a scene and their scripts. The scripts begin the scene only with
/// [`GameRuntime::begin_scene`], once what a save keeps of it is restored: what they start
/// then is not undone.
pub fn load_script_runtime(
    provider: &re_assets::AssetProvider,
    instances: &[re_scene::RenderSceneInstance],
    scene_layers: &[ScriptSceneLayer],
    thing_guids: &re_scene::templates::ThingGuids,
    render_interaction_positions: &BTreeMap<usize, [f32; 3]>,
    render_interaction_bounds: &BTreeMap<usize, TriggerBounds>,
    render_region_volumes: &BTreeMap<usize, RegionVolume>,
    actor_render_bounds: &BTreeMap<i32, TriggerBounds>,
    thing_render_bounds: &BTreeMap<i32, TriggerBounds>,
    thing_game_types: &BTreeMap<i32, u32>,
    thing_flags: &BTreeMap<i32, i32>,
    thing_render_flags: &BTreeMap<i32, i32>,
    thing_motion_tags: &BTreeMap<i32, Vec<re_scene::RenderModelMotionTagPlan>>,
    player_head_model_guids: &BTreeSet<i32>,
    thing_collision_profiles: &BTreeMap<i32, (i32, u32, u32, u32, i32, u32)>,
    actor_weapon_templates: &BTreeMap<i32, String>,
    actor_ai_profiles: &BTreeMap<i32, ActorAiProfile>,
    template_ai: std::sync::Arc<Vec<re_scene::RenderSceneActorAiPlan>>,
    starting_items: &[re_scene::RenderSceneStartingItemPlan],
    interest_points: &[re_scene::RenderSceneInterestPointPlan],
    actor_mind_flags: &BTreeMap<i32, i32>,
    actor_health_bits: &BTreeMap<i32, ActorHealthProfile>,
    weapon_combat_stats: &BTreeMap<String, re_scene::WeaponTemplateCombatStats>,
    item_template_metadata: &[(String, re_scene::ThingTemplateMetadata)],
    codex_runtime_template: &mut Option<crate::CodexScriptRuntime>,
    sequence_context: Option<&ScriptSequenceContext>,
    synthetic_player_plan: Option<&re_scene::PlayerTemplateRuntimePlan>,
    synthetic_player_render_transform: Option<([f32; 3], [f32; 3])>,
    sequence_exit_state: &SequenceExitState,
    persistent_rpg_state: &PersistentRpgState,
    voice_timing: VoiceTimingCatalog,
) -> Result<Option<GameRuntime>> {
    let mut seen = BTreeSet::new();
    let scene_layers = scene_layers
        .iter()
        .filter(|layer| {
            !layer.scene_path.trim().is_empty()
                && layer.scene_path.to_ascii_lowercase().ends_with(".nsd")
                && seen.insert((
                    layer.scene_path.to_ascii_lowercase(),
                    layer.thing_index_offset,
                ))
        })
        .cloned()
        .collect::<Vec<_>>();
    if scene_layers.is_empty() {
        return Ok(None);
    }

    let mut sessions: Vec<ScriptSession> = Vec::new();
    let quest_log = persistent_rpg_state.quest_log();
    let mut world_state = crate::RuntimeWorldState::default();
    sequence_exit_state.seed_runtime_world(&mut world_state);
    let mut render_positions = BTreeMap::new();
    let mut render_orientations = BTreeMap::new();
    let mut scene_places = BTreeMap::new();
    // Things placed without scene frames take their turn from their template record, as the
    // render plan does.
    let render_orientations_by_thing_index = instances
        .iter()
        .filter_map(|instance| Some((instance.thing_index, instance.first_frame_aux_vector?)))
        .collect::<BTreeMap<_, _>>();
    let mut initial_render_updates = Vec::new();
    let mut initial_events = Vec::new();
    let mut authored_template_handles = BTreeMap::<i32, u32>::new();
    let mut effective_thing_types = thing_game_types.clone();
    let mut effective_thing_flags = thing_flags.clone();
    let mut effective_thing_collision_profiles = thing_collision_profiles.clone();
    let mut effective_actor_weapon_templates = actor_weapon_templates.clone();
    let effective_actor_health_bits =
        actor_health_profiles_with_player(actor_health_bits, synthetic_player_plan);
    let mut effective_starting_items = starting_items.to_vec();
    let read_text_catalog = load_read_text_catalog(provider)?;
    let conversation_catalog = load_conversation_catalog(provider)?;
    let buy_sell_catalogs = load_buy_sell_catalogs(provider)?;
    let mut player_profiles = load_player_profiles(provider, instances);
    let synthetic_player_guid =
        synthetic_player_plan.and_then(|plan| i32::try_from(plan.actor_guid).ok());
    if let (Some(plan), Some(player_guid)) = (synthetic_player_plan, synthetic_player_guid) {
        effective_thing_types.insert(player_guid, THING_TYPE_PLAYER);
        effective_thing_flags.insert(player_guid, plan.thing_flags);
        effective_thing_collision_profiles.insert(
            player_guid,
            (
                plan.collide_type,
                plan.collide_radius_bits,
                plan.collide_height_bits,
                0,
                0,
                0,
            ),
        );
        if let Some(default_weapon_template) = plan.default_weapon_template.as_ref() {
            effective_actor_weapon_templates.insert(player_guid, default_weapon_template.clone());
        }
        effective_starting_items.extend(plan.starting_items.iter().cloned());
        player_profiles.insert(player_guid, plan.profile.clone());
    }
    if let Some(items) = &persistent_rpg_state.saved_inventory
        && let Some(guid) = synthetic_player_guid.or_else(|| {
            effective_thing_types
                .iter()
                .find_map(|(&id, &kind)| (kind == THING_TYPE_PLAYER).then_some(id))
        })
    {
        effective_starting_items.retain(|i| i.actor_guid != guid as u32);
        effective_starting_items.extend(items.iter().cloned().map(|mut i| {
            i.actor_guid = guid as u32;
            i
        }));
    }
    for companion in &persistent_rpg_state.saved_companions {
        let guid = companion.guid;
        effective_thing_types.insert(guid as i32, THING_TYPE_PLAYER);
        effective_starting_items.extend(companion.inventory.iter().cloned().map(|mut item| {
            item.actor_guid = guid;
            item
        }));
    }
    if codex_runtime_template.is_none() {
        *codex_runtime_template = Some(crate::load_game_script_runtime(provider)?);
    }
    let Some(template_runtime) = codex_runtime_template.as_ref() else {
        return Ok(None);
    };
    // Things made from here on take guids past every thing of the scene.
    let guid_counter = template_runtime.host().thing_guids().clone();
    let scene_guid_end = instances
        .iter()
        .map(|instance| instance.thing_guid)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    if guid_counter.next() < scene_guid_end {
        guid_counter.set(scene_guid_end);
    }
    // An item that already goes by a guid keeps it, unless something else here does.
    let mut taken: BTreeSet<u32> = instances.iter().map(|i| i.thing_guid).collect();
    let starting_item_guids: Vec<i32> = effective_starting_items
        .iter()
        .map(|item| {
            let guid = item
                .guid
                .filter(|&guid| guid != 0 && taken.insert(guid))
                .unwrap_or_else(|| guid_counter.take());
            i32::try_from(guid).unwrap_or(i32::MAX)
        })
        .collect();
    // Starting items are things of their template's type, like any item made later; the UI
    // describes them by it.
    for (item, &item_guid) in effective_starting_items.iter().zip(&starting_item_guids) {
        effective_thing_types.insert(item_guid, item.thing_type.unwrap_or(THING_TYPE_ITEM));
    }
    let player_clan_definitions = load_player_clan_definitions(provider, &player_profiles);
    let (discipline_group_order, discipline_group_definitions) =
        load_discipline_group_definitions(provider);
    let VoiceTimingCatalog {
        voice_duration: voice_duration_catalog,
        conversation_voice_duration_ms,
        conversation_voice_subtitles,
    } = voice_timing;
    let conversation_actor_cast_names = item_template_metadata
        .iter()
        .filter_map(|(template_name, metadata)| {
            metadata
                .actor_cast_name()
                .map(|cast_name| (template_name.to_ascii_lowercase(), cast_name.to_owned()))
        })
        .collect::<BTreeMap<_, _>>();
    let template_script_classes = item_template_metadata
        .iter()
        .filter_map(|(template_name, metadata)| {
            metadata
                .script_class()
                .map(|class_name| (template_name.to_ascii_lowercase(), class_name.to_owned()))
        })
        .collect::<BTreeMap<_, _>>();
    let mut created_invocations = 0usize;
    let mut exit_state_invocations = 0usize;
    let path_end_invocations = 0usize;
    // Exits opened or closed while the scene starts, in order: (location, exit, closed).
    let mut startup_exit_changes: Vec<(String, i32, bool)> = Vec::new();
    // Kinds scripts give actors while the scene starts, in order: (actor, kind).
    let mut startup_actor_kinds: Vec<(i32, u8)> = Vec::new();
    // The actors scripts make while the scene starts.
    let mut startup_actors: Vec<(i32, re_scene::ActorStart)> = Vec::new();
    // How those behave whom the starting scripts make, and the teams they give anyone.
    let mut made_ai = BTreeMap::<i32, ActorAiProfile>::new();
    let mut startup_teams = BTreeMap::<i32, crate::ActorTeams>::new();
    for layer in scene_layers {
        let ScriptSceneLayer {
            scene_path,
            thing_index_offset,
            alternate_starts,
        } = layer;
        let mut script_runtime = template_runtime.clone();
        configure_codex_sequence_host(
            script_runtime.host_mut(),
            sequence_context,
            sequence_exit_state,
        );
        script_runtime.host_mut().share_quest_log(&quest_log);
        for (&thing_guid, &game_type) in &effective_thing_types {
            script_runtime
                .host_mut()
                .register_thing_kind(thing_guid, runtime_kind_for_type(game_type));
        }
        if let Some(plan) = synthetic_player_plan {
            seed_created_player_host(script_runtime.host_mut(), plan);
            // The player made from the chronicle's template keeps that template's name, which
            // gives the player's shown name.
            if let Some(player_guid) = synthetic_player_guid
                && !plan.template_name.trim().is_empty()
            {
                let template_handle = script_runtime
                    .host_mut()
                    .intern_host_string(plan.template_name.trim());
                script_runtime
                    .host_mut()
                    .seed_thing_template_name(player_guid, Some(template_handle));
                authored_template_handles
                    .entry(player_guid)
                    .or_insert(template_handle);
            }
        }
        for (filename, file) in &conversation_catalog {
            for conversation in &file.conversations {
                script_runtime
                    .host_mut()
                    .seed_conversation(filename, &conversation.name);
            }
        }
        for (filename, catalog) in &buy_sell_catalogs {
            script_runtime
                .host_mut()
                .seed_buy_catalog(filename, catalog.clone());
        }
        for (voice_id, duration_seconds) in &voice_duration_catalog {
            script_runtime
                .host_mut()
                .seed_voice_duration_seconds(voice_id, *duration_seconds);
        }
        script_runtime
            .host_mut()
            .seed_template_ai(template_ai.clone());
        for (template_name, metadata) in item_template_metadata {
            script_runtime
                .host_mut()
                .seed_thing_template_defaults(template_name, *metadata);
        }
        for instance in instances {
            let Ok(thing_guid) = i32::try_from(instance.thing_guid) else {
                continue;
            };
            if thing_guid == 0 {
                continue;
            }
            let Some(template_name) = instance.template_name.as_deref() else {
                continue;
            };
            if let Some(template_handle) = script_runtime
                .host_mut()
                .seed_existing_thing_from_template(thing_guid, template_name)
            {
                authored_template_handles
                    .entry(thing_guid)
                    .or_insert(template_handle);
            }
        }
        for stats in weapon_combat_stats.values() {
            for mode in &stats.attack_modes {
                let Some(template_name) = mode.projectile_template_name.as_deref() else {
                    continue;
                };
                script_runtime.host_mut().seed_projectile_template_defaults(
                    template_name,
                    i32::try_from(mode.projectile_flags.unwrap_or(0)).unwrap_or(i32::MAX),
                    mode.projectile_damage.unwrap_or(10),
                    mode.projectile_damage_type.unwrap_or(0),
                );
            }
        }
        for (&thing_guid, &flags) in &effective_thing_flags {
            script_runtime
                .host_mut()
                .seed_thing_flags(thing_guid, flags);
        }
        for (&thing_guid, &flags) in thing_render_flags {
            script_runtime
                .host_mut()
                .seed_thing_render_flags(thing_guid, flags);
        }
        for &player_guid in player_head_model_guids {
            script_runtime
                .host_mut()
                .register_thing_kind(player_guid, crate::RuntimeThingKind::Player);
            script_runtime
                .host_mut()
                .seed_player_head_model_present(player_guid);
        }
        for (&thing_guid, tags) in thing_motion_tags {
            for tag in tags {
                let Some(tag_id) = tag.tag_id else {
                    continue;
                };
                let (Ok(tag_id), Ok(bone_index)) =
                    (i32::try_from(tag_id), i32::try_from(tag.bone_index))
                else {
                    continue;
                };
                script_runtime.host_mut().seed_thing_motion_tag(
                    thing_guid,
                    tag_id,
                    bone_index,
                    tag.offset.map(f32::to_bits),
                );
            }
        }
        for (&thing_guid, &(collide_type, radius_bits, height_bits, _, _, _)) in
            &effective_thing_collision_profiles
        {
            script_runtime.host_mut().seed_thing_collision_profile(
                thing_guid,
                collide_type,
                radius_bits,
                height_bits,
            );
        }
        for (&actor_guid, profile) in actor_ai_profiles {
            profile.seed(script_runtime.host_mut(), actor_guid);
        }
        for (&player_guid, profile) in &player_profiles {
            seed_player_profile_disciplines(script_runtime.host_mut(), player_guid, profile);
            if let Some(name) = &profile.name {
                script_runtime
                    .host_mut()
                    .seed_player_name(player_guid, name);
            }
        }
        let mut starting_item_seeds = Vec::new();
        for (item, &item_guid) in effective_starting_items.iter().zip(&starting_item_guids) {
            let Ok(actor_guid) = i32::try_from(item.actor_guid) else {
                continue;
            };
            let kind = match item.thing_type {
                Some(5) => crate::RuntimeThingKind::Weapon,
                Some(6) => crate::RuntimeThingKind::Armor,
                _ => crate::RuntimeThingKind::Item,
            };
            let Some(template_handle) = script_runtime.host_mut().seed_starting_inventory_item(
                actor_guid,
                item_guid,
                &item.template_name,
                kind,
                i32::try_from(item.item_flags).unwrap_or(i32::MAX),
                item.slot_code,
                item.equip_slot_mask,
                item.icon_size_code,
                item.weapon_attack_flags,
                item.item_category,
                item.item_subtype,
                item.charges,
            ) else {
                continue;
            };
            script_runtime
                .host_mut()
                .seed_item_value(item_guid, item.item_value);
            script_runtime
                .host_mut()
                .seed_item_sell_mask(item_guid, item.item_sell_mask);
            script_runtime.host_mut().seed_item_requirements(
                item_guid,
                item.requirements,
                item.requirement_count,
            );
            if let Some(use_effect_name) = item.use_effect_name.as_deref() {
                script_runtime
                    .host_mut()
                    .seed_item_use_effect_name_str(item_guid, use_effect_name);
            }
            script_runtime
                .host_mut()
                .seed_item_use_effect_level(item_guid, item.use_effect_level);
            if let Some(read_text_name) = item.read_text_name.as_deref() {
                script_runtime
                    .host_mut()
                    .seed_item_read_text_name_str(item_guid, read_text_name);
            }
            let effects = item
                .effects
                .iter()
                .map(|effect| crate::RuntimeItemTemplateEffectState {
                    name: effect.name.clone(),
                    level: effect.level,
                    value_bits: effect.value_bits,
                    duration_ms: effect.duration_ms,
                })
                .collect::<Vec<_>>();
            script_runtime
                .host_mut()
                .seed_item_template_effects(item_guid, &effects);
            if let Some(cell) = item.grid_cell {
                script_runtime.host_mut().seed_starting_inventory_cell(
                    actor_guid,
                    item_guid,
                    item.slot_code,
                    cell,
                );
            }
            starting_item_seeds.push((
                actor_guid,
                item_guid,
                Some(template_handle),
                kind,
                i32::try_from(item.item_flags).unwrap_or(i32::MAX),
                item.slot_code,
                item.item_category,
                item.item_subtype,
                item.charges,
                effects,
            ));
        }
        // Each actor's unarmed weapon, which its template made before it.
        let mut unarmed_weapons = Vec::new();
        let unarmed = instances
            .iter()
            .filter_map(|instance| {
                Some((
                    instance.thing_guid,
                    instance.template_name.clone()?,
                    thing_guids.unarmed_weapon(instance.thing_index)?,
                ))
            })
            .chain(synthetic_player_plan.and_then(|player| {
                Some((
                    player.actor_guid,
                    player.template_name.clone(),
                    player.unarmed_guid?,
                ))
            }));
        // The overlays, such as trails, the actors' weapons made as the scene began.
        let overlays = instances
            .iter()
            .filter_map(|instance| {
                // A player's trail made with the weapon its profile put on, else the trail of
                // the weapon its template gave it.
                let overlay = thing_guids
                    .made(instance.thing_index)
                    .iter()
                    .filter(|(made, _)| *made == re_scene::templates::MadeFirst::Overlay)
                    .map(|&(_, guid)| guid)
                    .next_back()
                    .or_else(|| thing_guids.overlay(instance.thing_index))?;
                Some((instance.thing_guid, overlay))
            })
            .chain(
                synthetic_player_plan
                    .and_then(|player| Some((player.actor_guid, player.overlay_guid?))),
            );
        for (actor_guid, overlay_guid) in overlays {
            if let (Ok(actor_guid), Ok(overlay_guid)) =
                (i32::try_from(actor_guid), i32::try_from(overlay_guid))
            {
                script_runtime
                    .host_mut()
                    .seed_weapon_overlay(actor_guid, overlay_guid);
            }
        }
        for (actor_guid, template_name, weapon_guid) in unarmed {
            let (Ok(actor_guid), Ok(weapon_guid)) =
                (i32::try_from(actor_guid), i32::try_from(weapon_guid))
            else {
                continue;
            };
            let host = script_runtime.host_mut();
            let Some(weapon) = host.template_unarmed_weapon(&template_name) else {
                continue;
            };
            if let Some(handle) = host.make_unarmed_weapon(actor_guid, weapon_guid, &weapon) {
                unarmed_weapons.push((actor_guid, weapon_guid, handle));
            }
        }
        for (&actor_guid, &mind_flags) in actor_mind_flags {
            script_runtime
                .host_mut()
                .seed_actor_mind_flags(actor_guid, mind_flags);
        }
        for (&actor_guid, health) in &effective_actor_health_bits {
            script_runtime.host_mut().seed_actor_health_profile_bits(
                actor_guid,
                health.health_bits,
                health.max_health_bits,
            );
            script_runtime
                .host_mut()
                .seed_actor_base_soak_bits(actor_guid, health.soak_bits);
            for &(stat, value_bits) in &health.base_stat_bits {
                script_runtime
                    .host_mut()
                    .seed_actor_base_stat_bits(actor_guid, stat, value_bits);
            }
            if let Some(archetype) = health.archetype {
                script_runtime
                    .host_mut()
                    .seed_actor_archetype(actor_guid, archetype);
            }
            if let Some(flags) = health.actor_flags {
                script_runtime
                    .host_mut()
                    .seed_actor_flags(actor_guid, flags, false);
            }
        }
        persistent_rpg_state
            .seed_host_for_present_players(script_runtime.host_mut(), &effective_thing_types);
        let mut plan = crate::build_codex_scene_script_plan_with_actor_names(
            provider,
            &script_runtime,
            &scene_path,
            &conversation_actor_cast_names,
            &template_script_classes,
        )
        .with_context(|| format!("building Codex scene script plan for {scene_path}"))?;
        plan.assign_thing_handles(
            (0..plan.thing_count)
                .map(|index| thing_guids.guid(thing_index_offset.saturating_add(index)))
                .collect(),
        );
        // Every thing starts with its description key: the scene's own key for that thing, or
        // the one in its template.
        for thing_index in 0..plan.thing_count {
            let scene_key = plan
                .thing_description_keys
                .get(thing_index)
                .cloned()
                .flatten();
            let template_key = || {
                let template_name = plan.thing_template_names.get(thing_index)?.as_deref()?;
                item_template_metadata
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(template_name))
                    .and_then(|(_, metadata)| metadata.display_name_key())
                    .map(str::to_owned)
            };
            if let Some(key) = scene_key.or_else(template_key)
                && let Ok(thing_guid) = i32::try_from(plan.thing_handle(thing_index))
            {
                script_runtime
                    .host_mut()
                    .seed_thing_description_id(thing_guid, &key);
            }
        }
        if plan.script_bindings.is_empty() {
            continue;
        }
        let session_index = sessions.len();
        let interactables = build_interactables_from_plan(
            session_index,
            &scene_path,
            thing_index_offset,
            &plan,
            render_interaction_positions,
            render_interaction_bounds,
            render_region_volumes,
        );
        let frame_positions = build_frame_positions_from_plan(&plan);
        let frame_aux_vectors = build_frame_aux_vectors_from_plan(&plan);
        for (thing_handle, positions) in &frame_positions {
            if let Some(first_position) = positions.first() {
                render_positions.insert((session_index, *thing_handle), *first_position);
            }
        }
        seed_render_vectors_for_script_layer(
            session_index,
            thing_index_offset,
            plan.thing_count,
            thing_guids,
            render_interaction_positions,
            &mut render_positions,
        );
        for (thing_handle, orientations) in &frame_aux_vectors {
            if let Some(first_orientation) = orientations.first() {
                render_orientations.insert((session_index, *thing_handle), *first_orientation);
            }
        }
        seed_render_vectors_for_script_layer(
            session_index,
            thing_index_offset,
            plan.thing_count,
            thing_guids,
            &render_orientations_by_thing_index,
            &mut render_orientations,
        );
        scene_places.extend(actor_ai_profiles.keys().filter_map(|&actor_guid| {
            let key = (session_index, u32::try_from(actor_guid).ok()?);
            let position = *render_positions.get(&key)?;
            let angles = render_orientations.get(&key).copied().unwrap_or_default();
            Some((actor_guid, (position, angles)))
        }));
        if let (Some(player_guid), Some((position, orientation))) = (
            synthetic_player_guid.and_then(|guid| u32::try_from(guid).ok()),
            synthetic_player_render_transform,
        ) {
            render_positions
                .entry((session_index, player_guid))
                .or_insert(position);
            render_orientations
                .entry((session_index, player_guid))
                .or_insert(orientation);
        }
        world_state.seed_scene_plan(&plan);
        for (&thing_guid, &game_type) in &effective_thing_types {
            world_state.seed_thing_kind(thing_guid, runtime_kind_for_type(game_type));
        }
        for (&thing_guid, &template_handle) in &authored_template_handles {
            world_state.seed_thing_template_name(thing_guid, Some(template_handle));
            // The first layer tells of them all; scripts may have changed them since.
            let host = script_runtime.host();
            if sessions.is_empty()
                && let Some(item) = host.item_template_state(thing_guid)
            {
                world_state.seed_item_template_state(thing_guid, item);
            }
        }
        if let Some(plan) = synthetic_player_plan {
            seed_created_player_world(&mut world_state, plan);
        }
        for companion in &persistent_rpg_state.saved_companions {
            let player_guid = companion.guid as i32;
            let host = script_runtime.host_mut();
            host.seed_party_member(player_guid, &companion.name);
            world_state
                .apply_command(&crate::RuntimeWorldCommand::PlayerAddToParty { player_guid });
            world_state.apply_command(&crate::RuntimeWorldCommand::ActorSetFlags {
                actor_guid: player_guid,
                old_flags: 0,
                new_flags: THING_AF2_PARTY_ACTIVE,
                changed_flags: THING_AF2_PARTY_ACTIVE,
                flags2: true,
            });
        }
        for (&thing_guid, &flags) in &effective_thing_flags {
            world_state.seed_thing_flags(thing_guid, flags);
        }
        for (&thing_guid, &flags) in thing_render_flags {
            world_state.seed_thing_render_flags(thing_guid, flags);
        }
        for (
            &thing_guid,
            &(collide_type, radius_bits, height_bits, _, container_flags, container_health_bits),
        ) in &effective_thing_collision_profiles
        {
            world_state.seed_thing_collision_profile(
                thing_guid,
                collide_type,
                radius_bits,
                height_bits,
            );
            world_state.seed_container_profile(thing_guid, container_flags, container_health_bits);
        }
        for (&actor_guid, profile) in actor_ai_profiles {
            world_state.seed_actor_ai_mode(actor_guid, Some(profile.initial_mode_raw));
        }
        for (
            actor_guid,
            item_guid,
            template_name,
            kind,
            item_flags,
            slot_code,
            item_category,
            item_subtype,
            charges,
            effects,
        ) in &starting_item_seeds
        {
            world_state.seed_starting_inventory_item(
                *actor_guid,
                *item_guid,
                *template_name,
                *kind,
                *item_flags,
                *slot_code,
                *item_category,
                *item_subtype,
                *charges,
                effects,
            );
        }
        for &(actor_guid, weapon_guid, handle) in &unarmed_weapons {
            world_state.seed_unarmed_weapon(actor_guid, weapon_guid, Some(handle));
        }
        for (&actor_guid, &mind_flags) in actor_mind_flags {
            world_state.seed_actor_mind_flags(actor_guid, mind_flags);
        }
        for (&actor_guid, health) in &effective_actor_health_bits {
            world_state.seed_actor_health_profile_bits(
                actor_guid,
                health.health_bits,
                health.max_health_bits,
            );
            world_state.seed_actor_base_soak_bits(actor_guid, health.soak_bits);
            for &(stat, value_bits) in &health.base_stat_bits {
                world_state.seed_actor_base_stat_bits(actor_guid, stat, value_bits);
            }
            if let Some(flags) = health.actor_flags {
                world_state.seed_actor_start_flags(actor_guid, flags);
            }
            if let Some(experience) = health.experience {
                world_state.seed_actor_experience(actor_guid, experience);
            }
        }
        for (&player_guid, profile) in &player_profiles {
            seed_player_profile_progress(&mut world_state, player_guid, profile);
        }
        persistent_rpg_state
            .seed_world_for_present_players(&mut world_state, &effective_thing_types);
        // The leader is made before the scene, then the layer's things in turn.
        let leader = synthetic_player_guid
            .into_iter()
            .chain(
                persistent_rpg_state
                    .saved_companions
                    .iter()
                    .map(|companion| companion.guid as i32),
            )
            .filter(|_| sessions.is_empty());
        let things = (0..plan.thing_count).map(|index| plan.thing_handle(index) as i32);
        crate::sim::runtime::give_effects_before_scripts(
            script_runtime.host_mut(),
            &sessions,
            &mut world_state,
            persistent_rpg_state,
            leader.chain(things.filter(|guid| {
                matches!(
                    effective_thing_types.get(guid),
                    Some(&(THING_TYPE_ACTOR | THING_TYPE_PLAYER))
                )
            })),
        );
        let scene_runtime = crate::CodexSceneRuntime::instantiate(plan, &mut script_runtime);
        let mut session = ScriptSession {
            scene_path: scene_path.clone(),
            thing_index_offset,
            thing_guids: thing_guids.clone(),
            player_visual_guid: synthetic_player_guid.and_then(|guid| u32::try_from(guid).ok()),
            alternate_starts,
            session: crate::CodexSceneSession {
                script_runtime,
                scene_runtime,
            },
            frame_positions,
            frame_aux_vectors,
            capturable_regions: capturable_regions_for_session(
                session_index,
                &scene_path,
                &interactables,
                render_region_volumes,
                thing_guids,
            ),
            interactables,
            applied_world_command_count: 0,
            applied_conversation_event_count: 0,
            applied_conversation_feedback_count: 0,
            applied_buy_sell_event_count: 0,
            applied_text_event_count: 0,
            applied_console_print_event_count: 0,
            last_timer_tick: re_core::clock::now(),
        };
        // Exits an earlier layer changed while starting count for this layer's scripts too.
        for (location, exit_num, closed) in &startup_exit_changes {
            session
                .session
                .script_runtime
                .host_mut()
                .apply_shared_exit_state(location, *exit_num, *closed);
        }
        for (actor_guid, start) in &startup_actors {
            let host = session.session.script_runtime.host_mut();
            host.seed_actor_start(*actor_guid, start);
        }
        for (&actor_guid, ai) in &made_ai {
            ai.seed(session.session.script_runtime.host_mut(), actor_guid);
        }
        for (&actor_guid, &teams) in &startup_teams {
            let host = session.session.script_runtime.host_mut();
            host.seed_actor_teams(actor_guid, teams);
        }
        // So are the kinds an earlier layer gave its actors.
        for &(actor_guid, kind) in &startup_actor_kinds {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_actor_archetype(actor_guid, kind);
        }
        created_invocations += session.session.create_scene_things().len();
        // What is carried into the scene runs its scripts as what lies in it does.
        if session_index == 0 {
            for (item, &item_guid) in effective_starting_items.iter().zip(&starting_item_guids) {
                if let Some(class_name) =
                    template_script_classes.get(&item.template_name.to_ascii_lowercase())
                {
                    session
                        .session
                        .instantiate_template_thing_script(class_name, item_guid as u32);
                }
            }
        }
        let mut startup_command_cursor = 0usize;
        for _ in 0..8 {
            let commands = session
                .session
                .script_runtime
                .host()
                .world_commands()
                .to_vec();
            let start = startup_command_cursor.min(commands.len());
            startup_command_cursor = commands.len();
            if start == commands.len() {
                break;
            }
            let mut generated_invocations = 0usize;
            for command in &commands[start..] {
                match *command {
                    crate::RuntimeWorldCommand::ThingSpawn { spawned_guid, .. } => {
                        let class_name = session
                            .session
                            .script_runtime
                            .host()
                            .thing_template_script_class_name(spawned_guid);
                        if let (Some(class_name), Ok(thing_handle)) =
                            (class_name, u32::try_from(spawned_guid))
                        {
                            let _ = session
                                .session
                                .instantiate_template_thing_script(&class_name, thing_handle);
                            let invocations = session.session.created(thing_handle).len();
                            created_invocations += invocations;
                            generated_invocations += invocations;
                        }
                    }
                    crate::RuntimeWorldCommand::ThingRemove { thing_guid } => {
                        if let Ok(thing_handle) = u32::try_from(thing_guid) {
                            let invocations = session.session.destroyed(thing_handle, 0).len();
                            session
                                .session
                                .deactivate_template_thing_scripts(thing_handle);
                            generated_invocations += invocations;
                        }
                    }
                    // Scripts that already began the scene hear about exits the scene's
                    // own start opens or closes, as they do later in play.
                    crate::RuntimeWorldCommand::SequenceOpenExit { location, exit_num }
                    | crate::RuntimeWorldCommand::SequenceCloseExit { location, exit_num } => {
                        let closed = matches!(
                            command,
                            crate::RuntimeWorldCommand::SequenceCloseExit { .. }
                        );
                        if let Some(location_name) = location
                            .and_then(|handle| {
                                session.session.script_runtime.host().string_value(handle)
                            })
                            .map(str::to_owned)
                        {
                            // Layers that already began hear about it as well.
                            for earlier in &mut sessions {
                                earlier
                                    .session
                                    .script_runtime
                                    .host_mut()
                                    .apply_shared_exit_state(&location_name, exit_num, closed);
                                exit_state_invocations +=
                                    earlier.session.exit_state_changed().len();
                            }
                            startup_exit_changes.push((location_name, exit_num, closed));
                        }
                        let invocations = session.session.exit_state_changed().len();
                        exit_state_invocations += invocations;
                        generated_invocations += invocations;
                    }
                    _ => {}
                }
            }
            let constructor_or_callback_commands_pending =
                session.session.script_runtime.host().world_commands().len()
                    > startup_command_cursor;
            if generated_invocations == 0 && !constructor_or_callback_commands_pending {
                break;
            }
        }
        let commands = session
            .session
            .script_runtime
            .host()
            .world_commands()
            .to_vec();
        let mut effective_commands = Vec::with_capacity(commands.len().saturating_add(2));
        for command in &commands {
            effective_commands.push(command.clone());
            effective_commands.extend(party_teleport_transform_commands(
                &session.alternate_starts,
                command,
            ));
        }
        for (actor_guid, start) in session
            .session
            .script_runtime
            .host()
            .actors_made_by(&effective_commands)
        {
            world_state.seed_actor_start(actor_guid, &start);
            for earlier in &mut sessions {
                earlier
                    .session
                    .script_runtime
                    .host_mut()
                    .seed_actor_start(actor_guid, &start);
            }
            startup_actors.push((actor_guid, start));
            let host = session.session.script_runtime.host();
            if let Some(ai) = host.made_actor_ai(actor_guid) {
                world_state.seed_actor_ai_mode(actor_guid, Some(ai.initial_mode_raw));
                world_state.seed_actor_mind_flags(actor_guid, ai.mind_flags as i32);
                for earlier in &mut sessions {
                    ai.seed(earlier.session.script_runtime.host_mut(), actor_guid);
                }
                made_ai.insert(actor_guid, ai);
            }
        }
        // The teams this layer's start gives hold in the layers that began before it, as do the
        // kinds it gives.
        for command in &effective_commands {
            if let crate::RuntimeWorldCommand::ActorSetTeam { actor_guid, teams } = *command {
                for earlier in &mut sessions {
                    let host = earlier.session.script_runtime.host_mut();
                    host.seed_actor_teams(actor_guid, teams);
                }
                startup_teams.insert(actor_guid, teams);
            }
        }
        for command in &effective_commands {
            if let crate::RuntimeWorldCommand::ActorSetType {
                actor_guid,
                new_type,
                ..
            } = *command
                && let Ok(kind) = u8::try_from(new_type)
            {
                for earlier in &mut sessions {
                    earlier
                        .session
                        .script_runtime
                        .host_mut()
                        .seed_actor_archetype(actor_guid, kind);
                }
                startup_actor_kinds.push((actor_guid, kind));
            }
        }
        apply_session_world_command_side_effects(
            session_index,
            &mut session,
            &render_positions,
            &render_orientations,
            &effective_commands,
        );
        initial_render_updates.extend(effective_commands.iter().filter_map(|command| {
            initial_render_update_for_world_command(
                session_index,
                &session,
                &mut render_positions,
                &mut render_orientations,
                command,
            )
        }));
        let host = session.session.script_runtime.host();
        initial_events.extend(
            effective_commands
                .iter()
                .filter_map(|command| camera_sequence_event(session_index, host, command)),
        );
        if !effective_commands.is_empty() {
            world_state.apply_commands(&effective_commands);
            let host = session.session.script_runtime.host_mut();
            for command in &effective_commands {
                let &crate::RuntimeWorldCommand::ThingSpawn { spawned_guid, .. } = command else {
                    continue;
                };
                if let Some(item) = host.item_template_state(spawned_guid) {
                    world_state.seed_item_template_state(spawned_guid, item);
                }
                let given = world_state.thing(spawned_guid);
                if given.is_none_or(|thing| thing.expire_time_ms == 0)
                    && let Some(lifetime_ms) = host.thing_template_lifetime_ms(spawned_guid)
                {
                    let until = persistent_rpg_state.game_time_ms.wrapping_add(lifetime_ms) as i32;
                    world_state.seed_thing_expire_time(spawned_guid, until);
                    host.seed_thing_expire_time(spawned_guid, until);
                }
            }
            session.applied_world_command_count = commands.len();
        }
        let host = session.session.script_runtime.host();
        session.applied_conversation_event_count = host.conversation_events().len();
        session.applied_conversation_feedback_count = host.conversation_events().len();
        session.applied_buy_sell_event_count = host.buy_sell_events().len();
        session.applied_text_event_count = host.text_events().len();
        session.applied_console_print_event_count = host.console_print_events().len();
        sessions.push(session);
    }

    if sessions.is_empty() {
        return Ok(None);
    }
    let region_trigger_dirty_things = world_state
        .things
        .iter()
        .filter_map(|(&thing_guid, thing)| thing.position_bits.is_some().then_some(thing_guid))
        .collect();
    let mut actor_ai_profiles = actor_ai_profiles.clone();
    actor_ai_profiles.extend(made_ai);
    for (actor_guid, teams) in startup_teams {
        if let Some(profile) = actor_ai_profiles.get_mut(&actor_guid) {
            profile.team = Some(teams.now.into());
        }
    }
    let mut runtime = GameRuntime {
        sessions,
        world_state,
        read_text_catalog,
        conversation_catalog,
        conversation_voice_duration_ms,
        conversation_voice_subtitles,
        conversation_actor_cast_names,
        live_conversations: Vec::new(),
        conversation_weapon_redraws: Vec::new(),
        world_move_stop_pending: false,
        started_at: re_core::clock::now(),
        time_before_scene_ms: persistent_rpg_state.game_time_ms,
        console_switches: Default::default(),
        dynamic_things: Default::default(),
        unresolved_scripts: Default::default(),
        saved_spawns: Default::default(),
        initial_render_updates,
        saved_poses: Vec::new(),
        held_poses: BTreeMap::new(),
        first_places: BTreeMap::new(),
        scene_places,
        homeward: BTreeSet::new(),
        errands: BTreeMap::new(),
        carried_looks: persistent_rpg_state.carried_looks(),
        initial_events,
        render_positions,
        render_orientations,
        pending_move_near: BTreeMap::new(),
        scene_treasure_classes: BTreeMap::new(),
        actor_weapon_templates: effective_actor_weapon_templates,
        actor_shape_shift_weapon_templates: BTreeMap::new(),
        thrown_weapon_items: BTreeMap::new(),
        actor_render_bounds: actor_render_bounds.clone(),
        thing_render_bounds: thing_render_bounds.clone(),
        thing_proximity_radius_bits: thing_collision_profiles
            .iter()
            .map(|(&guid, &(_, _, _, proximity_radius_bits, _, _))| (guid, proximity_radius_bits))
            .collect(),
        thing_game_types: effective_thing_types,
        player_clan_definitions,
        discipline_group_order,
        discipline_group_definitions,
        item_rollover_refresh_generation: BTreeMap::new(),
        actor_ai_profiles,
        actor_staked_at: BTreeMap::new(),
        actor_action_recovery_deadlines: BTreeMap::new(),
        actor_effect_action_disabled: BTreeSet::new(),
        feed_bites: BTreeMap::new(),
        feed_chasers: BTreeSet::new(),
        feed_chase_locomotion: BTreeSet::new(),
        humanity_losses: Vec::new(),
        actor_moments: Vec::new(),
        unsettled_hurts: Vec::new(),
        actor_healings: Vec::new(),
        watched_stats: BTreeMap::new(),
        actor_awakened: BTreeSet::new(),
        arrivals_settled: false,
        interest_points: interest_points.to_vec(),
        weapon_combat_stats: weapon_combat_stats.clone(),
        weapon_attack_ammo_current: BTreeMap::new(),
        weapon_active_attack_modes: BTreeMap::new(),
        pivot_animations: BTreeMap::new(),
        frame_animations: BTreeMap::new(),
        paths: BTreeMap::new(),
        actor_move_animations: BTreeMap::new(),
        actor_nav_paths: BTreeMap::new(),
        actor_walk_hindrances: BTreeMap::new(),
        actor_walk_facings: BTreeMap::new(),
        actor_next_search_at: BTreeMap::new(),
        actor_next_frenzied_at: BTreeMap::new(),
        actor_next_mesmerized_at: BTreeMap::new(),
        actor_mesmerized_destinations: BTreeMap::new(),
        mesmerized_locomotion: BTreeSet::new(),
        actor_dazed_destinations: BTreeMap::new(),
        actor_next_dazed_at: BTreeMap::new(),
        actor_next_majesty_at: BTreeMap::new(),
        actor_majesty_effects: BTreeMap::new(),
        actor_possessing_effects: BTreeMap::new(),
        actor_pet_effects: BTreeMap::new(),
        actor_pet_master_guids: BTreeMap::new(),
        actor_pet_master_slots: BTreeMap::new(),
        actor_pet_linked_flags: BTreeSet::new(),
        actor_pet_destinations: BTreeMap::new(),
        actor_next_pet_at: BTreeMap::new(),
        actor_party_follow_destinations: BTreeMap::new(),
        actor_next_party_follow_at: BTreeMap::new(),
        actor_party_avoid_guid: BTreeMap::new(),
        actor_party_skip_follow_once: BTreeSet::new(),
        actor_next_ai_support_at: BTreeMap::new(),
        actor_next_item_blood_at: BTreeMap::new(),
        companion_orders: CompanionOrders::default(),
        companion_next_thought_at: BTreeMap::new(),
        companions_out_of_ammo: BTreeMap::new(),
        shot_side_steps: BTreeMap::new(),
        actor_next_discipline_at: BTreeMap::new(),
        heard_attackers: Vec::new(),
        actor_wanted_until: BTreeMap::new(),
        actor_enemy_move_destinations: BTreeMap::new(),
        actor_next_enemy_move_at: BTreeMap::new(),
        actor_guard_return_mode: BTreeMap::new(),
        actor_guard_until: BTreeMap::new(),
        actor_next_guard_update_at: BTreeMap::new(),
        actor_guard_move_destinations: BTreeMap::new(),
        actor_next_guard_move_at: BTreeMap::new(),
        actor_guard_move_running: BTreeSet::new(),
        actor_afraid_previous_mode: BTreeMap::new(),
        actor_afraid_destinations: BTreeMap::new(),
        actor_next_afraid_at: BTreeMap::new(),
        actor_next_afraid_alert_at: BTreeMap::new(),
        actor_next_afraid_foley_at: BTreeMap::new(),
        actor_next_possessing_at: BTreeMap::new(),
        actor_pedwander_destinations: BTreeMap::new(),
        actor_next_pedwander_at: BTreeMap::new(),
        actor_pedfly_destinations: BTreeMap::new(),
        actor_next_pedfly_at: BTreeMap::new(),
        body_fade_times: BTreeMap::new(),
        fading_things: Vec::new(),
        actor_attack_approach_running: BTreeMap::new(),
        npc_chase_locomotion: BTreeSet::new(),
        party_chase_locomotion: BTreeSet::new(),
        party_follow_locomotion: BTreeSet::new(),
        pet_locomotion: BTreeSet::new(),
        afraid_locomotion: BTreeSet::new(),
        dazed_locomotion: BTreeSet::new(),
        pedwander_locomotion: BTreeSet::new(),
        pedfly_locomotion: BTreeSet::new(),
        send_to_pos_locomotion: BTreeSet::new(),
        game_random: template_runtime.host().random_stream(),
        actor_hurts: Vec::new(),
        actor_effect_runtimes: BTreeMap::new(),
        actor_effect_script_instances: BTreeMap::new(),
        discipline_script_instances: BTreeMap::new(),
        region_triggers_inside: BTreeMap::new(),
        region_trigger_sectors: BTreeMap::new(),
        region_trigger_dirty_things,
        game_touch_frame_token: 0,
    };
    if let Some(session) = runtime.sessions.first_mut() {
        for (&endpoint_guid, endpoint) in &sequence_exit_state.teleporter_endpoints {
            let Some(template_name) = endpoint.template_name.as_deref() else {
                continue;
            };
            let Some(metadata) = item_template_metadata
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(template_name))
                .map(|(_, metadata)| metadata)
            else {
                continue;
            };
            let Some(class_name) = metadata.script_class() else {
                continue;
            };
            let Some(thing_handle) = u32::try_from(endpoint_guid).ok() else {
                continue;
            };
            let _ = session
                .session
                .instantiate_template_thing_script(class_name, thing_handle);
        }
    }
    // The chronicle's own script hears of the scene after everything in it.
    if let Some(class_name) = sequence_context.and_then(|c| c.chronicle.script.as_deref())
        && let Some(last) = runtime.sessions.last_mut()
    {
        last.session.instantiate_thing_script(class_name, 0, true);
    }
    runtime.share_effects_given_at_start();
    for (&item_guid, state) in &persistent_rpg_state.item_states {
        runtime.restore_item_state(item_guid, state);
    }
    runtime.restore_held_items(&persistent_rpg_state.held_items);
    for (&player_guid, progress) in &persistent_rpg_state.players {
        if runtime.world_state.players.contains_key(&player_guid) {
            // Their disciplines they have had since before the scene's scripts began.
            if let Some(traits) = &progress.traits {
                runtime.carry_actor_traits(player_guid, traits);
            }
            if let Some(name) = &progress.name {
                runtime.seed_player_name(player_guid, name);
            }
            runtime.resume_effects(player_guid, &progress.effects);
            for (&item_guid, given) in &progress.item_effects {
                runtime.restore_item_effect_links(player_guid, item_guid, given);
            }
        }
    }
    tracing::info!(
        "scene_scripts sessions={} interactables={} created_invocations={} exit_state_invocations={} path_end_invocations={} applied_commands={}",
        runtime.sessions.len(),
        runtime.interactables().count(),
        created_invocations,
        exit_state_invocations,
        path_end_invocations,
        runtime.world_state.applied_command_count
    );
    Ok(Some(runtime))
}

pub(crate) fn configure_codex_sequence_host(
    host: &mut crate::RuntimeCodexHost,
    sequence_context: Option<&ScriptSequenceContext>,
    sequence_exit_state: &SequenceExitState,
) {
    if let Some(sequence_context) = sequence_context {
        host.set_sequence_current_location(sequence_context.current_location_index);
        for (location_num, location_name) in &sequence_context.location_names {
            host.set_sequence_location_name(*location_num, location_name);
        }
        for (location, flags) in &sequence_context.location_flags {
            sequence_exit_state.location_flags.learn(location, *flags);
        }
        for exit in &sequence_context.exit_defaults {
            host.seed_sequence_exit_default(&exit.location, exit.exit_num, exit.closed);
        }
        let memory = &sequence_exit_state.chronicle;
        memory.learn(&sequence_context.chronicle);
    }
    sequence_exit_state.seed_codex_host(host);
    host.share_chronicle_flags(&sequence_exit_state.chronicle_flags);
    host.share_location_flags(&sequence_exit_state.location_flags);
    host.share_chronicle(&sequence_exit_state.chronicle);
}

pub(crate) fn build_interactables_from_plan(
    session_index: usize,
    scene_path: &str,
    thing_index_offset: usize,
    plan: &crate::CodexSceneScriptPlan,
    render_interaction_positions: &BTreeMap<usize, [f32; 3]>,
    render_interaction_bounds: &BTreeMap<usize, TriggerBounds>,
    render_region_volumes: &BTreeMap<usize, RegionVolume>,
) -> Vec<Interactable> {
    let mut by_thing = BTreeMap::<u32, Interactable>::new();
    for binding in &plan.script_bindings {
        let callbacks = binding
            .callbacks
            .iter()
            .filter(|callback| {
                callback.name == "clicked"
                    || callback.name == "entered"
                    || callback.name == "exited"
                    || callback.name == "touched"
            })
            .map(|callback| callback.name.clone())
            .collect::<BTreeSet<_>>();
        if callbacks.is_empty() {
            continue;
        }
        let thing_index = binding.thing_index.saturating_add(thing_index_offset);
        let Some(position) = plan
            .thing_frame_positions
            .get(binding.thing_index)
            .and_then(|frames| frames.first())
            .map(frame_position_from_bits)
            .or_else(|| render_interaction_positions.get(&thing_index).copied())
            .or_else(|| {
                render_interaction_bounds
                    .get(&thing_index)
                    .map(|bounds| bounds.center())
            })
        else {
            continue;
        };
        let trigger_bounds = render_interaction_bounds.get(&thing_index).copied();
        let region_volume = render_region_volumes.get(&thing_index).cloned();
        let entry = by_thing
            .entry(binding.thing_handle)
            .or_insert_with(|| Interactable {
                session_index,
                scene_path: scene_path.to_owned(),
                thing_handle: binding.thing_handle,
                thing_index,
                class_names: Vec::new(),
                callbacks: BTreeSet::new(),
                position,
                trigger_bounds,
                region_volume,
            });
        if !entry
            .class_names
            .iter()
            .any(|name| name == &binding.class_name)
        {
            entry.class_names.push(binding.class_name.clone());
        }
        entry.callbacks.extend(callbacks);
    }
    let mut interactables = by_thing.into_values().collect::<Vec<_>>();
    // Scene loading appends region things to each sector's fixed region array
    // in authored scene-thing order. The BTreeMap above is only used to merge
    // multiple script bindings for one thing; restore authored order afterwards
    // instead of leaking thing-handle sort order into region callback dispatch.
    interactables.sort_by_key(|interactable| interactable.thing_index);
    interactables
}

/// Every trigger region of the scene that `interactables` (the layer's own scripted things) does
/// not already cover, so that scripts which capture a region hear it being crossed.
pub(crate) fn capturable_regions_for_session(
    session_index: usize,
    scene_path: &str,
    interactables: &[Interactable],
    render_region_volumes: &BTreeMap<usize, RegionVolume>,
    thing_guids: &re_scene::templates::ThingGuids,
) -> Vec<Interactable> {
    render_region_volumes
        .iter()
        .filter(|(thing_index, _)| {
            !interactables
                .iter()
                .any(|interactable| interactable.thing_index == **thing_index)
        })
        .filter_map(|(&thing_index, volume)| {
            let thing_handle = thing_guids.guid(thing_index);
            Some(Interactable {
                session_index,
                scene_path: scene_path.to_owned(),
                thing_handle,
                thing_index,
                class_names: Vec::new(),
                callbacks: BTreeSet::new(),
                position: volume.origin,
                trigger_bounds: None,
                region_volume: Some(volume.clone()),
            })
        })
        .collect()
}

pub(crate) fn render_thing_index_for_session(
    session: &ScriptSession,
    thing_handle: u32,
) -> Option<usize> {
    if !session.frame_positions.contains_key(&thing_handle) {
        return None;
    }
    session.thing_guids.index(thing_handle)
}

pub(crate) fn hidden_render_update_for_world_command(
    session: &ScriptSession,
    command: &crate::RuntimeWorldCommand,
) -> Option<ScriptRenderUpdate> {
    match *command {
        crate::RuntimeWorldCommand::ThingSetRenderFlags {
            thing_guid,
            new_flags,
            ..
        }
        | crate::RuntimeWorldCommand::ThingClearRenderFlags {
            thing_guid,
            new_flags,
            ..
        } => thing_hidden_render_update_for_session(
            session,
            thing_guid,
            new_flags & THING_RENDERFLAG_DONTRENDER != 0,
        ),
        crate::RuntimeWorldCommand::ThingRemove { thing_guid } => {
            thing_hidden_render_update_for_session(session, thing_guid, true)
        }
        crate::RuntimeWorldCommand::ThingSpawn { spawned_guid, .. } => {
            thing_hidden_render_update_for_session(session, spawned_guid, false)
        }
        _ => None,
    }
}

pub(crate) fn initial_render_update_for_world_command(
    session_index: usize,
    session: &ScriptSession,
    render_positions: &mut BTreeMap<(usize, u32), [f32; 3]>,
    render_orientations: &mut BTreeMap<(usize, u32), [f32; 3]>,
    command: &crate::RuntimeWorldCommand,
) -> Option<ScriptRenderUpdate> {
    if let Some(update) = hidden_render_update_for_world_command(session, command) {
        return Some(update);
    }
    if let Some(update) = initial_static_render_update_for_world_command(session_index, command) {
        return Some(update);
    }
    // A fade the scene opens with runs from the start of its clock.
    if let Some(command) = camera_screen_effect_command(command) {
        return Some(ScriptRenderUpdate::CameraScreenEffect {
            start_time_ms: 0,
            command,
        });
    }
    match *command {
        crate::RuntimeWorldCommand::ThingSetPosition {
            thing_guid,
            position_bits: Some(position_bits),
            ..
        } => {
            let thing_handle = u32::try_from(thing_guid).ok()?;
            set_position_render_update_for_session(
                session_index,
                session,
                render_positions,
                thing_handle,
                frame_position_from_bits(&position_bits),
            )
        }
        crate::RuntimeWorldCommand::ThingSetOrientation {
            thing_guid,
            orientation_bits: Some(orientation_bits),
            ..
        } => {
            let thing_handle = u32::try_from(thing_guid).ok()?;
            set_orientation_render_update_for_session(
                session_index,
                session,
                render_positions,
                render_orientations,
                thing_handle,
                frame_position_from_bits(&orientation_bits),
            )
        }
        crate::RuntimeWorldCommand::ThingLookAtThing {
            thing_guid,
            target_guid,
        } => {
            let thing_handle = u32::try_from(thing_guid).ok()?;
            let target_handle = u32::try_from(target_guid).ok()?;
            let target_position = render_position_for_session_thing(
                session_index,
                session,
                render_positions,
                target_handle,
            )?;
            look_at_position_render_update_for_session(
                session_index,
                session,
                render_positions,
                render_orientations,
                thing_handle,
                target_position,
            )
        }
        crate::RuntimeWorldCommand::ThingLookAtPos {
            thing_guid,
            position_bits: Some(position_bits),
            ..
        } => {
            let thing_handle = u32::try_from(thing_guid).ok()?;
            look_at_position_render_update_for_session(
                session_index,
                session,
                render_positions,
                render_orientations,
                thing_handle,
                frame_position_from_bits(&position_bits),
            )
        }
        _ => None,
    }
}

pub(crate) fn party_teleport_transform_commands(
    alternate_starts: &[re_scene::RenderSceneCameraStartPlan],
    command: &crate::RuntimeWorldCommand,
) -> Vec<crate::RuntimeWorldCommand> {
    let crate::RuntimeWorldCommand::TeleportPartyToConversation {
        actor_guid,
        entrance_num,
    } = *command
    else {
        return Vec::new();
    };
    let Some(start) = conversation_start_for_party_order(alternate_starts, entrance_num, 1) else {
        return Vec::new();
    };
    let position_bits = start.position.map(f32::to_bits);
    let orientation = [
        0.0,
        0.0,
        player_visual_yaw_degrees_from_forward(start.forward),
    ];
    vec![
        crate::RuntimeWorldCommand::ThingSetPosition {
            thing_guid: actor_guid,
            position_array: None,
            position_bits: Some(position_bits),
        },
        crate::RuntimeWorldCommand::ThingSetOrientation {
            thing_guid: actor_guid,
            orientation_array: None,
            orientation_bits: Some(orientation.map(f32::to_bits)),
        },
    ]
}

pub(crate) fn conversation_start_for_party_order(
    starts: &[re_scene::RenderSceneCameraStartPlan],
    entrance_num: i32,
    party_order: u32,
) -> Option<re_scene::RenderSceneCameraStartPlan> {
    let entrance_num = u32::try_from(entrance_num).ok()?;
    if let Some(start) = starts
        .iter()
        .find(|start| start.entrance_num == entrance_num && start.order == party_order)
    {
        return Some(*start);
    }
    let fallback_index = usize::try_from(party_order.saturating_sub(1)).ok()?;
    starts
        .iter()
        .filter(|start| start.entrance_num == entrance_num && start.order == 0)
        .nth(fallback_index)
        .copied()
}

pub(crate) fn initial_static_render_update_for_world_command(
    session_index: usize,
    command: &crate::RuntimeWorldCommand,
) -> Option<ScriptRenderUpdate> {
    match *command {
        crate::RuntimeWorldCommand::ThingSetModel {
            thing_guid,
            model_name,
        } => Some(ScriptRenderUpdate::ModelSet {
            source_session_index: session_index,
            thing_guid,
            model_name,
            loaded: false,
        }),
        crate::RuntimeWorldCommand::ThingPlayMotionSetMode {
            thing_guid,
            motion_set_mode,
            motion,
            speed_bits,
        } => Some(ScriptRenderUpdate::ModelMotionSetMode {
            thing_guid,
            motion_set_mode,
            motion,
            speed_bits,
        }),
        crate::RuntimeWorldCommand::ActorEnableWeapon { actor_guid, .. } => {
            Some(ScriptRenderUpdate::ActorWeaponVisibilitySet { actor_guid })
        }
        // Things spawned while the scene starts (such as a bed sheet laid over the player)
        // must reach the renderer like ones spawned later.
        crate::RuntimeWorldCommand::ThingSpawn {
            owner_guid,
            spawned_guid,
            template_name,
            ..
        } => Some(ScriptRenderUpdate::ParticleThingSpawned {
            source_session_index: session_index,
            thing_guid: spawned_guid,
            owner_guid,
            template_name,
        }),
        // So must attachments made then, such as a torch's flame put in its bearer's hand.
        crate::RuntimeWorldCommand::ThingAttach {
            thing_guid: parent_guid,
            attach_guid: child_guid,
            attach_bone,
            offset_bits,
            flags,
            ..
        } => Some(ScriptRenderUpdate::ParticleAttached {
            child_guid,
            parent_guid,
            attach_bone,
            offset_bits,
            flags,
        }),
        crate::RuntimeWorldCommand::ThingDetach {
            thing_guid: parent_guid,
            detach_guid: child_guid,
            ..
        } => Some(ScriptRenderUpdate::ParticleDetached {
            child_guid,
            parent_guid,
        }),
        _ => None,
    }
}

pub(crate) fn apply_session_world_command_side_effects(
    session_index: usize,
    session: &mut ScriptSession,
    render_positions: &BTreeMap<(usize, u32), [f32; 3]>,
    render_orientations: &BTreeMap<(usize, u32), [f32; 3]>,
    commands: &[crate::RuntimeWorldCommand],
) {
    for command in commands {
        match *command {
            crate::RuntimeWorldCommand::ThingAllocateFrames {
                thing_guid,
                new_frame_count,
                ..
            } => {
                let Ok(thing_handle) = u32::try_from(thing_guid) else {
                    continue;
                };
                let Ok(frame_count) = usize::try_from(new_frame_count) else {
                    continue;
                };
                let key = (session_index, thing_handle);
                let position_seed = render_positions
                    .get(&key)
                    .copied()
                    .or_else(|| {
                        session
                            .frame_positions
                            .get(&thing_handle)
                            .and_then(|positions| positions.first().copied())
                    })
                    .unwrap_or([0.0; 3]);
                let orientation_seed = render_orientations
                    .get(&key)
                    .copied()
                    .or_else(|| {
                        session
                            .frame_aux_vectors
                            .get(&thing_handle)
                            .and_then(|orientations| orientations.first().copied())
                    })
                    .unwrap_or([0.0; 3]);
                session
                    .frame_positions
                    .entry(thing_handle)
                    .or_default()
                    .resize(frame_count, position_seed);
                session
                    .frame_aux_vectors
                    .entry(thing_handle)
                    .or_default()
                    .resize(frame_count, orientation_seed);
            }
            crate::RuntimeWorldCommand::ThingClearFrames { thing_guid, .. } => {
                let Ok(thing_handle) = u32::try_from(thing_guid) else {
                    continue;
                };
                session.frame_positions.remove(&thing_handle);
                session.frame_aux_vectors.remove(&thing_handle);
            }
            crate::RuntimeWorldCommand::ThingSetFramePosition {
                thing_guid,
                frame_num,
                position_bits: Some(position_bits),
                ..
            } => {
                let Ok(thing_handle) = u32::try_from(thing_guid) else {
                    continue;
                };
                let Ok(frame_index) = usize::try_from(frame_num) else {
                    continue;
                };
                let positions = session.frame_positions.entry(thing_handle).or_default();
                if positions.len() <= frame_index {
                    positions.resize(frame_index + 1, [0.0; 3]);
                }
                positions[frame_index] = frame_position_from_bits(&position_bits);
            }
            crate::RuntimeWorldCommand::ThingSetFrameOrientation {
                thing_guid,
                frame_num,
                orientation_bits: Some(orientation_bits),
                ..
            } => {
                let Ok(thing_handle) = u32::try_from(thing_guid) else {
                    continue;
                };
                let Ok(frame_index) = usize::try_from(frame_num) else {
                    continue;
                };
                let orientations = session.frame_aux_vectors.entry(thing_handle).or_default();
                if orientations.len() <= frame_index {
                    orientations.resize(frame_index + 1, [0.0; 3]);
                }
                orientations[frame_index] = frame_position_from_bits(&orientation_bits);
            }
            _ => {}
        }
    }
}

pub(crate) fn render_position_for_session_thing(
    session_index: usize,
    session: &ScriptSession,
    render_positions: &BTreeMap<(usize, u32), [f32; 3]>,
    thing_handle: u32,
) -> Option<[f32; 3]> {
    render_positions
        .get(&(session_index, thing_handle))
        .copied()
        .or_else(|| {
            session
                .frame_positions
                .get(&thing_handle)
                .and_then(|positions| positions.first().copied())
        })
}

pub(crate) fn look_at_position_render_update_for_session(
    session_index: usize,
    session: &ScriptSession,
    render_positions: &BTreeMap<(usize, u32), [f32; 3]>,
    render_orientations: &mut BTreeMap<(usize, u32), [f32; 3]>,
    thing_handle: u32,
    target_position: [f32; 3],
) -> Option<ScriptRenderUpdate> {
    let source_position =
        render_position_for_session_thing(session_index, session, render_positions, thing_handle)?;
    let orientation = look_at_orientation_from_positions(source_position, target_position)?;
    set_orientation_render_update_for_session(
        session_index,
        session,
        render_positions,
        render_orientations,
        thing_handle,
        orientation,
    )
}

pub(crate) fn set_position_render_update_for_session(
    session_index: usize,
    session: &ScriptSession,
    render_positions: &mut BTreeMap<(usize, u32), [f32; 3]>,
    thing_handle: u32,
    to: [f32; 3],
) -> Option<ScriptRenderUpdate> {
    let key = (session_index, thing_handle);
    let from = render_positions.get(&key).copied().or_else(|| {
        session
            .frame_positions
            .get(&thing_handle)
            .and_then(|positions| positions.first().copied())
    })?;
    render_positions.insert(key, to);
    if interaction_distance(from, to) <= 0.001 {
        return None;
    }
    if session.player_visual_guid == Some(thing_handle) {
        return Some(ScriptRenderUpdate::DynamicModelSetPosition {
            thing_guid: i32::try_from(thing_handle).ok()?,
            to,
        });
    }
    let thing_index = render_thing_index_for_session(session, thing_handle)?;
    Some(ScriptRenderUpdate::Translate {
        thing_index,
        thing_handle,
        from,
        to,
    })
}

pub(crate) fn set_orientation_render_update_for_session(
    session_index: usize,
    session: &ScriptSession,
    render_positions: &BTreeMap<(usize, u32), [f32; 3]>,
    render_orientations: &mut BTreeMap<(usize, u32), [f32; 3]>,
    thing_handle: u32,
    to: [f32; 3],
) -> Option<ScriptRenderUpdate> {
    if !to.iter().all(|value| value.is_finite()) {
        return None;
    }
    let key = (session_index, thing_handle);
    let from = render_orientations
        .get(&key)
        .copied()
        .or_else(|| {
            session
                .frame_aux_vectors
                .get(&thing_handle)
                .and_then(|orientations| orientations.first().copied())
        })
        .unwrap_or([0.0; 3]);
    render_orientations.insert(key, to);
    let rotation_degrees = re_scene::thing_orientation_rotation_between(from, to);
    if rotation_degrees.iter().all(|value| value.abs() <= 0.0001) {
        return None;
    }
    if session.player_visual_guid == Some(thing_handle) {
        return Some(ScriptRenderUpdate::DynamicModelSetOrientation {
            thing_guid: i32::try_from(thing_handle).ok()?,
            to,
        });
    }
    let pivot = render_positions.get(&key).copied().or_else(|| {
        session
            .frame_positions
            .get(&thing_handle)
            .and_then(|positions| positions.first().copied())
    })?;
    let thing_index = render_thing_index_for_session(session, thing_handle)?;
    Some(ScriptRenderUpdate::RotatePivot {
        thing_index,
        thing_handle,
        pivot,
        rotation_degrees,
    })
}

/// What to send for a thing that needs no move to stand where it is set to. A thing drawn
/// from the scene already stands there, so nothing is sent: sending it on as a model of its
/// own would move it by how far it has come from where the scene first put it.
pub(crate) fn unmoved_position_render_update(
    drawn_from_scene: bool,
    thing_guid: i32,
    to: [f32; 3],
) -> Option<ScriptRenderUpdate> {
    (!drawn_from_scene).then_some(ScriptRenderUpdate::DynamicModelSetPosition { thing_guid, to })
}

/// What to send for a thing that needs no turn to face where it is set to. A thing drawn
/// from the scene already faces that way, so nothing is sent: sending it on as a model of
/// its own would turn it about the spot and heading the scene first put it at.
pub(crate) fn unturned_orientation_render_update(
    drawn_from_scene: bool,
    thing_guid: i32,
    to: [f32; 3],
) -> Option<ScriptRenderUpdate> {
    (!drawn_from_scene).then_some(ScriptRenderUpdate::DynamicModelSetOrientation { thing_guid, to })
}

pub(crate) fn angle_delta_degrees(from: f32, to: f32) -> f32 {
    if !from.is_finite() || !to.is_finite() {
        return 0.0;
    }
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

pub(crate) fn lerp_vec3(from: [f32; 3], to: [f32; 3], t: f32) -> [f32; 3] {
    [
        from[0] + (to[0] - from[0]) * t,
        from[1] + (to[1] - from[1]) * t,
        from[2] + (to[2] - from[2]) * t,
    ]
}

pub(crate) fn thing_hidden_render_update_for_session(
    session: &ScriptSession,
    thing_guid: i32,
    hidden: bool,
) -> Option<ScriptRenderUpdate> {
    let thing_handle = u32::try_from(thing_guid).ok()?;
    let thing_index = render_thing_index_for_session(session, thing_handle)?;
    Some(ScriptRenderUpdate::SetHidden {
        thing_index,
        thing_handle,
        hidden,
    })
}

pub(crate) fn build_frame_positions_from_plan(
    plan: &crate::CodexSceneScriptPlan,
) -> BTreeMap<u32, Vec<[f32; 3]>> {
    plan.thing_frame_positions
        .iter()
        .enumerate()
        .map(|(thing_index, frames)| {
            (
                plan.thing_handle(thing_index),
                frames
                    .iter()
                    .map(frame_position_from_bits)
                    .collect::<Vec<_>>(),
            )
        })
        .collect()
}

pub(crate) fn build_frame_aux_vectors_from_plan(
    plan: &crate::CodexSceneScriptPlan,
) -> BTreeMap<u32, Vec<[f32; 3]>> {
    plan.thing_frame_aux_vectors
        .iter()
        .enumerate()
        .map(|(thing_index, frames)| {
            (
                plan.thing_handle(thing_index),
                frames
                    .iter()
                    .map(frame_position_from_bits)
                    .collect::<Vec<_>>(),
            )
        })
        .collect()
}

pub fn frame_position_from_bits(bits: &[u32; 3]) -> [f32; 3] {
    [
        f32::from_bits(bits[0]),
        f32::from_bits(bits[1]),
        f32::from_bits(bits[2]),
    ]
}

pub(crate) fn duration_from_millis_i32(milliseconds: i32) -> Duration {
    Duration::from_millis(u64::try_from(milliseconds.max(1)).unwrap_or(1))
}

pub(crate) fn npc_attack_decision_cooldown(
    weapon_recovery: Duration,
    attack_rate_ms: Option<i32>,
) -> Duration {
    let ai_rate = attack_rate_ms
        .filter(|rate| *rate > 0)
        .map(duration_from_millis_i32)
        .unwrap_or(Duration::ZERO);
    weapon_recovery.max(ai_rate)
}

pub fn attack_release_delay(cooldown: Duration) -> Duration {
    let cooldown_ms = cooldown.as_millis();
    let release_ms = (cooldown_ms / 3).clamp(120, 450);
    Duration::from_millis(u64::try_from(release_ms).unwrap_or(120))
}

pub fn attack_contact_delay(
    animation: &re_scene::ModelAnimationUpload,
    playback_speed: f32,
) -> Option<Duration> {
    attack_contact_delays(animation, playback_speed)
        .first()
        .copied()
}

/// When each blow of an attack clip lands, earliest first: every contact tag in the clip is
/// a blow of its own, so a clip striking with both hands lands twice.
pub fn attack_contact_delays(
    animation: &re_scene::ModelAnimationUpload,
    playback_speed: f32,
) -> Vec<Duration> {
    if !playback_speed.is_finite() || playback_speed <= 0.0 {
        return Vec::new();
    }
    let mut frames = animation
        .event_tags
        .iter()
        .filter(|tag| matches!(tag.tag_type, 4 | 5) && tag.frame.is_finite() && tag.frame >= 0.0)
        .map(|tag| tag.frame)
        .collect::<Vec<_>>();
    frames.sort_by(f32::total_cmp);
    frames
        .into_iter()
        .filter_map(|frame| {
            let seconds = frame / 30.0 / playback_speed;
            (seconds.is_finite() && seconds >= 0.0).then(|| Duration::from_secs_f32(seconds))
        })
        .collect()
}

/// The stretch of an attack clip that automatic fire goes over and over: where the clip goes
/// back to and where it goes back from.
pub fn automatic_fire_loop(
    animation: &re_scene::ModelAnimationUpload,
    playback_speed: f32,
) -> Option<(Duration, Duration)> {
    if !playback_speed.is_finite() || playback_speed <= 0.0 {
        return None;
    }
    let at = |tag_type: u32| {
        let mut tags = animation.event_tags.iter();
        let tag = tags.find(|tag| tag.tag_type == tag_type && tag.frame.is_finite())?;
        (tag.frame >= 0.0).then(|| Duration::from_secs_f32(tag.frame / 30.0 / playback_speed))
    };
    let (from, to) = (at(17)?, at(16)?);
    (from < to).then_some((from, to))
}

/// How long a clip takes to play through once at `playback_speed`. Its length is counted in
/// frames, thirty to the second.
pub fn clip_play_duration(
    animation: &re_scene::ModelAnimationUpload,
    playback_speed: f32,
) -> Option<Duration> {
    let duration_frames = animation.duration_ms;
    if !duration_frames.is_finite()
        || duration_frames < 0.0
        || !playback_speed.is_finite()
        || playback_speed <= 0.0
    {
        return None;
    }
    let seconds = duration_frames / 30.0 / playback_speed;
    seconds
        .is_finite()
        .then(|| Duration::from_secs_f32(seconds))
}

pub fn attack_swing_duration_ms(
    animation: &re_scene::ModelAnimationUpload,
    playback_speed: f32,
) -> Option<i32> {
    let duration_frames = animation.duration_ms;
    if !duration_frames.is_finite()
        || duration_frames < 0.0
        || !playback_speed.is_finite()
        || playback_speed <= 0.0
    {
        return None;
    }
    let duration_ms = duration_frames / playback_speed * (1000.0 / 30.0);
    if !duration_ms.is_finite() || duration_ms < i32::MIN as f32 || duration_ms > i32::MAX as f32 {
        return None;
    }
    Some(duration_ms.round_ties_even() as i32)
}

#[cfg(test)]
pub(crate) fn has_projectile_template(projectile_template_name: Option<&str>) -> bool {
    projectile_template_name.is_some_and(|name| !name.trim().is_empty())
}

pub fn projectile_world_velocity(
    source: [f32; 3],
    target: [f32; 3],
    local_velocity: [f32; 3],
) -> Option<[f32; 3]> {
    let forward = glam::Vec3::from_array(target) - glam::Vec3::from_array(source);
    let forward = forward.try_normalize()?;
    let reference = if forward.z.abs() > 0.999 {
        glam::Vec3::Y
    } else {
        glam::Vec3::Z
    };
    let right = forward.cross(reference).try_normalize()?;
    let up = right.cross(forward).try_normalize()?;
    let local = glam::Vec3::from_array(local_velocity);
    let world = right * local.x + forward * local.y + up * local.z;
    world.is_finite().then_some(world.to_array())
}

pub(crate) fn attack_distance_in_range(
    distance: f32,
    min_range: Option<f32>,
    max_range: f32,
) -> bool {
    attack_range_failure_reason(distance, min_range, max_range).is_none()
}

pub fn attack_range_failure_reason(
    distance: f32,
    _range_near: Option<f32>,
    max_range: f32,
) -> Option<&'static str> {
    if !distance.is_finite() {
        return Some("invalid_distance");
    }
    // The attack record's near endpoint is used to derive the moving-target
    // reach midpoint. It is not a hard minimum attack distance.
    (distance > max_range.max(0.0)).then_some("out_of_range")
}

pub fn player_requested_weapon_attack_mode(action_attack_mode: i32) -> Option<u32> {
    u32::try_from(action_attack_mode)
        .ok()
        .filter(|mode| *mode <= 1)
}

/// The motion a weapon's attack mode plays: the claw motion moved on by the mode's motion
/// index. With no weapon to say, the sword slash.
pub(crate) fn weapon_attack_motion_mode(has_weapon: bool, motion_index: Option<u32>) -> i32 {
    if !has_weapon {
        return MOTION_SWORDSLASH;
    }
    let index = motion_index
        .and_then(|index| i32::try_from(index).ok())
        .unwrap_or(0);
    MOTION_CLAW.saturating_add(index)
}

pub(crate) fn ai_selected_attack_mode(
    actor_guid: i32,
    target_guid: i32,
    attack_sequence: u64,
    attack_alt_probability: f32,
) -> u32 {
    if !attack_alt_probability.is_finite() || attack_alt_probability <= 0.0 {
        return 0;
    }
    if attack_alt_probability >= 1.0 {
        return 1;
    }
    (deterministic_attack_unit(actor_guid, target_guid, attack_sequence) < attack_alt_probability)
        as u32
}

pub(crate) fn deterministic_attack_unit(
    actor_guid: i32,
    target_guid: i32,
    attack_sequence: u64,
) -> f32 {
    let mut value = (actor_guid as i64 as u64)
        ^ (target_guid as i64 as u64).rotate_left(17)
        ^ attack_sequence.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    value ^= value >> 33;
    value = value.wrapping_mul(0xff51_afd7_ed55_8ccd);
    value ^= value >> 33;
    value = value.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    value ^= value >> 33;
    let mantissa = (value >> 40) as u32;
    mantissa as f32 / 16_777_216.0
}

pub fn interaction_distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = (a[2] - b[2]) * 0.35;
    (dx * dx + dy * dy + dz * dz).sqrt()
}

pub fn script_sequence_end_scene_exit_num(event: &ScriptSequenceEvent) -> Option<i32> {
    match event {
        ScriptSequenceEvent::TakeExit { exit_num, .. } => Some(*exit_num),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ActorDamageCommandEvent {
    pub actor_guid: i32,
    pub damager_guid: i32,
    pub damage: f32,
    pub damage_type: i32,
}

pub(crate) fn actor_damage_events_from_world_commands(
    commands: &[crate::RuntimeWorldCommand],
) -> Vec<ActorDamageCommandEvent> {
    commands
        .iter()
        .filter_map(|command| match *command {
            crate::RuntimeWorldCommand::ActorDamage {
                actor_guid,
                old_health_bits,
                new_health_bits,
                damage_bits,
                damage_type,
                damager_guid,
            } => {
                let old_health = f32::from_bits(old_health_bits);
                let new_health = f32::from_bits(new_health_bits);
                let requested_damage = f32::from_bits(damage_bits).max(0.0);
                let actual_damage = if old_health.is_finite() && new_health.is_finite() {
                    (old_health - new_health).max(0.0)
                } else {
                    requested_damage
                };
                (actual_damage > 0.0).then_some(ActorDamageCommandEvent {
                    actor_guid,
                    damager_guid,
                    damage: actual_damage,
                    damage_type,
                })
            }
            _ => None,
        })
        .collect()
}

pub(crate) fn actor_deaths_from_world_commands(
    commands: &[crate::RuntimeWorldCommand],
) -> Vec<(i32, i32)> {
    let mut seen = BTreeSet::new();
    let mut deaths = Vec::new();
    for command in commands {
        let Some((actor_guid, killer_guid)) = (match *command {
            crate::RuntimeWorldCommand::ActorSetHealth {
                actor_guid,
                old_health_bits,
                new_health_bits,
            } if health_crossed_death_threshold(old_health_bits, new_health_bits) => {
                Some((actor_guid, 0))
            }
            crate::RuntimeWorldCommand::ActorDamage {
                actor_guid,
                old_health_bits,
                new_health_bits,
                damager_guid,
                ..
            } if health_crossed_death_threshold(old_health_bits, new_health_bits) => {
                Some((actor_guid, damager_guid))
            }
            crate::RuntimeWorldCommand::ActorSetFlags {
                actor_guid,
                old_flags,
                new_flags,
                changed_flags,
                flags2: false,
            } if flags_crossed_death_threshold(old_flags, new_flags, changed_flags) => {
                Some((actor_guid, 0))
            }
            _ => None,
        }) else {
            continue;
        };
        if seen.insert(actor_guid) {
            deaths.push((actor_guid, killer_guid));
        }
    }
    deaths
}

pub(crate) fn script_callback_invocations_accepted(
    invocations: &[(usize, crate::CodexScriptInvocation)],
) -> bool {
    invocations.iter().all(|(_, invocation)| {
        !matches!(
            invocation.return_value,
            Some(crate::codex::host::CodexHostValue::Boolean(false))
        )
    })
}

pub(crate) fn health_crossed_death_threshold(old_health_bits: u32, new_health_bits: u32) -> bool {
    let old_health = f32::from_bits(old_health_bits);
    let new_health = f32::from_bits(new_health_bits);
    // An actor dies once its health drops below one, the least it can take damage at.
    old_health >= ACTOR_LEAST_LIVING_HEALTH && !(new_health >= ACTOR_LEAST_LIVING_HEALTH)
}

/// Whether an actor's blood having run down to `blood` is the death of it.
pub(crate) fn blood_loss_kills(kind: u8, flags: i32, health: f32, blood: f32) -> bool {
    kind == ACTOR_KIND_HUMAN
        && flags & (THING_AF_NOBLEED | THING_AF_INVUL | THING_AF_DEAD) == 0
        && health >= ACTOR_LEAST_LIVING_HEALTH
        && blood <= 0.0
}

pub(crate) fn flags_crossed_death_threshold(
    old_flags: i32,
    new_flags: i32,
    changed_flags: i32,
) -> bool {
    changed_flags & THING_AF_DEAD != 0
        && old_flags & THING_AF_DEAD == 0
        && new_flags & THING_AF_DEAD != 0
}

pub(crate) fn normalize_interaction_vector(vector: [f32; 3]) -> Option<[f32; 3]> {
    let length = interaction_dot(vector, vector).sqrt();
    (length > 0.0001).then_some([vector[0] / length, vector[1] / length, vector[2] / length])
}

pub(crate) fn interaction_dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn interaction_lateral_distance(
    vector: [f32; 3],
    forward: [f32; 3],
    forward_distance: f32,
) -> f32 {
    let lateral = [
        vector[0] - forward[0] * forward_distance,
        vector[1] - forward[1] * forward_distance,
        vector[2] - forward[2] * forward_distance,
    ];
    interaction_dot(lateral, lateral).max(0.0).sqrt()
}

pub(crate) fn format_interaction_hit(hit: Option<&InteractionHit>) -> String {
    let Some(hit) = hit else {
        return "none".to_owned();
    };
    format!(
        "scene={} thing={} index={} class={} distance={:.1} pos={:.1},{:.1},{:.1}",
        hit.interactable.scene_path,
        hit.interactable.thing_handle,
        hit.interactable.thing_index,
        hit.interactable.class_names.join("|"),
        hit.distance,
        hit.interactable.position[0],
        hit.interactable.position[1],
        hit.interactable.position[2],
    )
}

pub(crate) fn rotate_point_around_pivot_degrees(
    point: [f32; 3],
    pivot: [f32; 3],
    rotation_degrees: [f32; 3],
) -> [f32; 3] {
    let relative = [
        point[0] - pivot[0],
        point[1] - pivot[1],
        point[2] - pivot[2],
    ];
    let rotated = rotate_vector_euler_degrees(relative, rotation_degrees);
    [
        rotated[0] + pivot[0],
        rotated[1] + pivot[1],
        rotated[2] + pivot[2],
    ]
}

pub(crate) fn rotate_vector_euler_degrees(vector: [f32; 3], angles: [f32; 3]) -> [f32; 3] {
    let sx = angles[0].to_radians().sin();
    let cx = angles[0].to_radians().cos();
    let sy = angles[1].to_radians().sin();
    let cy = angles[1].to_radians().cos();
    let sz = angles[2].to_radians().sin();
    let cz = angles[2].to_radians().cos();
    let sx_cz = sx * cz;
    let cx_sz = cx * sz;
    let cx_cz = cx * cz;
    let matrix = [
        cy * cz,
        cy * sz,
        -sy,
        sy * sx_cz - cx_sz,
        sy * sx * sz + cx_cz,
        cy * sx,
        sy * cx_cz + sx * sz,
        sy * cx_sz - sx_cz,
        cx * cy,
    ];
    [
        matrix[0] * vector[0] + matrix[3] * vector[1] + matrix[6] * vector[2],
        matrix[1] * vector[0] + matrix[4] * vector[1] + matrix[7] * vector[2],
        matrix[2] * vector[0] + matrix[5] * vector[1] + matrix[8] * vector[2],
    ]
}

pub fn parse_console_bool_toggle(value: &str, current: bool) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "on" | "1" | "true" => Some(true),
        "off" | "0" | "false" => Some(false),
        "toggle" => Some(!current),
        _ => None,
    }
}

pub fn title_snippet(text: &str, max_chars: usize) -> String {
    let mut snippet = text.chars().take(max_chars).collect::<String>();
    if text.chars().count() > max_chars {
        snippet.push_str("...");
    }
    snippet
}

/// Damage absorbed by an actor for one hit.
///
/// `soak` is indexed by damage type. Bashing/lethal add Stamina (lethal only
/// for non-humans), elemental types use half soak and half Fortitude, and the
/// two highest types ignore Fortitude. Rolls are in `0..1`.
pub(crate) fn actor_soak_roll(
    damage_type: i32,
    soak: [f32; 10],
    stamina: f32,
    fortitude: f32,
    xsoak: f32,
    archetype: u8,
    primary_roll: f32,
    fortitude_roll: f32,
) -> f32 {
    let Some(&typed_soak) = usize::try_from(damage_type)
        .ok()
        .and_then(|index| soak.get(index))
    else {
        return 0.0;
    };
    let (primary, secondary) = match damage_type {
        0 => (typed_soak + stamina, fortitude),
        1 => (
            typed_soak + if archetype == 2 { 0.0 } else { stamina },
            fortitude,
        ),
        2 => (typed_soak, fortitude),
        3..=7 => (typed_soak * 0.5, fortitude * 0.5),
        8..=9 => (typed_soak, 0.0),
        _ => return 0.0,
    };
    let primary = primary + xsoak;
    if primary == 0.0 && secondary == 0.0 {
        return 0.0;
    }
    (primary_roll * primary + fortitude_roll * secondary).max(0.0)
}
