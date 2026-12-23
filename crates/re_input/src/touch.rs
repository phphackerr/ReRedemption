//! Fingers on the screen: whom each of them serves, and what they ask for.

use std::time::{Duration, Instant};

/// A finger that rests this long on a spot holds it.
const HOLD: Duration = Duration::from_millis(400);
/// Two taps on a spot this soon after one another are a double tap.
const DOUBLE_TAP: Duration = Duration::from_millis(380);
/// How far a stick is led out before it leads anywhere, as part of its reach.
const STICK_REST: f32 = 0.14;
/// How far beyond its reach a finger goes before its stick comes along.
const STICK_FOLLOWS: f32 = 1.2;

/// Something drawn on the screen for a finger to press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchButton {
    /// Does what there is to do with the thing in front of the player.
    Act,
    /// Strikes with the weapon's second attack mode.
    SecondStrike,
    /// Uses the chosen discipline; held, it offers the others.
    Discipline,
    Feed,
    /// A cell of the belt.
    Belt(u32),
    /// A member of the party.
    Member(usize),
    Items,
    Map,
    Menu,
    /// A row of the open list.
    Row(usize),
    /// A discipline of the open wheel.
    Wheel(usize),
}

/// Whom a finger serves, settled as it comes down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchRole {
    /// Leads the player once it moves; until then it may be a tap on the world.
    Stick,
    /// Turns the camera once it moves, and with a second one brings it closer or takes it
    /// away; until then it may be a tap on the world.
    World,
    /// Stands for the mouse with its left button down.
    Pointer,
    /// Rests on something that can be pulled along.
    Item,
    /// Pushes a list along once it moves; until then it may be a tap on something in it.
    List,
    Button(TouchButton),
    /// Nobody, until it is lifted.
    Spent,
}

/// What a finger asks for. Spots are in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchAct {
    /// A tap on the world.
    Tap([f32; 2]),
    /// A finger rests on a spot of the world.
    Hold([f32; 2]),
    /// The camera is to turn by this many pixels.
    Look([f32; 2]),
    /// Two fingers have come this many times as far apart.
    Pinch(f32),
    PointerDown([f32; 2]),
    PointerMove([f32; 2]),
    PointerUp([f32; 2]),
    /// A tap on something in a list.
    ListTapped([f32; 2]),
    /// A list is pushed by this many pixels.
    Swiped([f32; 2]),
    /// The finger that has pushed a list is lifted.
    SwipeEnds,
    /// A finger came down on an item.
    ItemTouched([f32; 2]),
    /// An item is pulled from the first spot to the second.
    ItemPulled([f32; 2], [f32; 2]),
    ItemMoved([f32; 2]),
    ItemDropped([f32; 2]),
    ItemDoubleTapped([f32; 2]),
    Pressed(TouchButton),
    /// The finger on a button has rested there for a while.
    Held(TouchButton),
    /// The finger on a button is this far from where it came down.
    Led(TouchButton, [f32; 2]),
    /// The finger on a button is lifted at a spot; whether the button was held by then.
    Released(TouchButton, [f32; 2], bool),
    /// The finger on a button was taken away by the system.
    Lost(TouchButton),
}

#[derive(Debug, Clone, Copy)]
struct Finger {
    id: u64,
    role: TouchRole,
    from: [f32; 2],
    at: [f32; 2],
    since: Instant,
    moved: bool,
    held: bool,
}

