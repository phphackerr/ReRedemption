//! Damage, soak, health and death.

use super::*;

pub(crate) fn runtime_thing_expire_deadline_passed(
    thing: &crate::RuntimeThingState,
    game_time_ms: u32,
) -> bool {
    thing.expire_time_ms != 0
        && thing.flags & THING_FLAG_REMOVE == 0
        && (thing.expire_time_ms as u32) < game_time_ms
}

impl GameRuntime {
    /// Makes `mode` (0 or 1) the attack mode of the actor's active weapon when the weapon's
    /// template defines that mode. Returns whether the mode was set.
    pub fn select_actor_weapon_attack_mode(&mut self, actor_guid: i32, mode: u32) -> bool {
        let Some((weapon_guid, template_name)) = self.actor_active_weapon_item(actor_guid) else {
            return false;
        };
        let defined = self
            .weapon_combat_stats
            .get(&template_name.to_ascii_lowercase())
            .is_some_and(|stats| mode == 0 || mode == 1 && stats.has_second_attack);
        if !defined {
            return false;
        }
        self.weapon_active_attack_modes.insert(weapon_guid, mode);
        true
    }

    pub fn actor_active_weapon_damage_display(&self, actor_guid: i32) -> Option<(i32, i32)> {
        let (weapon_guid, template_name) = self.actor_worn_weapon_item(actor_guid)?;
        let stats = self
            .weapon_combat_stats
            .get(&template_name.to_ascii_lowercase())?;
        let attack_mode = self
            .weapon_active_attack_modes
            .get(&weapon_guid)
            .copied()
            .unwrap_or(stats.attack_mode)
            .min(1) as usize;
        let mode = stats.attack_modes.get(attack_mode)?;
        Some((mode.damage? as i32, mode.damage_type?))
    }

    pub fn actor_current_soak_bits(&self, actor_guid: i32) -> [u32; 10] {
        self.sessions
            .first()
            .map(|session| {
                session
                    .session
                    .script_runtime
                    .host()
                    .actor_soak_bits(actor_guid)
            })
            .or_else(|| {
                self.world_state
                    .actor(actor_guid)
                    .map(|actor| actor.base_soak_bits)
            })
            .unwrap_or([0; 10])
    }

    pub fn melee_damage_with_criticals(
        &self,
        target_guid: i32,
        weapon_attack_flags: u32,
        hit_margin: i32,
        damage: f32,
    ) -> f32 {
        let target_flags = self
            .world_state
            .actor(target_guid)
            .map_or(0, |actor| actor.flags);
        melee_critical_damage(damage, weapon_attack_flags, target_flags, hit_margin)
    }

    pub fn melee_weapon_damage(
        &mut self,
        attacker_guid: i32,
        weapon_damage_rating: f32,
        weapon_attack_flags: u32,
    ) -> f32 {
        let strength = if weapon_attack_flags & 0x10000 == 0 {
            self.actor_current_stat_value(attacker_guid, 0)
        } else {
            0.0
        };
        let xdamage = self
            .actor_additive_effect_type_value(attacker_guid, EFFECT_TYPE_XDAMAGE, 0)
            .filter(|value| value.is_finite())
            .unwrap_or(0.0);
        let potence = self
            .actor_additive_effect_type_value(attacker_guid, EFFECT_TYPE_POTENCE, 0)
            .filter(|value| value.is_finite())
            .unwrap_or(0.0);
        let rating = weapon_damage_rating + strength;
        let dice_count = if rating.is_finite() {
            (rating * 0.1).trunc().max(0.0) as usize
        } else {
            0
        };
        let mut dice_total = 0.0;
        for _ in 0..dice_count {
            dice_total += self.game_random.next_unit() * 9.0 + 1.0;
        }
        let remainder_roll = self.game_random.next_unit();
        weapon_damage_roll(
            rating,
            dice_count,
            dice_total,
            remainder_roll,
            xdamage,
            potence,
        )
    }

