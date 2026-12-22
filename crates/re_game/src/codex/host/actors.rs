//! Actor state host methods.

use super::*;

impl RuntimeCodexHost {
    pub(crate) fn seed_thing_motion_tag(
        &mut self,
        thing_guid: i32,
        tag_id: i32,
        bone_index: i32,
        offset_bits: [u32; 3],
    ) {
        if thing_guid == 0 || !(1..44).contains(&tag_id) || bone_index < 0 {
            return;
        }
        self.thing_motion_tags_by_guid
            .insert((thing_guid, tag_id), (bone_index, offset_bits));
    }

    pub(crate) fn seed_ai_main_flags(&mut self, flags: i32) {
        self.ai_main_flags = flags;
    }

    pub(crate) fn actor_stat_bits(&self, actor_guid: i32, stat: i32) -> u32 {
        self.actor_stats_by_guid
            .get(&(actor_guid, stat))
            .or_else(|| self.actor_base_stats_by_guid.get(&(actor_guid, stat)))
            .copied()
            .unwrap_or_else(|| 0.0f32.to_bits())
    }

    pub(crate) fn actor_stat_bits_if_known(&self, actor_guid: i32, stat: i32) -> Option<u32> {
        self.actor_stats_by_guid
            .get(&(actor_guid, stat))
            .or_else(|| self.actor_base_stats_by_guid.get(&(actor_guid, stat)))
            .copied()
    }

    pub(crate) fn apply_actor_resource_stat_delta(
        &mut self,
        actor_guid: i32,
        stat: i32,
        delta: f32,
    ) -> Option<(u32, u32)> {
        if !matches!(stat, 6 | 0x11) {
            return None;
        }
        self.apply_actor_base_stat_delta(actor_guid, stat, delta)
    }

    pub(crate) fn apply_actor_base_stat_delta(
        &mut self,
        actor_guid: i32,
        stat: i32,
        delta: f32,
    ) -> Option<(u32, u32)> {
        if actor_guid == 0 || !delta.is_finite() || !(0..=18).contains(&stat) {
            return None;
        }
        let old_bits = self.actor_stat_bits_if_known(actor_guid, stat)?;
        let old_base = f32::from_bits(self.actor_base_stat_bits(actor_guid, stat));
        if !old_base.is_finite() {
            return None;
        }
        let mut new_base = (old_base + delta).clamp(0.0, 10_000.0);
        if matches!(stat, 6 | 0x11) {
            let max_stat = if stat == 6 { 16 } else { 18 };
            let max_value = f32::from_bits(self.actor_stat_bits(actor_guid, max_stat));
            if !max_value.is_finite() {
                return None;
            }
            new_base = new_base.min(max_value.max(0.0));
        }
        self.actor_base_stats_by_guid
            .insert((actor_guid, stat), new_base.to_bits());
        let current = self.recompute_actor_effective_stat(actor_guid, stat)?;
        Some((old_bits, current))
    }

    #[cfg(test)]
    pub(crate) fn recompute_actor_resource_stat_current(
        &mut self,
        actor_guid: i32,
        stat: i32,
    ) -> Option<u32> {
        if actor_guid == 0 || !matches!(stat, 6 | 0x11) {
            return None;
        }
        self.recompute_actor_effective_stat(actor_guid, stat)
    }

    pub fn actor_base_stat_bits(&self, actor_guid: i32, stat: i32) -> u32 {
        self.actor_base_stats_by_guid
            .get(&(actor_guid, stat))
            .copied()
            .unwrap_or_else(|| 0.0f32.to_bits())
    }

    pub fn seed_actor_base_stat_bits(&mut self, actor_guid: i32, stat: i32, value_bits: u32) {
        if actor_guid == 0 {
            return;
        }
        self.actor_base_stats_by_guid
            .insert((actor_guid, stat), value_bits);
        self.actor_stats_by_guid
            .entry((actor_guid, stat))
            .or_insert(value_bits);
    }

    pub(crate) fn seed_actor_stat_bits(&mut self, actor_guid: i32, stat: i32, value_bits: u32) {
        if actor_guid == 0 {
            return;
        }
        self.actor_stats_by_guid
            .insert((actor_guid, stat), value_bits);
    }

    pub fn actor_archetype(&self, actor_guid: i32) -> Option<u8> {
        self.actor_archetypes_by_guid.get(&actor_guid).copied()
    }

