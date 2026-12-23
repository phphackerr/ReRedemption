//! How the game runs, told in an upper corner of the screen.

use super::*;

/// The rows on a dark plate, their cells one under another.
pub(crate) fn push_performance(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    frame: &PerformanceOverlayFrame,
    font: Option<&UiFont>,
) {
    if frame.rows.is_empty() {
        return;
    }
    // Without a font of the system the console's letters of dots do.
    let dot = (frame.letter_size / 9.).round().max(1.);
    let line_height = match font {
        Some(font) => font.nominal_height as f32,
        None => (FONT_ROWS + 3) as f32 * dot,
    };
    let text_width = |text: &str| match font {
        Some(font) => {
            let advance = |byte| font.glyphs[usize::from(byte)].advance as f32;
            text.bytes().map(advance).sum()
        }
        None => text.chars().count() as f32 * GLYPH_ADVANCE * dot,
    };
    // A column keeps the width of what it usually has at most, so that it stands still.
    let mut columns: Vec<f32> = frame.widest.iter().map(|text| text_width(text)).collect();
    for row in &frame.rows {
        for (index, cell) in row.iter().enumerate() {
            let wide = text_width(cell);
            match columns.get_mut(index) {
                Some(column) => *column = column.max(wide),
                None => columns.push(wide),
            }
        }
    }
    let gap = frame.letter_size.round();
    let (inside_x, inside_y) = ((gap / 2.).round(), (gap / 5.).round());
    let w = columns.iter().sum::<f32>() + gap * (columns.len() - 1) as f32 + 2. * inside_x;
    let h = line_height * frame.rows.len() as f32 + 2. * inside_y;
    let left = if frame.left {
        inside_x
    } else {
        (width - w - inside_x).max(0.)
    };
    let top = frame.below + inside_x;
    push_rect_px(vertices, width, height, left, top, w, h, [0., 0., 0., 0.5]);
    for (line, row) in frame.rows.iter().enumerate() {
        let y = top + inside_y + line as f32 * line_height;
        let mut x = left + inside_x;
        for (cell, column) in row.iter().zip(&columns) {
            match font {
                Some(font) => {
                    let text = RolloverOverlayFrame {
                        text: cell.clone(),
                        color: [1.; 4],
                    };
                    let cell_width = text_width(cell);
                    push_rollover_text(
                        vertices,
                        width,
                        height,
                        x,
                        y,
                        cell_width,
                        line_height,
                        &text,
                        font,
                        1.,
                        1.,
                    );
                }
                None => push_text_px(vertices, width, height, x, y, cell, [1.; 4], dot),
            }
            x += column + gap;
        }
    }
}
