//! UI pane state.

use super::*;

pub(crate) fn spawn_stdin_console_thread() -> Receiver<String> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else {
                break;
            };
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    rx
}

pub(crate) use re_ui::FrontendMenuPage as WindowFrontendMenu;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WindowMapState {
    pub(crate) plan: re_scene::ChronicleMapPlan,
    pub(crate) hovered: Option<re_scene::ChronicleMapHit>,
    pub(crate) close_pressed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WindowRolloverDescription {
    pub(crate) text: String,
    pub(crate) argb: u32,
    pub(crate) large_lines: Vec<String>,
}

pub(crate) fn load_window_rollover_large_backgrounds(
    provider: &re_assets::AssetProvider,
) -> Option<re_ui::RolloverBackgroundAssets> {
    fn load(
        provider: &re_assets::AssetProvider,
        path: &str,
    ) -> Option<re_ui::RolloverTextureAsset> {
        let blob = provider.open(path, re_assets::AssetClass::UiLookup).ok()?;
        let image = re_formats::decode_tga(&blob.bytes).ok()?;
        Some(re_ui::RolloverTextureAsset {
            width: u32::from(image.width),
            height: u32::from(image.height),
            rgba_pixels: image.rgba,
        })
    }

    Some(re_ui::RolloverBackgroundAssets {
        left: load(provider, r"ui\Materials\descLargeSP01.tga")?,
        right: load(provider, r"ui\Materials\descLargeSP02.tga")?,
    })
}

#[derive(Default)]
pub(crate) struct WindowConsoleState {
    pub(crate) skin: Option<std::sync::Arc<re_ui::ConsoleSkin>>,
    pub(crate) scroll: usize,
    pub(crate) max_scenes: Option<usize>,
    pub(crate) hands: Option<bool>,
    pub(crate) disable_prelights: bool,
    pub(crate) camera_side: bool,
    pub(crate) ai_trace: bool,
    pub(crate) combat_messages: bool,
    pub(crate) in_script_command: bool,
    pub(crate) performance: re_config::PerformanceDisplay,
    pub(crate) performance_side: re_config::PerformanceSide,
    pub(crate) max_fps: f32,
    pub(crate) hide_heads: bool,
    pub(crate) hide_particles: bool,
    pub(crate) last_draw: Option<std::time::Instant>,
    pub(crate) runtime: re_game::ConsoleRuntime,
    pub(crate) active: bool,
    pub(crate) input: String,
    pub(crate) emitted_output_lines: usize,
    pub(crate) history_cursor: Option<usize>,
    pub(crate) fingers: FingerConsole,
}

#[derive(Default)]
pub(crate) struct WindowPerfDiagnostics {
    pub(crate) enabled: bool,
    pub(crate) last_report: Option<Instant>,
    pub(crate) last: WindowFrameDiagnostics,
    pub(crate) accumulated: WindowPerfAccumulator,
}

#[derive(Default)]
pub(crate) struct WindowPerfAccumulator {
    pub(crate) frames: usize,
    pub(crate) frame_ms_sum: f32,
    pub(crate) render_ms_sum: f32,
    pub(crate) particle_update_ms_sum: f32,
    pub(crate) surface_encode_ms_sum: f32,
    pub(crate) surface_submit_present_ms_sum: f32,
    pub(crate) frame_ms_max: f32,
    pub(crate) render_ms_max: f32,
    pub(crate) particle_update_ms_max: f32,
    pub(crate) surface_encode_ms_max: f32,
    pub(crate) surface_submit_present_ms_max: f32,
}

pub(crate) struct WindowPerfSummary {
    pub(crate) fps: f32,
    pub(crate) frame_ms_avg: f32,
    pub(crate) frame_ms_max: f32,
    pub(crate) render_ms_avg: f32,
    pub(crate) render_ms_max: f32,
    pub(crate) particle_update_ms_avg: f32,
    pub(crate) particle_update_ms_max: f32,
    pub(crate) surface_encode_ms_avg: f32,
    pub(crate) surface_encode_ms_max: f32,
    pub(crate) surface_submit_present_ms_avg: f32,
    pub(crate) surface_submit_present_ms_max: f32,
}
