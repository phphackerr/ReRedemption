//! Relate scene instances to world records using the layer, local index and template.
use super::*;
use re_save::nsw::{self, SceneLayer, WorldObject};

pub(super) fn resolve(runtime: &GameRuntime, obj: &WorldObject) -> Option<(usize, i32)> {
    let layer = match obj.layer {
        SceneLayer::Dynamic => return runtime.saved_spawns.get(&obj.guid).map(|&id| (0, id)),
        SceneLayer::Base => 0,
        SceneLayer::Location => runtime.sessions.len().checked_sub(1)?,
    };
    let session = runtime.sessions.get(layer)?;
    let id = i32::try_from(
        session
            .thing_guids
            .guid(session.thing_index_offset.checked_add(obj.index)?),
    )
    .ok()?;
    runtime
        .thing_template_name(id)?
        .eq_ignore_ascii_case(&obj.name)
        .then_some((layer, id))
}

pub(super) fn restore(runtime: &mut GameRuntime, b: &[u8], current: usize) -> Result<()> {
    let world = nsw::parse_nsw(b, current)?;
    for obj in world
        .objects
        .iter()
        .filter(|o| o.layer == SceneLayer::Dynamic)
    {
        if runtime.saved_spawns.contains_key(&obj.guid) {
            continue;
        }
        if let Some(id) = runtime.dynamic_things.iter().copied().find(|id| {
            !runtime.saved_spawns.values().any(|v| v == id)
                && runtime
                    .world_state
                    .things
                    .get(id)
                    .is_some_and(|t| t.in_world)
                && runtime
                    .thing_template_name(*id)
                    .is_some_and(|name| name.eq_ignore_ascii_case(&obj.name))
                && runtime.thing_position(*id) == Some(obj.position)
        }) {
            runtime.saved_spawns.insert(obj.guid, id);
            continue;
        }
        // The thing is made again with the guid it was saved with. An actor's unarmed weapon is
        // made just before it.
        let first = obj
            .unarmed
            .filter(|weapon| weapon.checked_add(1) == Some(obj.guid))
            .unwrap_or(obj.guid);
        let counter = runtime.thing_guid_counter().cloned();
        let after = counter.as_ref().map(|counter| {
            let after = counter.next().max(obj.guid.saturating_add(1));
            counter.set(first);
            after
        });
        let report = runtime.spawn_unowned_nex_thing(
            runtime.current_player_guid(),
            &obj.name,
            obj.position,
            [0.; 3],
        );
        if let (Some(counter), Some(after)) = (&counter, after) {
            counter.set(counter.next().max(after));
        }
        if let Some(id) = report.projectile_guid {
            if let Some(metadata) = runtime.sessions[0]
                .session
                .script_runtime
                .host()
                .thing_template_metadata(id)
            {
                runtime.seed_thing_template_metadata(id, metadata);
            }
            runtime
                .world_state
                .seed_thing_kind(id, runtime_kind_for_thing_type(obj.kind));
            runtime.thing_game_types.insert(id, obj.kind);
            runtime.saved_spawns.insert(obj.guid, id);
            runtime.initial_render_updates.extend(report.render_updates);
            if let Some(script) = &obj.script {
                runtime.sessions[0]
                    .session
                    .instantiate_template_thing_script(&script.class_name, id as u32);
            } else {
                runtime.instantiate_spawned_template_script(0, id);
            }
        }
    }
    let objects: Vec<_> = world
        .objects
        .iter()
        .filter_map(|obj| resolve(runtime, obj).map(|(layer, id)| (layer, id, obj)))
        .collect();
    let present: BTreeSet<_> = objects.iter().map(|(_, id, _)| *id).collect();
    // A player of the scene who joined the party travels with it, not with the location.
    let party: Vec<String> = runtime
        .world_state
        .party_player_guids
        .iter()
        .filter_map(|&id| runtime.thing_template_name(id))
        .collect();
    let mut missing = Vec::new();
    for (layer, session) in runtime.sessions.iter().enumerate() {
        for &handle in session.frame_positions.keys() {
            let id = handle as i32;
            if runtime.thing_game_types.get(&id) == Some(&7)
                && !runtime.world_state.party_player_guids.contains(&id)
                && runtime
                    .world_state
                    .things
                    .get(&id)
                    .is_some_and(|t| t.in_world)
                && runtime
                    .thing_template_name(id)
                    .is_some_and(|name| party.iter().any(|p| p.eq_ignore_ascii_case(&name)))
            {
                missing.push((layer, id));
            }
        }
    }
    // Missing scene items may have been collected or destroyed.
    if world.has_complete_scene(present.len()) {
        for (layer, session) in runtime.sessions.iter().enumerate() {
            for &handle in session.frame_positions.keys() {
                let id = handle as i32;
                if !present.contains(&id)
                    && !runtime.world_state.players.contains_key(&id)
                    && matches!(runtime.thing_game_types.get(&id), Some(0..=3 | 5 | 6 | 8))
                    && runtime
                        .world_state
                        .things
                        .get(&id)
                        .is_some_and(|t| t.in_world)
                {
                    missing.push((layer, id));
                }
            }
        }
    }
    for (layer, id) in missing {
        runtime.mark_thing_removed(id);
        if let Some(update) =
            thing_hidden_render_update_for_session(&runtime.sessions[layer], id, true)
        {
            runtime.initial_render_updates.push(update);
        }
    }

    for (layer, id, obj) in objects {
        let pos = obj.position;
        let flags = obj.flags;
        let render = obj.render_flags.unwrap_or_else(|| {
            runtime
                .world_state
                .things
                .get(&id)
                .map_or(0, |t| t.render_flags)
        });
        if let Some(thing) = runtime.world_state.things.get_mut(&id) {
            thing.flags = flags;
            thing.render_flags = render;
        }
        // A script may have taken a thing's shape from it until its scene comes.
        let (kind, radius, height) = obj.collision;
        runtime
            .world_state
            .seed_thing_collision_profile(id, kind, radius, height);
        runtime.seed_thing_collision_profile(id, kind, radius, height);
        if let Some((flags, health)) = obj.container {
            runtime
                .world_state
                .seed_container_profile(id, flags, health);
        }
        runtime.seed_thing_flags(id, flags);
        runtime.seed_thing_expire_time(id, obj.expires_at as i32);
        runtime.seed_thing_render_flags(id, render);
        if let Some(update) = thing_hidden_render_update_for_session(
            &runtime.sessions[layer],
            id,
            render & THING_RENDERFLAG_DONTRENDER != 0,
        ) {
            runtime.initial_render_updates.push(update);
        }

        for session in &mut runtime.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_thing_description_id(id, &obj.description);
        }
        restore_look(runtime, layer, id, &obj.look);
        if let Some(flags) = obj.item_flags {
            runtime.world_state.item_flags.insert(id, flags as i32);
            runtime.seed_item_flags(id, flags as i32);
        }
        runtime.first_places.insert(id, obj.placed);
        runtime.restore_item_state(id, &obj.item);
        for item in obj.inventory.iter().flatten() {
            let item_guid = item.guid as i32;
            runtime.restore_item_state(item_guid, &item.state);
            if item.held {
                runtime.put_item_in_hand(id, item_guid);
            }
        }
        if let Some((clip, flags)) = &obj.pose {
            runtime.saved_poses.push((id, clip.clone()));
            runtime.held_poses.insert(id, (clip.clone(), *flags));
        }
        if let Some(charges) = obj.charges {
            if let Some(t) = runtime.world_state.things.get_mut(&id) {
                t.item_charges = charges;
            }
            for layer in &mut runtime.sessions {
                layer
                    .session
                    .script_runtime
                    .host_mut()
                    .seed_item_charges(id, charges);
            }
        }
        // An actor saved before saves told of everything keeps what the scene gave it.
        if let Some(effects) = &obj.effects
            && (obj.traits.is_some() || !effects.is_empty())
        {
            runtime.restore_saved_effects(
                id,
                effects,
                given_by(obj.inventory.as_deref().unwrap_or_default()),
            );
        }
        if let Some(state) = &obj.actor {
            if let Some(actor) = runtime.world_state.actor_mut(id) {
                actor.flags = state.flags;
                actor.flags2 = state.flags2;
            }
            runtime.seed_actor_flags(id, state.flags, false);
            runtime.seed_actor_flags(id, state.flags2, true);
            for n in 0..19 {
                let (stat, base) = (state.stats[n], state.base_stats[n]);
                runtime.world_state.seed_actor_stat_bits(id, n as i32, stat);
                runtime
                    .world_state
                    .seed_actor_base_stat_bits(id, n as i32, base);
                for layer in &mut runtime.sessions {
                    let host = layer.session.script_runtime.host_mut();
                    host.seed_actor_stat_bits(id, n as i32, stat);
                    host.seed_actor_base_stat_bits(id, n as i32, base);
                }
            }
        }
        if let Some((xp, total_xp)) = obj.experience
            && let Some(player) = runtime.world_state.players.get_mut(&id)
        {
            player.unspent_experience = xp;
            player.total_experience_awarded = total_xp;
        }
        if let Some(traits) = &obj.traits {
            runtime.restore_actor_traits(id, traits);
            if let Some(player) = &obj.player {
                runtime.restore_player_traits(layer, id, player);
            }
            runtime.give_missing_standing_effects(id);
        }
        party::restore_weapon_and_shape(
            runtime,
            layer,
            id,
            obj.override_weapon.as_ref(),
            &obj.equipped,
            obj.shape.as_ref(),
        );
        if let Some((health, max)) = obj.health {
            if f32::from_bits(health).is_finite() && f32::from_bits(max) > 0. {
                runtime
                    .world_state
                    .seed_actor_health_profile_bits(id, health, max);
                for layer in &mut runtime.sessions {
                    layer
                        .session
                        .script_runtime
                        .host_mut()
                        .seed_actor_health_profile_bits(id, health, max);
                }
            }
        }

        // What stands as it did keeps the angles it has.
        let kept = runtime
            .thing_orientation(id)
            .filter(|&angles| is_turned_by(&obj.basis, angles));
        if let Some(angles) = kept.or_else(|| basis_angles(&obj.basis)) {
            runtime.seed_thing_orientation(id, angles);
            if let Some(update) = runtime.set_orientation_render_update(layer, id, angles) {
                runtime.initial_render_updates.push(update);
            }
        }
        if runtime.thing_position(id) != Some(pos) {
            runtime.seed_thing_position(id, pos);
            if let Some(update) = runtime.set_position_render_update(layer, id, pos) {
                runtime.initial_render_updates.push(update);
            }
        }
        if let Some(path) = &obj.path {
            runtime.restore_thing_path(layer, id, path);
        }
    }
    scripts::restore(runtime, &world);
    Ok(())
}

