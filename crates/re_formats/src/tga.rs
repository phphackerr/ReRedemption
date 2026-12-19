use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TgaError {
    #[error("TGA header is truncated")]
    TruncatedHeader,
    #[error("unsupported TGA image type {0}")]
    UnsupportedImageType(u8),
    #[error("unsupported TGA pixel depth {0}")]
    UnsupportedPixelDepth(u8),
    #[error("TGA payload is truncated")]
    TruncatedPayload,
    #[error("TGA dimensions are empty")]
    EmptyImage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TgaImage {
    pub width: u16,
    pub height: u16,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Copy)]
struct Header {
    id_len: usize,
    image_type: u8,
    width: u16,
    height: u16,
    pixel_depth: u8,
    descriptor: u8,
}

/// Whether the picture says how solid each of its pixels is.
pub fn tga_has_alpha(data: &[u8]) -> bool {
    read_header(data).is_ok_and(|header| header.pixel_depth == 32)
}

pub fn decode_tga(data: &[u8]) -> Result<TgaImage, TgaError> {
    let header = read_header(data)?;
    if header.width == 0 || header.height == 0 {
        return Err(TgaError::EmptyImage);
    }

    let pixel_count = header.width as usize * header.height as usize;
    let bytes_per_pixel = match header.pixel_depth {
        8 => 1,
        16 => 2,
        24 => 3,
        32 => 4,
        other => return Err(TgaError::UnsupportedPixelDepth(other)),
    };

    let payload_offset = 18usize
        .checked_add(header.id_len)
        .ok_or(TgaError::TruncatedPayload)?;
    if payload_offset > data.len() {
        return Err(TgaError::TruncatedPayload);
    }

    let source_rgba = match header.image_type {
        2 | 3 => decode_raw_pixels(
            &data[payload_offset..],
            pixel_count,
            bytes_per_pixel,
            header.pixel_depth,
            header.image_type,
        )?,
        10 => decode_rle_pixels(
            &data[payload_offset..],
            pixel_count,
            bytes_per_pixel,
            header.pixel_depth,
        )?,
        other => return Err(TgaError::UnsupportedImageType(other)),
    };

    Ok(TgaImage {
        width: header.width,
        height: header.height,
        rgba: orient_pixels(
            &source_rgba,
            header.width as usize,
            header.height as usize,
            (header.descriptor & 0x20) != 0,
        ),
    })
}

fn read_header(data: &[u8]) -> Result<Header, TgaError> {
    if data.len() < 18 {
        return Err(TgaError::TruncatedHeader);
    }
    Ok(Header {
        id_len: data[0] as usize,
        image_type: data[2],
        width: u16::from_le_bytes([data[12], data[13]]),
        height: u16::from_le_bytes([data[14], data[15]]),
        pixel_depth: data[16],
        descriptor: data[17],
    })
}

fn decode_raw_pixels(
    data: &[u8],
    pixel_count: usize,
    bytes_per_pixel: usize,
    pixel_depth: u8,
    image_type: u8,
) -> Result<Vec<u8>, TgaError> {
    let needed = pixel_count
        .checked_mul(bytes_per_pixel)
        .ok_or(TgaError::TruncatedPayload)?;
    if data.len() < needed {
        return Err(TgaError::TruncatedPayload);
    }

    let mut out = Vec::with_capacity(pixel_count * 4);
    for chunk in data[..needed].chunks_exact(bytes_per_pixel) {
        push_pixel_rgba(&mut out, chunk, pixel_depth, image_type)?;
    }
    Ok(out)
}

fn decode_rle_pixels(
    data: &[u8],
    pixel_count: usize,
    bytes_per_pixel: usize,
    pixel_depth: u8,
) -> Result<Vec<u8>, TgaError> {
    let mut out = Vec::with_capacity(pixel_count * 4);
    let mut cursor = 0usize;
    while out.len() / 4 < pixel_count {
        let packet = *data.get(cursor).ok_or(TgaError::TruncatedPayload)?;
        cursor += 1;
        let count = (packet & 0x7f) as usize + 1;
        if packet & 0x80 != 0 {
            let end = cursor + bytes_per_pixel;
            let pixel = data.get(cursor..end).ok_or(TgaError::TruncatedPayload)?;
            cursor = end;
            for _ in 0..count {
                push_pixel_rgba(&mut out, pixel, pixel_depth, 2)?;
            }
        } else {
            for _ in 0..count {
                let end = cursor + bytes_per_pixel;
                let pixel = data.get(cursor..end).ok_or(TgaError::TruncatedPayload)?;
                cursor = end;
                push_pixel_rgba(&mut out, pixel, pixel_depth, 2)?;
            }
        }
    }
    out.truncate(pixel_count * 4);
    Ok(out)
}

fn push_pixel_rgba(
    out: &mut Vec<u8>,
    pixel: &[u8],
    pixel_depth: u8,
    image_type: u8,
) -> Result<(), TgaError> {
    match (image_type, pixel_depth) {
        (3, 8) => {
            let gray = pixel[0];
            out.extend_from_slice(&[gray, gray, gray, 255]);
        }
        (_, 16) => {
            let value = u16::from_le_bytes([pixel[0], pixel[1]]);
            let b = ((value & 0x1f) as u8) << 3;
            let g = (((value >> 5) & 0x1f) as u8) << 3;
            let r = (((value >> 10) & 0x1f) as u8) << 3;
            let a = if value & 0x8000 != 0 { 255 } else { 255 };
            out.extend_from_slice(&[r | (r >> 5), g | (g >> 5), b | (b >> 5), a]);
        }
        (_, 24) => out.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]),
        (_, 32) => out.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]),
        (_, other) => return Err(TgaError::UnsupportedPixelDepth(other)),
    }
    Ok(())
}

fn orient_pixels(rgba: &[u8], width: usize, height: usize, top_origin: bool) -> Vec<u8> {
    if top_origin {
        return rgba.to_vec();
    }

    let row_bytes = width * 4;
    let mut out = vec![0u8; rgba.len()];
    for row in 0..height {
        let src = row * row_bytes;
        let dst = (height - 1 - row) * row_bytes;
        out[dst..dst + row_bytes].copy_from_slice(&rgba[src..src + row_bytes]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_2x1_bgr_tga() {
        let mut data = vec![0u8; 18];
        data[2] = 2;
        data[12] = 2;
        data[14] = 1;
        data[16] = 24;
        data[17] = 0x20;
        data.extend_from_slice(&[0, 0, 255, 0, 255, 0]);

        let image = decode_tga(&data).unwrap();
        assert_eq!(image.width, 2);
        assert_eq!(image.rgba, vec![255, 0, 0, 255, 0, 255, 0, 255]);
    }

    #[test]
    fn only_a_32_bit_picture_has_alpha() {
        let mut data = vec![0u8; 18];
        data[2] = 2;
        data[16] = 24;
        assert!(!tga_has_alpha(&data));
        data[16] = 32;
        assert!(tga_has_alpha(&data));
        assert!(!tga_has_alpha(&data[..10]));
    }

    #[test]
    fn flips_bottom_origin_rows() {
        let mut data = vec![0u8; 18];
        data[2] = 2;
        data[12] = 1;
        data[14] = 2;
        data[16] = 24;
        data.extend_from_slice(&[0, 0, 255, 0, 255, 0]);

        let image = decode_tga(&data).unwrap();
        assert_eq!(image.rgba, vec![0, 255, 0, 255, 255, 0, 0, 255]);
    }
}
