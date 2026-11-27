//! Character advancement: stat and discipline costs, spending and reverting.

use super::*;

pub fn player_status_key(archetype: u8, total_experience: i32) -> Option<&'static str> {
    const RANK_THRESHOLDS: [i32; 4] = [5_000, 10_000, 50_000, 200_000];
    const STATUS_KEYS: [[&str; 5]; 3] = [
        [
            "UI_STATUS_FLEDGELING",
            "UI_STATUS_NEONATE",
            "UI_STATUS_ANCILLAE",
            "UI_STATUS_ELDER",
            "UI_STATUS_METHUSELAH",
        ],
        [
            "UI_STATUS_GHOUL0",
            "UI_STATUS_GHOUL1",
            "UI_STATUS_GHOUL2",
            "UI_STATUS_GHOUL3",
            "UI_STATUS_GHOUL4",
        ],
        [
            "UI_STATUS_HUMAN0",
            "UI_STATUS_HUMAN1",
            "UI_STATUS_HUMAN2",
            "UI_STATUS_HUMAN3",
            "UI_STATUS_HUMAN4",
        ],
    ];
    let row = STATUS_KEYS.get(archetype as usize)?;
    let rank = RANK_THRESHOLDS.partition_point(|threshold| total_experience >= *threshold);
    row.get(rank).copied()
}

pub(crate) fn advancement_stat_cost(base_stat: f32) -> Option<i32> {
    if !base_stat.is_finite() || base_stat < 0.0 {
        return None;
    }
    let multiplier = if base_stat < 50.0 {
        4.0
    } else if base_stat < 60.0 {
        5.0
    } else if base_stat < 70.0 {
        6.0
    } else if base_stat < 80.0 {
        8.0
    } else if base_stat < 90.0 {
        10.0
    } else {
        15.0
    };
    Some((base_stat * multiplier).floor() as i32)
}

pub(crate) fn advancement_stat_enabled_for_archetype(stat: i32, archetype: u8) -> bool {
    // Every advancement button starts disabled after construction and is
    // selectively enabled. Stat 10 (`advFaith`) is the sole archetype-gated
    // row: it is enabled only for Human actors.
    stat != 10 || archetype == 2
}

pub(crate) fn advancement_discipline_cost(
    initial_xp_cost: i32,
    group_initial_xp_cost: i32,
    level: i32,
    first_in_group: bool,
    clan_multiplier: f32,
) -> Option<i32> {
    if initial_xp_cost < 0
        || group_initial_xp_cost < 0
        || !(-1..4).contains(&level)
        || !clan_multiplier.is_finite()
        || clan_multiplier < 0.0
    {
        return None;
    }
    let base_cost = if level == -1 && first_in_group {
        initial_xp_cost.saturating_add(group_initial_xp_cost) as f64
    } else {
        let coefficient = match level {
            -1 => 1.0f32,
            0 => 1.4f32,
            1 => 2.0f32,
            2 => 4.0f32,
            3 => 8.0f32,
            _ => return None,
        };
        initial_xp_cost as f64 * coefficient as f64
    };
    Some((base_cost * clan_multiplier as f64) as i32)
}

pub(crate) fn advancement_discipline_group_order(
    authored_group_order: &[String],
    definitions: &[re_formats::DisciplineDefinition],
    actor_disciplines: &BTreeSet<String>,
) -> Vec<String> {
    if !authored_group_order.is_empty() {
        return authored_group_order
            .iter()
            .filter(|group| {
                definitions.iter().any(|definition| {
                    definition.group.eq_ignore_ascii_case(group)
                        && actor_disciplines.contains(&definition.name)
                })
            })
            .cloned()
            .collect();
    }
    let mut seen = BTreeSet::new();
    definitions
        .iter()
        .filter(|definition| actor_disciplines.contains(&definition.name))
        .filter_map(|definition| {
            let group = definition.group.to_ascii_lowercase();
            seen.insert(group.clone()).then_some(group)
        })
        .collect()
}

impl GameRuntime {
    pub fn prepare_sequence_advancement(&mut self, player_guid: i32) -> bool {
        let scene_is_real = self
            .world_state
            .sequence
            .setup_advance
            .and_then(|setup| setup.scene)
            .and_then(|scene_handle| self.resolve_optional_string_handle(Some(scene_handle)))
            .is_some_and(|scene| !is_null_scene_name(&scene));
        prepare_sequence_advance_state(&mut self.world_state.sequence, scene_is_real);

        self.thing_game_types.get(&player_guid) == Some(&THING_TYPE_PLAYER)
    }

