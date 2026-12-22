//! What enemies, companions and pets do in a fight besides striking: disciplines, healing and
//! blood.

use super::*;

/// What an actor uses a discipline for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DisciplineUse {
    Heal,
    Strengthen,
    Summon,
    Conceal,
    Sense,
    Feed,
    Harm,
}

impl DisciplineUse {
    const ALL: [Self; 7] = [
        Self::Heal,
        Self::Strengthen,
        Self::Summon,
        Self::Conceal,
        Self::Sense,
        Self::Feed,
        Self::Harm,
    ];

    /// Whether disciplines of a type, as their definitions tell it, are for this.
    fn is_of_type(self, discipline_type: u32) -> bool {
        match self {
            Self::Heal => discipline_type == 1,
            Self::Strengthen => discipline_type == 2,
            Self::Summon => discipline_type == 3,
            Self::Conceal => discipline_type == 4,
            Self::Sense => discipline_type == 5,
            Self::Feed => discipline_type == 6,
            Self::Harm => discipline_type >= 10,
        }
    }

    /// The flag that keeps player characters, or anyone else, from it.
    fn forbidding_flag(self, player: bool) -> i32 {
        let (players, others) = match self {
            Self::Heal => (AIMAIN_FLAG_NOPARTYCASTHEAL, AIMAIN_FLAG_NOENEMYCASTHEAL),
            Self::Strengthen => (AIMAIN_FLAG_NOPARTYCASTBUFF, AIMAIN_FLAG_NOENEMYCASTBUFF),
            Self::Harm => (AIMAIN_FLAG_NOPARTYCASTDAMAGE, AIMAIN_FLAG_NOENEMYCASTDAMAGE),
            Self::Summon | Self::Conceal | Self::Sense | Self::Feed => {
                (AIMAIN_FLAG_NOPARTYCASTOTHER, AIMAIN_FLAG_NOENEMYCASTOTHER)
            }
        };
        if player { players } else { others }
    }

    /// How much more often than its class has it a companion is of a mind to, by its party mode.
    fn party_chance_scale(self, party_mode: i32) -> f32 {
        match (self, party_mode) {
            (Self::Strengthen, 0) => 1.2,
            (Self::Strengthen, 2) => 0.7,
            (Self::Harm, 0) => 1.25,
            (Self::Harm, 2) => 0.5,
            _ => 1.0,
        }
    }

    fn is_at_target(self) -> bool {
        matches!(self, Self::Feed | Self::Harm)
    }
}

/// What the player lets companions do of their own accord.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompanionOrders {
    pub only_quick_disciplines: bool,
    pub only_quick_items: bool,
    pub heal: bool,
    pub strengthen: bool,
    pub harm: bool,
    pub other: bool,
}

impl Default for CompanionOrders {
    fn default() -> Self {
        Self {
            only_quick_disciplines: false,
            only_quick_items: false,
            heal: true,
            strengthen: true,
            harm: true,
            other: true,
        }
    }
}

impl CompanionOrders {
    pub(crate) fn flags(self) -> i32 {
        [
            (
                self.only_quick_disciplines,
                AIMAIN_FLAG_PARTYQUICKDISCIPLINES,
            ),
            (self.only_quick_items, AIMAIN_FLAG_PARTYQUICKITEMS),
            (!self.heal, AIMAIN_FLAG_NOPARTYCASTHEAL),
            (!self.strengthen, AIMAIN_FLAG_NOPARTYCASTBUFF),
            (!self.harm, AIMAIN_FLAG_NOPARTYCASTDAMAGE),
            (!self.other, AIMAIN_FLAG_NOPARTYCASTOTHER),
        ]
        .into_iter()
        .filter_map(|(set, flag)| set.then_some(flag))
        .sum()
    }
}

/// One of the things a fighter thinks of doing, in the order it does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FightChoice {
    HealingItem,
    BloodItem,
    /// A discipline, thought of only so often of the times it could be.
    Discipline(DisciplineUse, f32),
}

/// What came of a choice.
#[derive(Debug)]
pub enum FightAct {
    Nothing,
    UsedItem(ScriptEffects),
    Cast(TargetedDisciplineRequest),
}

/// An enemy whose turn it is to think of a discipline before it goes on after its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThinkingEnemy {
    pub actor_guid: i32,
    pub target_guid: i32,
    /// Whether it sees its target, rather than having lost it to a disguise.
    pub sees_target: bool,
}

