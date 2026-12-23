//! Sky, fog and gamma.

use super::*;

pub(crate) const MAX_SKY_BONES: usize = 8;

/// How the gamma setting is turned into the display's gamma ramp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GammaRamp {
    /// The picture is shown as drawn. The game asks the display for its ramp, but current
    /// Windows ignores that request, so the game is seen without it.
    #[default]
    Off,
    /// Every channel `x` of the finished frame is shown as `x^(1/gamma)`, so a setting above 1
    /// brightens the picture.
    Plain,
    /// The ramp built for displays that can calibrate it: every channel is shown as `x^e` with
    /// `e = 1.8 - (gamma - 1.25) * 4/3 * 0.8`, so a setting above 1 still brightens, but from
    /// a much darker starting point.
    Calibrated,
}

impl GammaRamp {
    pub const ALL: [GammaRamp; 3] = [GammaRamp::Off, GammaRamp::Plain, GammaRamp::Calibrated];

    pub fn name(self) -> &'static str {
        match self {
            GammaRamp::Off => "off",
            GammaRamp::Plain => "plain",
            GammaRamp::Calibrated => "calibrated",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|ramp| ramp.name().eq_ignore_ascii_case(name))
    }

    /// The exponent every channel of the finished frame is raised to for a gamma setting.
    pub fn exponent(self, gamma: f32) -> f32 {
        let gamma = if gamma.is_finite() {
            gamma.clamp(0.5, 2.0)
        } else {
            1.4
        };
        match self {
            GammaRamp::Off => 1.0,
            GammaRamp::Plain => 1.0 / gamma,
            GammaRamp::Calibrated => (gamma - 1.25) * (-4.0 / 3.0) * 0.8 + 1.8,
        }
    }
}

#[cfg(test)]
mod gamma_ramp_tests {
    use super::*;

    #[test]
    fn gamma_ramp_exponents_follow_the_setting() {
        assert_eq!(GammaRamp::Off.exponent(1.4), 1.0);
        assert!((GammaRamp::Plain.exponent(1.4) - 1.0 / 1.4).abs() < 1e-6);
        assert!((GammaRamp::Calibrated.exponent(1.4) - 1.64).abs() < 1e-5);
        assert!((GammaRamp::Calibrated.exponent(1.25) - 1.8).abs() < 1e-6);
        for ramp in GammaRamp::ALL {
            assert_eq!(GammaRamp::from_name(ramp.name()), Some(ramp));
        }
    }
}

pub(crate) fn sky_bone_matrices_for_time(
    animation: Option<&SkyAnimationUpload>,
    animation_time_ms: u64,
) -> [[[f32; 4]; 4]; MAX_SKY_BONES] {
    let Some(animation) = animation else {
        return identity_sky_bones();
    };
    if animation.bones.is_empty() {
        return identity_sky_bones();
    }
    let mut rotations = [[0.0f32; 3]; MAX_SKY_BONES];
    let mut translations = [[0.0f32; 3]; MAX_SKY_BONES];
    let frame = if animation.duration_ms.is_finite() && animation.duration_ms > 0.0 {
        (animation_time_ms as f32 * NAD_ANIMATION_FRAMES_PER_SECOND / 1000.0)
            .rem_euclid(animation.duration_ms)
    } else {
        0.0
    };

    for track in &animation.tracks {
        let bone_index = track.bone_index as usize;
        if bone_index >= MAX_SKY_BONES || bone_index >= animation.bone_count as usize {
            continue;
        }
        let value = sample_sky_animation_track(track, frame);
        match track.track_type {
            0 => {
                for (dst, src) in rotations[bone_index].iter_mut().zip(value) {
                    *dst += src;
                }
            }
            1 => {
                for (dst, src) in translations[bone_index].iter_mut().zip(value) {
                    *dst += src;
                }
            }
            _ => {}
        }
    }

    let bone_count = MAX_SKY_BONES
        .min(animation.bone_count as usize)
        .min(animation.bones.len());
    let mut poses = [[0.0f32; 12]; MAX_SKY_BONES];
    let mut matrices = identity_sky_bones();
    for index in 0..bone_count {
        let bone = animation.bones[index];
        if !rotations[index].iter().all(|value| value.is_finite())
            || !translations[index].iter().all(|value| value.is_finite())
            || !bone.rest_translate.iter().all(|value| value.is_finite())
            || !bone
                .rest_matrix_inverse
                .iter()
                .all(|value| value.is_finite())
        {
            continue;
        }

        let mut local = mat34_from_euler_degrees(rotations[index]);
        local[9] = bone.rest_translate[0] + translations[index][0];
        local[10] = bone.rest_translate[1] + translations[index][1];
        local[11] = bone.rest_translate[2] + translations[index][2];

        let pose = if bone.parent_id >= 0 {
            let parent = bone.parent_id as usize;
            if parent < index {
                mat34_multiply(poses[parent], local)
            } else {
                local
            }
        } else {
            local
        };
        poses[index] = pose;
        matrices[index] = mat34_to_mat4_cols(mat34_multiply(pose, bone.rest_matrix_inverse));
    }
    matrices
}

