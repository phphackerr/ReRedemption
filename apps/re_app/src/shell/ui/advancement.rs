//! Advancement and character pane frames.

use super::*;

pub(crate) fn advancement_released_control(
    pressed: Option<re_ui::AdvancementPressedControl>,
    hovered: Option<re_ui::AdvancementPressedControl>,
) -> Option<re_ui::AdvancementPressedControl> {
    (pressed.is_some()
        && pressed == hovered
        && !matches!(pressed, Some(re_ui::AdvancementPressedControl::Tab(_))))
    .then_some(pressed)
    .flatten()
}

pub(crate) fn advancement_hint_key_at_point(
    point: [f32; 2],
    width: u32,
    height: u32,
    ui_scale: Option<f32>,
) -> Option<&'static str> {
    if point_in_rect(
        point,
        re_ui::advancement_overlay_reset_rect(width, height, ui_scale),
    ) {
        Some("UI_ADVANCEMENT_REVERTCHAR")
    } else if point_in_rect(
        point,
        re_ui::advancement_overlay_ok_rect(width, height, ui_scale),
    ) {
        Some("UI_ADVANCEMENT_DONE")
    } else {
        None
    }
}

pub(crate) fn advancement_cost_hint(template: &str, name: &str, cost: i32) -> String {
    template
        .replacen("%s", name, 1)
        .replacen("%d", &cost.to_string(), 1)
}

pub(crate) fn advancement_cost_hint_color(unspent_experience: i32, cost: i32) -> u32 {
    if unspent_experience >= cost {
        0xffff_ffff
    } else {
        0xffff_0000
    }
}

pub(crate) fn advancement_stat_name_key(stat: i32) -> Option<&'static str> {
    match stat {
        0 => Some("RPG_STAT_STRENGTH"),
        1 => Some("RPG_STAT_DEXTERITY"),
        2 => Some("RPG_STAT_STAMINA"),
        3 => Some("RPG_STAT_PERCEPTION"),
        4 => Some("RPG_STAT_INTELLIGENCE"),
        5 => Some("RPG_STAT_WITS"),
        10 => Some("RPG_STAT_FAITH"),
        11 => Some("RPG_STAT_CHARISMA"),
        12 => Some("RPG_STAT_MANIPULATION"),
        13 => Some("RPG_STAT_APPEARANCE"),
        _ => None,
    }
}

pub(crate) fn advancement_soak_slice_index(value: f32) -> usize {
    // Effective soak is clamped to 0..100, multiplied by 0.01 then 7.0,
    // truncated toward zero, and finally the resulting image index is
    // saturated to 0..6.
    let scaled = value.clamp(0.0, 100.0) * 0.01 * 7.0;
    (scaled as i32).clamp(0, 6) as usize
}

#[cfg(test)]
#[test]
pub(crate) fn advancement_button_release_requires_same_pressed_control() {
    use re_ui::AdvancementPressedControl as Control;

    assert_eq!(
        advancement_released_control(Some(Control::Stat(0)), Some(Control::Stat(0))),
        Some(Control::Stat(0))
    );
    assert_eq!(
        advancement_released_control(Some(Control::Stat(0)), Some(Control::Stat(1))),
        None
    );
    assert_eq!(
        advancement_released_control(Some(Control::Reset), None),
        None
    );
    assert_eq!(advancement_released_control(None, Some(Control::Ok)), None);
    assert_eq!(
        advancement_released_control(Some(Control::Tab(2)), Some(Control::Tab(2))),
        None
    );
}

#[cfg(test)]
#[test]
pub(crate) fn advancement_hints_follow_authored_reset_and_ok_rects() {
    let reset = re_ui::advancement_overlay_reset_rect(640, 480, None);
    let ok = re_ui::advancement_overlay_ok_rect(640, 480, None);
    let center = |rect: [f32; 4]| [rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5];

    assert_eq!(
        advancement_hint_key_at_point(center(reset), 640, 480, None),
        Some("UI_ADVANCEMENT_REVERTCHAR")
    );
    assert_eq!(
        advancement_hint_key_at_point(center(ok), 640, 480, None),
        Some("UI_ADVANCEMENT_DONE")
    );
    assert_eq!(
        advancement_hint_key_at_point([0.0, 0.0], 640, 480, None),
        None
    );
}

