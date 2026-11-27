//! Weapon state, ammo and reloads.

use super::*;

pub(crate) enum WindowDirectWeaponHitOutcome {
    Miss(i32),
    Staked(i32),
    Hit {
        hit_margin: i32,
        report: CombatReport,
    },
}

impl WindowShell {
    pub(crate) fn resolve_direct_weapon_hit(
        &mut self,
        attacker_guid: i32,
        target: CombatTarget,
        weapon_damage_rating: f32,
        weapon_attack_flags: u32,
        damage_type: i32,
        weapon_script_class_name: Option<&str>,
    ) -> WindowDirectWeaponHitOutcome {
        let (hit_margin, damage, staked, effects) = {
            let Some(runtime) = &mut self.script_runtime else {
                return WindowDirectWeaponHitOutcome::Miss(0);
            };
            runtime.direct_weapon_hit_roll(
                attacker_guid,
                target.actor_guid,
                weapon_damage_rating,
                weapon_attack_flags,
                damage_type,
            )
        };

        if hit_margin <= 0 {
            // The projectile-hit miss path calls Foley mode 5 on the attacker thing itself.
            let _ = self.consume_thing_foley_rng(attacker_guid, WEAPON_SWING_FOLEY_MODE);
            let ai_effects =
                self.script_runtime
                    .as_mut()
                    .map_or_else(ScriptEffects::default, |runtime| {
                        // A direct miss is forwarded to AI event 3 when the target owns AI state.
                        runtime.apply_ai_hostile_event(target.actor_guid, attacker_guid)
                    });
            self.apply_window_script_effects("combat_direct_weapon_miss", ai_effects);
            return WindowDirectWeaponHitOutcome::Miss(hit_margin);
        }

        self.apply_window_script_effects("combat_direct_weapon", effects);
        if staked {
            return WindowDirectWeaponHitOutcome::Staked(hit_margin);
        }

        let report = {
            let Some(runtime) = &mut self.script_runtime else {
                return WindowDirectWeaponHitOutcome::Miss(hit_margin);
            };
            runtime.damage_actor_after_filter(
                target,
                damage,
                damage_type,
                attacker_guid,
                weapon_script_class_name,
                ScriptEffects::default(),
            )
        };
        if report.damage <= 0.0
            && let Some(class_name) = weapon_script_class_name
            && let Some(runtime) = &mut self.script_runtime
        {
            // The weapon hit handler runs after every resolved direct hit, even when
            // soak/invulnerability reduced damage to zero.
            let effects = runtime.dispatch_direct_weapon_hit_zero_damage(
                class_name,
                attacker_guid,
                report.target.actor_guid,
            );
            self.apply_window_script_effects("combat_direct_weapon_hit", effects);
        }
        let hit_sound_class = self.script_runtime.as_ref().map_or(0, |runtime| {
            runtime.projectile_actor_hit_sound_class(report.target.actor_guid, report.damage)
        });
        if let Some(mode_name) = projectile_hit_foley_mode(hit_sound_class) {
            // Unlike a physical projectile, this path plays the target-material hit
            // mode through the attacker Foley object.
            let _ = self.consume_thing_foley_rng(attacker_guid, mode_name);
        }
        if report.killed
            && let Some(runtime) = &mut self.script_runtime
        {
            runtime.clear_actor_combat_target(attacker_guid);
        }
        if report.damage > 0.0 {
            self.play_actor_reaction_motion(report.target.actor_guid, report.killed);
        }
        if self
            .script_runtime
            .as_ref()
            .is_some_and(|runtime| runtime.current_player_guid() == report.target.actor_guid)
            && let Some(player) = &mut self.player
        {
            player.health = report.new_health.clamp(0.0, player.max_health);
        }
        self.apply_script_render_updates(&report.render_updates);
        if report.new_world_commands != 0
            && let Some(runtime) = &self.script_runtime
        {
            self.sequence_exit_state.apply_script_runtime(runtime);
        }
        self.console_print_script_sequence_events(&report.sequence_events);
        self.apply_script_sequence_events(&report.sequence_events);
        WindowDirectWeaponHitOutcome::Hit { hit_margin, report }
    }

    pub(crate) fn apply_actor_weapon_motion_mode(
        &mut self,
        thing_guid: u32,
        motion_set_mode: i32,
        speed: f32,
        looping: bool,
    ) -> bool {
        let weapon_drawable_index = self
            .scene_plan
            .as_ref()
            .and_then(|plan| re_scene::actor_weapon_drawable_index(plan, thing_guid));
        let Some(weapon_drawable_index) = weapon_drawable_index else {
            return false;
        };
        let resolution =
            self.resolve_render_drawable_motion_mode(weapon_drawable_index, motion_set_mode);
        let Some(animation) =
            self.load_render_drawable_motion_animation(weapon_drawable_index, &resolution)
        else {
            return false;
        };
        self.apply_render_drawable_motion_animation(
            weapon_drawable_index,
            animation,
            speed,
            looping,
        )
    }
}
