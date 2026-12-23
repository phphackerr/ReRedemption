//! The box that asks or tells the player something, and the one a line is typed in. While one
//! is open it takes the mouse and the keyboard.

use super::*;
use re_ui::{DialogBox, DialogBoxControl as Control, DialogBoxLayout, DialogBoxText};

/// The button on the inventory pane that throws money away.
pub(crate) const GOLD_BUTTON: [f32; 4] = [560.0, 442.0, 26.0, 32.0];
pub(crate) const GOLD_BUTTON_PRESSED: &str = "invGoldButtonDep";

/// What the answer to a box decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DialogPurpose {
    /// Nothing: the box only tells something.
    Notice,
    /// Whether a new game starts although an autosave is there to be lost.
    NewGame,
    /// Whether to save over the game in this slot.
    OverwriteSave(u8),
    /// The name of the game saved to this slot.
    NameSave(u8),
    /// How much money to throw away.
    DropGold,
}

/// What can be typed into a box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TypedLine {
    pub(crate) digits_only: bool,
    pub(crate) limit: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct WindowDialog {
    shown: DialogBox,
    purpose: DialogPurpose,
    typed: Option<TypedLine>,
    /// Where on the slider the mouse holds it, up from its foot.
    grip: f32,
}

impl WindowDialog {
    pub(crate) fn purpose(&self) -> DialogPurpose {
        self.purpose
    }

    /// The line typed so far.
    pub(crate) fn line(&self) -> &str {
        match &self.shown.text {
            DialogBoxText::Line { text, .. } => text,
            DialogBoxText::Message(_) => "",
        }
    }

    /// Moves the box to this far from its usual place.
    pub(crate) fn place(&mut self, offset: [f32; 2]) {
        self.shown.offset = offset;
    }

    /// Adds `text` to the line as far as it has room and may hold it.
    fn type_text(&mut self, text: &str) {
        let Some(typed) = self.typed else {
            return;
        };
        let DialogBoxText::Line { text: line, .. } = &mut self.shown.text else {
            return;
        };
        for ch in text.chars().map(game_text_char) {
            if !ch.is_control()
                && u32::from(ch) < 256
                && (!typed.digits_only || ch.is_ascii_digit())
                && line.chars().count() < typed.limit
            {
                line.push(ch);
            }
        }
    }
}

/// The character the game's text uses for `ch`: its letters are numbered as in its code page,
/// the Cyrillic ones in the place of the accented Latin ones.
fn game_text_char(ch: char) -> char {
    let code = match ch {
        'А'..='я' => u32::from(ch) - 0x410 + 0xC0,
        'Ё' => 0xA8,
        'ё' => 0xB8,
        'Є' => 0xAA,
        'є' => 0xBA,
        'І' => 0xB2,
        'і' => 0xB3,
        'Ї' => 0xAF,
        'ї' => 0xBF,
        '№' => 0xB9,
        _ => return ch,
    };
    char::from(code as u8)
}

impl WindowShell {
    fn open_dialog(&mut self, text: DialogBoxText, title: &str, purpose: DialogPurpose) {
        self.desktop_input.keys.clear();
        self.dialog = Some(WindowDialog {
            shown: DialogBox {
                title: self.localized_rollover_string(title),
                text,
                scroll: 0,
                has_ok: true,
                has_cancel: purpose != DialogPurpose::Notice,
                hovered: None,
                pressed: None,
                offset: [0.0; 2],
            },
            purpose,
            typed: None,
            grip: 0.0,
        });
    }

    /// Shows the box with `text` under the string `title`; a notice can only be confirmed,
    /// anything else also refused.
    pub(crate) fn show_message_box(&mut self, title: &str, text: String, purpose: DialogPurpose) {
        self.open_dialog(DialogBoxText::Message(text), title, purpose);
        // The end of a text longer than the box comes into view.
        let end = self.dialog_max_scroll();
        if let Some(dialog) = &mut self.dialog {
            dialog.shown.scroll = end;
        }
        self.dialog_changed();
    }

    /// Asks for a line of text under the string `title`, starting from `text`.
    pub(crate) fn show_input_box(
        &mut self,
        title: &str,
        text: &str,
        typed: TypedLine,
        purpose: DialogPurpose,
    ) {
        let line = DialogBoxText::Line {
            text: String::new(),
            caret: true,
        };
        self.open_dialog(line, title, purpose);
        if let Some(dialog) = &mut self.dialog {
            dialog.typed = Some(typed);
            dialog.type_text(text);
        }
        self.dialog_changed();
    }

    /// Whether a box waits for typed text.
    pub(crate) fn dialog_takes_text(&self) -> bool {
        self.dialog
            .as_ref()
            .is_some_and(|dialog| dialog.typed.is_some())
    }