/// Makes a thing look as it was saved.
fn restore_look(runtime: &mut GameRuntime, layer: usize, id: i32, look: &re_save::thing::Look) {
    if look.model.is_none() && look.motion_set.is_none() {
        return;
    }
    if let Some(model) = &look.model {
        let host = runtime.sessions[layer].session.script_runtime.host_mut();
        let model_name = Some(host.intern_host_string(model.as_str()));
        runtime
            .initial_render_updates
            .push(ScriptRenderUpdate::ModelSet {
                source_session_index: layer,
                thing_guid: id,
                model_name,
                loaded: true,
            });
    }
    let carried = runtime.carried_looks.entry(id).or_default();
    carried.model_name.clone_from(&look.model);
    carried.foley_name.clone_from(&look.motion_set);
}

/// Whether a clip was played on the thing since the scene began.
pub(super) fn has_moved(runtime: &GameRuntime, id: i32) -> bool {
    runtime
        .world_state
        .things
        .get(&id)
        .is_some_and(|thing| thing.action.is_some() || thing.motion.is_some())
}

/// The angles a saved thing is turned by.
fn basis_angles([x, y, z]: &[[f32; 3]; 3]) -> Option<[f32; 3]> {
    let finite = [x, y, z].into_iter().flatten().all(|v| v.is_finite());
    (finite && x.iter().map(|v| v * v).sum::<f32>() > 0.5).then(|| {
        // On its side there is nothing to tell its turn from its roll by. All of it goes to
        // the turn: a roll next to such a tilt means something else to who turns things.
        if x[0].hypot(x[1]) < 1e-4 {
            return [0.0, -x[2].signum() * 90.0, (-y[0]).atan2(y[1]).to_degrees()];
        }
        [
            y[2].atan2(z[2]),
            (-x[2]).clamp(-1., 1.).asin(),
            x[1].atan2(x[0]),
        ]
        .map(f32::to_degrees)
    })
}

