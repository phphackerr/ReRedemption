//! Touch controls.

use super::*;

impl WindowShell {
    pub(crate) fn touch_overlay_frame(&self, width: u32, height: u32) -> re_ui::TouchOverlayFrame {
        if !self.should_show_touch_controls() {
            return re_ui::TouchOverlayFrame::default();
        }
        let layout = touch_control_layout(width, height);
        let joystick_axis = self.touch_input.joystick_axis(layout);
        let joystick_active = self.touch_input.joystick_touch.is_some();
        let knob_center = [
            layout.joystick_center[0] + joystick_axis[0] * layout.joystick_radius * 0.58,
            layout.joystick_center[1] - joystick_axis[1] * layout.joystick_radius * 0.58,
        ];
        re_ui::TouchOverlayFrame {
            controls: vec![
                re_ui::TouchOverlayControl {
                    label: String::new(),
                    center: layout.joystick_center,
                    radius: layout.joystick_radius,
                    knob_center: Some(knob_center),
                    active: joystick_active,
                },
                re_ui::TouchOverlayControl {
                    label: "F".to_owned(),
                    center: layout.interact_center,
                    radius: layout.interact_radius,
                    knob_center: None,
                    active: self.touch_input.interact_touch.is_some(),
                },
                re_ui::TouchOverlayControl {
                    label: "CON".to_owned(),
                    center: layout.console_center,
                    radius: layout.console_radius,
                    knob_center: None,
                    active: self.console.active || self.touch_input.console_touch.is_some(),
                },
            ],
        }
    }

    pub(crate) fn should_show_touch_controls(&self) -> bool {
        cfg!(target_os = "android")
            || self.touch_input.joystick_touch.is_some()
            || self.touch_input.look_touch.is_some()
            || self.touch_input.interact_touch.is_some()
            || self.touch_input.console_touch.is_some()
    }

    pub(crate) fn handle_touch_event(&mut self, touch: Touch) {
        if self.conversation_choices.is_some() {
            if touch.phase == TouchPhase::Started
                && let Some((width, height)) = self.surface_size()
            {
                let point = [touch.location.x as f32, touch.location.y as f32];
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
            return;
        }
        if self.conversation_ui_open {
            return;
        }
        let Some((width, height)) = self.surface_size() else {
            return;
        };
        let layout = touch_control_layout(width, height);
        let position = [touch.location.x as f32, touch.location.y as f32];
        match touch.phase {
            TouchPhase::Started => {
                self.handle_touch_started(touch.id, position, layout, width, height)
            }
            TouchPhase::Moved => self.handle_touch_moved(touch.id, position),
            TouchPhase::Ended | TouchPhase::Cancelled => self.handle_touch_finished(touch.id),
        }
    }

    pub(crate) fn handle_touch_started(
        &mut self,
        id: u64,
        position: [f32; 2],
        layout: TouchControlLayout,
        width: u32,
        height: u32,
    ) {
        if self.advancement.is_some() {
            let ui_scale = self.console_ui_scale(width, height);
            if let Some(row) = advancement_row_at_point(position, width, height, ui_scale) {
                self.spend_script_advancement_row(row);
                return;
            }
            if let Some((player_guid, group_index, row_offset)) =
                self.advancement.as_ref().map(|state| {
                    (
                        state.player_guid,
                        state.discipline_group_index,
                        state
                            .discipline_row_offsets
                            .get(&state.discipline_group_index)
                            .copied()
                            .unwrap_or(0),
                    )
                })
                && let Some(row_count) = self.script_runtime.as_ref().map(|runtime| {
                    runtime
                        .advancement_discipline_rows_for_group(player_guid, group_index)
                        .len()
                })
                && let Some(row) = advancement_discipline_row_at_point(
                    position,
                    width,
                    height,
                    ui_scale,
                    row_count.saturating_sub(row_offset).min(5),
                )
            {
                self.spend_script_advancement_discipline_row(row);
                return;
            }
            if point_in_rect(
                position,
                re_ui::advancement_overlay_group_prev_rect(width, height, ui_scale),
            ) {
                self.scroll_script_advancement_discipline_tabs(-1);
                return;
            }
            if point_in_rect(
                position,
                re_ui::advancement_overlay_group_next_rect(width, height, ui_scale),
            ) {
                self.scroll_script_advancement_discipline_tabs(1);
                return;
            }
            for slot in 0..5 {
                if re_ui::advancement_overlay_group_tab_rect(width, height, ui_scale, slot)
                    .is_some_and(|rect| point_in_rect(position, rect))
                {
                    self.select_script_advancement_discipline_tab(slot);
                    return;
                }
            }
            if point_in_rect(
                position,
                re_ui::advancement_overlay_discipline_prev_rect(width, height, ui_scale),
            ) {
                self.scroll_script_advancement_discipline_rows(-1);
                return;
            }
            if point_in_rect(
                position,
                re_ui::advancement_overlay_discipline_next_rect(width, height, ui_scale),
            ) {
                self.scroll_script_advancement_discipline_rows(1);
                return;
            }
            if point_in_rect(
                position,
                re_ui::advancement_overlay_reset_rect(width, height, ui_scale),
            ) {
                self.reset_script_advancement();
                return;
            }
            if point_in_rect(
                position,
                re_ui::advancement_overlay_ok_rect(width, height, ui_scale),
            ) {
                self.commit_script_advancement();
            }
            return;
        }
        if self.buy_sell.is_some() {
            let ui_scale = self.console_ui_scale(width, height);
            if point_in_rect(
                position,
                re_ui::buy_sell_overlay_buy_rect(width, height, ui_scale),
            ) {
                if let Some(state) = &mut self.buy_sell {
                    state.mode = BuySellMode::Buy;
                    state.scroll_offset = 0;
                }
                return;
            }
            if point_in_rect(
                position,
                re_ui::buy_sell_overlay_sell_rect(width, height, ui_scale),
            ) {
                if let Some(state) = &mut self.buy_sell {
                    state.mode = BuySellMode::Sell;
                    state.scroll_offset = 0;
                }
                return;
            }
            if point_in_rect(
                position,
                re_ui::buy_sell_overlay_done_rect(width, height, ui_scale),
            ) {
                self.close_buy_sell(false);
                return;
            }
            if let Some(state) = self.buy_sell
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
                        .is_some_and(|rect| point_in_rect(position, rect))
                    {
                        self.activate_buy_sell_row(row.action);
                        break;
                    }
                }
            }
            return;
        }
        if self.read_text.is_some() {
            if point_in_rect(
                position,
                re_ui::read_text_overlay_ok_rect(
                    width,
                    height,
                    self.console_ui_scale(width, height),
                ),
            ) {
                self.close_read_text();
            }
            return;
        }
        if point_in_circle(
            position,
            layout.console_center,
            layout.console_radius * 1.18,
        ) {
            self.touch_input.console_touch = Some(id);
            self.toggle_window_console();
            return;
        }

