//! What there is to press in the open windows, for the arrows to go to.

use super::*;

/// How far apart the canvas is felt for things that only tell whether a point is on them, in
/// units.
const FEELS: f32 = 8.0;
/// The most rows and tabs that the screens of the disciplines and of the advancement show.
const DISCIPLINE_ROWS: usize = 5;
const ADVANCEMENT_ROWS: usize = 16;

fn middle([x, y, width, height]: [f32; 4]) -> [f32; 2] {
    [x + width * 0.5, y + height * 0.5]
}

/// The places of what `hit` tells apart within `region` of the screen, felt out `step` pixels
/// apart.
fn felt_out<Kind: Ord>(
    [left, top, width, height]: [f32; 4],
    step: f32,
    hit: impl Fn([f32; 2]) -> Option<Kind>,
) -> Vec<[f32; 4]> {
    let mut found: BTreeMap<Kind, [f32; 4]> = BTreeMap::new();
    let count = |side: f32| (side / step.max(1.0)).ceil().max(0.0) as usize;
    for row in 0..count(height) {
        for column in 0..count(width) {
            let x = left + (column as f32 + 0.5) * step;
            let y = top + (row as f32 + 0.5) * step;
            if let Some(kind) = hit([x, y]) {
                let [x0, y0, x1, y1] = found.entry(kind).or_insert([x, y, x, y]);
                (*x0, *y0) = (x0.min(x), y0.min(y));
                (*x1, *y1) = (x1.max(x), y1.max(y));
            }
        }
    }
    let half = step * 0.5;
    found
        .into_values()
        .map(|[x0, y0, x1, y1]| [x0 - half, y0 - half, x1 - x0 + step, y1 - y0 + step])
        .collect()
}

impl WindowShell {
    /// Looks anew for what can be pressed.
    pub(super) fn find_places(&mut self, now: Instant) {
        self.pads.places = self.places_to_press();
        self.pads.placed_at = Some(now);
    }

    pub(in crate::shell::ui) fn places_to_press(&self) -> Vec<[f32; 4]> {
        let Some((width, height)) = self.surface_size() else {
            return Vec::new();
        };
        let [w, h] = [width as f32, height as f32];
        let step = FEELS * h / 480.0;
        let screen = [0.0, 0.0, w, h];
        let on_canvas = |point| re_ui::ui_canvas_point(w, h, point);
        if self.dialog.is_some() {
            return felt_out(screen, step, |point| {
                self.dialog_button_at(on_canvas(point))
            });
        }
        if let Some(page) = self.frontend_menu {
            return self.frontend_places(page, width, height);
        }
        if self.conversation_choices.is_some() {
            let rows = self.conversation_choice_rows();
            let layout = self.conversation_layout();
            return felt_out(screen, step * 0.5, |point| {
                re_ui::conversation_choice_at(width, height, &rows, layout, point)
            });
        }
        if self.conversation_ui_open {
            return Vec::new();
        }
        if self.read_text.is_some() {
            return felt_out(screen, step, |point| {
                self.read_text_ok_at(on_canvas(point)).then_some(())
            });
        }
        if let Some(map) = &self.map {
            return felt_out(
                screen,
                step * 0.75,
                |point| match re_ui::map_overlay_hit_at(width, height, &map.plan, point)? {
                    re_scene::ChronicleMapHit::Marker(place) => Some(Some(place)),
                    re_scene::ChronicleMapHit::CloseButton => Some(None),
                },
            );
        }
        if self.advancement.is_some() {
            let scale = self.console_ui_scale(width, height);
            let mut places = vec![
                re_ui::advancement_overlay_group_prev_rect(width, height, scale),
                re_ui::advancement_overlay_group_next_rect(width, height, scale),
                re_ui::advancement_overlay_discipline_prev_rect(width, height, scale),
                re_ui::advancement_overlay_discipline_next_rect(width, height, scale),
                re_ui::advancement_overlay_reset_rect(width, height, scale),
                re_ui::advancement_overlay_ok_rect(width, height, scale),
            ];
            for slot in 0..ADVANCEMENT_ROWS {
                places.extend(
                    [
                        re_ui::advancement_overlay_stat_row_rect(width, height, scale, slot),
                        re_ui::advancement_overlay_discipline_row_rect(width, height, scale, slot),
                        re_ui::advancement_overlay_group_tab_rect(width, height, scale, slot),
                    ]
                    .into_iter()
                    .flatten(),
                );
            }
            places.retain(|&place| {
                self.advancement_control_at_point(middle(place), width, height, scale)
                    .is_some()
            });
            return places;
        }
        if self.escape_menu.is_some() {
            let Some(skin) = self.escape_menu_skin.as_ref() else {
                return Vec::new();
            };
            return (0..skin.layout.buttons.len())
                .filter_map(|button| skin.layout.button_screen_rect(width, height, button))
                .collect();
        }
        let mut places = self.pane_places(step);
        places.extend(self.bar_places(width, height));
        places
    }

