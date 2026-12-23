//! Apply a loaded campaign and capture the current session.
use super::*;
impl WindowShell {
    pub(in crate::app) fn load_slot(&mut self, n: u8) -> Result<()> {
        self.saves.writing.finish();
        let save = read_slot(&directory(&self.game_data, n))?;
        let progress = self.slot_progress(&save)?;
        let exits = save.exits()?;
        let request = WindowLoadRequest::Chronicle {
            chronicle: save.campaign.chronicle.clone(),
            location: Some(save.campaign.locations[save.campaign.current].name.clone()),
            entrance: None,
        };
        self.try_scene_request(request, None, Some((&save, exits, progress)))?;
        self.saves.loaded = Some(save);
        Ok(())
    }
}

impl WindowShell {
    /// The name a saved game gets unless the player changes it: where they are and how long
    /// they have played.
    pub(super) fn save_title(&self) -> String {
        let place = self
            .scene_path
            .as_deref()
            .and_then(scene_title_key)
            .and_then(|key| self.localized_strings.get(&key.to_ascii_lowercase()))
            .filter(|title| !title.starts_with("<>"))
            .cloned()
            .or_else(|| {
                let (_, location) = self.current_chronicle_context()?;
                Some(location.to_owned())
            })
            .unwrap_or_else(|| "<unknown scene>".into());
        let now = re_core::clock::now();
        let played = self
            .script_runtime
            .as_ref()
            .map_or(0, |runtime| runtime.current_game_time_ms(now) / 1000);
        let (hours, minutes, seconds) = (played / 3600, played / 60 % 60, played % 60);
        format!("{place} ({hours:02}:{minutes:02}:{seconds:02})")
    }

    /// The game as it is now, called `title`. The campaign in memory is brought up to date rather than copied;
    /// if that fails it is left as it was.
    pub(in crate::app) fn snapshot_slot(&mut self, title: Option<&str>) -> Result<SaveGame> {
        let mut kept = self.saves.loaded.take();
        let result = self.snapshot_into(&mut kept, title);
        if result.is_err() {
            self.saves.loaded = kept;
        }
        result
    }

    /// Updates the campaign in `kept`, taking it out; on failure it stays there as it was.
    fn snapshot_into(&self, kept: &mut Option<SaveGame>, title: Option<&str>) -> Result<SaveGame> {
        let (chronicle, location) = match self.current_request.as_ref() {
            Some(
                WindowLoadRequest::Chronicle {
                    chronicle,
                    location: Some(location),
                    ..
                }
                | WindowLoadRequest::ChronicleScene {
                    chronicle,
                    location,
                    ..
                },
            ) => (chronicle, location),
            _ => bail!("Saving requires a chronicle"),
        };
        let runtime = self.script_runtime.as_ref().context("No active game")?;
        let player = self.player.as_ref().context("No player")?;
        let reuse = kept
            .as_ref()
            .is_some_and(|s| asset_stem_key(&s.campaign.chronicle) == asset_stem_key(chronicle));
        let mut save = if reuse {
            kept.take().context("No campaign")?
        } else {
            let info = re_scene::load_chronicle(&self.provider, chronicle)?;
            let name = runtime
                .thing_template_name(runtime.current_player_guid())
                .or(info.player_template.clone())
                .context("Missing player template")?;
            SaveGame::new_game(&info, &name)?
        };
        let title = title.map_or_else(|| self.save_title(), str::to_owned);
        let yaw = player.visual.map_or(
            player.controller.yaw_radians.to_degrees() + PLAYER_VISUAL_YAW_OFFSET_DEGREES,
            |v| v.yaw_degrees,
        );
        let mut exits = self.sequence_exit_state.clone();
        exits.apply_script_runtime(runtime);
        let before = save.campaign.elapsed_ms();
        let ms = runtime.current_game_time_ms(re_core::clock::now());
        save.campaign.set_elapsed_ms(ms);
        let result = self
            .scene_plan
            .as_ref()
            .context("No save scene")
            .and_then(|plan| {
                save.update(
                    runtime,
                    location,
                    &title,
                    player.controller.position,
                    yaw,
                    player.current_sector_index,
                    &exits,
                    &self.provider,
                    plan,
                )
            });
        if let Err(error) = result {
            if reuse {
                save.campaign.set_elapsed_ms(before);
                *kept = Some(save);
            }
            return Err(error);
        }
        Ok(save)
    }

    /// Saves the game in slot `n` in place of what is there.
    pub(in crate::app) fn save_slot(&mut self, n: u8, title: Option<&str>) -> Result<()> {
        let save = self.snapshot_slot(title)?;
        self.saves.writing.finish();
        let written = write_slot(&self.game_data, n, &save, true);
        // The campaign is up to date whether or not the slot could take it.
        self.saves.loaded = Some(save);
        written
    }
}

