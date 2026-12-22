//! What companions see to before they strike: a loaded weapon and a clear shot.

use super::*;

/// How long a companion with nothing to shoot goes without saying so again.
const OUT_OF_AMMO_REMARK_INTERVAL: Duration = Duration::from_secs(5);

/// How a companion's weapon is when it is about to be used.
#[derive(Debug)]
pub enum CompanionWeapon {
    /// It can be used, perhaps after ammunition was put into it.
    Ready { ammo_guid: Option<i32> },
    /// It was empty, and another was taken in hand.
    Changed(ScriptEffects),
    /// It is empty, and there is no other. The companion says so now and then.
    Empty { remarks: bool },
}

impl GameRuntime {
    /// Sees to the weapon of a companion that fights. With nothing to shoot it gives up its
    /// attack, though not its foe, until it has something.
    pub fn ready_companion_weapon(&mut self, actor_guid: i32, now: Instant) -> CompanionWeapon {
        let mode = self
            .actor_active_weapon_item(actor_guid)
            .and_then(|(guid, _)| self.weapon_mode_in_use(guid))
            .unwrap_or(0);
        let (ready, ammo_guid) = self.weapon_projectile_ammo_ready(actor_guid, mode);
        if ready {
            if self.companions_out_of_ammo.remove(&actor_guid).is_some() {
                self.take_up_attack_again(actor_guid);
            }
            return CompanionWeapon::Ready { ammo_guid };
        }
        let mut effects = ScriptEffects::default();
        if self.take_loaded_weapon(actor_guid, &mut effects) {
            return CompanionWeapon::Changed(effects);
        }
        let remarks = self
            .companions_out_of_ammo
            .get(&actor_guid)
            .is_none_or(|next| now >= *next);
        if remarks {
            self.companions_out_of_ammo
                .insert(actor_guid, now + OUT_OF_AMMO_REMARK_INTERVAL);
        }
        if let Some(actor) = self.world_state.actors.get_mut(&actor_guid) {
            actor.action_attack = None;
        }
        CompanionWeapon::Empty { remarks }
    }

    fn take_up_attack_again(&mut self, actor_guid: i32) {
        let foe_guid = self
            .world_state
            .actor(actor_guid)
            .filter(|actor| actor.action_attack.is_none())
            .and_then(|actor| actor.target_guid);
        if let Some(target_guid) = foe_guid {
            self.world_state
                .apply_command(&crate::RuntimeWorldCommand::ActorActionAttack {
                    actor_guid,
                    target_guid,
                    attack_mode: 0,
                    control_mod: 0,
                });
        }
    }

    /// The attack mode a weapon is set to.
    fn weapon_mode_in_use(&self, weapon_guid: i32) -> Option<u32> {
        let picked = self.weapon_active_attack_modes.get(&weapon_guid).copied();
        let mode = picked.or_else(|| Some(self.weapon_stats_of(weapon_guid)?.attack_mode));
        mode.map(|mode| mode.min(1))
    }

    fn weapon_stats_of(&self, weapon_guid: i32) -> Option<&re_scene::WeaponTemplateCombatStats> {
        let template_name = self.world_state.thing(weapon_guid)?.template_name;
        let name = self.resolve_optional_string_handle(template_name)?;
        self.weapon_combat_stats.get(&name.to_ascii_lowercase())
    }

    /// Whether a weapon shoots nothing, needs no ammunition or has some in it.
    fn weapon_is_loaded(&self, weapon_guid: i32) -> bool {
        const MODE_SHOOTS: u32 = 1;

        let Some(mode) = self.weapon_mode_in_use(weapon_guid) else {
            return false;
        };
        let stats = self.weapon_stats_of(weapon_guid);
        stats.is_some_and(|stats| {
            let stats = &stats.attack_modes[mode as usize];
            let loaded = self.weapon_attack_ammo_current.get(&(weapon_guid, mode));
            stats.attack_flags & MODE_SHOOTS == 0
                || stats.ammo_max.unwrap_or(0) == 0
                || loaded.copied().or(stats.ammo_current).unwrap_or(0) != 0
        })
    }

