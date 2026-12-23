//! Looking back through the status bar's message box with its scroll bar.

use super::*;
use re_ui::StatusBarScrollControl;

impl WindowShell {
    /// How far the messages can be pushed up.
    fn message_log_max_scroll(&self) -> i32 {
        let [_, _, _, height] = self.status_bar_layout().message_box;
        self.status_bar_font
            .as_ref()
            .map_or(0, |font| self.message_log.max_scroll(font, height as i32))
    }

    /// The scroll bar's slider on the canvas.
    pub(crate) fn message_log_slider(&self) -> [f32; 4] {
        self.status_bar_layout()
            .message_slider_rect(self.message_log_max_scroll(), self.message_log.scroll())
    }

    fn scroll_message_log_to(&mut self, scroll: i32) {
        let max_scroll = self.message_log_max_scroll();
        self.message_log.scroll_to(scroll, max_scroll);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// Presses the message box's scroll bar at canvas point `point`: beside the slider it turns
    /// a page. Returns `false` when the point is elsewhere.
    pub(crate) fn press_message_log(&mut self, point: [f32; 2]) -> bool {
        let max_scroll = self.message_log_max_scroll();
        let scroll = self.message_log.scroll();
        let layout = self.status_bar_layout();
        let Some(control) = layout.message_scroll_control_at(max_scroll, scroll, point) else {
            return false;
        };
        let page = layout.message_box[3] as i32;
        match control {
            // With every message in view there is nowhere to pull the slider.
            StatusBarScrollControl::Slider if max_scroll > 0 => {
                self.message_log_grip = Some(point[1] - self.message_log_slider()[1]);
            }
            StatusBarScrollControl::Slider => {}
            StatusBarScrollControl::PageUp => self.scroll_message_log_to(scroll - page),
            StatusBarScrollControl::PageDown => self.scroll_message_log_to(scroll + page),
        }
        true
    }

    /// Pulls the messages along with the held slider.
    pub(crate) fn drag_message_log_slider(&mut self) {
        let (Some(grip), Some(point)) = (self.message_log_grip, self.cursor_on_canvas()) else {
            return;
        };
        let scroll = self
            .status_bar_layout()
            .message_scroll_at_slider(self.message_log_max_scroll(), point[1] - grip);
        self.scroll_message_log_to(scroll);
    }

    /// Whether the messages can be pushed along by a finger at canvas point `point`.
    pub(crate) fn message_log_slides_at(&self, point: [f32; 2]) -> bool {
        self.status_bar_shown()
            && self.message_log_max_scroll() > 0
            && point_in_rect(point, self.status_bar_layout().message_box)
    }

    /// Shows the messages `by` further down.
    pub(crate) fn slide_message_log(&mut self, by: i32) {
        self.scroll_message_log_to(self.message_log.scroll() + by);
    }

    /// Turns the messages by `lines` of the mouse wheel. Returns `false` when the cursor is not
    /// over them.
    pub(crate) fn wheel_message_log(&mut self, lines: f32) -> bool {
        let Some(line) = self
            .status_bar_font
            .as_ref()
            .filter(|_| self.status_bar_shown())
            .map(|font| font.nominal_height as f32)
        else {
            return false;
        };
        let [x, y, width, height] = self.status_bar_layout().message_box;
        let bar = self.status_bar_layout().message_scroll_bar;
        if !self.cursor_on_canvas().is_some_and(|point| {
            point[0] >= x
                && point[0] < (x + width).max(bar[0] + bar[2])
                && point[1] >= y
                && point[1] < y + height
        }) {
            return false;
        }
        self.scroll_message_log_to(self.message_log.scroll() - (lines * line) as i32);
        true
    }
}
