//! Console text, history and the input strip. Draw above modal panes.
use super::*;
pub(crate) fn build_console_overlay_vertices_with_rollover_font(
    width: u32,
    height: u32,
    frame: &ConsoleOverlayFrame,
    rollover_font: Option<&UiFont>,
    rollover_large_font: Option<&UiFont>,
    console_font: Option<&UiFont>,
    advancement_skinned: bool,
) -> Vec<ConsoleOverlayVertex> {
    let mut vertices = build_pane_vertices(
        width,
        height,
        frame,
        rollover_font,
        rollover_large_font,
        advancement_skinned,
    );
    let (width, height) = (width as f32, height as f32);
    if let Some(fps) = frame.fps {
        push_text_px(
            &mut vertices,
            width,
            height,
            (width - 100.).max(0.),
            6.,
            &format!("{fps:.0} FPS"),
            [1., 1., 1., 1.],
            2.,
        );
    }
    if !frame.active {
        return vertices;
    }
    if let (Some(skin), Some(font)) = (&frame.skin, console_font) {
        for &(rect, color) in &skin.background {
            let [x, y, w, h] = ui_screen_rect(width, height, rect);
            push_rect_px(&mut vertices, width, height, x, y, w, h, color);
        }
        let [x, y, w, h] = ui_screen_rect(width, height, skin.edit);
        let scale = height / 480.;
        let code = |ch: char| match ch {
            'А'..='я' => (ch as u32 - 0x410 + 192) as u8,
            'ё' => 184,
            'Ё' => 168,
            _ => u8::try_from(ch).unwrap_or(b'?'),
        };
        let draw = |vertices: &mut Vec<ConsoleOverlayVertex>,
                    text: &str,
                    top: f32,
                    color: [f32; 4],
                    tail: bool| {
            let mut length = 0.;
            let mut codes: Vec<_> = text.chars().map(code).collect();
            if tail {
                codes.reverse();
            }
            let mut shown: Vec<_> = codes
                .into_iter()
                .take_while(|&c| {
                    length += font.glyphs[c as usize].advance.max(0) as f32 * scale;
                    length <= w - 4. * scale
                })
                .collect();
            if tail {
                shown.reverse();
            }
            let line = RolloverOverlayFrame {
                text: shown.into_iter().map(char::from).collect(),
                color,
            };
            push_rollover_text(
                vertices,
                width,
                height,
                x + 2. * scale,
                top,
                0.,
                h,
                &line,
                font,
                scale,
                scale,
            );
        };
        draw(
            &mut vertices,
            &format!("{}_", frame.input),
            y,
            [1., 0., 0., 1.],
            true,
        );
        let mut top = y + h + 2. * scale;
        let lines: Vec<_> = frame
            .output
            .iter()
            .rev()
            .take(12)
            .flat_map(|l| {
                wrap_overlay_line(&l.text, 38)
                    .into_iter()
                    .rev()
                    .map(move |text| (l.kind, text))
            })
            .take(12)
            .collect();
        for (kind, text) in lines.into_iter().rev() {
            push_rect_px(
                &mut vertices,
                width,
                height,
                x,
                top,
                w,
                h,
                [0., 0., 0., 0.65],
            );
            draw(&mut vertices, &text, top, console_line_color(kind), false);
            top += h;
        }
        push_touch_overlay_vertices(&mut vertices, width, height, &frame.touch);
        return vertices;
    }
    let layout = console_overlay_layout(width, height, frame.output.len(), frame.ui_scale);
    push_rect_px(
        &mut vertices,
        width,
        height,
        0.0,
        0.0,
        width,
        layout.panel_height,
        [0.0, 0.0, 0.0, 0.74],
    );
    let [input_x, input_y, input_w, input_h] = layout.input_rect;
    push_rect_px(
        &mut vertices,
        width,
        height,
        input_x,
        input_y,
        input_w,
        input_h,
        [0.04, 0.055, 0.06, 0.88],
    );

    let first_line = frame.output.len().saturating_sub(layout.visible_lines);
    let mut y = layout.margin;
    for line in &frame.output[first_line..] {
        let text = truncate_console_line(&line.text, layout.max_chars);
        push_text_px(
            &mut vertices,
            width,
            height,
            layout.margin,
            y,
            &text,
            console_line_color(line.kind),
            layout.font_scale,
        );
        y += layout.line_height;
    }

    let prompt = truncate_console_line(&format!("> {}", frame.input), layout.max_chars);
    push_text_px(
        &mut vertices,
        width,
        height,
        layout.margin,
        input_y + (input_h - FONT_ROWS as f32 * layout.font_scale) * 0.5,
        &prompt,
        [0.72, 1.0, 0.78, 1.0],
        layout.font_scale,
    );
    push_touch_overlay_vertices(&mut vertices, width, height, &frame.touch);
    vertices
}
