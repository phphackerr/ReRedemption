//! Scene plan assembly and the build cache.

use super::*;

pub(crate) const DEFAULT_TRILINEAR_FILTERING: bool = true;

pub(crate) const RENDER_DETAIL_TRILINEAR_FLAG: u32 = 0x20;
/// The settings hold this while reflections are switched off.
const RENDER_DETAIL_NO_REFLECTIONS_FLAG: u32 = 0x10;

/// The settings hold this while fog is switched off.
const RENDER_DETAIL_NO_FOG_FLAG: u32 = 0x4000;

fn fog_enabled(settings: &re_config::Settings) -> bool {
    settings
        .u32(re_config::RENDER, "detailFlags")
        .is_none_or(|flags| flags & RENDER_DETAIL_NO_FOG_FLAG == 0)
}

pub(crate) fn reflections_enabled(settings: &re_config::Settings) -> bool {
    settings
        .u32(re_config::RENDER, "detailFlags")
        .is_none_or(|flags| flags & RENDER_DETAIL_NO_REFLECTIONS_FLAG == 0)
}

pub(crate) const THING_TYPE_PROJECTILE: u32 = 4;

pub(crate) const THING_TYPE_ARMOR: u32 = 6;

pub(crate) const MOD_THING_FOLEY_CLASS: u32 = 0x06;

pub(crate) const MOD_THING_COLLIDE_TYPE: u32 = 0x0c;

pub(crate) const MOD_THING_COLLIDE_RADIUS: u32 = 0x0d;

pub(crate) const MOD_THING_COLLIDE_HEIGHT: u32 = 0x0e;

pub(crate) const MOD_THING_TYPE: u32 = 0x10;

pub(crate) const MOD_THING_MOVE_TYPE: u32 = 0x4e;

pub(crate) const MOD_THING_VELOCITY: u32 = 0x58;

pub(crate) const MOD_THING_HIT_SOUND_CLASS: u32 = 0x6e;

pub(crate) const MOD_CONTAINER_HEALTH: u32 = 0x74;

pub(crate) const MOD_THING_APPEARANCE_INDEX: u32 = 0x76;
/// Which pieces an actor breaks into.
pub(crate) const MOD_ACTOR_GIB_KIND: u32 = 0xf6;

pub(crate) const MOD_THING_LIFETIME_MS: u32 = 0x53;

pub(crate) const MOD_PROJECTILE_FLAGS: u32 = 0x54;

pub(crate) const MOD_PROJECTILE_DAMAGE: u32 = 0x55;

pub(crate) const MOD_PROJECTILE_DAMAGE_TYPE: u32 = 0x56;

pub(crate) const MOD_PROJECTILE_MAX_DISTANCE: u32 = 0x88;

pub(crate) const MOD_THING_PHYSICS_FLAGS: u32 = 0x57;

pub(crate) const MOD_THING_RESTITUTION: u32 = 0xE8;

pub(crate) const MOD_THING_PROXIMITY_RADIUS: u32 = 0xEA;

pub(crate) const MOD_THING_GRAVITY: u32 = 0xF3;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderScenePlan {
    pub scene_path: String,
    pub scene_name: String,
    pub music_name: String,
    pub ambient_sound_name: String,
    pub sector_sounds: Vec<RenderSceneSectorSoundPlan>,
    pub point_sounds: Vec<RenderScenePointSoundPlan>,
    pub primary_level_name: String,
    pub lighting_level_name: String,
    pub dependencies: Vec<String>,
    pub level: Option<RenderLevelPlan>,
    pub sky: Option<RenderSceneDrawable>,
    pub sky_animation_name: Option<String>,
    pub sky_animation: Option<RenderSkyAnimationPlan>,
    pub visual: RenderSceneVisualPlan,
    pub debug_camera_start: Option<RenderSceneCameraStartPlan>,
    pub player_starts: Vec<RenderSceneCameraStartPlan>,
    pub alternate_starts: Vec<RenderSceneCameraStartPlan>,
    pub interest_points: Vec<RenderSceneInterestPointPlan>,
    pub instances: Vec<RenderSceneInstance>,
    /// Collision shapes of things added to the plan without a scene instance, such as the
    /// player model, keyed by thing guid.
    pub appended_thing_collisions: BTreeMap<u32, ThingCollisionShapePlan>,
    pub drawables: Vec<RenderSceneDrawable>,
    pub weapon_fx: Vec<RenderSceneWeaponFxPlan>,
    pub actor_weapons: Vec<RenderSceneActorWeaponPlan>,
    pub actor_ai: Vec<RenderSceneActorAiPlan>,
    pub starting_items: Vec<RenderSceneStartingItemPlan>,
    pub local_lights: Vec<RenderLocalLightPlan>,
    pub twinkles: Vec<RenderSceneTwinklePlan>,
    pub materials: Vec<RenderMaterialPlan>,
    pub shell_materials: Vec<RenderModelMaterialPlan>,
    pub unique_models: usize,
    pub missing_models: usize,
    pub model_geometry_failures: usize,
    pub missing_templates: usize,
    pub embedded_static_instances: usize,
    pub surface_value_instances: usize,
}