    /// Starts an actor as its template says.
    pub(crate) fn seed_actor_start(&mut self, actor_guid: i32, start: &re_scene::ActorStart) {
        self.seed_actor_health_profile_bits(actor_guid, start.health_bits, start.max_health_bits);
        self.seed_actor_base_soak_bits(actor_guid, start.soak_bits);
        for (stat, &bits) in (0..).zip(&start.stat_bits) {
            self.seed_actor_base_stat_bits(actor_guid, stat, bits);
        }
        self.seed_actor_archetype(actor_guid, start.archetype);
        self.seed_actor_flags(actor_guid, start.flags, false);
    }

    /// The actors the commands make, and what their templates start them with.
    pub(crate) fn actors_made_by(
        &self,
        commands: &[RuntimeWorldCommand],
    ) -> Vec<(i32, re_scene::ActorStart)> {
        commands
            .iter()
            .filter_map(|command| match *command {
                RuntimeWorldCommand::ThingSpawn {
                    spawned_guid,
                    template_name,
                    ..
                } => {
                    let template = self.thing_template_defaults_for_handle(template_name)?;
                    Some((spawned_guid, template.actor_start?))
                }
                _ => None,
            })
            .collect()
    }

    pub(crate) fn seed_actor_archetype(&mut self, actor_guid: i32, archetype: u8) {
        if actor_guid == 0 || archetype > 3 {
            return;
        }
        self.actor_archetypes_by_guid.insert(actor_guid, archetype);
    }

    pub(crate) fn seed_actor_flags(&mut self, actor_guid: i32, flags: i32, flags2: bool) {
        if actor_guid == 0 {
            return;
        }
        self.actor_flags_map_mut(flags2).insert(actor_guid, flags);
    }

    pub(crate) fn seed_actor_target(&mut self, actor_guid: i32, target_guid: i32) {
        if actor_guid == 0 || target_guid == 0 {
            self.actor_targets_by_guid.remove(&actor_guid);
        } else {
            self.actor_targets_by_guid.insert(actor_guid, target_guid);
        }
    }

    pub fn actor_target_guid(&self, actor_guid: i32) -> Option<i32> {
        self.actor_targets_by_guid.get(&actor_guid).copied()
    }

    pub fn seed_actor_ai_mode(&mut self, actor_guid: i32, mode: Option<i32>) {
        if actor_guid == 0 {
            return;
        }
        if let Some(mode) = mode {
            self.actor_ai_modes_by_guid.insert(actor_guid, mode);
        } else {
            self.actor_ai_modes_by_guid.remove(&actor_guid);
            self.actor_ai_mode_locked_by_guid.remove(&actor_guid);
        }
    }

    pub(crate) fn seed_actor_ai_possessed(&mut self, actor_guid: i32, possessed: bool) {
        if actor_guid == 0 {
            return;
        }
        if possessed {
            self.actor_ai_possessed_guids.insert(actor_guid);
        } else {
            self.actor_ai_possessed_guids.remove(&actor_guid);
        }
    }

    pub(crate) fn seed_actor_still(&mut self, actor_guid: i32, still: bool) {
        if actor_guid == 0 || !still {
            self.actor_still_by_guid.remove(&actor_guid);
        } else {
            self.actor_still_by_guid.insert(actor_guid, true);
        }
    }

    pub(crate) fn seed_actor_mind_flags(&mut self, actor_guid: i32, flags: i32) {
        if actor_guid == 0 {
            return;
        }
        self.actor_mind_flags_by_guid.insert(actor_guid, flags);
    }

    pub(crate) fn seed_actor_pet_slots(&mut self, master_guid: i32, slots: [i32; 4]) {
        if master_guid == 0 {
            return;
        }
        self.actor_pet_slots_by_master.insert(master_guid, slots);
    }

    pub(crate) fn seed_actor_shape_shift(&mut self, actor_guid: i32, template_name: Option<u32>) {
        if actor_guid == 0 {
            return;
        }
        self.actor_shape_shift_original_templates_by_guid
            .entry(actor_guid)
            .or_insert_with(|| {
                self.thing_template_names_by_guid
                    .get(&actor_guid)
                    .copied()
                    .flatten()
            });
        self.actor_shape_shift_templates_by_guid
            .insert(actor_guid, template_name);
        if template_name.is_some() {
            self.seed_thing_template_name(actor_guid, template_name);
        }
    }

