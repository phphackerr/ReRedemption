use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum BinaryReadError {
    #[error("read at offset {offset} needs {needed} bytes, buffer has {len}")]
    OutOfBounds {
        offset: usize,
        needed: usize,
        len: usize,
    },
}

fn read_exact<const N: usize>(data: &[u8], offset: usize) -> Result<[u8; N], BinaryReadError> {
    let end = offset.saturating_add(N);
    if end > data.len() {
        return Err(BinaryReadError::OutOfBounds {
            offset,
            needed: N,
            len: data.len(),
        });
    }

    let mut bytes = [0u8; N];
    bytes.copy_from_slice(&data[offset..end]);
    Ok(bytes)
}

pub fn read_u16_le(data: &[u8], offset: usize) -> Result<u16, BinaryReadError> {
    Ok(u16::from_le_bytes(read_exact(data, offset)?))
}

pub fn read_i16_le(data: &[u8], offset: usize) -> Result<i16, BinaryReadError> {
    Ok(i16::from_le_bytes(read_exact(data, offset)?))
}

pub fn read_u32_le(data: &[u8], offset: usize) -> Result<u32, BinaryReadError> {
    Ok(u32::from_le_bytes(read_exact(data, offset)?))
}

pub fn read_i32_le(data: &[u8], offset: usize) -> Result<i32, BinaryReadError> {
    Ok(i32::from_le_bytes(read_exact(data, offset)?))
}

pub fn read_f32_le(data: &[u8], offset: usize) -> Result<f32, BinaryReadError> {
    Ok(f32::from_le_bytes(read_exact(data, offset)?))
}

pub fn read_c_string(
    data: &[u8],
    offset: usize,
    max_len: usize,
) -> Result<String, BinaryReadError> {
    if offset >= data.len() {
        return Err(BinaryReadError::OutOfBounds {
            offset,
            needed: 1,
            len: data.len(),
        });
    }

    let end_limit = offset.saturating_add(max_len).min(data.len());
    let rel_end = data[offset..end_limit]
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(end_limit - offset);
    Ok(String::from_utf8_lossy(&data[offset..offset + rel_end]).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_little_endian_values() {
        let data = [0x34, 0x12, 0x78, 0x56, 0x34, 0x12];
        assert_eq!(read_u16_le(&data, 0).unwrap(), 0x1234);
        assert_eq!(read_u32_le(&data, 2).unwrap(), 0x12345678);
    }

    #[test]
    fn reads_c_string_with_limit() {
        let data = b"abc\0tail";
        assert_eq!(read_c_string(data, 0, 8).unwrap(), "abc");
        assert_eq!(read_c_string(data, 0, 2).unwrap(), "ab");
    }
}
