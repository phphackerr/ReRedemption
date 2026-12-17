//! Byte-limited sound effects cache. Active decoders keep their own references.
use std::{collections::VecDeque, sync::Arc};

#[derive(Clone)]
pub(crate) struct Sound {
    pub resolved_path: String,
    pub bytes: Arc<[u8]>,
}
impl From<re_assets::AssetBlob> for Sound {
    fn from(blob: re_assets::AssetBlob) -> Self {
        Self {
            resolved_path: blob.resolved_path,
            bytes: blob.bytes.into(),
        }
    }
}
pub(crate) struct SoundCache {
    pub limit: usize,
    used: usize,
    entries: VecDeque<(String, Sound)>,
}
impl SoundCache {
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            used: 0,
            entries: VecDeque::new(),
        }
    }
    pub fn resize(&mut self, limit: usize) {
        self.limit = limit;
        while self.used > limit {
            let Some((_, old)) = self.entries.pop_front() else {
                break;
            };
            self.used -= old.bytes.len();
        }
    }
    pub fn get(&mut self, key: &str) -> Option<Sound> {
        let index = self.entries.iter().position(|(k, _)| k == key)?;
        let entry = self.entries.remove(index)?;
        let result = entry.1.clone();
        self.entries.push_back(entry);
        Some(result)
    }
    pub fn insert(&mut self, key: String, sound: Sound) {
        let size = sound.bytes.len();
        if size == 0 || size > self.limit {
            return;
        }
        self.used += size;
        self.entries.push_back((key, sound));
        self.resize(self.limit);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eviction_keeps_recent_sounds_and_playing_data() {
        let mut cache = SoundCache::new(4);
        let add = |c: &mut SoundCache, k: &str| {
            c.insert(
                k.into(),
                Sound {
                    resolved_path: k.into(),
                    bytes: Arc::from([1, 2]),
                },
            )
        };
        add(&mut cache, "a");
        add(&mut cache, "b");
        let playing = cache.get("a").unwrap();
        add(&mut cache, "c");
        assert!(cache.get("b").is_none());
        assert!(cache.get("a").is_some());
        cache.resize(0);
        assert_eq!(cache.used, 0);
        assert_eq!(&*playing.bytes, &[1, 2]);
    }
}
