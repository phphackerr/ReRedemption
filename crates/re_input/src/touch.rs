/// Fraction of the joystick radius ignored around its centre.
pub const TOUCH_JOYSTICK_DEADZONE: f32 = 0.12;
/// Degrees of camera rotation per pixel of look-drag.
pub const TOUCH_LOOK_SENSITIVITY: f32 = 0.55;

/// Active touch contacts of the on-screen controls.
#[derive(Default)]
pub struct TouchInputState {
    pub joystick_touch: Option<u64>,
    pub joystick_position: [f32; 2],
    pub look_touch: Option<u64>,
    pub last_look_position: Option<[f32; 2]>,
    pub interact_touch: Option<u64>,
    pub console_touch: Option<u64>,
}

/// Screen placement of the on-screen controls.
#[derive(Debug, Clone, Copy)]
pub struct TouchControlLayout {
    pub joystick_center: [f32; 2],
    pub joystick_radius: f32,
    pub interact_center: [f32; 2],
    pub interact_radius: f32,
    pub console_center: [f32; 2],
    pub console_radius: f32,
}

impl TouchInputState {
    pub fn has_active_joystick(&self) -> bool {
        self.joystick_touch.is_some()
    }

    pub fn joystick_axis(&self, layout: TouchControlLayout) -> [f32; 2] {
        if self.joystick_touch.is_none() {
            return [0.0, 0.0];
        }
        let dx = self.joystick_position[0] - layout.joystick_center[0];
        let dy = self.joystick_position[1] - layout.joystick_center[1];
        let radius = layout.joystick_radius.max(1.0);
        let mut right = (dx / radius).clamp(-1.0, 1.0);
        let mut forward = (-dy / radius).clamp(-1.0, 1.0);
        let length = (right * right + forward * forward).sqrt();
        if length <= TOUCH_JOYSTICK_DEADZONE {
            return [0.0, 0.0];
        }
        if length > 1.0 {
            right /= length;
            forward /= length;
        }
        [right, forward]
    }
}

pub fn touch_control_layout(width: u32, height: u32) -> TouchControlLayout {
    let width = width.max(1) as f32;
    let height = height.max(1) as f32;
    let short = width.min(height);
    let joystick_radius = (short * 0.125).clamp(92.0, 150.0);
    let button_radius = (short * 0.092).clamp(78.0, 118.0);
    let margin = (short * 0.04).clamp(32.0, 56.0);
    TouchControlLayout {
        joystick_center: [margin + joystick_radius, height - margin - joystick_radius],
        joystick_radius,
        interact_center: [
            width - margin - button_radius,
            height - margin - button_radius,
        ],
        interact_radius: button_radius,
        console_center: [
            width - margin - button_radius * 0.72,
            margin + button_radius * 0.72,
        ],
        console_radius: button_radius * 0.72,
    }
}
