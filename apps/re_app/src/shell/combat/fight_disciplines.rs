//! Enemies, companions and pets using disciplines and items in a fight.

use super::*;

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
                self.companion_does_other_than_strike(companion_guid, target_guid, now);
            }
        }
    }

    /// Whether a companion about to strike does something else instead.
    pub(crate) fn companion_puts_off_strike(
        &mut self,
        source: &PlayerCombatSource,
        now: Instant,
    ) -> bool {
        let fighter = (source.player_guid, source.target.actor_guid);
        let companions = self
            .script_runtime
            .as_ref()
            .map(GameRuntime::fighting_companions)
            .unwrap_or_default();
        companions.contains(&fighter)
            && self.companion_does_other_than_strike(fighter.0, fighter.1, now)
    }

    fn companion_does_other_than_strike(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
        now: Instant,
    ) -> bool {
        let collision = self.player.as_ref().map(|player| &player.collision);
        let thinks = !self.active_discipline_casts.contains_key(&actor_guid)
            && self.script_runtime.as_mut().is_some_and(|runtime| {
                runtime.companion_thinks(actor_guid, target_guid, now, collision)
            });
        thinks && self.does_other_than_strike(actor_guid, target_guid, now)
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
