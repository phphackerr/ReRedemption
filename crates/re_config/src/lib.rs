//! Settings files: the game's own `masquerade.ini`, and any settings file of the same shape the
//! engine keeps for options of its own.
//!
//! A settings file is split into `[section]` blocks of `key=value` lines. Section and key names
//! are matched without regard to case; when a key repeats inside a section, its first line wins.
//! Whole numbers are written in decimal, fractional numbers as the hex digits of their four
//! little-endian bytes followed by a check byte (`3333B33F58` is 1.4).

use re_assets::{AssetClass, AssetProvider};

/// The game's settings file, found in the game's folder.
pub const GAME_SETTINGS_FILE: &str = "masquerade.ini";

/// Section holding the rendering settings.
pub const RENDER: &str = "render";

/// Section holding the gameplay options (camera behaviour and the like).
pub const GAME_OPTIONS: &str = "gameOptions";

/// The contents of one settings file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    sections: Vec<Section>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Section {
    name: String,
    entries: Vec<(String, String)>,
}

impl Settings {
    /// Reads the game's settings file; a game without one gets no settings, so every setting
    /// falls back to its default.
    pub fn load_game(provider: &AssetProvider) -> Self {
        Self::load(provider, GAME_SETTINGS_FILE)
    }

    /// Reads the settings file at `path` among the game's files, or no settings without one.
    pub fn load(provider: &AssetProvider, path: &str) -> Self {
        provider
            .open(path, AssetClass::Misc)
            .map(|blob| Self::parse(&String::from_utf8_lossy(&blob.bytes)))
            .unwrap_or_default()
    }

    /// Reads settings from the text of a settings file. Lines before the first section header
    /// belong to a section with an empty name; lines without `=` are skipped.
    pub fn parse(text: &str) -> Self {
        let mut sections = vec![Section::default()];
        for line in text.lines() {
            let line = line.trim();
            if let Some(name) = line
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
            {
                sections.push(Section {
                    name: name.trim().to_owned(),
                    entries: Vec::new(),
                });
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            if let Some(section) = sections.last_mut() {
                section
                    .entries
                    .push((key.trim().to_owned(), value.trim().to_owned()));
            }
        }
        Self { sections }
    }

    /// The text of `key` in `section`, as written.
    pub fn value(&self, section: &str, key: &str) -> Option<&str> {
        self.sections
            .iter()
            .filter(|candidate| candidate.name.eq_ignore_ascii_case(section))
            .flat_map(|candidate| candidate.entries.iter())
            .find(|(name, _)| name.eq_ignore_ascii_case(key))
            .map(|(_, value)| value.as_str())
    }

    /// A whole-number setting; `None` when missing or not a number.
    pub fn u32(&self, section: &str, key: &str) -> Option<u32> {
        self.value(section, key)?.parse().ok()
    }

    /// An on/off setting stored as a number: anything but zero is on.
    pub fn flag(&self, section: &str, key: &str) -> Option<bool> {
        self.u32(section, key).map(|value| value != 0)
    }

    /// A fractional setting stored as hex bytes; `None` when missing or malformed.
    pub fn float(&self, section: &str, key: &str) -> Option<f32> {
        parse_float(self.value(section, key)?)
    }
}

/// Reads a fractional number written as the hex digits of its four little-endian bytes. Any
/// digits after the first eight (the check byte) are ignored.
pub fn parse_float(value: &str) -> Option<f32> {
    let hex = value.trim();
    let mut bytes = [0u8; 4];
    for (index, byte) in bytes.iter_mut().enumerate() {
        let begin = index * 2;
        *byte = u8::from_str_radix(hex.get(begin..begin + 2)?, 16).ok()?;
    }
    Some(f32::from_le_bytes(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
[render]
detailFlags=32
gamma=3333B33F58
maxMips=6
[renderCustom]
maxMips=2
[gameOptions]
AutoSlew=0
MousePitch=1
";

    #[test]
    fn values_come_from_their_own_section() {
        let settings = Settings::parse(SAMPLE);
        assert_eq!(settings.u32(RENDER, "maxMips"), Some(6));
        assert_eq!(settings.u32("renderCustom", "maxMips"), Some(2));
        assert_eq!(settings.u32(GAME_OPTIONS, "maxMips"), None);
    }

    #[test]
    fn names_match_without_case() {
        let settings = Settings::parse(SAMPLE);
        assert_eq!(settings.flag("GAMEOPTIONS", "mousepitch"), Some(true));
        assert_eq!(settings.flag(GAME_OPTIONS, "AutoSlew"), Some(false));
        assert_eq!(settings.u32(RENDER, "DETAILFLAGS"), Some(32));
    }

    #[test]
    fn the_first_of_a_repeated_key_wins() {
        let settings = Settings::parse("[render]\nmaxMips=3\nmaxMips=4\n");
        assert_eq!(settings.u32(RENDER, "maxMips"), Some(3));
    }

    #[test]
    fn floats_are_little_endian_hex() {
        let settings = Settings::parse(SAMPLE);
        assert!((settings.float(RENDER, "gamma").unwrap() - 1.4).abs() < 0.0001);
        assert_eq!(parse_float("0000803FBF"), Some(1.0));
        assert_eq!(parse_float("00008040C0"), Some(4.0));
        assert_eq!(parse_float("0080BB4580"), Some(6000.0));
        assert_eq!(parse_float("00803B4500"), Some(3000.0));
        assert_eq!(parse_float("0000803"), None);
        assert_eq!(parse_float("zz00803F"), None);
    }

    #[test]
    fn malformed_values_read_as_missing() {
        let settings = Settings::parse("[render]\nmaxMips=lots\nnoEquals\n");
        assert_eq!(settings.u32(RENDER, "maxMips"), None);
        assert_eq!(settings.value(RENDER, "noEquals"), None);
        assert_eq!(Settings::default().u32(RENDER, "maxMips"), None);
    }
}
