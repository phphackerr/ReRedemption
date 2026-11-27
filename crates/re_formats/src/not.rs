use re_core::{BinaryReadError, read_c_string, read_u32_le};
use thiserror::Error;

pub const NOT_MAGIC: u32 = 0x1054_4f4e;
pub const NOT_VERSION: u32 = 1;
const MAX_REASONABLE_RECORDS: u32 = 100_000;
const MAX_FLATTENED_MODIFIERS: usize = 0x80;

#[derive(Debug, Error)]
pub enum NotError {
    #[error(transparent)]
    Binary(#[from] BinaryReadError),
    #[error("invalid NOT magic 0x{magic:08x}")]
    InvalidMagic { magic: u32 },
    #[error("unsupported NOT version {version}, expected 1")]
    UnsupportedVersion { version: u32 },
    #[error("NOT record count {count} exceeds limit")]
    RecordCountTooLarge { count: u32 },
    #[error("NOT template inheritance cycle at {name}")]
    InheritanceCycle { name: String },
    #[error("NOT parent template not found: {name}")]
    MissingParent { name: String },
    #[error("NOT flattened modifier limit exceeded")]
    FlattenedModifierLimit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotModifier {
    pub modifier_type: u32,
    pub payload: [u8; 0x20],
    pub payload_string: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotTemplate {
    pub name: String,
    pub modifier_offset: u32,
    pub modifiers: Vec<NotModifier>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotTemplateFile {
    pub name: String,
    pub magic: u32,
    pub version: u32,
    pub templates: Vec<NotTemplate>,
}

pub fn parse_not(name: impl Into<String>, bytes: &[u8]) -> Result<NotTemplateFile, NotError> {
    let mut reader = Reader::new(bytes);
    let magic = reader.u32()?;
    let version = reader.u32()?;
    if magic != NOT_MAGIC {
        return Err(NotError::InvalidMagic { magic });
    }
    if version != NOT_VERSION {
        return Err(NotError::UnsupportedVersion { version });
    }

    let template_count = checked_count(reader.u32()?)?;
    let mut templates = Vec::with_capacity(template_count as usize);
    for _ in 0..template_count {
        templates.push(NotTemplate {
            name: reader.fixed_string(0x20)?.to_ascii_lowercase(),
            modifier_offset: reader.u32()?,
            modifiers: Vec::new(),
        });
    }

    for template in &mut templates {
        reader.seek(template.modifier_offset as usize)?;
        let modifier_count = checked_count(reader.u32()?)?;
        if u64::from(modifier_count) * 0x24 > i32::MAX as u64 {
            return Err(NotError::RecordCountTooLarge {
                count: modifier_count,
            });
        }
        template.modifiers.reserve(modifier_count as usize);
        for _ in 0..modifier_count {
            template.modifiers.push(read_modifier(&mut reader)?);
        }
    }

    Ok(NotTemplateFile {
        name: strip_extension(&name.into()),
        magic,
        version,
        templates,
    })
}

pub fn find_not_template<'a>(
    files: &'a [NotTemplateFile],
    template_name: &str,
) -> Option<&'a NotTemplate> {
    for file in files.iter().rev() {
        if let Some(template) = find_not_template_in_file(file, template_name) {
            return Some(template);
        }
    }
    None
}

pub fn find_not_template_in_file<'a>(
    file: &'a NotTemplateFile,
    template_name: &str,
) -> Option<&'a NotTemplate> {
    let name = template_name.to_ascii_lowercase();
    file.templates
        .iter()
        .rev()
        .find(|template| template.name == name)
}

pub fn flatten_not_template_modifiers(
    files: &[NotTemplateFile],
    template: &NotTemplate,
) -> Result<Vec<NotModifier>, NotError> {
    let mut flattened = Vec::new();
    let mut stack = Vec::new();
    flatten_recursive(files, template, &mut flattened, &mut stack)?;
    Ok(flattened)
}

pub fn not_modifier_payload_u32(modifier: &NotModifier) -> u32 {
    u32::from_le_bytes([
        modifier.payload[0],
        modifier.payload[1],
        modifier.payload[2],
        modifier.payload[3],
    ])
}

pub fn not_modifier_payload_f32(modifier: &NotModifier) -> f32 {
    f32::from_le_bytes([
        modifier.payload[0],
        modifier.payload[1],
        modifier.payload[2],
        modifier.payload[3],
    ])
}

