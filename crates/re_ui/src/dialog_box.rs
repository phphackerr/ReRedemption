//! The small box that asks or tells the player something, and the one that takes a line of
//! text, with an OK and a Cancel button each.

use crate::read_text::{lay_out_text_box, line_width, scroll_at_slider_foot, scroll_slider_rect};
use crate::*;

/// Pictures and texts laid over the rest of the UI, the texts over the pictures.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UiPanelFrame {
    /// Each picture's material and canvas rectangle.
    pub art: Vec<(String, [f32; 4])>,
    /// Each text box's canvas rectangle and its lines.
    pub texts: Vec<([f32; 4], Vec<MessageLogLine>)>,
}

/// A button of a dialog box: its place and its pictures.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DialogBoxButton {
    pub rect: [f32; 4],
    pub ready: String,
    pub hovered: String,
    pub pressed: String,
    pub greyed: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogBoxControl {
    Ok,
    Cancel,
    Slider,
    PageUp,
    PageDown,
}

/// Where a dialog box's art and controls sit, read from its layout file.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogBoxLayout {
    pub pane: Vec<UiLayoutQuad>,
    pub title_box: [f32; 4],
    /// The box of the message, or of the line being typed.
    pub text_box: [f32; 4],
    /// The message's scroll bar, its slider's size and picture.
    pub scroll: Option<([f32; 4], [f32; 2], String)>,
    pub ok: DialogBoxButton,
    pub cancel: DialogBoxButton,
}

fn dialog_button(name: &str, rect: [f32; 4]) -> DialogBoxButton {
    DialogBoxButton {
        rect,
        ready: name.to_owned(),
        hovered: format!("{name}Over"),
        pressed: format!("{name}Dep"),
        greyed: format!("{name}Grey"),
    }
}

impl DialogBoxLayout {
    /// The box a message is shown in, as it is without its layout file.
    pub fn message() -> Self {
        Self {
            pane: vec![UiLayoutQuad {
                material: "messageBox".into(),
                rect: [192.0, 176.0, 256.0, 128.0],
            }],
            title_box: [200.0, 286.0, 239.0, 12.0],
            text_box: [201.0, 200.0, 229.0, 84.0],
            scroll: Some((
                [431.0, 200.0, 8.0, 84.0],
                [8.0, 8.0],
                "StatusBarSlider".into(),
            )),
            ok: dialog_button("dbOkButton", [199.0, 184.0, 23.0, 13.0]),
            cancel: dialog_button("dbCancelButton", [385.0, 182.0, 58.0, 16.0]),
        }
    }

    /// The box a line is typed in, as it is without its layout file.
    pub fn input() -> Self {
        Self {
            pane: vec![UiLayoutQuad {
                material: "inputBox".into(),
                rect: [192.0, 208.0, 256.0, 64.0],
            }],
            title_box: [201.0, 253.0, 239.0, 12.0],
            text_box: [201.0, 232.0, 238.0, 20.0],
            scroll: None,
            ok: dialog_button("dbOkButton", [199.0, 216.0, 23.0, 13.0]),
            cancel: dialog_button("dbCancelButton", [385.0, 214.0, 58.0, 16.0]),
        }
    }

    /// Reads the box from its layout file, whose controls' names start with `prefix`; whatever
    /// the file lacks stays as it is.
    pub fn read(mut self, file: &UiLayout, prefix: &str) -> Self {
        if !file.quads.is_empty() {
            self.pane = file.quads.clone();
        }
        let rect = |name: &str| file.element_rect(&format!("{prefix}{name}"));
        self.title_box = rect("Title").unwrap_or(self.title_box);
        self.text_box = rect("TextBox").or(rect("Edit")).unwrap_or(self.text_box);
        if let Some((bar, size, material)) = &mut self.scroll {
            *bar = rect("ScrollBar").unwrap_or(*bar);
            if let Some(slider) = file.element(&format!("{prefix}ScrollSlider")) {
                *size = [slider.rect[2], slider.rect[3]];
                if let Some(bitmap) = slider.attributes.get("bitmap") {
                    *material = bitmap.clone();
                }
            }
        }
        for (button, name) in [(&mut self.ok, "Ok"), (&mut self.cancel, "Cancel")] {
            let Some(index) = file.button_index(&format!("{prefix}{name}Button")) else {
                continue;
            };
            let read = &file.buttons[index];
            button.rect = read.rect;
            for (picture, read) in [
                (&mut button.ready, &read.bitmap),
                (&mut button.hovered, &read.rollover),
                (&mut button.pressed, &read.depressed),
                (&mut button.greyed, &read.greyed),
            ] {
                if let Some(read) = read {
                    *picture = read.clone();
                }
            }
        }
        self
    }