impl WindowShell {
    // Keep visited locations in memory. Only an explicit save commits a slot.
    pub(crate) fn remember_departure(&mut self, request: &WindowLoadRequest) {
        let (WindowLoadRequest::Chronicle { chronicle, .. }
        | WindowLoadRequest::ChronicleScene { chronicle, .. }) = request
        else {
            return;
        };
        if self.current_request.is_none() {
            return;
        }
        let save = match self.snapshot_slot(None) {
            Ok(save) => save,
            Err(error) => {
                tracing::warn!("location state not kept: {error:#}");
                return;
            }
        };
        // Whoever leads the party goes on leading it, also into a chronicle that names no
        // player of its own.
        match self.slot_progress(&save) {
            Ok(progress) => {
                self.persistent_rpg_state.saved_companions = progress.saved_companions;
                self.persistent_rpg_state.saved_template = progress.saved_template;
            }
            Err(error) => tracing::warn!("party not kept: {error:#}"),
        }
        let same_chronicle = asset_stem_key(chronicle) == asset_stem_key(&save.campaign.chronicle);
        self.saves.loaded = same_chronicle.then_some(save);
    }

    /// What the player carries goes with them into the next scene, laid out as it was.
    pub(crate) fn carry_player_inventory(&mut self) {
        let Some(runtime) = self.script_runtime.as_ref() else {
            return;
        };
        let player_guid = runtime.current_player_guid();
        if !runtime.world_state.players.contains_key(&player_guid) {
            return;
        }
        let carried = runtime.carried_items(player_guid);
        let names = carried.iter().map(|item| item.template_name.clone());
        let plans = match self
            .render_build_cache
            .saved_inventory_plan(&self.provider, names)
        {
            Ok(plans) if plans.len() == carried.len() => plans,
            Ok(_) => {
                tracing::warn!("inventory not carried: an item has no template");
                return;
            }
            Err(error) => {
                tracing::warn!("inventory not carried: {error:#}");
                return;
            }
        };
        self.persistent_rpg_state.saved_inventory = Some(
            plans
                .into_iter()
                .zip(carried)
                .map(|(mut plan, item)| {
                    plan.guid = Some(item.guid);
                    plan.slot_code = item.slot_code;
                    plan.item_flags = item.flags;
                    plan.charges = item.charges;
                    plan.grid_cell = item.grid_cell;
                    plan
                })
                .collect(),
        );
    }

    pub(super) fn slot_progress(&mut self, save: &SaveGame) -> Result<PersistentRpgState> {
        let actor = &save.campaign.party[save.campaign.active];
        let mut progress = save.progress()?;
        let mut inventory = |actor: &re_game::sim::save::SavedActor| -> Result<Vec<_>> {
            let names = actor.items.iter().map(|i| i.template.clone());
            let mut items = self
                .render_build_cache
                .saved_inventory_plan(&self.provider, names)?;
            anyhow::ensure!(
                items.len() == actor.items.len(),
                "Missing inventory template"
            );
            for (item, record) in items.iter_mut().zip(&actor.items) {
                item.guid = Some(record.guid);
                // What is in hand lies nowhere until it is taken there again.
                item.slot_code = if record.held { 0 } else { record.slot };
                item.item_flags = record.flags;
                item.charges = record.charges;
                item.grid_cell = (!record.held).then_some(record.grid);
            }
            Ok(items)
        };
        progress.saved_inventory = Some(inventory(actor)?);
        progress.leader_guid = Some(actor.guid);
        progress.leader_unarmed_guid = actor.unarmed.as_ref().map(|weapon| weapon.guid);
        for (i, other) in save.campaign.party.iter().enumerate() {
            if i == save.campaign.active {
                continue;
            }
            progress
                .saved_companions
                .push(re_game::sim::save::SavedCompanion {
                    guid: other.guid,
                    unarmed_guid: other.unarmed.as_ref().map(|weapon| weapon.guid),
                    name: other.name.clone(),
                    position: other.position.map(f32::to_bits),
                    yaw: other.yaw.to_bits(),
                    inventory: inventory(other)?,
                });
        }
        progress.saved_looks = save
            .campaign
            .party
            .iter()
            .map(|member| {
                let look = re_game::sim::PersistentPlayerLook {
                    model_name: member.look.model.clone(),
                    head_model_name: member.player.head_model.clone(),
                    foley_name: member.look.motion_set.clone(),
                };
                (member.guid as i32, look)
            })
            .collect();
        progress.item_states = save
            .campaign
            .party
            .iter()
            .flat_map(|member| &member.items)
            .map(|item| (item.guid as i32, item.state.clone()))
            .collect();
        progress.held_items = save
            .campaign
            .party
            .iter()
            .filter_map(|member| {
                let held = member.items.iter().find(|item| item.held)?;
                Some((member.guid as i32, held.guid as i32))
            })
            .collect();
        progress.saved_template = Some(actor.name.clone());
        Ok(progress)
    }
}