/// How one side stands against another, from 1 for the far stronger to 7 for the far weaker.
/// 0 is for having no one against it.
pub(crate) fn fight_odds(friends: i32, enemies: i32) -> i32 {
    if enemies == 0 {
        return 0;
    }
    let share = friends as f32 / enemies as f32;
    match share {
        _ if share > 3.0 => 1,
        _ if share > 2.0 => 2,
        _ if share > 1.0 => 3,
        _ if share > 0.9 => 4,
        _ if share > 0.8 => 5,
        _ if share > 0.5 => 6,
        _ => 7,
    }
}

/// What an actor's strength loses by the share it has left, with a loss for each step down.
fn worn_strength(share: f32, losses: [i32; 5]) -> i32 {
    let [light, some, half, much, most] = losses;
    match share {
        _ if share >= 0.95 => 0,
        _ if share > 0.9 => light,
        _ if share > 0.75 => some,
        _ if share > 0.5 => half,
        _ if share > 0.25 => much,
        _ => most,
    }
}

/// How a fighter fares when it thinks of what to do.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FightCondition {
    pub(crate) low_health: bool,
    pub(crate) very_low_health: bool,
    pub(crate) low_blood: bool,
    pub(crate) vampire: bool,
    /// Whether it is one of the player's party.
    pub(crate) companion: bool,
    pub(crate) odds: i32,
    pub(crate) target_age: Duration,
}

impl FightCondition {
    pub(crate) fn choices(self) -> Vec<FightChoice> {
        use DisciplineUse::*;
        let mut choices = Vec::new();
        let mut think = |wanted: bool, choice: FightChoice| {
            if wanted {
                choices.push(choice);
            }
        };
        let sure = |used| FightChoice::Discipline(used, 1.0);
        let newer_than = |ms| self.target_age < Duration::from_millis(ms);
        think(self.low_health, FightChoice::HealingItem);
        think(self.low_health, sure(Heal));
        think(self.low_health, sure(Conceal));
        think(
            self.very_low_health || self.low_blood,
            FightChoice::BloodItem,
        );
        let losing = self.odds > 1 && self.very_low_health;
        think(losing, FightChoice::HealingItem);
        think(losing, sure(Heal));
        think(self.odds > 2 && self.very_low_health, sure(Conceal));
        if self.odds > 3 || !self.low_blood {
            think(self.odds > 2 && newer_than(2000), sure(Strengthen));
            think(self.odds > 3 && newer_than(8000), sure(Conceal));
            think(self.odds > 4 && newer_than(5000), sure(Summon));
            think(self.odds < 2 && self.low_blood, sure(Feed));
            let (thirsty, sated) = if self.companion {
                (0.3, 0.1)
            } else {
                (0.15, 0.05)
            };
            think(
                self.vampire && self.low_blood,
                FightChoice::Discipline(Feed, thirsty),
            );
            think(self.vampire, FightChoice::Discipline(Feed, sated));
            think(self.odds > 1, sure(Harm));
        }
        choices
    }
}

