//! Attack execution and hit resolution.

use super::*;

impl WindowShell {
    pub(crate) fn advance_actor_combat_targets(&mut self) {
        let Some(player_position) = self.player_position_for_interaction() else {
            return;
        };
        let now = re_core::clock::now();
        let actor_action_recovery_deadlines = self
            .combat
            .action_recovery_until
            .iter()
            .filter_map(|(&actor_guid, &until)| (now < until).then_some((actor_guid, until)))
            .collect::<BTreeMap<_, _>>();
        let collision = self.player.as_ref().map(|player| &player.collision);
        let swinging_actors = self
            .combat
            .pending_attacks
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        let discipline_casting_actors = self
            .active_discipline_casts
            .keys()
            .copied()
            .collect::<BTreeSet<_>>();
        let Some(script_runtime) = &mut self.script_runtime else {
            return;
        };
        script_runtime.companion_orders = self.companion_orders;
        script_runtime.sync_actor_action_recovery_deadlines(actor_action_recovery_deadlines);
        let player_guid = script_runtime.current_player_guid();
        let pet_discipline_requests =
            script_runtime.advance_pet_self_preservation(now, &discipline_casting_actors);
        let party_self_preservation_tick = script_runtime.advance_party_self_preservation(
            now,
            &swinging_actors,
            &discipline_casting_actors,
            collision,
        );
        let frenzied_tick = script_runtime.advance_frenzied_targets(
            collision,
            &swinging_actors,
            &discipline_casting_actors,
        );
        let (acquired, search_effects) = script_runtime.acquire_idle_enemy_targets(
            player_guid,
            player_position,
            collision,
            &swinging_actors,
            &discipline_casting_actors,
            re_core::clock::now(),
        );
        let mut reports = script_runtime.prune_invalid_actor_combat_targets(
            player_guid,
            player_position,
            collision,
        );
        reports.extend(script_runtime.prune_invalid_player_combat_targets(
            player_guid,
            player_position,
            collision,
        ));
        let FrenziedTick {
            effects: mut frenzied_effects,
            discipline_requests: frenzied_discipline_requests,
        } = frenzied_tick;
        let PartySelfPreservationTick {
            effects: party_self_preservation_effects,
            discipline_requests: party_discipline_requests,
        } = party_self_preservation_tick;
        for request in pet_discipline_requests {
            let metadata = request.metadata;
            let started = self.start_actor_discipline_cast(
                request.source_session_index,
                0,
                request.actor_guid,
                request.actor_guid,
                None,
                Some(metadata.discipline_name),
                metadata.level,
                metadata.flags,
                metadata.motion_mode,
                metadata.max_distance_bits,
                metadata.resource_stat,
                metadata.resource_cost_bits,
                metadata.resource_sufficient,
                metadata.recast_time_ms,
            );
            if let Some(script_runtime) = &mut self.script_runtime {
                let now = re_core::clock::now();
                if started {
                    script_runtime.mark_ai_support_discipline_started(request.actor_guid, now);
                } else {
                    script_runtime.mark_pet_support_discipline_failed(request.actor_guid, now);
                }
            }
        }
        for request in party_discipline_requests {
            let metadata = request.metadata;
            let started = self.start_actor_discipline_cast(
                request.source_session_index,
                0,
                request.actor_guid,
                request.actor_guid,
                None,
                Some(metadata.discipline_name),
                metadata.level,
                metadata.flags,
                metadata.motion_mode,
                metadata.max_distance_bits,
                metadata.resource_stat,
                metadata.resource_cost_bits,
                metadata.resource_sufficient,
                metadata.recast_time_ms,
            );
            if started {
                if let Some(script_runtime) = &mut self.script_runtime {
                    script_runtime.mark_ai_support_discipline_started(
                        request.actor_guid,
                        re_core::clock::now(),
                    );
                }
            } else if let Some(script_runtime) = &mut self.script_runtime {
                let effects = script_runtime
                    .try_party_blood_item_fallback(request.actor_guid, re_core::clock::now());
                self.apply_window_script_effects("ai_party_blood_fallback", effects);
            }
        }
        for request in frenzied_discipline_requests {
            let metadata = request.metadata;
            let started = self.start_actor_discipline_cast(
                request.source_session_index,
                0,
                request.actor_guid,
                request.target_guid,
                None,
                Some(metadata.discipline_name),
                metadata.level,
                metadata.flags,
                metadata.motion_mode,
                metadata.max_distance_bits,
                metadata.resource_stat,
                metadata.resource_cost_bits,
                metadata.resource_sufficient,
                metadata.recast_time_ms,
            );
            if !started && let Some(script_runtime) = &mut self.script_runtime {
                let attack_mode = script_runtime.ai_attack_mode(request.actor_guid);
                script_runtime.set_actor_attack_target(
                    request.actor_guid,
                    request.target_guid,
                    attack_mode,
                    &mut frenzied_effects,
                    0,
                );
            }
        }
        self.apply_window_script_effects("ai_party_self_preserve", party_self_preservation_effects);
        self.apply_window_script_effects("ai_frenzied", frenzied_effects);
        for report in acquired.into_iter().filter(|_| self.console.ai_trace) {
            self.console.runtime.print(format!(
                "combat_target_acquire actor={} target={} distance={:.1} search={:.1} style={}",
                report.actor_guid,
                report.target_guid,
                report.distance,
                report.search_distance,
                report.search_style,
            ));
        }
        self.apply_window_script_effects("ai_search", search_effects);
        if reports.is_empty() {
            return;
        }
        for report in reports {
            self.combat.clear_pending_attack(report.actor_guid);
            if !self.console.ai_trace {
                continue;
            }
            let distance = report
                .distance
                .map(|distance| format!("{distance:.1}"))
                .unwrap_or_else(|| "none".to_owned());
            let break_distance = report
                .break_distance
                .map(|distance| format!("{distance:.1}"))
                .unwrap_or_else(|| "none".to_owned());
            self.console.runtime.print(format!(
                "combat_target_clear actor={} target={} reason={} distance={} break={}",
                report.actor_guid, report.target_guid, report.reason, distance, break_distance,
            ));
        }
        self.emit_pending_console_output();
    }

    pub(crate) fn advance_pending_combat_attacks(&mut self) {
        let now = re_core::clock::now();
        let ready_actors = self
            .combat
            .pending_attacks
            .iter()
            .filter_map(|(&actor_guid, attack)| (now >= attack.release_at).then_some(actor_guid))
            .collect::<Vec<_>>();
        for actor_guid in ready_actors {
            let Some(mut attack) = self.combat.pending_attacks.remove(&actor_guid) else {
                continue;
            };
            let attacker_guid = attack.source.attacker_guid();
            // The recovery runs from the attack's first blow.
            if !attack.blow_landed {
                let recovery = match &attack.source {
                    WindowPendingCombatSource::Player(source) => source.cooldown,
                    WindowPendingCombatSource::Npc(source) => source.cooldown,
                };
                if !recovery.is_zero() {
                    self.combat
                        .action_recovery_until
                        .insert(attacker_guid, now + recovery);
                } else {
                    self.combat.action_recovery_until.remove(&attacker_guid);
                }
            }
            // A clip that strikes more than once keeps the attack going to its next blow.
            let next_blow = (!attack.later_contacts.is_empty()).then(|| {
                let release_at = attack.later_contacts.remove(0);
                WindowPendingCombatAttack {
                    started_at: attack.started_at,
                    release_at,
                    source: attack.source.clone(),
                    later_contacts: std::mem::take(&mut attack.later_contacts),
                    clip_ends_at: attack.clip_ends_at,
                    blow_landed: true,
                }
            });
            // The next blow waits its turn from now; a death this blow brings about takes
            // it away again with the rest of the fight.
            let next_release = next_blow.as_ref().map(|blow| blow.release_at);
            if let Some(next_blow) = next_blow {
                self.combat.pending_attacks.insert(attacker_guid, next_blow);
            }
            let follow_up = attack.blow_landed;
            match attack.source {
                WindowPendingCombatSource::Player(source) => {
                    self.resolve_pending_player_attack(source, attack.started_at, now);
                }
                WindowPendingCombatSource::Npc(source) => {
                    self.resolve_pending_npc_attack(source, attack.started_at, now, follow_up);
                }
            }
            if next_release.is_some_and(|release_at| {
                self.combat
                    .pending_attacks
                    .get(&attacker_guid)
                    .is_some_and(|blow| blow.blow_landed && blow.release_at == release_at)
            }) {
                continue;
            }
            let has_scheduled_motion = self
                .combat
                .pending_motion_restores
                .iter()
                .any(|restore| restore.actor_guid == attacker_guid && now < restore.restore_at);
            if !has_scheduled_motion {
                self.finish_attack_clip(attacker_guid, attack.clip_ends_at);
            }
        }
    }

