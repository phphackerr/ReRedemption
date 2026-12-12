use re_core::{
    BinaryReadError, Vec3, read_c_string, read_f32_le, read_i32_le, read_u16_le, read_u32_le,
};
use thiserror::Error;

const NIL_VERSION: u32 = 27;

#[derive(Debug, Error)]
pub enum NilError {
    #[error(transparent)]
    Binary(#[from] BinaryReadError),
    #[error("unsupported NIL version {version}, expected 27")]
    UnsupportedVersion { version: u32 },
    #[error("NIL lightmap {index} has too many pixels: {pixels}")]
    LightmapTooLarge { index: usize, pixels: u64 },
    #[error("NIL lightmap {index} RLE run overruns target pixel count")]
    LightmapRunOverrun { index: usize },
    #[error("NIL lightmap pixel count mismatch: {actual} pixels, expected {expected}")]
    LightmapPixelCountMismatch { actual: usize, expected: usize },
}

#[derive(Debug, Clone, PartialEq)]
pub struct NilPlane {
    pub normal: Vec3,
    pub distance: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NilBspNode {
    pub words: [u16; 4],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NilSectorVertex {
    pub vertex_index: u16,
    pub field_02: u16,
    pub flags: u32,
    pub payload_words: [u32; 4],
    pub raw: [u8; 0x18],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NilGroupItem {
    pub resource_index_raw: u32,
    pub value: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NilGroup {
    pub item_count: u8,
    pub surface_count: u16,
    pub vertex_count_hint: u16,
    pub material_index_raw: u32,
    pub flags: u32,
    pub items: Vec<NilGroupItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NilSurface {
    pub plane_index: u16,
    pub vertex_count: u8,
    pub path_node_index_raw: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NilPortal {
    pub linked_portal_index_raw: i32,
    pub linked_sector_index_raw: i32,
    pub vertices: [Vec3; 4],
    pub plane_point: Vec3,
    pub plane_normal: Vec3,
    pub runtime_field_4c_raw: u32,
    pub raw: [u8; 0x60],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NilAuxRecord {
    pub raw: [u8; 0x48],
}

#[derive(Debug, Clone, PartialEq)]
pub struct NilSector {
    pub flags: u32,
    pub ambient_color: Vec3,
    pub num_sector_planes: u8,
    pub num_surface_planes: u16,
    pub num_bsp_nodes: u16,
    pub num_vertices: u16,
    pub num_sector_vertices: u16,
    pub num_surfaces: u32,
    pub num_groups: u16,
    pub num_portals: u8,
    pub num_aux_records: u16,
    pub sector_planes: Vec<NilPlane>,
    pub surface_planes: Vec<NilPlane>,
    pub bsp_nodes: Vec<NilBspNode>,
    pub vertices: Vec<Vec3>,
    pub sector_vertices: Vec<NilSectorVertex>,
    pub groups: Vec<NilGroup>,
    pub surfaces: Vec<NilSurface>,
    pub portals: Vec<NilPortal>,
    pub aux_records: Vec<NilAuxRecord>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NilPathGraph {
    pub num_nodes: u32,
    pub total_links: u32,
    pub total_planes: u32,
    pub nodes: Vec<NilPathNode>,
}

/// A floor region of the path graph: a convex outline in the ground plane.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NilPathNode {
    /// The ways from this floor onto the ones beside it.
    pub links: Vec<NilPathLink>,
    /// Edge lines `[nx, ny, d]`: a point is inside where `nx * x + ny * y - d >= 0`.
    pub edges: Vec<[f32; 3]>,
}

/// A stretch of a floor's outline that is stepped over onto a neighbouring floor.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NilPathLink {
    pub flags: u16,
    /// The floor it leads to, if it names one the graph has.
    pub node: Option<u32>,
    pub length: f32,
    pub direction: [f32; 3],
    pub start: [f32; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NilLightmap {
    pub width: u16,
    pub height: u16,
    pub rgb565_pixels: Vec<u16>,
}

impl NilLightmap {
    pub fn pixel_count(&self) -> usize {
        usize::from(self.width) * usize::from(self.height)
    }

    pub fn to_rgba8888(&self) -> Result<Vec<u8>, NilError> {
        let expected = self.pixel_count();
        if self.rgb565_pixels.len() != expected {
            return Err(NilError::LightmapPixelCountMismatch {
                actual: self.rgb565_pixels.len(),
                expected,
            });
        }

        let mut rgba = Vec::with_capacity(expected * 4);
        for pixel in &self.rgb565_pixels {
            rgba.extend_from_slice(&decode_rgb565_to_rgba8888(*pixel));
        }
        Ok(rgba)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NilLightmapImage {
    pub width: u16,
    pub height: u16,
    pub rgb565_pixels: Vec<u16>,
    pub rgba_pixels: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NilWorld {
    pub name: String,
    pub magic: u32,
    pub version: u32,
    pub global_light_raw: [u8; 0x48],
    pub ambient_color: Vec3,
    pub materials: Vec<String>,
    pub sectors: Vec<NilSector>,
    pub path_graph: NilPathGraph,
    pub lightmaps: Vec<NilLightmap>,
}

pub fn parse_nil(name: impl Into<String>, bytes: &[u8]) -> Result<NilWorld, NilError> {
    let mut cursor = Reader::new(bytes);
    let magic = cursor.u32()?;
    let version = cursor.u32()?;
    if version != NIL_VERSION {
        return Err(NilError::UnsupportedVersion { version });
    }

    let global_light_raw = cursor.bytes_array::<0x48>()?;
    let ambient_color = cursor.vec3()?;
    let material_count = cursor.u32()? as usize;
    let mut materials = Vec::with_capacity(material_count);
    for _ in 0..material_count {
        materials.push(cursor.fixed_string(0x20)?);
    }

    let sector_count = cursor.u32()? as usize;
    let mut sectors = Vec::with_capacity(sector_count);
    for _ in 0..sector_count {
        sectors.push(read_sector(&mut cursor)?);
    }

    let path_graph = read_path_graph(&mut cursor)?;
    let lightmaps = read_lightmaps(&mut cursor)?;

    Ok(NilWorld {
        name: strip_extension(&name.into()),
        magic,
        version,
        global_light_raw,
        ambient_color,
        materials,
        sectors,
        path_graph,
        lightmaps,
    })
}

pub fn decode_rgb565_to_rgba8888(pixel: u16) -> [u8; 4] {
    [
        expand_5_to_8(pixel >> 11),
        expand_6_to_8(pixel >> 5),
        expand_5_to_8(pixel),
        0xff,
    ]
}

pub fn build_nil_lightmap_image(lightmap: &NilLightmap) -> Result<NilLightmapImage, NilError> {
    Ok(NilLightmapImage {
        width: lightmap.width,
        height: lightmap.height,
        rgb565_pixels: lightmap.rgb565_pixels.clone(),
        rgba_pixels: lightmap.to_rgba8888()?,
    })
}

pub fn build_nil_lightmap_images(world: &NilWorld) -> Result<Vec<NilLightmapImage>, NilError> {
    world
        .lightmaps
        .iter()
        .map(build_nil_lightmap_image)
        .collect()
}

fn read_sector(cursor: &mut Reader<'_>) -> Result<NilSector, NilError> {
    let flags = cursor.u32()?;
    let ambient_color = cursor.vec3()?;
    let num_sector_planes = cursor.u8()?;
    let sector_planes = read_planes(cursor, num_sector_planes as usize)?;
    let num_surface_planes = cursor.u16()?;
    let surface_planes = read_planes(cursor, num_surface_planes as usize)?;
    let num_bsp_nodes = cursor.u16()?;
    let bsp_nodes = read_bsp_nodes(cursor, num_bsp_nodes as usize)?;
    let num_vertices = cursor.u16()?;
    let vertices = read_vertices(cursor, num_vertices as usize)?;
    let num_sector_vertices = cursor.u16()?;
    let sector_vertices = read_sector_vertices(cursor, num_sector_vertices as usize)?;
    let num_surfaces = cursor.u32()?;
    let num_groups = cursor.u16()?;
    let groups = read_groups(cursor, num_groups as usize)?;
    let surfaces = read_surfaces(cursor, num_surfaces as usize)?;
    let num_portals = cursor.u8()?;
    let portals = read_portals(cursor, num_portals as usize)?;
    let num_aux_records = cursor.u16()?;
    let aux_records = read_aux_records(cursor, num_aux_records as usize)?;

    Ok(NilSector {
        flags,
        ambient_color,
        num_sector_planes,
        num_surface_planes,
        num_bsp_nodes,
        num_vertices,
        num_sector_vertices,
        num_surfaces,
        num_groups,
        num_portals,
        num_aux_records,
        sector_planes,
        surface_planes,
        bsp_nodes,
        vertices,
        sector_vertices,
        groups,
        surfaces,
        portals,
        aux_records,
    })
}

fn read_planes(cursor: &mut Reader<'_>, count: usize) -> Result<Vec<NilPlane>, NilError> {
    let mut planes = Vec::with_capacity(count);
    for _ in 0..count {
        planes.push(NilPlane {
            normal: cursor.vec3()?,
            distance: cursor.f32()?,
        });
    }
    Ok(planes)
}

fn read_bsp_nodes(cursor: &mut Reader<'_>, count: usize) -> Result<Vec<NilBspNode>, NilError> {
    let mut nodes = Vec::with_capacity(count);
    for _ in 0..count {
        nodes.push(NilBspNode {
            words: [cursor.u16()?, cursor.u16()?, cursor.u16()?, cursor.u16()?],
        });
    }
    Ok(nodes)
}

fn read_vertices(cursor: &mut Reader<'_>, count: usize) -> Result<Vec<Vec3>, NilError> {
    let mut vertices = Vec::with_capacity(count);
    for _ in 0..count {
        vertices.push(cursor.vec3()?);
    }
    Ok(vertices)
}

fn read_sector_vertices(
    cursor: &mut Reader<'_>,
    count: usize,
) -> Result<Vec<NilSectorVertex>, NilError> {
    let mut vertices = Vec::with_capacity(count);
    for _ in 0..count {
        let raw = cursor.bytes_array::<0x18>()?;
        vertices.push(NilSectorVertex {
            vertex_index: read_u16_le(&raw, 0)?,
            field_02: read_u16_le(&raw, 2)?,
            flags: read_u32_le(&raw, 4)?,
            payload_words: [
                read_u32_le(&raw, 8)?,
                read_u32_le(&raw, 12)?,
                read_u32_le(&raw, 16)?,
                read_u32_le(&raw, 20)?,
            ],
            raw,
        });
    }
    Ok(vertices)
}

fn read_groups(cursor: &mut Reader<'_>, count: usize) -> Result<Vec<NilGroup>, NilError> {
    let mut groups = Vec::with_capacity(count);
    for _ in 0..count {
        let surface_count = cursor.u16()?;
        let material_index_raw = cursor.u32()?;
        let item_count = cursor.u8()?;
        let flags = cursor.u32()?;
        let vertex_count_hint = cursor.u16()?;
        let mut items = Vec::with_capacity(item_count as usize);
        for _ in 0..item_count {
            items.push(NilGroupItem {
                resource_index_raw: cursor.u32()?,
                value: cursor.u16()?,
            });
        }
        groups.push(NilGroup {
            item_count,
            surface_count,
            vertex_count_hint,
            material_index_raw,
            flags,
            items,
        });
    }
    Ok(groups)
}

fn read_surfaces(cursor: &mut Reader<'_>, count: usize) -> Result<Vec<NilSurface>, NilError> {
    let mut surfaces = Vec::with_capacity(count);
    for _ in 0..count {
        surfaces.push(NilSurface {
            plane_index: cursor.u16()?,
            vertex_count: cursor.u8()?,
            path_node_index_raw: cursor.u32()?,
        });
    }
    Ok(surfaces)
}

fn read_portals(cursor: &mut Reader<'_>, count: usize) -> Result<Vec<NilPortal>, NilError> {
    let mut portals = Vec::with_capacity(count);
    for _ in 0..count {
        let raw = cursor.bytes_array::<0x60>()?;
        let vertices = [
            raw_vec3(&raw, 0x10)?,
            raw_vec3(&raw, 0x1c)?,
            raw_vec3(&raw, 0x28)?,
            raw_vec3(&raw, 0x34)?,
        ];
        portals.push(NilPortal {
            linked_portal_index_raw: read_i32_le(&raw, 8)?,
            linked_sector_index_raw: read_i32_le(&raw, 0x0c)?,
            vertices,
            plane_point: vertices[0],
            plane_normal: raw_vec3(&raw, 0x40)?,
            runtime_field_4c_raw: read_u32_le(&raw, 0x4c)?,
            raw,
        });
    }
    Ok(portals)
}

fn read_aux_records(cursor: &mut Reader<'_>, count: usize) -> Result<Vec<NilAuxRecord>, NilError> {
    let mut records = Vec::with_capacity(count);
    for _ in 0..count {
        records.push(NilAuxRecord {
            raw: cursor.bytes_array::<0x48>()?,
        });
    }
    Ok(records)
}

fn read_path_graph(cursor: &mut Reader<'_>) -> Result<NilPathGraph, NilError> {
    let num_nodes = cursor.u32()?;
    if num_nodes == 0 {
        return Ok(NilPathGraph::default());
    }

    let total_links = cursor.u32()?;
    let total_planes = cursor.u32()?;
    let mut nodes = Vec::with_capacity(num_nodes as usize);
    for _ in 0..num_nodes {
        let link_count = cursor.u8()?;
        let mut links = Vec::with_capacity(usize::from(link_count));
        for _ in 0..link_count {
            let flags = cursor.u16()?;
            let node = cursor.u32()?;
            links.push(NilPathLink {
                flags,
                node: (node < num_nodes).then_some(node),
                length: cursor.f32()?,
                direction: [cursor.f32()?, cursor.f32()?, cursor.f32()?],
                start: [cursor.f32()?, cursor.f32()?, cursor.f32()?],
            });
        }
        let plane_count = cursor.u8()? as usize;
        let mut edges = Vec::with_capacity(plane_count);
        for _ in 0..plane_count {
            edges.push([cursor.f32()?, cursor.f32()?, cursor.f32()?]);
        }
        nodes.push(NilPathNode { links, edges });
    }

    Ok(NilPathGraph {
        num_nodes,
        total_links,
        total_planes,
        nodes,
    })
}

fn read_lightmaps(cursor: &mut Reader<'_>) -> Result<Vec<NilLightmap>, NilError> {
    let count = cursor.u32()? as usize;
    let mut lightmaps = Vec::with_capacity(count);
    for index in 0..count {
        let width = cursor.u16()?;
        let height = cursor.u16()?;
        let pixel_count = u64::from(width) * u64::from(height);
        if pixel_count > u64::from(u32::MAX) {
            return Err(NilError::LightmapTooLarge {
                index,
                pixels: pixel_count,
            });
        }

        let mut rgb565_pixels = Vec::with_capacity(pixel_count as usize);
        while rgb565_pixels.len() < pixel_count as usize {
            let value = cursor.u16()?;
            rgb565_pixels.push(value);
            if value == 0 {
                let run = cursor.u16()? as usize;
                if rgb565_pixels.len() + run > pixel_count as usize {
                    return Err(NilError::LightmapRunOverrun { index });
                }
                rgb565_pixels.extend(std::iter::repeat_n(0, run));
            }
        }

        lightmaps.push(NilLightmap {
            width,
            height,
            rgb565_pixels,
        });
    }
    Ok(lightmaps)
}

fn expand_5_to_8(value: u16) -> u8 {
    let value = value & 0x1f;
    ((value << 3) | (value >> 2)) as u8
}

fn expand_6_to_8(value: u16) -> u8 {
    let value = value & 0x3f;
    ((value << 2) | (value >> 4)) as u8
}

fn raw_vec3(raw: &[u8], offset: usize) -> Result<Vec3, BinaryReadError> {
    Ok(Vec3 {
        x: read_f32_le(raw, offset)?,
        y: read_f32_le(raw, offset + 4)?,
        z: read_f32_le(raw, offset + 8)?,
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

    fn u8(&mut self) -> Result<u8, BinaryReadError> {
        let bytes = self.bytes::<1>()?;
        Ok(bytes[0])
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

    #[test]
    fn parses_minimal_nil_with_rle_lightmap() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&0x4c494e_u32.to_le_bytes());
        bytes.extend_from_slice(&27_u32.to_le_bytes());
        bytes.extend_from_slice(&[0u8; 0x48]);
        bytes.extend_from_slice(&1.0f32.to_le_bytes());
        bytes.extend_from_slice(&2.0f32.to_le_bytes());
        bytes.extend_from_slice(&3.0f32.to_le_bytes());
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        let mut material = [0u8; 0x20];
        material[..7].copy_from_slice(b"testmat");
        bytes.extend_from_slice(&material);
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        bytes.extend_from_slice(&4_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&0x1234_u16.to_le_bytes());
        bytes.extend_from_slice(&0_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&0xabcd_u16.to_le_bytes());

        let world = parse_nil("world.nil", &bytes).unwrap();
        assert_eq!(world.name, "world");
        assert_eq!(world.materials, ["testmat"]);
        assert_eq!(world.sectors.len(), 0);
        assert_eq!(world.lightmaps.len(), 1);
        assert_eq!(world.lightmaps[0].width, 4);
        assert_eq!(world.lightmaps[0].rgb565_pixels, [0x1234, 0, 0, 0xabcd]);
    }

    #[test]
    fn expands_rgb565_to_rgba8888() {
        assert_eq!(decode_rgb565_to_rgba8888(0xf800), [0xff, 0x00, 0x00, 0xff]);
        assert_eq!(decode_rgb565_to_rgba8888(0x07e0), [0x00, 0xff, 0x00, 0xff]);
        assert_eq!(decode_rgb565_to_rgba8888(0x001f), [0x00, 0x00, 0xff, 0xff]);
    }
}
