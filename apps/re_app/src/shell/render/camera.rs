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
        let mut visibility = self
            .script_runtime
            .as_ref()
            .map(|runtime| {
                runtime
                    .viewer_model_visibility_snapshot(&swinging_actors, &discipline_casting_actors)
            })
            .unwrap_or_default();
        // The first-person view looks out of the player's head, so the player's own model is
        // not drawn while it lasts.
        if let Some(player_guid) = self
            .player
            .as_ref()
            .and_then(|player| player.visual.as_ref())
            .and_then(|visual| i32::try_from(visual.thing_guid).ok())
        {
            match visibility
                .iter_mut()
                .find(|(thing_guid, _, _)| *thing_guid == player_guid)
            {
                Some((_, hidden, _)) => *hidden |= self.first_person_view,
                None => visibility.push((player_guid, self.first_person_view, 1.0)),
            }
        }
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