/// The fingers on the screen.
#[derive(Debug, Clone, Default)]
pub struct TouchInputState {
    fingers: Vec<Finger>,
    last_item_tap: Option<(Instant, [f32; 2])>,
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl TouchInputState {
    /// A finger comes down to serve `role`.
    pub fn press(
        &mut self,
        id: u64,
        at: [f32; 2],
        role: TouchRole,
        now: Instant,
    ) -> Option<TouchAct> {
        self.fingers.retain(|finger| finger.id != id);
        let role = match role {
            // One stick is enough.
            TouchRole::Stick if self.stick_finger().is_some() => TouchRole::World,
            // One mouse is, too.
            TouchRole::Pointer | TouchRole::Item | TouchRole::List if self.points() => {
                TouchRole::Spent
            }
            role => role,
        };
        self.fingers.push(Finger {
            id,
            role,
            from: at,
            at,
            since: now,
            moved: false,
            held: false,
        });
        match role {
            TouchRole::World => {
                let mut looking: Vec<_> = self.looking().collect();
                if looking.len() > 1 {
                    // Neither of two fingers taps.
                    looking.iter_mut().for_each(|finger| finger.moved = true);
                }
                None
            }
            TouchRole::Pointer => Some(TouchAct::PointerDown(at)),
            TouchRole::Item => Some(TouchAct::ItemTouched(at)),
            TouchRole::Button(button) => Some(TouchAct::Pressed(button)),
            TouchRole::Stick | TouchRole::List | TouchRole::Spent => None,
        }
    }

    fn looking(&mut self) -> impl Iterator<Item = &mut Finger> {
        self.fingers
            .iter_mut()
            .filter(|finger| finger.role == TouchRole::World)
    }

    /// A finger has gone on to `at`. Within `slop` pixels of where it came down it still rests;
    /// a stick reaches `reach` pixels.
    pub fn drag(&mut self, id: u64, at: [f32; 2], slop: f32, reach: f32) -> Option<TouchAct> {
        let apart = |fingers: &[Finger]| {
            let mut looking = fingers
                .iter()
                .filter(|finger| finger.role == TouchRole::World);
            Some(distance(looking.next()?.at, looking.next()?.at).max(1.0))
        };
        let apart_before = apart(&self.fingers);
        let finger = self.fingers.iter_mut().find(|finger| finger.id == id)?;
        let last = std::mem::replace(&mut finger.at, at);
        let starts = !finger.moved && distance(finger.from, at) > slop;
        let resting = !finger.moved && !starts;
        finger.moved |= starts;
        match finger.role {
            TouchRole::Stick => {
                // A stick out of reach of its finger comes along, so that a turn back is felt
                // at once.
                let out = distance(finger.from, at);
                if finger.moved && out > reach * STICK_FOLLOWS {
                    let part = 1.0 - reach * STICK_FOLLOWS / out;
                    finger.from[0] += (at[0] - finger.from[0]) * part;
                    finger.from[1] += (at[1] - finger.from[1]) * part;
                }
                None
            }
            TouchRole::World if resting => None,
            TouchRole::World => match apart_before.zip(apart(&self.fingers)) {
                Some((before, after)) => Some(TouchAct::Pinch(after / before)),
                None => Some(TouchAct::Look([at[0] - last[0], at[1] - last[1]])),
            },
            TouchRole::Pointer if resting => None,
            TouchRole::Pointer => Some(TouchAct::PointerMove(at)),
            TouchRole::List if resting => None,
            TouchRole::List => Some(TouchAct::Swiped([at[0] - last[0], at[1] - last[1]])),
            TouchRole::Item if resting => None,
            TouchRole::Item if starts => Some(TouchAct::ItemPulled(finger.from, at)),
            TouchRole::Item => Some(TouchAct::ItemMoved(at)),
            TouchRole::Button(_) if resting => None,
            TouchRole::Button(button) => Some(TouchAct::Led(
                button,
                [at[0] - finger.from[0], at[1] - finger.from[1]],
            )),
            TouchRole::Spent => None,
        }
    }

    /// A finger is lifted, or taken away by the system.
    pub fn lift(&mut self, id: u64, lost: bool, slop: f32, now: Instant) -> Option<TouchAct> {
        let index = self.fingers.iter().position(|finger| finger.id == id)?;
        let finger = self.fingers.remove(index);
        let tapped = !finger.moved && !finger.held && !lost;
        match finger.role {
            TouchRole::Stick | TouchRole::World => tapped.then_some(TouchAct::Tap(finger.at)),
            // Whatever the mouse did has to end. A thick finger rolls a little as it is lifted.
            TouchRole::Pointer if finger.moved => Some(TouchAct::PointerUp(finger.at)),
            TouchRole::Pointer => Some(TouchAct::PointerUp(finger.from)),
            TouchRole::List if finger.moved => Some(TouchAct::SwipeEnds),
            TouchRole::List => (!lost).then_some(TouchAct::ListTapped(finger.from)),
            TouchRole::Item if finger.moved => Some(TouchAct::ItemDropped(finger.at)),
            TouchRole::Item => {
                let again = self.last_item_tap.take().is_some_and(|(at, spot)| {
                    now.saturating_duration_since(at) < DOUBLE_TAP
                        && distance(spot, finger.at) < slop * 3.0
                });
                if again && tapped {
                    return Some(TouchAct::ItemDoubleTapped(finger.at));
                }
                self.last_item_tap = tapped.then_some((now, finger.at));
                None
            }
            TouchRole::Button(button) if lost => Some(TouchAct::Lost(button)),
            TouchRole::Button(button) => Some(TouchAct::Released(button, finger.at, finger.held)),
            TouchRole::Spent => None,
        }
    }

    /// What the fingers that rest for a while ask for by `now`.
    pub fn holds(&mut self, now: Instant) -> Vec<TouchAct> {
        let mut acts = Vec::new();
        for finger in &mut self.fingers {
            if finger.moved || finger.held || now.saturating_duration_since(finger.since) < HOLD {
                continue;
            }
            match finger.role {
                TouchRole::Stick | TouchRole::World => acts.push(TouchAct::Hold(finger.at)),
                TouchRole::Button(button) => acts.push(TouchAct::Held(button)),
                _ => continue,
            }
            finger.held = true;
        }
        acts
    }

    /// Lets go of everything: the fingers still down serve nobody until they are lifted.
    pub fn release_all(&mut self) {
        for finger in &mut self.fingers {
            finger.role = TouchRole::Spent;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.fingers.is_empty()
    }

    /// Whether a finger stands for the mouse.
    fn points(&self) -> bool {
        self.fingers.iter().any(|finger| {
            matches!(
                finger.role,
                TouchRole::Pointer | TouchRole::Item | TouchRole::List
            )
        })
    }

    pub fn button_down(&self, button: TouchButton) -> bool {
        self.fingers
            .iter()
            .any(|finger| finger.role == TouchRole::Button(button))
    }

    fn stick_finger(&self) -> Option<&Finger> {
        self.fingers
            .iter()
            .find(|finger| finger.role == TouchRole::Stick)
    }

    /// Whether a finger leads the stick.
    pub fn has_active_stick(&self) -> bool {
        self.stick_finger().is_some_and(|finger| finger.moved)
    }

    /// Where the stick stands, and the finger that leads it.
    pub fn stick_spots(&self) -> Option<([f32; 2], [f32; 2])> {
        self.stick_finger()
            .filter(|finger| finger.moved)
            .map(|finger| (finger.from, finger.at))
    }

    /// Where the stick leads, right and forward, up to 1 at its `reach` in pixels.
    pub fn stick(&self, reach: f32) -> [f32; 2] {
        self.stick_spots().map_or([0.0; 2], |(from, at)| {
            stick_axis([(at[0] - from[0]) / reach, (from[1] - at[1]) / reach])
        })
    }
}

/// What a stick led out to `axis` asks for: nothing near its rest, and from there evenly up to
/// a length of 1.
pub fn stick_axis([right, forward]: [f32; 2]) -> [f32; 2] {
    let out = right.hypot(forward);
    if out <= STICK_REST {
        return [0.0; 2];
    }
    let length = ((out - STICK_REST) / (1.0 - STICK_REST)).min(1.0);
    [right / out * length, forward / out * length]
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLOP: f32 = 10.0;
    const REACH: f32 = 100.0;

    fn after(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
    }

    #[test]
    fn a_finger_pushes_a_list_or_taps_something_in_it() {
        let now = Instant::now();
        let mut touch = TouchInputState::default();
        assert_eq!(touch.press(1, [50.0, 50.0], TouchRole::List, now), None);
        assert_eq!(touch.drag(1, [52.0, 53.0], SLOP, REACH), None);
        let tap = touch.lift(1, false, SLOP, after(now, 100));
        assert_eq!(tap, Some(TouchAct::ListTapped([50.0, 50.0])));

        touch.press(1, [50.0, 50.0], TouchRole::List, now);
        let swiped = touch.drag(1, [50.0, 80.0], SLOP, REACH);
        assert_eq!(swiped, Some(TouchAct::Swiped([0.0, 30.0])));
        // Brought back, it still has swiped.
        touch.drag(1, [50.0, 50.0], SLOP, REACH);
        let end = touch.lift(1, false, SLOP, after(now, 300));
        assert_eq!(end, Some(TouchAct::SwipeEnds));
    }

    #[test]
    fn a_finger_on_the_world_taps_holds_or_looks() {
        let now = Instant::now();
        let mut touch = TouchInputState::default();
        assert_eq!(touch.press(1, [5.0, 5.0], TouchRole::World, now), None);
        assert_eq!(touch.drag(1, [8.0, 5.0], SLOP, REACH), None);
        let tap = touch.lift(1, false, SLOP, after(now, 100));
        assert_eq!(tap, Some(TouchAct::Tap([8.0, 5.0])));

        touch.press(1, [5.0, 5.0], TouchRole::World, now);
        assert!(touch.holds(after(now, 100)).is_empty());
        assert_eq!(touch.holds(after(now, 500)), [TouchAct::Hold([5.0, 5.0])]);
        assert!(touch.holds(after(now, 600)).is_empty());
        assert_eq!(touch.lift(1, false, SLOP, after(now, 700)), None);

        touch.press(1, [5.0, 5.0], TouchRole::World, now);
        touch.drag(1, [30.0, 5.0], SLOP, REACH);
        let look = touch.drag(1, [33.0, 1.0], SLOP, REACH);
        assert_eq!(look, Some(TouchAct::Look([3.0, -4.0])));
        assert!(touch.holds(after(now, 500)).is_empty());
        assert_eq!(touch.lift(1, false, SLOP, after(now, 700)), None);
    }

    #[test]
    fn two_fingers_pinch_and_neither_taps() {
        let now = Instant::now();
        let mut touch = TouchInputState::default();
        touch.press(1, [0.0, 0.0], TouchRole::World, now);
        touch.press(2, [100.0, 0.0], TouchRole::World, now);
        let pinch = touch.drag(2, [200.0, 0.0], SLOP, REACH);
        assert_eq!(pinch, Some(TouchAct::Pinch(2.0)));
        assert_eq!(touch.lift(2, false, SLOP, now), None);
        // The other one goes on turning the camera from where it is.
        let look = touch.drag(1, [2.0, 0.0], SLOP, REACH);
        assert_eq!(look, Some(TouchAct::Look([2.0, 0.0])));
        assert_eq!(touch.lift(1, false, SLOP, now), None);
    }

    #[test]
    fn the_stick_stands_where_its_finger_came_down_and_follows_it() {
        let now = Instant::now();
        let mut touch = TouchInputState::default();
        touch.press(1, [100.0, 100.0], TouchRole::Stick, now);
        assert!(!touch.has_active_stick());
        touch.drag(1, [100.0, 0.0], SLOP, REACH);
        assert_eq!(touch.stick(REACH), [0.0, 1.0]);
        touch.drag(1, [100.0, -200.0], SLOP, REACH);
        assert_eq!(touch.stick(REACH), [0.0, 1.0]);
        // Coming back by more than the reach turns it round.
        touch.drag(1, [100.0, 40.0], SLOP, REACH);
        assert_eq!(touch.stick(REACH), [0.0, -1.0]);
        // Letting everything go leaves the finger without a use.
        touch.release_all();
        assert_eq!(touch.stick(REACH), [0.0; 2]);
        assert_eq!(touch.lift(1, false, SLOP, now), None);
    }

    #[test]
    fn a_stick_near_its_rest_leads_nowhere() {
        assert_eq!(stick_axis([0.1, 0.0]), [0.0; 2]);
        assert!(stick_axis([0.2, 0.0])[0] < 0.1);
        let [right, forward] = stick_axis([2.0, 2.0]);
        assert!((right.hypot(forward) - 1.0).abs() < 0.001);
    }

    #[test]
    fn an_item_is_pulled_told_of_or_used() {
        let now = Instant::now();
        let mut touch = TouchInputState::default();
        let spot = [50.0, 50.0];
        assert_eq!(
            touch.press(1, spot, TouchRole::Item, now),
            Some(TouchAct::ItemTouched(spot))
        );
        assert_eq!(touch.lift(1, false, SLOP, now), None);
        touch.press(1, spot, TouchRole::Item, after(now, 100));
        assert_eq!(
            touch.lift(1, false, SLOP, after(now, 200)),
            Some(TouchAct::ItemDoubleTapped(spot))
        );
        // A third tap begins anew.
        touch.press(1, spot, TouchRole::Item, after(now, 250));
        assert_eq!(touch.lift(1, false, SLOP, after(now, 300)), None);

        touch.press(1, spot, TouchRole::Item, after(now, 1000));
        let pulled = touch.drag(1, [90.0, 50.0], SLOP, REACH);
        assert_eq!(pulled, Some(TouchAct::ItemPulled(spot, [90.0, 50.0])));
        let moved = touch.drag(1, [95.0, 50.0], SLOP, REACH);
        assert_eq!(moved, Some(TouchAct::ItemMoved([95.0, 50.0])));
        assert_eq!(
            touch.lift(1, false, SLOP, after(now, 1500)),
            Some(TouchAct::ItemDropped([95.0, 50.0]))
        );
    }

    #[test]
    fn a_button_tells_how_it_is_let_go() {
        let now = Instant::now();
        let mut touch = TouchInputState::default();
        let wheel = TouchButton::Discipline;
        assert_eq!(
            touch.press(3, [0.0; 2], TouchRole::Button(wheel), now),
            Some(TouchAct::Pressed(wheel))
        );
        assert!(touch.button_down(wheel));
        assert_eq!(touch.holds(after(now, 500)), [TouchAct::Held(wheel)]);
        assert_eq!(
            touch.drag(3, [0.0, 30.0], SLOP, REACH),
            Some(TouchAct::Led(wheel, [0.0, 30.0]))
        );
        assert_eq!(
            touch.lift(3, false, SLOP, after(now, 600)),
            Some(TouchAct::Released(wheel, [0.0, 30.0], true))
        );
        touch.press(3, [0.0; 2], TouchRole::Button(wheel), now);
        assert_eq!(touch.lift(3, true, SLOP, now), Some(TouchAct::Lost(wheel)));
    }
}
