//! Background preloading of static scenes.

use super::*;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct WindowStaticScenePreloadTiming {
    pub(crate) plan_ms: f32,
    pub(crate) upload_ms: f32,
    pub(crate) bitmaps_ms: f32,
    pub(crate) gpu_resources_ms: f32,
    pub(crate) scene_renderer_ms: f32,
}

#[derive(Debug, Clone)]
pub(crate) struct WindowStaticScenePreloadTarget {
    pub(crate) chronicle: String,
    pub(crate) location: String,
    pub(crate) scene_override: Option<String>,
    pub(crate) loaded_path: String,
    /// The guids the scene's things went by when it was last loaded.
    pub(crate) thing_guids: Option<re_scene::templates::ThingGuids>,
    /// Where the scene's things take guids if it was not loaded before. Without it they are
    /// left unnumbered, and the scene is built again when it loads.
    pub(crate) guid_counter: Option<re_game::ThingGuidCounter>,
    /// The guid of the party's leader, who enters a scene without a player of its own.
    pub(crate) player_guid: Option<u32>,
}

pub(crate) struct WindowStaticScenePreloadWorker {
    pub(crate) command_tx: mpsc::Sender<WindowStaticScenePreloadWorkerCommand>,
    pub(crate) result_rx: Receiver<WindowStaticScenePreloadWorkerResult>,
    pub(crate) handle: Option<thread::JoinHandle<()>>,
}

pub(crate) enum WindowStaticScenePreloadWorkerCommand {
    Schedule {
        generation: u64,
        targets: Vec<WindowStaticScenePreloadTarget>,
    },
    Stop,
}

pub(crate) struct WindowStaticScenePreloadWorkerResult {
    pub(crate) generation: u64,
    pub(crate) target: WindowStaticScenePreloadTarget,
    pub(crate) total_ms: f32,
    pub(crate) result: std::result::Result<
        (
            String,
            WindowStaticSceneCacheEntry,
            WindowStaticScenePreloadTiming,
        ),
        String,
    >,
}
