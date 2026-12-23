//! Drawing what stands on the screen for the fingers.

use super::*;

/// How wide an edge fades out, in pixels.
const SOFT_EDGE: f32 = 1.4;

/// The pictures the buttons wear over the world, beside the bar's own.
#[derive(Debug, Default)]
pub(crate) struct TouchPass {
    pub(crate) strike: Option<RolloverGpuTexture>,
    pub(crate) take: Option<RolloverGpuTexture>,
    pub(crate) talk: Option<RolloverGpuTexture>,
    pub(crate) pointer: Option<RolloverGpuTexture>,
    shapes: GrownBuffer,
    pictures: GrownBuffer,
    /// How many of the shapes' vertices go under the pictures.
    under: u32,
    sources: Vec<PictureTexture>,
    /// The strip of heads is drawn for the pictures.
    pub(crate) heads: bool,
}

/// Where a picture's texture is kept.
#[derive(Debug)]
enum PictureTexture {
    Art(TouchArt),
    Discipline(String),
    Item(String),
    Heads,
}

/// A vertex buffer that grows with what is put into it.
#[derive(Debug, Default)]
struct GrownBuffer {
    buffer: Option<(wgpu::Buffer, usize)>,
    count: u32,
}

impl GrownBuffer {
    fn fill<Vertex: bytemuck::Pod>(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        vertices: &[Vertex],
    ) {
        self.count = vertices.len() as u32;
        if vertices.is_empty() {
            return;
        }
        if self
            .buffer
            .as_ref()
            .is_none_or(|(_, room)| *room < vertices.len())
        {
            let room = vertices.len().next_power_of_two();
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ReRedemption touch vertices"),
                size: (room * std::mem::size_of::<Vertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.buffer = Some((buffer, room));
        }
        if let Some((buffer, _)) = &self.buffer {
            queue.write_buffer(buffer, 0, bytemuck::cast_slice(vertices));
        }
    }
}

/// A band between two closed lines of as many points, the first `from` opaque and the second
/// `to`.
fn push_band(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    screen: [f32; 2],
    lines: [&[[f32; 2]]; 2],
    color: [f32; 4],
    [from, to]: [f32; 2],
) {
    let vertex = |[x, y]: [f32; 2], part: f32| ConsoleOverlayVertex {
        position: [x_to_ndc(x, screen[0]), y_to_ndc(y, screen[1])],
        color: [color[0], color[1], color[2], color[3] * part],
        uv: SOLID_UV,
    };
    let count = lines[0].len();
    for index in 0..count {
        let next = (index + 1) % count;
        let [a, b] = [lines[0][index], lines[0][next]].map(|point| vertex(point, from));
        let [c, d] = [lines[1][index], lines[1][next]].map(|point| vertex(point, to));
        vertices.extend_from_slice(&[a, b, c, b, d, c]);
    }
}

/// The outline of a rectangle with rounded corners, `out` pixels outside of it.
fn plate_line([x, y, width, height]: [f32; 4], corner: f32, out: f32) -> Vec<[f32; 2]> {
    const STEPS: usize = 7;
    let corner = corner.clamp(0.0, width.min(height) * 0.5);
    let radius = (corner + out).max(0.0);
    let middles = [
        [x + width - corner, y + corner],
        [x + corner, y + corner],
        [x + corner, y + height - corner],
        [x + width - corner, y + height - corner],
    ];
    let mut line = Vec::with_capacity(4 * (STEPS + 1));
    for (quarter, [middle_x, middle_y]) in middles.into_iter().enumerate() {
        for step in 0..=STEPS {
            let turn = (quarter as f32 + step as f32 / STEPS as f32) * std::f32::consts::FRAC_PI_2;
            line.push([
                middle_x + turn.cos() * radius,
                middle_y - turn.sin() * radius,
            ]);
        }
    }
    line
}

pub(crate) fn push_touch_shapes(
    vertices: &mut Vec<ConsoleOverlayVertex>,
    width: f32,
    height: f32,
    shapes: &[TouchShape],
    [font, speech_font]: [Option<&UiFont>; 2],
) {
    let screen = [width, height];
    for shape in shapes {
        match shape {
            TouchShape::Ring {
                middle,
                inner,
                outer,
                color,
            } => {
                let points = ((outer * 0.9) as usize).clamp(20, 72);
                let line = |radius: f32| -> Vec<[f32; 2]> {
                    (0..points)
                        .map(|point| {
                            let turn = point as f32 / points as f32 * std::f32::consts::TAU;
                            let radius = radius.max(0.0);
                            [
                                middle[0] + turn.cos() * radius,
                                middle[1] + turn.sin() * radius,
                            ]
                        })
                        .collect()
                };
                let edge = line(*outer);
                let hole = line(*inner);
                push_band(vertices, screen, [&hole, &edge], *color, [1.0, 1.0]);
                let soft = line(outer + SOFT_EDGE);
                push_band(vertices, screen, [&edge, &soft], *color, [1.0, 0.0]);
                if *inner > SOFT_EDGE {
                    let soft = line(inner - SOFT_EDGE);
                    push_band(vertices, screen, [&hole, &soft], *color, [1.0, 0.0]);
                }
            }
            TouchShape::Plate {
                rect,
                corner,
                color,
            } => {
                let edge = plate_line(*rect, *corner, 0.0);
                let middle = [rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5];
                let inside = vec![middle; edge.len()];
                push_band(vertices, screen, [&inside, &edge], *color, [1.0, 1.0]);
                let soft = plate_line(*rect, *corner, SOFT_EDGE);
                push_band(vertices, screen, [&edge, &soft], *color, [1.0, 0.0]);
            }
            TouchShape::Stroke {
                ends: [from, to],
                width,
                color,
            } => {
                let way = [to[0] - from[0], to[1] - from[1]];
                let length = way[0].hypot(way[1]).max(0.001);
                let side = |out: f32| [-way[1] / length * out, way[0] / length * out];
                let outline = |out: f32| {
                    let [x, y] = side(out);
                    [
                        [from[0] - x, from[1] - y],
                        [to[0] - x, to[1] - y],
                        [to[0] + x, to[1] + y],
                        [from[0] + x, from[1] + y],
                    ]
                };
                let middle = [(from[0] + to[0]) * 0.5, (from[1] + to[1]) * 0.5];
                let edge = outline(width * 0.5);
                push_band(vertices, screen, [&[middle; 4], &edge], *color, [1.0; 2]);
                let soft = outline(width * 0.5 + SOFT_EDGE);
                push_band(vertices, screen, [&edge, &soft], *color, [1.0, 0.0]);
            }
            TouchShape::Text {
                rect: [x, y, w, h],
                text,
                color,
                centered,
            } => {
                let Some(font) = font else {
                    continue;
                };
                let scale = h / font.nominal_height.max(1) as f32;
                // A long line is made narrower to stay in its place.
                let long = rollover_text_width(font, text) * scale;
                let narrower = (w / long.max(1.0)).clamp(0.5, 1.0);
                let text = RolloverOverlayFrame {
                    text: text.clone(),
                    color: *color,
                };
                let across = if *centered { *w } else { 0.0 };
                push_rollover_text(
                    vertices,
                    width,
                    height,
                    *x,
                    *y,
                    across,
                    *h,
                    &text,
                    font,
                    scale * narrower,
                    scale,
                );
            }
            TouchShape::Speech {
                rect: [x, y, _, h],
                text,
                color,
            } => {
                let Some(font) = speech_font else {
                    continue;
                };
                let scale = h / font.nominal_height.max(1) as f32;
                let text = RolloverOverlayFrame {
                    text: text.clone(),
                    color: *color,
                };
                push_rollover_text(
                    vertices, width, height, *x, *y, 0.0, *h, &text, font, scale, scale,
                );
            }
        }
    }
}

/// The part of the strip of heads that shows the member at `place` of `count`.
fn head_uv(place: usize, count: usize) -> [f32; 4] {
    let across = 1.0 / TOUCH_HEADS_IN_STRIP as f32;
    let left = 0.5 + (place as f32 - count as f32 * 0.5) * across;
    [left, 0.0, left + across, 1.0]
}

/// The pixels of a strip `size` big that show the member at `place` of `count`.
fn head_cell(place: usize, count: usize, size: [u32; 2]) -> [u32; 4] {
    let [left, _, right, _] = head_uv(place, count);
    let across = |part: f32| (part.clamp(0.0, 1.0) * size[0] as f32).round() as u32;
    let [left, right] = [across(left), across(right)];
    [left, 0, right - left, size[1]]
}

impl UiOverlayPipeline {
    /// Gives the buttons over the world their pictures: to strike, to take and to talk. The
    /// last one is the pointer.
    pub fn set_touch_art(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        art: [Option<&RolloverTextureAsset>; 4],
    ) {
        let upload = |asset: Option<&RolloverTextureAsset>| {
            upload_rollover_texture(
                device,
                queue,
                &self.rollover_texture_bind_group_layout,
                &self.rollover_sampler,
                "ReRedemption touch art",
                asset?,
            )
        };
        let [strike, take, talk, pointer] = art.map(upload);
        self.touch.strike = strike;
        self.touch.take = take;
        self.touch.talk = talk;
        self.touch.pointer = pointer;
    }

