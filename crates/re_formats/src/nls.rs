#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NlsEntry {
    pub key: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NlsTable {
    pub name: String,
    pub entries: Vec<NlsEntry>,
}

pub fn parse_nls(name: impl Into<String>, bytes: &[u8]) -> NlsTable {
    let mut table = NlsTable {
        name: without_extension(&name.into()),
        entries: Vec::new(),
    };

    let text = re_core::decode_game_text(bytes);
    for raw_line in text.lines() {
        if let Some(entry) = parse_line(raw_line) {
            table.entries.push(entry);
        }
    }

    table
}

pub fn find_nls_string<'a>(table: &'a NlsTable, key: &str) -> Option<&'a str> {
    let key = key.to_ascii_lowercase();
    table
        .entries
        .iter()
        .rev()
        .find(|entry| entry.key == key)
        .map(|entry| entry.text.as_str())
}

fn parse_line(line: &str) -> Option<NlsEntry> {
    let trimmed = trim_line_end(line).trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
        return None;
    }

    let key_end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
    if key_end == 0 || key_end >= trimmed.len() {
        return None;
    }

    let key = trimmed[..key_end].to_ascii_lowercase();
    let text = trimmed[key_end..].trim_start().to_owned();
    if text.is_empty() {
        return None;
    }
    Some(NlsEntry { key, text })
}

fn trim_line_end(line: &str) -> &str {
    line.trim_end_matches(['\r', '\n'])
}

fn without_extension(path: &str) -> String {
    let slash = path.rfind(['\\', '/']);
    let dot = path.rfind('.');
    match (slash, dot) {
        (_, None) => path.to_owned(),
        (Some(slash), Some(dot)) if dot < slash => path.to_owned(),
        (_, Some(dot)) => path[..dot].to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_key_and_text_rows() {
        let table = parse_nls(
            "game.nls",
            b"
            # ignored
            HELLO Hello world
            hello Later value
            EMPTY
            ",
        );

        assert_eq!(table.name, "game");
        assert_eq!(table.entries.len(), 2);
        assert_eq!(find_nls_string(&table, "HELLO"), Some("Later value"));
    }
}
