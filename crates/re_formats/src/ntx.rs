use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum NtxError {
    #[error("malformed tag")]
    MalformedTag,
    #[error("unexpected tag {0}")]
    UnexpectedTag(String),
    #[error("text tag needs a key")]
    MissingTextKey,
    #[error("paragraph color is invalid: {0}")]
    InvalidColor(String),
    #[error("text flags are invalid: {0}")]
    InvalidFlags(String),
    #[error("body line outside text")]
    BodyOutsideText,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChronicleParagraph {
    pub color: u32,
    pub lines: Vec<String>,
}

impl Default for ChronicleParagraph {
    fn default() -> Self {
        Self {
            color: 0xffff_ffff,
            lines: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChronicleText {
    pub key: String,
    pub audio_name: Option<String>,
    pub flags: u32,
    pub title: String,
    pub paragraphs: Vec<ChronicleParagraph>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChronicleTextTable {
    pub name: String,
    pub texts: Vec<ChronicleText>,
}

pub fn parse_ntx(name: impl Into<String>, bytes: &[u8]) -> Result<ChronicleTextTable, NtxError> {
    let mut table = ChronicleTextTable {
        name: without_extension(&name.into()),
        texts: Vec::new(),
    };

    let mut current_text = ChronicleText::default();
    let mut current_paragraph = ChronicleParagraph::default();
    let mut has_text = false;
    let mut has_paragraph = false;

    let source = re_core::decode_game_text(bytes);
    for raw_line in source.lines() {
        let line = raw_line.trim_end_matches(['\r', '\n']);
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Some((tag, body)) = parse_tag(trimmed)? {
            match tag.as_str() {
                "text" => {
                    finish_text(
                        &mut table,
                        &mut current_text,
                        &mut current_paragraph,
                        &mut has_text,
                        &mut has_paragraph,
                    );
                    current_text = start_text(&body)?;
                    has_text = true;
                }
                "/text" => {
                    if !has_text {
                        return Err(NtxError::UnexpectedTag(tag));
                    }
                    finish_text(
                        &mut table,
                        &mut current_text,
                        &mut current_paragraph,
                        &mut has_text,
                        &mut has_paragraph,
                    );
                }
                "title" => {
                    if !has_text {
                        return Err(NtxError::UnexpectedTag(tag));
                    }
                    current_text.title = body;
                }
                "p" => {
                    if !has_text {
                        return Err(NtxError::UnexpectedTag(tag));
                    }
                    if has_paragraph {
                        current_text
                            .paragraphs
                            .push(std::mem::take(&mut current_paragraph));
                    }
                    current_paragraph = ChronicleParagraph::default();
                    if !body.is_empty() {
                        current_paragraph.color = parse_u32_base0(&body)
                            .ok_or_else(|| NtxError::InvalidColor(body.clone()))?;
                    }
                    has_paragraph = true;
                }
                _ => return Err(NtxError::UnexpectedTag(tag)),
            }
        } else {
            if !has_text {
                return Err(NtxError::BodyOutsideText);
            }
            if !has_paragraph {
                current_paragraph = ChronicleParagraph::default();
                has_paragraph = true;
            }
            current_paragraph.lines.push(line.to_owned());
        }
    }

    finish_text(
        &mut table,
        &mut current_text,
        &mut current_paragraph,
        &mut has_text,
        &mut has_paragraph,
    );

    Ok(table)
}

pub fn find_chronicle_text<'a>(
    table: &'a ChronicleTextTable,
    key: &str,
) -> Option<&'a ChronicleText> {
    let key = key.to_ascii_lowercase();
    table
        .texts
        .iter()
        .find(|text| text.key.to_ascii_lowercase() == key)
}

fn parse_tag(line: &str) -> Result<Option<(String, String)>, NtxError> {
    if !line.starts_with('<') {
        return Ok(None);
    }
    let Some(close) = line.find('>') else {
        return Err(NtxError::MalformedTag);
    };

    let inside = line[1..close].trim();
    let mut parts = inside.splitn(2, char::is_whitespace);
    let tag = parts.next().unwrap_or_default().to_ascii_lowercase();
    let body = parts.next().unwrap_or_default().trim().to_owned();
    Ok(Some((tag, body)))
}

fn start_text(body: &str) -> Result<ChronicleText, NtxError> {
    let mut words = body.split_whitespace();
    let key = words.next().ok_or(NtxError::MissingTextKey)?.to_owned();
    let audio_name = words.next().map(ToOwned::to_owned);
    let flags = match words.next() {
        Some(token) => {
            parse_u32_base0(token).ok_or_else(|| NtxError::InvalidFlags(token.to_owned()))?
        }
        None => 0,
    };

    Ok(ChronicleText {
        key,
        audio_name,
        flags,
        title: String::new(),
        paragraphs: Vec::new(),
    })
}

fn finish_text(
    table: &mut ChronicleTextTable,
    current_text: &mut ChronicleText,
    current_paragraph: &mut ChronicleParagraph,
    has_text: &mut bool,
    has_paragraph: &mut bool,
) {
    if !*has_text {
        return;
    }
    if *has_paragraph {
        current_text
            .paragraphs
            .push(std::mem::take(current_paragraph));
        *has_paragraph = false;
    }
    table.texts.push(std::mem::take(current_text));
    *has_text = false;
}

fn parse_u32_base0(token: &str) -> Option<u32> {
    let token = token.trim();
    if let Some(hex) = token
        .strip_prefix("0x")
        .or_else(|| token.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok()
    } else {
        token.parse::<u32>().ok()
    }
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
    fn parses_text_title_and_paragraphs() {
        let table = parse_ntx(
            "prague.ntx",
            br#"
            <TEXT intro intro.mp3 0x2>
            <TITLE First title>
            <P 0xff00ff00>
            Line one
            <P>
            Line two
            </TEXT>
            "#,
        )
        .unwrap();

        let text = find_chronicle_text(&table, "INTRO").unwrap();
        assert_eq!(text.audio_name.as_deref(), Some("intro.mp3"));
        assert_eq!(text.flags, 2);
        assert_eq!(text.title, "First title");
        assert_eq!(text.paragraphs.len(), 2);
        assert_eq!(text.paragraphs[0].color, 0xff00ff00);
        assert_eq!(text.paragraphs[1].color, 0xffff_ffff);
    }
}
