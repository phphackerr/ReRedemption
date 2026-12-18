//! Keep saved object identities separate from session-local handles.
use super::*;
use nsw::{ActorState, ObjectRecord, SceneLayer, WorldWriter};
pub(super) fn finish(
    runtime: &GameRuntime,
    plan: &re_scene::RenderScenePlan,
    current: usize,
    bytes: &[u8],
    ids: &mut BTreeMap<u32, i32>,
) -> Result<Vec<u8>> {
    let mut world = nsw::parse_nsw(bytes, current)?;
    let inventory: BTreeSet<_> = runtime
        .world_state
        .actors
        .values()
        .flat_map(|a| a.inventory.iter().copied())
        .collect();
    let removed: BTreeSet<_> = ids
        .iter()
        .filter_map(|(&guid, id)| {
            (!runtime
                .world_state
                .things
                .get(id)
                .is_some_and(|t| t.in_world && !inventory.contains(id)))
            .then_some(guid)
        })
        .collect();
    let mut added = BTreeMap::new();
    let mut kinds = BTreeMap::new();
    for (&id, t) in &runtime.world_state.things {
        if !runtime.dynamic_things.contains(&id)
            || !t.in_world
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
    scripts::refresh(runtime, &mut world, ids, &added, &removed);
    let timers = std::mem::take(&mut world.timers);
    let captures = std::mem::take(&mut world.captures);
    let mut writer = WorldWriter::resume(world, &removed)?;
    for (&guid, &id) in &added {
        let t = &runtime.world_state.things[&id];
        let name = runtime
            .thing_template_name(id)
            .context("Missing dynamic template")?;
        let pos = runtime.thing_position(id).unwrap_or_default();
        let mut matrix = re_scene::animation::mat34_from_euler_degrees(
            runtime.thing_orientation(id).unwrap_or_default(),
        );
        matrix[9..].copy_from_slice(&pos);
        let sector = plan
            .level
            .as_ref()
            .and_then(|l| re_scene::containing_sector_index(&l.sector_topology, pos, None));
        let instance = plan.instances.iter().find(|i| i.thing_guid == id as u32);
        let motion = instance
            .and_then(|i| i.drawable_index)
            .and_then(|i| plan.drawables.get(i as usize))
            .and_then(|d| d.motion_set.as_ref())
            .and_then(|m| m.motions.first())
            .map(|m| m.animation_name.as_str())
            .filter(|s| !s.is_empty());
        let actor = runtime.world_state.actors.get(&id).map(|a| ActorState {
            flags: a.flags,
            flags2: a.flags2,
            stats: std::array::from_fn(|n| a.stat_bits.get(&(n as i32)).copied().unwrap_or(0)),
            base_stats: std::array::from_fn(|n| {
                a.base_stat_bits.get(&(n as i32)).copied().unwrap_or(0)
            }),
        });
        let script = runtime.sessions.iter().find_map(|s| {
            if s.session
                .scene_runtime
                .instances
                .iter()
                .any(|i| i.binding.thing_handle == id as u32)
            {
                scripts::capture(&mut s.session.clone(), id as u32, None)
            } else {
                None
            }
        });
        let model = runtime.resolve_optional_string_handle(t.model_name);
        let unarmed = runtime.actor_unarmed_weapon_record(id);
        writer.push(ObjectRecord {
            name: &name,
            description: instance.and_then(|i| i.display_name_key.as_deref()),
            kind: kinds[&id],
            guid,
            layer: SceneLayer::Dynamic,
            scene_path: "",
            source: None,
            index: 0,
            sector,
            matrix,
            flags: t.flags,
            expires_at: t.expire_time_ms as u32,
            physics_flags: t.physics_flags,
            collision: t.collide_type,
            radius: t.collide_radius_bits,
            height: t.collide_height_bits,
            model: model
                .as_deref()
                .or_else(|| instance.and_then(|i| i.model_name.as_deref())),
            motion,
            render_flags: t.render_flags,
            script,
            actor,
            unarmed: unarmed.as_ref().map(|(guid, name)| (*guid, name.as_str())),
            equipped: runtime.actor_equipped_guids(id),
            override_weapon: runtime.actor_override_weapon_record(id),
            shape: runtime.actor_shape_record(id),
            inventory: party::inventory_updates(runtime, id)?,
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
            item_category: t.item_category,
            item_subtype: t.item_subtype,
            charges: t.item_charges,
        })?;
    }
    ids.retain(|guid, _| !removed.contains(guid));
    ids.extend(added);
    restore_world::update(runtime, plan, &mut writer, ids);
    Ok(writer.finish(&timers, &captures))
}
