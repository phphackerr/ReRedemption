//! Rollover description drawing.

use super::*;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct RolloverTextureVertex {
    pub(crate) position: [f32; 2],
    pub(crate) uv: [f32; 2],
    /// How opaque the texture is drawn.
    pub(crate) alpha: f32,
}

#[derive(Debug)]
pub(crate) struct RolloverGpuTexture {
    pub(crate) _texture: wgpu::Texture,
    pub(crate) bind_group: wgpu::BindGroup,
}

pub(crate) fn upload_rollover_texture(
    device: &wgpu::Device,
    queue: &crate::FrameQueue,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    label: &str,
    asset: &RolloverTextureAsset,
) -> Option<RolloverGpuTexture> {
    if asset.width == 0
        || asset.height == 0
        || asset.rgba_pixels.len() != asset.width as usize * asset.height as usize * 4
    {
        return None;
    }
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: asset.width,
            height: asset.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &asset.rgba_pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(asset.width * 4),
            rows_per_image: Some(asset.height),
        },
        wgpu::Extent3d {
            width: asset.width,
            height: asset.height,
            depth_or_array_layers: 1,
        },
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    Some(RolloverGpuTexture {
        _texture: texture,
        bind_group,
    })
}

pub(crate) fn build_rollover_background_vertices(
    width: u32,
    height: u32,
    alpha: f32,
) -> Vec<RolloverTextureVertex> {
    let width = width as f32;
    let height = height as f32;
    let mut vertices = Vec::with_capacity(12);
    push_faded_textured_rect_px(
        &mut vertices,
        width,
        height,
        ui_screen_rect(width, height, [160.0, 93.0, 256.0, 42.0]),
        [0.0, 0.0, 1.0, 42.0 / 64.0],
        alpha,
    );
    push_faded_textured_rect_px(
        &mut vertices,
        width,
        height,
        ui_screen_rect(width, height, [416.0, 93.0, 57.0, 42.0]),
        [0.0, 0.0, 57.0 / 64.0, 42.0 / 64.0],
        alpha,
    );
    vertices
}

pub(crate) fn build_rollover_large_background_vertices(
    width: u32,
    height: u32,
    alpha: f32,
) -> Vec<RolloverTextureVertex> {
    let width = width as f32;
    let height = height as f32;
    let mut vertices = Vec::with_capacity(12);
    push_faded_textured_rect_px(
        &mut vertices,
        width,
        height,
        ui_screen_rect(width, height, [160.0, 2.0, 256.0, 88.0]),
        [0.0, 0.0, 1.0, 88.0 / 128.0],
        alpha,
    );
    push_faded_textured_rect_px(
        &mut vertices,
        width,
        height,
        ui_screen_rect(width, height, [416.0, 2.0, 64.0, 88.0]),
        [0.0, 0.0, 1.0, 88.0 / 128.0],
        alpha,
    );
    vertices
}

/// A `shift` on the UI canvas as one of the screen's own coordinates.
pub(crate) fn rollover_shift_ndc(width: f32, height: f32, shift: [f32; 2]) -> [f32; 2] {
    let scale = height.max(1.0) / 480.0 * 2.0;
    [
        shift[0] * scale / width.max(1.0),
        shift[1] * scale / height.max(1.0),
    ]
}

/// Moves `vertices` over the UI canvas, right and up.
fn shift_vertices(vertices: &mut [ConsoleOverlayVertex], width: f32, height: f32, shift: [f32; 2]) {
    let [right, up] = rollover_shift_ndc(width, height, shift);
    for vertex in vertices {
        vertex.position[0] += right;
        vertex.position[1] += up;
    }
}

/// The foot and the top of what `vertices` draw.
fn vertical_span(vertices: &[ConsoleOverlayVertex]) -> Option<[f32; 2]> {
    let heights = || vertices.iter().map(|vertex| vertex.position[1]);
    let foot = heights().reduce(f32::min)?;
    Some([foot, heights().reduce(f32::max)?])
}

