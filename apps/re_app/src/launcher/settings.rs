//! The game's settings as rows of the launcher's pages.

use super::Page;
use re_assets::AssetProvider;
use re_config::{
    Backend, CUSTOM_DETAIL, DisplayMode, ENGINE, EngineSettings, FrameRate, GAME_OPTIONS,
    PerformanceDisplay, PerformanceSide, RENDER, Settings, TouchSettings, VideoScaling,
};
use std::path::Path;

const MIXER: &str = "mixer";

/// One line of a page: what it is called and how it is chosen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) note: &'static str,
    pub(crate) kind: Kind,
    /// A checkbox is on when this is not zero; for a list it is the place of the chosen line.
    pub(crate) value: f32,
    /// It has no effect with the other settings as they are.
    pub(crate) idle: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Kind {
    Toggle,
    /// Its limits and its value in words.
    Slider(Limits, String),
    Choice(Vec<String>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Limits {
    pub(crate) min: f32,
    pub(crate) max: f32,
    pub(crate) step: f32,
}

impl Row {
    pub(crate) fn limits(&self) -> Limits {
        match self.kind {
            Kind::Slider(limits, _) => limits,
            _ => limits(0., 1., 1.),
        }
    }

    pub(crate) fn options(&self) -> Vec<String> {
        match &self.kind {
            Kind::Choice(options) => options.clone(),
            _ => Vec::new(),
        }
    }

    /// A choice with so many options that they would not fit side by side.
    pub(crate) fn is_long_list(&self) -> bool {
        matches!(&self.kind, Kind::Choice(options) if options.len() > 6)
    }

    pub(crate) fn is_short_list(&self) -> bool {
        matches!(self.kind, Kind::Choice(_)) && !self.is_long_list()
    }

    /// The options of a choice with their places.
    pub(crate) fn chips(&self) -> Vec<(usize, String)> {
        self.options().into_iter().enumerate().collect()
    }

    /// The value of a slider in words.
    pub(crate) fn shown(&self) -> String {
        match &self.kind {
            Kind::Slider(_, shown) => shown.clone(),
            _ => String::new(),
        }
    }
}

const fn limits(min: f32, max: f32, step: f32) -> Limits {
    Limits { min, max, step }
}

/// Where the value of a row is kept.
#[derive(Clone, Copy)]
enum Store {
    /// Section, key and the usual value.
    Flag(&'static str, &'static str, bool),
    /// A bit of the detail flags, and whether it turns the thing on or off.
    Bit(u32, bool),
    /// A whole number of the picture: its key, the usual value and the limits.
    Number(&'static str, u32, Limits),
    /// Section, key, the usual value and the limits.
    Float(&'static str, &'static str, f32, Limits),
    Choice(Choice),
    FrameRate,
}

#[derive(Clone, Copy)]
enum Choice {
    Display,
    Resolution,
    Backend,
    VideoScaling,
    Performance,
    PerformanceSide,
    Detail,
    TextureSize,
}

struct Setting {
    page: Page,
    id: &'static str,
    label: &'static str,
    note: &'static str,
    store: Store,
}

const fn setting(
    page: Page,
    id: &'static str,
    label: &'static str,
    note: &'static str,
    store: Store,
) -> Setting {
    Setting {
        page,
        id,
        label,
        note,
        store,
    }
}

/// The frame limits a slider goes through between V-Sync and none.
const FRAME_LIMITS: Limits = limits(30., 300., 5.);
/// The last place of that slider.
const NO_LIMIT: f32 = (FRAME_LIMITS.max - FRAME_LIMITS.min) / FRAME_LIMITS.step + 2.;

/// The step of what is shown in percents.
const SHARE_STEP: f32 = 0.05;
const PART: Limits = share([0., 1.]);

const fn share([min, max]: [f32; 2]) -> Limits {
    limits(min, max, SHARE_STEP)
}

#[rustfmt::skip]
const SETTINGS: &[Setting] = &[
    setting(Page::Display, "display", "Screen", "", Store::Choice(Choice::Display)),
    setting(Page::Display, "resolution", "Resolution", "", Store::Choice(Choice::Resolution)),
    setting(Page::Display, "backend", "Graphics", "If the chosen one is missing, another is used", Store::Choice(Choice::Backend)),
    setting(Page::Display, "frameRate", "Frame rate", "V-Sync at the left end, no limit at the right", Store::FrameRate),
    setting(Page::Display, "performance", "Performance display", "Shown in a corner while playing", Store::Choice(Choice::Performance)),
    setting(Page::Display, "performanceSide", "Its corner", "", Store::Choice(Choice::PerformanceSide)),
    setting(Page::Display, "smoothEdges", "Smooth edges", "Costs a phone much of its frame rate", Store::Flag(ENGINE, "smoothEdges", EngineSettings::SMOOTH_EDGES_USUALLY)),
    setting(Page::Display, "gamma", "Brightness", "", Store::Float(RENDER, "gamma", 1.4, limits(0.5, 2., 0.1))),
    setting(Page::Display, "skipVideos", "Skip videos", "Cutscenes played by the game itself stay", Store::Flag(ENGINE, "skipVideos", false)),
    setting(Page::Display, "videoScaling", "Video scaling", "", Store::Choice(Choice::VideoScaling)),

    setting(Page::Detail, "detail", "Level of detail", "Changing anything below makes it custom", Store::Choice(Choice::Detail)),
    setting(Page::Detail, "models", "Models", "", Store::Number("modelLODIndex", 9, limits(0., 9., 1.))),
    setting(Page::Detail, "heads", "Portraits", "", Store::Float(RENDER, "uiHeadLOD", 1., PART)),
    setting(Page::Detail, "particles", "Particles", "", Store::Float(RENDER, "particleLOD", 1., PART)),
    setting(Page::Detail, "marks", "Marks on walls and floors", "", Store::Number("maxDecals", 450, limits(0., 500., 50.))),
    setting(Page::Detail, "lights", "Lights on each thing", "", Store::Number("maxThingLights", 8, limits(1., 8., 1.))),
    setting(Page::Detail, "shadows", "Shadows of each thing", "", Store::Number("maxThingShadows", 4, limits(0., 4., 1.))),
    setting(Page::Detail, "shadowDetail", "Shadow quality", "", Store::Number("shadowDetailIndex", 9, limits(0., 9., 1.))),
    setting(Page::Detail, "reflections", "Reflections", "", Store::Bit(16, false)),
    setting(Page::Detail, "trilinear", "Trilinear filtering", "", Store::Bit(32, true)),
    setting(Page::Detail, "mips", "Texture levels", "", Store::Number("maxMips", 6, limits(1., 6., 1.))),
    setting(Page::Detail, "textures", "Largest texture", "", Store::Choice(Choice::TextureSize)),

    setting(Page::Sound, "music", "Music", "", Store::Float(MIXER, "musicVolume", 0.75, PART)),
    setting(Page::Sound, "effects", "Sounds and voices", "", Store::Float(MIXER, "effectsVolume", 0.75, PART)),

    setting(Page::Controls, "pitch", "Tilt the camera with the mouse", "", Store::Flag(GAME_OPTIONS, "MousePitch", true)),
    setting(Page::Controls, "slew", "Camera turns after the character", "", Store::Flag(GAME_OPTIONS, "AutoSlew", false)),
    setting(Page::Controls, "repeat", "Repeat attacks", "", Store::Flag(GAME_OPTIONS, "RepeatAttack", true)),
    setting(Page::Controls, "look", "Camera speed", "With a finger or the stick of a gamepad", Store::Float(ENGINE, TouchSettings::LOOK, 1., share(TouchSettings::LOOKS))),
    setting(Page::Controls, "touchSize", "Touch buttons: size", "", Store::Float(ENGINE, TouchSettings::SIZE, 1., share(TouchSettings::SIZES))),
    setting(Page::Controls, "touchOpacity", "Touch buttons: visibility", "Less lets more of the game through", Store::Float(ENGINE, TouchSettings::OPACITY, 1., share(TouchSettings::OPACITIES))),
    setting(Page::Controls, "leftHanded", "Touch buttons for the left hand", "The stick on the right, the strikes on the left", Store::Flag(ENGINE, TouchSettings::LEFT_HANDED, false)),
    setting(Page::Controls, "gameBar", "The game's own bar with touch", "In place of the belt, the party and the buttons at the top", Store::Flag(ENGINE, TouchSettings::GAME_BAR, false)),

    setting(Page::Gameplay, "bloodless", "No blood", "", Store::Flag(GAME_OPTIONS, "NoBlood", false)),
    setting(Page::Gameplay, "subtitles", "Subtitles", "", Store::Flag(GAME_OPTIONS, "ForceSubtitles", true)),
    setting(Page::Gameplay, "quickDisciplines", "Companions use only quick disciplines", "Those in their quick slots", Store::Flag(GAME_OPTIONS, "UseQuickDisc", false)),
    setting(Page::Gameplay, "quickItems", "Companions use only quick items", "Those in their quick slots", Store::Flag(GAME_OPTIONS, "UseQuickItems", false)),
    setting(Page::Gameplay, "healing", "Companions heal", "", Store::Flag(GAME_OPTIONS, "CastHealing", true)),
    setting(Page::Gameplay, "strengthening", "Companions strengthen the party", "", Store::Flag(GAME_OPTIONS, "CastBuff", true)),
    setting(Page::Gameplay, "harm", "Companions use harmful disciplines", "", Store::Flag(GAME_OPTIONS, "CastDamage", true)),
    setting(Page::Gameplay, "special", "Companions use other disciplines", "", Store::Flag(GAME_OPTIONS, "CastSpecial", true)),
];

/// The settings kept with a game: the player's own over those the game came with.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Choices {
    base: Settings,
    user: Settings,
}

impl Choices {
    pub(crate) fn read(folder: Option<&Path>) -> Self {
        let mut provider = AssetProvider::new();
        if let Some(folder) = folder {
            provider.mount_loose_root(folder);
        }
        Self {
            base: Settings::load(&provider, re_config::GAME_SETTINGS_FILE),
            user: Settings::load(&provider, re_config::USER_SETTINGS_FILE),
        }
    }

    fn text<'a>(&'a self, section: &str, key: &str) -> Option<&'a str> {
        let own = self.user.value(section, key);
        own.or_else(|| self.base.value(section, key))
    }

    fn number(&self, section: &str, key: &str) -> Option<u32> {
        self.text(section, key)?.parse().ok()
    }

    fn row(&self, setting: &Setting) -> Row {
        let (value, kind) = match setting.store {
            Store::Flag(section, key, usual) => {
                let on = self.number(section, key).map_or(usual, |value| value != 0);
                (f32::from(on), Kind::Toggle)
            }
            Store::Bit(bit, turns_on) => {
                let on = (self.flags() & bit != 0) == turns_on;
                (f32::from(on), Kind::Toggle)
            }
            Store::Number(key, usual, limits) => {
                let value = self.number(RENDER, key).unwrap_or(usual) as f32;
                let value = value.clamp(limits.min, limits.max);
                (value, Kind::Slider(limits, value.to_string()))
            }
            Store::Float(section, key, usual, limits) => {
                let value = self.text(section, key).and_then(re_config::parse_float);
                let value = value.filter(|value| value.is_finite()).unwrap_or(usual);
                let value = value.clamp(limits.min, limits.max);
                let shown = if limits.step == SHARE_STEP {
                    format!("{:.0}%", value * 100.)
                } else {
                    format!("{value:.1}")
                };
                (value, Kind::Slider(limits, shown))
            }
            Store::FrameRate => {
                let (place, shown) = match EngineSettings::read(&self.user).frame_rate {
                    FrameRate::VSync => (0., "V-Sync".to_owned()),
                    FrameRate::Limit(most) => {
                        let near = (most as f32).clamp(FRAME_LIMITS.min, FRAME_LIMITS.max);
                        let place = ((near - FRAME_LIMITS.min) / FRAME_LIMITS.step).round() + 1.;
                        (place, most.to_string())
                    }
                    FrameRate::Unlimited => (NO_LIMIT, "No limit".to_owned()),
                };
                (place, Kind::Slider(limits(0., NO_LIMIT, 1.), shown))
            }
            Store::Choice(choice) => {
                let (options, chosen) = self.options(choice);
                (chosen as f32, Kind::Choice(options))
            }
        };
        let engine = EngineSettings::read(&self.user);
        Row {
            id: setting.id,
            label: setting.label,
            note: setting.note,
            value,
            kind,
            idle: match setting.id {
                "resolution" => engine.display == DisplayMode::Borderless,
                "performanceSide" => engine.performance == PerformanceDisplay::Off,
                _ => false,
            },
        }
    }

    fn flags(&self) -> u32 {
        self.number(RENDER, "detailFlags").unwrap_or(32)
    }

    /// The lines of a list and the place of the chosen one.
    fn options(&self, choice: Choice) -> (Vec<String>, usize) {
        fn named<T: Copy + PartialEq>(
            all: &[T],
            chosen: T,
            name: impl Fn(T) -> &'static str,
        ) -> (Vec<String>, usize) {
            let place = all.iter().position(|one| *one == chosen).unwrap_or(0);
            (all.iter().map(|one| name(*one).to_owned()).collect(), place)
        }
        let engine = EngineSettings::read(&self.user);
        match choice {
            Choice::Display => named(DisplayMode::ALL, engine.display, |mode| match mode {
                DisplayMode::Window => "Window",
                DisplayMode::Borderless => "Borderless window",
                DisplayMode::FullScreen => "Full screen",
            }),
            Choice::Backend => {
                named(
                    Backend::of_this_system(),
                    engine.backend,
                    |backend| match backend {
                        Backend::Auto => "Automatic",
                        Backend::Dx12 => "DirectX 12",
                        Backend::Vulkan => "Vulkan",
                        Backend::Metal => "Metal",
                        Backend::OpenGl => "OpenGL",
                    },
                )
            }
            Choice::VideoScaling => {
                named(VideoScaling::ALL, engine.video_scaling, |way| match way {
                    VideoScaling::Lanczos => "Lanczos",
                    VideoScaling::Linear => "Linear",
                    VideoScaling::CatmullRom => "Catmull-Rom",
                    VideoScaling::Fsr => "FSR 1.0",
                    VideoScaling::FsrDenoise => "FSR 1.0 without noise",
                })
            }
            Choice::Performance => {
                named(
                    PerformanceDisplay::ALL,
                    engine.performance,
                    |shown| match shown {
                        PerformanceDisplay::Off => "Off",
                        PerformanceDisplay::Fps => "Frame rate",
                        PerformanceDisplay::Full => "Detailed",
                    },
                )
            }
            Choice::PerformanceSide => named(
                PerformanceSide::ALL,
                engine.performance_side,
                |side| match side {
                    PerformanceSide::Right => "Upper right",
                    PerformanceSide::Left => "Upper left",
                },
            ),
            Choice::Detail => {
                let names = ["Very low", "Low", "Normal", "High", "Custom"];
                let level = re_config::detail_level(&self.user, &self.base);
                (names.map(str::to_owned).to_vec(), level)
            }
            Choice::Resolution => {
                let (sizes, place) = self.resolutions();
                let names = sizes.iter().map(|(w, h)| format!("{w} × {h}"));
                (names.collect(), place)
            }
            Choice::TextureSize => {
                let size = self.number(RENDER, "maxMipSize").unwrap_or(256).max(1);
                let names = TEXTURE_SIZES.map(|size| format!("{size} × {size}"));
                let place = TEXTURE_SIZES.iter().rposition(|one| *one <= size);
                (names.to_vec(), place.unwrap_or(0))
            }
        }
    }

    fn resolutions(&self) -> (Vec<(u32, u32)>, usize) {
        let own = |key, usual| self.user.u32(RENDER, key).unwrap_or(usual);
        including(
            screen_sizes(),
            (own("screenWidth", 1280), own("screenHeight", 720)),
        )
    }

    /// Gives the row called `id` a value of the kind that [`Row::value`] has.
    pub(crate) fn set(&mut self, id: &str, value: f32) {
        let Some(setting) = SETTINGS.iter().find(|setting| setting.id == id) else {
            return;
        };
        match setting.store {
            Store::Flag(section, key, _) => {
                self.user.set(section, key, u32::from(value != 0.));
            }
            Store::Bit(bit, turns_on) => {
                let others = self.flags() & !bit;
                let bit = if (value != 0.) == turns_on { bit } else { 0 };
                self.user.set(RENDER, "detailFlags", others | bit);
            }
            Store::Number(key, ..) => self.user.set(RENDER, key, value.round() as u32),
            Store::Float(section, key, ..) => self.user.set_float(section, key, value),
            Store::Choice(choice) => self.choose(choice, value as usize),
            Store::FrameRate => {
                let mut engine = EngineSettings::read(&self.user);
                engine.frame_rate = if value < 1. {
                    FrameRate::VSync
                } else if value >= NO_LIMIT {
                    FrameRate::Unlimited
                } else {
                    let most = FRAME_LIMITS.min + (value.round() - 1.) * FRAME_LIMITS.step;
                    FrameRate::Limit(most as u32)
                };
                engine.write(&mut self.user);
            }
        }
        if setting.page == Page::Detail && !matches!(setting.store, Store::Choice(Choice::Detail)) {
            self.user.set(RENDER, "curDetailLevel", CUSTOM_DETAIL);
        }
    }

    fn choose(&mut self, choice: Choice, place: usize) {
        let mut engine = EngineSettings::read(&self.user);
        fn pick<T: Copy>(from: &[T], place: usize, to: &mut T) {
            if let Some(chosen) = from.get(place) {
                *to = *chosen;
            }
        }
        match choice {
            Choice::Display => pick(DisplayMode::ALL, place, &mut engine.display),
            Choice::Backend => pick(Backend::of_this_system(), place, &mut engine.backend),
            Choice::VideoScaling => pick(VideoScaling::ALL, place, &mut engine.video_scaling),
            Choice::Performance => pick(PerformanceDisplay::ALL, place, &mut engine.performance),
            Choice::PerformanceSide => {
                pick(PerformanceSide::ALL, place, &mut engine.performance_side)
            }
            Choice::Detail => {
                return re_config::change_detail_level(&mut self.user, &self.base, place);
            }
            Choice::Resolution => {
                if let Some((width, height)) = self.resolutions().0.get(place) {
                    self.user.set(RENDER, "screenWidth", width);
                    self.user.set(RENDER, "screenHeight", height);
                }
                return;
            }
            Choice::TextureSize => {
                if let Some(size) = TEXTURE_SIZES.get(place) {
                    self.user.set(RENDER, "maxMipSize", size);
                }
                return;
            }
        }
        engine.write(&mut self.user);
    }
}

