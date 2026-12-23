//! Settings files: the game's own `masquerade.ini`, and any settings file of the same shape the
//! engine keeps for options of its own.
//!
//! A settings file is split into `[section]` blocks of `key=value` lines. Section and key names
//! are matched without regard to case; when a key repeats inside a section, its first line wins.
//! Whole numbers are written in decimal, fractional numbers as the hex digits of their four
//! little-endian bytes followed by a check byte (`3333B33F58` is 1.4).

use re_assets::{AssetClass, AssetProvider};
use std::sync::{PoisonError, RwLock};

/// Settings changed in this engine, stored apart from the game's INI.
pub const USER_SETTINGS_FILE: &str = "reredemption.ini";

/// The game's own settings file.
pub const GAME_SETTINGS_FILE: &str = "masquerade.ini";

/// Section holding the rendering settings.
pub const RENDER: &str = "render";

/// Section holding the gameplay options (camera behaviour and the like).
pub const GAME_OPTIONS: &str = "gameOptions";

mod detail;
pub use detail::{CUSTOM_DETAIL, DETAIL_KEYS, change_detail_level, detail_level};
mod engine;
pub use engine::{
    Backend, DisplayMode, ENGINE, EngineSettings, FrameRate, PerformanceDisplay, PerformanceSide,
    TouchSettings, VideoScaling,
};

static START_SETTINGS: RwLock<Settings> = RwLock::new(Settings {
    sections: Vec::new(),
});

/// Settings the game was started with. They count for more than those in its files.
pub fn set_start_settings(settings: Settings) {
    *START_SETTINGS
        .write()
        .unwrap_or_else(PoisonError::into_inner) = settings;
}

fn start_settings() -> Settings {
    let settings = START_SETTINGS.read();
    settings.unwrap_or_else(PoisonError::into_inner).clone()
}

/// Those of the settings the game was started with that the player may choose as well.
pub fn start_choices() -> Settings {
    let mut settings = start_settings();
    settings.retain(|key| !is_derived(key));
    settings
}

/// The player has made choices since. Of what the game was started with only the values behind
/// a level of detail still count, and not even they when a `new_detail` was chosen.
pub fn end_start_choices(new_detail: bool) {
    let mut settings = start_settings();
    settings.retain(|key| !new_detail && is_derived(key));
    set_start_settings(settings);
}

/// The values that stand behind the number of a level of detail.
const DERIVED: [(&str, &[&str]); 2] = [
    (
        "modelLODIndex",
        &[
            "modelLODScale",
            "modelLODMax",
            "modelLODMin",
            "modelLODMinDist",
        ],
    ),
    (
        "shadowDetailIndex",
        &[
            "shadowMode",
            "shadowDetail",
            "shadowHeight",
            "shadowMaxDist",
            "shadowFullDist",
        ],
    ),
];

