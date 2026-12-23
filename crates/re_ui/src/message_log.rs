//! The status bar's message box: script prints and other game messages, newest at the bottom.
//!
//! Positions are in box units counted up from the box's bottom edge. Each message is word
//! wrapped to the box width when it is added; the box keeps a limited number of messages and,
//! after each new one, scrolls so the newest sits a quarter of a line above the bottom edge.

use std::collections::VecDeque;

use crate::RolloverBitmapFont;

/// Messages the status bar keeps when its layout does not say.
pub const MESSAGE_LOG_DEFAULT_LIMIT: usize = 100;

/// One drawn line of the message box.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MessageLogLine {
    pub text: String,
    pub color: [f32; 4],
    /// Left edge of the text, from the box's left edge.
    pub x: f32,
    /// Baseline of the text, up from the box's bottom edge.
    pub baseline: f32,
}

#[derive(Debug, Clone, PartialEq)]
struct MessageLogEntry {
    lines: Vec<String>,
    color: [f32; 4],
}

/// The messages of a word-wrapping text box laid out top down.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageLog {
    entries: VecDeque<MessageLogEntry>,
    limit: usize,
    /// How far the messages are pushed up so the newest stays in the box.
    scroll: i32,
}

impl Default for MessageLog {
    fn default() -> Self {
        Self::new(MESSAGE_LOG_DEFAULT_LIMIT)
    }
}

/// Characters a line may break after.
fn is_break_space(code: u8) -> bool {
    matches!(code, b' ' | b'\r' | b'\t' | b'\n')
}

fn text_codes(text: &str) -> Vec<u8> {
    text.chars()
        .map(|ch| u32::from(ch).try_into().unwrap_or(b'?'))
        .collect()
}

fn codes_text(codes: &[u8]) -> String {
    codes.iter().map(|&code| char::from(code)).collect()
}

fn advance(font: &RolloverBitmapFont, code: u8) -> i32 {
    font.glyphs[code as usize].advance
}

/// Splits one line of `text` into lines no wider than `width`, breaking after the last whole
/// word that fits and dropping the spaces the break lands on. A word too long for a line is
/// cut where it overflows.
fn wrap_line(codes: &[u8], width: i32, font: &RolloverBitmapFont, out: &mut Vec<String>) {
    let at = |index: usize| codes.get(index).copied().unwrap_or(0);
    let mut start = 0usize;
    let mut cursor = start;
    // The last character of a word seen on this line, or the line start when none.
    let mut word_end = start as isize;
    let mut used = 0;
    while at(cursor) != 0 {
        used += advance(font, at(cursor));
        if width < used {
            if word_end == start as isize {
                word_end = cursor as isize - 1;
            }
            let len = (word_end - start as isize).max(0) as usize + 1;
            let len = len.min(0x7fe).min(codes.len() - start);
            out.push(codes_text(&codes[start..start + len]));
            let mut next = (word_end + 1).max(0) as usize;
            while at(next) != 0 && is_break_space(at(next)) {
                next += 1;
            }
            // A line always takes at least one character, so a glyph wider than the box
            // cannot hold the wrap in place.
            let next = next.max(start + 1);
            start = next;
            cursor = next;
            word_end = next as isize;
            used = 0;
        } else {
            if !is_break_space(at(cursor)) && at(cursor + 1) != 0 && is_break_space(at(cursor + 1))
            {
                word_end = cursor as isize;
            }
            cursor += 1;
        }
    }
    out.push(codes_text(&codes[start.min(codes.len())..]));
}

/// How wide `text` is on a single line.
pub fn message_log_text_width(text: &str, font: &RolloverBitmapFont) -> i32 {
    text_codes(text)
        .iter()
        .map(|&code| advance(font, code))
        .sum()
}

/// The lines `text` takes in a box `width` wide: its own lines (empty ones dropped), each
/// word wrapped.
pub fn message_log_wrap(text: &str, width: i32, font: &RolloverBitmapFont) -> Vec<String> {
    let codes = text_codes(text);
    let mut lines = Vec::new();
    for line in codes
        .split(|&code| code == b'\n')
        .filter(|line| !line.is_empty())
    {
        wrap_line(line, width, font, &mut lines);
    }
    lines
}

impl MessageLog {
    /// A box keeping at most `limit` messages.
    pub fn new(limit: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            limit: limit.max(1),
            scroll: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.scroll = 0;
    }

    /// Adds a message at the bottom of a box `box_size` big, dropping the oldest when full, and
    /// scrolls to it.
    pub fn push(
        &mut self,
        text: &str,
        color: [f32; 4],
        font: &RolloverBitmapFont,
        box_size: [i32; 2],
    ) {
        if self.entries.len() >= self.limit {
            self.entries.pop_front();
        }
        let lines = message_log_wrap(text, box_size[0], font);
        self.entries.push_back(MessageLogEntry { lines, color });
        self.scroll = self.max_scroll(font, box_size[1]);
    }

    /// How far the messages can be pushed up in a box `box_height` tall: until the newest sits
    /// a quarter of a line above the bottom edge.
    pub fn max_scroll(&self, font: &RolloverBitmapFont, box_height: i32) -> i32 {
        let line_height = font.nominal_height as i32;
        let total = self
            .entries
            .iter()
            .map(|entry| entry.lines.len() as i32 * line_height)
            .sum::<i32>();
        (total + line_height / 4 - box_height).max(0)
    }

    /// How far the messages are pushed up.
    pub fn scroll(&self) -> i32 {
        self.scroll
    }

    /// Pushes the messages up by `scroll` of the `max_scroll` they can be.
    pub fn scroll_to(&mut self, scroll: i32, max_scroll: i32) {
        self.scroll = scroll.clamp(0, max_scroll.max(0));
    }

