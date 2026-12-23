//! Where the things for the fingers stand on the screen.

use crate::TouchButton;

/// The smallest and the largest part of the screen's height a unit of the layout takes.
const UNITS_IN_HEIGHT: [f32; 2] = [480.0, 330.0];

/// A round or a square place on the screen, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchArea {
    /// Its middle and its radius.
    Round([f32; 2], f32),
    /// Its left, its top, its width and its height.
    Square([f32; 4]),
}

impl TouchArea {
    /// Whether `point` is on it or no further than `margin` from it.
    pub fn covers(self, point: [f32; 2], margin: f32) -> bool {
        match self {
            Self::Round([x, y], radius) => (point[0] - x).hypot(point[1] - y) <= radius + margin,
            Self::Square([x, y, width, height]) => {
                point[0] >= x - margin
                    && point[0] < x + width + margin
                    && point[1] >= y - margin
                    && point[1] < y + height + margin
            }
        }
    }

    pub fn middle(self) -> [f32; 2] {
        match self {
            Self::Round(middle, _) => middle,
            Self::Square([x, y, width, height]) => [x + width * 0.5, y + height * 0.5],
        }
    }

    fn mirrored(self, screen_width: f32) -> Self {
        match self {
            Self::Round([x, y], radius) => Self::Round([screen_width - x, y], radius),
            Self::Square([x, y, width, height]) => {
                Self::Square([screen_width - x - width, y, width, height])
            }
        }
    }
}

/// The layout for one screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchLayout {
    pub width: f32,
    pub height: f32,
    /// Pixels in a unit: about a sixth of a millimetre on a phone.
    pub unit: f32,
    /// The stick on the right and the strikes on the left.
    pub left_handed: bool,
    /// Cells of the belt.
    pub belt_cells: u32,
}

impl TouchLayout {
    /// The layout for a screen with `density` pixels in a unit, its things drawn `size` times
    /// as big as usual.
    pub fn new(
        [width, height]: [u32; 2],
        density: f32,
        size: f32,
        left_handed: bool,
        belt_cells: u32,
    ) -> Self {
        let [width, height] = [width.max(1) as f32, height.max(1) as f32];
        let [least, most] = UNITS_IN_HEIGHT.map(|units| height / units);
        Self {
            width,
            height,
            unit: density.clamp(least, most) * size.clamp(0.5, 1.6),
            left_handed,
            belt_cells: belt_cells.max(1),
        }
    }

    /// How far a finger may stray and still rest.
    pub fn slop(&self) -> f32 {
        self.unit * 10.0
    }

    /// How far the stick is led out.
    pub fn stick_reach(&self) -> f32 {
        self.unit * 52.0
    }

    /// Where the stick waits for a finger.
    pub fn stick_rest(&self) -> [f32; 2] {
        let side = self.unit * 100.0;
        let x = if self.left_handed {
            self.width - side
        } else {
            side
        };
        [x, self.height - self.unit * 92.0]
    }

    /// Whether a finger that comes down at `point` leads the stick.
    pub fn in_stick_zone(&self, point: [f32; 2]) -> bool {
        let across = if self.left_handed {
            self.width - point[0]
        } else {
            point[0]
        };
        across < self.width * 0.42 && point[1] > self.height * 0.28
    }

    fn act_middle(&self) -> [f32; 2] {
        [
            self.width - self.unit * 72.0,
            self.height - self.unit * 66.0,
        ]
    }

    fn side(&self, area: TouchArea) -> TouchArea {
        if self.left_handed {
            area.mirrored(self.width)
        } else {
            area
        }
    }

    /// Where a button is. The rows of a list and the wheel are elsewhere.
    pub fn button(&self, button: TouchButton) -> Option<TouchArea> {
        let unit = self.unit;
        let round_act = |degrees: f32| {
            let [x, y] = self.act_middle();
            let (sin, cos) = degrees.to_radians().sin_cos();
            let away = unit * 76.0;
            self.side(TouchArea::Round(
                [x + cos * away, y - sin * away],
                unit * 25.0,
            ))
        };
        let corner = |place: f32| {
            let size = [unit * 40.0, unit * 46.0];
            let x = self.width - unit * 14.0 - size[0] - place * (size[0] + unit * 8.0);
            TouchArea::Square([x, unit * 10.0, size[0], size[1]])
        };
        Some(match button {
            TouchButton::Act => self.side(TouchArea::Round(self.act_middle(), unit * 38.0)),
            TouchButton::SecondStrike => round_act(188.0),
            TouchButton::Discipline => round_act(141.0),
            TouchButton::Feed => round_act(94.0),
            TouchButton::Belt(cell) if cell < self.belt_cells => {
                let [x, y, width, height] = self.belt();
                let cell_width = width / self.belt_cells as f32;
                TouchArea::Square([x + cell as f32 * cell_width, y, cell_width, height])
            }
            TouchButton::Member(place) => {
                let width = unit * 56.0;
                let x = unit * 14.0 + place as f32 * (width + unit * 8.0);
                TouchArea::Square([x, unit * 10.0, width, unit * 72.0])
            }
            TouchButton::Menu => corner(0.0),
            TouchButton::Map => corner(1.0),
            TouchButton::Items => corner(2.0),
            TouchButton::Belt(_) | TouchButton::Row(_) | TouchButton::Wheel(_) => return None,
        })
    }

    /// The belt along the bottom of the screen.
    pub fn belt(&self) -> [f32; 4] {
        let size = [self.unit * 41.0 * self.belt_cells as f32, self.unit * 48.0];
        [
            (self.width - size[0]) * 0.5,
            self.height - size[1] - self.unit * 6.0,
            size[0],
            size[1],
        ]
    }

