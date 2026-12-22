//! What becomes of the dead: their bodies fade from sight and are taken from the world.
use super::*;

/// How long a body lies before it fades, and a player's.
const BODY_LIES_MS: u32 = 30_000;
const PLAYER_BODY_LIES_MS: u32 = 5_000;
/// How long it takes to fade.
const BODY_FADE_MS: f32 = 4_800.0;
/// How long after dying an actor is taken from the world.
const BODY_GONE_MS: u32 = 35_000;
/// How long a summoned pet takes to fade once its master lets it go.
const RELEASED_PET_FADE_MS: u32 = 5_000;
/// Townsfolk, who stay in the world when they die.
const BEHAVIOR_TOWNSFOLK: u32 = 1;

impl GameRuntime {
    /// Sets the time at which the body of an actor who just died goes.
    pub(crate) fn lay_out_body(&mut self, actor_guid: i32, now: Instant) {
        if actor_guid == 0 {
            return;
        }
        let now_ms = self.game_time_ms_at(now);
        let player = self.thing_game_types.get(&actor_guid) == Some(&THING_TYPE_PLAYER);
        let lies_ms = if player {
            PLAYER_BODY_LIES_MS
        } else {
            BODY_LIES_MS
        };
        self.body_fade_times
            .insert(actor_guid, now_ms.wrapping_add(lies_ms));
        let townsfolk = self
            .actor_ai_profiles
            .get(&actor_guid)
            .is_some_and(|profile| {
                profile.initial_mode_raw == AI_MODE_RAW_PEDWANDER
                    || profile.behavior_class == BEHAVIOR_TOWNSFOLK
            });
        if !player && !townsfolk {
            self.seed_thing_expire_time(actor_guid, now_ms.wrapping_add(BODY_GONE_MS) as i32);
        }
    }

    /// Whether a body still lies where a discipline can reach it. A player's always does.
    pub(crate) fn actor_corpse_targetable(
        &self,
        actor_guid: i32,
        kind: crate::RuntimeThingKind,
    ) -> bool {
        kind == crate::RuntimeThingKind::Player || self.body_fade_times.contains_key(&actor_guid)
    }

    /// Keeps in the world an actor that is dead no more.
    pub(crate) fn raise_body(&mut self, actor_guid: i32) {
        if self.body_fade_times.remove(&actor_guid).is_some()
            || self
                .world_state
                .thing(actor_guid)
                .is_some_and(|thing| thing.expire_time_ms != 0)
        {
            self.seed_thing_expire_time(actor_guid, 0);
        }
    }

    /// Lets a summoned pet fade from sight and then takes it from the world.
    pub(crate) fn release_summoned_pet(&mut self, pet_guid: i32, now: Instant) {
        self.let_thing_go(
            pet_guid,
            RELEASED_PET_FADE_MS as f32,
            RELEASED_PET_FADE_MS,
            now,
        );
    }

    /// Lets a thing fade from sight and then, `gone_ms` from now, takes it from the world.
    pub(crate) fn let_thing_go(
        &mut self,
        thing_guid: i32,
        fade_ms: f32,
        gone_ms: u32,
        now: Instant,
    ) {
        let gone_at = self.game_time_ms_at(now).wrapping_add(gone_ms);
        self.seed_thing_expire_time(thing_guid, gone_at as i32);
        self.fading_things.push((thing_guid, fade_ms));
    }

    /// Has a body fade at once, leaving nothing of it to be found.
    pub fn dissolve_body(&mut self, actor_guid: i32, fade_ms: f32) -> ScriptRenderUpdate {
        self.body_fade_times.remove(&actor_guid);
        self.fade_thing(actor_guid, fade_ms)
    }

    /// Takes a thing from the world.
    pub fn take_thing_away(&mut self, thing_guid: i32) -> ScriptEffects {
        let mut effects = ScriptEffects::default();
        if let Some(session) = self.sessions.first_mut() {
            session
                .session
                .script_runtime
                .host_mut()
                .queue_thing_remove(thing_guid);
            self.collect_new_world_command_effects(0, &mut effects, 0);
        }
        effects
    }

    fn fade_thing(&mut self, thing_guid: i32, fade_ms: f32) -> ScriptRenderUpdate {
        let (alpha_bits, ramp_time_bits) = (0.0f32.to_bits(), fade_ms.to_bits());
        self.world_state
            .apply_command(&crate::RuntimeWorldCommand::ThingSetAlpha {
                thing_guid,
                alpha_bits,
                ramp_time_bits,
            });
        ScriptRenderUpdate::ModelAlpha {
            thing_guid,
            alpha_bits,
            ramp_time_bits,
        }
    }

    pub(crate) fn advance_fading_bodies(&mut self, now: Instant, report: &mut ScriptAdvanceReport) {
        for (thing_guid, fade_ms) in std::mem::take(&mut self.fading_things) {
            let update = self.fade_thing(thing_guid, fade_ms);
            report.render_updates.push(update);
        }
        let now_ms = self.game_time_ms_at(now);
        let fading: Vec<i32> = self
            .body_fade_times
            .iter()
            .filter(|&(_, &fades_at)| fades_at < now_ms)
            .map(|(&actor_guid, _)| actor_guid)
            .collect();
        for actor_guid in fading {
            self.body_fade_times.remove(&actor_guid);
            let update = self.fade_thing(actor_guid, BODY_FADE_MS);
            report.render_updates.push(update);
        }
    }
}
