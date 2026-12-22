//! Deterministic pseudo-random streams with the game's LCG shapes.
//!
//! `Random` is the 15-bit `rand()`-style stream, `FastRandom` the full 32-bit
//! stream. The `Shared*` variants share one stream between owners.

use std::sync::{Arc, Mutex};

pub const RANDOM_UNIT: f32 = 3.051_851e-05;

#[derive(Debug, Clone, Copy)]
pub struct Random {
    state: u32,
}

impl Default for Random {
    fn default() -> Self {
        Self { state: 1 }
    }
}

impl Random {
    pub fn next_i15(&mut self) -> u32 {
        self.state = self.state.wrapping_mul(0x343fd).wrapping_add(0x269ec3);
        (self.state >> 16) & 0x7fff
    }

    pub fn next_unit(&mut self) -> f32 {
        self.next_i15() as f32 * RANDOM_UNIT
    }
}

#[derive(Debug, Clone)]
pub struct SharedRandom {
    inner: Arc<Mutex<Random>>,
}

impl Default for SharedRandom {
    fn default() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Random::default())),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FastRandom {
    state: u32,
}

impl Default for FastRandom {
    fn default() -> Self {
        Self { state: 0 }
    }
}

impl FastRandom {
    pub fn from_seed(seed: u32) -> Self {
        Self { state: seed }
    }

    /// Where the stream stands: the seed of one that goes on as this one does.
    pub fn state(&self) -> u32 {
        self.state
    }

    pub fn next_u32(&mut self) -> u32 {
        self.state = self
            .state
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        self.state
    }

    pub fn next_unit(&mut self) -> f32 {
        self.next_u32() as f32 / u32::MAX as f32
    }
}

#[derive(Debug, Clone)]
pub struct SharedFastRandom {
    inner: Arc<Mutex<FastRandom>>,
}

impl Default for SharedFastRandom {
    fn default() -> Self {
        Self::from_seed(0)
    }
}

impl SharedFastRandom {
    pub fn from_seed(seed: u32) -> Self {
        Self {
            inner: Arc::new(Mutex::new(FastRandom::from_seed(seed))),
        }
    }

    pub fn next_u32(&self) -> u32 {
        self.with_mut(FastRandom::next_u32)
    }

    pub fn next_unit(&self) -> f32 {
        self.with_mut(FastRandom::next_unit)
    }

    pub fn with_mut<R>(&self, f: impl FnOnce(&mut FastRandom) -> R) -> R {
        let mut random = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        f(&mut random)
    }
}

impl SharedRandom {
    pub fn detached_clone(&self) -> Self {
        let state = self.with_mut(|random| *random);
        Self {
            inner: Arc::new(Mutex::new(state)),
        }
    }

    pub fn next_i15(&self) -> u32 {
        self.with_mut(Random::next_i15)
    }

    pub fn next_unit(&self) -> f32 {
        self.with_mut(Random::next_unit)
    }

    pub fn with_mut<R>(&self, f: impl FnOnce(&mut Random) -> R) -> R {
        let mut random = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        f(&mut random)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_matches_lcg_shape() {
        let mut random = Random::default();
        assert_eq!(random.next_i15(), 41);
        assert_eq!(random.next_i15(), 18467);
    }

    #[test]
    fn shared_random_clones_advance_one_global_stream() {
        let random = SharedRandom::default();
        let clone = random.clone();
        assert_eq!(random.next_i15(), 41);
        assert_eq!(clone.next_i15(), 18467);
    }

    #[test]
    fn detached_random_clone_preserves_state_without_sharing_future_draws() {
        let random = SharedRandom::default();
        assert_eq!(random.next_i15(), 41);
        let detached = random.detached_clone();

        assert_eq!(detached.next_i15(), 18467);
        assert_eq!(detached.next_i15(), 6334);
        assert_eq!(random.next_i15(), 18467);
    }

    #[test]
    fn fast_random_matches_lcg_shape() {
        let mut random = FastRandom::default();
        assert_eq!(random.next_u32(), 0x3c6e_f35f);
        assert_eq!(random.next_u32(), 0x4750_2932);
    }

    #[test]
    fn shared_fast_random_clones_advance_one_stream() {
        let random = SharedFastRandom::default();
        let clone = random.clone();
        assert_eq!(random.next_u32(), 0x3c6e_f35f);
        assert_eq!(clone.next_u32(), 0x4750_2932);
    }
}
