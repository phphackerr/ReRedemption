#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat34 {
    pub values: [f32; 12],
}

impl Default for Mat34 {
    fn default() -> Self {
        Self {
            values: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        }
    }
}

impl From<[f32; 3]> for Vec3 {
    fn from(value: [f32; 3]) -> Self {
        Self {
            x: value[0],
            y: value[1],
            z: value[2],
        }
    }
}

impl From<Vec3> for glam::Vec3 {
    fn from(value: Vec3) -> Self {
        Self::new(value.x, value.y, value.z)
    }
}

impl From<glam::Vec3> for Vec3 {
    fn from(value: glam::Vec3) -> Self {
        Self {
            x: value.x,
            y: value.y,
            z: value.z,
        }
    }
}

pub fn nod_to_render_position(pos: Vec3) -> glam::Vec3 {
    glam::Vec3::new(pos.x, pos.z, -pos.y)
}

pub fn nod_to_render_normal(normal: Vec3) -> glam::Vec3 {
    glam::Vec3::new(normal.x, normal.z, -normal.y)
}

pub fn nod_to_render_uv(u: f32, v: f32) -> [f32; 2] {
    [u, 1.0 - v]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_sizes_match_clean_layer() {
        assert_eq!(std::mem::size_of::<Vec2>(), 0x08);
        assert_eq!(std::mem::size_of::<Vec3>(), 0x0c);
        assert_eq!(std::mem::size_of::<Mat34>(), 0x30);
    }
}
