use re_core::{
    BinaryReadError, Mat34, Vec2, Vec3, read_c_string, read_f32_le, read_i16_le, read_i32_le,
    read_u16_le, read_u32_le,
};
use thiserror::Error;

pub const NOD_VERSION: u32 = 7;
pub const NOD_MODEL_HAS_LOD: u32 = 0x01;
pub const NOD_MODEL_INLINE: u32 = 0x02;
pub const NOD_MODEL_STATIC: u32 = 0x04;
pub const NOD_GROUP_HAS_LOD: u16 = 0x01;
pub const NOD_GROUP_NO_WEIGHTS: u16 = 0x02;
pub const NOD_GROUP_NO_SKINNING: u16 = 0x04;
pub const NOD_GROUP_MULTITEXTURE: u16 = 0x08;
const NOD_GROUP_DISK_FLAG_MASK: u16 = NOD_GROUP_HAS_LOD | NOD_GROUP_NO_WEIGHTS;

#[derive(Debug, Error)]
pub enum NodError {
    #[error(transparent)]
    Binary(#[from] BinaryReadError),
    #[error("unsupported NOD version {version}, expected 7")]
    UnsupportedVersion { version: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds3 {
    pub min: Vec3,
    pub max: Vec3,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodBone {
    pub rest_translate: Vec3,
    pub rest_matrix_inverse: Mat34,
    pub sibling_id: i16,
    pub child_id: i16,
    pub parent_id: i16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodMeshGroup {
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
pub struct NodVertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    pub weight: f32,
    pub bone_num: u8,
    pub reserved: [u8; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodFace {
    pub vertex_indices: [u16; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodModel {
    pub name: String,
    pub version: u32,
    pub flags: u32,
    pub bounds: Bounds3,
    pub materials: Vec<String>,
    pub bones: Vec<NodBone>,
    pub mesh_names: Vec<String>,
    pub vertices: Vec<NodVertex>,
    pub lod_collapse_indices: Vec<u16>,
    pub faces: Vec<NodFace>,
    pub groups: Vec<NodMeshGroup>,
    pub num_vertices: u32,
    pub num_faces: u32,
}

impl NodModel {
    pub fn has_lod(&self) -> bool {
        (self.flags & NOD_MODEL_HAS_LOD) != 0
    }

    pub fn is_static(&self) -> bool {
        (self.flags & NOD_MODEL_STATIC) != 0
    }
}

pub fn parse_nod(name: impl Into<String>, bytes: &[u8]) -> Result<NodModel, NodError> {
    let mut cursor = Reader::new(bytes);

    let version = cursor.u32()?;
    if version != NOD_VERSION {
        return Err(NodError::UnsupportedVersion { version });
    }

    let material_count = cursor.u32()? as usize;
    let mut materials = Vec::with_capacity(material_count);
    for _ in 0..material_count {
        materials.push(cursor.fixed_string(0x20)?);
    }

    let num_bones = cursor.u16()? as usize;
    let num_meshes = cursor.u16()? as usize;
    let num_vertices = cursor.u32()?;
    let num_faces = cursor.u32()?;
    let num_groups = cursor.u16()? as usize;
    let flags = cursor.u32()?;
    let bounds = Bounds3 {
        min: cursor.vec3()?,
        max: cursor.vec3()?,
    };

    let mut bones = Vec::with_capacity(num_bones);
    for _ in 0..num_bones {
        bones.push(read_bone(&mut cursor)?);
    }

    let mut mesh_names = Vec::with_capacity(num_meshes);
    for _ in 0..num_meshes {
        mesh_names.push(cursor.fixed_string(0x20)?);
    }

    let mut vertices = Vec::with_capacity(num_vertices as usize);
    for _ in 0..num_vertices {
        vertices.push(read_vertex(&mut cursor)?);
    }

    let mut lod_collapse_indices = Vec::new();
    if (flags & NOD_MODEL_HAS_LOD) != 0 {
        lod_collapse_indices.reserve(num_vertices as usize);
        for _ in 0..num_vertices {
            lod_collapse_indices.push(cursor.u16()?);
        }
    }

    let mut faces = Vec::with_capacity(num_faces as usize);
    for _ in 0..num_faces {
        faces.push(NodFace {
            vertex_indices: [cursor.u16()?, cursor.u16()?, cursor.u16()?],
        });
    }

    let mut groups = Vec::with_capacity(num_groups);
    let mut first_face = 0u32;
    let mut first_vertex = 0u32;
    for _ in 0..num_groups {
        let mut group = read_group(&mut cursor)?;
        group.first_face = first_face;
        group.first_vertex = first_vertex;
        first_face += u32::from(group.num_faces);
        first_vertex += u32::from(group.num_vertices);
        groups.push(group);
    }

    Ok(NodModel {
        name: strip_extension(&name.into()),
        version,
        flags,
        bounds,
        materials,
        bones,
        mesh_names,
        vertices,
        lod_collapse_indices,
        faces,
        groups,
        num_vertices,
        num_faces,
    })
}

fn read_bone(cursor: &mut Reader<'_>) -> Result<NodBone, NodError> {
    let rest_translate = cursor.vec3()?;
    let mut values = [0.0f32; 12];
    for value in &mut values {
        *value = cursor.f32()?;
    }
    let sibling_id = cursor.i16()?;
    let child_id = cursor.i16()?;
    let parent_id = cursor.i16()?;

    Ok(NodBone {
        rest_translate,
        rest_matrix_inverse: Mat34 { values },
        sibling_id,
        child_id,
        parent_id,
    })
}

fn read_vertex(cursor: &mut Reader<'_>) -> Result<NodVertex, NodError> {
    let data = cursor.bytes::<0x28>()?;
    Ok(NodVertex {
        position: Vec3 {
            x: read_f32_le(data, 0)?,
            y: read_f32_le(data, 4)?,
            z: read_f32_le(data, 8)?,
        },
        normal: Vec3 {
            x: read_f32_le(data, 0x0c)?,
            y: read_f32_le(data, 0x10)?,
            z: read_f32_le(data, 0x14)?,
        },
        uv: Vec2 {
            x: read_f32_le(data, 0x18)?,
            y: read_f32_le(data, 0x1c)?,
        },
        weight: read_f32_le(data, 0x20)?,
        bone_num: data[0x24],
        reserved: [data[0x25], data[0x26], data[0x27]],
    })
}

fn read_group(cursor: &mut Reader<'_>) -> Result<NodMeshGroup, NodError> {
    let data = cursor.bytes::<0x1c>()?;
    let raw_flags = read_u16_le(data, 0x16)?;
    Ok(NodMeshGroup {
        material_id: read_i32_le(data, 0)?,
        first_face: 0,
        first_vertex: 0,
        num_faces: read_u16_le(data, 0x10)?,
        num_vertices: read_u16_le(data, 0x12)?,
        min_vertices: read_u16_le(data, 0x14)?,
        flags: raw_flags & NOD_GROUP_DISK_FLAG_MASK,
        bone_num: data[0x18],
        mesh_num: data[0x19],
    })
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

    fn i16(&mut self) -> Result<i16, BinaryReadError> {
        let value = read_i16_le(self.data, self.offset)?;
        self.offset += 2;
        Ok(value)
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

    fn vec3(&mut self) -> Result<Vec3, BinaryReadError> {
        Ok(Vec3 {
            x: self.f32()?,
            y: self.f32()?,
            z: self.f32()?,
        })
    }

    fn fixed_string(&mut self, size: usize) -> Result<String, BinaryReadError> {
        let value = read_c_string(self.data, self.offset, size)?;
        self.skip(size)?;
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
    fn parses_minimal_nod() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&7_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        push_fixed_string(&mut bytes, "mat");
        bytes.extend_from_slice(&0_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&3_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&[0u8; 24]);
        push_fixed_string(&mut bytes, "mesh");
        for index in 0..3 {
            bytes.extend_from_slice(&(index as f32).to_le_bytes());
            bytes.extend_from_slice(&0.0f32.to_le_bytes());
            bytes.extend_from_slice(&0.0f32.to_le_bytes());
            bytes.extend_from_slice(&0.0f32.to_le_bytes());
            bytes.extend_from_slice(&1.0f32.to_le_bytes());
            bytes.extend_from_slice(&0.0f32.to_le_bytes());
            bytes.extend_from_slice(&0.0f32.to_le_bytes());
            bytes.extend_from_slice(&0.0f32.to_le_bytes());
            bytes.extend_from_slice(&1.0f32.to_le_bytes());
            bytes.extend_from_slice(&[0, 0, 0, 0]);
        }
        bytes.extend_from_slice(&0_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&2_u16.to_le_bytes());
        bytes.extend_from_slice(&0_i32.to_le_bytes());
        bytes.extend_from_slice(&[0u8; 12]);
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&3_u16.to_le_bytes());
        bytes.extend_from_slice(&0_u16.to_le_bytes());
        bytes.extend_from_slice(&0xcdcf_u16.to_le_bytes());
        bytes.extend_from_slice(&0_u8.to_le_bytes());
        bytes.extend_from_slice(&0_u8.to_le_bytes());
        bytes.extend_from_slice(&[0u8; 2]);

        let model = parse_nod("model.nod", &bytes).unwrap();
        assert_eq!(model.name, "model");
        assert_eq!(model.materials, ["mat"]);
        assert_eq!(model.mesh_names, ["mesh"]);
        assert_eq!(model.vertices.len(), 3);
        assert_eq!(model.faces[0].vertex_indices, [0, 1, 2]);
        assert_eq!(model.groups[0].num_vertices, 3);
        assert_eq!(
            model.groups[0].flags,
            NOD_GROUP_HAS_LOD | NOD_GROUP_NO_WEIGHTS
        );
    }
}
