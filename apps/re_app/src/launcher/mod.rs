//! The window that opens when the program is started by itself: it finds the game, holds its
//! settings and starts it. The game runs as another process of the same program, and the
//! launcher waits for it out of sight.

mod console;
mod folder;
mod play;
mod settings;

pub(crate) use folder::*;
pub(crate) use play::play;
pub(crate) use settings::*;

use anyhow::Context;
use fused::prelude::{Image, WindowOptions, run_with};

mod window {
    include!(concat!(env!("OUT_DIR"), "/fused.rs"));
}

/// The pages of the window, in the order of their buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Page {
    Game,
    Display,
    Detail,
    Sound,
    Controls,
    Gameplay,
}

impl Page {
    pub(crate) const ALL: [Self; 6] = [
        Self::Game,
        Self::Display,
        Self::Detail,
        Self::Sound,
        Self::Controls,
        Self::Gameplay,
    ];

    pub(crate) fn title(self) -> String {
        let title = match self {
            Self::Game => "Game",
            Self::Display => "Display",
            Self::Detail => "Picture detail",
            Self::Sound => "Sound",
            Self::Controls => "Controls",
            Self::Gameplay => "Gameplay",
        };
        title.to_owned()
    }
}

pub(crate) fn run() -> anyhow::Result<()> {
    console::leave_own();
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
    play(&folder).map_err(anyhow::Error::msg)
}

#[cfg(test)]
mod tests;