    /// Takes in hand the first weapon the actor carries that can be used at once.
    fn take_loaded_weapon(&mut self, actor_guid: i32, effects: &mut ScriptEffects) -> bool {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return false;
        };
        let in_hand = actor.current_weapon_guid;
        let others = actor.inventory.iter().copied();
        let others = others
            .filter(|&guid| Some(guid) != in_hand)
            .filter(|&guid| {
                let thing = self.world_state.thing(guid);
                thing.is_some_and(runtime_thing_is_weapon_item) && self.weapon_is_loaded(guid)
            })
            .collect::<Vec<_>>();
        others
            .into_iter()
            .any(|guid| self.change_actor_weapon(actor_guid, guid, effects))
    }

    /// Whether someone other than the one shot at stands in the way of a shot. Walls do not
    /// count.
    pub fn shot_is_blocked(&self, actor_guid: i32, target_guid: i32, from: [f32; 3]) -> bool {
        let Some(target_position) = self.actor_position(target_guid) else {
            return false;
        };
        let aim = self.projectile_target_aim_position(target_guid, target_position);
        let way = glam::Vec3::from_array(aim) - glam::Vec3::from_array(from);
        let leader_guid = self.current_player_guid();
        let leader_position = self.actor_position(leader_guid).unwrap_or_default();
        self.projectile_first_actor_hit_excluding(
            actor_guid,
            from,
            way.to_array(),
            way.length(),
            leader_guid,
            leader_position,
            &BTreeSet::new(),
        )
        .is_some_and(|(hit_guid, _)| hit_guid != target_guid)
    }

    /// Sends a companion or a pet a little to one side and on towards its foe, for a clear shot.
    /// Tells how long it is until it looks again.
    pub fn step_aside_for_shot(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
        now: Instant,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> Duration {
        let wait = self
            .side_step_for_shot(actor_guid, target_guid, collision)
            .map_or(Duration::from_millis(100), |goal| {
                if let Some(goal) = goal {
                    self.shot_side_steps.insert(actor_guid, (target_guid, goal));
                    self.actor_enemy_move_destinations.remove(&actor_guid);
                    self.actor_nav_paths.remove(&actor_guid);
                }
                Duration::from_millis(500)
            });
        if self.party_mode(actor_guid).is_some() {
            self.companion_next_thought_at
                .insert(actor_guid, (target_guid, now + wait));
        } else {
            self.actor_next_enemy_move_at.insert(actor_guid, now + wait);
        }
        wait
    }

    /// Where the actor is stepping for a clear shot at that foe.
    pub(crate) fn side_step_goal(&self, actor_guid: i32, target_guid: i32) -> Option<[f32; 3]> {
        let &(against_guid, goal) = self.shot_side_steps.get(&actor_guid)?;
        (against_guid == target_guid).then_some(goal)
    }

    pub fn is_pet(&self, actor_guid: i32) -> bool {
        let actor = self.world_state.actor(actor_guid);
        actor.is_some_and(|actor| actor.ai_mode_raw == Some(AI_MODE_RAW_PET))
    }

    /// Where one steps for a clear shot: nowhere when it touches its foe or someone
    /// stands there. `None` when there is no floor.
    fn side_step_for_shot(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> Option<Option<[f32; 3]>> {
        let from = glam::Vec3::from_array(self.actor_position(actor_guid)?);
        let way = glam::Vec3::from_array(self.actor_position(target_guid)?) - from;
        let radius = self.actor_collision_radius(actor_guid);
        let distance = way.length();
        let clearance = distance - radius - self.actor_collision_radius(target_guid);
        if clearance < 0.0 || distance <= 0.0001 {
            return Some(None);
        }
        let angle = (self.game_random.next_unit() * 50.0 + 40.0).to_radians();
        let to_the_right = self.game_random.next_unit() < 0.5;
        let angle = if to_the_right { -angle } else { angle };
        let share = self.game_random.next_unit() * self.game_random.next_unit();
        let step = glam::Quat::from_rotation_z(angle) * (way / distance) * (share * 30.0 + 50.0);
        let goal = (from + step).to_array();
        if collision.is_some_and(|mesh| mesh.walker_floor(goal, radius).is_none()) {
            return None;
        }
        Some(self.walk_order_goal(actor_guid, goal, collision))
    }

    /// One decides anew what to do, and leaves off stepping aside.
    pub fn end_side_step(&mut self, actor_guid: i32) {
        self.shot_side_steps.remove(&actor_guid);
    }
}
