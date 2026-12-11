//! The conversation's subtitle box and answer box.

use super::*;

impl WindowShell {
    /// Where the conversation's boxes sit.
    pub(crate) fn conversation_layout(&self) -> &re_ui::ConversationLayout {
        match self.conversation_skin.as_ref() {
            Some(skin) => &skin.layout,
            None => re_ui::ConversationLayout::fallback(),
        }
    }

    /// Adds the line `voice_key` to the subtitle box, under its speaker's name.
    pub(crate) fn add_conversation_subtitle(&mut self, speaker_name: &str, voice_key: &str) {
        let Some(text) = self
            .voice_subtitle_catalog
            .get(voice_key)
            .filter(|text| !text.trim().is_empty())
        else {
            return;
        };
        let line = format!("<{speaker_name}> {text}");
        let width = self.conversation_layout().subtitle_box[2] as i32;
        if let Some(font) = self.rollover_large_font.as_ref() {
            self.conversation_subtitles.push(&line, font, width);
        }
    }

    /// The text of each answer on offer.
    pub(crate) fn conversation_choice_texts(&self) -> Vec<String> {
        self.conversation_choices
            .as_ref()
            .map(|state| {
                state
                    .voice_keys
                    .iter()
                    .map(|voice_key| {
                        self.voice_subtitle_catalog
                            .get(&voice_key.to_ascii_lowercase())
                            .cloned()
                            .filter(|subtitle| !subtitle.trim().is_empty())
                            .unwrap_or_else(|| voice_key.clone())
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The answers as the answer box lays them out; none without its font.
    pub(crate) fn conversation_choice_rows(&self) -> Vec<re_ui::ConversationChoiceRow> {
        match (
            &self.conversation_choices,
            self.rollover_large_font.as_ref(),
        ) {
            (Some(_), Some(font)) => re_ui::conversation_choice_rows(
                &self.conversation_choice_texts(),
                font,
                self.conversation_layout(),
            ),
            _ => Vec::new(),
        }
    }

    /// The answer at window pixel `point`.
    pub(crate) fn conversation_choice_at(&self, point: [f32; 2]) -> Option<usize> {
        let (width, height) = self.surface_size()?;
        re_ui::conversation_choice_at(
            width,
            height,
            &self.conversation_choice_rows(),
            self.conversation_layout(),
            point,
        )
    }

    /// What the conversation's boxes show this frame.
    pub(crate) fn conversation_overlay_frame(&self) -> Option<re_ui::ConversationOverlayFrame> {
        if !self.conversation_ui_open {
            return None;
        }
        let Some(font) = self.rollover_large_font.as_ref() else {
            return Some(re_ui::ConversationOverlayFrame {
                choices_shown: self.conversation_choices.is_some(),
                ..re_ui::ConversationOverlayFrame::default()
            });
        };
        let layout = self.conversation_layout();
        let subtitle_lines = self.conversation_subtitles.visible_lines(
            font,
            layout.subtitle_box[3] as i32,
            layout.subtitle_spacing,
        );
        let rows = self.conversation_choice_rows();
        let hovered = self
            .desktop_input
            .pointer
            .last_cursor
            .and_then(|cursor| self.conversation_choice_at([cursor.x as f32, cursor.y as f32]));
        Some(re_ui::ConversationOverlayFrame {
            subtitle_lines,
            choices_shown: self.conversation_choices.is_some(),
            choice_lines: re_ui::conversation_choice_lines(&rows, font, layout, hovered),
        })
    }
}
