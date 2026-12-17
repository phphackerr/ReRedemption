//! Transfer party and inventory state between the simulation and campaign.
use super::*;
use re_save::nsg::{ActorUpdate, ItemUpdate, MemberChange, SavedActor};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedCompanion {
    pub name: String,
    pub position: [u32; 3],
    pub yaw: u32,
    pub inventory: Vec<re_scene::RenderSceneStartingItemPlan>,
}
impl SavedCompanion {
    pub fn guid(index: usize) -> u32 {
        PLAYER_VISUAL_THING_GUID + 1 + index as u32
    }
}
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
            host.seed_actor_archetype(id, member.archetype);
            host.seed_actor_health_profile_bits(id, a.health_bits, a.max_health_bits);
            host.seed_actor_gold(id, gold);
            for i in 0..19 {
                host.seed_actor_base_stat_bits(id, i as i32, member.base_stats[i]);
                host.seed_actor_stat_bits(id, i as i32, member.stats[i]);
            }
        }
    }
}

/// The player a saved companion is in this scene. Companions brought from the last scene are
/// numbered in party order; one who joined here keeps the scene's own guid, and the order
/// shifts when one leaves, so the companion is found by template when the number is wrong.
fn companion_id(
    runtime: &GameRuntime,
    record: &SavedActor,
    index: usize,
    active: usize,
    taken: &[(Option<&SavedActor>, i32)],
) -> i32 {
    let is_them = |id: i32| {
        runtime.world_state.players.contains_key(&id)
            && !taken.iter().any(|&(_, known)| known == id)
            && runtime
                .thing_template_name(id)
                .is_some_and(|name| name.eq_ignore_ascii_case(&record.name))
    };
    let numbered = SavedCompanion::guid(index - usize::from(index > active)) as i32;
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

/// Puts a saved member's effects back on them as `id`, once the location's things are in the
/// scene. `names` gives the guid each saved member goes by in this scene, for the effect
/// scripts that name them.
pub(super) fn restore_effects(
    member: &SavedActor,
    runtime: &mut GameRuntime,
    id: i32,
    names: &BTreeMap<u32, u32>,
) {
    let mut effects = member.effects.clone();
    for script in effects.iter_mut().filter_map(|e| e.script.as_mut()) {
        script.rename_guids(names);
    }
    let spawned: BTreeMap<i32, i32> = runtime
        .saved_spawns
        .iter()
        .filter_map(|(&guid, &id)| Some((i32::try_from(guid).ok()?, id)))
        .collect();
    runtime.restore_carried_effects(id, &effects, &spawned);
}

pub(super) fn capture(
    campaign: &NsgFile,
    runtime: &GameRuntime,
    pos: [f32; 3],
    yaw: f32,
    sector: Option<u32>,
) -> Result<(usize, Vec<MemberChange>)> {
    let selected = runtime.current_player_guid();
    let mut members: Vec<(Option<&SavedActor>, i32)> = Vec::new();
    for (index, record) in campaign.party.iter().enumerate() {
        let id = if index == campaign.active {
            if runtime
                .world_state
                .players
                .contains_key(&(PLAYER_VISUAL_THING_GUID as i32))
            {
                PLAYER_VISUAL_THING_GUID as i32
            } else {
                selected
            }
        } else {
            companion_id(runtime, record, index, campaign.active, &members)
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
        ensure!(
            a.held_item_guid.is_none(),
            "Place the held item before saving"
        );
        let (pos, yaw, sector) = if id == selected {
            active = index;
            (pos, yaw, sector)
        } else {
            (
                runtime
                    .thing_position(id)
                    .or(record.map(|r| r.position))
                    .unwrap_or_default(),
                runtime
                    .thing_orientation(id)
                    .map(|o| o[2])
                    .or(record.map(|r| r.yaw))
                    .unwrap_or_default(),
                None,
            )
        };

        let mut inventory = vec![];
        for &guid in a.inventory.iter().rev() {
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
            inventory.push(ItemUpdate {
                guid: guid as u32,
                template: name,
                kind,
                category: thing.item_category,
                subtype: thing.item_subtype,
                charges: thing.item_charges,
                flags: runtime.world_state.item_flags.get(&guid).map(|v| *v as u32),
                placement,
            });
        }
        let stat = |bits: &BTreeMap<i32, u32>, saved: Option<&[u32; 19]>, i: usize| {
            bits.get(&(i as i32))
                .copied()
                .or(saved.map(|s| s[i]))
                .unwrap_or(0)
        };
        changes.push(MemberChange::Update(ActorUpdate {
            known_as: id as u32,
            template: record.map_or_else(
                || runtime.thing_template_name(id).unwrap_or_default(),
                |r| r.name.clone(),
            ),
            position: pos,
            yaw,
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
            effects: runtime.carried_effects(id),
        }));
    }
    Ok((active, changes))
}
