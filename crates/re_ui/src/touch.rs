//! On-screen touch controls.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TouchOverlayFrame {
    pub controls: Vec<TouchOverlayControl>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TouchOverlayControl {
    pub label: String,
    pub center: [f32; 2],
    pub radius: f32,
    pub knob_center: Option<[f32; 2]>,
    pub active: bool,
}
