use thiserror::Error;

pub(crate) const CAMERA_PATH_KEYFRAME_SIZE: usize = 0x68;
pub(crate) const CAMERA_PATH_MAX_KEYFRAMES: usize = 0x80;
pub(crate) const CAMERA_PATH_MIN_SPEED: f32 = 0.0;
pub(crate) const CAMERA_PATH_MAX_SPEED: f32 = 360.0;

#[derive(Debug, Clone, PartialEq)]
pub struct CameraPathKeyframe {
    pub cumulative_distance: f32,
    pub(crate) inverse_segment_length: f32,
    pub(crate) position_coefficients: [[f32; 3]; 4],
    pub angle_coefficients: [[f32; 3]; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub struct CameraPath {
    pub total_distance: f32,
    pub keyframes: Vec<CameraPathKeyframe>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraPathSample {
    pub position: [f32; 3],
    pub angles_degrees: [f32; 3],
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CameraPathError {
    #[error("camera path header is truncated")]
    TruncatedHeader,
    #[error("camera path keyframe count {0} is outside supported range 1..=128")]
    InvalidKeyframeCount(u32),
    #[error("camera path payload is truncated")]
    TruncatedPayload,
}

pub fn parse_camera_path(bytes: &[u8]) -> Result<CameraPath, CameraPathError> {
    if bytes.len() < 8 {
        return Err(CameraPathError::TruncatedHeader);
    }
    let keyframe_count = u32::from_le_bytes(bytes[0..4].try_into().expect("fixed header"));
    if keyframe_count == 0 || keyframe_count as usize > CAMERA_PATH_MAX_KEYFRAMES {
        return Err(CameraPathError::InvalidKeyframeCount(keyframe_count));
    }
    let required = 8usize.saturating_add(keyframe_count as usize * CAMERA_PATH_KEYFRAME_SIZE);
    if bytes.len() < required {
        return Err(CameraPathError::TruncatedPayload);
    }
    let total_distance = read_f32(bytes, 4);
    let mut keyframes = Vec::with_capacity(keyframe_count as usize);
    for key_index in 0..keyframe_count as usize {
        let base = 8 + key_index * CAMERA_PATH_KEYFRAME_SIZE;
        let mut raw = [0.0f32; 26];
        for (index, value) in raw.iter_mut().enumerate() {
            *value = read_f32(bytes, base + index * 4);
        }
        keyframes.push(CameraPathKeyframe {
            cumulative_distance: raw[0],
            inverse_segment_length: raw[1],
            position_coefficients: [
                [raw[2], raw[3], raw[4]],
                [raw[5], raw[6], raw[7]],
                [raw[8], raw[9], raw[10]],
                [raw[11], raw[12], raw[13]],
            ],
            angle_coefficients: [
                [raw[14], raw[15], raw[16]],
                [raw[17], raw[18], raw[19]],
                [raw[20], raw[21], raw[22]],
                [raw[23], raw[24], raw[25]],
            ],
        });
    }
    Ok(CameraPath {
        total_distance,
        keyframes,
    })
}

impl CameraPath {
    pub fn encode(&self) -> Vec<u8> {
        let mut data = (self.keyframes.len() as u32).to_le_bytes().to_vec();
        data.extend(self.total_distance.to_le_bytes());
        for key in &self.keyframes {
            data.extend(key.cumulative_distance.to_le_bytes());
            data.extend(key.inverse_segment_length.to_le_bytes());
            for value in key
                .position_coefficients
                .iter()
                .chain(&key.angle_coefficients)
                .flatten()
            {
                data.extend(value.to_le_bytes());
            }
        }
        data
    }
    pub fn initial_distance(&self) -> f32 {
        self.keyframes
            .first()
            .map(|keyframe| keyframe.cumulative_distance)
            .unwrap_or(0.0)
    }

    pub(crate) fn clamped_speed(speed: f32) -> f32 {
        if speed.is_nan() {
            CAMERA_PATH_MIN_SPEED
        } else {
            speed.clamp(CAMERA_PATH_MIN_SPEED, CAMERA_PATH_MAX_SPEED)
        }
    }

    pub fn sample(&self, distance: f32) -> Option<CameraPathSample> {
        let first = self.keyframes.first()?;
        let distance = if distance.is_finite() {
            distance
        } else {
            first.cumulative_distance
        };
        let key_index = self
            .keyframes
            .windows(2)
            .position(|pair| distance < pair[1].cumulative_distance)
            .unwrap_or(self.keyframes.len() - 1);
        let key = &self.keyframes[key_index];
        let t = (distance - key.cumulative_distance) * key.inverse_segment_length;
        Some(CameraPathSample {
            position: cubic_vec3(key.position_coefficients, t),
            angles_degrees: cubic_vec3(key.angle_coefficients, t).map(normalize_degrees),
        })
    }

    pub fn advance(
        &self,
        current_distance: f32,
        frame_seconds: f32,
        speed: f32,
    ) -> Option<(f32, CameraPathSample, bool)> {
        let speed = Self::clamped_speed(speed);
        let frame_seconds = if frame_seconds.is_finite() && frame_seconds > 0.0 {
            frame_seconds
        } else {
            0.0
        };
        let next_distance = current_distance + frame_seconds * speed;
        if next_distance > self.total_distance {
            let final_distance = self
                .keyframes
                .last()
                .map(|keyframe| keyframe.cumulative_distance)
                .unwrap_or(self.total_distance);
            return self
                .sample(final_distance)
                .map(|sample| (next_distance, sample, true));
        }
        self.sample(next_distance)
            .map(|sample| (next_distance, sample, false))
    }
}

fn cubic_vec3(coefficients: [[f32; 3]; 4], t: f32) -> [f32; 3] {
    let t2 = t * t;
    let t3 = t2 * t;
    std::array::from_fn(|axis| {
        coefficients[0][axis]
            + coefficients[1][axis] * t
            + coefficients[2][axis] * t2
            + coefficients[3][axis] * t3
    })
}

fn normalize_degrees(value: f32) -> f32 {
    if value.is_finite() {
        value.rem_euclid(360.0)
    } else {
        value
    }
}

fn read_f32(bytes: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(
        bytes[offset..offset + 4]
            .try_into()
            .expect("validated camera path payload"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(raw: [f32; 26]) -> Vec<u8> {
        raw.into_iter().flat_map(f32::to_le_bytes).collect()
    }

    #[test]
    fn camera_path_samples_cubic_coefficients_and_strict_completion() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(&10.0f32.to_le_bytes());
        let mut first = [0.0f32; 26];
        first[0] = 0.0;
        first[1] = 0.1;
        first[2..5].copy_from_slice(&[1.0, 2.0, 3.0]);
        first[5..8].copy_from_slice(&[10.0, 20.0, 30.0]);
        first[14..17].copy_from_slice(&[350.0, 0.0, 10.0]);
        first[17..20].copy_from_slice(&[20.0, 0.0, -20.0]);
        bytes.extend(key(first));
        let mut second = [0.0f32; 26];
        second[0] = 10.0;
        second[1] = 0.0;
        second[2..5].copy_from_slice(&[11.0, 22.0, 33.0]);
        second[14..17].copy_from_slice(&[10.0, 0.0, 350.0]);
        bytes.extend(key(second));

        let path = parse_camera_path(&bytes).expect("camera path");
        let sample = path.sample(5.0).expect("sample");
        assert_eq!(sample.position, [6.0, 12.0, 18.0]);
        assert_eq!(sample.angles_degrees, [0.0, 0.0, 0.0]);
        let (_, exact, completed) = path.advance(9.0, 1.0, 1.0).expect("exact end");
        assert!(!completed);
        assert_eq!(exact.position, [11.0, 22.0, 33.0]);
        let (_, over, completed) = path.advance(10.0, 0.1, 1.0).expect("over end");
        assert!(completed);
        assert_eq!(over.position, [11.0, 22.0, 33.0]);
    }

    #[test]
    fn camera_path_speed_clamps_to_zero_and_three_sixty() {
        assert_eq!(CameraPath::clamped_speed(-1.0), 0.0);
        assert_eq!(CameraPath::clamped_speed(30.0), 30.0);
        assert_eq!(CameraPath::clamped_speed(999.0), 360.0);
    }
}