    pub fn advancement_snapshot(&self, player_guid: i32) -> Option<AdvancementSnapshot> {
        if self.thing_game_types.get(&player_guid) != Some(&THING_TYPE_PLAYER) {
            return None;
        }
        let actor = self.world_state.actor(player_guid)?;
        let player = self.world_state.players.get(&player_guid)?;
        let original_discipline_levels = self
            .sessions
            .first()
            .map(|session| {
                session
                    .session
                    .script_runtime
                    .host()
                    .actor_discipline_levels_named(player_guid)
                    .into_iter()
                    .map(|(name, level)| (name.to_ascii_lowercase(), level))
                    .collect()
            })
            .unwrap_or_default();
        Some(AdvancementSnapshot {
            player_guid,
            original_base_stat_bits: actor.base_stat_bits.clone(),
            original_stat_bits: actor.stat_bits.clone(),
            original_discipline_levels,
            original_unspent_experience: player.unspent_experience,
            original_total_experience: player.total_experience_awarded,
        })
    }

    pub fn advancement_stat_rows(
        &self,
        player_guid: i32,
    ) -> Vec<(i32, &'static str, f32, f32, Option<i32>)> {
        let Some(actor) = self.world_state.actor(player_guid) else {
            return Vec::new();
        };
        ADVANCEMENT_STAT_ROWS
            .iter()
            .map(|&(stat, name)| {
                let base = actor
                    .base_stat_bits
                    .get(&stat)
                    .copied()
                    .map(f32::from_bits)
                    .unwrap_or(0.0);
                let current = actor
                    .stat_bits
                    .get(&stat)
                    .copied()
                    .map(f32::from_bits)
                    .unwrap_or(base);
                let cost = self.advancement_stat_cost_for_player(player_guid, stat, base);
                (stat, name, base, current, cost)
            })
            .collect()
    }

    pub(crate) fn advancement_stat_cost_for_player(
        &self,
        player_guid: i32,
        stat: i32,
        base: f32,
    ) -> Option<i32> {
        if !advancement_stat_enabled_for_archetype(stat, self.actor_archetype_value(player_guid)) {
            return None;
        }
        // Players start with all ten visible advancement stats at max 100.
        if !base.is_finite() || base >= 100.0 {
            return None;
        }
        if let Some(clan) = self.player_clan_definitions.get(&player_guid) {
            let index = usize::try_from(stat).ok()?;
            if clan
                .stat_caps
                .get(index)
                .copied()
                .flatten()
                .is_some_and(|cap| cap <= base)
            {
                return None;
            }
            // Stat cost checks clan weakness bit 0x4 separately and rejects
            // Appearance even if the cap array would otherwise allow it.
            if stat == 13 && clan.weakness_flags & 0x4 != 0 {
                return None;
            }
        }
        advancement_stat_cost(base)
    }

    pub fn spend_advancement_stat(&mut self, player_guid: i32, stat: i32) -> bool {
        if !ADVANCEMENT_STAT_ROWS
            .iter()
            .any(|&(row_stat, _)| row_stat == stat)
        {
            return false;
        }
        let Some(actor) = self.world_state.actor(player_guid) else {
            return false;
        };
        let base = actor
            .base_stat_bits
            .get(&stat)
            .copied()
            .map(f32::from_bits)
            .unwrap_or(0.0);
        let Some(cost) = self.advancement_stat_cost_for_player(player_guid, stat, base) else {
            return false;
        };
        let Some(player) = self.world_state.players.get(&player_guid) else {
            return false;
        };
        if player.unspent_experience < cost {
            return false;
        }

        let mut updated = None;
        for session in &mut self.sessions {
            let host = session.session.script_runtime.host_mut();
            if host.actor_stat_bits_if_known(player_guid, stat).is_none() {
                continue;
            }
            if let Some((_, current_bits)) =
                host.apply_actor_base_stat_delta(player_guid, stat, 1.0)
            {
                updated = Some((host.actor_base_stat_bits(player_guid, stat), current_bits));
            }
        }
        let Some((base_bits, current_bits)) = updated else {
            return false;
        };
        if let Some(actor) = self.world_state.actors.get_mut(&player_guid) {
            actor.base_stat_bits.insert(stat, base_bits);
            actor.stat_bits.insert(stat, current_bits);
        }
        if let Some(player) = self.world_state.players.get_mut(&player_guid) {
            player.unspent_experience = player.unspent_experience.wrapping_sub(cost);
        }
        true
    }

