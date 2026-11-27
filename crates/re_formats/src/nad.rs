use re_core::{BinaryReadError, Vec3, read_c_string, read_f32_le, read_u32_le};
use thiserror::Error;

pub const NAD_VERSION_2: u32 = 2;
pub const NAD_VERSION_3: u32 = 3;
pub const NAD_TRACK_ROTATION: u32 = 0;
pub const NAD_TRACK_TRANSLATION: u32 = 1;
pub const NAD_TRACK_SCALE: u32 = 2;
pub const NAD_TAG_THROW_DEATH: u32 = 18;

#[derive(Debug, Error)]
pub enum NadError {
    #[error(transparent)]
    Binary(#[from] BinaryReadError),
    #[error("unsupported NAD version {version}, expected 2 or 3")]
    UnsupportedVersion { version: u32 },
    #[error("invalid NAD tag table")]
    InvalidTagTable,
    #[error("NAD track references bone {bone_index}, but pose has {bone_count} bones")]
    BoneOutOfRange { bone_index: u32, bone_count: u32 },
    #[error("unknown NAD track type {track_type}")]
    UnknownTrackType { track_type: u32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct NadKeyframe {
    pub frame: f32,
    pub frame_scale: f32,
    pub value: Vec3,
    pub c_factor: Vec3,
    pub b_factor: Vec3,
    pub a_factor: Vec3,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NadBoneTrack {
    pub bone_index: u32,
    pub track_type: u32,
    pub keys: Vec<NadKeyframe>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NadTag {
    pub frame: f32,
    pub tag_type: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NadAnimation {
    pub name: String,
    pub version: u32,
    pub flags: u32,
    pub duration_frames: f32,
    pub tracks: Vec<NadBoneTrack>,
    pub tags: Vec<NadTag>,
}

impl NadAnimation {
    pub fn uses_legacy_v2_keys(&self) -> bool {
        self.version == NAD_VERSION_2
    }
}

pub fn parse_nad(name: impl Into<String>, bytes: &[u8]) -> Result<NadAnimation, NadError> {
    let mut cursor = Reader::new(bytes);

    let version = cursor.u32()?;
    if version != NAD_VERSION_2 && version != NAD_VERSION_3 {
        return Err(NadError::UnsupportedVersion { version });
    }

    let track_count = cursor.u32()? as usize;
    let flags = cursor.u32()?;
    let duration_frames = cursor.f32()?;

    let mut tracks = Vec::with_capacity(track_count);
    for _ in 0..track_count {
        let key_count = cursor.u32()? as usize;
        let bone_index = cursor.u32()?;
        let track_type = cursor.u32()?;
        let mut keys = Vec::with_capacity(key_count);
        for _ in 0..key_count {
            keys.push(if version == NAD_VERSION_3 {
                read_key_v3(&mut cursor)?
            } else {
                read_key_v2(&mut cursor)?
            });
        }
        tracks.push(NadBoneTrack {
            bone_index,
            track_type,
            keys,
        });
    }

    let tags = read_tags(&mut cursor)?;

    Ok(NadAnimation {
        name: strip_extension(&name.into()),
        version,
        flags,
        duration_frames,
        tracks,
        tags,
    })
}

pub fn sample_nad_track_value(track: &NadBoneTrack, frame: f32) -> (Vec3, u32) {
    if track.keys.is_empty() {
        return (Vec3::default(), 0);
    }

    let mut key_index = 0usize;
    let last_key = track.keys.len() - 1;
    while key_index < last_key && track.keys[key_index + 1].frame <= frame {
        key_index += 1;
    }

    let key = &track.keys[key_index];
    let mut value = key.value;
    let frames_past_base = frame - key.frame;
    if frames_past_base == 0.0 || !key.frame_scale.is_finite() {
        return (value, key_index as u32);
    }

    let t = frames_past_base * key.frame_scale;
    if !t.is_finite()
        || !finite_vec3(key.c_factor)
        || !finite_vec3(key.b_factor)
        || !finite_vec3(key.a_factor)
    {
        return (value, key_index as u32);
    }

    let t2 = t * t;
    let t3 = t2 * t;
    value.x += t * key.c_factor.x + t2 * key.b_factor.x + t3 * key.a_factor.x;
    value.y += t * key.c_factor.y + t2 * key.b_factor.y + t3 * key.a_factor.y;
    value.z += t * key.c_factor.z + t2 * key.b_factor.z + t3 * key.a_factor.z;
    (value, key_index as u32)
}

pub fn sample_nad_animation_pose(
    animation: &NadAnimation,
    bone_count: u32,
    frame: f32,
) -> Result<(Vec<Vec3>, Vec<Vec3>), NadError> {
    let mut rotations = vec![Vec3::default(); bone_count as usize];
    let mut translations = vec![Vec3::default(); bone_count as usize];

    for track in &animation.tracks {
        if track.bone_index >= bone_count {
            return Err(NadError::BoneOutOfRange {
                bone_index: track.bone_index,
                bone_count,
            });
        }

        let target = match track.track_type {
            NAD_TRACK_ROTATION => &mut rotations[track.bone_index as usize],
            NAD_TRACK_TRANSLATION => &mut translations[track.bone_index as usize],
            NAD_TRACK_SCALE => continue,
            track_type => return Err(NadError::UnknownTrackType { track_type }),
        };
        let (value, _) = sample_nad_track_value(track, frame);
        target.x += value.x;
        target.y += value.y;
        target.z += value.z;
    }

    Ok((rotations, translations))
}

fn read_key_v3(cursor: &mut Reader<'_>) -> Result<NadKeyframe, NadError> {
    let data = cursor.bytes::<0x38>()?;
    Ok(NadKeyframe {
        frame: read_f32_le(data, 0)?,
        frame_scale: read_f32_le(data, 4)?,
        value: vec3_from(data, 8)?,
        c_factor: vec3_from(data, 20)?,
        b_factor: vec3_from(data, 32)?,
        a_factor: vec3_from(data, 44)?,
    })
}

fn read_key_v2(cursor: &mut Reader<'_>) -> Result<NadKeyframe, NadError> {
    let data = cursor.bytes::<0x1c>()?;
    Ok(NadKeyframe {
        frame: read_f32_le(data, 0)?,
        frame_scale: 0.0,
        value: vec3_from(data, 4)?,
        c_factor: vec3_from(data, 16)?,
        b_factor: Vec3::default(),
        a_factor: Vec3::default(),
    })
}

fn read_tags(cursor: &mut Reader<'_>) -> Result<Vec<NadTag>, NadError> {
    if cursor.remaining() == 0 {
        return Ok(Vec::new());
    }
    if cursor.remaining() < 4 {
        return Err(NadError::InvalidTagTable);
    }

    let count = cursor.u32()? as usize;
    if count >= 128 || cursor.remaining() < count * 8 {
        return Err(NadError::InvalidTagTable);
    }

    let mut tags = Vec::with_capacity(count);
    for _ in 0..count {
        tags.push(NadTag {
            frame: cursor.f32()?,
            tag_type: cursor.u32()?,
        });
    }
    Ok(tags)
}

fn vec3_from(data: &[u8], offset: usize) -> Result<Vec3, BinaryReadError> {
    Ok(Vec3 {
        x: read_f32_le(data, offset)?,
        y: read_f32_le(data, offset + 4)?,
        z: read_f32_le(data, offset + 8)?,
    })
}

fn finite_vec3(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

fn strip_extension(path: &str) -> String {
    let slash = path.rfind(['\\', '/']);
    let dot = path.rfind('.');
    if dot.is_none() || slash.is_some_and(|slash| dot.unwrap() < slash) {
        return path.to_owned();
    }
    path[..dot.unwrap()].to_owned()
}

struct Reader<'a> {
    data: &'a [u8],
    offset: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, offset: 0 }
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.offset)
    }

    fn u32(&mut self) -> Result<u32, BinaryReadError> {
        let value = read_u32_le(self.data, self.offset)?;
        self.offset += 4;
        Ok(value)
    }

    fn f32(&mut self) -> Result<f32, BinaryReadError> {
        let value = read_f32_le(self.data, self.offset)?;
        self.offset += 4;
        Ok(value)
    }

    fn bytes<const N: usize>(&mut self) -> Result<&'a [u8; N], BinaryReadError> {
        let end = self.offset.saturating_add(N);
        if end > self.data.len() {
            return Err(BinaryReadError::OutOfBounds {
                offset: self.offset,
                needed: N,
                len: self.data.len(),
            });
        }
        let bytes = self.data[self.offset..end]
            .try_into()
            .expect("slice length checked");
        self.offset = end;
        Ok(bytes)
    }

    #[allow(dead_code)]
    fn fixed_string(&mut self, size: usize) -> Result<String, BinaryReadError> {
        let value = read_c_string(self.data, self.offset, size)?;
        self.offset += size;
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_v3_key_and_samples_pose() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&3_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&10.0f32.to_le_bytes());
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&NAD_TRACK_ROTATION.to_le_bytes());
        bytes.extend_from_slice(&0.0f32.to_le_bytes());
        bytes.extend_from_slice(&0.5f32.to_le_bytes());
        bytes.extend_from_slice(
            &[1.0f32, 2.0, 3.0]
                .into_iter()
                .flat_map(f32::to_le_bytes)
                .collect::<Vec<_>>(),
        );
        bytes.extend_from_slice(
            &[2.0f32, 0.0, 0.0]
                .into_iter()
                .flat_map(f32::to_le_bytes)
                .collect::<Vec<_>>(),
        );
        bytes.extend_from_slice(
            &[0.0f32, 0.0, 0.0]
                .into_iter()
                .flat_map(f32::to_le_bytes)
                .collect::<Vec<_>>(),
        );
        bytes.extend_from_slice(
            &[0.0f32, 0.0, 0.0]
                .into_iter()
                .flat_map(f32::to_le_bytes)
                .collect::<Vec<_>>(),
        );
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        bytes.extend_from_slice(&4.0f32.to_le_bytes());
        bytes.extend_from_slice(&6_u32.to_le_bytes());

        let animation = parse_nad("anim.nad", &bytes).unwrap();
        assert_eq!(animation.name, "anim");
        assert_eq!(animation.tracks.len(), 1);
        assert_eq!(animation.tags.len(), 1);
        let (rotations, translations) = sample_nad_animation_pose(&animation, 1, 2.0).unwrap();
        assert_eq!(rotations[0], Vec3::from([3.0, 2.0, 3.0]));
        assert_eq!(translations[0], Vec3::default());
    }
}
