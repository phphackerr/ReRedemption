//! The options the game itself is started with. Each may begin with `-` or `/`, in any case.

use crate::*;
use re_config::{DisplayMode, RENDER, Settings};
use std::iter::Peekable;

/// The picture is drawn without the level's light maps.
const DETAIL_VERTEX_LIGHT: u32 = 1;
const DETAIL_NO_FOG: u32 = 0x4000;
const DEFAULT_DETAIL: u32 = 32;

/// What was asked for as the game was started.
#[derive(Debug, Default)]
pub(crate) struct StartOptions {
    settings: Settings,
    detail_flags: u32,
    /// `None` leaves it to the settings.
    pub(crate) display: Option<DisplayMode>,
    pub(crate) no_vsync: bool,
    pub(crate) no_sound: bool,
    pub(crate) no_cutscenes: bool,
    /// A folder whose files stand in for the game's.
    pub(crate) user_folder: Option<PathBuf>,
    chronicle: Option<String>,
    level: Option<String>,
    scene: Option<String>,
}

fn number(rest: &mut Peekable<impl Iterator<Item = String>>) -> Option<f32> {
    let value = rest.peek()?.parse().ok().filter(|v: &f32| v.is_finite())?;
    rest.next();
    Some(value)
}

impl StartOptions {
    /// Takes in the option `arg` with what follows it. `false` for one the game does not know.
    pub(crate) fn take(
        &mut self,
        arg: &str,
        rest: &mut Peekable<impl Iterator<Item = String>>,
    ) -> bool {
        let Some(name) = arg.strip_prefix(['-', '/']) else {
            return false;
        };
        match name.to_ascii_lowercase().as_str() {
            "window" => self.display = Some(DisplayMode::Window),
            "full" => self.display = Some(DisplayMode::Borderless),
            "novsync" => self.no_vsync = true,
            "nofog" => self.detail_flags |= DETAIL_NO_FOG,
            "vertexlight" => self.detail_flags |= DETAIL_VERTEX_LIGHT,
            "nosound" => self.no_sound = true,
            "nocutscenes" => self.no_cutscenes = true,
            "gamma" => {
                if let Some(gamma) = number(rest) {
                    self.settings
                        .set_float(RENDER, "gamma", gamma.clamp(0.5, 2.0));
                }
            }
            "size" => {
                for side in ["screenWidth", "screenHeight"] {
                    if let Some(length) = number(rest) {
                        self.settings.set(RENDER, side, length as u32);
                    }
                }
            }
            "modellod" => {
                if let Some(scale) = number(rest) {
                    self.settings
                        .set_float(RENDER, "modelLODScale", scale.max(0.0));
                }
            }
            "shadowdetail" => {
                if let Some(mode) = number(rest) {
                    self.settings.set(RENDER, "shadowMode", mode as u32);
                }
                for key in [
                    "shadowDetail",
                    "shadowHeight",
                    "shadowMaxDist",
                    "shadowFullDist",
                ] {
                    if let Some(value) = number(rest) {
                        self.settings.set_float(RENDER, key, value);
                    }
                }
            }
            "user" => self.user_folder = rest.next().map(PathBuf::from),
            "chron" => self.chronicle = rest.next(),
            "level" => self.level = rest.next(),
            "scene" => self.scene = rest.next(),
            // What these are about is settled by the display itself nowadays.
            "depth" | "board" | "maxmip" | "skipmip" => {
                number(rest);
            }
            "render" => {
                rest.next();
            }
            "console" | "devmode" | "auto" | "zbuffer" | "tl" | "32" | "md" => {}
            _ => return false,
        }
        true
    }

    /// Mounts the game's files, those of the user's folder first.
    pub(crate) fn mount(
        provider: &mut re_assets::AssetProvider,
        game_data: &std::path::Path,
        user_folder: Option<&std::path::Path>,
    ) -> std::result::Result<bool, re_assets::AssetError> {
        if let Some(folder) = user_folder {
            provider.mount_loose_root(game_data.join(folder));
        }
        re_assets::mount_default_game_data(provider, game_data)
    }

