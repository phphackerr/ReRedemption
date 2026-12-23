//! Status bar frames and party controls.

use super::*;

pub(crate) fn status_bar_party_rollover_stats(
    template: &str,
    health: i32,
    resource: i32,
    secondary: i32,
) -> String {
    template
        .replacen("%h", &health.to_string(), 1)
        .replacen("%b", &resource.to_string(), 1)
        .replacen("%f", &secondary.to_string(), 1)
}

#[cfg(test)]
#[test]
pub(crate) fn status_party_rollover_substitutes_health_resource_secondary_tokens() {
    assert_eq!(
        status_bar_party_rollover_stats("Health: %h Mana: %b Faith: %f", 73, 41, 22,),
        "Health: 73 Mana: 41 Faith: 22"
    );
    assert_eq!(
        status_bar_party_rollover_stats("Health: %h Blood: %b Frenzy: %f", 88, 15, 7,),
        "Health: 88 Blood: 15 Frenzy: 7"
    );
}

/// Whether the pointer went far enough from where an item was picked up for letting go to
/// count as a drag rather than a click.
pub(crate) fn inventory_drag_moved(
    press: PhysicalPosition<f64>,
    cursor: PhysicalPosition<f64>,
) -> bool {
    right_click_drag_threshold_exceeded(press, cursor)
}

#[cfg(test)]
#[test]
pub(crate) fn inventory_click_without_moving_is_not_a_drag() {
    let press = PhysicalPosition::new(100.0, 100.0);
    assert!(!inventory_drag_moved(
        press,
        PhysicalPosition::new(101.0, 102.0)
    ));
    assert!(inventory_drag_moved(
        press,
        PhysicalPosition::new(130.0, 100.0)
    ));
}

impl WindowShell {
    /// What the player plays with is on the screen, unless a script holds the camera (a camera
    /// path or a scripted shot).
    pub(crate) fn play_shown(&self) -> bool {
        !self.status_bar_hidden
            && self.frontend_menu.is_none()
            && self.advancement.is_none()
            && self.map.is_none()
            && !self.script_camera_owned
            && !self.conversation_ui_open
            && self.current_request.is_some()
    }

    /// The bar is up during play when no buttons stand in for it.
    pub(crate) fn status_bar_shown(&self) -> bool {
        self.play_shown() && !self.buttons_replace_bar()
    }

    /// Whether `point` is on the shown bar's art, where the bar takes the mouse instead of the
    /// world under it.
    pub(crate) fn point_over_status_bar(&self, point: [f32; 2]) -> bool {
        self.status_bar_shown()
            && self.surface_size().is_some_and(|(width, height)| {
                self.status_bar_layout().covers(width, height, point)
            })
    }

    /// The belt cell under `point`, on the bar or among the buttons that stand in for it.
    pub(crate) fn belt_slot_at(&self, point: [f32; 2]) -> Option<u32> {
        if self.buttons_replace_bar() {
            return self.touch_belt_cell_at(point);
        }
        if !self.status_bar_shown() {
            return None;
        }
        let (width, height) = self.surface_size()?;
        self.status_bar_layout()
            .quick_use_slot_at(width, height, point)
    }

    /// The belt item covering belt cell `slot`, and how many cells into the item that cell is.
    pub(crate) fn belt_item_at_slot(&self, slot: u32) -> Option<(i32, u32)> {
        inventory_overlay_items(self.script_runtime.as_ref()?)
            .into_iter()
            .find(|item| {
                item.slot_code == 0x200
                    && item.grid_x <= slot
                    && slot < item.grid_x + item.grid_width.max(1)
            })
            .map(|item| (item.item_guid, slot - item.grid_x))
    }

