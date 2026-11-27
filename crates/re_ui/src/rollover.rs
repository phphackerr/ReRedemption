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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RolloverBackgroundAssets {
    pub left: RolloverTextureAsset,
    pub right: RolloverTextureAsset,
}
