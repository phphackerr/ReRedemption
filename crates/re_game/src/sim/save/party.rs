//! Transfer party and inventory state between the simulation and campaign.
use super::origins::{Origins, thing_matrix};
use super::*;
use re_save::nsg::{ActorUpdate, ItemUpdate, MemberChange, SavedActor};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedCompanion {
    /// The guid the companion goes by in the game.
    pub guid: u32,
    /// The guid of the companion's unarmed weapon.
    pub unarmed_guid: Option<u32>,
    pub name: String,
    pub position: [u32; 3],
    pub yaw: u32,
    pub inventory: Vec<re_scene::RenderSceneStartingItemPlan>,
}
/// Takes up again the weapon a script made the actor fight with in place of its own, and the
/// shape it took, as they were saved. The game makes nothing that takes a guid while it loads.
pub(super) fn restore_weapon_and_shape(
    runtime: &mut GameRuntime,
    layer: usize,
    id: i32,
    override_weapon: Option<&re_save::nsg::OverrideWeapon>,
    equipped: &[u32; 6],
    shape: Option<&(String, u32)>,
) {
    let Some(session) = runtime.sessions.get_mut(layer) else {
        return;
    };
    let host = session.session.script_runtime.host_mut();
    if let Some(weapon) = override_weapon
        && let Ok(guid) = i32::try_from(weapon.guid)
    {
        // The shield an override put aside is saved in its own slot.
        host.restore_override_weapon(id, guid, &weapon.template, equipped[4] != 0);
    }
    if let Some((template, flags)) = shape {
        host.restore_shape(id, template, *flags as i32);
    }
    if override_weapon.is_some() || shape.is_some() {
        let (_, updates) = runtime.apply_new_world_commands_for_session(layer);
        runtime.initial_render_updates.extend(updates);
    }
    if let Some(weapon) = override_weapon
        && let (Ok(guid), Some(mode)) = (i32::try_from(weapon.guid), weapon.attack_mode)
    {
        runtime.weapon_active_attack_modes.insert(guid, mode.into());
    }
}

/// Restores a party member as `id`.
pub(super) fn restore(member: &SavedActor, runtime: &mut GameRuntime, id: i32, gold: i32) {
    let orientation = [0., 0., member.yaw];
    runtime.seed_thing_position(id, member.position);
    runtime.seed_thing_orientation(id, orientation);
    for index in 0..runtime.sessions.len() {
        if let Some(update) = runtime.set_position_render_update(index, id, member.position) {
            runtime.initial_render_updates.push(update);
            if let Some(update) = runtime.set_orientation_render_update(index, id, orientation) {
                runtime.initial_render_updates.push(update);
            }
            break;
        }
    }
    if let Some(traits) = &member.traits {
        let [flags, flags2] = member.flags.map(|word| word as i32);
        if let Some(actor) = runtime.world_state.actor_mut(id) {
            actor.flags = flags;
            actor.flags2 = flags2;
        }
        runtime.seed_actor_flags(id, flags, false);
        runtime.seed_actor_flags(id, flags2, true);
        runtime.restore_actor_traits(id, traits);
        runtime.restore_player_traits(0, id, &member.player);
    }
    // A member saved before saves told of everything keeps what the scene gave them.
    if member.traits.is_some() || !member.effects.is_empty() {
        runtime.restore_saved_effects(
            id,
            &member.effects,
            member
                .items
                .iter()
                .map(|item| (item.guid, item.given.as_slice())),
        );
    }
    restore_weapon_and_shape(
        runtime,
        0,
        id,
        member
            .override_weapon
            .as_ref()
            .map(|weapon| re_save::nsg::OverrideWeapon {
                guid: weapon.guid,
                template: weapon.template.clone(),
                attack_mode: weapon.state.attack_mode,
            })
            .as_ref(),
        &member.equipped,
        member.shape.as_ref(),
    );
    if let Some(p) = runtime.world_state.players.get_mut(&id) {
        p.unspent_experience = member.xp;
        p.total_experience_awarded = member.total_xp;
    }
    if let Some(a) = runtime.world_state.actors.get_mut(&id) {
        a.health_bits = member.health.to_bits();
        a.max_health_bits = member.max_health.to_bits();
        a.gold = gold;
        for i in 0..19 {
            a.stat_bits.insert(i as i32, member.stats[i]);
            a.base_stat_bits.insert(i as i32, member.base_stats[i]);
        }
        for s in &mut runtime.sessions {
            let host = s.session.script_runtime.host_mut();
            host.seed_actor_health_profile_bits(id, a.health_bits, a.max_health_bits);
            host.seed_actor_gold(id, gold);
            for i in 0..19 {
                host.seed_actor_base_stat_bits(id, i as i32, member.base_stats[i]);
                host.seed_actor_stat_bits(id, i as i32, member.stats[i]);
            }
        }
    }
}

