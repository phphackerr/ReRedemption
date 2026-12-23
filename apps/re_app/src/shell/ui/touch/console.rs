//! The console for the fingers: over the whole width of what the phone's keyboard leaves free,
//! in letters of a readable size, with buttons to close it and to go through past commands.

use super::*;
use re_ui::{ConsoleOverlayLineKind, RolloverBitmapFont};
use std::sync::{Arc, Mutex};

/// The size of the letters, in units.
const LETTERS: f32 = 14.5;
/// The most of the screen the console takes without a keyboard under it.
const TAKES: f32 = 0.62;
/// How often the phone is asked what its keyboard covers.
const ASKS_EVERY: Duration = Duration::from_millis(120);

/// The left, top, right and bottom of what nothing of the phone's own covers, in pixels, once
/// it is known.
pub(crate) type FreeScreen = Arc<Mutex<Option<[i32; 4]>>>;

/// What the console for the fingers keeps.
#[derive(Default)]
pub(crate) struct FingerConsole {
    letters: Option<(u32, RolloverBitmapFont)>,
    pub(crate) free: FreeScreen,
    asked_at: Option<Instant>,
    /// How many lines were printed when the shown ones were last looked at.
    seen: usize,
}

/// Where its parts are, in pixels.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ConsolePlaces {
    pub(crate) ground: [f32; 4],
    pub(crate) lines: [f32; 4],
    pub(crate) input: [f32; 4],
    pub(crate) close: [f32; 4],
    pub(crate) older: [f32; 4],
    pub(crate) newer: [f32; 4],
    /// The phone's keyboard is up.
    pub(crate) typing: bool,
}

/// Lays the console out on a screen `width` by `height` with `free` of it left.
fn console_places([width, height]: [f32; 2], free: Option<[i32; 4]>, unit: f32) -> ConsolePlaces {
    let whole = [0.0, 0.0, width, height];
    let [left, _, right, bottom] = free
        .map(|free| free.map(|side| side as f32))
        .filter(|[left, top, right, bottom]| right - left > unit * 200.0 && bottom - top > 0.0)
        .unwrap_or(whole);
    let typing = bottom < height * 0.85;
    let foot = bottom.min(height * TAKES).max(unit * 110.0);
    let (edge, gap) = (unit * 14.0, unit * 8.0);
    let from = left.max(0.0) + edge;
    let side = unit * 46.0;
    let button_height = side.min((foot - gap * 4.0) / 3.0);
    let button_left = right.min(width) - edge - side;
    let button = |place: f32| {
        let top = gap + place * (button_height + gap);
        [button_left, top, side, button_height]
    };
    let input_height = unit * 34.0;
    let across = button_left - gap - from;
    let input = [from, foot - gap - input_height, across, input_height];
    ConsolePlaces {
        ground: [0.0, 0.0, width, foot],
        lines: [from, gap, across, input[1] - gap * 1.5],
        input,
        close: button(0.0),
        older: button(1.0),
        newer: button(2.0),
        typing,
    }
}

/// Letters as the fonts number them.
fn numbered(text: &str) -> String {
    text.chars()
        .map(|letter| match letter {
            'А'..='я' => char::from((u32::from(letter) - 0x410 + 192) as u8),
            'ё' => '\u{b8}',
            'Ё' => '\u{a8}',
            _ => letter,
        })
        .collect()
}

impl WindowShell {
    pub(crate) fn console_led_by_fingers(&self) -> bool {
        self.console.active && (self.hands.led_by == LedBy::Fingers || cfg!(target_os = "android"))
    }

    pub(crate) fn console_places(&self) -> Option<ConsolePlaces> {
        if !self.console_led_by_fingers() {
            return None;
        }
        let layout = self.touch_layout()?;
        let free = self.console.fingers.free.lock().ok().and_then(|free| *free);
        Some(console_places(
            [layout.width, layout.height],
            free,
            layout.unit,
        ))
    }

    /// Gets what the console for the fingers needs for the next picture.
    pub(crate) fn prepare_finger_console(&mut self) {
        let printed = self.console.runtime.printed_lines();
        if !self.console_led_by_fingers() {
            self.console.fingers.seen = printed;
            self.console.fingers.asked_at = None;
            return;
        }
        let asked = self.console.fingers.asked_at;
        if asked.is_none_or(|asked| asked.elapsed() >= ASKS_EVERY) {
            self.console.fingers.asked_at = Some(Instant::now());
            #[cfg(target_os = "android")]
            if let Some(app) = &self.android_app {
                crate::android::find_free_screen(app, self.console.fingers.free.clone());
            }
        }
        let Some(layout) = self.touch_layout() else {
            return;
        };
        let size = (layout.unit * LETTERS).round() as u32;
        if self.console.fingers.letters.as_ref().map(|one| one.0) != Some(size)
            && let (Some(font), Some(overlay)) = (system_font(size), &mut self.console_overlay)
        {
            overlay.set_console_letters(Some(font.clone()));
            self.console.fingers.letters = Some((size, font));
        }
        // What is being read stays where it is while more is printed under it.
        if self.console.scroll > 0
            && let Some(places) = self.console_places()
        {
            let new = self.console.runtime.output_since(self.console.fingers.seen);
            let rows = self.console_rows(new, places.lines[2]).len();
            self.console.scroll += rows;
            self.scroll_finger_console(0);
        }
        self.console.fingers.seen = printed;
    }

