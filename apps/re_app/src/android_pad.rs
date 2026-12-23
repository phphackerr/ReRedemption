//! Gamepads on Android.
//!
//! The window library makes touches of whatever moves, a gamepad's sticks included, and tells
//! nothing of its triggers and its second stick. So what a gamepad sends is taken out of the
//! activity's queue of input before the library gets to see it.

use crate::*;
use ndk_sys::{AInputEvent, AInputQueue};
use re_input::{PadButton, PadChange};
use std::ffi::CStr;
use std::sync::{Mutex, OnceLock};

/// What the gamepads did since it was last asked for.
static NEWS: Mutex<Vec<PadChange>> = Mutex::new(Vec::new());
/// The arrows and the triggers that are moved like sticks, as they were last.
static MOVED: Mutex<[bool; 6]> = Mutex::new([false; 6]);

const MOVED_BUTTONS: [PadButton; 6] = [
    PadButton::Left,
    PadButton::Right,
    PadButton::Up,
    PadButton::Down,
    PadButton::LeftTrigger,
    PadButton::RightTrigger,
];
/// A trigger counts as pressed from here on, and until it is back at the second.
const TRIGGER: [f32; 2] = [0.5, 0.3];

/// The gamepads known to the system, as far as they were heard of.
#[derive(Default)]
pub(crate) struct PadSource;

impl PadSource {
    pub(crate) fn start(&mut self) {}

    /// News of a gamepad wakes the game by itself.
    pub(crate) fn news_in(&self) -> Option<Duration> {
        None
    }

    pub(crate) fn take(&mut self) -> Vec<PadChange> {
        NEWS.lock()
            .map(|mut news| std::mem::take(&mut *news))
            .unwrap_or_default()
    }
}

type GetEvent = unsafe extern "C" fn(*mut AInputQueue, *mut *mut AInputEvent) -> i32;

/// The system's own function of the name below.
fn system_get_event() -> Option<GetEvent> {
    static FOUND: OnceLock<Option<GetEvent>> = OnceLock::new();
    const LIBRARY: &CStr = c"libandroid.so";
    const NAME: &CStr = c"AInputQueue_getEvent";
    *FOUND.get_or_init(|| {
        // SAFETY: both names are strings of C, and the function has had this shape since the
        // first version of the system.
        unsafe {
            let library = libc::dlopen(LIBRARY.as_ptr(), libc::RTLD_NOW);
            if library.is_null() {
                return None;
            }
            let found = libc::dlsym(library, NAME.as_ptr());
            (!found.is_null()).then(|| std::mem::transmute::<*mut libc::c_void, GetEvent>(found))
        }
    })
}

/// Stands before the system's function: the window library, which is linked into the same file
/// as this, calls this one. Gives it all events but those of gamepads.
///
/// # Safety
/// As for the system's function: `queue` is the queue of the activity, and `event` has room
/// for a pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn AInputQueue_getEvent(
    queue: *mut AInputQueue,
    event: *mut *mut AInputEvent,
) -> i32 {
    let Some(get_event) = system_get_event() else {
        return -1;
    };
    loop {
        // SAFETY: the caller vouches for both.
        let status = unsafe { get_event(queue, event) };
        if status < 0 {
            return status;
        }
        // SAFETY: the system has just put an event there, which stays until it is finished.
        unsafe {
            if !hear(*event) {
                return status;
            }
            ndk_sys::AInputQueue_finishEvent(queue, *event, 1);
        }
    }
}

