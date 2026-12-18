//! Discipline pane state and frames.

use super::*;

#[cfg(test)]
#[test]
pub(crate) fn advancement_discipline_rollover_helpers_match_order_and_slots() {
    assert_eq!(
        advancement_discipline_target_keys(0x01 | 0x08 | 0x80),
        vec![
            ("RPG_DISCTARGET_NONE", true),
            ("RPG_DISCTARGET_ENEMY", true),
            ("RPG_DISCTARGET_HEAD", false),
        ]
    );
    assert_eq!(
        advancement_discipline_restriction_stat_key(0),
        Some("RPG_RESTRICT_STRENGTH")
    );
    assert_eq!(
        advancement_discipline_restriction_stat_key(18),
        Some("RPG_RESTRICT_MANAPOOL")
    );
    assert_eq!(advancement_discipline_restriction_stat_key(19), None);
    assert!(advancement_requirement_is_minimum(1));
    assert!(!advancement_requirement_is_minimum(0));
    assert!(!advancement_requirement_is_minimum(-1));

    let shell = WindowShell::default();
    let target_list = shell.discipline_target_list(0x01 | 0x08 | 0x80);
    assert_eq!(
        target_list,
        "RPG_DISCTARGET_NONE  RPG_DISCTARGET_ENEMY  RPG_DISCTARGET_HEAD"
    );
    assert_eq!(
        shell.discipline_level_line(0, true, &[10, 20, 30, 40, 50], &target_list),
        "RPG_DISCLEVEL 1     RPG_DISCCOSTMANA 10     RPG_DISCCASTON RPG_DISCTARGET_NONE  RPG_DISCTARGET_ENEMY  RPG_DISCTARGET_HEAD"
    );
    assert_eq!(
        shell.discipline_level_line(-1, false, &[10, 20, 30, 40, 50], &target_list),
        "RPG_DISCNOLEVEL     RPG_DISCCASTON RPG_DISCTARGET_NONE  RPG_DISCTARGET_ENEMY  RPG_DISCTARGET_HEAD"
    );

    let slot =
        re_ui::advancement_overlay_discipline_slot_rect(640, 480, None, 0).expect("slot0 rect");
    let center = [slot[0] + slot[2] * 0.5, slot[1] + slot[3] * 0.5];
    assert_eq!(
        advancement_discipline_slot_at_point(center, 640, 480, None, 5),
        Some(0)
    );
    assert_eq!(
        advancement_discipline_row_at_point(center, 640, 480, None, 5),
        None
    );
}

pub(crate) fn advancement_discipline_row_at_point(
    point: [f32; 2],
    width: u32,
    height: u32,
    ui_scale: Option<f32>,
    row_count: usize,
) -> Option<usize> {
    (0..row_count.min(5)).find(|&row| {
        re_ui::advancement_overlay_discipline_row_rect(width, height, ui_scale, row)
            .is_some_and(|rect| point_in_rect(point, rect))
    })
}

pub(crate) fn advancement_discipline_slot_at_point(
    point: [f32; 2],
    width: u32,
    height: u32,
    ui_scale: Option<f32>,
    row_count: usize,
) -> Option<usize> {
    (0..row_count.min(5)).find(|&row| {
        re_ui::advancement_overlay_discipline_slot_rect(width, height, ui_scale, row)
            .is_some_and(|rect| point_in_rect(point, rect))
    })
}

pub(crate) fn advancement_discipline_target_keys(flags: u32) -> Vec<(&'static str, bool)> {
    [
        (0x01, "RPG_DISCTARGET_NONE"),
        (0x02, "RPG_DISCTARGET_AREA"),
        (0x04, "RPG_DISCTARGET_ITEM"),
        (0x08, "RPG_DISCTARGET_ENEMY"),
        (0x10, "RPG_DISCTARGET_FRIENDLY"),
        (0x40, "RPG_DISCTARGET_DEAD"),
        (0x80, "RPG_DISCTARGET_HEAD"),
    ]
    .into_iter()
    .filter_map(|(bit, key)| (flags & bit != 0).then_some((key, bit != 0x80)))
    .collect()
}