    pub(crate) fn update_touch(
        &mut self,
        device: &wgpu::Device,
        queue: &crate::FrameQueue,
        width: f32,
        height: f32,
        frame: &TouchOverlayFrame,
    ) {
        let fonts = [
            self.rollover_font.as_ref(),
            self.rollover_large_font.as_ref(),
        ];
        let mut shapes = Vec::new();
        push_touch_shapes(&mut shapes, width, height, &frame.under, fonts);
        self.touch.under = shapes.len() as u32;
        push_touch_shapes(&mut shapes, width, height, &frame.over, fonts);
        self.touch.shapes.fill(device, queue, &shapes);

        let icon_sizes = self.inventory_skin.as_ref().map(|skin| &skin.icon_sizes);
        let icon_size = |name: &str| icon_sizes.and_then(|sizes| sizes.get(name).copied());
        let mut pictures = Vec::new();
        self.touch.sources.clear();
        for picture in &frame.pictures {
            let mut rect = picture.rect;
            let (source, uv) = match &picture.source {
                TouchPictureSource::Art(art) => (PictureTexture::Art(*art), [0.0, 0.0, 1.0, 1.0]),
                TouchPictureSource::Discipline(icon) => (
                    PictureTexture::Discipline(big_discipline_icon(icon).to_ascii_lowercase()),
                    [0.0, 0.0, 1.0, 1.0],
                ),
                TouchPictureSource::BeltItem(item) => {
                    let icon = inventory_item_icon_name(item, |name| icon_size(name).is_some());
                    // The icon keeps the part of its cell that it takes on the bar.
                    let layout = self
                        .status_bar_skin
                        .as_ref()
                        .map_or(StatusBarLayout::fallback(), |skin| &skin.layout);
                    let cell = [
                        (layout.quick_use[2] / layout.quick_use_columns.max(1) as f32).floor(),
                        layout.quick_use[3],
                    ];
                    let (size, uv) = inventory_icon_extent(cell, icon_size(&icon));
                    let scale = (rect[2] / cell[0]).min(rect[3] / cell[1]);
                    let size = size.map(|side| side * scale);
                    rect = [
                        rect[0] + (rect[2] - size[0]) * 0.5,
                        rect[1] + (rect[3] - size[1]) * 0.5,
                        size[0],
                        size[1],
                    ];
                    (PictureTexture::Item(icon), uv)
                }
                TouchPictureSource::Head(place, count) => {
                    (PictureTexture::Heads, head_uv(*place, *count))
                }
            };
            push_faded_textured_rect_px(&mut pictures, width, height, rect, uv, picture.opacity);
            self.touch.sources.push(source);
        }
        self.touch.pictures.fill(device, queue, &pictures);

        self.touch.heads = frame.heads.is_some();
        if let (Some(TouchHeads { size, party, drawn }), Some(heads)) =
            (frame.heads, self.status_bar_heads.as_mut())
        {
            heads.visible = true;
            heads.cells = (0..drawn.max(1))
                .map(|place| head_cell(place, party, size))
                .collect();
            heads.prepare(
                device,
                queue,
                &self.rollover_texture_bind_group_layout,
                &self.rollover_sampler,
                size,
            );
        }
    }

