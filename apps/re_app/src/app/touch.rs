//! Text typed on an on-screen keyboard.

use crate::*;

impl WindowShell {
    pub(crate) fn on_ime(&mut self, event_loop: &ActiveEventLoop, event: Ime) {
        self.handle_console_ime(event_loop, event);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
