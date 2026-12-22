//! Projectiles and explosions.

use super::*;

/// A weapon's attack goes on for as long as the mouse button is held.
const WEAPON_FIRES_ON: u32 = 4;

impl GameRuntime {
    pub fn projectile_target_aim_position(
        &self,
        actor_guid: i32,
        base_position: [f32; 3],
    ) -> [f32; 3] {
        let [x, y, z] = base_position;
        [x, y, z + self.thing_top_height(actor_guid) * 0.5]
    }

    /// How long the weapon in hand takes to recover from each round of automatic fire, or
    /// `None` for one that fires once to an order. No haste shortens it.
    pub fn automatic_fire_recovery(&self, actor_guid: i32, attack_mode: u32) -> Option<Duration> {
        let (_, template_name) = self.actor_active_weapon_item(actor_guid)?;
        let stats = self
            .weapon_combat_stats
            .get(&template_name.to_ascii_lowercase())?;
        let mode = stats.attack_modes.get(attack_mode.min(1) as usize)?;
        let recovery_ms = mode.recovery_time_ms.unwrap_or(0).max(0);
        (mode.attack_flags & WEAPON_FIRES_ON != 0)
            .then(|| Duration::from_millis(recovery_ms as u64))
    }

    pub fn weapon_projectile_ammo_ready(
        &mut self,
        actor_guid: i32,
        attack_mode: u32,
    ) -> (bool, Option<i32>) {
        if self.console_switches.contains("freeammo") && actor_guid == self.current_player_guid() {
            return (true, None);
        }
        // Attack contact only blocks a shot when the selected mode has a real
        // magazine (ammo_max != 0), it is empty, and auto-reload fails.
        let Some((weapon_guid, template_name)) = self.actor_active_weapon_item(actor_guid) else {
            return (true, None);
        };
        let Some(stats) = self
            .weapon_combat_stats
            .get(&template_name.to_ascii_lowercase())
            .cloned()
        else {
            return (true, None);
        };
        let selected_index = attack_mode.min(1) as usize;
        let Some(selected) = stats.attack_modes.get(selected_index) else {
            return (true, None);
        };
        let max_ammo = selected.ammo_max.unwrap_or(0);
        if max_ammo == 0 {
            return (true, None);
        }
        let key = (weapon_guid, selected_index as u32);
        let current = *self
            .weapon_attack_ammo_current
            .entry(key)
            .or_insert(selected.ammo_current.unwrap_or(0));
        if current != 0 {
            return (true, None);
        }
        let ammo_type = selected.ammo_type.unwrap_or(0);
        let reloaded_ammo_guid =
            self.reload_weapon_ammo_from_inventory(actor_guid, weapon_guid, &stats, ammo_type);
        let ready = self
            .weapon_attack_ammo_current
            .get(&key)
            .copied()
            .unwrap_or(0)
            != 0;
        (ready, reloaded_ammo_guid)
    }

    pub fn consume_weapon_projectile_ammo(
        &mut self,
        actor_guid: i32,
        attack_mode: u32,
    ) -> Option<([u32; 2], Option<i32>)> {
        if self.console_switches.contains("freeammo") && actor_guid == self.current_player_guid() {
            return None;
        }
        // Ammo consumption only mutates player-owned weapons.
        if !self.world_state.players.contains_key(&actor_guid) {
            return None;
        }
        let (weapon_guid, template_name) = self.actor_active_weapon_item(actor_guid)?;
        let stats = self
            .weapon_combat_stats
            .get(&template_name.to_ascii_lowercase())?
            .clone();
        let selected_index = usize::try_from(attack_mode.min(1)).ok()?;
        let selected = stats.attack_modes.get(selected_index)?;
        let ammo_type = selected.ammo_type.unwrap_or(0);
        let ammo_cost = selected.ammo_cost.unwrap_or(0);

        for (mode_index, mode) in stats.attack_modes.iter().enumerate() {
            if mode.ammo_type.unwrap_or(0) != ammo_type {
                continue;
            }
            let key = (weapon_guid, mode_index as u32);
            let current = self
                .weapon_attack_ammo_current
                .entry(key)
                .or_insert(mode.ammo_current.unwrap_or(0));
            *current = current.saturating_sub(ammo_cost);
        }

        let selected_key = (weapon_guid, selected_index as u32);
        let selected_current = *self
            .weapon_attack_ammo_current
            .entry(selected_key)
            .or_insert(selected.ammo_current.unwrap_or(0));
        let reloaded_ammo_guid = if selected_current == 0 {
            self.reload_weapon_ammo_from_inventory(actor_guid, weapon_guid, &stats, ammo_type)
        } else {
            None
        };

        Some((
            [
                *self
                    .weapon_attack_ammo_current
                    .entry((weapon_guid, 0))
                    .or_insert(stats.attack_modes[0].ammo_current.unwrap_or(0)),
                *self
                    .weapon_attack_ammo_current
                    .entry((weapon_guid, 1))
                    .or_insert(stats.attack_modes[1].ammo_current.unwrap_or(0)),
            ],
            reloaded_ammo_guid,
        ))
    }

