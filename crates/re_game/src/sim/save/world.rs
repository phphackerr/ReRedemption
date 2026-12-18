//! Assemble an initial world from the level, scene layers and running simulation.
use super::*;
use crate::AssetClass;
use re_save::nsw::{ActorState, ObjectRecord, SceneLayer, WorldWriter};

/// The records of a scene's thing that say how it is turned, where it is and in which sector.
const SCENE_ANGLES: u32 = 0x01;
const SCENE_PLACE: u32 = 0x02;
const SCENE_SECTOR: u32 = 0x03;

/// The flag of a clip that has come to its end and stays there.
const CLIP_STOPPED: u32 = 0x1000;

pub(super) fn save_world(
    runtime: &GameRuntime,
    location: (usize, &re_save::campaign::Location),
    previous: Option<&Vec<u8>>,
    provider: &crate::AssetProvider,
    plan: &re_scene::RenderScenePlan,
    ids: &mut BTreeMap<u32, i32>,
    next_script: &mut u32,
    make: MakeThing,
) -> Result<Vec<u8>> {
    let bytes = if let Some(old) = previous {
        old.clone()
    } else {
        build(runtime, provider, plan, location, next_script, make)?
    };
    dynamic::finish(runtime, plan, location.0, &bytes, ids, next_script, make)
}

/// The key of the text that describes a thing, as scripts last set it.
pub(super) fn description_key(runtime: &GameRuntime, id: i32) -> Option<&str> {
    runtime
        .sessions
        .iter()
        .find_map(|s| s.session.script_runtime.host().thing_description_key(id))
}

/// The flags of an item, as far as they are known.
pub(super) fn item_flags(runtime: &GameRuntime, id: i32) -> Option<u32> {
    let flags = runtime.world_state.item_flags.get(&id)?;
    Some(*flags as u32)
}

/// The clip a thing stays at the end of, if it does, as far as its motion set is known.
pub(super) fn pose(
    runtime: &GameRuntime,
    plan: &re_scene::RenderScenePlan,
    id: i32,
) -> Option<Option<(String, u32)>> {
    let thing = runtime.world_state.things.get(&id)?;
    if let Some(held) = runtime.held_poses.get(&id)
        && !restore_world::has_moved(runtime, id)
    {
        return Some(Some(held.clone()));
    }
    let instance = plan.instances.iter().find(|i| i.thing_guid == id as u32)?;
    let drawable = plan.drawables.get(instance.drawable_index? as usize)?;
    let motions = &drawable.motion_set.as_ref()?.motions;
    Some(
        thing
            .action
            .or(thing.motion)
            .and_then(|state| re_scene::codex_motion_mode_name(state.motion_set_mode))
            .and_then(|mode| {
                motions
                    .iter()
                    .find(|motion| re_scene::motion_mode_matches(&motion.mode, &mode))
            })
            .filter(|motion| motion.flags & re_formats::MOTION_END_PAUSE != 0)
            .map(|motion| (motion.animation_name.clone(), motion.flags | CLIP_STOPPED)),
    )
}

/// What the scene's last record of a kind says of a thing.
fn scene_record(thing: &re_formats::NsdThing, kind: u32) -> Option<&[u8]> {
    let mut records = thing.template_records.iter().rev();
    let record = records.find(|record| record.record_type == kind)?;
    Some(&record.payload)
}

/// How the scene places a thing.
fn scene_matrix(thing: &re_formats::NsdThing) -> Option<[f32; 12]> {
    let vector = |kind| {
        let bytes = scene_record(thing, kind)?.first_chunk::<12>()?;
        Some(std::array::from_fn::<_, 3, _>(|i| {
            f32::from_le_bytes(std::array::from_fn(|byte| bytes[i * 4 + byte]))
        }))
    };
    let angles = vector(SCENE_ANGLES).unwrap_or_default();
    let mut matrix = re_scene::animation::thing_matrix_from_degrees(angles);
    matrix[9..].copy_from_slice(&vector(SCENE_PLACE)?);
    Some(matrix)
}

/// The sector the scene puts a thing in.
fn scene_sector(thing: &re_formats::NsdThing) -> Option<u32> {
    let bytes = scene_record(thing, SCENE_SECTOR)?.first_chunk()?;
    Some(u32::from_le_bytes(*bytes))
}