#[cfg(test)]
#[test]
pub(crate) fn advancement_cost_hints_match_percent_s_percent_d_format() {
    assert_eq!(
        advancement_cost_hint("Cost to learn %s: %d", "Strength", 196),
        "Cost to learn Strength: 196"
    );
    assert_eq!(
        advancement_cost_hint("%s costs %d XP (%s)", "Awe", 500),
        "Awe costs 500 XP (%s)"
    );
    assert_eq!(advancement_stat_name_key(10), Some("RPG_STAT_FAITH"));
    assert_eq!(advancement_stat_name_key(9), None);
    assert_eq!(advancement_cost_hint_color(196, 196), 0xffff_ffff);
    assert_eq!(advancement_cost_hint_color(195, 196), 0xffff_0000);
}

#[cfg(test)]
#[test]
pub(crate) fn advancement_soak_slice_matches_seven_way_quantization() {
    assert_eq!(advancement_soak_slice_index(-10.0), 0);
    assert_eq!(advancement_soak_slice_index(14.0), 0);
    assert_eq!(advancement_soak_slice_index(15.0), 1);
    assert_eq!(advancement_soak_slice_index(50.0), 3);
    assert_eq!(advancement_soak_slice_index(99.0), 6);
    assert_eq!(advancement_soak_slice_index(100.0), 6);
    assert_eq!(advancement_soak_slice_index(500.0), 6);
}

pub(crate) fn advancement_row_at_point(
    point: [f32; 2],
    width: u32,
    height: u32,
    ui_scale: Option<f32>,
) -> Option<usize> {
    (0..ADVANCEMENT_STAT_ROWS.len()).find(|&row| {
        re_ui::advancement_overlay_stat_row_rect(width, height, ui_scale, row)
            .is_some_and(|rect| point_in_rect(point, rect))
    })
}

pub(crate) fn advancement_requirement_is_minimum(value: i32) -> bool {
    value > 0
}

impl WindowShell {
    pub(crate) fn game_advancement_player_name(&mut self, player_guid: i32) -> String {
        let (runtime_name, template_name) = {
            let Some(runtime) = self.script_runtime.as_ref() else {
                return String::new();
            };
            let runtime_name = runtime
                .world_state
                .players
                .get(&player_guid)
                .and_then(|player| runtime.resolve_optional_string_handle(player.name));
            (runtime_name, runtime.thing_template_name(player_guid))
        };
        if let Some(name) = runtime_name.filter(|name| !name.is_empty()) {
            return name;
        }
        let Some(template_name) = template_name else {
            return String::new();
        };
        self.render_build_cache
            .thing_template_metadata(&self.provider, &template_name)
            .ok()
            .flatten()
            .and_then(|metadata| game_fixed_string(&metadata.display_name_key))
            .map(|key| self.localized_rollover_string(&key))
            .filter(|name| !name.is_empty())
            .unwrap_or(template_name)
    }