    pub(crate) fn seed_actor_shape_shift_ended(&mut self, actor_guid: i32) {
        if actor_guid == 0 {
            return;
        }
        self.actor_shape_shift_templates_by_guid.remove(&actor_guid);
        let restored_template_name = self
            .actor_shape_shift_original_templates_by_guid
            .remove(&actor_guid)
            .flatten();
        if let Some(restored_template_name) = restored_template_name {
            self.seed_thing_template_name(actor_guid, Some(restored_template_name));
        } else {
            self.thing_template_names_by_guid.remove(&actor_guid);
        }
    }

    pub fn consume_actor_resource(
        &mut self,
        actor_guid: i32,
        resource_stat: i32,
        resource_cost_bits: u32,
    ) -> Option<(u32, u32)> {
        let old_bits = self.actor_stat_bits_if_known(actor_guid, resource_stat)?;
        let old = f32::from_bits(old_bits);
        let cost = f32::from_bits(resource_cost_bits);
        if !old.is_finite() || !cost.is_finite() || cost < 0.0 || old < cost {
            return None;
        }
        if matches!(resource_stat, 6 | 0x11) {
            return self.apply_actor_resource_stat_delta(actor_guid, resource_stat, -cost);
        }
        let new_bits = (old - cost).to_bits();
        self.actor_stats_by_guid
            .insert((actor_guid, resource_stat), new_bits);
        Some((old_bits, new_bits))
    }

    pub(crate) fn thing_play_motion_set_mode(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 4 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let Some(motion_set_mode) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(motion) = bool_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(speed_bits) = float_bits_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::ThingPlayMotionSetMode {
                thing_guid,
                motion_set_mode,
                motion,
                speed_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(0))
    }

    pub(crate) fn thing_stop_motion(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        if thing_guid != 0
            && let Some(current_frame) = self.thing_current_frames_by_guid.get(&thing_guid).copied()
        {
            self.thing_goal_frames_by_guid
                .insert(thing_guid, current_frame);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ThingStopMotion { thing_guid });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn thing_set_animations_frozen(
        &mut self,
        args: &[CodexHostValue],
        new_state: bool,
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let thing_guid = receiver_guid(args).unwrap_or(0);
        let old_state = self
            .thing_animations_frozen_by_guid
            .get(&thing_guid)
            .copied()
            .unwrap_or(false);
        if thing_guid != 0 {
            self.thing_animations_frozen_by_guid
                .insert(thing_guid, new_state);
            self.world_commands
                .push(RuntimeWorldCommand::ThingSetAnimationsFrozen {
                    thing_guid,
                    old_state,
                    new_state,
                });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(thing_guid != 0))
    }

    pub(crate) fn actor_get_flags(
        &self,
        args: &[CodexHostValue],
        flags2: bool,
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(flags_value(
            self.actor_flags_map(flags2),
            actor_guid,
        )))
    }

    pub(crate) fn actor_set_flags(
        &mut self,
        args: &[CodexHostValue],
        flags2: bool,
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(changed_flags) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let (old_flags, new_flags) =
            set_flags_value(self.actor_flags_map_mut(flags2), actor_guid, changed_flags);
        self.world_commands
            .push(RuntimeWorldCommand::ActorSetFlags {
                actor_guid,
                old_flags,
                new_flags,
                changed_flags,
                flags2,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_flags))
    }

    pub(crate) fn actor_clear_flags(
        &mut self,
        args: &[CodexHostValue],
        flags2: bool,
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(changed_flags) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let (old_flags, new_flags) =
            clear_flags_value(self.actor_flags_map_mut(flags2), actor_guid, changed_flags);
        self.world_commands
            .push(RuntimeWorldCommand::ActorClearFlags {
                actor_guid,
                old_flags,
                new_flags,
                changed_flags,
                flags2,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_flags))
    }

