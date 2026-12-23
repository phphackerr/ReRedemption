//! The conversation's subtitle box and answer box.

use super::*;

/// How long the text of a line spoken outside a conversation stays after its last word.
const SPOKEN_TEXT_LINGERS: Duration = Duration::from_millis(1250);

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

    /// Has someone speak a line outside a conversation. Its text shows when the player wants to
    /// read what is said or it cannot be heard.
    pub(crate) fn speak_line(&mut self, speaker_guid: i32, voice_id: &str, percent: u32) {
        let key = voice_id.to_ascii_lowercase();
        let audio_name = self
            .voice_catalog
            .get(&key)
            .map_or(voice_id, String::as_str);
        let spoken = self.audio.as_mut().is_some_and(|audio| {
            audio
                .play_spoken_voice(&self.provider, audio_name, percent as f32 * 0.01)
                .inspect_err(|error| {
                    eprintln!("audio_voice failed voice={voice_id} sound={audio_name}: {error:#}");
                })
                .is_ok()
        });
        self.quiet_spoken_mouth();
        self.spoken_lipsync = self
            .voice_catalog
            .get(&key)
            .filter(|_| spoken && speaker_guid > 0)
            .and_then(|audio_name| re_audio::load_voice_lipsync(&self.provider, audio_name))
            .filter(|timeline| timeline.len() >= 2)
            .map(|shape_timeline| WindowConversationLipsyncState {
                speaker_guid,
                shape_timeline,
            });
        if self.conversation_ui_open || (spoken && !self.options.checked("opgpsubtitling")) {
            return;
        }
        let Some(text) = self
            .voice_subtitle_catalog
            .get(&key)
            .filter(|text| !text.trim().is_empty())
        else {
            return;
        };
        let words = text.split_whitespace().count() as u64;
        let width = self.conversation_layout().subtitle_box[2] as i32;
        self.conversation_subtitles.clear();
        if let Some(font) = self.rollover_large_font.as_ref() {
            self.conversation_subtitles.push(text, font, width);
        }
        self.spoken_text_until = Some(
            re_core::clock::now() + Duration::from_millis(words * 350 + 500) + SPOKEN_TEXT_LINGERS,
        );
    }

    /// Moves the mouth of whoever speaks outside a conversation, and takes the text of the line
    /// away a little after it ends.
    pub(crate) fn update_spoken_line(&mut self, now: Instant) {
        let position = self
            .audio
            .as_ref()
            .and_then(AudioRuntime::spoken_voice_position);
        if position.is_some() && self.spoken_text_until.is_some() {
            self.spoken_text_until = Some(now + SPOKEN_TEXT_LINGERS);
        }
        if self.spoken_text_until.is_some_and(|until| now >= until) {
            self.spoken_text_until = None;
            self.conversation_subtitles.clear();
        }
        let Some(state) = &self.spoken_lipsync else {
            return;
        };
        let speaker_guid = state.speaker_guid;
        let sample = position
            .and_then(|position| conversation_lipsync_sample(position, &state.shape_timeline));
        if sample.is_none() {
            self.spoken_lipsync = None;
        }
        self.shape_mouth(speaker_guid, sample);
    }

    fn quiet_spoken_mouth(&mut self) {
        if let Some(state) = self.spoken_lipsync.take() {
            self.shape_mouth(state.speaker_guid, None);
        }
    }

    pub(crate) fn quiet_conversation_mouth(&mut self) {
        if let Some(state) = self.conversation_lipsync.take() {
            self.shape_mouth(state.speaker_guid, None);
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

    /// The answers laid out for fingers; `None` when they stand in the game's own box.
    pub(crate) fn conversation_answer_cards(&self) -> Option<Vec<re_ui::ConversationAnswerCard>> {
        if self.hands.led_by != LedBy::Fingers || self.conversation_choices.is_none() {
            return None;
        }
        let layout = self.touch_layout()?;
        Some(re_ui::conversation_answer_cards(
            &self.conversation_choice_texts(),
            self.rollover_large_font.as_ref()?,
            [layout.width, layout.height],
            layout.unit,
        ))
    }

    /// The answer at window pixel `point`.
    pub(crate) fn conversation_choice_at(&self, point: [f32; 2]) -> Option<usize> {
        if let Some(cards) = self.conversation_answer_cards() {
            return cards
                .iter()
                .position(|card| point_in_rect(point, card.rect));
        }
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
        if !self.conversation_ui_open && self.spoken_text_until.is_none() {
            return None;
        }
        let Some(font) = self.rollover_large_font.as_ref() else {
            return Some(re_ui::ConversationOverlayFrame {
                choices_shown: self.conversation_choices.is_some(),
                ..re_ui::ConversationOverlayFrame::default()
            });
        };
        let layout = self.conversation_layout();
        if let Some(cards) = self.conversation_answer_cards() {
            let (_, height) = self.surface_size()?;
            let top = cards.first().map_or(height as f32, |card| card.rect[1]);
            let rise = re_ui::subtitle_rise_over(layout, height as f32, top);
            let [_, foot, _, tall] = layout.subtitle_box;
            let room = tall.min(480.0 - foot - rise);
            return Some(re_ui::ConversationOverlayFrame {
                subtitle_lines: self.conversation_subtitles.visible_lines(
                    font,
                    room as i32,
                    layout.subtitle_spacing,
                ),
                subtitle_rise: rise,
                ..re_ui::ConversationOverlayFrame::default()
            });
        }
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
            subtitle_rise: 0.0,
        })
    }
}