        if self.console.active {
            if point_in_rect(position, self.console_input_rect(width, height)) {
                self.request_console_text_input();
            }
            return;
        }

        if point_in_circle(
            position,
            layout.interact_center,
            layout.interact_radius * 1.18,
        ) {
            self.touch_input.interact_touch = Some(id);
            self.activate_nearest_interaction(DEFAULT_INTERACTION_RADIUS);
            return;
        }

        if self.touch_input.joystick_touch.is_none()
            && point_in_circle(
                position,
                layout.joystick_center,
                layout.joystick_radius * 1.45,
            )
        {
            self.touch_input.joystick_touch = Some(id);
            self.touch_input.joystick_position = position;
            return;
        }

        if self.touch_input.look_touch.is_none() {
            self.touch_input.look_touch = Some(id);
            self.touch_input.last_look_position = Some(position);
        }
    }

    pub(crate) fn handle_touch_moved(&mut self, id: u64, position: [f32; 2]) {
        if self.touch_input.joystick_touch == Some(id) {
            self.touch_input.joystick_position = position;
            return;
        }
        if self.touch_input.look_touch == Some(id) && !self.console.active {
            if let (Some(previous), Some(camera)) =
                (self.touch_input.last_look_position, &mut self.camera)
            {
                let delta_x = (position[0] - previous[0]) * TOUCH_LOOK_SENSITIVITY;
                let delta_y = (position[1] - previous[1]) * TOUCH_LOOK_SENSITIVITY;
                if self.player.as_ref().is_some_and(|player| player.enabled) {
                    camera.orbit_pixels(delta_x, delta_y);
                    sync_camera_to_player(camera, self.player.as_ref());
                } else {
                    camera.look_pixels(delta_x, delta_y);
                }
            }
            self.touch_input.last_look_position = Some(position);
        }
    }

    pub(crate) fn handle_touch_finished(&mut self, id: u64) {
        if self.touch_input.joystick_touch == Some(id) {
            self.touch_input.joystick_touch = None;
            self.touch_input.joystick_position = [0.0, 0.0];
        }
        if self.touch_input.look_touch == Some(id) {
            self.touch_input.look_touch = None;
            self.touch_input.last_look_position = None;
        }
        if self.touch_input.interact_touch == Some(id) {
            self.touch_input.interact_touch = None;
        }
        if self.touch_input.console_touch == Some(id) {
            self.touch_input.console_touch = None;
        }
    }

    pub(crate) fn touch_movement_axis(&self) -> [f32; 2] {
        let Some((width, height)) = self.surface_size() else {
            return [0.0, 0.0];
        };
        self.touch_input
            .joystick_axis(touch_control_layout(width, height))
    }
}
