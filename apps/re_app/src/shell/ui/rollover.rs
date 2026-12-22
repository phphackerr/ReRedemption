//! Rollover descriptions.

use super::*;

pub(crate) fn weapon_rollover_speed(recovery_time_ms: i32) -> i32 {
    if recovery_time_ms <= 0 {
        return 0;
    }
    // Recovery milliseconds are converted to seconds (`* 0.001`) and
    // displayed as `100 / seconds`, truncated toward zero.
    (100_000.0 / recovery_time_ms as f32) as i32
}

/// What an item's description is made of.
struct ItemRolloverFacts {
    flags: i32,
    game_type: u32,
    charges: i32,
    category: u32,
    template_key: String,
    /// Shots left in the weapon, when it is known to differ from its template's.
    ammo: Option<u32>,
    effects: Vec<re_game::RuntimeItemTemplateEffectState>,
    /// A description of its own.
    description: Option<String>,
    usable: bool,
}

impl WindowShell {
    pub(crate) fn menu_blocks_rollover(&self) -> bool {
        self.escape_menu.is_some() || self.frontend_menu.is_some() || self.dialog.is_some()
    }

    pub(crate) fn rollover_description(&mut self) -> Option<WindowRolloverDescription> {
        let target_guid = self.rollover_described_guid?;
        let (template_name, game_type) = {
            let runtime = self.script_runtime.as_ref()?;
            let game_type = runtime.thing_game_types.get(&target_guid).copied()?;
            if !matches!(
                game_type,
                THING_TYPE_ACTOR
                    | THING_TYPE_PLAYER
                    | THING_TYPE_ITEM
                    | THING_TYPE_PROP
                    | THING_TYPE_WEAPON
                    | THING_TYPE_ARMOR
                    | THING_TYPE_CONTAINER
            ) {
                return None;
            }
            (runtime.thing_template_name(target_guid)?, game_type)
        };

        let template_metadata = self
            .render_build_cache
            .thing_template_metadata(&self.provider, &template_name)
            .ok()
            .flatten();
        let template_key = template_name.to_ascii_lowercase();
        let mut text = self.thing_shown_name(target_guid)?;

        if matches!(game_type, THING_TYPE_ACTOR | THING_TYPE_PLAYER) {
            let runtime = self.script_runtime.as_ref()?;
            let actor = runtime.world_state.actor(target_guid)?;
            return Some(WindowRolloverDescription {
                text,
                argb: actor_rollover_argb(
                    f32::from_bits(actor.health_bits),
                    f32::from_bits(actor.max_health_bits),
                ),
                large_lines: Vec::new(),
            });
        }

        if matches!(game_type, THING_TYPE_PROP | THING_TYPE_CONTAINER) {
            if game_type == THING_TYPE_PROP {
                let runtime = self.script_runtime.as_ref()?;
                if let Some(linked_guid) = runtime
                    .world_state
                    .thing(target_guid)
                    .map(|thing| thing.prop_linked_guid)
                    .filter(|guid| *guid != 0)
                    && let Some(linked_name) = runtime.thing_template_name(linked_guid)
                {
                    let linked_metadata = self
                        .render_build_cache
                        .thing_template_metadata(&self.provider, &linked_name)
                        .ok()
                        .flatten();
                    let linked_display_key = linked_metadata
                        .as_ref()
                        .and_then(|metadata| game_fixed_string(&metadata.display_name_key));
                    let linked_text = linked_display_key
                        .as_deref()
                        .map(|key| localized_ui_string(&self.localized_strings, key))
                        .unwrap_or(linked_name);
                    text.push('(');
                    text.push_str(&linked_text);
                    text.push(')');
                }
            }
            return Some(WindowRolloverDescription {
                text,
                argb: 0xffff_ffff,
                large_lines: Vec::new(),
            });
        }

        let runtime = self.script_runtime.as_ref()?;
        let item = runtime.world_state.thing(target_guid)?;
        let facts = ItemRolloverFacts {
            flags: runtime
                .world_state
                .item_flags
                .get(&target_guid)
                .copied()
                .unwrap_or(0),
            game_type,
            charges: item.item_charges,
            category: item.item_category,
            template_key,
            ammo: runtime
                .weapon_attack_ammo_current
                .get(&(target_guid, 0))
                .copied(),
            effects: item.item_template_effects.clone(),
            description: runtime.resolve_optional_string_handle(item.description_id),
            usable: self
                .model_rollover_item_usable
                .filter(|(guid, _, _)| guid == &target_guid)
                .is_none_or(|(_, _, usable)| usable),
        };
        self.item_rollover(text, facts, template_metadata.as_ref())
    }

