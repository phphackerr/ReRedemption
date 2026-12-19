//! Keyboard input: console, panes, conversations and movement keys.

use crate::*;

impl WindowShell {
    pub(crate) fn on_keyboard_input(&mut self, event_loop: &ActiveEventLoop, event: KeyEvent) {
        if self.handle_console_keyboard(event_loop, &event) {
            return;
        }
        if let Some(page) = self.frontend_menu
            && !self.console.active
            && event.physical_key == PhysicalKey::Code(KeyCode::Escape)
        {
            if event.state.is_pressed() && !event.repeat {
                self.back_option(page);
            }
            return;
        }
        if let Some(page @ (WindowFrontendMenu::Save | WindowFrontendMenu::Load)) =
            self.frontend_menu
            && !self.console.active
        {
            if event.state.is_pressed() {
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::ArrowDown) => self.saves.step(1),
                    PhysicalKey::Code(KeyCode::ArrowUp) => self.saves.step(-1),
                    PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) if !event.repeat => {
                        self.activate_slot(page)
                    }
                    _ => {}
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            return;
        }
        if self.script_camera_holds_input() {
            return;
        }
        if self.advancement.is_some() {
            if event.state == ElementState::Pressed
                && !event.repeat
                && let PhysicalKey::Code(code) = event.physical_key
            {
                let row = match code {
                    KeyCode::Digit1 | KeyCode::Numpad1 => Some(0),
                    KeyCode::Digit2 | KeyCode::Numpad2 => Some(1),
                    KeyCode::Digit3 | KeyCode::Numpad3 => Some(2),
                    KeyCode::Digit4 | KeyCode::Numpad4 => Some(3),
                    KeyCode::Digit5 | KeyCode::Numpad5 => Some(4),
                    KeyCode::Digit6 | KeyCode::Numpad6 => Some(5),
                    KeyCode::Digit7 | KeyCode::Numpad7 => Some(6),
                    KeyCode::Digit8 | KeyCode::Numpad8 => Some(7),
                    KeyCode::Digit9 | KeyCode::Numpad9 => Some(8),
                    KeyCode::Digit0 | KeyCode::Numpad0 => Some(9),
                    _ => None,
                };
                if let Some(row) = row {
                    self.spend_script_advancement_row(row);
                } else if code == KeyCode::KeyR {
                    self.reset_script_advancement();
                } else if code == KeyCode::ArrowLeft {
                    self.cycle_script_advancement_discipline_group(-1);
                } else if code == KeyCode::ArrowRight {
                    self.cycle_script_advancement_discipline_group(1);
                } else if matches!(code, KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space) {
                    self.commit_script_advancement();
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            return;
        }
        if let Some(choice_state) = self.conversation_choices.clone() {
            if event.state == ElementState::Pressed
                && !event.repeat
                && let PhysicalKey::Code(code) = event.physical_key
            {
                if code == KeyCode::Escape {
                    self.abort_current_conversation();
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                    return;
                }
                let choice_index = match code {
                    KeyCode::Digit1 => Some(0),
                    KeyCode::Digit2 => Some(1),
                    KeyCode::Digit3 => Some(2),
                    KeyCode::Digit4 => Some(3),
                    KeyCode::Digit5 => Some(4),
                    KeyCode::Digit6 => Some(5),
                    KeyCode::Digit7 => Some(6),
                    KeyCode::Digit8 => Some(7),
                    KeyCode::Digit9 => Some(8),
                    _ => None,
                };
                if let Some(choice_index) = choice_index
                    && choice_index < choice_state.voice_keys.len()
                {
                    self.activate_conversation_choice(choice_index);
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
            return;
        }
        if self.conversation_ui_open {
            if event.state == ElementState::Pressed
                && !event.repeat
                && let PhysicalKey::Code(code) = event.physical_key
            {
                match code {
                    KeyCode::Escape => self.abort_current_conversation(),
                    KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                        self.skip_current_conversation()
                    }
                    _ => {}
                }
                if matches!(
                    code,
                    KeyCode::Escape | KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space
                ) {
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
            return;
        }
        // A shop takes the keyboard: Escape closes it and the game's keys do nothing.
        if self.buy_sell.is_some() {
            if event.state == ElementState::Pressed
                && !event.repeat
                && let PhysicalKey::Code(KeyCode::Escape) = event.physical_key
            {
                self.close_buy_sell(false);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            return;
        }
        if self.read_text.is_some() {
            if event.state == ElementState::Pressed
                && !event.repeat
                && let PhysicalKey::Code(code) = event.physical_key
                && matches!(
                    code,
                    KeyCode::Escape | KeyCode::Enter | KeyCode::NumpadEnter
                )
            {
                self.close_read_text();
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            return;
        }
        if self.map.is_some() {
            if event.state == ElementState::Pressed
                && !event.repeat
                && let PhysicalKey::Code(KeyCode::Escape) = event.physical_key
            {
                self.map = None;
                self.map_button_pressed = false;
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            return;
        }
        // The vault takes the keyboard: Escape closes it and the game's keys do nothing.
        if self.vault_open {
            if let PhysicalKey::Code(code) = event.physical_key {
                if code == KeyCode::Escape && event.state == ElementState::Pressed && !event.repeat
                {
                    self.close_vault();
                }
                if event.state == ElementState::Released {
                    self.desktop_input.keys.release(code);
                }
            }
            return;
        }
        if let PhysicalKey::Code(code) = event.physical_key {
            if code == KeyCode::Escape && event.state == ElementState::Pressed && !event.repeat {
                self.toggle_escape_menu();
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return;
            }
            if self.escape_menu.is_some() {
                return;
            }
            if code == KeyCode::Pause && event.state == ElementState::Pressed && !event.repeat {
                self.pause_requested = !self.pause_requested;
                self.console
                    .runtime
                    .print(format!("game_pause paused={}", self.pause_requested));
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return;
            }
            if code == KeyCode::KeyH && event.state == ElementState::Pressed && !event.repeat {
                self.select_current_player_healing_discipline();
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return;
            }
            if event.state == ElementState::Pressed
                && !event.repeat
                && let Some(slot) = quick_use_slot_for_key(code)
            {
                if let Some(script_runtime) = &mut self.script_runtime {
                    let effects = script_runtime.use_current_player_belt_slot(slot);
                    self.apply_window_script_effects("quick_use_hotkey", effects);
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return;
            }
            if event.state == ElementState::Pressed
                && !event.repeat
                && let Some(slot) = discipline_slot_for_key(code)
            {
                self.select_current_player_discipline_slot(slot);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return;
            }
            if code == KeyCode::KeyF && event.state == ElementState::Pressed {
                self.activate_nearest_interaction(DEFAULT_INTERACTION_RADIUS);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return;
            }
            // Space stops what the player is doing, save for a swing under way; held, it
            // changes what a click does.
            if code == KeyCode::Space
                && event.state == ElementState::Pressed
                && !event.repeat
                && !self.console.active
                && self
                    .player
                    .as_ref()
                    .is_some_and(WindowPlayerState::can_accept_control)
            {
                self.game_control.reset();
                if !self.player_attack_busy() {
                    self.stop_player_action();
                }
            }
            match event.state {
                ElementState::Pressed => {
                    self.desktop_input.keys.press(code);
                }
                ElementState::Released => {
                    self.desktop_input.keys.release(code);
                }
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
    }
}
