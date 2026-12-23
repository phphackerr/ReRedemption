//! Enemy search, aggro, guarding, chasing and target validation.

use super::*;

/// How often a chasing enemy taunts as it picks where to go.
const TAUNT_CHANCE: f32 = 0.2;

impl GameRuntime {
    /// Whether the AI flags let actors of the search style look for a target.
    fn enemy_search_enabled(&self, search_style: u32) -> bool {
        let forbidden = if search_style == 1 {
            AIMAIN_FLAG_BLOCK_EVENT_REACTION
        } else {
            AIMAIN_FLAG_NOENEMYSEARCH
        };
        self.ai_main_flags() & forbidden == 0
    }

    pub fn enemy_combat_enabled(&self) -> bool {
        self.ai_main_flags() & (AIMAIN_FLAG_PAUSED | AIMAIN_FLAG_NOENEMYCOMBAT) == 0
    }

    pub fn active_npc_combat_sources(
        &self,
        player_guid: i32,
        player_position: [f32; 3],
        attack_sequence: u64,
    ) -> Vec<NpcCombatSource> {
        let mut sources = self
            .world_state
            .actors
            .values()
            .filter(|actor| !self.world_state.players.contains_key(&actor.guid))
            .filter(|actor| self.actor_can_attack_from_script_target(actor))
            .filter_map(|actor| {
                let target_guid = actor.target_guid?;
                let actor_position = self.actor_position(actor.guid)?;
                let ai_profile = self.actor_ai_profiles.get(&actor.guid);
                let attack_mode = ai_profile
                    .map(|profile| {
                        ai_selected_attack_mode(
                            actor.guid,
                            target_guid,
                            attack_sequence,
                            profile.attack_alt_probability,
                        )
                    })
                    .unwrap_or(0);
                let attack_profile = self.actor_attack_profile(
                    actor.guid,
                    Some(attack_mode),
                    NPC_ATTACK_DAMAGE,
                    NPC_ATTACK_RANGE,
                    NPC_ATTACK_COOLDOWN,
                );
                let target = self.npc_target_candidate(
                    target_guid,
                    actor_position,
                    player_guid,
                    player_position,
                )?;
                let clearance = self.actor_body_planar_clearance(
                    actor.guid,
                    actor_position,
                    target_guid,
                    target.position,
                )?;
                attack_distance_in_range(clearance, attack_profile.min_range, attack_profile.range)
                    .then_some(NpcCombatSource {
                        actor_guid: actor.guid,
                        target_guid,
                        attack_mode: attack_profile.attack_mode,
                        distance: target.distance,
                        damage: attack_profile.damage,
                        damage_type: attack_profile.damage_type,
                        min_range: attack_profile.min_range,
                        range: attack_profile.range,
                        range_far: attack_profile.range_far,
                        projectile_template_name: attack_profile.projectile_template_name,
                        muzzle_flash_template_name: attack_profile.muzzle_flash_template_name,
                        projectile_speed: attack_profile.projectile_speed,
                        projectile_velocity: attack_profile.projectile_velocity,
                        projectile_flags: attack_profile.projectile_flags,
                        projectile_damage: attack_profile.projectile_damage,
                        projectile_damage_type: attack_profile.projectile_damage_type,
                        projectile_explosion_template: attack_profile.projectile_explosion_template,
                        projectile_lifetime_ms: attack_profile.projectile_lifetime_ms,
                        projectile_max_distance: attack_profile.projectile_max_distance,
                        projectile_physics_flags: attack_profile.projectile_physics_flags,
                        projectile_restitution: attack_profile.projectile_restitution,
                        projectile_gravity: attack_profile.projectile_gravity,
                        projectile_world_effect: attack_profile.projectile_world_effect,
                        weapon_accuracy: attack_profile.weapon_accuracy,
                        weapon_attack_flags: attack_profile.weapon_attack_flags,
                        weapon_special_action_type: attack_profile.weapon_special_action_type,
                        weapon_special_action_value: attack_profile.weapon_special_action_value,
                        weapon_special_action_probability: attack_profile
                            .weapon_special_action_probability,
                        cooldown: attack_profile.cooldown,
                        decision_cooldown: npc_attack_decision_cooldown(
                            attack_profile.cooldown,
                            ai_profile.map(|profile| profile.attack_rate_ms),
                        ),
                        ai_class_name: ai_profile.map(|profile| profile.class_name.clone()),
                        ai_attack_type: ai_profile.map(|profile| profile.attack_type),
                        ai_attack_flags: ai_profile.map(|profile| profile.attack_flags),
                        ai_attack_alt_probability: ai_profile
                            .map(|profile| profile.attack_alt_probability),
                        ai_chase_distance: ai_profile.map(|profile| profile.chase_distance),
                        ai_break_distance: ai_profile.map(|profile| profile.break_distance),
                        weapon_template_name: attack_profile.weapon_template_name,
                        weapon_script_class_name: attack_profile.weapon_script_class_name,
                        motion_mode: attack_profile.motion_mode,
                        player_target: target.current_player,
                    })
            })
            .collect::<Vec<_>>();
        sources.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        sources
    }

    pub(crate) fn npc_target_candidate(
        &self,
        target_guid: i32,
        actor_position: [f32; 3],
        current_player_guid: i32,
        current_player_position: [f32; 3],
    ) -> Option<NpcTargetCandidate> {
        if runtime_target_is_current_player(target_guid, current_player_guid) {
            if let Some(target_actor) = self.world_state.actor(target_guid)
                && !runtime_actor_alive_for_combat(target_actor)
            {
                return None;
            }
            return Some(NpcTargetCandidate {
                position: current_player_position,
                distance: interaction_distance(actor_position, current_player_position),
                current_player: true,
            });
        }

        let target = self.actor_target_for_guid(target_guid, actor_position)?;
        Some(NpcTargetCandidate {
            position: target.position,
            distance: target.distance,
            current_player: false,
        })
    }

    pub(crate) fn enemy_search_candidate_excluded(
        &self,
        actor_guid: i32,
        target_guid: i32,
        actor_team: Option<i32>,
        swinging_actors: &BTreeSet<i32>,
        discipline_casting_actors: &BTreeSet<i32>,
    ) -> bool {
        let Some(target_actor) = self.world_state.actor(target_guid) else {
            return false;
        };
        if target_actor.flags & COMBAT_TARGET_INACTIVE_MASK != 0 {
            return true;
        }
        // Actors are found by their collision shapes, so one a script took it from, as those it
        // hides until later, is not there to be found.
        if self
            .world_state
            .thing(target_guid)
            .is_some_and(|thing| !thing.has_collision_shape())
        {
            return true;
        }
        let target_visibility = actor_effective_visibility(
            self.actor_additive_effect_type_value(target_guid, EFFECT_TYPE_HIDE, 0)
                .unwrap_or(0.0),
            swinging_actors.contains(&target_guid),
            discipline_casting_actors.contains(&target_guid),
            self.actor_has_active_movement(target_guid),
        );
        let actor_sense = self
            .actor_additive_effect_type_value(actor_guid, EFFECT_TYPE_SENSE, 0)
            .unwrap_or(0.0);
        if actor_perception_blocks_target(actor_sense, target_visibility as f32) {
            return true;
        }
        let target_team = self.actor_team(target_guid);
        let target_team_override = self
            .actor_additive_effect_type_value(target_guid, EFFECT_TYPE_TEAMFRIENDLY, 0)
            .and_then(|value| {
                if !value.is_finite() {
                    return None;
                }
                let team = value as i32;
                (value == team as f32).then_some(team)
            });
        if actor_teams_allied(actor_team, target_team, target_team_override) {
            return true;
        }
        if target_actor.restrained {
            let feeder_guid = target_actor.target_guid.unwrap_or(0);
            if feeder_guid != 0 && feeder_guid != actor_guid {
                let feeder_team = self.actor_team(feeder_guid);
                if actor_teams_allied(actor_team, feeder_team, None) {
                    return true;
                }
            }
        }
        false
    }