    /// The settings asked for, over the ones in `files`.
    pub(crate) fn settings(&self, files: &Settings) -> Settings {
        let mut settings = self.settings.clone();
        if self.detail_flags != 0 {
            let flags = files.u32(RENDER, "detailFlags").unwrap_or(DEFAULT_DETAIL);
            settings.set(RENDER, "detailFlags", flags | self.detail_flags);
        }
        settings
    }

    /// Where a new game begins, when it was asked to begin elsewhere than it does.
    pub(crate) fn new_game(
        &self,
        provider: &re_assets::AssetProvider,
    ) -> Option<WindowLoadRequest> {
        let Some(chronicle) = &self.chronicle else {
            let scene = self.scene.as_ref().or(self.level.as_ref())?;
            let scene = re_core::path::without_extension(scene);
            return Some(WindowLoadRequest::Scene(format!("{scene}.nsd")));
        };
        let chronicle = re_core::path::with_extension(chronicle, ".nsc");
        // The level tells which of the chronicle's places it is, and the scene what goes on there.
        let place = self.level.as_deref().and_then(|level| {
            let place = resolve_window_chronicle_scene(provider, &chronicle, Some(level));
            Some(place.ok()?.0.name)
        });
        Some(match (place, &self.scene) {
            (Some(location), Some(scene)) => WindowLoadRequest::ChronicleScene {
                chronicle,
                location,
                scene: re_core::path::with_extension(scene, ".nsd"),
                entrance: None,
            },
            (location, _) => WindowLoadRequest::Chronicle {
                chronicle,
                location,
                entrance: None,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> (StartOptions, Vec<String>) {
        let mut options = StartOptions::default();
        let mut unknown = Vec::new();
        let mut args = line.split(' ').map(str::to_owned).peekable();
        while let Some(arg) = args.next() {
            if !options.take(&arg, &mut args) {
                unknown.push(arg);
            }
        }
        (options, unknown)
    }

    #[test]
    fn options_take_what_follows_them() {
        let (options, unknown) = read(
            "-Window /size 800 -gamma 9 -shadowDetail 2 0.5 -what -vertexlight /NOFOG -user mods",
        );
        assert_eq!(unknown, ["-what"]);
        assert_eq!(options.display, Some(DisplayMode::Window));
        assert_eq!(options.user_folder, Some("mods".into()));
        let mut files = Settings::default();
        files.set(RENDER, "detailFlags", 16);
        let settings = options.settings(&files);
        assert_eq!(settings.u32(RENDER, "screenWidth"), Some(800));
        assert_eq!(settings.u32(RENDER, "screenHeight"), None);
        assert_eq!(settings.float(RENDER, "gamma"), Some(2.0));
        assert_eq!(settings.u32(RENDER, "shadowMode"), Some(2));
        assert_eq!(settings.float(RENDER, "shadowDetail"), Some(0.5));
        assert_eq!(settings.float(RENDER, "shadowHeight"), None);
        assert_eq!(settings.u32(RENDER, "detailFlags"), Some(0x4011));
        assert_eq!(options.new_game(&re_assets::AssetProvider::new()), None);
    }

    #[test]
    #[ignore = "GAME_DATA"]
    fn a_level_and_a_scene_tell_where_a_new_game_begins() {
        let mut provider = re_assets::AssetProvider::new();
        re_assets::mount_default_game_data(&mut provider, std::env::var("GAME_DATA").unwrap())
            .unwrap();
        let begins = |line| {
            let request = read(line).0.new_game(&provider);
            request.map(|request| request.label())
        };
        assert_eq!(
            begins("-chron prague -level P1_SIMN -scene SIM1_5_1").as_deref(),
            Some("chronicle:prague.nsc:SilverMinesNight:SIM1_5_1.nsd")
        );
        assert_eq!(
            begins("-scene sew2_35_1").as_deref(),
            Some("scene:sew2_35_1.nsd")
        );
        assert_eq!(
            begins("-chron london").as_deref(),
            Some("chronicle:london.nsc")
        );
        assert_eq!(
            begins("-chron london -level nowhere").as_deref(),
            Some("chronicle:london.nsc")
        );
    }
}