    pub(crate) fn invoke_actor_damage_filter(
        &mut self,
        target_guid: i32,
        damager_guid: i32,
        damage: f32,
        damage_type: i32,
    ) -> (f32, ScriptEffects) {
        let mut value = damage;
        let mut effects = ScriptEffects::default();
        let Some(target_handle) = u32::try_from(target_guid).ok() else {
            return (value, effects);
        };
        for session_index in 0..self.sessions.len() {
            let (next, invocations) = {
                let session = &mut self.sessions[session_index];
                session
                    .session
                    .damaged_filtered(target_handle, damager_guid, value, damage_type)
            };
            value = next;
            if !invocations.is_empty() {
                effects
                    .sequence_events
                    .push(ScriptSequenceEvent::ActorDamaged {
                        actor_guid: target_guid,
                        damager_guid,
                        damage_bits: value.to_bits(),
                        damage_type,
                        invocations: invocations.len(),
                    });
            }
            let callback_effects = self.collect_post_callback_effects(session_index);
            Self::merge_script_effects(&mut effects, callback_effects);
            if value <= 0.0 {
                break;
            }
        }
        (value, effects)
    }

    pub fn invoke_prop_damage_filter(
        &mut self,
        target_guid: i32,
        damager_guid: i32,
        damage: f32,
        damage_type: i32,
    ) -> (f32, usize, ScriptEffects) {
        let mut value = damage;
        let mut invocation_count = 0usize;
        let mut effects = ScriptEffects::default();
        let Some(target_handle) = u32::try_from(target_guid).ok() else {
            return (value, invocation_count, effects);
        };
        for session_index in 0..self.sessions.len() {
            let (next, invocations) = {
                let session = &mut self.sessions[session_index];
                session
                    .session
                    .damaged_filtered(target_handle, damager_guid, value, damage_type)
            };
            value = next;
            invocation_count += invocations.len();
            let callback_effects = self.collect_post_callback_effects(session_index);
            Self::merge_script_effects(&mut effects, callback_effects);
            if value <= 0.0 {
                break;
            }
        }
        (value, invocation_count, effects)
    }

    pub(crate) fn dispatch_actor_soaked(
        &mut self,
        actor_guid: i32,
        cause_guid: i32,
        damage: f32,
        damage_type: i32,
        soak: f32,
    ) -> (f32, ScriptEffects) {
        let mut value = soak;
        let mut effects = ScriptEffects::default();
        let Some(actor_handle) = u32::try_from(actor_guid).ok() else {
            return (value, effects);
        };
        for session_index in 0..self.sessions.len() {
            let (next, invocations) = {
                let session = &mut self.sessions[session_index];
                session.session.soaked_filtered(
                    actor_handle,
                    cause_guid,
                    damage,
                    damage_type,
                    value,
                )
            };
            value = next;
            if !invocations.is_empty() {
                effects
                    .sequence_events
                    .push(ScriptSequenceEvent::ActorSoaked {
                        actor_guid,
                        cause_guid,
                        damage_bits: damage.to_bits(),
                        damage_type,
                        soak_bits: value.to_bits(),
                        invocations: invocations.len(),
                    });
            }
            let callback_effects = self.collect_post_callback_effects(session_index);
            Self::merge_script_effects(&mut effects, callback_effects);
        }
        (value, effects)
    }

