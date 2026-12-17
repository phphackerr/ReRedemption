//! The stream a script reads back what it saved from.
#[derive(Clone, Debug, Default)]
pub struct ScriptInput {
    bytes: Vec<u8>,
    cursor: usize,
    failed: bool,
}
impl ScriptInput {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            ..Default::default()
        }
    }
    pub fn complete(&self) -> bool {
        !self.failed && self.cursor == self.bytes.len()
    }
    fn take(&mut self, len: usize) -> Option<&[u8]> {
        let start = self.cursor;
        if len > self.bytes.len() - start {
            self.failed = true;
            return None;
        }
        self.cursor += len;
        Some(&self.bytes[start..self.cursor])
    }
    pub fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    pub fn text(&mut self) -> Option<String> {
        let len = self.number()?;
        Some(String::from_utf8_lossy(self.take(len as usize)?).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_stream_and_truncation() {
        let mut bytes = Vec::new();
        for w in [29, 1, 2.5f32.to_bits(), 3u32] {
            bytes.extend(w.to_le_bytes());
        }
        bytes.extend(b"abc");
        let mut input = ScriptInput::new(bytes.clone());
        assert_eq!(input.number(), Some(29));
        assert_eq!(input.number(), Some(1));
        assert_eq!(input.number(), Some(2.5f32.to_bits()));
        assert_eq!(input.text().as_deref(), Some("abc"));
        assert!(input.complete());
        assert_eq!(input.number(), None);
        assert!(!input.complete());
        bytes.pop();
        let mut input = ScriptInput::new(bytes.split_off(12));
        assert_eq!(input.text(), None);
        assert!(!input.complete());
    }
}
