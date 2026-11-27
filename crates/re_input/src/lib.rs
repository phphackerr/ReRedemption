//! Device input state shared by the desktop and touch frontends.
//!
//! This crate only tracks raw device state (keys held, pointer drag, touch
//! contacts) and derives generic quantities from it (movement axes, joystick
//! deflection). Mapping that state to game or UI actions is the caller's job.

mod geometry;
mod keyboard;
mod pointer;
mod touch;

pub use geometry::{point_in_circle, point_in_rect};
pub use keyboard::{KeyboardState, MovementAxes, MovementBindings};
pub use pointer::PointerState;
pub use touch::{
    TOUCH_JOYSTICK_DEADZONE, TOUCH_LOOK_SENSITIVITY, TouchControlLayout, TouchInputState,
    touch_control_layout,
};

pub use winit::keyboard::KeyCode;
