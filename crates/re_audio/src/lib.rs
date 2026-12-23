//! Audio playback: sound effects, spatial emitters, music, ambience and voice.

mod cache;
mod catalog;
mod gate;
mod room;
mod runtime;
mod spatial;

pub use catalog::{load_voice_catalog, load_voice_duration_catalog, load_voice_lipsync};
pub use runtime::{AudioRuntime, SpatialAudioSource, codex_sound_prefers_streamed_audio};
pub use spatial::{spatial_gains, stereo_pan_gains};