impl RenderScenePlan {
    /// Gives the scene's things the guids `guids` lists in place of the numbers they were
    /// built with (their index plus one).
    pub fn renumber_things(&mut self, guids: &crate::templates::ThingGuids) {
        let renumber = |guid: &mut u32| {
            if *guid != 0 {
                *guid = guids.renumber(*guid);
            }
        };
        for instance in &mut self.instances {
            renumber(&mut instance.thing_guid);
        }
        for drawable in &mut self.drawables {
            renumber(&mut drawable.thing_guid);
        }
        for fx in &mut self.weapon_fx {
            renumber(&mut fx.thing_guid);
        }
        for weapon in &mut self.actor_weapons {
            renumber(&mut weapon.thing_guid);
        }
        for light in &mut self.local_lights {
            if light.thing_index != usize::MAX {
                renumber(&mut light.thing_guid);
            }
        }
        for ai in &mut self.actor_ai {
            renumber(&mut ai.thing_guid);
        }
        for twinkle in &mut self.twinkles {
            renumber(&mut twinkle.thing_guid);
        }
        for item in &mut self.starting_items {
            renumber(&mut item.actor_guid);
        }
        // An item a thing's template made with it keeps the guid it took then.
        for instance in &self.instances {
            for &(made, guid) in guids.made(instance.thing_index) {
                if let crate::templates::MadeFirst::Item(Some(item)) = made
                    && let Some(item) = self.starting_items.get_mut(item)
                {
                    item.guid = Some(guid);
                }
            }
        }
    }
}

