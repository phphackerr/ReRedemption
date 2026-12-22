//! The flags scripts set to remember, for the whole chronicle, what has happened.
use std::collections::BTreeMap;
use std::sync::{
    Arc, Mutex, PoisonError,
    atomic::{AtomicU32, Ordering},
};

use super::sequence_location_key;

const WORDS: usize = 32;

/// One set of flags serves every script of the chronicle, whichever scene or scene layer it
/// belongs to: what one script sets, any other sees at once. A clone is the same set.
#[derive(Debug, Clone, Default)]
pub struct ChronicleFlags(Arc<[AtomicU32; WORDS]>);

impl ChronicleFlags {
    pub fn from_words(words: &[u32; WORDS]) -> Self {
        Self(Arc::new(words.map(AtomicU32::new)))
    }

    /// The flags as a save keeps them, the first in the lowest bit.
    pub fn words(&self) -> [u32; WORDS] {
        std::array::from_fn(|index| self.0[index].load(Ordering::Relaxed))
    }

    /// The word of a flag and its bit in it. There is no flag past the last word.
    fn place(&self, flag: i32) -> Option<(&AtomicU32, u32)> {
        let flag = usize::try_from(flag).ok()?;
        Some((self.0.get(flag / 32)?, 1 << (flag % 32)))
    }

    pub fn get(&self, flag: i32) -> bool {
        self.place(flag)
            .is_some_and(|(word, bit)| word.load(Ordering::Relaxed) & bit != 0)
    }

    /// Sets or clears a flag and gives what it was.
    pub fn set(&self, flag: i32, on: bool) -> bool {
        let Some((word, bit)) = self.place(flag) else {
            return false;
        };
        let old = if on {
            word.fetch_or(bit, Ordering::Relaxed)
        } else {
            word.fetch_and(!bit, Ordering::Relaxed)
        };
        old & bit != 0
    }

    pub fn clear(&self) {
        for word in self.0.iter() {
            word.store(0, Ordering::Relaxed);
        }
    }
}

/// The flags of a chronicle's locations by name, as every script and the map see them. A clone
/// is the same set.
#[derive(Debug, Clone, Default)]
pub struct LocationFlags(Arc<Mutex<BTreeMap<String, u32>>>);

impl LocationFlags {
    /// Says what flags the chronicle gives a location. What play has made of them stays.
    pub fn learn(&self, location: &str, flags: u32) {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known
            .entry(sequence_location_key(location))
            .or_insert(flags);
    }

    /// The flags of a location; `None` when the chronicle has no such place.
    pub fn get(&self, location: &str) -> Option<u32> {
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.get(&sequence_location_key(location)).copied()
    }

    /// Sets some flags of a location and clears others, and gives what it has then.
    pub fn change(&self, location: &str, set: u32, clear: u32) -> Option<u32> {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let flags = known.get_mut(&sequence_location_key(location))?;
        *flags = (*flags | set) & !clear;
        Some(*flags)
    }
}

/// A place of the chronicle by its number, and one of its entrances.
pub type Place = (i32, i32);

/// What else a chronicle keeps from scene to scene.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChronicleState {
    /// The class of the chronicle's own script.
    pub script: Option<String>,
    /// Where Walk the Abyss leads.
    pub portal: Option<Place>,
    /// Where the fallen come back.
    pub revive: Option<Place>,
    /// What falls from the sky, empty when nothing does.
    pub weather: String,
}

/// One state serves every script of the chronicle. A clone is the same state.
#[derive(Debug, Clone, Default)]
pub struct ChronicleMemory(Arc<Mutex<ChronicleState>>);

impl ChronicleMemory {
    pub fn new(state: ChronicleState) -> Self {
        Self(Arc::new(Mutex::new(state)))
    }

    /// Says how the chronicle begins. What play has made of it stays.
    pub fn learn(&self, start: &ChronicleState) {
        self.change(|state| {
            state.script.clone_from(&start.script);
            state.portal = state.portal.or(start.portal);
            state.revive = state.revive.or(start.revive);
        });
    }

    pub fn get(&self) -> ChronicleState {
        let state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.clone()
    }

    pub fn change(&self, change: impl FnOnce(&mut ChronicleState)) {
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn location_flags_outlive_what_the_chronicle_says() {
        let flags = LocationFlags::default();
        flags.learn("Haven", 0x10);
        let other = flags.clone();
        assert_eq!(other.change("haven", 8, 0), Some(0x18));
        flags.learn("Haven", 0x10);
        assert_eq!(flags.get("HAVEN"), Some(0x18));
        assert_eq!(flags.change("Haven", 0, 0x10), Some(8));
        assert_eq!(flags.change("Nowhere", 8, 0), None);
    }

    #[test]
    fn play_outlives_how_the_chronicle_begins() {
        let memory = ChronicleMemory::default();
        let start = ChronicleState {
            script: Some("ViennaChronicle".into()),
            portal: Some((4, 15)),
            ..Default::default()
        };
        memory.learn(&start);
        assert_eq!(memory.get(), start);
        memory.clone().change(|state| {
            state.portal = Some((2, 1));
            state.weather = "snow".into();
        });
        memory.learn(&start);
        let state = memory.get();
        assert_eq!((state.portal, state.revive), (Some((2, 1)), None));
        assert_eq!(state.weather, "snow");
    }

    #[test]
    fn a_flag_is_a_bit_shared_by_every_clone() {
        let flags = ChronicleFlags::default();
        let other = flags.clone();
        assert!(!flags.set(43, true));
        assert!(other.get(43));
        assert_eq!(other.words()[1], 1 << 11);
        assert!(ChronicleFlags::from_words(&other.words()).get(43));
        assert!(other.set(43, false));
        assert!(!flags.get(43));
        flags.set(1023, true);
        flags.clear();
        assert_eq!(flags.words(), [0; 32]);
        for past_the_end in [-1, 1024] {
            flags.set(past_the_end, true);
            assert!(!flags.get(past_the_end));
        }
    }
}
