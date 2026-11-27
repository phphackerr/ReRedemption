//! Motion and animation state.

use super::*;

impl GameRuntime {
    pub fn play_actor_motion_set_mode(
        &mut self,
        actor_guid: i32,
        motion_set_mode: i32,
        motion: bool,
        speed: f32,
    ) -> bool {
        if actor_guid == 0 {
            return false;
        }
        let speed = speed
            .is_finite()
            .then_some(speed)
            .unwrap_or(COMBAT_MOTION_SPEED);
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ThingPlayMotionSetMode {
                thing_guid: actor_guid,
                motion_set_mode,
                motion,
                speed_bits: speed.to_bits(),
            });
        true
    }
}