/// A thing's collision shape: type (0 none, 1 sphere, 2 cylinder, 3 box) plus raw radius and
/// height bits as stored in templates.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ThingCollisionShapePlan {
    pub collide_type: i32,
    pub collide_radius_bits: u32,
    pub collide_height_bits: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderScenePointSoundPlan {
    pub sound_name: String,
    pub volume_scalar: f32,
    pub pitch_scalar: f32,
    pub field_28: u32,
    pub position: [f32; 3],
    pub min_distance: f32,
    pub max_distance: f32,
    pub sector_links: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderSceneCameraStartPlan {
    pub position: [f32; 3],
    pub forward: [f32; 3],
    pub sector_index: u32,
    pub start_index: u32,
    pub entrance_num: u32,
    pub order: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderSceneVisualPlan {
    pub gamma: f32,
    pub trilinear_filtering: bool,
    /// Whether mirrors and polished floors reflect.
    pub reflections: bool,
    pub model_lod_index: u32,
    pub model_lod_scale: f32,
    pub model_lod_min_distance: f32,
    pub model_lod_min: f32,
    pub model_lod_max: f32,
    pub shadow_detail_index: u32,
    pub shadow_mode: u32,
    pub max_thing_shadows: u32,
    pub max_thing_lights: u32,
    pub shadow_detail: f32,
    pub shadow_height: f32,
    pub shadow_max_distance: f32,
    pub shadow_full_distance: f32,
    pub fog: RenderSceneFogPlan,
}

#[derive(Debug, Default)]
pub struct RenderSceneBuildCache {
    pub(crate) template_files: Option<Arc<Vec<NotTemplateFile>>>,
    pub(crate) thing_template_metadata_catalog: Option<Vec<(String, ThingTemplateMetadata)>>,
    pub(crate) actor_ai_catalog: Option<std::sync::Arc<Vec<RenderSceneActorAiPlan>>>,
    pub(crate) item_template_metadata_catalog: Option<Vec<(String, ThingTemplateMetadata)>>,
    pub(crate) level_entries: Option<Vec<String>>,
    pub(crate) level_plans: BTreeMap<String, Option<RenderLevelPlan>>,
    pub(crate) model_infos: BTreeMap<String, Option<crate::templates::RenderModelInfo>>,
    pub(crate) nod_models: BTreeMap<String, Option<NodModel>>,
    pub(crate) sky_animations: BTreeMap<String, Option<RenderSkyAnimationPlan>>,
    pub(crate) motion_sets: BTreeMap<String, Option<MotionSet>>,
    pub(crate) model_animations: BTreeMap<String, Option<RenderModelAnimationPlan>>,
    pub(crate) ai_classes: BTreeMap<String, Option<AiClass>>,
    pub(crate) level_material_plans: BTreeMap<String, RenderLevelMaterialPlan>,
    pub(crate) model_material_plans: BTreeMap<String, RenderModelMaterialPlan>,
    pub(crate) material_definition_stats: BTreeMap<String, MaterialDefinitionStats>,
    pub(crate) weapon_combat_stats: BTreeMap<String, Option<WeaponTemplateCombatStats>>,
    pub(crate) actor_move_speeds: BTreeMap<String, Option<(f32, f32)>>,
}

pub fn build_render_scene_plan(
    provider: &AssetProvider,
    scene_path: &str,
) -> Result<RenderScenePlan, DataError> {
    let mut cache = RenderSceneBuildCache::new();
    build_render_scene_plan_with_cache(provider, scene_path, &mut cache)
}

pub fn build_render_scene_plan_with_cache(
    provider: &AssetProvider,
    scene_path: &str,
    cache: &mut RenderSceneBuildCache,
) -> Result<RenderScenePlan, DataError> {
    let template_files = cache.template_files(provider)?;
    let scene_blob = provider.open(scene_path, AssetClass::Scene)?;
    let scene = parse_nsd(&scene_blob.resolved_path, &scene_blob.bytes)?;
    let mut material_refs = BTreeMap::<String, RenderMaterialBinding>::new();
    let mut unique_models = BTreeSet::new();
    let mut missing_models = 0usize;
    let mut model_geometry_failures = 0usize;
    let mut missing_templates = 0usize;
    let mut embedded_static_instances = 0usize;
    let mut surface_value_instances = 0usize;

    let level = load_level_plan_for_scene(
        provider,
        &scene.name,
        &scene.dependencies,
        &scene.primary_scene_name,
        &scene.lighting_scene_name,
        cache,
    )?;
    if let Some(level) = &level {
        for material in &level.material_names {
            append_material_binding(&mut material_refs, material, false, false, true);
        }
    }

    let (sky, sky_animation) = build_sky_drawable(provider, cache, &scene.environment)?;
    if let Some(sky) = &sky {
        for material in &sky.render_plan.materials {
            append_material_binding(&mut material_refs, &material.name, true, false, false);
        }
    }
    let sky_animation_name = non_empty_string(scene.environment.material_animation_name.clone());
    let visual = build_render_visual_plan(provider, &scene.environment);
    let player_starts = camera_starts_from_world_starts(&scene.player_starts);
    let alternate_starts = camera_starts_from_world_starts(&scene.alternate_starts);
    let interest_points = scene
        .conversation_starts
        .iter()
        .map(|point| RenderSceneInterestPointPlan {
            sector_index: point.sector_index,
            position: [
                point.interest_position.x,
                point.interest_position.y,
                point.interest_position.z,
            ],
            interest_num: point.interest_num,
            field_04: point.field_04,
            field_3c: point.field_3c,
            field_40: point.field_40,
            field_44: point.field_44,
        })
        .collect::<Vec<_>>();
    let debug_camera_start = player_starts
        .first()
        .copied()
        .or_else(|| alternate_starts.first().copied());

    let mut instances = Vec::with_capacity(scene.things.len());
    let mut drawables = Vec::new();
    let mut weapon_fx = Vec::new();
    let mut actor_weapons = Vec::new();
    let mut actor_ai = Vec::new();
    let mut starting_items = Vec::new();
    let mut local_lights = Vec::new();
    let mut twinkles = Vec::new();
    for (thing_index, thing) in scene.things.iter().enumerate() {
        let thing_guid = crate::templates::thing_handle_from_index(thing_index);
        let mut selected_template_name = None;
        let mut selected_thing_type = None;
        let mut selected_render_refs = None;
        let mut selected_flattened_modifiers = None;

        let template_candidates = crate::templates::template_candidates_for_thing(thing);
        for candidate in &template_candidates {
            let Some(template) = find_not_template(&template_files, &candidate) else {
                continue;
            };
            if selected_template_name.is_some() {
                continue;
            }
            let flattened = flatten_not_template_modifiers(&template_files, template)?;
            selected_thing_type = crate::templates::find_template_thing_type(&flattened);
            selected_render_refs = Some(crate::templates::render_refs_from_modifiers(&flattened));
            selected_flattened_modifiers = Some(flattened);
            selected_template_name = Some(template.name.clone());
        }
        if !template_candidates.is_empty() && selected_template_name.is_none() {
            missing_templates += 1;
        }

        let render_refs = selected_render_refs.unwrap_or_default();
        let actor_starting_items = load_actor_starting_items(
            provider,
            selected_thing_type,
            selected_flattened_modifiers.as_deref(),
        );
        let actor_equipment = build_actor_equipment_selection(
            &template_files,
            selected_thing_type,
            selected_flattened_modifiers.as_deref(),
            &actor_starting_items,
        )?;
        // A player's profile items are made, and take guids, before the player.
        let weapon_tag = is_actor_render_thing_type(selected_thing_type)
            && selected_flattened_modifiers
                .as_deref()
                .is_some_and(|modifiers| actor_has_weapon_tag(provider, cache, modifiers));
        let profile_items_from = starting_items.len();
        let mut made_first = append_profile_starting_items(
            &template_files,
            thing_guid,
            weapon_tag,
            &actor_starting_items,
            &mut starting_items,
        )?;
        made_first.extend(actor_made_first(
            &template_files,
            selected_thing_type,
            selected_flattened_modifiers.as_deref(),
        ));
        actor_ai.extend(actor_ai_plan(
            provider,
            cache,
            thing_index,
            thing_guid,
            selected_template_name.clone(),
            selected_thing_type,
            selected_flattened_modifiers.as_deref(),
        ));
        let render_model_name = actor_body_model_name(
            provider,
            &render_refs,
            selected_thing_type,
            actor_equipment.visible_armor_suffix.as_deref(),
        );
        let mut model_loaded = false;
        let mut model_materials = Vec::new();
        let mut drawable_index = None;
        let mut head_drawable_index = None;
        let frame_position = first_thing_frame_position(thing);
        let frame_aux_vector = first_thing_frame_aux_vector(thing);
        if let (Some(position), Some(twinkle)) = (frame_position, render_refs.twinkle.as_ref())
            && render_refs.render_flags.unwrap_or(0) & 1 != 0
            && !twinkle.material_name.is_empty()
        {
            append_material_binding(
                &mut material_refs,
                &twinkle.material_name,
                false,
                false,
                false,
            );
            twinkles.push(RenderSceneTwinklePlan {
                thing_guid,
                position,
                material_name: twinkle.material_name.clone(),
                size: twinkle.size,
                color_argb: twinkle.color_argb,
                render_flags: render_refs.render_flags.unwrap_or(0),
            });
        }
        if is_actor_render_thing_type(selected_thing_type)
            && let Some(weapon_template_name) = actor_equipment.current_weapon_template.clone()
        {
            actor_weapons.push(RenderSceneActorWeaponPlan {
                thing_guid,
                weapon_template_name,
            });
        }
        append_actor_weapon_fx_plan(
            &template_files,
            thing_index,
            thing_guid,
            selected_template_name.clone(),
            selected_thing_type,
            frame_position,
            &actor_equipment,
            &mut weapon_fx,
        )?;
        if let Some(local_light) = local_light_from_render_refs(
            &render_refs,
            thing_index,
            thing_guid,
            frame_position,
            frame_aux_vector,
        ) {
            local_lights.push(local_light);
        }
        if render_refs.has_model_ref {
            unique_models.insert(render_model_name.to_ascii_lowercase());
            if let Some(model) = crate::templates::load_render_model_info(
                provider,
                &render_model_name,
                &mut cache.model_infos,
            ) {
                model_loaded = true;
                model_materials = model.materials.clone();
                if frame_position.is_some() && thing.static_model.is_none() {
                    for material in &model_materials {
                        append_material_binding(&mut material_refs, material, true, false, false);
                    }
                    if let Some(nod_model) =
                        load_nod_model(provider, &render_model_name, &mut cache.nod_models)
                    {
                        match build_scene_drawable(
                            provider,
                            cache,
                            level.as_ref(),
                            thing_index,
                            thing_guid,
                            selected_template_name.clone(),
                            selected_thing_type,
                            render_refs.thing_flags,
                            &render_model_name,
                            render_refs
                                .has_motion_set_ref
                                .then(|| render_refs.motion_set_name.as_str()),
                            &nod_model,
                            frame_position,
                            frame_aux_vector,
                            &thing.sector_links,
                            &thing.surface_values,
                            render_refs.render_flags,
                            None,
                        ) {
                            Ok(drawable) => {
                                drawable_index =
                                    Some(checked_u32(drawables.len(), "drawable index")?);
                                drawables.push(drawable);
                                model_geometry_failures += append_actor_equipment_drawables(
                                    provider,
                                    cache,
                                    &template_files,
                                    level.as_ref(),
                                    thing_index,
                                    thing_guid,
                                    selected_template_name.clone(),
                                    selected_thing_type,
                                    selected_flattened_modifiers.as_deref(),
                                    &actor_equipment,
                                    &render_refs,
                                    frame_position,
                                    frame_aux_vector,
                                    &thing.sector_links,
                                    &mut material_refs,
                                    &mut unique_models,
                                    &mut drawables,
                                )?;
                                if selected_thing_type == Some(7)
                                    && render_refs.has_head_model_ref
                                    && let Some(head_model) = load_nod_model(
                                        provider,
                                        &render_refs.head_model_name,
                                        &mut cache.nod_models,
                                    )
                                {
                                    unique_models
                                        .insert(render_refs.head_model_name.to_ascii_lowercase());
                                    for material in &head_model.materials {
                                        append_material_binding(
                                            &mut material_refs,
                                            material,
                                            true,
                                            false,
                                            false,
                                        );
                                    }
                                    match build_scene_drawable(
                                        provider,
                                        cache,
                                        level.as_ref(),
                                        thing_index,
                                        thing_guid,
                                        selected_template_name
                                            .as_ref()
                                            .map(|name| format!("{name}:head")),
                                        selected_thing_type,
                                        render_refs.thing_flags,
                                        &render_refs.head_model_name,
                                        render_refs
                                            .has_head_motion_set_ref
                                            .then(|| render_refs.head_motion_set_name.as_str()),
                                        &head_model,
                                        frame_position,
                                        frame_aux_vector,
                                        &thing.sector_links,
                                        &[],
                                        render_refs.render_flags,
                                        None,
                                    ) {
                                        Ok(head_drawable) => {
                                            head_drawable_index = Some(checked_u32(
                                                drawables.len(),
                                                "head drawable index",
                                            )?);
                                            drawables.push(head_drawable);
                                        }
                                        Err(_) => model_geometry_failures += 1,
                                    }
                                }
                            }
                            Err(_) => {
                                model_geometry_failures += 1;
                            }
                        }
                    } else {
                        model_geometry_failures += 1;
                    }
                }
            } else {
                missing_models += 1;
            }
        }

        let embedded_static_materials = thing
            .static_model
            .as_ref()
            .map(|static_model| static_model.materials.clone())
            .unwrap_or_default();
        if let Some(static_model) = &thing.static_model {
            embedded_static_instances += 1;
            for material in &embedded_static_materials {
                append_material_binding(&mut material_refs, material, false, true, false);
            }
            match build_embedded_static_drawable(
                provider,
                cache,
                level.as_ref(),
                thing_index,
                thing_guid,
                selected_template_name.clone(),
                selected_thing_type,
                render_refs.thing_flags,
                static_model,
                frame_position,
                frame_aux_vector,
                &thing.sector_links,
                &thing.surface_values,
            ) {
                Ok(drawable) => {
                    if drawable_index.is_none() {
                        drawable_index = Some(checked_u32(drawables.len(), "drawable index")?);
                    }
                    drawables.push(drawable);
                }
                Err(_) => {
                    model_geometry_failures += 1;
                }
            }
        }
        if !thing.surface_values.is_empty() {
            surface_value_instances += 1;
        }

        instances.push(RenderSceneInstance {
            made_first,
            // An actor that put on a weapon of its profile does not take up its template's.
            weapon_overlay: weapon_tag
                && !starting_items[profile_items_from..].iter().any(|item| {
                    item.thing_type == Some(5) && item.slot_name.eq_ignore_ascii_case("equip")
                })
                && actor_weapon_makes_overlay(
                    provider,
                    cache,
                    &template_files,
                    selected_thing_type,
                    selected_flattened_modifiers.as_deref(),
                ),
            thing_index,
            thing_guid,
            template_name: selected_template_name,
            actor_npc_reference: selected_flattened_modifiers
                .as_deref()
                .and_then(|modifiers| modifier_payload_string(modifiers, MOD_ACTOR_NPC_REFERENCE)),
            display_name_key: thing
                .template_records
                .iter()
                .rev()
                .find(|record| record.record_type == MOD_THING_DISPLAY_NAME)
                .map(|record| record.payload_string.trim_matches(char::from(0)).trim())
                .filter(|key| !key.is_empty())
                .map(str::to_owned)
                .or_else(|| {
                    selected_flattened_modifiers
                        .as_deref()
                        .and_then(|modifiers| {
                            modifier_payload_string(modifiers, MOD_THING_DISPLAY_NAME)
                        })
                }),
            thing_type: selected_thing_type,
            thing_flags: render_refs.thing_flags,
            collide_type: selected_flattened_modifiers
                .as_deref()
                .and_then(|modifiers| modifier_payload_u32_value(modifiers, MOD_THING_COLLIDE_TYPE))
                .and_then(|value| i32::try_from(value).ok())
                .filter(|value| (0..4).contains(value))
                .unwrap_or(0),
            collide_radius_bits: selected_flattened_modifiers
                .as_deref()
                .and_then(|modifiers| {
                    modifier_payload_u32_value(modifiers, MOD_THING_COLLIDE_RADIUS)
                })
                .filter(|bits| f32::from_bits(*bits).is_finite() && f32::from_bits(*bits) >= 0.0)
                .unwrap_or(0),
            collide_height_bits: selected_flattened_modifiers
                .as_deref()
                .and_then(|modifiers| {
                    modifier_payload_u32_value(modifiers, MOD_THING_COLLIDE_HEIGHT)
                })
                .filter(|bits| f32::from_bits(*bits).is_finite() && f32::from_bits(*bits) >= 0.0)
                .unwrap_or(0),
            proximity_radius_bits: selected_flattened_modifiers
                .as_deref()
                .and_then(|modifiers| {
                    modifier_payload_u32_value(modifiers, MOD_THING_PROXIMITY_RADIUS)
                })
                .filter(|bits| f32::from_bits(*bits).is_finite() && f32::from_bits(*bits) >= 0.0)
                .unwrap_or(0),
            treasure_class: thing
                .template_records
                .iter()
                .rev()
                .find(|record| record.record_type == MOD_TREASURE_CLASS)
                .and_then(|record| record.payload.first_chunk::<4>())
                .map(|bytes| u32::from_le_bytes(*bytes)),
            container_flags: if selected_thing_type == Some(8)
                && selected_flattened_modifiers
                    .as_deref()
                    .and_then(|modifiers| {
                        modifier_payload_i32_value(modifiers, MOD_CONTAINER_HEALTH)
                    })
                    .unwrap_or(0)
                    > 0
            {
                2
            } else {
                0
            },
            container_health_bits: if selected_thing_type == Some(8) {
                (selected_flattened_modifiers
                    .as_deref()
                    .and_then(|modifiers| {
                        modifier_payload_i32_value(modifiers, MOD_CONTAINER_HEALTH)
                    })
                    .unwrap_or(0) as f32)
                    .to_bits()
            } else {
                0
            },
            actor_health_bits: actor_stat_bits(
                selected_thing_type,
                selected_flattened_modifiers.as_deref(),
                MOD_ACTOR_HEALTH,
            ),
            actor_max_health_bits: actor_max_health_bits(
                selected_thing_type,
                selected_flattened_modifiers.as_deref(),
            ),
            actor_walk_speed_bits: actor_move_speed_bits(
                selected_thing_type,
                selected_flattened_modifiers.as_deref(),
                MOD_ACTOR_WALK_SPEED,
            ),
            actor_run_speed_bits: actor_move_speed_bits(
                selected_thing_type,
                selected_flattened_modifiers.as_deref(),
                MOD_ACTOR_RUN_SPEED,
            ),
            actor_base_stat_bits: actor_base_stat_bits(
                selected_thing_type,
                selected_flattened_modifiers.as_deref(),
            ),
            actor_soak_bits: actor_soak_bits(
                selected_thing_type,
                selected_flattened_modifiers.as_deref(),
            ),
            actor_archetype: actor_archetype(
                selected_thing_type,
                selected_flattened_modifiers.as_deref(),
            ),
            actor_flags: actor_start_flags(
                selected_thing_type,
                selected_flattened_modifiers.as_deref(),
            ),
            actor_experience: actor_experience_value(
                selected_thing_type,
                selected_flattened_modifiers.as_deref(),
            ),
            model_name: render_refs.has_model_ref.then_some(render_model_name),
            model_loaded,
            model_materials,
            head_model_name: render_refs
                .has_head_model_ref
                .then_some(render_refs.head_model_name),
            head_motion_set_name: render_refs
                .has_head_motion_set_ref
                .then_some(render_refs.head_motion_set_name),
            head_drawable_index,
            embedded_static_materials,
            motion_set_name: render_refs
                .has_motion_set_ref
                .then_some(render_refs.motion_set_name),
            drawable_index,
            render_flags_defined: render_refs.has_render_flags,
            model_flags_defined: render_refs.has_model_flags,
            frame_count: thing.frames.len(),
            first_frame_position: frame_position,
            first_frame_aux_vector: frame_aux_vector,
            sector_links: thing.sector_links.clone(),
            surface_values: thing.surface_values.clone(),
        });
    }

    if let Some(level) = &level {
        local_lights.extend(level.local_lights.iter().cloned());
    }
    append_torch_weapon_local_lights(&template_files, &drawables, &mut local_lights)?;
    apply_local_lights_to_drawables(&mut drawables, &local_lights);

    let mut shell_materials = Vec::with_capacity(RUNTIME_SHELL_MATERIAL_NAMES.len());
    for material_name in RUNTIME_SHELL_MATERIAL_NAMES {
        // Material loading falls back to the `dflt` material when the requested
        // name cannot be resolved. `SetShell("red", ...)` is shipped Codex content
        // that intentionally reaches that fallback: there is no red.nam/red.tga in
        // the game archives.
        let source_name = if material_name.eq_ignore_ascii_case("red") {
            "dflt"
        } else {
            material_name
        };
        let mut material = load_model_material_plan(provider, -1, source_name, cache)?;
        material.name = (*material_name).to_owned();
        shell_materials.push(material);
    }

    let mut materials = Vec::with_capacity(material_refs.len());
    for binding in material_refs.into_values() {
        let definition = load_material_definition_stats(provider, &binding.material_name, cache)?;
        materials.push(RenderMaterialPlan {
            material_name: binding.material_name,
            implied_from_tga: definition.implied_from_tga,
            texture_names: definition.texture_names,
            pass_texture_names: definition.pass_texture_names,
            pass_count: definition.pass_count,
            from_model: binding.from_model,
            from_embedded_static: binding.from_embedded_static,
            from_level: binding.from_level,
        });
    }
    materials.sort_by_key(|material| material.material_name.to_ascii_lowercase());

    Ok(RenderScenePlan {
        scene_path: scene_blob.resolved_path,
        scene_name: scene.name,
        music_name: scene.environment.music_name,
        ambient_sound_name: scene.environment.ambient_sound_name,
        sector_sounds: scene
            .sector_sounds
            .iter()
            .map(|sound| RenderSceneSectorSoundPlan {
                sound_name: sound.sound_name.clone(),
                volume_scalar: sound.volume_scalar,
                pitch_scalar: sound.pitch_scalar,
                field_28: sound.field_28,
                sector_links: sound.sector_links.clone(),
            })
            .collect(),
        point_sounds: scene
            .point_sounds
            .iter()
            .map(|sound| RenderScenePointSoundPlan {
                sound_name: sound.sound_name.clone(),
                volume_scalar: sound.volume_scalar,
                pitch_scalar: sound.pitch_scalar,
                field_28: sound.fields_28_to_3c[0],
                position: [
                    sound.fields_28_to_3c_as_float[1],
                    sound.fields_28_to_3c_as_float[2],
                    sound.fields_28_to_3c_as_float[3],
                ],
                min_distance: sound.fields_28_to_3c_as_float[4],
                max_distance: sound.fields_28_to_3c_as_float[5],
                sector_links: sound.sector_links.clone(),
            })
            .collect(),
        primary_level_name: scene.primary_scene_name,
        lighting_level_name: scene.lighting_scene_name,
        dependencies: scene.dependencies,
        level,
        sky,
        sky_animation_name,
        sky_animation,
        visual,
        debug_camera_start,
        player_starts,
        alternate_starts,
        interest_points,
        instances,
        appended_thing_collisions: BTreeMap::new(),
        drawables,
        weapon_fx,
        actor_weapons,
        actor_ai,
        starting_items,
        local_lights,
        twinkles,
        materials,
        shell_materials,
        unique_models: unique_models.len(),
        missing_models,
        model_geometry_failures,
        missing_templates,
        embedded_static_instances,
        surface_value_instances,
    })
}

pub(crate) fn build_render_visual_plan(
    provider: &AssetProvider,
    environment: &re_formats::NsdEnvironment,
) -> RenderSceneVisualPlan {
    let settings = re_config::Settings::load_game(provider);
    let gamma = render_gamma(&settings).unwrap_or(DEFAULT_RENDER_GAMMA);
    let trilinear_filtering = settings
        .u32(re_config::RENDER, "detailFlags")
        .map_or(DEFAULT_TRILINEAR_FILTERING, |flags| {
            flags & RENDER_DETAIL_TRILINEAR_FLAG != 0
        });
    let reflections = reflections_enabled(&settings);
    let max_thing_shadows = settings
        .u32(re_config::RENDER, "maxThingShadows")
        .map(clamp_max_thing_shadows)
        .unwrap_or(DEFAULT_MAX_THING_SHADOWS);
    let max_thing_lights = settings
        .u32(re_config::RENDER, "maxThingLights")
        .map(clamp_max_thing_lights)
        .unwrap_or(DEFAULT_MAX_THING_LIGHTS);
    let model_lod_index = settings
        .u32(re_config::RENDER, "modelLODIndex")
        .filter(|index| *index <= 9)
        .unwrap_or(9);
    let model_lod =
        model_lod_preset(model_lod_index).expect("default model LOD index must have a preset");
    let shadow_detail_index = settings
        .u32(re_config::RENDER, "shadowDetailIndex")
        .filter(|index| *index <= 9)
        .unwrap_or(DEFAULT_SHADOW_DETAIL_INDEX);
    let preset = shadow_detail_preset(shadow_detail_index)
        .expect("default shadow detail index must have a preset");
    let shadow_mode = settings
        .u32(re_config::RENDER, "shadowMode")
        .unwrap_or(preset.mode);
    let shadow_detail =
        render_nonnegative_float(&settings, "shadowDetail").unwrap_or(preset.detail);
    let shadow_height =
        render_nonnegative_float(&settings, "shadowHeight").unwrap_or(preset.height);
    let shadow_max_distance =
        render_nonnegative_float(&settings, "shadowMaxDist").unwrap_or(preset.max_distance);
    let shadow_full_distance =
        render_nonnegative_float(&settings, "shadowFullDist").unwrap_or(preset.full_distance);
    let mode = environment.field_70;
    let start_or_density = sane_f32_from_bits(environment.field_80).unwrap_or(0.0);
    let end = sane_f32_from_bits(environment.field_84).unwrap_or(0.0);
    let far_clip = sane_f32_from_bits(environment.field_88).unwrap_or(0.0);
    let color_rgb = normalize_color(vec3_to_array(environment.vector_74));
    let enabled = fog_enabled(&settings)
        && matches!(mode, 1..=3)
        && color_rgb.iter().all(|value| value.is_finite())
        && match mode {
            1 => start_or_density.is_finite() && end.is_finite() && end > start_or_density,
            2 | 3 => start_or_density.is_finite() && start_or_density > 0.0,
            _ => false,
        };

    RenderSceneVisualPlan {
        gamma,
        trilinear_filtering,
        reflections,
        model_lod_index,
        model_lod_scale: render_nonnegative_float(&settings, "modelLODScale")
            .unwrap_or(model_lod.scale),
        model_lod_min_distance: render_nonnegative_float(&settings, "modelLODMinDist")
            .unwrap_or(model_lod.min_distance),
        model_lod_min: render_nonnegative_float(&settings, "modelLODMin").unwrap_or(model_lod.min),
        model_lod_max: render_nonnegative_float(&settings, "modelLODMax").unwrap_or(model_lod.max),
        shadow_detail_index,
        shadow_mode,
        max_thing_shadows,
        max_thing_lights,
        shadow_detail,
        shadow_height,
        shadow_max_distance,
        shadow_full_distance,
        fog: RenderSceneFogPlan {
            enabled,
            mode,
            color_rgb,
            start_or_density,
            end,
            far_clip,
            raw_flags: environment.field_8c,
        },
    }
}

/// A fractional render setting that may not be negative.
pub(crate) fn render_nonnegative_float(settings: &re_config::Settings, key: &str) -> Option<f32> {
    settings
        .float(re_config::RENDER, key)
        .filter(|value| value.is_finite() && *value >= 0.0)
}

pub(crate) fn sane_f32_from_bits(bits: u32) -> Option<f32> {
    let value = f32::from_bits(bits);
    value.is_finite().then_some(value)
}

pub(crate) fn normalize_color(mut color_rgb: [f32; 3]) -> [f32; 3] {
    let scale = if color_rgb.iter().any(|value| value.abs() > 1.0) {
        1.0 / 255.0
    } else {
        1.0
    };
    for component in &mut color_rgb {
        *component = (*component * scale).clamp(0.0, 1.0);
    }
    color_rgb
}

pub(crate) fn non_empty_string(value: String) -> Option<String> {
    let value = value.trim_end_matches('\0').trim().to_owned();
    (!value.is_empty()).then_some(value)
}

pub(crate) fn first_thing_frame_position(thing: &re_formats::NsdThing) -> Option<[f32; 3]> {
    thing
        .frames
        .first()
        .map(|frame| [frame.position.x, frame.position.y, frame.position.z])
        .or_else(|| first_thing_template_record_vec3(thing, 2))
}

pub(crate) fn first_thing_frame_aux_vector(thing: &re_formats::NsdThing) -> Option<[f32; 3]> {
    thing
        .frames
        .first()
        .map(|frame| [frame.aux_vector.x, frame.aux_vector.y, frame.aux_vector.z])
        .or_else(|| first_thing_template_record_vec3(thing, 1))
}

pub(crate) fn dot3(left: [f32; 3], right: [f32; 3]) -> f32 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

pub(crate) fn distance_between(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

pub(crate) fn raw_u32(raw: &[u8; 0x48], offset: usize) -> u32 {
    u32::from_le_bytes(raw[offset..offset + 4].try_into().expect("valid light u32"))
}

pub(crate) fn raw_f32(raw: &[u8; 0x48], offset: usize) -> f32 {
    f32::from_le_bytes(raw[offset..offset + 4].try_into().expect("valid light f32"))
}

pub(crate) fn rgb_to_unit(rgb: [f32; 3]) -> [f32; 3] {
    [
        (rgb[0] / 255.0).clamp(0.0, 4.0),
        (rgb[1] / 255.0).clamp(0.0, 4.0),
        (rgb[2] / 255.0).clamp(0.0, 4.0),
    ]
}

pub(crate) fn normalized_direction_or_default(direction: [f32; 3]) -> [f32; 3] {
    let length_squared =
        direction[0] * direction[0] + direction[1] * direction[1] + direction[2] * direction[2];
    if !length_squared.is_finite() || length_squared <= f32::EPSILON {
        return [0.0, 0.0, -1.0];
    }
    let inv_length = 1.0 / length_squared.sqrt();
    [
        direction[0] * inv_length,
        direction[1] * inv_length,
        direction[2] * inv_length,
    ]
}

pub(crate) fn build_embedded_static_runtime(
    model_name: &str,
    model: &NsdStaticModel,
    saved_surface_colors: &[u32],
) -> Result<RenderModelInstanceRuntime, DataError> {
    let expected_surface_color_count = compute_static_group_vertex_count(model)?;
    let saved_surface_color_count = saved_surface_colors.len() as u32;
    let has_saved_surface_table = !saved_surface_colors.is_empty();
    let mut runtime = RenderModelInstanceRuntime {
        model_name: model_name.to_owned(),
        model_flags: model.flags,
        allocation_size: 0,
        duplicates_lod_face_indices: false,
        has_saved_surface_table,
        surface_color_count_matches_group_vertices: !has_saved_surface_table
            || saved_surface_color_count == expected_surface_color_count,
        expected_surface_color_count,
        saved_surface_color_count,
        surface_color_span_range_errors: 0,
        saved_surface_colors: saved_surface_colors.to_vec(),
        surfaces: Vec::with_capacity(model.groups.len()),
    };

    let mut first_color = 0u32;
    for (group_index, group) in model.groups.iter().enumerate() {
        validate_static_group_ranges(model, group)?;
        let vertex_count = u32::from(group.num_vertices);
        let has_saved_colors = if runtime.has_saved_surface_table {
            let has_span = first_color <= runtime.saved_surface_color_count
                && vertex_count <= runtime.saved_surface_color_count - first_color;
            if !has_span {
                runtime.surface_color_span_range_errors += 1;
            }
            has_span
        } else {
            false
        };
        runtime.surfaces.push(RenderModelInstanceSurface {
            group_index: checked_u32(group_index, "embedded static group index")?,
            material_id: group.material_id,
            material_name: static_material_name_for_group(model, group),
            mesh_index: u32::from(group.mesh_num),
            mesh_name: None,
            first_vertex: group.first_vertex,
            vertex_count,
            min_vertex_count: u32::from(group.min_vertices),
            first_face: group.first_face,
            face_count: u32::from(group.num_faces),
            first_color,
            color_count: vertex_count,
            has_saved_colors,
            group_flags: group.flags,
            state_flags: 0,
            bone_index: group.bone_num,
        });
        first_color = first_color.checked_add(vertex_count).ok_or_else(|| {
            DataError::RenderScene("embedded static surface color count overflow".into())
        })?;
    }
    Ok(runtime)
}

pub(crate) fn validate_static_group_ranges(
    model: &NsdStaticModel,
    group: &re_formats::NsdStaticGroup,
) -> Result<(), DataError> {
    let first_vertex = group.first_vertex as usize;
    let vertex_count = usize::from(group.num_vertices);
    let first_face = group.first_face as usize;
    let face_count = usize::from(group.num_faces);
    if first_vertex > model.vertices.len()
        || vertex_count > model.vertices.len().saturating_sub(first_vertex)
        || first_face > model.faces.len()
        || face_count > model.faces.len().saturating_sub(first_face)
    {
        return Err(DataError::RenderScene(format!(
            "embedded static model marker {} has invalid group range",
            model.marker
        )));
    }
    Ok(())
}

pub(crate) fn contains_token_case_insensitive(value: &str, token: &str) -> bool {
    value.to_ascii_lowercase().contains(token)
}

pub(crate) fn is_non_negative_index(raw: u32) -> bool {
    raw <= 0x7fff_ffff
}

pub(crate) fn checked_u32(value: usize, label: &str) -> Result<u32, DataError> {
    u32::try_from(value)
        .map_err(|_| DataError::RenderScene(format!("{label} exceeds u32 range: {value}")))
}

pub(crate) fn checked_u16(value: usize, label: &str) -> Result<u16, DataError> {
    u16::try_from(value)
        .map_err(|_| DataError::RenderScene(format!("{label} exceeds u16 range: {value}")))
}

impl RenderSceneBuildCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ai_class(&mut self, provider: &AssetProvider, class_name: &str) -> Option<AiClass> {
        let key = class_name.to_ascii_lowercase();
        if !self.ai_classes.contains_key(&key) {
            let path = re_core::path::with_extension(class_name, ".nai");
            let loaded = provider
                .open(&path, AssetClass::Ai)
                .ok()
                .map(|blob| parse_nai(blob.resolved_path, &blob.bytes));
            self.ai_classes.insert(key.clone(), loaded);
        }
        self.ai_classes.get(&key).cloned().flatten()
    }
}
