//! Save and restore simulation state. The files themselves are read and written by re_save.
use super::*;
use anyhow::ensure;
use re_save::{
    nsg::{CampaignUpdate, NsgFile},
    nsw,
};
mod campaign;
mod dynamic;
mod party;
mod quests;
mod restore_world;
mod scripts;
mod world;
pub use party::SavedCompanion;
pub use re_save::nsg::SavedActor;

#[derive(Clone, Debug)]
pub struct SaveGame {
    pub campaign: NsgFile,
    spawns: BTreeMap<usize, BTreeMap<u32, i32>>,
    pub worlds: BTreeMap<usize, Vec<u8>>,
}

impl SaveGame {
    pub fn from_campaign(campaign: NsgFile) -> Self {
        Self {
            campaign,
            spawns: Default::default(),
            worlds: BTreeMap::new(),
        }
    }
    pub fn add_world(&mut self, index: usize, bytes: Vec<u8>) -> Result<()> {
        ensure!(index < self.campaign.locations.len(), "Invalid world index");
        nsw::validate_nsw(&bytes)?;
        self.worlds.insert(index, bytes);
        Ok(())
    }
    pub fn matched_objects(&self, runtime: &GameRuntime) -> Result<usize> {
        let current = self.campaign.current;
        let bytes = self.worlds.get(&current).context("Missing world")?;
        Ok(nsw::parse_nsw(bytes, current)?
            .objects
            .iter()
            .filter(|o| restore_world::resolve(runtime, o).is_some())
            .count())
    }
    pub fn restore_location(&self, runtime: &mut GameRuntime, name: &str) -> Result<()> {
        if let Some(index) = self
            .campaign
            .locations
            .iter()
            .position(|l| l.name.eq_ignore_ascii_case(name))
            && let Some(world) = self.worlds.get(&index)
        {
            restore_world::restore(runtime, world, index)?;
        }
        Ok(())
    }
    pub fn restore(&self, runtime: &mut GameRuntime) -> Result<()> {
        let guid = runtime.current_player_guid();
        ensure!(
            runtime.world_state.players.contains_key(&guid),
            "Scene has no player"
        );
        let companions = || {
            self.campaign
                .party
                .iter()
                .enumerate()
                .filter(|(n, _)| *n != self.campaign.active)
                .enumerate()
                .map(|(i, (_, saved))| (SavedCompanion::guid(i) as i32, saved))
        };
        let mut names: BTreeMap<u32, u32> = companions()
            .map(|(id, saved)| (saved.guid, id as u32))
            .collect();
        names.insert(self.campaign.party[self.campaign.active].guid, guid as u32);
        let leader = &self.campaign.party[self.campaign.active];
        party::restore(leader, runtime, guid, self.campaign.gold);
        for (id, saved) in companions() {
            party::restore(saved, runtime, id, self.campaign.gold);
            runtime
                .render_positions
                .insert((0, id as u32), saved.position);
            runtime
                .render_orientations
                .insert((0, id as u32), [0., 0., saved.yaw]);
        }
        if let Some(world) = self.worlds.get(&self.campaign.current) {
            restore_world::restore(runtime, world, self.campaign.current)?;
        }
        // Effect scripts may name things spawned in the location, so these come back last.
        party::restore_effects(leader, runtime, guid, &names);
        for (id, saved) in companions() {
            party::restore_effects(saved, runtime, id, &names);
        }
        runtime.initial_camera_events.clear();
        Ok(())
    }
    pub fn update(
        &mut self,
        runtime: &GameRuntime,
        location: &str,
        title: &str,
        pos: [f32; 3],
        yaw: f32,
        sector: Option<u32>,
        exits: &SequenceExitState,
        provider: &crate::AssetProvider,
        plan: &re_scene::RenderScenePlan,
    ) -> Result<()> {
        let current = self
            .campaign
            .locations
            .iter()
            .position(|l| l.name.eq_ignore_ascii_case(location))
            .context("Unknown save location")?;
        let selected = runtime.current_player_guid();
        ensure!(
            runtime.world_state.actors.contains_key(&selected),
            "Missing current actor"
        );

        let (active, party) = party::capture(&self.campaign, runtime, pos, yaw, sector)?;
        let campaign = self.campaign.updated(CampaignUpdate {
            current,
            title: title.into(),
            gold: runtime.actor_gold(selected),
            active,
            party,
            locations: self.travel(exits),
            quests: self.journal(runtime)?,
        })?;
        let old = self.worlds.get(&current);
        let first = campaign.next_id()?;
        let span = plan
            .instances
            .iter()
            .filter(|i| !runtime.dynamic_things.contains(&(i.thing_guid as i32)))
            .map(|i| i.thing_guid)
            .max()
            .unwrap_or(0);
        let end = first
            .checked_add(span)
            .and_then(|v| v.checked_add(1))
            .context("World ID overflow")?;
        let mut ids = if old.is_some() {
            self.spawns.get(&current).cloned().unwrap_or_default()
        } else {
            BTreeMap::new()
        };
        if old.is_some() {
            ids.extend(&runtime.saved_spawns);
        }
        let mut next = if old.is_none() { end } else { first };
        let bytes = world::save_world(
            runtime, current, old, provider, plan, first, &mut ids, &mut next,
        )?;
        // Effect scripts kept the guids spawned things go by in the scene; the campaign names
        // them by the guids they were saved with.
        let spawned: BTreeMap<u32, u32> = ids
            .iter()
            .filter(|(_, id)| runtime.dynamic_things.contains(id))
            .filter_map(|(&guid, &id)| Some((u32::try_from(id).ok()?, guid)))
            .collect();
        let mut campaign = campaign.with_effect_guids_renamed(&spawned)?;
        self.spawns.insert(current, ids);
        campaign.reserve_ids(next);
        self.campaign = campaign;
        self.worlds.insert(current, bytes);
        Ok(())
    }
}