    /// The lines that show in a box `box_height` tall, oldest first. A message is drawn when
    /// any of it is inside the box; its lines past the box edges are for the drawing to cut.
    pub fn visible_lines(&self, font: &RolloverBitmapFont, box_height: i32) -> Vec<MessageLogLine> {
        let line_height = font.nominal_height as i32;
        let mut top = box_height;
        let mut lines = Vec::new();
        for entry in &self.entries {
            let height = entry.lines.len() as i32 * line_height;
            let bottom = top - height;
            top = bottom;
            let drawn_bottom = bottom + self.scroll;
            if drawn_bottom >= box_height || drawn_bottom + height < 0 {
                continue;
            }
            let count = entry.lines.len();
            for (index, text) in entry.lines.iter().enumerate() {
                let from_bottom = (count - 1 - index) as i32;
                lines.push(MessageLogLine {
                    text: text.clone(),
                    color: entry.color,
                    x: 0.0,
                    baseline: (drawn_bottom + from_bottom * line_height) as f32,
                });
            }
        }
        lines
    }
}

impl MessageLog {
    /// The last `count` lines with their colours, the newest last.
    pub fn last_lines(&self, count: usize) -> Vec<(&str, [f32; 4])> {
        let lines = |entry: &'_ MessageLogEntry| entry.lines.len();
        let mut skipped = self.entries.iter().map(lines).sum::<usize>();
        skipped = skipped.saturating_sub(count);
        let mut last = self
            .entries
            .iter()
            .flat_map(|entry| entry.lines.iter().map(|line| (line.as_str(), entry.color)))
            .collect::<Vec<_>>();
        last.drain(..skipped);
        last
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RolloverBitmapGlyph;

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
    fn words_wrap_after_the_last_one_that_fits() {
        // 60 wide: ten characters a line.
        assert_eq!(
            message_log_wrap("The door is locked tight", 60, &font()),
            vec!["The door", "is locked", "tight"]
        );
        assert_eq!(message_log_wrap("Locked", 60, &font()), vec!["Locked"]);
        assert_eq!(
            message_log_wrap("one\n\ntwo", 60, &font()),
            vec!["one", "two"]
        );
    }

    #[test]
    fn a_word_longer_than_the_box_is_cut() {
        assert_eq!(
            message_log_wrap("abcdefghijklm", 60, &font()),
            vec!["abcdefghij", "klm"]
        );
    }

    #[test]
    fn the_newest_message_stays_a_quarter_line_above_the_bottom() {
        let font = font();
        let mut log = MessageLog::new(100);
        log.push("first", [1.0; 4], &font, [60, 41]);
        // One line fits from the top: its bottom is at 29, no scroll.
        assert_eq!(
            log.visible_lines(&font, 41),
            vec![MessageLogLine {
                text: "first".into(),
                color: [1.0; 4],
                x: 0.0,
                baseline: 29.0,
            }]
        );
        log.push("second", [1.0; 4], &font, [60, 41]);
        log.push("third", [1.0; 4], &font, [60, 41]);
        log.push("fourth", [1.0; 4], &font, [60, 41]);
        // 48 high in a 41 box: pushed up 10, so the newest sits at 3 and the oldest pokes out
        // of the top, still drawn.
        let lines = log.visible_lines(&font, 41);
        let texts = lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>();
        assert_eq!(texts, vec!["first", "second", "third", "fourth"]);
        let baselines = lines.iter().map(|line| line.baseline).collect::<Vec<_>>();
        assert_eq!(baselines, vec![39.0, 27.0, 15.0, 3.0]);
        log.push("fifth", [1.0; 4], &font, [60, 41]);
        let texts = log
            .visible_lines(&font, 41)
            .into_iter()
            .map(|line| line.text)
            .collect::<Vec<_>>();
        assert_eq!(texts, vec!["second", "third", "fourth", "fifth"]);
    }

    #[test]
    fn old_messages_can_be_looked_up_until_a_new_one_comes() {
        let font = font();
        let mut log = MessageLog::new(100);
        for text in ["a", "b", "c", "d", "e"] {
            log.push(text, [1.0; 4], &font, [60, 41]);
        }
        let max_scroll = log.max_scroll(&font, 41);
        assert_eq!((max_scroll, log.scroll()), (22, 22));
        log.scroll_to(-5, max_scroll);
        assert_eq!(log.visible_lines(&font, 41)[0].baseline, 29.0);
        log.push("f", [1.0; 4], &font, [60, 41]);
        assert_eq!(log.scroll(), log.max_scroll(&font, 41));
    }

    #[test]
    fn a_full_box_drops_its_oldest_message() {
        let font = font();
        let mut log = MessageLog::new(2);
        log.push("a", [1.0; 4], &font, [60, 41]);
        log.push("b", [1.0; 4], &font, [60, 41]);
        log.push("c", [1.0; 4], &font, [60, 41]);
        assert_eq!(log.len(), 2);
        let texts = log
            .visible_lines(&font, 41)
            .into_iter()
            .map(|line| line.text)
            .collect::<Vec<_>>();
        assert_eq!(texts, vec!["b", "c"]);
    }

    #[test]
    fn a_wrapped_message_reads_top_down() {
        let font = font();
        let mut log = MessageLog::new(100);
        log.push("The door is locked", [1.0; 4], &font, [60, 41]);
        let lines = log.visible_lines(&font, 41);
        assert_eq!(lines[0].text, "The door");
        assert_eq!(lines[1].text, "is locked");
        assert!(lines[0].baseline > lines[1].baseline);
    }
}