    fn pane_places(&self, step: f32) -> Vec<[f32; 4]> {
        let Some((width, height)) = self.pane_surface_size() else {
            return Vec::new();
        };
        let region = |rect| re_ui::ui_screen_rect(width as f32, height as f32, rect);
        let left = region(re_ui::VAULT_PANE_RECT);
        let right = region(re_ui::INVENTORY_PANE_RECT);
        let mut places = Vec::new();
        if self.inventory_open {
            if self.current_player_holds_item() {
                // The item goes into any cell.
                let panes: &[[f32; 4]] = if self.vault_open {
                    &[left, right]
                } else {
                    &[right]
                };
                for &pane in panes {
                    places.extend(felt_out(pane, step, |point| {
                        self.inventory_grid_cell_at(point)
                    }));
                }
            } else {
                places.extend(
                    self.shown_inventory_items()
                        .iter()
                        .filter_map(|item| re_ui::inventory_overlay_item_rect(width, height, item)),
                );
                places.push(region(GOLD_BUTTON));
            }
            if self.vault_open {
                places.push(self.vault_layout().ok_button_rect(width, height));
            }
        }
        if self.buy_sell.is_some() {
            let shop_place_at = self.shop_places();
            places.extend(felt_out(left, step, |point| {
                shop_place_at(re_ui::ui_canvas_point(width as f32, height as f32, point))
            }));
        }
        if self.discipline_open {
            let mut shown = vec![
                re_ui::discipline_overlay_tab_scroll_left_rect(width, height),
                re_ui::discipline_overlay_tab_scroll_right_rect(width, height),
                re_ui::discipline_overlay_scroll_up_rect(width, height),
                re_ui::discipline_overlay_scroll_down_rect(width, height),
            ];
            for slot in 0..DISCIPLINE_ROWS {
                shown.extend(re_ui::discipline_overlay_tab_rect(width, height, slot));
                shown.extend(re_ui::discipline_overlay_row_icon_rect(width, height, slot));
            }
            shown.retain(|&place| {
                let point = middle(place);
                self.discipline_pane_control_at_point(point, width, height)
                    .is_some()
                    || self
                        .discipline_pane_row_at_point(point, width, height)
                        .is_some()
            });
            places.extend(shown);
        }
        if self.quest_open {
            let quests = self.open_quest_rows().len();
            places.extend(felt_out(left, step, |point| {
                re_ui::quest_row_at(width as f32, height as f32, point).filter(|&row| row < quests)
            }));
        }
        places
    }

    /// What can be pressed on the bar beside the open panes.
    fn bar_places(&self, width: u32, height: u32) -> Vec<[f32; 4]> {
        if !self.status_bar_shown() {
            return Vec::new();
        }
        let layout = self.status_bar_layout();
        let mut places = Vec::new();
        if !self.vault_open && self.buy_sell.is_none() {
            places.extend([
                layout.inventory_button_rect(width, height),
                layout.character_button_rect(width, height),
                layout.quest_button_rect(width, height),
                layout.discipline_button_rect(width, height),
                layout.map_button_rect(width, height),
            ]);
        }
        places.push(layout.regroup_button_rect(width, height));
        places
            .extend((0..=2).filter_map(|mode| layout.party_mode_button_rect(width, height, mode)));
        places.extend(
            (0..WHEEL_PLACES as i32)
                .filter_map(|slot| layout.discipline_slot_rect(width, height, slot)),
        );
        places.extend(
            (0..layout.quick_use_columns)
                .filter_map(|slot| layout.quick_use_slot_rect(width, height, slot)),
        );
        let party = self.status_bar_party_guids().len();
        for member in 0..party.min(4) {
            places.extend(layout.party_hotspot_rect(width, height, party, member));
            places.extend(layout.party_checkbox_rect(width, height, party, member));
        }
        places
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_are_felt_out_as_big_as_they_are() {
        let buttons = [[20.0, 40.0, 60.0, 20.0], [100.0, 40.0, 40.0, 20.0]];
        let found = felt_out([0.0, 0.0, 200.0, 100.0], 4.0, |point| {
            buttons
                .iter()
                .position(|&button| point_in_rect(point, button))
        });
        assert_eq!(found, buttons);
    }
}
