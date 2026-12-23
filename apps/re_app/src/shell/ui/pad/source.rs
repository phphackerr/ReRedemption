//! Where the news of the gamepads comes from.

#[cfg(not(target_os = "android"))]
use super::*;

#[cfg(target_os = "android")]
pub(crate) use crate::android_pad::PadSource;

/// The gamepads plugged into a computer.
#[cfg(not(target_os = "android"))]
#[derive(Default)]
pub(crate) struct PadSource {
    pads: Option<gilrs::Gilrs>,
    left: [f32; 2],
    right: [f32; 2],
}

#[cfg(not(target_os = "android"))]
impl PadSource {
    /// Begins to listen to the gamepads.
    pub(crate) fn start(&mut self) {
        match gilrs::Gilrs::new() {
            Ok(pads) => self.pads = Some(pads),
            Err(error) => tracing::warn!("no gamepads: {error}"),
        }
    }

    /// How soon there may be news, if there may be any.
    pub(crate) fn news_in(&self) -> Option<Duration> {
        let there = self.pads.as_ref()?.gamepads().next().is_some();
        Some(Duration::from_millis(if there { 8 } else { 500 }))
    }

    pub(crate) fn take(&mut self) -> Vec<PadChange> {
        use gilrs::{Axis, EventType};
        let mut changes = Vec::new();
        while let Some(event) = self.pads.as_mut().and_then(gilrs::Gilrs::next_event) {
            match event.event {
                EventType::ButtonPressed(button, _) => {
                    changes.extend(known(button).map(|button| PadChange::Button(button, true)));
                }
                EventType::ButtonReleased(button, _) => {
                    changes.extend(known(button).map(|button| PadChange::Button(button, false)));
                }
                EventType::AxisChanged(axis, value, _) => {
                    let (stick, way) = match axis {
                        Axis::LeftStickX => (&mut self.left, 0),
                        Axis::LeftStickY => (&mut self.left, 1),
                        Axis::RightStickX => (&mut self.right, 0),
                        Axis::RightStickY => (&mut self.right, 1),
                        _ => continue,
                    };
                    stick[way] = value;
                    changes.push(if matches!(axis, Axis::LeftStickX | Axis::LeftStickY) {
                        PadChange::LeftStick(self.left)
                    } else {
                        PadChange::RightStick(self.right)
                    });
                }
                EventType::Disconnected => {
                    (self.left, self.right) = Default::default();
                    changes.push(PadChange::Gone);
                }
                _ => {}
            }
        }
        changes
    }
}

#[cfg(not(target_os = "android"))]
fn known(button: gilrs::Button) -> Option<PadButton> {
    use gilrs::Button;
    Some(match button {
        Button::South => PadButton::South,
        Button::East => PadButton::East,
        Button::West => PadButton::West,
        Button::North => PadButton::North,
        Button::LeftTrigger => PadButton::LeftShoulder,
        Button::RightTrigger => PadButton::RightShoulder,
        Button::LeftTrigger2 => PadButton::LeftTrigger,
        Button::RightTrigger2 => PadButton::RightTrigger,
        Button::LeftThumb => PadButton::LeftStick,
        Button::RightThumb => PadButton::RightStick,
        Button::Start => PadButton::Start,
        Button::Select => PadButton::Select,
        Button::DPadUp => PadButton::Up,
        Button::DPadDown => PadButton::Down,
        Button::DPadLeft => PadButton::Left,
        Button::DPadRight => PadButton::Right,
        _ => return None,
    })
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// The thread that has the window is set up for dragging files, which the gamepads have to
    /// bear with.
    #[test]
    fn gamepads_are_listened_to_beside_a_window() {
        #[link(name = "ole32")]
        unsafe extern "system" {
            fn OleInitialize(reserved: *mut std::ffi::c_void) -> i32;
        }
        // SAFETY: nothing else has set up this thread, and nothing is passed.
        assert!(unsafe { OleInitialize(std::ptr::null_mut()) } >= 0);
        let mut source = PadSource::default();
        assert_eq!(source.news_in(), None);
        source.start();
        thread::sleep(Duration::from_millis(100));
        source.take();
        assert!(
            source.news_in().is_some(),
            "the gamepads are not listened to"
        );
    }
}
