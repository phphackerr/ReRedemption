//! Lasting effects as they go with an actor into a save, out of one and from scene to scene.
use super::*;
use re_save::nsg::{EFFECT_COUNTED, EffectState, ItemUpdate};

/// On the definition of an effect that is not kept in saves.
const DEFINITION_NOT_SAVED: u32 = 0x100;
/// On an effect that was thrown away and is only waiting to be dropped.
const EFFECT_DISCARDED: i32 = 0x0200_0000;

/// The state of an effect as the world keeps it.
fn world_effect(
    effect: &EffectState,
    name: u32,
    game_time_ms: u32,
) -> crate::RuntimeActorEffectState {
    let payload = if effect.level < 0 {
        crate::RuntimeActorEffectPayload::Value {
            value_bits: effect.value,
            int_param: effect.int_param,
            float_param_bits: effect.float_param,
        }
    } else {
        crate::RuntimeActorEffectPayload::Level {
            level: effect.level,
            weapon_guid: effect.int_param,
            weapon_value_bits: effect.float_param,
        }
    };
    crate::RuntimeActorEffectState {
        effect_guid: effect.guid as i32,
        effect_name: Some(name),
        duration: match effect.ends_at {
            0 => 0,
            end => i32::try_from(end.saturating_sub(game_time_ms).max(1)).unwrap_or(i32::MAX),
        },
        creator_guid: effect.creator as i32,
        flags: (effect.flags & !EFFECT_COUNTED) as i32,
        payload,
    }
}

/// Lets a scene layer's scripts know of an effect the world has on an actor.
fn know_effect(
    host: &mut crate::RuntimeCodexHost,
    actor_guid: i32,
    effect: &crate::RuntimeActorEffectState,
) {
    let (level, value_bits, int_param, float_param_bits) = match effect.payload {
        crate::RuntimeActorEffectPayload::Level {
            level,
            weapon_guid,
            weapon_value_bits,
        } => (level, 0.0f32.to_bits(), weapon_guid, weapon_value_bits),
        crate::RuntimeActorEffectPayload::Value {
            value_bits,
            int_param,
            float_param_bits,
        } => (-1, value_bits, int_param, float_param_bits),
    };
    host.seed_actor_effect_with_flags_and_mode(
        actor_guid,
        effect.effect_guid,
        effect.effect_name,
        level,
        value_bits,
        int_param,
        float_param_bits,
        effect.flags,
        matches!(
            effect.payload,
            crate::RuntimeActorEffectPayload::Value { .. }
        ),
    );
}

/// Gives the actors of a scene layer the effects they have before any script of it runs: the
/// players theirs from the scene before, and every actor made new here what its kind always
/// has. `made` lists the layer's actors in the order they are made.
pub(crate) fn give_effects_before_scripts(
    host: &mut crate::RuntimeCodexHost,
    earlier: &[ScriptSession],
    world_state: &mut crate::RuntimeWorldState,
    progress: &PersistentRpgState,
    made: impl Iterator<Item = i32>,
) {
    for (&player_guid, player) in &progress.players {
        let Some(actor) = world_state.actors.get_mut(&player_guid) else {
            continue;
        };
        for effect in &player.effects {
            if actor
                .effects
                .iter()
                .all(|known| known.effect_guid != effect.guid as i32)
            {
                let name = host.intern_host_string(effect.name.clone());
                actor
                    .effects
                    .push(world_effect(effect, name, progress.game_time_ms));
            }
        }
    }
    for actor in world_state.actors.values() {
        for effect in &actor.effects {
            if let Some((handle, name)) = effect.effect_name.and_then(|handle| {
                let name = earlier.iter().find_map(|session| {
                    session.session.script_runtime.host().string_value(handle)
                })?;
                Some((handle, name.to_owned()))
            }) {
                host.register_string(handle, name);
            }
            know_effect(host, actor.guid, effect);
        }
    }
    let mut given = BTreeSet::new();
    for actor_guid in made {
        if progress.players.contains_key(&actor_guid) || !given.insert(actor_guid) {
            continue;
        }
        host.give_standing_effects(actor_guid);
    }
}

