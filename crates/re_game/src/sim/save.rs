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

/// The guids the things of a location's scene went by when the location was saved.
#[derive(Clone, Debug, Default)]
pub struct SavedSceneGuids {
    /// By the index of the thing in the base layer, then in the location's own layer.
    base: BTreeMap<usize, u32>,
    location: BTreeMap<usize, u32>,
    /// The guid the next thing made in the game was to take.
    next: u32,
}

impl SavedSceneGuids {
    /// Gives the things of the scene the guids they were saved with; things the save does not
    /// list take new ones. `layer_offsets` gives where each scene layer's things begin. When a
    /// game is `loading`, the counter goes on from where the save left it; otherwise it only
    /// moves past the saved guids.
    pub fn number(
        &self,
        counter: &crate::codex::host::ThingGuidCounter,
        instances: &[re_scene::RenderSceneInstance],
        layer_offsets: &[usize],
        loading: bool,
    ) -> re_scene::templates::ThingGuids {
        let end = self
            .base
            .values()
            .chain(self.location.values())
            .max()
            .map_or(1, |guid| guid.saturating_add(1));
        let next = if loading { self.next } else { counter.next() };
        counter.set(next.max(end));
        let mut things: Vec<_> = instances.iter().collect();
        things.sort_by_key(|instance| instance.thing_index);
        let mut guids = re_scene::templates::ThingGuids::default();
        for instance in things {
            let index = instance.thing_index;
            let layer = layer_offsets
                .iter()
                .rposition(|&offset| offset <= index)
                .unwrap_or(0);
            let local = index - layer_offsets.get(layer).copied().unwrap_or(0);
            let saved = if layer == 0 && layer_offsets.len() > 1 {
                self.base.get(&local)
            } else {
                self.location.get(&local)
            };
            let guid = match saved {
                Some(&guid) => guid,
                None => counter.take(),
            };
            guids.insert(index, guid);
        }
        guids
    }
}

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
    /// The guids of the things of `location` as it was saved, if it was.
    pub fn scene_guids(&self, location: &str) -> Option<SavedSceneGuids> {
        let index = self
            .campaign
            .locations
            .iter()
            .position(|l| l.name.eq_ignore_ascii_case(location))?;
        let world = nsw::parse_nsw(self.worlds.get(&index)?, index).ok()?;
        let mut guids = SavedSceneGuids {
            next: self.campaign.next_id().ok()?,
            ..Default::default()
        };
        for obj in &world.objects {
            match obj.layer {
                nsw::SceneLayer::Base => guids.base.insert(obj.index, obj.guid),
                nsw::SceneLayer::Location => guids.location.insert(obj.index, obj.guid),
                nsw::SceneLayer::Dynamic => continue,
            };
        }
        Some(guids)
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
        party::restore(
            &self.campaign.party[self.campaign.active],
            runtime,
            guid,
            self.campaign.gold,
            &names,
        );
        for (id, saved) in companions() {
            party::restore(saved, runtime, id, self.campaign.gold, &names);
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
        // The save counts guids on from the game, so whatever it numbers is new to the game.
        let counter = runtime.thing_guid_counter();
        let mut base = self.campaign.clone();
        base.reserve_ids(base.next_id()?.max(counter.map_or(0, |c| c.next())));
        let campaign = base.updated(CampaignUpdate {
            current,
            title: title.into(),
            gold: runtime.actor_gold(selected),
            active,
            party,
            locations: self.travel(exits),
            quests: self.journal(runtime)?,
        })?;
        let old = self.worlds.get(&current);
        let mut ids = if old.is_some() {
            self.spawns.get(&current).cloned().unwrap_or_default()
        } else {
            BTreeMap::new()
        };
        if old.is_some() {
            ids.extend(&runtime.saved_spawns);
        }
        let bytes = world::save_world(runtime, current, old, provider, plan, &mut ids)?;
        self.spawns.insert(current, ids);
        let next = campaign.next_id()?;
        if let Some(counter) = counter {
            counter.set(counter.next().max(next));
        }
        self.campaign = campaign;
        self.worlds.insert(current, bytes);
        Ok(())
    }
}