/// The player a saved companion is in this scene. A companion goes by their saved guid; one
/// who joined here goes by the scene's own guid until the campaign is saved, so the companion
/// is found by template when the guid is not theirs.
fn companion_id(
    runtime: &GameRuntime,
    record: &SavedActor,
    taken: &[(Option<&SavedActor>, i32)],
) -> i32 {
    let is_them = |id: i32| {
        runtime.world_state.players.contains_key(&id)
            && !taken.iter().any(|&(_, known)| known == id)
            && runtime
                .thing_template_name(id)
                .is_some_and(|name| name.eq_ignore_ascii_case(&record.name))
    };
    let numbered = record.guid as i32;
    if is_them(numbered) {
        return numbered;
    }
    let present = |id: &i32| {
        runtime
            .world_state
            .things
            .get(id)
            .is_some_and(|t| t.in_world)
    };
    let in_party = |id: &i32| {
        runtime
            .world_state
            .players
            .get(id)
            .is_some_and(|p| p.in_party)
    };
    let mut found: Vec<i32> = runtime
        .world_state
        .players
        .keys()
        .copied()
        .filter(|&id| is_them(id) && present(&id))
        .collect();
    found.sort_by_key(|id| !in_party(id));
    found.first().copied().unwrap_or(numbered)
}

/// Whether the player is the one played or goes with them, and so is saved with the party
/// rather than with the location.
pub(super) fn travels_with_party(runtime: &GameRuntime, guid: i32) -> bool {
    guid == runtime.current_player_guid()
        || runtime
            .world_state
            .players
            .get(&guid)
            .is_some_and(|player| player.in_party)
}

/// The experience a player has to spend and has been given in all.
pub(super) fn experience(runtime: &GameRuntime, guid: i32) -> Option<(i32, i32)> {
    let player = runtime.world_state.players.get(&guid)?;
    Some((player.unspent_experience, player.total_experience_awarded))
}

/// How scripts have made a thing look, as the campaign and world files keep it.
pub(super) fn look(runtime: &GameRuntime, guid: i32) -> re_save::thing::Look {
    let look = runtime.thing_look(guid);
    re_save::thing::Look {
        model: look.model_name,
        motion_set: look.foley_name,
    }
}

/// What the actor carries, as the campaign and world files keep it.
pub(super) fn inventory_updates(
    runtime: &GameRuntime,
    actor_guid: i32,
    origins: &Origins,
) -> Result<Vec<ItemUpdate>> {
    let mut inventory = vec![];
    let Some(a) = runtime.world_state.actors.get(&actor_guid) else {
        return Ok(inventory);
    };
    for &guid in a.inventory.iter().rev().chain(&a.held_item_guid) {
        let held = a.held_item_guid == Some(guid);
        let thing = runtime
            .world_state
            .things
            .get(&guid)
            .context("Missing item")?;
        let name = runtime
            .thing_template_name(guid)
            .context("Missing template")?;

        let kind = match thing.kind {
            RuntimeThingKind::Weapon => 5,
            RuntimeThingKind::Armor => 6,
            _ => 1,
        };
        let placement = runtime
            .sessions
            .iter()
            .find_map(|s| {
                s.session
                    .script_runtime
                    .host()
                    .item_inventory_placement(guid)
            })
            .map(|cell| {
                [
                    cell.slot_code,
                    cell.grid_x.unwrap_or(0),
                    cell.grid_y.unwrap_or(0),
                ]
            });
        let mut state = runtime.item_state(guid);
        if state
            .thing_flags
            .is_some_and(|flags| flags & re_save::thing::THING_PLACED != 0)
        {
            let place = origins.first_place(guid);
            state.first_place = place.map(|place| place.map(f32::to_bits));
        }
        inventory.push(ItemUpdate {
            guid: guid as u32,
            template: name,
            kind,
            charges: thing.item_charges,
            flags: runtime.world_state.item_flags.get(&guid).map(|v| *v as u32),
            // What is in hand lies in no grid.
            placement: if held { Some([0; 3]) } else { placement },
            given: runtime.item_effect_links(guid),
            held,
            state,
        });
    }
    Ok(inventory)
}

