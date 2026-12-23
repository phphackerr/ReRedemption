//! Letters typed on the screen's keyboard of a phone and on a real one beside it.

use std::time::{Duration, Instant};

/// Two presses of a key closer than this were not made by a hand.
const TOGETHER: Duration = Duration::from_millis(30);

/// Some keyboards on the screen write down what a real key types, and leave the key to the game
/// as well. The copy comes at once and is never let go of; that tells it from the letters of a
/// word written down as a whole, which may have two alike in a row.
#[derive(Debug)]
pub(crate) struct TypedKeys<Key, Event> {
    last: Option<(Key, Instant)>,
    doubted: Option<(Key, Event, Instant)>,
}

impl<Key, Event> Default for TypedKeys<Key, Event> {
    fn default() -> Self {
        Self {
            last: None,
            doubted: None,
        }
    }
}

impl<Key: Copy + PartialEq, Event> TypedKeys<Key, Event> {
    /// What to make of `event`: itself, nothing, or a press that was doubted until now.
    pub(crate) fn pass(
        &mut self,
        key: Key,
        event: Event,
        pressed: bool,
        now: Instant,
    ) -> Option<Event> {
        let together = |at: Instant| now.saturating_duration_since(at) < TOGETHER;
        let doubted = self.doubted.take();
        if !pressed {
            return match doubted {
                Some((one, press, at)) if one == key && together(at) => Some(press),
                _ => Some(event),
            };
        }
        let copy = self
            .last
            .replace((key, now))
            .is_some_and(|(one, at)| one == key && together(at));
        if copy {
            self.doubted = Some((key, event, now));
            return None;
        }
        Some(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is typed by presses, in upper case, and releases, each so many milliseconds after
    /// the one before.
    fn typed(keys: &[(char, u64)]) -> String {
        let mut typing = TypedKeys::default();
        let mut now = Instant::now();
        let mut text = String::new();
        for &(key, after) in keys {
            now += Duration::from_millis(after);
            let press = key.is_uppercase();
            let event = press.then_some(key);
            text.extend(
                typing
                    .pass(key.to_ascii_lowercase(), event, press, now)
                    .flatten(),
            );
        }
        text
    }

    #[test]
    fn a_letter_the_screen_wrote_down_is_not_typed_again() {
        // The key itself comes last, and nothing is heard of its release.
        let once = [('C', 0), ('c', 2), ('C', 0)];
        assert_eq!(typed(&once), "C");
        let twice = [&once[..], &[('C', 120), ('c', 2), ('C', 0)]].concat();
        assert_eq!(typed(&twice), "CC");
        assert_eq!(
            typed(&[&once[..], &[('H', 5), ('h', 0), ('H', 1)]].concat()),
            "CH"
        );
        // One held down.
        let held = [&once[..], &[('C', 50), ('c', 1), ('C', 0)]].concat();
        assert_eq!(typed(&held), "CC");
    }

    #[test]
    fn two_letters_alike_are_typed_twice() {
        let word = [('L', 0), ('l', 0), ('L', 0), ('l', 0), ('O', 0), ('o', 0)];
        assert_eq!(typed(&word), "LLO");
        assert_eq!(typed(&[('L', 0), ('l', 60), ('L', 60), ('l', 60)]), "LL");
    }
}