    pub(crate) fn character_overlay_data(
        &mut self,
        player_guid: i32,
    ) -> Option<re_ui::AdvancementOverlayFrame> {
        let name = self.game_advancement_player_name(player_guid);
        let runtime = self.script_runtime.as_ref()?;
        let (earned_experience, total_experience) = runtime
            .world_state
            .players
            .get(&player_guid)
            .map(|player| (player.unspent_experience, player.total_experience_awarded))
            .unwrap_or_default();
        let (health, max_health) = runtime
            .world_state
            .actor(player_guid)
            .map(|actor| {
                (
                    f32::from_bits(actor.health_bits) as i32,
                    f32::from_bits(actor.max_health_bits) as i32,
                )
            })
            .unwrap_or_default();
        let archetype = runtime.actor_archetype_value(player_guid);
        let actor_stat = |stat: i32| {
            runtime
                .world_state
                .actor(player_guid)
                .and_then(|actor| actor.stat_bits.get(&stat).copied())
                .map(f32::from_bits)
                .unwrap_or(0.0) as i32
        };
        let (resource, max_resource, frenzy_or_faith) = if archetype == 2 {
            (actor_stat(17), actor_stat(18), actor_stat(10))
        } else {
            (actor_stat(6), actor_stat(16), actor_stat(8))
        };
        let humanity = actor_stat(7);
        let generation = match archetype {
            0 => actor_stat(9).to_string(),
            1 => self.localized_rollover_string("UI_GENERAL_GHOUL"),
            2 => self.localized_rollover_string("UI_GENERAL_HUMAN"),
            _ => String::new(),
        };
        let status = player_status_key(archetype, total_experience)
            .map(|key| self.localized_rollover_string(key))
            .unwrap_or_default();
        let clan_definition = (archetype != 2)
            .then(|| runtime.player_clan_definitions.get(&player_guid))
            .flatten();
        let clan = clan_definition
            .map(|clan| self.localized_rollover_string(&clan.name))
            .unwrap_or_default();
        let clan_icon = clan_definition.map(|clan| clan.icon.clone());
        let base_soak = runtime
            .world_state
            .actor(player_guid)
            .map(|actor| {
                std::array::from_fn(|index| f32::from_bits(actor.base_soak_bits[index]) as i32)
            })
            .unwrap_or([0; 3]);
        let current_soak_bits = runtime.actor_current_soak_bits(player_guid);
        let soak = std::array::from_fn(|index| f32::from_bits(current_soak_bits[index]) as i32);
        let elemental_soak =
            [4usize, 5, 6, 7, 3].map(|index| f32::from_bits(current_soak_bits[index]) as i32);
        let elemental_soak_slices = [4usize, 5, 6, 7, 3]
            .map(|index| advancement_soak_slice_index(f32::from_bits(current_soak_bits[index])));
        let weapon_damage_display = runtime.actor_active_weapon_damage_display(player_guid);
        let weapon_damage = weapon_damage_display.map(|(damage, _)| damage);
        let weapon_damage_type = weapon_damage_display
            .and_then(|(_, damage_type)| usize::try_from(damage_type).ok())
            .filter(|damage_type| *damage_type < 8)
            .unwrap_or(0);
        let stats = runtime
            .advancement_stat_rows(player_guid)
            .into_iter()
            .map(
                |(_, name, base_value, current_value, cost)| re_ui::AdvancementOverlayStatRow {
                    label: name.to_owned(),
                    base_value,
                    current_value,
                    cost,
                },
            )
            .collect();

        Some(re_ui::AdvancementOverlayFrame {
            name,
            total_experience,
            earned_experience,
            health,
            max_health,
            resource,
            max_resource,
            frenzy_or_faith,
            max_frenzy_or_faith: 100,
            humanity,
            max_humanity: 100,
            uses_mana_and_faith: archetype == 2,
            generation,
            status,
            clan,
            clan_icon,
            base_soak,
            soak,
            elemental_soak,
            elemental_soak_slices,
            weapon_damage,
            weapon_damage_type,
            stats,
            ..re_ui::AdvancementOverlayFrame::default()
        })
    }

