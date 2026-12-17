use super::*;
pub struct SavedScript {
    pub class_name: String,
    pub guid: u32,
    pub data: Vec<u8>,
    pub(super) range: std::ops::Range<usize>,
}
pub(super) fn parse(b: &[u8], render: usize, tag: u32) -> Result<SavedScript> {
    let mut r = Reader::new(b);
    r.position = find(b, render, &[32, 0, 0, 0, 1, 0, 0, 0])? + 8;
    let class_name = r.text(32)?;
    let guid = r.number()?;
    r.expect(28)?;
    r.number()?;
    for _ in 0..r.number()? {
        if r.number()? == 7 {
            let len = r.number()?;
            r.take(len as usize)?;
        } else {
            r.take(12)?;
        }
    }
    r.expect(29)?;
    let start = r.position;
    let mut marker = Vec::new();
    append(&mut marker, &[29, tag]);
    let end = find(b, start, &marker)?;
    Ok(SavedScript {
        class_name,
        guid,
        data: b[start..end].to_vec(),
        range: start..end,
    })
}

pub(super) fn events(b: &[u8], start: usize) -> Result<(usize, Vec<Timer>, Vec<Capture>)> {
    let last = b.len() - 8;
    for cap in (start..=last).rev().step_by(12) {
        if word(b, cap)? != 26 || word(b, cap + 4)? as usize != (last - cap) / 12 || cap < start + 8
        {
            continue;
        }
        for timer in (start..=cap - 8).rev().step_by(28) {
            if word(b, timer)? != 25 || word(b, timer + 4)? as usize != (cap - 8 - timer) / 28 {
                continue;
            }
            let mut r = Reader::new(b);
            r.position = timer + 8;
            let mut timers = vec![];
            while r.position < cap {
                timers.push(Timer {
                    script: r.number()?,
                    id: r.number()? as i32,
                    delay_ms: r.number()?,
                    params: [r.number()?, r.number()?, r.number()?, r.number()?],
                });
            }
            r.take(8)?;
            let mut captures = vec![];
            while r.position < b.len() {
                captures.push(Capture {
                    target: r.number()?,
                    script: r.number()?,
                    id: r.number()? as i32,
                });
            }
            return Ok((timer, timers, captures));
        }
    }
    Err(SaveError("Invalid world events"))
}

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
        append(&mut bytes, &[29, 1, 2.5f32.to_bits(), 3]);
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
    #[test]
    fn event_records_roundtrip() {
        let mut bytes = Vec::new();
        append(
            &mut bytes,
            &[
                18, 21, 20, 0, 0, 19, 0, 23, 0, 23, 0, 24, 0, 25, 1, 42, 3, 800, 1, 2, 3, 4, 26, 1,
                7, 42, 5,
            ],
        );
        let world = parse_nsw(&bytes, 0).unwrap();
        assert_eq!(world.timers[0].params, [1, 2, 3, 4]);
        assert_eq!(world.captures[0].target, 7);
        let writer = WorldWriter::resume(&bytes, 0, &world, &Default::default()).unwrap();
        assert_eq!(writer.finish(&world.timers, &world.captures), bytes);
    }
}
