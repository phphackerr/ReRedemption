use re_core::Vec3;
use thiserror::Error;

pub const MOTION_NO_LOOP: u32 = 0x0001;
pub const MOTION_MOVE_SPEED: u32 = 0x0002;
pub const MOTION_HIGH_PRIORITY: u32 = 0x0004;
pub const MOTION_LOW_PRIORITY: u32 = 0x0008;
pub const MOTION_END_PAUSE: u32 = 0x0010;
pub const MOTION_END_TAG: u32 = 0x0020;
pub const MOTION_NO_FADE_IN: u32 = 0x0040;
pub const MOTION_NO_FADE_OUT: u32 = 0x0080;
pub const MOTION_VARIABLE: u32 = 0x0100;
pub const MOTION_SPECIAL: u32 = 0x0400;
pub const MOTION_FIDGET: u32 = 0x2000;

#[derive(Debug, Error)]
pub enum NmsError {
    #[error("invalid NMS line {line_number}: {line}")]
    InvalidLine { line_number: usize, line: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MotionEntry {
    pub mode: String,
    pub animation_name: String,
    pub flags: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MotionTag {
    pub name: String,
    pub bone_index: u32,
    pub offset: Vec3,
    pub has_offset: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MotionMouthShape {
    pub shape: char,
    pub bone_index: u32,
    pub rotation: Vec3,
    pub translation: Vec3,
    pub has_translation: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MotionSet {
    pub name: String,
    pub motions: Vec<MotionEntry>,
    pub tags: Vec<MotionTag>,
    pub mouths: Vec<MotionMouthShape>,
}

pub fn parse_nms(name: impl Into<String>, bytes: &[u8]) -> Result<MotionSet, NmsError> {
    let mut set = MotionSet {
        name: strip_extension(&name.into()),
        motions: Vec::new(),
        tags: Vec::new(),
        mouths: Vec::new(),
    };

    let text = re_core::decode_game_text(bytes);
    for (line_index, raw_line) in text.lines().enumerate() {
        if !parse_line(raw_line, &mut set) {
            return Err(NmsError::InvalidLine {
                line_number: line_index + 1,
                line: raw_line.to_owned(),
            });
        }
    }
    Ok(set)
}

fn parse_line(raw_line: &str, out: &mut MotionSet) -> bool {
    let comment = raw_line.find(';').unwrap_or(raw_line.len());
    let line = raw_line[..comment].trim();
    if line.is_empty() {
        return true;
    }

    let tokens = tokenize_line(line);
    if tokens.is_empty() {
        return true;
    }

    match lower_ascii(&tokens[0]).as_str() {
        "tag" => parse_tag_line(&tokens, out),
        "mouth" => parse_mouth_line(&tokens, out),
        _ => parse_motion_line(&tokens, out),
    }
}

fn parse_tag_line(tokens: &[String], out: &mut MotionSet) -> bool {
    if tokens.len() < 3 {
        return false;
    }

    let Some(bone_index) = parse_u32(&tokens[2]) else {
        return false;
    };

    let mut tag = MotionTag {
        name: tokens[1].clone(),
        bone_index,
        offset: Vec3::default(),
        has_offset: false,
    };

    if tokens.len() >= 4 {
        let offset_start = if lower_ascii(&tokens[3]) == "offset" {
            4
        } else {
            3
        };
        if offset_start < tokens.len() {
            if let Some(offset) = parse_vec3_token(&tokens[offset_start]) {
                tag.offset = offset;
                tag.has_offset = true;
            } else if let Some(offset) = parse_vec3_tokens(tokens, offset_start) {
                tag.offset = offset;
                tag.has_offset = true;
            }
        }
    }

    out.tags.push(tag);
    true
}

fn parse_mouth_line(tokens: &[String], out: &mut MotionSet) -> bool {
    if tokens.len() < 4 || tokens[1].is_empty() {
        return false;
    }

    let Some(bone_index) = parse_u32(&tokens[2]) else {
        return false;
    };
    let Some(rotation) = parse_vec3_token(&tokens[3]) else {
        return false;
    };

    // Each mouth bone entry carries one vec3 token that fills both mouth
    // vectors, and lipsync later accumulates both, so preserve the duplicated
    // payload instead of interpreting a fifth token as a distinct translation
    // vector.
    let mouth = MotionMouthShape {
        shape: lower_ascii(&tokens[1]).chars().next().unwrap_or('\0'),
        bone_index,
        rotation,
        translation: rotation,
        has_translation: true,
    };

    out.mouths.push(mouth);
    true
}

fn parse_motion_line(tokens: &[String], out: &mut MotionSet) -> bool {
    if tokens.len() < 2 {
        return true;
    }

    let mut motion = MotionEntry {
        mode: lower_ascii(&tokens[0]),
        animation_name: tokens[1].clone(),
        flags: 0,
    };
    for token in &tokens[2..] {
        motion.flags |= flag_for_token(token);
    }

    out.motions.push(motion);
    true
}

fn tokenize_line(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut paren_depth = 0i32;

    for ch in line.chars() {
        if ch == '(' {
            paren_depth += 1;
            current.push(ch);
        } else if ch == ')' {
            if paren_depth > 0 {
                paren_depth -= 1;
            }
            current.push(ch);
        } else if ch.is_ascii_whitespace() && paren_depth == 0 {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }

    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn parse_u32(token: &str) -> Option<u32> {
    token.parse().ok()
}

fn parse_f32(token: &str) -> Option<f32> {
    let token = token.trim_start();
    let mut chars = token.char_indices().peekable();
    if matches!(chars.peek().map(|(_, ch)| *ch), Some('+') | Some('-')) {
        chars.next();
    }

    let mut saw_digit = false;
    while matches!(chars.peek().map(|(_, ch)| *ch), Some('0'..='9')) {
        saw_digit = true;
        chars.next();
    }

    if matches!(chars.peek().map(|(_, ch)| *ch), Some('.')) {
        chars.next();
        while matches!(chars.peek().map(|(_, ch)| *ch), Some('0'..='9')) {
            saw_digit = true;
            chars.next();
        }
    }

    if !saw_digit {
        return None;
    }

    let mantissa_end = chars.peek().map_or(token.len(), |(index, _)| *index);
    let mut end = mantissa_end;
    if matches!(chars.peek().map(|(_, ch)| *ch), Some('e') | Some('E')) {
        let exponent_start = chars.peek().map_or(token.len(), |(index, _)| *index);
        chars.next();
        if matches!(chars.peek().map(|(_, ch)| *ch), Some('+') | Some('-')) {
            chars.next();
        }
        let mut saw_exponent_digit = false;
        while matches!(chars.peek().map(|(_, ch)| *ch), Some('0'..='9')) {
            saw_exponent_digit = true;
            chars.next();
        }
        if saw_exponent_digit {
            end = chars.peek().map_or(token.len(), |(index, _)| *index);
        } else {
            end = exponent_start;
        }
    }

    token[..end].parse().ok()
}

fn parse_vec3_tokens(tokens: &[String], start: usize) -> Option<Vec3> {
    if start + 2 >= tokens.len() {
        return None;
    }
    Some(Vec3 {
        x: parse_f32(&tokens[start])?,
        y: parse_f32(&tokens[start + 1])?,
        z: parse_f32(&tokens[start + 2])?,
    })
}

fn parse_vec3_token(token: &str) -> Option<Vec3> {
    if token.len() < 5 || !token.starts_with('(') || !token.ends_with(')') {
        return None;
    }

    let mut parsed = Vec3::default();
    let inner = token[1..token.len() - 1].replace(',', " ");
    let parts = inner.split_whitespace().take(3).collect::<Vec<_>>();
    if parts.is_empty() {
        return None;
    }

    parsed.x = parse_f32(parts[0])?;
    if parts.len() > 1 {
        parsed.y = parse_f32(parts[1])?;
    }
    if parts.len() > 2 {
        parsed.z = parse_f32(parts[2])?;
    }
    Some(parsed)
}

fn flag_for_token(token: &str) -> u32 {
    match lower_ascii(token).as_str() {
        "noloop" => MOTION_NO_LOOP,
        "movespeed" => MOTION_MOVE_SPEED,
        "highpriority" => MOTION_HIGH_PRIORITY,
        "lowpriority" => MOTION_LOW_PRIORITY,
        "endpause" => MOTION_END_PAUSE,
        "endtag" => MOTION_END_TAG,
        "variable" => MOTION_VARIABLE,
        "special" => MOTION_SPECIAL,
        "nofadeout" => MOTION_NO_FADE_OUT,
        "nofadein" => MOTION_NO_FADE_IN,
        "fidget" => MOTION_FIDGET,
        _ => 0,
    }
}

fn lower_ascii(value: &str) -> String {
    value.to_ascii_lowercase()
}

fn strip_extension(path: &str) -> String {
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
    fn parses_motion_tags_and_mouths() {
        let text = b"
            idle idle_01 noloop highpriority
            tag weapon 3 offset (1,2,3)
            mouth A 4 (10,20,30) (1,2,3)
        ";

        let set = parse_nms("actor.nms", text).unwrap();
        assert_eq!(set.name, "actor");
        assert_eq!(set.motions.len(), 1);
        assert_eq!(set.motions[0].mode, "idle");
        assert_eq!(set.motions[0].flags, MOTION_NO_LOOP | MOTION_HIGH_PRIORITY);
        assert_eq!(set.tags[0].name, "weapon");
        assert_eq!(set.tags[0].offset, Vec3::from([1.0, 2.0, 3.0]));
        assert_eq!(set.mouths[0].shape, 'a');
        assert!(set.mouths[0].has_translation);
        assert_eq!(set.mouths[0].rotation, Vec3::from([10.0, 20.0, 30.0]));
        assert_eq!(set.mouths[0].translation, Vec3::from([10.0, 20.0, 30.0]));
    }

    #[test]
    fn parses_c_style_float_prefixes() {
        assert_eq!(parse_vec3_token("(-4.3.0,0.0,0.0)").unwrap().x, -4.3);
    }
}