    pub(crate) fn advancement_control_at_point(
        &self,
        point: [f32; 2],
        width: u32,
        height: u32,
        ui_scale: Option<f32>,
    ) -> Option<re_ui::AdvancementPressedControl> {
        let state = self.advancement.as_ref()?;
        let runtime = self.script_runtime.as_ref()?;

        if let Some(row) = advancement_row_at_point(point, width, height, ui_scale)
            && runtime
                .advancement_stat_rows(state.player_guid)
                .get(row)
                .is_some_and(|(stat, _, _, _, _)| {
                    *stat != 10 || runtime.actor_archetype_value(state.player_guid) == 2
                })
        {
            return Some(re_ui::AdvancementPressedControl::Stat(row));
        }

        let group_count = runtime
            .advancement_discipline_groups(state.player_guid)
            .len();
        let group_index = state
            .discipline_group_index
            .min(group_count.saturating_sub(1));
        let row_offset = state
            .discipline_row_offsets
            .get(&group_index)
            .copied()
            .unwrap_or(0);
        let discipline_rows =
            runtime.advancement_discipline_rows_for_group(state.player_guid, group_index);
        let visible_rows = discipline_rows.len().saturating_sub(row_offset).min(5);
        if let Some(row) =
            advancement_discipline_row_at_point(point, width, height, ui_scale, visible_rows)
            && discipline_rows.get(row_offset + row).is_some()
        {
            return Some(re_ui::AdvancementPressedControl::Discipline(row));
        }

        if state.discipline_tab_offset > 0
            && point_in_rect(
                point,
                re_ui::advancement_overlay_group_prev_rect(width, height, ui_scale),
            )
        {
            return Some(re_ui::AdvancementPressedControl::TabScrollLeft);
        }
        if state.discipline_tab_offset.saturating_add(5) < group_count
            && point_in_rect(
                point,
                re_ui::advancement_overlay_group_next_rect(width, height, ui_scale),
            )
        {
            return Some(re_ui::AdvancementPressedControl::TabScrollRight);
        }
        for slot in 0..5 {
            if state.discipline_tab_offset.saturating_add(slot) >= group_count {
                break;
            }
            if re_ui::advancement_overlay_group_tab_rect(width, height, ui_scale, slot)
                .is_some_and(|rect| point_in_rect(point, rect))
            {
                return Some(re_ui::AdvancementPressedControl::Tab(slot));
            }
        }
        if row_offset > 0
            && point_in_rect(
                point,
                re_ui::advancement_overlay_discipline_prev_rect(width, height, ui_scale),
            )
        {
            return Some(re_ui::AdvancementPressedControl::DisciplineScrollUp);
        }
        if row_offset.saturating_add(5) < discipline_rows.len()
            && point_in_rect(
                point,
                re_ui::advancement_overlay_discipline_next_rect(width, height, ui_scale),
            )
        {
            return Some(re_ui::AdvancementPressedControl::DisciplineScrollDown);
        }
        if point_in_rect(
            point,
            re_ui::advancement_overlay_reset_rect(width, height, ui_scale),
        ) {
            return Some(re_ui::AdvancementPressedControl::Reset);
        }
        if point_in_rect(
            point,
            re_ui::advancement_overlay_ok_rect(width, height, ui_scale),
        ) {
            return Some(re_ui::AdvancementPressedControl::Ok);
        }
        None
    }

    pub(crate) fn activate_script_advancement_control(
        &mut self,
        control: re_ui::AdvancementPressedControl,
    ) {
        match control {
            re_ui::AdvancementPressedControl::Stat(row) => self.spend_script_advancement_row(row),
            re_ui::AdvancementPressedControl::Discipline(row) => {
                self.spend_script_advancement_discipline_row(row)
            }
            re_ui::AdvancementPressedControl::TabScrollLeft => {
                self.scroll_script_advancement_discipline_tabs(-1)
            }
            re_ui::AdvancementPressedControl::TabScrollRight => {
                self.scroll_script_advancement_discipline_tabs(1)
            }
            re_ui::AdvancementPressedControl::Tab(slot) => {
                self.select_script_advancement_discipline_tab(slot)
            }
            re_ui::AdvancementPressedControl::DisciplineScrollUp => {
                self.scroll_script_advancement_discipline_rows(-1)
            }
            re_ui::AdvancementPressedControl::DisciplineScrollDown => {
                self.scroll_script_advancement_discipline_rows(1)
            }
            re_ui::AdvancementPressedControl::Reset => self.reset_script_advancement(),
            re_ui::AdvancementPressedControl::Ok => self.commit_script_advancement(),
        }
    }
}
