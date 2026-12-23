//! The conversation's boxes: the subtitle box, where every spoken line is added under the
//! ones before, and the answer box laid over its foot while the player picks a reply.
//!
//! Both are word-wrapping text boxes on the 640x480 UI canvas, positions counted up from the
//! box's bottom edge like the status bar's message box.

use crate::*;

/// Colour of the first line added to the subtitle box; the lines after it alternate with
/// [`SUBTITLE_SECOND_COLOR`].
pub const SUBTITLE_FIRST_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
pub const SUBTITLE_SECOND_COLOR: [f32; 4] = [175.0 / 255.0, 175.0 / 255.0, 175.0 / 255.0, 1.0];
/// Colour of an answer, and of the answer under the cursor.
pub const CONVERSATION_CHOICE_COLOR: [f32; 4] = [240.0 / 255.0, 240.0 / 255.0, 240.0 / 255.0, 1.0];
pub const CONVERSATION_CHOICE_HOVER_COLOR: [f32; 4] = [1.0, 1.0, 0.0, 1.0];

/// Lines the subtitle box keeps; older ones have long scrolled out of it.
const SUBTITLE_LIMIT: usize = 100;

/// What the conversation shows this frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConversationOverlayFrame {
    /// Lines showing in the subtitle box, in its own units.
    pub subtitle_lines: Vec<MessageLogLine>,
    /// Whether the answer box is up.
    pub choices_shown: bool,
    /// Lines showing in the answer box, in its own units.
    pub choice_lines: Vec<MessageLogLine>,
    /// How far above its usual place the subtitle box is, clear of answers laid out for fingers.
    pub subtitle_rise: f32,
}

/// Where the conversation's boxes sit on the canvas, read from their layout files.
#[derive(Debug, Clone, PartialEq)]
pub struct ConversationLayout {
    pub subtitle_box: [f32; 4],
    /// Gap between two subtitle lines.
    pub subtitle_spacing: i32,
    /// Art of the answer box in drawing order.
    pub choice_pane: Vec<UiLayoutQuad>,
    pub choice_box: [f32; 4],
    /// Gap between two answers.
    pub choice_spacing: i32,
}

impl Default for ConversationLayout {
    fn default() -> Self {
        Self {
            subtitle_box: [65.0, 33.0, 510.0, 126.0],
            subtitle_spacing: 3,
            choice_pane: vec![
                UiLayoutQuad {
                    material: "conversation01.tga".to_owned(),
                    rect: [64.0, 32.0, 256.0, 64.0],
                },
                UiLayoutQuad {
                    material: "conversation02.tga".to_owned(),
                    rect: [320.0, 32.0, 256.0, 64.0],
                },
            ],
            choice_box: [66.0, 34.0, 508.0, 60.0],
            choice_spacing: 0,
        }
    }
}

/// A text box's item gap as its layout gives it: a plain decimal number, so a hexadecimal
/// one reads as its leading zero.
pub(crate) fn item_spacing(element: &UiLayoutElement) -> Option<i32> {
    let value = element.attributes.get("itemspacing")?.trim();
    let digits_end = value
        .char_indices()
        .find(|&(index, ch)| !(ch.is_ascii_digit() || (index == 0 && matches!(ch, '-' | '+'))))
        .map_or(value.len(), |(index, _)| index);
    value[..digits_end].parse().ok()
}

