//! Command-line arguments and the scene/level/Chronicle load request.

use crate::*;

/// Parsed command line. `Default` is "no tool selected, no window".
#[derive(Debug, Default)]
pub(crate) struct Args {
    pub(crate) no_video: bool,
    pub(crate) start: StartOptions,
    /// `None` leaves it to the settings.
    pub(crate) video_filter: Option<re_render::VideoFilter>,
    pub(crate) game_data: PathBuf,
    pub(crate) check_assets: bool,
    pub(crate) particle_fx_plan: bool,
    pub(crate) particle_runtime_smoke_ms: Option<f32>,
    pub(crate) particle_render_plan_ms: Option<f32>,
    pub(crate) particle_gpu_smoke_ms: Option<f32>,
    pub(crate) particle_template: Option<String>,
    pub(crate) scene_particle_plan: Option<String>,
    pub(crate) scene_plan: Option<String>,
    pub(crate) render_scene: Option<String>,
    pub(crate) render_scene_drawables: Option<String>,
    pub(crate) render_scene_gpu_smoke: Option<String>,
    pub(crate) render_scene_particles_gpu_smoke: Option<String>,
    pub(crate) render_scene_gpu_smoke_limit: Option<usize>,
    pub(crate) render_scene_smoke_limit: Option<usize>,
    pub(crate) render_scene_smoke_strict: bool,
    pub(crate) scene_call: Option<String>,
    pub(crate) scene_fire_timers: bool,
    pub(crate) scene_tick_ms: Option<i32>,
    pub(crate) scene_smoke_limit: Option<usize>,
    pub(crate) scene_smoke_strict: bool,
    pub(crate) console_commands: Vec<String>,
    pub(crate) window: bool,
    pub(crate) window_request: Option<WindowLoadRequest>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WindowLoadRequest {
    Scene(String),
    Level(String),
    Chronicle {
        chronicle: String,
        location: Option<String>,
        entrance: Option<i32>,
    },
    ChronicleScene {
        chronicle: String,
        location: String,
        scene: String,
        entrance: Option<i32>,
    },
}

impl WindowLoadRequest {
    pub(crate) fn label(&self) -> String {
        match self {
            Self::Scene(scene) => format!("scene:{scene}"),
            Self::Level(level) => format!("level:{level}"),
            Self::Chronicle {
                chronicle,
                location,
                entrance,
            } => match location {
                Some(location) => match entrance {
                    Some(entrance) => {
                        format!("chronicle:{chronicle}:{location}:entrance{entrance}")
                    }
                    None => format!("chronicle:{chronicle}:{location}"),
                },
                None => format!("chronicle:{chronicle}"),
            },
            Self::ChronicleScene {
                chronicle,
                location,
                scene,
                entrance,
            } => match entrance {
                Some(entrance) => {
                    format!("chronicle:{chronicle}:{location}:{scene}:entrance{entrance}")
                }
                None => format!("chronicle:{chronicle}:{location}:{scene}"),
            },
        }
    }

    pub(crate) fn chronicle(&self) -> Option<&str> {
        match self {
            Self::Chronicle { chronicle, .. } | Self::ChronicleScene { chronicle, .. } => {
                Some(chronicle)
            }
            Self::Scene(_) | Self::Level(_) => None,
        }
    }
}