const TEXTURE_SIZES: [u32; 5] = [32, 64, 128, 256, 512];

/// `usual` in order with `chosen` among them, and its place there.
fn including<T: Ord + Copy>(mut usual: Vec<T>, chosen: T) -> (Vec<T>, usize) {
    usual.push(chosen);
    usual.sort_unstable();
    usual.dedup();
    let place = usual.binary_search(&chosen).unwrap_or(0);
    (usual, place)
}

/// The resolutions worth offering.
fn screen_sizes() -> Vec<(u32, u32)> {
    let usual = [
        (640, 480),
        (800, 600),
        (1024, 768),
        (1280, 720),
        (1600, 900),
        (1920, 1080),
        (2560, 1440),
        (3840, 2160),
    ];
    #[cfg(windows)]
    let sizes = {
        use windows_sys::Win32::Graphics::Gdi::{
            DEVMODEW, ENUM_REGISTRY_SETTINGS, EnumDisplaySettingsW,
        };
        let mode = |number| {
            let mut mode = DEVMODEW {
                dmSize: size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            // SAFETY: a null name stands for the main screen, and `mode` knows its own size.
            let known = unsafe { EnumDisplaySettingsW(std::ptr::null(), number, &mut mode) };
            (known != 0).then_some((mode.dmPelsWidth, mode.dmPelsHeight))
        };
        let mut sizes: Vec<_> = (0..).map_while(mode).collect();
        sizes.extend(usual);
        if let Some((width, height)) = mode(ENUM_REGISTRY_SETTINGS) {
            sizes.retain(|size| size.0 <= width && size.1 <= height);
        }
        sizes.retain(|size| size.0 >= 640 && size.1 >= 480);
        sizes
    };
    #[cfg(not(windows))]
    let sizes = usual.to_vec();
    sizes
}

/// Settings of the window, the screen and the mouse, which a phone leaves no choice about.
const NOT_ON_PHONES: [&str; 3] = ["display", "resolution", "pitch"];

pub(crate) fn rows(page: Page, choices: &Choices) -> Vec<Row> {
    let settings = SETTINGS.iter().filter(|setting| {
        setting.page == page
            && !(cfg!(target_os = "android") && NOT_ON_PHONES.contains(&setting.id))
    });
    settings.map(|setting| choices.row(setting)).collect()
}

/// The settings of the game in `folder` with one of them changed.
pub(super) fn choices_with(folder: &Path, id: &str, value: f32) -> Choices {
    let mut choices = Choices::read(Some(folder));
    choices.set(id, value);
    choices
}

/// Changes one setting of the game in `folder` and keeps it there. The game has options of its
/// own that write the same file, so it is read anew each time.
pub(crate) fn change(folder: &Path, id: &str, value: f32) -> Result<(), String> {
    choices_with(folder, id, value)
        .user
        .save_user(folder)
        .map_err(|error| format!("The setting could not be saved in the game's folder: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chosen(choices: &Choices, id: &str) -> Row {
        let setting = SETTINGS.iter().find(|setting| setting.id == id).unwrap();
        choices.row(setting)
    }

    #[test]
    fn every_row_keeps_what_it_is_given() {
        let mut names: Vec<_> = SETTINGS.iter().map(|setting| setting.id).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), SETTINGS.len(), "every id is there once");

        for setting in SETTINGS {
            let mut choices = Choices::default();
            let row = choices.row(setting);
            let values = match &row.kind {
                Kind::Toggle => vec![0., 1.],
                Kind::Slider(limits, _) => vec![limits.min, limits.max],
                Kind::Choice(options) => (0..options.len()).map(|place| place as f32).collect(),
            };
            for value in values {
                let options = choices.row(setting).options();
                choices.set(setting.id, value);
                let row = choices.row(setting);
                if let Kind::Choice(_) = row.kind {
                    // A size of the player's own leaves the list once another is chosen.
                    let name = &options[(value as usize).min(options.len() - 1)];
                    assert_eq!(&row.options()[row.value as usize], name, "{}", setting.id);
                } else {
                    assert_eq!(row.value, value, "{}", setting.id);
                }
            }
        }
    }

    #[test]
    fn the_games_own_settings_show_until_others_are_chosen() {
        let mut choices = Choices {
            base: Settings::parse("[render]\nmaxThingLights=3\n[gameOptions]\nNoBlood=1\n"),
            user: Settings::default(),
        };
        assert_eq!(chosen(&choices, "lights").value, 3.);
        assert_eq!(chosen(&choices, "bloodless").value, 1.);
        choices.set("bloodless", 0.);
        assert_eq!(chosen(&choices, "bloodless").value, 0.);
        assert_eq!(choices.user.u32(RENDER, "maxThingLights"), None);
    }

    #[test]
    fn the_frame_rate_goes_from_vsync_to_no_limit() {
        let mut choices = Choices::default();
        let mut shown = |place| {
            choices.set("frameRate", place);
            let row = chosen(&choices, "frameRate");
            assert_eq!(row.value, place);
            row.shown()
        };
        assert_eq!(shown(0.), "V-Sync");
        assert_eq!(shown(1.), "30");
        assert_eq!(shown(7.), "60");
        assert_eq!(shown(NO_LIMIT - 1.), "300");
        assert_eq!(shown(NO_LIMIT), "No limit");
        // One written in the file by hand shows as it is.
        choices.user = Settings::parse("[engine]\nvsync=0\nmaxFps=144\n");
        assert_eq!(chosen(&choices, "frameRate").shown(), "144");
    }

    #[test]
    fn a_change_of_detail_makes_the_level_custom() {
        let mut choices = Choices::default();
        choices.set("detail", 3.);
        assert_eq!(chosen(&choices, "models").value, 8.);
        assert_eq!(chosen(&choices, "detail").value, 3.);
        choices.set("reflections", 0.);
        assert_eq!(chosen(&choices, "detail").value, CUSTOM_DETAIL as f32);
        assert_eq!(choices.user.u32(RENDER, "detailFlags"), Some(16));
    }

    #[test]
    fn the_resolution_waits_while_the_window_covers_the_screen() {
        let mut choices = Choices::default();
        assert!(!chosen(&choices, "resolution").idle);
        choices.set("display", 1.);
        assert!(chosen(&choices, "resolution").idle);
    }

    #[test]
    fn a_change_leaves_the_rest_of_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(re_config::USER_SETTINGS_FILE);
        std::fs::write(&file, "[controls]\nJump=57\n[mixer]\nspeakerType=2\n").unwrap();
        change(folder.path(), "music", 0.5).unwrap();
        let settings = Settings::parse(&std::fs::read_to_string(file).unwrap());
        assert_eq!(settings.u32("controls", "Jump"), Some(57));
        assert_eq!(settings.u32(MIXER, "speakerType"), Some(2));
        assert_eq!(settings.float(MIXER, "musicVolume"), Some(0.5));
        assert!(change(&folder.path().join("nowhere"), "music", 1.).is_err());
    }
}
