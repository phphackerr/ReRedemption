//! Device input state shared by the desktop and touch frontends.
//!
//! This crate only tracks raw device state (keys held, pointer drag, touch
//! contacts) and derives generic quantities from it (movement axes, joystick
//! deflection). Mapping that state to game or UI actions is the caller's job.

mod camera;
mod geometry;
mod keyboard;
mod pad;
mod pointer;
mod touch;
mod touch_layout;

pub use camera::{
    AutoSlew, ControlScheme, PLAYER_CAMERA_AIM_HEIGHT, PLAYER_CAMERA_COLLISION_RADIUS,
    PLAYER_CAMERA_FAR_DISTANCE, PLAYER_CAMERA_KEY_RATE, PLAYER_CAMERA_NEAR_DISTANCE,
    PLAYER_CAMERA_PITCH_MAX_DEGREES, PLAYER_CAMERA_PITCH_MIN_DEGREES,
    PLAYER_CAMERA_ZOOM_PER_SECOND, PlayerCameraRig, ScreenEdges, clamp_first_person_pitch,
    clamp_pitch, ease_camera_distance, free_look_degrees, screen_edges_at,
};
pub use geometry::{point_in_circle, point_in_rect};
pub use keyboard::{KeyboardState, MovementAxes, MovementBindings};
pub use pad::{PadAct, PadButton, PadChange, PadInputState, next_place};
pub use pointer::PointerState;
pub use touch::{TouchAct, TouchButton, TouchInputState, TouchRole, stick_axis};
pub use touch_layout::{TouchArea, TouchLayout};

pub use winit::keyboard::KeyCode;