pub(super) fn capture(
    campaign: &NsgFile,
    runtime: &GameRuntime,
    pos: [f32; 3],
    yaw: f32,
    sector: Option<u32>,
    sector_at: impl Fn([f32; 3]) -> Option<u32>,
    origins: &Origins,
) -> Result<(usize, Vec<MemberChange>)> {
    let selected = runtime.current_player_guid();
    let mut members: Vec<(Option<&SavedActor>, i32)> = Vec::new();
    for (index, record) in campaign.party.iter().enumerate() {
        let id = if index == campaign.active {
            let saved = record.guid as i32;
            if runtime.world_state.players.contains_key(&saved) {
                saved
            } else {
                selected
            }
        } else {
            companion_id(runtime, record, &members)
        };
        members.push((Some(record), id));
    }
    // Players who joined since the campaign was last saved.
    for &id in &runtime.world_state.party_player_guids {
        if members.len() < 4
            && id != selected
            && !members.iter().any(|&(_, known)| known == id)
            && runtime.world_state.players.contains_key(&id)
            && runtime.world_state.actors.contains_key(&id)
            && runtime.thing_template_name(id).is_some()
        {
            members.push((None, id));
        }
    }
    let mut active = campaign.active;
    let mut changes = Vec::new();
    for (index, (record, id)) in members.into_iter().enumerate() {
        let Some(a) = runtime.world_state.actors.get(&id) else {
            changes.push(MemberChange::Keep);
            continue;
        };
        let Some(p) = runtime.world_state.players.get(&id) else {
            changes.push(MemberChange::Keep);
            continue;
        };
        // Only companions leave: whoever led when the campaign was saved stays.
        if index != campaign.active && id != selected && !p.in_party {
            changes.push(MemberChange::Left);
            continue;
        }
        let (pos, yaw, sector) = if id == selected {
            active = index;
            (pos, yaw, sector)
        } else {
            let before = record.map(|r| r.position);
            let pos = runtime.thing_position(id).or(before).unwrap_or_default();
            (
                pos,
                runtime
                    .thing_orientation(id)
                    .map(|o| o[2])
                    .or(record.map(|r| r.yaw))
                    .unwrap_or_default(),
                // One who stayed put keeps the sector they were saved in.
                (before != Some(pos)).then(|| sector_at(pos)).flatten(),
            )
        };

        let inventory = inventory_updates(runtime, id, origins)?;
        let stat = |bits: &BTreeMap<i32, u32>, saved: Option<&[u32; 19]>, i: usize| {
            bits.get(&(i as i32))
                .copied()
                .or(saved.map(|s| s[i]))
                .unwrap_or(0)
        };
        changes.push(MemberChange::Update(ActorUpdate {
            guid: id as u32,
            unarmed_guid: a
                .unarmed_guid
                .and_then(|guid| u32::try_from(guid).ok())
                .unwrap_or(0),
            unarmed_template: runtime
                .actor_unarmed_weapon_record(id)
                .map(|(_, name)| name),
            flags: [a.flags as u32, a.flags2 as u32],
            traits: runtime.actor_traits(id),
            player: runtime.player_traits(id).unwrap_or_default(),
            equipped: runtime.actor_equipped_guids(id),
            override_weapon: runtime.actor_override_weapon_record(id),
            shape: runtime.actor_shape_record(id),
            look: look(runtime, id),
            template: record.map_or_else(
                || runtime.thing_template_name(id).unwrap_or_default(),
                |r| r.name.clone(),
            ),
            transform: thing_matrix(pos, [0., 0., yaw]),
            yaw,
            first_place: origins.first_place(id),
            frames: if record.is_none() {
                origins.frames(id)
            } else {
                Vec::new()
            },
            sector,
            health: a.health_bits,
            max_health: a.max_health_bits,
            stats: std::array::from_fn(|i| stat(&a.stat_bits, record.map(|r| &r.stats), i)),
            base_stats: std::array::from_fn(|i| {
                stat(&a.base_stat_bits, record.map(|r| &r.base_stats), i)
            }),
            xp: p.unspent_experience,
            total_xp: p.total_experience_awarded,
            inventory,
            effects: runtime.saved_effects(id),
        }));
    }
    Ok((active, changes))
}