    #[cfg(test)]
    pub(crate) fn projectile_first_actor_hit(
        &self,
        owner_guid: i32,
        origin: [f32; 3],
        direction: [f32; 3],
        max_distance: f32,
        current_player_guid: i32,
        current_player_position: [f32; 3],
    ) -> Option<(i32, f32)> {
        self.projectile_first_actor_hit_excluding(
            owner_guid,
            origin,
            direction,
            max_distance,
            current_player_guid,
            current_player_position,
            &BTreeSet::new(),
        )
    }

    pub fn projectile_first_actor_hit_excluding(
        &self,
        owner_guid: i32,
        origin: [f32; 3],
        direction: [f32; 3],
        max_distance: f32,
        current_player_guid: i32,
        current_player_position: [f32; 3],
        excluded_actor_guids: &BTreeSet<i32>,
    ) -> Option<(i32, f32)> {
        let origin = glam::Vec3::from_array(origin);
        let direction = glam::Vec3::from_array(direction).try_normalize()?;
        let ray = ScreenRay {
            origin,
            direction,
            max_distance,
        };
        self.world_state
            .actors
            .values()
            .filter(|actor| {
                actor.guid != owner_guid
                    && !excluded_actor_guids.contains(&actor.guid)
                    && runtime_actor_alive_for_combat(actor)
                    && self.world_state.thing(actor.guid).is_none_or(|thing| {
                        !thing.removed && thing.flags & THING_FLAG_REMOVE == 0
                    })
                    // Projectile thing hits are ignored for Actor/Player targets with
                    // ActorFlags bit 0x10000000.
                    && actor.flags & 0x1000_0000 == 0
            })
            .filter_map(|actor| {
                let position = if actor.guid == current_player_guid {
                    current_player_position
                } else {
                    self.actor_position(actor.guid)?
                };
                let distance = if self.world_state.thing(actor.guid).is_some() {
                    self.ray_distance_to_runtime_thing(ray, actor.guid, position)?
                } else {
                    let shape = actor_pick_shape_from_render_bounds(
                        position,
                        self.actor_render_bounds.get(&actor.guid).copied(),
                    );
                    ray_hits_vertical_cylinder(
                        origin,
                        direction,
                        max_distance,
                        shape.base,
                        shape.radius,
                        shape.height,
                    )?
                };
                Some((actor.guid, distance))
            })
            .min_by(|left, right| left.1.total_cmp(&right.1))
    }

    pub fn projectile_party_player_passthrough(&self, owner_guid: i32, target_guid: i32) -> bool {
        matches!(
            (
                self.thing_game_types.get(&owner_guid).copied(),
                self.thing_game_types.get(&target_guid).copied(),
            ),
            (Some(THING_TYPE_PLAYER), Some(THING_TYPE_PLAYER))
        ) && self
            .world_state
            .actor(owner_guid)
            .is_some_and(|actor| actor.flags & THING_AF_INPARTY != 0)
            && self
                .world_state
                .actor(target_guid)
                .is_some_and(|actor| actor.flags & THING_AF_INPARTY != 0)
    }

    pub fn projectile_first_container_hit(
        &self,
        owner_guid: i32,
        origin: [f32; 3],
        direction: [f32; 3],
        max_distance: f32,
    ) -> Option<(i32, f32)> {
        let direction = glam::Vec3::from_array(direction).try_normalize()?;
        let ray = ScreenRay {
            origin: glam::Vec3::from_array(origin),
            direction,
            max_distance,
        };
        self.thing_game_types
            .iter()
            .filter(|(guid, game_type)| **guid != owner_guid && **game_type == THING_TYPE_CONTAINER)
            .filter_map(|(&guid, _)| {
                let thing = self.world_state.thing(guid)?;
                if thing.removed || thing.flags & THING_FLAG_REMOVE != 0 {
                    return None;
                }
                let position = self.thing_position(guid)?;
                self.ray_distance_to_runtime_thing(ray, guid, position)
                    .map(|distance| (guid, distance))
            })
            .min_by(|left, right| left.1.total_cmp(&right.1))
    }

