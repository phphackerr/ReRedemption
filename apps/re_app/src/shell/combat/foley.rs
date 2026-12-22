//! Combat foley and voice reactions.

use super::*;

pub(crate) fn foley_asset_path(path: &str) -> String {
    let leaf = path.rsplit(['\\', '/']).next().unwrap_or(path);
    if leaf.rsplit_once('.').is_some() {
        path.to_owned()
    } else {
        format!("{path}.nag")
    }
}

pub(crate) const CONTAINER_OPEN_FOLEY_MODE: &str = "activate";

// Foley mode table order.
pub(crate) const WEAPON_OUT_OF_AMMO_FOLEY_MODE: &str = "outofammo";

pub(crate) const ITEM_USE_FOLEY_MODE: &str = "use";

pub(crate) const START_MOVE_FOLEY_MODE: &str = "startmove";

pub(crate) const STOP_MOVE_FOLEY_MODE: &str = "stopmove";

pub(crate) const MOVING_FOLEY_MODE: &str = "moving";

/// The sounds the game asks for by number: those of things put down, taken, used and opened.
pub(crate) fn thing_foley_mode_name(mode: u32) -> Option<&'static str> {
    match mode {
        0x01 => Some(CONTAINER_OPEN_FOLEY_MODE),
        0x12 => Some("drop"),
        0x13 => Some("pickup"),
        0x14 => Some("wear"),
        0x15 => Some("remove"),
        0x16 => Some("use"),
        _ => None,
    }
}

pub(crate) fn ui_foley_mode_name(mode: u32) -> Option<&'static str> {
    match mode {
        7 => Some("afterpurchaseda"),
        8 => Some("afterpurchasemd"),
        9 => Some("aftersellda"),
        10 => Some("aftersellmd"),
        11 => Some("cantbuy"),
        _ => None,
    }
}

pub(crate) fn party_command_foley_mode_name(mode: u32) -> Option<&'static str> {
    match mode {
        0x84 => Some("vox_regroup"),
        0x85 => Some("vox_startfollow"),
        0x86 => Some("vox_stopfollow"),
        0x88 => Some("vox_attackmode"),
        0x89 => Some("vox_neutral"),
        0x8A => Some("vox_defendmode"),
        _ => None,
    }
}

/// What a party member says when told alone how to fight.
pub(crate) fn party_mode_answer_foley_name(mode: i32) -> Option<&'static str> {
    match mode {
        0 => Some("vox_attackmodeok"),
        1 => Some("vox_neutralok"),
        2 => Some("vox_defendmodeok"),
        _ => None,
    }
}

pub(crate) const CHOSEN_PLAYER_FOLEY_MODE: &str = "vox_newplayer";

pub(crate) fn buy_sell_insufficient_gold_ui_foley_mode(chronicle_info_flags: i32) -> &'static str {
    ui_foley_mode_name(if chronicle_info_flags & 1 != 0 { 8 } else { 7 }).unwrap()
}

pub(crate) fn buy_sell_success_ui_foley_mode(chronicle_info_flags: i32) -> &'static str {
    ui_foley_mode_name(if chronicle_info_flags & 1 != 0 { 10 } else { 9 }).unwrap()
}

pub(crate) const WEAPON_SWING_FOLEY_MODE: &str = "swing";

pub(crate) const WEAPON_SWING2_FOLEY_MODE: &str = "swing2";

pub(crate) const ACTOR_ATTACK_VOX_FOLEY_MODE: &str = "vox_attack";

pub(crate) const ACTOR_FEAR_VOX_FOLEY_MODE: &str = "vox_fear";

pub(crate) const INVENTORY_FULL_FOLEY_MODE: &str = "vox_inventoryfull";

pub(crate) const CANNOT_AFFORD_FOLEY_MODE: &str = "vox_cannotafford";

/// How long an actor that flinched from a wound stays silent at the next ones.
pub(crate) const FLINCH_SILENCE: Duration = Duration::from_millis(3500);

