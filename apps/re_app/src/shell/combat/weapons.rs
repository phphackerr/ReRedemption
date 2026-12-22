//! Weapon state, ammo and reloads.

use super::*;

impl WindowShell {
    pub(crate) fn apply_actor_weapon_motion_mode(
        &mut self,
        thing_guid: u32,
        motion_set_mode: i32,
        speed: f32,
    ) -> bool {
        let weapon_drawable_index = self
            .scene_plan
            .as_ref()
            .and_then(|plan| re_scene::actor_weapon_drawable_index(plan, thing_guid));
        let Some(weapon_drawable_index) = weapon_drawable_index else {
            return false;
        };
        let resolution =
            self.resolve_render_drawable_motion_mode(weapon_drawable_index, motion_set_mode);
        let Some(animation) =
            self.load_render_drawable_motion_animation(weapon_drawable_index, &resolution)
        else {
            return false;
        };
        self.apply_render_drawable_motion_animation(
            weapon_drawable_index,
            animation,
            speed,
            resolution.loops(),
        )
    }
}
