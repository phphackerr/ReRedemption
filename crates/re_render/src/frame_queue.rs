//! The way to the graphics card: small writes wait there to go together.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A picture larger than this, in bytes, does not wait for the others.
const LARGE_PICTURE: usize = 256 * 1024;

/// Writes do not wait once there are this many bytes of them.
const WRITTEN_AT_ONCE: usize = 8 * 1024 * 1024;

/// Where the rows of a picture and the pictures themselves start among the bytes written.
const ROW_ALIGNMENT: usize = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
const PICTURE_ALIGNMENT: usize = 512;

/// The queue of the graphics card. Works as [`wgpu::Queue`] does, except that what is written
/// goes to the card in one piece with the next submission. Each write has a price of its own, and
/// with OpenGL a high one: a frame writes to a hundred places.
#[derive(Debug, Clone)]
pub struct FrameQueue(Arc<Shared>);

#[derive(Debug)]
struct Shared {
    device: wgpu::Device,
    queue: wgpu::Queue,
    waiting: Mutex<Waiting>,
}

/// What is written but not on the graphics card yet.
#[derive(Debug, Default)]
struct Waiting {
    bytes: Vec<u8>,
    writes: Vec<Write>,
}

/// Where some of the bytes go.
#[derive(Debug)]
enum Write {
    Buffer {
        from: usize,
        size: usize,
        buffer: wgpu::Buffer,
        offset: wgpu::BufferAddress,
    },
    Picture {
        from: usize,
        bytes_per_row: u32,
        texture: wgpu::Texture,
        mip_level: u32,
        origin: wgpu::Origin3d,
        aspect: wgpu::TextureAspect,
        size: wgpu::Extent3d,
    },
}

impl FrameQueue {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        Self(Arc::new(Shared {
            device,
            queue,
            waiting: Mutex::default(),
        }))
    }

    pub(crate) fn device(&self) -> &wgpu::Device {
        &self.0.device
    }

    /// Writes `data` into `buffer`, before anything submitted from now on.
    pub fn write_buffer(&self, buffer: &wgpu::Buffer, offset: wgpu::BufferAddress, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        let mut waiting = self.waiting();
        waiting.add_to_buffer(buffer, offset, data);
        if waiting.bytes.len() >= WRITTEN_AT_ONCE {
            self.submit_with(&mut waiting, None);
        }
    }

    /// Writes `data` into a texture, before anything submitted from now on.
    pub fn write_texture(
        &self,
        to: wgpu::TexelCopyTextureInfo<'_>,
        data: &[u8],
        layout: wgpu::TexelCopyBufferLayout,
        size: wgpu::Extent3d,
    ) {
        let mut waiting = self.waiting();
        if data.len() <= LARGE_PICTURE && waiting.add_picture(&to, data, layout, size) {
            if waiting.bytes.len() >= WRITTEN_AT_ONCE {
                self.submit_with(&mut waiting, None);
            }
            return;
        }
        // It is not to be overtaken by what was written there before.
        if waiting.has_picture_for(to.texture) {
            self.submit_with(&mut waiting, None);
        }
        self.0.queue.write_texture(to, data, layout, size);
    }

    /// Hands `commands` to the graphics card, after all that is written.
    pub fn submit(
        &self,
        commands: impl IntoIterator<Item = wgpu::CommandBuffer>,
    ) -> wgpu::SubmissionIndex {
        self.submit_with(&mut self.waiting(), commands)
    }

    /// Shows the frame.
    pub fn present(&self, frame: wgpu::SurfaceTexture) {
        self.0.queue.present(frame);
    }

    /// How many nanoseconds one tick of the graphics card's clock is.
    pub fn get_timestamp_period(&self) -> f32 {
        self.0.queue.get_timestamp_period()
    }

    fn waiting(&self) -> MutexGuard<'_, Waiting> {
        self.0
            .waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn submit_with(
        &self,
        waiting: &mut Waiting,
        commands: impl IntoIterator<Item = wgpu::CommandBuffer>,
    ) -> wgpu::SubmissionIndex {
        let writes = waiting.take_commands(&self.0.device);
        self.0.queue.submit(writes.into_iter().chain(commands))
    }
}

impl Waiting {
    fn add_to_buffer(&mut self, to: &wgpu::Buffer, at: wgpu::BufferAddress, data: &[u8]) {
        let from = self.bytes.len();
        self.bytes.extend_from_slice(data);
        if let Some(Write::Buffer {
            from: last,
            size,
            buffer,
            offset,
        }) = self.writes.last_mut()
            && *buffer == *to
            && *last + *size == from
            && *offset + *size as u64 == at
        {
            *size += data.len();
            return;
        }
        self.writes.push(Write::Buffer {
            from,
            size: data.len(),
            buffer: to.clone(),
            offset: at,
        });
    }