/// A wound's own sound and the cry it draws, by the kind of damage.
pub(crate) fn hurt_foley_mode_names(damage_type: i32, killed: bool) -> Option<[String; 2]> {
    let kind = match damage_type {
        0 => "",
        1 => "_lethal",
        2 => "_aggravated",
        3 => "_electric",
        4 => "_fire",
        5 => "_sun",
        6 => "_holy",
        7 => "_cold",
        8 => "_poison",
        9 => "_disease",
        _ => return None,
    };
    Some(if killed {
        [format!("vox_death{kind}"), format!("death{kind}")]
    } else {
        [format!("damage{kind}"), format!("vox_damage{kind}")]
    })
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FoleyEntry {
    pub(crate) sound_name: String,
    pub(crate) volume: f32,
    pub(crate) frequency_multiplier: f32,
    pub(crate) min_distance: f32,
    pub(crate) max_distance: f32,
    pub(crate) flags: i32,
}

pub(crate) fn foley_mode_has_multiple_variants(text: &str, mode_name: &str) -> bool {
    let mut matches = 0usize;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        let mut tokens = line.split_whitespace();
        let Some(mode) = tokens.next() else {
            continue;
        };
        if !mode.eq_ignore_ascii_case(mode_name) || tokens.next().is_none() {
            continue;
        }
        matches += 1;
        if matches > 1 {
            return true;
        }
    }
    false
}

pub(crate) fn loaded_foley_mode_has_multiple_variants(
    provider: &re_assets::AssetProvider,
    text: &str,
    mode_name: &str,
) -> bool {
    loaded_foley_mode_variant_count(provider, text, mode_name) > 1
}

pub(crate) fn loaded_foley_mode_variant_count(
    provider: &re_assets::AssetProvider,
    text: &str,
    mode_name: &str,
) -> usize {
    let mut matches = 0usize;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        let mut tokens = line.split_whitespace();
        let Some(mode) = tokens.next() else {
            continue;
        };
        let Some(sound_name) = tokens.next() else {
            continue;
        };
        if !mode.eq_ignore_ascii_case(mode_name)
            || provider
                .open(sound_name, re_assets::AssetClass::Sound)
                .is_err()
        {
            continue;
        }
        matches += 1;
    }
    matches
}

pub(crate) fn loaded_foley_mode_entries(
    provider: &re_assets::AssetProvider,
    text: &str,
    mode_name: &str,
) -> Vec<FoleyEntry> {
    let mut entries = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        let mut tokens = line.split_whitespace();
        let Some(mode) = tokens.next() else {
            continue;
        };
        let Some(sound_name) = tokens.next() else {
            continue;
        };
        if !mode.eq_ignore_ascii_case(mode_name)
            || provider
                .open(sound_name, re_assets::AssetClass::Sound)
                .is_err()
        {
            continue;
        }
        entries.push(foley_entry_from_tokens(sound_name, tokens));
    }
    // The parser prepends every node to the per-mode linked list.
    entries.reverse();
    entries
}

pub(crate) fn foley_entry_from_tokens<'a>(
    sound_name: &str,
    tokens: impl IntoIterator<Item = &'a str>,
) -> FoleyEntry {
    // Default Foley node values:
    // flags=linktopos(2), volume=.75, maxDist=1000,
    // minDist=200, localPan=.5, frequencyScale=1.
    let mut volume = 0.75f32;
    let mut frequency_multiplier = 1.0f32;
    let mut min_distance = 200.0f32;
    let mut max_distance = 1000.0f32;
    let mut flags = 0x02i32;
    let mut numeric_index = 0usize;
    for token in tokens {
        if let Ok(value) = token.parse::<f32>() {
            match numeric_index {
                0 => volume = value.clamp(0.0, 1.0),
                1 => frequency_multiplier = value,
                2 => min_distance = value,
                3 => max_distance = value,
                _ => {}
            }
            numeric_index += 1;
            continue;
        }
        let flag = match token.to_ascii_lowercase().as_str() {
            "looping" => 0x08,
            "hipriority" => 0x01,
            "linktothing" => 0x04,
            "linktopos" => 0x02,
            "local" => 0x10,
            "true3d" => 0x20,
            "voice" => 0x100,
            _ => 0,
        };
        if flag == 0x10 {
            flags &= !0x06;
        } else if flag & 0x06 != 0 {
            flags &= !0x10;
        }
        flags |= flag;
    }
    FoleyEntry {
        sound_name: sound_name.to_owned(),
        volume,
        frequency_multiplier,
        min_distance,
        max_distance,
        flags,
    }
}

