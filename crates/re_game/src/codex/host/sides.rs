//! The team and the clan of actors.
use super::*;

/// The team of an actor whose template names none.
const NO_TEAM: u8 = 8;

impl RuntimeCodexHost {
    pub(crate) fn seed_template_ai(
        &mut self,
        template_ai: std::sync::Arc<Vec<re_scene::RenderSceneActorAiPlan>>,
    ) {
        self.template_ai = template_ai;
    }

    /// How an actor scripts made behaves, by its template.
    pub(crate) fn made_actor_ai(&self, actor_guid: i32) -> Option<crate::sim::ActorAiProfile> {
        let name = self.thing_template_name(actor_guid)?;
        let plan = self.template_ai.iter().find(|plan| {
            let template = plan.actor_template_name.as_deref();
            template.is_some_and(|template| template.eq_ignore_ascii_case(name))
        })?;
        Some(crate::sim::ActorAiProfile::from_plan(plan))
    }

    pub fn actor_teams(&self, actor_guid: i32) -> Option<ActorTeams> {
        self.actor_teams.get(&actor_guid).copied().or_else(|| {
            let metadata = self.thing_template_metadata(actor_guid)?;
            metadata.actor_start?;
            let team = metadata.actor_team.map_or(NO_TEAM, |team| team as u8);
            Some(ActorTeams {
                now: team,
                own: team,
            })
        })
    }

    pub(crate) fn seed_actor_teams(&mut self, actor_guid: i32, teams: ActorTeams) {
        self.actor_teams.insert(actor_guid, teams);
    }

    fn known_teams(&self, actor_guid: i32) -> Option<ActorTeams> {
        self.is_actor_or_player_guid(actor_guid).then(|| {
            self.actor_teams(actor_guid).unwrap_or(ActorTeams {
                now: NO_TEAM,
                own: NO_TEAM,
            })
        })
    }

    /// The team the actor is on, or with `own` the one it goes back to; -1 for what is no actor.
    pub(crate) fn actor_get_team(&self, args: &[CodexHostValue], own: bool) -> CodexNativeOutcome {
        let teams = receiver_guid(args).and_then(|guid| self.known_teams(guid));
        let team = teams.map_or(-1, |teams| {
            i32::from(if own { teams.own } else { teams.now })
        });
        CodexNativeOutcome::Returned(CodexHostValue::Int(team))
    }

    /// Answers with the team the actor had.
    pub(crate) fn actor_set_team(
        &mut self,
        args: &[CodexHostValue],
        own: bool,
    ) -> CodexNativeOutcome {
        let Some(team) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let actor_guid = receiver_guid(args).unwrap_or(0);
        let Some(mut teams) = self.known_teams(actor_guid) else {
            return CodexNativeOutcome::Returned(CodexHostValue::Int(-1));
        };
        let changed = if own { &mut teams.own } else { &mut teams.now };
        let old = std::mem::replace(changed, team as u8);
        self.actor_teams.insert(actor_guid, teams);
        self.world_commands
            .push(RuntimeWorldCommand::ActorSetTeam { actor_guid, teams });
        CodexNativeOutcome::Returned(CodexHostValue::Int(i32::from(old)))
    }

    fn actor_clan(&self, actor_guid: i32) -> Option<&Clan> {
        let metadata = self.thing_template_metadata(actor_guid)?;
        let name = metadata.actor_clan()?;
        self.clans
            .iter()
            .find(|clan| clan.name.eq_ignore_ascii_case(name))
    }

    pub(crate) fn actor_get_clan_number(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let clan = receiver_guid(args).and_then(|guid| self.actor_clan(guid));
        CodexNativeOutcome::Returned(CodexHostValue::Int(clan.map_or(-1, Clan::number)))
    }

    /// The text `of` the actor's clan, or `none` when it has no such text or no clan.
    pub(crate) fn actor_get_clan_text(
        &mut self,
        args: &[CodexHostValue],
        of: impl Fn(&Clan) -> Option<&str>,
        none: &str,
    ) -> CodexNativeOutcome {
        let clan = receiver_guid(args).and_then(|guid| self.actor_clan(guid));
        let text = clan.and_then(of).unwrap_or(none).to_owned();
        let handle = self.intern_host_string(&text);
        CodexNativeOutcome::Returned(CodexHostValue::Object(handle))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_actor_changes_sides_and_remembers_its_own() {
        let mut host = RuntimeCodexHost::new(Default::default());
        let start = re_scene::ActorStart {
            health_bits: 0,
            max_health_bits: 0,
            stat_bits: [0; _],
            soak_bits: [0; 10],
            archetype: 0,
            flags: 0,
            experience: 0,
        };
        let metadata = ThingTemplateMetadata {
            thing_type: Some(0),
            actor_start: Some(start),
            actor_team: Some(3),
            ..Default::default()
        };
        host.seed_thing_template_defaults("rat", metadata);
        let rat = host.spawn_unowned_thing_from_template("rat").unwrap();
        let int = |value| CodexNativeOutcome::Returned(CodexHostValue::Int(value));
        assert_eq!(host.actor_teams(rat), Some(ActorTeams { now: 3, own: 3 }));
        let teams = ActorTeams { now: 0, own: 3 };
        host.seed_actor_teams(rat, teams);
        assert_eq!(host.actor_teams(rat), Some(teams));
        assert_eq!(host.actor_get_team(&[], false), int(-1));
    }
}
