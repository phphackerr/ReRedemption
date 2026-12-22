//! Projectile impacts against things and surfaces.

use super::*;

pub(crate) fn projectile_surface_foley_mode(material_foley_id: u8) -> Option<&'static str> {
    const MODES: [&str; 10] = [
        "walk_carpet",
        "walk_dirt",
        "walk_metal",
        "walk_puddle",
        "walk_snow",
        "walk_stone",
        "walk_street",
        "walk_wood",
        "walk_woodcreaky",
        "run_carpet",
    ];
    MODES.get(usize::from(material_foley_id)).copied()
}

pub(crate) fn projectile_hit_foley_mode(hit_sound_class: i32) -> Option<&'static str> {
    const MODES: [&str; 10] = [
        "hitflesh",
        "hitstone",
        "hitmetal",
        "hitleather",
        "hitcloth",
        "hitmail",
        "hitmagic",
        "hitkevlar",
        "hitwood",
        "hitbone",
    ];
    usize::try_from(hit_sound_class)
        .ok()
        .and_then(|index| MODES.get(index).copied())
}

impl WindowShell {
    pub(crate) fn projectile_surface_foley_has_multiple_variants(
        &mut self,
        projectile: &WindowActiveProjectile,
        material_foley_id: u8,
    ) -> bool {
        let Some(mode_name) = projectile_surface_foley_mode(material_foley_id) else {
            return false;
        };
        self.projectile_foley_has_multiple_variants(projectile, mode_name)
    }

    pub(crate) fn consume_projectile_surface_foley_rng(
        &mut self,
        projectile: &WindowActiveProjectile,
        material_foley_id: u8,
    ) -> bool {
        if !self.projectile_surface_foley_has_multiple_variants(projectile, material_foley_id) {
            return false;
        }
        if let Some(runtime) = &mut self.script_runtime {
            let _ = runtime.next_game_random_unit();
            return true;
        }
        false
    }

    pub(crate) fn consume_projectile_hit_foley_rng(
        &mut self,
        projectile: &WindowActiveProjectile,
        hit_sound_class: i32,
    ) -> bool {
        let Some(mode_name) = projectile_hit_foley_mode(hit_sound_class) else {
            return false;
        };
        if !self.projectile_foley_has_multiple_variants(projectile, mode_name) {
            return false;
        }
        if let Some(runtime) = &mut self.script_runtime {
            let _ = runtime.next_game_random_unit();
            return true;
        }
        false
    }

    pub(crate) fn consume_projectile_wall_effect_rng(
        &mut self,
        projectile: &WindowActiveProjectile,
    ) -> bool {
        if projectile.source.projectile_world_effect().is_none() {
            return false;
        }
        if let Some(runtime) = &mut self.script_runtime {
            // Projectile surface hits call rand() once whenever generic Thing
            // modifier 0xF4 is set on the projectile.
            let _ = runtime.next_game_random_unit();
            return true;
        }
        false
    }

