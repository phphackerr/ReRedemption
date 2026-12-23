//! Getting the places next to the one shown ready in the background.

use super::*;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct WindowStaticScenePreloadTiming {
    pub(crate) plan_ms: f32,
    pub(crate) bitmaps_ms: f32,
}

#[derive(Debug, Clone)]
pub(crate) struct WindowStaticScenePreloadTarget {
    pub(crate) chronicle: String,
    pub(crate) location: String,
    pub(crate) scene_override: Option<String>,
    pub(crate) loaded_path: String,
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
    pub(crate) result:
        std::result::Result<(String, PlannedScene, WindowStaticScenePreloadTiming), String>,
}