    pub(crate) fn advancement_discipline_rows(
        &self,
        player_guid: i32,
    ) -> Vec<(String, i32, Option<i32>)> {
        let Some(session) = self.sessions.first() else {
            return Vec::new();
        };
        let host = session.session.script_runtime.host();
        let levels = host
            .actor_discipline_levels_named(player_guid)
            .into_iter()
            .map(|(name, level)| (name.to_ascii_lowercase(), level))
            .collect::<BTreeMap<_, _>>();
        host.discipline_definitions()
            .iter()
            .filter_map(|definition| {
                let level = levels.get(&definition.name).copied()?;
                Some((
                    definition.name.clone(),
                    level,
                    self.advancement_discipline_cost_for_player(
                        player_guid,
                        &definition.name,
                        level,
                    ),
                ))
            })
            .collect()
    }

    pub fn advancement_discipline_groups(&self, player_guid: i32) -> Vec<String> {
        let Some(session) = self.sessions.first() else {
            return Vec::new();
        };
        let host = session.session.script_runtime.host();
        let levels = host
            .actor_discipline_levels_named(player_guid)
            .into_iter()
            .map(|(name, _)| name.to_ascii_lowercase())
            .collect::<BTreeSet<_>>();
        advancement_discipline_group_order(
            &self.discipline_group_order,
            host.discipline_definitions(),
            &levels,
        )
    }

    pub fn advancement_discipline_group_icons(&self, groups: &[String]) -> Vec<String> {
        groups
            .iter()
            .map(|group| {
                self.discipline_group_definitions
                    .get(group)
                    .map(|definition| definition.icon.clone())
                    .unwrap_or_default()
            })
            .collect()
    }

    pub fn advancement_discipline_rows_for_group(
        &self,
        player_guid: i32,
        group_index: usize,
    ) -> Vec<(String, String, i32, Option<i32>)> {
        let Some(group) = self
            .advancement_discipline_groups(player_guid)
            .get(group_index)
            .cloned()
        else {
            return Vec::new();
        };
        let Some(session) = self.sessions.first() else {
            return Vec::new();
        };
        let host = session.session.script_runtime.host();
        let levels = host
            .actor_discipline_levels_named(player_guid)
            .into_iter()
            .map(|(name, level)| (name.to_ascii_lowercase(), level))
            .collect::<BTreeMap<_, _>>();
        host.discipline_definitions()
            .iter()
            .filter(|definition| definition.group.eq_ignore_ascii_case(&group))
            .filter_map(|definition| {
                let level = levels.get(&definition.name).copied()?;
                Some((
                    definition.name.clone(),
                    definition.icon.clone(),
                    level,
                    self.advancement_discipline_cost_for_player(
                        player_guid,
                        &definition.name,
                        level,
                    ),
                ))
            })
            .collect()
    }

    pub(crate) fn advancement_discipline_cost_for_player(
        &self,
        player_guid: i32,
        discipline_name: &str,
        level: i32,
    ) -> Option<i32> {
        if !(-1..4).contains(&level) {
            return None;
        }
        let session = self.sessions.first()?;
        let host = session.session.script_runtime.host();
        let definition = host.discipline_definition(discipline_name)?;
        let actor = self.world_state.actor(player_guid)?;
        if !definition.stat_checks.iter().flatten().all(|check| {
            let value = actor
                .stat_bits
                .get(&check.stat)
                .copied()
                .map(f32::from_bits)
                .unwrap_or(0.0);
            if check.value <= 0 {
                value <= check.value.saturating_abs() as f32
            } else {
                value >= check.value as f32
            }
        }) {
            return None;
        }

        let group_name = definition.group.to_ascii_lowercase();
        let multiplier = self
            .player_clan_definitions
            .get(&player_guid)
            .map(|clan| {
                if clan.weakness_flags & 0x2 != 0
                    || !clan
                        .discipline_groups
                        .iter()
                        .flatten()
                        .any(|group| group.eq_ignore_ascii_case(&group_name))
                {
                    1.25f32
                } else {
                    1.0f32
                }
            })
            .unwrap_or(1.25);

        let first_in_group = host
            .discipline_definitions()
            .iter()
            .find(|candidate| candidate.group.eq_ignore_ascii_case(&definition.group))
            .is_some_and(|first| first.name == definition.name);
        let group_cost = self
            .discipline_group_definitions
            .get(&group_name)
            .map(|group| group.initial_xp_cost)
            .unwrap_or(0);
        advancement_discipline_cost(
            definition.initial_xp_cost,
            group_cost,
            level,
            first_in_group,
            multiplier,
        )
    }