    fn picture_texture(&self, source: &PictureTexture) -> Option<&wgpu::BindGroup> {
        let bar = self.status_bar_skin.as_ref();
        let named = |textures: &'_ [(String, RolloverGpuTexture)], name: &str| {
            textures.iter().position(|(candidate, _)| candidate == name)
        };
        let texture = match source {
            PictureTexture::Art(art) => match art {
                TouchArt::Strike => self.touch.strike.as_ref(),
                TouchArt::Take => self.touch.take.as_ref(),
                TouchArt::Talk => self.touch.talk.as_ref(),
                TouchArt::Pointer => self.touch.pointer.as_ref(),
                TouchArt::Items => bar?.inventory_checked.as_ref(),
                TouchArt::Character => bar?.character_checked.as_ref(),
                TouchArt::Disciplines => bar?.discipline_checked.as_ref(),
                TouchArt::Quests => bar?.quest_checked.as_ref(),
                TouchArt::Map => bar?.map_depressed.as_ref(),
                TouchArt::Offense => bar?.attack_checked.as_ref(),
                TouchArt::Neutral => bar?.neutral_checked.as_ref(),
                TouchArt::Defense => bar?.defense_checked.as_ref(),
                TouchArt::Regroup => bar?.regroup_depressed.as_ref(),
            },
            PictureTexture::Discipline(name) => {
                let icons = &bar?.discipline_icons;
                Some(&icons[named(icons, name)?].1)
            }
            PictureTexture::Item(name) => {
                let icons = &self.inventory_skin.as_ref()?.icons;
                Some(&icons[named(icons, name)?].1)
            }
            PictureTexture::Heads => return self.status_bar_heads.as_ref()?.bind_group(),
        };
        Some(&texture?.bind_group)
    }