    /// The belt or inventory item under the pointer, which the description box describes
    /// instead of anything in the world.
    pub(crate) fn hovered_ui_item_guid(&self) -> Option<i32> {
        if let Some(item_guid) = self.belt_item_just_chosen() {
            return Some(item_guid);
        }
        let cursor = self.desktop_input.pointer.last_cursor?;
        if self.read_text.is_some() || self.conversation_choices.is_some() {
            return None;
        }
        if let Some(item_guid) = self.pointed_shop_offer() {
            return Some(item_guid);
        }
        let point = [cursor.x as f32, cursor.y as f32];
        if let Some(slot) = self.belt_slot_at(point) {
            return self.belt_item_at_slot(slot).map(|(item_guid, _)| item_guid);
        }
        if !self.inventory_open || !self.play_shown() {
            return None;
        }
        let (width, height) = self.pane_surface_size()?;
        self.shown_inventory_items()
            .into_iter()
            .rev()
            .find(|item| {
                re_ui::inventory_overlay_item_rect(width, height, item)
                    .is_some_and(|rect| point_in_rect(point, rect))
            })
            .map(|item| item.item_guid)
    }

    /// A left click on belt cell `slot`: puts down the item the player holds there, or picks
    /// up the belt item in it, like a click on an inventory grid.
    pub(crate) fn click_belt_slot(&mut self, slot: u32) {
        let belt_item = self.belt_item_at_slot(slot);
        let Some(runtime) = self.script_runtime.as_mut() else {
            return;
        };
        let holding = runtime
            .world_state
            .actor(runtime.current_player_guid())
            .and_then(|actor| actor.held_item_guid)
            .is_some();
        if holding {
            self.place_held_item("quick_use_held_drop", (0x200, slot, 0));
            return;
        }
        let Some((item_guid, cell_offset)) = belt_item else {
            return;
        };
        if self.buy_sell.is_some() {
            self.offer_item_for_sale(item_guid);
            return;
        }
        let Some(runtime) = self.script_runtime.as_mut() else {
            return;
        };
        let (started, effects) = runtime.begin_current_player_inventory_drag(item_guid);
        self.apply_window_script_effects("quick_use_drag_begin", effects);
        if started {
            self.inventory_drag_item_guid = Some(item_guid);
            self.inventory_drag_cell_offset = Some((cell_offset, 0));
            self.inventory_drag_press_cursor = self.desktop_input.pointer.last_cursor;
        }
    }

    /// Whether the pointer moved a drag's worth since the dragged item was picked up; forgets
    /// where it was picked up.
    pub(crate) fn take_inventory_drag_moved(&mut self) -> bool {
        let press = self.inventory_drag_press_cursor.take();
        match (press, self.desktop_input.pointer.last_cursor) {
            (Some(press), Some(cursor)) => inventory_drag_moved(press, cursor),
            _ => true,
        }
    }

    pub(crate) fn status_bar_party_rows(&self) -> Vec<re_ui::StatusBarPartyOverlayRow> {
        let Some(runtime) = self.script_runtime.as_ref() else {
            return Vec::new();
        };
        let current_player_guid = runtime.current_player_guid();
        let mut guids = runtime.world_state.party_player_guids.clone();
        if current_player_guid != 0 && !guids.contains(&current_player_guid) {
            guids.insert(0, current_player_guid);
        }
        guids.truncate(4);
        guids
            .into_iter()
            .filter_map(|player_guid| {
                let actor = runtime.world_state.actor(player_guid)?;
                let stat = |stat: i32| {
                    actor
                        .stat_bits
                        .get(&stat)
                        .copied()
                        .map(f32::from_bits)
                        .filter(|value| value.is_finite())
                        .unwrap_or(0.0) as i32
                };
                let archetype = runtime.actor_archetype_value(player_guid);
                let (resource, max_resource, secondary) = if archetype == 2 {
                    (stat(17), stat(18), stat(10))
                } else {
                    (stat(6), stat(16), stat(8))
                };
                Some(re_ui::StatusBarPartyOverlayRow {
                    selected: player_guid == current_player_guid,
                    party_active: runtime
                        .world_state
                        .party_player_guids
                        .contains(&player_guid)
                        && actor.flags2 & THING_AF2_PARTY_ACTIVE != 0,
                    uses_mana_and_faith: archetype == 2,
                    health: f32::from_bits(actor.health_bits) as i32,
                    max_health: f32::from_bits(actor.max_health_bits) as i32,
                    resource,
                    max_resource,
                    secondary,
                    max_secondary: 100,
                })
            })
            .collect()
    }

