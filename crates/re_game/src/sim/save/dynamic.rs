//! Keep saved object identities separate from session-local handles.
use super::origins::{Origins, thing_matrix};
use super::world::{description_key, pose};
use super::*;
use nsw::{ActorState, ObjectRecord, SceneLayer, WorldWriter};
pub(super) fn finish(
    runtime: &GameRuntime,
    plan: &re_scene::RenderScenePlan,
    current: usize,
    bytes: &[u8],
    ids: &mut BTreeMap<u32, i32>,
    next_script: &mut u32,
    make: MakeThing,
    origins: &Origins,
) -> Result<Vec<u8>> {
    let mut world = nsw::parse_nsw(bytes, current)?;
    let inventory: BTreeSet<_> = runtime
        .world_state
        .actors
        .values()
        .flat_map(|a| a.inventory.iter().copied().chain(a.held_item_guid))
        .collect();
    let is_here = |id: &i32| {
        runtime
            .world_state
            .things
            .get(id)
            .is_some_and(|t| t.in_world && t.is_saved() && !inventory.contains(id))
    };
    let mut removed: BTreeSet<_> = ids
        .iter()
        .filter_map(|(&guid, id)| (!is_here(id)).then_some(guid))
        .collect();
    // What the scene had and someone has since taken, or that is gone, is no longer of it.
    removed.extend(
        world
            .objects
            .iter()
            .filter(|obj| obj.layer != SceneLayer::Dynamic)
            .filter(|obj| restore_world::resolve(runtime, obj).is_some_and(|(_, id)| !is_here(&id)))
            .map(|obj| obj.guid),
    );
    // An item carried here and put down is not of the scene, unless its record is kept.
    let of_scene: BTreeSet<i32> = world
        .objects
        .iter()
        .filter_map(|obj| restore_world::resolve(runtime, obj))
        .map(|(_, id)| id)
        .collect();
    let mut added = BTreeMap::new();
    let mut kinds = BTreeMap::new();
    for (&id, t) in &runtime.world_state.things {
        let put_down = matches!(runtime.thing_game_types.get(&id), Some(1 | 5 | 6))
            && id > 0
            && !of_scene.contains(&id);
        if !(runtime.dynamic_things.contains(&id) || put_down)
            || !t.in_world
            || !t.is_saved()
            || inventory.contains(&id)
            || ids.values().any(|&v| v == id)
            || runtime.world_state.players.contains_key(&id)
            || runtime.thing_template_name(id).is_none()
        {
            continue;
        }
        use crate::RuntimeThingKind::*;
        let kind = match t.kind {
            _ if runtime.world_state.actors.contains_key(&id) => 0,
            Thing => match runtime
                .sessions
                .iter()
                .find_map(|s| s.session.script_runtime.host().thing_template_metadata(id))
                .and_then(|m| m.thing_type)
            {
                Some(kind @ (0 | 1 | 2 | 5 | 6 | 8)) => kind,
                _ => continue,
            },
            Actor => 0,
            Item => 1,
            Prop => 2,
            Weapon => 5,
            Armor => 6,
            _ => continue,
        };
        kinds.insert(id, kind);
        added.insert(u32::try_from(id).context("Invalid dynamic guid")?, id);
    }
    let mut made = scripts::refresh(runtime, &mut world, ids, &added, &removed, next_script);
    let timers = std::mem::take(&mut world.timers);
    let captures = std::mem::take(&mut world.captures);
    let mut writer = WorldWriter::resume(world, &removed, make)?;
    for (&guid, &id) in &added {
        let t = &runtime.world_state.things[&id];
        let name = runtime
            .thing_template_name(id)
            .context("Missing dynamic template")?;
        let pos = runtime.thing_position(id).unwrap_or_default();
        let matrix = thing_matrix(pos, runtime.thing_orientation(id).unwrap_or_default());
        let sector = plan
            .level
            .as_ref()
            .and_then(|l| re_scene::containing_sector_index(&l.sector_topology, pos, None));
        let instance = plan.instances.iter().find(|i| i.thing_guid == id as u32);
        let actor = runtime.world_state.actors.get(&id).map(|a| ActorState {
            flags: a.flags,
            flags2: a.flags2,
            stats: std::array::from_fn(|n| a.stat_bits.get(&(n as i32)).copied().unwrap_or(0)),
            base_stats: std::array::from_fn(|n| {
                a.base_stat_bits.get(&(n as i32)).copied().unwrap_or(0)
            }),
        });
        let look = party::look(runtime, id);
        let unarmed = runtime.actor_unarmed_weapon_record(id);
        writer.push(ObjectRecord {
            name: &name,
            description: description_key(runtime, id),
            kind: kinds[&id],
            guid,
            layer: SceneLayer::Dynamic,
            scene_name: "",
            source: None,
            index: 0,
            sector,
            matrix,
            placed: origins.first_place(id).unwrap_or(matrix),
            path: runtime.thing_path(0, id),
            flags: t.flags,
            expires_at: t.expire_time_ms as u32,
            fall_flags: (t.physics_flags != 0).then_some(t.physics_flags),
            collision: t.collide_type,
            radius: t.collide_radius_bits,
            height: t.collide_height_bits,
            model: look
                .model
                .as_deref()
                .or_else(|| instance.and_then(|i| i.model_name.as_deref())),
            motion_set: look.motion_set.as_deref(),
            item_flags: super::world::item_flags(runtime, id),
            item: runtime.item_state(id),
            render_flags: t.render_flags,
            bounds: instance
                .and_then(|i| i.drawable_index)
                .and_then(|i| plan.drawables.get(i as usize))
                .and_then(|drawable| drawable.model_bounds),
            pose: pose(runtime, plan, id).flatten(),
            script: made.remove(&guid),
            actor,
            unarmed: unarmed.as_ref().map(|(guid, name)| (*guid, name.as_str())),
            equipped: runtime.actor_equipped_guids(id),
            override_weapon: runtime.actor_override_weapon_record(id),
            shape: runtime.actor_shape_record(id),
            inventory: party::inventory_updates(runtime, id, origins)?,
            effects: runtime.saved_effects(id),
            experience: None,
            traits: runtime
                .world_state
                .actors
                .contains_key(&id)
                .then(|| runtime.actor_traits(id)),
            player: None,
            container_flags: t.container_flags,
            container_health: t.container_health_bits,
            charges: t.item_charges,
        })?;
    }
    ids.retain(|guid, _| !removed.contains(guid));
    ids.extend(added);
    restore_world::update(runtime, plan, &mut writer, ids, origins);
    writer.number_scripts(next_script);
    Ok(writer.finish(&timers, &captures))
}
