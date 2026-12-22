//! Player control and visual state.

#[derive(Debug, Clone)]
pub(crate) struct WindowPlayerState {
    pub(crate) controller: re_game::PlayerController,
    pub(crate) collision: re_game::WorldCollisionMesh,
    pub(crate) collision_triangle_foley_ids: Vec<Option<u8>>,
    pub(crate) current_sector_index: Option<u32>,
    pub(crate) visual: Option<WindowPlayerVisualState>,
    pub(crate) enabled: bool,
    pub(crate) noclip: bool,
    pub(crate) health: f32,
    pub(crate) max_health: f32,
}

impl WindowPlayerState {
    /// What the surface of a hit triangle sounds like. One without a material sounds like wood.
    pub(crate) fn surface_foley_id(&self, triangle_index: usize) -> u8 {
        self.collision
            .source_triangle(triangle_index)
            .and_then(|source| *self.collision_triangle_foley_ids.get(source)?)
            .unwrap_or(7)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WindowPlayerVisualState {
    pub(crate) thing_index: usize,
    pub(crate) thing_guid: u32,
    pub(crate) position: [f32; 3],
    pub(crate) yaw_degrees: f32,
    pub(crate) motion_mode: i32,
    pub(crate) motion_speed: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WindowPlayerVisualUpdate {
    pub(crate) thing_index: usize,
    pub(crate) old_position: [f32; 3],
    pub(crate) new_position: [f32; 3],
    pub(crate) old_yaw_degrees: f32,
    pub(crate) new_yaw_degrees: f32,
}