impl ConversationLayout {
    /// The layout used before the layout files are read, or when they cannot be.
    pub fn fallback() -> &'static Self {
        static FALLBACK: std::sync::LazyLock<ConversationLayout> =
            std::sync::LazyLock::new(ConversationLayout::default);
        &FALLBACK
    }

    /// Reads the subtitle box from `ui\subtitle.nui` and the answer box from
    /// `ui\conversationPane.nui`; whatever a file lacks keeps its usual place.
    pub fn from_layouts(subtitle: Option<&UiLayout>, answers: Option<&UiLayout>) -> Self {
        let mut layout = Self::default();
        if let Some(element) = subtitle.and_then(|layout| layout.element("subtitleTextBox")) {
            layout.subtitle_box = element.rect;
            layout.subtitle_spacing = item_spacing(element).unwrap_or(0);
        }
        if let Some(answers) = answers {
            if !answers.quads.is_empty() {
                layout.choice_pane = answers.quads.clone();
            }
            if let Some(element) = answers.element("convResponse") {
                layout.choice_box = element.rect;
                layout.choice_spacing = item_spacing(element).unwrap_or(0);
            }
        }
        layout
    }

    /// Top edge of the answer box's art on the canvas; the subtitle lines under it are hidden
    /// while it is up.
    pub fn choice_pane_top(&self) -> f32 {
        self.choice_pane
            .iter()
            .map(|quad| quad.rect[1] + quad.rect[3])
            .fold(self.choice_box[1] + self.choice_box[3], f32::max)
    }

    fn box_size(rect: [f32; 4]) -> [i32; 2] {
        [rect[2] as i32, rect[3] as i32]
    }
}

#[derive(Debug, Clone, PartialEq)]
struct SubtitleEntry {
    lines: Vec<String>,
    color: [f32; 4],
}

/// The subtitle box: each spoken line goes in under the ones before, the newest a quarter of
/// a text line above the box's bottom edge; a line that no longer fits whole is not drawn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConversationSubtitles {
    entries: Vec<SubtitleEntry>,
    second_color_next: bool,
}

impl ConversationSubtitles {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Empties the box; the next line takes the first colour again.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.second_color_next = false;
    }

    /// Adds `text`, wrapped to a box `width` wide, in the colour after the last line's.
    pub fn push(&mut self, text: &str, font: &RolloverBitmapFont, width: i32) {
        if self.entries.len() >= SUBTITLE_LIMIT {
            self.entries.remove(0);
        }
        let color = if self.second_color_next {
            SUBTITLE_SECOND_COLOR
        } else {
            SUBTITLE_FIRST_COLOR
        };
        self.second_color_next = !self.second_color_next;
        self.entries.push(SubtitleEntry {
            lines: message_log_wrap(text, width, font),
            color,
        });
    }

    /// The lines that show in a box `box_height` tall whose lines are `spacing` apart.
    pub fn visible_lines(
        &self,
        font: &RolloverBitmapFont,
        box_height: i32,
        spacing: i32,
    ) -> Vec<MessageLogLine> {
        let line_height = font.nominal_height as i32;
        let mut bottom = line_height / 4;
        let mut lines = Vec::new();
        for entry in self.entries.iter().rev() {
            let height = entry.lines.len() as i32 * line_height;
            let top = bottom + height;
            if top < box_height && top >= 0 {
                let count = entry.lines.len();
                for (index, text) in entry.lines.iter().enumerate() {
                    let from_bottom = (count - 1 - index) as i32;
                    lines.push(MessageLogLine {
                        text: text.clone(),
                        color: entry.color,
                        x: 0.0,
                        baseline: (bottom + from_bottom * line_height) as f32,
                    });
                }
            }
            bottom = top + spacing;
        }
        lines
    }
}

/// One answer as the answer box lays it out.
#[derive(Debug, Clone, PartialEq)]
pub struct ConversationChoiceRow {
    pub lines: Vec<String>,
    /// Bottom edge, up from the box's bottom edge, after the box's scroll.
    pub bottom: i32,
    pub height: i32,
}