impl WindowShell {
    pub(crate) fn thing_foley_mode_variant_count(
        &mut self,
        thing_guid: i32,
        mode_name: &str,
    ) -> usize {
        self.thing_foley_mode_entries(thing_guid, mode_name).len()
    }

    pub(crate) fn thing_foley_mode_entries(
        &mut self,
        thing_guid: i32,
        mode_name: &str,
    ) -> Vec<FoleyEntry> {
        let (live_foley_name, template_name) = self
            .script_runtime
            .as_ref()
            .map(|runtime| {
                (
                    runtime.thing_foley_name(thing_guid),
                    runtime.thing_template_name(thing_guid),
                )
            })
            .unwrap_or((None, None));
        let live_foley_name = self
            .actor_shape_shift_foley_names
            .get(&thing_guid)
            .cloned()
            .or(live_foley_name);
        let template_foley_name = if live_foley_name.is_none() {
            template_name.and_then(|template_name| {
                let template_files = self
                    .render_build_cache
                    .template_files(&self.provider)
                    .ok()?;
                let template = re_formats::find_not_template(&template_files, &template_name)?;
                let modifiers =
                    re_formats::flatten_not_template_modifiers(&template_files, template).ok()?;
                modifiers
                    .iter()
                    .find(|modifier| modifier.modifier_type == 0x06)
                    .map(|modifier| modifier.payload_string.trim().to_owned())
                    .filter(|name| !name.is_empty())
            })
        } else {
            None
        };
        let Some(foley_name) = live_foley_name.or(template_foley_name) else {
            return Vec::new();
        };
        let path = foley_asset_path(&foley_name);
        let Ok(blob) = self.provider.open(&path, re_assets::AssetClass::Sound) else {
            return Vec::new();
        };
        let text = String::from_utf8_lossy(&blob.bytes);
        loaded_foley_mode_entries(&self.provider, &text, mode_name)
    }

    pub(crate) fn consume_thing_foley_rng(&mut self, thing_guid: i32, mode_name: &str) -> bool {
        self.consume_thing_foley_rng_at(thing_guid, mode_name, thing_guid)
    }

    /// Plays a thing's foley from where `emitter_guid` stands: a held weapon sounds from the
    /// hand of the one who holds it.
    pub(crate) fn consume_thing_foley_rng_at(
        &mut self,
        thing_guid: i32,
        mode_name: &str,
        emitter_guid: i32,
    ) -> bool {
        let Some((selected, consumed_random)) =
            self.select_thing_foley_entry(thing_guid, mode_name)
        else {
            return false;
        };
        let result = if selected.flags & 0x06 != 0 {
            let emitter_position = self.foley_emitter_position(emitter_guid);
            let listener = self
                .camera
                .as_ref()
                .map(|camera| (camera.eye_position(), camera.forward_direction()));
            match (self.audio.as_ref(), emitter_position, listener) {
                (
                    Some(audio),
                    Some(emitter_position),
                    Some((listener_position, listener_forward)),
                ) => audio.play_spatial_asset(
                    &self.provider,
                    &selected.sound_name,
                    emitter_position,
                    listener_position,
                    listener_forward,
                    selected.min_distance,
                    selected.max_distance,
                    selected.volume,
                    selected.frequency_multiplier,
                ),
                _ => Ok(()),
            }
        } else if let Some(audio) = &self.audio {
            audio.play_asset_with_speed(
                &self.provider,
                &selected.sound_name,
                re_assets::AssetClass::Sound,
                selected.volume,
                selected.frequency_multiplier,
            )
        } else {
            Ok(())
        };
        if let Err(error) = result {
            eprintln!(
                "audio_foley failed thing={} mode={} sound={}: {error:#}",
                thing_guid, mode_name, selected.sound_name
            );
        }
        consumed_random && self.script_runtime.is_some()
    }