    pub(crate) fn advance_player_combat(&mut self) {
        let now = re_core::clock::now();
        // A throw that never got to its release (its shot was cancelled) hands the weapon
        // back as well.
        let unfinished_throw = self.script_runtime.as_ref().and_then(|runtime| {
            let player_guid = runtime.current_player_guid();
            (runtime.actor_is_throwing_held_weapon(player_guid)
                && !self.combat.pending_attacks.contains_key(&player_guid))
            .then_some(player_guid)
        });
        if let Some(player_guid) = unfinished_throw {
            self.end_actor_weapon_throw(player_guid);
        }
        let Some(player_position) = self.player_position_for_interaction() else {
            return;
        };
        if self
            .player
            .as_ref()
            .is_none_or(|player| !player.can_accept_control())
        {
            return;
        }
        self.finish_swung_player_attack(now);
        if self
            .script_runtime
            .as_ref()
            .is_some_and(|script_runtime| !script_runtime.party_combat_enabled())
        {
            return;
        }
        let sources = self
            .script_runtime
            .as_ref()
            .map(|script_runtime| {
                let player_guid = script_runtime.current_player_guid();
                script_runtime.active_player_combat_sources(player_guid, player_position)
            })
            .unwrap_or_default();
        if sources.is_empty() {
            return;
        }
        for source in sources {
            if self
                .combat
                .action_recovery_until
                .get(&source.player_guid)
                .is_some_and(|expires_at| now < *expires_at)
            {
                continue;
            }
            if self
                .combat
                .pending_attacks
                .contains_key(&source.player_guid)
            {
                continue;
            }
            if self
                .combat
                .last_actor_attacks
                .get(&source.player_guid)
                .is_some_and(|last| now.duration_since(*last) < source.cooldown)
            {
                continue;
            }
            // A companion strikes no sooner than its own cast is over, while an order of the
            // player's ends one.
            let companion = self
                .script_runtime
                .as_ref()
                .is_some_and(|runtime| runtime.current_player_guid() != source.player_guid);
            let casts = |shell: &Self| {
                shell
                    .active_discipline_casts
                    .contains_key(&source.player_guid)
            };
            if companion && casts(self) {
                continue;
            }
            self.combat
                .last_actor_attacks
                .insert(source.player_guid, now);
            if self.companion_puts_off_strike(&source, now) {
                if !casts(self)
                    && let Some(wait) = source.cooldown.checked_sub(AFTER_ITEM_INTERVAL)
                    && let Some(last) = now.checked_sub(wait)
                {
                    self.combat
                        .last_actor_attacks
                        .insert(source.player_guid, last);
                }
                continue;
            }
            self.start_pending_player_attack(source, now);
        }
    }

    /// Whether an actor is in the middle of an attack or still recovering from one.
    pub(crate) fn actor_attack_busy(&self, actor_guid: i32, now: Instant) -> bool {
        self.combat.pending_attacks.contains_key(&actor_guid)
            || self
                .combat
                .action_recovery_until
                .get(&actor_guid)
                .is_some_and(|until| now < *until)
    }

    /// Whether the controlled player is too busy with an attack to take an order from the
    /// mouse. Such clicks are lost: the swing goes on and nothing follows it.
    pub(crate) fn player_attack_busy(&self) -> bool {
        self.script_runtime.as_ref().is_some_and(|runtime| {
            self.actor_attack_busy(runtime.current_player_guid(), re_core::clock::now())
        })
    }

    /// Ends the controlled player's attack once the player has recovered from its swing: a
    /// click orders one attack. With a mouse button still held over something to attack, the
    /// player strikes at that again instead.
    fn finish_swung_player_attack(&mut self, now: Instant) {
        let Some(swung_guid) = self.combat.swung_player else {
            return;
        };
        let Some(runtime) = self.script_runtime.as_ref() else {
            self.combat.swung_player = None;
            return;
        };
        // Once another party member is controlled, or the player's mind is not its own, the
        // fight goes on without orders.
        if runtime.current_player_guid() != swung_guid
            || runtime.actor_mind_controlled(swung_guid)
            || self.active_discipline_casts.contains_key(&swung_guid)
        {
            self.combat.swung_player = None;
            return;
        }
        if self.actor_attack_busy(swung_guid, now) {
            return;
        }
        self.combat.swung_player = None;
        self.halt_player_attack();
        if self.repeat_attack {
            self.repeat_held_player_attack();
        }
    }

    /// Orders another attack at the thing under the cursor while the left button, or the
    /// middle one for the weapon's second attack mode, is held down.
    fn repeat_held_player_attack(&mut self) {
        let pointer = &self.desktop_input.pointer;
        if !pointer.left_button && !pointer.middle_button {
            return;
        }
        let alternate = !pointer.left_button || self.desktop_input.keys.shift();
        let Some(player_position) = self.player_position_for_interaction() else {
            return;
        };
        let target = self.model_rollover_target.and_then(|thing_guid| {
            self.script_runtime
                .as_ref()?
                .click_target_for_thing(thing_guid, player_position)
        });
        if let Some(ClickTarget::Attack(target)) = target {
            self.order_player_attack(target, player_position, alternate, false);
        }
    }

    pub(crate) fn start_pending_player_attack(&mut self, source: PlayerCombatSource, now: Instant) {
        if self.script_runtime.as_ref().is_some_and(|runtime| {
            runtime.current_player_guid() == source.player_guid
                && !runtime.actor_mind_controlled(source.player_guid)
        }) {
            // The swing ends the walk up to the target; it is not taken up again for this
            // attack should the target get away.
            if self.game_control.pending_attack_target.take().is_some() {
                self.game_control.move_target = None;
            }
            self.combat.swung_player = Some(source.player_guid);
        }
        self.cancel_actor_discipline_cast(source.player_guid, "attack_started");
        let (turn_updates, turned_drawables) =
            self.face_actor_towards_position(source.player_guid, source.target.position);
        let motion_resolution =
            self.resolve_actor_attack_motion_mode(source.player_guid, source.motion_mode);
        let motion_mode = motion_resolution.motion_set_mode;
        let attack_animation =
            self.load_actor_motion_animation(source.player_guid, &motion_resolution);
        let contact_delays = attack_animation
            .as_ref()
            .map(|animation| attack_contact_delays(animation, COMBAT_MOTION_SPEED))
            .unwrap_or_default();
        let release_delay = contact_delays
            .first()
            .copied()
            .unwrap_or_else(|| attack_release_delay(source.cooldown));
        let release_at = now + release_delay;
        let later_contacts = contact_delays
            .iter()
            .skip(1)
            .map(|delay| now + *delay)
            .collect::<Vec<_>>();
        let clip_ends_at = attack_animation
            .as_ref()
            .and_then(|animation| clip_play_duration(animation, COMBAT_MOTION_SPEED))
            .map(|duration| now + duration);
        let motion_clip_started = self.apply_actor_motion_animation(
            source.player_guid,
            &motion_resolution,
            COMBAT_MOTION_SPEED,
        );
        let motion_started = self.script_runtime.as_mut().is_some_and(|script_runtime| {
            script_runtime.play_actor_motion_set_mode(
                source.player_guid,
                motion_mode,
                true,
                COMBAT_MOTION_SPEED,
            )
        });
        let swing_effects = if motion_clip_started {
            attack_animation
                .as_ref()
                .and_then(|animation| attack_swing_duration_ms(animation, COMBAT_MOTION_SPEED))
                .and_then(|swing_duration_ms| {
                    self.script_runtime.as_mut().map(|script_runtime| {
                        script_runtime.dispatch_actor_beginswing(
                            source.player_guid,
                            source.target.actor_guid,
                            swing_duration_ms,
                        )
                    })
                })
        } else {
            None
        };
        if let Some(effects) = swing_effects {
            self.apply_script_render_updates(&effects.render_updates);
            self.apply_script_sequence_events(&effects.sequence_events);
            if effects.new_world_commands != 0
                && let Some(script_runtime) = &self.script_runtime
            {
                self.sequence_exit_state
                    .apply_script_runtime(script_runtime);
            }
        }
        self.console.runtime.print(format!(
            "combat_attack_start actor={} target={} kind=player distance={:.1} range={:.1} release_ms={} cooldown_ms={} mode={} motion_mode={} motion_name={} motion_set={} motion_entry={} motion_anim={} motion_clip_started={} motion_started={} control={} weapon={} projectile={} turn_updates={} turned_drawables={}",
            source.player_guid,
            source.target.actor_guid,
            source.distance,
            source.range,
            release_delay.as_millis(),
            source.cooldown.as_millis(),
            source.attack_mode,
            motion_mode,
            motion_resolution.mode_name,
            motion_resolution.motion_set_name,
            motion_resolution.entry_mode,
            motion_resolution.animation_name,
            motion_clip_started,
            motion_started,
            source.control_mod,
            source.weapon_template_name.as_deref().unwrap_or("none"),
            source.projectile_template_name.as_deref().unwrap_or("none"),
            turn_updates,
            turned_drawables,
        ));
        self.play_attack_start_foley(source.player_guid, source.weapon_attack_mode);
        self.combat.pending_attacks.insert(
            source.player_guid,
            WindowPendingCombatAttack {
                started_at: now,
                release_at,
                later_contacts,
                clip_ends_at,
                blow_landed: false,
                source: WindowPendingCombatSource::Player(source),
            },
        );
        self.combat.attack_sequence = self.combat.attack_sequence.wrapping_add(1);
    }