/// The description boxes for what is under the pointer.
fn push_rollover_boxes(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    frame: &ConsoleOverlayFrame,
    rollover_font: Option<&UiFont>,
    rollover_large_font: Option<&UiFont>,
) {
    let mut large = Vec::new();
    if let Some(description) = frame.rollover_large.as_ref() {
        push_rollover_large_overlay_vertices(
            &mut large,
            width,
            height,
            description,
            rollover_large_font,
        );
        fade_vertices(&mut large, frame.rollover_large_faded);
    }
    let mut small = Vec::new();
    if let Some(rollover) = frame.rollover.as_ref() {
        push_rollover_overlay_vertices(&mut small, width, height, rollover, rollover_font);
        fade_vertices(&mut small, frame.rollover_faded);
    }
    let Some(shift) = frame.rollover_shift else {
        vertices.extend(large);
        vertices.extend(small);
        return;
    };
    // Without their boxes the two lie close together, and wholly on the screen.
    const GAP: f32 = 2.0;
    // The screen's own coordinates go from -1 to 1 over the 480 units of its height.
    let in_units = 2.0 / 480.0;
    if let Some(([foot, _], [_, top])) = vertical_span(&small).zip(vertical_span(&large)) {
        let up = (foot - top) / in_units - GAP;
        shift_vertices(&mut large, width, height, [0.0, up]);
    }
    let mut words = large;
    words.extend(small);
    shift_vertices(&mut words, width, height, shift);
    if let Some([foot, _]) = vertical_span(&words) {
        let below = (-1.0 - foot) / in_units + GAP;
        shift_vertices(&mut words, width, height, [0.0, below.max(0.0)]);
    }
    // A shadow lets them be read over a bright floor.
    const SHADE: f32 = 1.0;
    let mut shade = words.clone();
    for vertex in &mut shade {
        vertex.color = [0.0, 0.0, 0.0, vertex.color[3] * 0.8];
    }
    shift_vertices(&mut shade, width, height, [SHADE, -SHADE]);
    vertices.extend(shade);
    vertices.extend(words);
}

pub(crate) fn build_pane_vertices(
    width: u32,
    height: u32,
    frame: &ConsoleOverlayFrame,
    rollover_font: Option<&UiFont>,
    rollover_large_font: Option<&UiFont>,
    advancement_skinned: bool,
) -> Vec<ConsoleOverlayVertex> {
    let width = width as f32;
    let height = height as f32;
    let mut vertices = Vec::new();

    if let Some(advancement) = frame.advancement.as_ref() {
        push_advancement_overlay_vertices(
            &mut vertices,
            width,
            height,
            advancement,
            frame.ui_scale,
            advancement_skinned,
            advancement_skinned.then_some(rollover_large_font).flatten(),
        );
        if let Some(rollover) = frame.rollover.as_ref() {
            let start = vertices.len();
            push_rollover_overlay_vertices(&mut vertices, width, height, rollover, rollover_font);
            fade_vertices(&mut vertices[start..], frame.rollover_faded);
        }
        return vertices;
    }
    let pane_height = frame.pane_height(height as u32) as f32;
    let pane_scale = frame.ui_scale.map(|scale| scale * pane_height / height);
    if let Some(character) = frame.character.as_ref() {
        push_advancement_overlay_vertices(
            &mut vertices,
            width,
            pane_height,
            &character.data,
            pane_scale,
            advancement_skinned,
            advancement_skinned.then_some(rollover_large_font).flatten(),
        );
    }
    if let Some(discipline) = frame.discipline.as_ref() {
        push_discipline_overlay_vertices(
            &mut vertices,
            width,
            pane_height,
            discipline,
            pane_scale,
            advancement_skinned.then_some(rollover_large_font).flatten(),
        );
    }

    let mut side_pane_visible = false;
    if let Some(quest) = frame.quest.as_ref() {
        push_quest_overlay_vertices(
            &mut vertices,
            width,
            pane_height,
            quest,
            pane_scale,
            rollover_large_font,
        );
        side_pane_visible = true;
    }

    if let Some(inventory) = frame.inventory.as_ref() {
        push_inventory_overlay_vertices(
            &mut vertices,
            width,
            pane_height,
            inventory,
            pane_scale,
            rollover_large_font,
        );
        side_pane_visible = true;
    }
    for vertex in &mut vertices {
        vertex.position = from_pane_height(vertex.position, pane_height, height);
    }
    if side_pane_visible {
        // What is under the pointer is described over the panes too.
        push_rollover_boxes(
            &mut vertices,
            width,
            height,
            frame,
            rollover_font,
            rollover_large_font,
        );
        return vertices;
    }

    // The conversation's text needs its layout and font: the pipeline draws it.
    if frame.conversation.is_some() {
        return vertices;
    }

    if let Some(map) = frame.map.as_ref() {
        if let (Some(text), Some(rect)) = (map.hover_text.as_deref(), map.plan.locations_text_rect)
        {
            push_advancement_textbox(
                &mut vertices,
                width,
                height,
                [
                    rect[0] as f32,
                    rect[1] as f32,
                    rect[2] as f32,
                    rect[3] as f32,
                ],
                text,
                [1.0, 1.0, 1.0, 1.0],
                rollover_font,
                (CONSOLE_FONT_SCALE * height / 480.0).max(1.0),
            );
        }
        return vertices;
    }

    if !frame.active {
        push_rollover_boxes(
            &mut vertices,
            width,
            height,
            frame,
            rollover_font,
            rollover_large_font,
        );
        return vertices;
    }

    vertices
}

