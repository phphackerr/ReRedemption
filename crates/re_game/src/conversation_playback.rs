use re_formats::{Conversation, ConversationCommandKind, find_conversation_event};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ConversationCursor {
    pub(crate) event_index: usize,
    pub(crate) command_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConversationReachedTiming {
    VoiceOrText { game_flags: i32, tail_delay_ms: i32 },
    FixedMs(i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConversationReached {
    pub cursor: ConversationCursor,
    pub kind: ConversationCommandKind,
    pub(crate) timing: ConversationReachedTiming,
    pub voice_key: String,
    pub(crate) speaker_or_event: String,
    pub(crate) waiting_for_choice: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConversationJump {
    pub cursor: ConversationCursor,
    pub(crate) target_event_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ConversationEnded {
    pub(crate) return_value: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ConversationAdvance {
    Reached(ConversationReached),
    Jump(ConversationJump),
    Ended(ConversationEnded),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConversationChoice {
    pub cursor: ConversationCursor,
    pub kind: ConversationCommandKind,
    pub voice_key: String,
    pub(crate) game_flags: i32,
    pub(crate) tail_delay_ms: i32,
    pub(crate) target_event_name: String,
    pub(crate) return_value: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConversationChoiceSelection {
    pub choice_index: usize,
    pub(crate) choice: ConversationChoice,
    pub(crate) target_event_index: Option<usize>,
    pub(crate) ended: bool,
    pub(crate) return_value: i32,
}

#[derive(Debug, Clone)]
pub(crate) struct ConversationPlayback {
    conversation: Conversation,
    active: bool,
    ended: bool,
    waiting_for_choice: bool,
    current_event_index: usize,
    // The cursor stays at -1 before the first command of an event and is
    // incremented at the start of the next playback tick.
    current_command_index: i32,
    return_value: i32,
    pending_return: bool,
    choices: Vec<ConversationChoice>,
}

impl ConversationPlayback {
    pub fn new(conversation: Conversation) -> Option<Self> {
        if conversation.events.is_empty() {
            return None;
        }
        Some(Self {
            conversation,
            active: true,
            ended: false,
            waiting_for_choice: false,
            current_event_index: 0,
            current_command_index: -1,
            return_value: 0,
            pending_return: false,
            choices: Vec::new(),
        })
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub(crate) fn is_ended(&self) -> bool {
        self.ended
    }

    pub(crate) fn is_waiting_for_choice(&self) -> bool {
        self.waiting_for_choice
    }

    pub(crate) fn return_value(&self) -> i32 {
        self.return_value
    }

    pub fn choices(&self) -> &[ConversationChoice] {
        &self.choices
    }

    pub(crate) fn current_event_index(&self) -> usize {
        self.current_event_index
    }

    #[cfg(test)]
    pub(crate) fn current_command_index(&self) -> Option<usize> {
        usize::try_from(self.current_command_index).ok()
    }

    pub(crate) fn actor_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for event in &self.conversation.events {
            for command in &event.commands {
                if command.kind != ConversationCommandKind::Line
                    || command.speaker_or_event.trim().is_empty()
                    || names
                        .iter()
                        .any(|name: &String| name.eq_ignore_ascii_case(&command.speaker_or_event))
                {
                    continue;
                }
                names.push(command.speaker_or_event.clone());
            }
        }
        names
    }

    pub fn advance(&mut self) -> Option<ConversationAdvance> {
        if !self.active || self.waiting_for_choice {
            return None;
        }
        if self.pending_return {
            self.pending_return = false;
            return Some(self.end());
        }
        let event = self.conversation.events.get(self.current_event_index)?;
        let next_command_index = self.current_command_index.saturating_add(1);
        let Ok(next_command_index_usize) = usize::try_from(next_command_index) else {
            return None;
        };
        if next_command_index_usize >= event.commands.len() {
            return Some(self.end());
        }
        self.current_command_index = next_command_index;
        let command = event.commands.get(next_command_index_usize)?.clone();
        let cursor = ConversationCursor {
            event_index: self.current_event_index,
            command_index: next_command_index_usize,
        };

        match command.kind {
            ConversationCommandKind::Line => {
                Some(ConversationAdvance::Reached(ConversationReached {
                    cursor,
                    kind: command.kind,
                    timing: ConversationReachedTiming::VoiceOrText {
                        game_flags: command.game_flags(),
                        tail_delay_ms: command.game_tail_delay_ms(),
                    },
                    voice_key: command.voice_key,
                    speaker_or_event: command.speaker_or_event,
                    waiting_for_choice: false,
                }))
            }
            ConversationCommandKind::AnswerGoto | ConversationCommandKind::AnswerReturn => {
                self.choices.push(ConversationChoice {
                    cursor,
                    kind: command.kind,
                    voice_key: command.voice_key.clone(),
                    game_flags: command.game_flags(),
                    tail_delay_ms: command.game_tail_delay_ms(),
                    target_event_name: command.speaker_or_event.clone(),
                    return_value: command.return_value,
                });
                let waiting_for_choice = next_command_index_usize + 1 >= event.commands.len();
                self.waiting_for_choice = waiting_for_choice;
                Some(ConversationAdvance::Reached(ConversationReached {
                    cursor,
                    kind: command.kind,
                    timing: ConversationReachedTiming::FixedMs(50),
                    voice_key: command.voice_key,
                    speaker_or_event: command.speaker_or_event,
                    waiting_for_choice,
                }))
            }
            ConversationCommandKind::Jump => {
                let target =
                    find_conversation_event(&self.conversation, &command.speaker_or_event)?;
                let target_event_index = self
                    .conversation
                    .events
                    .iter()
                    .position(|event| std::ptr::eq(event, target))?;
                self.current_event_index = target_event_index;
                self.current_command_index = -1;
                self.choices.clear();
                Some(ConversationAdvance::Jump(ConversationJump {
                    cursor,
                    target_event_index,
                }))
            }
            ConversationCommandKind::Delay => {
                Some(ConversationAdvance::Reached(ConversationReached {
                    cursor,
                    kind: command.kind,
                    timing: ConversationReachedTiming::FixedMs(command.delay_ms),
                    voice_key: String::new(),
                    speaker_or_event: String::new(),
                    waiting_for_choice: false,
                }))
            }
        }
    }

    pub(crate) fn choose(&mut self, choice_index: usize) -> Option<ConversationChoiceSelection> {
        if !self.active || !self.waiting_for_choice {
            return None;
        }
        let choice = self.choices.get(choice_index)?.clone();

        match choice.kind {
            ConversationCommandKind::AnswerGoto => {
                let target =
                    find_conversation_event(&self.conversation, &choice.target_event_name)?;
                let target_event_index = self
                    .conversation
                    .events
                    .iter()
                    .position(|event| std::ptr::eq(event, target))?;
                self.waiting_for_choice = false;
                self.choices.clear();
                self.current_event_index = target_event_index;
                self.current_command_index = -1;
                Some(ConversationChoiceSelection {
                    choice_index,
                    choice,
                    target_event_index: Some(target_event_index),
                    ended: false,
                    return_value: self.return_value,
                })
            }
            ConversationCommandKind::AnswerReturn => {
                self.waiting_for_choice = false;
                self.choices.clear();
                self.return_value = choice.return_value;
                self.pending_return = true;
                Some(ConversationChoiceSelection {
                    choice_index,
                    choice,
                    target_event_index: None,
                    ended: false,
                    return_value: self.return_value,
                })
            }
            _ => None,
        }
    }

    fn end(&mut self) -> ConversationAdvance {
        self.active = false;
        self.ended = true;
        self.waiting_for_choice = false;
        self.pending_return = false;
        self.choices.clear();
        ConversationAdvance::Ended(ConversationEnded {
            return_value: self.return_value,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use re_formats::parse_nco;

    fn conversation(text: &str) -> Conversation {
        let file = parse_nco("runtime.nco", text.as_bytes()).expect("parse conversation");
        file.conversations.into_iter().next().expect("conversation")
    }

    #[test]
    fn answers_reach_one_per_tick_then_wait_and_choose_from_pre_transition_cursor() {
        let conversation = conversation(
            "CONVERSATION: Test\n\
             EVENT: Start\n\
             LINE: Intro Npc 4 125\n\
             ANSWERGOTO: LeftVoice Left\n\
             ANSWERGOTO: RightVoice Right\n\
             EVENT: Left\n\
             DELAY: 250\n\
             EVENT: Right\n\
             ANSWERRETURN: Done 9\n",
        );
        let mut playback = ConversationPlayback::new(conversation).expect("playback");

        let ConversationAdvance::Reached(line) = playback.advance().expect("line") else {
            panic!("expected line");
        };
        assert_eq!(
            line.cursor,
            ConversationCursor {
                event_index: 0,
                command_index: 0
            }
        );
        assert_eq!(
            line.timing,
            ConversationReachedTiming::VoiceOrText {
                game_flags: 4,
                tail_delay_ms: 125,
            }
        );

        let ConversationAdvance::Reached(first_answer) = playback.advance().expect("answer") else {
            panic!("expected first answer");
        };
        assert_eq!(first_answer.cursor.command_index, 1);
        assert_eq!(first_answer.timing, ConversationReachedTiming::FixedMs(50));
        assert!(!first_answer.waiting_for_choice);
        assert_eq!(playback.choices().len(), 1);

        let ConversationAdvance::Reached(second_answer) = playback.advance().expect("answer")
        else {
            panic!("expected second answer");
        };
        assert_eq!(second_answer.cursor.command_index, 2);
        assert!(second_answer.waiting_for_choice);
        assert!(playback.is_waiting_for_choice());
        assert_eq!(playback.choices().len(), 2);
        assert!(playback.advance().is_none());

        let selected = playback.choose(1).expect("choose right");
        assert_eq!(selected.choice_index, 1);
        assert_eq!(
            selected.choice.cursor,
            ConversationCursor {
                event_index: 0,
                command_index: 2
            }
        );
        assert_eq!(selected.target_event_index, Some(2));
        assert!(!selected.ended);
        assert_eq!(playback.current_event_index(), 2);
        assert_eq!(playback.current_command_index(), None);

        let ConversationAdvance::Reached(answer_return) =
            playback.advance().expect("return answer")
        else {
            panic!("expected return answer");
        };
        assert_eq!(
            answer_return.cursor,
            ConversationCursor {
                event_index: 2,
                command_index: 0
            }
        );
        assert!(answer_return.waiting_for_choice);
        let selected = playback.choose(0).expect("choose return");
        assert!(!selected.ended);
        assert_eq!(selected.return_value, 9);
        assert!(playback.is_active());
        assert!(!playback.is_ended());
        assert_eq!(
            playback.advance(),
            Some(ConversationAdvance::Ended(ConversationEnded {
                return_value: 9
            }))
        );
        assert!(playback.is_ended());
    }

    #[test]
    fn actor_names_keep_unique_line_speakers_in_first_seen_order() {
        let conversation = conversation(
            "CONVERSATION: Test\n\
             EVENT: Start\n\
             LINE: Intro NpcOne\n\
             ANSWERGOTO: Choice Other\n\
             LINE: Again npcone\n\
             JUMP: Other\n\
             EVENT: Other\n\
             DELAY: 10\n\
             LINE: Finish NpcTwo\n",
        );
        let playback = ConversationPlayback::new(conversation).expect("playback");

        assert_eq!(
            playback.actor_names(),
            vec!["NpcOne".to_owned(), "NpcTwo".to_owned()]
        );
    }

    #[test]
    fn jump_resets_command_cursor_and_delay_uses_milliseconds() {
        let conversation = conversation(
            "CONVERSATION: Test\n\
             EVENT: Start\n\
             JUMP: Target\n\
             EVENT: Target\n\
             DELAY: 1250.9\n",
        );
        let mut playback = ConversationPlayback::new(conversation).expect("playback");

        let ConversationAdvance::Jump(jump) = playback.advance().expect("jump") else {
            panic!("expected jump");
        };
        assert_eq!(
            jump.cursor,
            ConversationCursor {
                event_index: 0,
                command_index: 0
            }
        );
        assert_eq!(jump.target_event_index, 1);
        assert_eq!(playback.current_command_index(), None);

        let ConversationAdvance::Reached(delay) = playback.advance().expect("delay") else {
            panic!("expected delay");
        };
        assert_eq!(
            delay.cursor,
            ConversationCursor {
                event_index: 1,
                command_index: 0
            }
        );
        assert_eq!(delay.timing, ConversationReachedTiming::FixedMs(1250));

        assert_eq!(
            playback.advance(),
            Some(ConversationAdvance::Ended(ConversationEnded {
                return_value: 0
            }))
        );
    }
}
