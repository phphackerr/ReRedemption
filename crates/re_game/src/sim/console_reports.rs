//! Scene reports share the team rules used by combat.
use super::*;

impl GameRuntime {
    pub fn console_scene_report(&mut self, counts: bool) -> Vec<String> {
        let player = self.current_player_guid();
        let team = |id| self.actor_ai_profiles.get(&id).and_then(|p| p.team);
        let mut groups: Vec<(String, usize)> = Vec::new();
        let mut truncated = false;
        let mut lines = Vec::new();
        let mut actors = Vec::new();
        let (mut xp, mut gold, mut value) = (0i64, 0i64, 0i64);
        for (&id, actor) in &self.world_state.actors {
            if id == player
                || self.world_state.party_player_guids.contains(&id)
                || !self.thing_belongs_to_current_location(id)
                || !self
                    .world_state
                    .thing(id)
                    .is_some_and(|t| t.in_world && !t.removed)
            {
                continue;
            }
            let friendly = self
                .actor_additive_effect_type_value(id, EFFECT_TYPE_TEAMFRIENDLY, 0)
                .filter(|n| n.fract() == 0.)
                .map(|n| n as i32);
            if actor_teams_allied(team(player), team(id), friendly) {
                continue;
            }
            let name = self
                .thing_template_name(id)
                .unwrap_or_else(|| id.to_string());
            if counts {
                if let Some((_, n)) = groups
                    .iter_mut()
                    .find(|(k, _)| k.eq_ignore_ascii_case(&name))
                {
                    *n += 1;
                } else if groups.len() < 64 {
                    groups.push((name, 1));
                } else {
                    truncated = true;
                }
                continue;
            }
            if actor.flags & THING_AF_DEAD != 0 {
                continue;
            }
            xp += i64::from(actor.experience);
            actors.push((name, actor.experience));
        }
        for (name, experience) in actors {
            lines.push(format!("Actor XP {experience} ({name})"));
            let Some(session) = self.sessions.first_mut() else {
                continue;
            };
            let host = session.session.script_runtime.host_mut();
            let Some((item_name, item)) = host.roll_actor_drop(&name) else {
                continue;
            };
            if item.item_flags & 0x80 != 0 {
                let amount = item.item_charges;
                gold += i64::from(amount);
                lines.push(format!("-- drops cash {amount}"));
            } else {
                let price = host.template_item_value(item);
                value += i64::from(price);
                lines.push(format!("  drops item {price} ({item_name})"));
            }
        }
        if counts {
            lines.extend(groups.into_iter().map(|(name, n)| format!("{name}\t{n}")));
            if truncated {
                lines.push("Too many enemies, some were discarded".into());
            }
        } else {
            lines.extend([
                format!("Total XP value in scene : {xp}"),
                format!("Total $$ value in scene : {gold}"),
                format!("Total item val in scene : {value}"),
            ]);
        }
        lines
    }
}