impl GameRuntime {
    /// The lasting effects on an actor, to go with it to another scene. Effects that act once
    /// have done so already.
    pub fn carried_effects(&self, actor_guid: i32) -> Vec<EffectState> {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return Vec::new();
        };
        let now_ms = self.game_time_ms_at(re_core::clock::now());
        // What each effect's script keeps is asked of a copy of its scene, so the live one is
        // left alone.
        let mut copies = BTreeMap::new();
        actor
            .effects
            .iter()
            .filter(|effect| effect.flags & EFFECT_DISCARDED == 0)
            .filter_map(|effect| {
                let name = self.resolve_optional_string_handle(effect.effect_name)?;
                let metadata =
                    self.actor_effect_application_metadata(&name, effect.payload, effect.duration);
                if matches!(metadata.map(|m| m.0), Some(1 | 4 | 7 | 9)) {
                    return None;
                }
                let times = self
                    .actor_effect_runtimes
                    .get(&effect.effect_guid)
                    .cloned()
                    .unwrap_or_else(|| ActorEffectRuntimeState {
                        expiry_game_time_ms: Self::actor_effect_expiry_game_time_ms(
                            now_ms,
                            effect.duration,
                        ),
                        next_tick_game_time_ms: Self::actor_effect_first_tick_game_time_ms(
                            now_ms,
                            metadata.map_or(0, |m| m.3),
                        ),
                    });
                let (level, value, int_param, float_param) = match effect.payload {
                    crate::RuntimeActorEffectPayload::Level {
                        level,
                        weapon_guid,
                        weapon_value_bits,
                    } => (
                        level,
                        metadata.map_or(0, |m| m.2.to_bits()),
                        weapon_guid,
                        weapon_value_bits,
                    ),
                    crate::RuntimeActorEffectPayload::Value {
                        value_bits,
                        int_param,
                        float_param_bits,
                    } => (-1, value_bits, int_param, float_param_bits),
                };
                Some(EffectState {
                    guid: effect.effect_guid as u32,
                    name,
                    ends_at: times.expiry_game_time_ms,
                    acts_at: times.next_tick_game_time_ms,
                    creator: effect.creator_guid as u32,
                    flags: effect.flags as u32,
                    level,
                    value,
                    int_param,
                    float_param,
                    script: self.effect_script_state(effect.effect_guid, &mut copies),
                })
            })
            .collect()
    }

    fn effect_script_state(
        &self,
        effect_guid: i32,
        copies: &mut BTreeMap<usize, crate::CodexSceneSession>,
    ) -> Option<re_save::nsg::EffectScript> {
        let instance = self.actor_effect_script_instances.get(&effect_guid)?;
        let live = &self.sessions.get(instance.session_index)?.session;
        let session = copies
            .entry(instance.session_index)
            .or_insert_with(|| live.clone());
        let guid = session
            .scene_runtime
            .instances
            .get(instance.instance_index)?
            .script_handle;
        Some(re_save::nsg::EffectScript {
            class_name: instance.class_name.clone(),
            guid,
            data: session.save_script_data(instance.instance_index)?,
        })
    }

    /// The effects on an actor that go into a save, as a save marks them.
    pub(crate) fn saved_effects(&self, actor_guid: i32) -> Vec<EffectState> {
        let mut effects = self.carried_effects(actor_guid);
        effects.retain_mut(|effect| {
            let definition = self.effect_definition(&effect.name);
            if let Some(definition) = &definition
                && !matches!(definition.effect_type, 2 | 5 | 8 | 10)
            {
                effect.flags |= EFFECT_COUNTED;
            }
            definition.is_none_or(|definition| definition.flags & DEFINITION_NOT_SAVED == 0)
        });
        effects
    }

    /// Puts the effects an actor was saved with on it, in place of those it was given as the
    /// scene started. `carried` is what it carried, with the effects its items gave.
    pub(crate) fn restore_saved_effects<'a>(
        &mut self,
        actor_guid: i32,
        effects: &[EffectState],
        carried: impl Iterator<Item = (u32, &'a [u32])>,
    ) {
        let Some(actor) = self.world_state.actor(actor_guid) else {
            return;
        };
        let before: Vec<i32> = actor.effects.iter().map(|e| e.effect_guid).collect();
        for effect_guid in before {
            self.discard_actor_effect_silently(actor_guid, effect_guid);
        }
        let now_ms = self.game_time_ms_at(re_core::clock::now());
        for effect in effects {
            // An effect no one knows any more is gone.
            if effect.guid == 0 || self.effect_definition(&effect.name).is_none() {
                continue;
            }
            let Some((first, rest)) = self.sessions.split_first_mut() else {
                return;
            };
            let handle = first
                .session
                .script_runtime
                .host_mut()
                .intern_host_string(effect.name.clone());
            for session in rest {
                session
                    .session
                    .script_runtime
                    .host_mut()
                    .register_string(handle, effect.name.clone());
            }
            let state = world_effect(effect, handle, now_ms);
            for session in &mut self.sessions {
                know_effect(
                    session.session.script_runtime.host_mut(),
                    actor_guid,
                    &state,
                );
            }
            if let Some(actor) = self.world_state.actor_mut(actor_guid) {
                actor.effects.push(state);
            }
        }
        self.resume_effects(actor_guid, effects);
        for (item_guid, given) in carried {
            self.restore_item_effect_links(actor_guid, item_guid as i32, given);
        }
        self.refresh_composed_actor_effect_state(actor_guid);
    }

    /// Goes on with effects an actor already has where they were left: their times, their
    /// scripts and who they tie the actor to.
    pub(crate) fn resume_effects(&mut self, actor_guid: i32, effects: &[EffectState]) {
        let now = re_core::clock::now();
        for effect in effects {
            let effect_guid = effect.guid as i32;
            let Some(state) = self.world_state.actor(actor_guid).and_then(|actor| {
                actor
                    .effects
                    .iter()
                    .find(|known| known.effect_guid == effect_guid)
                    .copied()
            }) else {
                continue;
            };
            self.actor_effect_runtimes.insert(
                effect_guid,
                ActorEffectRuntimeState {
                    expiry_game_time_ms: effect.ends_at,
                    next_tick_game_time_ms: effect.acts_at,
                },
            );
            let effect_type = self.effect_type_for_name_handle(state.effect_name);
            self.apply_majesty_effect_started(
                actor_guid,
                effect_guid,
                state.effect_name,
                state.creator_guid,
            );
            self.apply_pet_effect_started(
                actor_guid,
                effect_guid,
                effect_type,
                state.creator_guid,
                now,
            );
            self.apply_possessing_effect_started(
                actor_guid,
                effect_guid,
                effect_type,
                state.creator_guid,
                now,
            );
            if effect.script.as_ref().is_some_and(|script| {
                self.restore_actor_effect_script(
                    actor_guid,
                    effect_guid,
                    state.creator_guid,
                    &effect.name,
                    script,
                )
            }) {
                continue;
            }
            // With nothing kept to read, the effect's script starts again in this scene.
            let mut started = ScriptEffects::default();
            self.start_actor_effect_script(
                actor_guid,
                effect_guid,
                &effect.name,
                state.creator_guid,
                state.duration,
                &mut started,
                0,
            );
            self.initial_render_updates.extend(started.render_updates);
        }
    }

    /// Brings back the script of an effect an actor came into the scene with, handing it what
    /// it kept, as a script read from a save is.
    fn restore_actor_effect_script(
        &mut self,
        actor_guid: i32,
        effect_guid: i32,
        creator_guid: i32,
        effect_name: &str,
        script: &re_save::nsg::EffectScript,
    ) -> bool {
        let Some((session_index, class_name)) = self.effect_script_class_for_name(effect_name)
        else {
            return false;
        };
        let Some(session) = self.sessions.get_mut(session_index) else {
            return false;
        };
        let session = &mut session.session;
        let class_name = if session.script_runtime.has_class(&script.class_name) {
            script.class_name.clone()
        } else {
            class_name
        };
        let Some(instance_index) = session
            .instantiate_transient_script(&class_name, u32::try_from(actor_guid).unwrap_or(0))
        else {
            return false;
        };
        if !session.restore_script_data(instance_index, &script.data) {
            session.deactivate_transient_script(instance_index);
            return false;
        }
        self.actor_effect_script_instances.insert(
            effect_guid,
            ActorEffectScriptInstanceRef {
                session_index,
                instance_index,
                class_name,
                effect_name: Some(effect_name.to_owned()),
                actor_guid,
                creator_guid,
            },
        );
        let (_, updates) = self.apply_new_world_commands_for_session(session_index);
        self.initial_render_updates.extend(updates);
        true
    }

    /// The guids of the effects an item gave its wearer; see [`ItemUpdate::given`].
    pub(crate) fn item_effect_links(&self, item_guid: i32) -> Vec<u32> {
        self.sessions
            .iter()
            .map(|session| {
                session
                    .session
                    .script_runtime
                    .host()
                    .item_effect_links(item_guid)
            })
            .find(|links| !links.is_empty())
            .unwrap_or_default()
            .into_iter()
            .map(|guid| guid as u32)
            .collect()
    }

    pub(crate) fn restore_item_effect_links(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        given: &[u32],
    ) {
        let links: Vec<i32> = given.iter().map(|&guid| guid as i32).collect();
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .restore_item_effect_links(actor_guid, item_guid, &links);
        }
    }

    /// Tells every scene layer of the effects the others gave while the scene was starting.
    pub(crate) fn share_effects_given_at_start(&mut self) {
        let effects: Vec<_> = self
            .world_state
            .actors
            .values()
            .flat_map(|actor| actor.effects.iter().map(|effect| (actor.guid, *effect)))
            .collect();
        for (actor_guid, effect) in &effects {
            let name = self.resolve_optional_string_handle(effect.effect_name);
            for session in &mut self.sessions {
                let host = session.session.script_runtime.host_mut();
                if let (Some(handle), Some(name)) = (effect.effect_name, &name) {
                    host.register_string(handle, name.clone());
                }
                know_effect(host, *actor_guid, effect);
            }
        }
        let known: BTreeSet<i32> = effects.iter().map(|(_, e)| e.effect_guid).collect();
        let actors: Vec<i32> = self.world_state.actors.keys().copied().collect();
        for session in &mut self.sessions {
            let host = session.session.script_runtime.host_mut();
            for &actor_guid in &actors {
                for effect_guid in host.actor_effect_guids(actor_guid) {
                    if !known.contains(&effect_guid) {
                        host.seed_actor_effect_removed(actor_guid, effect_guid, None);
                    }
                }
            }
        }
        for actor_guid in actors {
            self.keep_actor_stats(actor_guid);
        }
    }

    /// Starts an effect given before the scene could run it.
    pub(crate) fn begin_effect_given_at_start(
        &mut self,
        effect: &ActorEffectSnapshot,
        effects: &mut ScriptEffects,
    ) {
        let Some(state) = self
            .world_state
            .actor(effect.actor_guid)
            .and_then(|actor| {
                actor
                    .effects
                    .iter()
                    .find(|known| known.effect_guid == effect.effect_guid)
            })
            .copied()
        else {
            return;
        };
        self.dispatch_actor_effect_started(
            effect.actor_guid,
            state.effect_guid,
            state.effect_name,
            state.flags,
            state.duration,
            state.creator_guid,
            effects,
            0,
        );
    }

    /// Ends what was on an actor who died, unless a script has brought it back by now. What
    /// its worn items give stays.
    pub(crate) fn end_effects_of_the_dead(
        &mut self,
        actor_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        if self
            .world_state
            .actor(actor_guid)
            .is_some_and(|actor| actor.flags & THING_AF_DEAD != 0)
        {
            self.end_passing_effects(actor_guid, effects, depth);
        }
    }

    pub(crate) fn end_passing_effects(
        &mut self,
        actor_guid: i32,
        effects: &mut ScriptEffects,
        depth: usize,
    ) {
        let Some(session) = self.sessions.first_mut() else {
            return;
        };
        if session
            .session
            .script_runtime
            .host_mut()
            .end_passing_effects(actor_guid)
        {
            self.collect_new_world_command_effects(0, effects, depth);
        }
    }

    /// Keeps an actor's stats in the world as the scripts have them, after an effect changed
    /// them there.
    pub(crate) fn keep_actor_stats(&mut self, actor_guid: i32) {
        let Some(session) = self.sessions.first() else {
            return;
        };
        let host = session.session.script_runtime.host();
        let Some(actor) = self.world_state.actors.get_mut(&actor_guid) else {
            return;
        };
        for stat in 0..=18 {
            if let Some(bits) = host.actor_stat_bits_if_known(actor_guid, stat) {
                actor.stat_bits.insert(stat, bits);
                actor
                    .base_stat_bits
                    .insert(stat, host.actor_base_stat_bits(actor_guid, stat));
            }
        }
    }

    /// Puts back on a living actor what its kind always has, when it was saved with nothing.
    pub(crate) fn give_missing_standing_effects(&mut self, actor_guid: i32) {
        let dead = self
            .world_state
            .actor(actor_guid)
            .is_none_or(|actor| actor.flags & THING_AF_DEAD != 0 || !actor.effects.is_empty());
        if dead {
            return;
        }
        let Some(session) = self.sessions.first_mut() else {
            return;
        };
        session
            .session
            .script_runtime
            .host_mut()
            .give_standing_effects(actor_guid);
        let (_, updates) = self.apply_new_world_commands_for_session(0);
        self.initial_render_updates.extend(updates);
    }

    /// The counter effects take their guids from.
    pub(crate) fn effect_guid_counter(&self) -> Option<&crate::codex::host::GuidCounter> {
        self.sessions
            .first()
            .map(|session| session.session.script_runtime.host().effect_guids())
    }

    /// Goes on numbering effects after a restore from `next`, or past those now on actors.
    pub(crate) fn number_effects_from(&self, next: u32) {
        let last = self
            .world_state
            .actors
            .values()
            .flat_map(|actor| actor.effects.iter())
            .map(|effect| effect.effect_guid as u32)
            .max()
            .unwrap_or(0);
        if let Some(counter) = self.effect_guid_counter() {
            counter.set(next.max(last.saturating_add(1)));
        }
    }
}

/// The items something was saved carrying, with the effects each gave its wearer.
pub(crate) fn given_by(items: &[ItemUpdate]) -> impl Iterator<Item = (u32, &[u32])> {
    items.iter().map(|item| (item.guid, item.given.as_slice()))
}
