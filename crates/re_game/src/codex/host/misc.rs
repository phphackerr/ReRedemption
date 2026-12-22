//! Remaining host helpers.

use super::*;

impl RuntimeCodexHost {
    pub(crate) fn detached_clone(&self) -> Self {
        let mut cloned = self.clone();
        cloned.game_random = self.game_random.detached_clone();
        cloned.script_random =
            re_core::rng::SharedFastRandom::from_seed(self.script_random.with_mut(|r| *r).state());
        cloned.quest_log = self.quest_log.detached_clone();
        cloned.thing_guids = GuidCounter::default();
        cloned.thing_guids.set(self.thing_guids.next());
        cloned.effect_guids = GuidCounter::default();
        cloned.effect_guids.set(self.effect_guids.next());
        cloned.string_handles = GuidCounter::default();
        cloned.string_handles.set(self.string_handles.next());
        cloned
    }

    pub fn new(catalog: CodexNativeCatalog) -> Self {
        Self {
            stub: StubCodexHost::new(catalog),
            next_sound_guid: 1,
            next_camera_effect_guid: 1,
            string_handles: {
                let handles = GuidCounter::default();
                handles.set(2_000_000);
                handles
            },
            ..Default::default()
        }
    }

    pub fn random_stream(&self) -> SharedRandom {
        self.game_random.clone()
    }

    /// The counter things made in the game take their guids from.
    pub fn thing_guids(&self) -> &GuidCounter {
        &self.thing_guids
    }

    /// The counter effects take their guids from.
    pub fn effect_guids(&self) -> &GuidCounter {
        &self.effect_guids
    }

    pub(crate) fn take_thing_guid(&self) -> i32 {
        i32::try_from(self.thing_guids.take()).unwrap_or(i32::MAX)
    }

    pub(crate) fn register_script_instance(
        &mut self,
        script_guid: i32,
        class_name: impl Into<String>,
        thing_guid: i32,
        direct: bool,
        callbacks: impl IntoIterator<Item = String>,
    ) {
        if script_guid == 0 {
            return;
        }
        let class_name = class_name.into();
        let callbacks = callbacks.into_iter().collect::<BTreeSet<_>>();
        self.script_class_names_by_guid
            .insert(script_guid, class_name);
        self.script_callbacks_by_guid
            .insert(script_guid, callbacks.clone());
        if thing_guid != 0 {
            self.class_things_by_script.insert(script_guid, thing_guid);
        }
        if direct && thing_guid != 0 {
            for callback_name in callbacks {
                let scripts = self
                    .direct_script_callbacks_by_thing
                    .entry((thing_guid, callback_name))
                    .or_default();
                if !scripts.contains(&script_guid) {
                    scripts.push(script_guid);
                }
            }
        }
    }

    pub(crate) fn deactivate_script_instance(&mut self, script_guid: i32) {
        if let Some(callbacks) = self.script_callbacks_by_guid.get_mut(&script_guid) {
            callbacks.clear();
        }
    }

    pub(crate) fn seed_treasure_random_state(&mut self, state: u32) {
        self.treasure_random_state = state;
    }

    #[cfg(test)]
    pub(crate) fn treasure_random_state(&self) -> u32 {
        self.treasure_random_state
    }

    pub fn text_events(&self) -> &[RuntimeTextEvent] {
        &self.text_events
    }

    pub fn world_commands(&self) -> &[RuntimeWorldCommand] {
        &self.world_commands
    }

    pub(crate) fn buy_price_from_parts(
        &self,
        base_value: i32,
        item_flags: i32,
        buy_rate_bits: u32,
        shopper_guid: i32,
    ) -> Option<i32> {
        let mut value = base_value;
        if item_flags & 0x08 == 0 {
            let buy_rate = f32::from_bits(buy_rate_bits) as f64;
            if !buy_rate.is_finite() {
                return None;
            }
            value = ((value as f64) * buy_rate).trunc() as i32;
        }
        if shopper_guid != 0 {
            let shopper_stat = f32::from_bits(self.actor_stat_bits(shopper_guid, 13)) as f64;
            if !shopper_stat.is_finite() {
                return None;
            }
            // Constants: 0.01, 1.3, -0.6.
            let shopper_factor = shopper_stat * 0.01 * -0.6 + 1.3;
            value = ((value as f64) * shopper_factor).trunc() as i32;
        }
        Some(if (value as u32) >= 1 { value } else { 1 })
    }