fn is_derived(key: &str) -> bool {
    let mut derived = DERIVED.iter().flat_map(|(_, derived)| *derived);
    derived.any(|name| name.eq_ignore_ascii_case(key))
}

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
        let mut settings = Self::load(provider, USER_SETTINGS_FILE);
        let mut base = Self::load(provider, GAME_SETTINGS_FILE);
        // The game's INI stores the calculated values alongside the preset.
        // A new index must not inherit the old preset's calculated values.
        for (index, derived) in DERIVED {
            if settings.u32(RENDER, index).is_some() {
                for section in base
                    .sections
                    .iter_mut()
                    .filter(|s| s.name.eq_ignore_ascii_case(RENDER))
                {
                    section
                        .entries
                        .retain(|(key, _)| !derived.iter().any(|d| key.eq_ignore_ascii_case(d)));
                }
            }
        }
        settings.sections.extend(base.sections);
        start_settings().over(settings)
    }

    fn retain(&mut self, keeps: impl Fn(&str) -> bool) {
        for section in &mut self.sections {
            section.entries.retain(|(key, _)| keeps(key));
        }
    }

    /// These settings, and those of `others` that are not among them.
    pub fn over(&self, mut others: Self) -> Self {
        for section in &self.sections {
            for (key, value) in &section.entries {
                others.set(&section.name, key, value);
            }
        }
        others
    }

    pub fn set(&mut self, section: &str, key: &str, value: impl ToString) {
        let index = self
            .sections
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(section))
            .unwrap_or_else(|| {
                self.sections.push(Section {
                    name: section.to_owned(),
                    entries: vec![],
                });
                self.sections.len() - 1
            });
        let entries = &mut self.sections[index].entries;
        if let Some((_, v)) = entries
            .iter_mut()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
        {
            *v = value.to_string();
        } else {
            entries.push((key.to_owned(), value.to_string()));
        }
    }

    pub fn set_float(&mut self, section: &str, key: &str, value: f32) {
        let bytes = value.to_le_bytes();
        let checksum = bytes.into_iter().fold(0u8, u8::wrapping_add);
        self.set(
            section,
            key,
            format!("{:08X}{checksum:02X}", u32::from_be_bytes(bytes)),
        );
    }

    /// Writes the player's settings into the game's folder.
    pub fn save_user(&self, root: &std::path::Path) -> std::io::Result<()> {
        self.save(&root.join(USER_SETTINGS_FILE))
    }

    /// Writes a settings file whole, so that a failure leaves the old one.
    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        use std::io::Write;
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        let mut out = std::fs::File::create(&tmp)?;
        for section in &self.sections {
            if section.entries.is_empty() {
                continue;
            }
            if !section.name.is_empty() {
                writeln!(out, "[{}]", section.name)?;
            }
            for (key, value) in &section.entries {
                writeln!(out, "{key}={value}")?;
            }
        }
        out.sync_all()?;
        drop(out);
        std::fs::rename(tmp, path)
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

#[test]
fn options_user_settings_override_game_ini_and_round_trip() {
    let dir = std::env::temp_dir().join(format!(
        "re-options-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let game_ini = "[render]\nmodelLODIndex=9\nmodelLODMax=0000803FBF\n[gameOptions]\nAutoSlew=0\n";
    std::fs::write(dir.join(GAME_SETTINGS_FILE), game_ini).unwrap();
    let mut provider = AssetProvider::new();
    provider.mount_loose_root(&dir);
    let mut user = Settings::default();
    user.set_float(RENDER, "gamma", 1.4);
    user.save_user(&dir).unwrap();
    user.set(RENDER, "modelLODIndex", 3);
    user.save_user(&dir).unwrap();
    let settings = Settings::load_game(&provider);
    assert_eq!(settings.u32(RENDER, "modelLODIndex"), Some(3));
    assert_eq!(settings.float(RENDER, "modelLODMax"), None);
    assert_eq!(settings.flag(GAME_OPTIONS, "AutoSlew"), Some(false));
    assert_eq!(settings.value(RENDER, "gamma"), Some("3333B33F58"));
    assert_eq!(
        std::fs::read_to_string(dir.join(GAME_SETTINGS_FILE)).unwrap(),
        game_ini
    );
    for name in [GAME_SETTINGS_FILE, USER_SETTINGS_FILE] {
        std::fs::remove_file(dir.join(name)).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn start_settings_count_until_others_are_chosen() {
    let provider = AssetProvider::new();
    let mut asked = Settings::default();
    asked.set(RENDER, "screenWidth", 800);
    asked.set(RENDER, "shadowMode", 1);
    set_start_settings(asked);
    let now = |key| Settings::load_game(&provider).u32(RENDER, key);
    assert_eq!(
        (now("screenWidth"), now("shadowMode")),
        (Some(800), Some(1))
    );
    assert_eq!(start_choices().u32(RENDER, "screenWidth"), Some(800));
    assert_eq!(start_choices().u32(RENDER, "shadowMode"), None);
    end_start_choices(false);
    assert_eq!((now("screenWidth"), now("shadowMode")), (None, Some(1)));
    end_start_choices(true);
    assert_eq!(now("shadowMode"), None);
}
