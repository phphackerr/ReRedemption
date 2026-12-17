//! Transfer party and inventory state between the simulation and campaign.
use super::*;
use re_save::nsg::{ActorUpdate, ItemUpdate, SavedActor};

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

pub(super) fn capture(
    campaign: &NsgFile,
    runtime: &GameRuntime,
    pos: [f32; 3],
    yaw: f32,
    sector: Option<u32>,
) -> Result<(usize, Vec<Option<ActorUpdate>>)> {
    let selected = runtime.current_player_guid();
    let mut active = campaign.active;
    let mut changes = Vec::new();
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
            SavedCompanion::guid(index - usize::from(index > campaign.active)) as i32
        };
        let Some(a) = runtime.world_state.actors.get(&id) else {
            changes.push(None);
            continue;
        };
        let Some(p) = runtime.world_state.players.get(&id) else {
            changes.push(None);
            continue;
        };
        ensure!(
            a.held_item_guid.is_none(),
            "Place the held item before saving"
        );
        let (pos, yaw, sector) = if id == selected {
            active = index;
            (pos, yaw, sector)
        } else {
            (
                runtime.thing_position(id).unwrap_or(record.position),
                runtime.thing_orientation(id).map_or(record.yaw, |o| o[2]),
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
        changes.push(Some(ActorUpdate {
            position: pos,
            yaw,
            sector,
            health: a.health_bits,
            max_health: a.max_health_bits,
            stats: std::array::from_fn(|i| {
                a.stat_bits
                    .get(&(i as i32))
                    .copied()
                    .unwrap_or(record.stats[i])
            }),
            base_stats: std::array::from_fn(|i| {
                a.base_stat_bits
                    .get(&(i as i32))
                    .copied()
                    .unwrap_or(record.base_stats[i])
            }),
            xp: p.unspent_experience,
            total_xp: p.total_experience_awarded,
            inventory,
        }));
    }
    Ok((active, changes))
}
