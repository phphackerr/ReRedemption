//! Hover descriptions and their bitmap fonts/backgrounds.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RolloverOverlayFrame {
    pub text: String,
    pub color: [f32; 4],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RolloverLargeOverlayFrame {
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RolloverBitmapGlyph {
    pub advance: i32,
    pub bitmap_offset: i32,
    pub bearing_x: i32,
    pub bearing_y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RolloverBitmapFont {
    pub nominal_height: u32,
    pub bitmap_width: u32,
    pub bitmap_height: u32,
    pub glyphs: [RolloverBitmapGlyph; 256],
    pub bitmap: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RolloverTextureAsset {
    pub width: u32,
    pub height: u32,
    pub rgba_pixels: Vec<u8>,
}

impl RolloverTextureAsset {
    /// The bottom left corner of the picture, no bigger than `width` by `height`.
    pub fn bottom_left(self, width: u32, height: u32) -> Self {
        let [width, height] = [width.min(self.width), height.min(self.height)];
        let whole = (self.width * 4) as usize;
        let cut = (width * 4) as usize;
        let rows = self.rgba_pixels.chunks_exact(whole.max(4));
        let rgba_pixels = rows
            .skip((self.height - height) as usize)
            .flat_map(|row| &row[..cut])
            .copied()
            .collect();
        Self {
            width,
            height,
            rgba_pixels,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RolloverBackgroundAssets {
    pub left: RolloverTextureAsset,
    pub right: RolloverTextureAsset,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_loses_its_padding() {
        let art = RolloverTextureAsset {
            width: 3,
            height: 2,
            rgba_pixels: (0..6u8).flat_map(|pixel| [pixel; 4]).collect(),
        };
        let icon = art.clone().bottom_left(2, 1);
        assert_eq!((icon.width, icon.height), (2, 1));
        assert_eq!(icon.rgba_pixels, [3, 3, 3, 3, 4, 4, 4, 4]);
        assert_eq!(art.clone().bottom_left(8, 8), art);
    }
}