    pub(crate) fn actor_get_stat(&self, args: &[CodexHostValue], base: bool) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(stat) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let bits = if base {
            self.actor_base_stat_bits(actor_guid, stat)
        } else {
            self.actor_stat_bits(actor_guid, stat)
        };
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(bits))
    }

    pub(crate) fn actor_set_stat(
        &mut self,
        args: &[CodexHostValue],
        base: bool,
    ) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(stat) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(asked_bits) = float_bits_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let new_bits = self.allowed_stat_bits(actor_guid, stat, asked_bits, base);
        let old_bits = if base {
            self.actor_base_stat_bits(actor_guid, stat)
        } else {
            self.actor_stat_bits(actor_guid, stat)
        };
        if actor_guid != 0 {
            if base {
                self.actor_base_stats_by_guid
                    .insert((actor_guid, stat), new_bits);
                self.world_commands
                    .push(RuntimeWorldCommand::ActorSetBaseStat {
                        actor_guid,
                        stat,
                        old_stat_bits: old_bits,
                        new_stat_bits: new_bits,
                    });
            } else {
                self.actor_stats_by_guid
                    .insert((actor_guid, stat), new_bits);
                self.world_commands.push(RuntimeWorldCommand::ActorSetStat {
                    actor_guid,
                    stat,
                    old_stat_bits: old_bits,
                    new_stat_bits: new_bits,
                });
            }
        }
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(old_bits))
    }

    /// The value a stat takes when it is set to one: blood and mana go no higher than there is
    /// room for, and only those with a beast have frenzy.
    fn allowed_stat_bits(&self, actor_guid: i32, stat: i32, bits: u32, base: bool) -> u32 {
        let mut value = f32::from_bits(bits);
        if !value.is_finite() {
            return bits;
        }
        value = value.clamp(0.0, 10_000.0);
        let max_stat = match stat {
            6 => Some(16),
            0x11 => Some(18),
            _ => None,
        };
        if let Some(max) =
            max_stat.and_then(|max_stat| self.actor_stat_bits_if_known(actor_guid, max_stat))
        {
            value = value.min(f32::from_bits(max).max(0.0));
        }
        if stat == 8 && !base && matches!(self.actor_archetype(actor_guid), Some(2 | 3)) {
            value = 0.0;
        }
        value.to_bits()
    }

    pub(crate) fn actor_heal(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(heal_amount_bits) = float_bits_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if actor_guid == 0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        let old_health_bits = self.actor_health_bits(actor_guid);
        let old_health = f32::from_bits(old_health_bits);
        let max_health = actor_max_health_from_bits(self.actor_max_health_bits(actor_guid));
        let heal_amount = f32::from_bits(heal_amount_bits).max(0.0);
        let new_health = if old_health.is_finite() {
            (old_health + heal_amount).min(max_health)
        } else {
            max_health.min(heal_amount)
        };
        let new_health_bits = new_health.to_bits();
        self.actor_health_by_guid
            .insert(actor_guid, new_health_bits);
        self.world_commands
            .push(RuntimeWorldCommand::ActorSetHealth {
                actor_guid,
                old_health_bits,
                new_health_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(actor_guid != 0))
    }

    pub(crate) fn actor_revive(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(health_pct_bits) = float_bits_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(blood_pct_bits) = float_bits_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        if actor_guid == 0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        let (old_flags, new_flags) =
            clear_flags_value(&mut self.actor_flags_by_guid, actor_guid, THING_AF_DEAD);
        if old_flags != new_flags {
            self.world_commands
                .push(RuntimeWorldCommand::ActorClearFlags {
                    actor_guid,
                    old_flags,
                    new_flags,
                    changed_flags: THING_AF_DEAD,
                    flags2: false,
                });
        }

        // What was on the actor ends, and it starts again with what its kind always has. A
        // ghoul comes back with its frenzy falling as a vampire's does.
        self.end_passing_effects(actor_guid);
        if self.actor_archetype(actor_guid) == Some(1) {
            self.add_actor_effect_by_level(actor_guid, "ef_decreasefrenzy", 0, 0);
        } else {
            self.give_standing_effects(actor_guid);
        }

        // The shares are of one: scripts that ask for 100 get all there is.
        let health_share = f32::from_bits(health_pct_bits);
        let blood_share = f32::from_bits(blood_pct_bits);
        self.set_both_stats(actor_guid, 8, 0.0);
        let old_health_bits = self.actor_health_bits(actor_guid);
        let max_health = actor_max_health_from_bits(self.actor_max_health_bits(actor_guid));
        let new_health_bits = (max_health * health_share).clamp(0.0, max_health).to_bits();
        self.actor_health_by_guid
            .insert(actor_guid, new_health_bits);
        self.world_commands
            .push(RuntimeWorldCommand::ActorSetHealth {
                actor_guid,
                old_health_bits,
                new_health_bits,
            });
        for (stat, max_stat) in [(6, 16), (0x11, 18)] {
            let max = f32::from_bits(self.actor_stat_bits(actor_guid, max_stat)).max(0.0);
            self.set_both_stats(actor_guid, stat, (max * blood_share).clamp(0.0, max));
        }
        const LEAST_HUMANITY: f32 = 20.0;
        if f32::from_bits(self.actor_stat_bits(actor_guid, 7)) < LEAST_HUMANITY {
            self.set_both_stats(actor_guid, 7, LEAST_HUMANITY);
        }

        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    /// Sets a stat of an actor, if it has one, both its own and with what effects make of it.
    fn set_both_stats(&mut self, actor_guid: i32, stat: i32, value: f32) {
        let Some(old_stat_bits) = self.actor_stat_bits_if_known(actor_guid, stat) else {
            return;
        };
        let old_base_bits = self.actor_base_stat_bits(actor_guid, stat);
        let bits = value.to_bits();
        self.actor_base_stats_by_guid
            .insert((actor_guid, stat), bits);
        self.actor_stats_by_guid.insert((actor_guid, stat), bits);
        self.world_commands
            .push(RuntimeWorldCommand::ActorSetBaseStat {
                actor_guid,
                stat,
                old_stat_bits: old_base_bits,
                new_stat_bits: bits,
            });
        self.world_commands.push(RuntimeWorldCommand::ActorSetStat {
            actor_guid,
            stat,
            old_stat_bits,
            new_stat_bits: bits,
        });
    }

    pub(crate) fn actor_get_target(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.actor_targets_by_guid
                .get(&actor_guid)
                .copied()
                .unwrap_or(0),
        ))
    }

    pub(crate) fn actor_set_target(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(target_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        // Only an actor (or player) can be pointed at another actor (or player); the call then
        // also puts the actor's AI into its enemy mode, so it goes after the new target.
        if !self.is_actor_or_player_guid(actor_guid) || !self.is_actor_or_player_guid(target_guid) {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        self.actor_targets_by_guid.insert(actor_guid, target_guid);
        self.world_commands
            .push(RuntimeWorldCommand::ActorSetTarget {
                actor_guid,
                target_guid,
            });
        let old_mode = self.actor_ai_modes_by_guid.get(&actor_guid).copied();
        self.actor_ai_modes_by_guid
            .insert(actor_guid, AI_MODE_ENEMY);
        self.world_commands
            .push(RuntimeWorldCommand::ActorSetAiMode {
                actor_guid,
                old_mode,
                new_mode: AI_MODE_ENEMY,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn actor_ai_get_mode(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.actor_ai_modes_by_guid
                .get(&actor_guid)
                .copied()
                .unwrap_or(-1),
        ))
    }

    pub(crate) fn actor_ai_is_mode_locked(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            self.actor_ai_mode_locked_by_guid
                .get(&actor_guid)
                .copied()
                .unwrap_or(false),
        ))
    }

    pub(crate) fn actor_ai_is_frenzied(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            self.actor_ai_modes_by_guid.get(&actor_guid).copied() == Some(9),
        ))
    }

    pub(crate) fn actor_ai_is_possessed(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            self.actor_ai_possessed_guids.contains(&actor_guid),
        ))
    }

    pub(crate) fn actor_ai_set_mode_locked(
        &mut self,
        args: &[CodexHostValue],
        new_state: bool,
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        if actor_guid == 0 || !self.actor_ai_modes_by_guid.contains_key(&actor_guid) {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        let old_state = self
            .actor_ai_mode_locked_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or(false);
        if new_state {
            self.actor_ai_mode_locked_by_guid.insert(actor_guid, true);
        } else {
            self.actor_ai_mode_locked_by_guid.remove(&actor_guid);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ActorSetAiModeLocked {
                actor_guid,
                old_state,
                new_state,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(old_state))
    }

    pub(crate) fn is_actor_or_player_guid(&self, guid: i32) -> bool {
        guid != 0
            && ((self.current_player_guid != 0 && guid == self.current_player_guid)
                || self
                    .thing_kinds_by_guid
                    .get(&guid)
                    .is_some_and(|kind| kind.matches_query(RuntimeThingKind::Actor)))
    }

    /// Sets the actor's kind (0 vampire, 1 ghoul, 2 human, 3 other), returning the old one, or -1
    /// when the receiver is no actor or the kind is out of range.
    pub(crate) fn actor_set_type(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(new_type) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if !self.is_actor_or_player_guid(actor_guid) || !(0..4).contains(&new_type) {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        }
        let old_type = i32::from(self.actor_archetype(actor_guid).unwrap_or(0));
        self.actor_archetypes_by_guid
            .insert(actor_guid, new_type as u8);
        self.world_commands.push(RuntimeWorldCommand::ActorSetType {
            actor_guid,
            old_type,
            new_type,
        });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old_type))
    }

    pub(crate) fn actor_get_type(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let actor_type = if self.is_actor_or_player_guid(actor_guid) {
            i32::from(self.actor_archetype(actor_guid).unwrap_or(0))
        } else {
            -1
        };
        CodexNativeOutcome::Returned(CodexHostValue::Int(actor_type))
    }

    pub(crate) fn actor_shape_shift(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(template_name) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(flags) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let shifted = self.shape_shift(actor_guid, template_name, flags, false);
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(shifted))
    }

    /// The actor takes the shape of `template_name`. A shape that fights with a weapon of its
    /// own makes it, unless the flags keep the actor's weapon, and the weapon becomes the
    /// actor's. Taken again from a save, the shape makes nothing that takes a guid.
    pub(crate) fn shape_shift(
        &mut self,
        actor_guid: i32,
        template_name: Option<u32>,
        flags: i32,
        restoring: bool,
    ) -> bool {
        /// The shape keeps the actor's weapon.
        const SHAPE_SHIFT_KEEP_WEAPON: i32 = 0x1;
        /// The shape changes nothing about the actor's weapons.
        const SHAPE_SHIFT_NO_WEAPON: i32 = 0x8;
        if actor_guid == 0 || template_name.is_none() {
            return false;
        }
        if self
            .actor_shape_shift_templates_by_guid
            .contains_key(&actor_guid)
        {
            return false;
        }
        let original_template_name = self
            .actor_shape_shift_original_templates_by_guid
            .get(&actor_guid)
            .copied()
            .flatten()
            .or_else(|| {
                self.thing_template_names_by_guid
                    .get(&actor_guid)
                    .copied()
                    .flatten()
            });
        self.actor_shape_shift_original_templates_by_guid
            .insert(actor_guid, original_template_name);
        self.actor_shape_shift_templates_by_guid
            .insert(actor_guid, template_name);
        self.thing_template_names_by_guid
            .insert(actor_guid, template_name);
        if flags & (SHAPE_SHIFT_KEEP_WEAPON | SHAPE_SHIFT_NO_WEAPON) == 0
            && let Some(weapon) = template_name
                .and_then(|handle| self.string_value(handle))
                .map(|name| name.to_string())
                .and_then(|name| self.template_unarmed_weapon(&name))
        {
            if restoring {
                self.actor_shape_weapon_by_guid.insert(actor_guid, 0);
            } else {
                let weapon_guid = self.take_thing_guid();
                self.actor_shape_weapon_by_guid
                    .insert(actor_guid, weapon_guid);
                self.weapon_became_current(actor_guid, &weapon);
            }
        }
        self.world_commands
            .push(RuntimeWorldCommand::ActorShapeShift {
                actor_guid,
                template_name,
                flags,
                original_template_name,
            });
        true
    }

    /// The shape the actor had taken when it was saved.
    pub fn restore_shape(&mut self, actor_guid: i32, template_name: &str, flags: i32) {
        let handle = self.intern_host_string(template_name.trim());
        self.shape_shift(actor_guid, Some(handle), flags, true);
    }

    pub(crate) fn actor_end_shape_shift(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        if actor_guid == 0
            || !self
                .actor_shape_shift_templates_by_guid
                .contains_key(&actor_guid)
        {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        let old_template_name = self.actor_shape_shift_templates_by_guid.remove(&actor_guid);
        let restored_template_name = self
            .actor_shape_shift_original_templates_by_guid
            .remove(&actor_guid)
            .flatten();
        if let Some(restored_template_name) = restored_template_name {
            self.thing_template_names_by_guid
                .insert(actor_guid, Some(restored_template_name));
        } else {
            self.thing_template_names_by_guid.remove(&actor_guid);
        }
        // The weapon the shape put aside becomes the actor's weapon again.
        if self
            .actor_shape_weapon_by_guid
            .remove(&actor_guid)
            .is_some()
            && let Some(weapon) = self.actor_current_weapon_template(actor_guid)
        {
            self.weapon_became_current(actor_guid, &weapon);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ActorEndShapeShift {
                actor_guid,
                old_template_name: old_template_name.flatten(),
                restored_template_name,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn actor_is_shape_shifted(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            self.actor_shape_shift_templates_by_guid
                .get(&actor_guid)
                .is_some_and(Option::is_some),
        ))
    }

    pub(crate) fn actor_send_to_pos(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(position_array) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(position_bits) = float_array3_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(speed_bits) = float_bits_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::ActorSendToPos {
                actor_guid,
                position_array,
                position_bits,
                speed_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            actor_guid != 0 && position_array.is_some(),
        ))
    }

    /// Sends an actor to use a thing.
    pub(crate) fn actor_use(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some(target_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let ordered = self.is_actor_or_player_guid(actor_guid)
            && self.thing_kinds_by_guid.contains_key(&target_guid);
        if ordered {
            self.world_commands.push(RuntimeWorldCommand::ActorUse {
                actor_guid,
                target_guid,
            });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(ordered))
    }

    /// Takes the action off an actor's model, as `StopAction` does for any thing. What the
    /// actor was told to do (walk somewhere, attack, cast) stands; `CancelActorAction` is the
    /// call that drops that.
    pub(crate) fn actor_stop_action(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        if self.is_actor_or_player_guid(actor_guid) {
            self.world_commands
                .push(RuntimeWorldCommand::ThingStopAction {
                    thing_guid: actor_guid,
                });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn actor_feed(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let [_, CodexHostValue::Int(target_guid)] = *args else {
            return CodexNativeOutcome::Fault;
        };
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let ordered = self.is_actor_or_player_guid(actor_guid)
            && self.is_actor_or_player_guid(target_guid)
            && actor_guid != target_guid;
        if ordered {
            self.world_commands.push(RuntimeWorldCommand::ActorFeed {
                actor_guid,
                target_guid,
            });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(ordered))
    }

    pub(crate) fn actor_stop_feeding(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        if self.is_actor_or_player_guid(actor_guid) {
            self.world_commands
                .push(RuntimeWorldCommand::ActorStopFeeding { actor_guid });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn actor_stop_action_bool(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        self.world_commands
            .push(RuntimeWorldCommand::ActorStopAction { actor_guid });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(actor_guid != 0))
    }

    /// Tells the scripts whether an actor is in a frenzy, whatever they knew of it.
    pub(crate) fn seed_actor_frenzied(&mut self, actor_guid: i32, frenzied: bool) {
        self.actor_frenzied_by_guid.insert(actor_guid, frenzied);
    }

    pub(crate) fn actor_set_frenzy(
        &mut self,
        args: &[CodexHostValue],
        new_state: bool,
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let old_state = self
            .actor_frenzied_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or(false);
        if actor_guid != 0 {
            if old_state != new_state {
                if new_state {
                    // Normal frenzy entry.
                    let _ = self.add_actor_effect_by_value(
                        actor_guid,
                        "ef_frenzy",
                        0.0f32.to_bits(),
                        0,
                    );
                    let _ = self.add_actor_effect_by_level(actor_guid, "ef_frz_strength", 0, 0);
                    let _ = self.add_actor_effect_by_level(actor_guid, "ef_frz_dexterity", 0, 0);
                    let _ = self
                        .remove_actor_effect_if_present_by_name(actor_guid, "ef_decreasefrenzy");
                    let _ =
                        self.add_actor_effect_by_level(actor_guid, "ef_decreasefrenzyfast", 1, 0);
                } else {
                    // Remove frenzy modifiers and restore the normal periodic frenzy decay
                    // effect.
                    let _ = self.remove_actor_effect_if_present_by_name(actor_guid, "ef_frenzy");
                    let _ =
                        self.remove_actor_effect_if_present_by_name(actor_guid, "ef_frz_strength");
                    let _ =
                        self.remove_actor_effect_if_present_by_name(actor_guid, "ef_frz_dexterity");
                    let _ = self.remove_actor_effect_if_present_by_name(
                        actor_guid,
                        "ef_decreasefrenzyfast",
                    );
                    let _ = self.add_actor_effect_by_level(actor_guid, "ef_decreasefrenzy", 0, 0);
                }
            }
            self.actor_frenzied_by_guid.insert(actor_guid, new_state);
            self.world_commands
                .push(RuntimeWorldCommand::ActorSetFrenzyState {
                    actor_guid,
                    old_state,
                    new_state,
                });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(actor_guid != 0))
    }

    pub(crate) fn actor_is_restrained(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            self.actor_restrained_by_guid
                .get(&actor_guid)
                .copied()
                .unwrap_or(false),
        ))
    }

    pub(crate) fn actor_set_restrained(
        &mut self,
        args: &[CodexHostValue],
        new_state: bool,
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let old_state = self
            .actor_restrained_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or(false);
        if actor_guid != 0 {
            self.actor_restrained_by_guid.insert(actor_guid, new_state);
            self.world_commands
                .push(RuntimeWorldCommand::ActorSetRestrained {
                    actor_guid,
                    old_state,
                    new_state,
                });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(actor_guid != 0))
    }

    pub(crate) fn actor_still(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let old_state = self
            .actor_still_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or(false);
        if actor_guid != 0 {
            self.actor_still_by_guid.insert(actor_guid, true);
            self.world_commands
                .push(RuntimeWorldCommand::ActorSetStill {
                    actor_guid,
                    old_state,
                    new_state: true,
                });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(actor_guid != 0))
    }

    pub(crate) fn actor_enable_shield(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(enable) = bool_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::ActorEnableShield { actor_guid, enable });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn actor_enable_armor(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(enable) = bool_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::ActorEnableArmor { actor_guid, enable });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn actor_ai_status_guid(
        &self,
        args: &[CodexHostValue],
        expected_mode: i32,
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        if actor_guid == 0 || !self.actor_ai_modes_by_guid.contains_key(&actor_guid) {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        }
        if self.actor_ai_modes_by_guid.get(&actor_guid).copied() != Some(expected_mode) {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(0));
        }
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.actor_targets_by_guid
                .get(&actor_guid)
                .copied()
                .unwrap_or(0),
        ))
    }

    pub(crate) fn actor_ai_pet_master_guid(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        if actor_guid == 0 || !self.actor_ai_modes_by_guid.contains_key(&actor_guid) {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        }
        let master_guid = self
            .actor_pet_slots_by_master
            .iter()
            .find_map(|(master_guid, slots)| slots.contains(&actor_guid).then_some(*master_guid))
            .unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(master_guid))
    }

    pub(crate) fn actor_ai_get_num_pets(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        if actor_guid == 0 || !self.actor_ai_modes_by_guid.contains_key(&actor_guid) {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        }
        let count = self
            .actor_pet_slots_by_master
            .get(&actor_guid)
            .map(|slots| slots.iter().filter(|pet_guid| **pet_guid != 0).count())
            .unwrap_or(0);
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            i32::try_from(count).unwrap_or(i32::MAX),
        ))
    }

    pub(crate) fn actor_ai_get_mind_flags(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let actor_guid = receiver_guid(args).unwrap_or(0);
        if actor_guid == 0
            || !self.actor_ai_modes_by_guid.contains_key(&actor_guid)
            || !self.actor_mind_flags_by_guid.contains_key(&actor_guid)
        {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        }
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.actor_mind_flags_by_guid
                .get(&actor_guid)
                .copied()
                .unwrap_or(0),
        ))
    }

    pub(crate) fn actor_flags_map(&self, flags2: bool) -> &BTreeMap<i32, i32> {
        if flags2 {
            &self.actor_flags2_by_guid
        } else {
            &self.actor_flags_by_guid
        }
    }

    pub(crate) fn actor_flags_map_mut(&mut self, flags2: bool) -> &mut BTreeMap<i32, i32> {
        if flags2 {
            &mut self.actor_flags2_by_guid
        } else {
            &mut self.actor_flags_by_guid
        }
    }

    pub(crate) fn set_ai_main_flags(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(flags) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let old = self.ai_main_flags;
        let new_flags = old | flags;
        self.ai_main_flags = new_flags;
        self.world_commands
            .push(RuntimeWorldCommand::AiSetMainFlags {
                old_flags: old,
                new_flags,
                changed_flags: flags,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old))
    }

    pub(crate) fn clear_ai_main_flags(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(flags) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let old = self.ai_main_flags;
        let new_flags = old & !flags;
        self.ai_main_flags = new_flags;
        self.world_commands
            .push(RuntimeWorldCommand::AiClearMainFlags {
                old_flags: old,
                new_flags,
                changed_flags: flags,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Int(old))
    }
}

/// The AI mode an actor is put in when a script points it at a target.
const AI_MODE_ENEMY: i32 = 3;
