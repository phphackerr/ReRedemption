//! The way things go between the frames of their scene.

use super::*;
use re_save::PathState;

/// How long a thing with this much of its way to do in a second takes to do it all.
pub(super) fn path_duration_ms(rate: f32) -> f32 {
    let duration = 1000.0 / rate.abs();
    if duration.is_finite() {
        duration.max(1.0)
    } else {
        1.0
    }
}

impl GameRuntime {
    /// How a thing stands before it first goes anywhere.
    fn path_at_start(&self, key: (usize, u32)) -> PathState {
        let first_frame = self
            .sessions
            .get(key.0)
            .and_then(|session| session.frame_aux_vectors.get(&key.1)?.first());
        PathState {
            angles: first_frame.copied().unwrap_or_default(),
            ..Default::default()
        }
    }

    /// The path of a thing that is about to move.
    pub(super) fn path_mut(&mut self, key: (usize, u32)) -> &mut PathState {
        let start = self.path_at_start(key);
        self.paths.entry(key.1 as i32).or_insert(start)
    }

    /// The path of a thing of the scene, as a save has it.
    pub(crate) fn thing_path(&self, layer: usize, thing_guid: i32) -> PathState {
        match self.paths.get(&thing_guid) {
            Some(path) => *path,
            None => self.path_at_start((layer, thing_guid as u32)),
        }
    }

    /// Puts a thing where a save has it on its path, and sends it on if it was on its way.
    pub(crate) fn restore_thing_path(&mut self, layer: usize, thing_guid: i32, path: &PathState) {
        let key = (layer, thing_guid as u32);
        self.paths.insert(thing_guid, *path);
        if let Some(thing) = self.world_state.things.get_mut(&thing_guid) {
            thing.current_frame = path.current_frame;
            thing.goal_frame = path.goal_frame;
        }
        for session in &mut self.sessions {
            let host = session.session.script_runtime.host_mut();
            host.seed_thing_frames(thing_guid, path.current_frame, path.goal_frame);
        }
        self.frame_animations.remove(&key);
        self.pivot_animations.remove(&key);
        if !path.is_moving() {
            return;
        }
        let thing_index = self
            .sessions
            .get(layer)
            .and_then(|session| render_thing_index_for_session(session, key.1));
        let duration_ms = path_duration_ms(path.rate);
        let progress = path.progress.clamp(0.0, 1.0);
        let now = re_core::clock::now();
        let done = Duration::from_secs_f32(duration_ms.min(1e9) * progress / 1000.0);
        let started_at = now.checked_sub(done).unwrap_or(now);
        if path.pivots() {
            self.pivot_animations.insert(
                key,
                ScriptPivotAnimation {
                    thing_index,
                    thing_handle: key.1,
                    frame_num: path.goal_frame,
                    pivot: path.pivot,
                    rotation_degrees: path.angle_delta,
                    duration_ms,
                    started_at,
                    last_progress: progress,
                },
            );
        } else {
            self.frame_animations.insert(
                key,
                ScriptFrameAnimation {
                    thing_index,
                    thing_handle: key.1,
                    frame_num: path.goal_frame,
                    from: path.from,
                    to: std::array::from_fn(|i| path.from[i] + path.delta[i]),
                    from_orientation: path.from_angles,
                    rotation_degrees: path.angle_delta,
                    duration_ms,
                    started_at,
                    last_progress: progress,
                },
            );
        }
    }

    /// The thing got to the end of its way.
    pub(super) fn end_thing_path(&mut self, thing_handle: u32, frame_num: i32) {
        let Ok(thing_guid) = i32::try_from(thing_handle) else {
            return;
        };
        if let Some(path) = self.paths.get_mut(&thing_guid) {
            path.arrive();
        }
        if let Some(thing) = self.world_state.things.get_mut(&thing_guid) {
            thing.current_frame = frame_num;
            thing.goal_frame = frame_num;
            thing.move_to_frame = None;
            thing.rotate_pivot = None;
        }
    }
}