    /// Every picture the box can show.
    pub fn materials(&self) -> impl Iterator<Item = &String> {
        self.pane
            .iter()
            .map(|quad| &quad.material)
            .chain(self.scroll.iter().map(|(_, _, material)| material))
            .chain([&self.ok, &self.cancel].into_iter().flat_map(|button| {
                [
                    &button.ready,
                    &button.hovered,
                    &button.pressed,
                    &button.greyed,
                ]
            }))
    }

    /// The same box `offset` away.
    fn moved(&self, offset: [f32; 2]) -> impl Fn([f32; 4]) -> [f32; 4] {
        move |[x, y, w, h]| [x + offset[0], y + offset[1], w, h]
    }
}

/// What a dialog box holds.
#[derive(Debug, Clone, PartialEq)]
pub enum DialogBoxText {
    Message(String),
    /// A line being typed; `caret` while the mark after it shows.
    Line {
        text: String,
        caret: bool,
    },
}

/// An open dialog box.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogBox {
    pub title: String,
    pub text: DialogBoxText,
    pub scroll: i32,
    pub has_ok: bool,
    pub has_cancel: bool,
    pub hovered: Option<DialogBoxControl>,
    pub pressed: Option<DialogBoxControl>,
    /// How far the box lies from its usual place.
    pub offset: [f32; 2],
}

const DIALOG_TEXT_COLOR: [f32; 4] = CONVERSATION_CHOICE_COLOR;

impl DialogBox {
    /// The lines of the text and how far they push up before their end shows.
    fn lines(
        &self,
        layout: &DialogBoxLayout,
        font: &RolloverBitmapFont,
    ) -> (Vec<MessageLogLine>, i32) {
        match &self.text {
            DialogBoxText::Message(text) => lay_out_text_box(
                &[(text.clone(), DIALOG_TEXT_COLOR)],
                layout.text_box,
                0,
                font,
            ),
            DialogBoxText::Line { text, caret } => {
                // The end of a line too long for the box stays in view, with room for the mark.
                let room = layout.text_box[2] as i32 - line_width("|", font);
                let line = MessageLogLine {
                    text: format!("{text}{}", if *caret { "|" } else { "" }),
                    color: DIALOG_TEXT_COLOR,
                    x: (room - line_width(text, font)).min(0) as f32,
                    baseline: layout.text_box[3] - font.nominal_height as f32,
                };
                (vec![line], 0)
            }
        }
    }

    pub fn max_scroll(&self, layout: &DialogBoxLayout, font: &RolloverBitmapFont) -> i32 {
        self.lines(layout, font).1
    }

    /// The scroll slider on the canvas.
    pub fn slider_rect(&self, layout: &DialogBoxLayout, max_scroll: i32) -> Option<[f32; 4]> {
        let (bar, size, _) = layout.scroll.as_ref()?;
        let rect = scroll_slider_rect(*bar, *size, max_scroll, self.scroll);
        Some(layout.moved(self.offset)(rect))
    }

    /// The scroll that goes with the slider's foot at canvas height `slider_y`.
    pub fn scroll_at_slider(
        &self,
        layout: &DialogBoxLayout,
        max_scroll: i32,
        slider_y: f32,
    ) -> i32 {
        layout.scroll.as_ref().map_or(0, |(bar, size, _)| {
            scroll_at_slider_foot(*bar, *size, max_scroll, slider_y - self.offset[1])
        })
    }

    /// The control at canvas point `point`; buttons the box lacks are greyed and dead.
    pub fn control_at(
        &self,
        layout: &DialogBoxLayout,
        max_scroll: i32,
        point: [f32; 2],
    ) -> Option<DialogBoxControl> {
        let moved = layout.moved(self.offset);
        let over = |rect: [f32; 4]| {
            let [x, y, w, h] = rect;
            point[0] >= x && point[0] < x + w && point[1] >= y && point[1] < y + h
        };
        if self.has_ok && over(moved(layout.ok.rect)) {
            return Some(DialogBoxControl::Ok);
        }
        if self.has_cancel && over(moved(layout.cancel.rect)) {
            return Some(DialogBoxControl::Cancel);
        }
        let slider = self.slider_rect(layout, max_scroll)?;
        if over(slider) {
            Some(DialogBoxControl::Slider)
        } else if over(moved(layout.scroll.as_ref()?.0)) {
            Some(if point[1] > slider[1] {
                DialogBoxControl::PageUp
            } else {
                DialogBoxControl::PageDown
            })
        } else {
            None
        }
    }

