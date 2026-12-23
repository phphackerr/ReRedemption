//! The window books and letters are read in: scrolling its text and pressing its OK button.

use super::*;

/// A paragraph's colour, alpha in the top byte, then red, green and blue.
fn paragraph_color(color: u32) -> [f32; 4] {
    let [alpha, red, green, blue] = color.to_be_bytes();
    [red, green, blue, alpha].map(|channel| f32::from(channel) / 255.0)
}

impl WindowShell {
    fn read_text_layout(&self) -> &re_ui::ReadTextLayout {
        match self.read_text_skin.as_ref() {
            Some(skin) => &skin.layout,
            None => re_ui::ReadTextLayout::fallback(),
        }
    }

    /// The open book or letter laid out in the window; none without the window's font.
    fn read_text_page(&self) -> Option<re_ui::ReadTextPage> {
        let text = self.read_text.as_ref()?;
        let paragraphs = text
            .paragraphs
            .iter()
            .map(|paragraph| (paragraph.lines.join("\n"), paragraph_color(paragraph.color)))
            .collect::<Vec<_>>();
        Some(re_ui::ReadTextPage::new(
            &text.title,
            &paragraphs,
            self.read_text_layout(),
            self.status_bar_font.as_ref()?,
        ))
    }

    /// What the reading window shows this frame.
    pub(crate) fn read_text_overlay_frame(&self) -> Option<re_ui::ReadTextOverlayFrame> {
        self.read_text.as_ref()?;
        let layout = self.read_text_layout();
        let page = self.read_text_page().unwrap_or_default();
        let lines = self
            .status_bar_font
            .as_ref()
            .map(|font| page.visible_lines(self.read_text_scroll, layout.text_box[3], font))
            .unwrap_or_default();
        Some(re_ui::ReadTextOverlayFrame {
            slider: layout.slider_rect(&page, self.read_text_scroll),
            lines,
            title_lines: page.title_lines,
            ok_pressed: self.read_text_pressed == Some(re_ui::ReadTextControl::Ok)
                && self.read_text_control_under_cursor() == Some(re_ui::ReadTextControl::Ok),
        })
    }

    pub(crate) fn cursor_on_canvas(&self) -> Option<[f32; 2]> {
        let cursor = self.desktop_input.pointer.last_cursor?;
        let (width, height) = self.surface_size()?;
        Some(re_ui::ui_canvas_point(
            width as f32,
            height as f32,
            [cursor.x as f32, cursor.y as f32],
        ))
    }

    fn read_text_control_at(&self, point: [f32; 2]) -> Option<re_ui::ReadTextControl> {
        self.read_text_layout().control_at(
            &self.read_text_page().unwrap_or_default(),
            self.read_text_scroll,
            point,
        )
    }

    pub(crate) fn read_text_ok_at(&self, point: [f32; 2]) -> bool {
        self.read_text_control_at(point) == Some(re_ui::ReadTextControl::Ok)
    }

    /// Whether a finger at canvas point `point` pushes the text along.
    pub(crate) fn read_text_slides_at(&self, point: [f32; 2]) -> bool {
        self.read_text_control_at(point).is_none()
    }

    fn read_text_control_under_cursor(&self) -> Option<re_ui::ReadTextControl> {
        self.read_text_control_at(self.cursor_on_canvas()?)
    }

    /// Pushes the text up by `by` more, as far as it goes.
    pub(crate) fn scroll_read_text(&mut self, by: i32) {
        let max_scroll = self.read_text_page().map_or(0, |page| page.max_scroll);
        self.read_text_scroll = (self.read_text_scroll + by).clamp(0, max_scroll);
    }

    /// Presses what lies at canvas point `point` of the open book or letter: the scroll bar
    /// turns a page at once, the OK button acts when it is let go.
    pub(crate) fn press_read_text(&mut self, point: [f32; 2]) {
        let control = self.read_text_control_at(point);
        let page_height = self.read_text_layout().text_box[3] as i32;
        match control {
            Some(re_ui::ReadTextControl::Ok) => {
                let _ = self.consume_ui_foley_rng("buttondepress");
            }
            Some(re_ui::ReadTextControl::Slider) => {
                let page = self.read_text_page().unwrap_or_default();
                let slider = self
                    .read_text_layout()
                    .slider_rect(&page, self.read_text_scroll);
                self.read_text_slider_grip = point[1] - slider[1];
            }
            Some(re_ui::ReadTextControl::PageUp) => self.scroll_read_text(-page_height),
            Some(re_ui::ReadTextControl::PageDown) => self.scroll_read_text(page_height),
            None => {}
        }
        self.read_text_pressed = control;
    }

    /// The left button went down while a book or letter is open. Returns `true` when one is:
    /// nothing under it can be clicked.
    pub(crate) fn press_read_text_at_cursor(&mut self) -> bool {
        if self.read_text.is_none() {
            return false;
        }
        if let Some(point) = self.cursor_on_canvas() {
            self.press_read_text(point);
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        true
    }

    /// The left button was let go while a book or letter is open. Returns `true` when one is.
    pub(crate) fn release_read_text(&mut self) -> bool {
        if self.read_text.is_none() {
            return false;
        }
        let ok = Some(re_ui::ReadTextControl::Ok);
        if self.read_text_pressed.take() == ok && self.read_text_control_under_cursor() == ok {
            let _ = self.consume_ui_foley_rng("buttonrelease");
            self.close_read_text();
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        true
    }

    /// The text follows the slider while the cursor holds it.
    pub(crate) fn drag_read_text_slider(&mut self) {
        if self.read_text_pressed != Some(re_ui::ReadTextControl::Slider) {
            return;
        }
        let (Some(point), Some(page)) = (self.cursor_on_canvas(), self.read_text_page()) else {
            return;
        };
        self.read_text_scroll = self
            .read_text_layout()
            .scroll_at_slider(&page, point[1] - self.read_text_slider_grip);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraph_colours_keep_their_alpha_in_the_top_byte() {
        assert_eq!(paragraph_color(0xFFFF_0000), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(paragraph_color(0x0000_00FF), [0.0, 0.0, 1.0, 0.0]);
    }

    #[test]
    fn pressing_the_scroll_bar_turns_a_page() {
        let mut shell = WindowShell {
            status_bar_font: Some(re_ui::RolloverBitmapFont {
                nominal_height: 12,
                bitmap_width: 1,
                bitmap_height: 1,
                glyphs: [re_ui::RolloverBitmapGlyph {
                    advance: 6,
                    ..re_ui::RolloverBitmapGlyph::default()
                }; 256],
                bitmap: vec![0],
            }),
            read_text: Some(re_formats::ChronicleText {
                paragraphs: vec![
                    re_formats::ChronicleParagraph {
                        lines: vec!["A line of the book.".to_owned()],
                        ..re_formats::ChronicleParagraph::default()
                    };
                    60
                ],
                ..re_formats::ChronicleText::default()
            }),
            ..WindowShell::default()
        };
        let [_, top_slider_y, ..] = shell.read_text_overlay_frame().expect("open book").slider;
        shell.press_read_text([478.0, 200.0]);
        assert_eq!(shell.read_text_scroll, 266);
        let [_, slider_y, ..] = shell.read_text_overlay_frame().expect("open book").slider;
        assert!(slider_y < top_slider_y);
        shell.press_read_text([478.0, 448.0]);
        assert_eq!(shell.read_text_scroll, 0);
    }
}