    pub(crate) fn status_bar_party_guids(&self) -> Vec<i32> {
        let Some(runtime) = self.script_runtime.as_ref() else {
            return Vec::new();
        };
        let current_player_guid = runtime.current_player_guid();
        let mut guids = runtime.world_state.party_player_guids.clone();
        if current_player_guid != 0 && !guids.contains(&current_player_guid) {
            guids.insert(0, current_player_guid);
        }
        guids.truncate(4);
        guids
    }

    pub(crate) fn status_bar_party_rollover(
        &mut self,
        player_guid: i32,
    ) -> Option<WindowRolloverDescription> {
        let name = self.game_advancement_player_name(player_guid);
        let (health, resource, secondary, key) = {
            let runtime = self.script_runtime.as_ref()?;
            let actor = runtime.world_state.actor(player_guid)?;
            let stat = |stat: i32| {
                actor
                    .stat_bits
                    .get(&stat)
                    .copied()
                    .map(f32::from_bits)
                    .filter(|value| value.is_finite())
                    .unwrap_or(0.0) as i32
            };
            let health = f32::from_bits(actor.health_bits) as i32;
            if runtime.actor_archetype_value(player_guid) == 2 {
                (health, stat(17), stat(10), "UI_STATUSIND_ROLLOVERHUMAN")
            } else {
                (health, stat(6), stat(8), "UI_STATUSIND_ROLLOVERKINDRED")
            }
        };
        let stats = status_bar_party_rollover_stats(
            &self.localized_rollover_string(key),
            health,
            resource,
            secondary,
        );
        Some(WindowRolloverDescription {
            text: format!("{name}\n{stats}"),
            argb: 0xffff_ffff,
            large_lines: Vec::new(),
        })
    }

    pub(crate) fn status_bar_discipline_rollover(
        &mut self,
        player_guid: i32,
        discipline_name: &str,
        level: i32,
    ) -> Option<WindowRolloverDescription> {
        let (definition, requirements_met, human) = {
            let runtime = self.script_runtime.as_ref()?;
            let definition = runtime.advancement_discipline_definition(discipline_name)?;
            let actor = runtime.world_state.actor(player_guid)?;
            let requirements_met = definition.stat_checks.iter().flatten().all(|check| {
                let value = actor
                    .stat_bits
                    .get(&check.stat)
                    .copied()
                    .map(f32::from_bits)
                    .unwrap_or(0.0);
                if advancement_requirement_is_minimum(check.value) {
                    value >= check.value as f32
                } else {
                    value <= check.value.saturating_abs() as f32
                }
            });
            (
                definition,
                requirements_met,
                runtime.actor_archetype_value(player_guid) == 2,
            )
        };

        let target_list = self.discipline_target_list(definition.flags);
        let level_line =
            self.discipline_level_line(level, human, &definition.blood_costs, &target_list);
        let requirements = definition
            .stat_checks
            .iter()
            .flatten()
            .filter_map(|check| {
                let stat_key = advancement_discipline_restriction_stat_key(check.stat)?;
                let template_key = if advancement_requirement_is_minimum(check.value) {
                    "RPG_RESTRICT_MINSTAT"
                } else {
                    "RPG_RESTRICT_MAXSTAT"
                };
                let mut template = self.localized_rollover_string(template_key);
                template = template.replacen("%V", &check.value.saturating_abs().to_string(), 1);
                template = template.replacen("%S", &self.localized_rollover_string(stat_key), 1);
                Some(template)
            })
            .collect::<Vec<_>>()
            .join("  ");

        Some(WindowRolloverDescription {
            text: self.localized_rollover_string(discipline_name),
            argb: if requirements_met {
                0xffff_ffff
            } else {
                0xffff_0000
            },
            large_lines: vec![
                self.localized_rollover_string(&format!("{discipline_name}_L")),
                String::new(),
                level_line,
                requirements,
            ],
        })
    }
}
