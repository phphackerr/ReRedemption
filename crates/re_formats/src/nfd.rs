use thiserror::Error;

pub const NFD_HEADER_SIZE: usize = 0x1834;
pub const NFD_GLYPH_COUNT: usize = 256;
const NFD_GLYPH_STRIDE: usize = 0x18;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum NfdError {
    #[error("NFD is shorter than the 0x1834-byte header")]
    TruncatedHeader,
    #[error("NFD bitmap dimensions are invalid: {width}x{height}")]
    InvalidBitmapDimensions { width: u32, height: u32 },
    #[error("NFD bitmap is truncated: expected {expected} bytes, found {actual}")]
    TruncatedBitmap { expected: usize, actual: usize },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NfdGlyph {
    pub advance: i32,
    pub bitmap_offset: i32,
    pub bearing_x: i32,
    pub bearing_y: i32,
    pub width: i32,
    pub height: i32,
}

impl NfdGlyph {
    pub fn has_bitmap(self) -> bool {
        self.bitmap_offset >= 0 && self.width > 0 && self.height > 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfdFont {
    pub nominal_height: u32,
    pub bitmap_width: u32,
    pub bitmap_height: u32,
    pub glyphs: [NfdGlyph; NFD_GLYPH_COUNT],
    /// 8-bit coverage bitmap. Rows are `bitmap_width` bytes wide.
    pub bitmap: Vec<u8>,
}

pub fn parse_nfd(bytes: &[u8]) -> Result<NfdFont, NfdError> {
    if bytes.len() < NFD_HEADER_SIZE {
        return Err(NfdError::TruncatedHeader);
    }

    let nominal_height = read_u32(bytes, 0);
    let bitmap_width = read_u32(bytes, 4);
    let bitmap_height = read_u32(bytes, 0x1830);
    if bitmap_width == 0 || bitmap_height == 0 {
        return Err(NfdError::InvalidBitmapDimensions {
            width: bitmap_width,
            height: bitmap_height,
        });
    }
    let bitmap_len = usize::try_from(bitmap_width)
        .ok()
        .and_then(|width| {
            usize::try_from(bitmap_height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .ok_or(NfdError::InvalidBitmapDimensions {
            width: bitmap_width,
            height: bitmap_height,
        })?;
    let available = bytes.len() - NFD_HEADER_SIZE;
    if available < bitmap_len {
        return Err(NfdError::TruncatedBitmap {
            expected: bitmap_len,
            actual: available,
        });
    }

    // The glyph table is indexed in two overlapping ways. Bearings and
    // dimensions are at bytes 8..20 of each 24-byte record, while advance and
    // bitmap offset are at bytes 0/4 of the following record. Preserve that
    // layout literally instead of inventing a different serialized struct.
    let glyphs = std::array::from_fn(|code| {
        let base = code * NFD_GLYPH_STRIDE;
        let next = (code + 1) * NFD_GLYPH_STRIDE;
        NfdGlyph {
            advance: read_i32(bytes, next),
            bitmap_offset: read_i32(bytes, next + 4),
            bearing_x: read_i32(bytes, base + 8),
            bearing_y: read_i32(bytes, base + 12),
            width: read_i32(bytes, base + 16),
            height: read_i32(bytes, base + 20),
        }
    });

    Ok(NfdFont {
        nominal_height,
        bitmap_width,
        bitmap_height,
        glyphs,
        bitmap: bytes[NFD_HEADER_SIZE..NFD_HEADER_SIZE + bitmap_len].to_vec(),
    })
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(
        bytes[offset..offset + 4]
            .try_into()
            .expect("validated NFD header"),
    )
}

fn read_i32(bytes: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(
        bytes[offset..offset + 4]
            .try_into()
            .expect("validated NFD header"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_overlapping_glyph_layout() {
        let mut bytes = vec![0u8; NFD_HEADER_SIZE + 24];
        bytes[0..4].copy_from_slice(&15u32.to_le_bytes());
        bytes[4..8].copy_from_slice(&8u32.to_le_bytes());
        bytes[0x1830..0x1834].copy_from_slice(&3u32.to_le_bytes());
        let code = b'A' as usize;
        let base = code * NFD_GLYPH_STRIDE;
        let next = (code + 1) * NFD_GLYPH_STRIDE;
        bytes[base + 8..base + 12].copy_from_slice(&(-1i32).to_le_bytes());
        bytes[base + 12..base + 16].copy_from_slice(&2i32.to_le_bytes());
        bytes[base + 16..base + 20].copy_from_slice(&5i32.to_le_bytes());
        bytes[base + 20..base + 24].copy_from_slice(&3i32.to_le_bytes());
        bytes[next..next + 4].copy_from_slice(&6i32.to_le_bytes());
        bytes[next + 4..next + 8].copy_from_slice(&4i32.to_le_bytes());

        let font = parse_nfd(&bytes).expect("font");
        assert_eq!(font.nominal_height, 15);
        assert_eq!(font.bitmap_width, 8);
        assert_eq!(font.bitmap_height, 3);
        assert_eq!(
            font.glyphs[b'A' as usize],
            NfdGlyph {
                advance: 6,
                bitmap_offset: 4,
                bearing_x: -1,
                bearing_y: 2,
                width: 5,
                height: 3,
            }
        );
    }
}
