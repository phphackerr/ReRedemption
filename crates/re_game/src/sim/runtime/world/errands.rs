//! Actors sent to use things.
use super::*;

/// Beyond this an actor runs to what it is to use.
const RUN_BEYOND: f32 = 300.0;

/// An actor's way to a thing it is to use.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Errand {
    target: i32,
    /// When to see again whether the thing is in reach.
    look_at: Instant,
}

impl GameRuntime {
    pub(crate) fn begin_errand(&mut self, actor_guid: i32, target: i32) {
        let look_at = re_core::clock::now();
        self.errands.insert(actor_guid, Errand { target, look_at });
    }

    /// Whoever has come within reach of what they were sent to use uses it.
    pub(crate) fn advance_errands(
        &mut self,
        now: Instant,
        collision: Option<&crate::WorldCollisionMesh>,
        report: &mut ScriptAdvanceReport,
    ) {
        let due = self
            .errands
            .iter()
            .filter(|(_, errand)| now >= errand.look_at);
        let due: Vec<_> = due.map(|(&actor, errand)| (actor, errand.target)).collect();
        for (actor, target) in due {
            let able = self
                .world_state
                .actor(actor)
                .is_some_and(|actor| f32::from_bits(actor.health_bits) > 0.0);
            let places = self.thing_position(actor).zip(self.thing_position(target));
            let Some((from, to)) = places.filter(|_| able) else {
                self.errands.remove(&actor);
                continue;
            };
            if self.thing_in_reach(actor, from, target, to) {
                self.errands.remove(&actor);
                self.actor_move_animations
                    .retain(|_, walk| walk.actor_guid != actor);
                let is_item = |guid| {
                    let thing = self.sessions.iter().find_map(|session| {
                        let host = session.session.script_runtime.host();
                        host.thing_template_metadata(guid)
                    });
                    thing.is_some_and(|thing| matches!(thing.thing_type, Some(1 | 5 | 6)))
                };
                let effects = if is_item(target) {
                    self.pickup_world_item(target, actor)
                } else {
                    let (invocations, effects) = self.click(target as u32, actor);
                    report.invocations += invocations;
                    effects
                };
                report.new_world_commands += effects.new_world_commands;
                report.render_updates.extend(effects.render_updates);
                report.sequence_events.extend(effects.sequence_events);
                continue;
            }
            if let Some(errand) = self.errands.get_mut(&actor) {
                errand.look_at = now + std::time::Duration::from_millis(USE_REACH_CHECK_MS);
            }
            let mut walks = self.actor_move_animations.values();
            if walks.any(|walk| walk.actor_guid == actor) {
                continue;
            }
            let far = (to[0] - from[0]).hypot(to[1] - from[1]) > RUN_BEYOND;
            let speed = self.actor_ai_profiles.get(&actor).map_or(0.0, |profile| {
                if far {
                    profile.run_speed
                } else {
                    profile.walk_speed
                }
            });
            let to = collision
                .and_then(|collision| self.thing_approach_point(actor, from, target, to, collision))
                .unwrap_or(to);
            let turned = self.start_actor_send_to_pos_render_update(0, actor, to, speed);
            report.render_updates.extend(turned);
        }
    }
}
