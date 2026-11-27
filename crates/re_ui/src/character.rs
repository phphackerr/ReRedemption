//! Character pane.

use crate::*;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CharacterOverlayFrame {
    pub data: AdvancementOverlayFrame,
}

pub fn progressbar_fill_pixels(value: i32, min: i32, max: i32, width: i32) -> i32 {
    let range = max - min;
    if width <= 0 || range <= 0 {
        return 0;
    }
    let value = value.clamp(min, max);
    ((width as f32 * value as f32 / range as f32) as i32).clamp(0, width)
}
