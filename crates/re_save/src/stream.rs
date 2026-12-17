//! Reading and writing the records of save files in the order the game does.
use crate::io::{Result, SaveError};

/// A fixed 32-byte text field. The bytes after the terminator are kept as they were.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Name(pub [u8; 32]);

impl Default for Name {
    fn default() -> Self {
        Self([0; 32])
    }
}
impl Name {
    pub fn new(text: &str) -> Self {
        let mut name = Self::default();
        name.set(text);
        name
    }
    pub fn text(&self) -> String {
        re_core::decode_game_text(self.0.split(|&b| b == 0).next().unwrap_or_default())
    }
    pub fn is_empty(&self) -> bool {
        self.0[0] == 0
    }
    pub fn set(&mut self, text: &str) {
        self.0 = [0; 32];
        for (dst, ch) in self.0.iter_mut().take(31).zip(text.chars()) {
            *dst = u8::try_from(ch).unwrap_or(b'?');
        }
    }
}
impl std::fmt::Debug for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.text())
    }
}

/// A script's saved stream runs until a closing marker, but only the script that wrote it
/// knows its length. Each place a stream could end is a choice; a choice that leaves the rest
/// of the file unreadable is taken back and the next one tried.
pub(crate) struct Input<'a> {
    bytes: &'a [u8],
    pub position: usize,
    forced: &'a [usize],
    choices: Vec<(usize, usize)>,
}

impl<'a> Input<'a> {
    pub fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }
    pub fn i32(&mut self) -> Result<i32> {
        Ok(self.u32()? as i32)
    }
    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }
    pub fn flag(&mut self) -> Result<bool> {
        Ok(self.u32()? != 0)
    }
    pub fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        Ok(self.take(N)?.try_into().expect("sized"))
    }
    pub fn words<const N: usize>(&mut self) -> Result<[u32; N]> {
        let mut out = [0; N];
        for v in &mut out {
            *v = self.u32()?;
        }
        Ok(out)
    }
    pub fn floats<const N: usize>(&mut self) -> Result<[f32; N]> {
        Ok(self.words::<N>()?.map(f32::from_bits))
    }
    pub fn name(&mut self) -> Result<Name> {
        Ok(Name(self.array()?))
    }
    pub fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let end = self
            .position
            .checked_add(len)
            .filter(|&end| end <= self.bytes.len())
            .ok_or(SaveError("Truncated save"))?;
        let bytes = &self.bytes[self.position..end];
        self.position = end;
        Ok(bytes)
    }
    pub fn expect(&mut self, chunk: u32) -> Result<()> {
        if self.u32()? == chunk {
            Ok(())
        } else {
            Err(SaveError("Unexpected save chunk"))
        }
    }
    /// A count followed by that many records, refusing counts the rest of the file cannot hold.
    pub fn list<T>(
        &mut self,
        min_size: usize,
        mut read: impl FnMut(&mut Self) -> Result<T>,
    ) -> Result<Vec<T>> {
        let count = self.u32()? as usize;
        if count.saturating_mul(min_size.max(1)) > self.bytes.len() - self.position {
            return Err(SaveError("Invalid record count"));
        }
        (0..count).map(|_| read(self)).collect()
    }
    /// The bytes a script saved, up to the marker that closes them.
    pub fn script_stream(&mut self, end: u32) -> Result<Vec<u8>> {
        let start = self.position;
        let marker = end.to_le_bytes();
        let ends = self.bytes[start..]
            .windows(4)
            .enumerate()
            .filter(|(_, w)| *w == marker)
            .map(|(i, _)| start + i);
        let made = self.choices.len();
        let pick = self.forced.get(made).copied().unwrap_or(0);
        let mut count = 0;
        let mut chosen = None;
        for (i, at) in ends.enumerate() {
            if i == pick {
                chosen = Some(at);
            }
            count = i + 1;
        }
        self.choices.push((pick, count));
        let at = chosen.ok_or(SaveError("Unterminated script data"))?;
        self.position = at;
        Ok(self.bytes[start..at].to_vec())
    }
}

/// Reads a whole file, trying the next possible end of a script's stream whenever the rest of
/// the file does not read.
pub(crate) fn read_all<T>(
    bytes: &[u8],
    mut read: impl FnMut(&mut Input<'_>) -> Result<T>,
) -> Result<T> {
    let mut forced = Vec::new();
    for _ in 0..4096 {
        let mut input = Input {
            bytes,
            position: 0,
            forced: &forced,
            choices: Vec::new(),
        };
        let error = match read(&mut input) {
            Ok(value) if input.position == bytes.len() => return Ok(value),
            Ok(_) => SaveError("Trailing save data"),
            Err(error) => error,
        };
        let mut choices = input.choices;
        while choices
            .last()
            .is_some_and(|&(pick, count)| pick + 1 >= count)
        {
            choices.pop();
        }
        let Some(last) = choices.last_mut() else {
            return Err(error);
        };
        last.0 += 1;
        forced = choices.iter().map(|&(pick, _)| pick).collect();
    }
    Err(SaveError("Ambiguous script data"))
}

#[derive(Default)]
pub(crate) struct Output(pub Vec<u8>);

impl Output {
    pub fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    pub fn i32(&mut self, v: i32) {
        self.u32(v as u32);
    }
    pub fn f32(&mut self, v: f32) {
        self.u32(v.to_bits());
    }
    pub fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    pub fn flag(&mut self, v: bool) {
        self.u32(u32::from(v));
    }
    pub fn bytes(&mut self, v: &[u8]) {
        self.0.extend_from_slice(v);
    }
    pub fn words(&mut self, v: &[u32]) {
        for &w in v {
            self.u32(w);
        }
    }
    pub fn floats(&mut self, v: &[f32]) {
        for &w in v {
            self.f32(w);
        }
    }
    pub fn name(&mut self, v: &Name) {
        self.bytes(&v.0);
    }
    pub fn count(&mut self, len: usize) {
        self.u32(len as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_stream_holding_its_own_end_marker_is_read_whole() {
        // The stream holds a 29; only ending at the second one leaves a readable chunk.
        let mut bytes = Vec::new();
        for w in [29u32, 44, 7, 29, 44, 1] {
            bytes.extend(w.to_le_bytes());
        }
        let read = read_all(&bytes, |input| {
            let data = input.script_stream(29)?;
            input.expect(29)?;
            input.expect(44)?;
            let value = input.u32()?;
            if value != 1 {
                return Err(SaveError("Wrong field"));
            }
            Ok(data)
        })
        .unwrap();
        assert_eq!(read.len(), 12);
    }
}