    pub(crate) fn select_thing_foley_entry(
        &mut self,
        thing_guid: i32,
        mode_name: &str,
    ) -> Option<(FoleyEntry, bool)> {
        let entries = self.thing_foley_mode_entries(thing_guid, mode_name);
        let first = entries.first()?.clone();
        let consumed_random = entries.len() > 1;
        let selected_index = if consumed_random {
            self.script_runtime
                .as_mut()
                .map(|runtime| runtime.next_random_i15() as usize % entries.len())
                .unwrap_or(0)
        } else {
            0
        };
        Some((
            entries.get(selected_index).cloned().unwrap_or(first),
            consumed_random,
        ))
    }

    pub(crate) fn moving_foley_sound_guid(thing_guid: i32) -> i32 {
        -10_000_000i32.saturating_sub(thing_guid.saturating_abs())
    }

    pub(crate) fn actor_floor_foley_material(&self, actor_guid: i32) -> Option<&'static str> {
        let position = self
            .script_runtime
            .as_ref()
            .and_then(|runtime| runtime.actor_position(actor_guid))?;
        let player = self.player.as_ref()?;
        // With no floor underfoot a step sounds as on a carpet.
        let floor =
            player
                .collision
                .walk_floor_near(position[0], position[1], position[2], 96.0, 192.0);
        let foley_id = floor.map_or(0, |hit| player.surface_foley_id(hit.triangle_index));
        match foley_id {
            0 => Some("carpet"),
            1 => Some("dirt"),
            2 => Some("metal"),
            3 => Some("puddle"),
            4 => Some("snow"),
            5 => Some("stone"),
            6 => Some("street"),
            7 => Some("wood"),
            8 => Some("woodcreaky"),
            9 => None,
            _ => None,
        }
    }

    pub(crate) fn sync_moving_foley(&mut self, thing_guid: i32, motion_mode: i32) {
        let moving = Self::locomotion_motion_mode(motion_mode);
        if moving {
            if !self.moving_foley_things.insert(thing_guid) {
                return;
            }
            let _ = self.consume_thing_foley_rng(thing_guid, START_MOVE_FOLEY_MODE);
            let Some((selected, _)) = self.select_thing_foley_entry(thing_guid, MOVING_FOLEY_MODE)
            else {
                return;
            };
            let sound_guid = Self::moving_foley_sound_guid(thing_guid);
            let emitter_position = self
                .script_runtime
                .as_ref()
                .and_then(|runtime| runtime.thing_position(thing_guid));
            let listener = self
                .camera
                .as_ref()
                .map(|camera| (camera.eye_position(), camera.forward_direction()));
            let result = if selected.flags & 0x06 != 0 {
                match (&mut self.audio, emitter_position, listener) {
                    (
                        Some(audio),
                        Some(emitter_position),
                        Some((listener_position, listener_forward)),
                    ) => {
                        let result = audio.play_managed_spatial_asset(
                            &self.provider,
                            sound_guid,
                            &selected.sound_name,
                            SpatialAudioSource::Thing(thing_guid),
                            emitter_position,
                            listener_position,
                            listener_forward,
                            selected.min_distance,
                            selected.max_distance,
                            selected.volume,
                            selected.flags,
                        );
                        if result.is_ok() {
                            audio.set_sound_speed(sound_guid, selected.frequency_multiplier);
                        }
                        result
                    }
                    _ => Ok(()),
                }
            } else if let Some(audio) = &mut self.audio {
                let result = audio.play_managed_asset(
                    &self.provider,
                    sound_guid,
                    &selected.sound_name,
                    re_assets::AssetClass::Sound,
                    selected.volume,
                    selected.flags,
                    None,
                );
                if result.is_ok() {
                    audio.set_sound_speed(sound_guid, selected.frequency_multiplier);
                }
                result
            } else {
                Ok(())
            };
            if let Err(error) = result {
                eprintln!(
                    "audio_moving_foley failed thing={} sound={}: {error:#}",
                    thing_guid, selected.sound_name
                );
            }
            return;
        }

        if !self.moving_foley_things.remove(&thing_guid) {
            return;
        }
        if let Some(audio) = &mut self.audio {
            audio.stop_sound(Self::moving_foley_sound_guid(thing_guid));
        }
        let _ = self.consume_thing_foley_rng(thing_guid, STOP_MOVE_FOLEY_MODE);
        if let Some(material_name) = self.actor_floor_foley_material(thing_guid) {
            let mode_name = format!("scuff_{material_name}");
            let _ = self.consume_thing_foley_rng(thing_guid, &mode_name);
        }
    }

    pub(crate) fn clear_moving_foley(&mut self) {
        let moving = std::mem::take(&mut self.moving_foley_things);
        if let Some(audio) = &mut self.audio {
            for thing_guid in moving {
                audio.stop_sound(Self::moving_foley_sound_guid(thing_guid));
            }
        }
    }

    pub(crate) fn consume_ui_foley_rng(&mut self, mode_name: &str) -> bool {
        let path = foley_asset_path("ui.nag");
        let Ok(blob) = self.provider.open(&path, re_assets::AssetClass::Sound) else {
            return false;
        };
        let text = String::from_utf8_lossy(&blob.bytes);
        let entries = loaded_foley_mode_entries(&self.provider, &text, mode_name);
        let Some(first) = entries.first() else {
            return false;
        };
        let consumed_random = entries.len() > 1;
        let selected_index = if consumed_random {
            self.script_runtime
                .as_mut()
                .map(|runtime| runtime.next_random_i15() as usize % entries.len())
                .unwrap_or(0)
        } else {
            0
        };
        let selected = entries.get(selected_index).unwrap_or(first);
        if let Some(audio) = &self.audio
            && let Err(error) = audio.play_asset_with_speed(
                &self.provider,
                &selected.sound_name,
                re_assets::AssetClass::Sound,
                selected.volume,
                selected.frequency_multiplier,
            )
        {
            eprintln!(
                "audio_ui_foley failed mode={} sound={}: {error:#}",
                mode_name, selected.sound_name
            );
        }
        consumed_random && self.script_runtime.is_some()
    }

    /// The sounds an attack begins with: the weapon's swing, its second one for the weapon's
    /// other attack when it has one, and half the time the attacker's own cry.
    pub(crate) fn play_attack_start_foley(&mut self, actor_guid: i32, attack_mode: u32) {
        if let Some(weapon_guid) = self.actor_weapon_foley_guid(actor_guid) {
            let mode_name = if attack_mode != 0
                && self.thing_foley_mode_variant_count(weapon_guid, WEAPON_SWING2_FOLEY_MODE) != 0
            {
                WEAPON_SWING2_FOLEY_MODE
            } else {
                WEAPON_SWING_FOLEY_MODE
            };
            let _ = self.consume_thing_foley_rng_at(weapon_guid, mode_name, actor_guid);
        }
        let cries_out = self
            .script_runtime
            .as_mut()
            .is_some_and(|runtime| runtime.next_game_random_unit() < 0.5);
        if cries_out {
            let _ = self.consume_thing_foley_rng(actor_guid, ACTOR_ATTACK_VOX_FOLEY_MODE);
        }
    }

    /// Whether a wound makes an actor flinch. One in the middle of a throw does not; an action
    /// a script gave it does not hold it back, the flinch takes the action's place.
    fn actor_flinches(&mut self, actor_guid: i32, damage: f32, now: Instant) -> bool {
        if self
            .combat
            .throw_ends_at
            .get(&actor_guid)
            .is_some_and(|&ends_at| now < ends_at)
        {
            return false;
        }
        self.script_runtime
            .as_mut()
            .is_some_and(|runtime| runtime.roll_actor_flinch(actor_guid, damage))
    }

    /// Sounds the wounds taken this frame and makes actors flinch from them. A death is always
    /// heard; a lesser wound only when it is more than a scratch and the actor has not
    /// flinched from another a moment ago.
    pub(crate) fn play_actor_hurts(&mut self) {
        let hurts = self
            .script_runtime
            .as_mut()
            .map(|runtime| runtime.take_actor_hurts())
            .unwrap_or_default();
        let now = re_core::clock::now();
        for hurt in hurts {
            if self.console.combat_messages {
                self.push_status_message(
                    &format!("{}  -{:.1}", hurt.actor_guid, hurt.damage),
                    0xffffffff,
                );
            }
            self.heed_hurt(&hurt, now);
            if hurt.killed {
                self.show_death(&hurt);
            } else {
                self.show_wound(&hurt);
            }
        }
    }

    /// Sounds a wound and makes the actor flinch from it.
    fn heed_hurt(&mut self, hurt: &ActorHurt, now: Instant) {
        if !hurt.killed {
            let silent = self
                .combat
                .actor_flinched_at
                .get(&hurt.actor_guid)
                .is_some_and(|&at| now.saturating_duration_since(at) <= FLINCH_SILENCE);
            if silent || hurt.damage <= 1.0 {
                return;
            }
        }
        for mode_name in hurt_foley_mode_names(hurt.damage_type, hurt.killed)
            .into_iter()
            .flatten()
        {
            let _ = self.consume_thing_foley_rng(hurt.actor_guid, &mode_name);
        }
        if !hurt.killed && self.actor_flinches(hurt.actor_guid, hurt.damage, now) {
            self.combat.actor_flinched_at.insert(hurt.actor_guid, now);
            self.play_actor_flinch(hurt.actor_guid, now);
        }
    }

    /// Where a sound from `emitter_guid` comes from: its place in the world, the place of the
    /// one carrying it when it is held, and the controlled character's own place for the player.
    fn foley_emitter_position(&self, emitter_guid: i32) -> Option<[f32; 3]> {
        let runtime = self.script_runtime.as_ref()?;
        let player_guid = runtime.current_player_guid();
        let carrier_guid = runtime
            .world_state
            .thing(emitter_guid)
            .filter(|thing| !thing.in_world)
            .and_then(|thing| thing.owner_guid);
        let place = |guid: i32| {
            if guid != 0 && guid == player_guid {
                if let Some(player) = &self.player {
                    return Some(player.controller.position);
                }
            }
            runtime.thing_position(guid)
        };
        place(emitter_guid).or_else(|| carrier_guid.and_then(place))
    }

    fn actor_weapon_foley_guid(&self, actor_guid: i32) -> Option<i32> {
        self.script_runtime
            .as_ref()
            .and_then(|runtime| runtime.actor_active_weapon_item(actor_guid))
            .map(|(guid, _)| guid)
    }

    /// The sound of a melee blow meeting its mark, from the attacker's weapon: a blow that
    /// misses or falls short only swings, one that lands sounds against what it struck, the
    /// target's body when it drew blood and the armour it wears when it did not.
    pub(crate) fn play_melee_contact_foley(&mut self, actor_guid: i32, landed: Option<(i32, f32)>) {
        let Some(weapon_guid) = self.actor_weapon_foley_guid(actor_guid) else {
            return;
        };
        let mode_name = match landed {
            None => Some(WEAPON_SWING_FOLEY_MODE),
            Some((target_guid, damage)) => self.script_runtime.as_ref().and_then(|runtime| {
                projectile_hit_foley_mode(
                    runtime.projectile_actor_hit_sound_class(target_guid, damage),
                )
            }),
        };
        if let Some(mode_name) = mode_name {
            let _ = self.consume_thing_foley_rng_at(weapon_guid, mode_name, actor_guid);
        }
    }
}