    pub(crate) fn set_sequence_current_location(&mut self, location_num: i32) {
        self.current_location = location_num;
        self.sequence_location_seeded = true;
    }

    pub(crate) fn sequence_current_location(&self) -> Option<i32> {
        self.sequence_location_seeded
            .then_some(self.current_location)
    }

    pub(crate) fn seed_sequence_exit_default(
        &mut self,
        location: impl AsRef<str>,
        exit_num: i32,
        closed: bool,
    ) {
        let key = sequence_location_key(location.as_ref());
        if key.is_empty() {
            return;
        }
        self.sequence_exit_defaults
            .entry((key, exit_num))
            .and_modify(|state| state.closed &= closed)
            .or_insert(RuntimeSequenceExitDefault { closed });
    }

    pub(crate) fn seed_sequence_changed_exit(&mut self, location: impl AsRef<str>, exit_num: i32) {
        let key = sequence_location_key(location.as_ref());
        if !key.is_empty() {
            self.sequence_seeded_changed_exits.insert((key, exit_num));
        }
    }

    pub(crate) fn seed_sequence_open_exit(&mut self, location: impl AsRef<str>, exit_num: i32) {
        let key = sequence_location_key(location.as_ref());
        if !key.is_empty() {
            self.sequence_seeded_closed_exits
                .remove(&(key.clone(), exit_num));
            self.sequence_seeded_open_exits.insert((key, exit_num));
        }
    }

    /// Takes an exit's open or closed state set by another session's scripts. It replaces
    /// whatever this host's own scripts last set for that exit.
    pub(crate) fn apply_shared_exit_state(&mut self, location: &str, exit_num: i32, closed: bool) {
        let key = sequence_location_key(location);
        if key.is_empty() {
            return;
        }
        let same_exit = |host: &Self, &(handle, num): &(Option<u32>, i32)| {
            num == exit_num
                && host.sequence_location_key_from_handle(handle).as_deref() == Some(key.as_str())
        };
        let open_exits = std::mem::take(&mut self.open_exits);
        self.open_exits = open_exits
            .into_iter()
            .filter(|exit| !same_exit(self, exit))
            .collect();
        let closed_exits = std::mem::take(&mut self.closed_exits);
        self.closed_exits = closed_exits
            .into_iter()
            .filter(|exit| !same_exit(self, exit))
            .collect();
        if closed {
            self.seed_sequence_closed_exit(location, exit_num);
        } else {
            self.seed_sequence_open_exit(location, exit_num);
        }
    }

    pub(crate) fn seed_sequence_closed_exit(&mut self, location: impl AsRef<str>, exit_num: i32) {
        let key = sequence_location_key(location.as_ref());
        if !key.is_empty() {
            self.sequence_seeded_open_exits
                .remove(&(key.clone(), exit_num));
            self.sequence_seeded_closed_exits.insert((key, exit_num));
        }
    }