    /// Describes a thing of the template `template_name` that nobody has made yet.
    /// What a thing is called where the player reads of it.
    pub(crate) fn thing_shown_name(&mut self, guid: i32) -> Option<String> {
        let runtime = self.script_runtime.as_ref()?;
        let template_name = runtime.thing_template_name(guid)?;
        // The thing's own description key (which scripts may change) comes first, then the one
        // the scene gave it, then its template's.
        let display_name_key = runtime
            .thing_description_key(guid)
            .or_else(|| {
                let guid = u32::try_from(guid).ok()?;
                self.scene_plan
                    .as_ref()?
                    .instances
                    .iter()
                    .find(|instance| instance.thing_guid == guid)?
                    .display_name_key
                    .clone()
            })
            .or_else(|| {
                self.render_build_cache
                    .thing_template_metadata(&self.provider, &template_name)
                    .ok()
                    .flatten()
                    .as_ref()
                    .and_then(|metadata| game_fixed_string(&metadata.display_name_key))
            });
        // A display key missing from the string tables shows as the key itself; only a thing
        // without a key falls back to its template name.
        Some(
            display_name_key
                .as_deref()
                .map(|key| localized_ui_string(&self.localized_strings, key))
                .unwrap_or(template_name),
        )
    }

    /// What an actor is called: a player by its own name, anyone else as it is shown.
    pub(crate) fn actor_shown_name(&mut self, guid: i32) -> String {
        self.script_runtime
            .as_ref()
            .and_then(|runtime| runtime.player_name(guid))
            .or_else(|| self.thing_shown_name(guid))
            .unwrap_or_default()
    }

    pub(crate) fn template_rollover(
        &mut self,
        template_name: &str,
    ) -> Option<WindowRolloverDescription> {
        let metadata = self
            .render_build_cache
            .thing_template_metadata(&self.provider, template_name)
            .ok()
            .flatten()?;
        let runtime = self.script_runtime.as_ref()?;
        let text = game_fixed_string(&metadata.display_name_key).map_or_else(
            || template_name.to_owned(),
            |key| self.localized_rollover_string(&key),
        );
        let requirements =
            usize::from(metadata.item_requirement_count).min(metadata.item_requirements.len());
        let facts = ItemRolloverFacts {
            flags: metadata.item_flags as i32,
            game_type: metadata.thing_type?,
            charges: metadata.item_charges,
            category: metadata.item_category,
            template_key: template_name.to_ascii_lowercase(),
            ammo: None,
            effects: re_game::RuntimeItemTemplateEffectState::of_template(&metadata),
            description: None,
            usable: runtime.template_requirements_satisfied(
                runtime.current_player_guid(),
                &metadata.item_requirements[..requirements],
            ),
        };
        self.item_rollover(text, facts, Some(&metadata))
    }