fn flatten_recursive(
    files: &[NotTemplateFile],
    template: &NotTemplate,
    out: &mut Vec<NotModifier>,
    stack: &mut Vec<String>,
) -> Result<(), NotError> {
    let name = template.name.to_ascii_lowercase();
    if stack.iter().any(|item| item == &name) {
        return Err(NotError::InheritanceCycle { name });
    }

    stack.push(name);
    for modifier in &template.modifiers {
        if modifier.modifier_type == 0 {
            let parent = find_not_template(files, &modifier.payload_string).ok_or_else(|| {
                NotError::MissingParent {
                    name: modifier.payload_string.clone(),
                }
            })?;
            flatten_recursive(files, parent, out, stack)?;
            continue;
        }

        if let Some(existing) = out
            .iter_mut()
            .find(|current| current.modifier_type == modifier.modifier_type)
        {
            *existing = modifier.clone();
        } else {
            if out.len() >= MAX_FLATTENED_MODIFIERS {
                return Err(NotError::FlattenedModifierLimit);
            }
            out.push(modifier.clone());
        }
    }
    stack.pop();
    Ok(())
}

fn read_modifier(reader: &mut Reader<'_>) -> Result<NotModifier, NotError> {
    let modifier_type = reader.u32()?;
    let payload = reader.bytes_array::<0x20>()?;
    let payload_string = read_c_string(&payload, 0, payload.len())?;
    Ok(NotModifier {
        modifier_type,
        payload,
        payload_string,
    })
}

fn checked_count(count: u32) -> Result<u32, NotError> {
    if count > MAX_REASONABLE_RECORDS {
        return Err(NotError::RecordCountTooLarge { count });
    }
    Ok(count)
}

fn strip_extension(path: &str) -> String {
    let slash = path.rfind(['\\', '/']);
    let dot = path.rfind('.');
    if dot.is_none() || slash.is_some_and(|slash| dot.unwrap() < slash) {
        return path.to_owned();
    }
    path[..dot.unwrap()].to_owned()
}

struct Reader<'a> {
    data: &'a [u8],
    offset: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, offset: 0 }
    }

    fn seek(&mut self, offset: usize) -> Result<(), BinaryReadError> {
        if offset > self.data.len() {
            return Err(BinaryReadError::OutOfBounds {
                offset,
                needed: 1,
                len: self.data.len(),
            });
        }
        self.offset = offset;
        Ok(())
    }

    fn u32(&mut self) -> Result<u32, BinaryReadError> {
        let value = read_u32_le(self.data, self.offset)?;
        self.offset += 4;
        Ok(value)
    }

    fn fixed_string(&mut self, size: usize) -> Result<String, BinaryReadError> {
        let value = read_c_string(self.data, self.offset, size)?;
        self.offset += size;
        Ok(value)
    }

    fn bytes<const N: usize>(&mut self) -> Result<&'a [u8; N], BinaryReadError> {
        let end = self.offset.saturating_add(N);
        if end > self.data.len() {
            return Err(BinaryReadError::OutOfBounds {
                offset: self.offset,
                needed: N,
                len: self.data.len(),
            });
        }
        let bytes = self.data[self.offset..end]
            .try_into()
            .expect("slice length checked");
        self.offset = end;
        Ok(bytes)
    }

    fn bytes_array<const N: usize>(&mut self) -> Result<[u8; N], BinaryReadError> {
        Ok(*self.bytes::<N>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_fixed_string(bytes: &mut Vec<u8>, value: &str) {
        let mut buffer = [0u8; 0x20];
        buffer[..value.len()].copy_from_slice(value.as_bytes());
        bytes.extend_from_slice(&buffer);
    }

    fn push_modifier(bytes: &mut Vec<u8>, modifier_type: u32, payload_string: &str) {
        bytes.extend_from_slice(&modifier_type.to_le_bytes());
        let mut payload = [0u8; 0x20];
        payload[..payload_string.len()].copy_from_slice(payload_string.as_bytes());
        bytes.extend_from_slice(&payload);
    }

    #[test]
    fn parses_and_flattens_not_templates() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&NOT_MAGIC.to_le_bytes());
        bytes.extend_from_slice(&NOT_VERSION.to_le_bytes());
        bytes.extend_from_slice(&2_u32.to_le_bytes());
        push_fixed_string(&mut bytes, "base");
        bytes.extend_from_slice(&0x54_u32.to_le_bytes());
        push_fixed_string(&mut bytes, "child");
        bytes.extend_from_slice(&0x7c_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        push_modifier(&mut bytes, 0x10, "\x05");
        while bytes.len() < 0x7c {
            bytes.push(0);
        }
        bytes.extend_from_slice(&2_u32.to_le_bytes());
        push_modifier(&mut bytes, 0, "base");
        push_modifier(&mut bytes, 0x33, "mesh");

        let files = [parse_not("global.not", &bytes).unwrap()];
        let child = find_not_template_in_file(&files[0], "CHILD").unwrap();
        let flattened = flatten_not_template_modifiers(&files, child).unwrap();
        assert_eq!(flattened.len(), 2);
        assert_eq!(flattened[0].modifier_type, 0x10);
        assert_eq!(flattened[1].payload_string, "mesh");
    }
}