    fn dialog_changed(&self) {
        self.sync_console_text_input();
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn dialog_layout(&self) -> &DialogBoxLayout {
        if self.dialog_takes_text() {
            &self.panel_skin.input
        } else {
            &self.panel_skin.message
        }
    }

    fn dialog_max_scroll(&self) -> i32 {
        match (&self.dialog, &self.status_bar_font) {
            (Some(dialog), Some(font)) => dialog.shown.max_scroll(self.dialog_layout(), font),
            _ => 0,
        }
    }

    fn dialog_control_at(&self, point: [f32; 2]) -> Option<Control> {
        self.dialog.as_ref()?.shown.control_at(
            self.dialog_layout(),
            self.dialog_max_scroll(),
            point,
        )
    }

    /// The button of the open box at canvas point `point`; whether it is the one that agrees.
    pub(crate) fn dialog_button_at(&self, point: [f32; 2]) -> Option<bool> {
        match self.dialog_control_at(point)? {
            Control::Ok => Some(true),
            Control::Cancel => Some(false),
            _ => None,
        }
    }

    /// Whether the message of the open box can be pushed along by a finger at canvas point
    /// `point`.
    pub(crate) fn dialog_slides_at(&self, point: [f32; 2]) -> bool {
        self.dialog_max_scroll() > 0 && self.dialog_control_at(point).is_none()
    }

    /// The open box as drawn.
    pub(crate) fn dialog_frame(&self) -> Option<re_ui::UiPanelFrame> {
        let mut shown = self.dialog.as_ref()?.shown.clone();
        shown.hovered = self
            .cursor_on_canvas()
            .and_then(|point| self.dialog_control_at(point));
        if let DialogBoxText::Line { caret, .. } = &mut shown.text {
            *caret = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .is_ok_and(|now| now.as_millis() / 500 % 2 == 0);
        }
        Some(shown.frame(self.dialog_layout(), self.status_bar_font.as_ref()?))
    }

    /// The left button went down at canvas point `point` while a box is open.
    pub(crate) fn press_dialog(&mut self, point: [f32; 2]) {
        let control = self.dialog_control_at(point);
        let max_scroll = self.dialog_max_scroll();
        let page = self.dialog_layout().text_box[3] as i32;
        let slider = self
            .dialog
            .as_ref()
            .and_then(|dialog| dialog.shown.slider_rect(self.dialog_layout(), max_scroll));
        let Some(dialog) = &mut self.dialog else {
            return;
        };
        dialog.shown.pressed = control;
        match control {
            Some(Control::Slider) => {
                dialog.grip = slider.map_or(0.0, |slider| point[1] - slider[1]);
            }
            Some(Control::PageUp) => self.scroll_dialog(-page),
            Some(Control::PageDown) => self.scroll_dialog(page),
            Some(Control::Ok | Control::Cancel) => {
                self.consume_ui_foley_rng("buttondepress");
            }
            None => {}
        }
        self.dialog_changed();
    }

    /// The left button was let go at canvas point `point` while a box is open.
    pub(crate) fn release_dialog(&mut self, point: [f32; 2]) {
        let Some(pressed) = self
            .dialog
            .as_mut()
            .and_then(|dialog| dialog.shown.pressed.take())
        else {
            return;
        };
        if matches!(pressed, Control::Ok | Control::Cancel) {
            self.consume_ui_foley_rng("buttonrelease");
            if self.dialog_control_at(point) == Some(pressed) {
                self.answer_dialog(pressed == Control::Ok);
            }
        }
        self.dialog_changed();
    }

    /// Pulls the message along with the held slider.
    pub(crate) fn drag_dialog_slider(&mut self) {
        let Some(point) = self.cursor_on_canvas() else {
            return;
        };
        let max_scroll = self.dialog_max_scroll();
        let scroll = match &self.dialog {
            Some(dialog) if dialog.shown.pressed == Some(Control::Slider) => dialog
                .shown
                .scroll_at_slider(self.dialog_layout(), max_scroll, point[1] - dialog.grip),
            _ => return,
        };
        if let Some(dialog) = &mut self.dialog {
            dialog.shown.scroll = scroll;
        }
        self.dialog_changed();
    }

    pub(crate) fn scroll_dialog(&mut self, by: i32) {
        let max_scroll = self.dialog_max_scroll();
        if let Some(dialog) = &mut self.dialog {
            dialog.shown.scroll = (dialog.shown.scroll + by).clamp(0, max_scroll);
        }
        self.dialog_changed();
    }

    /// A key went down while a box is open: Enter confirms and Escape refuses, where the box
    /// has the button for it; the rest is typed.
    pub(crate) fn press_dialog_key(&mut self, code: Option<KeyCode>, text: Option<&str>) {
        let Some(dialog) = &mut self.dialog else {
            return;
        };
        match code {
            Some(KeyCode::Enter | KeyCode::NumpadEnter) if dialog.shown.has_ok => {
                self.answer_dialog(true);
            }
            Some(KeyCode::Escape) if dialog.shown.has_cancel => self.answer_dialog(false),
            Some(KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape) => {}
            Some(KeyCode::Backspace) => {
                if let DialogBoxText::Line { text, .. } = &mut dialog.shown.text {
                    text.pop();
                }
            }
            _ => dialog.type_text(text.unwrap_or_default()),
        }
        self.dialog_changed();
    }

    /// Closes the box and does what its answer asks for.
    pub(crate) fn answer_dialog(&mut self, confirmed: bool) {
        let Some(dialog) = self.dialog.take() else {
            return;
        };
        match dialog.purpose {
            DialogPurpose::Notice => {}
            DialogPurpose::NewGame if confirmed => self.start_new_game(),
            DialogPurpose::NewGame => self.open_frontend(WindowFrontendMenu::Main),
            DialogPurpose::OverwriteSave(slot) if confirmed => self.ask_save_name(slot),
            DialogPurpose::NameSave(slot) if confirmed => {
                self.save_under_name(slot, dialog.line());
            }
            DialogPurpose::DropGold if confirmed => {
                if let Ok(amount) = dialog.line().parse() {
                    self.drop_gold(amount);
                }
            }
            _ => {}
        }
        self.dialog_changed();
    }

    pub(crate) fn gold_button_under_cursor(&self) -> bool {
        let [x, y, width, height] = GOLD_BUTTON;
        self.inventory_open
            && self.cursor_on_pane_canvas().is_some_and(|point| {
                point[0] >= x && point[0] < x + width && point[1] >= y && point[1] < y + height
            })
    }

    /// The held button that throws money away, as drawn over the inventory pane.
    pub(crate) fn gold_button_frame(&self) -> Option<re_ui::UiPanelFrame> {
        // The art lies on the canvas, where the pane is not while it is bigger.
        let shown = self.gold_button_pressed && self.pane_zoom() == 1.0;
        (shown && self.gold_button_under_cursor()).then(|| re_ui::UiPanelFrame {
            art: vec![(GOLD_BUTTON_PRESSED.into(), GOLD_BUTTON)],
            ..re_ui::UiPanelFrame::default()
        })
    }

    /// Asks how much money the current player is to throw away, if they have any.
    pub(crate) fn ask_gold_to_drop(&mut self) {
        let gold = self
            .script_runtime
            .as_ref()
            .map_or(0, GameRuntime::current_player_gold);
        if gold == 0 {
            return;
        }
        let typed = TypedLine {
            digits_only: true,
            limit: 0x1ff,
        };
        self.show_input_box("UI_INV_DROPCASH", "", typed, DialogPurpose::DropGold);
    }

    /// Has the current player throw away `amount` of their money in a bag, if they have that
    /// much.
    fn drop_gold(&mut self, amount: i32) {
        let Some(runtime) = self.script_runtime.as_mut() else {
            return;
        };
        match runtime.drop_current_player_gold(amount) {
            Ok(Some(effects)) => self.apply_window_script_effects("drop_gold", effects),
            Ok(None) => {}
            Err(error) => self.console.runtime.print_error(format!("{error:#}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(digits_only: bool, limit: usize) -> WindowShell {
        let mut shell = WindowShell::default();
        let line = TypedLine { digits_only, limit };
        shell.show_input_box("UI_TITLE", "", line, DialogPurpose::DropGold);
        shell
    }

    #[test]
    fn a_line_takes_only_what_fits_it() {
        let mut shell = typed(true, 4);
        for text in ["1", "x", "2", "\u{8}", "345"] {
            shell.press_dialog_key(None, Some(text));
        }
        assert_eq!(shell.dialog.as_ref().unwrap().line(), "1234");
        shell.press_dialog_key(Some(KeyCode::Backspace), Some("\u{8}"));
        assert_eq!(shell.dialog.as_ref().unwrap().line(), "123");
        shell.press_dialog_key(Some(KeyCode::Escape), None);
        assert!(shell.dialog.is_none());
    }

    #[test]
    fn typed_letters_become_the_games_own() {
        let mut shell = typed(false, 99);
        shell.press_dialog_key(None, Some("Аяё z"));
        let line = re_core::decode_game_text(&[0xC0, 0xFF, 0xB8, b' ', b'z']);
        assert_eq!(shell.dialog.as_ref().unwrap().line(), line);
    }

    #[test]
    fn a_notice_is_only_confirmed() {
        let mut shell = WindowShell::default();
        shell.show_message_box("UI_WARNING", "text".into(), DialogPurpose::Notice);
        shell.press_dialog_key(Some(KeyCode::Escape), None);
        assert!(shell.dialog.is_some());
        shell.press_dialog_key(Some(KeyCode::Enter), None);
        assert!(shell.dialog.is_none());
    }
}