pub(crate) fn advancement_discipline_restriction_stat_key(stat: i32) -> Option<&'static str> {
    [
        "RPG_RESTRICT_STRENGTH",
        "RPG_RESTRICT_DEXTERITY",
        "RPG_RESTRICT_STAMINA",
        "RPG_RESTRICT_PERCEPTION",
        "RPG_RESTRICT_INTELLIGENCE",
        "RPG_RESTRICT_WITS",
        "RPG_RESTRICT_BLOOD",
        "RPG_RESTRICT_HUMANITY",
        "RPG_RESTRICT_FRENZY",
        "RPG_RESTRICT_GENERATION",
        "RPG_RESTRICT_FAITH",
        "RPG_RESTRICT_CHARISMA",
        "RPG_RESTRICT_MANIPULATION",
        "RPG_RESTRICT_APPEARANCE",
        "RPG_RESTRICT_FRENZYRATING",
        "RPG_RESTRICT_BLOODRATING",
        "RPG_RESTRICT_BLOODPOOL",
        "RPG_RESTRICT_MANA",
        "RPG_RESTRICT_MANAPOOL",
    ]
    .get(usize::try_from(stat).ok()?)
    .copied()
}

impl WindowShell {
    /// Tells the player of each group they have begun since they last opened the pane.
    pub(crate) fn tell_of_new_disciplines(&mut self) {
        let Some(runtime) = self.script_runtime.as_mut() else {
            return;
        };
        let groups = runtime.show_new_disciplines(runtime.current_player_guid());
        let text = self.localized_rollover_string("RPG_DISCIPLINELEARNED");
        for group in groups {
            let group = self.localized_rollover_string(&group);
            self.push_status_message(&text.replace("%d", &group), 0xffff_ff00);
        }
    }

    pub(crate) fn discipline_target_list(&self, flags: u32) -> String {
        advancement_discipline_target_keys(flags)
            .into_iter()
            .map(|(key, trailing_separator)| {
                let mut value = self.localized_rollover_string(key);
                if trailing_separator {
                    value.push_str("  ");
                }
                value
            })
            .collect()
    }

    pub(crate) fn discipline_level_line(
        &self,
        level: i32,
        human: bool,
        costs: &[i32; 5],
        target_list: &str,
    ) -> String {
        let cast_on = self.localized_rollover_string("RPG_DISCCASTON");
        if level == -1 {
            return format!(
                "{}     {} {}",
                self.localized_rollover_string("RPG_DISCNOLEVEL"),
                cast_on,
                target_list,
            );
        }
        let resource_key = if human {
            "RPG_DISCCOSTMANA"
        } else {
            "RPG_DISCCOSTBLOOD"
        };
        let resource_cost = usize::try_from(level)
            .ok()
            .and_then(|index| costs.get(index))
            .copied()
            .unwrap_or(0);
        format!(
            "{} {}     {} {}     {} {}",
            self.localized_rollover_string("RPG_DISCLEVEL"),
            level + 1,
            self.localized_rollover_string(resource_key),
            resource_cost,
            cast_on,
            target_list,
        )
    }

    pub(crate) fn discipline_pane_control_at_point(
        &self,
        point: [f32; 2],
        width: u32,
        height: u32,
    ) -> Option<re_ui::DisciplinePaneControl> {
        let runtime = self.script_runtime.as_ref()?;
        let player_guid = runtime.current_player_guid();
        let group_count = runtime.discipline_pane_groups(player_guid).len();
        let group_index = self
            .discipline_pane
            .group_index
            .min(group_count.saturating_sub(1));
        let row_count = runtime
            .discipline_pane_rows_for_group(player_guid, group_index)
            .len();
        let tab_offset = self
            .discipline_pane
            .tab_offset
            .min(group_count.saturating_sub(5));
        let row_offset = self
            .discipline_pane
            .row_offsets
            .get(&group_index)
            .copied()
            .unwrap_or(0)
            .min(row_count.saturating_sub(5));

        if tab_offset > 0
            && point_in_rect(
                point,
                re_ui::discipline_overlay_tab_scroll_left_rect(width, height),
            )
        {
            return Some(re_ui::DisciplinePaneControl::TabScrollLeft);
        }
        if tab_offset.saturating_add(5) < group_count
            && point_in_rect(
                point,
                re_ui::discipline_overlay_tab_scroll_right_rect(width, height),
            )
        {
            return Some(re_ui::DisciplinePaneControl::TabScrollRight);
        }
        for slot in 0..5 {
            if tab_offset.saturating_add(slot) >= group_count {
                break;
            }
            if re_ui::discipline_overlay_tab_rect(width, height, slot)
                .is_some_and(|rect| point_in_rect(point, rect))
            {
                return Some(re_ui::DisciplinePaneControl::Tab(slot));
            }
        }
        if row_offset > 0
            && point_in_rect(
                point,
                re_ui::discipline_overlay_scroll_up_rect(width, height),
            )
        {
            return Some(re_ui::DisciplinePaneControl::DisciplineScrollUp);
        }
        if row_offset.saturating_add(5) < row_count
            && point_in_rect(
                point,
                re_ui::discipline_overlay_scroll_down_rect(width, height),
            )
        {
            return Some(re_ui::DisciplinePaneControl::DisciplineScrollDown);
        }
        None
    }

