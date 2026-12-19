//! Boxes that ask before the menus do something, and the events that answer them.

use crate::*;

impl WindowShell {
    /// Gives an open box the mouse and the keyboard. Returns `false` for what it leaves alone.
    pub(super) fn on_dialog_event(&mut self, event: &WindowEvent) -> bool {
        let point = self.cursor_on_canvas();
        match event {
            WindowEvent::KeyboardInput { event, .. } if event.state.is_pressed() => {
                let code = match event.physical_key {
                    PhysicalKey::Code(KeyCode::Backquote) if !self.dialog_takes_text() => {
                        return false;
                    }
                    PhysicalKey::Code(code) => Some(code),
                    PhysicalKey::Unidentified(_) => None,
                };
                let held = event.repeat && code != Some(KeyCode::Backspace);
                if !held || self.dialog_takes_text() && code != Some(KeyCode::Enter) {
                    self.press_dialog_key(code, event.text.as_deref());
                }
            }
            WindowEvent::Ime(Ime::Commit(text)) => self.press_dialog_key(None, Some(text)),
            WindowEvent::MouseInput { state, button, .. } => {
                let (Some(point), MouseButton::Left) = (point, button) else {
                    // Buttons held since before the box opened can still be let go.
                    return state.is_pressed();
                };
                if state.is_pressed() {
                    self.press_dialog(point);
                } else {
                    self.desktop_input.pointer.left_button = false;
                    self.release_dialog(point);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                const LINE: f32 = 10.0;
                self.scroll_dialog((-mouse_wheel_lines(*delta) * LINE) as i32);
            }
            WindowEvent::Touch(touch) => {
                self.desktop_input.pointer.last_cursor = Some(touch.location);
                let Some(point) = self.cursor_on_canvas() else {
                    return true;
                };
                match touch.phase {
                    winit::event::TouchPhase::Started => self.press_dialog(point),
                    winit::event::TouchPhase::Ended => self.release_dialog(point),
                    _ => self.drag_dialog_slider(),
                }
            }
            _ => return false,
        }
        true
    }

    /// Starts a new game, asking first when that loses an autosave.
    pub(super) fn ask_for_new_game(&mut self) {
        if !self.slot_in_use(0) {
            self.start_new_game();
            return;
        }
        let text = self.localized_rollover_string("UI_SPLOADSAVE_OVERWRITEAUTOSAVE");
        self.show_message_box("UI_WARNING", text, DialogPurpose::NewGame);
    }

    pub(crate) fn start_new_game(&mut self) {
        if let Some(audio) = &mut self.audio {
            audio.stop_music();
        }
        self.start_intro();
    }
}
