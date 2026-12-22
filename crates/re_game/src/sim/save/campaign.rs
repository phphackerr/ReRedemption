//! Build the initial travel graph and apply changes to exits.
use super::*;
use re_save::nsg::{Exit, Location, SavedLocation};

/// No chronicle leads to the first entrance of its first place: a save with that never knew.
fn chronicle_state(saved: &re_save::nsg::ChronicleState) -> crate::ChronicleState {
    let place = |place: [u32; 2]| (place != [0; 2]).then(|| place.map(|n| n as i32).into());
    crate::ChronicleState {
        script: saved.script.clone(),
        portal: place(saved.portal),
        revive: place(saved.revive),
        weather: saved.weather.clone(),
    }
}

/// The state as a save keeps it.
pub(super) fn saved_state(state: crate::ChronicleState) -> re_save::nsg::ChronicleState {
    let place = |place: Option<(i32, i32)>| {
        let (place, entrance) = place.unwrap_or_default();
        [place as u32, entrance as u32]
    };
    re_save::nsg::ChronicleState {
        portal: place(state.portal),
        revive: place(state.revive),
        script: state.script,
        weather: state.weather,
    }
}

impl SaveGame {
    pub fn new_game(info: &re_scene::ChronicleInfo, player: &str) -> Result<Self> {
        let mut locations = Vec::new();
        for location in &info.locations {
            let mut endpoints = Vec::new();
            for exit in info
                .exits
                .iter()
                .filter(|e| e.from_location.eq_ignore_ascii_case(&location.name))
            {
                let Ok(index) = usize::try_from(exit.exit_num) else {
                    continue;
                };
                ensure!(index < 64, "Invalid exit");
                let Some(target) = info
                    .locations
                    .iter()
                    .position(|l| l.name.eq_ignore_ascii_case(&exit.to_location))
                else {
                    continue;
                };
                if index >= endpoints.len() {
                    endpoints.resize(
                        index + 1,
                        Exit {
                            flags: 0,
                            target: u32::MAX,
                            entrance: 0,
                        },
                    );
                }
                endpoints[index] = Exit {
                    flags: exit.flags,
                    target: target as u32,
                    entrance: exit.entrance_num as i32,
                };
            }

            locations.push(Location {
                name: location.name.clone(),
                flags: location.flags,
                level_name: location.level_name.clone(),
                initial_scene_name: location.initial_scene_name.clone(),
                map_nui_name: location.map_nui_name.clone(),
                map_location_name: location.map_location_name.clone(),
                exits: endpoints,
            });
        }
        let name = format!("{}.nsc", asset_stem_key(&info.name));
        let campaign = NsgFile::create(
            &name,
            &locations,
            info.metafile_name.as_deref().unwrap_or_default(),
            player,
        )?;
        Ok(Self::from_campaign(campaign))
    }

    pub fn exits(&self) -> Result<SequenceExitState> {
        let mut state = SequenceExitState {
            chronicle_flags: crate::ChronicleFlags::from_words(self.campaign.chronicle_flags()),
            chronicle: crate::ChronicleMemory::new(chronicle_state(&self.campaign.state())),
            ..Default::default()
        };
        for location in &self.campaign.locations {
            let key = asset_stem_key(&location.name);
            state.location_flags.learn(&location.name, location.flags);
            if !location.scene.is_empty() {
                state
                    .changed_scenes
                    .insert(key.clone(), location.scene.clone());
            }
            for (index, exit) in location.exits.iter().enumerate() {
                let Some(dest) = self.campaign.locations.get(exit.target as usize) else {
                    continue;
                };
                let k = (key.clone(), index as i32);
                state
                    .changed_exits
                    .insert(k.clone(), (dest.name.clone(), exit.entrance));
                if exit.flags & 1 != 0 {
                    state.closed_exits.insert(k);
                } else {
                    state.open_exits.insert(k);
                }
            }
        }
        Ok(state)
    }

    pub(super) fn travel(&self, exits: &SequenceExitState) -> Vec<SavedLocation> {
        let mut locations = self.campaign.locations.clone();
        for l in &mut locations {
            if let Some(scene) = exits.changed_scene(&l.name) {
                l.scene = scene.to_owned();
            }
            l.flags = exits.location_flags.get(&l.name).unwrap_or(l.flags);
            for (index, exit) in l.exits.iter_mut().enumerate() {
                let n = index as i32;
                if exits.is_closed(&l.name, n) {
                    exit.flags |= 1;
                }
                if exits.is_open(&l.name, n) {
                    exit.flags &= !1;
                }
                if let Some((name, entrance)) = exits.changed_exit_target(&l.name, n)
                    && let Some(to) = self
                        .campaign
                        .locations
                        .iter()
                        .position(|l| l.name.eq_ignore_ascii_case(&name))
                {
                    exit.target = to as u32;
                    exit.entrance = entrance as i32;
                }
            }
        }
        locations
    }
}
