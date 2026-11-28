use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum NvoError {
    #[error("invalid NVO voice entry")]
    InvalidEntry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NvoVoiceEntry {
    pub key: String,
    pub audio_name: String,
    pub subtitle: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NvoVoiceTable {
    pub name: String,
    pub entries: Vec<NvoVoiceEntry>,
}

pub fn parse_nvo(name: impl Into<String>, bytes: &[u8]) -> Result<NvoVoiceTable, NvoError> {
    let name = without_extension(&name.into());
    let text = re_core::decode_game_text(bytes);
    let mut entries = Vec::new();
    for line in text.lines() {
        if let Some(entry) = parse_nvo_line(line)? {
            entries.push(entry);
        }
    }
    Ok(NvoVoiceTable { name, entries })
}

pub fn find_nvo_voice_entry<'a>(table: &'a NvoVoiceTable, key: &str) -> Option<&'a NvoVoiceEntry> {
    let lowered = key.to_ascii_lowercase();
    table
        .entries
        .iter()
        .rev()
        .find(|entry| entry.key == lowered)
}

fn parse_nvo_line(line: &str) -> Result<Option<NvoVoiceEntry>, NvoError> {
    let line = line.trim_end_matches(['\r', '\n']);
    let mut offset = skip_spaces(line, 0);
    if offset >= line.len() || line[offset..].starts_with('#') || line[offset..].starts_with("//") {
        return Ok(None);
    }

    let key_end = scan_token_end(line, offset);
    if key_end == offset {
        return Ok(None);
    }
    let key = line[offset..key_end].to_ascii_lowercase();
    offset = skip_spaces(line, key_end);
    let audio_end = scan_token_end(line, offset);
    if audio_end == offset {
        return Ok(None);
    }
    let audio_name = line[offset..audio_end].to_owned();
    offset = skip_spaces(line, audio_end);
    if offset >= line.len() {
        return Ok(None);
    }
    let subtitle = line[offset..].to_owned();
    if key.is_empty() || audio_name.is_empty() {
        return Err(NvoError::InvalidEntry);
    }
    Ok(Some(NvoVoiceEntry {
        key,
        audio_name,
        subtitle,
    }))
}

fn skip_spaces(line: &str, mut offset: usize) -> usize {
    while offset < line.len() && line.as_bytes()[offset].is_ascii_whitespace() {
        offset += 1;
    }
    offset
}

fn scan_token_end(line: &str, mut offset: usize) -> usize {
    while offset < line.len() && !line.as_bytes()[offset].is_ascii_whitespace() {
        offset += 1;
    }
    offset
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
    fn parses_voice_lines_with_subtitles() {
        let table = parse_nvo(
            "voices.nvo",
            b"
            // comment
            HELLO a001.mp3 Hello there
            ",
        )
        .unwrap();
        assert_eq!(table.entries.len(), 1);
        assert_eq!(table.entries[0].key, "hello");
        assert_eq!(table.entries[0].audio_name, "a001.mp3");
        assert_eq!(table.entries[0].subtitle, "Hello there");
        assert!(find_nvo_voice_entry(&table, "HELLO").is_some());
    }
}