    /// Row `row` of a list that opens under `button`.
    pub fn list_row(&self, button: TouchButton, row: usize) -> TouchArea {
        let size = [self.unit * 240.0, self.unit * 42.0];
        let [x, y] = match self.button(button) {
            Some(TouchArea::Square([x, y, width, height])) => {
                let left = if x + width * 0.5 > self.width * 0.5 {
                    x + width - size[0]
                } else {
                    x
                };
                [left, y + height + self.unit * 8.0]
            }
            _ => [0.0; 2],
        };
        TouchArea::Square([x, y + row as f32 * size[1], size[0], size[1]])
    }

    /// Place `place` of the `places` of the wheel round the discipline button, the first at the
    /// top and the others clockwise.
    pub fn wheel(&self, place: usize, places: usize) -> TouchArea {
        let middle = self
            .button(TouchButton::Discipline)
            .map_or([0.0; 2], TouchArea::middle);
        self.wheel_round(middle, place, places)
    }

    /// A place of a wheel with its middle at `middle`.
    pub fn wheel_round(&self, middle: [f32; 2], place: usize, places: usize) -> TouchArea {
        let turn = place as f32 / places.max(1) as f32 * std::f32::consts::TAU;
        let away = self.unit * 84.0;
        TouchArea::Round(
            [middle[0] + turn.sin() * away, middle[1] - turn.cos() * away],
            self.unit * 28.0,
        )
    }

    /// The place of the wheel a finger led `by` pixels from the discipline button points to.
    pub fn wheel_place(&self, by: [f32; 2], places: usize) -> Option<usize> {
        if by[0].hypot(by[1]) < self.unit * 30.0 || places == 0 {
            return None;
        }
        let turn = by[0].atan2(-by[1]) / std::f32::consts::TAU;
        Some((turn * places as f32).round().rem_euclid(places as f32) as usize % places)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHONE: [u32; 2] = [2400, 1080];

    fn buttons() -> Vec<TouchButton> {
        use TouchButton::*;
        let mut all = vec![Act, SecondStrike, Discipline, Feed, Items, Map, Menu];
        all.extend((0..5).map(Belt));
        all.extend((0..4).map(Member));
        all
    }

    fn reach(area: TouchArea) -> [f32; 4] {
        match area {
            TouchArea::Round([x, y], r) => [x - r, y - r, x + r, y + r],
            TouchArea::Square([x, y, w, h]) => [x, y, x + w, y + h],
        }
    }

    #[test]
    fn everything_fits_on_the_screen_and_nothing_lies_over_another() {
        for screen in [PHONE, [1280, 720], [1024, 768], [1920, 1080]] {
            for left_handed in [false, true] {
                let layout = TouchLayout::new(screen, 2.6, 1.0, left_handed, 5);
                let areas: Vec<_> = buttons()
                    .into_iter()
                    .map(|button| (button, layout.button(button).unwrap()))
                    .collect();
                for (button, area) in &areas {
                    let [left, top, right, bottom] = reach(*area);
                    assert!(
                        left >= 0.0
                            && top >= 0.0
                            && right <= layout.width
                            && bottom <= layout.height,
                        "{button:?} on {screen:?}: {area:?}"
                    );
                    for (other, place) in &areas {
                        assert!(
                            button == other || !place.covers(area.middle(), 0.0),
                            "{button:?} lies over {other:?} on {screen:?}"
                        );
                    }
                }
                // Two round buttons side by side do not touch.
                for (first, second) in [
                    (TouchButton::Act, TouchButton::SecondStrike),
                    (TouchButton::SecondStrike, TouchButton::Discipline),
                    (TouchButton::Discipline, TouchButton::Feed),
                ] {
                    let (Some(TouchArea::Round(a, ra)), Some(TouchArea::Round(b, rb))) =
                        (layout.button(first), layout.button(second))
                    else {
                        panic!("not round");
                    };
                    assert!((a[0] - b[0]).hypot(a[1] - b[1]) > ra + rb);
                }
                for place in 0..6 {
                    let [left, _, right, bottom] = reach(layout.wheel(place, 6));
                    assert!(left >= 0.0 && right <= layout.width && bottom <= layout.height);
                }
            }
        }
    }

    #[test]
    fn a_finger_on_a_phone_finds_buttons_of_its_size() {
        let layout = TouchLayout::new(PHONE, 2.6, 1.0, false, 5);
        let millimetres = |pixels: f32| pixels * 69.0 / 1080.0;
        let Some(TouchArea::Round(_, radius)) = layout.button(TouchButton::Feed) else {
            panic!("not round");
        };
        assert!(millimetres(radius * 2.0) >= 7.5);
        let [_, _, width, height] = layout.belt();
        assert!(millimetres(width / 5.0) >= 6.5 && millimetres(height) >= 6.5);
    }

    #[test]
    fn the_wheel_goes_by_the_way_the_finger_is_led() {
        let layout = TouchLayout::new(PHONE, 2.6, 1.0, false, 5);
        let middle = layout.button(TouchButton::Discipline).unwrap().middle();
        for place in 0..6 {
            let [x, y] = layout.wheel(place, 6).middle();
            let by = [x - middle[0], y - middle[1]];
            assert_eq!(layout.wheel_place(by, 6), Some(place));
        }
        assert_eq!(layout.wheel_place([1.0, 1.0], 6), None);
    }

    #[test]
    fn the_stick_changes_sides_for_the_left_handed() {
        let layout = TouchLayout::new(PHONE, 2.6, 1.0, true, 5);
        assert!(layout.in_stick_zone([2300.0, 900.0]));
        assert!(!layout.in_stick_zone([100.0, 900.0]));
        assert!(layout.in_stick_zone(layout.stick_rest()));
        assert!(layout.button(TouchButton::Act).unwrap().middle()[0] < 1200.0);
    }
}
