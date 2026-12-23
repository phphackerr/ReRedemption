use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

/// How loud the left and the right side are at `step` of 127, 63 being the middle.
fn balance_gains(step: usize) -> [f32; 2] {
    fn side(index: usize) -> f32 {
        if index < 63 { index as f32 / 64.0 } else { 1.0 }
    }
    [side(127 - step), side(step)]
}

pub fn stereo_pan_gains(pan: i32) -> [f32; 2] {
    let normalized = (pan.clamp(-100, 100) as f32 + 100.0) * 0.005;
    balance_gains((normalized * 127.0) as usize)
}

/// How loud a sound in the world is to the left and to the right of one who stands at
/// `listener_position` looking along `listener_forward`. It is at its loudest up to
/// `min_distance`, fades with the distance from there on, and is not heard past
/// `max_distance`. What is behind is muffled.
pub fn spatial_gains(
    emitter_position: [f32; 3],
    listener_position: [f32; 3],
    listener_forward: [f32; 3],
    min_distance: f32,
    max_distance: f32,
) -> [f32; 2] {
    const BEHIND: f32 = 0.71;
    let delta =
        glam::Vec3::from_array(emitter_position) - glam::Vec3::from_array(listener_position);
    let distance = delta.length();
    let min_distance = min_distance.max(1.0);
    if distance > max_distance.max(min_distance) {
        return [0.0; 2];
    }
    let Some(direction) = delta.try_normalize() else {
        return [1.0; 2];
    };
    let forward = glam::Vec3::from_array(listener_forward)
        .try_normalize()
        .unwrap_or(glam::Vec3::Y);
    let right = forward
        .cross(glam::Vec3::Z)
        .try_normalize()
        .unwrap_or(glam::Vec3::X);
    let mut gain = (min_distance / distance).min(1.0);
    if direction.dot(forward) < 0.0 {
        gain *= BEHIND;
    }
    let turn = direction.dot(right).clamp(-1.0, 1.0).acos() / std::f32::consts::PI;
    balance_gains(127 - (turn * 127.0).round() as usize).map(|side| side * gain)
}

/// The two sides of a playing sound, changed from outside while it plays.
#[derive(Clone)]
pub(crate) struct SideGains(Arc<[AtomicU32; 2]>);

impl SideGains {
    pub fn new(gains: [f32; 2]) -> Self {
        Self(Arc::new(gains.map(|gain| AtomicU32::new(gain.to_bits()))))
    }

    pub fn set(&self, gains: [f32; 2]) {
        for (side, gain) in self.0.iter().zip(gains) {
            side.store(gain.to_bits(), Ordering::Relaxed);
        }
    }

    fn get(&self) -> [f32; 2] {
        [0, 1].map(|side| f32::from_bits(self.0[side].load(Ordering::Relaxed)))
    }

    /// Plays `source` as loud on each side as told.
    pub fn apply<S: rodio::Source>(&self, source: S) -> impl rodio::Source + use<S> {
        use rodio::Source as _;
        let gains = self.clone();
        rodio::source::ChannelVolume::new(source, self.get().to_vec()).periodic_access(
            std::time::Duration::from_millis(10),
            move |source| {
                for (side, gain) in gains.get().into_iter().enumerate() {
                    source.set_volume(side, gain);
                }
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codex_sound_prefers_streamed_audio;

    #[test]
    fn a_sound_fades_with_distance_and_leans_to_its_side() {
        let heard = |at: [f32; 3]| spatial_gains(at, [0.0; 3], [0.0, 1.0, 0.0], 100.0, 500.0);
        assert_eq!(heard([0.0; 3]), [1.0; 2]);
        assert_eq!(heard([0.0, 90.0, 0.0]), [1.0; 2]);
        assert_eq!(heard([0.0, 400.0, 0.0]), [0.25; 2]);
        assert_eq!(heard([0.0, 501.0, 0.0]), [0.0; 2]);
        assert_eq!(heard([0.0, -50.0, 0.0]), [0.71; 2]);
        assert_eq!(heard([50.0, 0.0, 0.0]), [0.0, 1.0]);
        assert_eq!(heard([-200.0, 0.0, 0.0]), [0.5, 0.0]);
    }

    #[test]
    fn codex_sound_stream_flag_and_mp3_extension_select_streamed_assets() {
        assert!(codex_sound_prefers_streamed_audio(
            "crowd_timesSquare_amb.mp3",
            0
        ));
        assert!(codex_sound_prefers_streamed_audio("ambient.wav", 0x400));
        assert!(!codex_sound_prefers_streamed_audio(
            "locked_large_02.wav",
            0
        ));
    }

    #[test]
    fn stereo_pan_matches_127_step_balance_table() {
        assert_eq!(stereo_pan_gains(-100), [1.0, 0.0]);
        assert_eq!(stereo_pan_gains(0), [1.0, 1.0]);
        assert_eq!(stereo_pan_gains(100), [0.0, 1.0]);
        assert_eq!(stereo_pan_gains(-50), [1.0, 62.0 / 128.0]);
        assert_eq!(stereo_pan_gains(50), [64.0 / 128.0, 1.0]);
    }
}
