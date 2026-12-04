use std::collections::BTreeSet;

use winit::keyboard::KeyCode;

/// Keys currently held down.
#[derive(Debug, Default, Clone)]
pub struct KeyboardState {
    pressed: BTreeSet<KeyCode>,
}

impl KeyboardState {
    pub fn press(&mut self, key: KeyCode) {
        self.pressed.insert(key);
    }

    pub fn release(&mut self, key: KeyCode) {
        self.pressed.remove(&key);
    }

    /// Forget every held key, e.g. when focus moves to a modal UI.
    pub fn clear(&mut self) {
        self.pressed.clear();
    }

    pub fn is_pressed(&self, key: KeyCode) -> bool {
        self.pressed.contains(&key)
    }

    pub fn any_pressed(&self, keys: &[KeyCode]) -> bool {
        keys.iter().any(|key| self.pressed.contains(key))
    }

    pub fn shift(&self) -> bool {
        self.any_pressed(&[KeyCode::ShiftLeft, KeyCode::ShiftRight])
    }

    pub fn control(&self) -> bool {
        self.any_pressed(&[KeyCode::ControlLeft, KeyCode::ControlRight])
    }

    pub fn alt(&self) -> bool {
        self.any_pressed(&[KeyCode::AltLeft, KeyCode::AltRight])
    }

    pub fn space(&self) -> bool {
        self.is_pressed(KeyCode::Space)
    }

    /// `+1` when only `positive` is held, `-1` when only `negative` is held, otherwise `0`.
    pub fn axis(&self, positive: KeyCode, negative: KeyCode) -> f32 {
        let mut value = 0.0;
        if self.is_pressed(positive) {
            value += 1.0;
        }
        if self.is_pressed(negative) {
            value -= 1.0;
        }
        value
    }
}

/// Keys that drive free movement (player or debug camera).
#[derive(Debug, Clone, Copy)]
pub struct MovementBindings {
    pub forward: KeyCode,
    pub back: KeyCode,
    pub left: KeyCode,
    pub right: KeyCode,
    pub up: KeyCode,
    pub down: KeyCode,
}

impl Default for MovementBindings {
    fn default() -> Self {
        Self {
            forward: KeyCode::KeyW,
            back: KeyCode::KeyS,
            left: KeyCode::KeyA,
            right: KeyCode::KeyD,
            up: KeyCode::KeyE,
            down: KeyCode::KeyQ,
        }
    }
}

/// Movement intent in local space, each component in `-1..=1`.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct MovementAxes {
    /// Positive values move left (matches the camera's local right axis sign).
    pub right: f32,
    pub forward: f32,
    pub up: f32,
}

impl MovementBindings {
    pub fn axes(&self, keys: &KeyboardState) -> MovementAxes {
        MovementAxes {
            right: -keys.axis(self.right, self.left),
            forward: keys.axis(self.forward, self.back),
            up: keys.axis(self.up, self.down),
        }
    }

    /// Whether any movement key is held.
    pub fn is_active(&self, keys: &KeyboardState) -> bool {
        keys.any_pressed(&[
            self.forward,
            self.back,
            self.left,
            self.right,
            self.up,
            self.down,
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opposing_keys_cancel_and_release_clears_axis() {
        let bindings = MovementBindings::default();
        let mut keys = KeyboardState::default();
        keys.press(KeyCode::KeyW);
        keys.press(KeyCode::KeyA);
        assert_eq!(
            bindings.axes(&keys),
            MovementAxes {
                right: 1.0,
                forward: 1.0,
                up: 0.0
            }
        );
        keys.press(KeyCode::KeyD);
        assert_eq!(bindings.axes(&keys).right, 0.0);
        keys.clear();
        assert!(!bindings.is_active(&keys));
    }
}
