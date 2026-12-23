//! Where the game is, and what the launcher remembers from one start to the next.

use super::{Language, is_game};
use re_config::Settings;
use std::path::{Path, PathBuf};

const SECTION: &str = "launcher";

/// The folder of this program's own files, which are the player's and not the game's.
pub(super) fn own_folder() -> Option<PathBuf> {
    if cfg!(test) {
        return Some(std::env::temp_dir().join(format!("reredemption-{}", std::process::id())));
    }
    let variable = |name| std::env::var_os(name).map(PathBuf::from);
    let folder = if cfg!(windows) {
        variable("APPDATA")?
    } else if cfg!(target_os = "macos") {
        variable("HOME")?.join("Library/Application Support")
    } else {
        variable("XDG_CONFIG_HOME")
            .filter(|folder| folder.is_absolute())
            .or_else(|| Some(variable("HOME")?.join(".config")))?
    };
    Some(folder.join("ReRedemption"))
}

fn remembered() -> Settings {
    own_folder()
        .and_then(|folder| std::fs::read_to_string(folder.join("launcher.ini")).ok())
        .map(|text| Settings::parse(&text))
        .unwrap_or_default()
}

/// The folder the player has chosen; empty for the one the launcher is in.
pub(crate) fn typed_folder() -> String {
    let settings = remembered();
    settings.value(SECTION, "folder").unwrap_or("").to_owned()
}

pub(crate) fn starts_at_once() -> bool {
    remembered().flag(SECTION, "startAtOnce").unwrap_or(false)
}

/// The code of the language the player has chosen; empty for that of the system.
pub(crate) fn chosen_language() -> String {
    let settings = remembered();
    settings.value(SECTION, "language").unwrap_or("").to_owned()
}

/// `code` is that of [`chosen_language`].
pub(crate) fn remember(folder: &str, at_once: bool, code: &str) -> Result<(), String> {
    let language = super::speak(code);
    let save = || {
        let own = own_folder()
            .ok_or_else(|| std::io::Error::other(language.text("problem.remember.folder")))?;
        std::fs::create_dir_all(&own)?;
        let mut settings = remembered();
        settings.set(SECTION, "folder", folder.trim());
        settings.set(SECTION, "startAtOnce", u32::from(at_once));
        settings.set(SECTION, "language", code);
        settings.save(&own.join("launcher.ini"))
    };
    save().map_err(|error| language.with("problem.remember", &[("reason", &error)]))
}

/// The game's folder: the one that was typed, or else the launcher's own or the current one.
pub(crate) fn find_game(typed: &str) -> Option<PathBuf> {
    // A path copied from Explorer comes in quotation marks.
    let typed = typed.trim().trim_matches('"');
    let folders = if typed.is_empty() {
        let program = std::env::current_exe().ok();
        let beside = program.and_then(|program| Some(program.parent()?.to_owned()));
        vec![beside, std::env::current_dir().ok()]
    } else {
        vec![std::path::absolute(typed).ok()]
    };
    folders.into_iter().flatten().find(|folder| is_game(folder))
}

pub(crate) fn found(folder: &Option<PathBuf>, language: Language) -> String {
    let folder = folder.as_deref().unwrap_or(Path::new(""));
    language.with("folder.found", &[("folder", &folder.display())])
}

/// The end of the game's path, which says the most.
pub(crate) fn short(folder: &Option<PathBuf>) -> String {
    const LONGEST: usize = 52;
    let path = folder.as_deref().unwrap_or(Path::new("")).display();
    let path = path.to_string();
    let extra = path.chars().count().saturating_sub(LONGEST);
    if extra == 0 {
        return path;
    }
    let end: String = path.chars().skip(extra).collect();
    // The name of a folder is not cut in two.
    let start = end.find(['/', '\\']).unwrap_or(0);
    format!("…{}", &end[start..])
}

pub(crate) fn missing(typed: &str, language: Language) -> String {
    let key = if typed.trim().is_empty() {
        "folder.missing"
    } else {
        "folder.wrong"
    };
    language.text(key).to_owned()
}

/// The folder to begin with when the player looks for the game.
pub(crate) fn first_shown(typed: &str) -> PathBuf {
    find_game(typed).unwrap_or_else(|| typed.trim().into())
}
