use thiserror::Error;

pub const LIPSYNC_FRAME_RATE_HZ: u32 = 30;
pub const LIPSYNC_MAX_FRAMES: usize = 5000;
pub const LIPSYNC_CLOSED_MOUTH_SHAPE: u8 = 0;
pub const LIPSYNC_MAX_MOUTH_SHAPE: u8 = 8;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum NlpError {
    #[error("NLP payload exceeded max frame count")]
    TooManyFrames,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LipsyncFrame {
    pub line_number: u32,
    pub declared_frame: u32,
    pub mouth_shape: char,
    pub shape_index: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LipsyncIgnoredLine {
    pub line_number: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LipsyncPayload {
    pub name: String,
    pub header: String,
    pub frames: Vec<LipsyncFrame>,
    pub shape_timeline: Vec<u8>,
    pub ignored_lines: Vec<LipsyncIgnoredLine>,
}

pub fn parse_nlp(name: impl Into<String>, bytes: &[u8]) -> Result<LipsyncPayload, NlpError> {
    let name = without_extension(&name.into());
    let text = re_core::decode_game_text(bytes);
    let mut lines = text.lines();
    let header = lines
        .next()
        .unwrap_or_default()
        .trim_end_matches('\r')
        .to_owned();
    let mut frames = Vec::new();
    let mut shape_timeline = Vec::new();
    let mut ignored_lines = Vec::new();

    for (index, raw_line) in lines.enumerate() {
        let line_number = index as u32 + 2;
        let line = raw_line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        if frames.len() >= LIPSYNC_MAX_FRAMES {
            return Err(NlpError::TooManyFrames);
        }
        if let Some(frame) = parse_lipsync_frame_line(line, line_number) {
            shape_timeline.push(frame.shape_index);
            frames.push(frame);
        } else {
            ignored_lines.push(LipsyncIgnoredLine {
                line_number,
                text: line.to_owned(),
            });
        }
    }

    Ok(LipsyncPayload {
        name,
        header,
        frames,
        shape_timeline,
        ignored_lines,
    })
}

pub fn lipsync_shape_index_from_char(shape: char) -> u8 {
    let index = shape.to_ascii_lowercase() as i32 - 'a' as i32;
    if !(0..=i32::from(LIPSYNC_MAX_MOUTH_SHAPE)).contains(&index) {
        return LIPSYNC_CLOSED_MOUTH_SHAPE;
    }
    index as u8
}

fn parse_lipsync_frame_line(line: &str, line_number: u32) -> Option<LipsyncFrame> {
    let comma = line.find(',')?;
    let declared_frame = line[..comma].trim().parse::<u32>().ok()?;
    let shape = line[comma + 1..].trim().chars().next()?;
    let shape_index = lipsync_shape_index_from_char(shape);
    Some(LipsyncFrame {
        line_number,
        declared_frame,
        mouth_shape: (b'a' + shape_index) as char,
        shape_index,
    })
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
    fn parses_lipsync_frames_and_ignored_lines() {
        let payload = parse_nlp("line.nlp", b"header\r\n0,a\r\n1,I\r\ninvalid\r\n").unwrap();
        assert_eq!(payload.header, "header");
        assert_eq!(payload.frames.len(), 2);
        assert_eq!(payload.frames[1].shape_index, 8);
        assert_eq!(payload.ignored_lines.len(), 1);
    }
}