    pub fn melee_damage_after_soak(
        &mut self,
        target_guid: i32,
        cause_guid: i32,
        damage_type: i32,
        incoming_damage: f32,
    ) -> (f32, ScriptEffects) {
        if self.actor_damage_blocked_before_callbacks(target_guid, damage_type) {
            return (0.0, ScriptEffects::default());
        }
        let (incoming_damage, mut effects) =
            self.invoke_actor_damage_filter(target_guid, cause_guid, incoming_damage, damage_type);
        if incoming_damage <= 0.0 {
            return (0.0, effects);
        }
        let soak = self
            .actor_current_soak_bits(target_guid)
            .map(f32::from_bits);
        let stamina = self.actor_current_stat_value(target_guid, 2);
        let fortitude = self
            .actor_additive_effect_type_value(target_guid, EFFECT_TYPE_FORTITUDE, 0)
            .filter(|value| value.is_finite())
            .unwrap_or(0.0);
        let xsoak = self
            .actor_additive_effect_type_value(target_guid, EFFECT_TYPE_XSOAK, 0)
            .filter(|value| value.is_finite())
            .unwrap_or(0.0);
        let archetype = self.actor_archetype_value(target_guid);
        let has_soak = match usize::try_from(damage_type)
            .ok()
            .and_then(|index| soak.get(index))
        {
            Some(typed_soak) => {
                let (primary, secondary) = match damage_type {
                    0 => (*typed_soak + stamina + xsoak, fortitude),
                    1 => (
                        *typed_soak + if archetype == 2 { 0.0 } else { stamina } + xsoak,
                        fortitude,
                    ),
                    2 => (*typed_soak + xsoak, fortitude),
                    3..=7 => (*typed_soak * 0.5 + xsoak, fortitude * 0.5),
                    8..=9 => (*typed_soak + xsoak, 0.0),
                    _ => (0.0, 0.0),
                };
                primary != 0.0 || secondary != 0.0
            }
            None => false,
        };
        if !has_soak {
            return (incoming_damage.max(0.0), effects);
        }
        let primary_roll = self.game_random.next_unit();
        let fortitude_roll = self.game_random.next_unit();
        let soaked = actor_soak_roll(
            damage_type,
            soak,
            stamina,
            fortitude,
            xsoak,
            archetype,
            primary_roll,
            fortitude_roll,
        );
        let soaked = if soaked != 0.0 {
            let (soaked, soak_effects) = self.dispatch_actor_soaked(
                target_guid,
                cause_guid,
                incoming_damage,
                damage_type,
                soaked,
            );
            Self::merge_script_effects(&mut effects, soak_effects);
            soaked
        } else {
            soaked
        };
        ((incoming_damage - soaked).max(0.0), effects)
    }

