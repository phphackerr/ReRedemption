//! What an actor is past its stats, as saves and the next scene keep it.
use super::*;
use re_save::traits::{ActorTraits, PlayerTraits};

impl GameRuntime {
    fn actor_template_metadata(&self, guid: i32) -> Option<re_scene::ThingTemplateMetadata> {
        self.sessions.iter().find_map(|session| {
            session
                .session
                .script_runtime
                .host()
                .thing_template_metadata(guid)
        })
    }

    pub(crate) fn actor_traits(&self, actor_guid: i32) -> ActorTraits {
        let mut traits = ActorTraits::default();
        if let Some(template) = self.actor_template_metadata(actor_guid) {
            traits.aura = template.actor_aura;
            traits.clan = template.actor_clan().map(str::to_ascii_lowercase);
            traits.treasure_class = template.treasure_class;
            traits.walk_speed = template.actor_walk_speed_bits;
            traits.run_speed = template.actor_run_speed_bits;
            traits.kill_experience = template.actor_experience as u32;
            if let Some(team) = template.actor_team {
                traits.team = team as u8;
            }
        }
        if let Some(team) = self
            .actor_ai_profiles
            .get(&actor_guid)
            .and_then(|profile| profile.team)
        {
            traits.team = team.clamp(0, 19) as u8;
        }
        traits.body_fades_at = self.body_fade_times.get(&actor_guid).copied().unwrap_or(0);
        let hosts = || {
            self.sessions
                .iter()
                .map(|session| session.session.script_runtime.host())
        };
        traits.archetype = hosts().find_map(|host| host.actor_archetype(actor_guid));
        if let Some((aura, text)) = hosts().find_map(|host| host.actor_aura_given(actor_guid)) {
            traits.aura = aura;
            traits.aura_text = text.map(str::to_owned);
        }
        if let Some(host) = hosts().next() {
            traits.base_soaks = host.actor_base_soak_bits(actor_guid);
            traits.soaks = host.actor_soak_bits(actor_guid);
            traits.disciplines = host.actor_discipline_states(actor_guid);
            traits.selected_discipline = host
                .selected_actor_discipline_name(actor_guid)
                .and_then(|handle| host.string_value(handle))
                .map(str::to_ascii_lowercase);
        }
        traits
    }

    pub(crate) fn player_name(&self, player_guid: i32) -> Option<String> {
        self.sessions
            .iter()
            .find_map(|session| {
                session
                    .session
                    .script_runtime
                    .host()
                    .player_name(player_guid)
            })
            .map(str::to_owned)
    }

    fn player_head_model(&self, player_guid: i32) -> Option<String> {
        self.player_look(player_guid).head_model_name.or_else(|| {
            self.actor_template_metadata(player_guid)?
                .actor_head_model()
                .map(str::to_owned)
        })
    }

    /// `None` for an actor that is not a player.
    pub(crate) fn player_traits(&self, player_guid: i32) -> Option<PlayerTraits> {
        self.world_state.players.get(&player_guid)?;
        Some(PlayerTraits {
            display_name: self
                .player_name(player_guid)
                .or_else(|| self.thing_template_name(player_guid))
                .unwrap_or_default(),
            head_model: self.player_head_model(player_guid),
        })
    }

    /// What an actor was saved as, its disciplines too.
    pub(crate) fn restore_actor_traits(&mut self, actor_guid: i32, traits: &ActorTraits) {
        self.carry_actor_traits(actor_guid, traits);
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .restore_actor_disciplines(
                    actor_guid,
                    &traits.disciplines,
                    traits.selected_discipline.as_deref(),
                );
        }
    }

    /// What an actor is apart from its disciplines, which go with it on their own.
    pub(crate) fn carry_actor_traits(&mut self, actor_guid: i32, traits: &ActorTraits) {
        if traits.body_fades_at == 0 {
            self.body_fade_times.remove(&actor_guid);
        } else {
            self.body_fade_times
                .insert(actor_guid, traits.body_fades_at);
        }
        self.world_state
            .seed_actor_base_soak_bits(actor_guid, traits.base_soaks);
        for session in &mut self.sessions {
            let host = session.session.script_runtime.host_mut();
            if let Some(archetype) = traits.archetype {
                host.seed_actor_archetype(actor_guid, archetype);
            }
            host.restore_actor_aura(actor_guid, traits.aura, traits.aura_text.as_deref());
            host.restore_actor_soak_bits(actor_guid, traits.base_soaks, traits.soaks);
        }
    }

    pub(crate) fn seed_player_name(&mut self, player_guid: i32, name: &str) {
        for session in &mut self.sessions {
            session
                .session
                .script_runtime
                .host_mut()
                .seed_player_name(player_guid, name);
        }
    }

    /// `layer` is the scene layer the player is drawn in.
    pub(crate) fn restore_player_traits(
        &mut self,
        layer: usize,
        player_guid: i32,
        traits: &PlayerTraits,
    ) {
        self.seed_player_name(player_guid, &traits.display_name);
        let Some(head) = &traits.head_model else {
            return;
        };
        if self
            .player_head_model(player_guid)
            .is_some_and(|current| current.eq_ignore_ascii_case(head))
        {
            return;
        }
        if let Some(session) = self.sessions.get_mut(layer) {
            session
                .session
                .script_runtime
                .host_mut()
                .restore_player_head_model(player_guid, head);
            let (_, updates) = self.apply_new_world_commands_for_session(layer);
            self.initial_render_updates.extend(updates);
        }
    }
}
