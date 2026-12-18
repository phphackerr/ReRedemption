//! Assemble an initial world from the level, scene layers and running simulation.
use super::*;
use crate::AssetClass;
use re_save::nsw::{ActorState, ObjectRecord, SceneLayer, WorldWriter};

pub(super) fn save_world(
    runtime: &GameRuntime,
    current: usize,
    previous: Option<&Vec<u8>>,
    provider: &crate::AssetProvider,
    plan: &re_scene::RenderScenePlan,
    ids: &mut BTreeMap<u32, i32>,
) -> Result<Vec<u8>> {
    let bytes = if let Some(old) = previous {
        old.clone()
    } else {
        build(runtime, provider, plan, current)?
    };
    dynamic::finish(runtime, plan, current, &bytes, ids)
}

fn build(
    runtime: &GameRuntime,
    provider: &crate::AssetProvider,
    plan: &re_scene::RenderScenePlan,
    current: usize,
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

    let paths: Vec<_> = runtime
        .sessions
        .iter()
        .map(|s| s.scene_path.as_str())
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
    let mut writer = WorldWriter::new(&nil, &scenes, &paths, current, &links)?;
    let mut sessions: Vec<_> = runtime.sessions.iter().map(|s| s.session.clone()).collect();

    for (&guid, thing) in runtime.world_state.things.iter().rev() {
        if runtime.dynamic_things.contains(&guid)
            || !thing.in_world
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
        let sector = plan
            .level
            .as_ref()
            .and_then(|l| re_scene::containing_sector_index(&l.sector_topology, pos, None));
        let mut matrix = re_scene::animation::mat34_from_euler_degrees(angles);
        matrix[9..].copy_from_slice(&pos);

        let motion = instance
            .drawable_index
            .and_then(|i| plan.drawables.get(i as usize))
            .and_then(|d| d.motion_set.as_ref())
            .and_then(|m| m.motions.first())
            .map(|m| m.animation_name.as_str())
            .filter(|s| !s.is_empty());
        let model = instance
            .model_name
            .as_deref()
            .filter(|s| !s.is_empty() && instance.model_loaded);
        let actor = runtime.world_state.actors.get(&guid).map(|a| ActorState {
            flags: a.flags,
            flags2: a.flags2,
            stats: std::array::from_fn(|n| a.stat_bits.get(&(n as i32)).copied().unwrap_or(0)),
            base_stats: std::array::from_fn(|n| {
                a.base_stat_bits.get(&(n as i32)).copied().unwrap_or(0)
            }),
        });
        let script = scripts::capture(&mut sessions[layer], id, Some(source));
        let unarmed = runtime.actor_unarmed_weapon_record(guid);
        writer.push(ObjectRecord {
            name: &name,
            description: instance.display_name_key.as_deref(),
            kind,
            guid: id,
            layer: if layer == 0 && runtime.sessions.len() > 1 {
                SceneLayer::Base
            } else {
                SceneLayer::Location
            },
            scene_path: paths[layer],
            source: Some(source),
            index,
            sector,
            matrix,
            flags: thing.flags,
            expires_at: thing.expire_time_ms as u32,
            physics_flags: thing.physics_flags,
            collision: instance.collide_type,
            radius: instance.collide_radius_bits,
            height: instance.collide_height_bits,
            model,
            motion,
            render_flags: thing.render_flags,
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
            item_category: thing.item_category,
            item_subtype: thing.item_subtype,
            charges: thing.item_charges,
        })?;
    }
    Ok(writer.finish(&[], &[]))
}
