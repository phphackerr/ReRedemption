//! Settings of this engine that the game itself does not have. They live in a section of their
//! own in the player's settings file, and the launcher is where they are chosen.

use crate::Settings;

pub const ENGINE: &str = "engine";

/// Gives an enumeration the names its values have in a settings file.
macro_rules! named {
    ($(#[$doc:meta])* $name:ident { $($(#[$value_doc:meta])* $value:ident = $text:literal,)+ }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum $name { $($(#[$value_doc])* $value,)+ }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$value),+];

            pub fn name(self) -> &'static str {
                match self { $(Self::$value => $text),+ }
            }

            pub fn from_name(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|v| v.name().eq_ignore_ascii_case(name))
            }
        }
    };
}

named!(
    /// How the game takes up the screen.
    DisplayMode {
        #[default]
        Window = "window",
        /// A window without edges over the whole screen, at the screen's own resolution.
        Borderless = "borderless",
        /// The screen itself changes to the chosen resolution.
        FullScreen = "fullscreen",
    }
);

named!(
    /// What the picture is drawn through.
    Backend {
        /// The first of the others that this computer has.
        #[default]
        Auto = "auto",
        Dx12 = "dx12",
        Vulkan = "vulkan",
        Metal = "metal",
        OpenGl = "gl",
    }
);

named!(
    /// How a movie is enlarged to the size of the window.
    VideoScaling {
        #[default]
        Lanczos = "lanczos",
        Linear = "linear",
        CatmullRom = "catmull-rom",
        Fsr = "fsr",
        FsrDenoise = "fsr-denoise",
    }
);

impl Backend {
    /// Those that can exist on this system.
    pub fn of_this_system() -> &'static [Self] {
        if cfg!(windows) {
            &[Self::Auto, Self::Dx12, Self::Vulkan, Self::OpenGl]
        } else if cfg!(target_vendor = "apple") {
            &[Self::Auto, Self::Metal]
        } else {
            &[Self::Auto, Self::Vulkan, Self::OpenGl]
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineSettings {
    pub display: DisplayMode,
    pub backend: Backend,
    pub vsync: bool,
    /// The most frames to draw in a second; 0 for as many as there can be.
    pub max_fps: u32,
    pub skip_videos: bool,
    pub video_scaling: VideoScaling,
}

impl Default for EngineSettings {
    fn default() -> Self {
        Self::read(&Settings::default())
    }
}

impl EngineSettings {
    pub fn read(settings: &Settings) -> Self {
        fn choice<T: Default>(
            settings: &Settings,
            key: &str,
            from_name: impl Fn(&str) -> Option<T>,
        ) -> T {
            let name = settings.value(ENGINE, key);
            name.and_then(from_name).unwrap_or_default()
        }
        Self {
            display: choice(settings, "display", DisplayMode::from_name),
            backend: choice(settings, "backend", Backend::from_name),
            vsync: settings.flag(ENGINE, "vsync").unwrap_or(true),
            max_fps: settings.u32(ENGINE, "maxFps").unwrap_or(0),
            skip_videos: settings.flag(ENGINE, "skipVideos").unwrap_or(false),
            video_scaling: choice(settings, "videoScaling", VideoScaling::from_name),
        }
    }

    pub fn write(&self, settings: &mut Settings) {
        settings.set(ENGINE, "display", self.display.name());
        settings.set(ENGINE, "backend", self.backend.name());
        settings.set(ENGINE, "vsync", u32::from(self.vsync));
        settings.set(ENGINE, "maxFps", self.max_fps);
        settings.set(ENGINE, "skipVideos", u32::from(self.skip_videos));
        settings.set(ENGINE, "videoScaling", self.video_scaling.name());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_settings_survive_the_file() {
        let chosen = EngineSettings {
            display: DisplayMode::FullScreen,
            backend: Backend::OpenGl,
            vsync: false,
            max_fps: 144,
            skip_videos: true,
            video_scaling: VideoScaling::FsrDenoise,
        };
        let mut settings = Settings::parse("[render]\nmaxMips=6\n");
        chosen.write(&mut settings);
        assert_eq!(EngineSettings::read(&settings), chosen);
        assert_eq!(settings.u32(crate::RENDER, "maxMips"), Some(6));
    }

    #[test]
    fn unknown_names_mean_the_usual_choice() {
        let settings = Settings::parse("[engine]\ndisplay=sideways\nbackend=VULKAN\n");
        let read = EngineSettings::read(&settings);
        assert_eq!(read.display, DisplayMode::Window);
        assert_eq!(read.backend, Backend::Vulkan);
        assert!(read.vsync);
    }
}