    /// A blow at a container always lands, and nothing softens it. Tells whether the target
    /// was one.
    fn strike_container(&mut self, source: &PlayerCombatSource, target_guid: i32) -> bool {
        let Some(runtime) = self
            .script_runtime
            .as_mut()
            .filter(|runtime| runtime.is_container(target_guid))
        else {
            return false;
        };
        let damage = runtime.melee_weapon_damage(
            source.player_guid,
            source.damage,
            source.weapon_attack_flags,
        ) + 1.0;
        let (health, effects) = runtime.damage_container(target_guid, damage);
        self.apply_window_script_effects("combat_container_open", effects);
        self.console.runtime.print(format!(
            "combat_container actor={} target={target_guid} damage={damage:.1} health={}",
            source.player_guid,
            health.map_or_else(|| "none".to_owned(), |health| format!("{health:.1}")),
        ));
        self.emit_pending_console_output();
        true
    }

    pub(crate) fn resolve_pending_player_attack(
        &mut self,
        source: PlayerCombatSource,
        started_at: Instant,
        now: Instant,
    ) {
        let Some(player_position) = self.player_position_for_interaction() else {
            return;
        };
        let Some(attacker_position) =
            self.player_side_actor_position(source.player_guid, player_position)
        else {
            self.print_combat_attack_whiff(
                source.player_guid,
                source.target.actor_guid,
                "player",
                "missing_actor_position",
                None,
                source.range,
                started_at,
                now,
            );
            return;
        };
        if source.target.actor_guid == 0 {
            self.resolve_player_ground_shot(source, attacker_position, started_at, now);
            return;
        }
        if !self.script_runtime.as_ref().is_some_and(|script_runtime| {
            script_runtime
                .actor_current_attack_target_matches(source.player_guid, source.target.actor_guid)
        }) {
            self.print_combat_attack_whiff(
                source.player_guid,
                source.target.actor_guid,
                "player",
                "target_changed",
                None,
                source.range,
                started_at,
                now,
            );
            return;
        }
        let Some(target) = self.script_runtime.as_ref().and_then(|script_runtime| {
            script_runtime.actor_target_for_guid(source.target.actor_guid, attacker_position)
        }) else {
            self.console.runtime.print(format!(
                "combat_attack_whiff actor={} target={} kind=player reason=missing elapsed_ms={}",
                source.player_guid,
                source.target.actor_guid,
                now.duration_since(started_at).as_millis(),
            ));
            return;
        };
        if source.weapon_attack_flags & 4 != 0 && source.weapon_attack_flags & 1 == 0 {
            let release_range = source.range_far.unwrap_or(source.range);
            let release_distance = self
                .script_runtime
                .as_ref()
                .and_then(|runtime| {
                    runtime.actor_body_planar_clearance(
                        source.player_guid,
                        attacker_position,
                        target.actor_guid,
                        target.position,
                    )
                })
                .unwrap_or(target.distance);
            if let Some(reason) =
                attack_range_failure_reason(release_distance, source.min_range, release_range)
            {
                self.console.runtime.print(format!(
                    "combat_attack_whiff actor={} target={} kind=player reason={} distance={:.1} range={:.1} elapsed_ms={}",
                    source.player_guid,
                    target.actor_guid,
                    reason,
                    release_distance,
                    source.range,
                    now.duration_since(started_at).as_millis(),
                ));
                return;
            }
        }
        if source.weapon_attack_flags & 4 != 0 {
            if !self.player_shot_ammo_ready(
                &source,
                target.actor_guid,
                target.distance,
                started_at,
                now,
            ) {
                return;
            }
            if source.weapon_attack_flags & 1 == 0 {
                if self.strike_container(&source, target.actor_guid) {
                    return;
                }
                let outcome = self.resolve_direct_weapon_hit(
                    source.player_guid,
                    target.clone(),
                    source.damage,
                    source.weapon_attack_flags,
                    source.damage_type,
                    source.weapon_script_class_name.as_deref(),
                );
                if source.weapon_attack_flags & 0x20 != 0
                    && let Some(runtime) = &mut self.script_runtime
                {
                    let _ = runtime.consume_active_weapon_item_charge(source.player_guid, 1);
                }
                match outcome {
                    WindowDirectWeaponHitOutcome::Miss(hit_margin) => {
                        self.print_combat_attack_whiff(
                            source.player_guid,
                            target.actor_guid,
                            "player",
                            "direct_miss",
                            Some(target.distance),
                            source.range,
                            started_at,
                            now,
                        );
                        self.console.runtime.print(format!(
                            "combat_direct_weapon actor={} target={} kind=player hit_margin={} result=miss",
                            source.player_guid, target.actor_guid, hit_margin
                        ));
                    }
                    WindowDirectWeaponHitOutcome::Staked(hit_margin) => {
                        self.console.runtime.print(format!(
                            "combat_direct_weapon actor={} target={} kind=player hit_margin={} result=stake",
                            source.player_guid, target.actor_guid, hit_margin
                        ));
                    }
                    WindowDirectWeaponHitOutcome::Hit { hit_margin, report } => {
                        self.console.runtime.print(format!(
                            "combat_direct_weapon actor={} target={} kind=player hit_margin={} damage={:.1} health={:.1}->{:.1} killed={}",
                            source.player_guid,
                            report.target.actor_guid,
                            hit_margin,
                            report.damage,
                            report.old_health,
                            report.new_health,
                            report.killed,
                        ));
                    }
                }
                self.emit_pending_console_output();
                return;
            }
            let projectile_target_position = self
                .script_runtime
                .as_ref()
                .map(|runtime| {
                    runtime.projectile_target_aim_position(target.actor_guid, target.position)
                })
                .unwrap_or(target.position);
            let (launch_position, world_velocity, shot_direction) = self.projectile_launch_state(
                source.player_guid,
                source.motion_mode,
                projectile_target_position,
                attacker_position,
                source.projectile_velocity,
                source.projectile_speed,
                source.weapon_accuracy,
            );
            let projectile_report = {
                let Some(script_runtime) = &mut self.script_runtime else {
                    return;
                };
                script_runtime.fire_projectile_at_target(
                    source.player_guid,
                    source.projectile_template_name.as_deref(),
                    target.actor_guid,
                )
            };
            if let Some(projectile_guid) = projectile_report.projectile_guid {
                self.launch_active_projectile(
                    WindowProjectileSource::Player(WindowPlayerProjectileSource::from(&source)),
                    projectile_guid,
                    target.actor_guid,
                    target.distance,
                    projectile_report,
                    launch_position,
                    world_velocity,
                    shot_direction,
                    now,
                );
                if source.weapon_attack_flags & 0x20 != 0
                    && let Some(script_runtime) = &mut self.script_runtime
                {
                    let _ = script_runtime.consume_active_weapon_item_charge(source.player_guid, 1);
                }
                return;
            }
            if source.weapon_attack_flags & 0x20 != 0
                && let Some(script_runtime) = &mut self.script_runtime
            {
                let _ = script_runtime.consume_active_weapon_item_charge(source.player_guid, 1);
            }
            // Projectile attack contact does not fall back to the melee resolver
            // when the projectile fails to spawn.
            return;
        }
        if let Some(clearance) = self.melee_blow_out_of_reach(
            source.player_guid,
            attacker_position,
            target.actor_guid,
            target.position,
            source.range_far.unwrap_or(source.range),
        ) {
            self.play_melee_contact_foley(source.player_guid, None);
            self.print_combat_attack_whiff(
                source.player_guid,
                target.actor_guid,
                "player",
                "out_of_reach",
                clearance,
                source.range,
                started_at,
                now,
            );
            return;
        }
        if self.strike_container(&source, target.actor_guid) {
            return;
        }
        let special_action_selected = self
            .script_runtime
            .as_mut()
            .and_then(|script_runtime| {
                script_runtime.consume_melee_special_action_roll(
                    target.actor_guid,
                    source.weapon_attack_flags,
                    source.weapon_special_action_probability,
                )
            })
            .unwrap_or(false);
        if special_action_selected
            && self.try_start_melee_special_action(
                source.player_guid,
                target.actor_guid,
                source.weapon_special_action_type,
                source.weapon_special_action_value,
                now,
            )
        {
            return;
        }
        let melee_hit_margin = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            script_runtime.melee_attack_margin(
                source.player_guid,
                target.actor_guid,
                source.weapon_accuracy,
            )
        };
        if melee_hit_margin <= 0 {
            self.play_melee_contact_foley(source.player_guid, None);
            self.print_combat_attack_whiff(
                source.player_guid,
                target.actor_guid,
                "player",
                "melee_miss",
                Some(target.distance),
                source.range,
                started_at,
                now,
            );
            self.react_to_melee_miss(target.actor_guid, source.player_guid);
            return;
        }
        let (melee_damage, staked, stake_effects) = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            let damage = script_runtime.melee_weapon_damage(
                source.player_guid,
                source.damage,
                source.weapon_attack_flags,
            );
            let damage = script_runtime.melee_damage_with_criticals(
                target.actor_guid,
                source.weapon_attack_flags,
                melee_hit_margin,
                damage,
            );
            let (staked, mut effects) = script_runtime.try_stake_actor(
                target.actor_guid,
                source.weapon_attack_flags,
                melee_hit_margin,
            );
            let damage = if staked {
                0.0
            } else {
                {
                    let (damage, soak_effects) = script_runtime.melee_damage_after_soak(
                        target.actor_guid,
                        source.player_guid,
                        source.damage_type,
                        damage,
                    );
                    GameRuntime::merge_script_effects(&mut effects, soak_effects);
                    damage
                }
            };
            (damage, staked, effects)
        };
        self.apply_window_script_effects("combat_stake", stake_effects);
        if staked {
            return;
        }
        let (projectile_report, report) = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            let target_guid = target.actor_guid;
            (
                script_runtime.fire_projectile_at_target(
                    source.player_guid,
                    source.projectile_template_name.as_deref(),
                    target_guid,
                ),
                script_runtime.damage_actor_after_filter(
                    target,
                    melee_damage,
                    source.damage_type,
                    source.player_guid,
                    source.weapon_script_class_name.as_deref(),
                    ScriptEffects::default(),
                ),
            )
        };
        self.play_melee_contact_foley(
            source.player_guid,
            Some((report.target.actor_guid, report.damage)),
        );
        if report.killed
            && let Some(script_runtime) = &mut self.script_runtime
        {
            script_runtime.clear_actor_combat_target(source.player_guid);
        }
        if report.killed {
            self.play_actor_death_motion(report.target.actor_guid);
        }
        let moved_drawables = self.apply_script_render_updates(&projectile_report.render_updates)
            + self.apply_script_render_updates(&report.render_updates);
        let new_world_commands = projectile_report.new_world_commands + report.new_world_commands;
        let render_update_count =
            projectile_report.render_updates.len() + report.render_updates.len();
        self.console.runtime.print(format!(
            "combat_player_attack actor={} target={} distance={:.1} range={:.1} cooldown_ms={} mode={} weapon_mode={} control={} weapon={} projectile={} projectile_guid={} damage={:.1} damage_type={} health={:.1}->{:.1} killed={} new_commands={} render_updates={} moved_drawables={}",
            source.player_guid,
            report.target.actor_guid,
            source.distance,
            source.range,
            source.cooldown.as_millis(),
            source.attack_mode,
            source.weapon_attack_mode,
            source.control_mod,
            source.weapon_template_name.as_deref().unwrap_or("none"),
            source.projectile_template_name.as_deref().unwrap_or("none"),
            projectile_report.projectile_guid.unwrap_or(0),
            report.damage,
            source.damage_type,
            report.old_health,
            report.new_health,
            report.killed,
            new_world_commands,
            render_update_count,
            moved_drawables,
        ));
        if new_world_commands != 0
            && let Some(script_runtime) = &self.script_runtime
        {
            self.sequence_exit_state
                .apply_script_runtime(script_runtime);
        }
        self.console_print_script_sequence_events(&report.sequence_events);
        self.apply_script_sequence_events(&report.sequence_events);
        self.emit_pending_console_output();
    }

    /// Reloads the weapon if it needs it; with no ammo left the shot fails with the
    /// weapon's empty click.
    fn player_shot_ammo_ready(
        &mut self,
        source: &PlayerCombatSource,
        target_guid: i32,
        distance: f32,
        started_at: Instant,
        now: Instant,
    ) -> bool {
        let (ammo_ready, reloaded_ammo_guid) = self
            .script_runtime
            .as_mut()
            .map(|runtime| {
                runtime.weapon_projectile_ammo_ready(source.player_guid, source.weapon_attack_mode)
            })
            .unwrap_or((false, None));
        if let Some(ammo_guid) = reloaded_ammo_guid {
            let _ = self.consume_thing_foley_rng(ammo_guid, ITEM_USE_FOLEY_MODE);
        }
        if ammo_ready {
            return true;
        }
        let weapon_guid = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.actor_active_weapon_item(source.player_guid))
            .map(|(guid, _)| guid);
        if let Some(weapon_guid) = weapon_guid {
            let _ = self.consume_thing_foley_rng(weapon_guid, WEAPON_OUT_OF_AMMO_FOLEY_MODE);
        }
        self.print_combat_attack_whiff(
            source.player_guid,
            target_guid,
            "player",
            "out_of_ammo",
            Some(distance),
            source.range,
            started_at,
            now,
        );
        false
    }

    /// Starts a shot at a point on the ground: the player stops, turns to the spot and
    /// fires there at once, hitting whatever lies in the way. Returns whether the active
    /// weapon fires projectiles; when it does not, the click is an ordinary one.
    pub(crate) fn start_player_ground_shot(&mut self, point: [f32; 3], alternate: bool) -> bool {
        let now = re_core::clock::now();
        let Some(player_position) = self.player_position_for_interaction() else {
            return false;
        };
        let Some(script_runtime) = self.script_runtime.as_mut() else {
            return false;
        };
        let player_guid = script_runtime.current_player_guid();
        if player_guid == 0 || !script_runtime.party_combat_enabled() {
            return false;
        }
        script_runtime.select_actor_weapon_attack_mode(player_guid, u32::from(alternate));
        let Some(source) = script_runtime.player_ground_shot_source(
            player_guid,
            player_position,
            point,
            MOTION_SWORDSLASH,
        ) else {
            return false;
        };
        // Still busy with the last attack: the click is used up without a shot.
        if self.combat.pending_attacks.contains_key(&player_guid)
            || self
                .combat
                .action_recovery_until
                .get(&player_guid)
                .is_some_and(|until| now < *until)
            || self
                .combat
                .last_actor_attacks
                .get(&player_guid)
                .is_some_and(|last| now.duration_since(*last) < source.cooldown)
        {
            return true;
        }
        self.game_control.reset();
        self.halt_player_attack();
        self.combat.last_actor_attacks.insert(player_guid, now);
        self.start_pending_player_attack(source, now);
        true
    }

    fn resolve_player_ground_shot(
        &mut self,
        source: PlayerCombatSource,
        attacker_position: [f32; 3],
        started_at: Instant,
        now: Instant,
    ) {
        let point = source.target.position;
        let distance = interaction_distance(attacker_position, point);
        if !self.player_shot_ammo_ready(&source, 0, distance, started_at, now) {
            return;
        }
        let (launch_position, world_velocity, shot_direction) = self.projectile_launch_state(
            source.player_guid,
            source.motion_mode,
            point,
            attacker_position,
            source.projectile_velocity,
            source.projectile_speed,
            source.weapon_accuracy,
        );
        let projectile_report = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            script_runtime.fire_projectile_at_position(
                source.player_guid,
                source.projectile_template_name.as_deref(),
                point,
            )
        };
        if let Some(projectile_guid) = projectile_report.projectile_guid {
            self.launch_active_projectile(
                WindowProjectileSource::Player(WindowPlayerProjectileSource::from(&source)),
                projectile_guid,
                0,
                distance,
                projectile_report,
                launch_position,
                world_velocity,
                shot_direction,
                now,
            );
        }
        if source.weapon_attack_flags & 0x20 != 0
            && let Some(script_runtime) = &mut self.script_runtime
        {
            let _ = script_runtime.consume_active_weapon_item_charge(source.player_guid, 1);
        }
        // A throwable taken up from the cursor goes back to the previous weapon once thrown.
        self.end_actor_weapon_throw(source.player_guid);
    }

    pub(crate) fn advance_npc_combat(&mut self) {
        let now = re_core::clock::now();
        if !self
            .player
            .as_ref()
            .is_some_and(WindowPlayerState::can_accept_control)
        {
            return;
        }
        let Some(player_position) = self.player_position_for_interaction() else {
            return;
        };
        let Some(script_runtime) = &self.script_runtime else {
            return;
        };
        if !script_runtime.enemy_combat_enabled() {
            return;
        }
        let player_guid = script_runtime.current_player_guid();
        let Some(source) = script_runtime
            .active_npc_combat_sources(player_guid, player_position, self.combat.attack_sequence)
            .into_iter()
            .find(|source| {
                !self
                    .combat
                    .action_recovery_until
                    .get(&source.actor_guid)
                    .is_some_and(|expires_at| now < *expires_at)
                    && !self.combat.pending_attacks.contains_key(&source.actor_guid)
                    && !self
                        .active_discipline_casts
                        .contains_key(&source.actor_guid)
                    && !self
                        .combat
                        .last_actor_attacks
                        .get(&source.actor_guid)
                        .is_some_and(|last| now.duration_since(*last) < source.decision_cooldown)
            })
        else {
            return;
        };
        self.combat
            .last_actor_attacks
            .insert(source.actor_guid, now);
        if self.enemy_puts_off_strike(&source, now) {
            if !self
                .active_discipline_casts
                .contains_key(&source.actor_guid)
                && let Some(wait) = source.decision_cooldown.checked_sub(AFTER_ITEM_INTERVAL)
                && let Some(last) = now.checked_sub(wait)
            {
                self.combat
                    .last_actor_attacks
                    .insert(source.actor_guid, last);
            }
            return;
        }
        self.start_pending_npc_attack(source, now);
    }

    pub(crate) fn start_pending_npc_attack(&mut self, source: NpcCombatSource, now: Instant) {
        self.cancel_actor_discipline_cast(source.actor_guid, "attack_started");
        if let Some(script_runtime) = &mut self.script_runtime {
            script_runtime.note_actor_struck(source.actor_guid);
            let effects = script_runtime.call_guards_to_fight(source.actor_guid);
            self.apply_window_script_effects("guards_join", effects);
        }
        let target_position = if source.player_target {
            self.player_position_for_interaction()
        } else {
            self.script_runtime
                .as_ref()
                .and_then(|script_runtime| script_runtime.actor_position(source.target_guid))
        };
        let (turn_updates, turned_drawables) = target_position
            .map(|target_position| {
                self.face_actor_towards_position(source.actor_guid, target_position)
            })
            .unwrap_or((0, 0));
        let motion_resolution =
            self.resolve_actor_attack_motion_mode(source.actor_guid, source.motion_mode);
        let motion_mode = motion_resolution.motion_set_mode;
        let attack_animation =
            self.load_actor_motion_animation(source.actor_guid, &motion_resolution);
        let contact_delays = attack_animation
            .as_ref()
            .map(|animation| attack_contact_delays(animation, COMBAT_MOTION_SPEED))
            .unwrap_or_default();
        let release_delay = contact_delays
            .first()
            .copied()
            .unwrap_or_else(|| attack_release_delay(source.cooldown));
        let release_at = now + release_delay;
        let later_contacts = contact_delays
            .iter()
            .skip(1)
            .map(|delay| now + *delay)
            .collect::<Vec<_>>();
        let clip_ends_at = attack_animation
            .as_ref()
            .and_then(|animation| clip_play_duration(animation, COMBAT_MOTION_SPEED))
            .map(|duration| now + duration);
        let motion_clip_started = self.apply_actor_motion_animation(
            source.actor_guid,
            &motion_resolution,
            COMBAT_MOTION_SPEED,
        );
        let motion_started = self.script_runtime.as_mut().is_some_and(|script_runtime| {
            script_runtime.play_actor_motion_set_mode(
                source.actor_guid,
                motion_mode,
                true,
                COMBAT_MOTION_SPEED,
            )
        });
        let swing_effects = if motion_clip_started {
            attack_animation
                .as_ref()
                .and_then(|animation| attack_swing_duration_ms(animation, COMBAT_MOTION_SPEED))
                .and_then(|swing_duration_ms| {
                    self.script_runtime.as_mut().map(|script_runtime| {
                        script_runtime.dispatch_actor_beginswing(
                            source.actor_guid,
                            source.target_guid,
                            swing_duration_ms,
                        )
                    })
                })
        } else {
            None
        };
        if let Some(effects) = swing_effects {
            self.apply_script_render_updates(&effects.render_updates);
            self.apply_script_sequence_events(&effects.sequence_events);
            if effects.new_world_commands != 0
                && let Some(script_runtime) = &self.script_runtime
            {
                self.sequence_exit_state
                    .apply_script_runtime(script_runtime);
            }
        }
        self.console.runtime.print(format!(
            "combat_attack_start actor={} target={} kind=ai attack_mode={} motion_mode={} motion_name={} motion_set={} motion_entry={} motion_anim={} motion_clip_started={} motion_started={} distance={:.1} range={:.1} release_ms={} cooldown_ms={} decision_ms={} ai={} ai_attack_type={} ai_attack_flags=0x{:x} weapon={} projectile={} turn_updates={} turned_drawables={}",
            source.actor_guid,
            source.target_guid,
            source.attack_mode,
            motion_mode,
            motion_resolution.mode_name,
            motion_resolution.motion_set_name,
            motion_resolution.entry_mode,
            motion_resolution.animation_name,
            motion_clip_started,
            motion_started,
            source.distance,
            source.range,
            release_delay.as_millis(),
            source.cooldown.as_millis(),
            source.decision_cooldown.as_millis(),
            source.ai_class_name.as_deref().unwrap_or("none"),
            source.ai_attack_type.unwrap_or(0),
            source.ai_attack_flags.unwrap_or(0),
            source.weapon_template_name.as_deref().unwrap_or("none"),
            source.projectile_template_name.as_deref().unwrap_or("none"),
            turn_updates,
            turned_drawables,
        ));
        self.play_attack_start_foley(source.actor_guid, source.attack_mode);
        self.combat.pending_attacks.insert(
            source.actor_guid,
            WindowPendingCombatAttack {
                started_at: now,
                release_at,
                later_contacts,
                clip_ends_at,
                blow_landed: false,
                source: WindowPendingCombatSource::Npc(source),
            },
        );
        self.combat.attack_sequence = self.combat.attack_sequence.wrapping_add(1);
    }

    /// Lands an NPC's blow. A `follow_up` blow comes later in the same attack clip, after
    /// the recovery from the first one has begun.
    pub(crate) fn resolve_pending_npc_attack(
        &mut self,
        source: NpcCombatSource,
        started_at: Instant,
        now: Instant,
        follow_up: bool,
    ) {
        let Some(player_position) = self.player_position_for_interaction() else {
            return;
        };
        let Some(script_runtime) = &self.script_runtime else {
            return;
        };
        let Some(actor) = script_runtime.world_state.actor(source.actor_guid) else {
            self.print_combat_attack_whiff(
                source.actor_guid,
                source.target_guid,
                "ai",
                "missing_actor",
                None,
                source.range,
                started_at,
                now,
            );
            return;
        };
        let can_strike = if follow_up {
            script_runtime.actor_can_land_follow_up_blow(actor)
        } else {
            script_runtime.actor_can_attack_from_script_target(actor)
        };
        if !can_strike {
            self.print_combat_attack_whiff(
                source.actor_guid,
                source.target_guid,
                "ai",
                "blocked_actor",
                None,
                source.range,
                started_at,
                now,
            );
            return;
        }
        // The blow falls on whom it was aimed at, even if the actor turns on another foe
        // while swinging.
        let Some(actor_position) = script_runtime.actor_position(source.actor_guid) else {
            self.print_combat_attack_whiff(
                source.actor_guid,
                source.target_guid,
                "ai",
                "missing_position",
                None,
                source.range,
                started_at,
                now,
            );
            return;
        };
        let player_guid = script_runtime.current_player_guid();
        if source.player_target {
            let center_distance = interaction_distance(actor_position, player_position);
            let distance = script_runtime
                .actor_body_planar_clearance(
                    source.actor_guid,
                    actor_position,
                    source.target_guid,
                    player_position,
                )
                .unwrap_or(center_distance);
            if source.weapon_attack_flags & 4 != 0 && source.weapon_attack_flags & 1 == 0 {
                let release_range = source.range_far.unwrap_or(source.range);
                if let Some(reason) =
                    attack_range_failure_reason(distance, source.min_range, release_range)
                {
                    self.print_combat_attack_whiff(
                        source.actor_guid,
                        source.target_guid,
                        "ai",
                        reason,
                        Some(distance),
                        source.range,
                        started_at,
                        now,
                    );
                    return;
                }
            }
            let Some((old_player_health, player_max_health)) = self
                .player
                .as_ref()
                .map(|player| (player.health, player.max_health))
            else {
                return;
            };
            if player_guid != 0 && source.weapon_attack_flags & 4 != 0 {
                let (ammo_ready, reloaded_ammo_guid) = self
                    .script_runtime
                    .as_mut()
                    .map(|runtime| {
                        runtime.weapon_projectile_ammo_ready(source.actor_guid, source.attack_mode)
                    })
                    .unwrap_or((false, None));
                if let Some(ammo_guid) = reloaded_ammo_guid {
                    let _ = self.consume_thing_foley_rng(ammo_guid, ITEM_USE_FOLEY_MODE);
                }
                if !ammo_ready {
                    let weapon_guid = self
                        .script_runtime
                        .as_ref()
                        .and_then(|runtime| runtime.actor_active_weapon_item(source.actor_guid))
                        .map(|(guid, _)| guid);
                    if let Some(weapon_guid) = weapon_guid {
                        let _ = self
                            .consume_thing_foley_rng(weapon_guid, WEAPON_OUT_OF_AMMO_FOLEY_MODE);
                    }
                    self.print_combat_attack_whiff(
                        source.actor_guid,
                        source.target_guid,
                        "ai",
                        "out_of_ammo",
                        Some(distance),
                        source.range,
                        started_at,
                        now,
                    );
                    return;
                }
                if source.weapon_attack_flags & 1 == 0 {
                    let target = CombatTarget {
                        actor_guid: player_guid,
                        thing_handle: u32::try_from(player_guid).unwrap_or(0),
                        thing_index: 0,
                        position: player_position,
                        distance,
                        health: old_player_health,
                        flags: self
                            .script_runtime
                            .as_ref()
                            .and_then(|runtime| runtime.world_state.actor(player_guid))
                            .map_or(0, |actor| actor.flags),
                    };
                    let outcome = self.resolve_direct_weapon_hit(
                        source.actor_guid,
                        target,
                        source.damage,
                        source.weapon_attack_flags,
                        source.damage_type,
                        source.weapon_script_class_name.as_deref(),
                    );
                    if source.weapon_attack_flags & 0x20 != 0
                        && let Some(runtime) = &mut self.script_runtime
                    {
                        let _ = runtime.consume_active_weapon_item_charge(source.actor_guid, 1);
                    }
                    match outcome {
                        WindowDirectWeaponHitOutcome::Miss(hit_margin) => {
                            self.print_combat_attack_whiff(
                                source.actor_guid,
                                source.target_guid,
                                "ai",
                                "direct_miss",
                                Some(distance),
                                source.range,
                                started_at,
                                now,
                            );
                            self.console.runtime.print(format!(
                                "combat_direct_weapon actor={} target=player:{} kind=ai hit_margin={} result=miss",
                                source.actor_guid, player_guid, hit_margin
                            ));
                        }
                        WindowDirectWeaponHitOutcome::Staked(hit_margin) => {
                            self.console.runtime.print(format!(
                                "combat_direct_weapon actor={} target=player:{} kind=ai hit_margin={} result=stake",
                                source.actor_guid, player_guid, hit_margin
                            ));
                        }
                        WindowDirectWeaponHitOutcome::Hit { hit_margin, report } => {
                            self.console.runtime.print(format!(
                                "combat_direct_weapon actor={} target=player:{} kind=ai hit_margin={} damage={:.1} health={:.1}->{:.1} killed={}",
                                source.actor_guid,
                                player_guid,
                                hit_margin,
                                report.damage,
                                report.old_health,
                                report.new_health,
                                report.killed,
                            ));
                        }
                    }
                    self.emit_pending_console_output();
                    return;
                }
                let projectile_target_position = self
                    .script_runtime
                    .as_ref()
                    .map(|runtime| {
                        runtime.projectile_target_aim_position(player_guid, player_position)
                    })
                    .unwrap_or(player_position);
                let (launch_position, world_velocity, shot_direction) = self
                    .projectile_launch_state(
                        source.actor_guid,
                        source.motion_mode,
                        projectile_target_position,
                        actor_position,
                        source.projectile_velocity,
                        source.projectile_speed,
                        source.weapon_accuracy,
                    );
                let projectile_report = {
                    let Some(script_runtime) = &mut self.script_runtime else {
                        return;
                    };
                    script_runtime.fire_projectile_at_target(
                        source.actor_guid,
                        source.projectile_template_name.as_deref(),
                        player_guid,
                    )
                };
                if let Some(projectile_guid) = projectile_report.projectile_guid {
                    self.launch_active_projectile(
                        WindowProjectileSource::Npc(WindowNpcProjectileSource::from(&source)),
                        projectile_guid,
                        player_guid,
                        center_distance,
                        projectile_report,
                        launch_position,
                        world_velocity,
                        shot_direction,
                        now,
                    );
                    if source.weapon_attack_flags & 0x20 != 0
                        && let Some(script_runtime) = &mut self.script_runtime
                    {
                        let _ =
                            script_runtime.consume_active_weapon_item_charge(source.actor_guid, 1);
                    }
                    return;
                }
                if source.weapon_attack_flags & 0x20 != 0
                    && let Some(script_runtime) = &mut self.script_runtime
                {
                    let _ = script_runtime.consume_active_weapon_item_charge(source.actor_guid, 1);
                }
                return;
            }
            if let Some(clearance) = self.melee_blow_out_of_reach(
                source.actor_guid,
                actor_position,
                source.target_guid,
                player_position,
                source.range_far.unwrap_or(source.range),
            ) {
                self.play_melee_contact_foley(source.actor_guid, None);
                self.print_combat_attack_whiff(
                    source.actor_guid,
                    source.target_guid,
                    "ai",
                    "out_of_reach",
                    clearance,
                    source.range,
                    started_at,
                    now,
                );
                return;
            }
            let special_action_selected = if player_guid != 0 {
                self.script_runtime
                    .as_mut()
                    .and_then(|runtime| {
                        runtime.consume_melee_special_action_roll(
                            player_guid,
                            source.weapon_attack_flags,
                            source.weapon_special_action_probability,
                        )
                    })
                    .unwrap_or(false)
            } else {
                false
            };
            if special_action_selected
                && self.try_start_melee_special_action(
                    source.actor_guid,
                    player_guid,
                    source.weapon_special_action_type,
                    source.weapon_special_action_value,
                    now,
                )
            {
                return;
            }
            let melee_hit_margin = if player_guid != 0 {
                let melee_hit_margin = {
                    let Some(script_runtime) = &mut self.script_runtime else {
                        return;
                    };
                    script_runtime.melee_attack_margin(
                        source.actor_guid,
                        player_guid,
                        source.weapon_accuracy,
                    )
                };
                if melee_hit_margin <= 0 {
                    self.play_melee_contact_foley(source.actor_guid, None);
                    self.print_combat_attack_whiff(
                        source.actor_guid,
                        source.target_guid,
                        "ai",
                        "melee_miss",
                        Some(distance),
                        source.range,
                        started_at,
                        now,
                    );
                    self.react_to_melee_miss(source.target_guid, source.actor_guid);
                    return;
                }
                melee_hit_margin
            } else {
                0
            };
            let (melee_damage, staked, stake_effects) = if player_guid != 0 {
                let Some(script_runtime) = &mut self.script_runtime else {
                    return;
                };
                let damage = script_runtime.melee_weapon_damage(
                    source.actor_guid,
                    source.damage,
                    source.weapon_attack_flags,
                );
                let damage = script_runtime.melee_damage_with_criticals(
                    player_guid,
                    source.weapon_attack_flags,
                    melee_hit_margin,
                    damage,
                );
                let (staked, mut effects) = script_runtime.try_stake_actor(
                    player_guid,
                    source.weapon_attack_flags,
                    melee_hit_margin,
                );
                let damage = if staked {
                    0.0
                } else {
                    {
                        let (damage, soak_effects) = script_runtime.melee_damage_after_soak(
                            player_guid,
                            source.actor_guid,
                            source.damage_type,
                            damage,
                        );
                        GameRuntime::merge_script_effects(&mut effects, soak_effects);
                        damage
                    }
                };
                (damage, staked, effects)
            } else {
                (source.damage, false, ScriptEffects::default())
            };
            self.apply_window_script_effects("combat_stake", stake_effects);
            if staked {
                return;
            }
            let (projectile_report, report) = if player_guid != 0 {
                let Some(script_runtime) = &mut self.script_runtime else {
                    return;
                };
                let flags = script_runtime
                    .world_state
                    .actor(player_guid)
                    .map_or(0, |actor| actor.flags);
                let target = CombatTarget {
                    actor_guid: player_guid,
                    thing_handle: u32::try_from(player_guid).unwrap_or(0),
                    thing_index: 0,
                    position: player_position,
                    distance,
                    health: old_player_health,
                    flags,
                };
                (
                    script_runtime.fire_projectile_at_target(
                        source.actor_guid,
                        source.projectile_template_name.as_deref(),
                        player_guid,
                    ),
                    Some(script_runtime.damage_actor_after_filter(
                        target,
                        melee_damage,
                        source.damage_type,
                        source.actor_guid,
                        source.weapon_script_class_name.as_deref(),
                        ScriptEffects::default(),
                    )),
                )
            } else {
                (ProjectileFireReport::default(), None)
            };
            if player_guid != 0 {
                let landed = report.as_ref().map(|report| (player_guid, report.damage));
                self.play_melee_contact_foley(source.actor_guid, landed);
            }

            let (
                new_player_health,
                actual_damage,
                killed,
                new_world_commands,
                render_updates,
                sequence_events,
            ) = if let Some(report) = report {
                (
                    report.new_health.clamp(0.0, player_max_health),
                    report.damage,
                    report.killed,
                    projectile_report.new_world_commands + report.new_world_commands,
                    report.render_updates,
                    report.sequence_events,
                )
            } else {
                let new_player_health = (old_player_health - source.damage).max(0.0);
                (
                    new_player_health,
                    (old_player_health - new_player_health).max(0.0),
                    old_player_health > 0.0 && new_player_health <= 0.0,
                    projectile_report.new_world_commands,
                    Vec::new(),
                    Vec::new(),
                )
            };
            if let Some(player) = &mut self.player {
                player.health = new_player_health;
            }
            if killed && player_guid != 0 {
                self.play_actor_death_motion(player_guid);
            }
            let moved_drawables = self
                .apply_script_render_updates(&projectile_report.render_updates)
                + self.apply_script_render_updates(&render_updates);
            let render_update_count = projectile_report.render_updates.len() + render_updates.len();
            self.console.runtime.print(format!(
                "combat_ai_attack actor={} target=player:{} attack_mode={} distance={:.1} range={:.1} cooldown_ms={} ai={} ai_attack_type={} ai_attack_flags=0x{:x} ai_alt={:.2} ai_chase={:.1} ai_break={:.1} weapon={} projectile={} projectile_guid={} damage={:.1} damage_type={} player_health={:.1}->{:.1} killed={} new_commands={} render_updates={} moved_drawables={}",
                source.actor_guid,
                source.target_guid,
                source.attack_mode,
                distance,
                source.range,
                source.cooldown.as_millis(),
                source.ai_class_name.as_deref().unwrap_or("none"),
                source.ai_attack_type.unwrap_or(0),
                source.ai_attack_flags.unwrap_or(0),
                source.ai_attack_alt_probability.unwrap_or(0.0),
                source.ai_chase_distance.unwrap_or(0.0),
                source.ai_break_distance.unwrap_or(0.0),
                source.weapon_template_name.as_deref().unwrap_or("none"),
                source.projectile_template_name.as_deref().unwrap_or("none"),
                projectile_report.projectile_guid.unwrap_or(0),
                actual_damage,
                source.damage_type,
                old_player_health,
                new_player_health,
                killed,
                new_world_commands,
                render_update_count,
                moved_drawables,
            ));
            if new_world_commands != 0
                && let Some(script_runtime) = &self.script_runtime
            {
                self.sequence_exit_state
                    .apply_script_runtime(script_runtime);
            }
            self.console_print_script_sequence_events(&sequence_events);
            self.apply_script_sequence_events(&sequence_events);
            if killed {
                self.console.runtime.print("combat_player_down");
            }
            if actual_damage > 0.0 {
                let effects =
                    self.set_party_assist_attack_target(source.target_guid, source.actor_guid);
                self.apply_window_script_effects("script_party_assist", effects);
            }
            self.emit_pending_console_output();
            return;
        }

        let Some(target) = self.script_runtime.as_ref().and_then(|script_runtime| {
            script_runtime.actor_target_for_guid(source.target_guid, actor_position)
        }) else {
            self.print_combat_attack_whiff(
                source.actor_guid,
                source.target_guid,
                "ai",
                "missing_target",
                None,
                source.range,
                started_at,
                now,
            );
            return;
        };
        let target_distance = target.distance;
        let target_clearance = script_runtime
            .actor_body_planar_clearance(
                source.actor_guid,
                actor_position,
                source.target_guid,
                target.position,
            )
            .unwrap_or(target_distance);
        if source.weapon_attack_flags & 4 != 0 && source.weapon_attack_flags & 1 == 0 {
            let release_range = source.range_far.unwrap_or(source.range);
            if let Some(reason) =
                attack_range_failure_reason(target_clearance, source.min_range, release_range)
            {
                self.print_combat_attack_whiff(
                    source.actor_guid,
                    source.target_guid,
                    "ai",
                    reason,
                    Some(target_clearance),
                    source.range,
                    started_at,
                    now,
                );
                return;
            }
        }
        if source.weapon_attack_flags & 4 != 0 {
            let (ammo_ready, reloaded_ammo_guid) = self
                .script_runtime
                .as_mut()
                .map(|runtime| {
                    runtime.weapon_projectile_ammo_ready(source.actor_guid, source.attack_mode)
                })
                .unwrap_or((false, None));
            if let Some(ammo_guid) = reloaded_ammo_guid {
                let _ = self.consume_thing_foley_rng(ammo_guid, ITEM_USE_FOLEY_MODE);
            }
            if !ammo_ready {
                let weapon_guid = self
                    .script_runtime
                    .as_ref()
                    .and_then(|runtime| runtime.actor_active_weapon_item(source.actor_guid))
                    .map(|(guid, _)| guid);
                if let Some(weapon_guid) = weapon_guid {
                    let _ =
                        self.consume_thing_foley_rng(weapon_guid, WEAPON_OUT_OF_AMMO_FOLEY_MODE);
                }
                self.print_combat_attack_whiff(
                    source.actor_guid,
                    source.target_guid,
                    "ai",
                    "out_of_ammo",
                    Some(target_distance),
                    source.range,
                    started_at,
                    now,
                );
                return;
            }
            if source.weapon_attack_flags & 1 == 0 {
                let outcome = self.resolve_direct_weapon_hit(
                    source.actor_guid,
                    target.clone(),
                    source.damage,
                    source.weapon_attack_flags,
                    source.damage_type,
                    source.weapon_script_class_name.as_deref(),
                );
                if source.weapon_attack_flags & 0x20 != 0
                    && let Some(runtime) = &mut self.script_runtime
                {
                    let _ = runtime.consume_active_weapon_item_charge(source.actor_guid, 1);
                }
                match outcome {
                    WindowDirectWeaponHitOutcome::Miss(hit_margin) => {
                        self.print_combat_attack_whiff(
                            source.actor_guid,
                            target.actor_guid,
                            "ai",
                            "direct_miss",
                            Some(target_distance),
                            source.range,
                            started_at,
                            now,
                        );
                        self.console.runtime.print(format!(
                            "combat_direct_weapon actor={} target={} kind=ai hit_margin={} result=miss",
                            source.actor_guid, target.actor_guid, hit_margin
                        ));
                    }
                    WindowDirectWeaponHitOutcome::Staked(hit_margin) => {
                        self.console.runtime.print(format!(
                            "combat_direct_weapon actor={} target={} kind=ai hit_margin={} result=stake",
                            source.actor_guid, target.actor_guid, hit_margin
                        ));
                    }
                    WindowDirectWeaponHitOutcome::Hit { hit_margin, report } => {
                        self.console.runtime.print(format!(
                            "combat_direct_weapon actor={} target={} kind=ai hit_margin={} damage={:.1} health={:.1}->{:.1} killed={}",
                            source.actor_guid,
                            report.target.actor_guid,
                            hit_margin,
                            report.damage,
                            report.old_health,
                            report.new_health,
                            report.killed,
                        ));
                    }
                }
                self.emit_pending_console_output();
                return;
            }
            let projectile_target_position = self
                .script_runtime
                .as_ref()
                .map(|runtime| {
                    runtime.projectile_target_aim_position(target.actor_guid, target.position)
                })
                .unwrap_or(target.position);
            let (launch_position, world_velocity, shot_direction) = self.projectile_launch_state(
                source.actor_guid,
                source.motion_mode,
                projectile_target_position,
                actor_position,
                source.projectile_velocity,
                source.projectile_speed,
                source.weapon_accuracy,
            );
            let projectile_report = {
                let Some(script_runtime) = &mut self.script_runtime else {
                    return;
                };
                script_runtime.fire_projectile_at_target(
                    source.actor_guid,
                    source.projectile_template_name.as_deref(),
                    target.actor_guid,
                )
            };
            if let Some(projectile_guid) = projectile_report.projectile_guid {
                self.launch_active_projectile(
                    WindowProjectileSource::Npc(WindowNpcProjectileSource::from(&source)),
                    projectile_guid,
                    target.actor_guid,
                    target_distance,
                    projectile_report,
                    launch_position,
                    world_velocity,
                    shot_direction,
                    now,
                );
                if source.weapon_attack_flags & 0x20 != 0
                    && let Some(script_runtime) = &mut self.script_runtime
                {
                    let _ = script_runtime.consume_active_weapon_item_charge(source.actor_guid, 1);
                }
                return;
            }
            if source.weapon_attack_flags & 0x20 != 0
                && let Some(script_runtime) = &mut self.script_runtime
            {
                let _ = script_runtime.consume_active_weapon_item_charge(source.actor_guid, 1);
            }
            return;
        }
        if let Some(clearance) = self.melee_blow_out_of_reach(
            source.actor_guid,
            actor_position,
            source.target_guid,
            target.position,
            source.range_far.unwrap_or(source.range),
        ) {
            self.play_melee_contact_foley(source.actor_guid, None);
            self.print_combat_attack_whiff(
                source.actor_guid,
                source.target_guid,
                "ai",
                "out_of_reach",
                clearance,
                source.range,
                started_at,
                now,
            );
            return;
        }
        let special_action_selected = self
            .script_runtime
            .as_mut()
            .and_then(|script_runtime| {
                script_runtime.consume_melee_special_action_roll(
                    target.actor_guid,
                    source.weapon_attack_flags,
                    source.weapon_special_action_probability,
                )
            })
            .unwrap_or(false);
        if special_action_selected
            && self.try_start_melee_special_action(
                source.actor_guid,
                target.actor_guid,
                source.weapon_special_action_type,
                source.weapon_special_action_value,
                now,
            )
        {
            return;
        }
        let melee_hit_margin = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            script_runtime.melee_attack_margin(
                source.actor_guid,
                target.actor_guid,
                source.weapon_accuracy,
            )
        };
        if melee_hit_margin <= 0 {
            self.play_melee_contact_foley(source.actor_guid, None);
            self.print_combat_attack_whiff(
                source.actor_guid,
                target.actor_guid,
                "ai",
                "melee_miss",
                Some(target_distance),
                source.range,
                started_at,
                now,
            );
            self.react_to_melee_miss(target.actor_guid, source.actor_guid);
            return;
        }
        let (melee_damage, staked, stake_effects) = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            let damage = script_runtime.melee_weapon_damage(
                source.actor_guid,
                source.damage,
                source.weapon_attack_flags,
            );
            let damage = script_runtime.melee_damage_with_criticals(
                target.actor_guid,
                source.weapon_attack_flags,
                melee_hit_margin,
                damage,
            );
            let (staked, mut effects) = script_runtime.try_stake_actor(
                target.actor_guid,
                source.weapon_attack_flags,
                melee_hit_margin,
            );
            let damage = if staked {
                0.0
            } else {
                {
                    let (damage, soak_effects) = script_runtime.melee_damage_after_soak(
                        target.actor_guid,
                        source.actor_guid,
                        source.damage_type,
                        damage,
                    );
                    GameRuntime::merge_script_effects(&mut effects, soak_effects);
                    damage
                }
            };
            (damage, staked, effects)
        };
        self.apply_window_script_effects("combat_stake", stake_effects);
        if staked {
            return;
        }
        let (projectile_report, report) = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            let target_guid = target.actor_guid;
            (
                script_runtime.fire_projectile_at_target(
                    source.actor_guid,
                    source.projectile_template_name.as_deref(),
                    target_guid,
                ),
                script_runtime.damage_actor_after_filter(
                    target,
                    melee_damage,
                    source.damage_type,
                    source.actor_guid,
                    source.weapon_script_class_name.as_deref(),
                    ScriptEffects::default(),
                ),
            )
        };
        self.play_melee_contact_foley(
            source.actor_guid,
            Some((report.target.actor_guid, report.damage)),
        );
        if report.killed {
            self.play_actor_death_motion(report.target.actor_guid);
        }
        let moved_drawables = self.apply_script_render_updates(&projectile_report.render_updates)
            + self.apply_script_render_updates(&report.render_updates);
        let new_world_commands = projectile_report.new_world_commands + report.new_world_commands;
        let render_update_count =
            projectile_report.render_updates.len() + report.render_updates.len();
        self.console.runtime.print(format!(
            "combat_ai_attack actor={} target={} attack_mode={} distance={:.1} range={:.1} cooldown_ms={} ai={} ai_attack_type={} ai_attack_flags=0x{:x} ai_alt={:.2} ai_chase={:.1} ai_break={:.1} weapon={} projectile={} projectile_guid={} damage={:.1} damage_type={} health={:.1}->{:.1} killed={} new_commands={} render_updates={} moved_drawables={}",
            source.actor_guid,
            report.target.actor_guid,
            source.attack_mode,
            target_distance,
            source.range,
            source.cooldown.as_millis(),
            source.ai_class_name.as_deref().unwrap_or("none"),
            source.ai_attack_type.unwrap_or(0),
            source.ai_attack_flags.unwrap_or(0),
            source.ai_attack_alt_probability.unwrap_or(0.0),
            source.ai_chase_distance.unwrap_or(0.0),
            source.ai_break_distance.unwrap_or(0.0),
            source.weapon_template_name.as_deref().unwrap_or("none"),
            source.projectile_template_name.as_deref().unwrap_or("none"),
            projectile_report.projectile_guid.unwrap_or(0),
            report.damage,
            source.damage_type,
            report.old_health,
            report.new_health,
            report.killed,
            new_world_commands,
            render_update_count,
            moved_drawables,
        ));
        if new_world_commands != 0
            && let Some(script_runtime) = &self.script_runtime
        {
            self.sequence_exit_state
                .apply_script_runtime(script_runtime);
        }
        self.console_print_script_sequence_events(&report.sequence_events);
        self.apply_script_sequence_events(&report.sequence_events);
        if report.damage > 0.0 && self.is_player_side_actor_guid(report.target.actor_guid) {
            let effects =
                self.set_party_assist_attack_target(report.target.actor_guid, source.actor_guid);
            self.apply_window_script_effects("script_party_assist", effects);
        }
        self.emit_pending_console_output();
    }

    /// A blow that misses is a hostile act all the same.
    fn react_to_melee_miss(&mut self, target_guid: i32, attacker_guid: i32) {
        let effects = self
            .script_runtime
            .as_mut()
            .map(|runtime| runtime.apply_ai_hostile_event(target_guid, attacker_guid))
            .unwrap_or_default();
        self.apply_window_script_effects("combat_melee_miss", effects);
    }

    /// A melee blow lands only on a target still within the weapon's reach when it
    /// falls: bodies that no longer share height, or stand farther apart than the
    /// reach, are missed. Returns the clearance the blow fell short at.
    pub(crate) fn melee_blow_out_of_reach(
        &self,
        attacker_guid: i32,
        attacker_position: [f32; 3],
        target_guid: i32,
        target_position: [f32; 3],
        reach: f32,
    ) -> Option<Option<f32>> {
        let script_runtime = self.script_runtime.as_ref()?;
        match script_runtime.actor_body_planar_clearance(
            attacker_guid,
            attacker_position,
            target_guid,
            target_position,
        ) {
            Some(clearance) if clearance <= reach => None,
            clearance => Some(clearance),
        }
    }

    pub(crate) fn print_combat_attack_whiff(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
        kind: &str,
        reason: &str,
        distance: Option<f32>,
        range: f32,
        started_at: Instant,
        now: Instant,
    ) {
        match distance {
            Some(distance) => self.console.runtime.print(format!(
                "combat_attack_whiff actor={} target={} kind={} reason={} distance={:.1} range={:.1} elapsed_ms={}",
                actor_guid,
                target_guid,
                kind,
                reason,
                distance,
                range,
                now.duration_since(started_at).as_millis(),
            )),
            None => self.console.runtime.print(format!(
                "combat_attack_whiff actor={} target={} kind={} reason={} range={:.1} elapsed_ms={}",
                actor_guid,
                target_guid,
                kind,
                reason,
                range,
                now.duration_since(started_at).as_millis(),
            )),
        }
    }
}
