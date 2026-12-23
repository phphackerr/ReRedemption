//! The player looks into another app and comes back. Only phones take the screen away for it.

use crate::*;

impl WindowShell {
    pub(super) fn go_away(&mut self) {
        self.is_away = true;
        if let Some(renderer) = &mut self.renderer {
            renderer.leave_window();
        }
        if let Some(audio) = &self.audio {
            audio.hold(true);
        }
    }

    /// Everything goes on from where it was left.
    pub(super) fn come_back(&mut self, event_loop: &ActiveEventLoop) {
        let (Some(window), Some(renderer)) = (&self.window, &mut self.renderer) else {
            return;
        };
        if let Err(error) = renderer.enter_window(window.clone()) {
            self.failure = Some(anyhow::anyhow!("cannot draw in the window again: {error}"));
            event_loop.exit();
            return;
        }
        window.request_redraw();
        self.is_away = false;
        if let Some(audio) = &self.audio {
            audio.hold(false);
        }
        self.video.go_on();
        self.console.last_draw = None;
        // The world did not live through this time.
        re_core::clock::set_paused(true);
        re_core::clock::tick(Instant::now());
        if !self.video.active() {
            self.sync_game_pause();
        }
        #[cfg(target_os = "android")]
        if let Some(app) = &self.android_app {
            crate::android::hide_android_system_bars(app);
        }
    }
}