    pub(crate) fn resolve_player_projectile_impact(
        &mut self,
        source: WindowPlayerProjectileSource,
        impact: WindowActiveProjectile,
        hit_guid: i32,
        impact_distance: f32,
        now: Instant,
    ) {
        let Some(target) = self.script_runtime.as_ref().and_then(|script_runtime| {
            script_runtime.actor_target_for_guid(hit_guid, impact.position)
        }) else {
            self.print_projectile_whiff(
                source.player_guid,
                impact.projectile_guid,
                hit_guid,
                "player",
                "missing_hit_actor",
                impact.fired_at,
                now,
            );
            return;
        };
        let (projectile_hit_margin, projectile_damage, stake_triggered, stake_effects) = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            let hit_margin =
                script_runtime.projectile_attack_margin(source.player_guid, target.actor_guid);
            let projectile_damage = projectile_critical_damage(
                script_runtime.game_projectile_damage(source.damage),
                hit_margin,
            );
            let (stake_triggered, stake_effects) = script_runtime.try_projectile_stake_actor(
                target.actor_guid,
                source.projectile_flags,
                hit_margin,
            );
            (
                hit_margin,
                projectile_damage,
                stake_triggered,
                stake_effects,
            )
        };
        if stake_triggered {
            self.apply_window_script_effects("combat_projectile_stake", stake_effects);
            self.console.runtime.print(format!(
                "combat_projectile_stake actor={} target={} kind=player projectile_guid={} hit_margin={}",
                source.player_guid, target.actor_guid, impact.projectile_guid, projectile_hit_margin
            ));
            self.emit_pending_console_output();
            return;
        }
        let (report, projectile_damage_type) = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            let damage_type = script_runtime.game_projectile_damage_type(
                target.actor_guid,
                source.projectile_flags,
                projectile_hit_margin,
                source.damage_type,
            );
            (
                script_runtime.damage_actor_with_filter_source(
                    target,
                    projectile_damage,
                    damage_type,
                    impact.projectile_guid,
                    source.player_guid,
                    source.weapon_script_class_name.as_deref(),
                ),
                damage_type,
            )
        };
        let hit_sound_class = self.script_runtime.as_ref().map_or(0, |runtime| {
            runtime.projectile_actor_hit_sound_class(report.target.actor_guid, report.damage)
        });
        let _ = self.consume_projectile_hit_foley_rng(&impact, hit_sound_class);
        if report.killed
            && let Some(script_runtime) = &mut self.script_runtime
        {
            script_runtime.clear_actor_combat_target(source.player_guid);
        }
        if let Some(runtime) = &mut self.script_runtime {
            runtime.tell_what_hurt(
                report.target.actor_guid,
                HurtBy::Shot {
                    at: impact.position,
                },
            );
        }
        let moved_drawables = self.apply_script_render_updates(&report.render_updates);
        self.console.runtime.print(format!(
            "combat_projectile_impact actor={} target={} kind=player projectile_guid={} projectile={} distance={:.1} flight_ms={} weapon={} damage={:.1} damage_type={} hit_margin={} health={:.1}->{:.1} killed={} new_commands={} render_updates={} moved_drawables={}",
            source.player_guid,
            report.target.actor_guid,
            impact.projectile_guid,
            source.projectile_template_name.as_deref().unwrap_or("none"),
            impact_distance,
            now.duration_since(impact.fired_at).as_millis(),
            source.weapon_template_name.as_deref().unwrap_or("none"),
            report.damage,
            projectile_damage_type,
            projectile_hit_margin,
            report.old_health,
            report.new_health,
            report.killed,
            report.new_world_commands,
            report.render_updates.len(),
            moved_drawables,
        ));
        if report.new_world_commands != 0
            && let Some(script_runtime) = &self.script_runtime
        {
            self.sequence_exit_state
                .apply_script_runtime(script_runtime);
        }
        self.console_print_script_sequence_events(&report.sequence_events);
        self.apply_script_sequence_events(&report.sequence_events);
        self.emit_pending_console_output();
    }

    pub(crate) fn resolve_npc_projectile_impact(
        &mut self,
        source: WindowNpcProjectileSource,
        impact: WindowActiveProjectile,
        hit_guid: i32,
        impact_distance: f32,
        now: Instant,
    ) {
        let Some(player_position) = self.player_position_for_interaction() else {
            return;
        };
        let Some(script_runtime) = &self.script_runtime else {
            return;
        };
        let Some(_actor_position) = script_runtime.actor_position(source.actor_guid) else {
            self.print_projectile_whiff(
                source.actor_guid,
                impact.projectile_guid,
                hit_guid,
                "ai",
                "missing_actor_position",
                impact.fired_at,
                now,
            );
            return;
        };
        let player_guid = script_runtime.current_player_guid();
        if hit_guid == player_guid {
            let Some((old_player_health, player_max_health)) = self
                .player
                .as_ref()
                .map(|player| (player.health, player.max_health))
            else {
                return;
            };
            if player_guid == 0 {
                self.print_projectile_whiff(
                    source.actor_guid,
                    impact.projectile_guid,
                    hit_guid,
                    "ai",
                    "missing_player",
                    impact.fired_at,
                    now,
                );
                return;
            }
            let distance = impact_distance;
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
            let projectile_hit_margin =
                script_runtime.projectile_attack_margin(source.actor_guid, target.actor_guid);
            let projectile_damage = projectile_critical_damage(
                script_runtime.game_projectile_damage(source.damage),
                projectile_hit_margin,
            );
            let (stake_triggered, stake_effects) = script_runtime.try_projectile_stake_actor(
                target.actor_guid,
                source.projectile_flags,
                projectile_hit_margin,
            );
            if stake_triggered {
                self.apply_window_script_effects("combat_projectile_stake", stake_effects);
                self.console.runtime.print(format!(
                    "combat_projectile_stake actor={} target=player:{} kind=ai projectile_guid={} hit_margin={}",
                    source.actor_guid, hit_guid, impact.projectile_guid, projectile_hit_margin
                ));
                self.emit_pending_console_output();
                return;
            }
            let (report, projectile_damage_type, hit_sound_class) = {
                let Some(script_runtime) = &mut self.script_runtime else {
                    return;
                };
                let projectile_damage_type = script_runtime.game_projectile_damage_type(
                    target.actor_guid,
                    source.projectile_flags,
                    projectile_hit_margin,
                    source.damage_type,
                );
                let report = script_runtime.damage_actor_with_filter_source(
                    target,
                    projectile_damage,
                    projectile_damage_type,
                    impact.projectile_guid,
                    source.actor_guid,
                    source.weapon_script_class_name.as_deref(),
                );
                let hit_sound_class = script_runtime
                    .projectile_actor_hit_sound_class(report.target.actor_guid, report.damage);
                (report, projectile_damage_type, hit_sound_class)
            };
            let _ = self.consume_projectile_hit_foley_rng(&impact, hit_sound_class);
            let new_player_health = report.new_health.clamp(0.0, player_max_health);
            if let Some(player) = &mut self.player {
                player.health = new_player_health;
            }
            if let Some(runtime) = &mut self.script_runtime {
                runtime.tell_what_hurt(
                    player_guid,
                    HurtBy::Shot {
                        at: impact.position,
                    },
                );
            }
            let moved_drawables = self.apply_script_render_updates(&report.render_updates);
            self.console.runtime.print(format!(
                "combat_projectile_impact actor={} target=player:{} kind=ai projectile_guid={} projectile={} distance={:.1} flight_ms={} weapon={} damage={:.1} damage_type={} hit_margin={} player_health={:.1}->{:.1} killed={} new_commands={} render_updates={} moved_drawables={}",
                source.actor_guid,
                hit_guid,
                impact.projectile_guid,
                source.projectile_template_name.as_deref().unwrap_or("none"),
                distance,
                now.duration_since(impact.fired_at).as_millis(),
                source.weapon_template_name.as_deref().unwrap_or("none"),
                report.damage,
                projectile_damage_type,
                projectile_hit_margin,
                old_player_health,
                new_player_health,
                report.killed,
                report.new_world_commands,
                report.render_updates.len(),
                moved_drawables,
            ));
            if report.new_world_commands != 0
                && let Some(script_runtime) = &self.script_runtime
            {
                self.sequence_exit_state
                    .apply_script_runtime(script_runtime);
            }
            self.console_print_script_sequence_events(&report.sequence_events);
            self.apply_script_sequence_events(&report.sequence_events);
            if report.killed {
                self.console.runtime.print("combat_player_down");
            }
            if report.damage > 0.0 {
                let effects = self.set_party_assist_attack_target(hit_guid, source.actor_guid);
                self.apply_window_script_effects("script_party_assist", effects);
            }
            self.emit_pending_console_output();
            return;
        }

        let Some(target) = self.script_runtime.as_ref().and_then(|script_runtime| {
            script_runtime.actor_target_for_guid(hit_guid, impact.position)
        }) else {
            self.print_projectile_whiff(
                source.actor_guid,
                impact.projectile_guid,
                hit_guid,
                "ai",
                "missing_target",
                impact.fired_at,
                now,
            );
            return;
        };
        let (projectile_hit_margin, projectile_damage, stake_triggered, stake_effects) = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            let hit_margin =
                script_runtime.projectile_attack_margin(source.actor_guid, target.actor_guid);
            let projectile_damage = projectile_critical_damage(
                script_runtime.game_projectile_damage(source.damage),
                hit_margin,
            );
            let (stake_triggered, stake_effects) = script_runtime.try_projectile_stake_actor(
                target.actor_guid,
                source.projectile_flags,
                hit_margin,
            );
            (
                hit_margin,
                projectile_damage,
                stake_triggered,
                stake_effects,
            )
        };
        if stake_triggered {
            self.apply_window_script_effects("combat_projectile_stake", stake_effects);
            self.console.runtime.print(format!(
                "combat_projectile_stake actor={} target={} kind=ai projectile_guid={} hit_margin={}",
                source.actor_guid, target.actor_guid, impact.projectile_guid, projectile_hit_margin
            ));
            self.emit_pending_console_output();
            return;
        }
        let (report, projectile_damage_type) = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            let damage_type = script_runtime.game_projectile_damage_type(
                target.actor_guid,
                source.projectile_flags,
                projectile_hit_margin,
                source.damage_type,
            );
            (
                script_runtime.damage_actor_with_filter_source(
                    target,
                    projectile_damage,
                    damage_type,
                    impact.projectile_guid,
                    source.actor_guid,
                    source.weapon_script_class_name.as_deref(),
                ),
                damage_type,
            )
        };
        let hit_sound_class = self.script_runtime.as_ref().map_or(0, |runtime| {
            runtime.projectile_actor_hit_sound_class(report.target.actor_guid, report.damage)
        });
        let _ = self.consume_projectile_hit_foley_rng(&impact, hit_sound_class);
        if let Some(runtime) = &mut self.script_runtime {
            runtime.tell_what_hurt(
                report.target.actor_guid,
                HurtBy::Shot {
                    at: impact.position,
                },
            );
        }
        let moved_drawables = self.apply_script_render_updates(&report.render_updates);
        self.console.runtime.print(format!(
            "combat_projectile_impact actor={} target={} kind=ai projectile_guid={} projectile={} distance={:.1} flight_ms={} weapon={} damage={:.1} damage_type={} hit_margin={} health={:.1}->{:.1} killed={} new_commands={} render_updates={} moved_drawables={}",
            source.actor_guid,
            report.target.actor_guid,
            impact.projectile_guid,
            source.projectile_template_name.as_deref().unwrap_or("none"),
            impact_distance,
            now.duration_since(impact.fired_at).as_millis(),
            source.weapon_template_name.as_deref().unwrap_or("none"),
            report.damage,
            projectile_damage_type,
            projectile_hit_margin,
            report.old_health,
            report.new_health,
            report.killed,
            report.new_world_commands,
            report.render_updates.len(),
            moved_drawables,
        ));
        if report.new_world_commands != 0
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

    pub(crate) fn resolve_script_projectile_impact(
        &mut self,
        source: WindowScriptProjectileSource,
        impact: WindowActiveProjectile,
        hit_guid: i32,
        impact_distance: f32,
        now: Instant,
    ) {
        let Some(target) = self.script_runtime.as_ref().and_then(|script_runtime| {
            script_runtime.actor_target_for_guid(hit_guid, impact.position)
        }) else {
            self.print_projectile_whiff(
                source.owner_guid,
                impact.projectile_guid,
                hit_guid,
                "script",
                "missing_hit_actor",
                impact.fired_at,
                now,
            );
            return;
        };
        let (hit_margin, damage, stake_triggered, stake_effects) = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            let hit_margin =
                script_runtime.projectile_attack_margin(source.owner_guid, target.actor_guid);
            let damage = projectile_critical_damage(
                script_runtime.game_projectile_damage(source.damage),
                hit_margin,
            );
            let (stake_triggered, stake_effects) = script_runtime.try_projectile_stake_actor(
                target.actor_guid,
                source.projectile_flags,
                hit_margin,
            );
            (hit_margin, damage, stake_triggered, stake_effects)
        };
        if stake_triggered {
            self.apply_window_script_effects("combat_projectile_stake", stake_effects);
            self.console.runtime.print(format!(
                "combat_projectile_stake actor={} target={} kind=script projectile_guid={} hit_margin={}",
                source.owner_guid, target.actor_guid, impact.projectile_guid, hit_margin,
            ));
            self.emit_pending_console_output();
            return;
        }
        let (report, damage_type) = {
            let Some(script_runtime) = &mut self.script_runtime else {
                return;
            };
            let damage_type = script_runtime.game_projectile_damage_type(
                target.actor_guid,
                source.projectile_flags,
                hit_margin,
                source.damage_type,
            );
            (
                script_runtime.damage_actor_with_filter_source(
                    target,
                    damage,
                    damage_type,
                    impact.projectile_guid,
                    source.owner_guid,
                    None,
                ),
                damage_type,
            )
        };
        let hit_sound_class = self.script_runtime.as_ref().map_or(0, |runtime| {
            runtime.projectile_actor_hit_sound_class(report.target.actor_guid, report.damage)
        });
        let _ = self.consume_projectile_hit_foley_rng(&impact, hit_sound_class);
        if let Some(runtime) = &mut self.script_runtime {
            runtime.tell_what_hurt(
                report.target.actor_guid,
                HurtBy::Shot {
                    at: impact.position,
                },
            );
        }
        if self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.current_player_guid() == report.target.actor_guid)
            && let Some(player) = &mut self.player
        {
            player.health = report.new_health.clamp(0.0, player.max_health);
        }
        let moved_drawables = self.apply_script_render_updates(&report.render_updates);
        self.console.runtime.print(format!(
            "combat_projectile_impact actor={} target={} kind=script projectile_guid={} projectile={} distance={:.1} flight_ms={} damage={:.1} damage_type={} hit_margin={} health={:.1}->{:.1} killed={} new_commands={} render_updates={} moved_drawables={}",
            source.owner_guid,
            report.target.actor_guid,
            impact.projectile_guid,
            source.projectile_template_name.as_deref().unwrap_or("none"),
            impact_distance,
            now.duration_since(impact.fired_at).as_millis(),
            report.damage,
            damage_type,
            hit_margin,
            report.old_health,
            report.new_health,
            report.killed,
            report.new_world_commands,
            report.render_updates.len(),
            moved_drawables,
        ));
        if report.new_world_commands != 0
            && let Some(script_runtime) = &self.script_runtime
        {
            self.sequence_exit_state
                .apply_script_runtime(script_runtime);
        }
        self.console_print_script_sequence_events(&report.sequence_events);
        self.apply_script_sequence_events(&report.sequence_events);
        self.emit_pending_console_output();
    }
}
