//! Audio playback: sound effects, spatial emitters, music, ambience and voice.

mod cache;
mod catalog;
mod room;
mod runtime;
mod spatial;

pub use catalog::{load_voice_catalog, load_voice_duration_catalog};
pub use runtime::{
    AudioRuntime, ManagedAudio, SpatialAudioSource, codex_sound_prefers_streamed_audio,
};
pub use spatial::{spatial_audio_geometry, stereo_pan_gains};