/// Where on a screen `height` high a vertex goes that was laid out for one `pane_height` high
/// with the same top.
pub(crate) fn from_pane_height([x, y]: [f32; 2], pane_height: f32, height: f32) -> [f32; 2] {
    [x, 1.0 - (1.0 - y) * pane_height / height]
}

/// Takes `faded` (0 to 1) of the opacity off `vertices`.
fn fade_vertices(vertices: &mut [ConsoleOverlayVertex], faded: f32) {
    let shown = 1.0 - faded.clamp(0.0, 1.0);
    for vertex in vertices {
        vertex.color[3] *= shown;
    }
}

pub(crate) fn push_rollover_overlay_vertices(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    frame: &RolloverOverlayFrame,
    font: Option<&UiFont>,
) {
    // Ui/descSmall.nui places a 313x42 textbox at (160,93) of the 640x480 UI canvas. UI
    // positions count up from the bottom of the screen, which puts the box over the status
    // bar's message pane, where the hovered thing's name is shown.
    let [x, y, box_w, box_h] = ui_screen_rect(width, height, [160.0, 93.0, 313.0, 42.0]);
    let scale = box_h / 42.0;
    let (sx, sy) = (scale, scale);
    if let Some(font) = font {
        push_rollover_text(
            vertices, width, height, x, y, box_w, box_h, frame, font, sx, sy,
        );
    } else {
        let font_scale = (2.0 * sx.min(sy)).max(1.0);
        let text_width = frame.text.chars().count() as f32 * GLYPH_ADVANCE * font_scale;
        push_text_px(
            vertices,
            width,
            height,
            x + ((box_w - text_width) * 0.5).max(0.0),
            y + (box_h - FONT_ROWS as f32 * font_scale) * 0.5,
            &frame.text,
            frame.color,
            font_scale,
        );
    }
}

/// The lines `entries` take in the large description box, each with how far its top is below
/// the top of the box. Entries are word wrapped, and together they sit in the middle of it.
pub(crate) fn rollover_large_lines(
    entries: &[String],
    font: &RolloverBitmapFont,
) -> Vec<(String, i32)> {
    const BOX: [i32; 2] = [320, 88];
    const SPACING: i32 = 2;
    let line_height = font.nominal_height as i32;
    let entries = entries
        .iter()
        .map(|entry| re_ui::message_log_wrap(entry, BOX[0], font))
        .collect::<Vec<_>>();
    let line_count = entries.iter().map(Vec::len).sum::<usize>() as i32;
    let total = line_count * line_height + (entries.len() as i32 - 1).max(0) * SPACING;
    let mut top = (BOX[1] - total) / 2;
    let mut lines = Vec::new();
    for entry in entries {
        for text in entry {
            if top + line_height > 0 && top < BOX[1] {
                lines.push((text, top));
            }
            top += line_height;
        }
        top += SPACING;
    }
    lines
}

pub(crate) fn push_rollover_large_overlay_vertices(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    frame: &RolloverLargeOverlayFrame,
    font: Option<&UiFont>,
) {
    if frame.lines.is_empty() {
        return;
    }
    // The large description sits at (160,2), 320x88, just above the bottom screen edge.
    let [x, y, box_w, box_h] = ui_screen_rect(width, height, [160.0, 2.0, 320.0, 88.0]);
    let scale = box_h / 88.0;
    let (sx, sy) = (scale, scale);
    if let Some(font) = font {
        let line_h = font.nominal_height as f32 * sy;
        for (text, line_y) in rollover_large_lines(&frame.lines, font) {
            let line = RolloverOverlayFrame {
                text,
                color: [1.0, 1.0, 1.0, 1.0],
            };
            let line_y = y + line_y as f32 * sy;
            push_rollover_text(
                vertices, width, height, x, line_y, box_w, line_h, &line, font, sx, sy,
            );
        }
    } else {
        let font_scale = sx.min(sy).max(1.0);
        let line_h = FONT_ROWS as f32 * font_scale;
        let spacing = 2.0 * sy;
        let count = frame.lines.len().min(8) as f32;
        let total_h = count * line_h + (count - 1.0).max(0.0) * spacing;
        let mut line_y = y + (box_h - total_h).max(0.0);
        for text in frame.lines.iter().take(8) {
            let text_width = text.chars().count() as f32 * GLYPH_ADVANCE * font_scale;
            push_text_px(
                vertices,
                width,
                height,
                x + ((box_w - text_width) * 0.5).max(0.0),
                line_y,
                text,
                [1.0, 1.0, 1.0, 1.0],
                font_scale,
            );
            line_y += line_h + spacing;
        }
    }
}

