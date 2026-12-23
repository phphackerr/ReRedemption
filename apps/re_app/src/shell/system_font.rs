//! A font of the computer the game runs on, for what is not part of the game's own look.

use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use re_ui::{RolloverBitmapFont, RolloverBitmapGlyph};
use std::path::PathBuf;

/// Where the usual fonts of each system are.
fn places() -> Vec<PathBuf> {
    if cfg!(windows) {
        let windows = std::env::var_os("SystemRoot").map_or("C:\\Windows".into(), PathBuf::from);
        ["segoeui.ttf", "tahoma.ttf", "arial.ttf"]
            .map(|name| windows.join("Fonts").join(name))
            .to_vec()
    } else {
        [
            "/system/fonts/Roboto-Regular.ttf",
            "/system/fonts/NotoSans-Regular.ttf",
            "/system/fonts/DroidSans.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/System/Library/Fonts/Supplemental/Arial.ttf",
        ]
        .map(PathBuf::from)
        .to_vec()
    }
}

/// The letter that the game's fonts have under a number.
fn letter(code: u8) -> Option<char> {
    match code {
        b' '..=b'~' => Some(code.into()),
        0xa8 => Some('Ё'),
        0xb8 => Some('ё'),
        0xc0.. => char::from_u32(0x410 + u32::from(code - 0xc0)),
        _ => None,
    }
}

/// The Latin and Russian letters, digits and signs of the system's font, `size` pixels large.
pub(crate) fn system_font(size: u32) -> Option<RolloverBitmapFont> {
    places().into_iter().find_map(|place| {
        let font = FontVec::try_from_vec(std::fs::read(place).ok()?).ok()?;
        rasterize(&font, size)
    })
}

fn rasterize(font: &FontVec, size: u32) -> Option<RolloverBitmapFont> {
    // The size of letters is told by the square they are drawn in, not by the line's height.
    let height = font.height_unscaled() / font.units_per_em()? * size as f32;
    let font = font.as_scaled(PxScale::from(height));
    let mut glyphs = [RolloverBitmapGlyph {
        bitmap_offset: -1,
        ..Default::default()
    }; 256];
    // The letters stand one above another in a bitmap as wide as the widest.
    let drawn: Vec<_> = (0..=u8::MAX)
        .filter_map(|code| Some((code, letter(code)?)))
        .map(|(code, letter)| {
            let id = font.glyph_id(letter);
            glyphs[usize::from(code)].advance = font.h_advance(id).round() as i32;
            (code, font.outline_glyph(id.with_scale(height)))
        })
        .filter_map(|(code, outline)| Some((code, outline?)))
        .collect();
    let widths = drawn.iter().map(|(_, one)| one.px_bounds().width() as u32);
    let width = widths.max()?;
    let mut bitmap = Vec::new();
    for (code, outline) in drawn {
        let bounds = outline.px_bounds();
        let (w, h) = (bounds.width() as u32, bounds.height() as u32);
        let offset = bitmap.len();
        bitmap.resize(offset + (width * h) as usize, 0);
        // The lowest row goes first.
        outline.draw(|x, y, coverage| {
            let place = offset + ((h - 1 - y) * width + x) as usize;
            bitmap[place] = (coverage.clamp(0., 1.) * 255.).round() as u8;
        });
        let glyph = &mut glyphs[usize::from(code)];
        glyph.bitmap_offset = offset as i32;
        glyph.bearing_x = bounds.min.x as i32;
        // From the line the letters stand on up to the lowest row.
        glyph.bearing_y = -bounds.max.y as i32;
        glyph.width = w as i32;
        glyph.height = h as i32;
    }
    Some(RolloverBitmapFont {
        nominal_height: font.height().ceil() as u32,
        bitmap_width: width,
        bitmap_height: bitmap.len() as u32 / width,
        glyphs,
        bitmap,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn the_system_has_letters_of_the_size_asked_for() {
        let font = system_font(20).unwrap();
        let glyph = |ch: u8| font.glyphs[usize::from(ch)];
        assert!((13..=16).contains(&glyph(b'H').height));
        assert_eq!(glyph(b'H').bearing_y, 0);
        assert!(glyph(b'g').bearing_y < 0);
        assert!(glyph(b' ').advance > 0 && glyph(b' ').bitmap_offset < 0);
        assert!(glyph(0xdf).height > 0 && glyph(b'\n').height == 0);
        // Numbers do not move as they change.
        assert_eq!(glyph(b'1').advance, glyph(b'8').advance);
        let i = glyph(b'I');
        let middle = i.bitmap_offset + i.height / 2 * font.bitmap_width as i32;
        let row = &font.bitmap[middle as usize..][..i.width as usize];
        assert!(row.iter().any(|&texel| texel > 128));
    }
}