    pub fn projectile_first_prop_hit(
        &self,
        owner_guid: i32,
        origin: [f32; 3],
        direction: [f32; 3],
        max_distance: f32,
    ) -> Option<(i32, f32)> {
        let direction = glam::Vec3::from_array(direction).try_normalize()?;
        let ray = ScreenRay {
            origin: glam::Vec3::from_array(origin),
            direction,
            max_distance,
        };
        self.thing_game_types
            .iter()
            .filter(|(guid, game_type)| **guid != owner_guid && **game_type == THING_TYPE_PROP)
            .filter_map(|(&guid, _)| {
                let thing = self.world_state.thing(guid)?;
                if thing.removed || thing.flags & THING_FLAG_REMOVE != 0 {
                    return None;
                }
                let position = self.thing_position(guid)?;
                self.ray_distance_to_runtime_thing(ray, guid, position)
                    .map(|distance| (guid, distance))
            })
            .min_by(|left, right| left.1.total_cmp(&right.1))
    }

    pub fn projectile_attack_margin(&mut self, attacker_guid: i32, target_guid: i32) -> i32 {
        let attacker_is_actor = matches!(
            self.thing_game_types.get(&attacker_guid).copied(),
            Some(THING_TYPE_ACTOR | THING_TYPE_PLAYER)
        );
        let attacker_dexterity = if attacker_is_actor {
            self.actor_current_stat_value(attacker_guid, 1)
        } else {
            50.0
        };
        let target_dexterity = self.actor_current_stat_value(target_guid, 1);
        let xoffense = if attacker_is_actor {
            self.actor_additive_effect_type_value(attacker_guid, EFFECT_TYPE_XOFFENSE, 0)
                .filter(|value| value.is_finite())
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let xdefense = self
            .actor_additive_effect_type_value(target_guid, EFFECT_TYPE_XDEFENSE, 0)
            .filter(|value| value.is_finite())
            .unwrap_or(0.0);
        let offense_roll = self.game_random.next_unit();
        let defense_roll = self.game_random.next_unit();
        game_projectile_hit_margin(
            offense_roll,
            defense_roll,
            0.0,
            attacker_dexterity,
            xoffense,
            target_dexterity,
            xdefense,
        )
    }

    pub fn game_projectile_damage_type(
        &self,
        target_guid: i32,
        projectile_flags: u32,
        hit_margin: i32,
        damage_type: i32,
    ) -> i32 {
        projectile_bullet_damage_type(
            projectile_flags,
            self.actor_archetype_value(target_guid),
            hit_margin,
            damage_type,
        )
    }

    pub fn try_projectile_stake_actor(
        &mut self,
        target_guid: i32,
        projectile_flags: u32,
        hit_margin: i32,
    ) -> (bool, ScriptEffects) {
        let effects = ScriptEffects::default();
        if self.world_state.actor(target_guid).is_none() {
            return (false, effects);
        }
        let archetype = self.actor_archetype_value(target_guid);
        if projectile_flags & PROJECTILE_FLAG_STAKING == 0 || hit_margin <= 60 || archetype != 0 {
            return (false, effects);
        }
        let stake_protection = self
            .actor_additive_effect_type_value(target_guid, EFFECT_TYPE_STAKEPROT, 0)
            .filter(|value| value.is_finite())
            .unwrap_or(0.0);
        let roll = self.game_random.next_unit();
        if !projectile_stake_attempt_succeeds(
            projectile_flags,
            hit_margin,
            archetype,
            stake_protection,
            roll,
        ) {
            return (false, effects);
        }

        let (_, effects) = self.apply_stake_actor(target_guid);
        (true, effects)
    }

    pub fn game_projectile_damage(&mut self, damage_rating: f32) -> f32 {
        let rating = if damage_rating.is_finite() {
            damage_rating.max(0.0)
        } else {
            0.0
        };
        let dice_count = (rating * 0.1).trunc() as usize;
        let mut dice_total = 0.0;
        for _ in 0..dice_count {
            dice_total += self.game_random.next_unit() * 9.0 + 1.0;
        }
        let remainder_roll = self.game_random.next_unit();
        projectile_damage_roll(rating, dice_count, dice_total, remainder_roll)
    }

    pub(crate) fn instant_damage_effect(
        effect_type: u32,
        subtype: u32,
        value: f32,
    ) -> Option<(i32, f32)> {
        (effect_type == 7 && value.is_finite() && value > 0.0).then_some((subtype as i32, value))
    }

    pub fn fire_projectile_at_target(
        &mut self,
        owner_guid: i32,
        projectile_template_name: Option<&str>,
        target_guid: i32,
    ) -> ProjectileFireReport {
        self.fire_owned_projectile(owner_guid, projectile_template_name, |host, template| {
            host.fire_projectile_at_thing(owner_guid, template, target_guid, None)
        })
    }

    /// Fires a projectile at a point on the ground rather than at a thing.
    pub fn fire_projectile_at_position(
        &mut self,
        owner_guid: i32,
        projectile_template_name: Option<&str>,
        position: [f32; 3],
    ) -> ProjectileFireReport {
        self.fire_owned_projectile(owner_guid, projectile_template_name, |host, template| {
            host.fire_projectile_at_position(owner_guid, template, position)
        })
    }

    fn fire_owned_projectile(
        &mut self,
        owner_guid: i32,
        projectile_template_name: Option<&str>,
        fire: impl FnOnce(&mut crate::RuntimeCodexHost, &str) -> Option<i32>,
    ) -> ProjectileFireReport {
        let Some(projectile_template_name) = projectile_template_name
            .map(str::trim)
            .filter(|name| !name.is_empty())
        else {
            return ProjectileFireReport::default();
        };
        let Some(session_index) = self.sessions.iter().position(|session| {
            session.session.script_runtime.host().current_player_guid() == owner_guid
                || self.world_state.thing(owner_guid).is_some()
        }) else {
            return ProjectileFireReport::default();
        };
        let Some(projectile_guid) = fire(
            self.sessions[session_index]
                .session
                .script_runtime
                .host_mut(),
            projectile_template_name,
        ) else {
            return ProjectileFireReport::default();
        };
        let (new_commands, render_updates) =
            self.apply_new_world_commands_for_session(session_index);
        ProjectileFireReport {
            projectile_guid: Some(projectile_guid),
            new_world_commands: new_commands.len(),
            render_updates,
        }
    }

    pub fn spawn_projectile_explosion(
        &mut self,
        projectile_guid: i32,
        explosion_template_name: &str,
        position: [f32; 3],
    ) -> ProjectileFireReport {
        let explosion_template_name = explosion_template_name.trim();
        if projectile_guid == 0 || explosion_template_name.is_empty() {
            return ProjectileFireReport::default();
        }
        let Some(session_index) = self
            .sessions
            .iter()
            .position(|_| self.world_state.thing(projectile_guid).is_some())
        else {
            return ProjectileFireReport::default();
        };
        let projectile_orientation = self
            .world_state
            .thing(projectile_guid)
            .and_then(|thing| thing.orientation_bits)
            .map(|bits| bits.map(f32::from_bits))
            .unwrap_or([0.0; 3]);
        let Some(explosion_guid) = self.sessions[session_index]
            .session
            .script_runtime
            .host_mut()
            .spawn_thing_from_template(projectile_guid, explosion_template_name)
        else {
            return ProjectileFireReport::default();
        };
        let (new_commands, render_updates) =
            self.apply_new_world_commands_for_session(session_index);
        self.seed_thing_position(explosion_guid, position);
        self.seed_thing_orientation(explosion_guid, projectile_orientation);
        ProjectileFireReport {
            projectile_guid: Some(explosion_guid),
            new_world_commands: new_commands.len(),
            render_updates,
        }
    }

    pub fn seed_projectile_launch_runtime(
        &mut self,
        projectile_guid: i32,
        position: [f32; 3],
        velocity: [f32; 3],
    ) {
        self.seed_thing_position(projectile_guid, position);
        self.seed_thing_velocity(projectile_guid, velocity);
    }

    pub fn mark_projectile_physics_resting(&mut self, projectile_guid: i32) {
        let flags = self
            .world_state
            .thing(projectile_guid)
            .map(|thing| thing.physics_flags)
            .unwrap_or(0)
            | 0x08;
        self.seed_thing_physics_flags(projectile_guid, flags);
    }

    pub fn mark_projectile_removed(&mut self, projectile_guid: i32) {
        self.mark_thing_removed(projectile_guid);
    }

    pub fn projectile_actor_hit_sound_class(&self, actor_guid: i32, damage: f32) -> i32 {
        let actor_class = self
            .world_state
            .thing(actor_guid)
            .map_or(0, |thing| thing.hit_sound_class);
        if damage > 0.0 {
            return actor_class;
        }
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return actor_class;
        };
        actor
            .secondary_armor_guid
            .and_then(|guid| self.world_state.thing(guid))
            .or_else(|| {
                actor
                    .visible_armor_guid
                    .and_then(|guid| self.world_state.thing(guid))
            })
            .map_or(actor_class, |thing| thing.hit_sound_class)
    }
}
