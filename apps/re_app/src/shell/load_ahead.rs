//! Loading a scene on a thread of its own while the window shows something else, a movie say.

use crate::*;
use std::thread::JoinHandle;

/// What scenes are built with on the graphics card.
#[derive(Clone)]
pub(crate) struct SceneGpu {
    device: wgpu::Device,
    queue: re_render::FrameQueue,
    scene_format: wgpu::TextureFormat,
}

impl SceneGpu {
    pub(crate) fn of(renderer: &re_render::SurfaceRenderer) -> Self {
        Self {
            device: renderer.device().clone(),
            queue: renderer.queue().clone(),
            scene_format: renderer.scene_format(),
        }
    }

    pub(crate) fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub(crate) fn queue(&self) -> &re_render::FrameQueue {
        &self.queue
    }

    pub(crate) fn scene_format(&self) -> wgpu::TextureFormat {
        self.scene_format
    }
}

/// What the window knows that loading a scene reads and adds to. It goes along to the thread
/// that loads one and comes back with the scene.
#[derive(Default)]
struct LoadingState {
    static_scenes: BTreeMap<String, WindowStaticSceneCacheEntry>,
    bitmaps: BitmapTextureLoadCache,
    particle_textures: ParticleTextureLoadCache,
    render_builds: re_scene::RenderSceneBuildCache,
    particle_fx_plan: Option<re_scene::ParticleFxRuntimePlan>,
    particle_runtime_config: Option<Vec<re_scene::ParticleEmitterRuntimeConfig>>,
    codex_runtime_template: Option<re_game::CodexScriptRuntime>,
    exits: SequenceExitState,
    progress: PersistentRpgState,
    thing_guids: BTreeMap<String, re_scene::templates::ThingGuids>,
}

/// A scene on its way in while something else is on screen.
pub(crate) struct SceneLoadAhead {
    request: WindowLoadRequest,
    worker: JoinHandle<(LoadingState, Result<WindowSceneLoadResult>)>,
}

impl SceneLoadAhead {
    /// Whether the scene is there, so that taking it keeps nobody waiting.
    pub(crate) fn ready(&self) -> bool {
        self.worker.is_finished()
    }
}

impl WindowShell {
    /// Starts to load the scene a game begins in. Nothing of a game may be going on.
    pub(crate) fn load_ahead(&mut self, request: WindowLoadRequest) {
        let Some(renderer) = &self.renderer else {
            return;
        };
        let gpu = SceneGpu::of(renderer);
        let provider = self.provider.clone();
        let random = self.game_fast_random.clone();
        self.collect_static_scene_preload_results();
        let mut state = LoadingState::default();
        self.swap_loading_state(&mut state);
        let asked = request.clone();
        let worker = std::thread::spawn(move || {
            let loaded = load_window_request_pipeline(
                &provider,
                &asked,
                &gpu,
                &mut state.static_scenes,
                &mut state.bitmaps,
                &mut state.particle_textures,
                &mut state.render_builds,
                &mut state.particle_fx_plan,
                &mut state.particle_runtime_config,
                &mut state.codex_runtime_template,
                random,
                &state.exits,
                &state.progress,
                None,
                &mut SceneGuidContext::new(None, &mut state.thing_guids),
            );
            (state, loaded)
        });
        self.loading_ahead = Some(SceneLoadAhead { request, worker });
    }

    /// Takes the scene that was loaded ahead, waiting for the rest of it if need be. `None`
    /// when there is none, or it is not the one asked for.
    pub(crate) fn take_loaded_ahead(
        &mut self,
        request: &WindowLoadRequest,
    ) -> Option<Result<WindowSceneLoadResult>> {
        let ahead = self.loading_ahead.take()?;
        let Ok((mut state, loaded)) = ahead.worker.join() else {
            // What went along is lost, and is made anew by whoever needs it.
            return None;
        };
        self.swap_loading_state(&mut state);
        (ahead.request == *request).then_some(loaded)
    }

    fn swap_loading_state(&mut self, state: &mut LoadingState) {
        use std::mem::swap;
        swap(&mut self.static_scene_cache, &mut state.static_scenes);
        swap(&mut self.bitmap_cache, &mut state.bitmaps);
        swap(
            &mut self.particle_texture_cache,
            &mut state.particle_textures,
        );
        swap(&mut self.render_build_cache, &mut state.render_builds);
        swap(
            &mut self.particle_fx_plan_cache,
            &mut state.particle_fx_plan,
        );
        swap(
            &mut self.particle_runtime_config_cache,
            &mut state.particle_runtime_config,
        );
        swap(
            &mut self.codex_runtime_template,
            &mut state.codex_runtime_template,
        );
        swap(&mut self.sequence_exit_state, &mut state.exits);
        swap(&mut self.persistent_rpg_state, &mut state.progress);
        swap(&mut self.thing_guid_tables, &mut state.thing_guids);
    }
}
