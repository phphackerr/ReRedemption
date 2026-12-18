use re_core::{
    BinaryReadError, Mat34, Vec2, Vec3, read_c_string, read_f32_le, read_i32_le, read_u16_le,
    read_u32_le,
};
use thiserror::Error;

pub const NSD_MAGIC: u32 = 0x1044_534e;
pub const NSD_MIN_VERSION: u32 = 8;
const MAX_THING_TEMPLATE_RECORDS: u32 = 0x80;
const MAX_REASONABLE_RECORDS: u32 = 100_000;

#[derive(Debug, Error)]
pub enum NsdError {
    #[error(transparent)]
    Binary(#[from] BinaryReadError),
    #[error("invalid NSD magic 0x{magic:08x}")]
    InvalidMagic { magic: u32 },
    #[error("unsupported NSD version {version}, expected >= 8")]
    UnsupportedVersion { version: u32 },
    #[error("NSD record count {count} exceeds limit")]
    RecordCountTooLarge { count: u32 },
    #[error("NSD thing template count {count} is invalid")]
    InvalidTemplateCount { count: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsdTemplateRecord {
    pub record_type: u32,
    pub payload: [u8; 0x20],
    pub payload_string: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsdCodexParam {
    pub param_type: u32,
    pub value: u32,
    pub text: String,
    pub has_value: bool,
    pub has_text: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NsdStaticModel {
    /// Where the model's marker sits in its scene file. Saved worlds name a scene's own models
    /// by it.
    pub source_offset: usize,
    pub marker: u32,
    pub materials: Vec<String>,
    pub vertices: Vec<NsdStaticVertex>,
    pub faces: Vec<NsdStaticFace>,
    pub groups: Vec<NsdStaticGroup>,
    pub bounds_min: Vec3,
    pub bounds_max: Vec3,
    pub vertex_count: u32,
    pub face_count: u32,
    pub group_count: u16,
    pub flags: u32,
    /// Render-model resource planes. Region overlap tests consume these
    /// records directly as (normal.xyz, distance).
    pub collision_planes: Vec<[f32; 4]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NsdStaticVertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    pub weight: f32,
    pub bone_num: u8,
    pub reserved: [u8; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsdStaticFace {
    pub vertex_indices: [u16; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsdStaticGroup {
    pub material_id: i32,
    pub first_face: u32,
    pub first_vertex: u32,
    pub num_faces: u16,
    pub num_vertices: u16,
    pub min_vertices: u16,
    pub flags: u16,
    pub bone_num: u8,
    pub mesh_num: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NsdThingFrame {
    pub aux_vector: Vec3,
    pub position: Vec3,
    pub raw_record: [u8; 0x18],
}

#[derive(Debug, Clone, PartialEq)]
pub struct NsdThing {
    pub template_records: Vec<NsdTemplateRecord>,
    pub frame_count: u32,
    pub frames: Vec<NsdThingFrame>,
    pub codex_params: Vec<NsdCodexParam>,
    pub has_static_model: bool,
    pub static_model: Option<NsdStaticModel>,
    pub sector_links: Vec<u32>,
    pub surface_values: Vec<u32>,
    /// Where the surface values begin in the scene file, or 0 without any. Saved worlds name
    /// them by it.
    pub surface_offset: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NsdWorldStart {
    pub sector_index: u32,
    pub transform: Mat34,
    pub field_34: u32,
    pub field_38: u32,
    pub raw_record: [u8; 0x3c],
}

#[derive(Debug, Clone, PartialEq)]
pub struct NsdConversationStart {
    pub sector_index: u32,
    pub field_04: u32,
    pub transform: Mat34,
    /// Pedestrian AI uses these three floats as the interest-point destination.
    pub interest_position: Vec3,
    /// Pedestrian AI groups these records by this signed value and compares it
    /// with AiClass::InterestNum.
    pub interest_num: i32,
    pub field_38: u32,
    pub field_3c: u32,
    pub field_40: u32,
    pub field_44: u32,
    pub raw_record: [u8; 0x48],
}

#[derive(Debug, Clone, PartialEq)]
pub struct NsdSectorSound {
    pub raw_record: [u8; 0x2c],
    pub sound_name: String,
    pub volume_percent: i32,
    pub pitch_offset: i32,
    pub volume_scalar: f32,
    pub pitch_scalar: f32,
    pub field_28: u32,
    pub sector_links: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NsdPointSound {
    pub raw_record: [u8; 0x40],
    pub sound_name: String,
    pub volume_percent: i32,
    pub pitch_offset: i32,
    pub volume_scalar: f32,
    pub pitch_scalar: f32,
    pub fields_28_to_3c: [u32; 6],
    pub fields_28_to_3c_as_float: [f32; 6],
    pub sector_links: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NsdEnvironment {
    pub music_name: String,
    pub ambient_sound_name: String,
    pub field_9c: u32,
    pub field_c0: u32,
    pub field_e4: u32,
    pub field_90: u32,
    pub field_70: u32,
    pub vector_74: Vec3,
    pub field_80: u32,
    pub field_84: u32,
    pub field_88: u32,
    pub field_8c: u32,
    pub material_name: String,
    pub material_animation_name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NsdScene {
    pub name: String,
    pub magic: u32,
    pub version: u32,
    pub primary_scene_name: String,
    pub lighting_scene_name: String,
    pub flags: u32,
    pub dependencies: Vec<String>,
    pub things: Vec<NsdThing>,
    pub sound_section_present: bool,
    pub sector_sounds: Vec<NsdSectorSound>,
    pub point_sounds: Vec<NsdPointSound>,
    pub player_start_count: u32,
    pub player_starts: Vec<NsdWorldStart>,
    pub conversation_start_count: u32,
    pub conversation_starts: Vec<NsdConversationStart>,
    pub alternate_start_count: u32,
    pub alternate_starts: Vec<NsdWorldStart>,
    pub environment: NsdEnvironment,
}

pub fn parse_nsd(name: impl Into<String>, bytes: &[u8]) -> Result<NsdScene, NsdError> {
    let mut cursor = Reader::new(bytes);

    let magic = cursor.u32()?;
    let version = cursor.u32()?;
    if magic != NSD_MAGIC {
        return Err(NsdError::InvalidMagic { magic });
    }
    if version < NSD_MIN_VERSION {
        return Err(NsdError::UnsupportedVersion { version });
    }

    let primary_scene_name = cursor.fixed_string(0x20)?;
    let lighting_scene_name = cursor.fixed_string(0x20)?;
    let flags = cursor.u32()?;
    let dependency_count = checked_count(cursor.u32()?)?;
    let mut dependencies = Vec::with_capacity(dependency_count as usize);
    for _ in 0..dependency_count {
        dependencies.push(cursor.fixed_string(0x20)?);
    }

    let thing_count = checked_count(cursor.u32()?)?;
    let mut things = Vec::with_capacity(thing_count as usize);
    for _ in 0..thing_count {
        things.push(read_thing(&mut cursor)?);
    }

    let (sound_section_present, sector_sounds, point_sounds) = read_sound_sections(&mut cursor)?;

    let player_start_count = checked_count(cursor.u32()?)?;
    let player_starts = read_world_starts(&mut cursor, player_start_count)?;
    let conversation_start_count = checked_count(cursor.u32()?)?;
    let conversation_starts = read_conversation_starts(&mut cursor, conversation_start_count)?;
    let alternate_start_count = checked_count(cursor.u32()?)?;
    let alternate_starts = read_world_starts(&mut cursor, alternate_start_count)?;
    let environment = read_environment(&mut cursor)?;

    Ok(NsdScene {
        name: strip_extension(&name.into()),
        magic,
        version,
        primary_scene_name,
        lighting_scene_name,
        flags,
        dependencies,
        things,
        sound_section_present,
        sector_sounds,
        point_sounds,
        player_start_count,
        player_starts,
        conversation_start_count,
        conversation_starts,
        alternate_start_count,
        alternate_starts,
        environment,
    })
}

fn read_thing(cursor: &mut Reader<'_>) -> Result<NsdThing, NsdError> {
    let template_count = cursor.u32()?;
    if template_count == 0 || template_count > MAX_THING_TEMPLATE_RECORDS {
        return Err(NsdError::InvalidTemplateCount {
            count: template_count,
        });
    }

    let mut template_records = Vec::with_capacity(template_count as usize);
    for _ in 0..template_count {
        template_records.push(read_template_record(cursor)?);
    }

    let frame_count = checked_count(cursor.u32()?)?;
    let mut frames = Vec::with_capacity(frame_count as usize);
    for _ in 0..frame_count {
        frames.push(read_thing_frame(cursor)?);
    }

    let param_count = checked_count(cursor.u32()?)?;
    let mut codex_params = Vec::with_capacity(param_count as usize);
    for _ in 0..param_count {
        codex_params.push(read_codex_param(cursor)?);
    }

    let static_model_offset = cursor.offset;
    let static_model_marker = cursor.u32()?;
    let static_model = if static_model_marker != 0 {
        Some(read_static_model(
            cursor,
            static_model_offset,
            static_model_marker,
        )?)
    } else {
        None
    };

    let sector_link_count = checked_count(cursor.u32()?)?;
    let sector_links = cursor.u32_vec(sector_link_count)?;
    let surface_value_count = checked_count(cursor.u32()?)?;
    let surface_offset = if surface_value_count == 0 {
        0
    } else {
        cursor.offset
    };
    let surface_values = cursor.u32_vec(surface_value_count)?;

    Ok(NsdThing {
        template_records,
        frame_count,
        frames,
        codex_params,
        has_static_model: static_model.is_some(),
        static_model,
        sector_links,
        surface_values,
        surface_offset,
    })
}

fn read_template_record(cursor: &mut Reader<'_>) -> Result<NsdTemplateRecord, NsdError> {
    let record_type = cursor.u32()?;
    let payload = cursor.bytes_array::<0x20>()?;
    let payload_string = read_c_string(&payload, 0, payload.len())?;
    Ok(NsdTemplateRecord {
        record_type,
        payload,
        payload_string,
    })
}

fn read_thing_frame(cursor: &mut Reader<'_>) -> Result<NsdThingFrame, NsdError> {
    let raw_record = cursor.bytes_array::<0x18>()?;
    Ok(NsdThingFrame {
        aux_vector: vec3_from(&raw_record, 0)?,
        position: vec3_from(&raw_record, 12)?,
        raw_record,
    })
}

fn read_codex_param(cursor: &mut Reader<'_>) -> Result<NsdCodexParam, NsdError> {
    let param_type = cursor.u32()?;
    let mut param = NsdCodexParam {
        param_type,
        value: 0,
        text: String::new(),
        has_value: false,
        has_text: false,
    };

    match param_type {
        1 | 2 | 3 | 4 | 5 | 8 | 9 | 10 | 11 => {
            param.has_value = true;
            param.value = cursor.u32()?;
        }
        7 => {
            let length = checked_count(cursor.u32()?)?;
            let bytes = cursor.bytes_slice(length as usize)?;
            param.has_text = true;
            param.text = read_c_string(bytes, 0, bytes.len())?;
        }
        _ => {}
    }
    Ok(param)
}

fn read_static_model(
    cursor: &mut Reader<'_>,
    source_offset: usize,
    marker: u32,
) -> Result<NsdStaticModel, NsdError> {
    let material_count = checked_count(cursor.u32()?)?;
    let mut materials = Vec::with_capacity(material_count as usize);
    for _ in 0..material_count {
        materials.push(cursor.fixed_string(0x20)?);
    }

    let vertex_count = checked_count(cursor.u32()?)?;
    let face_count = checked_count(cursor.u32()?)?;
    let group_count = cursor.u16()?;
    let flags = cursor.u32()?;

    let mut vertices = Vec::with_capacity(vertex_count as usize);
    for _ in 0..vertex_count {
        vertices.push(read_static_vertex(cursor)?);
    }

    let mut faces = Vec::with_capacity(face_count as usize);
    for _ in 0..face_count {
        faces.push(NsdStaticFace {
            vertex_indices: [cursor.u16()?, cursor.u16()?, cursor.u16()?],
        });
    }

    let mut groups = Vec::with_capacity(group_count as usize);
    let mut first_face = 0u32;
    let mut first_vertex = 0u32;
    for _ in 0..group_count {
        let mut group = read_static_group(cursor)?;
        group.first_face = first_face;
        group.first_vertex = first_vertex;
        first_face = first_face.saturating_add(u32::from(group.num_faces));
        first_vertex = first_vertex.saturating_add(u32::from(group.num_vertices));
        groups.push(group);
    }

    let bounds_min = cursor.vec3()?;
    let bounds_max = cursor.vec3()?;
    let collision_plane_count = checked_count(cursor.u32()?)?;
    let mut collision_planes = Vec::with_capacity(collision_plane_count as usize);
    for _ in 0..collision_plane_count {
        collision_planes.push([cursor.f32()?, cursor.f32()?, cursor.f32()?, cursor.f32()?]);
    }

    Ok(NsdStaticModel {
        source_offset,
        marker,
        materials,
        vertices,
        faces,
        groups,
        bounds_min,
        bounds_max,
        vertex_count,
        face_count,
        group_count,
        flags,
        collision_planes,
    })
}

fn read_static_vertex(cursor: &mut Reader<'_>) -> Result<NsdStaticVertex, NsdError> {
    let data = cursor.bytes::<0x28>()?;
    Ok(NsdStaticVertex {
        position: vec3_from(data, 0)?,
        normal: vec3_from(data, 0x0c)?,
        uv: Vec2 {
            x: read_f32_le(data, 0x18)?,
            y: read_f32_le(data, 0x1c)?,
        },
        weight: read_f32_le(data, 0x20)?,
        bone_num: data[0x24],
        reserved: [data[0x25], data[0x26], data[0x27]],
    })
}

fn read_static_group(cursor: &mut Reader<'_>) -> Result<NsdStaticGroup, NsdError> {
    let data = cursor.bytes::<0x1c>()?;
    Ok(NsdStaticGroup {
        material_id: read_i32_le(data, 0)?,
        first_face: 0,
        first_vertex: 0,
        num_faces: read_u16_le(data, 0x10)?,
        num_vertices: read_u16_le(data, 0x12)?,
        min_vertices: read_u16_le(data, 0x14)?,
        flags: read_u16_le(data, 0x16)?,
        bone_num: data[0x18],
        mesh_num: data[0x19],
    })
}

fn read_sound_sections(
    cursor: &mut Reader<'_>,
) -> Result<(bool, Vec<NsdSectorSound>, Vec<NsdPointSound>), NsdError> {
    let sound_section_present = cursor.u32()? != 0;
    if !sound_section_present {
        return Ok((false, Vec::new(), Vec::new()));
    }

    let sector_sound_count = checked_count(cursor.u32()?)?;
    let mut sector_sounds = Vec::with_capacity(sector_sound_count as usize);
    for _ in 0..sector_sound_count {
        let raw_record = cursor.bytes_array::<0x2c>()?;
        let sector_count = checked_count(cursor.u32()?)?;
        let sector_links = cursor.u32_vec(sector_count)?;
        sector_sounds.push(decode_sector_sound(raw_record, sector_links)?);
    }

    let point_sound_count = checked_count(cursor.u32()?)?;
    let mut point_sounds = Vec::with_capacity(point_sound_count as usize);
    for _ in 0..point_sound_count {
        let raw_record = cursor.bytes_array::<0x40>()?;
        let sector_count = checked_count(cursor.u32()?)?;
        let sector_links = cursor.u32_vec(sector_count)?;
        point_sounds.push(decode_point_sound(raw_record, sector_links)?);
    }

    Ok((true, sector_sounds, point_sounds))
}

fn decode_sector_sound(
    raw_record: [u8; 0x2c],
    sector_links: Vec<u32>,
) -> Result<NsdSectorSound, NsdError> {
    let volume_percent = read_i32_le(&raw_record, 0x20)?;
    let pitch_offset = read_i32_le(&raw_record, 0x24)?;
    Ok(NsdSectorSound {
        sound_name: strip_extension(&read_c_string(&raw_record, 0, 0x20)?),
        volume_percent,
        pitch_offset,
        volume_scalar: volume_percent as f32 * 0.01,
        pitch_scalar: (pitch_offset + 100) as f32 * 0.005,
        field_28: read_u32_le(&raw_record, 0x28)?,
        raw_record,
        sector_links,
    })
}

fn decode_point_sound(
    raw_record: [u8; 0x40],
    sector_links: Vec<u32>,
) -> Result<NsdPointSound, NsdError> {
    let volume_percent = read_i32_le(&raw_record, 0x20)?;
    let pitch_offset = read_i32_le(&raw_record, 0x24)?;
    let mut fields_28_to_3c = [0u32; 6];
    let mut fields_28_to_3c_as_float = [0.0f32; 6];
    for index in 0..6 {
        let offset = 0x28 + index * 4;
        fields_28_to_3c[index] = read_u32_le(&raw_record, offset)?;
        fields_28_to_3c_as_float[index] = read_f32_le(&raw_record, offset)?;
    }

    Ok(NsdPointSound {
        sound_name: strip_extension(&read_c_string(&raw_record, 0, 0x20)?),
        volume_percent,
        pitch_offset,
        volume_scalar: volume_percent as f32 * 0.01,
        pitch_scalar: (pitch_offset + 100) as f32 * 0.005,
        fields_28_to_3c,
        fields_28_to_3c_as_float,
        raw_record,
        sector_links,
    })
}

fn read_world_starts(cursor: &mut Reader<'_>, count: u32) -> Result<Vec<NsdWorldStart>, NsdError> {
    let mut starts = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let raw_record = cursor.bytes_array::<0x3c>()?;
        starts.push(NsdWorldStart {
            sector_index: read_u32_le(&raw_record, 0)?,
            transform: mat34_from(&raw_record, 4)?,
            field_34: read_u32_le(&raw_record, 0x34)?,
            field_38: read_u32_le(&raw_record, 0x38)?,
            raw_record,
        });
    }
    Ok(starts)
}

fn read_conversation_starts(
    cursor: &mut Reader<'_>,
    count: u32,
) -> Result<Vec<NsdConversationStart>, NsdError> {
    let mut starts = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let raw_record = cursor.bytes_array::<0x48>()?;
        starts.push(NsdConversationStart {
            sector_index: read_u32_le(&raw_record, 0)?,
            field_04: read_u32_le(&raw_record, 4)?,
            transform: mat34_from(&raw_record, 8)?,
            interest_position: Vec3 {
                x: read_f32_le(&raw_record, 0x2c)?,
                y: read_f32_le(&raw_record, 0x30)?,
                z: read_f32_le(&raw_record, 0x34)?,
            },
            interest_num: read_i32_le(&raw_record, 0x38)?,
            field_38: read_u32_le(&raw_record, 0x38)?,
            field_3c: read_u32_le(&raw_record, 0x3c)?,
            field_40: read_u32_le(&raw_record, 0x40)?,
            field_44: read_u32_le(&raw_record, 0x44)?,
            raw_record,
        });
    }
    Ok(starts)
}

fn read_environment(cursor: &mut Reader<'_>) -> Result<NsdEnvironment, NsdError> {
    let music_name = strip_extension(&cursor.fixed_string(0x20)?);
    let ambient_sound_name = strip_extension(&cursor.fixed_string(0x20)?);
    Ok(NsdEnvironment {
        music_name,
        ambient_sound_name,
        field_9c: cursor.u32()?,
        field_c0: cursor.u32()?,
        field_e4: cursor.u32()?,
        field_90: cursor.u32()?,
        field_70: cursor.u32()?,
        vector_74: cursor.vec3()?,
        field_80: cursor.u32()?,
        field_84: cursor.u32()?,
        field_88: cursor.u32()?,
        field_8c: cursor.u32()?,
        material_name: cursor.fixed_string(0x20)?,
        material_animation_name: cursor.fixed_string(0x20)?,
    })
}

fn checked_count(count: u32) -> Result<u32, NsdError> {
    if count > MAX_REASONABLE_RECORDS {
        return Err(NsdError::RecordCountTooLarge { count });
    }
    Ok(count)
}

fn vec3_from(data: &[u8], offset: usize) -> Result<Vec3, BinaryReadError> {
    Ok(Vec3 {
        x: read_f32_le(data, offset)?,
        y: read_f32_le(data, offset + 4)?,
        z: read_f32_le(data, offset + 8)?,
    })
}

fn mat34_from(data: &[u8], offset: usize) -> Result<Mat34, BinaryReadError> {
    let mut values = [0.0f32; 12];
    for (index, value) in values.iter_mut().enumerate() {
        *value = read_f32_le(data, offset + index * 4)?;
    }
    Ok(Mat34 { values })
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

    fn u16(&mut self) -> Result<u16, BinaryReadError> {
        let value = read_u16_le(self.data, self.offset)?;
        self.offset += 2;
        Ok(value)
    }

    fn u32(&mut self) -> Result<u32, BinaryReadError> {
        let value = read_u32_le(self.data, self.offset)?;
        self.offset += 4;
        Ok(value)
    }

    fn vec3(&mut self) -> Result<Vec3, BinaryReadError> {
        Ok(Vec3 {
            x: self.f32()?,
            y: self.f32()?,
            z: self.f32()?,
        })
    }

    fn f32(&mut self) -> Result<f32, BinaryReadError> {
        let value = read_f32_le(self.data, self.offset)?;
        self.offset += 4;
        Ok(value)
    }

    fn fixed_string(&mut self, size: usize) -> Result<String, BinaryReadError> {
        let value = read_c_string(self.data, self.offset, size)?;
        self.skip(size)?;
        Ok(value)
    }

    fn u32_vec(&mut self, count: u32) -> Result<Vec<u32>, BinaryReadError> {
        let mut values = Vec::with_capacity(count as usize);
        for _ in 0..count {
            values.push(self.u32()?);
        }
        Ok(values)
    }

    fn bytes_slice(&mut self, size: usize) -> Result<&'a [u8], BinaryReadError> {
        let end = self.offset.saturating_add(size);
        if end > self.data.len() {
            return Err(BinaryReadError::OutOfBounds {
                offset: self.offset,
                needed: size,
                len: self.data.len(),
            });
        }
        let bytes = &self.data[self.offset..end];
        self.offset = end;
        Ok(bytes)
    }

    fn bytes<const N: usize>(&mut self) -> Result<&'a [u8; N], BinaryReadError> {
        let bytes = self.bytes_slice(N)?;
        Ok(bytes.try_into().expect("slice length checked"))
    }

    fn bytes_array<const N: usize>(&mut self) -> Result<[u8; N], BinaryReadError> {
        Ok(*self.bytes::<N>()?)
    }

    fn skip(&mut self, bytes: usize) -> Result<(), BinaryReadError> {
        let end = self.offset.saturating_add(bytes);
        if end > self.data.len() {
            return Err(BinaryReadError::OutOfBounds {
                offset: self.offset,
                needed: bytes,
                len: self.data.len(),
            });
        }
        self.offset = end;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_fixed_string(bytes: &mut Vec<u8>, value: &str) {
        let mut buffer = [0u8; 0x20];
        buffer[..value.len()].copy_from_slice(value.as_bytes());
        bytes.extend_from_slice(&buffer);
    }

    #[test]
    fn parses_minimal_scene() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&NSD_MAGIC.to_le_bytes());
        bytes.extend_from_slice(&8_u32.to_le_bytes());
        push_fixed_string(&mut bytes, "primary");
        push_fixed_string(&mut bytes, "lighting");
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        bytes.extend_from_slice(&42_u32.to_le_bytes());
        let mut payload = [0u8; 0x20];
        payload[..8].copy_from_slice(b"template");
        bytes.extend_from_slice(&payload);
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        push_fixed_string(&mut bytes, "music.mp3");
        push_fixed_string(&mut bytes, "ambient.mp3");
        for _ in 0..5 {
            bytes.extend_from_slice(&0_u32.to_le_bytes());
        }
        bytes.extend_from_slice(&[0u8; 12]);
        for _ in 0..4 {
            bytes.extend_from_slice(&0_u32.to_le_bytes());
        }
        push_fixed_string(&mut bytes, "mat");
        push_fixed_string(&mut bytes, "anim");

        let scene = parse_nsd("scene.nsd", &bytes).unwrap();
        assert_eq!(scene.name, "scene");
        assert_eq!(scene.things.len(), 1);
        assert_eq!(
            scene.things[0].template_records[0].payload_string,
            "template"
        );
        assert_eq!(scene.environment.music_name, "music");
    }

    #[test]
    fn embedded_static_model_preserves_collision_plane_records() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&0_u32.to_le_bytes()); // materials
        bytes.extend_from_slice(&0_u32.to_le_bytes()); // vertices
        bytes.extend_from_slice(&0_u32.to_le_bytes()); // faces
        bytes.extend_from_slice(&0_u16.to_le_bytes()); // groups
        bytes.extend_from_slice(&0_u32.to_le_bytes()); // flags
        for value in [-10.0_f32, -20.0, -30.0, 10.0, 20.0, 30.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&2_u32.to_le_bytes());
        for value in [1.25_f32, -2.5, 3.75, 4.125, -5.5, 6.25, -7.0, 8.875] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }

        let mut reader = Reader::new(&bytes);
        let model = read_static_model(&mut reader, 0, 1).expect("embedded model");
        assert_eq!(
            model.collision_planes,
            vec![[1.25, -2.5, 3.75, 4.125], [-5.5, 6.25, -7.0, 8.875]]
        );
    }
}
