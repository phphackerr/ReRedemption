//! The title a scene shows at the top of the screen as it starts.

use crate::*;

/// How long a scene title stays on screen.
const SCENE_TITLE_DURATION: Duration = Duration::from_millis(8_000);
/// How long the title takes to fade in, and again to fade out.
const SCENE_TITLE_FADE: Duration = Duration::from_millis(2_000);

pub(crate) struct WindowSceneTitle {
    pub(crate) text: String,
    pub(crate) shown_at: Instant,
}

/// String key of the title of a scene played over a location: the scene's name with "S"
/// appended ("CNVT_3_1S"). A location loaded on its own has no title.
pub(crate) fn scene_title_key(scene_path: &str) -> Option<String> {
    let (_, scene) = scene_path.split_once('+')?;
    let name = asset_stem_key(scene);
    (!name.is_empty()).then(|| format!("{name}s"))
}

/// Opacity of a title `elapsed` after it appeared, or `None` once it is gone.
pub(crate) fn scene_title_alpha(elapsed: Duration) -> Option<f32> {
    let remaining = SCENE_TITLE_DURATION.checked_sub(elapsed)?;
    if remaining.is_zero() {
        return None;
    }
    let fade = SCENE_TITLE_FADE.as_secs_f32();
    let fade_in = elapsed.as_secs_f32() / fade;
    let fade_out = remaining.as_secs_f32() / fade;
    Some(fade_in.min(fade_out).min(1.0))
}

impl WindowShell {
    /// Shows the title of the scene that just started. A title starting with "<>" marks a
    /// scene without one, and none is shown over an open read-text box.
    pub(crate) fn start_scene_title(&mut self) {
        self.scene_title = None;
        self.forget_game_over();
        if self.read_text.is_some() {
            return;
        }
        let Some(key) = self.scene_path.as_deref().and_then(scene_title_key) else {
            return;
        };
        let text = localized_ui_string(&self.localized_strings, &key);
        if text.starts_with("<>") {
            return;
        }
        self.scene_title = Some(WindowSceneTitle {
            text,
            shown_at: Instant::now(),
        });
    }

    pub(crate) fn scene_title_overlay_frame(&mut self) -> Option<re_ui::SceneTitleOverlayFrame> {
        let title = self.scene_title.as_ref()?;
        let Some(alpha) = scene_title_alpha(title.shown_at.elapsed()) else {
            self.scene_title = None;
            return None;
        };
        Some(re_ui::SceneTitleOverlayFrame {
            text: title.text.clone(),
            alpha,
        })
    }
}
