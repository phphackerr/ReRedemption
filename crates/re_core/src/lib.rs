pub mod binary;
pub mod clock;
pub mod math;
pub mod path;
pub mod rng;
pub mod text;

pub use binary::{
    BinaryReadError, read_c_string, read_f32_le, read_i16_le, read_i32_le, read_u16_le, read_u32_le,
};
pub use math::{Mat34, Vec2, Vec3};
pub use path::{join_asset_path, normalize_asset_path};
pub use text::decode_game_text;

pub type Guid = u32;
pub type Milliseconds = u32;
