//! Touch and IME text input.

use crate::*;

impl WindowShell {
    pub(crate) fn on_touch(&mut self, touch: Touch) {
        if self.script_camera_holds_input() {
            return;
        }
        self.handle_touch_event(touch);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    pub(crate) fn on_ime(&mut self, event_loop: &ActiveEventLoop, event: Ime) {
        self.handle_console_ime(event_loop, event);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