    /// The rows that `lines` of the console take in a box `width` wide, the last one first.
    fn console_rows<'a>(
        &'a self,
        lines: &'a [re_game::ConsoleOutputLine],
        width: f32,
    ) -> Vec<(ConsoleOverlayLineKind, String)> {
        let Some((_, font)) = &self.console.fingers.letters else {
            return Vec::new();
        };
        lines
            .iter()
            .rev()
            .flat_map(|line| {
                let mut rows = re_ui::message_log_wrap(&numbered(&line.text), width as i32, font);
                rows.reverse();
                let kind = console_overlay_line_kind(line.kind);
                rows.into_iter().map(move |row| (kind, row))
            })
            .collect()
    }

    /// How high a row of the console is, in pixels.
    pub(super) fn console_row_height(&self) -> Option<f32> {
        let (_, font) = self.console.fingers.letters.as_ref()?;
        Some(font.nominal_height.max(1) as f32)
    }

    /// The rows the console shows, the last one first.
    pub(super) fn shown_console_rows(
        &self,
        places: &ConsolePlaces,
    ) -> Vec<(ConsoleOverlayLineKind, String)> {
        let Some(height) = self.console_row_height() else {
            return Vec::new();
        };
        let mut rows = self.console_rows(self.console.runtime.output(), places.lines[2]);
        rows.drain(..self.console.scroll.min(rows.len()));
        rows.truncate((places.lines[3] / height) as usize);
        rows
    }

    /// The end of what is typed, as much of it as there is room for.
    pub(super) fn shown_console_input(&self, places: &ConsolePlaces, inset: f32) -> String {
        let Some((_, font)) = &self.console.fingers.letters else {
            return String::new();
        };
        let text = numbered(&format!("> {}_", self.console.input));
        let room = (places.input[2] - inset * 2.0) as i32;
        let mut letters = text.chars();
        while re_ui::message_log_text_width(letters.as_str(), font) > room {
            letters.next();
        }
        letters.as_str().to_owned()
    }

    /// Shows what was printed `rows` earlier, or later.
    pub(super) fn scroll_finger_console(&mut self, rows: i32) {
        let (Some(places), Some(height)) = (self.console_places(), self.console_row_height())
        else {
            return;
        };
        let room = (places.lines[3] / height) as usize;
        let all = self.console_rows(self.console.runtime.output(), places.lines[2]);
        let most = all.len().saturating_sub(room);
        let scroll = self.console.scroll.saturating_add_signed(rows as isize);
        self.console.scroll = scroll.min(most);
    }

    /// A finger comes down on the console at `at`.
    pub(super) fn press_finger_console(&mut self, places: &ConsolePlaces, at: [f32; 2]) {
        // Between two buttons there is nothing to miss.
        let on = |[x, y, width, height]: [f32; 4]| {
            let spare = (places.older[1] - places.close[1] - height).max(0.0) * 0.5;
            let rect = [
                x - spare,
                y - spare,
                width + spare * 2.0,
                height + spare * 2.0,
            ];
            point_in_rect(at, rect)
        };
        if on(places.close) {
            self.toggle_window_console();
        } else if on(places.older) {
            self.navigate_console_history(-1);
        } else if on(places.newer) {
            self.navigate_console_history(1);
        } else if point_in_rect(at, places.input) {
            self.request_console_text_input();
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_console_stays_over_the_keyboard() {
        let screen = [2400.0, 1080.0];
        let over = console_places(screen, Some([0, 0, 2270, 580]), 2.6);
        assert!(over.typing);
        assert_eq!(over.ground, [0.0, 0.0, 2400.0, 580.0]);
        for [x, y, width, height] in [over.lines, over.input, over.close, over.older, over.newer] {
            assert!(x > 0.0 && x + width < 2270.0);
            assert!(y > 0.0 && y + height < 580.0);
        }
        assert!(over.lines[1] + over.lines[3] < over.input[1]);
        assert!(over.newer[1] > over.older[1] + over.older[3]);
        for free in [None, Some([0, 0, 0, 0])] {
            let alone = console_places(screen, free, 2.6);
            assert!(!alone.typing);
            assert!(alone.ground[3] < 700.0);
        }
    }

    #[test]
    fn cyrillic_letters_are_numbered_like_in_the_games_texts() {
        assert_eq!(numbered("map Яя"), "map \u{df}\u{ff}");
    }
}
