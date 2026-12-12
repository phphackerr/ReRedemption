use winit::dpi::PhysicalPosition;

/// Mouse state used for free-look and click-versus-drag detection.
#[derive(Debug, Default, Clone)]
pub struct PointerState {
    /// Free-look is active (right button held).
    pub looking: bool,
    pub last_cursor: Option<PhysicalPosition<f64>>,
    /// Cursor position when the right button went down.
    pub right_press_cursor: Option<PhysicalPosition<f64>>,
    /// The right button moved far enough to count as a drag rather than a click.
    pub right_dragged: bool,
    /// Raw mouse motion since the camera last read it, in mouse counts. It keeps coming while
    /// the cursor is held against a window edge.
    pub raw_motion: [f64; 2],
    /// The left button is down.
    pub left_button: bool,
    /// The middle button is down.
    pub middle_button: bool,
    /// The mouse button that holds free look is down.
    pub free_look_button: bool,
    /// The mouse button that holds the first-person view is down.
    pub first_person_button: bool,
}

impl PointerState {
    /// Returns and clears the raw mouse motion gathered since the last call.
    pub fn take_raw_motion(&mut self) -> [f32; 2] {
        let motion = std::mem::take(&mut self.raw_motion);
        [motion[0] as f32, motion[1] as f32]
    }
}