    pub(crate) fn party_mode_zero_search_target(
        &mut self,
        actor_guid: i32,
        current_player_guid: i32,
        collision: Option<&crate::WorldCollisionMesh>,
        swinging_actors: &BTreeSet<i32>,
        discipline_casting_actors: &BTreeSet<i32>,
        now: Instant,
        effects: &mut ScriptEffects,
    ) -> Option<i32> {
        let Some(player) = self.world_state.players.get(&actor_guid) else {
            return None;
        };
        if !player.in_party || player.party_mode != 0 {
            return None;
        }
        if self.world_state.ai_main_flags & 0x0002_0000 != 0 {
            self.actor_next_party_follow_at
                .insert(actor_guid, now + Duration::from_millis(1000));
            return None;
        }
        self.actor_next_party_follow_at
            .insert(actor_guid, now + Duration::from_millis(300));

        let Some(actor_position) = self.actor_position(actor_guid) else {
            return None;
        };
        let Some(profile) = self.actor_ai_profiles.get(&actor_guid).cloned() else {
            return None;
        };
        let max_distance = if profile.search_distance.is_finite() {
            profile.search_distance.max(0.0).min(2500.0)
        } else {
            0.0
        };
        if max_distance <= 0.0 {
            return None;
        }

        let mut candidate_guids = self.actor_ai_profiles.keys().copied().collect::<Vec<_>>();
        candidate_guids.extend(self.world_state.players.keys().copied());
        candidate_guids.sort_unstable();
        candidate_guids.dedup();
        let mut nearest = None::<(i32, f32)>;
        for target_guid in candidate_guids {
            if target_guid == actor_guid || target_guid == current_player_guid {
                continue;
            }
            if !self.actor_is_attack_target(target_guid)
                || self.enemy_search_candidate_excluded(
                    actor_guid,
                    target_guid,
                    profile.team,
                    swinging_actors,
                    discipline_casting_actors,
                )
            {
                continue;
            }
            let Some(target_position) = self.actor_position(target_guid) else {
                continue;
            };
            let distance = interaction_distance(actor_position, target_position);
            if !distance.is_finite() || distance > max_distance {
                continue;
            }
            if collision.is_some_and(|collision| {
                !self.actor_in_sight(
                    actor_guid,
                    actor_position,
                    target_guid,
                    target_position,
                    collision,
                )
            }) {
                continue;
            }
            let candidate = (target_guid, distance);
            if nearest.is_none_or(|current| {
                candidate
                    .1
                    .total_cmp(&current.1)
                    .then_with(|| candidate.0.cmp(&current.0))
                    .is_lt()
            }) {
                nearest = Some(candidate);
            }
        }
        let (target_guid, _) = nearest?;
        let attack_mode = self.ai_attack_mode(actor_guid);
        if !self.set_actor_attack_target(actor_guid, target_guid, attack_mode, effects, 0) {
            return None;
        }
        self.note_enemy_noticed(actor_guid, false);
        self.actor_next_party_follow_at.insert(actor_guid, now);
        self.actor_party_skip_follow_once.insert(actor_guid);
        Some(target_guid)
    }

    pub(crate) fn actor_has_wanted(&self, actor_guid: i32, now: Instant) -> bool {
        self.actor_wanted_until
            .get(&actor_guid)
            .is_some_and(|until| now < *until)
            || self
                .actor_additive_effect_type_value(actor_guid, EFFECT_TYPE_WANTED, 0)
                .is_some_and(|value| value.is_finite() && value > 0.0)
    }

