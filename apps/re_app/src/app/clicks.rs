//! Left-click handling for each UI pane.

use crate::*;

impl WindowShell {
    /// Main menu buttons. Returns `true` when the click was consumed.
    pub(crate) fn click_frontend_menu(&mut self) -> bool {
        if let Some(menu) = self.frontend_menu {
            self.frontend_menu_pressed_button = if let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            {
                let page = match menu {
                    WindowFrontendMenu::Main => re_ui::FrontendMenuPage::Main,
                    WindowFrontendMenu::SinglePlayer => re_ui::FrontendMenuPage::SinglePlayer,
                };
                let count = match menu {
                    WindowFrontendMenu::Main => 5,
                    WindowFrontendMenu::SinglePlayer => 3,
                };
                let point = [cursor.x as f32, cursor.y as f32];
                (0..count).find(|&button| {
                    re_ui::frontend_menu_button_rect(width, height, page, button)
                        .is_some_and(|rect| point_in_rect(point, rect))
                })
            } else {
                None
            };
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        false
    }

    /// Chronicle map pane. Returns `true` when the click was consumed.
    pub(crate) fn click_map(&mut self) -> bool {
        if self.map.is_some() {
            if let Some(cursor) = self.desktop_input.pointer.last_cursor {
                self.update_chronicle_map_hover([cursor.x as f32, cursor.y as f32]);
            }
            if let Some(map) = self.map.as_mut() {
                map.close_pressed = map.hovered == Some(re_scene::ChronicleMapHit::CloseButton);
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        false
    }

    /// Status bar: pane toggles, party controls, disciplines and quick-use belt. Returns `true` when the click was consumed.
    pub(crate) fn click_status_bar(&mut self) -> bool {
        // While the vault is open the bar's pane buttons are off.
        if self.vault_open
            && let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
        {
            let point = [cursor.x as f32, cursor.y as f32];
            let layout = self.status_bar_layout();
            if [
                layout.inventory_button_rect(width, height),
                layout.character_button_rect(width, height),
                layout.quest_button_rect(width, height),
                layout.discipline_button_rect(width, height),
                layout.map_button_rect(width, height),
            ]
            .into_iter()
            .any(|rect| point_in_rect(point, rect))
            {
                return true;
            }
        }
        if self.current_request.is_some()
            && self.advancement.is_none()
            && self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
            && let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            && let Some(slot) = self.status_bar_layout().discipline_slot_at(
                width,
                height,
                [cursor.x as f32, cursor.y as f32],
            )
        {
            self.select_current_player_discipline_slot(slot);
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        if self.current_request.is_some()
            && self.advancement.is_none()
            && self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
            && let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            && point_in_rect(
                [cursor.x as f32, cursor.y as f32],
                self.status_bar_layout().map_button_rect(width, height),
            )
        {
            self.map_button_pressed = true;
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        if self.current_request.is_some()
            && self.advancement.is_none()
            && self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
            && let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            && point_in_rect(
                [cursor.x as f32, cursor.y as f32],
                self.status_bar_layout().regroup_button_rect(width, height),
            )
        {
            self.regroup_button_pressed = true;
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        if self.current_request.is_some()
            && self.advancement.is_none()
            && self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
            && let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            && let Some(mode) = self.status_bar_layout().party_mode_button_at(
                width,
                height,
                [cursor.x as f32, cursor.y as f32],
            )
        {
            let current_only = status_party_current_only_modifier(&self.desktop_input.keys);
            self.activate_party_mode(mode, current_only);
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        if self.current_request.is_some()
            && self.advancement.is_none()
            && self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
            && let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            && point_in_rect(
                [cursor.x as f32, cursor.y as f32],
                self.status_bar_layout()
                    .discipline_button_rect(width, height),
            )
        {
            self.discipline_open = !self.discipline_open;
            if self.discipline_open {
                self.inventory_open = false;
                if let Some(runtime) = self.script_runtime.as_ref() {
                    let (group_index, tab_offset) =
                        runtime.current_player_discipline_pane_navigation();
                    self.discipline_pane.group_index = group_index;
                    self.discipline_pane.tab_offset = tab_offset;
                }
            }
            if !self.discipline_open {
                self.discipline_pane.pressed_control = None;
                self.discipline_pane.drag_discipline_name = None;
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        if self.current_request.is_some()
            && self.advancement.is_none()
            && self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
            && let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            && point_in_rect(
                [cursor.x as f32, cursor.y as f32],
                self.status_bar_layout()
                    .character_button_rect(width, height),
            )
        {
            self.character_open = !self.character_open;
            if self.character_open {
                self.quest_open = false;
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        if self.current_request.is_some()
            && self.advancement.is_none()
            && self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
            && let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            && point_in_rect(
                [cursor.x as f32, cursor.y as f32],
                self.status_bar_layout()
                    .inventory_button_rect(width, height),
            )
        {
            self.inventory_open = !self.inventory_open;
            if self.inventory_open {
                self.discipline_open = false;
                self.discipline_pane.pressed_control = None;
                self.discipline_pane.drag_discipline_name = None;
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        if self.current_request.is_some()
            && self.advancement.is_none()
            && self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
            && let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            && point_in_rect(
                [cursor.x as f32, cursor.y as f32],
                self.status_bar_layout().quest_button_rect(width, height),
            )
        {
            self.quest_open = !self.quest_open;
            if self.quest_open {
                self.character_open = false;
                self.quest_flash_started_at = None;
                self.quest_flash_visible = false;
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        if self.current_request.is_some()
            && self.advancement.is_none()
            && self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
            && let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
        {
            let party_guids = self.status_bar_party_guids();
            if let Some(slot) = self.status_bar_layout().party_checkbox_slot_at(
                width,
                height,
                party_guids.len(),
                [cursor.x as f32, cursor.y as f32],
            ) {
                if let Some(&player_guid) = party_guids.get(slot) {
                    self.activate_party_active_toggle(player_guid);
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return true;
            }
            if let Some(slot) = self.status_bar_layout().party_hotspot_slot_at(
                width,
                height,
                party_guids.len(),
                [cursor.x as f32, cursor.y as f32],
            ) {
                if let Some(&player_guid) = party_guids.get(slot) {
                    self.activate_status_bar_hotspot(player_guid);
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return true;
            }
        }
        if self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
            && let Some(cursor) = self.desktop_input.pointer.last_cursor
        {
            let point = [cursor.x as f32, cursor.y as f32];
            if let Some(slot) = self.belt_slot_at(point) {
                self.click_belt_slot(slot);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return true;
            }
            // The rest of the bar (heads, message box, frame) takes the click so it never
            // reaches the world under it.
            if self.point_over_status_bar(point) {
                return true;
            }
        }
        false
    }

    /// Quest and character panes swallow clicks. Returns `true` when the click was consumed.
    pub(crate) fn click_quest_or_character_pane(&mut self) -> bool {
        if self.quest_open {
            return true;
        }
        if self.character_open {
            return true;
        }
        false
    }

    /// Discipline pane. Returns `true` when the click was consumed.
    pub(crate) fn click_discipline_pane(&mut self) -> bool {
        if self.discipline_open {
            if let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            {
                let point = [cursor.x as f32, cursor.y as f32];
                if let Some((discipline_name, _)) =
                    self.discipline_pane_row_at_point(point, width, height)
                {
                    self.discipline_pane.drag_discipline_name = Some(discipline_name);
                    self.discipline_pane.pressed_control = None;
                } else {
                    let pressed = self.discipline_pane_control_at_point(point, width, height);
                    if let Some(re_ui::DisciplinePaneControl::Tab(slot)) = pressed {
                        self.select_discipline_pane_tab(slot);
                    }
                    self.discipline_pane.pressed_control = pressed
                        .filter(|control| !matches!(control, re_ui::DisciplinePaneControl::Tab(_)));
                    self.discipline_pane.drag_discipline_name = None;
                }
            } else {
                self.discipline_pane.pressed_control = None;
                self.discipline_pane.drag_discipline_name = None;
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        false
    }

    /// Inventory pane: drag, drop and use. Returns `true` when the click was consumed.
    pub(crate) fn click_inventory_pane(&mut self) -> bool {
        if self.inventory_open {
            if let Some(cursor) = self.desktop_input.pointer.last_cursor
                && self.vault_ok_button_at([cursor.x as f32, cursor.y as f32])
            {
                self.vault_ok_pressed = true;
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return true;
            }
            if let Some(cursor) = self.desktop_input.pointer.last_cursor
                && self.current_player_holds_item()
                && let Some((slot_code, grid_x, grid_y)) =
                    self.held_item_drop_cell([cursor.x as f32, cursor.y as f32])
            {
                if let Some(script_runtime) = &mut self.script_runtime {
                    let effects = script_runtime
                        .place_current_player_held_inventory_item(slot_code, grid_x, grid_y);
                    self.apply_window_script_effects("inventory_held_drop", effects);
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return true;
            }
            let dragged_item = if let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            {
                let point = [cursor.x as f32, cursor.y as f32];
                self.shown_inventory_items()
                    .into_iter()
                    .rev()
                    .find(|item| {
                        re_ui::inventory_overlay_item_rect(width, height, item)
                            .is_some_and(|rect| point_in_rect(point, rect))
                    })
                    .map(|item| {
                        let offset = re_ui::inventory_overlay_item_cell_offset_at(
                            width, height, &item, point,
                        )
                        .unwrap_or((0, 0));
                        (item.item_guid, offset)
                    })
            } else {
                None
            };
            // Off the panes the click goes to the world, where it can take an item into the
            // hand.
            let over_panes = self
                .desktop_input
                .pointer
                .last_cursor
                .is_some_and(|cursor| {
                    let point = [cursor.x as f32, cursor.y as f32];
                    self.point_over_inventory_pane(point) || self.point_over_vault_pane(point)
                });
            if dragged_item.is_none() && !over_panes {
                return false;
            }
            self.inventory_drag_item_guid = None;
            self.inventory_drag_cell_offset = None;
            if let Some((item_guid, _)) = dragged_item
                && let Some(script_runtime) = &mut self.script_runtime
            {
                let (started, effects) =
                    script_runtime.begin_current_player_inventory_drag(item_guid);
                self.apply_window_script_effects("inventory_drag_begin", effects);
                if started {
                    self.inventory_drag_item_guid = Some(item_guid);
                    self.inventory_drag_cell_offset = dragged_item.map(|value| value.1);
                    self.inventory_drag_press_cursor = self.desktop_input.pointer.last_cursor;
                }
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        false
    }

    /// Advancement screen. Returns `true` when the click was consumed.
    pub(crate) fn click_advancement(&mut self) -> bool {
        if self.advancement.is_some() {
            let pressed_control = if let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            {
                let point = [cursor.x as f32, cursor.y as f32];
                let ui_scale = self.console_ui_scale(width, height);
                self.advancement_control_at_point(point, width, height, ui_scale)
            } else {
                None
            };
            if let Some(re_ui::AdvancementPressedControl::Tab(slot)) = pressed_control {
                self.select_script_advancement_discipline_tab(slot);
            }
            if let Some(state) = self.advancement.as_mut() {
                state.pressed_control = pressed_control
                    .filter(|control| !matches!(control, re_ui::AdvancementPressedControl::Tab(_)));
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        false
    }

    /// Conversation choices. Returns `true` when the click was consumed.
    pub(crate) fn click_conversation_choice(&mut self) -> bool {
        if self.conversation_choices.is_some() {
            if let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            {
                let point = [cursor.x as f32, cursor.y as f32];
                let ui_scale = self.console_ui_scale(width, height);
                let choice_count = self
                    .conversation_choices
                    .as_ref()
                    .map(|state| state.voice_keys.len())
                    .unwrap_or(0);
                for choice_index in 0..choice_count.min(9) {
                    if re_ui::conversation_overlay_choice_rect(
                        width,
                        height,
                        ui_scale,
                        choice_count,
                        choice_index,
                    )
                    .is_some_and(|rect| point_in_rect(point, rect))
                    {
                        self.activate_conversation_choice(choice_index);
                        break;
                    }
                }
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        false
    }

    /// Shop dialog. Returns `true` when the click was consumed.
    pub(crate) fn click_buy_sell(&mut self) -> bool {
        if self.buy_sell.is_some() {
            if let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            {
                let point = [cursor.x as f32, cursor.y as f32];
                let ui_scale = self.console_ui_scale(width, height);
                if point_in_rect(
                    point,
                    re_ui::buy_sell_overlay_buy_rect(width, height, ui_scale),
                ) {
                    if let Some(state) = &mut self.buy_sell {
                        state.mode = BuySellMode::Buy;
                        state.scroll_offset = 0;
                    }
                } else if point_in_rect(
                    point,
                    re_ui::buy_sell_overlay_sell_rect(width, height, ui_scale),
                ) {
                    if let Some(state) = &mut self.buy_sell {
                        state.mode = BuySellMode::Sell;
                        state.scroll_offset = 0;
                    }
                } else if point_in_rect(
                    point,
                    re_ui::buy_sell_overlay_done_rect(width, height, ui_scale),
                ) {
                    self.close_buy_sell(false);
                } else if let Some(state) = self.buy_sell
                    && let Some(view) = self.script_runtime.as_ref().and_then(|runtime| {
                        runtime.active_buy_sell_view(state.source_session_index, state.mode)
                    })
                {
                    for (visible_index, row) in view.rows.iter().enumerate() {
                        if visible_index < state.scroll_offset {
                            continue;
                        }
                        let visible_index = visible_index - state.scroll_offset;
                        if re_ui::buy_sell_overlay_row_rect(width, height, ui_scale, visible_index)
                            .is_some_and(|rect| point_in_rect(point, rect))
                        {
                            self.activate_buy_sell_row(row.action);
                            break;
                        }
                    }
                }
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        false
    }

    /// Readable-text dialog. Returns `true` when the click was consumed.
    pub(crate) fn click_read_text(&mut self) -> bool {
        if self.read_text.is_some() {
            if let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
                && point_in_rect(
                    [cursor.x as f32, cursor.y as f32],
                    re_ui::read_text_overlay_ok_rect(
                        width,
                        height,
                        self.console_ui_scale(width, height),
                    ),
                )
            {
                self.close_read_text();
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return true;
        }
        false
    }
}
