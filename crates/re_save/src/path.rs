//! How a thing stands on its way between the frames of its scene.

/// The thing is on its way.
const MOVING: u32 = 1;
/// It turns about a frame rather than goes to one.
const PIVOTS: u32 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PathState {
    pub flags: u32,
    /// The transform the thing began to turn from, placed as seen from the pivot.
    pub pivot_from: [f32; 12],
    pub pivot: [f32; 3],
    pub from: [f32; 3],
    /// How far off the goal was when the thing set out.
    pub delta: [f32; 3],
    pub from_angles: [f32; 3],
    pub angle_delta: [f32; 3],
    /// The angles the thing stands at, or has turned by about its pivot.
    pub angles: [f32; 3],
    /// How much of the way is done, up to 1, and how much of it a second does.
    pub progress: f32,
    pub rate: f32,
    pub goal_frame: i32,
    pub current_frame: i32,
    pub spare: u32,
}

impl PathState {
    pub fn is_moving(&self) -> bool {
        self.flags & MOVING != 0
    }

    pub fn pivots(&self) -> bool {
        self.flags & PIVOTS != 0
    }

    /// Sets out for `frame` in a straight line.
    pub fn go(&mut self, frame: i32, rate: f32) {
        self.flags = self.flags & !PIVOTS | MOVING;
        self.set_out(frame, rate);
    }

    /// Begins to turn about `frame`.
    pub fn turn(&mut self, frame: i32, rate: f32) {
        self.flags |= MOVING | PIVOTS;
        self.set_out(frame, rate);
    }

    fn set_out(&mut self, frame: i32, rate: f32) {
        self.progress = 0.0;
        self.goal_frame = frame;
        self.rate = rate;
    }

    /// Takes the thing to where it is with `progress` of the way done.
    pub fn advance(&mut self, progress: f32) {
        self.progress = progress;
        let from = if self.pivots() {
            [0.0; 3]
        } else {
            self.from_angles
        };
        self.angles = std::array::from_fn(|i| from[i] + self.angle_delta[i] * progress);
    }

    pub fn arrive(&mut self) {
        self.current_frame = self.goal_frame;
        self.flags &= !(MOVING | PIVOTS);
    }

    pub fn stop(&mut self) {
        self.flags &= !MOVING;
    }

    pub(crate) fn read(bytes: &[u8; 144]) -> Self {
        let mut words = bytes
            .chunks_exact(4)
            .map(|word| u32::from_le_bytes([word[0], word[1], word[2], word[3]]));
        let mut next = || words.next().unwrap_or_default();
        fn floats<const N: usize>(next: &mut impl FnMut() -> u32) -> [f32; N] {
            std::array::from_fn(|_| f32::from_bits(next()))
        }
        Self {
            flags: next(),
            pivot_from: floats(&mut next),
            pivot: floats(&mut next),
            from: floats(&mut next),
            delta: floats(&mut next),
            from_angles: floats(&mut next),
            angle_delta: floats(&mut next),
            angles: floats(&mut next),
            progress: f32::from_bits(next()),
            rate: f32::from_bits(next()),
            goal_frame: next() as i32,
            current_frame: next() as i32,
            spare: next(),
        }
    }

    pub(crate) fn write(&self, bytes: &mut [u8; 144]) {
        let floats = self
            .pivot_from
            .iter()
            .chain(&self.pivot)
            .chain(&self.from)
            .chain(&self.delta)
            .chain(&self.from_angles)
            .chain(&self.angle_delta)
            .chain(&self.angles)
            .chain([&self.progress, &self.rate])
            .map(|value| value.to_bits());
        let words = std::iter::once(self.flags).chain(floats).chain([
            self.goal_frame as u32,
            self.current_frame as u32,
            self.spare,
        ]);
        for (slot, word) in bytes.chunks_exact_mut(4).zip(words) {
            slot.copy_from_slice(&word.to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_written_as_it_was_read() {
        let bytes: [u8; 144] = std::array::from_fn(|i| i as u8);
        let mut written = [0; 144];
        PathState::read(&bytes).write(&mut written);
        assert_eq!(written, bytes);
    }

    #[test]
    fn a_thing_that_arrived_stands_at_its_goal() {
        let mut path = PathState {
            angles: [0.0, 0.0, 90.0],
            from_angles: [0.0, 0.0, 90.0],
            angle_delta: [0.0, 0.0, -90.0],
            ..Default::default()
        };
        path.go(2, 0.5);
        path.advance(0.5);
        assert_eq!((path.angles[2], path.current_frame), (45.0, 0));
        path.advance(1.0);
        path.arrive();
        assert!(!path.is_moving());
        assert_eq!((path.angles[2], path.current_frame), (0.0, 2));
        // About a pivot the angles tell how far it has turned.
        path.turn(1, 1.0);
        path.advance(0.5);
        assert!(path.is_moving() && path.pivots());
        assert_eq!(path.angles[2], -45.0);
    }
}