/// Lays `choices` out down the answer box `layout` gives, first at the top: wrapped to the
/// box, `spacing` apart, and pushed up when the last would end below the box's foot so it
/// sits a quarter of a text line above it.
pub fn conversation_choice_rows(
    choices: &[String],
    font: &RolloverBitmapFont,
    layout: &ConversationLayout,
) -> Vec<ConversationChoiceRow> {
    let [width, box_height] = ConversationLayout::box_size(layout.choice_box);
    let line_height = font.nominal_height as i32;
    let mut rows = Vec::with_capacity(choices.len());
    let mut top = box_height;
    for choice in choices {
        let lines = message_log_wrap(choice, width, font);
        let height = lines.len() as i32 * line_height;
        let bottom = top - height;
        rows.push(ConversationChoiceRow {
            lines,
            bottom,
            height,
        });
        top = bottom - layout.choice_spacing;
    }
    let margin = line_height / 4;
    let scroll = rows.last().map_or(0, |last| (margin - last.bottom).max(0));
    for row in &mut rows {
        row.bottom += scroll;
    }
    rows
}

/// The answer under `point` (window pixels), if any.
pub fn conversation_choice_at(
    width: u32,
    height: u32,
    rows: &[ConversationChoiceRow],
    layout: &ConversationLayout,
    point: [f32; 2],
) -> Option<usize> {
    let [x, y] = ui_canvas_point(width as f32, height as f32, point);
    let [box_x, box_y, box_w, box_h] = layout.choice_box;
    if x < box_x || x >= box_x + box_w || y < box_y || y >= box_y + box_h {
        return None;
    }
    let y = y - box_y;
    let box_height = box_h as i32;
    rows.iter().position(|row| {
        let bottom = row.bottom as f32;
        let top = (row.bottom + row.height) as f32;
        row.bottom < box_height && row.bottom + row.height >= 0 && bottom < y && y < top
    })
}

/// The answer box's lines, the one under the cursor picked out.
pub fn conversation_choice_lines(
    rows: &[ConversationChoiceRow],
    font: &RolloverBitmapFont,
    layout: &ConversationLayout,
    hovered: Option<usize>,
) -> Vec<MessageLogLine> {
    let line_height = font.nominal_height as i32;
    let box_height = layout.choice_box[3] as i32;
    let mut lines = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        if row.bottom >= box_height || row.bottom + row.height < 0 {
            continue;
        }
        let color = if hovered == Some(index) {
            CONVERSATION_CHOICE_HOVER_COLOR
        } else {
            CONVERSATION_CHOICE_COLOR
        };
        let count = row.lines.len();
        for (line_index, text) in row.lines.iter().enumerate() {
            let from_bottom = (count - 1 - line_index) as i32;
            lines.push(MessageLogLine {
                text: text.clone(),
                color,
                x: 0.0,
                baseline: (row.bottom + from_bottom * line_height) as f32,
            });
        }
    }
    lines
}

/// An answer laid out for a finger, in pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct ConversationAnswerCard {
    pub rect: [f32; 4],
    /// Each line of its text and the rectangle it is written in.
    pub lines: Vec<([f32; 4], String)>,
}

/// Lays `choices` out over the foot of a screen of `width` by `height` pixels as cards that a
/// finger does not miss, the first at the top. A `unit` is a sixth of a millimetre or so.
/// Letters get smaller when there is too much to say.
pub fn conversation_answer_cards(
    choices: &[String],
    font: &RolloverBitmapFont,
    [width, height]: [f32; 2],
    unit: f32,
) -> Vec<ConversationAnswerCard> {
    const WIDTH: f32 = 660.0;
    const LEAST_HEIGHT: f32 = 50.0;
    const GAP: f32 = 7.0;
    const FOOT: f32 = 10.0;
    const LETTERS: f32 = 20.0;
    const MARGINS: [f32; 2] = [18.0, 9.0];
    /// What part of the screen the answers may take.
    const ROOM: f32 = 0.72;
    let card_width = (WIDTH * unit).min(width * 0.94);
    let lay_out = |size: f32| {
        let unit = unit * size;
        let tall = LETTERS * unit;
        let inside = card_width - MARGINS[0] * unit * 2.0;
        let letters = tall / font.nominal_height.max(1) as f32;
        let mut top = 0.0;
        let mut cards = choices
            .iter()
            .map(|choice| {
                let lines = message_log_wrap(choice, (inside / letters) as i32, font);
                let written = lines.len() as f32 * tall;
                let card_height = (written + MARGINS[1] * unit * 2.0).max(LEAST_HEIGHT * unit);
                let x = (width - card_width) * 0.5;
                let first = top + (card_height - written) * 0.5;
                let lines = lines.into_iter().enumerate().map(|(index, line)| {
                    let y = first + index as f32 * tall;
                    ([x + MARGINS[0] * unit, y, inside, tall], line)
                });
                let card = ConversationAnswerCard {
                    rect: [x, top, card_width, card_height],
                    lines: lines.collect(),
                };
                top += card_height + GAP * unit;
                card
            })
            .collect::<Vec<_>>();
        let taken = top - GAP * unit;
        let down = height - FOOT * unit - taken;
        for card in &mut cards {
            card.rect[1] += down;
            for (rect, _) in &mut card.lines {
                rect[1] += down;
            }
        }
        (cards, taken)
    };
    let mut size = 1.0;
    loop {
        let (cards, taken) = lay_out(size);
        if taken <= height * ROOM || size < 0.4 {
            return cards;
        }
        size -= 0.1;
    }
}