#[allow(clippy::too_many_arguments)]
/// How wide a line of `text` is before it is scaled.
pub(crate) fn rollover_text_width(font: &UiFont, text: &str) -> f32 {
    text.chars()
        .map(|ch| u8::try_from(u32::from(ch)).unwrap_or(b'?'))
        .map(|code| font.glyphs[usize::from(code)].advance.max(0))
        .sum::<i32>() as f32
}

pub(crate) fn push_rollover_text(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    surface_width: f32,
    surface_height: f32,
    box_x: f32,
    box_y: f32,
    box_w: f32,
    box_h: f32,
    frame: &RolloverOverlayFrame,
    font: &UiFont,
    sx: f32,
    sy: f32,
) {
    if font.bitmap_width == 0 || font.bitmap_height == 0 {
        return;
    }
    let lines = frame.text.split('\n').collect::<Vec<_>>();
    if lines.len() > 1 {
        let line_height = font.nominal_height.max(1) as f32 * sy;
        let total_height = line_height * lines.len() as f32;
        let first_y = box_y + ((box_h - total_height) * 0.5).max(0.0);
        for (index, text) in lines.into_iter().enumerate() {
            let line = RolloverOverlayFrame {
                text: text.to_owned(),
                color: frame.color,
            };
            push_rollover_text(
                vertices,
                surface_width,
                surface_height,
                box_x,
                first_y + index as f32 * line_height,
                box_w,
                line_height,
                &line,
                font,
                sx,
                sy,
            );
        }
        return;
    }
    let codes = frame
        .text
        .chars()
        .map(|ch| u32::from(ch).try_into().unwrap_or(b'?'))
        .collect::<Vec<u8>>();
    let authored_width = codes
        .iter()
        .map(|code| font.glyphs[*code as usize].advance.max(0))
        .sum::<i32>() as f32;
    let mut cursor_x = box_x + ((box_w - authored_width * sx) * 0.5).max(0.0);
    let line_y = box_y + (box_h - font.nominal_height as f32 * sy) * 0.5;
    // A glyph's vertical bearing counts up from the baseline to its bottom row, so glyphs
    // that hang below the line have negative bearings. The baseline sits that deepest
    // descent above the bottom of the line.
    let descent = font_descent(font);
    let baseline_from_top = font.nominal_height as f32 - descent as f32;
    let pad = GLYPH_PAD as f32;

    for code in codes {
        let glyph = font.glyphs[code as usize];
        if glyph.bitmap_offset >= 0 && glyph.width > 0 && glyph.height > 0 {
            // The glyph is drawn from the atlas with its transparent border, so its edge
            // pixels fade into what lies behind when the text is scaled.
            let glyph_top = baseline_from_top - (glyph.bearing_y + glyph.height) as f32;
            push_glyph_rect_px(
                vertices,
                surface_width,
                surface_height,
                [
                    cursor_x + (glyph.bearing_x as f32 - pad) * sx,
                    line_y + (glyph_top - pad) * sy,
                    (glyph.width as f32 + 2.0 * pad) * sx,
                    (glyph.height as f32 + 2.0 * pad) * sy,
                ],
                font.glyph_uv[code as usize],
                frame.color,
            );
        }
        cursor_x += glyph.advance.max(0) as f32 * sx;
    }
}

/// How far the font's lowest glyph reaches below the baseline, in font pixels.
pub(crate) fn font_descent(font: &RolloverBitmapFont) -> i32 {
    font.glyphs
        .iter()
        .filter(|glyph| glyph.width > 0 && glyph.height > 0 && glyph.bitmap_offset >= 0)
        .map(|glyph| -glyph.bearing_y)
        .max()
        .unwrap_or(0)
        .max(0)
}

