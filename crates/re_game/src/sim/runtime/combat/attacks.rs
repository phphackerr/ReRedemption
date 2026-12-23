//! Attack actions and hit resolution.

use super::*;

pub(crate) fn region_old_only_exit_hits(
    candidates: &[(bool, InteractionHit)],
    previous_inside: &BTreeSet<(usize, u32)>,
    previous_sector: u32,
    sector_index: u32,
) -> Vec<InteractionHit> {
    candidates
        .iter()
        .filter_map(|(_, hit)| {
            let key = (
                hit.interactable.session_index,
                hit.interactable.thing_handle,
            );
            let volume = hit.interactable.region_volume.as_ref()?;
            (previous_inside.contains(&key)
                && volume.sector_links.contains(&previous_sector)
                && !volume.sector_links.contains(&sector_index))
            .then(|| hit.clone())
        })
        .collect()
}

impl GameRuntime {
    pub fn party_combat_enabled(&self) -> bool {
        self.ai_main_flags() & (AIMAIN_FLAG_PAUSED | AIMAIN_FLAG_NOPARTYCOMBAT) == 0
    }

    pub fn combat_targets(&self, player_position: [f32; 3]) -> Vec<CombatTarget> {
        let mut targets = self
            .world_state
            .actors
            .values()
            .filter_map(|actor| self.combat_target_for_actor(actor, player_position))
            .collect::<Vec<_>>();
        targets.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        targets
    }

    pub fn click_attack_target(
        &self,
        click_position: [f32; 3],
        radius: f32,
    ) -> Option<CombatTarget> {
        let radius = radius.max(0.0);
        let player_guid = self.current_player_guid();
        self.combat_targets(click_position)
            .into_iter()
            .filter(|target| {
                target.actor_guid != player_guid
                    && !self.world_state.players.contains_key(&target.actor_guid)
            })
            .filter(|target| target.distance <= radius)
            .filter(|target| self.actor_is_attack_target(target.actor_guid))
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
    }

    pub(crate) fn combat_target_for_actor(
        &self,
        actor: &crate::RuntimeActorState,
        player_position: [f32; 3],
    ) -> Option<CombatTarget> {
        if actor.guid == 0 {
            return None;
        }
        let health = f32::from_bits(actor.health_bits);
        if !health.is_finite() || health <= 0.0 || actor.flags & THING_AF_DEAD != 0 {
            return None;
        }
        let thing_handle = u32::try_from(actor.guid).ok()?;
        let session_target = self
            .sessions
            .iter()
            .enumerate()
            .filter_map(|(session_index, session)| {
                let position = self
                    .render_positions
                    .get(&(session_index, thing_handle))
                    .copied()
                    .or_else(|| {
                        session
                            .frame_positions
                            .get(&thing_handle)
                            .and_then(|positions| positions.first().copied())
                    })?;
                Some((session_index, session, position))
            })
            .min_by(|(_, _, a), (_, _, b)| {
                interaction_distance(player_position, *a)
                    .total_cmp(&interaction_distance(player_position, *b))
            });
        let (thing_index, position) = if let Some((_session_index, session, position)) =
            session_target
        {
            (
                render_thing_index_for_session(session, thing_handle).or_else(|| {
                    (self.came_into_scene(actor.guid) || actor.guid == self.current_player_guid())
                        .then_some(MADE_THING_INDEX)
                })?,
                position,
            )
        } else {
            (0, self.thing_position(actor.guid)?)
        };
        let position = self
            .actor_render_bounds
            .get(&actor.guid)
            .map(|bounds| actor_pick_position_from_render_bounds(position, *bounds))
            .unwrap_or(position);
        let distance = interaction_distance(player_position, position);
        Some(CombatTarget {
            actor_guid: actor.guid,
            thing_handle,
            thing_index,
            position,
            distance,
            health,
            flags: actor.flags,
        })
    }

