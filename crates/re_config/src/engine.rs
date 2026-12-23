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

named!(
    /// What the corner of the screen tells about how the game runs.
    PerformanceDisplay {
        #[default]
        Off = "off",
        /// The frame rate alone.
        Fps = "fps",
        /// The frame rate, the slowest frames, and what the game takes of the computer.
        Full = "full",
    }
);

named!(
    /// The upper corner that tells it.
    PerformanceSide {
        #[default]
        Right = "right",
        Left = "left",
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

/// How many frames are drawn in a second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameRate {
    /// As many as the screen shows, each at its turn.
    #[default]
    VSync,
    /// At most this many, but at least one.
    Limit(u32),
    Unlimited,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineSettings {
    pub display: DisplayMode,
    pub backend: Backend,
    pub frame_rate: FrameRate,
    pub skip_videos: bool,
    pub smooth_edges: bool,
    pub video_scaling: VideoScaling,
    pub performance: PerformanceDisplay,
    pub performance_side: PerformanceSide,
}

impl Default for EngineSettings {
    fn default() -> Self {
        Self::read(&Settings::default())
    }
}

impl EngineSettings {
    /// Smooth edges take a phone half of its graphics card's time, and its pixels are too small
    /// for the difference to be seen much.
    pub const SMOOTH_EDGES_USUALLY: bool = !cfg!(target_os = "android");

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
            frame_rate: if settings.flag(ENGINE, "vsync").unwrap_or(true) {
                FrameRate::VSync
            } else {
                match settings.u32(ENGINE, "maxFps") {
                    None | Some(0) => FrameRate::Unlimited,
                    Some(most) => FrameRate::Limit(most),
                }
            },
            skip_videos: settings.flag(ENGINE, "skipVideos").unwrap_or(false),
            smooth_edges: settings
                .flag(ENGINE, "smoothEdges")
                .unwrap_or(Self::SMOOTH_EDGES_USUALLY),
            video_scaling: choice(settings, "videoScaling", VideoScaling::from_name),
            performance: choice(settings, "performance", PerformanceDisplay::from_name),
            performance_side: choice(settings, "performanceSide", PerformanceSide::from_name),
        }
    }

    pub fn write(&self, settings: &mut Settings) {
        settings.set(ENGINE, "display", self.display.name());
        settings.set(ENGINE, "backend", self.backend.name());
        let (vsync, most) = match self.frame_rate {
            FrameRate::VSync => (1, 0),
            FrameRate::Limit(most) => (0, most),
            FrameRate::Unlimited => (0, 0),
        };
        settings.set(ENGINE, "vsync", vsync);
        settings.set(ENGINE, "maxFps", most);
        settings.set(ENGINE, "skipVideos", u32::from(self.skip_videos));
        settings.set(ENGINE, "smoothEdges", u32::from(self.smooth_edges));
        settings.set(ENGINE, "videoScaling", self.video_scaling.name());
        settings.set(ENGINE, "performance", self.performance.name());
        settings.set(ENGINE, "performanceSide", self.performance_side.name());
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
            frame_rate: FrameRate::Limit(144),
            skip_videos: true,
            smooth_edges: !EngineSettings::SMOOTH_EDGES_USUALLY,
            video_scaling: VideoScaling::FsrDenoise,
            performance: PerformanceDisplay::Full,
            performance_side: PerformanceSide::Left,
        };
        let mut settings = Settings::parse("[render]\nmaxMips=6\n");
        chosen.write(&mut settings);
        assert_eq!(EngineSettings::read(&settings), chosen);
        assert_eq!(settings.u32(crate::RENDER, "maxMips"), Some(6));
        for frame_rate in [FrameRate::Unlimited, FrameRate::VSync] {
            let chosen = EngineSettings {
                frame_rate,
                ..chosen
            };
            chosen.write(&mut settings);
            assert_eq!(EngineSettings::read(&settings), chosen);
        }
    }

    #[test]
    fn unknown_names_mean_the_usual_choice() {
        let settings = Settings::parse("[engine]\ndisplay=sideways\nbackend=VULKAN\n");
        let read = EngineSettings::read(&settings);
        assert_eq!(read.display, DisplayMode::Window);
        assert_eq!(read.backend, Backend::Vulkan);
        assert_eq!(read.frame_rate, FrameRate::VSync);
    }
}