    pub fn advancement_discipline_definition(
        &self,
        discipline_name: &str,
    ) -> Option<re_formats::DisciplineDefinition> {
        self.sessions
            .first()?
            .session
            .script_runtime
            .host()
            .discipline_definition(discipline_name)
            .cloned()
    }

    pub fn spend_advancement_discipline(
        &mut self,
        player_guid: i32,
        discipline_name: &str,
    ) -> bool {
        let Some((current_level, cost)) = self
            .advancement_discipline_rows(player_guid)
            .into_iter()
            .find(|(name, _, _)| name.eq_ignore_ascii_case(discipline_name))
            .and_then(|(_, level, cost)| cost.map(|cost| (level, cost)))
        else {
            return false;
        };
        let Some(player) = self.world_state.players.get(&player_guid) else {
            return false;
        };
        if player.unspent_experience < cost {
            return false;
        }

        let new_level = current_level + 1;
        let definitions = self
            .sessions
            .first()
            .map(|session| {
                session
                    .session
                    .script_runtime
                    .host()
                    .discipline_definitions()
                    .to_vec()
            })
            .unwrap_or_default();
        let next_name = definitions
            .iter()
            .position(|definition| definition.name.eq_ignore_ascii_case(discipline_name))
            .and_then(|index| {
                let group = definitions[index].group.clone();
                definitions[index + 1..]
                    .iter()
                    .find(|definition| definition.group.eq_ignore_ascii_case(&group))
                    .map(|definition| definition.name.clone())
            });

        let mut world_levels = None;
        for session in &mut self.sessions {
            let host = session.session.script_runtime.host_mut();
            if host
                .seed_actor_discipline_name(player_guid, discipline_name, new_level, None)
                .is_none()
            {
                continue;
            }
            if let Some(next_name) = next_name.as_deref()
                && !host
                    .actor_discipline_levels_named(player_guid)
                    .iter()
                    .any(|(name, _)| name.eq_ignore_ascii_case(next_name))
            {
                host.seed_actor_discipline_name(player_guid, next_name, -1, None);
            }
            if world_levels.is_none() {
                world_levels = Some(host.actor_discipline_levels_with_handles(player_guid));
            }
        }
        let Some(world_levels) = world_levels else {
            return false;
        };
        if let Some(actor) = self.world_state.actors.get_mut(&player_guid) {
            actor.discipline_levels = world_levels
                .into_iter()
                .map(|(handle, _, level)| (Some(handle), level))
                .collect();
        }
        if let Some(player) = self.world_state.players.get_mut(&player_guid) {
            player.unspent_experience = player.unspent_experience.wrapping_sub(cost);
        }
        true
    }

    pub fn reset_advancement(&mut self, state: &AdvancementSnapshot) {
        let player_guid = state.player_guid;
        let mut restored_world_levels = None;
        if let Some(actor) = self.world_state.actors.get_mut(&player_guid) {
            actor.base_stat_bits = state.original_base_stat_bits.clone();
            actor.stat_bits = state.original_stat_bits.clone();
        }
        if let Some(player) = self.world_state.players.get_mut(&player_guid) {
            player.unspent_experience = state.original_unspent_experience;
            player.total_experience_awarded = state.original_total_experience;
        }
        for session in &mut self.sessions {
            let host = session.session.script_runtime.host_mut();
            for (&stat, &bits) in &state.original_base_stat_bits {
                host.seed_actor_base_stat_bits(player_guid, stat, bits);
            }
            for (&stat, &bits) in &state.original_stat_bits {
                host.seed_actor_stat_bits(player_guid, stat, bits);
            }
            let disciplines = state
                .original_discipline_levels
                .iter()
                .map(|(name, &level)| (name.clone(), level))
                .collect::<Vec<_>>();
            let restored = host.replace_actor_discipline_levels_named(player_guid, &disciplines);
            if restored_world_levels.is_none() {
                restored_world_levels = Some(restored);
            }
        }
        if let (Some(actor), Some(restored)) = (
            self.world_state.actors.get_mut(&player_guid),
            restored_world_levels,
        ) {
            actor.discipline_levels = restored
                .into_iter()
                .map(|(handle, _, level)| (Some(handle), level))
                .collect();
        }
    }
}
