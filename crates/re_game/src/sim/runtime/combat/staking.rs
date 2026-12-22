//! Staking, throws and special actions.

use super::*;

impl GameRuntime {
    pub fn click_staked_target(
        &self,
        click_position: [f32; 3],
        radius: f32,
    ) -> Option<CombatTarget> {
        let radius = radius.max(0.0);
        let player_guid = self.current_player_guid();
        self.combat_targets(click_position)
            .into_iter()
            .filter(|target| target.actor_guid != player_guid)
            .filter(|target| target.distance <= radius)
            .filter(|target| {
                self.world_state
                    .actor(target.actor_guid)
                    .is_some_and(|actor| actor.flags & THING_AF_STAKED != 0)
            })
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
    }

    pub fn consume_melee_special_action_roll(
        &mut self,
        target_guid: i32,
        weapon_attack_flags: u32,
        probability: f32,
    ) -> Option<bool> {
        // Attack resolution consumes this roll before the ordinary hit/miss path
        // whenever attack flag 0x1000 targets an Actor/Player.
        if weapon_attack_flags & 0x1000 == 0 || self.world_state.actor(target_guid).is_none() {
            return None;
        }
        let probability = if probability.is_finite() {
            probability.clamp(0.0, 1.0)
        } else {
            0.5
        };
        Some(self.next_game_random_unit() < probability)
    }

    pub fn try_stake_actor(
        &mut self,
        target_guid: i32,
        weapon_attack_flags: u32,
        hit_margin: i32,
    ) -> (bool, ScriptEffects) {
        let effects = ScriptEffects::default();
        let Some(actor) = self.world_state.actor(target_guid) else {
            return (false, effects);
        };
        let old_flags = actor.flags;
        let archetype = self.actor_archetype_value(target_guid);
        let stake_protection = self
            .actor_additive_effect_type_value(target_guid, EFFECT_TYPE_STAKEPROT, 0)
            .filter(|value| value.is_finite())
            .unwrap_or(0.0);
        if weapon_attack_flags & 8 == 0
            || hit_margin <= 60
            || archetype != 0
            || old_flags & THING_AF_STAKED != 0
        {
            return (false, effects);
        }
        let roll = self.game_random.next_unit();
        if !stake_attempt_succeeds(
            weapon_attack_flags,
            hit_margin,
            archetype,
            old_flags & THING_AF_STAKED != 0,
            stake_protection,
            roll,
        ) {
            return (false, effects);
        }

        self.apply_stake_actor(target_guid)
    }

    pub fn apply_stake_actor(&mut self, target_guid: i32) -> (bool, ScriptEffects) {
        let mut effects = ScriptEffects::default();
        let Some(actor) = self.world_state.actor(target_guid) else {
            return (false, effects);
        };
        let old_flags = actor.flags;
        if old_flags & THING_AF_STAKED != 0 {
            return (false, effects);
        }

        let new_flags = old_flags | THING_AF_STAKED;
        let flag_command = crate::RuntimeWorldCommand::ActorSetFlags {
            actor_guid: target_guid,
            old_flags,
            new_flags,
            changed_flags: THING_AF_STAKED,
            flags2: false,
        };
        self.world_state.apply_command(&flag_command);
        self.seed_actor_flags(target_guid, new_flags, false);
        self.actor_staked_at
            .insert(target_guid, re_core::clock::now());
        self.actor_moments.push((target_guid, ActorMoment::Staked));
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorStopAction {
                actor_guid: target_guid,
            });
        self.actor_nav_paths.remove(&target_guid);
        self.actor_attack_approach_running.remove(&target_guid);
        effects.new_world_commands += 2;
        effects
            .render_updates
            .push(ScriptRenderUpdate::ActorActionStopped {
                actor_guid: target_guid,
            });

        if let Some(session_index) = self.sessions.iter().position(|session| {
            session
                .session
                .script_runtime
                .host()
                .effect_type_for_name("ef_staked")
                .is_some()
        }) {
            let added = self.sessions[session_index]
                .session
                .script_runtime
                .host_mut()
                .add_actor_effect_by_level(target_guid, "ef_staked", 0, 0)
                .is_some();
            if added {
                self.collect_new_world_command_effects(session_index, &mut effects, 0);
            }
        }
        (true, effects)
    }

    pub fn unstake_actor(&mut self, actor_guid: i32) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        let Some(actor) = self.world_state.actor(actor_guid) else {
            self.actor_staked_at.remove(&actor_guid);
            return effects;
        };
        if actor.flags & THING_AF_STAKED == 0 {
            self.actor_staked_at.remove(&actor_guid);
            return effects;
        }
        let old_flags = actor.flags;
        let new_flags = old_flags & !THING_AF_STAKED;
        let command = crate::RuntimeWorldCommand::ActorSetFlags {
            actor_guid,
            old_flags,
            new_flags,
            changed_flags: THING_AF_STAKED,
            flags2: false,
        };
        self.world_state.apply_command(&command);
        self.seed_actor_flags(actor_guid, new_flags, false);
        if let Some(actor) = self.world_state.actors.get_mut(&actor_guid) {
            actor.stopped_action = false;
        }
        self.actor_staked_at.remove(&actor_guid);
        self.actor_moments.push((actor_guid, ActorMoment::Unstaked));
        effects.new_world_commands += 1;

        if let Some(session_index) = self.sessions.iter().position(|session| {
            session
                .session
                .script_runtime
                .host()
                .effect_type_for_name("ef_staked")
                .is_some()
        }) {
            self.sessions[session_index]
                .session
                .script_runtime
                .host_mut()
                .remove_actor_effect_by_name(actor_guid, "ef_staked");
            self.collect_new_world_command_effects(session_index, &mut effects, 0);
        }
        effects
    }

    pub fn advance_stake_timeouts(&mut self, now: Instant) -> ScriptEffects {
        let expired = self
            .actor_staked_at
            .iter()
            .filter_map(|(&actor_guid, &started_at)| {
                (now.saturating_duration_since(started_at) > Duration::from_millis(20_000))
                    .then_some(actor_guid)
            })
            .collect::<Vec<_>>();
        let mut combined = ScriptEffects::default();
        for actor_guid in expired {
            let effects = self.unstake_actor(actor_guid);
            combined.new_world_commands += effects.new_world_commands;
            combined.render_updates.extend(effects.render_updates);
            combined.sequence_events.extend(effects.sequence_events);
        }
        combined
    }
}
