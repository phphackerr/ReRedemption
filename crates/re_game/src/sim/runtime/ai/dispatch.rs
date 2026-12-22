//! AI update scheduling and mode dispatch.

use super::*;

impl GameRuntime {
    pub(crate) fn ai_main_flags(&self) -> i32 {
        let flags = self.world_state.ai_main_flags | self.companion_orders.flags();
        if self.console_switches.contains("ai_disabled") {
            flags | AIMAIN_FLAG_PAUSED
        } else {
            flags
        }
    }

    pub(crate) fn ai_dispatch_update_allowed(&self, actor_guid: i32) -> bool {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return false;
        };
        self.ai_main_flags() & AIMAIN_DISPATCH_BLOCK_MASK == 0
            && actor.flags & (THING_AF_AIPAUSED | THING_AF_DEAD) == 0
            && actor.flags2 & AI_ACTOR_DISPATCH_BLOCKED_FLAG2 == 0
    }

    pub(crate) fn ai_dispatch_update_allowed_in_world(
        &self,
        actor_guid: i32,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> bool {
        if !self.ai_dispatch_update_allowed(actor_guid) {
            return false;
        }
        let Some(collision) = collision.filter(|collision| collision.has_sector_topology()) else {
            return true;
        };
        let Some(position) = self.actor_position(actor_guid) else {
            return true;
        };
        // The AI mode dispatcher is blocked when the actor's sector has low flag
        // bit 0x02 set. Missing topology/lookup data is not a blocked sector, so
        // only reject when the authored flag is known.
        collision
            .sector_flags_at(position)
            .is_none_or(|flags| flags & 0x02 == 0)
    }

    /// Gives an actor back to the AI it had before an effect took hold of its mind. One that
    /// was afraid turns to look at what it feared.
    pub(crate) fn restore_actor_from_ai_effect(
        &mut self,
        actor_guid: i32,
        effect_mode: i32,
        now: Instant,
    ) -> Option<ScriptRenderUpdate> {
        let actor = self.world_state.actor(actor_guid)?;
        let current_mode = actor.ai_mode_raw?;
        let feared_guid = actor
            .target_guid
            .filter(|guid| effect_mode == AI_MODE_RAW_AFRAID && *guid != 0);
        let turn = feared_guid
            .and_then(|guid| self.actor_position(guid))
            .zip(self.actor_position(actor_guid))
            .and_then(|(feared, own)| {
                self.face_actor_towards_position(actor_guid, [feared[0], feared[1], own[2]])
            });
        let base_mode = if self.actor_pet_linked_flags.contains(&actor_guid) {
            AI_MODE_RAW_PET
        } else {
            self.actor_ai_profiles
                .get(&actor_guid)
                .map(|profile| profile.initial_mode_raw)
                .unwrap_or(AI_MODE_RAW_DONOTHING)
        };
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                actor_guid,
                target_guid: 0,
            });
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                actor_guid,
                old_mode: Some(current_mode),
                new_mode: base_mode,
            });
        self.seed_actor_target(actor_guid, 0);
        self.seed_actor_ai_mode(actor_guid, Some(base_mode));
        self.set_ai_update_deadline(actor_guid, now + Duration::from_millis(100));
        // Its walking set still names it, so that the next step of that mode has it stand.
        match effect_mode {
            AI_MODE_RAW_AFRAID => {
                self.actor_afraid_previous_mode.remove(&actor_guid);
                self.actor_afraid_destinations.remove(&actor_guid);
                self.actor_next_afraid_at.remove(&actor_guid);
                self.actor_next_afraid_alert_at.remove(&actor_guid);
                self.actor_next_afraid_foley_at.remove(&actor_guid);
            }
            AI_MODE_RAW_DAZED => {
                self.actor_dazed_destinations.remove(&actor_guid);
                self.actor_next_dazed_at.remove(&actor_guid);
            }
            _ => {}
        }
        self.actor_nav_paths.remove(&actor_guid);
        turn
    }

    pub(crate) fn mark_ai_update_due(&mut self, actor_guid: i32, now: Instant) {
        self.set_ai_update_deadline(actor_guid, now);
    }

    pub(crate) fn set_ai_update_deadline(&mut self, actor_guid: i32, deadline: Instant) {
        let Some(mode) = self
            .world_state
            .actor(actor_guid)
            .and_then(|actor| actor.ai_mode_raw)
        else {
            return;
        };
        match mode {
            AI_MODE_RAW_PARTY => {
                self.actor_next_party_follow_at.insert(actor_guid, deadline);
            }
            AI_MODE_RAW_PET => {
                self.actor_next_pet_at.insert(actor_guid, deadline);
            }
            AI_MODE_RAW_ENEMYSEARCH => {
                self.actor_next_search_at.insert(actor_guid, deadline);
            }
            AI_MODE_RAW_FRENZIED => {
                self.actor_next_frenzied_at.insert(actor_guid, deadline);
            }
            AI_MODE_RAW_MESMERIZED => {
                self.actor_next_mesmerized_at.insert(actor_guid, deadline);
            }
            AI_MODE_RAW_DAZED => {
                self.actor_next_dazed_at.insert(actor_guid, deadline);
            }
            AI_MODE_RAW_AFRAID => {
                self.actor_next_afraid_at.insert(actor_guid, deadline);
            }
            AI_MODE_RAW_POSSESSING => {
                self.actor_next_possessing_at.insert(actor_guid, deadline);
            }
            AI_MODE_RAW_MAJESTY => {
                self.actor_next_majesty_at.insert(actor_guid, deadline);
            }
            AI_MODE_RAW_PEDWANDER => {
                self.actor_next_pedwander_at.insert(actor_guid, deadline);
            }
            AI_MODE_RAW_PEDFLY => {
                self.actor_next_pedfly_at.insert(actor_guid, deadline);
            }
            AI_MODE_RAW_GUARD => {
                self.actor_next_guard_update_at.insert(actor_guid, deadline);
            }
            AI_MODE_RAW_ENEMY => {
                self.actor_next_enemy_move_at.insert(actor_guid, deadline);
            }
            _ => {}
        }
    }

    pub fn seed_actor_ai_mode(&mut self, actor_guid: i32, mode: Option<i32>) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_actor_ai_mode(actor_guid, mode);
        }
    }

    pub(crate) fn seed_ai_main_flags(&mut self, flags: i32) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_ai_main_flags(flags);
        }
    }

    /// Forgets every AI plan, timer, destination and locomotion entry for
    /// `actor_guid`, including mind effects it is the source or target of.
    pub fn clear_actor_ai_state(&mut self, actor_guid: i32) {
        self.cancel_actor_move_animation(actor_guid);
        self.actor_nav_paths.remove(&actor_guid);
        self.homeward.remove(&actor_guid);
        self.actor_next_search_at.remove(&actor_guid);
        self.actor_next_frenzied_at.remove(&actor_guid);
        self.actor_next_mesmerized_at.remove(&actor_guid);
        self.actor_mesmerized_destinations.remove(&actor_guid);
        self.mesmerized_locomotion.remove(&actor_guid);
        self.actor_dazed_destinations.remove(&actor_guid);
        self.actor_next_dazed_at.remove(&actor_guid);
        self.actor_next_majesty_at.remove(&actor_guid);
        self.actor_pet_destinations.remove(&actor_guid);
        self.actor_next_pet_at.remove(&actor_guid);
        self.actor_majesty_effects.retain(|_, state| {
            state.recipient_guid != actor_guid && state.source_guid != actor_guid
        });
        self.actor_possessing_effects.retain(|_, state| {
            state.possessor_guid != actor_guid && state.target_guid != actor_guid
        });
        self.actor_wanted_until.remove(&actor_guid);
        self.actor_enemy_move_destinations.remove(&actor_guid);
        self.actor_next_enemy_move_at.remove(&actor_guid);
        self.actor_guard_return_mode.remove(&actor_guid);
        self.actor_guard_until.remove(&actor_guid);
        self.actor_next_guard_update_at.remove(&actor_guid);
        self.actor_guard_move_destinations.remove(&actor_guid);
        self.actor_next_guard_move_at.remove(&actor_guid);
        self.actor_guard_move_running.remove(&actor_guid);
        self.actor_afraid_previous_mode.remove(&actor_guid);
        self.actor_afraid_destinations.remove(&actor_guid);
        self.actor_next_afraid_at.remove(&actor_guid);
        self.actor_next_afraid_alert_at.remove(&actor_guid);
        self.actor_next_afraid_foley_at.remove(&actor_guid);
        self.actor_next_possessing_at.remove(&actor_guid);
        self.actor_pedwander_destinations.remove(&actor_guid);
        self.actor_next_pedwander_at.remove(&actor_guid);
        self.actor_pedfly_destinations.remove(&actor_guid);
        self.actor_next_pedfly_at.remove(&actor_guid);
        self.actor_party_follow_destinations.remove(&actor_guid);
        self.actor_next_party_follow_at.remove(&actor_guid);
        self.actor_party_avoid_guid.remove(&actor_guid);
        self.actor_party_skip_follow_once.remove(&actor_guid);
        self.actor_next_ai_support_at.remove(&actor_guid);
        self.actor_next_item_blood_at.remove(&actor_guid);
        self.companion_next_thought_at.remove(&actor_guid);
        self.companions_out_of_ammo.remove(&actor_guid);
        self.shot_side_steps.remove(&actor_guid);
        self.actor_next_discipline_at
            .retain(|&(guid, _), _| guid != actor_guid);
        self.npc_chase_locomotion.remove(&actor_guid);
        self.party_chase_locomotion.remove(&actor_guid);
        self.party_follow_locomotion.remove(&actor_guid);
        self.pet_locomotion.remove(&actor_guid);
        self.afraid_locomotion.remove(&actor_guid);
        self.dazed_locomotion.remove(&actor_guid);
        self.pedwander_locomotion.remove(&actor_guid);
        self.pedfly_locomotion.remove(&actor_guid);
    }
}
