//! How long the spoken lines last, and what they say.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

type Measure = dyn Fn(&str) -> Option<u32> + Send + Sync;

/// The spoken lines, by their names and by those of their recordings, whatever the case.
///
/// There are thousands of recordings and a scene speaks a few of them, so one is measured when
/// its length is first asked for. Copies share what was measured.
#[derive(Clone)]
pub struct VoiceTimingCatalog {
    recordings: Arc<BTreeMap<String, String>>,
    subtitles: Arc<BTreeMap<String, String>>,
    measure: Arc<Measure>,
    measured: Arc<Mutex<BTreeMap<String, Option<u32>>>>,
}

impl VoiceTimingCatalog {
    /// `recordings` and `subtitles` have names in lower case; `measure` tells how many
    /// milliseconds a recording plays, if there is one.
    pub fn new(
        recordings: BTreeMap<String, String>,
        subtitles: BTreeMap<String, String>,
        measure: impl Fn(&str) -> Option<u32> + Send + Sync + 'static,
    ) -> Self {
        Self {
            recordings: Arc::new(recordings),
            subtitles: Arc::new(subtitles),
            measure: Arc::new(measure),
            measured: Default::default(),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_durations(durations: &[(&str, u32)]) -> Self {
        let own_names = durations
            .iter()
            .map(|(name, _)| ((*name).to_owned(), (*name).to_owned()));
        let durations = durations
            .iter()
            .map(|(name, duration)| ((*name).to_owned(), *duration))
            .collect::<BTreeMap<_, _>>();
        Self::new(own_names.collect(), BTreeMap::new(), move |name| {
            durations.get(name).copied()
        })
    }

    /// How many milliseconds the line is spoken for. `None` when nothing was recorded.
    pub fn duration_ms(&self, name: &str) -> Option<u32> {
        let recording = self.recordings.get(&name.to_ascii_lowercase())?;
        let mut measured = self.measured.lock().unwrap();
        *measured
            .entry(recording.to_ascii_lowercase())
            .or_insert_with(|| (self.measure)(recording))
    }

    pub fn subtitle(&self, name: &str) -> Option<&str> {
        self.subtitles
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }
}

impl Default for VoiceTimingCatalog {
    fn default() -> Self {
        Self::new(BTreeMap::new(), BTreeMap::new(), |_| None)
    }
}

impl std::fmt::Debug for VoiceTimingCatalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "VoiceTimingCatalog({} names)", self.recordings.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_is_measured_once_and_only_when_asked_for() {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let names = [
            ("line_1", "Take_1.wav"),
            ("take_1.wav", "Take_1.wav"),
            ("line_2", "Gone"),
        ];
        let names = names.map(|(name, recording)| (name.to_owned(), recording.to_owned()));
        let log = asked.clone();
        let voices = VoiceTimingCatalog::new(names.into(), BTreeMap::new(), move |recording| {
            log.lock().unwrap().push(recording.to_owned());
            (recording == "Take_1.wav").then_some(1_500)
        });
        assert!(asked.lock().unwrap().is_empty());

        assert_eq!(voices.duration_ms("Line_1"), Some(1_500));
        assert_eq!(voices.clone().duration_ms("TAKE_1.WAV"), Some(1_500));
        assert_eq!(voices.duration_ms("line_2"), None);
        assert_eq!(voices.duration_ms("line_2"), None);
        assert_eq!(voices.duration_ms("line_3"), None);
        assert_eq!(*asked.lock().unwrap(), ["Take_1.wav", "Gone"]);
    }
}