    fn item_rollover(
        &self,
        mut text: String,
        facts: ItemRolloverFacts,
        template_metadata: Option<&re_scene::ThingTemplateMetadata>,
    ) -> Option<WindowRolloverDescription> {
        let runtime = self.script_runtime.as_ref()?;
        let game_type = facts.game_type;
        let item_flags = facts.flags;
        let argb = if !facts.usable {
            0xffff_0000
        } else if item_flags & 0x1000 != 0 {
            0xff31_7ff4
        } else {
            0xffff_ffff
        };
        let mut large_lines = Vec::new();
        if item_flags & 2 == 0 {
            large_lines.push(self.localized_rollover_string("RPG_NOTIDENTIFIED"));
        } else {
            // The custom item name is used only after identification;
            // unidentified items always show their base display name.
            if let Some(metadata) = template_metadata
                && let Some(custom_name_key) = game_fixed_string(&metadata.item_custom_name_key)
            {
                text = self.localized_rollover_string(&custom_name_key);
            }
        }
        if item_flags & 2 != 0 && game_type == THING_TYPE_ITEM && facts.charges > 0 {
            let label = if item_flags & 0x80 != 0 {
                "RPG_CASH"
            } else if facts.category == 9 {
                "RPG_WPNAMMO"
            } else {
                "RPG_CHARGES"
            };
            large_lines.push(format!(
                "{} {} ",
                self.localized_rollover_string(label),
                facts.charges
            ));
        } else if item_flags & 2 != 0
            && game_type == THING_TYPE_WEAPON
            && let Some(stats) = runtime.weapon_combat_stats.get(&facts.template_key)
        {
            let mode = &stats.attack_modes[0];
            let damage = mode.damage.unwrap_or(0.0) as i32;
            let damage_type = mode.damage_type.unwrap_or(0);
            large_lines.push(format!(
                "{} {} ({})",
                self.localized_rollover_string("RPG_WPNDAMAGE"),
                damage,
                self.localized_rollover_damage_type(damage_type),
            ));

            let accuracy = mode.accuracy.unwrap_or(0.0) as i32;
            let speed = mode
                .recovery_time_ms
                .map(weapon_rollover_speed)
                .unwrap_or(0);
            let handed = if item_flags & 0x8000 != 0 { "2H" } else { "1H" };
            let silvered = if mode.attack_flags & 0x10 != 0 {
                self.localized_rollover_string("RPG_WPNSILVERED")
            } else {
                " ".to_owned()
            };
            large_lines.push(format!(
                "{} {}  {} {}  {}  {}",
                self.localized_rollover_string("RPG_WPNACCURACY"),
                accuracy,
                self.localized_rollover_string("RPG_WPNSPEED"),
                speed,
                handed,
                silvered,
            ));

            if mode.attack_flags & 1 != 0 {
                let ammo = if mode.attack_flags & 0x20 != 0 {
                    facts.charges.max(0) as u32
                } else {
                    facts.ammo.or(mode.ammo_current).unwrap_or(0)
                };
                large_lines.push(format!(
                    "{} {}",
                    self.localized_rollover_string("RPG_WPNAMMO"),
                    ammo,
                ));
            }
        }

        if item_flags & 2 != 0 {
            if game_type == THING_TYPE_ARMOR {
                // The rollover always reserves the armor-special entry,
                // even when that entry's text is empty.
                large_lines.push(
                    self.rollover_effect_group(runtime, &facts.effects, 1)
                        .unwrap_or_default(),
                );
            }
            let selector = if game_type == THING_TYPE_ARMOR { 2 } else { 0 };
            let common_effects = self
                .rollover_effect_group(runtime, &facts.effects, selector)
                .unwrap_or_default();
            let custom_description = facts.description.or_else(|| {
                template_metadata
                    .and_then(|metadata| game_fixed_string(&metadata.item_description_key))
                    .map(|key| self.localized_rollover_string(&key))
            });
            // The description format is "%s  %s": custom description and common
            // effects share one textbox entry. If there is no custom description,
            // the format is simply "%s".
            large_lines.push(match custom_description {
                Some(description) => format!("{description}  {common_effects}"),
                None => common_effects,
            });

            let restrictions = if item_flags & 0x40 == 0 {
                template_metadata
                    .map(|metadata| {
                        metadata
                            .item_requirements
                            .iter()
                            .take(metadata.item_requirement_count as usize)
                            .flatten()
                            .filter_map(|requirement| self.rollover_restriction(*requirement))
                            .collect::<Vec<_>>()
                            .join("  ")
                    })
                    .unwrap_or_default()
            } else {
                String::new()
            };
            // This trailing entry is always reserved via a "%s" format, even when
            // restrictions are absent.
            large_lines.push(restrictions);
        }

        Some(WindowRolloverDescription {
            text,
            argb,
            large_lines,
        })
    }

    pub(crate) fn localized_rollover_string(&self, key: &str) -> String {
        localized_ui_string(&self.localized_strings, key)
    }

    pub(crate) fn localized_rollover_damage_type(&self, damage_type: i32) -> String {
        const KEYS: [&str; 10] = [
            "RPG_DAMAGE_NORMAL",
            "RPG_DAMAGE_LETHAL",
            "RPG_DAMAGE_AGGRAVATED",
            "RPG_DAMAGE_ELECTRIC",
            "RPG_DAMAGE_FIRE",
            "RPG_DAMAGE_SUN",
            "RPG_DAMAGE_FAITH",
            "RPG_DAMAGE_COLD",
            "RPG_DAMAGE_POISON",
            "RPG_DAMAGE_DISEASE",
        ];
        usize::try_from(damage_type)
            .ok()
            .and_then(|index| KEYS.get(index))
            .map(|key| self.localized_rollover_string(key))
            .unwrap_or_else(|| damage_type.to_string())
    }

