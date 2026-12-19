//! The window a book or letter is read in: its title, its text in a box that scrolls, and an OK
//! button that puts it away.
//!
//! Everything sits on the 640x480 UI canvas, positions counted up from the bottom.

use crate::*;

/// What the reading window shows this frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReadTextOverlayFrame {
    /// The title's lines, in the title box's own units.
    pub title_lines: Vec<MessageLogLine>,
    /// The text's lines as scrolled, in the text box's own units.
    pub lines: Vec<MessageLogLine>,
    /// The scroll bar's slider on the canvas.
    pub slider: [f32; 4],
    /// Whether the OK button is held down.
    pub ok_pressed: bool,
}

/// Where the reading window's art and controls sit, read from its layout file.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadTextLayout {
    /// Art pieces of the window in drawing order.
    pub pane: Vec<UiLayoutQuad>,
    pub title_box: [f32; 4],
    pub text_box: [f32; 4],
    /// Gap between two paragraphs.
    pub text_spacing: i32,
    pub ok_button: [f32; 4],
    pub ok_depressed: String,
    pub scroll_bar: [f32; 4],
    pub slider_size: [f32; 2],
    pub slider: String,
}

impl Default for ReadTextLayout {
    fn default() -> Self {
        let piece = |index: u32, rect: [f32; 4]| UiLayoutQuad {
            material: format!("ReadTextBox{index:02}"),
            rect,
        };
        Self {
            pane: vec![
                piece(1, [149.0, 218.0, 256.0, 256.0]),
                piece(2, [405.0, 218.0, 64.0, 256.0]),
                piece(3, [469.0, 218.0, 17.0, 256.0]),
                piece(4, [149.0, 154.0, 256.0, 64.0]),
                piece(5, [405.0, 154.0, 64.0, 64.0]),
                piece(6, [469.0, 154.0, 17.0, 64.0]),
            ],
            title_box: [196.0, 453.0, 252.0, 13.0],
            text_box: [161.0, 182.0, 312.0, 266.0],
            text_spacing: 8,
            ok_button: [456.0, 163.0, 26.0, 15.0],
            ok_depressed: "OKbuttonDep".to_owned(),
            scroll_bar: [475.0, 181.0, 8.0, 268.0],
            slider_size: [8.0, 8.0],
            slider: "StatusBarSlider.tga".to_owned(),
        }
    }
}

impl ReadTextLayout {
    /// The layout used before the layout file is read, or when it cannot be.
    pub fn fallback() -> &'static Self {
        static FALLBACK: std::sync::LazyLock<ReadTextLayout> =
            std::sync::LazyLock::new(ReadTextLayout::default);
        &FALLBACK
    }

    /// Reads the window from its layout file; whatever the file lacks keeps its usual place.
    pub fn from_layout(file: &UiLayout) -> Self {
        let mut layout = Self::default();
        if !file.quads.is_empty() {
            layout.pane = file.quads.clone();
        }
        if let Some(element) = file.element("mpReadTextTitle") {
            layout.title_box = element.rect;
        }
        if let Some(element) = file.element("readTextBox") {
            layout.text_box = element.rect;
            layout.text_spacing = item_spacing(element).unwrap_or(0);
        }
        if let Some(element) = file.element("readOkButton") {
            layout.ok_button = element.rect;
            if let Some(material) = element.attributes.get("depressed") {
                layout.ok_depressed = material.clone();
            }
        }
        if let Some(element) = file.element("readScrollBar") {
            layout.scroll_bar = element.rect;
        }
        if let Some(element) = file.element("readScrollSlider") {
            layout.slider_size = [element.rect[2], element.rect[3]];
            if let Some(material) = element.attributes.get("bitmap") {
                layout.slider = material.clone();
            }
        }
        layout
    }

    /// The slider with the text pushed up by `scroll`: at the top of the bar while the text's
    /// start shows, at its foot at the text's end or when all of it fits.
    pub fn slider_rect(&self, page: &ReadTextPage, scroll: i32) -> [f32; 4] {
        scroll_slider_rect(self.scroll_bar, self.slider_size, page.max_scroll, scroll)
    }

    /// The scroll that goes with the slider's foot at canvas height `slider_y`.
    pub fn scroll_at_slider(&self, page: &ReadTextPage, slider_y: f32) -> i32 {
        scroll_at_slider_foot(self.scroll_bar, self.slider_size, page.max_scroll, slider_y)
    }

    /// What the point `[x, y]` on the canvas is over, with the text pushed up by `scroll`.
    pub fn control_at(
        &self,
        page: &ReadTextPage,
        scroll: i32,
        point: [f32; 2],
    ) -> Option<ReadTextControl> {
        let over = |[x, y, width, height]: [f32; 4]| {
            point[0] >= x && point[0] < x + width && point[1] >= y && point[1] < y + height
        };
        let slider = self.slider_rect(page, scroll);
        if over(self.ok_button) {
            Some(ReadTextControl::Ok)
        } else if over(slider) {
            Some(ReadTextControl::Slider)
        } else if over(self.scroll_bar) {
            Some(if point[1] > slider[1] {
                ReadTextControl::PageUp
            } else {
                ReadTextControl::PageDown
            })
        } else {
            None
        }
    }
}

