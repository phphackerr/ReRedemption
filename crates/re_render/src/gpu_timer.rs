//! How long the graphics card works on a frame.

use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

/// Frames that can be on their way from the card at once. Those beyond go unmeasured.
const SLOTS: usize = 4;
const SIZE: u64 = 2 * wgpu::QUERY_SIZE as u64;

const FREE: u8 = 0;
const WAITING: u8 = 1;
const READY: u8 = 2;

#[derive(Debug)]
struct Slot {
    buffer: wgpu::Buffer,
    state: Arc<AtomicU8>,
}

#[derive(Debug)]
pub(crate) struct GpuTimer {
    /// The card's clock at the beginning and at the end of a frame.
    queries: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    slots: [Slot; SLOTS],
    /// The slot the frame being drawn is measured in.
    current: Option<usize>,
    tick_ns: f32,
    measured_ms: f32,
    measured_frames: u32,
}

impl GpuTimer {
    /// What a device needs for it, where the card has that at all.
    pub(crate) const FEATURES: wgpu::Features =
        wgpu::Features::TIMESTAMP_QUERY.union(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);

    /// `None` for a card that does not tell its time.
    pub(crate) fn new(device: &wgpu::Device, queue: &crate::FrameQueue) -> Option<Self> {
        if !device.features().contains(Self::FEATURES) {
            return None;
        }
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ReRedemption frame time"),
                size: SIZE,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("ReRedemption frame time"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            resolved: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            slots: std::array::from_fn(|_| Slot {
                buffer: buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
                state: Arc::default(),
            }),
            current: None,
            tick_ns: queue.get_timestamp_period(),
            measured_ms: 0.,
            measured_frames: 0,
        })
    }

    /// Before anything of the frame is recorded.
    pub(crate) fn begin(&mut self, encoder: &mut wgpu::CommandEncoder) {
        self.collect();
        let free = |slot: &Slot| slot.state.load(Ordering::Acquire) == FREE;
        self.current = self.slots.iter().position(free);
        if self.current.is_some() {
            encoder.write_timestamp(&self.queries, 0);
        }
    }

    /// After everything of the frame is recorded.
    pub(crate) fn end(&self, encoder: &mut wgpu::CommandEncoder) {
        if let Some(current) = self.current {
            encoder.write_timestamp(&self.queries, 1);
            encoder.resolve_query_set(&self.queries, 0..2, &self.resolved, 0);
            let buffer = &self.slots[current].buffer;
            encoder.copy_buffer_to_buffer(&self.resolved, 0, buffer, 0, SIZE);
        }
    }

    /// Once the frame is on its way to the card.
    pub(crate) fn submitted(&mut self) {
        let Some(current) = self.current.take() else {
            return;
        };
        let slot = &self.slots[current];
        slot.state.store(WAITING, Ordering::Release);
        let state = slot.state.clone();
        slot.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let next = if result.is_ok() { READY } else { FREE };
                state.store(next, Ordering::Release);
            });
    }

    fn collect(&mut self) {
        for slot in &self.slots {
            if slot.state.load(Ordering::Acquire) != READY {
                continue;
            }
            if let Ok(bytes) = slot.buffer.slice(..).get_mapped_range() {
                let ticks: [u64; 2] = bytemuck::pod_read_unaligned(&bytes);
                // A card may start its clock anew between the two.
                if let Some(ticks) = ticks[1].checked_sub(ticks[0]) {
                    self.measured_ms += ticks as f32 * self.tick_ns / 1e6;
                    self.measured_frames += 1;
                }
            }
            slot.buffer.unmap();
            slot.state.store(FREE, Ordering::Release);
        }
    }

    /// The milliseconds a frame has taken on average since this was last asked.
    pub(crate) fn take_average_ms(&mut self) -> Option<f32> {
        self.collect();
        let frames = std::mem::take(&mut self.measured_frames);
        let sum = std::mem::take(&mut self.measured_ms);
        (frames > 0).then(|| sum / frames as f32)
    }
}