    pub(crate) fn execute_text(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 5 {
            return CodexNativeOutcome::Fault;
        }
        let Some(script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(owner_guid) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(thing_guid) = int_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(text_name) = nullable_handle_arg(args, 4) else {
            return CodexNativeOutcome::Fault;
        };
        self.text_events.push(RuntimeTextEvent {
            script_guid,
            owner_guid,
            thing_guid,
            text_name,
        });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn sequence_change_chronicle(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(chronicle_name) = nullable_handle_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::SequenceChangeChronicle { chronicle_name });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn sequence_change_scene(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(location) = nullable_handle_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(scene) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::SequenceChangeScene { location, scene });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn sequence_change_exit(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 4 {
            return CodexNativeOutcome::Fault;
        }
        let Some(location) = nullable_handle_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(exit_num) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(to_location) = nullable_handle_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(entrance_num) = int_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let valid = self.sequence_can_change_exit(location, exit_num, to_location);
        if valid {
            self.changed_exits
                .insert((location, exit_num), (to_location, entrance_num));
            self.world_commands
                .push(RuntimeWorldCommand::SequenceChangeExit {
                    location,
                    exit_num,
                    to_location,
                    entrance_num,
                });
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(valid))
    }

    pub(crate) fn sequence_open_exit(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(location) = nullable_handle_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(exit_num) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if !self.sequence_exit_slot_can_mutate(location, exit_num) {
            return CodexNativeOutcome::Returned(CodexHostValue::Void);
        }
        self.closed_exits.remove(&(location, exit_num));
        self.open_exits.insert((location, exit_num));
        self.world_commands
            .push(RuntimeWorldCommand::SequenceOpenExit { location, exit_num });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn sequence_close_exit(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(location) = nullable_handle_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(exit_num) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if !self.sequence_exit_slot_can_mutate(location, exit_num) {
            return CodexNativeOutcome::Returned(CodexHostValue::Void);
        }
        self.open_exits.remove(&(location, exit_num));
        self.closed_exits.insert((location, exit_num));
        self.world_commands
            .push(RuntimeWorldCommand::SequenceCloseExit { location, exit_num });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn sequence_has_seeded_context(&self) -> bool {
        !self.sequence_location_names_by_num.is_empty() || !self.sequence_exit_defaults.is_empty()
    }

    pub(crate) fn sequence_location_key_exists(&self, location_key: &str) -> bool {
        self.sequence_location_names_by_num
            .values()
            .flatten()
            .filter_map(|handle| self.string_value(*handle))
            .any(|name| sequence_location_key(name) == location_key)
            || self
                .sequence_exit_defaults
                .keys()
                .any(|(known_location, _)| known_location == location_key)
    }

    pub(crate) fn sequence_exit_slot_exists(&self, location_key: &str, exit_num: i32) -> bool {
        let key = (location_key.to_owned(), exit_num);
        self.sequence_exit_defaults.contains_key(&key)
            || self.sequence_seeded_changed_exits.contains(&key)
            || self.sequence_seeded_open_exits.contains(&key)
            || self.sequence_seeded_closed_exits.contains(&key)
    }

    pub(crate) fn sequence_exit_slot_can_mutate(
        &self,
        location: Option<u32>,
        exit_num: i32,
    ) -> bool {
        if !self.sequence_has_seeded_context() {
            return location.is_some();
        }
        self.sequence_location_key_from_handle(location)
            .as_deref()
            .is_some_and(|location_key| self.sequence_exit_slot_exists(location_key, exit_num))
    }

    pub(crate) fn sequence_can_change_exit(
        &self,
        location: Option<u32>,
        exit_num: i32,
        to_location: Option<u32>,
    ) -> bool {
        let Some(location_key) = self.sequence_location_key_from_handle(location) else {
            return false;
        };
        let Some(to_location_key) = self.sequence_location_key_from_handle(to_location) else {
            return false;
        };
        if !self.sequence_has_seeded_context() {
            return true;
        }
        self.sequence_location_key_exists(&location_key)
            && self.sequence_location_key_exists(&to_location_key)
            && self.sequence_exit_slot_exists(&location_key, exit_num)
    }

    pub(crate) fn sequence_is_exit_closed(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(location) = nullable_handle_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(exit_num) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let location_key = self.sequence_location_key_from_handle(location);
        if self.open_exits.contains(&(location, exit_num))
            || location_key.as_ref().is_some_and(|key| {
                self.sequence_seeded_open_exits
                    .contains(&(key.clone(), exit_num))
            })
        {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        if self.closed_exits.contains(&(location, exit_num))
            || location_key.as_ref().is_some_and(|key| {
                self.sequence_seeded_closed_exits
                    .contains(&(key.clone(), exit_num))
            })
        {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(true));
        }
        let default_closed = location_key
            .as_ref()
            .and_then(|key| self.sequence_exit_defaults.get(&(key.clone(), exit_num)))
            .is_some_and(|state| state.closed);
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(default_closed))
    }

    pub(crate) fn sequence_is_exit_valid(&self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(location) = nullable_handle_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(exit_num) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let location_key = self.sequence_location_key_from_handle(location);
        let valid = self.changed_exits.contains_key(&(location, exit_num))
            || self.open_exits.contains(&(location, exit_num))
            || self.closed_exits.contains(&(location, exit_num))
            || location_key.as_ref().is_some_and(|key| {
                let key = (key.clone(), exit_num);
                self.sequence_exit_defaults.contains_key(&key)
                    || self.sequence_seeded_changed_exits.contains(&key)
                    || self.sequence_seeded_open_exits.contains(&key)
                    || self.sequence_seeded_closed_exits.contains(&key)
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(valid))
    }

    pub(crate) fn sequence_jump(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(location) = nullable_handle_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(entrance_num) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands.push(RuntimeWorldCommand::SequenceJump {
            location,
            entrance_num,
        });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn sequence_take_exit(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(exit_num) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(actor_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::SequenceTakeExit {
                exit_num,
                actor_guid,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn sequence_end_game(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if !args.is_empty() {
            return CodexNativeOutcome::Fault;
        }
        self.world_commands
            .push(RuntimeWorldCommand::SequenceEndGame);
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn sequence_setup_advance(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let Some(location) = nullable_handle_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(scene) = nullable_handle_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(entrance_num) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::SequenceSetupAdvance {
                location,
                scene,
                entrance_num,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn sequence_set_revive_location(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(location) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(entrance) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let place = Some((location, entrance));
        self.chronicle.change(|state| state.revive = place);
        self.world_commands
            .push(RuntimeWorldCommand::SequenceSetReviveLocation { location, entrance });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn sequence_set_portal_location(
        &mut self,
        args: &[CodexHostValue],
    ) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(location) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(entrance) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        if !self.sequence_location_names_by_num.contains_key(&location) {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        let place = Some((location, entrance));
        self.chronicle.change(|state| state.portal = place);
        self.world_commands
            .push(RuntimeWorldCommand::SequenceSetPortalLocation { location, entrance });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn sequence_set_nss_index(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(new_index) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let old_index = self.nss_index;
        self.nss_index = new_index;
        self.world_commands
            .push(RuntimeWorldCommand::SequenceSetNssIndex {
                old_index,
                new_index,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn save_boolean(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(value) = bool_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        if let Some(stream) = &mut self.save_stream {
            stream.extend(i32::from(value).to_le_bytes());
        } else {
            self.saved_booleans.push_back(value);
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn restore_boolean(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if !args.is_empty() {
            return CodexNativeOutcome::Fault;
        }
        if let Some(stream) = &mut self.restore_stream {
            let Some(v) = stream.number() else {
                return CodexNativeOutcome::Fault;
            };
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(v != 0));
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(
            self.saved_booleans.pop_front().unwrap_or(false),
        ))
    }

    pub(crate) fn save_int(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(value) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        if let Some(stream) = &mut self.save_stream {
            stream.extend(value.to_le_bytes());
        } else {
            self.saved_ints.push_back(value);
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn restore_int(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if !args.is_empty() {
            return CodexNativeOutcome::Fault;
        }
        if let Some(stream) = &mut self.restore_stream {
            let Some(v) = stream.number() else {
                return CodexNativeOutcome::Fault;
            };
            return CodexNativeOutcome::Returned(CodexHostValue::Int(v as i32));
        }
        CodexNativeOutcome::Returned(CodexHostValue::Int(
            self.saved_ints.pop_front().unwrap_or(0),
        ))
    }

    pub(crate) fn save_float(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(value) = float_bits_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        if let Some(stream) = &mut self.save_stream {
            stream.extend(value.to_le_bytes());
        } else {
            self.saved_floats.push_back(value);
        }
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn restore_float(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if !args.is_empty() {
            return CodexNativeOutcome::Fault;
        }
        if let Some(stream) = &mut self.restore_stream {
            let Some(v) = stream.number() else {
                return CodexNativeOutcome::Fault;
            };
            return CodexNativeOutcome::Returned(CodexHostValue::FloatBits(v));
        }
        CodexNativeOutcome::Returned(CodexHostValue::FloatBits(
            self.saved_floats.pop_front().unwrap_or(0.0f32.to_bits()),
        ))
    }

    pub(crate) fn sequence_advance(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(player_guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::SequenceAdvance { player_guid });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn sequence_vault(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(client_guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::SequenceVault { client_guid });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn sequence_save_game(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if !args.is_empty() {
            return CodexNativeOutcome::Fault;
        }
        self.world_commands
            .push(RuntimeWorldCommand::SequenceSaveGame);
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn preload_model(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        let Some(model_name) = nullable_handle_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        self.preloaded_models.insert(model_name);
        self.world_commands
            .push(RuntimeWorldCommand::ModelPreload { model_name });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(model_name.is_some()))
    }

    pub(crate) fn material_set_frame(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 2 {
            return CodexNativeOutcome::Fault;
        }
        let Some(material) = nullable_handle_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(frame) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::MaterialSetFrame { material, frame });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }
}
