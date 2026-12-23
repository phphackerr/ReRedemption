//! What the launchers say in the languages they know. Every file in `apps/re_app/languages` is
//! one; the build finds them by itself.

use std::{collections::HashMap, fmt::Display, sync::OnceLock};

/// The code of each language and its texts, in the order of the codes.
const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/languages.rs"));

/// The language with all the texts there are.
const FULL: &str = "en";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Language(usize);

fn lines(text: &str) -> impl Iterator<Item = (&str, &str)> {
    let lines = text.trim_start_matches('\u{feff}').lines().map(str::trim);
    lines
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(key, text)| (key.trim(), text.trim()))
}

fn texts(language: Language) -> &'static HashMap<&'static str, &'static str> {
    static TEXTS: OnceLock<Vec<HashMap<&str, &str>>> = OnceLock::new();
    let all = TEXTS.get_or_init(|| {
        let files = FILES.iter();
        files.map(|(_, text)| lines(text).collect()).collect()
    });
    &all[language.0]
}

impl Language {
    pub(crate) fn all() -> impl Iterator<Item = Self> {
        (0..FILES.len()).map(Self)
    }

    pub(crate) fn english() -> Self {
        Self::with_code(FULL).expect("there is an English file")
    }

    pub(crate) fn code(self) -> &'static str {
        FILES[self.0].0
    }

    fn with_code(code: &str) -> Option<Self> {
        Self::all().find(|language| language.code().eq_ignore_ascii_case(code))
    }

    /// The first language of the player that there is a file for. They are called as in `pt-BR` or
    /// `pt_BR.UTF-8`; without a file for the country, one for the language alone will do.
    pub(crate) fn of<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        let find = |name: &str| {
            let name = name.split(['.', '@']).next()?.replace('_', "-");
            let mut name = name.as_str();
            loop {
                if let Some(language) = Self::with_code(name) {
                    return Some(language);
                }
                name = name.rsplit_once('-')?.0;
            }
        };
        let mut names = names.into_iter();
        names.find_map(find).unwrap_or_else(Self::english)
    }

    /// The language that was chosen by its code, or else the first of the player's.
    pub(crate) fn chosen_or<'a>(code: &str, names: impl IntoIterator<Item = &'a str>) -> Self {
        Self::with_code(code).unwrap_or_else(|| Self::of(names))
    }

    pub(crate) fn find(self, key: &str) -> Option<&'static str> {
        let own = texts(self).get(key).filter(|text| !text.is_empty());
        own.or_else(|| texts(Self::english()).get(key)).copied()
    }

    pub(crate) fn text(self, key: &str) -> &'static str {
        let text = self.find(key);
        debug_assert!(text.is_some(), "no text is called {key}");
        text.unwrap_or("?")
    }

    /// A text with the words in curly brackets filled in.
    pub(crate) fn with(self, key: &str, words: &[(&str, &dyn Display)]) -> String {
        let mut text = self.text(key).to_owned();
        for (name, word) in words {
            text = text.replace(&format!("{{{name}}}"), &word.to_string());
        }
        text
    }

    /// Every text with its name, for a launcher in another programming language.
    #[cfg(any(test, target_os = "android"))]
    pub(super) fn everything(self) -> String {
        let names = lines(FILES[Self::english().0].1);
        names
            .map(|(key, _)| format!("{key}\t{}\n", self.text(key)))
            .collect()
    }
}

/// The languages the system speaks with the player, the best known first.
#[cfg(not(target_os = "android"))]
fn system_languages() -> Vec<String> {
    if cfg!(test) {
        return Vec::new();
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
        let (mut count, mut size) = (0, 0);
        let mut names = Vec::new();
        // SAFETY: the first call has no list and only asks for its size, and the second one has a
        // list of that size.
        unsafe {
            let ask = GetUserPreferredUILanguages;
            if ask(
                MUI_LANGUAGE_NAME,
                &mut count,
                std::ptr::null_mut(),
                &mut size,
            ) != 0
            {
                names.resize(size as usize, 0_u16);
                if ask(MUI_LANGUAGE_NAME, &mut count, names.as_mut_ptr(), &mut size) == 0 {
                    names.clear();
                }
            }
        }
        let names = String::from_utf16_lossy(&names);
        names
            .split('\0')
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect()
    }
    #[cfg(not(windows))]
    {
        let variables = ["LC_ALL", "LC_MESSAGES", "LANG"].map(std::env::var);
        variables.into_iter().flatten().collect()
    }
}

/// The language with this code, or the system's.
#[cfg(not(target_os = "android"))]
pub(crate) fn speak(code: &str) -> Language {
    static SYSTEM: OnceLock<Vec<String>> = OnceLock::new();
    let system = SYSTEM.get_or_init(system_languages);
    Language::chosen_or(code, system.iter().map(String::as_str))
}