/// Notes what a gamepad did. Returns `false` for the events of anything else.
///
/// # Safety
/// `event` is an event that is not finished.
unsafe fn hear(event: *const AInputEvent) -> bool {
    const GAMEPAD: u32 = 0x401;
    const JOYSTICK: u32 = 0x0100_0010;
    // SAFETY: the caller vouches for the event; what is asked of it fits its type.
    unsafe {
        let source = ndk_sys::AInputEvent_getSource(event) as u32;
        let comes_from = |kind: u32| source & kind == kind;
        match ndk_sys::AInputEvent_getType(event) as u32 {
            ndk_sys::AINPUT_EVENT_TYPE_KEY => {
                let code = ndk_sys::AKeyEvent_getKeyCode(event);
                let Some(button) = button_of(code, comes_from(GAMEPAD) || comes_from(JOYSTICK))
                else {
                    return false;
                };
                let action = ndk_sys::AKeyEvent_getAction(event) as u32;
                let down = action == ndk_sys::AKEY_EVENT_ACTION_DOWN;
                tell([PadChange::Button(button, down)]);
                true
            }
            ndk_sys::AINPUT_EVENT_TYPE_MOTION if comes_from(JOYSTICK) => {
                hear_sticks(|axis| ndk_sys::AMotionEvent_getAxisValue(event, axis as i32, 0));
                true
            }
            _ => false,
        }
    }
}

fn hear_sticks(at: impl Fn(u32) -> f32) {
    use ndk_sys::*;
    let up = |axis| 0.0 - at(axis);
    tell([
        PadChange::LeftStick([at(AMOTION_EVENT_AXIS_X), up(AMOTION_EVENT_AXIS_Y)]),
        PadChange::RightStick([at(AMOTION_EVENT_AXIS_Z), up(AMOTION_EVENT_AXIS_RZ)]),
    ]);
    let across = at(AMOTION_EVENT_AXIS_HAT_X);
    let along = at(AMOTION_EVENT_AXIS_HAT_Y);
    let left = at(AMOTION_EVENT_AXIS_LTRIGGER).max(at(AMOTION_EVENT_AXIS_BRAKE));
    let right = at(AMOTION_EVENT_AXIS_RTRIGGER).max(at(AMOTION_EVENT_AXIS_GAS));
    let Ok(mut moved) = MOVED.lock() else {
        return;
    };
    let pulled = |now: f32, before: bool| now > TRIGGER[usize::from(before)];
    let now = [
        across < -0.5,
        across > 0.5,
        along < -0.5,
        along > 0.5,
        pulled(left, moved[4]),
        pulled(right, moved[5]),
    ];
    for ((button, now), before) in MOVED_BUTTONS.into_iter().zip(now).zip(*moved) {
        if now != before {
            tell([PadChange::Button(button, now)]);
        }
    }
    *moved = now;
}

fn tell<const COUNT: usize>(changes: [PadChange; COUNT]) {
    if let Ok(mut news) = NEWS.lock() {
        news.extend(changes);
    }
}

/// The button with this code. The arrows are a gamepad's only when they come from one.
fn button_of(code: i32, from_pad: bool) -> Option<PadButton> {
    use ndk_sys::*;
    Some(match code as u32 {
        AKEYCODE_BUTTON_A => PadButton::South,
        AKEYCODE_BUTTON_B => PadButton::East,
        AKEYCODE_BUTTON_X => PadButton::West,
        AKEYCODE_BUTTON_Y => PadButton::North,
        AKEYCODE_BUTTON_L1 => PadButton::LeftShoulder,
        AKEYCODE_BUTTON_R1 => PadButton::RightShoulder,
        AKEYCODE_BUTTON_L2 => PadButton::LeftTrigger,
        AKEYCODE_BUTTON_R2 => PadButton::RightTrigger,
        AKEYCODE_BUTTON_THUMBL => PadButton::LeftStick,
        AKEYCODE_BUTTON_THUMBR => PadButton::RightStick,
        AKEYCODE_BUTTON_START => PadButton::Start,
        AKEYCODE_BUTTON_SELECT => PadButton::Select,
        AKEYCODE_DPAD_UP if from_pad => PadButton::Up,
        AKEYCODE_DPAD_DOWN if from_pad => PadButton::Down,
        AKEYCODE_DPAD_LEFT if from_pad => PadButton::Left,
        AKEYCODE_DPAD_RIGHT if from_pad => PadButton::Right,
        _ => return None,
    })
}
