use crate::{ParticleEmitterPlan, ParticleFxRuntimePlan, ParticleMaterialBlend};
use re_formats::{ParticleEmitterRuntime, ParticleEmitterType, ParticleParameterValue};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

mod emitter;
mod fire;
mod gas;
mod liquid;
mod random;
mod sparks;
mod trails;
mod weather;

pub use emitter::*;
pub(crate) use gas::*;
pub(crate) use liquid::*;
pub(crate) use random::*;
pub use sparks::*;
pub(crate) use trails::*;
pub(crate) use weather::*;

impl ParticleInstance {
    pub(crate) fn size_at(&self, end_size: f32, base_start_size: f32, age_fraction: f32) -> f32 {
        if (end_size - base_start_size).abs() <= 0.0001 {
            self.size
        } else {
            lerp(self.size, end_size, age_fraction)
        }
    }
}

impl ParticleRng {
    pub(crate) fn next_u32(&mut self) -> u32 {
        self.state = self
            .state
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        self.state
    }

    pub(crate) fn unit(&mut self) -> f32 {
        self.next_u32() as f32 / u32::MAX as f32
    }

    pub(crate) fn rand15_unit(&mut self) -> f32 {
        self.state = self
            .state
            .wrapping_mul(0x0003_43fd)
            .wrapping_add(0x0026_9ec3);
        let value = ((self.state >> 16) & 0x7fff) as f32;
        value * (1.0 / 32767.0)
    }
}

#[cfg(test)]
mod tests;
#[allow(unused_imports)]
pub(crate) use fire::*;
