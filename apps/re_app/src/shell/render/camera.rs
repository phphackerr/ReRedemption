//! Scripted camera.

use super::*;

impl WindowShell {
    pub(crate) fn sync_runtime_model_viewer_visibility(&mut self) -> usize {
        let swinging_actors = self
            .combat
            .pending_attacks
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        let discipline_casting_actors = self
            .active_discipline_casts
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        let visibility = self
            .script_runtime
            .as_ref()
            .map(|runtime| {
                runtime
                    .viewer_model_visibility_snapshot(&swinging_actors, &discipline_casting_actors)
            })
            .unwrap_or_default();
        let Some(renderer) = &self.renderer else {
            return 0;
        };
        let Some(scene_renderer) = &mut self.scene_renderer else {
            return 0;
        };
        visibility
            .into_iter()
            .filter_map(|(thing_guid, hidden, scale)| {
                u32::try_from(thing_guid).ok().map(|thing_guid| {
                    scene_renderer.set_model_viewer_visibility_for_thing_guid(
                        renderer.queue(),
                        thing_guid,
                        hidden,
                        scale,
                    )
                })
            })
            .sum()
    }
}