    pub(crate) fn touch_drawn(&self) -> bool {
        self.touch.shapes.count != 0 || self.touch.pictures.count != 0
    }

    pub(crate) fn draw_touch<'pass>(&'pass self, pass: &mut wgpu::RenderPass<'pass>) {
        let touch = &self.touch;
        self.draw_touch_shapes(pass, 0..touch.under);
        if let Some((buffer, _)) = &touch.pictures.buffer
            && touch.pictures.count != 0
        {
            pass.set_pipeline(&self.rollover_texture_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            for (index, source) in touch.sources.iter().enumerate() {
                if let Some(texture) = self.picture_texture(source) {
                    let start = index as u32 * 6;
                    pass.set_bind_group(0, texture, &[]);
                    pass.draw(start..start + 6, 0..1);
                }
            }
        }
        self.draw_touch_shapes(pass, touch.under..touch.shapes.count);
    }

    fn draw_touch_shapes<'pass>(
        &'pass self,
        pass: &mut wgpu::RenderPass<'pass>,
        range: std::ops::Range<u32>,
    ) {
        if let Some((buffer, _)) = &self.touch.shapes.buffer
            && !range.is_empty()
        {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.glyph_atlas.bind_group, &[]);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(range, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heads_are_cut_from_the_middle_of_the_strip() {
        assert_eq!(head_uv(0, 1), [0.375, 0.0, 0.625, 1.0]);
        assert_eq!(head_uv(0, 4), [0.0, 0.0, 0.25, 1.0]);
        assert_eq!(head_uv(3, 4), [0.75, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn every_head_keeps_to_a_cell_of_its_own() {
        let cells: Vec<_> = (0..3)
            .map(|place| head_cell(place, 3, [616, 169]))
            .collect();
        assert_eq!(
            cells,
            [[77, 0, 154, 169], [231, 0, 154, 169], [385, 0, 154, 169]]
        );
    }

    #[test]
    fn a_ring_covers_what_is_between_its_edges() {
        let mut vertices = Vec::new();
        let ring = TouchShape::Ring {
            middle: [50.0, 50.0],
            inner: 10.0,
            outer: 20.0,
            color: [1.0; 4],
        };
        push_touch_shapes(&mut vertices, 100.0, 100.0, &[ring], [None; 2]);
        assert!(!vertices.is_empty() && vertices.len() % 3 == 0);
        for vertex in &vertices {
            let away = vertex.position[0].hypot(vertex.position[1]) * 50.0;
            assert!((10.0 - SOFT_EDGE - 0.01..=20.0 + SOFT_EDGE + 0.01).contains(&away));
            // Only the soft edges are see-through.
            let soft = away < 9.99 || away > 20.01;
            assert_eq!(vertex.color[3], if soft { 0.0 } else { 1.0 });
        }
    }
}