    /// Whether the picture can go along with the rest; if so, it does.
    fn add_picture(
        &mut self,
        to: &wgpu::TexelCopyTextureInfo<'_>,
        data: &[u8],
        layout: wgpu::TexelCopyBufferLayout,
        size: wgpu::Extent3d,
    ) -> bool {
        let format = to.texture.format();
        let Some(texel) = format.block_copy_size(Some(to.aspect)) else {
            return false;
        };
        if format.block_dimensions() != (1, 1) || size.depth_or_array_layers != 1 {
            return false;
        }
        let row = (size.width * texel) as usize;
        let stride = layout.bytes_per_row.map_or(row, |stride| stride as usize);
        let rows = size.height as usize;
        let Some(data) = data.get(layout.offset as usize..) else {
            return false;
        };
        if row == 0 || rows == 0 || stride < row || data.len() < stride * (rows - 1) + row {
            return false;
        }
        let padded = row.next_multiple_of(ROW_ALIGNMENT);
        let from = self.bytes.len().next_multiple_of(PICTURE_ALIGNMENT);
        self.bytes.resize(from + padded * rows, 0);
        let lines = self.bytes[from..].chunks_exact_mut(padded);
        for (line, data) in lines.zip(data.chunks(stride)) {
            line[..row].copy_from_slice(&data[..row]);
        }
        self.writes.push(Write::Picture {
            from,
            bytes_per_row: padded as u32,
            texture: to.texture.clone(),
            mip_level: to.mip_level,
            origin: to.origin,
            aspect: to.aspect,
            size,
        });
        true
    }

    fn has_picture_for(&self, of: &wgpu::Texture) -> bool {
        self.writes
            .iter()
            .any(|write| matches!(write, Write::Picture { texture, .. } if texture == of))
    }

    /// The commands that put everything in its place, in the order it was written.
    fn take_commands(&mut self, device: &wgpu::Device) -> Option<wgpu::CommandBuffer> {
        if self.writes.is_empty() {
            return None;
        }
        let source = wgpu::util::DeviceExt::create_buffer_init(
            device,
            &wgpu::util::BufferInitDescriptor {
                label: Some("ReRedemption written data"),
                contents: &self.bytes,
                usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
            },
        );
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ReRedemption writes"),
        });
        for write in self.writes.drain(..) {
            match write {
                Write::Buffer {
                    from,
                    size,
                    buffer,
                    offset,
                } => {
                    encoder.copy_buffer_to_buffer(
                        &source,
                        from as u64,
                        &buffer,
                        offset,
                        size as u64,
                    );
                }
                Write::Picture {
                    from,
                    bytes_per_row,
                    texture,
                    mip_level,
                    origin,
                    aspect,
                    size,
                } => encoder.copy_buffer_to_texture(
                    wgpu::TexelCopyBufferInfo {
                        buffer: &source,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: from as u64,
                            bytes_per_row: Some(bytes_per_row),
                            rows_per_image: None,
                        },
                    },
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level,
                        origin,
                        aspect,
                    },
                    size,
                ),
            }
        }
        self.bytes.clear();
        Some(encoder.finish())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: u32 = 300;

    /// What the graphics card holds after `from` was read back.
    fn read(renderer: &crate::HeadlessRenderer, from: &wgpu::Buffer) -> Vec<u8> {
        let device = renderer.device();
        let back = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: from.size(),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(from, 0, &back, 0, from.size());
        renderer.queue().submit([encoder.finish()]);
        back.slice(..)
            .map_async(wgpu::MapMode::Read, |result| result.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        back.slice(..).get_mapped_range().unwrap().to_vec()
    }

    fn write_square(queue: &FrameQueue, texture: &wgpu::Texture, side: u32, value: u8) {
        queue.write_texture(
            texture.as_image_copy(),
            &vec![value; (side * side * 4) as usize],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(side * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
        );
    }

    #[test]
    fn writes_arrive_in_the_order_they_were_made() {
        let renderer = pollster::block_on(crate::HeadlessRenderer::new(Default::default()))
            .expect("a graphics card");
        let (device, queue) = (renderer.device(), renderer.queue());
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 32,
            usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, &[1; 16]);
        queue.write_buffer(&buffer, 16, &[2; 16]);
        queue.write_buffer(&buffer, 12, &[3; 8]);
        let expected = [[1; 12].as_slice(), &[3; 8], &[2; 12]].concat();
        assert_eq!(read(&renderer, &buffer), expected);

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: SIDE,
                height: SIDE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        // The first and the last wait, the one between them is too large to.
        write_square(queue, &texture, 9, 1);
        write_square(queue, &texture, SIDE, 2);
        write_square(queue, &texture, 5, 3);
        let row = (SIDE * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let pixels = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * SIDE),
            usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &pixels,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        queue.submit([encoder.finish()]);
        let pixels = read(&renderer, &pixels);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let expected = if x < 5 && y < 5 { 3 } else { 2 };
                let at = (y * row + x * 4) as usize;
                assert_eq!(pixels[at..at + 4], [expected; 4], "at {x}, {y}");
            }
        }
    }
}