    pub(crate) fn actor_has_guard_suspicious_action(&self, actor_guid: i32) -> bool {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return false;
        };
        let target_guid = actor
            .action_attack
            .map(|action| action.target_guid)
            .or_else(|| {
                actor
                    .action_cast
                    .and_then(|action| (action.target_guid != 0).then_some(action.target_guid))
            });
        let Some(target_guid) = target_guid else {
            return false;
        };
        self.world_state.actor(target_guid).is_some()
            || self.world_state.players.contains_key(&target_guid)
    }

    pub(crate) fn guard_wanted_candidate(&mut self, actor_guid: i32, now: Instant) -> bool {
        if self.actor_has_wanted(actor_guid, now) {
            return true;
        }
        if !self.actor_has_guard_suspicious_action(actor_guid) {
            return false;
        }
        // The wanted-target scan adds ef_wanted for 120 seconds when it observes
        // one of the hostile actor actions before selecting the offender.
        self.actor_wanted_until
            .insert(actor_guid, now + WANTED_DURATION);
        true
    }

    pub fn acquire_idle_enemy_targets(
        &mut self,
        current_player_guid: i32,
        current_player_position: [f32; 3],
        collision: Option<&crate::WorldCollisionMesh>,
        swinging_actors: &BTreeSet<i32>,
        discipline_casting_actors: &BTreeSet<i32>,
        now: Instant,
    ) -> (Vec<ActorTargetAcquireReport>, ScriptEffects) {
        self.actor_wanted_until.retain(|_, until| now < *until);
        let player_side_guids = self.player_side_combat_guids(current_player_guid);
        let mut search_candidate_guids = player_side_guids.clone();
        search_candidate_guids.extend(self.actor_ai_profiles.keys().copied());
        search_candidate_guids.sort_unstable();
        search_candidate_guids.dedup();
        let player_side_set = player_side_guids.iter().copied().collect::<BTreeSet<_>>();
        let actor_guids = self
            .world_state
            .actors
            .values()
            .filter(|actor| !player_side_set.contains(&actor.guid))
            .filter(|actor| actor.target_guid.is_none() && actor.action_attack.is_none())
            .filter(|actor| self.actor_ai_profiles.contains_key(&actor.guid))
            .map(|actor| actor.guid)
            .collect::<Vec<_>>();
        let mut reports = Vec::new();
        let mut effects = ScriptEffects::default();
        for actor_guid in actor_guids {
            if !self.ai_dispatch_update_allowed_in_world(actor_guid, collision) {
                continue;
            }
            let Some(profile) = self.actor_ai_profiles.get(&actor_guid).cloned() else {
                continue;
            };
            if profile.search_style > 1 {
                continue;
            }
            let current_mode = self
                .world_state
                .actor(actor_guid)
                .and_then(|actor| actor.ai_mode_raw)
                .unwrap_or(profile.initial_mode_raw);
            if current_mode != AI_MODE_RAW_ENEMYSEARCH {
                continue;
            }
            if self
                .actor_next_search_at
                .get(&actor_guid)
                .is_some_and(|next| now < *next)
            {
                continue;
            }
            if !self.enemy_search_enabled(profile.search_style) {
                self.actor_next_search_at
                    .insert(actor_guid, now + ENEMY_SEARCH_DISABLED_INTERVAL);
                continue;
            }
            self.actor_next_search_at
                .insert(actor_guid, now + ENEMY_SEARCH_INTERVAL);
            // One there to be talked to neither looks for anyone nor goes anywhere.
            if self
                .world_state
                .actor(actor_guid)
                .is_some_and(|actor| actor.flags & THING_AF_TALKTO != 0)
            {
                continue;
            }
            let Some(actor_position) = self.actor_position(actor_guid) else {
                continue;
            };
            // One sent somewhere by a script looks around on the way as well.
            let permission = self.actor_permission_on_errand(actor_guid);
            let search_distance = if profile.search_distance.is_finite()
                && permission != ActorActionPermission::Blocked
            {
                profile.search_distance.max(0.0)
            } else {
                0.0
            };
            let mut target = None::<(i32, f32)>;
            for &target_guid in &search_candidate_guids {
                if target_guid == actor_guid || search_distance <= 0.0 {
                    continue;
                }
                let candidate = (|| {
                    if self.enemy_search_candidate_excluded(
                        actor_guid,
                        target_guid,
                        profile.team,
                        swinging_actors,
                        discipline_casting_actors,
                    ) {
                        return None;
                    }
                    if profile.search_style == 1 && !self.guard_wanted_candidate(target_guid, now) {
                        return None;
                    }
                    let target = self.npc_target_candidate(
                        target_guid,
                        actor_position,
                        current_player_guid,
                        current_player_position,
                    )?;
                    if !target.distance.is_finite() || target.distance > search_distance {
                        return None;
                    }
                    if collision.is_some_and(|collision| {
                        !self.actor_in_sight(
                            actor_guid,
                            actor_position,
                            target_guid,
                            target.position,
                            collision,
                        )
                    }) {
                        return None;
                    }
                    Some((target_guid, target.distance))
                })();
                if let Some(candidate) = candidate
                    && target.is_none_or(|current| {
                        candidate
                            .1
                            .total_cmp(&current.1)
                            .then_with(|| candidate.0.cmp(&current.0))
                            .is_lt()
                    })
                {
                    target = Some(candidate);
                }
            }
            let Some((target_guid, distance)) = target else {
                let turned = self.send_actor_home(actor_guid, profile.walk_speed, collision, now);
                effects.render_updates.extend(turned);
                continue;
            };
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                    actor_guid,
                    target_guid,
                });
            // Whatever walk it was on is over.
            self.halt_actor_walk(actor_guid);
            let old_mode = self
                .world_state
                .actor(actor_guid)
                .and_then(|actor| actor.ai_mode_raw);
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                    actor_guid,
                    old_mode,
                    new_mode: AI_MODE_RAW_ENEMY,
                });
            self.seed_actor_target(actor_guid, target_guid);
            self.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_ENEMY));
            effects.new_world_commands += 2;
            if permission == ActorActionPermission::Unstill {
                self.dispatch_actor_unstill(actor_guid, &mut effects, 0);
            }
            self.note_enemy_noticed(actor_guid, profile.search_style == 1);
            reports.push(ActorTargetAcquireReport {
                actor_guid,
                target_guid,
                distance,
                search_distance,
                search_style: profile.search_style,
            });
        }
        (reports, effects)
    }

    /// Where an actor belongs and how it stands there: as it was first put in the scene.
    fn actor_home(&self, actor_guid: i32) -> Option<([f32; 3], [f32; 3])> {
        if let Some(&place) = self.first_places.get(&actor_guid) {
            let angles = re_scene::animation::mat34_euler_degrees(place);
            return Some(([place[9], place[10], place[11]], angles));
        }
        self.scene_places.get(&actor_guid).copied()
    }

    /// Has an actor with no one to fight walk back to its place, whatever walk it is on, or
    /// turn the way it stood if it is there.
    fn send_actor_home(
        &mut self,
        actor_guid: i32,
        walk_speed: f32,
        collision: Option<&crate::WorldCollisionMesh>,
        now: Instant,
    ) -> Option<ScriptRenderUpdate> {
        let actor = self.world_state.actor(actor_guid)?;
        if actor.flags & THING_AF_AINORETURNHOME != 0 {
            return None;
        }
        let held = actor.restrained || actor.stopped_action || actor.flags & THING_AF_STAKED != 0;
        let (home, angles) = self.actor_home(actor_guid)?;
        let radius = self.actor_collision_radius(actor_guid);
        if collision.is_some_and(|collision| collision.walker_floor(home, radius).is_none()) {
            return None;
        }
        let from = self.actor_position(actor_guid)?;
        if glam::Vec3::from_array(home).distance(from.into()) <= HOME_REACH {
            if self.thing_orientation(actor_guid) == Some(angles) {
                return None;
            }
            if let Some((session_index, ..)) = self.thing_render_position(actor_guid) {
                return self.set_orientation_render_update(session_index, actor_guid, angles);
            }
            self.seed_thing_orientation(actor_guid, angles);
            return Some(ScriptRenderUpdate::DynamicModelSetOrientation {
                thing_guid: actor_guid,
                to: angles,
            });
        }
        if held
            || self.actor_is_busy(actor_guid, now)
            || self.feed_bites.contains_key(&actor_guid)
            || self.actor_effect_action_disabled.contains(&actor_guid)
        {
            return None;
        }
        let goal = self.walk_order_goal(actor_guid, home, collision)?;
        if let Some(actor) = self.world_state.actors.get_mut(&actor_guid) {
            actor.send_to_pos = None;
        }
        let speed = walk_speed * self.actor_move_speed_multiplier(actor_guid);
        let turned = self.start_actor_send_to_pos_render_update(0, actor_guid, goal, speed);
        self.homeward.insert(actor_guid);
        turned
    }

    /// Notes that an actor struck at its target.
    pub fn note_actor_struck(&mut self, actor_guid: i32) {
        if let Some(actor) = self.world_state.actors.get_mut(&actor_guid) {
            actor.has_struck = true;
        }
    }

    /// Whether an actor has had its target for a good while without ever striking.
    fn target_is_out_of_reach(&self, actor_guid: i32, now: Instant) -> bool {
        self.world_state.actor(actor_guid).is_some_and(|actor| {
            !actor.has_struck
                && actor
                    .target_since
                    .is_some_and(|since| now > since + UNSTRUCK_TARGET_TIME)
        })
    }

    pub fn ai_attack_mode(&mut self, actor_guid: i32) -> i32 {
        let attack_alt_probability = self
            .actor_ai_profiles
            .get(&actor_guid)
            .map(|profile| profile.attack_alt_probability)
            .unwrap_or(0.0);
        if attack_alt_probability.is_finite()
            && attack_alt_probability > 0.0
            && self.game_random.next_unit() < attack_alt_probability.clamp(0.0, 1.0)
        {
            1
        } else {
            0
        }
    }

    pub fn advance_npc_chase(
        &mut self,
        player_guid: i32,
        player_position: [f32; 3],
        dt: f32,
        pending_attack_actors: &BTreeSet<i32>,
        discipline_casting_actors: &BTreeSet<i32>,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> ChaseTick {
        let now = re_core::clock::now();
        // Whoever has found a target on the way home is after that one now.
        for actor_guid in self.homeward.clone() {
            if self
                .world_state
                .actor(actor_guid)
                .is_some_and(|actor| actor.target_guid.is_some())
            {
                self.homeward.remove(&actor_guid);
                self.cancel_actor_move_animation(actor_guid);
            }
        }
        // A script that sends an enemy off in the middle of a fight does not hold it for long.
        let sent_away = self.world_state.actors.values().filter(|actor| {
            actor.send_to_pos.is_some()
                && actor.target_guid.is_some()
                && matches!(
                    actor.ai_mode_raw,
                    Some(AI_MODE_RAW_ENEMY | AI_MODE_RAW_GUARD)
                )
        });
        for actor_guid in sent_away.map(|actor| actor.guid).collect::<Vec<_>>() {
            if self.ai_dispatch_update_allowed_in_world(actor_guid, collision) {
                self.cancel_actor_move_animation(actor_guid);
            }
        }
        let actor_guids = self
            .world_state
            .actors
            .values()
            .filter(|actor| {
                actor.guid != 0
                    && actor.target_guid.is_some()
                    && runtime_actor_alive_for_combat(actor)
            })
            .filter(|actor| {
                matches!(
                    actor.ai_mode_raw,
                    Some(AI_MODE_RAW_ENEMY | AI_MODE_RAW_GUARD | AI_MODE_RAW_PET)
                )
            })
            .filter(|actor| !self.has_active_actor_move_animation(actor.guid))
            .filter(|actor| !pending_attack_actors.contains(&actor.guid))
            .filter(|actor| self.actor_ai_profiles.contains_key(&actor.guid))
            .map(|actor| actor.guid)
            .collect::<Vec<_>>();
        let active_actor_guids = actor_guids.iter().copied().collect::<BTreeSet<_>>();
        self.actor_enemy_move_destinations
            .retain(|actor_guid, _| active_actor_guids.contains(actor_guid));
        self.actor_next_enemy_move_at
            .retain(|actor_guid, _| active_actor_guids.contains(actor_guid));
        self.actor_guard_return_mode
            .retain(|actor_guid, _| active_actor_guids.contains(actor_guid));
        self.actor_guard_until
            .retain(|actor_guid, _| active_actor_guids.contains(actor_guid));
        self.actor_next_guard_update_at
            .retain(|actor_guid, _| active_actor_guids.contains(actor_guid));
        self.actor_guard_move_destinations
            .retain(|actor_guid, _| active_actor_guids.contains(actor_guid));
        self.actor_next_guard_move_at
            .retain(|actor_guid, _| active_actor_guids.contains(actor_guid));
        let mut updates = Vec::new();
        let mut moving_actors = BTreeSet::new();
        let mut running_actors = BTreeSet::new();
        for actor_guid in actor_guids {
            let Some(actor) = self.world_state.actor(actor_guid) else {
                continue;
            };
            let Some(target_guid) = actor.target_guid else {
                continue;
            };
            let Some(ai_profile) = self.actor_ai_profiles.get(&actor_guid).cloned() else {
                continue;
            };
            let current_mode = actor.ai_mode_raw.unwrap_or(ai_profile.initial_mode_raw);
            // AI state decisions are independent from the render model lookup.
            // Keep the state/target/timer portion running even when there is no
            // bound render session; only the actual translation below requires
            // render indices.
            let Some(actor_position) = self.actor_position(actor_guid) else {
                continue;
            };
            let mut dispatch_allowed =
                self.ai_dispatch_update_allowed_in_world(actor_guid, collision);
            if dispatch_allowed {
                if let Some(recovery_deadline) = self
                    .actor_action_recovery_deadlines
                    .get(&actor_guid)
                    .copied()
                    .filter(|deadline| now < *deadline)
                {
                    // Enemy and guard updates copy the actor's action-recovery time into
                    // the shared AiState deadline when a combat decision reaches the
                    // action-recovery gate.
                    self.set_ai_update_deadline(actor_guid, recovery_deadline);
                    dispatch_allowed = false;
                }
            }
            if dispatch_allowed
                && self.actor_action_permission(actor_guid) == ActorActionPermission::Blocked
            {
                dispatch_allowed = false;
            }
            let target = self.npc_target_candidate(
                target_guid,
                actor_position,
                player_guid,
                player_position,
            );
            if discipline_casting_actors.contains(&actor_guid) {
                self.actor_enemy_move_destinations.remove(&actor_guid);
                continue;
            }
            if target.is_none() && current_mode == AI_MODE_RAW_GUARD {
                if !dispatch_allowed {
                    continue;
                }
                let return_mode = self
                    .actor_guard_return_mode
                    .remove(&actor_guid)
                    .unwrap_or(ai_profile.initial_mode_raw);
                self.world_state
                    .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                        actor_guid,
                        target_guid: 0,
                    });
                self.world_state
                    .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                        actor_guid,
                        old_mode: Some(AI_MODE_RAW_GUARD),
                        new_mode: return_mode,
                    });
                self.seed_actor_target(actor_guid, 0);
                self.seed_actor_ai_mode(actor_guid, Some(return_mode));
                self.actor_guard_until.remove(&actor_guid);
                self.actor_next_guard_update_at.remove(&actor_guid);
                self.actor_guard_move_destinations.remove(&actor_guid);
                self.actor_next_guard_move_at.remove(&actor_guid);
                self.actor_guard_move_running.remove(&actor_guid);
                self.actor_nav_paths.remove(&actor_guid);
                continue;
            }
            let Some(target) = target else {
                continue;
            };
            let target_position = target.position;
            let target_visible = self.actor_can_perceive_target(
                actor_guid,
                target_guid,
                pending_attack_actors.contains(&target_guid),
                discipline_casting_actors.contains(&target_guid),
            ) && !collision.is_some_and(|collision| {
                !self.actor_in_sight(
                    actor_guid,
                    actor_position,
                    target_guid,
                    target_position,
                    collision,
                )
            });

            if dispatch_allowed && current_mode == AI_MODE_RAW_ENEMY && !target_visible {
                self.world_state
                    .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                        actor_guid,
                        old_mode: Some(AI_MODE_RAW_ENEMY),
                        new_mode: AI_MODE_RAW_GUARD,
                    });
                self.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_GUARD));
                self.actor_guard_return_mode
                    .entry(actor_guid)
                    .or_insert(ai_profile.initial_mode_raw);
                self.actor_guard_until
                    .insert(actor_guid, now + Duration::from_millis(10_000));
                // The enemy update writes deadline = now+1000 before validating the
                // saved target. On a failed target check it switches to GUARD and
                // returns immediately, so the new mode inherits that same one-second
                // deadline and no guard movement order is issued in this tick.
                self.actor_next_guard_update_at
                    .insert(actor_guid, now + Duration::from_millis(1000));
                self.actor_guard_move_destinations.remove(&actor_guid);
                self.actor_next_guard_move_at.remove(&actor_guid);
                self.actor_guard_move_running.remove(&actor_guid);
                self.actor_enemy_move_destinations.remove(&actor_guid);
                self.actor_next_enemy_move_at.remove(&actor_guid);
                self.actor_nav_paths.remove(&actor_guid);
                continue;
            }

            let guard_mode = self
                .world_state
                .actor(actor_guid)
                .and_then(|actor| actor.ai_mode_raw)
                == Some(AI_MODE_RAW_GUARD);
            if guard_mode {
                let decision_due = dispatch_allowed
                    && self
                        .actor_next_guard_update_at
                        .get(&actor_guid)
                        .is_none_or(|next| now >= *next);
                if decision_due {
                    self.actor_next_guard_update_at
                        .insert(actor_guid, now + Duration::from_millis(250));
                    let expired = self
                        .actor_guard_until
                        .get(&actor_guid)
                        .is_none_or(|until| now >= *until);
                    if expired {
                        let return_mode = self
                            .actor_guard_return_mode
                            .remove(&actor_guid)
                            .unwrap_or(ai_profile.initial_mode_raw);
                        self.world_state.apply_command(
                            &crate::RuntimeWorldCommand::ActorSetTarget {
                                actor_guid,
                                target_guid: 0,
                            },
                        );
                        self.world_state.apply_command(
                            &crate::RuntimeWorldCommand::ActorSetAiMode {
                                actor_guid,
                                old_mode: Some(AI_MODE_RAW_GUARD),
                                new_mode: return_mode,
                            },
                        );
                        self.seed_actor_target(actor_guid, 0);
                        self.seed_actor_ai_mode(actor_guid, Some(return_mode));
                        self.set_ai_update_deadline(actor_guid, now);
                        self.actor_guard_until.remove(&actor_guid);
                        self.actor_next_guard_update_at.remove(&actor_guid);
                        self.actor_guard_move_destinations.remove(&actor_guid);
                        self.actor_next_guard_move_at.remove(&actor_guid);
                        self.actor_guard_move_running.remove(&actor_guid);
                        self.actor_nav_paths.remove(&actor_guid);
                        continue;
                    }

                    let attack_profile = self.actor_attack_profile(
                        actor_guid,
                        None,
                        NPC_ATTACK_DAMAGE,
                        NPC_ATTACK_RANGE,
                        NPC_ATTACK_COOLDOWN,
                    );
                    let attack_range = attack_profile.range_far.unwrap_or(attack_profile.range);
                    let in_range = self.actor_collision_shapes_overlap_within_range(
                        actor_guid,
                        actor_position,
                        target_guid,
                        target_position,
                        attack_range,
                    );
                    // A target out of sight is still gone after, to where it is, until the
                    // guard gives up.
                    if target_visible && in_range {
                        self.world_state.apply_command(
                            &crate::RuntimeWorldCommand::ActorSetAiMode {
                                actor_guid,
                                old_mode: Some(AI_MODE_RAW_GUARD),
                                new_mode: AI_MODE_RAW_ENEMY,
                            },
                        );
                        self.seed_actor_ai_mode(actor_guid, Some(AI_MODE_RAW_ENEMY));
                        self.actor_next_enemy_move_at
                            .insert(actor_guid, now + Duration::from_millis(250));
                        self.actor_guard_return_mode.remove(&actor_guid);
                        self.actor_guard_until.remove(&actor_guid);
                        self.actor_next_guard_update_at.remove(&actor_guid);
                        self.actor_guard_move_destinations.remove(&actor_guid);
                        self.actor_next_guard_move_at.remove(&actor_guid);
                        self.actor_guard_move_running.remove(&actor_guid);
                        self.actor_nav_paths.remove(&actor_guid);
                        continue;
                    }
                }

                let clearance = self
                    .actor_body_planar_clearance(
                        actor_guid,
                        actor_position,
                        target_guid,
                        target_position,
                    )
                    .unwrap_or_else(|| interaction_distance(actor_position, target_position));
                if clearance < 10.0 {
                    continue;
                }
                if dispatch_allowed
                    && self
                        .actor_next_guard_move_at
                        .get(&actor_guid)
                        .is_none_or(|next| now >= *next)
                {
                    self.actor_guard_move_destinations
                        .insert(actor_guid, target_position);
                    let run = ai_profile.move_flags & 1 != 0
                        || glam::Vec3::from_array(target_position)
                            .distance(glam::Vec3::from_array(actor_position))
                            >= 300.0;
                    if run {
                        self.actor_guard_move_running.insert(actor_guid);
                    } else {
                        self.actor_guard_move_running.remove(&actor_guid);
                    }
                    self.actor_next_guard_move_at
                        .insert(actor_guid, now + Duration::from_millis(500));
                    // The guard update has a single AiState update timer. Issuing the
                    // movement order overwrites the usual 250ms deadline with now+500ms, so
                    // guard validation must not run again halfway through that movement
                    // interval.
                    self.actor_next_guard_update_at
                        .insert(actor_guid, now + Duration::from_millis(500));
                }
                let Some(destination) =
                    self.actor_guard_move_destinations.get(&actor_guid).copied()
                else {
                    continue;
                };
                let Some((session_index, thing_handle, thing_index, render_actor_position)) =
                    self.actor_render_position(actor_guid)
                else {
                    continue;
                };
                let actor_position = render_actor_position;
                let delta =
                    glam::Vec3::from_array(destination) - glam::Vec3::from_array(actor_position);
                let planar_distance = glam::Vec2::new(delta.x, delta.y).length();
                if !planar_distance.is_finite() || planar_distance <= NPC_NAV_WAYPOINT_REACHED {
                    continue;
                }
                let run = self.actor_guard_move_running.contains(&actor_guid);
                let base_speed = if run {
                    ai_profile.run_speed
                } else {
                    ai_profile.walk_speed
                };
                let speed = base_speed * self.actor_move_speed_multiplier(actor_guid);
                let step = (speed.max(0.0) * dt.clamp(0.0, 0.05)).min(planar_distance);
                if !step.is_finite() || step <= 0.0001 {
                    continue;
                }
                let scale = step / planar_distance;
                let desired_to = [
                    actor_position[0] + delta.x * scale,
                    actor_position[1] + delta.y * scale,
                    actor_position[2],
                ];
                let to = self.resolve_actor_ground_move(
                    actor_guid,
                    actor_position,
                    desired_to,
                    destination,
                    collision,
                );
                if interaction_distance(actor_position, to) <= 0.0001 {
                    continue;
                }
                if let Some(orientation) = look_at_orientation_from_positions(actor_position, to) {
                    let key = (session_index, thing_handle);
                    let from_orientation = self
                        .render_orientations
                        .get(&key)
                        .copied()
                        .or_else(|| {
                            self.sessions
                                .get(session_index)
                                .and_then(|session| session.frame_aux_vectors.get(&thing_handle))
                                .and_then(|orientations| orientations.first().copied())
                        })
                        .unwrap_or([0.0; 3]);
                    let rotation_degrees = [
                        angle_delta_degrees(from_orientation[0], orientation[0]),
                        angle_delta_degrees(from_orientation[1], orientation[1]),
                        angle_delta_degrees(from_orientation[2], orientation[2]),
                    ];
                    self.render_orientations.insert(key, orientation);
                    self.seed_thing_orientation(actor_guid, orientation);
                    if rotation_degrees.iter().any(|value| value.abs() > 0.0001) {
                        updates.push(ScriptRenderUpdate::RotatePivot {
                            thing_index,
                            thing_handle,
                            pivot: actor_position,
                            rotation_degrees,
                        });
                    }
                }
                moving_actors.insert(actor_guid);
                if run {
                    running_actors.insert(actor_guid);
                }
                self.render_positions
                    .insert((session_index, thing_handle), to);
                self.seed_thing_position(actor_guid, to);
                updates.push(ScriptRenderUpdate::Translate {
                    thing_index,
                    thing_handle,
                    from: actor_position,
                    to,
                });
                continue;
            }

            let decision_due = dispatch_allowed
                && self
                    .actor_next_enemy_move_at
                    .get(&actor_guid)
                    .is_none_or(|next| now >= *next);
            if decision_due
                && current_mode == AI_MODE_RAW_ENEMY
                && self.target_is_out_of_reach(actor_guid, now)
            {
                // It looks around for the nearest one anew, and stays on its way meanwhile.
                self.world_state
                    .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                        actor_guid,
                        target_guid: 0,
                    });
                self.world_state
                    .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                        actor_guid,
                        old_mode: Some(AI_MODE_RAW_ENEMY),
                        new_mode: ai_profile.initial_mode_raw,
                    });
                self.seed_actor_target(actor_guid, 0);
                self.seed_actor_ai_mode(actor_guid, Some(ai_profile.initial_mode_raw));
                self.set_ai_update_deadline(actor_guid, now);
            } else if decision_due {
                let actor_radius = self
                    .world_state
                    .thing(actor_guid)
                    .map(|thing| f32::from_bits(thing.collide_radius_bits))
                    .filter(|radius| radius.is_finite() && *radius >= 0.0)
                    .unwrap_or(0.0);
                let target_radius = self
                    .world_state
                    .thing(target_guid)
                    .map(|thing| f32::from_bits(thing.collide_radius_bits))
                    .filter(|radius| radius.is_finite() && *radius >= 0.0)
                    .unwrap_or(0.0);
                let destination = self.game_random.with_mut(|random| {
                    enemy_reposition_destination(
                        actor_position,
                        target_position,
                        actor_radius,
                        target_radius,
                        ai_profile.move_distance,
                        random,
                    )
                });
                // An order that cannot be followed leaves the enemy to the walk it is on.
                let destination = destination.and_then(|destination| {
                    self.walk_order_goal(actor_guid, destination, collision)
                });
                if let Some(destination) = destination {
                    self.actor_enemy_move_destinations
                        .insert(actor_guid, destination);
                    if self.next_game_random_unit() < TAUNT_CHANCE {
                        self.actor_moments.push((actor_guid, ActorMoment::Taunt));
                    }
                }
                self.actor_next_enemy_move_at.insert(
                    actor_guid,
                    now + Duration::from_millis(ai_profile.move_rate_ms.max(0) as u64),
                );
            }

            let side_step = self.side_step_goal(actor_guid, target_guid);
            let order = self.actor_enemy_move_destinations.get(&actor_guid);
            let Some(destination) = side_step.or(order.copied()) else {
                continue;
            };
            let Some((session_index, thing_handle, thing_index, render_actor_position)) =
                self.actor_render_position(actor_guid)
            else {
                continue;
            };
            let actor_position = render_actor_position;
            let delta =
                glam::Vec3::from_array(destination) - glam::Vec3::from_array(actor_position);
            let planar_distance = glam::Vec2::new(delta.x, delta.y).length();
            if !planar_distance.is_finite() || planar_distance <= 1.0 {
                self.shot_side_steps.remove(&actor_guid);
                self.actor_enemy_move_destinations.remove(&actor_guid);
                self.actor_nav_paths.remove(&actor_guid);
                continue;
            }
            let run = side_step.is_none() && ai_profile.move_flags & 1 != 0;
            let base_speed = if run {
                ai_profile.run_speed
            } else {
                ai_profile.walk_speed
            };
            let speed = base_speed * self.actor_move_speed_multiplier(actor_guid);
            let step = (speed.max(0.0) * dt.clamp(0.0, 0.05)).min(planar_distance);
            if !step.is_finite() || step <= 0.0001 {
                continue;
            }
            let scale = step / planar_distance;
            let desired_to = [
                actor_position[0] + delta.x * scale,
                actor_position[1] + delta.y * scale,
                actor_position[2],
            ];
            let to = self.resolve_actor_ground_move(
                actor_guid,
                actor_position,
                desired_to,
                destination,
                collision,
            );
            if interaction_distance(actor_position, to) <= 0.0001 {
                continue;
            }
            if let Some(orientation) = look_at_orientation_from_positions(actor_position, to) {
                let key = (session_index, thing_handle);
                let from_orientation = self
                    .render_orientations
                    .get(&key)
                    .copied()
                    .or_else(|| {
                        self.sessions
                            .get(session_index)
                            .and_then(|session| session.frame_aux_vectors.get(&thing_handle))
                            .and_then(|orientations| orientations.first().copied())
                    })
                    .unwrap_or([0.0; 3]);
                let rotation_degrees = [
                    angle_delta_degrees(from_orientation[0], orientation[0]),
                    angle_delta_degrees(from_orientation[1], orientation[1]),
                    angle_delta_degrees(from_orientation[2], orientation[2]),
                ];
                self.render_orientations.insert(key, orientation);
                self.seed_thing_orientation(actor_guid, orientation);
                if rotation_degrees.iter().any(|value| value.abs() > 0.0001) {
                    updates.push(ScriptRenderUpdate::RotatePivot {
                        thing_index,
                        thing_handle,
                        pivot: actor_position,
                        rotation_degrees,
                    });
                }
            }
            moving_actors.insert(actor_guid);
            if run {
                running_actors.insert(actor_guid);
            }
            self.render_positions
                .insert((session_index, thing_handle), to);
            self.seed_thing_position(actor_guid, to);
            updates.push(ScriptRenderUpdate::Translate {
                thing_index,
                thing_handle,
                from: actor_position,
                to,
            });
        }
        let previous = std::mem::take(&mut self.npc_chase_locomotion);
        let motion_updates =
            self.sync_npc_chase_locomotion(&previous, &moving_actors, &running_actors);
        self.npc_chase_locomotion = moving_actors;
        ChaseTick {
            render_updates: updates,
            motion_updates,
        }
    }

    pub(crate) fn sync_npc_chase_locomotion(
        &mut self,
        previous: &BTreeSet<i32>,
        moving: &BTreeSet<i32>,
        running: &BTreeSet<i32>,
    ) -> Vec<ActorMotionUpdate> {
        let mut updates = Vec::new();
        for &actor_guid in moving {
            let desired_mode = if running.contains(&actor_guid) {
                MOTION_RUN
            } else {
                walk_motion_mode(self.actor_move_speed_multiplier(actor_guid))
            };
            let current_mode = self
                .world_state
                .thing(actor_guid)
                .and_then(|thing| thing.motion)
                .map(|motion| motion.motion_set_mode);
            if current_mode == Some(desired_mode) {
                continue;
            }
            if self.play_actor_motion_set_mode(actor_guid, desired_mode, true, 1.0) {
                updates.push(ActorMotionUpdate {
                    actor_guid,
                    motion_mode: desired_mode,
                    speed: 1.0,
                });
            }
        }
        for &actor_guid in previous.difference(moving) {
            let current_mode = self
                .world_state
                .thing(actor_guid)
                .and_then(|thing| thing.motion)
                .map(|motion| motion.motion_set_mode);
            if !matches!(current_mode, Some(MOTION_WALK | MOTION_LIMP | MOTION_RUN)) {
                continue;
            }
            if self.play_actor_motion_set_mode(actor_guid, MOTION_STAND, true, 1.0) {
                updates.push(ActorMotionUpdate {
                    actor_guid,
                    motion_mode: MOTION_STAND,
                    speed: 1.0,
                });
            }
        }
        updates
    }

    pub fn advance_party_chase(
        &mut self,
        current_player_guid: i32,
        _current_player_position: [f32; 3],
        dt: f32,
        pending_attack_actors: &BTreeSet<i32>,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> ChaseTick {
        let actor_guids = self.party_chase_actor_guids(current_player_guid, pending_attack_actors);
        let mut updates = Vec::new();
        let mut moving_actors = BTreeSet::new();
        let mut running_actors = BTreeSet::new();
        self.actor_attack_approach_running
            .retain(|actor_guid, _| actor_guids.contains(actor_guid));
        for actor_guid in actor_guids {
            let Some(actor) = self.world_state.actor(actor_guid) else {
                continue;
            };
            let Some(action) = actor.action_attack else {
                continue;
            };
            let target_guid = action.target_guid;
            if target_guid == 0 || self.world_state.players.contains_key(&target_guid) {
                continue;
            }
            let Some((session_index, thing_handle, thing_index, actor_position)) =
                self.actor_render_position(actor_guid)
            else {
                continue;
            };
            let Some(target) = self.actor_target_for_guid(target_guid, actor_position) else {
                continue;
            };
            let attack_profile = self.actor_attack_profile(
                actor_guid,
                player_requested_weapon_attack_mode(action.attack_mode),
                PLAYER_ATTACK_DAMAGE,
                PLAYER_ATTACK_RANGE,
                PLAYER_ATTACK_COOLDOWN,
            );
            let side_step = self.side_step_goal(actor_guid, target_guid);
            let run = match self.actor_attack_approach_running.get(&actor_guid).copied() {
                _ if side_step.is_some() => false,
                Some((saved_target_guid, run)) if saved_target_guid == target_guid => run,
                _ => {
                    let run = attack_approach_uses_run(actor_position, target.position);
                    self.actor_attack_approach_running
                        .insert(actor_guid, (target_guid, run));
                    run
                }
            };
            let base_speed = self
                .actor_ai_profiles
                .get(&actor_guid)
                .map(|profile| {
                    if run {
                        profile.run_speed
                    } else {
                        profile.walk_speed
                    }
                })
                .filter(|speed| speed.is_finite() && *speed > 0.0)
                .unwrap_or(NPC_CHASE_SPEED);
            let speed = base_speed * self.actor_move_speed_multiplier(actor_guid);
            let goal = side_step.unwrap_or(target.position);
            let reach = if side_step.is_some() {
                1.0
            } else {
                attack_profile.range
            };
            if side_step.is_some() && interaction_distance(actor_position, goal) <= reach {
                self.shot_side_steps.remove(&actor_guid);
                continue;
            }
            let Some(desired_to) =
                actor_attack_approach_destination(actor_position, goal, reach, speed, dt)
            else {
                continue;
            };
            let to = self.resolve_actor_ground_move(
                actor_guid,
                actor_position,
                desired_to,
                goal,
                collision,
            );
            if interaction_distance(actor_position, to) <= 0.0001 {
                continue;
            }
            if let Some(orientation) = look_at_orientation_from_positions(actor_position, to) {
                let key = (session_index, thing_handle);
                let from_orientation = self
                    .render_orientations
                    .get(&key)
                    .copied()
                    .or_else(|| {
                        self.sessions
                            .get(session_index)
                            .and_then(|session| session.frame_aux_vectors.get(&thing_handle))
                            .and_then(|orientations| orientations.first().copied())
                    })
                    .unwrap_or([0.0; 3]);
                let rotation_degrees = [
                    angle_delta_degrees(from_orientation[0], orientation[0]),
                    angle_delta_degrees(from_orientation[1], orientation[1]),
                    angle_delta_degrees(from_orientation[2], orientation[2]),
                ];
                self.render_orientations.insert(key, orientation);
                self.seed_thing_orientation(actor_guid, orientation);
                if rotation_degrees.iter().any(|value| value.abs() > 0.0001) {
                    updates.push(ScriptRenderUpdate::RotatePivot {
                        thing_index,
                        thing_handle,
                        pivot: actor_position,
                        rotation_degrees,
                    });
                }
            }
            moving_actors.insert(actor_guid);
            if run {
                running_actors.insert(actor_guid);
            }
            self.render_positions
                .insert((session_index, thing_handle), to);
            self.seed_thing_position(actor_guid, to);
            updates.push(ScriptRenderUpdate::Translate {
                thing_index,
                thing_handle,
                from: actor_position,
                to,
            });
        }
        let previous = std::mem::take(&mut self.party_chase_locomotion);
        let motion_updates =
            self.sync_npc_chase_locomotion(&previous, &moving_actors, &running_actors);
        self.party_chase_locomotion = moving_actors;
        ChaseTick {
            render_updates: updates,
            motion_updates,
        }
    }

    pub(crate) fn sync_chase_locomotion(
        &mut self,
        previous: &BTreeSet<i32>,
        moving: &BTreeSet<i32>,
    ) -> Vec<ActorMotionUpdate> {
        let mut updates = Vec::new();
        for &actor_guid in moving {
            let desired_mode = walk_motion_mode(self.actor_move_speed_multiplier(actor_guid));
            let current_mode = self
                .world_state
                .thing(actor_guid)
                .and_then(|thing| thing.motion)
                .map(|motion| motion.motion_set_mode);
            if current_mode == Some(desired_mode) {
                continue;
            }
            if self.play_actor_motion_set_mode(actor_guid, desired_mode, true, 1.0) {
                updates.push(ActorMotionUpdate {
                    actor_guid,
                    motion_mode: desired_mode,
                    speed: 1.0,
                });
            }
        }
        for &actor_guid in previous.difference(moving) {
            let current_mode = self
                .world_state
                .thing(actor_guid)
                .and_then(|thing| thing.motion)
                .map(|motion| motion.motion_set_mode);
            if !matches!(current_mode, Some(MOTION_WALK | MOTION_LIMP)) {
                continue;
            }
            if self.play_actor_motion_set_mode(actor_guid, MOTION_STAND, true, 1.0) {
                updates.push(ActorMotionUpdate {
                    actor_guid,
                    motion_mode: MOTION_STAND,
                    speed: 1.0,
                });
            }
        }
        updates
    }

    pub(crate) fn party_chase_actor_guids(
        &self,
        current_player_guid: i32,
        pending_attack_actors: &BTreeSet<i32>,
    ) -> Vec<i32> {
        self.player_side_combat_guids(current_player_guid)
            .into_iter()
            .filter(|actor_guid| *actor_guid != current_player_guid)
            .filter(|actor_guid| !pending_attack_actors.contains(actor_guid))
            .filter(|actor_guid| !self.has_active_actor_move_animation(*actor_guid))
            .filter(|actor_guid| {
                self.world_state.actor(*actor_guid).is_some_and(|actor| {
                    actor.action_attack.is_some() && self.actor_can_perform_action(actor)
                })
            })
            .collect()
    }

    /// How a wound its victim lives through sets it against whoever dealt it. Beyond the
    /// reaction to any hostile act, a wound heavy for the health that is left makes the victim
    /// drop the foe it was fighting and turn on the attacker.
    pub fn react_to_damage(
        &mut self,
        actor_guid: i32,
        attacker_guid: i32,
        damage: f32,
        effects: &mut ScriptEffects,
    ) {
        let party_member = self.world_state.players.contains_key(&actor_guid);
        if !party_member && !self.enemy_combat_enabled() {
            return;
        }
        let Some(attacker_guid) = self.hostile_act_source(actor_guid, attacker_guid) else {
            return;
        };
        let Some(initial_mode) = self
            .actor_ai_profiles
            .get(&actor_guid)
            .map(|profile| profile.initial_mode_raw)
        else {
            return;
        };
        let reaction = self.apply_ai_hostile_event(actor_guid, attacker_guid);
        Self::merge_script_effects(effects, reaction);

        let Some(actor) = self.world_state.actor(actor_guid) else {
            return;
        };
        let mode = actor.ai_mode_raw.unwrap_or(initial_mode);
        let turns = actor.target_guid != Some(attacker_guid)
            && self.actor_is_attack_target(attacker_guid)
            && self.damage_is_high(actor_guid, damage);
        match mode {
            AI_MODE_RAW_PARTY if turns => {
                if actor_guid == self.current_player_guid() {
                    self.turn_actor_on(actor_guid, attacker_guid, None, effects);
                } else {
                    self.set_actor_attack_target(
                        actor_guid,
                        attacker_guid,
                        MOTION_SWORDSLASH,
                        effects,
                        0,
                    );
                }
                self.set_party_attack_targets(
                    actor_guid,
                    attacker_guid,
                    MOTION_SWORDSLASH,
                    effects,
                );
            }
            AI_MODE_RAW_ENEMY if turns => {
                self.turn_actor_on(actor_guid, attacker_guid, None, effects);
            }
            AI_MODE_RAW_GUARD if turns => {
                self.forget_actor_guard(actor_guid);
                self.turn_actor_on(
                    actor_guid,
                    attacker_guid,
                    Some((mode, AI_MODE_RAW_ENEMY)),
                    effects,
                );
            }
            AI_MODE_RAW_MESMERIZED if self.next_game_random_unit() < 0.9 => {
                self.end_actor_mesmerize(actor_guid, effects);
                if initial_mode == AI_MODE_RAW_PEDWANDER {
                    self.apply_afraid_transition(
                        actor_guid,
                        attacker_guid,
                        re_core::clock::now(),
                        false,
                        effects,
                    );
                } else if initial_mode == AI_MODE_RAW_ENEMYSEARCH {
                    self.turn_actor_on(
                        actor_guid,
                        attacker_guid,
                        Some((initial_mode, AI_MODE_RAW_ENEMY)),
                        effects,
                    );
                }
            }
            _ => {}
        }

        let now_fights_attacker = self.world_state.actor(actor_guid).is_some_and(|actor| {
            actor.target_guid == Some(attacker_guid)
                && actor.ai_mode_raw.unwrap_or(initial_mode) == AI_MODE_RAW_ENEMY
        });
        if now_fights_attacker
            && self.actor_action_permission(actor_guid) == ActorActionPermission::Unstill
        {
            self.dispatch_actor_unstill(actor_guid, effects, 1);
        }
    }

    /// Whether a wound is heavy for the health it left its victim.
    fn damage_is_high(&self, actor_guid: i32, damage: f32) -> bool {
        let Some((actor, profile)) = self
            .world_state
            .actor(actor_guid)
            .zip(self.actor_ai_profiles.get(&actor_guid))
        else {
            return false;
        };
        let party_scale = self
            .world_state
            .players
            .get(&actor_guid)
            .filter(|player| player.in_party)
            .map_or(1.0, |player| party_high_damage_scale(player.party_mode));
        damage >= profile.high_damage_percent * f32::from_bits(actor.health_bits) * party_scale
    }

    /// Sets an actor on a new foe, changing its AI mode from one to another if asked. An attack
    /// it was told to make on someone else is forgotten, unless the user controls it.
    pub(crate) fn turn_actor_on(
        &mut self,
        actor_guid: i32,
        foe_guid: i32,
        mode_change: Option<(i32, i32)>,
        effects: &mut ScriptEffects,
    ) {
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                actor_guid,
                target_guid: foe_guid,
            });
        self.seed_actor_target(actor_guid, foe_guid);
        self.actor_enemy_move_destinations.remove(&actor_guid);
        self.actor_next_enemy_move_at.remove(&actor_guid);
        self.actor_nav_paths.remove(&actor_guid);
        effects.new_world_commands += 1;
        if actor_guid != self.current_player_guid()
            && let Some(actor) = self.world_state.actors.get_mut(&actor_guid)
        {
            actor.action_attack = None;
        }
        if let Some((old_mode, new_mode)) = mode_change {
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                    actor_guid,
                    old_mode: Some(old_mode),
                    new_mode,
                });
            self.seed_actor_ai_mode(actor_guid, Some(new_mode));
            effects.new_world_commands += 1;
        }
        self.mark_ai_update_due(actor_guid, re_core::clock::now());
    }

    fn forget_actor_guard(&mut self, actor_guid: i32) {
        self.actor_guard_return_mode.remove(&actor_guid);
        self.actor_guard_until.remove(&actor_guid);
        self.actor_next_guard_update_at.remove(&actor_guid);
        self.actor_guard_move_destinations.remove(&actor_guid);
        self.actor_next_guard_move_at.remove(&actor_guid);
        self.actor_guard_move_running.remove(&actor_guid);
    }

    /// The actor or player behind a hostile act at a target: the one who fired a projectile.
    /// `None` where the act sets no one against anyone, as between players.
    fn hostile_act_source(&self, target_guid: i32, source_guid: i32) -> Option<i32> {
        if target_guid == 0 || source_guid == 0 || target_guid == source_guid {
            return None;
        }
        let type_for = |guid: i32| {
            self.thing_game_types.get(&guid).copied().or_else(|| {
                if self.world_state.players.contains_key(&guid) {
                    Some(THING_TYPE_PLAYER)
                } else if self.world_state.actors.contains_key(&guid) {
                    Some(THING_TYPE_ACTOR)
                } else {
                    None
                }
            })
        };
        let source_guid = if type_for(source_guid) == Some(THING_TYPE_PROJECTILE) {
            self.world_state
                .thing(source_guid)
                .and_then(|thing| thing.owner_guid)
                .unwrap_or(0)
        } else {
            source_guid
        };
        if source_guid == 0 || source_guid == target_guid {
            return None;
        }
        let source_type = type_for(source_guid);
        let between_players = source_type == Some(THING_TYPE_PLAYER)
            && type_for(target_guid) == Some(THING_TYPE_PLAYER);
        (matches!(source_type, Some(THING_TYPE_ACTOR | THING_TYPE_PLAYER)) && !between_players)
            .then_some(source_guid)
    }

    pub fn apply_ai_hostile_event(&mut self, target_guid: i32, source_guid: i32) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        let Some(source_guid) = self.hostile_act_source(target_guid, source_guid) else {
            return effects;
        };
        let source_has_ai_state = self
            .world_state
            .actor(source_guid)
            .is_some_and(|actor| actor.ai_mode_raw.is_some())
            || self.actor_ai_profiles.contains_key(&source_guid);
        let Some(profile) = self.actor_ai_profiles.get(&target_guid) else {
            return effects;
        };
        let Some(target) = self.world_state.actor(target_guid) else {
            return effects;
        };
        let current_mode = target.ai_mode_raw.unwrap_or(profile.initial_mode_raw);
        let afraid_reaction_allowed = !target.ai_mode_locked
            && profile.mind_flags & 1 == 0
            && !matches!(
                current_mode,
                AI_MODE_RAW_FRENZIED | AI_MODE_RAW_MESMERIZED | AI_MODE_RAW_DAZED
            );
        let health = f32::from_bits(target.health_bits);
        let max_health = f32::from_bits(target.max_health_bits);
        let low_health_percent = profile.low_health_percent;
        let low_health = health.is_finite()
            && max_health.is_finite()
            && max_health > 0.0
            && low_health_percent.is_finite()
            && health <= max_health * low_health_percent.clamp(0.0, 1.0);

        // AI event 3 routes PARTY directly through the party handler. PET does
        // the same only when its saved master resolves to an in-party Player.
        let party_assist = current_mode == AI_MODE_RAW_PARTY
            || (current_mode == AI_MODE_RAW_PET
                && self.pet_master_guid(target_guid).is_some_and(|owner_guid| {
                    self.thing_game_types.get(&owner_guid).copied() == Some(THING_TYPE_PLAYER)
                        && self
                            .world_state
                            .actor(owner_guid)
                            .is_some_and(|actor| actor.flags & THING_AF_INPARTY != 0)
                }));
        if party_assist {
            self.set_party_attack_targets(
                target_guid,
                source_guid,
                MOTION_SWORDSLASH,
                &mut effects,
            );
        } else {
            // AI event 3. The low-health test used by these branches applies the
            // additional multiplier only to party actors; ordinary NPC AI uses 1.0
            // exactly.
            let local_reaction = match current_mode {
                AI_MODE_RAW_ENEMY | AI_MODE_RAW_GUARD if low_health && afraid_reaction_allowed => {
                    Some(Some(AI_MODE_RAW_AFRAID))
                }
                AI_MODE_RAW_ENEMYSEARCH if low_health && afraid_reaction_allowed => {
                    Some(Some(AI_MODE_RAW_AFRAID))
                }
                AI_MODE_RAW_ENEMYSEARCH if !low_health => Some(Some(AI_MODE_RAW_ENEMY)),
                AI_MODE_RAW_PEDWANDER if afraid_reaction_allowed => Some(Some(AI_MODE_RAW_AFRAID)),
                AI_MODE_RAW_AFRAID => Some(None),
                _ => None,
            };

            if let Some(new_mode) = local_reaction {
                if new_mode == Some(AI_MODE_RAW_AFRAID) {
                    self.apply_afraid_transition(
                        target_guid,
                        source_guid,
                        re_core::clock::now(),
                        false,
                        &mut effects,
                    );
                } else {
                    self.world_state
                        .apply_command(&crate::RuntimeWorldCommand::ActorSetTarget {
                            actor_guid: target_guid,
                            target_guid: source_guid,
                        });
                    self.seed_actor_target(target_guid, source_guid);
                    effects.new_world_commands += 1;
                    if current_mode == AI_MODE_RAW_AFRAID {
                        // It thinks again at once, now of whoever struck it last.
                        self.mark_ai_update_due(target_guid, re_core::clock::now());
                    }
                }

                if let Some(new_mode) = new_mode.filter(|mode| *mode != AI_MODE_RAW_AFRAID) {
                    self.world_state
                        .apply_command(&crate::RuntimeWorldCommand::ActorSetAiMode {
                            actor_guid: target_guid,
                            old_mode: Some(current_mode),
                            new_mode,
                        });
                    self.seed_actor_ai_mode(target_guid, Some(new_mode));
                    effects.new_world_commands += 1;
                }
            }
        }

        // AI event 3 always follows its local mode switch with an event 0x0E
        // radius broadcast when the normalized source itself owns AI state.
        if source_has_ai_state {
            let alert_effects = self.apply_discipline_ai_alert_event(source_guid);
            Self::merge_script_effects(&mut effects, alert_effects);
        }
        effects
    }
}