/// A part of the reading window the player can press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadTextControl {
    Ok,
    Slider,
    /// The scroll bar above the slider.
    PageUp,
    /// The scroll bar under the slider.
    PageDown,
}

/// A text laid out for the reading window, before any scrolling.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReadTextPage {
    pub title_lines: Vec<MessageLogLine>,
    lines: Vec<MessageLogLine>,
    /// How far the text can be pushed up: until its end is a quarter line above the box's foot.
    pub max_scroll: i32,
}

/// The slider of a vertical scroll bar whose content can be pushed up by `max_scroll` and is by
/// `scroll`.
pub(crate) fn scroll_slider_rect(
    [x, y, _, bar_height]: [f32; 4],
    [width, height]: [f32; 2],
    max_scroll: i32,
    scroll: i32,
) -> [f32; 4] {
    let rise = if max_scroll > 0 {
        let left = (max_scroll - scroll.clamp(0, max_scroll)) as f32;
        (left / max_scroll as f32 * (bar_height - height).max(0.0)).floor()
    } else {
        0.0
    };
    [x, y + rise, width, height]
}

/// The scroll that goes with a slider's foot at canvas height `slider_y`.
pub(crate) fn scroll_at_slider_foot(
    [_, y, _, bar_height]: [f32; 4],
    [_, height]: [f32; 2],
    max_scroll: i32,
    slider_y: f32,
) -> i32 {
    let travel = (bar_height - height).max(0.0);
    if travel <= 0.0 {
        return 0;
    }
    let rise = (slider_y - y).clamp(0.0, travel);
    ((1.0 - rise / travel) * max_scroll as f32) as i32
}

/// Lays `paragraphs` down a text box `rect` from its top, word wrapped and `spacing` apart.
/// Gives their lines and how far they push up before their end shows.
pub(crate) fn lay_out_text_box(
    paragraphs: &[(String, [f32; 4])],
    rect: [f32; 4],
    spacing: i32,
    font: &RolloverBitmapFont,
) -> (Vec<MessageLogLine>, i32) {
    let line_height = font.nominal_height as i32;
    let mut lines = Vec::new();
    let mut top = rect[3] as i32;
    let mut last_bottom = None;
    for (text, color) in paragraphs {
        for line in message_log_wrap(text, rect[2] as i32, font) {
            top -= line_height;
            lines.push(MessageLogLine {
                text: line,
                color: *color,
                x: 0.0,
                baseline: top as f32,
            });
        }
        last_bottom = Some(top);
        top -= spacing;
    }
    let max_scroll = last_bottom.map_or(0, |bottom| (line_height / 4 - bottom).max(0));
    (lines, max_scroll)
}

pub(crate) fn line_width(text: &str, font: &RolloverBitmapFont) -> i32 {
    text.chars()
        .map(|ch| font.glyphs[usize::from(u32::from(ch).try_into().unwrap_or(b'?'))].advance)
        .sum()
}

/// `text` in the middle of the text box `rect`.
pub(crate) fn centred_text_box(
    text: &str,
    color: [f32; 4],
    rect: [f32; 4],
    font: &RolloverBitmapFont,
) -> Vec<MessageLogLine> {
    let (mut lines, scroll) = lay_out_text_box(&[(text.to_owned(), color)], rect, 0, font);
    for line in &mut lines {
        line.baseline += scroll as f32;
        line.x = ((rect[2] as i32 - line_width(&line.text, font)) / 2) as f32;
    }
    lines
}

impl ReadTextPage {
    /// Lays out a book or letter: `title` centred in its box and `paragraphs`, each in its
    /// colour, in the text box.
    pub fn new(
        title: &str,
        paragraphs: &[(String, [f32; 4])],
        layout: &ReadTextLayout,
        font: &RolloverBitmapFont,
    ) -> Self {
        let title_lines =
            centred_text_box(title, CONVERSATION_CHOICE_COLOR, layout.title_box, font);
        let (lines, max_scroll) =
            lay_out_text_box(paragraphs, layout.text_box, layout.text_spacing, font);
        Self {
            title_lines,
            lines,
            max_scroll,
        }
    }

    /// The text's lines pushed up by `scroll` that show in a box `box_height` tall.
    pub fn visible_lines(
        &self,
        scroll: i32,
        box_height: f32,
        font: &RolloverBitmapFont,
    ) -> Vec<MessageLogLine> {
        let scroll = scroll.clamp(0, self.max_scroll) as f32;
        self.lines
            .iter()
            .map(|line| MessageLogLine {
                baseline: line.baseline + scroll,
                ..line.clone()
            })
            .filter(|line| {
                line.baseline < box_height && line.baseline + font.nominal_height as f32 >= 0.0
            })
            .collect()
    }
}

