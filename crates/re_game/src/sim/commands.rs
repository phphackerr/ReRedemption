//! Gameplay commands run through the same actor and script state as gameplay.
use super::*;
use crate::CodexHostValue::{FloatBits, Int, Object};
use anyhow::{bail, ensure};

impl GameRuntime {
    /// The switches console commands turned on. They last for the game, not for one scene.
    pub fn console_switches(&self) -> BTreeSet<String> {
        self.console_switches.clone()
    }

    /// Turns on in a new scene the switches the console turned on before it.
    pub fn keep_console_switches(&mut self, switches: BTreeSet<String>) {
        let free_casting = switches.contains("freecasting");
        for session in &mut self.sessions {
            session.session.script_runtime.host_mut().free_casting = free_casting;
        }
        let player_guid = self.current_player_guid();
        if switches.contains("god")
            && let Some(actor) = self.world_state.actors.get_mut(&player_guid)
        {
            actor.flags |= THING_AF_INVUL;
            let flags = actor.flags;
            self.seed_actor_flags(player_guid, flags, false);
        }
        self.console_switches = switches;
    }

    pub fn console_gameplay(
        &mut self,
        cmd: &str,
        args: &[String],
    ) -> Result<(String, ScriptEffects)> {
        let id = self.current_player_guid();
        ensure!(id != 0 && !self.sessions.is_empty(), "No active player");
        let arg = |n: usize| {
            args.get(n)
                .map(String::as_str)
                .with_context(|| format!("{cmd} needs argument {}", n + 1))
        };
        let number = |n| -> Result<i32> { Ok(arg(n)?.parse()?) };
        let value = |n| -> Result<f32> {
            let v = arg(n)?.parse::<f32>()?;
            ensure!(v.is_finite(), "Expected finite number");
            Ok(v)
        };
        let integer = |i, default| {
            if args.len() > i {
                number(i)
            } else {
                Ok(default)
            }
        };
        let player = Object(id as u32);
        let mut effects = ScriptEffects::default();
        let output = match cmd {
            "dropcash" => {
                let amount = integer(0, 1000)?;
                let pos = self.thing_position(id).context("Missing player position")?;
                let report = self.spawn_unowned_nex_thing(id, "GoldBag", pos, [0.; 3]);
                let bag = report.projectile_guid.context("Cannot spawn GoldBag")?;
                self.world_state
                    .things
                    .get_mut(&bag)
                    .context("Missing GoldBag")?
                    .item_charges = amount;
                for s in &mut self.sessions {
                    s.session
                        .script_runtime
                        .host_mut()
                        .seed_item_charges(bag, amount);
                }
                effects.render_updates = report.render_updates;
                effects.new_world_commands = report.new_world_commands;
                format!("dropcash {amount} {bag}")
            }
            "cash" if args.is_empty() => format!("Current Cash: {}", self.current_player_gold()),
            "cash" => {
                let gold = number(0)?;
                self.world_state
                    .actors
                    .get_mut(&id)
                    .context("No actor")?
                    .gold = gold;
                for s in &mut self.sessions {
                    s.session
                        .script_runtime
                        .host_mut()
                        .seed_actor_gold(id, gold);
                }
                format!("cash {gold}")
            }
            "xp" => {
                let xp = integer(0, 1000)?;
                ensure!(xp >= 0, "Expected positive XP");
                self.sessions[0]
                    .session
                    .script_runtime
                    .host_mut()
                    .player_award_experience(&[player, Int(xp)]);
                format!("xp +{xp}")
            }
            "humanity" => {
                let v = value(0)?.clamp(0., 100.);
                let bits = v.to_bits();
                self.world_state.seed_actor_base_stat_bits(id, 7, bits);
                self.world_state.seed_actor_stat_bits(id, 7, bits);
                for s in &mut self.sessions {
                    let host = s.session.script_runtime.host_mut();
                    host.seed_actor_base_stat_bits(id, 7, bits);
                    host.seed_actor_stat_bits(id, 7, bits);
                }
                format!("humanity {v}")
            }
            "god" => {
                let mode = match arg(0)?.to_ascii_lowercase().as_str() {
                    "on" => 1,
                    "off" => 0,
                    _ => number(0)?,
                };
                let guid = match mode {
                    0 | 1 => self
                        .world_state
                        .party_player_guids
                        .iter()
                        .copied()
                        .find(|g| self.world_state.actors.contains_key(g))
                        .unwrap_or(id),
                    2 | 3 => id,
                    _ => bail!("Expected god 0..3"),
                };
                let actor = self.world_state.actors.get_mut(&guid).context("No actor")?;
                let enabled = matches!(mode, 1 | 2);
                if enabled {
                    actor.flags |= THING_AF_INVUL;
                } else {
                    actor.flags &= !THING_AF_INVUL;
                }
                let flags = actor.flags;
                self.seed_actor_flags(guid, flags, false);
                if enabled {
                    self.console_switches.insert("god".into());
                } else {
                    self.console_switches.remove("god");
                }
                format!("god {guid} {enabled}")
            }
            "freecasting" | "freeammo" | "noitemstatchecks" => {
                let enabled = !args.first().is_some_and(|a| a.eq_ignore_ascii_case("off"));
                if enabled {
                    self.console_switches.insert(cmd.into());
                } else {
                    self.console_switches.remove(cmd);
                }
                if cmd == "freecasting" {
                    for s in &mut self.sessions {
                        s.session.script_runtime.host_mut().free_casting = enabled;
                    }
                }
                format!("{cmd} {enabled}")
            }
            "setchronflag" | "getchronflag" | "clearchronflag" => {
                let flag = number(0)?;
                if cmd != "getchronflag" {
                    for s in &mut self.sessions {
                        let host = s.session.script_runtime.host_mut();
                        if cmd == "setchronflag" {
                            host.set_chronicle_flag(&[Int(flag)]);
                        } else {
                            host.clear_chronicle_flag(&[Int(flag)]);
                        }
                    }
                }
                let on = if cmd == "getchronflag" {
                    self.world_state.sequence.chronicle_flags.contains(&flag)
                } else {
                    cmd == "setchronflag"
                };
                format!("flag {flag} {}", u8::from(on))
            }
            "adddiscipline" | "addalldisciplines" => {
                let all = cmd == "addalldisciplines";
                let name = if all { "" } else { arg(0)? };
                let level = if all { integer(0, 2)?.clamp(0, 4) } else { 1 };
                let names: Vec<_> = self.sessions[0]
                    .session
                    .script_runtime
                    .host()
                    .discipline_definitions()
                    .iter()
                    .filter(|d| all || d.name.eq_ignore_ascii_case(name))
                    .map(|d| d.name.clone())
                    .collect();
                ensure!(!names.is_empty(), "Unknown discipline {name}");
                for s in &mut self.sessions {
                    let h = s.session.script_runtime.host_mut();
                    for key in &names {
                        h.seed_actor_discipline_name(id, key, level, None);
                    }
                }
                let levels = self.sessions[0]
                    .session
                    .script_runtime
                    .host()
                    .actor_discipline_levels_with_handles(id);
                self.world_state
                    .actors
                    .get_mut(&id)
                    .context("No actor")?
                    .discipline_levels = levels
                    .into_iter()
                    .map(|(h, _, level)| (Some(h), level))
                    .collect();
                format!("{} disciplines at level {level}", names.len())
            }
            "castdiscipline" => {
                let name = arg(0)?;
                let target = if args.len() > 1 { number(1)? } else { id };
                ensure!(
                    self.select_actor_named_discipline(id, &[name]),
                    "Unknown discipline {name}"
                );
                effects = self
                    .cast_selected_discipline_target(id, target)
                    .context("Cast failed")?;
                cmd.into()
            }
            "setsoak" => {
                let v = value(1)?.to_bits();
                let mut soak = self
                    .world_state
                    .actors
                    .get(&id)
                    .context("No actor")?
                    .base_soak_bits;
                *soak
                    .get_mut(number(0)? as usize)
                    .context("Invalid soak type")? = v;
                self.world_state.seed_actor_base_soak_bits(id, soak);
                for s in &mut self.sessions {
                    s.session
                        .script_runtime
                        .host_mut()
                        .seed_actor_base_soak_bits(id, soak);
                }
                cmd.into()
            }
            "killme" | "damageme" => {
                let a = self.world_state.actors.get(&id).context("No actor")?;
                let hp = f32::from_bits(a.health_bits);
                let damage = if cmd == "killme" {
                    hp.max(1.) + 10000.
                } else {
                    integer(0, 20)?.max(0) as f32
                };
                let target = CombatTarget {
                    actor_guid: id,
                    thing_handle: id as u32,
                    thing_index: 0,
                    position: self.thing_position(id).unwrap_or_default(),
                    distance: 0.,
                    health: hp,
                    flags: a.flags,
                };
                let report = self.damage_actor(target, damage, integer(1, 0)?, 0, None);
                effects.render_updates = report.render_updates;
                effects.sequence_events = report.sequence_events;
                format!("health {}", report.new_health)
            }
            "revive" => {
                let a = self.world_state.actors.get_mut(&id).context("No actor")?;
                a.health_bits = a.max_health_bits;
                a.flags &= !THING_AF_DEAD;
                let flags = a.flags;
                let hp = a.health_bits;
                self.seed_actor_flags(id, flags, false);
                self.seed_actor_health_bits(id, hp);
                cmd.into()
            }
            "stakeme" => {
                if self
                    .world_state
                    .actors
                    .get(&id)
                    .is_some_and(|a| a.flags & THING_AF_STAKED != 0)
                {
                    effects = self.unstake_actor(id);
                } else {
                    let (staked, result) = self.apply_stake_actor(id);
                    ensure!(staked, "Unable to stake player");
                    effects = result;
                }
                cmd.into()
            }
            "embraceme" => {
                for layer in &mut self.sessions {
                    layer
                        .session
                        .script_runtime
                        .host_mut()
                        .seed_actor_archetype(id, 0);
                }
                cmd.into()
            }
            "setdetect" | "sethide" => {
                let value = number(0)? as u8;
                let actor = self.world_state.actors.get_mut(&id).context("No actor")?;
                if cmd == "setdetect" {
                    actor.sense_override = Some(value);
                } else {
                    actor.hide_override = Some(value);
                }
                format!("{cmd} {value}")
            }
            "aura" => {
                let text = arg(0)?;
                ensure!(text.len() <= 128, "Aura too long");
                for session in &mut self.sessions {
                    session
                        .session
                        .script_runtime
                        .host_mut()
                        .seed_actor_aura(id, text);
                }
                format!("aura {text}")
            }
            "scaleme" | "frenzyme" | "shapeshift" | "rename" | "poisonme" | "diseaseme" => {
                let host = self.sessions[0].session.script_runtime.host_mut();
                match cmd {
                    "scaleme" => {
                        let (ms, scale) = if args.is_empty() {
                            (5000f32, [1f32; 3])
                        } else {
                            (value(0)?, [value(1)?, value(2)?, value(3)?])
                        };
                        host.thing_set_scale_vector(&[
                            player,
                            crate::CodexHostValue::FloatArray3(scale.map(f32::to_bits)),
                            FloatBits(ms.to_bits()),
                        ]);
                    }
                    "frenzyme" => {
                        host.actor_set_frenzy(
                            &[player],
                            !matches!(args.first().map(String::as_str), Some("off" | "0")),
                        );
                    }
                    "rename" => {
                        let text = host.intern_host_string(arg(0)?);
                        host.player_set_name(&[player, Object(text)]);
                    }
                    "shapeshift" => {
                        if args.is_empty() {
                            host.actor_end_shape_shift(&[player]);
                        } else {
                            let text = host.intern_host_string(arg(0)?);
                            host.actor_shape_shift(&[player, Object(text), Int(0)]);
                        }
                    }
                    _ => {
                        let effect = if cmd == "poisonme" {
                            "ef_poison"
                        } else {
                            "ef_disease"
                        };
                        host.add_actor_effect_by_level(
                            id,
                            effect,
                            integer(1, 0)?,
                            integer(0, 30)?.saturating_mul(1000),
                        )
                        .context("Effect unavailable")?;
                    }
                }
                cmd.into()
            }
            "freeze" => {
                let frozen = !args.first().is_some_and(|s| s.eq_ignore_ascii_case("off"));
                self.sessions[0]
                    .session
                    .script_runtime
                    .host_mut()
                    .thing_set_animations_frozen(&[player], frozen);
                format!("freeze {frozen}")
            }
            "speed" => {
                if !args.is_empty() {
                    let level = number(0)?.clamp(0, 6);
                    let host = self.sessions[0].session.script_runtime.host_mut();
                    for &guid in &self.world_state.party_player_guids {
                        host.remove_actor_effect_if_present_by_name(guid, "ef_speedcheat");
                        if level > 0 {
                            host.add_actor_effect_by_level(guid, "ef_speedcheat", level - 1, -1)
                                .context("Speed effect unavailable")?;
                        }
                    }
                }
                cmd.into()
            }
            "ai" => {
                let off = args.first().is_some_and(|a| a.eq_ignore_ascii_case("off"));
                if off {
                    self.console_switches.insert("ai_disabled".into());
                } else {
                    self.console_switches.remove("ai_disabled");
                }
                format!("ai {}", !off)
            }
            "team" => {
                let profile = self
                    .actor_ai_profiles
                    .get_mut(&id)
                    .context("No actor AI profile")?;
                if !args.is_empty() {
                    let team = number(0)?;
                    ensure!((0..=19).contains(&team), "Expected team 0..19");
                    profile.team = Some(team);
                }
                format!("team {}", profile.team.unwrap_or_default())
            }
            "pack" => {
                for s in &mut self.sessions {
                    s.session
                        .script_runtime
                        .host_mut()
                        .repack_actor_backpack_grid(id);
                }
                cmd.into()
            }
            "autoswitchtest" => {
                let next = self
                    .world_state
                    .actors
                    .get(&id)
                    .context("No actor")?
                    .inventory
                    .iter()
                    .copied()
                    .find(|item| {
                        self.world_state
                            .things
                            .get(item)
                            .is_some_and(|t| t.kind == crate::RuntimeThingKind::Weapon)
                            && !self.item_is_worn(*item)
                    })
                    .context("No spare weapon")?;
                effects = self.set_item_worn_state(next, id, true);
                cmd.into()
            }
            "advance" | "stcmd" | "stcmd2" => {
                let callback = match cmd {
                    "advance" => "advance",
                    "stcmd" => "stcommand",
                    _ => "stcommand2",
                };
                let mut params = Vec::new();
                let message = match cmd {
                    "advance" => {
                        params.extend([Int(number(0)?), Int(number(1)?)]);
                        None
                    }
                    "stcmd" => {
                        params.push(Int(integer(1, 0)?));
                        for i in 2..6 {
                            params.push(FloatBits(if args.len() > i {
                                value(i)?.to_bits()
                            } else {
                                0
                            }));
                        }
                        Some(arg(0)?.to_owned())
                    }
                    _ => Some(args.join(" ")),
                };
                let mut calls = 0;
                for layer in &mut self.sessions {
                    let session = &mut layer.session;
                    let mut values = Vec::new();
                    if let Some(text) = &message {
                        values.push(Object(
                            session
                                .script_runtime
                                .host_mut()
                                .intern_host_string(text.clone()),
                        ));
                    }
                    values.extend_from_slice(&params);
                    for n in 0..session.scene_runtime.instances.len() {
                        if session
                            .scene_runtime
                            .invoke_callback(&mut session.script_runtime, n, callback, &values)
                            .is_some()
                        {
                            calls += 1;
                        }
                    }
                }
                format!("{calls} callbacks")
            }
            _ => bail!("Command unavailable in this session: {cmd}"),
        };
        for i in 0..self.sessions.len() {
            self.collect_new_world_command_effects(i, &mut effects, 0);
        }
        Ok((output, effects))
    }
}
