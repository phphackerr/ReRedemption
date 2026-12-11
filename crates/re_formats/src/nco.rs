use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum NcoError {
    #[error("invalid NCO record at line {line}: {message}")]
    InvalidRecord { line: u32, message: &'static str },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ConversationCommandKind {
    Line = 0,
    AnswerGoto = 1,
    AnswerReturn = 2,
    Jump = 3,
    Delay = 4,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationCommand {
    pub kind: ConversationCommandKind,
    pub voice_key: String,
    pub speaker_or_event: String,
    pub return_value: i32,
    pub delay_ms: i32,
    pub optional_value_a: i32,
    pub optional_value_b: i32,
    pub has_optional_value_a: bool,
    pub has_optional_value_b: bool,
}

impl ConversationCommand {
    pub fn game_flags(&self) -> i32 {
        self.optional_value_a
    }

    pub fn game_tail_delay_ms(&self) -> i32 {
        self.optional_value_b
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationEvent {
    pub name: String,
    pub commands: Vec<ConversationCommand>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversation {
    pub name: String,
    pub value: i32,
    pub events: Vec<ConversationEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationFile {
    pub name: String,
    pub conversations: Vec<Conversation>,
}

pub fn parse_nco(name: impl Into<String>, bytes: &[u8]) -> Result<ConversationFile, NcoError> {
    let mut file = ConversationFile {
        name: without_extension(&name.into()),
        conversations: Vec::new(),
    };
    let text = re_core::decode_game_text(bytes);
    let mut current_conversation: Option<usize> = None;
    let mut current_event: Option<usize> = None;

    for (index, raw_line) in text.lines().enumerate() {
        let line_number = index as u32 + 1;
        if is_comment_or_blank(raw_line) {
            continue;
        }
        let tokens = tokenize_line(raw_line);
        if tokens.is_empty() {
            continue;
        }

        let keyword = tokens[0].to_ascii_uppercase();
        if keyword == "CONVERSATION:" {
            if tokens.len() < 2 || tokens.len() > 3 {
                return invalid(line_number, "bad CONVERSATION field count");
            }
            let value = if tokens.len() == 3 {
                parse_i32(tokens[2], line_number, "bad CONVERSATION value")?
            } else {
                0
            };
            file.conversations.push(Conversation {
                name: tokens[1].to_owned(),
                value,
                events: Vec::new(),
            });
            current_conversation = Some(file.conversations.len() - 1);
            current_event = None;
            continue;
        }

        if keyword == "EVENT:" {
            if tokens.len() != 2 {
                return invalid(line_number, "bad EVENT field count");
            }
            let Some(conversation_index) = current_conversation else {
                return invalid(line_number, "EVENT before CONVERSATION");
            };
            let conversation = &mut file.conversations[conversation_index];
            conversation.events.push(ConversationEvent {
                name: tokens[1].to_owned(),
                commands: Vec::new(),
            });
            current_event = Some(conversation.events.len() - 1);
            continue;
        }

        let Some(conversation_index) = current_conversation else {
            return invalid(line_number, "command before CONVERSATION");
        };
        let Some(event_index) = current_event else {
            return invalid(line_number, "command before EVENT");
        };
        let command = parse_command(&tokens, line_number)?;
        file.conversations[conversation_index].events[event_index]
            .commands
            .push(command);
    }

    Ok(file)
}

pub fn find_conversation<'a>(
    file: &'a ConversationFile,
    conversation_name: &str,
) -> Option<&'a Conversation> {
    let lowered = conversation_name.to_ascii_lowercase();
    file.conversations
        .iter()
        .rev()
        .find(|conversation| conversation.name.to_ascii_lowercase() == lowered)
}

pub fn find_conversation_event<'a>(
    conversation: &'a Conversation,
    event_name: &str,
) -> Option<&'a ConversationEvent> {
    let lowered = event_name.to_ascii_lowercase();
    conversation
        .events
        .iter()
        .rev()
        .find(|event| event.name.to_ascii_lowercase() == lowered)
}

fn parse_command(tokens: &[&str], line_number: u32) -> Result<ConversationCommand, NcoError> {
    let keyword = tokens[0].to_ascii_uppercase();
    let mut command = ConversationCommand {
        kind: ConversationCommandKind::Line,
        voice_key: String::new(),
        speaker_or_event: String::new(),
        return_value: 0,
        delay_ms: 0,
        optional_value_a: 0,
        optional_value_b: 0,
        has_optional_value_a: false,
        has_optional_value_b: false,
    };

    match keyword.as_str() {
        "LINE:" => {
            if tokens.len() < 3 {
                return invalid(line_number, "bad LINE field count");
            }
            command.kind = ConversationCommandKind::Line;
            command.voice_key = tokens[1].to_owned();
            command.speaker_or_event = tokens[2].to_owned();
            parse_optional_i32s(tokens, 3, line_number, &mut command)?;
        }
        "ANSWERGOTO:" => {
            if tokens.len() < 3 {
                return invalid(line_number, "bad ANSWERGOTO field count");
            }
            command.kind = ConversationCommandKind::AnswerGoto;
            command.voice_key = tokens[1].to_owned();
            command.speaker_or_event = tokens[2].to_owned();
            parse_optional_i32s(tokens, 3, line_number, &mut command)?;
        }
        "ANSWERRETURN:" => {
            if tokens.len() < 3 {
                return invalid(line_number, "bad ANSWERRETURN field count");
            }
            command.kind = ConversationCommandKind::AnswerReturn;
            command.voice_key = tokens[1].to_owned();
            command.return_value = parse_i32(tokens[2], line_number, "bad ANSWERRETURN value")?;
            parse_optional_i32s(tokens, 3, line_number, &mut command)?;
        }
        "JUMP:" => {
            if tokens.len() != 2 {
                return invalid(line_number, "bad JUMP field count");
            }
            command.kind = ConversationCommandKind::Jump;
            command.speaker_or_event = tokens[1].to_owned();
        }
        "DELAY:" => {
            if tokens.len() != 2 {
                return invalid(line_number, "bad DELAY field count");
            }
            command.kind = ConversationCommandKind::Delay;
            // The pause is written in seconds and held in whole milliseconds.
            command.delay_ms = parse_seconds_as_ms(tokens[1], line_number, "bad DELAY value")?;
        }
        _ => return invalid(line_number, "unknown command"),
    }

    Ok(command)
}

fn parse_optional_i32s(
    tokens: &[&str],
    start: usize,
    line_number: u32,
    command: &mut ConversationCommand,
) -> Result<(), NcoError> {
    if tokens.len() > start + 2 {
        return invalid(line_number, "too many optional values");
    }
    if let Some(token) = tokens.get(start) {
        command.optional_value_a = parse_i32(token, line_number, "bad optional value")?;
        command.has_optional_value_a = true;
    }
    if let Some(token) = tokens.get(start + 1) {
        command.optional_value_b = parse_i32(token, line_number, "bad optional value")?;
        command.has_optional_value_b = true;
    }
    Ok(())
}

fn parse_i32(token: &str, line: u32, message: &'static str) -> Result<i32, NcoError> {
    token
        .parse::<i32>()
        .map_err(|_| NcoError::InvalidRecord { line, message })
}

fn parse_seconds_as_ms(token: &str, line: u32, message: &'static str) -> Result<i32, NcoError> {
    token
        .parse::<f64>()
        .map(|seconds| (seconds * 1000.0).abs() as i32)
        .map_err(|_| NcoError::InvalidRecord { line, message })
}

fn tokenize_line(line: &str) -> Vec<&str> {
    line.trim_end_matches(['\r', '\n'])
        .split_whitespace()
        .collect()
}

fn is_comment_or_blank(line: &str) -> bool {
    let line = line.trim();
    line.is_empty() || line.starts_with('#') || line.starts_with("//")
}

fn invalid<T>(line: u32, message: &'static str) -> Result<T, NcoError> {
    Err(NcoError::InvalidRecord { line, message })
}

fn without_extension(path: &str) -> String {
    let slash = path.rfind(['\\', '/']);
    let dot = path.rfind('.');
    if dot.is_none() || slash.is_some_and(|slash| dot.unwrap() < slash) {
        return path.to_owned();
    }
    path[..dot.unwrap()].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_conversation_events_and_commands() {
        let file = parse_nco(
            "intro.nco",
            b"
            // generated
            CONVERSATION: Intro 7
            EVENT: ev_0
            LINE: Bill_1 Bill 1 2
            ANSWERGOTO: Player_1 ev_1
            ANSWERRETURN: Player_2 3
            JUMP: ev_0
            DELAY: 1.5
            ",
        )
        .unwrap();
        assert_eq!(file.name, "intro");
        let conversation = find_conversation(&file, "intro").unwrap();
        assert_eq!(conversation.value, 7);
        let event = find_conversation_event(conversation, "EV_0").unwrap();
        assert_eq!(event.commands.len(), 5);
        assert_eq!(event.commands[0].kind, ConversationCommandKind::Line);
        assert_eq!(event.commands[0].game_flags(), 1);
        assert_eq!(event.commands[0].game_tail_delay_ms(), 2);
        assert_eq!(event.commands[4].delay_ms, 1500);
    }
}
