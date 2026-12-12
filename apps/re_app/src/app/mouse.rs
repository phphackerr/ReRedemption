//! Mouse buttons: free-look, UI pane clicks and world clicks.

use crate::*;

impl WindowShell {
    /// Where the status bar's controls sit: from its layout file once loaded.
    pub(crate) fn status_bar_layout(&self) -> &re_ui::StatusBarLayout {
        self.status_bar_skin
            .as_ref()
            .map_or(re_ui::StatusBarLayout::fallback(), |skin| &skin.layout)
    }

    pub(crate) fn on_right_mouse_button(&mut self, state: ElementState) {
        if self.script_camera_owned || self.escape_menu.is_some() || self.conversation_ui_open {
            return;
        }
        // Item use is bound to UI element callback slot 2, which is routed from
        // the right mouse button down edge.
        if state == ElementState::Pressed
            && self.current_request.is_some()
            && self.frontend_menu.is_none()
            && self.advancement.is_none()
            && self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
            && self.map.is_none()
            && let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
        {
            let party_guids = self.status_bar_party_guids();
            if let Some(slot) = self.status_bar_layout().party_hotspot_slot_at(
                width,
                height,
                party_guids.len(),
                [cursor.x as f32, cursor.y as f32],
            ) {
                if let Some(&player_guid) = party_guids.get(slot) {
                    self.activate_status_bar_head_target(player_guid);
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return;
            }
        }
        if state == ElementState::Pressed
            && self.current_request.is_some()
            && self.frontend_menu.is_none()
            && self.advancement.is_none()
            && self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
            && self.map.is_none()
            && let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            && let Some(slot) = self.status_bar_layout().quick_use_slot_at(
                width,
                height,
                [cursor.x as f32, cursor.y as f32],
            )
        {
            if let Some(script_runtime) = &mut self.script_runtime {
                let effects = script_runtime.use_current_player_belt_slot(slot);
                self.apply_window_script_effects("quick_use_click", effects);
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }
        // Over the bar's art the right button does nothing to the world; a free look started
        // in the world still ends (the cursor is hidden while looking).
        if !self.desktop_input.pointer.looking
            && self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
            && let Some(cursor) = self.desktop_input.pointer.last_cursor
            && self.point_over_status_bar([cursor.x as f32, cursor.y as f32])
        {
            return;
        }
        if self.inventory_open {
            if state == ElementState::Pressed
                && let (Some(cursor), Some((width, height))) =
                    (self.desktop_input.pointer.last_cursor, self.surface_size())
            {
                let point = [cursor.x as f32, cursor.y as f32];
                let item_guid = self
                    .shown_inventory_items()
                    .into_iter()
                    .rev()
                    .find(|item| {
                        re_ui::inventory_overlay_item_rect(width, height, item)
                            .is_some_and(|rect| point_in_rect(point, rect))
                    })
                    .map(|item| item.item_guid);
                if let Some(item_guid) = item_guid
                    && let Some(script_runtime) = &mut self.script_runtime
                {
                    let user_guid = script_runtime.current_player_guid();
                    let effects = script_runtime.use_item(item_guid, user_guid);
                    self.apply_window_script_effects("inventory_item_use", effects);
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            return;
        }
        if self.console.active
            || self.frontend_menu.is_some()
            || self.advancement.is_some()
            || self.quest_open
            || self.character_open
            || self.discipline_open
            || self.read_text.is_some()
            || self.buy_sell.is_some()
            || self.conversation_choices.is_some()
            || self.map.is_some()
        {
            return;
        }
        if self.control_scheme == re_input::ControlScheme::Classic
            && self.player.as_ref().is_some_and(|player| player.enabled)
        {
            // The classic controls act on the right button as it goes down; it never turns
            // the camera.
            if state == ElementState::Pressed
                && let Some(cursor) = self.desktop_input.pointer.last_cursor
            {
                self.handle_right_click(cursor);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            return;
        }
        match state {
            ElementState::Pressed => {
                self.desktop_input.pointer.looking = true;
                self.desktop_input.pointer.right_press_cursor =
                    self.desktop_input.pointer.last_cursor;
                self.desktop_input.pointer.right_dragged = false;
                self.desktop_input.pointer.last_cursor = None;
            }
            ElementState::Released => {
                let cursor = self
                    .desktop_input
                    .pointer
                    .last_cursor
                    .or(self.desktop_input.pointer.right_press_cursor);
                let quick_click = !self.desktop_input.pointer.right_dragged;
                self.desktop_input.pointer.looking = false;
                self.desktop_input.pointer.right_press_cursor = None;
                self.desktop_input.pointer.right_dragged = false;
                if quick_click && let Some(cursor) = cursor {
                    self.desktop_input.pointer.last_cursor = Some(cursor);
                    self.handle_right_click(cursor);
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
        }
    }

    /// Opens the menu during play, or closes it when it is open.
    pub(crate) fn toggle_escape_menu(&mut self) {
        if self.escape_menu.take().is_some() {
            return;
        }
        let in_play = self.current_request.is_some()
            && self.frontend_menu.is_none()
            && self.map.is_none()
            && self.advancement.is_none()
            && self.read_text.is_none()
            && self.buy_sell.is_none()
            && self.conversation_choices.is_none()
            && !self.script_camera_owned;
        if in_play {
            self.escape_menu = Some(WindowEscapeMenu::default());
            self.game_control.move_target = None;
            self.desktop_input.keys.clear();
        }
    }

    fn escape_menu_button_under_cursor(&self) -> Option<usize> {
        let cursor = self.desktop_input.pointer.last_cursor?;
        let (width, height) = self.surface_size()?;
        self.escape_menu_skin.as_ref()?.layout.button_at(
            width,
            height,
            [cursor.x as f32, cursor.y as f32],
        )
    }

    fn press_escape_menu_button(&mut self) {
        let button = self.escape_menu_button_under_cursor();
        if let Some(menu) = &mut self.escape_menu {
            menu.pressed_button = button;
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn release_escape_menu_button(&mut self, event_loop: &ActiveEventLoop) {
        let hovered = self.escape_menu_button_under_cursor();
        let pressed = self
            .escape_menu
            .as_mut()
            .and_then(|menu| menu.pressed_button.take());
        if pressed.is_some() && pressed == hovered {
            let button = pressed.and_then(|index| self.escape_menu_skin.as_ref()?.button(index));
            match button {
                Some(re_ui::EscapeMenuButton::Resume) => self.escape_menu = None,
                Some(re_ui::EscapeMenuButton::Quit) => event_loop.exit(),
                Some(button) => self
                    .console
                    .runtime
                    .print(format!("escape_menu button={button:?} not available yet")),
                None => {}
            }
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// The middle button acts on the world like a left click with Shift held.
    pub(crate) fn on_middle_mouse_pressed(&mut self) {
        if self.script_camera_owned || self.conversation_ui_open || !self.player_camera_steerable()
        {
            return;
        }
        if self
            .desktop_input
            .pointer
            .last_cursor
            .is_some_and(|cursor| self.point_over_status_bar([cursor.x as f32, cursor.y as f32]))
        {
            return;
        }
        self.middle_click = true;
        self.handle_left_click();
        self.middle_click = false;
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    pub(crate) fn on_left_mouse_pressed(&mut self) {
        if self.script_camera_holds_input() {
            return;
        }
        if self.escape_menu.is_some() {
            self.press_escape_menu_button();
            return;
        }
        if self.press_read_text_at_cursor() {
            return;
        }
        // While a conversation runs, the mouse only picks its answers.
        if self.conversation_ui_open {
            self.click_conversation_choice();
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }
        if self.click_frontend_menu() {
            return;
        }
        if self.click_map() {
            return;
        }
        self.map_button_pressed = false;
        self.regroup_button_pressed = false;
        if self.click_status_bar() {
            return;
        }
        if self.click_quest_or_character_pane() {
            return;
        }
        if self.click_discipline_pane() {
            return;
        }
        if self.click_inventory_pane() {
            return;
        }
        if self.click_advancement() {
            return;
        }
        if self.click_conversation_choice() {
            return;
        }
        if self.click_buy_sell() {
            return;
        }
        // With an item in hand, a click on the world puts it down there.
        if self.current_player_holds_item() {
            self.put_held_item_in_world();
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }
        self.handle_left_click();
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    pub(crate) fn on_left_mouse_released(&mut self, event_loop: &ActiveEventLoop) {
        if self.script_camera_holds_input() {
            return;
        }
        if self.escape_menu.is_some() {
            self.release_escape_menu_button(event_loop);
            return;
        }
        if self.release_read_text() {
            return;
        }
        if let Some(menu) = self.frontend_menu {
            let pressed = self.frontend_menu_pressed_button.take();
            let hovered = if let (Some(cursor), Some((width, height))) =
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
            if pressed.is_some() && pressed == hovered {
                match (menu, pressed.expect("pressed button checked")) {
                    (WindowFrontendMenu::Main, 0) => {
                        self.frontend_menu = Some(WindowFrontendMenu::SinglePlayer);
                    }
                    (WindowFrontendMenu::Main, 4) => event_loop.exit(),
                    (WindowFrontendMenu::SinglePlayer, 0) => {
                        // The New Game button writes frontend request state 8. That state plays
                        // intro.bik and then starts the default campaign Chronicle path, prague.nsc.
                        let intro_available = self
                            .provider
                            .open("intro.bik", re_assets::AssetClass::Video)
                            .is_ok();
                        if let Some(audio) = &mut self.audio {
                            audio.stop_music();
                        }
                        self.console.runtime.print(format!(
                            "frontend_new_game state=8 intro=intro.bik available={} playback=unsupported",
                            intro_available
                        ));
                        self.persistent_rpg_state = PersistentRpgState::default();
                        self.sequence_exit_state = SequenceExitState::default();
                        self.console_load_request(WindowLoadRequest::Chronicle {
                            chronicle: "prague.nsc".to_owned(),
                            location: None,
                            entrance: None,
                        });
                        if self.current_request.is_some() {
                            self.frontend_menu = None;
                        }
                    }
                    (WindowFrontendMenu::SinglePlayer, 2) => {
                        self.frontend_menu = Some(WindowFrontendMenu::Main);
                    }
                    _ => {}
                }
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }
        if self.map.is_some() {
            if let Some(cursor) = self.desktop_input.pointer.last_cursor {
                self.update_chronicle_map_hover([cursor.x as f32, cursor.y as f32]);
            }
            let close = self.map.as_ref().is_some_and(|map| {
                map.close_pressed && map.hovered == Some(re_scene::ChronicleMapHit::CloseButton)
            });
            if let Some(map) = self.map.as_mut() {
                map.close_pressed = false;
            }
            if close {
                self.map = None;
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }
        if let Some(discipline_name) = self.discipline_pane.drag_discipline_name.take() {
            self.discipline_pane.pressed_control = None;
            let hovered_slot = self
                .desktop_input
                .pointer
                .last_cursor
                .zip(self.surface_size())
                .and_then(|(cursor, (width, height))| {
                    self.status_bar_layout().discipline_slot_at(
                        width,
                        height,
                        [cursor.x as f32, cursor.y as f32],
                    )
                });
            if let Some(slot) = hovered_slot
                && let Some(runtime) = self.script_runtime.as_mut()
            {
                let actor_guid = runtime.current_player_guid();
                runtime.assign_actor_discipline_hot_slot(actor_guid, &discipline_name, slot);
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }
        if self.map_button_pressed {
            self.map_button_pressed = false;
            let released_over_map = if let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            {
                point_in_rect(
                    [cursor.x as f32, cursor.y as f32],
                    self.status_bar_layout().map_button_rect(width, height),
                )
            } else {
                false
            };
            if released_over_map {
                self.open_chronicle_map();
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }
        if self.regroup_button_pressed {
            self.regroup_button_pressed = false;
            let released_over_regroup = if let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            {
                point_in_rect(
                    [cursor.x as f32, cursor.y as f32],
                    self.status_bar_layout().regroup_button_rect(width, height),
                )
            } else {
                false
            };
            if released_over_regroup {
                let active = status_party_regroup_active(&self.desktop_input.keys);
                self.activate_party_regroup(active);
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }
        if self.advancement.is_some() {
            let pressed_control = self
                .advancement
                .as_ref()
                .and_then(|state| state.pressed_control);
            let hovered_control = if let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            {
                let point = [cursor.x as f32, cursor.y as f32];
                let ui_scale = self.console_ui_scale(width, height);
                self.advancement_control_at_point(point, width, height, ui_scale)
            } else {
                None
            };
            if let Some(state) = self.advancement.as_mut() {
                state.pressed_control = None;
            }
            if let Some(control) = advancement_released_control(pressed_control, hovered_control) {
                self.activate_script_advancement_control(control);
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }
        if self.discipline_open {
            let pressed = self.discipline_pane.pressed_control.take();
            let hovered = if let (Some(cursor), Some((width, height))) =
                (self.desktop_input.pointer.last_cursor, self.surface_size())
            {
                self.discipline_pane_control_at_point(
                    [cursor.x as f32, cursor.y as f32],
                    width,
                    height,
                )
            } else {
                None
            };
            if pressed.is_some() && pressed == hovered {
                self.activate_discipline_pane_control(pressed.expect("pressed control checked"));
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }
        // An item dragged from the belt with the inventory closed goes to the belt cell it is
        // let go over; anywhere else, or after a plain click, it stays held.
        if !self.inventory_open && self.inventory_drag_item_guid.take().is_some() {
            let drag_offset = self.inventory_drag_cell_offset.take().unwrap_or((0, 0));
            let moved = self.take_inventory_drag_moved();
            let belt_cell = self
                .desktop_input
                .pointer
                .last_cursor
                .filter(|_| moved)
                .and_then(|cursor| self.belt_slot_at([cursor.x as f32, cursor.y as f32]))
                .and_then(|slot| slot.checked_sub(drag_offset.0));
            let over_status_bar = self
                .desktop_input
                .pointer
                .last_cursor
                .is_some_and(|cursor| {
                    self.point_over_status_bar([cursor.x as f32, cursor.y as f32])
                });
            if let Some(slot) = belt_cell
                && let Some(script_runtime) = &mut self.script_runtime
            {
                let effects =
                    script_runtime.place_current_player_held_inventory_item(0x200, slot, 0);
                self.apply_window_script_effects("quick_use_drag", effects);
            } else if moved && !over_status_bar {
                // Dragged off the bar into the world: put down there.
                self.put_held_item_in_world();
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }
        if self.inventory_open {
            if self.vault_ok_pressed {
                self.vault_ok_pressed = false;
                if self
                    .desktop_input
                    .pointer
                    .last_cursor
                    .is_some_and(|cursor| {
                        self.vault_ok_button_at([cursor.x as f32, cursor.y as f32])
                    })
                {
                    self.close_vault();
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return;
            }
            let dragged = self.inventory_drag_item_guid.take();
            let drag_offset = self.inventory_drag_cell_offset.take().unwrap_or((0, 0));
            // A plain click picks the item up and leaves it held; only a drag puts it down
            // where it is let go. Letting go of a click that started no drag (one that took
            // an item from the world into the hand) leaves the hand alone.
            if dragged.is_none() || !self.take_inventory_drag_moved() {
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return;
            }
            let hovered_grid =
                self.desktop_input.pointer.last_cursor.and_then(|cursor| {
                    self.inventory_grid_cell_at([cursor.x as f32, cursor.y as f32])
                });
            // A worn slot takes the item whichever of its cells it is let go over.
            let drag_offset =
                if hovered_grid.is_some_and(|(slot_code, _, _)| slot_code & 0x1ff != 0) {
                    (0, 0)
                } else {
                    drag_offset
                };
            if let (Some(_item_guid), Some((slot_code, grid_x, grid_y))) = (dragged, hovered_grid)
                && let (Some(grid_x), Some(grid_y)) = (
                    grid_x.checked_sub(drag_offset.0),
                    grid_y.checked_sub(drag_offset.1),
                )
                && let Some(script_runtime) = &mut self.script_runtime
            {
                let effects = script_runtime
                    .place_current_player_held_inventory_item(slot_code, grid_x, grid_y);
                self.apply_window_script_effects("inventory_drag", effects);
            }
            let over_vault = self
                .desktop_input
                .pointer
                .last_cursor
                .is_some_and(|cursor| {
                    let point = [cursor.x as f32, cursor.y as f32];
                    self.point_over_vault_pane(point) || self.point_over_inventory_pane(point)
                });
            let over_status_bar = self
                .desktop_input
                .pointer
                .last_cursor
                .is_some_and(|cursor| {
                    self.point_over_status_bar([cursor.x as f32, cursor.y as f32])
                });
            if hovered_grid.is_none() && !over_vault && !over_status_bar {
                self.put_held_item_in_world();
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }
    }
}
