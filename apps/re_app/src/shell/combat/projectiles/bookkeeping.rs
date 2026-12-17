//! Projectile bookkeeping.

use super::*;

impl WindowShell {
    pub(crate) fn finish_active_projectile_runtime(&mut self, projectile_guid: i32) {
        if let Some(script_runtime) = &mut self.script_runtime {
            script_runtime.mark_projectile_removed(projectile_guid);
        }
        self.apply_particle_control_update(&ScriptRenderUpdate::ParticleThingRemoved {
            thing_guid: projectile_guid,
        });
    }

    pub(crate) fn projectile_foley_has_multiple_variants(
        &mut self,
        projectile: &WindowActiveProjectile,
        mode_name: &str,
    ) -> bool {
        let live_foley_name = self
            .actor_shape_shift_foley_names
            .get(&projectile.projectile_guid)
            .cloned()
            .or_else(|| {
                self.script_runtime
                    .as_ref()
                    .and_then(|runtime| runtime.thing_foley_name(projectile.projectile_guid))
            });
        let template_foley_name = if live_foley_name.is_none() {
            projectile
                .source
                .projectile_template_name()
                .and_then(|template_name| {
                    let template_files = self
                        .render_build_cache
                        .template_files(&self.provider)
                        .ok()?;
                    let template = re_formats::find_not_template(&template_files, template_name)?;
                    let modifiers =
                        re_formats::flatten_not_template_modifiers(&template_files, template)
                            .ok()?;
                    modifiers
                        .iter()
                        .find(|modifier| modifier.modifier_type == 0x06)
                        .map(|modifier| modifier.payload_string.trim().to_owned())
                        .filter(|name| !name.is_empty())
                })
        } else {
            None
        };
        let Some(foley_name) = live_foley_name.or(template_foley_name) else {
            return false;
        };
        let path = foley_asset_path(&foley_name);
        let Ok(blob) = self.provider.open(&path, re_assets::AssetClass::Sound) else {
            return false;
        };
        let text = String::from_utf8_lossy(&blob.bytes);
        loaded_foley_mode_has_multiple_variants(&self.provider, &text, mode_name)
    }

    pub(crate) fn expire_active_projectile_if_needed(
        &mut self,
        projectile: &WindowActiveProjectile,
        now: Instant,
    ) -> bool {
        if projectile
            .expires_at
            .is_some_and(|expires_at| now > expires_at)
        {
            let should_explode =
                projectile.source.projectile_flags() & PROJECTILE_FLAG_EXPLODE_ON_TIMER != 0;
            let explosion_template = projectile
                .source
                .projectile_explosion_template()
                .map(str::to_owned);
            let exploded = self.spawn_active_projectile_explosion(
                projectile,
                PROJECTILE_FLAG_EXPLODE_ON_TIMER,
                now,
            );
            self.finish_active_projectile_runtime(projectile.projectile_guid);
            self.console.runtime.print(format!(
                "combat_projectile_expire actor={} projectile_guid={} explode={} spawned={} explosion={}",
                projectile.source.attacker_guid(),
                projectile.projectile_guid,
                should_explode,
                exploded,
                explosion_template.as_deref().unwrap_or("none"),
            ));
            return true;
        }
        false
    }

    pub(crate) fn activate_script_projectile(
        &mut self,
        source_session_index: usize,
        projectile_guid: i32,
        owner_guid: i32,
        template_name_handle: Option<u32>,
        target_guid: Option<i32>,
        target_position_bits: Option<[u32; 3]>,
        fire_offset_bits: Option<[u32; 3]>,
    ) -> bool {
        // A weapon attack flies its own shot; launching it again here would send a second
        // copy of the same projectile from the owner's chest.
        if self.combat.launching_projectile_guid == Some(projectile_guid) {
            return false;
        }
        let template_name = self.script_runtime.as_ref().and_then(|runtime| {
            runtime
                .sessions
                .get(source_session_index)?
                .session
                .script_runtime
                .host()
                .string_value(template_name_handle?)
                .map(str::to_owned)
        });
        let Some(template_name) = template_name else {
            return false;
        };
        let Ok(Some(stats)) = self
            .render_build_cache
            .projectile_template_combat_stats(&self.provider, &template_name)
        else {
            return false;
        };
        let Some(runtime) = self.script_runtime.as_ref() else {
            return false;
        };
        let Some(owner_position) = runtime.thing_position(owner_guid) else {
            return false;
        };
        let mut launch_position =
            runtime.projectile_target_aim_position(owner_guid, owner_position);
        if let Some(offset) = fire_offset_bits.map(|bits| bits.map(f32::from_bits)) {
            let orientation = runtime
                .world_state
                .thing(owner_guid)
                .and_then(|thing| thing.orientation_bits)
                .map(|bits| bits.map(f32::from_bits))
                .unwrap_or([0.0; 3]);
            if let Some(offset) =
                re_scene::thing_transform_vector_for_orientation(orientation, offset)
            {
                for index in 0..3 {
                    launch_position[index] += offset[index];
                }
            }
        }
        let target_position = if let Some(target_guid) = target_guid {
            let Some(position) = runtime.thing_position(target_guid) else {
                return false;
            };
            runtime.projectile_target_aim_position(target_guid, position)
        } else if let Some(bits) = target_position_bits {
            bits.map(f32::from_bits)
        } else {
            return false;
        };
        let target_delta =
            glam::Vec3::from_array(target_position) - glam::Vec3::from_array(launch_position);
        let shot_direction = target_delta.try_normalize().unwrap_or(glam::Vec3::Y);
        let local_velocity = stats.velocity.unwrap_or([0.0; 3]);
        let world_velocity =
            projectile_world_velocity(launch_position, target_position, local_velocity)
                .unwrap_or(local_velocity);
        let source = WindowProjectileSource::from_script_template(owner_guid, template_name, stats);
        self.launch_active_projectile(
            source,
            projectile_guid,
            target_guid.unwrap_or(0),
            target_delta.length(),
            ProjectileFireReport::default(),
            launch_position,
            world_velocity,
            shot_direction.to_array(),
            re_core::clock::now(),
        );
        true
    }

    pub(crate) fn print_projectile_whiff(
        &mut self,
        actor_guid: i32,
        projectile_guid: i32,
        target_guid: i32,
        kind: &str,
        reason: &str,
        fired_at: Instant,
        now: Instant,
    ) {
        self.console.runtime.print(format!(
            "combat_projectile_whiff actor={} target={} kind={} projectile_guid={} reason={} flight_ms={}",
            actor_guid,
            target_guid,
            kind,
            projectile_guid,
            reason,
            now.duration_since(fired_at).as_millis(),
        ));
        self.emit_pending_console_output();
    }
}

impl WindowProjectileSource {
    pub(crate) fn from_script_template(
        owner_guid: i32,
        template_name: String,
        stats: re_scene::ProjectileTemplateCombatStats,
    ) -> Self {
        WindowProjectileSource::Script(WindowScriptProjectileSource {
            owner_guid,
            damage: stats.damage as f32,
            damage_type: stats.damage_type,
            projectile_template_name: Some(template_name),
            projectile_speed: stats.speed,
            projectile_velocity: stats.velocity,
            projectile_flags: stats.flags,
            projectile_explosion_template: stats.explosion_template,
            projectile_lifetime_ms: stats.lifetime_ms,
            projectile_max_distance: stats.max_distance,
            projectile_physics_flags: stats.physics_flags,
            projectile_restitution: stats.restitution,
            projectile_gravity: stats.gravity,
            projectile_world_effect: stats.world_effect,
        })
    }
}
