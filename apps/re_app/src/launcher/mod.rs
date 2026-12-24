//! The window that opens when the program is started by itself: it finds the game, holds its
//! settings and starts it. The game runs as another process of the same program, and the
//! launcher waits for it out of sight.
//!
//! On a phone the window is another, and only the settings are shared with it.

#[cfg(not(target_os = "android"))]
mod console;
#[cfg(not(target_os = "android"))]
mod folder;
mod language;
#[cfg(not(target_os = "android"))]
mod licences;
#[cfg(not(target_os = "android"))]
mod look;
#[cfg(any(test, target_os = "android"))]
mod phone;
#[cfg(not(target_os = "android"))]
mod play;
mod settings;

#[cfg(not(target_os = "android"))]
pub(crate) use folder::*;
pub(crate) use language::*;
#[cfg(not(target_os = "android"))]
pub(crate) use licences::{paragraphs, parts};
#[cfg(not(target_os = "android"))]
pub(crate) use look::{BITE, Icon, backdrop, emblem, gleam, icon, tab_colors};
#[cfg(not(target_os = "android"))]
pub(crate) use play::play;
pub(crate) use settings::*;

#[cfg(not(target_os = "android"))]
mod window {
    include!(concat!(env!("OUT_DIR"), "/fused.rs"));
}

/// What fills the window.
#[cfg(not(target_os = "android"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Screen {
    Home,
    Settings,
    Licences,
}

/// The time in which it gets dark before the game, as in `App.fused`.
#[cfg(not(target_os = "android"))]
pub(crate) const FADE: std::time::Duration = std::time::Duration::from_millis(300);

/// The pages of the settings, in the order of their buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Page {
    Display,
    Detail,
    Sound,
    Controls,
    Gameplay,
    /// The launcher's own choices, which are not settings of the game.
    Launcher,
}

impl Page {
    pub(crate) const ALL: [Self; 6] = [
        Self::Display,
        Self::Detail,
        Self::Sound,
        Self::Controls,
        Self::Gameplay,
        Self::Launcher,
    ];

    pub(crate) fn title(self, language: Language) -> &'static str {
        language.text(match self {
            Self::Display => "page.display",
            Self::Detail => "page.detail",
            Self::Sound => "page.sound",
            Self::Controls => "page.controls",
            Self::Gameplay => "page.gameplay",
            Self::Launcher => "page.launcher",
        })
    }
}

/// Whether the folder has what the game cannot do without.
fn is_game(folder: &std::path::Path) -> bool {
    let there = |name| re_assets::on_disk(folder, name);
    there("Resource.nob").is_some_and(|path| path.is_file())
        && there("Chronicles").is_some_and(|path| path.is_dir())
}

#[cfg(not(target_os = "android"))]
pub(crate) fn run() -> anyhow::Result<()> {
    use anyhow::Context;
    use fused::prelude::{Image, WindowOptions, run_with};

    console::leave_own();
    std::thread::spawn(look::load);
    let options = WindowOptions {
        min_size: Some((720, 480)),
        icon: Image::decode(include_bytes!("../../../../icons/linux/128x128/icon.png")).ok(),
        dark: Some(true),
        ..WindowOptions::new("ReRedemption", (980, 660))
    };
    let Err(error) = run_with(options, window::app()) else {
        return Ok(());
    };
    // The game asks less of the graphics card than this window does.
    if play::started() {
        return Err(error.into());
    }
    eprintln!("the launcher cannot open its window: {error}");
    let folder = find_game(&typed_folder()).context("the game's folder is not known")?;
    play(&folder, Language::english()).map_err(anyhow::Error::msg)
}

#[cfg(test)]
mod tests;
