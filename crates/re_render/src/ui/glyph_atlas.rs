//! The UI's glyph atlas: every bitmap font's glyphs packed into one coverage texture, so text is
//! drawn as filtered quads that stay smooth when the UI is stretched to the window.

use super::*;

/// Transparent texels kept around every glyph. Glyph quads reach this far past the glyph, so
/// filtering fades its edge pixels out instead of cutting them off.
pub(crate) const GLYPH_PAD: u32 = 1;

/// Width of the atlas texture, in texels.
const ATLAS_WIDTH: u32 = 512;

/// A bitmap font with the place of each of its glyphs in the glyph atlas.
#[derive(Debug, Clone)]
pub struct UiFont {
    font: RolloverBitmapFont,
    /// Texture coordinates `[left, top, right, bottom]` of each glyph's padded cell.
    pub(crate) glyph_uv: Vec<[f32; 4]>,
}

impl UiFont {
    pub fn new(font: RolloverBitmapFont) -> Self {
        Self {
            font,
            glyph_uv: vec![[0.0; 4]; 256],
        }
    }
}

impl std::ops::Deref for UiFont {
    type Target = RolloverBitmapFont;

    fn deref(&self) -> &RolloverBitmapFont {
        &self.font
    }
}

/// Coverage texels of the glyph atlas, one byte each, top row first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GlyphAtlas {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) texels: Vec<u8>,
}

/// Packs the glyphs of `fonts` into one atlas and records where each glyph went.
pub(crate) fn build_glyph_atlas(fonts: &mut [&mut UiFont]) -> GlyphAtlas {
    // Lay the padded glyph cells out in rows, one spare texel between cells so filtering at a
    // cell's edge never reaches its neighbour.
    let mut places = Vec::new();
    let (mut x, mut y, mut row_height) = (1u32, 1u32, 0u32);
    for (font_index, font) in fonts.iter().enumerate() {
        for code in 0..256 {
            let Some((width, height)) = drawn_glyph_size(font, code) else {
                continue;
            };
            let cell = [width + 2 * GLYPH_PAD, height + 2 * GLYPH_PAD];
            if x + cell[0] + 1 > ATLAS_WIDTH {
                x = 1;
                y += row_height + 1;
                row_height = 0;
            }
            places.push((font_index, code, [x, y], cell));
            x += cell[0] + 1;
            row_height = row_height.max(cell[1]);
        }
    }
    let height = (y + row_height + 1).max(1);
    let mut atlas = GlyphAtlas {
        width: ATLAS_WIDTH,
        height,
        texels: vec![0; (ATLAS_WIDTH * height) as usize],
    };
    for font in fonts.iter_mut() {
        font.glyph_uv.iter_mut().for_each(|uv| *uv = [0.0; 4]);
    }
    for (font_index, code, [cell_x, cell_y], [cell_w, cell_h]) in places {
        let font = &mut fonts[font_index];
        let glyph = font.glyphs[code];
        let stride = font.bitmap_width as usize;
        let (width, height) = (glyph.width as usize, glyph.height as usize);
        // Font bitmaps keep a glyph's bottom row first; the atlas keeps the top row first.
        for row in 0..height {
            let source = glyph.bitmap_offset as usize + row * stride;
            let target_y = (cell_y + GLYPH_PAD) as usize + (height - 1 - row);
            let target = target_y * ATLAS_WIDTH as usize + (cell_x + GLYPH_PAD) as usize;
            for column in 0..width {
                atlas.texels[target + column] =
                    font.bitmap.get(source + column).copied().unwrap_or(0);
            }
        }
        let (atlas_w, atlas_h) = (ATLAS_WIDTH as f32, atlas.height as f32);
        font.glyph_uv[code] = [
            cell_x as f32 / atlas_w,
            cell_y as f32 / atlas_h,
            (cell_x + cell_w) as f32 / atlas_w,
            (cell_y + cell_h) as f32 / atlas_h,
        ];
    }
    atlas
}

/// Size of a glyph that has pixels to draw.
fn drawn_glyph_size(font: &RolloverBitmapFont, code: usize) -> Option<(u32, u32)> {
    let glyph = font.glyphs[code];
    let fits = (glyph.width as u32) + 2 * GLYPH_PAD + 2 <= ATLAS_WIDTH;
    (glyph.bitmap_offset >= 0 && glyph.width > 0 && glyph.height > 0 && fits)
        .then_some((glyph.width as u32, glyph.height as u32))
}
