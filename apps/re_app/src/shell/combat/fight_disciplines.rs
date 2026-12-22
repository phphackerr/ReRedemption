//! Enemies, companions and pets using disciplines and items in a fight.

use super::*;

/// The colour in which a companion says it has nothing to shoot.
const OUT_OF_AMMO_MESSAGE_COLOR: u32 = 0xffff_ff00;

impl WindowShell {
    fn swinging_actors(&self) -> BTreeSet<i32> {
        self.combat.pending_attacks.keys().copied().collect()
    }

    fn casting_actors(&self) -> BTreeSet<i32> {
        self.active_discipline_casts.keys().copied().collect()
    }

    /// Lets enemies out of reach of their targets, or that have lost sight of them, use a
    /// discipline before they go on after them.
    pub(crate) fn advance_fight_disciplines(&mut self, occupied: &BTreeSet<i32>) {
        let now = re_core::clock::now();
        let Some(player_position) = self.player_position_for_interaction() else {
            return;
        };
        let (swinging, casting) = (self.swinging_actors(), self.casting_actors());
        let collision = self.player.as_ref().map(|player| &player.collision);
        let Some(runtime) = &mut self.script_runtime else {
            return;
        };
        let seekers = runtime.seekers_of_attackers(now, &swinging, &casting);
        let in_reach = runtime
            .active_npc_combat_sources(
                runtime.current_player_guid(),
                player_position,
                self.combat.attack_sequence,
            )
            .into_iter()
            .map(|source| source.actor_guid)
            .collect();
        let thinking =
            runtime.enemies_thinking(now, occupied, &in_reach, &swinging, &casting, collision);
        for request in seekers {
            self.cast_fight_discipline(request, DisciplineUse::Sense, now);
        }
        for enemy in thinking {
            if enemy.sees_target {
                self.does_other_than_strike(enemy.actor_guid, enemy.target_guid, now);
            } else {
                let sense = FightChoice::Discipline(DisciplineUse::Sense, 1.0);
                self.fighter_tries(enemy.actor_guid, enemy.target_guid, sense, now);
            }
        }
    }

    /// Lets companions on their way to those they fight use a discipline or an item. One about
    /// to strike thinks of it then.
    pub(crate) fn advance_companion_disciplines(&mut self, occupied: &BTreeSet<i32>) {
        let now = re_core::clock::now();
        let Some(player_position) = self.player_position_for_interaction() else {
            return;
        };
        let Some(runtime) = &self.script_runtime else {
            return;
        };
        let in_reach = runtime
            .active_player_combat_sources(runtime.current_player_guid(), player_position)
            .into_iter()
            .map(|source| source.player_guid)
            .collect::<BTreeSet<_>>();
        for (companion_guid, target_guid) in runtime.fighting_companions() {
            if !in_reach.contains(&companion_guid) && !occupied.contains(&companion_guid) {
                self.companion_settles_on_strike((companion_guid, target_guid), None, now);
            }
        }
    }

    /// The strike a companion with its foe in reach makes now, if it has settled on one.
    pub(crate) fn companion_strike(
        &mut self,
        source: PlayerCombatSource,
        now: Instant,
    ) -> Option<PlayerCombatSource> {
        let (companion, target) = (source.player_guid, source.target.actor_guid);
        let runtime = self.script_runtime.as_ref()?;
        if !runtime.fighting_companions().contains(&(companion, target)) {
            return Some(source);
        }
        let mut strike = Some(source);
        if self.combat.settled_strikes.get(&companion) != Some(&target) {
            let shot = strike
                .as_ref()
                .map(|source| (source.weapon_attack_flags, source.motion_mode));
            if !self.companion_settles_on_strike((companion, target), shot, now) {
                return None;
            }
            // The attack it has chosen may not reach as far.
            let runtime = self.script_runtime.as_ref()?;
            let position = runtime.actor_position(companion)?;
            strike = runtime.active_player_combat_source(companion, position);
        }
        if strike.is_some() {
            self.combat.settled_strikes.remove(&companion);
        }
        strike
    }