fn build(
    runtime: &GameRuntime,
    provider: &crate::AssetProvider,
    plan: &re_scene::RenderScenePlan,
    (current, location): (usize, &re_save::campaign::Location),
    next_script: &mut u32,
    make: MakeThing,
) -> Result<Vec<u8>> {
    let level = plan.level.as_ref().context("Missing level for NSW")?;
    let blob = provider.open(
        re_core::path::with_extension(&level.level_name, ".nil"),
        AssetClass::Level,
    )?;
    let nil = re_formats::parse_nil(&blob.resolved_path, &blob.bytes)?;
    let mut scenes = Vec::new();
    for layer in &runtime.sessions {
        let blob = provider.open(&layer.scene_path, AssetClass::Scene)?;
        scenes.push(re_formats::parse_nsd(&blob.resolved_path, &blob.bytes)?);
    }

    // The base scene goes by the name of the level, the other as the location names it.
    let level_name = location.level.text();
    let base_name = format!("{}.NSD", re_core::path::asset_stem(&level_name));
    let scene_name = location.scene.text();
    let names: Vec<_> = runtime
        .sessions
        .iter()
        .map(|s| {
            let path = s.scene_path.rsplit(['/', '\\']).next().unwrap_or_default();
            [base_name.as_str(), scene_name.as_str()]
                .into_iter()
                .find(|name| name.eq_ignore_ascii_case(path))
                .unwrap_or(path)
        })
        .collect();
    let mut links = vec![Vec::new(); nil.sectors.len()];
    for instance in &plan.instances {
        if instance.thing_type != Some(3)
            || !runtime
                .world_state
                .things
                .get(&(instance.thing_guid as i32))
                .is_some_and(|t| t.in_world)
        {
            continue;
        }
        for &sector in &instance.sector_links {
            if let Some(list) = links.get_mut(sector as usize) {
                list.push(instance.thing_guid);
            }
        }
    }
    let mut writer = WorldWriter::new(&nil, &scenes, &names, current, &links, make)?;
    let mut sessions: Vec<_> = runtime.sessions.iter().map(|s| s.session.clone()).collect();

    for (&guid, thing) in runtime.world_state.things.iter().rev() {
        if runtime.dynamic_things.contains(&guid)
            || !thing.in_world
            || !thing.is_saved()
            || guid <= 0
            || party::travels_with_party(runtime, guid)
        {
            continue;
        }
        let Some(name) = runtime.thing_template_name(guid) else {
            continue;
        };
        let Some(kind @ (0 | 1 | 2 | 3 | 5 | 6 | 7 | 8)) =
            runtime.thing_game_types.get(&guid).copied()
        else {
            continue;
        };
        let Some((layer, session)) = runtime
            .sessions
            .iter()
            .enumerate()
            .find(|(_, s)| s.frame_positions.contains_key(&(guid as u32)))
        else {
            continue;
        };
        let Some(index) = session
            .thing_guids
            .index(guid as u32)
            .and_then(|index| index.checked_sub(session.thing_index_offset))
        else {
            continue;
        };

        let instance = plan
            .instances
            .iter()
            .find(|t| t.thing_guid == guid as u32)
            .context("Missing scene instance")?;
        let source = scenes[layer]
            .things
            .get(index)
            .context("Missing scene definition")?;
        let id = instance.thing_guid;
        let pos = runtime
            .thing_position(id as i32)
            .or(instance.first_frame_position)
            .unwrap_or_default();
        let angles = runtime.thing_orientation(id as i32).unwrap_or_default();
        let start = scene_sector(source);
        let sector = match start {
            Some(_) if instance.first_frame_position == Some(pos) => start,
            _ => plan
                .level
                .as_ref()
                .and_then(|l| re_scene::containing_sector_index(&l.sector_topology, pos, start)),
        };
        let mut matrix = re_scene::animation::thing_matrix_from_degrees(angles);
        matrix[9..].copy_from_slice(&pos);

        let look = party::look(runtime, guid);
        let model = look.model.as_deref().or(instance
            .model_name
            .as_deref()
            .filter(|s| !s.is_empty() && instance.model_loaded));
        let actor = runtime.world_state.actors.get(&guid).map(|a| ActorState {
            flags: a.flags,
            flags2: a.flags2,
            stats: std::array::from_fn(|n| a.stat_bits.get(&(n as i32)).copied().unwrap_or(0)),
            base_stats: std::array::from_fn(|n| {
                a.base_stat_bits.get(&(n as i32)).copied().unwrap_or(0)
            }),
        });
        let script = scripts::capture(&mut sessions[layer], id, Some(source), next_script);
        let unarmed = runtime.actor_unarmed_weapon_record(guid);
        writer.push(ObjectRecord {
            name: &name,
            description: description_key(runtime, guid).or(instance.display_name_key.as_deref()),
            kind,
            guid: id,
            layer: if layer == 0 && nsw::is_base_scene(&nil, names[0]) {
                SceneLayer::Base
            } else {
                SceneLayer::Location
            },
            scene_name: names[layer],
            source: Some(source),
            index,
            sector,
            matrix,
            placed: scene_matrix(source).unwrap_or(matrix),
            path: runtime.thing_path(layer, guid),
            flags: thing.flags,
            expires_at: thing.expire_time_ms as u32,
            fall_flags: (thing.physics_flags != 0).then_some(thing.physics_flags),
            collision: instance.collide_type,
            radius: instance.collide_radius_bits,
            height: instance.collide_height_bits,
            model,
            motion_set: look.motion_set.as_deref(),
            item_flags: item_flags(runtime, guid),
            item: runtime.item_state(guid),
            render_flags: thing.render_flags,
            bounds: instance
                .drawable_index
                .and_then(|i| plan.drawables.get(i as usize))
                .and_then(|drawable| drawable.model_bounds),
            pose: pose(runtime, plan, guid).flatten(),
            script,
            actor,
            unarmed: unarmed.as_ref().map(|(guid, name)| (*guid, name.as_str())),
            equipped: runtime.actor_equipped_guids(guid),
            override_weapon: runtime.actor_override_weapon_record(guid),
            shape: runtime.actor_shape_record(guid),
            inventory: party::inventory_updates(runtime, guid)?,
            effects: runtime.saved_effects(guid),
            experience: party::experience(runtime, guid),
            traits: runtime
                .world_state
                .actors
                .contains_key(&guid)
                .then(|| runtime.actor_traits(guid)),
            player: runtime.player_traits(guid),
            container_flags: thing.container_flags,
            container_health: thing.container_health_bits,
            charges: thing.item_charges,
        })?;
    }
    Ok(writer.finish(&[], &[]))
}