/// How far the subtitle box goes up to stand over answers that begin `top` pixels down.
pub fn subtitle_rise_over(layout: &ConversationLayout, height: f32, top: f32) -> f32 {
    const GAP: f32 = 4.0;
    let [_, foot] = ui_canvas_point(0.0, height, [0.0, top]);
    (foot + GAP - layout.subtitle_box[1]).max(0.0)
}

/// The answer box's art; `pane` holds an image for every art piece of the layout.
#[derive(Debug, Clone, PartialEq)]
pub struct ConversationSkinAssets {
    pub layout: ConversationLayout,
    pub pane: Vec<RolloverTextureAsset>,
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

    #[test]
    fn answers_for_fingers_are_big_and_stay_on_the_screen() {
        let font = font();
        let screen = [2400.0, 1080.0];
        let unit = 2.75;
        let short = ["Yes.".to_owned(), "No, not at all.".to_owned()];
        let cards = conversation_answer_cards(&short, &font, screen, unit);
        // As tall as a finger is wide, one under the other over the foot of the screen.
        assert!(cards.iter().all(|card| card.rect[3] >= 48.0 * unit));
        assert!(cards[0].rect[1] + cards[0].rect[3] < cards[1].rect[1]);
        let foot = cards[1].rect[1] + cards[1].rect[3];
        assert!(foot < screen[1] && foot > screen[1] * 0.95);
        let long = vec!["Many words about nothing. ".repeat(9); 5];
        for screen in [[2400.0, 1080.0], [1280.0, 960.0]] {
            let cards = conversation_answer_cards(&long, &font, screen, unit);
            assert_eq!(cards.len(), 5);
            assert!(cards[0].rect[1] >= screen[1] * 0.2);
            for card in &cards {
                let [x, y, width, height] = card.rect;
                assert!(x >= 0.0 && x + width <= screen[0]);
                for (line, text) in &card.lines {
                    assert!(line[1] >= y && line[1] + line[3] <= y + height + 0.01);
                    let letters = line[3] / font.nominal_height as f32;
                    assert!(text.trim_end().len() as f32 * 6.0 * letters <= line[2] + 0.01);
                }
            }
        }
    }

    #[test]
    fn subtitles_stack_up_from_the_foot_of_the_box_in_alternating_colours() {
        let font = font();
        let mut subtitles = ConversationSubtitles::default();
        subtitles.push("<Anezka> Christof!", &font, 120);
        subtitles.push("<Christof> Nay. Tis nothing at all.", &font, 120);
        let lines = subtitles.visible_lines(&font, 126, 3);
        // The newest, two lines, sits a quarter line (3) up; the older one above it, 3 apart.
        assert_eq!(
            lines
                .iter()
                .map(|line| (line.text.as_str(), line.baseline as i32, line.color))
                .collect::<Vec<_>>(),
            vec![
                ("<Christof> Nay. Tis", 15, SUBTITLE_SECOND_COLOR),
                ("nothing at all.", 3, SUBTITLE_SECOND_COLOR),
                ("<Anezka> Christof!", 30, SUBTITLE_FIRST_COLOR),
            ]
        );
    }

