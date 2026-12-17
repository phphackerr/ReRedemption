//! Cursor movement and the mouse wheel.

use crate::*;

impl WindowShell {
    pub(crate) fn on_cursor_moved(&mut self, position: PhysicalPosition<f64>) {
        if let Some(page) = self.frontend_menu {
            let previous = self.frontend_button_at_cursor(page);
            self.desktop_input.pointer.last_cursor = Some(position);
            let current = self.frontend_button_at_cursor(page);
            if previous != current && current.is_some() && self.options.drag.is_none() {
                self.consume_ui_foley_rng("buttonrollover");
            }
            if self.options.drag.is_some() {
                self.drag_option(page);
            }
            if (previous != current || self.options.drag.is_some())
                && let Some(window) = &self.window
            {
                window.request_redraw();
            }
            return;
        }
        if self.map.is_some() {
            self.desktop_input.pointer.last_cursor = Some(position);
            if self.update_chronicle_map_hover([position.x as f32, position.y as f32])
                && let Some(window) = &self.window
            {
                window.request_redraw();
            }
            return;
        }
        if self.desktop_input.pointer.looking
            && !self.console.active
            && self.frontend_menu.is_none()
            && self.advancement.is_none()
            && !self.quest_open
            && !self.character_open
            && !self.discipline_open
            && !self.inventory_open
            && self.map.is_none()
            && self.read_text.is_none()
            && self.buy_sell.is_none()
        {
            if self
                .desktop_input
                .pointer
                .right_press_cursor
                .is_some_and(|start| right_click_drag_threshold_exceeded(start, position))
            {
                self.desktop_input.pointer.right_dragged = true;
            }
            if let (Some(previous), Some(camera)) =
                (self.desktop_input.pointer.last_cursor, &mut self.camera)
            {
                let delta_x = (position.x - previous.x) as f32;
                let delta_y = (position.y - previous.y) as f32;
                if self.player.as_ref().is_some_and(|player| player.enabled) {
                    camera.orbit_pixels(delta_x, delta_y);
                    sync_camera_to_player(camera, self.player.as_ref());
                } else {
                    camera.look_pixels(delta_x, delta_y);
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
        }
        self.desktop_input.pointer.last_cursor = Some(position);
        self.drag_read_text_slider();
    }

    pub(crate) fn on_mouse_wheel(&mut self, delta: MouseScrollDelta) {
        if let Some(page) = self.frontend_menu {
            self.scroll_options(page, mouse_wheel_lines(delta));
            return;
        }
        if self.script_camera_owned {
            return;
        }
        if let Some(state) = &mut self.buy_sell {
            let lines = mouse_wheel_lines(delta);
            if lines > 0.0 {
                state.scroll_offset = state.scroll_offset.saturating_sub(lines.ceil() as usize);
            } else if lines < 0.0 {
                let max_offset = self
                    .script_runtime
                    .as_ref()
                    .and_then(|runtime| {
                        runtime.active_buy_sell_view(state.source_session_index, state.mode)
                    })
                    .map(|view| view.rows.len().saturating_sub(1))
                    .unwrap_or(0);
                state.scroll_offset = state
                    .scroll_offset
                    .saturating_add((-lines).ceil() as usize)
                    .min(max_offset);
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }
        if self.console.active
            || self.advancement.is_some()
            || self.read_text.is_some()
            || self.conversation_choices.is_some()
        {
            return;
        }
        if self.control_scheme == re_input::ControlScheme::Classic
            && self.player.as_ref().is_some_and(|player| player.enabled)
        {
            return;
        }
        if let Some(camera) = &mut self.camera {
            camera.zoom_lines(mouse_wheel_lines(delta));
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
    }
}