/// Draws a scene title centred across the 640x480 UI canvas. Its two-line text box starts
/// 400 units up from the bottom of the canvas and the title fills the first line.
pub(crate) fn push_scene_title_vertices(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    frame: &SceneTitleOverlayFrame,
    font: &UiFont,
) {
    let text_width = frame
        .text
        .chars()
        .map(|ch| {
            let code: u8 = u32::from(ch).try_into().unwrap_or(b'?');
            font.glyphs[code as usize].advance.max(0)
        })
        .sum::<i32>()
        .min(640) as f32;
    let line_height = font.nominal_height.max(1) as f32;
    let [x, y, box_w, box_h] = ui_screen_rect(
        width,
        height,
        [
            (640.0 - text_width) * 0.5,
            400.0,
            text_width,
            line_height * 2.0,
        ],
    );
    let scale = box_h / (line_height * 2.0);
    let line = RolloverOverlayFrame {
        text: frame.text.clone(),
        color: [1.0, 1.0, 1.0, frame.alpha.clamp(0.0, 1.0)],
    };
    push_rollover_text(
        vertices,
        width,
        height,
        x,
        y,
        box_w,
        box_h * 0.5,
        &line,
        font,
        scale,
        scale,
    );
}

/// Draws the words a lost game ends with, line under line from the top of their box.
pub(crate) fn push_game_over_vertices(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    frame: &GameOverOverlayFrame,
    font: &UiFont,
) {
    let line_height = font.nominal_height.max(1) as f32;
    let box_height = line_height * frame.room.max(1) as f32;
    let [left, bottom] = frame.place;
    let [x, y, _, box_h] = ui_screen_rect(width, height, [left, bottom, 640.0 - left, box_height]);
    let scale = box_h / box_height;
    for (index, text) in frame.lines.iter().take(frame.room).enumerate() {
        let line = RolloverOverlayFrame {
            text: text.clone(),
            color: [1.0, 1.0, 1.0, frame.alpha.clamp(0.0, 1.0)],
        };
        push_rollover_text(
            vertices,
            width,
            height,
            x,
            y + index as f32 * line_height * scale,
            0.0,
            line_height * scale,
            &line,
            font,
            scale,
            scale,
        );
    }
}

impl UiOverlayPipeline {
    pub fn set_rollover_font(&mut self, font: Option<RolloverBitmapFont>) {
        self.rollover_font = font.map(UiFont::new);
        self.rebuild_glyph_atlas();
    }

    pub fn set_scene_title_font(&mut self, font: Option<RolloverBitmapFont>) {
        self.scene_title_font = font.map(UiFont::new);
        self.rebuild_glyph_atlas();
    }

    pub fn set_rollover_large_font(&mut self, font: Option<RolloverBitmapFont>) {
        self.rollover_large_font = font.map(UiFont::new);
        self.rebuild_glyph_atlas();
    }

    pub fn set_game_over_font(&mut self, font: Option<RolloverBitmapFont>) {
        self.game_over_font = font.map(UiFont::new);
        self.rebuild_glyph_atlas();
    }

    pub fn set_status_bar_font(&mut self, font: Option<RolloverBitmapFont>) {
        self.status_bar_font = font.map(UiFont::new);
        self.rebuild_glyph_atlas();
    }

    /// The font for how the game runs, drawn in the size it has.
    pub fn set_performance_font(&mut self, font: Option<RolloverBitmapFont>) {
        self.performance_font = font.map(UiFont::new);
        self.rebuild_glyph_atlas();
    }

    /// The font of the console for the fingers, drawn in the size it has.
    pub fn set_console_letters(&mut self, font: Option<RolloverBitmapFont>) {
        self.console_letters = font.map(UiFont::new);
        self.rebuild_glyph_atlas();
    }

    /// Packs the fonts' glyphs anew; the atlas goes to the GPU with the next frame.
    fn rebuild_glyph_atlas(&mut self) {
        let mut fonts = [
            self.rollover_font.as_mut(),
            self.rollover_large_font.as_mut(),
            self.scene_title_font.as_mut(),
            self.game_over_font.as_mut(),
            self.status_bar_font.as_mut(),
            self.performance_font.as_mut(),
            self.console_letters.as_mut(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
        self.pending_glyph_atlas = Some(build_glyph_atlas(&mut fonts));
    }

    pub fn set_rollover_backgrounds(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        assets: Option<&RolloverBackgroundAssets>,
    ) {
        self.rollover_backgrounds = assets.and_then(|assets| {
            Some([
                upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption descSmall01",
                    &assets.left,
                )?,
                upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption descSmall02",
                    &assets.right,
                )?,
            ])
        });
    }

    pub fn set_rollover_large_backgrounds(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        assets: Option<&RolloverBackgroundAssets>,
    ) {
        self.rollover_large_backgrounds = assets.and_then(|assets| {
            Some([
                upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption descLargeSP01",
                    &assets.left,
                )?,
                upload_rollover_texture(
                    device,
                    queue,
                    &self.rollover_texture_bind_group_layout,
                    &self.rollover_sampler,
                    "ReRedemption descLargeSP02",
                    &assets.right,
                )?,
            ])
        });
    }
}