/// Whether a saved thing is turned by just these angles.
fn is_turned_by(basis: &[[f32; 3]; 3], angles: [f32; 3]) -> bool {
    let matrix = re_scene::animation::thing_matrix_from_degrees(angles);
    let saved = basis.iter().flatten();
    saved.zip(&matrix).all(|(a, b)| (a - b).abs() < 1e-4)
}

pub(super) fn update(
    runtime: &GameRuntime,
    plan: &re_scene::RenderScenePlan,
    writer: &mut nsw::WorldWriter,
    ids: &BTreeMap<u32, i32>,
    origins: &origins::Origins,
) {
    writer.update(|obj| {
        let Some((layer, id)) =
            resolve(runtime, obj).or_else(|| ids.get(&obj.guid).map(|&id| (0, id)))
        else {
            return;
        };
        if let Some(pos) = runtime.thing_position(id)
            && pos != obj.position
        {
            if let Some(level) = &plan.level {
                obj.sector = re_scene::containing_sector_index(
                    &level.sector_topology,
                    pos,
                    Some(obj.sector),
                )
                .unwrap_or(u32::MAX);
            }
            obj.position = pos;
        }
        // A thing that has not turned keeps its matrix to the last digit.
        if let Some(&angles) = runtime.render_orientations.get(&(layer, id as u32))
            && basis_angles(&obj.basis) != Some(angles)
            && !is_turned_by(&obj.basis, angles)
        {
            let matrix = re_scene::animation::thing_matrix_from_degrees(angles);
            for (row, src) in obj.basis.iter_mut().zip(matrix.chunks_exact(3)) {
                row.copy_from_slice(src);
            }
        }
        if let Some(thing) = runtime.world_state.things.get(&id) {
            if obj.container.is_some() {
                obj.container = Some((thing.container_flags, thing.container_health_bits));
            }
            if obj.charges.is_some() {
                obj.charges = Some(thing.item_charges);
            }
            obj.flags = thing.flags;
            obj.collision = (
                thing.collide_type,
                thing.collide_radius_bits,
                thing.collide_height_bits,
            );
            obj.expires_at = thing.expire_time_ms as u32;
            let hidden = if thing.in_world {
                0
            } else {
                THING_RENDERFLAG_DONTRENDER
            };
            obj.render_flags = Some(thing.render_flags | hidden);
        }
        // A pose the thing was loaded in shows as an action. Where none plays, only something
        // that can still move has left it.
        match super::world::pose(runtime, plan, id) {
            Some(Some((clip, flags)))
                if !obj.pose.as_ref().is_some_and(|(saved, _)| *saved == clip) =>
            {
                obj.pose = Some((clip, flags));
            }
            Some(None) if has_moved(runtime, id) => obj.pose = None,
            _ => {}
        }
        if obj.item_flags.is_some() {
            obj.item_flags = super::world::item_flags(runtime, id).or(obj.item_flags);
            obj.item = re_save::nsg::ItemState {
                thing_flags: None,
                ..runtime.item_state(id)
            };
        }
        if obj.path.is_some() && runtime.paths.contains_key(&id) {
            obj.path = Some(runtime.thing_path(layer, id));
        }
        let look = party::look(runtime, id);
        if look.model.is_some() {
            obj.look.model = look.model;
        }
        if look.motion_set.is_some() {
            obj.look.motion_set = look.motion_set;
        }
        if let Some(key) = super::world::description_key(runtime, id) {
            obj.description = key.to_owned();
        }
        if obj.inventory.is_some()
            && runtime.world_state.actors.contains_key(&id)
            && let Ok(items) = party::inventory_updates(runtime, id, origins)
        {
            obj.inventory = Some(items);
            obj.equipped = runtime.actor_equipped_guids(id);
            obj.override_weapon = runtime.actor_override_weapon_record(id);
            obj.shape = runtime.actor_shape_record(id);
            obj.traits = Some(runtime.actor_traits(id));
            obj.effects = Some(runtime.saved_effects(id));
        }
        if obj.experience.is_some() {
            obj.experience = party::experience(runtime, id);
            if let Some(player) = runtime.player_traits(id) {
                obj.player = Some(player);
            }
        }
        if let Some(actor) = runtime.world_state.actors.get(&id) {
            obj.health = Some((actor.health_bits, actor.max_health_bits));
            if let Some(state) = &mut obj.actor {
                state.flags = actor.flags;
                state.flags2 = actor.flags2;
                for n in 0..19 {
                    if let Some(&v) = actor.stat_bits.get(&(n as i32)) {
                        state.stats[n] = v;
                    }
                    if let Some(&v) = actor.base_stat_bits.get(&(n as i32)) {
                        state.base_stats[n] = v;
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_turned_any_way_is_put_back_the_same() {
        for angles in [
            [0.0, 0.0, 0.0],
            [10.0, 20.0, 30.0],
            [30.0, 90.0, 0.0],
            [300.0, 90.0, 45.0],
            [45.0, 270.0, 0.0],
            [200.0, -90.0, 130.0],
            [0.0, 180.0, 60.0],
            [0.0, -90.0, 90.0],
        ] {
            let turn = |angles| {
                let m = re_scene::animation::mat34_from_euler_degrees(angles);
                [[m[0], m[1], m[2]], [m[3], m[4], m[5]], [m[6], m[7], m[8]]]
            };
            let basis = turn(angles);
            let again = turn(basis_angles(&basis).unwrap());
            for (a, b) in basis.iter().flatten().zip(again.iter().flatten()) {
                assert!((a - b).abs() < 1e-3, "{angles:?}: {basis:?} {again:?}");
            }
        }
        // A sword on its rack is not turned at all.
        let rack = [0.0, -90.0, 90.0];
        let m = re_scene::animation::thing_matrix_from_degrees(rack);
        let basis = [[m[0], m[1], m[2]], [m[3], m[4], m[5]], [m[6], m[7], m[8]]];
        assert!(is_turned_by(&basis, rack) && !is_turned_by(&basis, [0.0, -90.0, 91.0]));
        let turn =
            re_scene::thing_orientation_rotation_between(rack, basis_angles(&basis).unwrap());
        assert!(turn.iter().all(|angle| angle.abs() < 0.1), "{turn:?}");
    }
}