    /// The box as drawn.
    pub fn frame(&self, layout: &DialogBoxLayout, font: &RolloverBitmapFont) -> UiPanelFrame {
        let moved = layout.moved(self.offset);
        let (mut lines, max_scroll) = self.lines(layout, font);
        for line in &mut lines {
            line.baseline += self.scroll.clamp(0, max_scroll) as f32;
        }
        let mut art: Vec<_> = layout
            .pane
            .iter()
            .map(|quad| (quad.material.clone(), moved(quad.rect)))
            .collect();
        if let (Some((_, _, material)), Some(rect)) =
            (&layout.scroll, self.slider_rect(layout, max_scroll))
        {
            art.push((material.clone(), rect));
        }
        for (button, control, there) in [
            (&layout.ok, DialogBoxControl::Ok, self.has_ok),
            (&layout.cancel, DialogBoxControl::Cancel, self.has_cancel),
        ] {
            let picture = if !there {
                &button.greyed
            } else if self.hovered != Some(control) {
                &button.ready
            } else if self.pressed == Some(control) {
                &button.pressed
            } else {
                &button.hovered
            };
            art.push((picture.clone(), moved(button.rect)));
        }
        // A title too long for its box runs out of it.
        let title = MessageLogLine {
            text: self.title.clone(),
            color: DIALOG_TEXT_COLOR,
            x: 0.0,
            baseline: layout.title_box[3] - font.nominal_height as f32,
        };
        UiPanelFrame {
            art,
            texts: vec![
                (moved(layout.title_box), vec![title]),
                (moved(layout.text_box), lines),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font() -> RolloverBitmapFont {
        RolloverBitmapFont {
            nominal_height: 10,
            bitmap_width: 1,
            bitmap_height: 1,
            glyphs: [RolloverBitmapGlyph {
                advance: 6,
                ..RolloverBitmapGlyph::default()
            }; 256],
            bitmap: vec![0],
        }
    }

    fn dialog(text: DialogBoxText) -> DialogBox {
        DialogBox {
            title: "Title".into(),
            text,
            scroll: 0,
            has_ok: true,
            has_cancel: false,
            hovered: None,
            pressed: None,
            offset: [0.0; 2],
        }
    }

    #[test]
    fn a_missing_button_is_grey_and_dead() {
        let layout = DialogBoxLayout::message();
        let mut dialog = dialog(DialogBoxText::Message("Sure?".into()));
        let ok = [layout.ok.rect[0] + 1.0, layout.ok.rect[1] + 1.0];
        let cancel = [layout.cancel.rect[0] + 1.0, layout.cancel.rect[1] + 1.0];
        assert_eq!(
            dialog.control_at(&layout, 0, ok),
            Some(DialogBoxControl::Ok)
        );
        assert_eq!(dialog.control_at(&layout, 0, cancel), None);
        dialog.hovered = Some(DialogBoxControl::Ok);
        let frame = dialog.frame(&layout, &font());
        let names: Vec<_> = frame.art.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            [
                "messageBox",
                "StatusBarSlider",
                "dbOkButtonOver",
                "dbCancelButtonGrey"
            ]
        );
        assert_eq!(frame.texts[1].1[0].text, "Sure?");
    }

    #[test]
    fn the_end_of_a_long_line_stays_in_view() {
        let layout = DialogBoxLayout::input();
        let line = |text: &str| {
            let text = text.to_owned();
            let dialog = dialog(DialogBoxText::Line { text, caret: true });
            dialog.frame(&layout, &font()).texts[1].1[0].clone()
        };
        assert_eq!((line("ab").x, line("ab").text.as_str()), (0.0, "ab|"));
        // 50 letters of 6 and the mark in a box 238 wide.
        assert_eq!(line(&"a".repeat(50)).x, 238.0 - 306.0);
    }
}
