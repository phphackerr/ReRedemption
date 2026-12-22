//! How a stake in a vampire's heart looks and sounds, going in and coming out.

use super::*;

pub(crate) const MOTION_STAKED: i32 = 256;
pub(crate) const MOTION_UNSTAKED: i32 = 151;
pub(crate) const MOTION_UNSTAKE: i32 = 150;
/// How far in front of the staked one stands to pull the stake out.
const PULLING_DISTANCE: f32 = 60.0;

impl WindowShell {
    /// The staked drops what it was about and stays as the stake left it.
    pub(crate) fn show_staked(&mut self, actor_guid: i32) {
        self.stop_feeding_of(actor_guid, true);
        self.cancel_actor_discipline_cast(actor_guid, "staked");
        if self.combat.clear_pending_attack(actor_guid) {
            self.end_actor_weapon_throw(actor_guid);
        }
        self.play_stake_motion(actor_guid, MOTION_STAKED);
        self.actor_cries(actor_guid, "staked");
    }

    /// The staked comes to itself, and acts again once it has.
    pub(crate) fn show_unstaked(&mut self, actor_guid: i32) {
        let ends_at = self.play_stake_motion(actor_guid, MOTION_UNSTAKED);
        self.actor_cries(actor_guid, "unstaked");
        if let Some(ends_at) = ends_at {
            self.combat
                .action_recovery_until
                .insert(actor_guid, ends_at);
        }
        self.finish_attack_clip(actor_guid, ends_at);
    }

    fn play_stake_motion(&mut self, actor_guid: i32, motion_mode: i32) -> Option<Instant> {
        self.replace_shown_action(actor_guid);
        self.forget_player_walk(actor_guid);
        self.cancel_actor_idle(actor_guid, "stake");
        self.combat
            .pending_motion_restores
            .retain(|restore| restore.actor_guid != actor_guid);
        self.combat.flinch_ends_at.remove(&actor_guid);
        if !self.actor_has_motion(actor_guid, motion_mode) {
            return None;
        }
        let (_, duration) = self.play_actor_reaction_clip(actor_guid, motion_mode);
        duration.map(|duration| re_core::clock::now() + duration)
    }

    /// Steps in front of the staked and pulls the stake out.
    pub(crate) fn pull_stake(&mut self, puller_guid: i32, staked_guid: i32) {
        let Some((puller_place, place)) = self.script_runtime.as_ref().and_then(|runtime| {
            Some((
                self.player_position_for_interaction()
                    .filter(|_| runtime.current_player_guid() == puller_guid)
                    .or_else(|| runtime.actor_position(puller_guid))?,
                runtime.actor_position(staked_guid)?,
            ))
        }) else {
            return;
        };
        self.face_actor_towards_position(staked_guid, puller_place);
        let ahead = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.actor_planar_forward(staked_guid));
        if let Some(ahead) = ahead {
            let before = [
                place[0] + ahead.x * PULLING_DISTANCE,
                place[1] + ahead.y * PULLING_DISTANCE,
                place[2],
            ];
            self.hold_actor_at(puller_guid, before, -ahead);
        }
        let effects = self
            .script_runtime
            .as_mut()
            .map(|runtime| runtime.unstake_actor(staked_guid));
        if let Some(effects) = effects {
            self.apply_window_script_effects("combat_unstake", effects);
        }
        if self.actor_has_motion(puller_guid, MOTION_UNSTAKE) {
            let now = re_core::clock::now();
            self.play_actor_interruption(puller_guid, MOTION_UNSTAKE, "unstake", now);
        }
    }
}