    /// Lets a companion think of what to do about its foe. Tells whether it is to strike, with
    /// whichever of its weapon's attacks chance chooses, as soon as the foe is in reach. `shot`
    /// has the weapon's flags and the motion of its attack when the foe is in reach already.
    fn companion_settles_on_strike(
        &mut self,
        (actor_guid, target_guid): (i32, i32),
        shot: Option<(u32, i32)>,
        now: Instant,
    ) -> bool {
        let collision = self.player.as_ref().map(|player| &player.collision);
        let thinks = !self.active_discipline_casts.contains_key(&actor_guid)
            && self.script_runtime.as_mut().is_some_and(|runtime| {
                let thinks = runtime.companion_thinks(actor_guid, target_guid, now, collision);
                if thinks {
                    runtime.end_side_step(actor_guid);
                }
                thinks
            });
        if !thinks {
            return false;
        }
        self.combat.settled_strikes.remove(&actor_guid);
        if self.does_other_than_strike(actor_guid, target_guid, now)
            || !self.companion_weapon_ready(actor_guid, now)
            || shot.is_some_and(|shot| {
                self.steps_aside_for_shot((actor_guid, target_guid), shot, now)
                    .is_some()
            })
        {
            return false;
        }
        if let Some(runtime) = &mut self.script_runtime {
            let mode = runtime.ai_attack_mode(actor_guid) as u32;
            runtime.select_actor_weapon_attack_mode(actor_guid, mode);
        }
        self.combat.settled_strikes.insert(actor_guid, target_guid);
        true
    }

    /// Whether a companion has a weapon to strike with. It loads it, or takes another.
    fn companion_weapon_ready(&mut self, actor_guid: i32, now: Instant) -> bool {
        let Some(runtime) = &mut self.script_runtime else {
            return false;
        };
        match runtime.ready_companion_weapon(actor_guid, now) {
            CompanionWeapon::Ready { ammo_guid } => {
                if let Some(ammo_guid) = ammo_guid {
                    let _ = self.consume_thing_foley_rng(ammo_guid, ITEM_USE_FOLEY_MODE);
                }
                true
            }
            CompanionWeapon::Changed(effects) => {
                self.apply_window_script_effects("companion_weapon", effects);
                false
            }
            CompanionWeapon::Empty { remarks } => {
                if remarks {
                    let name = runtime.player_name(actor_guid).unwrap_or_default();
                    let text = self
                        .localized_rollover_string("RPG_OUTOFAMMO")
                        .replace("%A", &name);
                    self.push_status_message(&text, OUT_OF_AMMO_MESSAGE_COLOR);
                }
                false
            }
        }
    }

    /// Lets a companion or a pet with someone in the way of its shot step aside. Tells how long
    /// it is until it tries again.
    pub(crate) fn steps_aside_for_shot(
        &mut self,
        (actor_guid, target_guid): (i32, i32),
        (weapon_flags, motion_mode): (u32, i32),
        now: Instant,
    ) -> Option<Duration> {
        if weapon_flags & WEAPON_SHOOTS == 0 {
            return None;
        }
        let position = self.script_runtime.as_ref()?.actor_position(actor_guid)?;
        let from = self.shot_start(actor_guid, motion_mode, position);
        let collision = self.player.as_ref().map(|player| &player.collision);
        let runtime = self.script_runtime.as_mut()?;
        runtime
            .shot_is_blocked(actor_guid, target_guid, from)
            .then(|| runtime.step_aside_for_shot(actor_guid, target_guid, now, collision))
    }

    /// Whether an enemy about to strike does something else instead.
    pub(crate) fn enemy_puts_off_strike(&mut self, source: &NpcCombatSource, now: Instant) -> bool {
        let (swinging, casting) = (self.swinging_actors(), self.casting_actors());
        let collision = self.player.as_ref().map(|player| &player.collision);
        let thinks = self.script_runtime.as_ref().is_some_and(|runtime| {
            runtime.enemy_thinks_before_striking(
                source.actor_guid,
                source.target_guid,
                now,
                &swinging,
                &casting,
                collision,
            )
        });
        thinks && self.does_other_than_strike(source.actor_guid, source.target_guid, now)
    }

    fn does_other_than_strike(&mut self, actor_guid: i32, target_guid: i32, now: Instant) -> bool {
        let choices = self
            .script_runtime
            .as_ref()
            .map(|runtime| runtime.fight_choices(actor_guid, now))
            .unwrap_or_default();
        choices
            .into_iter()
            .any(|choice| self.fighter_tries(actor_guid, target_guid, choice, now))
    }

    fn fighter_tries(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
        choice: FightChoice,
        now: Instant,
    ) -> bool {
        let Some(runtime) = &mut self.script_runtime else {
            return false;
        };
        match runtime.try_fight_choice(actor_guid, target_guid, choice, now) {
            FightAct::Nothing => false,
            FightAct::UsedItem(effects) => {
                self.apply_window_script_effects("fight_item", effects);
                true
            }
            FightAct::Cast(request) => {
                let FightChoice::Discipline(used, _) = choice else {
                    return false;
                };
                self.cast_fight_discipline(request, used, now)
            }
        }
    }

    fn cast_fight_discipline(
        &mut self,
        request: TargetedDisciplineRequest,
        used: DisciplineUse,
        now: Instant,
    ) -> bool {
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
        if started && let Some(runtime) = &mut self.script_runtime {
            let effects = runtime.note_fight_discipline(request.actor_guid, used, now);
            self.apply_window_script_effects("fight_discipline", effects);
        }
        started
    }
}
