//! What everything that is heard passes through on its way out, and where it can be held.
use rodio::{ChannelCount, SampleRate, Source, mixer::MixerSource};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// Gives out silence while it is held, and what comes in stays where it is.
pub(crate) struct Gate {
    input: MixerSource,
    held: Arc<AtomicBool>,
    is_shut: bool,
    /// The channels still to come of the moment being given out.
    rest: u16,
}

impl Gate {
    pub fn new(input: MixerSource) -> Self {
        Self {
            input,
            held: Arc::default(),
            is_shut: false,
            rest: 0,
        }
    }

    pub fn held(&self) -> Arc<AtomicBool> {
        self.held.clone()
    }
}

impl Iterator for Gate {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        // It only shuts between moments, or the channels would change places.
        if self.rest == 0 {
            self.is_shut = self.held.load(Ordering::Relaxed);
            self.rest = self.input.channels().get();
        }
        self.rest -= 1;
        if self.is_shut {
            return Some(0.);
        }
        Some(self.input.next().unwrap_or_default())
    }
}

impl Source for Gate {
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
    fn what_is_held_goes_on_from_where_it_was() {
        let two = ChannelCount::new(2).unwrap();
        let rate = SampleRate::new(8000).unwrap();
        let (mixer, input) = rodio::mixer::mixer(two, rate);
        let sound: Vec<f32> = (1..=8).map(|n| n as f32 / 16.).collect();
        mixer.add(rodio::buffer::SamplesBuffer::new(two, rate, sound.clone()));
        let mut gate = Gate::new(input);
        let held = gate.held();

        // It is held in the middle of a moment, and that moment is still given out whole.
        let mut heard: Vec<f32> = gate.by_ref().take(3).collect();
        held.store(true, Ordering::Relaxed);
        heard.extend(gate.by_ref().take(1));
        assert!(gate.by_ref().take(10).all(|sample| sample == 0.));
        held.store(false, Ordering::Relaxed);
        heard.extend(gate.by_ref().take(4));
        assert_eq!(heard, sound);
    }
}
