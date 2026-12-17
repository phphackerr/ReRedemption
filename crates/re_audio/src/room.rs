//! Spatial voices share a stereo room so tails survive the end of a voice.
use rodio::{
    ChannelCount, SampleRate, Source,
    mixer::{self, Mixer, MixerSource},
};
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

// Software approximations: first reflection in ms, decay to -60 dB in
// seconds, high-frequency damping and wet gain. Zero keeps the dry mix.
const ROOMS: [[f32; 4]; 26] = [
    [0., 0., 0., 0.],
    [5., 0.17, 0.86, 0.20],   // padded cell
    [8., 0.40, 0.54, 0.18],   // room
    [7., 1.49, 0.18, 0.32],   // bathroom
    [10., 0.50, 0.80, 0.14],  // living room
    [19., 2.31, 0.42, 0.25],  // stone room
    [29., 4.32, 0.52, 0.25],  // auditorium
    [33., 3.92, 0.36, 0.27],  // concert hall
    [25., 2.91, 0.12, 0.38],  // cave
    [48., 7.24, 0.60, 0.23],  // arena
    [39., 10.05, 0.63, 0.27], // hangar
    [8., 0.30, 0.90, 0.12],   // carpeted hallway
    [11., 1.49, 0.39, 0.22],  // hallway
    [16., 2.70, 0.27, 0.29],  // stone corridor
    [12., 1.49, 0.30, 0.16],  // alley
    [71., 1.49, 0.85, 0.09],  // forest
    [20., 1.49, 0.64, 0.11],  // city
    [85., 1.49, 0.70, 0.17],  // mountains
    [23., 1.49, 0.10, 0.24],  // quarry
    [65., 1.49, 0.84, 0.07],  // plain
    [15., 1.65, 0.09, 0.25],  // parking lot
    [14., 2.81, 0.49, 0.42],  // sewer pipe
    [9., 1.49, 0.96, 0.55],   // underwater
    [18., 8.39, 0.16, 0.45],  // drugged
    [13., 17.23, 0.52, 0.38], // dizzy
    [27., 7.56, 0.15, 0.49],  // psychotic
];

pub(crate) struct SpatialBus {
    pub mixer: Mixer,
    room: Arc<AtomicU8>,
}
impl SpatialBus {
    pub fn new(rate: SampleRate) -> (Self, RoomOutput) {
        let (mixer, input) = mixer::mixer(ChannelCount::new(2).unwrap(), rate);
        let room = Arc::new(AtomicU8::new(0));
        let output = RoomOutput {
            input,
            room: room.clone(),
            active: 0,
            right: None,
            lines: std::array::from_fn(|_| Delay::new(rate)),
        };
        (Self { mixer, room }, output)
    }
    pub fn current(&self) -> u8 {
        self.room.load(Ordering::Relaxed)
    }
    pub fn set(&self, id: u8) {
        if (id as usize) < ROOMS.len() {
            self.room.store(id, Ordering::Relaxed);
        }
    }
}

struct Delay {
    samples: Vec<f32>,
    index: usize,
    length: usize,
    feedback: f32,
    filtered: f32,
}
impl Delay {
    fn new(rate: SampleRate) -> Self {
        Self {
            samples: vec![0.; rate.get() as usize / 6 + 1],
            index: 0,
            length: 1,
            feedback: 0.,
            filtered: 0.,
        }
    }
    fn configure(&mut self, seconds: f32, decay: f32, rate: f32) {
        self.length = ((seconds * rate).round() as usize).clamp(1, self.samples.len());
        self.samples[..self.length].fill(0.);
        self.index = 0;
        self.filtered = 0.;
        self.feedback = 10f32.powf(-3. * seconds / decay);
    }
    fn push(&mut self, sample: f32, damp: f32) {
        let old = self.samples[self.index];
        self.filtered = old + (self.filtered - old) * damp;
        self.samples[self.index] = sample;
        self.index = (self.index + 1) % self.length;
    }
}

pub(crate) struct RoomOutput {
    input: MixerSource,
    room: Arc<AtomicU8>,
    active: u8,
    right: Option<f32>,
    lines: [Delay; 4],
}
impl Iterator for RoomOutput {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(right) = self.right.take() {
            return Some(right);
        }
        let id = self.room.load(Ordering::Relaxed);
        let [delay, decay, damp, wet] = ROOMS[id as usize];
        if id != self.active {
            self.active = id;
            if id != 0 {
                let rate = self.sample_rate().get() as f32;
                for (line, scale) in self.lines.iter_mut().zip([1., 1.17, 1.37, 1.59]) {
                    line.configure(delay * scale * 0.001, decay, rate);
                }
            }
        }
        let left = self.input.next().unwrap_or_default();
        let right = self.input.next().unwrap_or_default();
        if id == 0 {
            self.right = Some(right);
            return Some(left);
        }
        // Orthogonal feedback spreads reflections between channels without gain.
        let [a, b, c, d] = self.lines.each_ref().map(|line| line.filtered);
        let mix = [a + b + c + d, a - b + c - d, a + b - c - d, a - b - c + d];
        for ((line, v), input) in self
            .lines
            .iter_mut()
            .zip(mix)
            .zip([left, right, left, right])
        {
            line.push(input + v * 0.5 * line.feedback, damp);
        }
        self.right = Some(right + (b + d) * wet);
        Some(left + (a + c) * wet)
    }
}
impl Source for RoomOutput {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        self.input.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.input.sample_rate()
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn room_changes_apply_to_live_audio_and_leave_a_tail() {
        let rate = SampleRate::new(8000).unwrap();
        let (bus, mut out) = SpatialBus::new(rate);
        assert_eq!(out.next(), Some(0.));
        assert_eq!(out.next(), Some(0.));
        bus.mixer.add(rodio::buffer::SamplesBuffer::new(
            out.channels(),
            rate,
            vec![0., 0., 1., 1.],
        ));
        assert_eq!(out.next(), Some(0.));
        assert_eq!(out.next(), Some(0.));
        bus.set(8);
        assert_eq!(out.next(), Some(1.));
        assert_eq!(out.next(), Some(1.));
        assert!(out.by_ref().take(800).any(|s| s.abs() > 0.01));
        bus.set(26);
        assert_eq!(bus.current(), 8);
        bus.set(0);
        assert!(out.skip(2).take(800).all(|s| s == 0.));
    }
}