    pub(crate) fn actor_is_attack_target(&self, actor_guid: i32) -> bool {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return self
                .world_state
                .thing(actor_guid)
                .is_some_and(|thing| thing.is_breakable_container());
        };
        let health = f32::from_bits(actor.health_bits);
        if !health.is_finite() || health <= 0.0 {
            return false;
        }
        let thing_flags = self
            .world_state
            .thing(actor_guid)
            .map(|thing| thing.flags)
            .unwrap_or(0);
        !attack_target_blocked_by_flags(actor.flags, thing_flags)
    }

    pub(crate) fn actor_attack_profile(
        &self,
        actor_guid: i32,
        attack_mode: Option<u32>,
        fallback_damage: f32,
        fallback_range: f32,
        fallback_cooldown: Duration,
    ) -> ActorAttackProfile {
        let template_name = self.actor_active_weapon_template_name(actor_guid);
        let stats = template_name
            .as_ref()
            .and_then(|name| self.weapon_combat_stats.get(&name.to_ascii_lowercase()));
        // The mode picked on the weapon itself (Shift-click, a script's attack order)
        // wins over the template's default.
        let selected_attack_mode = attack_mode
            .filter(|&mode| {
                mode == 0 || mode == 1 && stats.is_none_or(|stats| stats.has_second_attack)
            })
            .or_else(|| {
                self.actor_active_weapon_item(actor_guid)
                    .and_then(|(weapon_guid, _)| {
                        self.weapon_active_attack_modes.get(&weapon_guid).copied()
                    })
                    .map(|mode| mode.min(1))
            })
            .or_else(|| stats.map(|stats| stats.attack_mode.min(1)))
            .unwrap_or(0);
        let mode_stats = stats.and_then(|stats| {
            stats
                .attack_modes
                .get(usize::try_from(selected_attack_mode).unwrap_or(0))
                .cloned()
        });
        let damage = stats
            .and_then(|stats| {
                mode_stats
                    .as_ref()
                    .and_then(|mode| mode.damage)
                    .or(stats.selected_damage)
                    .or(stats.average_damage)
            })
            .filter(|damage| damage.is_finite() && *damage > 0.0)
            .unwrap_or(fallback_damage);
        let damage_type = mode_stats
            .as_ref()
            .and_then(|mode| mode.damage_type)
            .or_else(|| stats.and_then(|stats| stats.selected_damage_type))
            .unwrap_or(0);
        let projectile_template_name = mode_stats
            .as_ref()
            .and_then(|mode| mode.projectile_template_name.clone())
            .or_else(|| stats.and_then(|stats| stats.selected_projectile_template_name.clone()));
        let muzzle_flash_template_name = mode_stats
            .as_ref()
            .and_then(|mode| mode.muzzle_flash_template_name.clone())
            .or_else(|| stats.and_then(|stats| stats.selected_muzzle_flash_template_name.clone()));
        let projectile_speed = mode_stats
            .as_ref()
            .and_then(|mode| mode.projectile_speed)
            .or_else(|| stats.and_then(|stats| stats.selected_projectile_speed));
        let projectile_velocity = mode_stats
            .as_ref()
            .and_then(|mode| mode.projectile_velocity)
            .or_else(|| stats.and_then(|stats| stats.selected_projectile_velocity));
        let projectile_flags = mode_stats
            .as_ref()
            .and_then(|mode| mode.projectile_flags)
            .or_else(|| stats.and_then(|stats| stats.selected_projectile_flags))
            .unwrap_or(0);
        let projectile_damage = mode_stats
            .as_ref()
            .and_then(|mode| mode.projectile_damage)
            .or_else(|| stats.and_then(|stats| stats.selected_projectile_damage))
            .map(|damage| damage as f32);
        let projectile_damage_type = mode_stats
            .as_ref()
            .and_then(|mode| mode.projectile_damage_type)
            .or_else(|| stats.and_then(|stats| stats.selected_projectile_damage_type));
        let projectile_explosion_template = mode_stats
            .as_ref()
            .and_then(|mode| mode.projectile_explosion_template.clone())
            .or_else(|| {
                stats.and_then(|stats| stats.selected_projectile_explosion_template.clone())
            });
        let projectile_lifetime_ms = mode_stats
            .as_ref()
            .and_then(|mode| mode.projectile_lifetime_ms)
            .or_else(|| stats.and_then(|stats| stats.selected_projectile_lifetime_ms));
        let projectile_max_distance = mode_stats
            .as_ref()
            .and_then(|mode| mode.projectile_max_distance)
            .or_else(|| stats.and_then(|stats| stats.selected_projectile_max_distance));
        let projectile_physics_flags = mode_stats
            .as_ref()
            .and_then(|mode| mode.projectile_physics_flags)
            .or_else(|| stats.and_then(|stats| stats.selected_projectile_physics_flags))
            .unwrap_or(0);
        let projectile_restitution = mode_stats
            .as_ref()
            .and_then(|mode| mode.projectile_restitution)
            .or_else(|| stats.and_then(|stats| stats.selected_projectile_restitution))
            .filter(|value| value.is_finite())
            .unwrap_or(1.0);
        let projectile_gravity = mode_stats
            .as_ref()
            .and_then(|mode| mode.projectile_gravity)
            .or_else(|| stats.and_then(|stats| stats.selected_projectile_gravity))
            .filter(|value| value.is_finite())
            .unwrap_or(200.0);
        let projectile_world_effect = mode_stats
            .as_ref()
            .and_then(|mode| mode.projectile_world_effect.clone())
            .or_else(|| stats.and_then(|stats| stats.selected_projectile_world_effect.clone()));
        let weapon_accuracy = mode_stats
            .as_ref()
            .and_then(|mode| mode.accuracy)
            .or_else(|| stats.and_then(|stats| stats.selected_accuracy))
            .filter(|value| value.is_finite())
            .unwrap_or(0.0);
        let attack_flags = mode_stats
            .as_ref()
            .map(|mode| mode.attack_flags)
            .or_else(|| stats.map(|stats| stats.attack_flags))
            .unwrap_or(0);
        let (
            weapon_special_action_type,
            weapon_special_action_value,
            weapon_special_action_probability,
        ) = stats
            .map(|stats| {
                (
                    stats.special_action_type,
                    stats.special_action_value,
                    stats.special_action_probability,
                )
            })
            .unwrap_or((0, 200.0, 0.5));
        let min_range = mode_stats
            .as_ref()
            .and_then(|mode| mode.range_near)
            .filter(|range| range.is_finite() && *range > 0.0);
        let range_far = stats
            .and_then(|stats| {
                mode_stats
                    .as_ref()
                    .and_then(|mode| mode.range_far.or(mode.selected_range))
                    .or(stats.range_far)
                    .or(stats.selected_range)
                    .or(projectile_max_distance)
            })
            .filter(|range| range.is_finite() && *range > 0.0);
        // A blow at a target on the move must land from closer in.
        let target_moving = self
            .world_state
            .actor(actor_guid)
            .and_then(|actor| {
                actor
                    .action_attack
                    .map(|action| action.target_guid)
                    .or(actor.target_guid)
            })
            .is_some_and(|target_guid| self.actor_moving_for_attack(target_guid));
        let range = stats
            .and_then(|stats| {
                let range_near = mode_stats
                    .as_ref()
                    .and_then(|mode| mode.range_near)
                    .or(stats.range_near);
                attack_action_range(range_far, range_near, attack_flags, target_moving)
            })
            .filter(|range| range.is_finite() && *range > 0.0)
            .unwrap_or(fallback_range);
        let recovery_ms = stats
            .and_then(|stats| {
                mode_stats
                    .as_ref()
                    .and_then(|mode| mode.recovery_time_ms)
                    .or(stats.recovery_time_ms)
            })
            .filter(|recovery_ms| *recovery_ms > 0);
        let cooldown = recovery_ms
            .and_then(|recovery_ms| {
                attack_recovery_duration(
                    recovery_ms,
                    attack_flags,
                    self.actor_attack_speed_multiplier(actor_guid),
                )
            })
            .unwrap_or(fallback_cooldown);
        let script_class_name = stats.and_then(|stats| stats.script_class_name.clone());
        let motion_mode = weapon_attack_motion_mode(
            stats.is_some(),
            mode_stats.as_ref().and_then(|mode| mode.motion_index),
        );
        ActorAttackProfile {
            attack_mode: selected_attack_mode,
            damage,
            damage_type,
            min_range,
            range,
            range_far,
            projectile_template_name,
            muzzle_flash_template_name,
            projectile_speed,
            projectile_velocity,
            projectile_flags,
            projectile_damage,
            projectile_damage_type,
            projectile_explosion_template,
            projectile_lifetime_ms,
            projectile_max_distance,
            projectile_physics_flags,
            projectile_restitution,
            projectile_gravity,
            projectile_world_effect,
            weapon_accuracy,
            weapon_attack_flags: attack_flags,
            weapon_special_action_type,
            weapon_special_action_value,
            weapon_special_action_probability,
            cooldown,
            weapon_template_name: template_name,
            weapon_script_class_name: script_class_name,
            motion_mode,
        }
    }

    pub fn player_attack_approach_radius(&self, player_guid: i32, action_attack_mode: i32) -> f32 {
        let attack_profile = self.actor_attack_profile(
            player_guid,
            player_requested_weapon_attack_mode(action_attack_mode),
            PLAYER_ATTACK_DAMAGE,
            PLAYER_ATTACK_RANGE,
            PLAYER_ATTACK_COOLDOWN,
        );
        attack_profile.range.max(MOVE_STOP_RADIUS)
    }

    /// How far an attacker has to reach to strike a target: the gap between their bodies,
    /// as a weapon's range measures it, or the distance between them where either has no
    /// body to measure.
    pub fn actor_attack_reach(
        &self,
        actor_guid: i32,
        actor_position: [f32; 3],
        target_guid: i32,
        target_position: [f32; 3],
    ) -> f32 {
        self.actor_body_planar_clearance(actor_guid, actor_position, target_guid, target_position)
            .unwrap_or_else(|| interaction_distance(actor_position, target_position))
    }

    pub(crate) fn actor_attack_speed_multiplier(&self, actor_guid: i32) -> f32 {
        self.actor_effect_type_value(actor_guid, EFFECT_TYPE_ATTACKSPEED, 0)
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or(1.0)
    }

    pub fn melee_attack_margin(
        &mut self,
        attacker_guid: i32,
        target_guid: i32,
        weapon_accuracy: f32,
    ) -> i32 {
        let attacker_dexterity = self.actor_current_stat_value(attacker_guid, 1);
        let target_dexterity = self.actor_current_stat_value(target_guid, 1);
        let xoffense = self
            .actor_additive_effect_type_value(attacker_guid, EFFECT_TYPE_XOFFENSE, 0)
            .filter(|value| value.is_finite())
            .unwrap_or(0.0);
        let xdefense = self
            .actor_additive_effect_type_value(target_guid, EFFECT_TYPE_XDEFENSE, 0)
            .filter(|value| value.is_finite())
            .unwrap_or(0.0);
        let target_state = self
            .world_state
            .actor(target_guid)
            .map(|target| (target.flags2, target.ai_mode_raw.unwrap_or_default()));
        let player_facing_dot = (self.thing_game_types.get(&attacker_guid)
            == Some(&THING_TYPE_PLAYER))
        .then(|| {
            Some(
                self.actor_planar_forward(attacker_guid)?
                    .dot(self.actor_planar_forward(target_guid)?),
            )
        })
        .flatten();

        let offense_roll = self.game_random.next_unit();
        let defense_roll = self.game_random.next_unit();
        game_melee_hit_margin(
            offense_roll,
            defense_roll,
            weapon_accuracy,
            attacker_dexterity,
            xoffense,
            target_dexterity,
            xdefense,
            target_state.is_some_and(|(flags2, mode)| flags2 & 0x80 != 0 || matches!(mode, 8 | 11)),
            player_facing_dot,
        )
    }

    pub fn prune_invalid_actor_combat_targets(
        &mut self,
        player_guid: i32,
        player_position: [f32; 3],
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> Vec<ActorTargetClearReport> {
        let actor_guids = self
            .world_state
            .actors
            .values()
            .filter(|actor| actor.target_guid.is_some())
            // Whom the controlled player goes for is not up to the player's own mind.
            .filter(|actor| actor.guid != player_guid)
            .filter(|actor| self.actor_ai_profiles.contains_key(&actor.guid))
            .map(|actor| actor.guid)
            .collect::<Vec<_>>();
        let reports = actor_guids
            .into_iter()
            .filter_map(|actor_guid| {
                self.actor_combat_target_clear_report(
                    actor_guid,
                    player_guid,
                    player_position,
                    collision,
                )
            })
            .collect::<Vec<_>>();
        for report in &reports {
            self.clear_actor_combat_target(report.actor_guid);
        }
        reports
    }

    pub fn prune_invalid_player_combat_targets(
        &mut self,
        current_player_guid: i32,
        current_player_position: [f32; 3],
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> Vec<ActorTargetClearReport> {
        let actor_guids = self.player_side_combat_guids(current_player_guid);
        let mut reports = Vec::new();
        for actor_guid in actor_guids {
            let Some(actor) = self.world_state.actor(actor_guid) else {
                continue;
            };
            let Some(target_guid) = actor
                .action_attack
                .map(|action| action.target_guid)
                .or(actor.target_guid)
            else {
                continue;
            };
            let actor_position = if actor_guid == current_player_guid {
                current_player_position
            } else if let Some(position) = self.actor_position(actor_guid) {
                position
            } else {
                self.clear_actor_combat_target(actor_guid);
                reports.push(ActorTargetClearReport {
                    actor_guid,
                    target_guid,
                    reason: "missing_actor_position",
                    distance: None,
                    break_distance: None,
                });
                continue;
            };
            if actor_guid != current_player_guid
                && let Some(player) = self
                    .world_state
                    .players
                    .get(&actor_guid)
                    .filter(|player| player.in_party)
                && let Some(profile) = self.actor_ai_profiles.get(&actor_guid)
                && profile.break_distance != 0.0
            {
                let leader_distance = interaction_distance(actor_position, current_player_position);
                let leader_break_distance =
                    profile.break_distance * party_combat_leader_break_scale(player.party_mode);
                if leader_distance.is_finite()
                    && leader_break_distance.is_finite()
                    && leader_distance > leader_break_distance
                {
                    self.clear_actor_combat_target(actor_guid);
                    reports.push(ActorTargetClearReport {
                        actor_guid,
                        target_guid,
                        reason: "party_leader_break_distance",
                        distance: Some(leader_distance),
                        break_distance: Some(leader_break_distance),
                    });
                    continue;
                }
            }
            if let Some(report) =
                self.prune_invalid_player_combat_target(actor_guid, actor_position, collision)
            {
                reports.push(report);
            }
        }
        reports
    }

    pub(crate) fn prune_invalid_player_combat_target(
        &mut self,
        player_guid: i32,
        player_position: [f32; 3],
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> Option<ActorTargetClearReport> {
        if player_guid == 0 {
            return None;
        }
        let actor = self.world_state.actor(player_guid)?;
        let target_guid = actor
            .action_attack
            .map(|action| action.target_guid)
            .or(actor.target_guid)?;
        if self.actor_attack_permission(actor.guid) == ActorActionPermission::Blocked {
            self.clear_actor_combat_target(player_guid);
            return Some(ActorTargetClearReport {
                actor_guid: player_guid,
                target_guid,
                reason: "actor_inactive",
                distance: None,
                break_distance: None,
            });
        }
        if self.world_state.actor(target_guid).is_none() && !self.is_container(target_guid) {
            self.clear_actor_combat_target(player_guid);
            return Some(ActorTargetClearReport {
                actor_guid: player_guid,
                target_guid,
                reason: "missing_target",
                distance: None,
                break_distance: None,
            });
        }
        if !self.actor_is_attack_target(target_guid) {
            self.clear_actor_combat_target(player_guid);
            return Some(ActorTargetClearReport {
                actor_guid: player_guid,
                target_guid,
                reason: "target_inactive",
                distance: None,
                break_distance: None,
            });
        }
        let Some(target) = self.actor_target_for_guid(target_guid, player_position) else {
            self.clear_actor_combat_target(player_guid);
            return Some(ActorTargetClearReport {
                actor_guid: player_guid,
                target_guid,
                reason: "missing_target_position",
                distance: None,
                break_distance: None,
            });
        };
        if collision.is_some_and(|collision| {
            !self.combat_target_reachable(
                player_guid,
                player_position,
                target_guid,
                target.position,
                collision,
            )
        }) {
            self.clear_actor_combat_target(player_guid);
            return Some(ActorTargetClearReport {
                actor_guid: player_guid,
                target_guid,
                reason: "line_blocked",
                distance: Some(target.distance),
                break_distance: None,
            });
        }
        None
    }

    pub(crate) fn actor_combat_target_clear_report(
        &self,
        actor_guid: i32,
        player_guid: i32,
        player_position: [f32; 3],
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> Option<ActorTargetClearReport> {
        let actor = self.world_state.actor(actor_guid)?;
        let target_guid = actor.target_guid?;
        let ai_profile = self.actor_ai_profiles.get(&actor_guid)?;
        if !runtime_actor_alive_for_combat(actor) {
            return Some(ActorTargetClearReport {
                actor_guid,
                target_guid,
                reason: "actor_inactive",
                distance: None,
                break_distance: None,
            });
        }
        let attack_profile = self.actor_attack_profile(
            actor_guid,
            Some(0),
            NPC_ATTACK_DAMAGE,
            NPC_ATTACK_RANGE,
            NPC_ATTACK_COOLDOWN,
        );
        let break_distance = npc_target_break_distance(
            attack_profile.range,
            ai_profile.chase_distance,
            ai_profile.break_distance,
        );
        let Some(actor_position) = self.actor_position(actor_guid) else {
            return Some(ActorTargetClearReport {
                actor_guid,
                target_guid,
                reason: "missing_actor_position",
                distance: None,
                break_distance: Some(break_distance),
            });
        };

        let Some(_target_actor) = self.world_state.actor(target_guid) else {
            return Some(ActorTargetClearReport {
                actor_guid,
                target_guid,
                reason: "missing_target",
                distance: None,
                break_distance: Some(break_distance),
            });
        };
        if !self.actor_is_attack_target(target_guid) {
            return Some(ActorTargetClearReport {
                actor_guid,
                target_guid,
                reason: "target_inactive",
                distance: None,
                break_distance: Some(break_distance),
            });
        }
        if actor.ai_mode_raw == Some(AI_MODE_RAW_MESMERIZED) {
            return None;
        }
        let Some(target) =
            self.npc_target_candidate(target_guid, actor_position, player_guid, player_position)
        else {
            return Some(ActorTargetClearReport {
                actor_guid,
                target_guid,
                reason: "missing_target_position",
                distance: None,
                break_distance: Some(break_distance),
            });
        };
        // However far the target runs, an enemy keeps after it: only losing sight of it (or
        // it dying, or turning friend) ends the chase.
        let distance = target.distance;
        let target_position = target.position;
        if !distance.is_finite() {
            return Some(ActorTargetClearReport {
                actor_guid,
                target_guid,
                reason: "invalid_distance",
                distance: None,
                break_distance: Some(break_distance),
            });
        }
        // An enemy that loses sight of its target goes after it as a guard does, and a pet
        // fights on for as long as its target lives.
        let keeps_after = matches!(
            actor.ai_mode_raw,
            Some(AI_MODE_RAW_ENEMY | AI_MODE_RAW_GUARD | AI_MODE_RAW_PET)
        );
        if !keeps_after
            && collision.is_some_and(|collision| {
                !self.combat_target_reachable(
                    actor_guid,
                    actor_position,
                    target_guid,
                    target_position,
                    collision,
                )
            })
        {
            return Some(ActorTargetClearReport {
                actor_guid,
                target_guid,
                reason: "line_blocked",
                distance: Some(distance),
                break_distance: Some(break_distance),
            });
        }
        None
    }

    pub(crate) fn combat_target_reachable(
        &self,
        actor_guid: i32,
        from: [f32; 3],
        target_guid: i32,
        to: [f32; 3],
        collision: &crate::WorldCollisionMesh,
    ) -> bool {
        if self.actor_in_sight(actor_guid, from, target_guid, to, collision) {
            return true;
        }
        let shape = actor_pick_shape_from_render_bounds(
            from,
            self.actor_render_bounds.get(&actor_guid).copied(),
        );
        collision
            .find_ground_path(
                from,
                to,
                shape.radius.clamp(10.0, 24.0),
                shape.height.clamp(48.0, 128.0),
                18.0,
                64.0,
            )
            .is_some()
    }

    pub fn clear_actor_combat_target(&mut self, actor_guid: i32) {
        let restore_enemy_search = self
            .world_state
            .actor(actor_guid)
            .is_some_and(|actor| actor.ai_mode_raw == Some(AI_MODE_RAW_ENEMY))
            && self
                .actor_ai_profiles
                .get(&actor_guid)
                .is_some_and(|profile| profile.initial_mode_raw == AI_MODE_RAW_ENEMYSEARCH);
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                actor_guid,
                target_guid: 0,
            });
        self.actor_enemy_move_destinations.remove(&actor_guid);
        self.actor_next_enemy_move_at.remove(&actor_guid);
        self.actor_guard_return_mode.remove(&actor_guid);
        self.actor_guard_until.remove(&actor_guid);
        self.actor_next_guard_update_at.remove(&actor_guid);
        self.actor_guard_move_destinations.remove(&actor_guid);
        self.actor_next_guard_move_at.remove(&actor_guid);
        self.actor_guard_move_running.remove(&actor_guid);
        self.actor_attack_approach_running.remove(&actor_guid);
        self.actor_nav_paths.remove(&actor_guid);
        self.seed_actor_target(actor_guid, 0);
        if restore_enemy_search {
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                    actor_guid,
                    old_mode: Some(AI_MODE_RAW_ENEMY),
                    new_mode: AI_MODE_RAW_ENEMYSEARCH,
                });
            self.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_ENEMYSEARCH));
        }
    }

    pub(crate) fn clear_actor_combat_target_if_active(&mut self, actor_guid: i32) -> bool {
        if actor_guid == 0 {
            return false;
        }
        let should_clear = self.world_state.actor(actor_guid).is_some_and(|actor| {
            actor.target_guid.is_some()
                || actor
                    .action_attack
                    .is_some_and(|action| action.target_guid != 0)
        });
        if should_clear {
            self.clear_actor_combat_target(actor_guid);
        }
        should_clear
    }

    pub(crate) fn player_side_combat_guids(&self, current_player_guid: i32) -> Vec<i32> {
        let mut actor_guids = BTreeSet::new();
        if current_player_guid != 0 {
            actor_guids.insert(current_player_guid);
        }
        for &party_guid in &self.world_state.party_player_guids {
            if party_guid != 0 {
                actor_guids.insert(party_guid);
            }
        }
        for (&player_guid, player) in &self.world_state.players {
            if player.in_party
                || self
                    .world_state
                    .actor(player_guid)
                    .is_some_and(|actor| actor.action_attack.is_some())
            {
                actor_guids.insert(player_guid);
            }
        }
        actor_guids.into_iter().collect()
    }

    pub fn active_player_combat_sources(
        &self,
        current_player_guid: i32,
        current_player_position: [f32; 3],
    ) -> Vec<PlayerCombatSource> {
        let mut sources = self
            .player_side_combat_guids(current_player_guid)
            .into_iter()
            .filter_map(|player_guid| {
                let actor_position = if player_guid == current_player_guid {
                    current_player_position
                } else {
                    self.actor_position(player_guid)?
                };
                self.active_player_combat_source(player_guid, actor_position)
            })
            .collect::<Vec<_>>();
        sources.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        sources
    }

    pub fn active_player_combat_source(
        &self,
        player_guid: i32,
        actor_position: [f32; 3],
    ) -> Option<PlayerCombatSource> {
        if player_guid == 0 {
            return None;
        }
        let actor = self.world_state.actor(player_guid)?;
        match self.actor_attack_permission(actor.guid) {
            ActorActionPermission::Allowed | ActorActionPermission::Unstill => {}
            ActorActionPermission::Blocked => return None,
        }
        let action = actor.action_attack?;
        let target = self.actor_target_for_guid(action.target_guid, actor_position)?;
        if target.actor_guid == player_guid
            || self.world_state.players.contains_key(&target.actor_guid)
        {
            return None;
        }
        if !self.actor_is_attack_target(target.actor_guid) {
            return None;
        }
        let distance = interaction_distance(actor_position, target.position);
        let reach = self.actor_attack_reach(
            player_guid,
            actor_position,
            target.actor_guid,
            target.position,
        );
        let attack_profile = self.actor_attack_profile(
            player_guid,
            player_requested_weapon_attack_mode(action.attack_mode),
            PLAYER_ATTACK_DAMAGE,
            PLAYER_ATTACK_RANGE,
            PLAYER_ATTACK_COOLDOWN,
        );
        attack_distance_in_range(reach, attack_profile.min_range, attack_profile.range).then(|| {
            player_combat_source(
                player_guid,
                target,
                distance,
                attack_profile,
                action.attack_mode,
                action.control_mod,
            )
        })
    }

    /// The shot a ranged weapon fires at a point on the ground (Alt-click): the player
    /// aims at the spot itself, with no one targeted. `None` unless the weapon's current
    /// mode fires projectiles.
    pub fn player_ground_shot_source(
        &self,
        player_guid: i32,
        actor_position: [f32; 3],
        point: [f32; 3],
        attack_mode: i32,
    ) -> Option<PlayerCombatSource> {
        if player_guid == 0 || !point.iter().all(|value| value.is_finite()) {
            return None;
        }
        self.world_state.actor(player_guid)?;
        if matches!(
            self.actor_attack_permission(player_guid),
            ActorActionPermission::Blocked
        ) {
            return None;
        }
        let attack_profile = self.actor_attack_profile(
            player_guid,
            player_requested_weapon_attack_mode(attack_mode),
            PLAYER_ATTACK_DAMAGE,
            PLAYER_ATTACK_RANGE,
            PLAYER_ATTACK_COOLDOWN,
        );
        if attack_profile.weapon_attack_flags & 1 == 0
            || attack_profile.projectile_template_name.is_none()
        {
            return None;
        }
        let distance = interaction_distance(actor_position, point);
        let target = CombatTarget {
            actor_guid: 0,
            thing_handle: 0,
            thing_index: 0,
            position: point,
            distance,
            health: 0.0,
            flags: 0,
        };
        Some(player_combat_source(
            player_guid,
            target,
            distance,
            attack_profile,
            attack_mode,
            0,
        ))
    }

    /// Whether an actor is on the move, walking or running, as a blow at it sees it.
    fn actor_moving_for_attack(&self, actor_guid: i32) -> bool {
        self.actor_has_active_movement(actor_guid)
            || self
                .world_state
                .thing(actor_guid)
                .and_then(|thing| thing.motion)
                .is_some_and(|motion| motion.motion_set_mode == MOTION_RUN)
    }

    pub fn actor_current_attack_target_matches(&self, actor_guid: i32, target_guid: i32) -> bool {
        if actor_guid == 0 || target_guid == 0 {
            return false;
        }
        self.world_state.actor(actor_guid).is_some_and(|actor| {
            actor
                .action_attack
                .map(|action| action.target_guid)
                .or(actor.target_guid)
                == Some(target_guid)
        })
    }

    pub fn actor_can_attack_from_script_target(&self, actor: &crate::RuntimeActorState) -> bool {
        if actor.guid == 0 || actor.target_guid.is_none() {
            return false;
        }
        self.actor_can_perform_action(actor)
    }

    pub fn actor_attack_permission(&self, actor_guid: i32) -> ActorActionPermission {
        if actor_guid == 0 {
            return ActorActionPermission::Allowed;
        }
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return ActorActionPermission::Allowed;
        };
        if actor.restrained
            || self.feed_bites.contains_key(&actor_guid)
            || self.feed_chasers.contains(&actor_guid)
        {
            return ActorActionPermission::Blocked;
        }
        let health = f32::from_bits(actor.health_bits);
        if !health.is_finite()
            || health <= 0.0
            || actor.flags & (THING_AF_DEAD | THING_AF_STAKED | COMBAT_ACTOR_NO_COMBAT_ACTIONS_FLAG)
                != 0
            || actor.flags2 & COMBAT_ACTOR_ACTION_LOCKED_FLAG2 != 0
            || self.actor_effect_action_disabled.contains(&actor_guid)
        {
            return ActorActionPermission::Blocked;
        }
        if actor.still {
            ActorActionPermission::Unstill
        } else {
            ActorActionPermission::Allowed
        }
    }

    pub fn set_player_attack_target(
        &mut self,
        target_guid: i32,
        attack_mode: i32,
    ) -> Option<ScriptEffects> {
        let player_guid = self.current_player_guid();
        if player_guid == 0 || target_guid == 0 {
            return None;
        }
        let mut effects = ScriptEffects::default();
        if !self.set_actor_attack_target(player_guid, target_guid, attack_mode, &mut effects, 0) {
            return None;
        }
        self.set_party_attack_targets(player_guid, target_guid, attack_mode, &mut effects);
        Some(effects)
    }

    /// The player attacks and orders the whole party onto the same target: members drop
    /// whatever they were fighting, as when the attack is clicked with Ctrl held.
    pub fn set_player_party_attack_target(
        &mut self,
        target_guid: i32,
        attack_mode: i32,
    ) -> Option<ScriptEffects> {
        let player_guid = self.current_player_guid();
        if player_guid == 0 || target_guid == 0 {
            return None;
        }
        let mut effects = ScriptEffects::default();
        if !self.set_actor_attack_target(player_guid, target_guid, attack_mode, &mut effects, 0) {
            return None;
        }
        self.set_party_attack_targets_with(
            player_guid,
            target_guid,
            attack_mode,
            true,
            &mut effects,
        );
        Some(effects)
    }

    pub fn set_party_attack_targets(
        &mut self,
        event_actor_guid: i32,
        target_guid: i32,
        attack_mode: i32,
        effects: &mut ScriptEffects,
    ) {
        self.set_party_attack_targets_with(
            event_actor_guid,
            target_guid,
            attack_mode,
            false,
            effects,
        );
    }

    /// `commanded` retargets members that are already fighting something else.
    pub(crate) fn set_party_attack_targets_with(
        &mut self,
        event_actor_guid: i32,
        target_guid: i32,
        attack_mode: i32,
        commanded: bool,
        effects: &mut ScriptEffects,
    ) {
        let current_player_guid = self.current_player_guid();
        if !self.party_combat_enabled()
            || current_player_guid == 0
            || event_actor_guid == 0
            || target_guid == 0
        {
            return;
        }
        // The party handler rejects a player target only when that actor is
        // itself marked as a party member (actorFlags 0x20000000). A blanket
        // "all players" rejection is broader than the type-7 check.
        if self.world_state.players.contains_key(&target_guid)
            && self
                .world_state
                .actor(target_guid)
                .is_some_and(|actor| actor.flags & THING_AF_INPARTY != 0)
        {
            return;
        }
        // No one is called to help break a container.
        if self.world_state.actor(target_guid).is_none()
            || !self.actor_is_attack_target(target_guid)
        {
            return;
        }
        let event_actor_position = self.actor_position(event_actor_guid);
        let event_actor_low_health = self
            .world_state
            .actor(event_actor_guid)
            .zip(self.actor_ai_profiles.get(&event_actor_guid))
            .is_some_and(|(actor, profile)| {
                let health = f32::from_bits(actor.health_bits);
                let max_health = f32::from_bits(actor.max_health_bits);
                let party_scale = self
                    .world_state
                    .players
                    .get(&event_actor_guid)
                    .filter(|player| player.in_party)
                    .map(|player| party_health_threshold_scale(player.party_mode))
                    .unwrap_or(1.0);
                health.is_finite()
                    && max_health.is_finite()
                    && profile.low_health_percent.is_finite()
                    && max_health > 0.0
                    && health <= profile.low_health_percent.max(0.0) * max_health * party_scale
            });
        let party_guids = self.player_side_combat_guids(current_player_guid);
        for party_guid in party_guids {
            if party_guid == target_guid {
                continue;
            }
            let Some(player) = self
                .world_state
                .players
                .get(&party_guid)
                .filter(|player| player.in_party)
            else {
                continue;
            };
            if player.party_mode == 2 && party_guid != event_actor_guid {
                continue;
            }
            let Some(actor) = self.world_state.actor(party_guid) else {
                continue;
            };
            if matches!(
                actor.ai_mode_raw,
                Some(AI_MODE_RAW_PEDFLY) | Some(AI_MODE_RAW_AFRAID)
            ) {
                continue;
            }
            if party_guid == current_player_guid {
                let set_target = crate::RuntimeWorldCommand::ActorSetTarget {
                    actor_guid: party_guid,
                    target_guid,
                };
                self.world_state.apply_command(&set_target);
                self.seed_actor_target(party_guid, target_guid);
                continue;
            }
            if !commanded && !event_actor_low_health && actor.target_guid.is_some() {
                continue;
            }
            if let Some(event_actor_position) = event_actor_position {
                let Some(party_position) = self.actor_position(party_guid) else {
                    continue;
                };
                if interaction_distance(party_position, event_actor_position) > 1250.0 {
                    continue;
                }
            }
            if !self.actor_can_perceive_target(party_guid, target_guid, false, false) {
                continue;
            }
            self.set_actor_attack_target(party_guid, target_guid, attack_mode, effects, 0);
        }
    }

    pub fn set_actor_attack_target(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
        attack_mode: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) -> bool {
        if actor_guid == 0 || target_guid == 0 {
            return false;
        }
        let actor_should_unstill = match self.actor_attack_permission(actor_guid) {
            ActorActionPermission::Allowed => false,
            ActorActionPermission::Unstill => true,
            ActorActionPermission::Blocked => return false,
        };
        let set_target = crate::RuntimeWorldCommand::ActorSetTarget {
            actor_guid,
            target_guid,
        };
        let attack = crate::RuntimeWorldCommand::ActorActionAttack {
            actor_guid,
            target_guid,
            attack_mode,
            control_mod: 0,
        };
        self.world_state.apply_command(&set_target);
        self.world_state.apply_command(&attack);
        self.seed_actor_target(actor_guid, target_guid);
        if actor_should_unstill {
            self.dispatch_actor_unstill(actor_guid, effects, depth + 1);
        }
        true
    }

    pub(crate) fn dispatch_actor_hit(
        &mut self,
        damager_guid: i32,
        damaged_guid: i32,
        damage: f32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if depth > 8 {
            return;
        }
        let Some(damager_handle) = u32::try_from(damager_guid).ok() else {
            return;
        };
        for session_index in 0..self.sessions.len() {
            let invocations = {
                let session = &mut self.sessions[session_index];
                session
                    .session
                    .hit(damager_handle, damager_guid, damaged_guid, damage)
                    .len()
            };
            if invocations == 0 {
                continue;
            }
            effects.sequence_events.push(ScriptSequenceEvent::ActorHit {
                damager_guid,
                damaged_guid,
                damage_bits: damage.to_bits(),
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
    }
}

fn player_combat_source(
    player_guid: i32,
    target: CombatTarget,
    distance: f32,
    profile: ActorAttackProfile,
    attack_mode: i32,
    control_mod: i32,
) -> PlayerCombatSource {
    PlayerCombatSource {
        player_guid,
        target,
        distance,
        damage: profile.damage,
        damage_type: profile.damage_type,
        min_range: profile.min_range,
        range: profile.range,
        range_far: profile.range_far,
        projectile_template_name: profile.projectile_template_name,
        muzzle_flash_template_name: profile.muzzle_flash_template_name,
        projectile_speed: profile.projectile_speed,
        projectile_velocity: profile.projectile_velocity,
        projectile_flags: profile.projectile_flags,
        projectile_damage: profile.projectile_damage,
        projectile_damage_type: profile.projectile_damage_type,
        projectile_explosion_template: profile.projectile_explosion_template,
        projectile_lifetime_ms: profile.projectile_lifetime_ms,
        projectile_max_distance: profile.projectile_max_distance,
        projectile_physics_flags: profile.projectile_physics_flags,
        projectile_restitution: profile.projectile_restitution,
        projectile_gravity: profile.projectile_gravity,
        projectile_world_effect: profile.projectile_world_effect,
        weapon_accuracy: profile.weapon_accuracy,
        weapon_attack_flags: profile.weapon_attack_flags,
        weapon_special_action_type: profile.weapon_special_action_type,
        weapon_special_action_value: profile.weapon_special_action_value,
        weapon_special_action_probability: profile.weapon_special_action_probability,
        cooldown: profile.cooldown,
        weapon_template_name: profile.weapon_template_name,
        weapon_script_class_name: profile.weapon_script_class_name,
        weapon_attack_mode: profile.attack_mode,
        attack_mode,
        motion_mode: profile.motion_mode,
        control_mod,
    }
}