/// The reading window's art; `pane` holds an image for every art piece of the layout.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadTextSkinAssets {
    pub layout: ReadTextLayout,
    pub pane: Vec<RolloverTextureAsset>,
    pub slider: RolloverTextureAsset,
    pub ok_depressed: RolloverTextureAsset,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A font 12 high whose every glyph is 6 wide.
    fn font() -> RolloverBitmapFont {
        RolloverBitmapFont {
            nominal_height: 12,
            bitmap_width: 1,
            bitmap_height: 1,
            glyphs: [RolloverBitmapGlyph {
                advance: 6,
                ..RolloverBitmapGlyph::default()
            }; 256],
            bitmap: vec![0],
        }
    }

    fn paragraphs(count: usize) -> Vec<(String, [f32; 4])> {
        (0..count)
            .map(|index| (format!("Paragraph {index}"), [1.0; 4]))
            .collect()
    }

    #[test]
    fn a_short_letter_runs_down_from_the_top_under_a_centred_title() {
        let (font, layout) = (font(), ReadTextLayout::default());
        let page = ReadTextPage::new("A Letter", &paragraphs(2), &layout, &font);
        // Eight characters, 48 wide, in a 252 wide box.
        assert_eq!(page.title_lines[0].x, 102.0);
        assert_eq!(page.max_scroll, 0);
        let baselines = page
            .visible_lines(0, layout.text_box[3], &font)
            .iter()
            .map(|line| line.baseline as i32)
            .collect::<Vec<_>>();
        assert_eq!(baselines, vec![254, 234]);
        // All of it fits: the slider rests at the foot of its bar.
        assert_eq!(layout.slider_rect(&page, 0), [475.0, 181.0, 8.0, 8.0]);
    }

    #[test]
    fn a_long_text_scrolls_until_its_end_shows() {
        let (font, layout) = (font(), ReadTextLayout::default());
        let page = ReadTextPage::new("", &paragraphs(20), &layout, &font);
        // 20 lines of 12 with 19 gaps of 8 are 392 tall in a 266 box, plus the quarter line.
        assert_eq!(page.max_scroll, 129);
        let end = page.visible_lines(page.max_scroll, layout.text_box[3], &font);
        assert_eq!(
            end.last().map(|line| line.text.as_str()),
            Some("Paragraph 19")
        );
        assert_eq!(end.last().map(|line| line.baseline), Some(3.0));
        assert_ne!(
            end.first().map(|line| line.text.as_str()),
            Some("Paragraph 0")
        );
        // The slider goes from the top of the bar to its foot, and gives the scroll back.
        assert_eq!(layout.slider_rect(&page, 0)[1], 441.0);
        assert_eq!(layout.slider_rect(&page, page.max_scroll)[1], 181.0);
        assert_eq!(layout.scroll_at_slider(&page, 500.0), 0);
        assert_eq!(layout.scroll_at_slider(&page, 0.0), page.max_scroll);
    }

    #[test]
    fn the_window_knows_what_is_pressed() {
        let (font, layout) = (font(), ReadTextLayout::default());
        let page = ReadTextPage::new("", &paragraphs(20), &layout, &font);
        let at = |scroll, point| layout.control_at(&page, scroll, point);
        assert_eq!(at(0, [460.0, 170.0]), Some(ReadTextControl::Ok));
        assert_eq!(at(0, [478.0, 445.0]), Some(ReadTextControl::Slider));
        assert_eq!(at(0, [478.0, 300.0]), Some(ReadTextControl::PageDown));
        assert_eq!(
            at(page.max_scroll, [478.0, 300.0]),
            Some(ReadTextControl::PageUp)
        );
        assert_eq!(at(0, [300.0, 300.0]), None);
    }

    #[test]
    fn the_layout_file_places_the_window() {
        let file = UiLayout::from_nui(&re_formats::parse_nui(
            b"name=ReadTextBox\npos=0,0\nquad mat=ReadTextBox01 pos=149,218 size=256,256\n\
              element button name=readOKbutton depressed=OKbuttonDep pos=1,2 size=26,15\n\
              element scrollslider name=readScrollSlider pos=475,181 size=8,9 bitmap=Slider.tga\n\
              element textbox name=readTextBox pos=3,4 size=312,266 itemspacing=5\n",
        ));
        let layout = ReadTextLayout::from_layout(&file);
        assert_eq!(layout.pane.len(), 1);
        assert_eq!(layout.ok_button, [1.0, 2.0, 26.0, 15.0]);
        assert_eq!(layout.text_box, [3.0, 4.0, 312.0, 266.0]);
        assert_eq!(layout.text_spacing, 5);
        assert_eq!(layout.slider, "Slider.tga");
        assert_eq!(layout.slider_size, [8.0, 9.0]);
        assert_eq!(layout.scroll_bar, ReadTextLayout::fallback().scroll_bar);
    }
}
