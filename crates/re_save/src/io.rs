//! Shared primitives for single-player save files.
pub(crate) mod records;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct SaveError(pub(crate) &'static str);

pub(crate) type Result<T> = std::result::Result<T, SaveError>;

macro_rules! ensure {
    ($condition:expr, $message:literal $(,)?) => {
        if !$condition {
            return Err(SaveError($message));
        }
    };
}
pub(crate) use ensure;

pub(crate) fn word(b: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(
        b.get(at..at + 4)
            .ok_or(SaveError("Truncated save"))?
            .try_into()
            .map_err(|_| SaveError("Invalid word"))?,
    ))
}
pub(crate) fn string(b: &[u8], at: usize, len: usize) -> Result<String> {
    let bytes = b.get(at..at + len).ok_or(SaveError("Truncated name"))?;
    Ok(re_core::decode_game_text(
        bytes.split(|&v| v == 0).next().unwrap_or_default(),
    ))
}
pub(crate) fn tag(b: &[u8], at: usize, n: u32) -> Result<()> {
    ensure!(word(b, at)? == n, "Unexpected save chunk");
    Ok(())
}
pub(crate) fn find(b: &[u8], start: usize, pattern: &[u8]) -> Result<usize> {
    b.get(start..)
        .and_then(|s| s.windows(pattern.len()).position(|w| w == pattern))
        .map(|index| start + index)
        .ok_or(SaveError("Missing save record"))
}
pub(crate) fn vector(b: &[u8], at: usize) -> Result<[f32; 3]> {
    let v = [word(b, at)?, word(b, at + 4)?, word(b, at + 8)?].map(f32::from_bits);
    ensure!(v.iter().all(|x| x.is_finite()), "Invalid coordinates");
    Ok(v)
}
pub(crate) fn put(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
pub(crate) fn fixed(bytes: &mut [u8], at: usize, size: usize, text: &str) {
    let field = &mut bytes[at..at + size];
    field.fill(0);
    for (dst, ch) in field.iter_mut().take(size - 1).zip(text.chars()) {
        *dst = u8::try_from(ch).unwrap_or(b'?');
    }
}
pub(crate) fn append(b: &mut Vec<u8>, values: &[u32]) {
    for &v in values {
        b.extend_from_slice(&v.to_le_bytes());
    }
}
pub(crate) fn transform(b: &mut [u8], at: usize, pos: [f32; 3], yaw: f32) {
    let (s, c) = yaw.to_radians().sin_cos();
    for (i, v) in [c, s, 0., -s, c, 0., 0., 0., 1.]
        .into_iter()
        .chain(pos)
        .enumerate()
    {
        put(b, at + 4 * i, v.to_bits());
    }
}

/// Sequential reads keep counts and their payloads together. Check the
/// entire range before advancing, including variable-length tables.
pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    pub position: usize,
}
impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, position: 0 }
    }
    pub fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let end = self
            .position
            .checked_add(len)
            .ok_or(SaveError("Save record too large"))?;
        let bytes = self
            .bytes
            .get(self.position..end)
            .ok_or(SaveError("Truncated save record"))?;
        self.position = end;
        Ok(bytes)
    }
    pub fn number(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(
            self.take(4)?
                .try_into()
                .map_err(|_| SaveError("Invalid word"))?,
        ))
    }
    pub fn expect(&mut self, chunk: u32) -> Result<()> {
        ensure!(self.number()? == chunk, "Unexpected save chunk");
        Ok(())
    }
    pub fn text(&mut self, width: usize) -> Result<String> {
        string(self.take(width)?, 0, width)
    }
    pub fn records(&mut self, count: u32, width: usize) -> Result<()> {
        let size = (count as usize)
            .checked_mul(width)
            .ok_or(SaveError("Save table too large"))?;
        self.take(size)?;
        Ok(())
    }
}
pub(crate) fn write_text(out: &mut Vec<u8>, width: usize, text: &str) {
    let start = out.len();
    out.resize(start + width, 0);
    fixed(out, start, width, text);
}