impl GameRuntime {
    /// How strong an actor is in a fight.
    fn fight_strength(&self, actor_guid: i32) -> i32 {
        let Some(host) = self
            .sessions
            .first()
            .map(|session| session.session.script_runtime.host())
        else {
            return 0;
        };
        let stat = |stat| {
            host.actor_stat_bits_if_known(actor_guid, stat)
                .map_or(0.0, f32::from_bits)
        };
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return 0;
        };
        let max_health = f32::from_bits(actor.max_health_bits);
        let mut strength = (stat(0) + stat(1) + stat(2) + stat(29) + stat(30) + max_health) as i32;
        let weapon = self.actor_attack_profile(actor_guid, None, 0.0, 0.0, Duration::ZERO);
        strength += weapon.damage as i32;
        strength = (strength as f32 + weapon.weapon_accuracy) as i32;
        let archetype = host.actor_archetype(actor_guid).unwrap_or(0);
        let generation = stat(9);
        if archetype == 0 && generation <= 13.0 {
            strength = (strength as f32 + (14.0 - generation) * 50.0) as i32;
        }
        strength += host
            .actor_disciplines(actor_guid)
            .iter()
            .map(|discipline| (discipline.state.level + 1) * 10)
            .sum::<i32>();
        let health_share = f32::from_bits(actor.health_bits) / max_health;
        strength += worn_strength(health_share, [-25, -50, -100, -150, -200]);
        let blood_share = match archetype {
            0 => (stat(6) + 1.0) / (stat(16) + 1.0),
            2 => (stat(17) + 1.0) / (stat(18) + 1.0),
            _ => health_share,
        };
        strength + worn_strength(blood_share, [-20, -50, -75, -100, -150])
    }

    /// How the fight around an actor stands for it.
    pub(crate) fn odds_around(&self, actor_guid: i32) -> i32 {
        let Some(position) = self.actor_position(actor_guid) else {
            return 0;
        };
        let (mut friends, mut enemies) = (0, 0);
        for (&guid, actor) in &self.world_state.actors {
            let takes_part = runtime_actor_alive_for_combat(actor)
                && actor.ai_mode_raw != Some(AI_MODE_RAW_PET)
                && self
                    .world_state
                    .thing(guid)
                    .is_none_or(|thing| thing.has_collision_shape())
                && self
                    .actor_position(guid)
                    .is_some_and(|other| interaction_distance(position, other) <= ODDS_RADIUS);
            if !takes_part {
                continue;
            }
            let strength = self.fight_strength(guid);
            if self.actors_allied(actor_guid, guid) {
                friends += strength;
            } else {
                enemies += strength;
            }
        }
        fight_odds(friends, enemies)
    }

    fn discipline_due(&self, actor_guid: i32, used: DisciplineUse, now: Instant) -> bool {
        let next = match used {
            DisciplineUse::Heal => self.actor_next_ai_support_at.get(&actor_guid),
            _ => self.actor_next_discipline_at.get(&(actor_guid, used)),
        };
        next.is_none_or(|next| now >= *next)
    }

    fn put_discipline_off(&mut self, actor_guid: i32, used: DisciplineUse, until: Instant) {
        match used {
            DisciplineUse::Heal => self.actor_next_ai_support_at.insert(actor_guid, until),
            _ => self
                .actor_next_discipline_at
                .insert((actor_guid, used), until),
        };
    }

    /// The mode of a player character in the party.
    pub(crate) fn party_mode(&self, actor_guid: i32) -> Option<i32> {
        let player = self.world_state.players.get(&actor_guid)?;
        player.in_party.then_some(player.party_mode)
    }

    fn discipline_forbidden(&self, actor_guid: i32, used: DisciplineUse) -> bool {
        let player = self.world_state.players.contains_key(&actor_guid);
        self.ai_main_flags() & used.forbidding_flag(player) != 0
    }

    /// What a fighter thinks of doing before it strikes its target, first things first.
    pub fn fight_choices(&self, actor_guid: i32, now: Instant) -> Vec<FightChoice> {
        let Some((actor, profile)) = self
            .world_state
            .actor(actor_guid)
            .zip(self.actor_ai_profiles.get(&actor_guid))
        else {
            return Vec::new();
        };
        let no_casting = if self.world_state.players.contains_key(&actor_guid) {
            AIMAIN_FLAG_NOPARTYCAST
        } else {
            AIMAIN_FLAG_NOENEMYCAST
        };
        let has_disciplines = self.sessions.iter().any(|session| {
            let host = session.session.script_runtime.host();
            !host.actor_disciplines(actor_guid).is_empty()
        });
        if !has_disciplines
            || self.ai_main_flags() & no_casting != 0
            || !DisciplineUse::ALL
                .iter()
                .any(|&used| self.discipline_due(actor_guid, used, now))
        {
            return Vec::new();
        }
        let party_mode = self.party_mode(actor_guid);
        let caution = party_mode.map_or(1.0, party_health_threshold_scale);
        let health = f32::from_bits(actor.health_bits);
        let max_health = f32::from_bits(actor.max_health_bits) * caution;
        let resource = self.actor_resource_state(actor_guid);
        FightCondition {
            low_health: health <= profile.low_health_percent * max_health,
            very_low_health: health <= profile.very_low_health_percent * max_health,
            low_blood: resource.is_none_or(|(_, _, blood, max)| {
                blood <= max * profile.low_blood_percent * caution
            }),
            vampire: resource.is_none_or(|(archetype, ..)| archetype == 0),
            companion: party_mode.is_some(),
            odds: self.odds_around(actor_guid),
            target_age: actor
                .target_since
                .map_or(Duration::MAX, |since| now.saturating_duration_since(since)),
        }
        .choices()
    }

    /// Tries one of the things a fighter thought of. A cast is left to the caller, who tells of
    /// its start by [`Self::note_fight_discipline`].
    pub fn try_fight_choice(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
        choice: FightChoice,
        now: Instant,
    ) -> FightAct {
        let request = match choice {
            FightChoice::HealingItem => return self.uses_healing_item(actor_guid, now),
            FightChoice::BloodItem => return self.uses_blood_item(actor_guid, now),
            FightChoice::Discipline(used, chance) => {
                if chance < 1.0 && self.game_random.next_unit() >= chance {
                    return FightAct::Nothing;
                }
                self.fight_discipline(actor_guid, target_guid, used, now)
            }
        };
        request.map_or(FightAct::Nothing, FightAct::Cast)
    }

    fn uses_healing_item(&mut self, actor_guid: i32, now: Instant) -> FightAct {
        if !self.discipline_due(actor_guid, DisciplineUse::Heal, now) {
            return FightAct::Nothing;
        }
        let (used, effects) = self.try_use_healing_item(actor_guid, now);
        if !used {
            return FightAct::Nothing;
        }
        let rate = self
            .actor_ai_profiles
            .get(&actor_guid)
            .map_or(0, |profile| profile.item_heal_rate_ms);
        self.actor_next_ai_support_at
            .insert(actor_guid, now + duration_from_millis_i32(rate));
        self.pause_after_item(actor_guid, now);
        FightAct::UsedItem(effects)
    }

    fn pause_after_item(&mut self, actor_guid: i32, now: Instant) {
        let until = now + AFTER_ITEM_INTERVAL;
        if let Some((_, next)) = self.companion_next_thought_at.get_mut(&actor_guid) {
            *next = until;
        } else {
            self.actor_next_enemy_move_at.insert(actor_guid, until);
        }
    }

    fn uses_blood_item(&mut self, actor_guid: i32, now: Instant) -> FightAct {
        let due = self
            .actor_next_item_blood_at
            .get(&actor_guid)
            .is_none_or(|next| now >= *next);
        let Some((archetype, ..)) = self.actor_resource_state(actor_guid).filter(|_| due) else {
            return FightAct::Nothing;
        };
        let (used, effects) = self.try_use_blood_item(actor_guid, archetype, now);
        if !used {
            return FightAct::Nothing;
        }
        let rate = self
            .actor_ai_profiles
            .get(&actor_guid)
            .map_or(0, |profile| profile.item_blood_rate_ms);
        self.actor_next_item_blood_at
            .insert(actor_guid, now + duration_from_millis_i32(rate));
        self.pause_after_item(actor_guid, now);
        FightAct::UsedItem(effects)
    }

    /// The discipline a fighter uses for something, if it may now and is of a mind to.
    pub(crate) fn fight_discipline(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
        used: DisciplineUse,
        now: Instant,
    ) -> Option<TargetedDisciplineRequest> {
        if self.discipline_forbidden(actor_guid, used)
            || !self.discipline_due(actor_guid, used, now)
        {
            return None;
        }
        let profile = self.actor_ai_profiles.get(&actor_guid)?;
        let inclination = match used {
            DisciplineUse::Strengthen => Some((
                profile.discipline_buff_percent,
                profile.discipline_buff_rate_ms,
            )),
            DisciplineUse::Harm => Some((
                profile.discipline_damage_percent,
                profile.discipline_damage_rate_ms,
            )),
            DisciplineUse::Feed => Some((
                profile.discipline_feed_percent,
                profile.discipline_feed_rate_ms,
            )),
            _ => None,
        };
        let scale = self
            .party_mode(actor_guid)
            .map_or(1.0, |mode| used.party_chance_scale(mode));
        if let Some((chance, rate)) = inclination
            && chance * scale <= self.game_random.next_unit()
        {
            // Having thought better of it, it does not think of it again for a while.
            let share = match used {
                DisciplineUse::Strengthen => self.game_random.next_unit() * 0.25 + 1.0,
                _ => self.game_random.next_unit(),
            };
            let wait = duration_from_millis_i32(rate).mul_f32(share);
            self.put_discipline_off(actor_guid, used, now + wait);
            return None;
        }
        let picked = self.pick_discipline(actor_guid, target_guid, used, now)?;
        // What a player character is to have left after it.
        let reserve = match used {
            DisciplineUse::Strengthen => COMPANION_BLOOD_RESERVE / scale,
            DisciplineUse::Summon => COMPANION_BLOOD_RESERVE,
            _ => return Some(picked),
        };
        let player = self.world_state.players.contains_key(&actor_guid);
        let spares_blood = !player || {
            let host = self.sessions.first()?.session.script_runtime.host();
            let blood = host.actor_stat_bits_if_known(actor_guid, 6).unwrap_or(0);
            let left = f32::from_bits(blood) - f32::from_bits(picked.metadata.resource_cost_bits);
            left >= reserve
        };
        spares_blood.then_some(picked)
    }

    /// One of the disciplines an actor has for something: any it can pay for that reaches the
    /// target. Player characters favour those in their quick slots.
    pub(crate) fn pick_discipline(
        &self,
        actor_guid: i32,
        target_guid: i32,
        used: DisciplineUse,
        now: Instant,
    ) -> Option<TargetedDisciplineRequest> {
        let target_guid = if used.is_at_target() { target_guid } else { 0 };
        let distance = if target_guid == 0 {
            0.0
        } else {
            let from = glam::Vec3::from_array(self.actor_position(actor_guid)?);
            from.distance(glam::Vec3::from_array(self.actor_position(target_guid)?))
        };
        let player = self.world_state.players.contains_key(&actor_guid);
        let only_quick = player && self.ai_main_flags() & AIMAIN_FLAG_PARTYQUICKDISCIPLINES != 0;
        let (source_session_index, mut fitting) =
            self.sessions
                .iter()
                .enumerate()
                .find_map(|(index, session)| {
                    let host = session.session.script_runtime.host();
                    let casts = host
                        .actor_owned_discipline_casts(actor_guid, |kind| used.is_of_type(kind))
                        .collect::<Vec<_>>();
                    (!casts.is_empty()).then_some((index, casts))
                })?;
        fitting.retain(|(quick, cast)| {
            (*quick || !only_quick)
                && cast.resource_sufficient != Some(false)
                && (target_guid == 0 || distance <= f32::from_bits(cast.max_distance_bits))
        });
        let shares = fitting
            .iter()
            .enumerate()
            .flat_map(|(index, (quick, _))| {
                std::iter::repeat_n(index, if player && *quick { 5 } else { 1 })
            })
            .collect::<Vec<_>>();
        let count = u32::try_from(shares.len())
            .ok()
            .filter(|count| *count > 0)?;
        let picked = shares[(self.game_time_ms_at(now) % count) as usize];
        Some(TargetedDisciplineRequest {
            source_session_index,
            actor_guid,
            target_guid,
            metadata: fitting.swap_remove(picked).1,
        })
    }

    /// A fighter has begun to use a discipline: it uses none of the kind for a while, and guards
    /// around come to help it against whom it harms.
    pub fn note_fight_discipline(
        &mut self,
        actor_guid: i32,
        used: DisciplineUse,
        now: Instant,
    ) -> ScriptEffects {
        let Some(profile) = self.actor_ai_profiles.get(&actor_guid) else {
            return ScriptEffects::default();
        };
        let rate = match used {
            DisciplineUse::Heal => profile.discipline_heal_rate_ms,
            DisciplineUse::Strengthen => profile.discipline_buff_rate_ms,
            DisciplineUse::Harm => profile.discipline_damage_rate_ms,
            DisciplineUse::Feed => profile.discipline_feed_rate_ms,
            DisciplineUse::Conceal => 20_000,
            DisciplineUse::Summon | DisciplineUse::Sense => 45_000,
        };
        self.put_discipline_off(actor_guid, used, now + duration_from_millis_i32(rate));
        self.actor_enemy_move_destinations.remove(&actor_guid);
        self.actor_nav_paths.remove(&actor_guid);
        if used.is_at_target() {
            self.call_guards_to_fight(actor_guid)
        } else {
            ScriptEffects::default()
        }
    }

    /// Guards near a guard that attacks someone, and with no one to fight themselves, join it.
    pub fn call_guards_to_fight(&mut self, actor_guid: i32) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        let is_guard = |runtime: &Self, guid| {
            runtime
                .actor_ai_profiles
                .get(&guid)
                .is_some_and(|profile| profile.search_style == 1)
        };
        let Some(foe_guid) = self
            .world_state
            .actor(actor_guid)
            .and_then(|actor| actor.target_guid)
            .filter(|guid| self.world_state.actor(*guid).is_some())
        else {
            return effects;
        };
        if !is_guard(self, actor_guid)
            || self.ai_main_flags() & AIMAIN_FLAG_BLOCK_EVENT_REACTION != 0
        {
            return effects;
        }
        let Some(position) = self.actor_position(actor_guid) else {
            return effects;
        };
        let guards = self
            .world_state
            .actors
            .values()
            .filter(|actor| {
                actor.guid != actor_guid
                    && actor.guid != foe_guid
                    && actor.target_guid.is_none()
                    && runtime_actor_alive_for_combat(actor)
                    && !self.world_state.players.contains_key(&actor.guid)
                    && is_guard(self, actor.guid)
                    && self
                        .actor_position(actor.guid)
                        .is_some_and(|at| interaction_distance(position, at) <= FIGHT_ALERT_RADIUS)
            })
            .map(|actor| (actor.guid, actor.ai_mode_raw))
            .collect::<Vec<_>>();
        for (guard_guid, mode) in guards {
            let Some(profile) = self.actor_ai_profiles.get(&guard_guid) else {
                continue;
            };
            let mode = mode.unwrap_or(profile.initial_mode_raw);
            self.turn_actor_on(
                guard_guid,
                foe_guid,
                Some((mode, AI_MODE_RAW_ENEMY)),
                &mut effects,
            );
        }
        effects
    }

    /// The enemies whose turn it is to go on after a target out of their reach, or who have
    /// lost sight of one that hides itself.
    pub fn enemies_thinking(
        &self,
        now: Instant,
        occupied: &BTreeSet<i32>,
        in_reach: &BTreeSet<i32>,
        swinging: &BTreeSet<i32>,
        casting: &BTreeSet<i32>,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> Vec<ThinkingEnemy> {
        self.world_state
            .actors
            .values()
            .filter(|actor| matches!(actor.ai_mode_raw, Some(AI_MODE_RAW_ENEMY | AI_MODE_RAW_PET)))
            .filter(|actor| !occupied.contains(&actor.guid) && !casting.contains(&actor.guid))
            .filter(|actor| !self.world_state.players.contains_key(&actor.guid))
            .filter_map(|actor| {
                let (actor_guid, target_guid) = (actor.guid, actor.target_guid?);
                // A pet knows where the one it is after is.
                let is_pet = actor.ai_mode_raw == Some(AI_MODE_RAW_PET);
                let perceived = is_pet
                    || self.actor_can_perceive_target(
                        actor_guid,
                        target_guid,
                        swinging.contains(&target_guid),
                        casting.contains(&target_guid),
                    );
                let due = self
                    .actor_next_enemy_move_at
                    .get(&actor_guid)
                    .is_none_or(|next| now >= *next);
                let thinks = if perceived {
                    due && !in_reach.contains(&actor_guid)
                        && (is_pet || self.sees_place_of(actor_guid, target_guid, collision))
                } else {
                    self.actor_position(target_guid).is_some()
                };
                (thinks && self.fighter_may_act(actor_guid, now, collision)).then_some(
                    ThinkingEnemy {
                        actor_guid,
                        target_guid,
                        sees_target: perceived,
                    },
                )
            })
            .collect()
    }

    fn sees_place_of(
        &self,
        actor_guid: i32,
        target_guid: i32,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> bool {
        let places = self
            .actor_position(actor_guid)
            .zip(self.actor_position(target_guid));
        places.is_some_and(|(from, to)| {
            collision.is_none_or(|collision| {
                self.actor_in_sight(actor_guid, from, target_guid, to, collision)
            })
        })
    }

    fn fighter_may_act(
        &self,
        actor_guid: i32,
        now: Instant,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> bool {
        self.world_state
            .actor(actor_guid)
            .is_some_and(runtime_actor_alive_for_combat)
            && self.ai_dispatch_update_allowed_in_world(actor_guid, collision)
            && !self.actor_is_busy(actor_guid, now)
            && self.actor_action_permission(actor_guid) != ActorActionPermission::Blocked
    }

    /// Whether an enemy about to strike its target may think of something else to do first.
    pub fn enemy_thinks_before_striking(
        &self,
        actor_guid: i32,
        target_guid: i32,
        now: Instant,
        swinging: &BTreeSet<i32>,
        casting: &BTreeSet<i32>,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> bool {
        let mode = self
            .world_state
            .actor(actor_guid)
            .and_then(|actor| actor.ai_mode_raw);
        let aware = match mode {
            Some(AI_MODE_RAW_PET) => true,
            Some(AI_MODE_RAW_ENEMY) => {
                self.actor_can_perceive_target(
                    actor_guid,
                    target_guid,
                    swinging.contains(&target_guid),
                    casting.contains(&target_guid),
                ) && self.sees_place_of(actor_guid, target_guid, collision)
            }
            _ => false,
        };
        aware && self.fighter_may_act(actor_guid, now, collision)
    }

    /// The companions in a fight, but for the one the player controls, with those they fight.
    pub fn fighting_companions(&self) -> Vec<(i32, i32)> {
        let leader_guid = self.current_player_guid();
        let companions = self.world_state.party_player_guids.iter().copied();
        companions
            .filter(|&guid| guid != 0 && guid != leader_guid && self.party_mode(guid).is_some())
            .filter_map(|guid| {
                let actor = self.world_state.actor(guid)?;
                // One with nothing to shoot has given up its attack, but not the fight.
                let target_guid = match actor.action_attack {
                    Some(action) => action.target_guid,
                    None if self.companions_out_of_ammo.contains_key(&guid) => actor.target_guid?,
                    None => return None,
                };
                (actor.ai_mode_raw == Some(AI_MODE_RAW_PARTY) && target_guid != 0)
                    .then_some((guid, target_guid))
            })
            .collect()
    }

    /// Whether it is time for a companion in a fight to think of what to do. It does so again
    /// after as long as its class has it, or at once with someone else to fight.
    pub fn companion_thinks(
        &mut self,
        actor_guid: i32,
        target_guid: i32,
        now: Instant,
        collision: Option<&crate::WorldCollisionMesh>,
    ) -> bool {
        let due = self
            .companion_next_thought_at
            .get(&actor_guid)
            .is_none_or(|&(against, next)| against != target_guid || now >= next);
        if !due || !self.fighter_may_act(actor_guid, now, collision) {
            return false;
        }
        let Some(profile) = self.actor_ai_profiles.get(&actor_guid) else {
            return false;
        };
        let next = now + duration_from_millis_i32(profile.attack_rate_ms);
        self.companion_next_thought_at
            .insert(actor_guid, (target_guid, next));
        true
    }

    /// The party, or everyone else, hears of one of theirs being hurt, and those who cannot see
    /// by whom may try to.
    pub(crate) fn tell_of_attacker(&mut self, victim_guid: i32, attacker_guid: i32) {
        let in_party = |guid| self.party_mode(guid).is_some();
        let party_hurt = in_party(victim_guid);
        if attacker_guid == 0 || self.world_state.actor(attacker_guid).is_none() {
            return;
        }
        let Some(position) = self.actor_position(victim_guid) else {
            return;
        };
        let hearing = self
            .actor_ai_profiles
            .keys()
            .copied()
            .filter(|&guid| guid != victim_guid && guid != attacker_guid)
            .filter(|&guid| in_party(guid) == party_hurt)
            .filter(|&guid| {
                self.world_state
                    .actor(guid)
                    .is_some_and(runtime_actor_alive_for_combat)
                    && self.actor_position(guid).is_some_and(|at| {
                        interaction_distance(position, at) <= NPC_DAMAGE_ALERT_RADIUS
                    })
            })
            .map(|guid| (guid, attacker_guid))
            .collect::<Vec<_>>();
        self.heard_attackers.extend(hearing);
    }

    /// The disciplines by which those that heard of an attacker they cannot see try to, however
    /// lately they used one.
    pub fn seekers_of_attackers(
        &mut self,
        now: Instant,
        swinging: &BTreeSet<i32>,
        casting: &BTreeSet<i32>,
    ) -> Vec<TargetedDisciplineRequest> {
        let heard = std::mem::take(&mut self.heard_attackers);
        heard
            .into_iter()
            .filter(|&(guid, attacker_guid)| {
                !self.discipline_forbidden(guid, DisciplineUse::Sense)
                    && !casting.contains(&guid)
                    && !swinging.contains(&guid)
                    && !self.actor_is_busy(guid, now)
                    && !self.actor_can_perceive_target(
                        guid,
                        attacker_guid,
                        swinging.contains(&attacker_guid),
                        casting.contains(&attacker_guid),
                    )
            })
            .filter_map(|(guid, _)| self.pick_discipline(guid, 0, DisciplineUse::Sense, now))
            .collect()
    }
}