/// The choice of the language as a row of the settings: first the system's, then all there are.
#[cfg(not(target_os = "android"))]
pub(crate) fn language_row(code: &str, language: Language) -> super::Row {
    let automatic = language.text("own.language.automatic").to_owned();
    let names = Language::all().map(|one| one.text("language").to_owned());
    let place = Language::with_code(code).map_or(0, |one| one.0 + 1);
    super::Row {
        id: "language",
        label: language.text("own.language"),
        note: "",
        kind: super::Kind::Choice(std::iter::once(automatic).chain(names).collect()),
        value: place as f32,
        idle: false,
    }
}

/// The code for a place in that row; the system's has none.
#[cfg(not(target_os = "android"))]
pub(crate) fn language_code(place: f32) -> String {
    let all = Language::all().map(Language::code);
    let mut codes = std::iter::once("").chain(all);
    codes.nth(place as usize).unwrap_or("").to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeSet, path::Path};

    /// The words in curly brackets.
    fn gaps(text: &str) -> BTreeSet<&str> {
        let parts = text.split('{').skip(1);
        parts
            .map(|part| part.split_once('}').expect(text).0)
            .collect()
    }

    #[test]
    fn every_language_has_every_text() {
        let english = texts(Language::english());
        for language in Language::all() {
            let (code, own) = (language.code(), texts(language));
            let count = lines(FILES[language.0].1).count();
            assert_eq!(count, own.len(), "{code}: a name is there twice");
            for (key, text) in own {
                let full = english.get(key);
                let full = full.unwrap_or_else(|| panic!("{code}: {key} is not a name"));
                assert!(!text.is_empty(), "{code}: {key} is empty");
                assert_eq!(gaps(text), gaps(full), "{code}: {key}");
            }
            let missing: Vec<_> = english
                .keys()
                .filter(|key| !own.contains_key(*key))
                .collect();
            assert!(missing.is_empty(), "{code} lacks {missing:?}");
        }
    }

    /// Reads the names out of the sources, so that none is misspelled and none is left over.
    #[test]
    fn the_launchers_use_the_texts_there_are() {
        fn read(folder: &Path, all: &mut String) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                let kind = path.extension().and_then(|kind| kind.to_str());
                if path.is_dir() {
                    read(&path, all);
                } else if matches!(kind, Some("rs" | "fused" | "kt")) {
                    all.push_str(&std::fs::read_to_string(path).unwrap());
                }
            }
        }
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut sources = String::new();
        read(&here.join("src/launcher"), &mut sources);
        read(&here.join("../re_android/app/src/main/java"), &mut sources);
        let english = texts(Language::english());
        let groups: BTreeSet<_> = english
            .keys()
            .filter_map(|key| Some(key.split_once('.')?.0))
            .collect();
        let used: BTreeSet<_> = sources
            .split('"')
            .filter(|word| {
                let group = word.split_once('.').map(|(group, _)| group);
                group.is_some_and(|group| groups.contains(group))
                    && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
                    && !word.ends_with('.')
            })
            .collect();
        for key in &used {
            assert!(english.contains_key(key), "{key} has no text");
        }
        let settings: BTreeSet<_> = super::super::SETTINGS.iter().map(|one| one.id).collect();
        for key in english.keys().filter(|key| key.contains('.')) {
            // The name of a setting and its note are put together from its id.
            let id = key.strip_prefix("setting.").unwrap_or("");
            let id = id.strip_suffix(".note").unwrap_or(id);
            assert!(
                used.contains(key) || settings.contains(id),
                "{key} is not used"
            );
        }
    }

    #[test]
    fn the_players_language_is_found_by_its_names() {
        let of = |names: &[&str]| Language::of(names.iter().copied()).code();
        assert_eq!(of(&["ru-RU", "en-US"]), "ru");
        assert_eq!(of(&["ru_RU.UTF-8"]), "ru");
        assert_eq!(of(&["xx-XX", "RU"]), "ru");
        assert_eq!(of(&["C", "POSIX"]), "en");
        assert_eq!(of(&[]), "en");
        assert_eq!(Language::chosen_or("en", ["ru"]).code(), "en");
        assert_eq!(Language::chosen_or("", ["ru"]).code(), "ru");
        assert_eq!(Language::chosen_or("gone", ["ru"]).code(), "ru");
    }

    #[test]
    fn the_row_of_languages_leads_back_to_their_codes() {
        let row = language_row("", Language::english());
        assert_eq!((row.value, &row.options()[0][..]), (0., "Automatic"));
        for (place, language) in Language::all().enumerate() {
            let row = language_row(language.code(), language);
            assert_eq!(row.value, place as f32 + 1.);
            assert_eq!(row.options()[place + 1], language.text("language"));
            assert_eq!(language_code(row.value), language.code());
        }
        assert_eq!(language_code(0.), "");
    }

    #[test]
    fn words_are_filled_in() {
        let text = Language::english().with("problem.ended", &[("reason", &"x"), ("file", &"y")]);
        assert_eq!(
            text,
            "The game ended with an error: x. More about it is in y"
        );
        let all = Language::of(["ru"]).everything();
        assert!(all.lines().any(|line| line == "home.play\tИГРАТЬ"));
    }
}