pub(crate) fn sample_sky_animation_track(
    track: &SkyAnimationTrackUpload,
    frame_ms: f32,
) -> [f32; 3] {
    if track.keys.is_empty() {
        return [0.0; 3];
    }
    let mut key_index = 0usize;
    let last_key = track.keys.len() - 1;
    while key_index < last_key && track.keys[key_index + 1].frame_ms <= frame_ms {
        key_index += 1;
    }

    let key = track.keys[key_index];
    let mut value = key.value;
    let frames_past_base = frame_ms - key.frame_ms;
    if frames_past_base == 0.0 || !key.frame_scale.is_finite() {
        return value;
    }
    let t = frames_past_base * key.frame_scale;
    if !t.is_finite()
        || !value.iter().all(|value| value.is_finite())
        || !key.c_factor.iter().all(|value| value.is_finite())
        || !key.b_factor.iter().all(|value| value.is_finite())
        || !key.a_factor.iter().all(|value| value.is_finite())
    {
        return value;
    }
    let t2 = t * t;
    let t3 = t2 * t;
    for index in 0..3 {
        value[index] +=
            t * key.c_factor[index] + t2 * key.b_factor[index] + t3 * key.a_factor[index];
    }
    value
}

pub(crate) fn identity_sky_bones() -> [[[f32; 4]; 4]; MAX_SKY_BONES] {
    [identity_matrix(); MAX_SKY_BONES]
}

pub(crate) fn move_with_bones(
    vertices: &mut [re_scene::ModelUploadVertex],
    bones: &[[[f32; 4]; 4]; MAX_SKY_BONES],
) {
    let bones = bones.map(|bone| glam::Mat4::from_cols_array_2d(&bone));
    for vertex in vertices {
        let bone = &bones[(vertex.bone_index as usize).min(MAX_SKY_BONES - 1)];
        vertex.position = bone
            .transform_point3(glam::Vec3::from_array(vertex.position))
            .to_array();
    }
}

impl SceneRenderPipeline {
    pub fn gamma(&self) -> f32 {
        self.resources.blueprint.visual.gamma
    }

    pub fn set_gamma(&mut self, gamma: f32) -> f32 {
        let gamma = finite_or_zero(gamma).clamp(0.5, 2.0);
        self.resources.blueprint.visual.gamma = gamma;
        gamma
    }

    pub fn fog_enabled(&self) -> bool {
        self.resources.blueprint.visual.fog_enabled
    }

    pub fn set_fog_enabled(&mut self, enabled: bool) {
        self.resources.blueprint.visual.fog_enabled = enabled;
    }

    /// Puts the sky's vertices where its bones have carried them by now. This is not left to the
    /// shader, since some phones' OpenGL ES drivers cannot reach the bones from there: they
    /// refuse the shader, or show no sky.
    pub(crate) fn move_sky(&self, queue: &crate::FrameQueue) {
        let resources = &self.resources;
        let (Some(animation), Some(buffer)) = (
            &resources.blueprint.sky_animation,
            &resources.buffers.model_vertex,
        ) else {
            return;
        };
        let bones = sky_bone_matrices_for_time(Some(animation), self.animation_time_ms);
        let mut vertices = resources.model_vertices[..resources.sky_vertex_count].to_vec();
        move_with_bones(&mut vertices, &bones);
        if !vertices.is_empty() {
            queue.write_buffer(buffer, 0, bytemuck::cast_slice(&vertices));
        }
    }
}