    pub(crate) fn discipline_pane_row_at_point(
        &self,
        point: [f32; 2],
        width: u32,
        height: u32,
    ) -> Option<(String, i32)> {
        let runtime = self.script_runtime.as_ref()?;
        let player_guid = runtime.current_player_guid();
        let groups = runtime.discipline_pane_groups(player_guid);
        let group_index = self
            .discipline_pane
            .group_index
            .min(groups.len().saturating_sub(1));
        let row_offset = self
            .discipline_pane
            .row_offsets
            .get(&group_index)
            .copied()
            .unwrap_or(0);
        let rows = runtime.discipline_pane_rows_for_group(player_guid, group_index);
        let row_offset = row_offset.min(rows.len().saturating_sub(5));
        (0..rows.len().saturating_sub(row_offset).min(5)).find_map(|visible_row| {
            re_ui::discipline_overlay_row_icon_rect(width, height, visible_row)
                .is_some_and(|rect| point_in_rect(point, rect))
                .then(|| {
                    let (name, _, level) = &rows[row_offset + visible_row];
                    (name.clone(), *level)
                })
        })
    }

    pub(crate) fn select_discipline_pane_tab(&mut self, visible_slot: usize) {
        let Some(runtime) = self.script_runtime.as_ref() else {
            return;
        };
        let group_count = runtime
            .discipline_pane_groups(runtime.current_player_guid())
            .len();
        let tab_offset = self
            .discipline_pane
            .tab_offset
            .min(group_count.saturating_sub(5));
        if let Some((group_index, next_tab_offset)) =
            advancement_tab_click(group_count, tab_offset, visible_slot)
        {
            self.discipline_pane.group_index = group_index;
            self.discipline_pane.tab_offset = next_tab_offset;
            if let Some(runtime) = self.script_runtime.as_mut() {
                runtime.save_current_player_discipline_pane_group_index(group_index);
                if next_tab_offset != tab_offset {
                    runtime.save_current_player_discipline_pane_tab_offset(next_tab_offset);
                }
            }
        }
    }

    pub(crate) fn activate_discipline_pane_control(
        &mut self,
        control: re_ui::DisciplinePaneControl,
    ) {
        match control {
            re_ui::DisciplinePaneControl::Tab(slot) => self.select_discipline_pane_tab(slot),
            re_ui::DisciplinePaneControl::TabScrollLeft => self.scroll_discipline_pane_tabs(-1),
            re_ui::DisciplinePaneControl::TabScrollRight => self.scroll_discipline_pane_tabs(1),
            re_ui::DisciplinePaneControl::DisciplineScrollUp => {
                self.scroll_discipline_pane_rows(-1)
            }
            re_ui::DisciplinePaneControl::DisciplineScrollDown => {
                self.scroll_discipline_pane_rows(1)
            }
        }
    }

    pub(crate) fn scroll_discipline_pane_tabs(&mut self, delta: i32) {
        let Some(runtime) = self.script_runtime.as_ref() else {
            return;
        };
        let group_count = runtime
            .discipline_pane_groups(runtime.current_player_guid())
            .len();
        let max_start = group_count.saturating_sub(5) as i32;
        self.discipline_pane.tab_offset =
            (self.discipline_pane.tab_offset as i32 + delta).clamp(0, max_start) as usize;
        if let Some(runtime) = self.script_runtime.as_mut() {
            runtime.save_current_player_discipline_pane_tab_offset(self.discipline_pane.tab_offset);
        }
    }

    pub(crate) fn scroll_discipline_pane_rows(&mut self, delta: i32) {
        let Some(runtime) = self.script_runtime.as_ref() else {
            return;
        };
        let player_guid = runtime.current_player_guid();
        let group_count = runtime.discipline_pane_groups(player_guid).len();
        let group_index = self
            .discipline_pane
            .group_index
            .min(group_count.saturating_sub(1));
        let row_count = runtime
            .discipline_pane_rows_for_group(player_guid, group_index)
            .len();
        let max_start = row_count.saturating_sub(5) as i32;
        let current = self
            .discipline_pane
            .row_offsets
            .get(&group_index)
            .copied()
            .unwrap_or(0) as i32;
        self.discipline_pane
            .row_offsets
            .insert(group_index, (current + delta).clamp(0, max_start) as usize);
    }
}