    #[test]
    fn a_subtitle_that_no_longer_fits_whole_is_not_drawn() {
        let font = font();
        let mut subtitles = ConversationSubtitles::default();
        for _ in 0..12 {
            subtitles.push("line", &font, 120);
        }
        // 3, 18, 33, ... : the ninth would end at 135, past the 126 high box.
        assert_eq!(subtitles.visible_lines(&font, 126, 3).len(), 8);
        subtitles.clear();
        subtitles.push("again", &font, 120);
        assert_eq!(
            subtitles.visible_lines(&font, 126, 3)[0].color,
            SUBTITLE_FIRST_COLOR
        );
    }

    #[test]
    fn answers_run_down_from_the_top_and_are_picked_by_their_rows() {
        let font = font();
        let layout = ConversationLayout::default();
        let choices = vec!["First answer".to_owned(), "Second answer".to_owned()];
        let rows = conversation_choice_rows(&choices, &font, &layout);
        assert_eq!(
            rows.iter()
                .map(|row| (row.bottom, row.height))
                .collect::<Vec<_>>(),
            vec![(48, 12), (36, 12)]
        );
        // The box is 60 high at y 34 on a 640x480 window: the first row spans 82..94 up.
        let first = [100.0, 480.0 - 88.0];
        let second = [100.0, 480.0 - 76.0];
        assert_eq!(
            conversation_choice_at(640, 480, &rows, &layout, first),
            Some(0)
        );
        assert_eq!(
            conversation_choice_at(640, 480, &rows, &layout, second),
            Some(1)
        );
        assert_eq!(
            conversation_choice_at(640, 480, &rows, &layout, [100.0, 480.0 - 40.0]),
            None
        );
        let lines = conversation_choice_lines(&rows, &font, &layout, Some(1));
        assert_eq!(lines[0].color, CONVERSATION_CHOICE_COLOR);
        assert_eq!(lines[1].color, CONVERSATION_CHOICE_HOVER_COLOR);
    }

    #[test]
    fn answers_too_many_for_the_box_push_up_to_show_the_last() {
        let font = font();
        let layout = ConversationLayout::default();
        let choices = (0..6)
            .map(|index| format!("Answer {index}"))
            .collect::<Vec<_>>();
        let rows = conversation_choice_rows(&choices, &font, &layout);
        assert_eq!(rows.last().map(|row| row.bottom), Some(3));
    }

    #[test]
    fn item_gaps_read_as_plain_decimal_numbers() {
        let layout = UiLayout::from_nui(&re_formats::parse_nui(
            b"name=conversationPane\npos=64,32\nquad mat=conversation01.tga pos=0,0 size=256,64\n\
              element textlistbox name=convResponse pos=2,2 size=508,60 itemspacing=0x04\n",
        ));
        let subtitle = UiLayout::from_nui(&re_formats::parse_nui(
            b"name=subtitleOverlay\npos=64,32\n\
              element textbox name=subtitleTextBox pos=1,1 size=510,126 itemspacing=3\n",
        ));
        let layout = ConversationLayout::from_layouts(Some(&subtitle), Some(&layout));
        assert_eq!(layout.choice_spacing, 0);
        assert_eq!(layout.subtitle_spacing, 3);
        assert_eq!(layout.choice_box, [66.0, 34.0, 508.0, 60.0]);
        assert_eq!(layout.subtitle_box, [65.0, 33.0, 510.0, 126.0]);
        assert_eq!(layout.choice_pane.len(), 1);
        assert_eq!(layout.choice_pane_top(), 96.0);
    }
}
