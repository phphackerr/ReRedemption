//! Save and restore simulation state. The files themselves are read and written by re_save.
use super::*;
use anyhow::ensure;
use re_save::{
    nsg::{CampaignUpdate, NsgFile},
    nsw,
    thing::MakeThing,
};
mod campaign;
mod dynamic;
pub(crate) mod origins;
mod party;
mod quests;
mod restore_world;
mod scripts;
mod templates;
mod world;
pub use party::SavedCompanion;
pub use re_save::nsg::SavedActor;

/// The guids the things of a location's scene went by when the location was saved.
#[derive(Clone, Debug, Default)]
pub struct SavedSceneGuids {
    /// By the index of the thing in the base layer, then in the location's own layer.
    base: BTreeMap<usize, u32>,
    location: BTreeMap<usize, u32>,
    /// The guids of the actors' unarmed weapons, by layer and index as above.
    base_unarmed: BTreeMap<usize, u32>,
    location_unarmed: BTreeMap<usize, u32>,
    /// What the actors carried, by layer and index as above.
    base_items: BTreeMap<usize, Vec<re_save::nsg::ItemUpdate>>,
    location_items: BTreeMap<usize, Vec<re_save::nsg::ItemUpdate>>,
}

impl SavedSceneGuids {
    /// Gives the things of the scene the guids they were saved with; things the save does not
    /// list take new ones. `layer_offsets` gives where each scene layer's things begin.
    pub fn number(
        &self,
        counter: &crate::codex::host::GuidCounter,
        instances: &[re_scene::RenderSceneInstance],
        layer_offsets: &[usize],
    ) -> re_scene::templates::ThingGuids {
        let end = self
            .base
            .values()
            .chain(self.location.values())
            .chain(self.base_unarmed.values())
            .chain(self.location_unarmed.values())
            .chain(
                self.base_items
                    .values()
                    .chain(self.location_items.values())
                    .flatten()
                    .map(|item| &item.guid),
            )
            .max()
            .map_or(1, |guid| guid.saturating_add(1));
        counter.set(counter.next().max(end));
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
            let (saved, unarmed) = if layer == 0 && self.has_base(layer_offsets) {
                (self.base.get(&local), self.base_unarmed.get(&local))
            } else {
                (self.location.get(&local), self.location_unarmed.get(&local))
            };
            // An actor's unarmed weapon was saved with it, under its guid.
            if let Some(&weapon) = unarmed {
                guids.set_made(
                    index,
                    vec![(re_scene::templates::MadeFirst::UnarmedWeapon, weapon)],
                );
            }
            let guid = match saved {
                Some(&guid) => guid,
                None => {
                    // A thing the save does not list is made afresh, with what its template
                    // makes first.
                    let made = instance
                        .made_first
                        .iter()
                        .map(|&made| (made, counter.take()))
                        .collect();
                    guids.set_made(index, made);
                    counter.take()
                }
            };
            guids.insert(index, guid);
        }
        guids
    }

    /// Whether the first of the scene's layers is the one its level goes by. A scene of one
    /// layer may be either.
    fn has_base(&self, layer_offsets: &[usize]) -> bool {
        layer_offsets.len() > 1 || !self.base.is_empty()
    }

    /// What each saved actor of the scene carried, by the index of the actor in the scene.
    /// `layer_offsets` gives where each scene layer's things begin.
    pub fn items(
        &self,
        layer_offsets: &[usize],
    ) -> impl Iterator<Item = (usize, &[re_save::nsg::ItemUpdate])> {
        let base = layer_offsets.first().copied().unwrap_or(0);
        let location = layer_offsets.last().copied().unwrap_or(0);
        let has_base = self.has_base(layer_offsets);
        let has_location = layer_offsets.len() > 1 || !has_base;
        self.base_items
            .iter()
            .filter(move |_| has_base)
            .map(move |(&index, items)| (base + index, items.as_slice()))
            .chain(
                self.location_items
                    .iter()
                    .filter(move |_| has_location)
                    .map(move |(&index, items)| (location + index, items.as_slice())),
            )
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
    /// The guid the next thing made in the game takes, as the save left it.
    pub fn next_thing_guid(&self) -> Result<u32> {
        Ok(self.campaign.next_id()?)
    }

    /// The guid the next effect given in the game takes, as the save left it.
    pub fn next_effect_guid(&self) -> u32 {
        self.campaign.next_effect_id()
    }

    /// The guids of the things of `location` as it was saved, if it was.
    pub fn scene_guids(&self, location: &str) -> Option<SavedSceneGuids> {
        let index = self
            .campaign
            .locations
            .iter()
            .position(|l| l.name.eq_ignore_ascii_case(location))?;
        let world = nsw::parse_nsw(self.worlds.get(&index)?, index).ok()?;
        let mut guids = SavedSceneGuids::default();
        for obj in &world.objects {
            let (things, unarmed, items) = match obj.layer {
                nsw::SceneLayer::Base => (
                    &mut guids.base,
                    &mut guids.base_unarmed,
                    &mut guids.base_items,
                ),
                nsw::SceneLayer::Location => (
                    &mut guids.location,
                    &mut guids.location_unarmed,
                    &mut guids.location_items,
                ),
                nsw::SceneLayer::Dynamic => continue,
            };
            things.insert(obj.index, obj.guid);
            if let Some(carried) = &obj.inventory {
                items.insert(obj.index, carried.clone());
            }
            if let Some(weapon) = obj.unarmed {
                unarmed.insert(obj.index, weapon);
            }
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
            runtime.number_effects_from(self.campaign.next_effect_id());
        }
        Ok(())
    }
    pub fn restore(&self, runtime: &mut GameRuntime) -> Result<()> {
        let guid = runtime.current_player_guid();
        ensure!(
            runtime.world_state.players.contains_key(&guid),
            "Scene has no player"
        );
        party::restore(
            &self.campaign.party[self.campaign.active],
            runtime,
            guid,
            self.campaign.gold,
        );
        let companions = self
            .campaign
            .party
            .iter()
            .enumerate()
            .filter(|(n, _)| *n != self.campaign.active)
            .map(|(_, saved)| saved);
        for saved in companions {
            let id = saved.guid as i32;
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
        runtime.number_effects_from(self.campaign.next_effect_id());
        runtime.initial_events.clear();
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

        let origins = origins::Origins::new(runtime, provider, &self.campaign);
        let sector_at = |pos| {
            let level = plan.level.as_ref()?;
            re_scene::containing_sector_index(&level.sector_topology, pos, None)
        };
        let (active, party) = party::capture(
            &self.campaign,
            runtime,
            pos,
            yaw,
            sector,
            sector_at,
            &origins,
        )?;
        // The save counts guids on from the game, so whatever it numbers is new to the game.
        let counter = runtime.thing_guid_counter();
        let mut base = self.campaign.clone();
        base.reserve_ids(base.next_id()?.max(counter.map_or(0, |c| c.next())));
        let effects = runtime.effect_guid_counter();
        base.reserve_effect_ids(effects.map_or(0, |c| c.next()));
        let templates = re_scene::templates::load_default_template_files(provider)?;
        let make =
            |kind, guid, template: &str| templates::make_thing(&templates, kind, guid, template);
        let campaign = base.updated(CampaignUpdate {
            make: &make,
            current,
            title: title.into(),
            gold: runtime.actor_gold(selected),
            active,
            party,
            locations: self.travel(exits),
            quests: self.journal(runtime)?,
            chronicle_flags: exits.chronicle_flags.words(),
            state: campaign::saved_state(exits.chronicle.get()),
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
        let mut campaign = campaign;
        let mut next_script = campaign.next_script_id();
        let place = campaign.campaign().locations[current].clone();
        let bytes = world::save_world(
            runtime,
            (current, &place),
            old,
            provider,
            plan,
            &mut ids,
            &mut next_script,
            &make,
            &origins,
        )?;
        campaign.reserve_script_ids(next_script);
        self.spawns.insert(current, ids);
        let next = campaign.next_id()?;
        if let Some(counter) = counter {
            counter.set(counter.next().max(next));
        }
        if let Some(effects) = effects {
            effects.set(effects.next().max(campaign.next_effect_id()));
        }
        self.campaign = campaign;
        self.worlds.insert(current, bytes);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use re_scene::templates::MadeFirst;

    #[test]
    fn a_saved_actor_keeps_its_unarmed_weapon_and_a_new_one_makes_one() {
        let instance = |thing_index: usize, made_first| re_scene::RenderSceneInstance {
            made_first,
            weapon_overlay: false,
            thing_index,
            thing_guid: 0,
            template_name: None,
            actor_npc_reference: None,
            display_name_key: None,
            thing_type: Some(0),
            thing_flags: None,
            collide_type: 0,
            collide_radius_bits: 0,
            collide_height_bits: 0,
            proximity_radius_bits: 0,
            container_flags: 0,
            container_health_bits: 0,
            treasure_class: None,
            actor_health_bits: None,
            actor_max_health_bits: None,
            actor_walk_speed_bits: None,
            actor_run_speed_bits: None,
            actor_base_stat_bits: Vec::new(),
            actor_soak_bits: [0; 10],
            actor_archetype: None,
            actor_flags: None,
            actor_experience: None,
            model_name: None,
            model_loaded: false,
            model_materials: Vec::new(),
            head_model_name: None,
            head_motion_set_name: None,
            head_drawable_index: None,
            embedded_static_materials: Vec::new(),
            motion_set_name: None,
            drawable_index: None,
            render_flags_defined: false,
            model_flags_defined: false,
            frame_count: 1,
            first_frame_position: None,
            first_frame_aux_vector: None,
            sector_links: Vec::new(),
            surface_values: Vec::new(),
        };

        let item = |guid| re_save::nsg::ItemUpdate {
            guid,
            template: "sword".into(),
            kind: re_save::thing::KIND_WEAPON,
            charges: 0,
            flags: None,
            placement: None,
            given: Vec::new(),
            held: false,
            state: Default::default(),
        };
        let saved = SavedSceneGuids {
            base: [(0, 272)].into(),
            location: [(0, 276)].into(),
            base_unarmed: [(0, 271)].into(),
            location_unarmed: [(0, 275)].into(),
            base_items: BTreeMap::new(),
            location_items: [(0, vec![item(280)])].into(),
        };
        let counter = crate::codex::host::GuidCounter::default();
        let guids = saved.number(
            &counter,
            &[
                instance(0, vec![MadeFirst::UnarmedWeapon]),
                instance(1, vec![MadeFirst::UnarmedWeapon]),
                instance(2, vec![MadeFirst::UnarmedWeapon]),
            ],
            &[0, 2],
        );
        assert_eq!((guids.unarmed_weapon(0), guids.guid(0)), (Some(271), 272));
        // A thing the save does not list is made afresh past every saved guid, those of
        // what the actors carried among them.
        assert_eq!((guids.unarmed_weapon(1), guids.guid(1)), (Some(281), 282));
        assert_eq!((guids.unarmed_weapon(2), guids.guid(2)), (Some(275), 276));
        // The things carried are those of the actor at that index of its layer.
        let items: Vec<_> = saved.items(&[0, 2]).collect();
        assert_eq!(items.len(), 1);
        assert_eq!((items[0].0, items[0].1[0].guid), (2, 280));
    }
}
