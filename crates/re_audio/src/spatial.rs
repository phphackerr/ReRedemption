pub fn stereo_pan_gains(pan: i32) -> [f32; 2] {
    fn pan_table(index: usize) -> u8 {
        if index < 63 { (index * 2) as u8 } else { 128 }
    }

    let normalized = (pan.clamp(-100, 100) as f32 + 100.0) * 0.005;
    let pan7 = (normalized * 127.0) as usize;
    [
        f32::from(pan_table(127 - pan7)) / 128.0,
        f32::from(pan_table(pan7)) / 128.0,
    ]
}

pub fn spatial_audio_geometry(
    emitter_position: [f32; 3],
    listener_position: [f32; 3],
    listener_forward: [f32; 3],
    min_distance: f32,
    max_distance: f32,
) -> ([f32; 3], [f32; 3], [f32; 3], f32) {
    let listener = glam::Vec3::from_array(listener_position);
    let emitter = glam::Vec3::from_array(emitter_position);
    let delta = emitter - listener;
    let distance = delta.length();
    let min_distance = min_distance.max(1.0);
    let max_distance = max_distance.max(min_distance);

    // The game hands min/max distance to a 3D sound backend whose default rolloff
    // is inverse-distance from minDist; SpatialPlayer itself uses inverse-square
    // attenuation, so remap radial distance through sqrt() to preserve the same
    // inverse-distance gain curve while retaining its stereo ear panning.
    let normalized_radius = if distance <= min_distance {
        1.0
    } else {
        (distance / min_distance).sqrt()
    };
    let direction = delta.try_normalize().unwrap_or(glam::Vec3::Y);
    let transformed_emitter = direction * normalized_radius;

    let forward = glam::Vec3::from_array(listener_forward)
        .try_normalize()
        .unwrap_or(glam::Vec3::Y);
    let right = forward
        .cross(glam::Vec3::Z)
        .try_normalize()
        .unwrap_or(glam::Vec3::X);
    let ear_half_width = 0.08;
    let left_ear = -right * ear_half_width;
    let right_ear = right * ear_half_width;
    let gain = if distance > max_distance { 0.0 } else { 1.0 };

    (
        transformed_emitter.to_array(),
        left_ear.to_array(),
        right_ear.to_array(),
        gain,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codex_sound_prefers_streamed_audio;

    #[test]
    fn spatial_audio_geometry_uses_min_and_max_distance_shape() {
        let (emitter, left, right, gain) = spatial_audio_geometry(
            [0.0, 100.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            100.0,
            500.0,
        );
        assert!((glam::Vec3::from_array(emitter).length() - 1.0).abs() < 1.0e-5);
        assert_eq!(gain, 1.0);
        assert!(left[0] < 0.0);
        assert!(right[0] > 0.0);

        let (far_emitter, _, _, far_gain) = spatial_audio_geometry(
            [0.0, 900.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            100.0,
            500.0,
        );
        assert!((glam::Vec3::from_array(far_emitter).length() - 3.0).abs() < 1.0e-5);
        assert_eq!(far_gain, 0.0);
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