    pub(crate) fn rollover_restriction(
        &self,
        requirement: re_scene::ThingItemRequirementMetadata,
    ) -> Option<String> {
        let special_key = match requirement.stat_id {
            0x13 => Some("RPG_RESTRICT_VAMPIRE"),
            0x14 => Some("RPG_RESTRICT_GHOUL"),
            0x15 => Some("RPG_RESTRICT_HUMAN"),
            0x16 => Some("RPG_RESTRICT_NOVAMPIRE"),
            0x17 => Some("RPG_RESTRICT_NOGHOUL"),
            0x18 => Some("RPG_RESTRICT_NOHUMAN"),
            _ => None,
        };
        if let Some(key) = special_key {
            return Some(self.localized_rollover_string(key));
        }

        let stat_key = match requirement.stat_id {
            1 => "RPG_RESTRICT_STRENGTH",
            2 => "RPG_RESTRICT_DEXTERITY",
            3 => "RPG_RESTRICT_STAMINA",
            4 => "RPG_RESTRICT_PERCEPTION",
            5 => "RPG_RESTRICT_INTELLIGENCE",
            6 => "RPG_RESTRICT_WITS",
            7 => "RPG_RESTRICT_BLOOD",
            8 => "RPG_RESTRICT_HUMANITY",
            9 => "RPG_RESTRICT_FRENZY",
            10 => "RPG_RESTRICT_GENERATION",
            11 => "RPG_RESTRICT_FAITH",
            12 => "RPG_RESTRICT_CHARISMA",
            13 => "RPG_RESTRICT_MANIPULATION",
            14 => "RPG_RESTRICT_APPEARANCE",
            15 => "RPG_RESTRICT_FRENZYRATING",
            16 => "RPG_RESTRICT_BLOODRATING",
            17 => "RPG_RESTRICT_BLOODPOOL",
            0x12 => "RPG_RESTRICT_HEALTH",
            0x19 => "RPG_RESTRICT_MANA",
            0x1a => "RPG_RESTRICT_MANAPOOL",
            _ => return None,
        };
        let value = requirement.value();
        if value == 0.0 {
            return None;
        }
        let template_key = if value > 0.0 {
            "RPG_RESTRICT_MINSTAT"
        } else {
            "RPG_RESTRICT_MAXSTAT"
        };
        let value = (value.abs() as i32).to_string();
        let stat = self.localized_rollover_string(stat_key);
        let mut template = self.localized_rollover_string(template_key);
        template = template.replacen("%V", &value, 1);
        template = template.replacen("%S", &stat, 1);
        Some(template)
    }

    pub(crate) fn rollover_effect_group(
        &self,
        runtime: &GameRuntime,
        effects: &[re_game::RuntimeItemTemplateEffectState],
        selector: i32,
    ) -> Option<String> {
        let texts = effects
            .iter()
            .filter_map(|effect| {
                let definition = runtime.effect_definition(&effect.name)?;
                let special = definition.effect_type == 6 && definition.subtype < 2;
                if (special && selector == 2) || (!special && selector == 1) {
                    return None;
                }
                self.rollover_effect_text(effect, &definition)
            })
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>();
        (!texts.is_empty()).then(|| texts.join("  "))
    }

    pub(crate) fn rollover_effect_text(
        &self,
        effect: &re_game::RuntimeItemTemplateEffectState,
        definition: &re_formats::EffectDefinition,
    ) -> Option<String> {
        if definition.flags & 8 != 0 {
            return None;
        }
        let multiplier = if effect.duration_ms != 0 && definition.tick_ms != 0 {
            (effect.duration_ms as u32 / definition.tick_ms as u32) as f32
        } else {
            1.0
        };
        let value = if effect.level == -1 {
            f32::from_bits(effect.value_bits) * multiplier
        } else {
            let index = usize::try_from(effect.level).ok()?;
            *definition.level_values.get(index)? * multiplier
        };
        let label = self.localized_rollover_string(&definition.name);
        if definition.flags & 2 == 0 {
            Some(format!("{} {:+}", label, value as i32))
        } else if definition.flags & 0x20 != 0 {
            Some(format!("{} {}%", label, (value * 100.0) as i32))
        } else {
            Some(format!("{} {:.2}", label, value))
        }
    }
}