    pub(crate) fn apply_actor_health_increase(&mut self, actor_guid: i32, amount: f32) -> bool {
        if actor_guid == 0 || !amount.is_finite() {
            return false;
        }
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return false;
        };
        let old_health = f32::from_bits(actor.health_bits);
        let max_health = f32::from_bits(actor.max_health_bits);
        if !old_health.is_finite() || !max_health.is_finite() || old_health < 1.0 {
            return false;
        }
        let new_health = (old_health + amount).min(max_health);
        if !new_health.is_finite() {
            return false;
        }
        let command = crate::RuntimeWorldCommand::ActorSetHealth {
            actor_guid,
            old_health_bits: old_health.to_bits(),
            new_health_bits: new_health.to_bits(),
        };
        self.world_state.apply_command(&command);
        self.actor_healings.push(ActorHealing {
            actor_guid,
            amount,
            old_health,
        });
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_actor_health_profile_bits(
                    actor_guid,
                    new_health.to_bits(),
                    max_health.to_bits(),
                );
        }
        true
    }

    pub(crate) fn apply_actor_base_soak_delta(
        &mut self,
        actor_guid: i32,
        soak_index: i32,
        delta: f32,
    ) -> bool {
        let mut applied = false;
        for session in &mut self.sessions {
            applied |= session
                .session
                .script_runtime
                .host_mut()
                .apply_actor_base_soak_delta(actor_guid, soak_index, delta)
                .is_some();
        }
        applied
    }

    pub fn sync_actor_action_recovery_deadlines(
        &mut self,
        recovery_deadlines: BTreeMap<i32, Instant>,
    ) {
        self.actor_action_recovery_deadlines = recovery_deadlines;
    }

    pub(crate) fn actor_damage_blocked_before_callbacks(
        &self,
        actor_guid: i32,
        damage_type: i32,
    ) -> bool {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return false;
        };
        let health = f32::from_bits(actor.health_bits);
        if !(health >= ACTOR_LEAST_LIVING_HEALTH)
            || damage_blocked_by_actor_flags(actor.flags, damage_type)
        {
            return true;
        }
        matches!(self.actor_archetype_value(actor_guid), 1 | 2) && matches!(damage_type, 5 | 6)
    }

    pub fn damage_actor(
        &mut self,
        target: CombatTarget,
        damage: f32,
        damage_type: i32,
        killer_guid: i32,
        weapon_script_class_name: Option<&str>,
    ) -> CombatReport {
        self.damage_actor_with_filter_source(
            target,
            damage,
            damage_type,
            killer_guid,
            killer_guid,
            weapon_script_class_name,
        )
    }

    pub fn damage_actor_with_filter_source(
        &mut self,
        target: CombatTarget,
        damage: f32,
        damage_type: i32,
        filter_source_guid: i32,
        killer_guid: i32,
        weapon_script_class_name: Option<&str>,
    ) -> CombatReport {
        let damage = damage.max(0.0);
        if self.actor_damage_blocked_before_callbacks(target.actor_guid, damage_type) {
            let old_health = self
                .world_state
                .actor(target.actor_guid)
                .map(|actor| f32::from_bits(actor.health_bits))
                .unwrap_or(target.health);
            return CombatReport {
                target,
                old_health,
                new_health: old_health,
                damage: 0.0,
                killed: false,
                new_world_commands: 0,
                render_updates: Vec::new(),
                sequence_events: Vec::new(),
            };
        }
        let (damage, effects) = self.invoke_actor_damage_filter(
            target.actor_guid,
            filter_source_guid,
            damage,
            damage_type,
        );
        self.damage_actor_after_filter(
            target,
            damage,
            damage_type,
            killer_guid,
            weapon_script_class_name,
            effects,
        )
    }

    pub fn damage_actor_after_filter(
        &mut self,
        target: CombatTarget,
        damage: f32,
        damage_type: i32,
        killer_guid: i32,
        weapon_script_class_name: Option<&str>,
        mut effects: ScriptEffects,
    ) -> CombatReport {
        let (old_health_bits, old_flags) = self
            .world_state
            .actor(target.actor_guid)
            .map(|actor| (actor.health_bits, actor.flags))
            .unwrap_or((target.health.to_bits(), target.flags));
        let old_health = f32::from_bits(old_health_bits);
        let damage = if old_flags & THING_AF_INVUL != 0 {
            0.
        } else {
            damage.max(0.)
        };
        let new_health = (old_health - damage).max(0.0);
        let actual_damage = (old_health - new_health).max(0.0);
        let mut new_world_commands = 0usize;
        if damage > 0.0 {
            let health_command = crate::RuntimeWorldCommand::ActorDamage {
                actor_guid: target.actor_guid,
                old_health_bits,
                new_health_bits: new_health.to_bits(),
                damage_bits: damage.to_bits(),
                damage_type,
                damager_guid: killer_guid,
            };
            self.world_state.apply_command(&health_command);
            self.seed_actor_health_bits(target.actor_guid, new_health.to_bits());
            new_world_commands += 1;
            self.note_actor_hurt(
                target.actor_guid,
                old_health_bits,
                new_health.to_bits(),
                damage,
                damage_type,
                killer_guid,
            );
        }

        if actual_damage > 0.0 {
            self.dispatch_actor_hit(
                killer_guid,
                target.actor_guid,
                actual_damage,
                &mut effects,
                0,
            );
            if let Some(class_name) = weapon_script_class_name {
                self.dispatch_weapon_hit(
                    class_name,
                    killer_guid,
                    target.actor_guid,
                    actual_damage,
                    &mut effects,
                    0,
                );
            }
            self.tell_of_attacker(target.actor_guid, killer_guid);
            if !health_crossed_death_threshold(old_health_bits, new_health.to_bits()) {
                self.react_to_damage(target.actor_guid, killer_guid, damage, &mut effects);
            }
        }

        let killed = health_crossed_death_threshold(old_health_bits, new_health.to_bits());
        if killed {
            new_world_commands +=
                self.lay_actor_dead(target.actor_guid, old_flags, killer_guid, &mut effects);
        }

        CombatReport {
            target,
            old_health,
            new_health,
            damage: actual_damage,
            killed,
            new_world_commands: new_world_commands + effects.new_world_commands,
            render_updates: effects.render_updates,
            sequence_events: effects.sequence_events,
        }
    }

    /// Marks an actor whose health is gone as dead and tells the scripts. Returns how many
    /// changes to the world that took.
    pub(crate) fn lay_actor_dead(
        &mut self,
        actor_guid: i32,
        old_flags: i32,
        killer_guid: i32,
        effects: &mut ScriptEffects,
    ) -> usize {
        let mut new_world_commands = 0usize;
        let new_flags = old_flags | THING_AF_DEAD;
        if new_flags != old_flags {
            let flags_command = crate::RuntimeWorldCommand::ActorSetFlags {
                actor_guid,
                old_flags,
                new_flags,
                changed_flags: THING_AF_DEAD,
                flags2: false,
            };
            self.world_state.apply_command(&flags_command);
            self.seed_actor_flags(actor_guid, new_flags, false);
            new_world_commands += 1;
        }
        if self.clear_actor_combat_target_if_active(actor_guid) {
            new_world_commands += 1;
        }
        self.cancel_actor_move_animation(actor_guid);
        self.lay_out_body(actor_guid, re_core::clock::now());
        self.dispatch_actor_killed(actor_guid, killer_guid, effects, 0);
        self.take_humanity_for_killing(actor_guid, killer_guid);
        self.end_effects_of_the_dead(actor_guid, effects, 0);
        // A script may have brought it back to life as it died.
        if self.body_fade_times.contains_key(&actor_guid) {
            self.leave_loot(actor_guid, effects, 0);
        }
        new_world_commands
    }

    /// A blow that ends an actor at once, whatever health it had.
    pub fn strike_dead(&mut self, actor_guid: i32, killer_guid: i32) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return effects;
        };
        let (old_health_bits, old_flags) = (actor.health_bits, actor.flags);
        if old_flags & (THING_AF_INVUL | THING_AF_DEAD) != 0 {
            return effects;
        }
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetHealth {
                actor_guid,
                old_health_bits,
                new_health_bits: 0.0f32.to_bits(),
            });
        self.seed_actor_health_bits(actor_guid, 0.0f32.to_bits());
        self.note_actor_hurt(
            actor_guid,
            old_health_bits,
            0.0f32.to_bits(),
            0.0,
            0,
            killer_guid,
        );
        self.tell_what_hurt(actor_guid, HurtBy::Blow { weapon_flags: 0 });
        effects.new_world_commands +=
            1 + self.lay_actor_dead(actor_guid, old_flags, killer_guid, &mut effects);
        effects
    }

    /// A human that has no blood left dies of it, whatever health it had. No one counts as
    /// its killer. Vampires live on, and so do actors that do not bleed.
    pub(crate) fn kill_actor_bled_dry(&mut self, actor_guid: i32) -> Option<CombatReport> {
        let blood = self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .actor_stat_bits_if_known(actor_guid, ACTOR_STAT_BLOOD)
        })?;
        let actor = self.world_state.actor(actor_guid)?;
        let (old_health_bits, old_flags) = (actor.health_bits, actor.flags);
        if !blood_loss_kills(
            self.actor_archetype_value(actor_guid),
            old_flags,
            f32::from_bits(old_health_bits),
            f32::from_bits(blood),
        ) {
            return None;
        }
        let target = self.actor_target_for_guid(actor_guid, [0.0; 3])?;
        let old_health = f32::from_bits(old_health_bits);
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetHealth {
                actor_guid,
                old_health_bits,
                new_health_bits: 0.0f32.to_bits(),
            });
        self.seed_actor_health_bits(actor_guid, 0.0f32.to_bits());
        self.note_actor_hurt(
            actor_guid,
            old_health_bits,
            0.0f32.to_bits(),
            old_health,
            0,
            0,
        );
        let mut effects = ScriptEffects::default();
        let new_world_commands = 1 + self.lay_actor_dead(actor_guid, old_flags, 0, &mut effects);
        Some(CombatReport {
            target,
            old_health,
            new_health: 0.0,
            damage: old_health,
            killed: true,
            new_world_commands: new_world_commands + effects.new_world_commands,
            render_updates: effects.render_updates,
            sequence_events: effects.sequence_events,
        })
    }

    /// Keeps a wound for its sounds. One already dead takes no more of them.
    pub(crate) fn note_actor_hurt(
        &mut self,
        actor_guid: i32,
        old_health_bits: u32,
        new_health_bits: u32,
        damage: f32,
        damage_type: i32,
        attacker_guid: i32,
    ) {
        let killed = health_crossed_death_threshold(old_health_bits, new_health_bits);
        let was_alive = f32::from_bits(old_health_bits) >= 1.0;
        if killed || (damage > 0.0 && was_alive) {
            let hurt = ActorHurt {
                actor_guid,
                damage,
                damage_type,
                killed,
                attacker_guid,
                by: HurtBy::Other,
            };
            self.actor_hurts.push(hurt);
            self.unsettled_hurts.push(hurt);
        }
    }

    /// Notes what dealt the last wound an actor took.
    pub fn tell_what_hurt(&mut self, actor_guid: i32, by: HurtBy) {
        let last = |hurts: &mut Vec<ActorHurt>| {
            if let Some(hurt) = hurts
                .iter_mut()
                .rev()
                .find(|hurt| hurt.actor_guid == actor_guid)
            {
                hurt.by = by;
            }
        };
        last(&mut self.actor_hurts);
        last(&mut self.unsettled_hurts);
    }

    pub fn take_actor_hurts(&mut self) -> Vec<ActorHurt> {
        std::mem::take(&mut self.actor_hurts)
    }

    /// Whether a wound makes the actor flinch: the harder the blow and the lower its stamina
    /// the likelier, though never certain either way. Staked and held actors do not move.
    pub fn roll_actor_flinch(&mut self, actor_guid: i32, damage: f32) -> bool {
        let chance = (damage * 8.0 - self.actor_current_stat_value(actor_guid, 2)).clamp(5.0, 95.0);
        let flinches = self.next_game_random_unit() * 100.0 <= chance;
        flinches
            && self.world_state.actor(actor_guid).is_none_or(|actor| {
                actor.flags & (THING_AF_STAKED | THING_AF_DEAD) == 0
                    && actor.flags2 & COMBAT_ACTOR_ACTION_LOCKED_FLAG2 == 0
            })
    }

    pub(crate) fn seed_actor_health_bits(&mut self, actor_guid: i32, health_bits: u32) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_actor_health_bits(actor_guid, health_bits);
        }
    }

    /// A player who kills an actor, by their own hand or by something of theirs such as a
    /// projectile, earns the actor's experience for every living member of the party.
    pub(crate) fn award_kill_experience(&mut self, actor_guid: i32, killer_guid: i32) {
        let Some(experience) = self
            .world_state
            .actor(actor_guid)
            .map(|actor| actor.experience)
            .filter(|&experience| experience != 0)
        else {
            return;
        };
        let killer_player = if self.world_state.player(killer_guid).is_some() {
            Some(killer_guid)
        } else {
            self.world_state
                .thing(killer_guid)
                .and_then(|thing| thing.owner_guid)
                .filter(|&owner_guid| self.world_state.player(owner_guid).is_some())
        };
        let Some(killer_player) = killer_player else {
            return;
        };
        let mut party = self.world_state.party_player_guids.clone();
        if party.is_empty() {
            party.push(killer_player);
        }
        let awards = party
            .into_iter()
            .filter(|&player_guid| {
                self.world_state
                    .actor(player_guid)
                    .is_some_and(|actor| actor.flags & THING_AF_DEAD == 0)
            })
            .map(
                |player_guid| crate::RuntimeWorldCommand::PlayerAwardExperience {
                    player_guid,
                    xp: experience,
                },
            )
            .collect::<Vec<_>>();
        self.world_state.apply_commands(&awards);
    }

    pub(crate) fn dispatch_actor_killed(
        &mut self,
        actor_guid: i32,
        killer_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8 {
            return;
        }
        let Some(actor_handle) = u32::try_from(actor_guid).ok() else {
            return;
        };
        // The party earns what the actor was worth before any script hears of the death.
        self.award_kill_experience(actor_guid, killer_guid);
        let mut total_invocations = 0usize;
        for session_index in 0..self.sessions.len() {
            let invocations = {
                let session = &mut self.sessions[session_index];
                session.session.killed(actor_handle, killer_guid).len()
            };
            if invocations == 0 {
                continue;
            }
            total_invocations += invocations;
            effects
                .sequence_events
                .push(ScriptSequenceEvent::ActorKilled {
                    actor_guid,
                    killer_guid,
                    invocations,
                });
            effects
                .sequence_events
                .extend(self.sequence_events_for_recent_world_commands(session_index, &[]));
            effects
                .sequence_events
                .extend(self.auto_complete_recent_conversations_for_session(session_index));
            self.collect_new_world_command_effects(session_index, effects, depth);
        }
        if total_invocations == 0 {
            effects
                .sequence_events
                .push(ScriptSequenceEvent::ActorKilled {
                    actor_guid,
                    killer_guid,
                    invocations: 0,
                });
        }
    }
}
