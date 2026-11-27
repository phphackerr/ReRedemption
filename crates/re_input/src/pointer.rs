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
}
